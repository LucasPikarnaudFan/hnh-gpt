use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_NONE, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_STATE_COMMON,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_BC7_UNORM, DXGI_SAMPLE_DESC};

use super::*;
use crate::bufobj::{Heap, Object};
use crate::hnh_essais::forcer;

/// Des nombres au hasard, les mêmes à chaque fois.
struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    /// La longueur d'un objet : surtout de 1 à 600 Kio, parfois jusqu'à 6 Mio.
    fn longueur(&mut self) -> u64 {
        1 + if self.sous(20) == 0 { self.sous(6 << 20) } else { self.sous(600 << 10) }
    }
}

fn places(blocs: &Blocs<u32>, n: usize) -> Vec<(u64, u64)> {
    blocs.blocs[n].as_ref().unwrap().libres.iter().map(|(&a, &l)| (a, l)).collect()
}

#[test]
fn les_places_se_reunissent() {
    let t = Instant::now();
    let mut blocs = Blocs::aucun();
    assert_eq!(blocs.prendre(PAS), None);
    assert!(blocs.manque());
    blocs.ajouter(1u32, t);
    let prises: Vec<_> = [3, 1, 2, 5].map(|n| (blocs.prendre(n * PAS).unwrap(), n * PAS)).into();
    assert_eq!(prises.iter().map(|p| p.0.1 / PAS).collect::<Vec<_>>(), [0, 3, 4, 6]);
    assert_eq!((blocs.ranges, blocs.libre()), (11 * PAS, BLOC - 11 * PAS));
    // Un trou d'une place, qui ne va qu'à une copie assez petite ; puis ses voisines, avant et après.
    blocs.rendre(0, 3 * PAS, PAS, t);
    assert_eq!(blocs.prendre(2 * PAS), Some((0, 11 * PAS)));
    assert_eq!(blocs.prendre(PAS), Some((0, 3 * PAS)));
    blocs.rendre(0, 3 * PAS, PAS, t);
    blocs.rendre(0, 0, 3 * PAS, t);
    blocs.rendre(0, 6 * PAS, 5 * PAS, t);
    assert_eq!(places(&blocs, 0), [(0, 4 * PAS), (6 * PAS, 5 * PAS), (13 * PAS, BLOC - 13 * PAS)]);
    blocs.rendre(0, 4 * PAS, 2 * PAS, t);
    blocs.rendre(0, 11 * PAS, 2 * PAS, t);
    assert_eq!(places(&blocs, 0), [(0, BLOC)]);
    assert_eq!(blocs.ranges, 0);
}

/// Un bloc vide reste dix secondes, et tant que les autres n'ont pas la place d'avance.
#[test]
fn un_bloc_vide_est_rendu_plus_tard() {
    let t = Instant::now();
    let mut blocs = Blocs::aucun();
    blocs.ajouter(1u32, t);
    let (n, ici) = blocs.prendre(BLOC).unwrap();
    blocs.ajouter(2, t);
    // Vide, mais c'est la seule place d'avance.
    assert_eq!(blocs.de_trop(t + 2 * VIDE), None);
    blocs.rendre(n, ici, BLOC, t + VIDE);
    // Le plus récent d'abord ; celui qui vient de se vider attend.
    assert_eq!(blocs.de_trop(t + VIDE), Some(2));
    assert_eq!(blocs.de_trop(t + 5 * VIDE), None);
    assert_eq!((blocs.gardes, blocs.prendre(PAS)), (BLOC, Some((0, 0))));
    // Un numéro rendu ressert.
    blocs.ajouter(3, t);
    assert!(blocs.blocs[1].is_some() && blocs.blocs.len() == 2);
}

/// La carte est pleine : aucun bloc de plus ne se fait. Un bloc qui se vide suffit au manque, et se rend à son heure.
#[test]
fn un_bloc_vide_efface_le_manque() {
    let t = Instant::now();
    let mut blocs = Blocs::aucun();
    blocs.ajouter(1u32, t);
    blocs.ajouter(2, t);
    let (un, deux) = (blocs.prendre(BLOC).unwrap(), blocs.prendre(BLOC).unwrap());
    assert_eq!(blocs.prendre(PAS), None);
    assert!(blocs.manque());
    blocs.rendre(deux.0, deux.1, BLOC, t);
    assert!(!blocs.manque(), "le bloc rendu a la place qui manquait");
    blocs.rendre(un.0, un.1, BLOC, t);
    assert!(!blocs.manque());
    assert_eq!(blocs.de_trop(t + VIDE), Some(2));
    // Le dernier est la place d'avance.
    assert_eq!(blocs.de_trop(t + VIDE), None);
}

