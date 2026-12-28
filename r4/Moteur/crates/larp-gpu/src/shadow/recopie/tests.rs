use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualAlloc, VirtualQuery,
};

use super::*;
use crate::bufobj::{Heap, Leave, Object};
use crate::hnh_essais::{Essai, forcer};
use crate::wcheap::Lock;

/// Un essai à la fois : la file des recopies et ses fils d'aide sont communs au programme.
static SEUL: Mutex<()> = Mutex::new(());

/// Un tas comme ceux du jeu, que le moteur sait validé (`regions::reserved`) : ses octets sont lus
/// sur place, comme en jeu. Jamais rendu : le moteur le tient pour lisible jusqu'à la fin.
pub(crate) fn un_tas(octets: usize, comment: u32) -> usize {
    // SAFETY: une réservation neuve.
    let base = unsafe { VirtualAlloc(std::ptr::null(), octets, comment, PAGE_READWRITE) } as usize;
    assert!(base != 0, "de la mémoire pour l'essai");
    crate::regions::reserved(base, octets, MEM_RESERVE | MEM_COMMIT, 0x183, 0x2_2004, false);
    assert!(crate::regions::in_committed_heap(base, octets));
    base
}

/// De la place dans ce tas, donnée une seule fois.
fn dans_le_tas(octets: usize) -> &'static mut [u8] {
    const TAS: usize = 96 << 20;
    static BASE: OnceLock<usize> = OnceLock::new();
    static PRIS: AtomicUsize = AtomicUsize::new(0);
    let base = *BASE.get_or_init(|| un_tas(TAS, MEM_RESERVE | MEM_COMMIT));
    let debut = PRIS.fetch_add(octets.next_multiple_of(256), Relaxed);
    assert!(debut + octets <= TAS, "le tas de l'essai est trop petit");
    // SAFETY: des octets validés, que personne d'autre n'a.
    unsafe { std::slice::from_raw_parts_mut((base + debut) as *mut u8, octets) }
}

/// Une table du jeu, et sa place dans la mémoire de la carte (ici, de la nôtre).
struct Table {
    objet: Arc<Object>,
    jeu: &'static mut [u8],
    carte: Vec<u8>,
}

/// Après les octets de la carte, ceux que personne ne doit toucher.
const GARDE: usize = 64;
const INTACT: u8 = 0xEE;

impl Table {
    fn neuve(octets: usize) -> Table {
        let jeu = dans_le_tas(octets);
        jeu.copy_from_slice(&motif(octets, 1));
        let objet = Object::new(jeu.as_ptr() as usize, octets, 0, 0, Heap::Coherent, false, false);
        Table { objet, jeu, carte: vec![INTACT; octets + GARDE] }
    }

    fn debut(&self) -> usize {
        self.jeu.as_ptr() as usize
    }

    fn confier(&mut self, epoque: u64) {
        // SAFETY: `carte` fait `octets` au moins, et n'est rendue qu'une fois la recopie finie
        // (`drop`).
        unsafe { confier(self.debut(), self.jeu.len(), None, self.carte.as_mut_ptr() as usize, epoque) };
    }

    /// Qui va changer un octet de la table, n'importe lequel, passe par là.
    fn finir(&self) {
        finir_dans(self.debut(), self.jeu.len());
    }

    fn ouverture(&self, mode: u8) -> Lock {
        Lock { ptr: self.debut(), size: self.jeu.len(), mode, resource: None }
    }

    /// Sa recopie, tant qu'elle n'est pas finie.
    fn recopie(&self) -> Option<Arc<Recopie>> {
        verrou(&EN_COURS).iter().find(|r| r.de == self.debut()).cloned()
    }

    fn arrivee(&self, attendu: &[u8]) {
        let (table, garde) = self.carte.split_at(attendu.len());
        assert!(table == attendu, "les octets de la carte sont ceux de la table à sa fermeture");
        assert!(garde.iter().all(|&b| b == INTACT), "et rien après eux");
        assert!(self.recopie().is_none(), "elle n'est plus dans la file");
    }
}

impl Drop for Table {
    /// Un essai qui rate ne laisse pas une recopie qui écrirait dans de la mémoire rendue.
    fn drop(&mut self) {
        self.finir();
    }
}

