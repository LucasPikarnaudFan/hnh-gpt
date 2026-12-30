//! Le vrai filtre, sur la carte logicielle de Windows : ni la vraie carte, ni son pilote.

use std::mem::ManuallyDrop;
use std::sync::MutexGuard;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

use super::*;
use crate::hnh_ecran::essais::CARTE;

const LUMIERE: DXGI_FORMAT = DXGI_FORMAT_R32G32B32A32_FLOAT;
const LISIBLE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE;
const ECRITE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
const RENDUE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_RENDER_TARGET;
/// Ce que porte la sortie avant le calcul.
const VIDE: [f32; 4] = [7.0; 4];

/// Une carte, une file, une liste ouverte, nos outils. Un banc à la fois : la carte logicielle tombe quand deux fils lui font traduire le
/// même programme ensemble.
struct Banc {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    outils: Outils,
    _seul: MutexGuard<'static, ()>,
}

fn tas(sorte: D3D12_HEAP_TYPE) -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() }
}

impl Banc {
    fn neuf() -> Banc {
        let seul = CARTE.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: des créations simples, sur la carte logicielle.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let outils = Outils::neufs(&device).unwrap();
            Banc { device, file, fini, envois: 0, memoire, liste, outils, _seul: seul }
        }
    }

    /// Envoie la liste, attend que la carte ait fini, et la rouvre.
    fn envoyer(&mut self) {
        self.envois += 1;
        // SAFETY: la carte a fini avant que la mémoire de la liste soit reprise.
        unsafe {
            self.liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(self.liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois).unwrap();
            self.fini.SetEventOnCompletion(self.envois, Default::default()).unwrap();
            assert_eq!(self.fini.GetCompletedValue(), self.envois, "la carte logicielle s'est arrêtée");
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    /// Copie `image` d'un tampon du processeur (`points` donnés) ou vers lui ; elle part de l'état `avant` et finit dans `apres`.
    fn copier<T: Copy + Default>(&mut self, image: &ID3D12Resource, [avant, apres]: [D3D12_RESOURCE_STATES; 2], points: Option<&[T]>) -> Vec<T> {
        // SAFETY: des ressources vivantes jusqu'à la fin de l'envoi, attendu ici ; chaque ligne reste dans sa place du tampon.
        unsafe {
            let desc = image.GetDesc();
            let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
            self.device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
            let (sorte, etat, copie) = match points {
                Some(_) => (D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ, D3D12_RESOURCE_STATE_COPY_DEST),
                None => (D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE),
            };
            let forme = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
            let mut tampon: Option<ID3D12Resource> = None;
            self.device.CreateCommittedResource(&tas(sorte), D3D12_HEAP_FLAG_NONE, &forme, etat, None, &mut tampon).unwrap();
            let tampon = tampon.unwrap();
            let (large, haut, pas) = (desc.Width as usize, desc.Height as usize, plan.Footprint.RowPitch as usize);
            let mut m = std::ptr::null_mut();
            tampon.Map(0, None, Some(&mut m)).unwrap();
            let ligne = |y: usize| m.cast::<u8>().add(y * pas).cast::<T>();
            if let Some(points) = points {
                assert_eq!(points.len(), large * haut);
                for (y, l) in points.chunks(large).enumerate() {
                    std::ptr::copy_nonoverlapping(l.as_ptr(), ligne(y), large);
                }
            }
            let mut a = D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(image.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let mut b = D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(tampon.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: plan },
            };
            self.liste.ResourceBarrier(&[transition(image, avant, copie)]);
            let (vers, de) = if points.is_some() { (&a, &b) } else { (&b, &a) };
            self.liste.CopyTextureRegion(vers, 0, 0, 0, de, None);
            self.liste.ResourceBarrier(&[transition(image, copie, apres)]);
            ManuallyDrop::drop(&mut a.pResource);
            ManuallyDrop::drop(&mut b.pResource);
            self.envoyer();
            if points.is_some() { return Vec::new() }
            (0..haut).flat_map(|y| std::slice::from_raw_parts(ligne(y), large).to_vec()).collect()
        }
    }

    /// Une image dans l'état `etat`, qui porte `points`.
    fn image<T: Copy + Default>(&mut self, [large, haut]: [u32; 2], format: DXGI_FORMAT, etat: D3D12_RESOURCE_STATES, points: &[T]) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(large),
            Height: haut,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: match etat {
                ECRITE => D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                RENDUE => D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                _ => D3D12_RESOURCE_FLAG_NONE,
            },
            ..Default::default()
        };
        let (commun, mut faite) = (D3D12_RESOURCE_STATE_COMMON, None::<ID3D12Resource>);
        // SAFETY: une création simple.
        unsafe { self.device.CreateCommittedResource(&tas(D3D12_HEAP_TYPE_DEFAULT), D3D12_HEAP_FLAG_NONE, &desc, commun, None, &mut faite).unwrap() };
        let faite = faite.unwrap();
        self.copier(&faite, [commun, etat], Some(points));
        faite
    }

    /// `points` (des lignes de `pleine[0]`), affinés dans le coin de `taille` à `force` par le calcul de la sortie du DLSS.
    fn apres_dlss(&mut self, pleine: [u32; 2], taille: [u32; 2], points: &[[f32; 4]], force: f32, vecteurs: Option<&Vecteurs<'_>>) -> Vec<[f32; 4]> {
        let image = self.image(pleine, LUMIERE, LISIBLE, points);
        let sortie = self.image(pleine, LUMIERE, ECRITE, &vec![VIDE; points.len()]);
        let programme = self.outils.calcul(&self.device).expect("le programme du DLSS");
        self.outils.calculer(&self.device, &self.liste, programme, [&image, &sortie], LUMIERE, taille, force, vecteurs);
        self.envoyer();
        self.copier(&sortie, [ECRITE; 2], None)
    }

    /// `points`, dix bits par couleur, affinés à `force` par le dessin de l'écran, vers huit bits.
    fn a_l_ecran(&mut self, taille: [u32; 2], points: &[[f32; 3]], force: f32) -> Vec<[u8; 4]> {
        let dix = |v: f32| (v * 1023.0).round() as u32;
        let serres: Vec<u32> = points.iter().map(|c| dix(c[0]) | dix(c[1]) << 10 | dix(c[2]) << 20 | 3 << 30).collect();
        let petite = self.image(taille, BROUILLON, LISIBLE, &serres);
        let cible = self.image(taille, DXGI_FORMAT_R8G8B8A8_UNORM, RENDUE, &vec![[9u8; 4]; points.len()]);
        // SAFETY: des créations simples ; les vues vivent jusqu'à la fin de l'envoi, attendu ici.
        unsafe {
            let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() };
            let vues: ID3D12DescriptorHeap = self.device.CreateDescriptorHeap(&desc).unwrap();
            let vue = vues.GetCPUDescriptorHandleForHeapStart();
            self.device.CreateRenderTargetView(&cible, None, vue);
            let programme = self.outils.dessin(&self.device, DXGI_FORMAT_R8G8B8A8_UNORM).expect("le dessin de l'écran");
            self.outils.dessiner(&self.device, &self.liste, programme, (&petite, BROUILLON), vue, taille, force);
            self.envoyer();
        }
        self.copier(&cible, [RENDUE; 2], None)
    }
}

