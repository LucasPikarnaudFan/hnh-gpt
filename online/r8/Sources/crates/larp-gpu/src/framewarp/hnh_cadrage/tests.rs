//! Les essais de la caméra immédiate : le vrai programme sur la carte logicielle de Windows, comparé à une projection écrite à
//! part (avec des angles, sans aucune des matrices du calcul), puis ce qui décide de l'angle, sur une partie imitée.

use std::mem::ManuallyDrop;
use std::sync::{Mutex, MutexGuard};

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

use super::*;
use crate::framewarp::tests::test_view;
use crate::framewarp::{CameraTuning, ConsumedInput, PoseTracker};

const RGBA: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const LIEU: [f64; 3] = [4200.0, -3000.0, 23.0];
const MS: u64 = 1_000_000;

/// Des nombres au hasard, toujours les mêmes.
struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn entre(&mut self, bas: f64, haut: f64) -> f64 {
        bas + (haut - bas) * (self.suivant() >> 11) as f64 / (1u64 << 53) as f64
    }
}

// ---------------------------------------------------------------------------------------------------------
// La référence : des angles, aucune matrice
// ---------------------------------------------------------------------------------------------------------

/// La demi-image de `test_view`, en tangentes.
const DEMI: [f64; 2] = [1.0, 0.5625];

/// La droite, le haut et l'avant d'une caméra tournée de `lacet` vers la droite et de `tangage` vers le haut.
fn axes([lacet, tangage]: [f64; 2]) -> [[f64; 3]; 3] {
    let ((sl, cl), (st, ct)) = (lacet.sin_cos(), tangage.sin_cos());
    [[cl, -sl, 0.0], [-sl * st, -cl * st, ct], [sl * ct, cl * ct, st]]
}

/// La direction que montre un point de l'image (de -0,5 à 0,5, y vers le bas).
fn direction(angles: [f64; 2], s: [f64; 2]) -> [f64; 3] {
    let [droite, haut, avant] = axes(angles);
    let d = [0, 1, 2].map(|i| avant[i] + 2.0 * s[0] * DEMI[0] * droite[i] - 2.0 * s[1] * DEMI[1] * haut[i]);
    let n = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    d.map(|v| v / n)
}

/// Le point de l'image où une caméra voit cette direction.
fn vu(angles: [f64; 2], d: [f64; 3]) -> [f64; 2] {
    let [x, y, w] = axes(angles).map(|a| a[0] * d[0] + a[1] * d[1] + a[2] * d[2]);
    [0.5 * x / (w * DEMI[0]), -0.5 * y / (w * DEMI[1])]
}

fn en_part(taille: [u32; 2], x: usize, y: usize) -> [f64; 2] {
    [(x as f64 + 0.5) / f64::from(taille[0]) - 0.5, (y as f64 + 0.5) / f64::from(taille[1]) - 0.5]
}

/// Une scène peinte sur le ciel : sa couleur ne dépend que de la direction.
fn ciel(d: [f64; 3]) -> [f64; 4] {
    let v = |a: f64, b: f64, c: f64| 255.0 * (0.5 + 0.4 * (a * d[0] + b * d[2] + c).sin());
    [v(17.0, 0.0, 0.3), v(0.0, 17.0, 1.0), v(12.0, 12.0, 2.0), v(-12.0, 12.0, 0.7)]
}

/// Ce que voit une caméra de cette scène.
fn peinte(taille: [u32; 2], angles: [f64; 2]) -> Vec<[u8; 4]> {
    let [l, h] = taille.map(|n| n as usize);
    (0..h).flat_map(|y| (0..l).map(move |x| ciel(direction(angles, en_part(taille, x, y))).map(|v| v.round() as u8))).collect()
}

fn au_hasard(taille: [u32; 2], graine: u64) -> Vec<[u8; 4]> {
    let mut h = Hasard(graine);
    (0..taille[0] * taille[1]).map(|_| (h.suivant() >> 32).to_le_bytes()[..4].try_into().unwrap()).collect()
}

/// L'image lue entre ses points : la règle du programme, écrite autrement (le noyau par la distance, les bords repliés).
fn relire(points: &[[u8; 4]], taille: [u32; 2], g: [f64; 2]) -> [f64; 4] {
    let noyau = |x: f64| match x.abs() {
        x if x < 1.0 => 1.0 - 2.5 * x * x + 1.5 * x * x * x,
        x if x < 2.0 => 2.0 - 4.0 * x + 2.5 * x * x - 0.5 * x * x * x,
        _ => 0.0,
    };
    let replie = |i: i64, n: u32| {
        let n = i64::from(n);
        let i = i.rem_euclid(2 * n);
        (if i < n { i } else { 2 * n - 1 - i }) as usize
    };
    let b = g.map(|v| v.floor() as i64);
    let lu = |i: i64, j: i64| points[replie(j, taille[1]) * taille[0] as usize + replie(i, taille[0])].map(f64::from);
    let (mut somme, mut total) = ([0.0; 4], 0.0);
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1), (-1, 0), (-1, 1), (2, 0), (2, 1), (0, -1), (1, -1), (0, 2), (1, 2)] {
        let (i, j) = (b[0] + dx, b[1] + dy);
        let poids = noyau(g[0] - i as f64) * noyau(g[1] - j as f64);
        total += poids;
        for (s, v) in somme.iter_mut().zip(lu(i, j)) {
            *s += poids * v;
        }
    }
    let proches = [lu(b[0], b[1]), lu(b[0] + 1, b[1]), lu(b[0], b[1] + 1), lu(b[0] + 1, b[1] + 1)];
    [0, 1, 2, 3].map(|c| {
        let (bas, haut) = proches.iter().fold((f64::MAX, f64::MIN), |(b, h), v| (b.min(v[c]), h.max(v[c])));
        (somme[c] / total).clamp(bas, haut)
    })
}

// ---------------------------------------------------------------------------------------------------------
// Le banc : la carte logicielle de Windows
// ---------------------------------------------------------------------------------------------------------

