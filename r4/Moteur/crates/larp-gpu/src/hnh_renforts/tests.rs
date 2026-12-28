use std::collections::VecDeque;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Mutex, MutexGuard};

use super::*;
use crate::hnh_essais::forcer;

/// Le jeu en petit : ses groupes, sa boucle et ses réveils, recopiés de son programme (28 déc.) ; la file est ordinaire.
mod petit {
    use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};

    use super::*;

    pub static ZERO: Groupe = Groupe([const { AtomicU64::new(0) }; 8]);
    pub static UN: Groupe = Groupe([const { AtomicU64::new(0) }; 8]);
    static FILES: Mutex<Vec<(usize, VecDeque<&'static Travail>)>> = Mutex::new(Vec::new());
    /// Ce que ses ouvriers ont pris de leur budget.
    pub static BUDGET: AtomicU32 = AtomicU32::new(16 << 16);
    /// Combien de fois il a été demandé d'éveiller des renforts.
    pub static DEMANDES: AtomicU32 = AtomicU32::new(0);

    const FILES_MOINS_UNE: usize = 0x18;
    const IDENTIFIANT: usize = 0x10;
    const SOMME: usize = 0x1C;
    const VIVANT: usize = 0x20;
    const EVENEMENT: usize = 0x18;

    thread_local! {
        /// La mémoire de fil du jeu : le numéro de l'ouvrier, et l'identifiant de son groupe.
        pub static NUMERO: Cell<u32> = const { Cell::new(SANS_NUMERO) };
        pub static IDENTITE: Cell<u32> = const { Cell::new(4) };
    }

    /// Un travail : ce qu'il dure, combien de fois il a été fait, et par quel numéro (en dernier).
    pub struct Travail {
        pub us: u64,
        pub fait: AtomicU32,
        pub par: AtomicU32,
        pub renfort: AtomicBool,
        /// Ceux qu'il libère une fois fait : l'ouvrier garde le premier, le groupe 0 a les autres.
        pub suivants: Vec<&'static Travail>,
    }

    pub fn travail(us: u64, suivants: Vec<&'static Travail>) -> &'static Travail {
        Box::leak(Box::new(Travail {
            us,
            fait: AtomicU32::new(0),
            par: AtomicU32::new(12345),
            renfort: AtomicBool::new(false),
            suivants,
        }))
    }

    fn files<'a>() -> MutexGuard<'a, Vec<(usize, VecDeque<&'static Travail>)>> {
        FILES.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn prendre(groupe: usize) -> Option<&'static Travail> {
        files().iter_mut().find(|f| f.0 == groupe)?.1.pop_front()
    }

    pub fn en_file(groupe: usize) -> usize {
        files().iter().find(|f| f.0 == groupe).map_or(0, |f| f.1.len())
    }

    /// `+0x1ad0d60`.
    pub extern "system" fn fabriquer(ici: usize, identifiant: u32, d: &Descripteur) {
        #[repr(C, align(64))]
        struct Fiche([AtomicU64; 8]);
        files().push((ici, VecDeque::new()));
        let fiches: &'static [Fiche] =
            Box::leak((0..d.ouvriers).map(|_| Fiche([const { AtomicU64::new(0) }; 8])).collect::<Vec<_>>().into_boxed_slice());
        unsafe {
            demi(ici + VIVANT).store(1, SeqCst);
            demi(ici + IDENTIFIANT).store(identifiant, SeqCst);
            demi(ici + SOMME).store(0, SeqCst);
            demi(ici + FILES_MOINS_UNE).store(d.files, SeqCst);
            demi(ici + groupe::OUVRIERS).store(d.ouvriers, SeqCst);
            mot(ici + groupe::FICHES).store(fiches.as_ptr() as u64, SeqCst);
            mot(ici + groupe::AIDE).store(0, SeqCst);
            mot(ici + groupe::AIDANT).store(0, SeqCst);
            for (k, f) in fiches.iter().enumerate() {
                let f = f.0.as_ptr() as usize;
                mot(f + EVENEMENT).store(CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) as u64, SeqCst);
                demi(f + fiche::EVEILLE).store(1, SeqCst);
                mot(f + fiche::GROUPE).store(ici as u64, SeqCst);
                demi(f + fiche::NUMERO).store(k as u32, SeqCst);
                std::thread::spawn(move || {
                    ouvrier_commence(f);
                    boucle(f);
                });
            }
        }
    }

    /// `+0x221c1f0`.
    fn boucle(fiche: usize) {
        unsafe {
            let ici = mot(fiche + fiche::GROUPE).load(SeqCst) as usize;
            NUMERO.set(demi(fiche + fiche::NUMERO).load(SeqCst));
            IDENTITE.set(demi(ici + IDENTIFIANT).load(SeqCst));
            let mut garde: Option<&'static Travail> = None;
            loop {
                let mut a_faire = garde.take().or_else(|| prendre(ici));
                if a_faire.is_none() {
                    let aide = mot(ici + groupe::AIDE).load(SeqCst) as usize;
                    if aide != 0 {
                        a_faire = prendre(aide);
                    }
                }
                if a_faire.is_none() {
                    demi(fiche + fiche::EVEILLE).swap(0, SeqCst);
                    a_faire = prendre(ici);
                    if a_faire.is_some() {
                        demi(fiche + fiche::EVEILLE).store(1, SeqCst);
                    }
                }
                let Some(t) = a_faire else {
                    WaitForSingleObject(mot(fiche + EVENEMENT).load(SeqCst) as usize as _, INFINITE);
                    if demi(ici + VIVANT).load(SeqCst) == 0 {
                        return;
                    }
                    continue;
                };
                let debut = Instant::now();
                while debut.elapsed().as_micros() < u128::from(t.us) {
                    std::hint::spin_loop();
                }
                t.par.store(NUMERO.get(), SeqCst);
                t.renfort.store(RANG.get() != 0, SeqCst);
                assert_eq!(IDENTITE.get(), 0, "tout le monde se dit du groupe 0");
                // Les travaux de ce petit jeu sont tous du groupe 0, quel que soit l'ouvrier.
                garde = t.suivants.first().copied();
                t.suivants.iter().skip(1).for_each(|s| mettre(ZERO.ici(), s));
                let plus = 16 * (t.suivants.len() as i32 - 1);
                let somme = demi(ZERO.ici() + SOMME).fetch_add(plus as u32, SeqCst).wrapping_add(plus as u32);
                if plus > 0 {
                    apres_ajout(ZERO.ici(), somme);
                }
                t.fait.fetch_add(1, SeqCst);
            }
        }
    }

    /// `+0x4da4240`.
    pub extern "system" fn eveiller(ici: usize, veut: u32) {
        if ici == NOTRE.ici() {
            DEMANDES.fetch_add(1, SeqCst);
        }
        unsafe {
            let n = demi(ici + groupe::OUVRIERS).load(SeqCst);
            let fiches = mot(ici + groupe::FICHES).load(SeqCst) as usize;
            let eveille = |k: u32| demi(fiches + k as usize * fiche::TAILLE + fiche::EVEILLE);
            let mut veut = veut.min(n) as i32 - (0..n).map(|k| eveille(k).load(SeqCst) as i32).sum::<i32>();
            for k in 0..n {
                if veut <= 0 {
                    return;
                }
                if eveille(k).load(SeqCst) == 0 {
                    eveille(k).store(1, SeqCst);
                    veut -= 1;
                    SetEvent(mot(fiches + k as usize * fiche::TAILLE + EVENEMENT).load(SeqCst) as usize as _);
                }
            }
        }
    }

    fn mettre(ici: usize, travail: &'static Travail) {
        files().iter_mut().find(|f| f.0 == ici).expect("un groupe connu").1.push_back(travail);
    }

    /// `+0x50f6bd0` : la file d'abord, la somme ensuite.
    pub fn ajouter(ici: usize, travail: &'static Travail) {
        mettre(ici, travail);
        let somme = unsafe { demi(ici + SOMME) }.fetch_add(16, SeqCst).wrapping_add(16);
        apres_ajout(ici, somme);
    }

    /// `+0x4da4200`, puis l'accroche derrière lui.
    fn apres_ajout(ici: usize, somme: u32) {
        unsafe {
            let veut = somme.wrapping_add(15) >> 4;
            eveiller(ici, veut);
            let reste = veut as i32 - demi(ici + groupe::OUVRIERS).load(SeqCst) as i32;
            let aidant = mot(ici + groupe::AIDANT).load(SeqCst) as usize;
            if reste > 0 && aidant != 0 {
                eveiller(aidant, reste as u32);
            }
            reveil(ici, somme);
        }
    }

    pub extern "system" fn allouer(taille: usize) -> usize {
        // Pas à zéro : c'est à celui qui la demande.
        vec![0x5555_5555_5555_5555u64; taille.div_ceil(8)].leak().as_ptr() as usize
    }

    /// Note dans la réserve le modèle dont elle vient.
    pub extern "system" fn preparer(reserve: usize, modele: usize) {
        unsafe {
            for k in 0..4 {
                assert_eq!(mot(reserve + 8 * k).load(SeqCst), 0, "une réserve arrive vide");
            }
            mot(reserve).store(modele as u64, SeqCst);
        }
    }
}