const LARGE: usize = 128;
const HAUT: usize = 48;
const TAILLE: [u32; 2] = [LARGE as u32, HAUT as u32];

/// Un décor : un ciel en dégradé, un sol à détail fin, un contour adouci, des reflets qui scintillent, une joue ; en lumière.
fn decor() -> Vec<[f32; 4]> {
    let gris = |v: f32| [v, v, v, 1.0];
    (0..LARGE * HAUT)
        .map(|i| {
            let (x, y) = (i % LARGE, i / LARGE);
            let trame = if (x / 2 + y / 2) % 2 == 0 { 1.0 } else { -1.0 };
            match x {
                0..=31 => gris(0.30 + 0.0006 * x as f32),
                32..=63 => gris(0.25 * (1.0 + 0.10 * trame)),
                // Un mur sombre devant un mur clair, sur trois points.
                64..=79 => gris(0.05),
                80 => gris(0.12),
                81 => gris(0.4),
                82 => gris(0.7),
                83..=95 => gris(0.8),
                // Un point brillant tous les quatre, sur un sol sombre.
                96..=111 => gris(if x % 4 == 2 && y % 4 == 2 { 6.0 } else { 0.1 }),
                _ => {
                    let v = 0.4 * (1.0 + 0.05 * trame);
                    [v, v * 0.5776, v * 0.36, 1.0]
                }
            }
        })
        .collect()
}

