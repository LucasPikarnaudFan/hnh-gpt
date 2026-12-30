//! Le vrai programme, sur la carte logicielle de Windows : ni la vraie carte, ni son pilote. Il est comparé au même calcul fait
//! ici en double précision, puis à ce qu'il promet : image unie intacte, traits fins visibles, pas de halo, clarté juste.

use std::f64::consts::PI;
use std::mem::ManuallyDrop;
use std::sync::MutexGuard;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

use super::*;
use crate::host::transition;

const RGBA: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const CIBLE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_RENDER_TARGET;
/// L'état de repos de l'image donnée au DLSS-G (`crate::dlssfg`, `PICTURE_REST`).
const REPOS: D3D12_RESOURCE_STATES =
    D3D12_RESOURCE_STATES(D3D12_RESOURCE_STATE_COPY_SOURCE.0 | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0);
type Points = Vec<[u8; 4]>;

/// Une image de cette taille, cible de dessin et lisible.
fn image(device: &ID3D12Device, taille: [u32; 2], format: DXGI_FORMAT, etat: D3D12_RESOURCE_STATES) -> ID3D12Resource {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(taille[0]),
        Height: taille[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let mut faite: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas(D3D12_HEAP_TYPE_DEFAULT), D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut faite) }.unwrap();
    faite.unwrap()
}

/// La carte logicielle, une liste ouverte, et la passe. Un banc à la fois : elle s'arrête net quand deux fils lui font traduire
/// le même programme ensemble.
struct Banc {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    passe: Passe,
    _seul: MutexGuard<'static, ()>,
}

/// Celle de tous les essais des dernières passes de l'image, ceux de [`crate::hnh_nettete`] compris.
pub(crate) static CARTE: Mutex<()> = Mutex::new(());

