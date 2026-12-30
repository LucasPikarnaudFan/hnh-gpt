use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R16G16B16A16_FLOAT;

use super::*;
use crate::rr::View;

const RENDU: [u32; 2] = [1968, 1104];
const IMAGE: Image = Image { profondeur: 0, vecteurs: 0, echelle: [1.0; 2], plans: [0.15, 8000.0], inversee: true, simples: true };
const NULLE_PART: Place = Place { ecrire: std::ptr::null_mut(), lire: 0 };

/// Une caméra droite, qui a avancé de `pas` mètres depuis l'image d'avant.
fn cameras(pas: f32) -> DuJeu {
    let droite = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let mut deux = [0.0; 32];
    let avant = &mut deux[16..];
    (avant[0], avant[5], avant[11], avant[15]) = (1.35, 2.41, -1.0, pas);
    (View { world_to_view: droite, view_to_world: droite, position: [0.0; 3], scale: [1.35, 2.41] }, deux)
}

fn nombres(pas: f32) -> [u32; MOTS] {
    let (vue, deux) = cameras(pas);
    Cameras::de(&vue, &deux, IMAGE.plans, IMAGE.inversee).unwrap().mots(RENDU, IMAGE.echelle)
}

fn copie(serie: u64, pas: f32) -> Copie {
    Copie { serie, texture: 7, cameras: Some(cameras(pas)) }
}

/// Ce qu'un DLSS écrit quand il croit trouver la copie `serie`, dont la caméra a avancé d'autant de mètres.
fn lecture(serie: u64, place: Place) -> Lecture {
    Lecture { serie, texture: 7, place, mots: nombres(serie as f32), render: RENDU, image: IMAGE }
}

#[test]
fn un_dlss_ne_trouve_que_la_copie_partie_depuis_celui_d_avant() {
    let mut e = Envois::neufs();
    let mut dlss = |copies: &[u64]| {
        copies.iter().for_each(|&serie| e.copie(copie(serie, 0.0)));
        e.dlss().map(|c| c.serie)
    };
    assert_eq!(dlss(&[]), None);
    for image in 1..4 {
        assert_eq!(dlss(&[image]), Some(image));
    }
    // Le jeu n'a pas refait ses reflets : la copie d'avant ne ressert pas, ni à cette image ni à la suivante.
    assert_eq!([dlss(&[]), dlss(&[])], [None, None]);
    // Deux copies avant le même DLSS : la carte y trouve la seconde.
    assert_eq!([dlss(&[4, 5]), dlss(&[])], [Some(5), None]);
}

#[test]
fn les_nombres_suivent_la_copie_que_la_carte_trouve() {
    let l = lecture(1, NULLE_PART);
    assert_eq!(l.nombres(Some(&copie(1, 1.0))), Ok(None));
    assert_ne!(nombres(1.0), nombres(2.0));
    assert_eq!(l.nombres(Some(&copie(2, 2.0))), Ok(Some(nombres(2.0))));
    // Rien de neuf, une texture d'une autre taille, une caméra absente ou qui saute de 60 mètres : pas de reflet.
    assert!(l.nombres(None).is_err());
    assert!(l.nombres(Some(&Copie { texture: 8, ..copie(2, 2.0) })).is_err());
    assert!(l.nombres(Some(&Copie { cameras: None, ..copie(2, 2.0) })).is_err());
    assert_eq!(l.nombres(Some(&copie(2, 60.0))), Err("la camera a saute"));
}

#[test]
fn chaque_liste_rend_ce_qu_elle_porte_et_les_jetees_s_en_vont() {
    let mut e = Envois::neufs();
    e.ajouter(1, Porte::Copie(copie(1, 0.0), None));
    e.ajouter(2, Porte::Dlss(Dlss::default()));
    e.ajouter(1, Porte::Copie(copie(2, 0.0), None));
    assert!(e.de(3).is_empty());
    let series: Vec<u64> = e.de(1).iter().map(|porte| if let Porte::Copie(c, _) = porte { c.serie } else { 0 }).collect();
    assert_eq!((series, e.en_route.len()), (vec![1, 2], 1));
    for liste in 10..200 {
        e.ajouter(liste, Porte::Dlss(Dlss::default()));
    }
    assert_eq!((e.en_route.len(), e.en_route[0].0), (AU_PLUS, 200 - AU_PLUS as u64));
}