/// Des octets différents à chaque endroit et pour chaque `n`.
fn motif(octets: usize, n: u64) -> Vec<u8> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ n.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let mut v = Vec::with_capacity(octets + 8);
    while v.len() < octets {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.extend_from_slice(&x.to_le_bytes());
    }
    v.truncate(octets);
    v
}

fn epoque() -> u64 {
    crate::heapfeed::direct_write_enter(1)
}

/// La file est vide, et chaque époque a été rendue, une seule fois : le compte de leurs écritures
/// revient à zéro (un autre essai du programme peut y en avoir une, un instant).
fn rien_en_cours() {
    assert!(verrou(&EN_COURS).is_empty());
    assert_eq!(COMBIEN.load(Acquire), 0);
    let depuis = Instant::now();
    for e in [0, 1] {
        loop {
            let n = crate::heapfeed::direct_writes_in_flight(e);
            if n == 0 {
                break;
            }
            assert!(depuis.elapsed() < Duration::from_secs(10), "époque {e} : {} écritures jamais rendues", n as i64);
            std::thread::yield_now();
        }
    }
}

/// Un autre fil a pris le premier morceau de `r`, et ne l'a pas encore écrit.
fn prendre_le_premier(r: &Recopie) {
    assert_eq!(r.prochain.fetch_add(1, Relaxed), 0);
}

/// Il l'écrit enfin.
fn ecrire_le_premier(r: &Arc<Recopie>) {
    // SAFETY: le premier morceau, que lui seul écrit, et que la table garde en vie.
    unsafe { std::ptr::copy_nonoverlapping(r.de as *const u8, r.vers as *mut u8, MORCEAU.min(r.octets)) };
    if r.restent.fetch_sub(1, AcqRel) == 1 {
        r.finir();
    }
}