/// Carte pleine : le premier bloc plein, un second se fait ; jamais plus de [`MARGE`] de vide en tout, même avec des trous.
#[test]
fn carte_pleine_un_bloc_de_plus_sans_garder_de_vide() {
    let t = Instant::now();
    let mut blocs = Blocs::aucun();
    assert!(blocs.serre(), "le premier");
    blocs.ajouter(1u32, t);
    let prises: Vec<_> = (0..BLOC / PAS).map(|_| blocs.prendre(PAS).unwrap()).collect();
    assert_eq!(blocs.prendre(PAS), None);
    assert!(blocs.manque() && blocs.serre());
    blocs.ajouter(2, t);
    assert!(!blocs.manque(), "64 Mio d'avance");
    // Une place sur deux rendue dans le premier : 96 Mio de vide en petits trous, et une grosse copie qui ne tient nulle part.
    prises.iter().step_by(2).for_each(|&(n, ici)| blocs.rendre(n, ici, PAS, t));
    assert!(blocs.prendre(BLOC).is_some());
    assert_eq!(blocs.prendre(2 * PAS), None);
    assert!(blocs.manque() && blocs.serre(), "32 Mio de vide : un bloc de plus tient dans la marge");
    blocs.ajouter(3, t);
    assert_eq!(blocs.libre(), BLOC / 2 + BLOC);
    assert_eq!(blocs.prendre(BLOC + PAS), None);
    assert!(!blocs.serre(), "96 Mio de vide : pas un de plus");
}

/// Des objets de toutes tailles qui vivent plus ou moins longtemps, un fil qui fait les blocs quand il en faut : jamais deux
/// copies au même endroit, presque toutes rangées, et des blocs qui restent dans leur limite.
#[test]
fn les_blocs_restent_dans_leur_limite() {
    for (cas, longue_vie) in [("vies courtes", 400u64), ("vies longues", 6_000)] {
        let debut = Instant::now();
        let (mut blocs, mut hasard) = (Blocs::aucun(), Hasard(longue_vie));
        let mut fins: BTreeMap<u64, Vec<(usize, u64, u64)>> = BTreeMap::new();
        let mut occupees: HashSet<(usize, u64)> = HashSet::new();
        let (mut sans, mut plus, mut rangees) = (0, 0, 0u64);
        for n in 0..30_000u64 {
            // Une copie toutes les dix millisecondes, environ.
            let t = debut + Duration::from_millis(10 * n);
            for (bloc, ici, octets) in fins.remove(&n).unwrap_or_default() {
                (0..octets / PAS).for_each(|k| assert!(occupees.remove(&(bloc, ici + k * PAS))));
                blocs.rendre(bloc, ici, octets, t);
            }
            let octets = hasard.longueur().next_multiple_of(PAS);
            match blocs.prendre(octets) {
                Some((bloc, ici)) => {
                    (0..octets / PAS).for_each(|k| assert!(occupees.insert((bloc, ici + k * PAS)), "{cas} : deux au même endroit"));
                    // Une sur vingt reste dix fois plus longtemps : elles tiennent leur bloc.
                    let vie = 1 + hasard.sous(longue_vie) * if n % 20 == 0 { 10 } else { 1 };
                    fins.entry(n + vie).or_default().push((bloc, ici, octets));
                    rangees += 1;
                }
                None => sans += 1,
            }
            if blocs.manque() {
                blocs.ajouter(n, t);
                assert!(blocs.gardes <= 2 * blocs.ranges + MARGE);
            }
            while blocs.de_trop(t).is_some() {}
            if n > 10_000 {
                plus = plus.max(blocs.gardes.saturating_sub(2 * blocs.ranges));
            }
        }
        println!(
            "{cas} : {rangees} rangées, {sans} sans place ; à la fin {} Mio rangés dans {} blocs ; au plus {} Mio gardés au-delà du double",
            blocs.ranges >> 20, blocs.gardes / BLOC, plus >> 20
        );
        assert!(sans <= 40, "{cas} : {sans} sans place");
        assert!(plus <= MARGE, "{cas} : {} Mio au-delà du double", plus >> 20);
    }
}