#[test]
fn sans_reglage_rien_n_est_garde_ni_suivi() {
    assert!(!voulue());
    assert!(verrou(&DERNIER).is_none() && dernier(1).is_none());
    assert_eq!((EN_ROUTE.load(Relaxed), verrou(&ENVOIS).en_route.len()), (0, 0));
}

#[test]
fn la_ligne_de_la_minute_dit_les_copies_et_les_etats() {
    let (mut m, debut) = (Minute::neuve(), Instant::now());
    let mut phrases = Vec::new();
    for i in 0..3 {
        m.copies += 1;
        m.etat("reflets au DLSS", Some(if i == 0 { 1 } else { barriers::LAYOUT_UNDEFINED }));
        m.etat("albedo", Some(barriers::LAYOUT_SHADER_RESOURCE));
        phrases.extend(m.image(debut + UNE_MINUTE * i / 2));
    }
    assert_eq!(phrases, [
        "reflets gardes 3 fois pour 3 images, camera remise a l'envoi 0 fois ; etats exacts : albedo lisible 3, reflets au DLSS \
         indefini 2, reflets au DLSS lisible 1"
    ]);
    assert_eq!((m.images, m.etats.len()), (0, 0));
    let noms = [None, Some(0), Some(2), Some(3), Some(7), Some(u32::MAX)].map(nom_de_l_etat);
    assert_eq!(noms, ["inconnu", "lisible", "en rendu", "en ecriture", "en copie", "indefini"]);
}