struct Banc {
    programme: Programme,
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    /// En dernier : rendue quand tout le reste est détruit.
    _seul: MutexGuard<'static, ()>,
}

/// Un banc à la fois : la carte logicielle s'arrête net quand deux fils lui font traduire le même programme ensemble.
static CARTE: Mutex<()> = Mutex::new(());

impl Banc {
    fn neuf(tard: bool) -> Self {
        let seul = CARTE.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: des créations simples.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let programme = Programme::neuf(&device, tard).unwrap();
            Self { programme, file, fini, envois: 0, memoire, liste, device, _seul: seul }
        }
    }

    /// Envoie la liste, attend la carte, et rouvre la liste.
    fn envoyer(&mut self) {
        self.envois += 1;
        // SAFETY: la carte a fini avant que la mémoire de la liste soit reprise.
        unsafe {
            self.liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(self.liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois).unwrap();
            self.fini.SetEventOnCompletion(self.envois, Default::default()).unwrap();
            assert_eq!(self.fini.GetCompletedValue(), self.envois, "la carte logicielle a lâché");
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    fn image(&self, taille: [u32; 2], format: DXGI_FORMAT) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(taille[0]),
            Height: taille[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        self.creer(D3D12_HEAP_TYPE_DEFAULT, &desc, D3D12_RESOURCE_STATE_COMMON)
    }

    fn creer(&self, sorte: D3D12_HEAP_TYPE, desc: &D3D12_RESOURCE_DESC, etat: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
        let mut fait: Option<ID3D12Resource> = None;
        // SAFETY: une création simple.
        unsafe { self.device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, desc, etat, None, &mut fait).unwrap() };
        fait.unwrap()
    }

    /// Copie une image entière d'un tampon, ou vers un tampon ; l'image va de l'état commun à l'état commun.
    fn recopier(&mut self, image: &ID3D12Resource, monter: Option<&[u8]>, ligne: usize) -> Vec<u8> {
        let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        // SAFETY: une simple question.
        unsafe { self.device.GetCopyableFootprints(&image.GetDesc(), 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets)) };
        let (pas, hauteur) = (plan.Footprint.RowPitch as usize, plan.Footprint.Height as usize);
        let (sorte, etat) = if monter.is_some() {
            (D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ)
        } else {
            (D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST)
        };
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
        let tampon = self.creer(sorte, &desc, etat);
        let mut m = std::ptr::null_mut();
        // SAFETY: notre tampon, assez grand pour chaque ligne ; les ressources vivent jusqu'à la fin de l'envoi, attendu.
        unsafe {
            tampon.Map(0, None, Some(&mut m)).unwrap();
            if let Some(points) = monter {
                assert_eq!(points.len(), ligne * hauteur);
                for (y, l) in points.chunks(ligne).enumerate() {
                    std::ptr::copy_nonoverlapping(l.as_ptr(), m.cast::<u8>().add(y * pas), ligne);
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
            let copie = if monter.is_some() { D3D12_RESOURCE_STATE_COPY_DEST } else { D3D12_RESOURCE_STATE_COPY_SOURCE };
            self.liste.ResourceBarrier(&[transition(image, D3D12_RESOURCE_STATE_COMMON, copie)]);
            let (vers, de) = if monter.is_some() { (&a, &b) } else { (&b, &a) };
            self.liste.CopyTextureRegion(vers, 0, 0, 0, de, None);
            self.liste.ResourceBarrier(&[transition(image, copie, D3D12_RESOURCE_STATE_COMMON)]);
            ManuallyDrop::drop(&mut a.pResource);
            ManuallyDrop::drop(&mut b.pResource);
            self.envoyer();
            if monter.is_some() {
                return Vec::new();
            }
            (0..hauteur).flat_map(|y| std::slice::from_raw_parts(m.cast::<u8>().add(y * pas), ligne).to_vec()).collect()
        }
    }

    fn monter(&mut self, taille: [u32; 2], format: DXGI_FORMAT, points: &[u8]) -> ID3D12Resource {
        let image = self.image(taille, format);
        self.recopier(&image, Some(points), points.len() / taille[1] as usize);
        image
    }

    /// Écrit le calcul dans la liste, comme `record_warp` : l'image du jeu n'est que lue.
    fn ecrire(&mut self, source: &ID3D12Resource, sortie: &ID3D12Resource, taille: [u32; 2], e: &[Ecart; 2]) -> Option<Passage> {
        let commun = D3D12_RESOURCE_STATE_COMMON;
        // SAFETY: une liste ouverte, des images vivantes, rendues à l'état commun.
        unsafe {
            self.liste.ResourceBarrier(&[transition(source, commun, LU), transition(sortie, commun, ECRIT)]);
            let passage = self.programme.enregistrer(&self.device, &self.liste, source, sortie, taille, e);
            self.liste.ResourceBarrier(&[transition(source, LU, commun), transition(sortie, ECRIT, commun)]);
            passage
        }
    }

    /// Une image du jeu en RGBA8, tournée de `rendue` vers `visee`.
    fn tourner(&mut self, points: &[[u8; 4]], taille: [u32; 2], e: &[Ecart; 2]) -> Vec<[u8; 4]> {
        let source = self.monter(taille, RGBA, points.as_flattened());
        let sortie = self.image(taille, RGBA);
        let passage = self.ecrire(&source, &sortie, taille, e).expect("une place et un format connus");
        self.envoyer();
        drop(passage);
        self.lire(&sortie, taille)
    }

    fn lire(&mut self, image: &ID3D12Resource, taille: [u32; 2]) -> Vec<[u8; 4]> {
        self.recopier(image, None, taille[0] as usize * 4).as_chunks::<4>().0.to_vec()
    }

    /// Le champ du DLSS-G, relu : quatre nombres par point.
    fn lire_champ(&mut self, champ: &Field) -> Vec<[f64; 4]> {
        // SAFETY: une liste ouverte ; le champ est à son état de repos, et y revient plus bas.
        unsafe { self.liste.ResourceBarrier(&[transition(&champ.texture, super::super::field::REST, D3D12_RESOURCE_STATE_COMMON)]) };
        let octets = self.recopier(&champ.texture, None, champ.size[0] as usize * 8);
        // SAFETY: comme plus haut.
        unsafe { self.liste.ResourceBarrier(&[transition(&champ.texture, D3D12_RESOURCE_STATE_COMMON, super::super::field::REST)]) };
        octets.as_chunks::<8>().0.iter().map(|p| [0, 1, 2, 3].map(|i| demi(u16::from_le_bytes([p[2 * i], p[2 * i + 1]])))).collect()
    }
}

/// Un nombre à virgule sur seize bits.
fn demi(bits: u16) -> f64 {
    let signe = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let mantisse = f64::from(bits & 0x3ff);
    match i32::from((bits >> 10) & 31) {
        0 => signe * mantisse * 2f64.powi(-24),
        31 => panic!("valeur sans fin dans le champ : {bits:#06x}"),
        e => signe * (1024.0 + mantisse) * 2f64.powi(e - 25),
    }
}

/// Le plus grand écart et l'écart moyen entre une image rendue et ce que montre la scène à ces angles, sur les points dont la source
/// est dans l'image du jeu, rendue aux angles `depuis`.
fn ecart_a_la_scene(rendue: &[[u8; 4]], taille: [u32; 2], depuis: [f64; 2], angles: [f64; 2]) -> (f64, f64, usize) {
    let (mut pire, mut somme, mut points) = (0.0f64, 0.0, 0usize);
    for (n, point) in rendue.iter().enumerate() {
        let s = en_part(taille, n % taille[0] as usize, n / taille[0] as usize);
        let d = direction(angles, s);
        let de = vu(depuis, d);
        if [0, 1].iter().any(|&i| de[i].abs() > 0.5 - 2.5 / f64::from(taille[i])) {
            continue;
        }
        let attendu = ciel(d);
        for c in 0..4 {
            let e = (f64::from(point[c]) - attendu[c]).abs();
            pire = pire.max(e);
            somme += e;
        }
        points += 1;
    }
    (pire, somme / (4 * points) as f64, points)
}

// ---------------------------------------------------------------------------------------------------------
// Le calcul
// ---------------------------------------------------------------------------------------------------------

/// Les neuf nombres disent la même projection que des angles, partout dans l'image, dans les deux axes et dans les deux sens.
#[test]
fn la_projection_est_celle_d_une_camera_qui_tourne_sur_place() {
    let mut h = Hasard(0x9e37_79b9_7f4a_7c15);
    let mut pire = 0.0f64;
    for _ in 0..400 {
        let depuis = [h.entre(-3.1, 3.1), h.entre(-1.2, 1.2)];
        let tour = [h.entre(-0.14, 0.14), h.entre(-0.14, 0.14)];
        let angles = [depuis[0] + tour[0], depuis[1] + tour[1]];
        let rendue = test_view(LIEU, depuis[0], depuis[1]);
        let visee = orbit_view(&rendue, tour[0], tour[1], 0.0);
        let [aller, retour] = ecarts(&rendue, &visee).expect("deux vues du même œil");
        for _ in 0..50 {
            let s = [h.entre(-0.5, 0.5), h.entre(-0.5, 0.5)];
            let (la, ici) = (vu(depuis, direction(angles, s)), vu(angles, direction(depuis, s)));
            for i in 0..2 {
                pire = pire.max((aller.point(s)[i] - la[i]).abs()).max((retour.point(s)[i] - ici[i]).abs());
            }
        }
    }
    // Un millième de point sur 2560.
    assert!(pire < 4e-7, "{pire:e}");
    // Tourner à droite montre ce qui était à droite ; lever la vue, ce qui était plus haut (y vers le bas).
    let vue = test_view(LIEU, 0.4, -0.2);
    let [droite, _] = ecarts(&vue, &orbit_view(&vue, 0.03, 0.0, 0.0)).unwrap();
    let [haut, _] = ecarts(&vue, &orbit_view(&vue, 0.0, 0.03, 0.0)).unwrap();
    assert!(droite.point([0.0; 2])[0] > 0.01 && haut.point([0.0; 2])[1] < -0.02);
}

/// Un œil déplacé, un autre objectif ou un demi-tour : pas de rotation, plutôt qu'une fausse.
#[test]
fn deux_vues_qui_ne_se_tournent_pas_l_une_vers_l_autre_sont_refusees() {
    let vue = test_view(LIEU, 0.3, 0.1);
    assert_eq!(ecarts(&vue, &vue), Some([Ecart::default(); 2]));
    let mut ailleurs = orbit_view(&vue, 0.02, 0.0, 0.0);
    ailleurs.to_world[3][0] += 0.001;
    assert_eq!(ecarts(&vue, &ailleurs), None);
    let mut zoom = orbit_view(&vue, 0.02, 0.0, 0.0);
    zoom.to_clip[0][0] *= 1.1;
    assert_eq!(ecarts(&vue, &zoom), None);
    assert_eq!(ecarts(&vue, &orbit_view(&vue, 1.2, 0.0, 0.0)), None, "un coin passe derrière la caméra");
    let mut fausse = orbit_view(&vue, 0.02, 0.0, 0.0);
    fausse.from_world[0][0] = f64::NAN;
    assert_eq!(ecarts(&vue, &fausse), None);
}

/// Sans rotation, l'image rendue est celle du jeu, au bit, dans chaque format, par le programme simple comme par le tardif.
#[test]
fn sans_rotation_l_image_est_la_meme_au_bit() {
    let taille = [131, 67];
    let vue = test_view(LIEU, 0.7, -0.3);
    for tard in [false, true] {
        let mut banc = Banc::neuf(tard);
        for (format, octets) in [
            (RGBA, 4),
            (DXGI_FORMAT_B8G8R8A8_UNORM, 4),
            (DXGI_FORMAT_R10G10B10A2_UNORM, 4),
            (DXGI_FORMAT_R16G16B16A16_FLOAT, 8),
        ] {
            let mut h = Hasard(77);
            let mut points: Vec<u8> = (0..taille[0] as usize * taille[1] as usize * octets).map(|_| (h.suivant() >> 40) as u8).collect();
            if octets == 8 {
                // Des nombres à virgule finis, et pas de zéro négatif.
                for v in points.as_chunks_mut::<2>().0 {
                    *v = ((u16::from_le_bytes(*v) & 0x83ff) | (((h.suivant() >> 50) as u16 % 30 + 1) << 10)).to_le_bytes();
                }
            }
            let source = banc.monter(taille, format, &points);
            // Une rotation nulle, puis la même vue refaite par le calcul de l'orbite : au dernier chiffre près, que l'écran ne montre pas.
            for refaite in [visee(&vue, [0.0; 2]), orbit_view(&vue, 0.0, 0.0, 0.0)].iter().take(if octets == 4 { 2 } else { 1 }) {
                let sortie = banc.image(taille, format);
                let e = ecarts(&vue, refaite).unwrap();
                let passage = banc.ecrire(&source, &sortie, taille, &e).unwrap();
                banc.envoyer();
                drop(passage);
                assert!(banc.recopier(&sortie, None, taille[0] as usize * octets) == points, "{format:?}, tard {tard}");
            }
        }
    }
}

/// L'image tournée est celle que la caméra aurait vue : de la bonne taille et dans le bon sens, dans les deux axes. Avec le signe
/// inversé exprès, le même essai échoue.
#[test]
fn l_image_tournee_est_celle_que_la_camera_aurait_vue() {
    let (taille, depuis) = ([320, 180], [0.15, 0.08]);
    let points = peinte(taille, depuis);
    let rendue = test_view(LIEU, depuis[0], depuis[1]);
    for tard in [false, true] {
        let mut banc = Banc::neuf(tard);
        for tour in [[0.052, 0.0], [-0.052, 0.0], [0.0, 0.052], [0.0, -0.052], [0.03, -0.04], [-0.011, 0.006]] {
            let angles = [depuis[0] + tour[0], depuis[1] + tour[1]];
            let image = banc.tourner(&points, taille, &ecarts(&rendue, &orbit_view(&rendue, tour[0], tour[1], 0.0)).unwrap());
            let (pire, moyen, vus) = ecart_a_la_scene(&image, taille, depuis, angles);
            assert!(pire <= 2.0 && moyen < 0.6 && vus > 45_000, "{tour:?} : pire {pire:.2}, moyen {moyen:.2}, {vus} points");
            // Le signe inversé exprès : l'essai le voit.
            let envers = banc.tourner(&points, taille, &ecarts(&rendue, &orbit_view(&rendue, -tour[0], -tour[1], 0.0)).unwrap());
            let (pire_envers, moyen_envers, _) = ecart_a_la_scene(&envers, taille, depuis, angles);
            assert!(pire_envers > 20.0 && moyen_envers > 5.0, "{tour:?} à l'envers : {pire_envers:.1}, {moyen_envers:.1}");
        }
    }
}

/// Au bord, ce que le jeu n'a pas dessiné est rempli en miroir ; ailleurs, l'image est lue avec le filtre net. Chaque point, bords
/// et coins compris, contre la même règle écrite au processeur, sur du bruit (le pire cas pour un filtre).
#[test]
fn les_bords_sont_remplis_en_miroir_et_chaque_point_suit_la_regle() {
    let (taille, depuis) = ([200, 113], [0.0, 0.0]);
    let points = au_hasard(taille, 0x5151);
    let rendue = test_view(LIEU, 0.0, 0.0);
    let mut banc = Banc::neuf(false);
    for tour in [[0.07, 0.0], [-0.07, 0.05], [0.04, -0.07]] {
        let image = banc.tourner(&points, taille, &ecarts(&rendue, &orbit_view(&rendue, tour[0], tour[1], 0.0)).unwrap());
        let mut dehors = 0;
        for (n, point) in image.iter().enumerate() {
            let s = en_part(taille, n % 200, n / 200);
            let de = vu(depuis, direction(tour, s));
            let g = [0, 1].map(|i| (de[i] + 0.5) * f64::from(taille[i]) - 0.5);
            dehors += usize::from(de.iter().any(|v| v.abs() > 0.5));
            let attendu = relire(&points, taille, g);
            for c in 0..4 {
                assert!((f64::from(point[c]) - attendu[c]).abs() <= 1.0, "point {n} ({g:?}) : {point:?}, attendu {attendu:?}");
            }
        }
        assert!(dehors > 700, "{dehors} points de bord");
    }
}

/// L'image du joueur : 2560 x 1440, R8G8B8A8, trois degrés dans les deux axes.
#[test]
fn a_la_taille_de_l_image_du_joueur() {
    let (taille, depuis, tour) = ([2560, 1440], [-0.4, 0.2], [0.046, -0.024]);
    let points = peinte(taille, depuis);
    let rendue = test_view(LIEU, depuis[0], depuis[1]);
    let mut banc = Banc::neuf(false);
    let image = banc.tourner(&points, taille, &ecarts(&rendue, &orbit_view(&rendue, tour[0], tour[1], 0.0)).unwrap());
    let (pire, moyen, vus) = ecart_a_la_scene(&image, taille, depuis, [depuis[0] + tour[0], depuis[1] + tour[1]]);
    assert!(pire <= 2.0 && moyen < 0.6 && vus > 3_300_000, "pire {pire:.2}, moyen {moyen:.2}, {vus} points");
}

/// Un motif fin (quatre points de large) posé juste entre deux points, le pire cas : le programme en garde 88 %, un filtre simple 71 %.
/// Et une marche franche ne laisse pas de liseré.
#[test]
fn l_image_reste_nette_et_sans_lisere() {
    let taille = [256, 32];
    let entre_deux = |d: f32| [Ecart([[0.0; 4], [0.0; 4], [d / taille[0] as f32, 0.0, 0.0, 0.0]]); 2];
    let motif = |x: f64| 127.5 + 100.0 * (x * std::f64::consts::FRAC_PI_2 + 0.4).sin();
    let points: Vec<[u8; 4]> = (0..32 * 256).map(|n| [motif(f64::from(n % 256)).round() as u8; 4]).collect();
    let mut banc = Banc::neuf(false);
    let image = banc.tourner(&points, taille, &entre_deux(0.5));
    // La part du motif qui reste, sur sa propre fréquence.
    let (mut s, mut c) = (0.0, 0.0);
    for x in 8..248 {
        let v = f64::from(image[16 * 256 + x][0]) - 127.5;
        let a = (x as f64 + 0.5) * std::f64::consts::FRAC_PI_2;
        s += v * a.sin();
        c += v * a.cos();
    }
    let garde = 2.0 * f64::hypot(s, c) / 240.0 / 100.0;
    assert!((0.84..=0.92).contains(&garde), "{garde:.3}");
    let marche: Vec<[u8; 4]> = (0..32 * 256).map(|n| [if n % 256 < 128 { 40 } else { 200 }; 4]).collect();
    for d in [0.25, 0.5, 0.75] {
        assert!(banc.tourner(&marche, taille, &entre_deux(d)).iter().all(|p| (40..=200).contains(&p[0])), "{d}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// La rotation prise par la carte, et le champ du DLSS-G
// ---------------------------------------------------------------------------------------------------------

/// Une image prévue : la souris en (100, 50), l'image tournée de `tour`.
fn prevue(tour: [f64; 2]) -> Prediction {
    Prediction {
        turn: tour,
        raw: tour,
        but: tour,
        souris_seule: tour,
        duree: 0.045,
        echelle: [1e-4, -1e-4],
        souris: (100, 50),
        limite: 0.07,
        souris_sert: true,
        ..Default::default()
    }
}

/// Le champ donné au DLSS-G est notre déplacement, au point près : celui d'origine quand la liste décide, le nôtre quand la carte
/// décide. Et une rotation venue après l'écriture de la liste est bien celle de l'image et celle du champ.
#[test]
fn la_rotation_prise_par_la_carte_est_la_derniere_et_le_champ_dit_la_meme() {
    let (taille, depuis, avant) = ([320, 180], [0.2, 0.1], [0.01, 0.004]);
    let points = peinte(taille, depuis);
    let rendue = test_view(LIEU, depuis[0], depuis[1]);
    let e = ecarts(&rendue, &orbit_view(&rendue, avant[0], avant[1], 0.0)).unwrap();
    let mut banc = Banc::neuf(true);
    let source = banc.monter(taille, RGBA, points.as_flattened());
    let mut place = None;
    Field::ensure(&mut place, &banc.device, taille).unwrap();
    let champ = place.unwrap();
    let now = 5_000 * MS;
    // (comptes de souris venus après, rotation attendue)
    for (plus, apres) in [((0, 0), avant), ((200, -100), [0.03, 0.014]), ((-300, 0), [-0.02, 0.004])] {
        let sortie = banc.image(taille, RGBA);
        let mut passage = banc.ecrire(&source, &sortie, taille, &e).unwrap();
        assert!(passage.champ(&banc.device, &banc.liste, &champ));
        let mut attente = Attente::neuve(&rendue, &prevue(avant), now, &mut passage).unwrap();
        // La liste est écrite, la carte ne l'a pas encore reçue : la souris bouge.
        assert!(attente.suivre((100 + plus.0 / 2, 50 + plus.1 / 2), now + MS));
        assert!(attente.suivre((9_000, 9_000), now + MS + 1_000), "trop tôt après la précédente : gardée pour la suivante");
        assert!(attente.suivre((100 + plus.0, 50 + plus.1), now + 2 * MS));
        banc.envoyer();
        let image = banc.lire(&sortie, taille);
        let angles = [depuis[0] + apres[0], depuis[1] + apres[1]];
        let (pire, moyen, _) = ecart_a_la_scene(&image, taille, depuis, angles);
        assert!(pire <= 2.0 && moyen < 0.6, "{plus:?} : pire {pire:.2}, moyen {moyen:.2}");
        for (n, lu) in banc.lire_champ(&champ).iter().enumerate() {
            let s = en_part(champ.size, n % champ.size[0] as usize, n / champ.size[0] as usize);
            let (vers, retour) = (vu(depuis, direction(angles, s)), vu(angles, direction(depuis, s)));
            for (i, attendu) in [vers[0] - s[0], vers[1] - s[1], retour[0] - s[0], retour[1] - s[1]].iter().enumerate() {
                assert!((lu[i] - attendu).abs() <= 1e-6 + attendu.abs() / 1000.0, "{plus:?}, point {n}, {i} : {} au lieu de {attendu}", lu[i]);
            }
        }
        // La carte a fini : la place est rendue, et la souris n'y écrit plus.
        drop(passage);
        assert!(!attente.suivre((1_000, 1_000), now + 4 * MS));
    }
}

/// Quand la liste décide, le champ d'origine ([`Field::record`]) est lui aussi le déplacement de l'image.
#[test]
fn le_champ_d_origine_dit_notre_deplacement() {
    let mut banc = Banc::neuf(false);
    let rendue = test_view(LIEU, -0.6, 0.3);
    let visee = orbit_view(&rendue, -0.05, 0.02, 0.0);
    let [aller, retour] = ecarts(&rendue, &visee).unwrap();
    let mut place = None;
    Field::ensure(&mut place, &banc.device, [2560, 1440]).unwrap();
    let champ = place.unwrap();
    assert!(champ.record(&banc.liste, &rendue, &visee, [1.0 / 2560.0, -1.0 / 1440.0]));
    let sortie = banc.image([64, 64], RGBA);
    let source = banc.image([64, 64], RGBA);
    assert!(!banc.ecrire(&source, &sortie, [64, 64], &[aller, retour]).unwrap().champ(&banc.device, &banc.liste, &champ), "rien à dire de plus");
    let lu = banc.lire_champ(&champ);
    assert_eq!(champ.size, [1280, 720]);
    for (n, lu) in lu.iter().enumerate() {
        let s = en_part(champ.size, n % 1280, n / 1280);
        let (a, b) = (aller.point(s), retour.point(s));
        for (i, attendu) in [a[0] - s[0], a[1] - s[1], b[0] - s[0], b[1] - s[1]].iter().enumerate() {
            assert!((lu[i] - attendu).abs() <= 1e-6 + attendu.abs() / 1000.0, "point {n}, {i} : {} au lieu de {attendu}", lu[i]);
        }
    }
}

/// Huit listes en route au plus, et seulement les images que le programme sait lire : sinon rien n'est écrit.
#[test]
fn sans_place_ou_sans_format_connu_l_image_reste_celle_du_jeu() {
    let mut banc = Banc::neuf(true);
    let (taille, e) = ([64, 64], [Ecart::default(); 2]);
    let (source, sortie) = (banc.image(taille, RGBA), banc.image(taille, RGBA));
    let mut tenus: Vec<_> = (0..PLACES).map(|_| banc.ecrire(&source, &sortie, taille, &e).unwrap()).collect();
    assert!(banc.ecrire(&source, &sortie, taille, &e).is_none());
    // La souris qui écrit encore dans une place l'empêche d'être donnée, même la liste finie.
    let attente = Attente::neuve(&test_view(LIEU, 0.0, 0.0), &prevue([0.0; 2]), 0, &mut tenus[0]).unwrap();
    banc.envoyer();
    drop(tenus.remove(0));
    assert!(banc.ecrire(&source, &sortie, taille, &e).is_none());
    drop(attente);
    assert!(banc.ecrire(&source, &sortie, taille, &e).is_some());
    banc.envoyer();
    drop(tenus);
    // SAFETY: une simple question.
    let bonne = unsafe { source.GetDesc() };
    assert_eq!(format_commun(&bonne, &bonne, taille), Some(RGBA));
    let sans_type = D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R8G8B8A8_TYPELESS, ..bonne };
    assert_eq!(format_commun(&sans_type, &bonne, taille), Some(RGBA));
    for autre in [
        D3D12_RESOURCE_DESC { Width: 65, ..bonne },
        D3D12_RESOURCE_DESC { MipLevels: 2, ..bonne },
        D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, ..bonne },
        D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R16G16B16A16_FLOAT, ..bonne },
        D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE, ..bonne },
        D3D12_RESOURCE_DESC { SampleDesc: DXGI_SAMPLE_DESC { Count: 4, Quality: 0 }, ..bonne },
    ] {
        assert_eq!(format_commun(&autre, &bonne, taille), None);
    }
    assert_eq!(format_commun(&bonne, &D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..bonne }, taille), None);
}