/// `faire`, avec `n` fils d'aide (sur les cœurs `ou`, s'il est donné) qui s'arrêtent ensuite.
fn avec_des_fils<R>(n: usize, ou: Option<usize>, faire: impl FnOnce() -> R) -> R {
    let stop = AtomicBool::new(false);
    std::thread::scope(|e| {
        for _ in 0..n {
            e.spawn(|| {
                if let Some(coeurs) = ou {
                    placer(coeurs);
                }
                PRETS.fetch_add(1, Release);
                travailler(|| !stop.load(Acquire));
                PRETS.fetch_sub(1, Release);
            });
        }
        while PRETS.load(Acquire) < n {
            std::thread::yield_now();
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(faire));
        {
            let _file = verrou(&EN_COURS);
            stop.store(true, Release);
        }
        REVEIL.notify_all();
        r.unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

/// Sans fil d'aide, qui attend écrit tout lui-même : les mêmes octets, ni plus ni moins.
#[test]
fn les_memes_octets_quelle_que_soit_la_taille() {
    let _seul = verrou(&SEUL);
    for octets in [1, 31, 4_097, MORCEAU - 1, MORCEAU, MORCEAU + 1, 3 * MORCEAU + 12_345, 9 * MORCEAU + 7] {
        let mut t = Table::neuve(octets);
        t.confier(epoque());
        let r = t.recopie().expect("en cours");
        assert_eq!(r.restent.load(Relaxed), octets.div_ceil(MORCEAU));
        assert!(t.carte.iter().all(|&b| b == INTACT), "rien n'est écrit par celui qui confie");
        t.finir();
        t.arrivee(&motif(octets, 1));
        assert_eq!((r.finie.load(Relaxed), r.restent.load(Relaxed)), (1, 0));
        // Une seconde fois, il n'y a plus rien à attendre.
        t.finir();
    }
    rien_en_cours();
}

/// Le jeu la rouvre ou la libère, la couche, la carte ou Windows va écrire un seul de ses octets :
/// la recopie est finie AVANT, même si la table n'est plus de celles que la couche suit.
#[test]
fn qui_va_la_changer_la_finit_d_abord() {
    let _seul = verrou(&SEUL);
    type Geste = fn(&Table);
    let gestes: [(&str, Geste); 5] = [
        ("rouverte", |t| crate::wcheap::locked(t.ouverture(2))),
        ("la couche va y écrire", |t| crate::bufobj::layer_writes(t.debut() + t.jeu.len() - 1, 1)),
        ("la carte va y écrire", |t| crate::bufobj::destination(t.debut(), 1)),
        ("Windows va y écrire", |t| crate::watch::kernel_write_begins(t.debut() + MORCEAU, 8)),
        ("libérée", |t| crate::shadow::let_go_object(&t.objet)),
    ];
    for (nom, geste) in gestes {
        for partie in [false, true] {
            let octets = 2 * MORCEAU + 99;
            let mut t = Table::neuve(octets);
            if partie {
                t.objet.leave(Leave::LayerWrite);
            }
            t.confier(epoque());
            geste(&t);
            assert!(t.recopie().is_none(), "{nom} (déjà partie : {partie}) : elle attend la fin");
            t.jeu.fill(0);
            t.arrivee(&motif(octets, 1));
        }
    }
    rien_en_cours();
}

/// Lire la table, ou écrire juste à côté, n'attend rien.
#[test]
fn ce_qui_ne_la_change_pas_n_attend_pas() {
    let _seul = verrou(&SEUL);
    let mut t = Table::neuve(MORCEAU + 5);
    t.confier(epoque());
    let (debut, fin) = (t.debut(), t.debut() + t.jeu.len());
    crate::wcheap::locked(t.ouverture(1));
    crate::bufobj::layer_writes(debut - 1, 1);
    crate::bufobj::destination(fin, 4096);
    finir_dans(debut, 0);
    assert!(t.recopie().is_some_and(|r| r.a_prendre()) && t.carte.iter().all(|&b| b == INTACT));
    finir_dans(fin - 1, usize::MAX);
    t.arrivee(&motif(MORCEAU + 5, 1));
    rien_en_cours();
}

/// Plusieurs recopies lisent les octets qui vont changer : toutes sont finies, et pas les autres.
#[test]
fn toutes_celles_qui_les_lisent() {
    let _seul = verrou(&SEUL);
    let mut tables: Vec<Table> = (0..4).map(|_| Table::neuve(MORCEAU)).collect();
    tables.iter_mut().for_each(|t| t.confier(epoque()));
    // Elles se suivent en mémoire : d'un octet de la deuxième à un octet de la troisième.
    let (de, a) = (tables[1].debut() + MORCEAU - 1, tables[2].debut() + 1);
    assert_eq!(a - de, 2);
    finir_dans(de, a - de);
    let restent: Vec<bool> = tables.iter().map(|t| t.recopie().is_some()).collect();
    assert_eq!(restent, [true, false, false, true]);
    for t in &tables {
        t.finir();
        t.arrivee(&motif(MORCEAU, 1));
    }
    rien_en_cours();
}

/// Le jeu rend à son tas la mémoire d'une table qu'on recopie encore : ses pages partent après.
#[test]
fn sa_memoire_rendue_pendant_la_recopie() {
    /// Le gérant du tas du jeu : une adresse, que personne ne lit.
    const GERANT: usize = 0x5EED;
    let _seul = verrou(&SEUL);
    // Réservé seulement : `wcdemand` valide les pages de chaque table, et les rend.
    let (octets, tas) = (2 * MORCEAU + 99, 4 * MORCEAU);
    let base = un_tas(tas, MEM_RESERVE);
    crate::wcdemand::arm(GERANT);
    crate::wcdemand::reserved(base, tas, PAGE_READWRITE);
    let at = base + 4096 + 256;
    crate::wcdemand::allocated(GERANT, at, octets);
    let (attendu, mut carte) = (motif(octets, 3), vec![INTACT; octets]);
    // SAFETY: des octets que `allocated` vient de valider, et que personne d'autre n'a.
    unsafe { std::ptr::copy_nonoverlapping(attendu.as_ptr(), at as *mut u8, octets) };
    // SAFETY: `carte` fait `octets`, et la recopie est finie avant qu'elle soit rendue.
    unsafe { confier(at, octets, None, carte.as_mut_ptr() as usize, epoque()) };
    crate::wcdemand::freeing(GERANT, at);
    let attendue = !en_cours();
    finir_dans(at, octets);
    assert!(attendue && carte == attendu, "lue avant que ses pages partent");
    // SAFETY: une fiche faite de zéros est valable, et l'appel la remplit.
    let page = unsafe {
        let mut page: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        VirtualQuery((at + MORCEAU) as *const _, &mut page, size_of::<MEMORY_BASIC_INFORMATION>());
        page
    };
    assert_eq!(page.State, MEM_RESERVE, "ses pages sont parties");
    rien_en_cours();
}

/// L'envoi finit les recopies de son époque et d'avant, pas celles d'après.
#[test]
fn l_envoi_ne_finit_que_les_siennes() {
    let _seul = verrou(&SEUL);
    let e = crate::heapfeed::direct_write_enter(3);
    let (mut avant, mut pendant, mut apres) =
        (Table::neuve(MORCEAU + 1), Table::neuve(2 * MORCEAU), Table::neuve(MORCEAU + 2));
    // La même parité : c'est elle qui est comptée.
    apres.confier(e + 2);
    avant.confier(e);
    pendant.confier(e);
    finir_jusqu_a(e);
    avant.arrivee(&motif(MORCEAU + 1, 1));
    pendant.arrivee(&motif(2 * MORCEAU, 1));
    assert!(apres.recopie().is_some_and(|r| r.a_prendre()) && apres.carte.iter().all(|&b| b == INTACT));
    assert_eq!(COMBIEN.load(Acquire), 1);
    finir_jusqu_a(e + 2);
    apres.arrivee(&motif(MORCEAU + 2, 1));
    rien_en_cours();
}

/// Un morceau déjà pris par un autre fil est attendu, aussi longtemps qu'il faut.
#[test]
fn un_fil_lent_est_attendu() {
    let _seul = verrou(&SEUL);
    let octets = 3 * MORCEAU;
    let mut t = Table::neuve(octets);
    t.confier(epoque());
    let r = t.recopie().unwrap();
    prendre_le_premier(&r);
    let lent = Duration::from_millis(30);
    // Avant que l'autre commence à compter.
    let depuis = Instant::now();
    std::thread::scope(|e| {
        e.spawn(|| {
            std::thread::sleep(lent);
            ecrire_le_premier(&r);
        });
        t.finir();
        assert!(depuis.elapsed() >= lent, "{:?}", depuis.elapsed());
        t.arrivee(&motif(octets, 1));
    });
    rien_en_cours();
}

/// L'envoi attend les écritures confiées même sans trouver la recopie : son époque n'est rendue
/// qu'une fois le dernier octet écrit, et une seule fois ([`rien_en_cours`]).
#[test]
fn l_epoque_est_rendue_a_la_fin() {
    let _seul = verrou(&SEUL);
    let mut t = Table::neuve(2 * MORCEAU);
    let e = epoque();
    t.confier(e);
    let r = t.recopie().unwrap();
    prendre_le_premier(&r);
    assert_eq!(r.aider(), 1);
    assert_eq!(r.finie.load(Relaxed), 0);
    assert!(crate::heapfeed::direct_writes_in_flight(e) >= 1, "un morceau manque : l'envoi attend");
    ecrire_le_premier(&r);
    assert_eq!(r.finie.load(Relaxed), 1);
    t.arrivee(&motif(2 * MORCEAU, 1));
    rien_en_cours();
}

/// Deux autres fils la rouvrent à l'instant même où elle est confiée : la file ne garde jamais une
/// recopie finie, que l'envoi chercherait sans fin.
#[test]
fn rouverte_a_l_instant_ou_elle_est_confiee() {
    let _seul = verrou(&SEUL);
    let mut t = Table::neuve(64);
    let (debut, stop) = (t.debut(), AtomicBool::new(false));
    let mut restees = 0;
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                while !stop.load(Acquire) {
                    finir_dans(debut, 64);
                }
            });
        }
        for _ in 0..50_000 {
            t.confier(epoque());
            t.finir();
            let mut file = verrou(&EN_COURS);
            restees += file.len();
            file.clear();
        }
        stop.store(true, Release);
    });
    COMBIEN.store(0, Release);
    assert_eq!(restees, 0, "des recopies finies sont restées dans la file");
    t.arrivee(&motif(64, 1));
    rien_en_cours();
}

