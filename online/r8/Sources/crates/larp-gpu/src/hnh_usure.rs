//! HNH, 29 déc. 2026 : l'usure des longues parties (`LARP_HNH_USURE=1`). Éteint par défaut : rien n'est compté, aucun fil,
//! aucune ligne.
//!
//! **Pourquoi.** Partie du 28 déc. (4 h 18). Les images allongées d'heure en heure suivent surtout ce que le PC faisait à côté
//! du jeu. Les gels de plus de 100 ms, eux, suivent la place libre de la carte : 0,2 par minute au-dessus de 1 800 Mio, 1,6
//! sous 1 100, au même âge de la partie. Quand la carte gagne d'un coup 100 Mio ou plus, l'image gèle une fois sur quinze si
//! elle a de la place, une fois sur trois si elle est presque pleine. Rien au journal ne dit QUEL appel attend. Ici : une ligne
//! par minute, avec les images, ce que font les autres programmes, l'horloge et la chaleur de la carte, sa place libre, et le
//! temps des créations d'objets sur la carte selon cette place.
//!
//! **Coût.** Par image, quelques additions. Par objet créé, deux lectures de l'heure. Le reste est lu une fois par minute, sur
//! un fil à part.

use std::ffi::c_void;
use std::fmt::Write as _;
use std::panic::Location;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

const MINUTE: Duration = Duration::from_secs(60);
/// Les places libres de la carte, en Mio, qui séparent les colonnes des créations.
const PLACES: [u64; 2] = [1100, 1500];
/// Un objet d'au moins cette taille est un tas ou un grand tampon : Windows doit lui trouver sa place.
const GRAND: u64 = 16 << 20;
/// Une case par milliseconde ; la dernière prend tout ce qui est plus long.
const CASES: usize = 256;
/// Une création ou un retour aussi long est nommé, les [`NOMMES`] plus longs de la minute.
const LONG: Duration = Duration::from_millis(10);
const NOMMES: usize = 4;

pub(crate) fn actif() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| demande(std::env::var("LARP_HNH_USURE").ok().as_deref()))
}

fn demande(texte: Option<&str>) -> bool {
    matches!(texte.map(str::trim), Some("1" | "on" | "true" | "yes"))
}

static DUREES: [AtomicU32; CASES] = [const { AtomicU32::new(0) }; CASES];
static TOTAL_US: AtomicU64 = AtomicU64::new(0);
static DESSINS: AtomicU64 = AtomicU64::new(0);
/// La place libre de la carte à la dernière image, et la plus petite de la minute, en Mio.
static PLACE: AtomicU64 = AtomicU64::new(u64::MAX);
static PLACE_BAS: AtomicU64 = AtomicU64::new(u64::MAX);
/// Les images où Windows donnait au jeu moins de mémoire de carte qu'il n'en avait pris. Vu une fois en sept parties, le 28 déc. à
/// 15:10 (trois images) : 30 des 38 tas de 128 Mio vus ensuite ont pris 20 ms et plus. Des tas lents existent aussi sans cela.
static AU_BUDGET: AtomicU64 = AtomicU64::new(0);

/// Une image présentée `us` microsecondes après la précédente, avec `dessins` dessins.
pub(crate) fn image(us: u32, dessins: u64) {
    if !actif() {
        return;
    }
    static FIL: Once = Once::new();
    FIL.call_once(|| {
        let _ = std::thread::Builder::new().name("larp-hnh-usure".into()).spawn(minutes);
    });
    DUREES[(us as usize / 1000).min(CASES - 1)].fetch_add(1, Relaxed);
    TOTAL_US.fetch_add(u64::from(us), Relaxed);
    DESSINS.fetch_add(dessins, Relaxed);
    if let Some(f) = crate::cardmem::figures().filter(|f| f.budget != 0) {
        let place = f.budget.saturating_sub(f.used) >> 20;
        PLACE.store(place, Relaxed);
        PLACE_BAS.fetch_min(place, Relaxed);
        if f.used >= f.budget {
            AU_BUDGET.fetch_add(1, Relaxed);
        }
    }
}

/// Combien, combien de temps en tout et au plus, en µs.
pub(crate) struct Somme([AtomicU64; 3]);

impl Somme {
    pub(crate) const VIDE: Self = Self([const { AtomicU64::new(0) }; 3]);

    pub(crate) fn ajouter(&self, us: u64) {
        self.0[0].fetch_add(1, Relaxed);
        self.0[1].fetch_add(us, Relaxed);
        self.0[2].fetch_max(us, Relaxed);
    }

