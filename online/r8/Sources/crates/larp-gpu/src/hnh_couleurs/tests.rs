//! Les essais des couleurs : la règle au processeur, puis le vrai programme sur la carte logicielle de Windows, comparé point
//! par point à la règle. La vraie carte et son pilote : seulement dans deux essais mis à part, un pour la justesse, un banc.

use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::sync::MutexGuard;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

use super::passe::Releve;
use super::regle::{Constantes, Mesure, etalonner, etalonner_parmi, oklab, vers_ecran, vers_lumiere};
use super::*;
use crate::host::transition;
use essais_ambiance::{MIDI, sous, un};

mod essais_ambiance;

const RGBA: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
/// Le style Réaliste, le seul à avoir son programme.
const REALISTE: &Style = &STYLES[3];
/// Une nuit : les lampes y rayonnent en entier.
const NUIT: Mesure = Mesure { voile: 0.0, moyenne: 0.2, haut: 0.6 };

/// Des scènes de toutes sortes : sans voile, voilées, sombres, claires, avec ou sans blanc.
fn scenes() -> Vec<Mesure> {
    let mut toutes = Vec::new();
    for voile in [0.0, 0.0005, 0.0012, 0.003, 0.006, 0.011, 0.05] {
        for moyenne in [0.1, 0.36, 0.48, 0.60, 0.9] {
            for haut in [0.5, 0.97, 1.0] {
                toutes.push(Mesure { voile, moyenne, haut });
            }
        }
    }
    toutes
}

/// Le réglage d'un style pour une scène, à force entière, sans bruit.
fn plein(style: &Style, scene: Mesure) -> Constantes {
    style.constantes(1.0, 0.0, scene, [0; 2], 0, 0.0)
}

fn point(rvb: [u8; 3]) -> [f32; 3] {
    rvb.map(|v| f32::from(v) / 255.0)
}

fn ecart(v: [f32; 3]) -> f32 {
    v[0].max(v[1]).max(v[2]) - v[0].min(v[1]).min(v[2])
}

/// La clarté, la saturation et la teinte (degrés) d'un point de l'image, comme l'œil les voit.
fn vue(e: [f32; 3]) -> [f32; 3] {
    let [clarte, a, b] = oklab(e.map(vers_lumiere));
    [clarte, a.hypot(b) / clarte.max(1e-6), b.atan2(a).to_degrees()]
}

#[test]
fn le_noir_et_le_blanc_ne_bougent_pas() {
    for style in &STYLES {
        for scene in scenes() {
            let c = plein(style, scene);
            for v in [0.0, 1.0] {
                let sorti = etalonner([v; 3], &c).map(|s| (s * 255.0).round() as u8);
                assert_eq!(sorti, [(v * 255.0) as u8; 3], "{} {scene:?}", style.nom);
            }
        }
    }
}

#[test]
fn un_gris_reste_un_gris() {
    let mut plus = [0.0f32; 4];
    for (k, style) in STYLES.iter().enumerate() {
        for scene in scenes() {
            let c = plein(style, scene);
            for v in 0..=255u8 {
                plus[k] = plus[k].max(ecart(etalonner(point([v; 3]), &c)));
            }
        }
    }
    println!("écart entre les canaux d'un gris : {plus:?}");
    // `cinema` teinte exprès les ombres et les lumières, de peu.
    assert!(plus[0] < 1e-4 && plus[1] < 1e-4 && plus[2] < 0.075 && plus[3] < 1e-4, "{plus:?}");
}

#[test]
fn les_courbes_montent() {
    for style in &STYLES {
        for scene in scenes() {
            let c = plein(style, scene);
            // Les gris, puis douze teintes du noir à leur plus vif.
            for teinte in 0..13 {
                let angle = (teinte as f32 * 30.0).to_radians();
                let sens = [0.0f32, 120.0, 240.0].map(|d| if teinte == 12 { 1.0 } else { 0.5 + 0.5 * (angle - d.to_radians()).cos() });
                let mut avant = -1.0;
                for i in 0..=1023 {
                    let lumiere = vers_lumiere(i as f32 / 1023.0);
                    let clarte = vue(etalonner(sens.map(|s| vers_ecran(s * lumiere)), &c))[0];
                    assert!(clarte > avant - 2e-4, "{} {scene:?} teinte {teinte} à {i} : {avant} puis {clarte}", style.nom);
                    avant = clarte;
                }
            }
        }
    }
}

/// Le relief du style Réaliste grossit de petits écarts : entre les mêmes voisins, et près d'une lampe, un point plus clair
/// reste plus clair.
#[test]
fn les_courbes_montent_aussi_entre_des_voisins() {
    for scene in scenes() {
        let mut c = plein(REALISTE, scene);
        for halo in [0.0, 0.8] {
            c.halo = halo;
            for autour in [0.0, 0.15, 0.35, 0.6, 0.85, 1.0] {
                let mut avant = [-1.0; 3];
                for i in 0..=1023 {
                    let ici = etalonner_parmi([i as f32 / 1023.0; 3], &c, autour, [0.9, 0.5, 0.2]);
                    assert!((0..3).all(|k| ici[k] > avant[k] - 1e-5 && ici[k] <= 1.0), "{scene:?} parmi {autour} à {i} : {avant:?} {ici:?}");
                    avant = ici;
                }
            }
        }
    }
}

#[test]
fn rien_ne_sort_de_l_ecran() {
    for style in &STYLES {
        for scene in scenes() {
            let c = plein(style, scene);
            for n in 0..17 * 17 * 17 {
                let e = [n % 17, n / 17 % 17, n / 289].map(|v| v as f32 / 16.0);
                let s = etalonner(e, &c);
                assert!(s.iter().all(|v| (0.0..=1.0).contains(v)), "{} {scene:?} {e:?} : {s:?}", style.nom);
            }
        }
    }
}