/// La même table refermée des centaines de fois, les fils d'aide au travail, attendue tantôt par
/// le jeu, tantôt par l'envoi, tantôt par personne : la carte a toujours les octets de la dernière
/// fermeture, même si le jeu la réécrit aussitôt après.
#[test]
fn des_fermetures_a_la_suite_avec_les_fils_d_aide() {
    let _seul = verrou(&SEUL);
    let octets = 5 * MORCEAU + 4_321;
    let mut t = Table::neuve(octets);
    let motifs: Vec<Vec<u8>> = (0..7).map(|n| motif(octets, n)).collect();
    avec_des_fils(FILS, None, || {
        for tour in 0..400usize {
            let attendu = &motifs[tour % motifs.len()];
            t.jeu.copy_from_slice(attendu);
            let e = epoque();
            t.confier(e);
            match tour % 4 {
                0 => crate::wcheap::locked(t.ouverture(2)),
                1 => finir_jusqu_a(e),
                // Les fils d'aide seuls.
                2 => {
                    while t.recopie().is_some() {
                        std::thread::yield_now();
                    }
                }
                // Un autre fil l'attend en même temps.
                _ => std::thread::scope(|s| {
                    s.spawn(|| finir_jusqu_a(e));
                    t.finir();
                }),
            }
            t.jeu.fill(tour as u8);
            t.arrivee(attendu);
        }
    });
    rien_en_cours();
}

