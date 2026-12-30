use super::*;

#[test]
fn eteint_sans_reponse_claire() {
    for non in [None, Some(""), Some("0"), Some("off"), Some("compte"), Some("2")] {
        assert!(!demande(non), "{non:?}");
    }
    for oui in ["1", " on ", "true", "yes"] {
        assert!(demande(Some(oui)), "{oui}");
    }
}

#[test]
fn seules_les_vues_des_reserves_d_avant_partent() {
    let mut p = Perimees::default();
    p.noter(1, vec![10, 11]);
    p.noter(2, vec![20]);
    p.noter(1, vec![12]);
    p.noter(3, Vec::new());
    assert!(p.prendre(1).is_empty(), "la reserve 1 est encore celle du jeu");
    assert_eq!(p.prendre(2), [10, 11, 12]);
    assert!(p.prendre(2).is_empty(), "une fois prises, elles ne reviennent pas");
    assert_eq!(p.prendre(9), [20]);
    assert!(p.0.is_empty());
}

#[test]
fn le_banc_demande_a_l_heure_et_une_fois() {
    assert_eq!(lire(Some("64, 60")), [60, 64]);
    for rien in [None, Some(""), Some("60,x"), Some("-5"), Some("1,2,3,4,5,6,7,8,9")] {
        assert!(lire(rien).is_empty(), "{rien:?}");
    }
    let h = lire(Some("60,64,64"));
    assert_eq!([0, 59, 60, 63, 64, 5000].map(|s| dues(&h, s)), [0, 0, 1, 1, 3, 3]);
    assert_eq!(dues(&[], 5000), 0);
}

#[test]
fn la_ligne_dit_ce_qui_a_ete_rendu() {
    let avant = Etat { prise: 11_467, budget: 15_062, textures: 3170 };
    let apres = Etat { prise: 11_500, budget: 15_209, textures: 3180 };
    let s = Suivi { image: 5, avant, plus_haut: 14_100, mortes: 655, vues: 4312, videes: 2100, vide_a: 3 };
    let l = ligne(2, true, &s, apres);
    for dit in ["n° 2", "655 cibles", "4312 vues", "2100 emplacements vidés 3 images", "11467 Mio avant, 14100 au plus haut, 11500 après", "3170 puis 3180"] {
        assert!(l.contains(dit), "{dit} : {l}");
    }
    let l = ligne(1, false, &s, apres);
    assert!(l.contains("éteint") && !l.contains("655") && l.contains("14100 au plus haut"), "{l}");
}

/// Sur la carte logicielle de Windows : la plus basse priorité se donne à une cible en ressource à elle, et la cible reste ce
/// qu'elle était. Une ressource posée dans un tas est refusée : le jeu n'en donne pas ici, et rien ne casse.
#[test]
fn une_cible_rendue_prend_la_plus_basse_priorite() {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 64,
        Height: 64,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let carte = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    // SAFETY: des créations simples sur la carte logicielle ; tout vit jusqu'à la fin de l'essai.
    unsafe {
        let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let logicielle: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&logicielle, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let mut cible: Option<ID3D12Resource> = None;
        device
            .CreateCommittedResource(&carte, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_RENDER_TARGET, None, &mut cible)
            .unwrap();
        let cible = cible.unwrap();
        assert!(ecarter(&cible));
        assert_eq!(cible.GetDesc().Width, 64);
        assert!(device.GetDeviceRemovedReason().is_ok());
    }
}