    pub(crate) fn prendre(&self) -> [u64; 3] {
        self.0.each_ref().map(|v| v.swap(0, Relaxed))
    }
}

/// Par sorte ([`SORTES`]), puis par place libre ([`colonne`]).
static CREATIONS: [[Somme; 3]; SORTES.len()] = [const { [Somme::VIDE; 3] }; SORTES.len()];
const SORTES: [&str; 6] = [
    "tas et grands objets",
    "tas de textures probables",
    "petits objets",
    "objets sans taille dite",
    "tas rendus",
    "objets rendus par le menage",
];
/// Une texture se pose dans un tas déjà fait en quelques dizaines de µs. Au-delà, un tas s'est fait pour elle, le plus souvent :
/// l'appel ne le dit pas (`crate::texheap`).
const TAS_FAIT_US: u64 = 500;

fn sorte(octets: u64, rendu: bool, us: u64) -> usize {
    match octets {
        0 if rendu => 5,
        _ if rendu => 4,
        0 if us >= TAS_FAIT_US => 1,
        0 => 3,
        1..GRAND => 2,
        _ => 0,
    }
}

/// Moins de 1 100 Mio libres, jusqu'à 1 500, plus.
fn colonne(place: u64) -> usize {
    PLACES.iter().filter(|&&p| place >= p).count()
}

/// Un objet long à créer ou à rendre.
struct Lent {
    us: u64,
    octets: u64,
    rendu: bool,
    place: u64,
    fil: String,
    lieu: &'static Location<'static>,
}

static LENTS: Mutex<Vec<Lent>> = Mutex::new(Vec::new());

/// Le temps d'un appel, compté quand elle est lâchée. Vide quand le relevé est éteint.
#[must_use]
pub(crate) struct Montre(Option<(Instant, u64, bool, &'static Location<'static>)>);

/// Un objet de `octets` octets se crée sur la carte (0 : taille pas dite).
#[track_caller]
pub(crate) fn creation(octets: u64) -> Montre {
    montre(octets, false, Location::caller())
}

/// Un tas de `octets` octets est rendu à Windows.
#[track_caller]
pub(crate) fn retour(octets: u64) -> Montre {
    montre(octets, true, Location::caller())
}

/// Un objet part sur `larp-reaper` (`crate::renderopt`) ; le dernier d'un tas de textures rend aussi ce tas.
#[track_caller]
pub(crate) fn menage() -> Montre {
    montre(0, true, Location::caller())
}

fn montre(octets: u64, rendu: bool, lieu: &'static Location<'static>) -> Montre {
    Montre(actif().then(|| (Instant::now(), octets, rendu, lieu)))
}

impl Drop for Montre {
    fn drop(&mut self) {
        if let Some((depuis, octets, rendu, lieu)) = self.0.take() {
            compter(depuis.elapsed(), octets, rendu, lieu, PLACE.load(Relaxed));
        }
    }
}

fn compter(duree: Duration, octets: u64, rendu: bool, lieu: &'static Location<'static>, place: u64) {
    let us = duree.as_micros() as u64;
    CREATIONS[sorte(octets, rendu, us)][colonne(place)].ajouter(us);
    if duree >= LONG {
        let fil = std::thread::current().name().unwrap_or("fil du jeu").to_owned();
        retenir(&mut LENTS.lock().unwrap_or_else(|e| e.into_inner()), Lent { us, octets, rendu, place, fil, lieu });
    }
}

/// Garde les plus longs, le plus long d'abord.
fn retenir(lents: &mut Vec<Lent>, l: Lent) {
    let i = lents.partition_point(|a| a.us >= l.us);
    if i < NOMMES {
        lents.insert(i, l);
        lents.truncate(NOMMES);
    }
}

/// Le temps du processeur depuis le début, en unités de 100 ns : ce programme, puis tout le PC sans son repos.
fn processeur() -> Option<(Instant, u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
    let cent_ns = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut ne, mut fini, mut noyau, mut calcul) = (zero, zero, zero, zero);
    let (mut repos, mut tout_noyau, mut tout_calcul) = (zero, zero, zero);
    // SAFETY: des lectures dans des places à nous ; un refus rend zéro.
    let lu = unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut ne, &mut fini, &mut noyau, &mut calcul) != 0
            && GetSystemTimes(&mut repos, &mut tout_noyau, &mut tout_calcul) != 0
    };
    // Le temps noyau du PC contient son repos.
    lu.then(|| {
        let tout = (cent_ns(tout_noyau) + cent_ns(tout_calcul)).saturating_sub(cent_ns(repos));
        (Instant::now(), cent_ns(noyau) + cent_ns(calcul), tout)
    })
}