fn ecart(image: &[[f32; 4]], colonnes: std::ops::Range<usize>) -> f32 {
    let (mut bas, mut haut) = (f32::MAX, 0.0f32);
    for y in 8..40 {
        for x in colonnes.clone() {
            let v = image[y * LARGE + x][1];
            (bas, haut) = (bas.min(v), haut.max(v));
        }
    }
    haut - bas
}

fn pareils(a: &[[f32; 4]], b: &[[f32; 4]], colonnes: std::ops::Range<usize>, quoi: &str) {
    for y in 0..HAUT {
        for x in colonnes.clone() {
            let (a, b) = (a[y * LARGE + x], b[y * LARGE + x]);
            assert!((0..4).all(|c| (a[c] - b[c]).abs() <= 2e-6 * b[c].abs()), "{quoi} ({x}, {y}) : {a:?}, avant {b:?}");
        }
    }
}

#[test]
fn le_reglage_se_lit() {
    for (valeur, voulu) in [
        (None, Choix::Coupee),
        (Some(""), Choix::Coupee),
        (Some("0"), Choix::Coupee),
        (Some("off"), Choix::Coupee),
        (Some("autre"), Choix::Coupee),
        (Some("1"), Choix::AuMieux),
        (Some(" ON "), Choix::AuMieux),
        (Some("DLSS"), Choix::AuDlss),
    ] {
        assert_eq!(lu(valeur), voulu, "{valeur:?}");
    }
    // Sans lui, dans cet essai même : rien ne passe, rien ne se dit, et le DLSS garde son filtre.
    assert_eq!(choix(), Choix::Coupee);
    assert!(etat().is_none() && !faite_a_l_ecran());
}

#[test]
fn a_l_ecran_seulement_quand_il_y_a_de_quoi() {
    let (rvba, dix) = (DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM);
    for format in [rvba, dix, DXGI_FORMAT_B8G8R8A8_UNORM] {
        assert!(sert_a_l_ecran(Choix::AuMieux, 0.2, format, false));
    }
    assert!(!sert_a_l_ecran(Choix::Coupee, 0.2, dix, false), "éteint");
    assert!(!sert_a_l_ecran(Choix::AuDlss, 0.2, dix, false), "demandé au premier endroit");
    assert!(!sert_a_l_ecran(Choix::AuMieux, 0.0, dix, false), "à 0 % dans F10");
    assert!(!sert_a_l_ecran(Choix::AuMieux, 0.2, dix, true), "un écran HDR");
    assert!(!sert_a_l_ecran(Choix::AuMieux, 0.2, DXGI_FORMAT_R16G16B16A16_FLOAT, false));
    assert!(!recente(0, 3, 4) && recente(100, 100, 4) && recente(100, 104, 4) && !recente(100, 105, 4) && recente(101, 100, 4));
}