/// Seul dans son programme (`-- --ignored --exact`). `HNH_SANS_CARTE=1 HNH_CARTE_LOGICIELLE=1` : la carte logicielle de Windows ; sans
/// eux, la vraie carte.
#[test]
#[ignore = "ouvre une carte : missions/rendus/r8-reflets.md"]
fn la_copie_garde_les_points_que_le_jeu_ecrase_ensuite() {
    use barriers::{ACCESS_COPY_DEST, ACCESS_COPY_SOURCE, LAYOUT_SHADER_RESOURCE, WHOLE, around, record_textures};
    // SAFETY: rien d'autre ne tourne encore dans ce programme.
    unsafe { std::env::set_var("LARP_HNH_REFLETS_MOUVEMENT", "1") };
    let host = crate::host::host().expect("une carte");
    let device = &host.device;
    let [large, haut] = RENDU;
    let (ligne, pas) = (large as usize * 8, (large * 8).next_multiple_of(256));
    let octets = u64::from(pas) * u64::from(haut);
    // Deux images que le jeu écrit l'une après l'autre dans la même texture ; nous gardons la première.
    let images = [3u32, 11].map(|graine| {
        let (tampon, debut) = montant(device, octets).unwrap();
        for mot in 0..octets as usize / 4 {
            // SAFETY: dans le tampon.
            unsafe { debut.cast::<u32>().add(mot).write((mot as u32).wrapping_mul(2_654_435_761).wrapping_add(graine)) };
        }
        tampon
    });
    let texture = |t: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        pResource: ManuallyDrop::new(Some(t.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let forme = D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R16G16B16A16_FLOAT, Width: large, Height: haut, Depth: 1, RowPitch: pas };
    let tampon = |t: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        pResource: ManuallyDrop::new(Some(t.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: 0, Footprint: forme } },
    };
    let jeu = super::super::convert::create_texture(device, RENDU, DXGI_FORMAT_R16G16B16A16_FLOAT).unwrap();
    let source = Arc::new(HostTexture::new(jeu.clone(), 1));
    let retour = crate::dlss::hnh_couleur::tampon(device, D3D12_HEAP_TYPE_READBACK, octets).unwrap();
    let liste = host.new_list().unwrap();
    // Une copie d'une texture vers l'autre lieu, ses barrières autour.
    let copier_avec = |t: &ID3D12Resource, acces: u32, faire: &dyn Fn()| {
        let [aller, revenir] = around(t, WHOLE, LAYOUT_SHADER_RESOURCE, acces);
        record_textures(&liste.list, &[aller]);
        faire();
        record_textures(&liste.list, &[revenir]);
    };
    // SAFETY: une liste ouverte, des ressources qui vivent jusqu'à la fin de l'essai.
    let monter = |image: &ID3D12Resource| unsafe { liste.list.CopyTextureRegion(&texture(&jeu), 0, 0, 0, &tampon(image), None) };
    let gardee = Mutex::new(None);
    copier_avec(&jeu, ACCESS_COPY_DEST, &|| monter(&images[0]));
    copier_avec(&jeu, ACCESS_COPY_SOURCE, &|| *verrou(&gardee) = Some(copier(&liste, device, &source).unwrap()));
    copier_avec(&jeu, ACCESS_COPY_DEST, &|| monter(&images[1]));
    let gardee = verrou(&gardee).take().unwrap();
    assert_eq!((gardee.taille, gardee.format, gardee.serie), (RENDU, DXGI_FORMAT_R16G16B16A16_FLOAT, 1));
    copier_avec(&gardee.texture, ACCESS_COPY_SOURCE, &|| {
        // SAFETY: comme `monter`.
        unsafe { liste.list.CopyTextureRegion(&tampon(&retour), 0, 0, 0, &texture(&gardee.texture), None) }
    });
    // SAFETY: une file à nous ; la carte a fini avant qu'on lise.
    let lus = unsafe {
        liste.list.Close().unwrap();
        let sorte = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let file: ID3D12CommandQueue = device.CreateCommandQueue(&sorte).unwrap();
        let fini: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        file.ExecuteCommandLists(&[Some(liste.list.cast().unwrap())]);
        file.Signal(&fini, 1).unwrap();
        fini.SetEventOnCompletion(1, Default::default()).unwrap();
        let mut lus = std::ptr::null_mut();
        retour.Map(0, None, Some(&mut lus)).unwrap();
        std::slice::from_raw_parts(lus.cast::<u32>(), octets as usize / 4)
    };
    for (y, points) in lus.chunks(pas as usize / 4).enumerate() {
        let debut = y * pas as usize / 4;
        let juste = |(x, &v): (usize, &u32)| v == ((debut + x) as u32).wrapping_mul(2_654_435_761).wrapping_add(3);
        assert!(points[..ligne / 4].iter().enumerate().all(juste), "la ligne {y} n'est pas celle de la premiere image");
    }

    // À l'envoi, dans l'ordre du jeu : la copie prévue, puis aucune de neuve, puis une autre que celle prévue.
    let copie_de = |serie: u64| {
        let l = host.new_list().unwrap();
        suivre(l.id(), Porte::Copie(copie(serie, serie as f32), None));
        l
    };
    let dlss = || {
        let l = host.new_list().unwrap();
        passage(&l);
        let ici = place(&l, device).unwrap();
        ici.poser(&lecture(1, ici).mots);
        lire(&l, lecture(1, ici));
        (l, ici)
    };
    // SAFETY: une place à la liste, que rien d'autre n'écrit.
    let lus = |ici: Place| unsafe { ici.ecrire.cast::<[u32; MOTS]>().read() };
    let (un, (deux, ici)) = (copie_de(1), dlss());
    let _ = [&un, &deux].map(envoyee);
    assert_eq!(lus(ici), nombres(1.0));
    let (trois, ici) = dlss();
    envoyee(&trois);
    assert_eq!(lus(ici), hnh_mouvement::sans_reflets(nombres(1.0)));
    let (quatre, (cinq, ici)) = (copie_de(2), dlss());
    let _ = [&quatre, &cinq].map(envoyee);
    assert_eq!((lus(ici), EN_ROUTE.load(Relaxed)), (nombres(2.0), 0));

    // L'état exact d'une texture à un endroit de sa liste : après les états d'avant, pas ceux d'après.
    let l = host.new_list().unwrap();
    l.stated(&source, WHOLE, barriers::LAYOUT_UNORDERED_ACCESS, true);
    let notes = l.etats_notes();
    l.stated(&source, WHOLE, barriers::LAYOUT_UNDEFINED, false);
    let etats = [0, notes, l.etats_notes()].map(|n| l.etat_a(&source, n));
    assert_eq!(etats, [Some(1), Some(barriers::LAYOUT_UNORDERED_ACCESS), Some(barriers::LAYOUT_UNDEFINED)]);
}