fn jeu() -> &'static Jeu {
    JEU.get_or_init(|| Jeu {
        groupe: petit::ZERO.ici(),
        fabriquer: petit::fabriquer,
        eveiller: petit::eveiller,
        allouer: petit::allouer,
        preparer: petit::preparer,
        budget: petit::BUDGET.as_ptr() as usize,
    })
}

fn attendre(quoi: &str, fini: impl Fn() -> bool) {
    let debut = Instant::now();
    while !fini() {
        assert!(debut.elapsed() < Duration::from_secs(20), "{quoi} : toujours pas après 20 s");
        std::thread::sleep(Duration::from_micros(200));
    }
}

fn dorment(groupe: &Groupe, n: usize) -> bool {
    unsafe {
        let fiches = mot(groupe.ici() + groupe::FICHES).load(SeqCst) as usize;
        (0..n).all(|k| demi(fiches + k * fiche::TAILLE + fiche::EVEILLE).load(SeqCst) == 0)
    }
}

/// Une partie en petit, du début à la fermeture : éteints, allumés, éteints au milieu, rallumés, fermés. Chaque travail est
/// fait une fois et une seule, les renforts n'ont pas de numéro, et éteints ils ne prennent rien.
#[test]
fn les_renforts_prennent_ce_que_les_ouvriers_ne_peuvent_pas() {
    let jeu = jeu();
    let renforts = 4;
    // Les essais tournent sur les cœurs économes : ne pas changer de place.
    ECONOMES.store(0, Relaxed);
    COMBIEN.store(renforts, Relaxed);
    EN_SERVICE.store(renforts, Relaxed);
    let huit = Descripteur { files: 6, ouvriers: 8, priorite: 2, _vide: 0, places: 0 };
    petit::fabriquer(petit::ZERO.ici(), 0, &huit);
    petit::fabriquer(petit::UN.ici(), 0, &Descripteur { ouvriers: 5, ..huit });
    fabriquer_avec(jeu);
    assert!(FAIT.load(SeqCst));
    let ici = petit::ZERO.ici();
    // Une fournée : des travaux qui en ajoutent d'autres, puis l'attente du dernier.
    let fournee = |racines: usize, chacun: usize| {
        let mut tous = Vec::new();
        for _ in 0..racines {
            let suivants: Vec<_> = (0..chacun).map(|_| petit::travail(30, Vec::new())).collect();
            tous.extend(&suivants);
            tous.push(petit::travail(30, suivants));
        }
        for t in tous.iter().filter(|t| !t.suivants.is_empty() || chacun == 0) {
            petit::ajouter(ici, t);
        }
        attendre("une fournée", || tous.iter().all(|t| t.fait.load(SeqCst) != 0));
        for t in &tous {
            assert_eq!(t.fait.load(SeqCst), 1, "un travail fait deux fois");
            let (par, renfort) = (t.par.load(SeqCst), t.renfort.load(SeqCst));
            assert!(if renfort { par == SANS_NUMERO } else { par < 8 }, "numéro {par}, renfort : {renfort}");
        }
        tous.iter().filter(|t| t.renfort.load(SeqCst)).count()
    };
    // Autant de fournées qu'il faut pour qu'ils en aient pris tant : sur un PC occupé, ils peuvent arriver tard.
    let ils_en_prennent = |tant: usize| {
        let debut = Instant::now();
        let mut pris = 0;
        while pris < tant {
            assert!(debut.elapsed() < Duration::from_secs(20), "allumés, ils n'en ont pris que {pris}");
            pris += fournee(20, 60);
        }
    };
    // Deux réveils donnés en même temps au même dormeur (le jeu le fait aussi) le font passer une fois de plus, déjà noté
    // endormi : le temps qu'il se recouche.
    let couches = |g: &Groupe, n: usize| {
        attendre("le repos", || dorment(g, n));
        std::thread::sleep(Duration::from_millis(5));
    };
    let au_repos = || {
        attendre("une file vide", || petit::en_file(ici) == 0);
        couches(&petit::ZERO, 8);
        couches(&NOTRE, renforts as usize);
    };

    assert_eq!(fournee(20, 60), 0, "éteints, ils ne prennent rien");
    au_repos();
    forcer(Essai::Renforts, true);
    ils_en_prennent(100);
    assert_eq!(unsafe { mot(NOTRE.ici() + groupe::AIDE).load(SeqCst) }, ici as u64);
    au_repos();
    // Peu de travail : les ouvriers du jeu suffisent, personne d'autre n'est réveillé.
    let demandes = petit::DEMANDES.load(SeqCst);
    for _ in 0..50 {
        fournee(4, 0);
    }
    assert_eq!(petit::DEMANDES.load(SeqCst), demandes, "quatre travaux pour huit ouvriers");
    // Le jeu prête son groupe 1 : il prend sa part, les renforts la leur.
    unsafe {
        mot(petit::UN.ici() + groupe::AIDE).store(ici as u64, SeqCst);
        mot(ici + groupe::AIDANT).store(petit::UN.ici() as u64, SeqCst);
    }
    ils_en_prennent(50);
    unsafe {
        mot(petit::UN.ici() + groupe::AIDE).store(0, SeqCst);
        mot(ici + groupe::AIDANT).store(0, SeqCst);
    }
    au_repos();

    // Éteints au milieu : au premier ajout d'après, plus rien n'est pris, sauf ce que chacun tenait.
    let longs: Vec<_> = (0..3000).map(|_| petit::travail(30, Vec::new())).collect();
    longs.iter().take(1000).for_each(|t| petit::ajouter(ici, t));
    forcer(Essai::Renforts, false);
    longs.iter().skip(1000).for_each(|t| petit::ajouter(ici, t));
    couches(&NOTRE, renforts as usize);
    let compte = || longs.iter().filter(|t| t.renfort.load(SeqCst)).count();
    let a_ce_moment = compte();
    attendre("les longs", || longs.iter().all(|t| t.fait.load(SeqCst) == 1));
    assert_eq!(compte(), a_ce_moment, "endormis, ils n'en prennent plus");
    assert_eq!(unsafe { mot(NOTRE.ici() + groupe::AIDE).load(SeqCst) }, 0);
    assert_eq!(fournee(20, 60), 0, "et éteints ils le restent");

    // La fermeture, au milieu d'une fournée : quand elle revient, aucun renfort ne tient plus rien, et rien ne les rallume.
    forcer(Essai::Renforts, true);
    let derniers: Vec<_> = (0..2000).map(|_| petit::travail(30, Vec::new())).collect();
    derniers.iter().take(1500).for_each(|t| petit::ajouter(ici, t));
    groupe_ferme(petit::UN.ici());
    assert!(!FERME.load(SeqCst), "un autre groupe : rien à faire");
    groupe_ferme(ici);
    assert!(FERME.load(SeqCst) && dorment(&NOTRE, renforts as usize));
    couches(&NOTRE, renforts as usize);
    let compte = || derniers.iter().filter(|t| t.renfort.load(SeqCst)).count();
    let a_ce_moment = compte();
    derniers.iter().skip(1500).for_each(|t| petit::ajouter(ici, t));
    attendre("les derniers", || derniers.iter().all(|t| t.fait.load(SeqCst) == 1));
    assert_eq!(compte(), a_ce_moment, "fermés, ils n'en prennent plus");
    forcer(Essai::Renforts, false);
}