// ---------------------------------------------------------------------------------------------------------
// Ce qui décide de l'angle
// ---------------------------------------------------------------------------------------------------------

/// Ce qu'un compte de souris tourne, en radians (0,03 degré).
const PAR_COMPTE: f64 = 5.2e-4;

/// Une partie imitée, à 30 images par seconde : le jeu prend la souris toutes les 33 ms, sa caméra la suit au compte près, et la
/// liste de l'image est écrite 45 ms plus tard, quand le tour suivant a déjà repris la souris.
struct Partie {
    t: PoseTracker,
    ms: u64,
    /// Les vues des tours pas encore dessinés, avec leur numéro et leur heure.
    vues: std::collections::VecDeque<(u64, u64, View)>,
    tour: u64,
    apparier: bool,
    /// Le reste d'un compte.
    reste: f64,
    lieu: [f64; 3],
}

impl Partie {
    fn neuve(apparier: bool) -> Self {
        let mut t = PoseTracker::new(CameraTuning::parse(None, None));
        t.a_nous = true;
        Self { t, ms: 1_000, vues: Default::default(), tour: 0, apparier, reste: 0.0, lieu: LIEU }
    }

    /// Joue `images` images à cette vitesse de rotation (degrés par seconde vers la droite) ; pour chacune, ce qui a été décidé et ce
    /// que la souris a vraiment tourné depuis la caméra de l'image, en degrés.
    fn jouer(&mut self, images: usize, vitesse: f64, coupure: bool) -> Vec<(Prediction, f64)> {
        let mut faites = Vec::new();
        while faites.len() < images {
            self.ms += 1;
            let now = self.ms * MS;
            self.reste += vitesse.to_radians() * 1e-3 / PAR_COMPTE;
            let comptes = self.reste.trunc();
            self.reste -= comptes;
            if comptes != 0.0 {
                let (x, y) = self.t.live_mouse;
                self.t.push_mouse(now, x + comptes as i64, y);
            }
            if self.ms.is_multiple_of(33) {
                self.tour += 1;
                self.t.consumed.scale = [PAR_COMPTE, -PAR_COMPTE];
                self.t.consume_mouse(now);
                let ConsumedInput { mouse_ts, mouse_x, mouse_y, scale, .. } = self.t.consumed;
                self.t.prises.noter(Prise { tour: self.tour, mouse_ts, mouse_x, mouse_y, scale });
                self.vues.push_back((self.tour, self.ms, test_view(self.lieu, mouse_x as f64 * PAR_COMPTE + 1e-9, 0.0)));
            }
            if let Some(&(tour, prise, vue)) = self.vues.front().filter(|v| v.1 + 45 == self.ms) {
                self.vues.pop_front();
                let mut c = ConsumedInput { first: true, frame_ns: now - 4 * MS, ..self.t.consumed };
                let sienne = self.t.prises.de(tour, now).unwrap();
                assert_eq!(sienne.mouse_ts, prise * MS);
                if self.apparier {
                    (c.mouse_ts, c.mouse_x) = (sienne.mouse_ts, sienne.mouse_x);
                }
                let p = self.t.predict(&vue, c, now, 0, coupure);
                faites.push((p, (self.t.live_mouse.0 - sienne.mouse_x) as f64 * PAR_COMPTE.to_degrees()));
            }
        }
        faites
    }
}