/// Une partie, une image par tour : au jeu, dans un menu (le DLSS s'arrête, la réduction continue), au jeu ; puis la réduction s'arrête
/// et reprend (la fenêtre change). L'image arrive à l'écran `retard` tours après la sortie du DLSS.
#[test]
fn une_image_n_est_jamais_affinee_deux_fois() {
    let au_jeu = |t: u64| !(30..60).contains(&t);
    let reduite = |t: u64| !(90..110).contains(&t);
    for retard in 0..=EN_ROUTE {
        // Une image ne passe pas à l'écran avant d'être calculée.
        for ecran_d_abord in [false, true].into_iter().filter(|&avant| retard > 0 || !avant) {
            let relais = Relais { ecran: AtomicU64::new(0), sortie: AtomicU64::new(0) };
            let (mut fois, mut dernier_dlss) = ([0u32; 150], 0);
            for t in 1..150u64 {
                let mut ecran = |dlss: u64| {
                    let vient = dlss != 0 && t - dlss <= 4;
                    if t > retard && reduite(t) && relais.a_l_ecran(vient, t) {
                        fois[(t - retard) as usize] += 1;
                    }
                };
                if ecran_d_abord {
                    ecran(dernier_dlss);
                }
                let ici = au_jeu(t) && !relais.a_la_sortie(t);
                dernier_dlss = if au_jeu(t) { t } else { dernier_dlss };
                if !ecran_d_abord {
                    ecran(dernier_dlss);
                }
                fois[t as usize] += u32::from(ici);
            }
            let quoi = format!("retard {retard}, écran d'abord : {ecran_d_abord}, {fois:?}");
            assert!(fois.iter().all(|&n| n <= 1), "deux fois : {quoi}");
            // Au retour du menu, une fois chacune, dès la première.
            assert!(fois[60..90 - retard as usize].iter().all(|&n| n == 1), "au retour : {quoi}");
            // Quand la réduction s'arrête ou reprend, quelques images au plus attendent leur tour.
            assert!(fois[1..30].iter().chain(&fois[90..147]).filter(|&&n| n == 0).count() <= 12, "trop d'images molles : {quoi}");
        }
    }
}

/// Sinon la première image attend ses programmes, 50 à 200 ms, sur le fil qui la présente.
#[test]
fn les_programmes_sont_prets_avant_la_premiere_image() {
    let mut banc = Banc::neuf();
    banc.outils.preparer(&banc.device, true);
    assert!(banc.outils.calcul.get().is_some_and(|p| p.is_some()), "celui de la sortie du DLSS");
    let faits = |banc: &Banc| -> Vec<(i32, Option<*const Programme>)> {
        banc.outils.dessins.lock().unwrap().iter().map(|(f, p)| (f.0, p.map(std::ptr::from_ref))).collect()
    };
    let prets = faits(&banc);
    assert_eq!(prets.iter().map(|p| p.0).collect::<Vec<_>>(), FORMATS.map(|f| f.0));
    assert!(prets.iter().all(|p| p.1.is_some()), "un dessin refusé");
    banc.a_l_ecran([32, 8], &[[0.5; 3]; 32 * 8], 0.4);
    assert_eq!(faits(&banc), prets, "un dessin a encore été fait à l'image");
    // Demandé seulement à la sortie du DLSS : pas de dessin pour rien.
    let autres = Outils::neufs(&banc.device).unwrap();
    autres.preparer(&banc.device, false);
    assert!(autres.calcul.get().is_some() && autres.dessins.lock().unwrap().is_empty());
}

#[test]
fn le_detail_monte_et_le_reste_ne_bouge_pas() {
    let mut banc = Banc::neuf();
    let avant = decor();
    for force in [0.2, 0.4, 1.0] {
        let apres = banc.apres_dlss(TAILLE, TAILLE, &avant, force, None);
        pareils(&apres, &avant, 0..29, "le ciel");
        pareils(&apres, &avant, 66..77, "le mur sombre");
        pareils(&apres, &avant, 86..93, "le mur clair");
        pareils(&apres, &avant, 115..128, "la joue");
        // Le contour : aucun point plus sombre que le mur sombre ni plus clair que le mur clair.
        for x in 64..96 {
            let v = apres[20 * LARGE + x][1];
            assert!((0.05 * 0.99999..=0.8 * 1.00001).contains(&v), "liseré en {x} à force {force} : {v}");
        }
        // Les points brillants ne montent pas.
        let brillant = apres[10 * LARGE + 102][1];
        assert_eq!(avant[10 * LARGE + 102][1], 6.0);
        assert!(brillant <= 6.0 * 1.00001, "{brillant}");
        let gagne = ecart(&apres, 36..60) / ecart(&avant, 36..60);
        assert!(gagne > 1.0 + 0.35 * force && gagne < 1.0 + 1.6 * force, "le détail à force {force} : x {gagne}");
    }
    // La même trame, claire ou sombre, gagne autant.
    let gagnes = [0.02f32, 0.2, 2.0, 20.0].map(|clair| {
        let avant: Vec<[f32; 4]> = decor().iter().map(|c| [c[0] * clair / 0.25, c[1] * clair / 0.25, c[2] * clair / 0.25, 1.0]).collect();
        ecart(&banc.apres_dlss(TAILLE, TAILLE, &avant, 0.4, None), 36..60) / ecart(&avant, 36..60)
    });
    assert!(gagnes[0] > 1.05 && gagnes[1] > 1.1 && gagnes[2] > 1.05, "{gagnes:?}");
    assert!(gagnes.iter().all(|g| (0.9999..1.7).contains(g)), "{gagnes:?}");
}