/// Un objet du jeu en plein calcul à plusieurs, sa file de réserves vide.
fn objet(longueur: u32) -> usize {
    let ici = vec![0u64; 0x300 / 8].leak().as_ptr() as usize;
    let billets: &[AtomicU32] = (0..longueur).map(AtomicU32::new).collect::<Vec<_>>().leak();
    let places: &[AtomicU64] = (0..longueur).map(|_| AtomicU64::new(0)).collect::<Vec<_>>().leak();
    unsafe {
        demi(ici + objet::LONGUEUR).store(longueur, SeqCst);
        mot(ici + objet::BILLETS).store(billets.as_ptr() as u64, SeqCst);
        mot(ici + objet::PLACES).store(places.as_ptr() as u64, SeqCst);
    }
    ici
}

/// Retire une réserve, comme le fait celui qui les réunit.
fn retirer(ici: usize) -> Option<u64> {
    unsafe {
        let ou = demi(ici + objet::DEBUT).load(SeqCst);
        let longueur = demi(ici + objet::LONGUEUR).load(SeqCst);
        let place = (ou & (longueur - 1)) as usize;
        let billet = demi(mot(ici + objet::BILLETS).load(SeqCst) as usize + 4 * place);
        if billet.load(SeqCst) != ou.wrapping_add(1) {
            return None;
        }
        let r = mot(mot(ici + objet::PLACES).load(SeqCst) as usize + 8 * place).load(SeqCst);
        demi(ici + objet::DEBUT).store(ou.wrapping_add(1), SeqCst);
        billet.store(ou.wrapping_add(longueur), SeqCst);
        Some(r)
    }
}