/// Les cœurs occupés entre deux lectures : par le jeu, puis par tout le reste.
fn coeurs(avant: (Instant, u64, u64), apres: (Instant, u64, u64)) -> [f64; 2] {
    let mur = apres.0.duration_since(avant.0).as_secs_f64().max(1e-3) * 1e7;
    let jeu = apres.1.saturating_sub(avant.1);
    let tout = apres.2.saturating_sub(avant.2);
    [jeu as f64 / mur, tout.saturating_sub(jeu) as f64 / mur]
}

type Appareil = *mut c_void;
type Lire32 = unsafe extern "C" fn(Appareil, *mut u32) -> i32;
type LireSorte = unsafe extern "C" fn(Appareil, u32, *mut u32) -> i32;
type Lire64 = unsafe extern "C" fn(Appareil, *mut u64) -> i32;
/// `nvmlMemory_t` : la mémoire de la carte en tout, libre, prise, en octets, tous programmes compris.
type LireMemoire = unsafe extern "C" fn(Appareil, *mut [u64; 3]) -> i32;

/// La carte NVIDIA, lue par la bibliothèque de son pilote (`nvml.dll`, dans le dossier de Windows). Rien n'est réglé.
struct Carte {
    appareil: Appareil,
    horloge: LireSorte,
    chaleur: LireSorte,
    puissance: Lire32,
    raisons: Lire64,
    memoire: LireMemoire,
}