/// À vitesse tranquille, l'image rattrape tout ce que la souris a fait depuis, dans le bon sens. Sans retrouver la prise de son
/// propre tour, elle n'en rattraperait qu'un quart.
#[test]
fn l_image_rattrape_ce_que_la_souris_a_fait_depuis() {
    let mut bien = Partie::neuve(true);
    bien.jouer(30, 25.0, false);
    for (p, vrai) in bien.jouer(20, 25.0, false) {
        let fait = p.turn[0].to_degrees();
        assert!(p.trusted && p.souris_sert && vrai > 1.0 && (fait - vrai).abs() < 0.12 * vrai, "{fait:.2} au lieu de {vrai:.2}");
        assert_eq!(p.turn[1], 0.0);
        assert!((p.age_image_ms - 45.0).abs() < 0.01, "{}", p.age_image_ms);
    }
    let envers = bien.jouer(40, -25.0, false);
    assert!(envers[30..].iter().all(|(p, vrai)| p.turn[0] < 0.0 && *vrai < 0.0));
    let mut mal = Partie::neuve(false);
    mal.jouer(30, 25.0, false);
    for (p, vrai) in mal.jouer(20, 25.0, false) {
        assert!(p.turn[0].to_degrees() < 0.45 * vrai, "{:.2} pour {vrai:.2}", p.turn[0].to_degrees());
    }
}