/// Le mal et son remède, de bout en bout : quatre cibles dans la réserve du jeu, chacune montrée par une place d'un vrai tas de
/// vues ; le jeu les rend, refait sa réserve et y pose la suivante ; trois images plus tard, un envoi. Réglage absent, les places
/// tiennent encore les anciennes et leur mémoire reste prise (le mal) ; allumé, elles ne montrent plus rien et tout est rendu.
/// Seul dans son programme, sur la carte logicielle de Windows : `HNH_SANS_CARTE=1 HNH_CARTE_LOGICIELLE=1`, avec puis sans
/// `LARP_HNH_REFONTE_PROPRE=1`. `HNH_REFONTE_PANNE=1` : le jeu ne refait pas sa réserve, et rien ne doit partir.
#[test]
#[ignore = "essai HNH : seul, la carte logicielle de Windows suffit"]
fn les_cibles_rendues_partent_a_la_refonte() {
    use crate::object::{S_OK, This};
    const COTE: u32 = 512;
    const CIBLES: usize = 4;
    // Une cible de 512 x 512 à 8 octets par point.
    const CHACUNE: u64 = 2 << 20;
    const RESERVE: usize = 16 << 20;
    let host = crate::host::offline_host().expect("une carte D3D12");
    let panne = std::env::var("HNH_REFONTE_PANNE").is_ok_and(|v| v == "1");
    let base = (vec![0u8; 3 * RESERVE].leak().as_ptr() as usize).next_multiple_of(1 << 16);
    // Les arguments de la réserve du jeu (`crate::regions`, `POOL`).
    let reserver = |n: usize| crate::regions::reserved(base + n * RESERVE, RESERVE, 0x2040_2000, 0x23, 0x2404, false);
    let cible = |a: usize| -> This {
        // Une image à deux dimensions, RGBA à 16 bits, où l'on dessine.
        let mots: [u32; 14] = [3, 0, 0, 0, COTE, 0, COTE, 1 | 1 << 16, 10, 1, 0, 0, 1, 0];
        let mut faite: This = std::ptr::null();
        let jeu = 1usize as This;
        let r = crate::resource::create_at_address(
            jeu, a as u64, mots.as_ptr().cast(), 0, std::ptr::null(), &crate::resource::PAGEABLE_IIDS[0], &mut faite,
        );
        assert!(r == S_OK && !faite.is_null(), "{r:#x}");
        faite
    };
    let rendre = |c: This| {
        // SAFETY: un objet à nous, une fois ; la troisième fonction de sa table est celle qui le rend.
        let reste = unsafe { std::mem::transmute::<*const (), extern "system" fn(This) -> u32>(*(*c).table().add(2))(c) };
        assert_eq!(reste, 0);
    };
    let prises = || crate::hostmem::now().pools[Pool::Textures as usize][Place::Card as usize];
    let tas = crate::descriptor::hnh_tas_de_vues(64);
    let montree = |i: usize| tas.host().unwrap().hnh_montre(i as u32).0 != 0;

    crate::frame::begun_for_test(100);
    reserver(0);
    let avant = prises();
    let anciennes: Vec<This> = (0..CIBLES).map(|i| cible(base + i * (CHACUNE as usize))).collect();
    for (i, &c) in anciennes.iter().enumerate() {
        // Sa copie sur la carte naît à son premier usage (dans le jeu, un dessin) : une vue d'avant l'attendrait.
        assert!(crate::resource::host_copy(c).is_some());
        crate::descriptor::create_srv(std::ptr::null(), c, std::ptr::null(), tas.handle(i as u32).unwrap());
        assert!(montree(i), "la place {i} montre sa cible");
    }
    host.execute(&[]);
    let pleines = prises();
    assert!(pleines >= avant + CIBLES as u64 * CHACUNE, "{avant} puis {pleines}");

    anciennes.into_iter().for_each(rendre);
    if !panne {
        reserver(1);
    }
    let suivante = cible(base + if panne { CIBLES * CHACUNE as usize } else { RESERVE });
    host.execute(&[]);
    assert!((0..CIBLES).all(montree), "avant trois images, des listes du jeu peuvent encore venir");
    crate::frame::begun_for_test(103);
    // Le premier vide les places, le suivant enterre ce qu'il a rendu.
    host.execute(&[]);
    host.execute(&[]);

    let (restent, apres) = ((0..CIBLES).filter(|&i| montree(i)).count(), prises());
    println!(
        "REFONTE;reglage {};panne {panne};places qui montrent une cible morte : {restent} sur {CIBLES};\
         textures a nous, Mio : {} avant, {} pleines, {} apres la refonte",
        proprement(), avant >> 20, pleines >> 20, apres >> 20
    );
    if proprement() && !panne {
        assert_eq!(restent, 0, "une place tient encore une cible morte");
        assert!(apres <= pleines - CIBLES as u64 * CHACUNE + 2 * CHACUNE, "{pleines} puis {apres}");
    } else {
        assert_eq!(restent, CIBLES, "sans le reglage, rien ne change");
        assert!(apres >= pleines, "{pleines} puis {apres}");
    }
    rendre(suivante);
}
