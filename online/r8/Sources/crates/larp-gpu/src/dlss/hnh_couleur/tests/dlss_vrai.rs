//! Ce que le DLSS rend d'une flamme dont le rouge est au plafond, hors du jeu : le vrai programme de NVIDIA, sur la vraie carte,
//! lit une scène faite ici. Le garde-fou ne regarde que ce qui entre dans le DLSS ; personne n'avait regardé ce qui en sort.

use super::*;
use crate::dlss::{
    Context, FFX_AUTO_EXPOSURE, FFX_DEPTH_INVERTED, FFX_HDR, FeatureRequest, Map, NGX, halton, lock, make_feature, prepare_on, set_eval_common,
    succeeded,
};

const RENDU: [u32; 2] = [960, 540];
const ECRITE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

/// Des flammes rondes, du rouge au plafond à une braise ; les couleurs relevées en jeu ont ces teintes.
const FLAMMES: [[f32; 3]; 8] = [
    [65504.0, 21000.0, 400.0],
    [65504.0, 58000.0, 4000.0],
    [32768.0, 10000.0, 200.0],
    [8192.0, 2600.0, 50.0],
    [2048.0, 640.0, 12.0],
    [512.0, 160.0, 3.0],
    [64.0, 20.0, 0.4],
    [8.0, 2.6, 0.06],
];
const RAYON: f32 = 24.0;

fn centre(k: usize) -> [f32; 2] {
    [120.0 + 240.0 * (k % 4) as f32, 135.0 + 270.0 * (k / 4) as f32]
}

/// Une nuit, et les flammes devant, qui vacillent d'une image à l'autre ; `decalage` : celui de l'image dans le point.
fn scene(image: u32, decalage: [f32; 2]) -> Vec<[u16; 4]> {
    let [largeur, hauteur] = RENDU;
    let nuit = [0.02f32, 0.05].map(|c| [arrondi(c), arrondi(c), arrondi(1.2 * c), UN]);
    let mut points: Vec<[u16; 4]> =
        (0..hauteur).flat_map(|y| (0..largeur).map(move |x| nuit[((x / 16 + y / 16) % 2) as usize])).collect();
    for (k, flamme) in FLAMMES.iter().enumerate() {
        let [cx, cy] = centre(k);
        let (t, moitie) = (image as f32, 1.3 * RAYON);
        for (y, x) in ((cy - moitie) as u32..(cy + moitie) as u32).flat_map(|y| ((cx - moitie) as u32..(cx + moitie) as u32).map(move |x| (y, x))) {
            let (dx, dy) = (x as f32 + 0.5 - decalage[0] - cx, y as f32 + 0.5 - decalage[1] - cy);
            let bord = RAYON * (1.0 + 0.2 * (5.0 * dy.atan2(dx) + 0.9 * t + k as f32).sin());
            let d = dx.hypot(dy) / bord;
            if d < 1.0 {
                let force = (1.2 - d).min(1.0) * (1.0 + 0.1 * (1.7 * t + k as f32).sin());
                let [r, v, b] = flamme.map(|c| arrondi((c * force).min(65504.0)));
                points[(y * largeur + x) as usize] = [r, v, b, UN];
            }
        }
    }
    points
}

fn decimal(h: u16) -> f32 {
    let signe = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (e, m) = (i32::from(h >> 10 & 31), f32::from(h & 0x3ff));
    signe
        * match e {
            0 => m * 2f32.powi(-24),
            31 if m == 0.0 => f32::INFINITY,
            31 => f32::NAN,
            _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
        }
}

/// Une flamme dans l'image rendue : par canal, les valeurs cassées (ni finies ni positives) ; les points plus verts que rouges ; la
/// plus grande valeur de chaque canal.
#[derive(Debug, Default, PartialEq)]
struct Rendue {
    casses: [u32; 3],
    verts: u32,
    haut: [f32; 3],
}