/// Plusieurs tables à la fois, chacune sur son fil comme dans le jeu.
#[test]
fn plusieurs_tables_a_la_fois() {
    let _seul = verrou(&SEUL);
    avec_des_fils(FILS, None, || {
        std::thread::scope(|s| {
            for k in 0..6u64 {
                s.spawn(move || {
                    let octets = MINI + k as usize * 100_003;
                    let mut t = Table::neuve(octets);
                    for tour in 0..60 {
                        let attendu = motif(octets, k * 1_000 + tour);
                        t.jeu.copy_from_slice(&attendu);
                        t.confier(epoque());
                        t.finir();
                        t.jeu.fill(0);
                        t.arrivee(&attendu);
                    }
                });
            }
        });
    });
    rien_en_cours();
}

/// Rien n'est confié sans l'essai, sans fil d'aide, hors d'un tas du jeu, ni une petite table.
#[test]
fn ce_qui_est_confie() {
    let _seul = verrou(&SEUL);
    let (t, hors) = (Table::neuve(2 * MINI), vec![0u8; 2 * MINI]);
    assert!(!convient(t.debut(), 2 * MINI, true), "aucun fil d'aide");
    PRETS.fetch_add(1, Release);
    let vu = [
        convient(t.debut(), 2 * MINI, true),
        convient(t.debut(), MINI, true),
        convient(t.debut(), MINI - 1, true),
        convient(t.debut(), 2 * MINI, false),
        convient(hors.as_ptr() as usize, 2 * MINI, true),
        // Personne n'a demandé l'essai.
        a_confier(t.debut(), 2 * MINI),
    ];
    PRETS.fetch_sub(1, Release);
    assert_eq!(vu, [true, true, false, false, false, false]);
}

/// Les cœurs économes de ce PC.
const ECONOMES: usize = 0xFFFF_0000;

/// Une table que le jeu ouvre, remplit et referme par le vrai chemin, copiée sur la vraie carte.
struct Vraie {
    objet: Arc<Object>,
    jeu: &'static mut [u8],
    base: Vec<u8>,
    /// Ce que le jeu y a mis la dernière fois : `base`, chaque octet changé par `sel`.
    sel: u8,
    copie: Arc<Shadow>,
}

impl Vraie {
    /// Créée remplie, puis servie une première fois : ses octets montent.
    fn neuve(octets: usize, n: u64) -> Vraie {
        let (jeu, base) = (dans_le_tas(octets), motif(octets, n));
        jeu.copy_from_slice(&base);
        let objet = Object::new(jeu.as_ptr() as usize, octets, 0, 0, Heap::Coherent, false, false);
        assert!(crate::bufobj::created(&objet).is_empty());
        crate::shadow::register_object(objet.clone());
        let copie = crate::shadow::find(jeu.as_ptr() as u64, octets as u64).expect("sa copie sur la carte");
        assert!(crate::shadow::objdirect::carte(&copie).is_some(), "écrite sur place par le processeur");
        Vraie { objet, jeu, base, sel: 0, copie }
    }

