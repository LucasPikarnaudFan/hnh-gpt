use std::cell::Cell;

use super::super::super::{Header, taille_de};
use super::*;

thread_local! {
    static FORCEE: Cell<Option<bool>> = const { Cell::new(None) };
    static REUNION: Cell<Option<bool>> = const { Cell::new(None) };
    static CARTE: Cell<Option<Figures>> = const { Cell::new(None) };
}

/// Les chiffres de la carte pour ce fil : aucun, sauf si l'essai en donne.
pub(super) fn carte() -> Option<Figures> {
    CARTE.get()
}

pub(super) fn reunion_forcee() -> Option<bool> {
    REUNION.get()
}

/// Pour ce fil, jusqu'à la fin de l'essai.
pub(crate) fn reunir(oui: bool) {
    REUNION.set(Some(oui));
}

pub(super) fn forcee() -> Option<bool> {
    FORCEE.get()
}

/// Fait `quoi` avec le réglage allumé ou coupé, pour ce fil seulement.
pub(crate) fn avec<R>(allume: bool, quoi: impl FnOnce() -> R) -> R {
    struct Remettre(Option<bool>);
    impl Drop for Remettre {
        fn drop(&mut self) {
            FORCEE.set(self.0);
        }
    }
    let _remettre = Remettre(FORCEE.replace(Some(allume)));
    quoi()
}

/// Pour les essais des listes : la taille `entiere` promise à la place `at` par un appel du jeu, et ce qu'une recopie y trouve.
pub(crate) fn promise(at: u64, entiere: u64) -> (Garde, usize) {
    let mut job = Job::new(at + 0x100, &Header { top: false, flags: 0, count: 0, descs: 0 });
    promettre(&mut job, vec![at], entiere);
    taille_de(at as usize).unwrap()
}

/// La place `at` ne dit plus rien.
pub(crate) fn oublier(at: u64) {
    drop(SLOTS.lock().unwrap().remove(&at));
}

const COMPACTEE: u32 = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_COMPACTED_SIZE.0 as u32;

/// La fin d'une description de construction (80 octets) : combien de demandes, et où.
fn description(demandes: &[[u64; 2]]) -> [u64; 10] {
    let mut d = [0; 10];
    d[6] = demandes.len() as u64;
    d[7] = demandes.as_ptr() as u64;
    d
}

/// Un appel ne passe derrière que si toutes ses demandes sont celles qu'on sait promettre.
#[test]
fn seules_les_places_du_tampon_de_passage_passent_derriere() {
    let [a, b, ailleurs] = [0x7D31_0000_0000u64, 0x7D31_0000_0008, 0x7D31_0000_0010];
    let voir = |demandes: &[(u64, u32)]| {
        let demandes: Vec<[u64; 2]> = demandes.iter().map(|&(ou, quoi)| [ou, u64::from(quoi)]).collect();
        let d = description(&demandes);
        places(d.as_ptr() as u64, demandes.len() as u32, |at| at != ailleurs)
    };
    assert_eq!(voir(&[(a, COMPACTEE)]), Some(vec![a]));
    assert_eq!(voir(&[(a, COMPACTEE), (b, COMPACTEE)]), Some(vec![a, b]));
    assert_eq!(voir(&[(a, COMPACTEE), (ailleurs, COMPACTEE)]), None, "une place qui n'est pas à la carte");
    assert_eq!(voir(&[(a, COMPACTEE + 1)]), None, "une autre question");
    assert_eq!(voir(&[(0, COMPACTEE)]), None, "pas de place");
    assert_eq!(voir(&vec![(a, COMPACTEE); 17]), None, "plus que sur place");
    assert_eq!(places([0u64; 10].as_ptr() as u64, 1, |_| true), None, "des demandes illisibles");
}

/// Nos structures ne prennent notre mémoire de travail que réunies, et jamais plus qu'un appel ne peut en demander.
#[test]
fn notre_memoire_de_travail_a_une_limite() {
    assert!(!dans_la_notre(true, 0), "coupé par défaut");
    reunir(true);
    assert!(dans_la_notre(true, TRAVAIL_AU_PLUS));
    assert!(!dans_la_notre(true, TRAVAIL_AU_PLUS + 1) && !dans_la_notre(false, 0));
}

/// Carte presque pleine : la mémoire de travail du jeu, comme sans le réglage. Notre tampon refusé perdrait ce qui n'a que lui.
#[test]
fn carte_presque_pleine_la_memoire_du_jeu() {
    reunir(true);
    let gio = |n: u64| n << 30;
    let voir = |budget: u64, used: u64| {
        CARTE.set(Some(Figures { budget, system: budget, used }));
        // (`LARP_HNH_TRAVAIL_A_NOUS` demande la même place, que les appels soient réunis ou non)
        assert_eq!(de_la_place(), dans_la_notre(true, 4096));
        de_la_place()
    };
    assert!(voir(gio(12), gio(11)), "1 Gio libre");
    assert!(!voir(gio(12), gio(11) + 1), "un octet de moins");
    assert!(!voir(gio(12), gio(13)), "au-delà de la limite");
    assert!(voir(0, gio(13)), "limite inconnue");
    CARTE.set(None);
    assert!(dans_la_notre(true, 4096), "chiffres inconnus");
}