fn juger(image: &[[u16; 4]], sortie: [u32; 2], k: usize) -> Rendue {
    let echelle = sortie[0] as f32 / RENDU[0] as f32;
    let [cx, cy] = centre(k).map(|c| c * echelle);
    let rayon = 1.3 * RAYON * echelle;
    let mut rendue = Rendue::default();
    for (y, x) in ((cy - rayon) as u32..(cy + rayon) as u32).flat_map(|y| ((cx - rayon) as u32..(cx + rayon) as u32).map(move |x| (y, x))) {
        let p = image[(y * sortie[0] + x) as usize];
        let c = [p[0], p[1], p[2]].map(decimal);
        for (n, v) in c.iter().enumerate() {
            rendue.casses[n] += u32::from(!v.is_finite() || *v < 0.0);
            rendue.haut[n] = rendue.haut[n].max(*v);
        }
        // Le vert d'une flamme qui a perdu son rouge est encore là ; la nuit autour ne compte pas.
        rendue.verts += u32::from(c[1] > 0.05 * FLAMMES[k][1] && (c[1] > 1.1 * c[0] || c[0].is_nan()));
    }
    rendue
}

type Evaluer<'a> = &'a mut dyn FnMut(&ID3D12GraphicsCommandList, [&ID3D12Resource; 4], [f32; 2], bool);