/// Les numéros des vidages sont communs : un seul essai de réserves à la fois.
fn un_seul() -> MutexGuard<'static, ()> {
    static UN: Mutex<()> = Mutex::new(());
    UN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Un renfort a sa réserve à lui, par objet ; un autre fil n'en a pas ici, il passe par le jeu.
#[test]
fn les_cases_d_un_renfort_sont_a_lui() {
    let _un = un_seul();
    jeu();
    let (a, b) = (objet(8), objet(8));
    unsafe { assert_eq!((niveau(), poser_niveau(1), reserve(a), reserve_neuve(a), oublier_reserve(a)), (None, false, None, None, false)) };
    let fils: Vec<_> = (0..4)
        .map(|k| {
            std::thread::spawn(move || {
                RANG.set(k + 1);
                assert_eq!((niveau(), reserve(a), reserve(b)), (Some(3), Some(0), Some(0)));
                assert!(poser_niveau(k % 3));
                assert_eq!(niveau(), Some(k % 3));
                assert!(poser_niveau(3));
                assert_eq!(niveau(), Some(3));
                let ra = unsafe { reserve_neuve(a) }.expect("un renfort");
                let rb = unsafe { reserve_neuve(b) }.expect("un renfort");
                assert_eq!((reserve(a), reserve(b)), (Some(ra), Some(rb)));
                assert_eq!(unsafe { mot(ra).load(SeqCst) }, (a + objet::MODELE) as u64);
                assert!(oublier_reserve(a));
                assert_eq!((reserve(a), reserve(b)), (Some(0), Some(rb)), "finie, elle n'est plus jamais relue");
                assert!(oublier_reserve(b));
                (ra as u64, rb as u64)
            })
        })
        .collect();
    let (mut pour_a, mut pour_b): (Vec<u64>, Vec<u64>) = fils.into_iter().map(|f| f.join().expect("un fil")).unzip();
    pour_a.sort_unstable();
    pour_b.sort_unstable();
    for (ici, attendues) in [(a, pour_a), (b, pour_b)] {
        let mut vues: Vec<u64> = std::iter::from_fn(|| retirer(ici)).collect();
        vues.sort_unstable();
        assert_eq!(vues, attendues, "chacune est à réunir, une fois");
    }
}