    fn fenetre(&self) -> Lock {
        Lock { ptr: self.objet.start, size: self.objet.len, mode: 2, resource: None }
    }

    /// Le jeu l'ouvre et la remplit, octet par octet : elle est dans le cache, comme en jeu.
    fn remplir(&mut self) {
        crate::wcheap::locked(self.fenetre());
        self.sel = self.sel.wrapping_add(29);
        for (d, s) in self.jeu.iter_mut().zip(&self.base) {
            *d = s ^ self.sel;
        }
    }

    fn refermer(&self) {
        crate::wcheap::unlocking(self.fenetre());
    }

    /// La carte a les octets de la dernière fermeture (relus par le bus : lent).
    fn arrivee(&self) {
        let carte = crate::shadow::objdirect::carte(&self.copie).unwrap();
        // SAFETY: la mémoire de la carte, `octets` au moins, que `copie` garde en vie.
        let lus = unsafe { std::slice::from_raw_parts(carte, self.base.len()) }.to_vec();
        let faux = lus.iter().zip(&self.base).filter(|&(l, b)| *l != b ^ self.sel).count();
        assert_eq!(faux, 0, "sur {} octets, sel {}", lus.len(), self.sel);
    }
}

impl Drop for Vraie {
    fn drop(&mut self) {
        crate::shadow::let_go_object(&self.objet);
        crate::bufobj::released(self.objet.start);
    }
}

fn sur_la_vraie_carte() {
    assert!(crate::bufobj::direct_wanted(), "avec LARP_OBJECT_DIRECT=1");
    crate::host::host().expect("une carte Direct3D 12");
}

/// Sans aucun fil d'aide, une recopie confiée reste à faire : qui reprend la copie, pour y écrire de
/// nouveau ou pour la relire, la finit d'abord.
fn qui_reprend_la_copie_la_finit_d_abord() {
    use crate::shadow::objdirect::{begin, idle};
    PRETS.fetch_add(1, Release);
    let mut t = Vraie::neuve(3 * MORCEAU + 77, 1_000);
    let confiee = || verrou(&EN_COURS).iter().find(|r| r.de == t.objet.start).cloned();
    let premiere = confiee().expect("son premier usage est confié");
    assert_eq!(premiere.finie.load(Relaxed), 0);
    // L'écriture suivante est réservée, puis rendue sans rien écrire.
    let suivante = begin(&t.copie, crate::bufobj::Sent::Close);
    assert_eq!(premiere.finie.load(Relaxed), 1);
    assert!(suivante.is_some() && confiee().is_none());
    drop(suivante);
    t.arrivee();
    t.remplir();
    t.refermer();
    let fermeture = verrou(&EN_COURS).iter().find(|r| r.de == t.objet.start).cloned().expect("confiée aussi");
    assert_eq!(fermeture.finie.load(Relaxed), 0);
    let lue = idle(&t.copie);
    assert_eq!(fermeture.finie.load(Relaxed), 1);
    drop(lue);
    t.arrivee();
    PRETS.fetch_sub(1, Release);
}

/// Seul, sur la vraie carte, essais compilés en « release » ou non :
/// `LARP_OBJECT_DIRECT=1 larp_gpu-xxxx.exe shadow::recopie::tests::par_le_vrai_chemin --exact --ignored`
///
/// Le premier usage d'une table, puis zéro à trois réouvertures aussitôt refermées, puis la coupe
/// d'un envoi : dès qu'elle rend la main, la carte a tous les octets de la dernière fermeture.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, avec LARP_OBJECT_DIRECT=1"]
fn par_le_vrai_chemin() {
    let _seul = verrou(&SEUL);
    sur_la_vraie_carte();
    forcer(Essai::Copie, true);
    qui_reprend_la_copie_la_finit_d_abord();
    let confiees = COMPTES[CONFIEES].load(Relaxed);
    let mut fermetures = 0;
    avec_des_fils(FILS, Some(ECONOMES), || {
        for n in 1..=48u64 {
            let mut t = Vraie::neuve(MINI + n as usize * 90_001 % (1 << 20), n);
            for _ in 0..n % 4 {
                t.remplir();
                t.refermer();
            }
            crate::heapfeed::cut(n);
            assert!(!en_cours(), "la coupe les attend toutes");
            t.arrivee();
            crate::heapfeed::executed(n);
            fermetures += 1 + n % 4;
        }
    });
    forcer(Essai::Copie, false);
    assert_eq!(COMPTES[CONFIEES].load(Relaxed) - confiees, fermetures, "toutes sont passées par là");
    rien_en_cours();
}