/// La scène, image après image, par `evaluer` (couleur, sortie, profondeur, mouvements ; décalage ; première image) ; la dernière rendue.
fn traverser(essai: &mut Essai, sortie: [u32; 2], images: u32, evaluer: Evaluer<'_>) -> Vec<[u16; 4]> {
    let n = (RENDU[0] * RENDU[1]) as usize;
    let couleur = texture(&essai.device, RENDU, FORMAT, LUE);
    let profondeur = texture(&essai.device, RENDU, DXGI_FORMAT_R32_FLOAT, LUE);
    let mouvements = texture(&essai.device, RENDU, DXGI_FORMAT_R16G16_FLOAT, LUE);
    let rendue = texture(&essai.device, sortie, FORMAT, ECRITE);
    let _montees =
        [monter(essai, &profondeur, LUE, &vec![0.01f32; n]), monter(essai, &mouvements, LUE, &vec![[0u16; 2]; n])];
    for image in 0..images {
        let decalage = [2, 3].map(|base| halton((image % 8 + 1) as i32, base) - 0.5);
        let _montee = monter(essai, &couleur, LUE, &scene(image, decalage));
        evaluer(&essai.liste, [&couleur, &rendue, &profondeur, &mouvements], decalage, image == 0);
        essai.envoyer();
    }
    // SAFETY: tout vit jusqu'à la fin de l'essai, et la carte a fini avant la lecture.
    unsafe {
        let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        essai.device.GetCopyableFootprints(&rendue.GetDesc(), 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
        let descente = de_processeur(&essai.device, D3D12_HEAP_TYPE_READBACK, octets);
        essai.liste.ResourceBarrier(&[transition(&rendue, ECRITE, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        recopier(&essai.liste, &descente, &rendue, plan, false);
        essai.envoyer();
        let mut d = std::ptr::null_mut();
        descente.Map(0, None, Some(&mut d)).unwrap();
        let ligne = |y: u32| d.cast::<u8>().add(y as usize * plan.Footprint.RowPitch as usize).cast::<[u16; 4]>();
        (0..sortie[1]).flat_map(|y| std::slice::from_raw_parts(ligne(y), sortie[0] as usize).to_vec()).collect()
    }
}

/// L'essai lui-même, sans la vraie carte : une copie à la place du DLSS rend chaque flamme intacte, et le juge voit un rouge perdu,
/// négatif ou cassé.
#[test]
fn le_juge_des_flammes_voit_un_rouge_perdu() {
    let mut essai = Essai::neuf([64, 64], &fond([64, 64]));
    let mut image = traverser(&mut essai, RENDU, 3, &mut |liste, [couleur, rendue, ..], _, _| {
        let copie = [D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST];
        // SAFETY: une liste ouverte, deux images de la même taille et du même format.
        unsafe {
            liste.ResourceBarrier(&[transition(couleur, LUE, copie[0]), transition(rendue, ECRITE, copie[1])]);
            liste.CopyResource(rendue, couleur);
            liste.ResourceBarrier(&[transition(couleur, copie[0], LUE), transition(rendue, copie[1], ECRITE)]);
        }
    });
    for (k, flamme) in FLAMMES.iter().enumerate() {
        let vue = juger(&image, RENDU, k);
        assert_eq!((vue.casses, vue.verts), ([0; 3], 0), "{flamme:?}");
        assert!(vue.haut[0] > 0.85 * flamme[0] && vue.haut[0] <= 65504.0f32.min(1.11 * flamme[0]), "{flamme:?} : {vue:?}");
    }
    for (rouge, casses) in [(0u16, 0), (0x8000 | arrondi(3.0), 1), (NAN, 1), (INFINI, 1)] {
        let [cx, cy] = centre(4);
        image[cy as usize * RENDU[0] as usize + cx as usize][0] = rouge;
        let vue = juger(&image, RENDU, 4);
        assert_eq!((vue.casses[0], vue.verts), (casses, u32::from(rouge != INFINI)), "{rouge:#x}");
    }
}

/// Quelques secondes, un seul périphérique, aucune fenêtre. `LARP_DLSS_PATH` : le dossier de `nvngx_dlss.dll`, seulement lu. À lancer
/// avec `--nocapture`. Le DLSS du jeu : couleurs au-delà du blanc, profondeur inversée, exposition trouvée par lui-même.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, PC au repos ; demande LARP_DLSS_PATH"]
fn ce_que_le_dlss_rend_d_une_flamme_au_plafond() {
    VRAIE.set(true);
    // Tenu jusqu'à la fin du programme : le DLSS garde le périphérique.
    let essai = Box::leak(Box::new(Essai::neuf([64, 64], &fond([64, 64]))));
    println!("{}", prepare_on(&essai.device).unwrap());
    let ngx = NGX.get().unwrap();
    let mut perdues = Vec::new();
    for (nom, sortie, quality) in [("DLSS Qualité", [1440, 810], 2), ("DLAA", RENDU, 5)] {
        for pre_exposition in [1.0f32, 0.05, 20.0] {
            let contexte = Context {
                flags: FFX_HDR | FFX_DEPTH_INVERTED | FFX_AUTO_EXPOSURE,
                max_render: RENDU,
                max_upscale: sortie,
                feature: Default::default(),
                rr_feature: Default::default(),
                dispatches: Default::default(),
                fsr: None,
                xess: None,
            };
            let demande = FeatureRequest { render: RENDU, output: sortie, quality, auto_exposure: true, packed: None };
            let tenu = lock();
            let outil = make_feature(ngx, &contexte, essai.liste.as_raw(), demande).expect("le DLSS n'a pas pu être fait");
            drop(tenu);
            essai.envoyer();
            let table = Map { params: outil.params as *mut _, layout: ngx.layout };
            let image = traverser(essai, sortie, 40, &mut |liste, [couleur, rendue, profondeur, mouvements], decalage, premiere| {
                let _tenu = lock();
                let [couleur, rendue, profondeur, mouvements] = [couleur, rendue, profondeur, mouvements].map(|r| r.as_raw());
                let image = (couleur, rendue, profondeur, mouvements);
                set_eval_common(&table, image.0, image.1, image.2, image.3, None, decalage, [1.0; 2], RENDU, 16.7, pre_exposition, premiere);
                table.set_resource(c"DLSS.Input.Bias.Current.Color.Mask", std::ptr::null_mut());
                // SAFETY: une liste ouverte, un DLSS et sa table vivants, des images tenues jusqu'à la fin de la liste.
                let dit = unsafe { (ngx.evaluate)(liste.as_raw(), outil.handle as *const _, table.params, std::ptr::null()) };
                assert!(succeeded(dit), "le DLSS refuse : {dit:#x}");
            });
            println!("{nom}, exposition d'avance {pre_exposition} :");
            for (k, flamme) in FLAMMES.iter().enumerate() {
                let vue = juger(&image, sortie, k);
                println!("  {flamme:?} : au plus {:?}, canaux cassés {:?}, points verts {}", vue.haut, vue.casses, vue.verts);
                if vue.verts != 0 || vue.casses != [0; 3] {
                    perdues.push(format!("{nom}, {pre_exposition}, {flamme:?}"));
                }
            }
        }
    }
    println!(
        "{}",
        if perdues.is_empty() {
            "le DLSS garde le rouge de toutes ces flammes : le vert ne vient pas de lui".to_owned()
        } else {
            format!("le DLSS perd ou casse un canal ({} cas) : borner la couleur qu'on lui donne ; {}", perdues.len(), perdues.join(" ; "))
        }
    );
}