/// Un geste trop vif : l'image tourne jusqu'à la borne et y reste, sans saut ; la souris arrêtée, elle revient en deux images.
#[test]
fn la_borne_se_rejoint_en_douceur_et_se_quitte_de_meme() {
    let mut partie = Partie::neuve(true);
    partie.jouer(30, 25.0, false);
    let vif = partie.jouer(20, 200.0, false);
    let borne = limite(f64::from(f32::from_bits(crate::framewarp::MAX_DEG_BITS.load(Relaxed))), true, false, 1.0).to_degrees();
    for (p, vrai) in &vif[4..] {
        let fait = p.turn[0].to_degrees();
        assert!(*vrai > 8.0 && fait > 0.9 * borne && fait < borne, "{fait:.2} pour une borne de {borne:.2}");
    }
    let pas = |v: &[(Prediction, f64)]| v.windows(2).map(|w| (w[1].0.turn[0] - w[0].0.turn[0]).abs().to_degrees()).fold(0.0, f64::max);
    assert!(pas(&vif[6..]) < 0.02, "{:.3}", pas(&vif[6..]));
    let arret = partie.jouer(8, 0.0, false);
    assert!(arret[5..].iter().all(|(p, _)| p.turn[0].abs().to_degrees() < 0.05), "{:?}", arret.iter().map(|a| a.0.turn[0].to_degrees()).collect::<Vec<_>>());
}