impl Carte {
    /// Rien sans carte NVIDIA, ou avec plusieurs. La bibliothèque reste ouverte jusqu'à la fin du programme.
    fn ouvrir() -> Option<Self> {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        // SAFETY: un nom fini par zéro, cherché dans le seul dossier de Windows.
        let module = unsafe {
            LoadLibraryExW(windows_sys::w!("nvml.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32)
        };
        if module.is_null() {
            return None;
        }
        macro_rules! fonction {
            ($nom:literal, $forme:ty) => {{
                // SAFETY: chaque nom va avec sa forme dans l'en-tête de NVML ; le module n'est jamais fermé.
                unsafe {
                    let f = GetProcAddress(module, windows_sys::s!($nom))?;
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $forme>(f)
                }
            }};
        }
        let debut = fonction!("nvmlInit_v2", unsafe extern "C" fn() -> i32);
        let combien = fonction!("nvmlDeviceGetCount_v2", unsafe extern "C" fn(*mut u32) -> i32);
        let premier = fonction!("nvmlDeviceGetHandleByIndex_v2", unsafe extern "C" fn(u32, *mut Appareil) -> i32);
        let (mut n, mut appareil) = (0, std::ptr::null_mut());
        // SAFETY: la bibliothèque est ouverte avant toute question ; les places sont à nous.
        let vue = unsafe { debut() == 0 && combien(&mut n) == 0 && n == 1 && premier(0, &mut appareil) == 0 };
        if !vue || appareil.is_null() {
            return None;
        }
        Some(Self {
            appareil,
            horloge: fonction!("nvmlDeviceGetClockInfo", LireSorte),
            chaleur: fonction!("nvmlDeviceGetTemperature", LireSorte),
            puissance: fonction!("nvmlDeviceGetPowerUsage", Lire32),
            raisons: fonction!("nvmlDeviceGetCurrentClocksThrottleReasons", Lire64),
            memoire: fonction!("nvmlDeviceGetMemoryInfo", LireMemoire),
        })
    }

    fn lire(&self) -> Etat {
        let (mut mhz, mut degres, mut mw, mut raisons, mut memoire) = (0, 0, 0, 0, [0; 3]);
        // SAFETY: l'appareil vient de `ouvrir` ; les places sont à nous. Un refus laisse zéro.
        unsafe {
            (self.horloge)(self.appareil, 0, &mut mhz);
            (self.chaleur)(self.appareil, 0, &mut degres);
            (self.puissance)(self.appareil, &mut mw);
            (self.raisons)(self.appareil, &mut raisons);
            (self.memoire)(self.appareil, &mut memoire);
        }
        Etat { mhz, degres, watts: mw / 1000, raisons, libre: memoire[1] >> 20 }
    }
}

/// La mémoire vraiment libre de la carte en Mio, tous programmes compris, lue à chaque appel
/// ([`crate::cardmem::hnh_carte_place`]). Rien sans carte NVIDIA, ou avec plusieurs.
pub(crate) fn lecteur_de_place() -> Option<impl Fn() -> u64> {
    let carte = Carte::ouvrir()?;
    Some(move || {
        let mut memoire = [0; 3];
        // SAFETY: l'appareil vient de `ouvrir` ; la place est à nous. Un refus laisse zéro.
        unsafe { (carte.memoire)(carte.appareil, &mut memoire) };
        memoire[1] >> 20
    })
}

/// L'horloge des calculs, la chaleur, la puissance, ce qui retient l'horloge (les bits de NVML), et la mémoire vraiment libre
/// en Mio, tous programmes compris : le budget que Windows donne au jeu ne dit rien des autres.
#[derive(Clone, Copy, Default)]
struct Etat {
    mhz: u32,
    degres: u32,
    watts: u32,
    raisons: u64,
    libre: u64,
}

/// Ce qui retient l'horloge, en mots.
fn retenue(raisons: u64) -> String {
    const MOTS: [(u64, &str); 6] = [
        (0x1, "au repos"),
        (0x4, "puissance permise"),
        (0x8, "ralentie par la carte"),
        (0x20 | 0x40, "chaleur"),
        (0x80, "alimentation"),
        (0x100, "écran"),
    ];
    let dits: Vec<&str> = MOTS.iter().filter(|(b, _)| raisons & b != 0).map(|(_, m)| *m).collect();
    if dits.is_empty() { "par rien".into() } else { dits.join(", ") }
}

fn minutes() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    // SAFETY: baisse le rang de ce fil seulement.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
    let carte = Carte::ouvrir();
    let mut avant = processeur();
    for minute in 1u64.. {
        std::thread::sleep(MINUTE);
        let apres = processeur();
        let coeurs = avant.zip(apres).map(|(a, b)| coeurs(a, b));
        avant = apres;
        let durees = DUREES.each_ref().map(|c| c.swap(0, Relaxed));
        let m = Mesures {
            minute,
            total_us: TOTAL_US.swap(0, Relaxed),
            dessins: DESSINS.swap(0, Relaxed),
            coeurs,
            carte: carte.as_ref().map(Carte::lire),
            place: PLACE.load(Relaxed),
            place_bas: PLACE_BAS.swap(u64::MAX, Relaxed),
            au_budget: AU_BUDGET.swap(0, Relaxed),
            creations: CREATIONS.each_ref().map(|s| s.each_ref().map(Somme::prendre)),
            lents: std::mem::take(&mut *LENTS.lock().unwrap_or_else(|e| e.into_inner())),
            tables: crate::resource::hnh_tables(),
            zeros: crate::heaps::hnh_zeros::temps(),
        };
        if let Some(texte) = texte(&durees, &m) {
            tracing::info!("{texte}");
        }
    }
}

struct Mesures {
    minute: u64,
    total_us: u64,
    dessins: u64,
    coeurs: Option<[f64; 2]>,
    carte: Option<Etat>,
    place: u64,
    place_bas: u64,
    au_budget: u64,
    creations: [[[u64; 3]; 3]; SORTES.len()],
    lents: Vec<Lent>,
    tables: Option<[usize; 4]>,
    zeros: [[u64; 3]; 2],
}

/// Les images par seconde du centième d'images le plus lent, d'après les cases d'une milliseconde.
fn un_pour_cent(durees: &[u32; CASES]) -> f64 {
    let images: u64 = durees.iter().map(|&n| u64::from(n)).sum();
    let voulu = (images / 100).max(1);
    let (mut reste, mut ms) = (voulu, 0.0);
    for (case, &n) in durees.iter().enumerate().rev() {
        let pris = reste.min(u64::from(n));
        ms += pris as f64 * (case as f64 + 0.5);
        reste -= pris;
    }
    if ms > 0.0 { voulu as f64 * 1000.0 / ms } else { 0.0 }
}

fn ms(us: u64) -> f64 {
    us as f64 / 1000.0
}

/// `n` fois, la moyenne et le plus long, en ms.
fn dire([n, us, max]: [u64; 3]) -> String {
    if n == 0 { "0".into() } else { format!("{n} ({:.2}, {:.1})", ms(us) / n as f64, ms(max)) }
}

/// La ligne de la minute ; rien sans image.
fn texte(durees: &[u32; CASES], m: &Mesures) -> Option<String> {
    let images: u64 = durees.iter().map(|&n| u64::from(n)).sum();
    if images == 0 {
        return None;
    }
    let plus = |de: usize| durees[de..].iter().map(|&n| u64::from(n)).sum::<u64>();
    let mut t = format!(
        "usure (HNH, LARP_HNH_USURE), minute {} : {images} images de {:.2} ms, 1 % bas {:.1}, plus de 50 ms {}, plus de 100 ms {}, \
         {} dessins",
        m.minute,
        ms(m.total_us) / images as f64,
        un_pour_cent(durees),
        plus(50),
        plus(100),
        m.dessins / images
    );
    if let Some([jeu, reste]) = m.coeurs {
        let _ = write!(t, " ; coeurs occupes : jeu {jeu:.1}, reste du PC {reste:.1}");
    }
    if let Some(e) = m.carte {
        let _ = write!(
            t,
            " ; carte {} MHz, {} degres, {} W, retenue {}, vraiment libre {} Mio",
            e.mhz,
            e.degres,
            e.watts,
            retenue(e.raisons),
            e.libre
        );
    }
    if m.place != u64::MAX {
        let _ = write!(t, " ; place libre {} Mio, au plus bas {}, images au budget {}", m.place, m.place_bas.min(m.place), m.au_budget);
    }
    let _ = write!(t, " ; creations, nombre (moyenne, la plus longue en ms), place sous {} / jusqu'a {} / plus : ", PLACES[0], PLACES[1]);
    for (nom, s) in SORTES.iter().zip(&m.creations) {
        if s.iter().any(|c| c[0] != 0) {
            let _ = write!(t, "{nom} {} / {} / {}, ", dire(s[0]), dire(s[1]), dire(s[2]));
        }
    }
    if m.zeros.iter().any(|z| z[0] != 0) {
        let _ = write!(t, "essai des tas, remis a zero {}, sans {}, ", dire(m.zeros[0]), dire(m.zeros[1]));
    }
    let _ = write!(t, "les plus longs :");
    for l in &m.lents {
        let fichier = l.lieu.file().rsplit(['/', '\\']).next().unwrap_or("?");
        let place = if l.place == u64::MAX { "?".into() } else { l.place.to_string() };
        let _ = write!(
            t,
            " {:.0} ms{} {} Mio {fichier}:{} sur {} (place {place})",
            ms(l.us),
            if l.rendu { " rendu" } else { "" },
            l.octets >> 20,
            l.lieu.line(),
            l.fil
        );
    }
    if m.lents.is_empty() {
        t.push_str(" aucun");
    }
    if let Some([posees, adresses, textures, cibles]) = m.tables {
        let _ = write!(t, " ; tables : textures posees {posees}, adresses {adresses}, textures {textures}, cibles {cibles}");
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesures() -> Mesures {
        Mesures {
            minute: 7,
            total_us: 0,
            dessins: 0,
            coeurs: None,
            carte: None,
            place: u64::MAX,
            place_bas: u64::MAX,
            au_budget: 0,
            creations: [[[0; 3]; 3]; SORTES.len()],
            lents: Vec::new(),
            tables: None,
            zeros: [[0; 3]; 2],
        }
    }

    #[test]
    fn hnh_usure_ne_s_allume_que_sur_demande() {
        for non in [None, Some(""), Some("0"), Some("off"), Some("peut-etre")] {
            assert!(!demande(non), "{non:?}");
        }
        for oui in [Some("1"), Some(" on "), Some("true")] {
            assert!(demande(oui), "{oui:?}");
        }
        // Éteint (aucun essai ne pose la variable) : une création ne compte rien.
        assert!(creation(128 << 20).0.is_none() && retour(1).0.is_none() && menage().0.is_none());
        image(16_000, 10);
        assert_eq!((TOTAL_US.load(Relaxed), DESSINS.load(Relaxed)), (0, 0));
    }

    #[test]
    fn hnh_usure_range_par_taille_et_par_place() {
        assert_eq!([sorte(128 << 20, false, 9), sorte(65_536, false, 9), sorte(128 << 20, true, 9)], [0, 2, 4]);
        assert_eq!([sorte(GRAND, false, 9), sorte(GRAND - 1, false, 9)], [0, 2]);
        // Le ménage ne dit pas la taille ; un tas rendu la dit toujours.
        assert_eq!([sorte(0, true, 9), sorte(0, true, 90_000), sorte(1, true, 9)], [5, 5, 4]);
        // Une texture : posée dans un tas déjà fait, ou assez longue pour en avoir fait un.
        assert_eq!([sorte(0, false, 40), sorte(0, false, TAS_FAIT_US)], [3, 1]);
        assert_eq!([colonne(0), colonne(1099), colonne(1100), colonne(1499), colonne(1500), colonne(u64::MAX)], [0, 0, 1, 1, 2, 2]);
    }

    #[test]
    fn hnh_usure_le_centieme_le_plus_lent() {
        let mut d = [0u32; CASES];
        (d[30], d[99]) = (990, 10);
        // Dix images de 99,5 ms : 10,05 images par seconde.
        assert!((un_pour_cent(&d) - 1000.0 / 99.5).abs() < 1e-9);
        // Le centième déborde sur la case d'avant.
        (d[30], d[99]) = (995, 5);
        assert!((un_pour_cent(&d) - 10.0 * 1000.0 / (5.0 * 99.5 + 5.0 * 30.5)).abs() < 1e-9);
        assert_eq!(un_pour_cent(&[0; CASES]), 0.0);
    }

    #[test]
    fn hnh_usure_la_ligne_dit_tout_et_se_tait_sans_image() {
        let mut m = mesures();
        assert_eq!(texte(&[0; CASES], &m), None);
        let mut d = [0u32; CASES];
        (d[34], d[60], d[130]) = (98, 1, 1);
        (m.total_us, m.dessins) = (3_500_000, 600_000);
        m.coeurs = Some([10.0, 2.5]);
        m.carte = Some(Etat { mhz: 2700, degres: 61, watts: 300, raisons: 0x4, libre: 420 });
        (m.place, m.place_bas, m.au_budget) = (1050, 900, 3);
        m.creations[0][0] = [2, 150_000, 98_000];
        m.creations[1][2] = [3, 6_000, 4_000];
        m.creations[5][1] = [900, 45_000, 40_000];
        m.zeros = [[1, 98_000, 98_000], [1, 2_000, 2_000]];
        m.tables = Some([10, 20, 30, 40]);
        m.lents.push(Lent {
            us: 98_000,
            octets: 128 << 20,
            rendu: false,
            place: 1050,
            fil: "larp-submit-ahead".into(),
            lieu: Location::caller(),
        });
        let t = texte(&d, &m).unwrap();
        for dit in [
            "minute 7 : 100 images de 35.00 ms",
            "plus de 50 ms 2, plus de 100 ms 1, 6000 dessins",
            "jeu 10.0, reste du PC 2.5",
            "2700 MHz, 61 degres, 300 W, retenue puissance permise, vraiment libre 420 Mio",
            "place libre 1050 Mio, au plus bas 900, images au budget 3",
            "tas et grands objets 2 (75.00, 98.0) / 0 / 0, tas de textures probables 0 / 0 / 3 (2.00, 4.0), ",
            "objets rendus par le menage 0 / 900 (0.05, 40.0) / 0, ",
            "essai des tas, remis a zero 1 (98.00, 98.0), sans 1 (2.00, 2.0)",
            "98 ms 128 Mio hnh_usure.rs:",
            "sur larp-submit-ahead (place 1050)",
            "textures posees 10",
        ] {
            assert!(t.contains(dit), "il manque « {dit} » dans : {t}");
        }
        assert_eq!(retenue(0), "par rien");
        assert_eq!(retenue(0x44), "puissance permise, chaleur");
    }

    #[test]
    fn hnh_usure_garde_les_plus_longs_dans_l_ordre() {
        let mut v = Vec::new();
        for us in [30, 10, 50, 20, 40, 5] {
            retenir(&mut v, Lent { us, octets: 0, rendu: false, place: 0, fil: String::new(), lieu: Location::caller() });
        }
        assert_eq!(v.iter().map(|l| l.us).collect::<Vec<_>>(), [50, 40, 30, 20]);
    }

    #[test]
    fn hnh_usure_les_coeurs_du_reste_sont_sans_le_jeu() {
        let t = Instant::now();
        let [jeu, reste] = coeurs((t, 0, 0), (t + Duration::from_secs(1), 100_000_000, 125_000_000));
        assert!((jeu - 10.0).abs() < 1e-6 && (reste - 2.5).abs() < 1e-6, "{jeu} {reste}");
        assert!(processeur().is_some());
    }
}