#[test]
fn la_ligne_du_journal() {
    assert_eq!(texte(&[0; 10], [3, 1 << 20], 0, 0, 10.0), None);
    let c = [20, 6_000_000, 90_000, 12_000, 5, 1_500_000, 4_000_000, 3_000_000, 2, 1];
    assert_eq!(
        texte(&c, [1_200, 410_000_000], 250_000_000, 5 * BLOC, 10.0).unwrap(),
        "copies d'objets du décor faites (HNH, objets), par image : rangées 2.00 (0.600 Mo) en 4.5 µs chacune, la plus \
         longue 0.012 ms ; à part 0.50 (0.150 Mo) en 800.0 µs chacune, la plus longue 3.000 ms, dont essai allumé : sans \
         place 2, trop grosses 1 ; en tout : 1200 copies vivantes de 410 Mo, dont rangées 250 Mo dans 5 blocs de 64 Mio"
    );
}

/// Le fil des blocs, une seule fois.
fn avec_le_fil() {
    static FAIT: std::sync::Once = std::sync::Once::new();
    FAIT.call_once(|| demarrer(0xFFFF_0000));
}

fn a_part(octets: u64) -> Option<(ID3D12Resource, *mut u8)> {
    host()?.card_mapped_buffer_as(Pool::Copies, octets, true).filter(|(_, map)| !map.is_null())
}