/// Banc : seul, sur la vraie carte, PC au repos, essais compilés en « release » (`compiler-essais.ps1`).
/// `LARP_OBJECT_DIRECT=1 larp_gpu-xxxx.exe shadow::recopie::tests::banc --exact --ignored --nocapture`
///
/// Ce que coûte au fil du jeu la fermeture d'une table qu'il vient de remplir, écrite par lui comme
/// aujourd'hui ou confiée, tour à tour ; combien de temps après la carte l'a en entier ; ce que
/// coûtent la fermeture et une réouverture immédiate, où rien n'est gagné ; et le remplissage qui
/// suit, quand les fils d'aide ont lu la table sur leurs cœurs.
#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos, avec LARP_OBJECT_DIRECT=1"]
fn banc() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const TOURS_DU_BANC: usize = 40;
    let _seul = verrou(&SEUL);
    sur_la_vraie_carte();
    // Un cœur rapide, toujours le même.
    // SAFETY: le fil courant.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << 4) };
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() * 9 / 10])
    };
    println!("en ms, médiane (9 sur 10 sous) ; rouverte : fermée et rouverte aussitôt ; remplie ensuite");
    for mio in [0.25, 0.5, 1.0, 4.0, 14.0] {
        let mut t = Vraie::neuve((mio * 1024.0 * 1024.0) as usize, 7);
        for fils in 1..=3 {
            // Fermeture, table entière sur la carte, fermée et rouverte, remplie au tour d'après ;
            // aujourd'hui puis confiée.
            let mut temps: [[Vec<f64>; 2]; 4] = Default::default();
            avec_des_fils(fils, Some(ECONOMES), || {
                for tour in 0..4 * TOURS_DU_BANC {
                    let (confiee, rouverte) = (tour % 2, tour % 4 / 2 == 1);
                    forcer(Essai::Copie, confiee == 1);
                    let avant = Instant::now();
                    t.remplir();
                    if tour != 0 {
                        temps[3][1 - confiee].push(avant.elapsed().as_secs_f64() * 1e3);
                    }
                    let depuis = Instant::now();
                    t.refermer();
                    let ferme = depuis.elapsed();
                    if rouverte {
                        crate::wcheap::locked(t.fenetre());
                        temps[2][confiee].push(depuis.elapsed().as_secs_f64() * 1e3);
                        t.refermer();
                    } else {
                        while en_cours() {
                            std::hint::spin_loop();
                        }
                        temps[1][confiee].push(depuis.elapsed().as_secs_f64() * 1e3);
                        temps[0][confiee].push(ferme.as_secs_f64() * 1e3);
                    }
                    // Le temps que les fils d'aide se rendorment, comme en jeu.
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
            forcer(Essai::Copie, false);
            // Le dernier tour la referme sans l'attendre.
            finir_dans(t.objet.start, t.objet.len);
            t.arrivee();
            let [[a, c], [_, fin], [ra, rc], [va, vc]] = temps.map(|p| p.map(|mut v| milieu(&mut v)));
            println!(
                "{mio:>5} Mio, {fils} fil(s) d'aide : fermeture {:.4} ({:.4}) -> {:.4} ({:.4}), {:+.1} % ; entière après {:.3} ({:.3}) ; \
                 rouverte {:.3} ({:.3}) -> {:.3} ({:.3}) ; remplie {:.3} ({:.3}) -> {:.3} ({:.3})",
                a.0, a.1, c.0, c.1, 100.0 * (c.0 / a.0 - 1.0), fin.0, fin.1, ra.0, ra.1, rc.0, rc.1, va.0, va.1, vc.0, vc.1
            );
        }
    }
    rien_en_cours();
}