/// Neuf peaux, de la plus claire à la plus foncée.
const PEAUX: [[u8; 3]; 9] = [
    [244, 208, 177],
    [231, 184, 143],
    [210, 158, 124],
    [194, 150, 130],
    [186, 108, 73],
    [150, 114, 93],
    [115, 82, 68],
    [92, 56, 36],
    [60, 46, 40],
];

#[test]
fn les_peaux_gardent_leur_teinte() {
    // Au plus, la teinte (en degrés) et la couleur (dans Oklab, où l'œil commence à voir une différence vers 0,02).
    for (style, (degres, plus)) in STYLES.iter().zip([(1.0, 0.010), (1.0, 0.015), (12.0, 0.020), (1.0, 0.015)]) {
        let mut vu = (0.0f32, 0.0f32);
        for scene in scenes().into_iter().filter(|s| s.voile <= 0.003) {
            let c = plein(style, scene);
            for peau in PEAUX.map(point) {
                let ([l0, s0, t0], [l1, s1, t1]) = (vue(peau), vue(etalonner(peau, &c)));
                vu = (vu.0.max((t1 - t0).abs()), vu.1.max((l1 * s1 - l0 * s0).abs()));
            }
        }
        assert!(vu.0 <= degres && vu.1 <= plus, "{} : teinte à {} degrés, couleur à {}", style.nom, vu.0, vu.1);
    }
}

#[test]
fn les_couleurs_vives_ne_deviennent_pas_fluo() {
    let vives: [[u8; 3]; 7] = [[230, 30, 30], [250, 120, 20], [250, 210, 30], [40, 200, 60], [30, 90, 230], [240, 60, 170], [20, 200, 220]];
    for (style, (moins, plus)) in STYLES.iter().zip([(0.90, 1.03), (0.90, 1.08), (0.90, 1.05), (0.90, 1.04)]) {
        let c = plein(style, Mesure { voile: 0.0, moyenne: 0.5, haut: 0.97 });
        let mut vu = (1.0f32, 1.0f32);
        for vive in vives.map(point) {
            let part = vue(etalonner(vive, &c))[1] / vue(vive)[1];
            vu = (vu.0.min(part), vu.1.max(part));
        }
        println!("couleurs vives, {} : saturation de {:.2} à {:.2}", style.nom, vu.0, vu.1);
        assert!(vu.0 > moins && vu.1 < plus, "{} {vu:?}", style.nom);
    }
}

#[test]
fn a_force_nulle_rien_ne_change() {
    for style in &STYLES {
        let c = style.constantes(0.0, 0.0, Mesure { voile: 0.01, moyenne: 0.4, haut: 0.9 }, [0; 2], 0, 0.0);
        for n in 0..4096u32 {
            let e = [n % 16 * 17, n / 16 % 16 * 17, n / 256 * 17].map(|v| v as u8);
            assert_eq!(etalonner(point(e), &c).map(|v| (v * 255.0).round() as u8), e, "{}", style.nom);
        }
    }
}

#[test]
fn la_mesure_retrouve_ce_qu_on_y_met() {
    let mut comptes = [0u32; MOTS];
    assert_eq!(mesurer(&comptes), None);
    // Le canal fort partout entre 0 et 255, le faible à 20 au moins.
    for v in 1..=255usize {
        comptes[v >> 2] += 40;
        comptes[64 + v.clamp(20, 63)] += 40;
    }
    let m = mesurer(&comptes).unwrap();
    let clarte = |v: f32| vers_lumiere(v / 255.0).cbrt();
    let moyenne = (1..=255).map(|v| clarte(v as f32)).sum::<f32>() / 255.0;
    assert!((m.moyenne - moyenne).abs() < 0.003, "{m:?} {moyenne}");
    assert!((m.haut - clarte(0.97 * 255.0)).abs() < 0.004, "{m:?}");
    assert!((vers_ecran(m.voile) * 255.0 - 20.0).abs() <= 0.5, "{m:?}");
    // Une image presque toute noire ne dit rien.
    let mut peu = [0u32; MOTS];
    (peu[3], peu[64]) = (399, 399);
    assert_eq!(mesurer(&peu), None);
}

#[test]
fn les_reglages_suivent_la_scene_sans_a_coup() {
    let jour = Mesure { voile: 0.004, moyenne: 0.6, haut: 0.9 };
    let image = 1.0 / 60.0;
    let mut suivi = Suivi::neuf();
    assert_eq!(suivi.avancer(None, image), Mesure::NEUTRE);
    // La première mesure est prise vite.
    let mut ici = suivi.avancer(Some(jour), image);
    for _ in 0..30 {
        ici = suivi.avancer(Some(jour), image);
    }
    assert!((ici.moyenne - jour.moyenne).abs() < 0.002 && (ici.voile - jour.voile).abs() < 0.0001, "{ici:?}");
    // Une ombre qui passe : une image ne change presque rien.
    let ombre = Mesure { voile: 0.0, moyenne: 0.5, haut: 0.8 };
    let apres = suivi.avancer(Some(ombre), image);
    assert!((apres.moyenne - ici.moyenne).abs() < 0.002, "{apres:?}");
    // Un changement de plan : un dixième de seconde suffit presque.
    let nuit = Mesure { voile: 0.001, moyenne: 0.2, haut: 0.5 };
    let mut coupe = suivi.avancer(Some(nuit), image);
    for _ in 0..24 {
        coupe = suivi.avancer(None, image);
    }
    assert!((coupe.moyenne - nuit.moyenne).abs() < 0.01, "{coupe:?}");
    // Un gel d'une seconde ne compte que pour un dixième.
    let mut lent = Suivi::neuf();
    lent.avancer(Some(jour), 0.0);
    assert!((lent.avancer(None, 1.0).moyenne - 0.6).abs() > 0.03);
}