/// La file des réserves : autant que sa longueur, pas une de plus, et rien de perdu quand plusieurs y mettent et en retirent.
#[test]
fn la_file_des_reserves_ne_perd_rien() {
    let ici = objet(8);
    for tour in 0..5u64 {
        (0..8).for_each(|k| unsafe { mettre_en_file(ici, 100 * tour + k) });
        unsafe { mettre_en_file(ici, 999) };
        assert_eq!(std::iter::from_fn(|| retirer(ici)).collect::<Vec<_>>(), (0..8).map(|k| 100 * tour + k).collect::<Vec<_>>());
    }
    let vues = Mutex::new(Vec::new());
    let mises = AtomicU64::new(0);
    std::thread::scope(|s| {
        for f in 0..4u64 {
            let mises = &mises;
            s.spawn(move || {
                for k in 0..5_000 {
                    // De la place pour les quatre qui mettent : la file n'est jamais pleine, tout doit y entrer. Le début se lit
                    // d'abord : lu après la fin, il aurait pu avancer, et la file paraîtrait moins pleine qu'elle ne l'est.
                    unsafe {
                        let reste = || {
                            let debut = demi(ici + objet::DEBUT).load(SeqCst);
                            demi(ici + objet::FIN).load(SeqCst).wrapping_sub(debut)
                        };
                        while reste() > 4 {
                            std::thread::yield_now();
                        }
                        mettre_en_file(ici, f * 10_000 + k + 1);
                    }
                    mises.fetch_add(1, SeqCst);
                }
            });
        }
        let (vues, mises) = (&vues, &mises);
        s.spawn(move || {
            let mut l = vues.lock().expect("seul");
            while l.len() < 20_000 {
                // Lu avant de retirer : toutes mises, une file vide l'est pour de bon.
                let toutes = mises.load(SeqCst) == 20_000;
                match retirer(ici) {
                    Some(r) => l.push(r),
                    None if toutes => panic!("{} sur 20 000", l.len()),
                    None => std::thread::yield_now(),
                }
            }
        });
    });
    let mut vues = vues.into_inner().expect("fini");
    vues.sort_unstable();
    let attendues: Vec<u64> = (0..4).flat_map(|f| (0..5_000).map(move |k| f * 10_000 + k + 1)).collect();
    assert_eq!(vues, attendues);
}