/// Attend qu'une copie de `octets` ait sa place.
fn attendre_la_place(octets: u64) {
    let depuis = Instant::now();
    loop {
        let mut blocs = blocs();
        if let Some((n, ici)) = blocs.prendre(octets) {
            blocs.rendre(n, ici, octets, Instant::now());
            return;
        }
        drop(blocs);
        REVEIL.notify_one();
        assert!(depuis.elapsed() < Duration::from_secs(10), "aucun bloc ne vient");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// L'octet `i` de l'objet `n`.
fn motif(n: u64, i: usize) -> u8 {
    (n as u8).wrapping_mul(29).wrapping_add((i ^ i >> 8) as u8) | 1
}

/// Une image de l'essai de la carte : son numéro d'envoi, et ce que la carte a recopié, à relire.
struct Image {
    envoi: u64,
    lus: Vec<(u64, u64, u64, u64)>,
}

/// Des objets naissent, sont lus par la carte et meurent, trois images en vol, dans des places qui ont déjà servi : la
/// carte lit toujours les octets de l'objet, et des zéros après lui jusqu'au bout de sa place.
#[test]
#[ignore = "une vraie carte, seul dans son programme"]
fn la_carte_lit_les_octets_de_l_objet() {
    const IMAGES: u64 = 400;
    const EN_VOL: u64 = 3;
    const RELUE: u64 = 48 << 20;
    let host = host().expect("une carte");
    avec_le_fil();
    forcer(Essai::Objets, true);
    let relue = host.read_back_buffer(Pool::ReadBack, RELUE * EN_VOL).expect("de quoi relire");
    let mut vue = std::ptr::null_mut();
    // SAFETY: gardé ouvert jusqu'à la fin de l'essai.
    unsafe { relue.Map(0, None, Some(&mut vue)).unwrap() };
    let vue = vue as usize;
    let mut hasard = Hasard(27);
    let mut images: VecDeque<Image> = VecDeque::new();
    let mut vivants: Vec<(u64, ID3D12Resource)> = Vec::new();
    let mut deja: HashSet<u64> = HashSet::new();
    let (mut objets, mut resservies, mut octets_lus, mut faux) = (0u64, 0u64, 0u64, 0u64);
    let mut relire = |i: Image| {
        let depuis = Instant::now();
        while crate::host::finished() < i.envoi {
            assert!(depuis.elapsed() < Duration::from_secs(20), "la carte ne finit pas");
            std::thread::yield_now();
        }
        for (n, ou, len, octets) in i.lus {
            // SAFETY: ce que la carte a fini d'y écrire.
            let lu = unsafe { std::slice::from_raw_parts((vue as u64 + ou) as *const u8, octets as usize) };
            let bons = lu.iter().enumerate().filter(|&(i, &o)| o == if (i as u64) < len { motif(n, i) } else { 0 }).count();
            faux += octets - bons as u64;
            octets_lus += octets;
        }
    };
    for image in 0..IMAGES {
        if images.len() as u64 == EN_VOL {
            relire(images.pop_front().unwrap());
        }
        // Ceux dont c'est la fin, lâchés comme la couche les lâche.
        let (morts, restent): (Vec<_>, Vec<_>) = vivants.into_iter().partition(|v| v.0 <= image);
        vivants = restent;
        morts.into_iter().for_each(|m| crate::host::retire(m.1));
        let liste = host.new_list().unwrap();
        let (mut ou, mut lus) = (image % EN_VOL * RELUE, Vec::new());
        let fin = ou + RELUE;
        for _ in 0..24 {
            let len = hasard.longueur();
            let octets = len.next_multiple_of(PAS);
            if ou + octets > fin {
                break;
            }
            attendre_la_place(octets);
            let (tampon, map) = copie(octets, len, || panic!("une place l'attend")).unwrap();
            objets += 1;
            let bytes: Vec<u8> = (0..len as usize).map(|i| motif(objets, i)).collect();
            // SAFETY: la copie, ouverte, plus grande que l'objet ; un tampon et une place de relecture vivants.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), map, bytes.len());
                resservies += u64::from(!deja.insert(tampon.GetGPUVirtualAddress()));
                liste.list.CopyBufferRegion(&relue, ou, &tampon, 0, octets);
            }
            lus.push((objets, ou, len, octets));
            ou += octets;
            vivants.push((image + 1 + hasard.sous(12), tampon));
        }
        liste.note_gpu_work();
        liste.close();
        host.execute_late(vec![crate::list::Detached::of_test(liste)], vec![0], crate::queues::GRAPHICS, [0; 2]);
        images.push_back(Image { envoi: crate::host::started(), lus });
    }
    images.into_iter().for_each(&mut relire);
    vivants.into_iter().for_each(|v| crate::host::retire(v.1));
    println!("{objets} objets, dont {resservies} dans une place qui avait servi ; {} Mio relus, {faux} octets faux", octets_lus >> 20);
    assert_eq!(faux, 0);
    assert!(resservies > objets / 2);
    let depuis = Instant::now();
    while blocs().ranges != 0 {
        assert!(depuis.elapsed() < Duration::from_secs(10), "des places ne reviennent pas");
        std::thread::sleep(Duration::from_millis(1));
    }
    forcer(Essai::Objets, false);
}

/// Le vrai chemin : un objet du jeu, sa copie faite à la première lecture et écrite en place, lue par la carte, puis rendue
/// avec l'objet ; sans l'essai, avec, et sans de nouveau.
#[test]
#[ignore = "une vraie carte, seul dans son programme, avec LARP_OBJECT_DIRECT=1"]
fn la_copie_d_un_objet_du_jeu_est_rangee() {
    assert!(crate::bufobj::direct_wanted(), "avec LARP_OBJECT_DIRECT=1");
    let host = host().expect("une carte");
    avec_le_fil();
    attendre_la_place(PAS);
    let relue = host.read_back_buffer(Pool::ReadBack, 8 << 20).unwrap();
    let mut vue = std::ptr::null_mut();
    // SAFETY: gardé ouvert jusqu'à la fin de l'essai.
    unsafe { relue.Map(0, None, Some(&mut vue)).unwrap() };
    for (tour, range) in [false, true, true, false].into_iter().enumerate() {
        forcer(Essai::Objets, range);
        let len = 300_001 + 77_777 * tour;
        let base = crate::shadow::recopie::tests::un_tas(1 << 20, 0x3000);
        // SAFETY: un tas de l'essai, validé, à lui seul.
        let jeu = unsafe { std::slice::from_raw_parts_mut(base as *mut u8, len) };
        jeu.iter_mut().enumerate().for_each(|(i, o)| *o = motif(tour as u64 + 1, i));
        let objet = Object::new(base, len, 0, 0, Heap::Coherent, false, false);
        assert!(crate::bufobj::created(&objet).is_empty());
        crate::shadow::register_object(objet.clone());
        let avant = blocs().ranges;
        let copie = crate::shadow::find(base as u64, len as u64).expect("sa copie");
        assert!(crate::shadow::objdirect::carte(&copie).is_some(), "le processeur l'écrit en place");
        let octets = (len as u64).next_multiple_of(PAS);
        assert_eq!(blocs().ranges - avant, if range { octets } else { 0 });
        let liste = host.new_list().unwrap();
        // SAFETY: des étendues de tampons vivants.
        unsafe { liste.list.CopyBufferRegion(&relue, 0, &copie.buffer, 0, octets) };
        liste.note_gpu_work();
        liste.close();
        host.execute(&[&liste]);
        liste.release();
        // SAFETY: ce que la carte a fini d'y écrire.
        let lu = unsafe { std::slice::from_raw_parts(vue.cast::<u8>(), octets as usize) };
        let faux = lu.iter().enumerate().filter(|&(i, &o)| o != if i < len { motif(tour as u64 + 1, i) } else { 0 }).count();
        assert_eq!(faux, 0, "tour {tour}");
        drop(copie);
        crate::shadow::let_go_object(&objet);
        crate::bufobj::released(base);
        assert_eq!(blocs().ranges, avant, "la place revient avec l'objet");
    }
    forcer(Essai::Objets, false);
}

/// Ce que coûte la copie d'un objet au fil qui la demande, à part puis dans un bloc prêt, PC au repos puis pendant que des
/// textures arrivent ; et ce que coûte la rendre.
#[test]
#[ignore = "banc : une vraie carte, PC au repos, seul dans son programme"]
fn banc_des_copies() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const FOIS: usize = 300;
    let host = host().expect("une carte");
    avec_le_fil();
    forcer(Essai::Objets, true);
    // SAFETY: le fil courant, sur un cœur rapide.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << 4) };
    let dire = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1])
    };
    println!("en microsecondes : médiane (99 sur 100 sous ; la plus longue)");
    for charge in [false, true] {
        let fini = AtomicBool::new(false);
        std::thread::scope(|s| {
            if charge {
                // Comme le décor qui arrive : des textures de 5 Mio, sans cesse, huit gardées.
                s.spawn(|| {
                    let mut gardees: VecDeque<ID3D12Resource> = VecDeque::new();
                    while !fini.load(SeqCst) {
                        let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
                        let texture = D3D12_RESOURCE_DESC {
                            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                            Width: 2048,
                            Height: 2048,
                            DepthOrArraySize: 1,
                            MipLevels: 0,
                            Format: DXGI_FORMAT_BC7_UNORM,
                            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                            ..Default::default()
                        };
                        let mut faite: Option<ID3D12Resource> = None;
                        // SAFETY: une création simple.
                        unsafe {
                            host.device
                                .CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &texture, D3D12_RESOURCE_STATE_COMMON, None, &mut faite)
                                .unwrap();
                        }
                        gardees.extend(faite);
                        if gardees.len() > 8 {
                            gardees.pop_front();
                        }
                    }
                });
            }
            for octets in [64u64 << 10, 256 << 10, 1 << 20, 4 << 20] {
                let mut temps: [Vec<f64>; 4] = Default::default();
                let mut gardees: VecDeque<(usize, ID3D12Resource)> = VecDeque::new();
                for n in 0..2 * FOIS {
                    let bloc = n % 2;
                    forcer(Essai::Objets, bloc == 1);
                    if bloc == 1 {
                        attendre_la_place(octets);
                    }
                    let depuis = Instant::now();
                    let (tampon, map) = copie(octets, octets - 100, || a_part(octets)).unwrap();
                    temps[bloc].push(depuis.elapsed().as_secs_f64() * 1e6);
                    // SAFETY: la copie est ouverte.
                    unsafe { map.write_volatile(1) };
                    gardees.push_back((bloc, tampon));
                    if gardees.len() > 8 {
                        let (bloc, vieille) = gardees.pop_front().unwrap();
                        let depuis = Instant::now();
                        drop(vieille);
                        temps[2 + bloc].push(depuis.elapsed().as_secs_f64() * 1e6);
                    }
                }
                let [a, b, ra, rb] = &mut temps;
                let (a, b, ra, rb) = (dire(a), dire(b), dire(ra), dire(rb));
                println!(
                    "{} {:>5} Kio : à part {:.1} ({:.1} ; {:.1}) -> dans un bloc {:.1} ({:.1} ; {:.1}), {:+.1} % ; rendre {:.1} ({:.1}) -> {:.1} ({:.1})",
                    if charge { "des textures arrivent," } else { "PC au repos,          " },
                    octets >> 10, a.0, a.1, a.2, b.0, b.1, b.2, 100.0 * (b.0 / a.0 - 1.0), ra.0, ra.1, rb.0, rb.1
                );
            }
            fini.store(true, SeqCst);
        });
    }
    forcer(Essai::Objets, false);
}