#[test]
fn les_valeurs_cassees_et_les_bords_ne_debordent_pas() {
    let mut banc = Banc::neuf();
    let mut avant = decor();
    let (nan, infini) = (f32::NAN, f32::INFINITY);
    avant[10 * LARGE + 40] = [nan, 0.25, 0.25, 0.5];
    avant[14 * LARGE + 40] = [infini, infini, infini, 0.5];
    avant[18 * LARGE + 40] = [-infini, -3.0, 0.25, 0.5];
    avant[22 * LARGE + 40] = [nan; 4];
    avant[26 * LARGE + 40] = [0.0, 0.0, 0.0, 0.5];
    // Le jeu n'a rempli que ce coin d'une image plus grande.
    let coin = [101, 37];
    let apres = banc.apres_dlss(TAILLE, coin, &avant, 1.0, None);
    for y in 0..HAUT {
        for x in 0..LARGE {
            let c = apres[y * LARGE + x];
            if x >= 101 || y >= 37 {
                assert_eq!(c, VIDE, "écrit hors du coin ({x}, {y})");
                continue;
            }
            assert!(c[..3].iter().all(|v| v.is_finite() && (0.0..=65_000.0 * 1.3).contains(v)), "({x}, {y}) : {c:?}");
        }
    }
    let ici = |y: usize| apres[y * LARGE + 40];
    assert_eq!(ici(26)[..3], [0.0; 3], "un point noir reste noir");
    assert_eq!([10, 14, 18, 26].map(|y| ici(y)[3]), [0.5; 4], "l'opacité ne change pas");
}

#[test]
fn ce_qui_file_est_moins_releve() {
    let mut banc = Banc::neuf();
    let avant = decor();
    let sans = ecart(&avant, 36..60);
    let gagne = |banc: &mut Banc, vecteurs: Option<&Vecteurs<'_>>| ecart(&banc.apres_dlss(TAILLE, TAILLE, &avant, 0.4, vecteurs), 36..60) - sans;
    let entier = gagne(&mut banc, None);
    // Des vecteurs deux fois plus petits que l'image, en part de l'écran, comme ceux du jeu ; `points` : la vitesse voulue à l'image.
    let demi = [TAILLE[0] / 2, TAILLE[1] / 2];
    for (points, reste) in [(0.0, 1.0), (7.9, 1.0), (28.0, 0.7), (48.0, 0.4), (4000.0, 0.4), (f32::NAN, 1.0)] {
        let un = [points / 2.0 / demi[0] as f32, 0.0f32];
        let texture = banc.image(demi, DXGI_FORMAT_R32G32_FLOAT, LISIBLE, &vec![un; (demi[0] * demi[1]) as usize]);
        let vecteurs = Vecteurs { texture: &texture, taille: demi, echelle: [demi[0] as f32, demi[1] as f32] };
        let part = gagne(&mut banc, Some(&vecteurs)) / entier;
        assert!((part - reste).abs() < 0.02, "à {points} points par image : {part}, voulu {reste}");
    }
    // Une texture d'une autre forme, ou plus petite que promis : comme sans vecteurs.
    let autre = banc.image(demi, DXGI_FORMAT_R8G8B8A8_UNORM, LISIBLE, &vec![[9u8; 4]; (demi[0] * demi[1]) as usize]);
    let deux = banc.image(demi, DXGI_FORMAT_R32G32_FLOAT, LISIBLE, &vec![[1.0f32; 2]; (demi[0] * demi[1]) as usize]);
    for (texture, taille, echelle) in [(&autre, demi, [1.0; 2]), (&deux, TAILLE, [1.0; 2]), (&deux, demi, [0.0; 2]), (&deux, demi, [f32::NAN; 2])] {
        assert!(Vecteurs { texture, taille, echelle }.vers(TAILLE).is_none());
    }
    assert!(Vecteurs { texture: &deux, taille: demi, echelle: [1.0, -1.0] }.vers(TAILLE).is_some());
}