/// Coupure de caméra, cinématique, menu, œil déplacé d'un coup : rien ne tourne.
#[test]
fn une_coupure_ne_fait_rien_tourner() {
    let mut partie = Partie::neuve(true);
    partie.jouer(30, 25.0, false);
    // `record_warp` le demande pour une coupure dite par le jeu, un menu, une cinématique ou un verrou de la vue.
    for (p, _) in partie.jouer(5, 25.0, true) {
        assert_eq!((p.turn, p.raw, p.souris_sert), ([0.0; 2], [0.0; 2], false));
    }
    partie.jouer(30, 25.0, false);
    partie.lieu = [LIEU[0] + 40.0, LIEU[1], LIEU[2]];
    let saut = partie.jouer(3, 25.0, false);
    assert!(saut.iter().any(|(p, _)| p.turn == [0.0; 2] && !p.souris_sert));
}

/// La prise tardive suit la règle de l'image : mêmes comptes, même angle ; bornée ; et rien pour un geste trop lent pour se voir.
#[test]
fn la_prise_tardive_suit_la_meme_regle() {
    let mut banc = Banc::neuf(true);
    let (taille, vue) = ([64, 64], test_view(LIEU, 0.0, 0.0));
    let (source, sortie) = (banc.image(taille, RGBA), banc.image(taille, RGBA));
    let mut attente = |p: &Prediction| {
        let mut passage = banc.ecrire(&source, &sortie, taille, &[Ecart::default(); 2]).unwrap();
        let attente = Attente::neuve(&vue, p, 0, &mut passage).unwrap();
        banc.envoyer();
        attente
    };
    let a = attente(&prevue([0.01, 0.0]));
    let [x, y] = a.tour((100, 50), 0);
    assert!((x - 0.01).abs() < 1e-15 && y == 0.0, "aucun compte de plus : celle de la liste ({x} {y})");
    let [x, y] = a.tour((200, 150), 5 * MS);
    assert!((x - 0.02).abs() < 1e-12 && (y + 0.01).abs() < 1e-12, "{x} {y}");
    let [x, _] = a.tour((100_000, 50), 5 * MS);
    assert!(x < 0.07 && x > 0.068, "jamais plus que la borne : {x}");
    // Arrêtée quand la liste est écrite, elle part juste après : suivie.
    let arretee = attente(&prevue([0.0; 2]));
    assert!((arretee.tour((160, 50), 10 * MS)[0] - 0.006).abs() < 1e-9);
    // Un compte en 55 ms (un dixième de degré par seconde) : rien, comme pour l'image.
    assert_eq!(arretee.tour((101, 50), 10 * MS), [0.0; 2]);
    // La liste avait déjà adouci sa rotation : la suite part de ce qui est appliqué.
    let adoucie = attente(&Prediction { turn: [0.008, 0.0], ..prevue([0.01, 0.0]) });
    assert!((adoucie.tour((200, 50), MS)[0] - 0.018).abs() < 1e-12);
}