#[test]
fn eteint_rien_n_est_demande() {
    // (Le seul essai qui touche aux demandes.)
    assert!(voulu().is_none() && status().is_empty());
    for (demande, nom) in [(1.0, "natural"), (2.0, "vivid"), (3.0, "cinema"), (4.0, "realistic"), (9.0, "realistic")] {
        ask(Some(demande));
        assert_eq!(voulu().map(|(s, f, l, a)| (s.nom, f, l, a)), Some((nom, 1.0, 0.0, 0.0)));
    }
    assert!((1..=74).contains(&status().chars().count()));
    ask_strength(Some(0.3));
    assert_eq!(voulu().map(|(_, f, ..)| f), Some(0.3));
    for (style, force) in [(Some(1.0), Some(0.0)), (Some(0.0), None), (None, None), (Some(-1.0), Some(f64::NAN))] {
        ask(style);
        ask_strength(force);
        assert!(voulu().is_none(), "{style:?} {force:?}");
        // Les lampes seules n'ont besoin ni d'un style ni de sa force.
        ask_lights(Some(1.0));
        assert_eq!(voulu().map(|(s, f, l, a)| (s.nom, f, l, a)), Some(("original", 0.0, LAMPES[1], 0.0)), "{style:?} {force:?}");
        ask_lights(None);
        // Ni l'ambiance.
        ask_ambiance(Some(1.0));
        assert_eq!(voulu().map(|(s, f, l, a)| (s.nom, f, l, a)), Some(("original", 0.0, 0.0, FORCES[1])), "{style:?} {force:?}");
        ask_ambiance(None);
    }
    for (demande, rang) in [(2.0, 2), (9.0, 2), (-1.0, 0), (0.0, 0)] {
        ask_lights(Some(demande));
        assert_eq!(voulu().map_or(0.0, |(_, _, l, _)| l), LAMPES[rang]);
        ask_ambiance(Some(demande));
        assert_eq!((voulu().map_or(0.0, |(.., a)| a), ambiance_demandee()), (FORCES[rang], rang != 0));
        assert_eq!(ambiance_status(false).is_empty(), rang == 0);
        ask_ambiance(None);
    }
    ask(None);
    ask_strength(None);
    ask_lights(None);
    assert!(voulu().is_none() && FORCE.load(Relaxed) == 100 && !ambiance_demandee());
}

#[test]
fn seules_les_images_simples_sont_prises() {
    let bonne = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 2560,
        Height: 1440,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R8G8B8A8_TYPELESS,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    let taille = [2560, 1440];
    assert_eq!(lisible(&bonne, taille), Some(RGBA));
    assert_eq!(lisible(&bonne, [1920, 1080]), None);
    for autre in [
        D3D12_RESOURCE_DESC { MipLevels: 2, ..bonne },
        D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R16G16B16A16_FLOAT, ..bonne },
        D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, ..bonne },
        D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE, ..bonne },
        D3D12_RESOURCE_DESC { SampleDesc: DXGI_SAMPLE_DESC { Count: 4, Quality: 0 }, ..bonne },
    ] {
        assert_eq!(lisible(&autre, taille), None);
    }
}

/// La carte logicielle, une liste ouverte, et la passe.
struct Banc {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    passe: Passe,
    petites: Option<Petites>,
    /// En dernier : rendue quand tout le reste est détruit.
    _seul: MutexGuard<'static, ()>,
}

/// Un banc à la fois. Direct3D donne la même carte logicielle à tous les essais d'un programme, et celle de Windows
/// (`d3d10warp.dll` 10.0.26100) s'arrête net quand deux fils lui font traduire le même programme de calcul ensemble.
static CARTE: Mutex<()> = Mutex::new(());

thread_local! {
    /// Vrai dans les essais qui demandent la vraie carte, et dans leur fil seulement.
    static VRAIE: Cell<bool> = const { Cell::new(false) };
}

impl Banc {
    fn neuf() -> Banc {
        let seul = CARTE.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: des créations simples.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = if VRAIE.get() { usine.EnumAdapters(0).unwrap() } else { usine.EnumWarpAdapter().unwrap() };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let passe = Passe::neuve(&device, file.GetTimestampFrequency().unwrap()).unwrap();
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            Banc { file, fini, envois: 0, memoire, liste, passe, petites: None, device, _seul: seul }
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
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    fn plan(&self, image: &ID3D12Resource) -> (D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u64) {
        let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        // SAFETY: de simples questions.
        unsafe { self.device.GetCopyableFootprints(&image.GetDesc(), 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets)) };
        (plan, octets)
    }