impl Banc {
    fn neuf() -> Banc {
        // SAFETY: des créations simples.
        Banc::sur(unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let logicielle: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&logicielle, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            device.unwrap()
        })
    }

    fn sur(device: ID3D12Device) -> Banc {
        let seul = CARTE.lock().unwrap_or_else(|e| e.into_inner());
        let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
        // SAFETY: des créations simples.
        unsafe {
            let file: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let passe = Passe::neuve(&device, file.GetTimestampFrequency().unwrap()).unwrap();
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            Banc { file, fini, envois: 0, memoire, liste, passe, device, _seul: seul }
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

    fn passer(&self, image: &ID3D12Resource, avant: D3D12_RESOURCE_STATES, apres: D3D12_RESOURCE_STATES) {
        // SAFETY: une liste ouverte, une ressource vivante.
        unsafe { self.liste.ResourceBarrier(&[transition(image, avant, apres)]) };
    }

    /// Copie une image entière d'un tampon (`monter`) ou vers lui ; les points y sont rangés ligne par ligne.
    fn recopier(&mut self, image: &ID3D12Resource, monter: Option<&[[u8; 4]]>) -> Points {
        let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        let (sorte, etat) = if monter.is_some() {
            (D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ)
        } else {
            (D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST)
        };
        // SAFETY: un tampon à nous, assez grand pour chaque ligne ; la carte est attendue avant qu'il soit lu ou rendu.
        unsafe {
            let desc = image.GetDesc();
            self.device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
            let (l, h) = (desc.Width as usize, desc.Height as usize);
            let place = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
            let mut tampon: Option<ID3D12Resource> = None;
            self.device.CreateCommittedResource(&tas(sorte), D3D12_HEAP_FLAG_NONE, &place, etat, None, &mut tampon).unwrap();
            let tampon = tampon.unwrap();
            let mut ici = std::ptr::null_mut();
            tampon.Map(0, None, Some(&mut ici)).unwrap();
            let ligne = |y: usize| ici.cast::<u8>().add(y * plan.Footprint.RowPitch as usize).cast::<[u8; 4]>();
            if let Some(points) = monter {
                assert_eq!(points.len(), l * h);
                for (y, points) in points.chunks(l).enumerate() {
                    std::ptr::copy_nonoverlapping(points.as_ptr(), ligne(y), l);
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
            let (vers, de) = if monter.is_some() { (&a, &b) } else { (&b, &a) };
            self.liste.CopyTextureRegion(vers, 0, 0, 0, de, None);
            ManuallyDrop::drop(&mut a.pResource);
            ManuallyDrop::drop(&mut b.pResource);
            self.envoyer();
            if monter.is_some() { Points::new() } else { (0..h).flat_map(|y| (0..l).map(move |x| ligne(y).add(x).read())).collect() }
        }
    }

    /// Une image de ces points, prête à être lue par un dessin.
    fn monter(&mut self, taille: [u32; 2], format: DXGI_FORMAT, points: &[[u8; 4]]) -> ID3D12Resource {
        let faite = image(&self.device, taille, format, D3D12_RESOURCE_STATE_COPY_DEST);
        self.recopier(&faite, Some(points));
        self.passer(&faite, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        faite
    }

    /// Une réduction, comme en jeu : l'image du jeu n'est que lue, la cible reste une cible.
    fn reduire(&mut self, points: &[[u8; 4]], (de, vue): ([u32; 2], DXGI_FORMAT), (vers, format): ([u32; 2], DXGI_FORMAT)) -> Points {
        let lue = self.monter(de, vue, points);
        let ecrite = image(&self.device, vers, format, CIBLE);
        // SAFETY: une liste ouverte, des images vivantes, la carte attendue juste après.
        assert!(unsafe { self.passe.poser(&self.liste, (&lue, de, vue), (&ecrite, vers, format)) });
        self.passer(&ecrite, CIBLE, D3D12_RESOURCE_STATE_COPY_SOURCE);
        self.recopier(&ecrite, None)
    }
}

/// Les poids d'un sens : pour chaque point de l'écran, ses texels et leur part, bords tenus ; puis ses deux texels voisins.
fn sens(de: u32, vers: u32) -> Vec<(Vec<(usize, f64)>, [usize; 2])> {
    let r = f64::from(de) / f64::from(vers);
    let noyau = |d: f64| match d.abs() {
        d if d >= 3.0 => 0.0,
        d if d < 1e-9 => 1.0,
        d => 3.0 * (PI * d).sin() * (PI * d / 3.0).sin() / (PI * d).powi(2),
    };
    let tenu = |k: i64| k.clamp(0, i64::from(de) - 1) as usize;
    (0..vers)
        .map(|i| {
            let c = (f64::from(i) + 0.5) * r;
            let mut parts: Vec<_> = ((c - 3.0 * r).floor() as i64 - 1..=(c + 3.0 * r).ceil() as i64 + 1)
                .map(|k| (tenu(k), noyau((k as f64 + 0.5 - c) / r.max(1.0))))
                .collect();
            let total: f64 = parts.iter().map(|p| p.1).sum();
            parts.iter_mut().for_each(|p| p.1 /= total);
            let pres = (c - 0.5).floor() as i64;
            (parts, [tenu(pres), tenu(pres + 1)])
        })
        .collect()
}

/// Ce que le programme doit donner, avant l'arrondi au niveau : de 0 à 255.
fn attendu(points: &[[u8; 4]], de: [u32; 2], vers: [u32; 2]) -> Vec<[f64; 4]> {
    let lumiere = |x: usize, y: usize| -> [f64; 4] {
        let p = points[y * de[0] as usize + x].map(|v| f64::from(v) / 255.0);
        [p[0] * p[0], p[1] * p[1], p[2] * p[2], p[3]]
    };
    let (en_x, en_y) = (sens(de[0], vers[0]), sens(de[1], vers[1]));
    let mut faits = Vec::new();
    for (parts_y, pres_y) in &en_y {
        for (parts_x, pres_x) in &en_x {
            let mut somme = [0.0; 4];
            for (y, py) in parts_y {
                for (x, px) in parts_x {
                    let v = lumiere(*x, *y);
                    (0..4).for_each(|k| somme[k] += px * py * v[k]);
                }
            }
            let voisins: Vec<_> = pres_y.iter().flat_map(|y| pres_x.iter().map(|x| lumiere(*x, *y))).collect();
            faits.push(std::array::from_fn(|k| {
                let bas = voisins.iter().map(|v| v[k]).fold(f64::MAX, f64::min);
                let haut = voisins.iter().map(|v| v[k]).fold(f64::MIN, f64::max);
                let v = somme[k].clamp(bas, haut);
                255.0 * if k < 3 { v.sqrt() } else { v }
            }));
        }
    }
    faits
}

/// Des points pris dans une suite sans motif, toujours la même.
fn hasard(combien: u32) -> Points {
    let mut graine = 0x9E37_79B9_u32;
    let mut un = || {
        graine ^= graine << 13;
        graine ^= graine >> 17;
        graine ^= graine << 5;
        (graine >> 11) as u8
    };
    (0..combien).map(|_| [un(), un(), un(), un()]).collect()
}

/// Le plus grand écart d'une couleur au calcul fait ici.
fn plus_grand_ecart(faits: &[[u8; 4]], voulus: &[[f64; 4]]) -> f64 {
    assert_eq!(faits.len(), voulus.len());
    let ecarts = faits.iter().zip(voulus).flat_map(|(fait, voulu)| (0..4).map(move |k| (f64::from(fait[k]) - voulu[k]).abs()));
    ecarts.fold(0.0, f64::max)
}

fn gris(v: u8) -> [u8; 4] {
    [v, v, v, 255]
}

#[test]
fn eteint_rien_ne_change() {
    if std::env::var_os("LARP_HNH_ECRAN_JUSTE").is_some() {
        return;
    }
    assert!(!voulu());
    assert!((0..10 * RELIRE).all(|_| !a_relire()));
    if std::env::var_os("LARP_HNH_FLIP_GENERATION").is_none() {
        assert!(!crate::hnh_flip::sert());
    }
}

/// Assez de texels pour tout ce que le filtre touche, à chaque point de l'écran, et aucun de trop.
#[test]
fn chaque_point_lit_tout_ce_que_le_filtre_touche() {
    for (de, vers, combien) in [
        ([2560, 1440], [1920, 1080], Some(8)),
        ([3840, 2160], [1920, 1080], Some(12)),
        ([3840, 2160], [2560, 1440], Some(9)),
        ([3440, 1440], [2560, 1072], Some(9)),
        ([2560, 1440], [1366, 768], Some(12)),
        ([1920, 1200], [1728, 1080], Some(7)),
        // L'écran est assez grand, ou vraiment trop petit, ou n'a pas de taille : ce n'est pas pour nous.
        ([2560, 1440], [2560, 1440], None),
        ([1920, 1080], [2560, 1440], None),
        ([3840, 2160], [1280, 720], None),
        ([2560, 1440], [0, 1080], None),
        ([0, 0], [1920, 1080], None),
    ] {
        assert_eq!(lectures(de, vers), combien, "{de:?} vers {vers:?}");
        let Some(combien) = combien else { continue };
        for a in 0..2 {
            let pas = f64::from(de[a]) / f64::from(vers[a]);
            for i in 0..vers[a] {
                // Comme le programme les choisit : le premier, puis `combien` de suite.
                let centre = (f64::from(i) + 0.5) * pas;
                let premier = (centre - 3.0 * pas + 0.5).floor();
                assert!(premier - 0.5 <= centre - 3.0 * pas + 1e-6, "un texel manque avant le point {i}");
                assert!(premier + f64::from(combien) + 0.5 >= centre + 3.0 * pas - 1e-6, "un texel manque après le point {i}");
            }
        }
    }
}

/// Le programme et le calcul fait ici, sur une image sans motif, bords compris, dans plusieurs rapports et formats.
#[test]
fn la_carte_fait_le_meme_calcul() {
    let mut banc = Banc::neuf();
    for (de, vers, format) in [
        ([96, 72], [72, 54], RGBA),
        ([96, 72], [48, 36], RGBA),
        ([96, 72], [64, 48], RGBA),
        ([90, 72], [80, 64], RGBA),
        ([96, 72], [72, 54], DXGI_FORMAT_B8G8R8A8_UNORM),
    ] {
        let points = hasard(de[0] * de[1]);
        let faits = banc.reduire(&points, (de, format), (vers, format));
        let ecart = plus_grand_ecart(&faits, &attendu(&points, de, vers));
        assert!(ecart < 0.7, "{de:?} vers {vers:?} : {ecart} niveaux");
    }
}

/// Vers une image à dix bits par couleur (celle qu'une passe à la taille de l'écran peut demander) : le même calcul, moins
/// arrondi ; l'image du jeu garde ses huit bits.
#[test]
fn vers_dix_bits_le_calcul_est_moins_arrondi() {
    let mut banc = Banc::neuf();
    let (de, vers) = ([96, 72], [72, 54]);
    let points = hasard(de[0] * de[1]);
    let faits = banc.reduire(&points, (de, RGBA), (vers, DXGI_FORMAT_R10G10B10A2_UNORM));
    for (i, (fait, voulu)) in faits.iter().zip(attendu(&points, de, vers)).enumerate() {
        let mot = u32::from_le_bytes(*fait);
        for (k, voulu) in voulu[..3].iter().enumerate() {
            let fait = f64::from((mot >> (10 * k)) & 1023) * 255.0 / 1023.0;
            assert!((fait - voulu).abs() < 0.3, "point {i}, couleur {k} : {fait:.2} au lieu de {voulu:.2}");
        }
    }
}

/// Les 256 niveaux, sur trois couleurs mêlées : une plage unie ressort au niveau près, sans arrondi qui dérive.
/// Sinon la première image attend ses dessins, 50 à 200 ms, sur le fil qui la présente.
#[test]
fn les_dessins_connus_sont_prets_avant_la_premiere_image() {
    let mut banc = Banc::neuf();
    banc.passe.preparer();
    let cles: Vec<(i32, u32)> = banc.passe.programmes.iter().map(|p| (p.0, p.1)).collect();
    assert_eq!(cles.len(), 9, "{cles:?}");
    assert!(banc.passe.programmes.iter().all(|p| p.2.is_some()), "un dessin refusé");
    // Son écran : du 2K vers 1920 x 1080, vers la chaîne d'images ou vers l'image de la netteté.
    let points = hasard(128 * 72);
    for format in [RGBA, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM] {
        banc.reduire(&points, ([128, 72], RGBA), ([96, 54], format));
    }
    assert_eq!(banc.passe.programmes.len(), 9, "un dessin a encore été fait à l'image");
}

#[test]
fn une_image_unie_reste_intacte() {
    let mut banc = Banc::neuf();
    let (de, vers) = ([320, 240], [240, 180]);
    let couleur = |v: usize| [v as u8, 255 - v as u8, (v * 7 % 256) as u8, (v * 3 % 256) as u8];
    // Seize cases sur seize, de vingt texels sur quinze.
    let points: Points = (0..240).flat_map(|y| (0..320).map(move |x| couleur(y / 15 * 16 + x / 20))).collect();
    let faits = banc.reduire(&points, (de, RGBA), (vers, RGBA));
    let mut vus = 0;
    for v in 0..256 {
        // Les points dont tous les texels lus (quatre de chaque côté) sont dans la case.
        for y in 0..180 {
            for x in 0..240 {
                let dedans = |i: usize, case: usize, cote: usize| {
                    let c = (i as f64 + 0.5) * 4.0 / 3.0;
                    c - 4.0 >= (case * cote) as f64 && c + 4.0 <= ((case + 1) * cote) as f64
                };
                if dedans(x, v % 16, 20) && dedans(y, v / 16, 15) {
                    assert_eq!(faits[y * 240 + x], couleur(v), "niveau {v}, point {x} {y}");
                    vus += 1;
                }
            }
        }
    }
    assert!(vus > 256 * 20, "{vus}");
}

/// Un trait d'un texel, droit ou couché, aux quatre places qu'il peut avoir : jamais moins de 58 niveaux de son fond quand il
/// est sombre (la surface d'un point d'écran en donnerait 46), 89 quand il est clair ; la réduction de Windows en laisse 65.
#[test]
fn un_trait_fin_reste_visible() {
    let mut banc = Banc::neuf();
    let (de, vers) = ([64, 64], [48, 48]);
    for (fond, trait_, voulus) in [(60, 190, [105, 89, 89, 105]), (190, 60, [79, 58, 58, 79])] {
        for couche in [false, true] {
            for (place, voulu) in voulus.iter().enumerate() {
                let points: Points = (0..64 * 64)
                    .map(|i| gris(if (if couche { i / 64 } else { i % 64 }) == 32 + place { trait_ } else { fond }))
                    .collect();
                let faits = banc.reduire(&points, (de, RGBA), (vers, RGBA));
                for rang in 0..48 {
                    let au_long = |i: usize| if couche { i * 48 + rang } else { rang * 48 + i };
                    let marque = (0..48).map(|i| i32::from(faits[au_long(i)][0].abs_diff(fond))).max().unwrap();
                    assert!((marque - voulu).abs() <= 1, "fond {fond}, couché {couche}, place {place}, rang {rang} : {marque} au lieu de {voulu}");
                }
            }
        }
    }
}

/// Des bords et des traits dans douze directions, deux niveaux : rien ne sort des deux niveaux, et un aplat le reste à deux
/// points du bord.
#[test]
fn aucun_halo_autour_d_un_bord() {
    let mut banc = Banc::neuf();
    let (de, vers) = ([128, 128], [96, 96]);
    for direction in 0..12 {
        let (sin, cos) = (PI * (f64::from(direction) + 0.37) / 12.0).sin_cos();
        for epais in [0.5, 200.0] {
            // La part du texel que couvre la forme, en lumière.
            let couvert = |i: usize| {
                let (x, y) = ((i % 128) as f64 - 63.5, (i / 128) as f64 - 63.5);
                let d = x * cos + y * sin;
                (d + epais + 0.5).clamp(0.0, 1.0).min((if epais > 100.0 { 0.5 } else { epais + 0.5 } - d).clamp(0.0, 1.0))
            };
            let melange = |part: f64| (60.0_f64.powi(2) * (1.0 - part) + 190.0_f64.powi(2) * part).sqrt().round() as u8;
            let points: Points = (0..128 * 128).map(|i| gris(melange(couvert(i)))).collect();
            let faits = banc.reduire(&points, (de, RGBA), (vers, RGBA));
            let (bas, haut) = faits.iter().fold((255, 0), |(b, h), p| (p[0].min(b), p[0].max(h)));
            assert!(bas >= 60 && haut <= 190, "direction {direction}, épaisseur {epais} : de {bas} à {haut}");
            assert!(faits.iter().filter(|p| p[0] > 60).count() > 60, "la forme a disparu");
        }
    }
}

/// Un texel clair sur deux : trop fin pour l'écran, il devient un gris uni, à la clarté que l'œil en aurait (143 à la courbe
/// exacte d'un écran, 141 à la nôtre) ; le filtre d'avant donnait 125.
#[test]
fn un_damier_devient_un_gris_juste() {
    let mut banc = Banc::neuf();
    let points: Points = (0..96 * 96).map(|i| gris(if (i % 96 + i / 96) % 2 == 0 { 60 } else { 190 })).collect();
    let faits = banc.reduire(&points, ([96, 96], RGBA), ([72, 72], RGBA));
    for y in 4..68 {
        for x in 4..68 {
            assert!((139..=142).contains(&faits[y * 72 + x][0]), "{} en {x} {y}", faits[y * 72 + x][0]);
        }
    }
}

/// Le journal dit ce que la réduction coûte à la carte : une place est relue quand son tour revient.
#[test]
fn la_carte_dit_son_temps() {
    let mut banc = Banc::neuf();
    let points = hasard(64 * 48);
    for _ in 0..PLACES + 2 {
        banc.reduire(&points, ([64, 48], RGBA), ([48, 36], RGBA));
    }
    let (combien, somme, long) = banc.passe.temps;
    assert_eq!(combien, 2);
    assert!(somme > 0.0 && long <= somme, "{somme} us, au plus {long}");
}

/// Ce qui n'est pas pour nous est refusé avant d'avoir touché la liste.
#[test]
fn le_reste_est_laisse_au_chemin_d_avant() {
    let mut banc = Banc::neuf();
    let neuve = |taille, format, etat| image(&banc.device, taille, format, etat);
    let (lisible, virgule) = (D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, DXGI_FORMAT_R16G16B16A16_FLOAT);
    let (lue, ecrite) = (neuve([64, 48], RGBA, lisible), neuve([48, 36], RGBA, CIBLE));
    let (lue_v, ecrite_v) = (neuve([64, 48], virgule, lisible), neuve([48, 36], virgule, CIBLE));
    let autre = DXGI_FORMAT_B8G8R8A8_UNORM;
    for (image, sortie, pourquoi) in [
        ((&lue, [64, 48], RGBA), (&lue, [64, 48], RGBA), "rien à réduire"),
        ((&lue, [64, 48], RGBA), (&ecrite, [48, 35], RGBA), "la cible n'a pas cette taille"),
        ((&lue, [65, 48], RGBA), (&ecrite, [48, 36], RGBA), "l'image n'a pas cette taille"),
        ((&lue, [64, 48], RGBA), (&ecrite, [48, 36], autre), "la cible a un autre format"),
        ((&lue, [64, 48], autre), (&ecrite, [48, 36], RGBA), "l'image a un autre format"),
        ((&lue_v, [64, 48], virgule), (&ecrite, [48, 36], RGBA), "des nombres à virgule"),
        ((&lue, [64, 48], RGBA), (&ecrite_v, [48, 36], virgule), "un écran HDR"),
    ] {
        // SAFETY: une liste ouverte, des images vivantes.
        assert!(!unsafe { banc.passe.poser(&banc.liste, image, sortie) }, "{pourquoi}");
    }
    assert_eq!((banc.passe.faites, banc.passe.programmes.len()), (0, 0));
    banc.envoyer();
}

/// Les essais qui veulent un programme à eux (le réglage n'est lu qu'une fois, la vérification de Direct3D prend tout), relancés
/// à part, toujours sur la carte logicielle.
#[test]
fn seuls_dans_leur_programme() {
    let reglage = ("LARP_HNH_ECRAN_JUSTE", "1");
    let essais: [(&str, &[(&str, &str)]); 3] =
        [("direct3d_ne_trouve_rien_a_redire", &[]), ("par_le_dessin_du_jeu", &[]), ("par_le_dessin_du_jeu", &[reglage])];
    for (essai, reglages) in essais {
        let nom = format!("hnh_ecran::essais::{essai}");
        let mut enfant = std::process::Command::new(std::env::current_exe().unwrap());
        for absent in [reglage.0, "LARP_HNH_FLIP", "LARP_HNH_FLIP_GENERATION"] {
            enfant.env_remove(absent);
        }
        let enfant = enfant.args([nom.as_str(), "--exact", "--ignored", "--nocapture", "--test-threads=1"]);
        let fini = enfant.env("HNH_SANS_CARTE", "1").env("HNH_CARTE_LOGICIELLE", "1").envs(reglages.iter().copied()).output().unwrap();
        let texte = [fini.stdout, fini.stderr].map(|o| String::from_utf8_lossy(&o).into_owned()).concat();
        assert!(fini.status.success() && texte.contains("1 passed;"), "{essai}, {reglages:?} :\n{texte}");
        texte.lines().filter(|l| l.contains("écran juste : ")).for_each(|l| println!("{l}"));
    }
}

/// Le dessin que `Host::present` et la liste du DLSS-G appellent, avec le moteur entier : le réglage posé, il fait notre
/// réduction, et la chaîne garde la taille de l'écran ; absent, celle d'avant.
#[test]
#[ignore = "HNH : lancé par `seuls_dans_leur_programme`"]
fn par_le_dessin_du_jeu() {
    let host = crate::host::host().expect("la carte logicielle de ce Windows ne suffit pas au moteur");
    let mut banc = Banc::sur(host.device.clone());
    let (de, vers) = ([96, 72], [72, 54]);
    let points = hasard(de[0] * de[1]);
    let lue = banc.monter(de, RGBA, &points);
    let ecrite = image(&banc.device, vers, RGBA, CIBLE);
    assert!(crate::planes::record_scaled(host, &banc.liste, &ecrite, vers, RGBA, &lue, RGBA, de, false));
    banc.passer(&ecrite, CIBLE, D3D12_RESOURCE_STATE_COPY_SOURCE);
    let faits = banc.recopier(&ecrite, None);
    let ecart = plus_grand_ecart(&faits, &attendu(&points, de, vers));
    println!("écran juste : réglage {}, {ecart:.2} niveaux d'écart au plus avec notre calcul", voulu());
    assert_eq!(ecart < 0.7, voulu());
    assert_eq!(crate::hnh_flip::sert(), voulu());
    assert_eq!((0..10 * RELIRE).filter(|_| a_relire()).count(), if voulu() { 10 } else { 0 });
}

/// Les deux chemins du jeu, avec les états que `crate::dlssfg` et `Host::present` posent, sous la vérification de Direct3D.
#[test]
#[ignore = "HNH : lancé par `seuls_dans_leur_programme`"]
fn direct3d_ne_trouve_rien_a_redire() {
    // SAFETY: la couche de vérification, demandée avant toute carte.
    unsafe {
        let mut couche: Option<ID3D12Debug> = None;
        if D3D12GetDebugInterface(&mut couche).is_err() {
            println!("écran juste : ce Windows n'a pas la vérification de Direct3D, rien à essayer");
            return;
        }
        let couche = couche.unwrap();
        couche.EnableDebugLayer();
        couche.cast::<ID3D12Debug1>().unwrap().SetEnableGPUBasedValidation(true);
    }
    let mut banc = Banc::neuf();
    let (de, vers) = ([128, 72], [96, 54]);
    let points = hasard(de[0] * de[1]);
    let jeu = banc.monter(de, RGBA, &points);
    let donnee = image(&banc.device, vers, RGBA, REPOS);
    let chaine = image(&banc.device, vers, RGBA, D3D12_RESOURCE_STATE_PRESENT);
    let mut temoin = None;
    for n in 0..PLACES + 6 {
        // Avec le DLSS-G : l'image qu'il reçoit, puis sa copie dans la chaîne ; sans lui : droit dans la chaîne.
        banc.passer(&chaine, D3D12_RESOURCE_STATE_PRESENT, CIBLE);
        if n % 2 == 0 {
            banc.passer(&donnee, REPOS, CIBLE);
            // SAFETY: une liste ouverte, des images vivantes, la carte attendue avant la fin.
            assert!(unsafe { banc.passe.poser(&banc.liste, (&jeu, de, RGBA), (&donnee, vers, RGBA)) });
            banc.passer(&donnee, CIBLE, REPOS);
            banc.passer(&chaine, CIBLE, D3D12_RESOURCE_STATE_COPY_DEST);
            // SAFETY: deux images de même taille et de même format.
            unsafe { banc.liste.CopyResource(&chaine, &donnee) };
            banc.passer(&chaine, D3D12_RESOURCE_STATE_COPY_DEST, CIBLE);
        } else {
            // SAFETY: la même.
            assert!(unsafe { banc.passe.poser(&banc.liste, (&jeu, de, RGBA), (&chaine, vers, RGBA)) });
        }
        banc.passer(&chaine, CIBLE, D3D12_RESOURCE_STATE_COPY_SOURCE);
        let vue = banc.recopier(&chaine, None);
        banc.passer(&chaine, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_PRESENT);
        // Les deux chemins montrent la même image.
        assert_eq!(&vue, temoin.get_or_insert_with(|| vue.clone()), "image {n}");
    }
    banc.envoyer();
    let messages: ID3D12InfoQueue = banc.device.cast().unwrap();
    // SAFETY: chaque message est lu dans une mémoire de sa taille.
    let dits: Vec<String> = unsafe {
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
    };
    assert!(dits.is_empty(), "{} messages :\n{}", dits.len(), dits.join("\n"));
    println!("écran juste : {} réductions, la vérification de Direct3D ne dit rien", banc.passe.faites);
}