/// Chaque image retrouve la souris de son propre tour.
#[test]
fn une_image_retrouve_la_prise_de_son_tour() {
    let prise = |tour: u64, ms: u64| Prise { tour, mouse_ts: ms * MS, mouse_x: tour as i64 * 10, mouse_y: 0, scale: [1e-4; 2] };
    let mut prises = Prises::default();
    assert_eq!(prises.de(3, 100 * MS), None);
    for tour in 1..=20 {
        prises.noter(prise(tour, 33 * tour));
    }
    let now = 33 * 20 * MS + 12 * MS;
    assert_eq!(prises.de(19, now), Some(prise(19, 33 * 19)), "le tour 20 a déjà repris la souris");
    assert_eq!(prises.de(20, now), Some(prise(20, 33 * 20)));
    assert_eq!(prises.de(0, now), None, "Reflex éteint : la dernière prise, comme avant");
    assert_eq!(prises.de(12, now), None, "trop vieille, et plus gardée");
    // Deux prises dans un tour : la dernière. Un tour sans prise (menu) : celle d'avant.
    prises.noter(prise(22, 33 * 22));
    prises.noter(Prise { mouse_x: 7, ..prise(22, 33 * 22 + 1) });
    assert_eq!(prises.de(22, 33 * 23 * MS).unwrap().mouse_x, 7);
    assert_eq!(prises.de(21, 33 * 23 * MS), Some(prise(20, 33 * 20)));
    prises.oublier();
    assert_eq!(prises.de(22, 33 * 23 * MS), None);
}