    fn tampon(&self, sorte: D3D12_HEAP_TYPE, octets: u64) -> ID3D12Resource {
        let etat = if sorte == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
        let mut fait: Option<ID3D12Resource> = None;
        // SAFETY: une création simple.
        unsafe { self.device.CreateCommittedResource(&tas(sorte), D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
        fait.unwrap()
    }

    /// Copie une image entière d'un tampon, ou vers un tampon ; l'image va de l'état commun à l'état commun.
    fn recopier(&mut self, image: &ID3D12Resource, tampon: &ID3D12Resource, plan: D3D12_PLACED_SUBRESOURCE_FOOTPRINT, monter: bool) {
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
        let (commun, copie) =
            (D3D12_RESOURCE_STATE_COMMON, if monter { D3D12_RESOURCE_STATE_COPY_DEST } else { D3D12_RESOURCE_STATE_COPY_SOURCE });
        // SAFETY: une liste ouverte, des ressources vivantes jusqu'à la fin de l'envoi, attendu.
        unsafe {
            self.liste.ResourceBarrier(&[transition(image, commun, copie)]);
            let (vers, de) = if monter { (&a, &b) } else { (&b, &a) };
            self.liste.CopyTextureRegion(vers, 0, 0, 0, de, None);
            self.liste.ResourceBarrier(&[transition(image, copie, commun)]);
            ManuallyDrop::drop(&mut a.pResource);
            ManuallyDrop::drop(&mut b.pResource);
        }
        self.envoyer();
    }

    fn monter(&mut self, taille: [u32; 2], points: &[[u8; 4]]) -> ID3D12Resource {
        let image = image(&self.device, taille, RGBA).unwrap();
        let (plan, octets) = self.plan(&image);
        let tampon = self.tampon(D3D12_HEAP_TYPE_UPLOAD, octets);
        let mut m = std::ptr::null_mut();
        // SAFETY: notre tampon, assez grand pour chaque ligne.
        unsafe {
            tampon.Map(0, None, Some(&mut m)).unwrap();
            for (y, ligne) in points.chunks(taille[0] as usize).enumerate() {
                std::ptr::copy_nonoverlapping(ligne.as_ptr(), m.cast::<u8>().add(y * plan.Footprint.RowPitch as usize).cast(), ligne.len());
            }
        }
        self.recopier(&image, &tampon, plan, true);
        image
    }

    fn descendre(&mut self, image: &ID3D12Resource, taille: [u32; 2]) -> Vec<[u8; 4]> {
        let (plan, octets) = self.plan(image);
        let tampon = self.tampon(D3D12_HEAP_TYPE_READBACK, octets);
        self.recopier(image, &tampon, plan, false);
        let mut m = std::ptr::null_mut();
        // SAFETY: la carte a fini la copie ; notre tampon, lu ligne par ligne.
        unsafe {
            tampon.Map(0, None, Some(&mut m)).unwrap();
            (0..taille[1] as usize)
                .flat_map(|y| {
                    let ligne = m.cast::<u8>().add(y * plan.Footprint.RowPitch as usize).cast::<[u8; 4]>();
                    (0..taille[0] as usize).map(move |x| ligne.add(x).read())
                })
                .collect()
        }
    }

    /// Un passage du vrai programme, comme en jeu : l'image du jeu n'est que lue.
    fn passer(&mut self, scene: &ID3D12Resource, sortie: &ID3D12Resource, reglage: &Constantes) -> Releve {
        self.passer_parmi(scene, sortie, reglage, None)
    }

    /// `realiste` : avec les petites images des voisins, par le programme des lampes (faux) ou celui du style Réaliste.
    fn passer_parmi(&mut self, scene: &ID3D12Resource, sortie: &ID3D12Resource, reglage: &Constantes, realiste: Option<bool>) -> Releve {
        let place = self.envois % PLACES;
        self.enregistrer(place, scene, sortie, reglage, realiste);
        self.envoyer();
        self.passe.relire(place)
    }

    fn enregistrer(&mut self, place: u64, scene: &ID3D12Resource, sortie: &ID3D12Resource, reglage: &Constantes, realiste: Option<bool>) {
        let mut reglage = *reglage;
        if realiste.is_some() {
            while !self.passe.voisins_prets().unwrap() || (reglage.ambiance() && !self.passe.ambiances_pretes().unwrap()) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            if self.petites.as_ref().is_none_or(|p| p.taille != reglage.taille) {
                self.petites = Some(Petites::neuves(&self.device, reglage.taille).unwrap());
            }
            reglage.petite_inv = self.petites.as_ref().unwrap().inverse(0);
        }
        let petites = realiste.and_then(|realiste| Some((self.petites.as_ref()?, realiste)));
        // SAFETY: une liste ouverte ; la scène, à l'état commun, est lisible par promotion ; la carte est attendue après chaque
        // liste, et la place est une de celles qu'elle a finies.
        unsafe { self.passe.enregistrer(&self.liste, place, (scene, RGBA), (sortie, RGBA), &reglage, petites) };
    }

    /// L'image `points` passée par un style et ses lampes, avec le bruit.
    fn rendre(&mut self, taille: [u32; 2], points: &[[u8; 4]], style: &Style, lampes: f32, scene_vue: Mesure) -> Vec<[u8; 4]> {
        let scene = self.monter(taille, points);
        let sortie = image(&self.device, taille, RGBA).unwrap();
        let c = style.constantes(1.0, lampes, scene_vue, taille, 3, pas(RGBA));
        self.passer_parmi(&scene, &sortie, &c, Some(style.realiste.is_some()));
        self.descendre(&sortie, taille)
    }
}

/// Toutes les couleurs de huit en huit, et les gris un à un, avec une transparence qui change.
fn palette() -> ([u32; 2], Vec<[u8; 4]>) {
    let mut points: Vec<[u8; 4]> = (0..33 * 33 * 33u32)
        .map(|n| [n % 33, n / 33 % 33, n / 1089].map(|v| (v * 8).min(255) as u8))
        .map(|[r, v, b]| [r, v, b, r ^ v ^ b])
        .collect();
    points.extend((0..=255u8).map(|v| [v, v, v, 255]));
    points.resize(256 * 144, [0, 0, 0, 7]);
    ([256, 144], points)
}

#[test]
fn la_carte_et_le_processeur_sont_d_accord() {
    let (taille, points) = palette();
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, &points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    for style in &STYLES {
        for scene_vue in [
            Mesure::NEUTRE,
            Mesure { voile: 0.003, moyenne: 0.55, haut: 0.9 },
            Mesure { voile: 0.03, moyenne: 0.2, haut: 0.97 },
        ] {
            for force in [1.0, 0.5] {
                let mut c = style.constantes(force, 0.0, scene_vue, taille, 1, 0.0);
                // Le style Réaliste regarde aussi les voisins : leur part a ses propres essais.
                c.seul();
                banc.passer_parmi(&scene, &sortie, &c, style.realiste.as_ref().map(|_| true));
                let rendus = banc.descendre(&sortie, taille);
                let mut plus = 0.0f32;
                for (lu, rendu) in points.iter().zip(&rendus) {
                    let voulu = etalonner(point([lu[0], lu[1], lu[2]]), &c);
                    for (v, r) in voulu.iter().zip(rendu) {
                        plus = plus.max((v * 255.0 - f32::from(*r)).abs());
                    }
                    assert_eq!(lu[3], rendu[3]);
                }
                // Un demi-pas d'arrondi (Direct3D en permet 0,6 à une carte), et ce que les deux calculs ont de différent.
                assert!(plus < if VRAIE.get() { 0.66 } else { 0.56 }, "{} {scene_vue:?} : {plus} pas", style.nom);
                assert_eq!([&rendus[0][..3], &rendus[32 + 32 * 33 + 32 * 1089][..3]], [&[0; 3][..], &[255; 3][..]]);
            }
        }
    }
    // L'image du jeu n'a pas bougé.
    assert_eq!(banc.descendre(&scene, taille), points);
}

/// Le programme des lampes, lampes éteintes, rend les mêmes points que celui des trois premiers styles.
#[test]
fn les_deux_programmes_des_styles_sont_d_accord() {
    let (taille, points) = palette();
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, &points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    for style in &STYLES[..3] {
        let c = style.constantes(1.0, 0.0, Mesure { voile: 0.003, moyenne: 0.55, haut: 0.9 }, taille, 1, 0.0);
        banc.passer(&scene, &sortie, &c);
        let seuls = banc.descendre(&sortie, taille);
        banc.passer_parmi(&scene, &sortie, &c, Some(false));
        assert!(banc.descendre(&sortie, taille) == seuls, "{}", style.nom);
    }
}

/// Un aplat : chaque point a des voisins comme lui, le relief n'y ajoute rien, et rien n'y brille.
#[test]
fn un_aplat_ne_prend_ni_relief_ni_eclat() {
    let taille = [200, 120];
    let mut banc = Banc::neuf();
    for rvb in [[3, 3, 3], [40, 60, 90], [120, 90, 60], [90, 150, 180], [180, 20, 20]] {
        for scene_vue in [NUIT, Mesure { voile: 0.002, moyenne: 0.6, haut: 0.95 }] {
            let [r, v, b] = rvb;
            let rendus = banc.rendre(taille, &vec![[r, v, b, 9]; 200 * 120], REALISTE, LAMPES[2], scene_vue);
            let voulu = etalonner(point(rvb), &REALISTE.constantes(1.0, LAMPES[2], scene_vue, taille, 3, 0.0));
            for rendu in rendus {
                // Un pas de bruit, un demi d'arrondi.
                assert!((0..3).all(|k| (f32::from(rendu[k]) - voulu[k] * 255.0).abs() < 1.55), "{rvb:?} {voulu:?} {rendu:?}");
            }
        }
    }
}

/// Une nuit fabriquée : une lampe au milieu, un mur sombre, deux bandes noires de cinématique.
fn lampe() -> ([u32; 2], Vec<[u8; 4]>) {
    let [largeur, hauteur] = [640u32, 360u32];
    let points = (0..largeur * hauteur)
        .map(|n| {
            let (x, y) = (n % largeur, n / largeur);
            let loin = (x as f32 + 0.5 - 320.0).hypot(y as f32 + 0.5 - 180.0);
            match y {
                0..48 | 312.. => [0, 0, 0, 255],
                _ if loin < 10.0 => [255, 236, 190, 255],
                _ => [24, 24, 24, 255],
            }
        })
        .collect();
    ([largeur, hauteur], points)
}

#[test]
fn une_lampe_rayonne_et_les_bandes_restent_noires() {
    let (taille, points) = lampe();
    let mut banc = Banc::neuf();
    let ligne = |rendus: &[[u8; 4]], y: u32, x: u32| rendus[(y * taille[0] + x) as usize];
    let mut avant = 24.0;
    for lampes in &LAMPES[1..] {
        let rendus = banc.rendre(taille, &points, &AUCUN, *lampes, NUIT);
        // La moyenne de seize points à la même distance, contre le bruit.
        let a = |d: u32, k: usize| {
            (0..8).map(|j| f32::from(ligne(&rendus, 176 + j, 320 + d)[k]) + f32::from(ligne(&rendus, 176 + j, 319 - d)[k])).sum::<f32>() / 16.0
        };
        let eclat: Vec<f32> = [14, 22, 34, 50, 80].map(|d| a(d, 0)).to_vec();
        println!("lampes {lampes} : rouge à 14, 22, 34, 50, 80 points {eclat:?}, bleu à 14 {}", a(14, 2));
        assert!(eclat.windows(2).all(|w| w[0] >= w[1]) && eclat[0] > avant + 4.0, "{eclat:?} après {avant}");
        // Une lampe chaude éclaire en chaud ; elle-même ne change pas ; loin d'elle, presque rien.
        assert!(a(14, 0) > a(14, 1) && a(14, 1) > a(14, 2));
        assert_eq!(ligne(&rendus, 180, 320)[0], 255);
        assert!(f32::from(ligne(&rendus, 180, 20)[0]) < 27.0);
        // Les bandes noires restent noires, au bord de l'image éclairée comme au bord de l'écran.
        assert!((0..48).chain(312..360).all(|y| (0..640).all(|x| ligne(&rendus, y, x) == [0, 0, 0, 255])));
        avant = eclat[0];
    }
}

/// Sans rien de très clair, la ligne « Lumières » seule rend l'image du jeu au bit près, le bruit compris.
#[test]
fn sans_lampe_l_image_ne_change_pas() {
    let taille = [320, 200];
    let points: Vec<[u8; 4]> =
        (0..320 * 200u32).map(|n| [(n % 320 * 187 / 319) as u8, (n / 320 * 187 / 199) as u8, (n * 7 % 188) as u8, n as u8]).collect();
    let mut banc = Banc::neuf();
    for lampes in &LAMPES[1..] {
        for scene_vue in [NUIT, Mesure::NEUTRE] {
            assert!(banc.rendre(taille, &points, &AUCUN, *lampes, scene_vue) == points, "lampes {lampes}");
        }
    }
}

#[test]
fn le_bruit_reste_sous_un_pas_et_disparait_en_moyenne() {
    let taille = [256, 256];
    let mut banc = Banc::neuf();
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    let scene_vue = Mesure { voile: 0.002, moyenne: 0.5, haut: 0.9 };
    for (gris, realiste) in [0u8, 1, 37, 128, 200, 254, 255].into_iter().flat_map(|gris| [(gris, false), (gris, true)]) {
        let scene = banc.monter(taille, &vec![[gris, gris, gris, 255]; 65536]);
        let mut c = STYLES[if realiste { 3 } else { 0 }].constantes(1.0, 0.0, scene_vue, taille, 5, pas(RGBA));
        // (Un écran tout blanc brille : ici, le bruit seul.)
        c.halo = 0.0;
        banc.passer_parmi(&scene, &sortie, &c, realiste.then_some(true));
        let rendus = banc.descendre(&sortie, taille);
        let voulu = etalonner(point([gris; 3]), &c)[0] * 255.0;
        assert!(rendus.iter().flat_map(|p| &p[..3]).all(|v| (f32::from(*v) - voulu).abs() < 1.51), "{gris}");
        // Le même bruit sur les trois canaux : un gris reste un gris, aux millionièmes près que l'arrondi montre de loin en loin.
        let colores = rendus.iter().filter(|p| p[0] != p[1] || p[1] != p[2]).count();
        assert!(colores <= if VRAIE.get() { 400 } else { 130 }, "{gris} : {colores} points sur 65536 ne sont plus gris");
        let moyenne = rendus.iter().map(|p| f64::from(p[0])).sum::<f64>() / 65536.0;
        // (Il s'éteint dans le dernier pas avant le noir ou le blanc : ils restent propres.)
        let permis = if (1.0..=254.0).contains(&voulu) { 0.06 } else { 0.5 };
        assert!((moyenne - f64::from(voulu)).abs() < permis, "{gris} : {moyenne} pour {voulu}");
        if gris == 0 || gris == 255 {
            assert!(rendus.iter().all(|p| p[0] == gris));
        }
    }
}

/// Ce que la passe doit compter : le point du milieu de chaque carré de 8, sauf le noir pur.
fn compter(taille: [u32; 2], points: &[[u8; 4]]) -> [u32; MOTS] {
    let mut comptes = [0; MOTS];
    for y in (4..taille[1]).step_by(8) {
        for x in (4..taille[0]).step_by(8) {
            let [r, v, b, _] = points[(y * taille[0] + x) as usize];
            let (fort, faible) = (r.max(v).max(b), r.min(v).min(b));
            if fort != 0 {
                comptes[usize::from(fort >> 2)] += 1;
                comptes[64 + usize::from(faible.min(63))] += 1;
            }
        }
    }
    comptes
}

#[test]
fn la_carte_compte_les_memes_points() {
    // Une taille qui ne tombe pas juste, et des bandes noires en haut et en bas.
    let taille: [u32; 2] = [500, 283];
    let points: Vec<[u8; 4]> = (0..taille[0] * taille[1])
        .map(|n| {
            let (x, y) = (n % taille[0], n / taille[0]);
            let hasard = (n.wrapping_mul(2_654_435_761) >> 13) as u8;
            if !(30..250).contains(&y) { [0, 0, 0, 255] } else { [hasard, (x / 2) as u8, hasard / 2 + 3, 255] }
        })
        .collect();
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, &points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    let mut releves = vec![[0; MOTS]];
    for n in 0..8 {
        // Les trois programmes comptent pareil.
        let realiste = [None, Some(false), Some(true)][n as usize % 3];
        let style = if realiste == Some(true) { REALISTE } else { &STYLES[0] };
        let releve = banc.passer_parmi(&scene, &sortie, &style.constantes(1.0, 0.0, Mesure::NEUTRE, taille, n, 0.0), realiste);
        assert!(releve.microsecondes.is_some_and(|us| us > 0.0), "{:?}", releve.microsecondes);
        releves.push(releve.comptes);
    }
    // Quatre images de suite voient chaque carré une fois, et une seule.
    let voulus = compter(taille, &points);
    let entre = |a: usize, b: usize| -> [u32; MOTS] { std::array::from_fn(|k| releves[b][k] - releves[a][k]) };
    assert_eq!(entre(0, 4), voulus);
    assert_eq!(entre(3, 7), voulus);
    assert!(entre(0, 1).iter().sum::<u32>() * 5 > voulus.iter().sum::<u32>());
}

/// Ce que coûte un passage à la carte, en microsecondes, du plus petit au plus grand : des listes de douze passages à la suite,
/// les premières pour la réveiller.
fn chronometrer(
    taille: [u32; 2],
    points: &[[u8; 4]],
    listes: usize,
    (style, lampes, temps): (&Style, f32, Option<Temps>),
) -> Vec<f64> {
    const PAR_LISTE: u64 = 12;
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    let mut durees = Vec::new();
    for tour in 0..listes {
        for place in 0..PAR_LISTE {
            let nuit = temps.is_some_and(|t| t.heure().1 > 0.5);
            let vue = Mesure { voile: 0.003, moyenne: if nuit { 0.2 } else { 0.5 }, haut: 0.95 };
            let c = style.constantes(1.0, lampes, vue, taille, place as u32, pas(RGBA));
            let c = temps.map_or(c, |temps| sous(temps, FORCES[2], vue, c));
            let realiste = (style.realiste.is_some() || lampes != 0.0 || temps.is_some()).then_some(style.realiste.is_some());
            banc.enregistrer(place, &scene, &sortie, &c, realiste);
        }
        banc.envoyer();
        if tour >= listes / 2 {
            durees.extend((0..PAR_LISTE).filter_map(|place| banc.passe.relire(place).microsecondes));
        }
    }
    durees.sort_by(f64::total_cmp);
    durees
}

#[test]
fn le_chronometre_compte_chaque_passage() {
    let (taille, points) = palette();
    for quoi in [(&STYLES[0], 0.0, None), (REALISTE, LAMPES[2], None), (REALISTE, LAMPES[2], Some(un(PLUIE, 0)))] {
        let us = chronometrer(taille, &points, 2, quoi);
        assert!(us.len() == 12 && us.iter().all(|us| *us > 0.0), "{us:?}");
    }
}

#[test]
#[ignore = "HNH : seul, sur la vraie carte"]
fn la_vraie_carte_est_d_accord() {
    VRAIE.set(true);
    la_carte_et_le_processeur_sont_d_accord();
    le_bruit_reste_sous_un_pas_et_disparait_en_moyenne();
    la_carte_compte_les_memes_points();
    un_aplat_ne_prend_ni_relief_ni_eclat();
    une_lampe_rayonne_et_les_bandes_restent_noires();
    sans_lampe_l_image_ne_change_pas();
    essais_ambiance::la_carte_et_le_processeur_sont_d_accord_par_tous_les_temps();
    essais_ambiance::un_sol_mouille_prolonge_les_lampes_et_les_bandes_restent_noires();
    println!("vraie carte : les couleurs, le bruit et les comptes sont ceux de la règle");
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc_de_la_vraie_carte() {
    VRAIE.set(true);
    for taille in [[1920, 1080], [2560, 1440]] {
        let points: Vec<_> = palette().1.into_iter().cycle().take((taille[0] * taille[1]) as usize).collect();
        for (style, lampes, temps) in [
            (&STYLES[0], 0.0, None),
            (REALISTE, 0.0, None),
            (REALISTE, LAMPES[2], None),
            (&STYLES[0], LAMPES[2], None),
            (&AUCUN, LAMPES[1], None),
            (REALISTE, LAMPES[1], None),
            (REALISTE, LAMPES[1], Some(un(SOLEIL, MIDI))),
            (REALISTE, LAMPES[1], Some(un(PLUIE, 0))),
            (&AUCUN, 0.0, Some(un(SOLEIL, MIDI))),
        ] {
            let us = chronometrer(taille, &points, 80, (style, lampes, temps));
            println!(
                "couleurs de la scène {} x {}, {} et lampes {lampes}, {} : {:.1} microsecondes de carte (médiane de {}), 9 sur 10 sous {:.1}",
                taille[0],
                taille[1],
                style.nom,
                temps.map_or_else(|| "sans ambiance".into(), |t| t.phrase(false)),
                us[us.len() / 2],
                us.len(),
                us[us.len() * 9 / 10],
            );
        }
    }
}

/// La vérification de Direct3D (barrières, états, vues, accès de la carte) n'a rien à redire, sur la carte logicielle.
#[test]
#[ignore = "HNH : seul dans son programme, que la vérification de Direct3D prend en entier"]
fn direct3d_ne_trouve_rien_a_redire() {
    // SAFETY: la couche de vérification, demandée avant toute carte.
    unsafe {
        let mut couche: Option<ID3D12Debug> = None;
        D3D12GetDebugInterface(&mut couche).unwrap();
        let couche = couche.unwrap();
        couche.EnableDebugLayer();
        couche.cast::<ID3D12Debug1>().unwrap().SetEnableGPUBasedValidation(true);
    }
    let (taille, points) = palette();
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, &points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    // Chaque place, et encore les deux premières ; puis six passages dans la même liste, sans attendre entre eux.
    for n in 0..PLACES as u32 + 2 {
        let (style, lampes) = (&STYLES[n as usize % 4], LAMPES[n as usize % 3]);
        // Sans ambiance, puis une de jour, puis celle qui fait aussi le sol mouillé.
        let temps = [None, Some(un(SOLEIL, MIDI)), Some(un(PLUIE, 0))][n as usize / 3 % 3];
        let realiste = (style.realiste.is_some() || lampes != 0.0 || temps.is_some()).then_some(style.realiste.is_some());
        let c = style.constantes(1.0, lampes, NUIT, taille, n, pas(RGBA));
        banc.passer_parmi(&scene, &sortie, &temps.map_or(c, |temps| sous(temps, 1.0, NUIT, c)), realiste);
    }
    let c = STYLES[0].constantes(1.0, LAMPES[1], NUIT, taille, 0, pas(RGBA));
    let mouille = sous(un(PLUIE, 0), 1.0, NUIT, c);
    assert!(mouille.a_trainee > 0.0);
    for (place, c, realiste) in [
        (5, &c, None),
        (6, &c, Some(false)),
        (7, &mouille, Some(true)),
        (8, &c, Some(true)),
        (9, &mouille, Some(false)),
        (10, &mouille, Some(true)),
    ] {
        banc.enregistrer(place, &scene, &sortie, c, realiste);
    }
    banc.envoyer();
    assert_eq!(banc.descendre(&scene, taille), points);
    let messages: ID3D12InfoQueue = banc.device.cast().unwrap();
    // SAFETY: chaque message est lu dans une mémoire de sa taille.
    let dits = || -> Vec<String> {
        unsafe {
            (0..messages.GetNumStoredMessages())
                .filter_map(|i| {
                    let mut octets = 0;
                    messages.GetMessage(i, None, &mut octets).ok()?;
                    let mut place = vec![0u64; octets.div_ceil(8)];
                    let m = place.as_mut_ptr().cast::<D3D12_MESSAGE>();
                    messages.GetMessage(i, Some(m), &mut octets).ok()?;
                    let grave = [D3D12_MESSAGE_SEVERITY_CORRUPTION, D3D12_MESSAGE_SEVERITY_ERROR, D3D12_MESSAGE_SEVERITY_WARNING];
                    let texte = std::slice::from_raw_parts((*m).pDescription, (*m).DescriptionByteLength.saturating_sub(1));
                    grave.contains(&(*m).Severity).then(|| String::from_utf8_lossy(texte).into_owned())
                })
                .collect()
        }
    };
    let vus = dits();
    assert!(vus.is_empty(), "{} messages :\n{}", vus.len(), vus.join("\n"));
    // Le témoin : la même passe, mais la scène est à l'état d'une copie. Le processeur et la carte doivent le dire. (Un état
    // d'avant faux dans une barrière, lui, n'est pas signalé par cette version de Windows : à relire à l'œil.)
    // SAFETY: une liste ouverte, une ressource vivante.
    unsafe { banc.liste.ResourceBarrier(&[transition(&scene, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST)]) };
    banc.passer(&scene, &sortie, &c);
    let vus = dits();
    assert!(vus.iter().any(|m| m.contains("is invalid for use as")), "faute non vue par le processeur : {vus:?}");
    assert!(vus.iter().any(|m| m.contains("GPU-BASED VALIDATION")), "faute non vue par la carte : {vus:?}");
    println!("vérification de Direct3D : aucun message, puis {} pour la faute voulue", vus.len());
}

/// Une image BMP de 24 bits.
fn lire_bmp(chemin: &str) -> ([u32; 2], Vec<[u8; 4]>) {
    let o = std::fs::read(chemin).unwrap_or_else(|e| panic!("{chemin} : {e}"));
    let mot = |k: usize| u32::from_le_bytes(o[k..k + 4].try_into().unwrap());
    let (debut, largeur, hauteur) = (mot(10) as usize, mot(18) as usize, mot(22) as i32);
    assert!(&o[..2] == b"BM" && o[28] == 24, "{chemin}");
    let (h, ligne) = (hauteur.unsigned_abs() as usize, (largeur * 3).next_multiple_of(4));
    let points = (0..h)
        .flat_map(|y| {
            let ici = debut + ligne * if hauteur > 0 { h - 1 - y } else { y };
            o[ici..ici + largeur * 3].chunks_exact(3).map(|p| [p[2], p[1], p[0], 255])
        })
        .collect();
    ([largeur as u32, h as u32], points)
}

fn ecrire_bmp(chemin: &str, [largeur, hauteur]: [u32; 2], points: &[[u8; 4]]) {
    let ligne = (largeur * 3).next_multiple_of(4);
    let mut o = b"BM".to_vec();
    for mot in [54 + ligne * hauteur, 0, 54, 40, largeur, hauteur, 1 | 24 << 16, 0, ligne * hauteur, 2835, 2835, 0, 0] {
        o.extend(mot.to_le_bytes());
    }
    for rangee in points.chunks(largeur as usize).rev() {
        o.extend(rangee.iter().flat_map(|p| [p[2], p[1], p[0]]));
        o.extend(std::iter::repeat_n(0, (ligne - largeur * 3) as usize));
    }
    std::fs::write(chemin, o).unwrap_or_else(|e| panic!("{chemin} : {e}"));
}

/// Passe de vraies captures par le vrai programme, pour les regarder. `HNH_COULEURS_LISTE` : un fichier dont chaque ligne est
/// `source.bmp|sortie.bmp|style|force|rang des lampes` (`original` : les lampes seules). Sans lui, ne fait rien.
#[test]
fn passer_les_captures() {
    let Ok(liste) = std::env::var("HNH_COULEURS_LISTE") else { return };
    let mut banc = Banc::neuf();
    for ligne in std::fs::read_to_string(liste).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        let [source, vers, nom, force, lampes] = ligne.trim().split('|').collect::<Vec<_>>()[..] else { panic!("{ligne}") };
        let (taille, points) = lire_bmp(source);
        let style = STYLES.iter().chain([&AUCUN]).find(|s| s.nom == nom).unwrap();
        let lampes = LAMPES[lampes.parse::<usize>().unwrap()];
        let scene = banc.monter(taille, &points);
        let sortie = image(&banc.device, taille, RGBA).unwrap();
        // Comme en jeu : la mesure de quatre images, puis l'image corrigée d'après elle.
        let mut avant: Option<[u32; MOTS]> = None;
        let mut comptes = [0; MOTS];
        for n in 0..5 {
            let releve = banc.passer(&scene, &sortie, &style.constantes(1.0, 0.0, Mesure::NEUTRE, taille, n, 0.0));
            let avant = avant.get_or_insert(releve.comptes);
            comptes = std::array::from_fn(|k| releve.comptes[k] - avant[k]);
        }
        let mesure = mesurer(&comptes).unwrap_or(Mesure::NEUTRE);
        let c = style.constantes(force.parse().unwrap(), lampes, mesure, taille, 1, pas(RGBA));
        let realiste = (style.realiste.is_some() || lampes != 0.0).then_some(style.realiste.is_some());
        let releve = banc.passer_parmi(&scene, &sortie, &c, realiste);
        ecrire_bmp(vers, taille, &banc.descendre(&sortie, taille));
        println!(
            "{vers} : voile {:.1}/255, clarté moyenne {:.3}, haut {:.3} ({:.0} ms de carte logicielle)",
            vers_ecran(mesure.voile) * 255.0,
            mesure.moyenne,
            mesure.haut,
            releve.microsecondes.unwrap_or(0.0) / 1000.0
        );
    }
}