/// Une structure sans demande ne promet rien.
#[test]
fn rien_a_promettre() {
    let mut job = Job::new(0x7D32_0000_1000, &Header { top: false, flags: 0, count: 0, descs: 0 });
    promettre(&mut job, Vec::new(), 4096);
    assert!(job.case.is_none() && job.posts.is_empty());
}

/// Le jeu reprend sa première place à l'appel d'après, avant que nos fils n'aient fait le premier : chaque recopie garde la
/// taille de son appel, entière tant que la carte ne l'a pas donnée.
#[test]
fn une_place_qui_ressert_ne_change_pas_la_recopie_d_avant() {
    let place = 0x7D33_0000_0000u64;
    let neuve = |dest| Job::new(dest, &Header { top: false, flags: 0, count: 0, descs: 0 });
    let [mut premier, mut second] = [0x7D33_0000_1000u64, 0x7D33_0000_2000].map(neuve);
    let trouvee = || taille_de(place as usize).expect("promise");
    // SAFETY: une adresse que ce qu'on garde avec elle tient en vie.
    let lire = |t: &(Garde, usize)| unsafe { std::ptr::read_volatile(t.1 as *const u64) };
    assert!(taille_de(place as usize).is_none());
    promettre(&mut premier, vec![place], 65536);
    let une = trouvee();
    promettre(&mut second, vec![place], 131072);
    let autre = trouvee();
    assert_eq!((premier.posts.clone(), second.posts.clone()), (vec![place], vec![place]));
    assert_eq!([&une, &autre].map(lire), [65536, 131072]);
    // La liste du premier finit : ce que [`Case::tenir`] y a écrit d'avance.
    let donnee = 4352u64;
    let case = premier.case.take().unwrap();
    Written::Mapped(&raw const donnee as usize).write(case.adresse() as *mut u8, 8);
    drop(case);
    assert_eq!([&une, &autre].map(lire), [4352, 131072]);
    // Ce que le jeu lira.
    let mut lue = 0u64;
    Written::Mapped(une.1).write((&raw mut lue).cast(), 8);
    assert_eq!(lue, 4352);
    drop(SLOTS.lock().unwrap().remove(&place));
    // (la recopie garde la sienne, la table plus rien)
    assert_eq!((Arc::strong_count(&une.0), Arc::strong_count(&autre.0)), (1, 2));
}

/// Un essai éteint `tailles` entre deux appels : la recopie du premier garde sa case, et celle du second, fait sur place,
/// trouve la réponse d'[`super::super::super::give_sizes`] ; rallumé, l'appel d'après promet de nouveau à la même place.
#[test]
fn eteint_entre_deux_appels_chaque_recopie_garde_sa_taille() {
    let place = 0x7D34_0000_0000u64;
    // SAFETY: une adresse que ce qu'on garde avec elle tient en vie.
    let lire = |t: &(Garde, usize)| unsafe { std::ptr::read_volatile(t.1 as *const u64) };
    let trouvee = || taille_de(place as usize).expect("répondue");
    let promise = |dest, entiere| {
        let mut job = Job::new(dest, &Header { top: false, flags: 0, count: 0, descs: 0 });
        promettre(&mut job, vec![place], entiere);
        job
    };
    let _premier = promise(0x7D34_0000_1000, 65536);
    let une = trouvee();
    // Sur place : la table garde le tampon où la carte écrit, comme give_sizes l'y met.
    let tampon: Arc<u64> = Arc::new(4096);
    let de = Arc::as_ptr(&tampon) as usize;
    drop(SLOTS.lock().unwrap().insert(place, (tampon, de)));
    let autre = trouvee();
    let _troisieme = promise(0x7D34_0000_2000, 131072);
    let encore = trouvee();
    assert_eq!([&une, &autre, &encore].map(lire), [65536, 4096, 131072]);
    drop(SLOTS.lock().unwrap().remove(&place));
}

/// Les recopies se suivent dès que des tailles peuvent être promises, et jamais sinon.
#[test]
fn les_recopies_se_suivent_quand_des_tailles_se_promettent() {
    assert!(!recopies_suivies() && !fixe());
    avec(true, || assert!(recopies_suivies() && allume()));
}

/// Coupé, un appel qui demande une taille se fait sur place comme avant ; allumé, seulement s'il ne peut pas passer.
#[test]
fn le_reglage_est_coupe_par_defaut() {
    assert!(!allume());
    avec(true, || {
        assert!(allume());
        avec(false, || assert!(!allume()));
        assert!(allume());
    });
    assert!(!allume());
}