/// La borne : quatre degrés à la première personne, un peu moins à pied, la moitié en véhicule, et le zoom la réduit.
#[test]
fn la_borne_depend_de_la_vue_et_non_de_la_cadence() {
    let deg = |premiere, vehicule, fov| limite(f64::from(PORTEE), premiere, vehicule, fov).to_degrees();
    assert!((deg(true, false, 0.95) - 4.0).abs() < 1e-6 && (deg(true, false, 1.4) - 4.0).abs() < 1e-6);
    assert!((deg(false, false, 0.95) - 3.4).abs() < 1e-6);
    assert!((deg(false, true, 0.95) - 2.0).abs() < 1e-6);
    assert!((deg(false, false, 50f64.to_radians()) - 3.12).abs() < 0.01);
    assert!(deg(true, false, 0.4) < 1.7 && deg(true, false, 0.01) > 1.0);
}

// ---------------------------------------------------------------------------------------------------------
// Ce qui se dit
// ---------------------------------------------------------------------------------------------------------

#[test]
fn les_phrases_tiennent_et_ne_parlent_pas_du_fichier_absent() {
    for phrase in PHRASES {
        assert!(phrase.chars().count() <= 74, "{phrase}");
        assert!(!phrase.contains("Reflex") && !phrase.contains(".dll"), "{phrase}");
    }
    assert_eq!(phrase(WarpState::Active, true), PHRASES[1]);
    assert_eq!(phrase(WarpState::BlockedByFg, true), PHRASES[3]);
    assert_eq!(phrase(WarpState::BlockedByFg, false), PHRASES[4]);
    let toutes: std::collections::HashSet<_> = (0..9).map(|v| phrase(WarpState::from_u8(v), true)).collect();
    assert_eq!(toutes.len(), 8, "le fichier absent n'existe pas ici : il se dit comme un refus de la carte");
}

/// Sans l'interrupteur, rien n'est à nous : ni la borne, ni les états, ni la prise des images en 4K.
#[test]
fn sans_l_interrupteur_rien_ne_change() {
    assert!(!voulu() && !tard() && !crate::framewarp::a_nous());
    assert_eq!(repos(), D3D12_RESOURCE_STATE_COPY_SOURCE);
    assert!(interface_a_part(true, [3840, 2160]));
    assert_eq!(crate::framewarp::default_reach(), 1.9);
    let t = PoseTracker::new(CameraTuning::parse(None, None));
    assert!(!t.a_nous && !t.tard);
    // Avec lui : seule une sortie 3840x2160 sans plan d'interface garde l'image du jeu.
    assert!(dans_l_image(true, [3840, 2160]));
    assert!(!dans_l_image(false, [3840, 2160]) && !dans_l_image(true, [2560, 1440]));
}

#[test]
fn avec_les_images_ajoutees_il_faut_le_demander() {
    use super::super::switch;
    // Le chemin de NVIDIA : allumé si rien ne le coupe, comme avant.
    assert!(switch(None, generation_d_office(false)));
    assert!(!switch(Some("0"), generation_d_office(false)));
    // Le nôtre : coupé tant que personne ne le demande.
    assert!(!switch(None, generation_d_office(true)));
    assert!(switch(Some("1"), generation_d_office(true)));
}

#[test]
fn le_journal_dit_dix_secondes_d_images() {
    let mut journal = Journal::default();
    let debut = Instant::now();
    for n in 0..300u64 {
        // Une image sur dix demande plus que la borne.
        let (applique, voulu) = if n % 10 == 0 { (3.2, 6.4) } else { (1.0, 1.0) };
        assert_eq!(journal.noter([applique, voulu, 45.0, 0.5], debut + Duration::from_millis(33 * n)), None);
    }
    let r = journal.noter([1.0, 1.0, 45.0, 0.5], debut + Duration::from_secs(10)).unwrap();
    assert_eq!((r.images, r.angle_median, r.angle_max, r.avant, r.apres, r.dernier_moment), (301, 1.0, 3.2, 45.0, 0.0, 0.5));
    assert!((r.bornees - 9.97).abs() < 0.05, "{}", r.bornees);
    assert_eq!(journal.noter([1.0; 4], debut + Duration::from_secs(12)), None, "repart de zéro");
}