#[test]
fn l_ecran_garde_ses_aplats_et_gagne_son_detail() {
    let mut banc = Banc::neuf();
    // Le même décor, tel que l'écran le montre.
    let montre = |v: f32| v.clamp(0.0, 1.0).powf(1.0 / 2.2);
    let avant: Vec<[f32; 3]> = decor().iter().map(|c| [montre(c[0]), montre(c[1]), montre(c[2])]).collect();
    let huit = |v: f32| (v * 255.0).round() as i32;
    let temoin = banc.a_l_ecran(TAILLE, &avant, 0.0);
    for (i, (apres, avant)) in temoin.iter().zip(&avant).enumerate() {
        assert!((0..3).all(|c| (i32::from(apres[c]) - huit(avant[c])).abs() <= 1) && apres[3] == 255, "à force 0, point {i} : {apres:?}, {avant:?}");
    }
    let vert = |image: &[[u8; 4]], x: usize, y: usize| i32::from(image[y * LARGE + x][1]);
    let etendue = |image: &[[u8; 4]]| {
        let v: Vec<i32> = (8..40).flat_map(|y| (36..60).map(move |x| (x, y))).map(|(x, y)| vert(image, x, y)).collect();
        v.iter().max().unwrap() - v.iter().min().unwrap()
    };
    for force in [0.4, 1.0] {
        let apres = banc.a_l_ecran(TAILLE, &avant, force);
        for y in 0..HAUT {
            for (colonnes, quoi) in [(0..30, "le ciel"), (66..78, "le mur sombre"), (85..94, "le mur clair"), (114..128, "la joue")] {
                for x in colonnes {
                    assert_eq!(apres[y * LARGE + x], temoin[y * LARGE + x], "{quoi} ({x}, {y}) à force {force}");
                }
            }
            for x in 65..95 {
                let v = vert(&apres, x, y);
                assert!(v >= vert(&temoin, 70, y) && v <= vert(&temoin, 90, y), "liseré ({x}, {y}) à force {force} : {v}");
            }
        }
        assert!(etendue(&apres) > etendue(&temoin), "le détail ne monte pas à force {force}");
    }
}

#[test]
fn l_image_reduite_se_refait_a_chaque_taille() {
    let banc = Banc::neuf();
    let forme = |i: &ID3D12Resource| {
        // SAFETY: une ressource vivante.
        let d = unsafe { i.GetDesc() };
        ([d.Width as u32, d.Height], d.Format)
    };
    let une = brouillon(&banc.device, [320, 180]).unwrap();
    assert_eq!(forme(&une), ([320, 180], BROUILLON));
    assert_eq!(brouillon(&banc.device, [320, 180]).unwrap().as_raw(), une.as_raw(), "gardée d'une image à l'autre");
    let autre = brouillon(&banc.device, [640, 360]).unwrap();
    assert_eq!(forme(&autre), ([640, 360], BROUILLON));
    // L'ancienne vit encore : la carte peut la lire.
    assert_eq!(BROUILLONS.lock().unwrap().vieux.iter().filter(|(_, i)| i.as_raw() == une.as_raw()).count(), 1);
    // Une fenêtre qu'on étire : quatre anciennes au plus, puis plus d'image à nous tant que la carte ne les a pas rendues.
    let faites = (0..10).filter(|&i| brouillon(&banc.device, [100 + i, 90]).is_some()).count();
    let mut gardees = BROUILLONS.lock().unwrap();
    assert_eq!((faites, gardees.vieux.len()), (ANCIENNES - 1, ANCIENNES));
    // Rien ne reste de la carte de l'essai.
    *gardees = Brouillons { taille: [0; 2], image: None, vieux: Vec::new() };
}