#[test]
fn un_renfort_pour_plusieurs_travaux_en_trop() {
    let n = |travaux: u32, siens| combien(16 * travaux, siens, 4, 6);
    assert_eq!([0, 8, 11, 12, 15, 16, 31, 32, 200].map(|t| n(t, 8)), [0, 0, 0, 1, 1, 2, 5, 6, 6]);
    assert_eq!([13, 16, 17, 21].map(|t| n(t, 13)), [0, 0, 1, 2], "le jeu a déjà prêté son groupe 1");
    assert_eq!(combien(1, 0, 1, 6), 1, "un travail léger compte pour un");
    assert_eq!(combien(0, 8, 1, 6), 0);
    assert_eq!(combien(-32i32 as u32, 0, 1, 6), 0, "la somme, négative un instant");
    let t = texte(4, 200, 2_000, 30_000, 10.).expect("une ligne");
    assert!(t.contains("0.30 ms de calcul à eux 4") && t.contains("20 ajouts") && t.contains("10 travaux chacun"), "{t}");
    assert_eq!(texte(6, 0, 0, 0, 10.), None);
}

/// Deux d'abord, puis deux de plus à chaque palier, jusqu'au nombre demandé ; sans palier, tous tout de suite.
#[test]
fn ils_entrent_en_service_deux_par_deux() {
    assert_eq!([0, 11, 12, 23, 24, 36, 1_000_000].map(|l| en_service(l, 12, 6)), [2, 2, 4, 4, 6, 6, 6]);
    assert_eq!([0, 12].map(|l| en_service(l, 12, 1)), [1, 1]);
    assert_eq!(en_service(0, 0, 6), 6);
}

/// Le jeu réunit les réserves d'un objet et vide ses cases sans que ce renfort l'ait oubliée : il ne la reprend jamais, et en
/// demande une autre. Celles des autres objets restent.
#[test]
fn une_reserve_deja_rendue_ne_ressert_pas() {
    let _un = un_seul();
    jeu();
    std::thread::spawn(|| {
        RANG.set(1);
        // Des objets d'un autre numéro que lui.
        let autre_que = |x: usize| std::iter::repeat_with(|| objet(8)).find(|&o| !std::ptr::eq(vidages(x), vidages(o))).expect("un autre");
        let a = objet(8);
        let b = autre_que(a);
        let ra = unsafe { reserve_neuve(a) }.expect("un renfort");
        let rb = unsafe { reserve_neuve(b) }.expect("un renfort");
        assert_eq!((reserve(a), reserve(b)), (Some(ra), Some(rb)));
        // Le jeu réunit celles d'`a`, rend leur mémoire, vide ses huit cases.
        assert_eq!(retirer(a), Some(ra as u64));
        cases_videes(a);
        let avant = PERIMEES.load(SeqCst);
        assert_eq!((reserve(a), reserve(b)), (Some(0), Some(rb)));
        assert_eq!(PERIMEES.load(SeqCst), avant + 1);
        assert_eq!(reserve(a), Some(0));
        // Une phase plus tard : une neuve, réunie à son tour.
        let encore = unsafe { reserve_neuve(a) }.expect("un renfort");
        assert_ne!(encore, ra);
        assert_eq!((reserve(a), reserve(b)), (Some(encore), Some(rb)));
        assert_eq!(retirer(a), Some(encore as u64));
        // Des objets qu'il ne revoit pas ne s'accumulent pas.
        for _ in 0..200 {
            let c = autre_que(b);
            unsafe { reserve_neuve(c) };
            cases_videes(c);
        }
        assert!(RESERVES.with_borrow(|r| r.len()) <= 34);
        assert_eq!(reserve(b), Some(rb));
    })
    .join()
    .expect("un renfort");
}
