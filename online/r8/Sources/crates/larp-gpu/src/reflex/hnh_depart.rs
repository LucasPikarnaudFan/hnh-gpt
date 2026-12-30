//! HNH, 29 déc. 2026 : un tour du jeu part quand il faut, pas plus tôt (`LARP_HNH_DEPART_JUSTE=1`, coupé par défaut).
//!
//! Un tour lit les touches, calcule, puis attend que le fil de rendu ait fini l'image d'avant. Quand la carte est le mur, le
//! pilote retient le jeu avant le tour et ce fil est déjà libre. Quand c'est le rendu qui est lent (une ville chargée), le
//! pilote ne retient plus rien : le tour part aussitôt et attend en son milieu, touches déjà lues. Dans la partie du
//! 29 déc. à 17h07 (249 858 images), une image sur quatre est dans ce cas, avec une dizaine de ms d'attente en moyenne
//! (estimé d'après la durée du calcul, calé sur les fenêtres de la sonde).
//!
//! Cette attente-là se fait ici, avant le tour, derrière celle du pilote : autant d'images, des touches lues plus tard.
//! [`place`] dit de combien, d'après les quatre derniers tours. Les repères de Reflex ne changent ni d'ordre ni de place :
//! le début du calcul est donné après.
//!
//! Le jeu écrit lui-même les deux heures de son attente, sur le fil de ses tours ([`rendez_vous`]). On les lit à la fin du
//! tour, sur ce même fil. Sans elles, ou si elles sortent du tour, rien n'est retenu.
//!
//! `LARP_HNH_DEPART_JUSTE=alterne` (`alterne:<secondes>`, 10 sinon) : éteint, allumé, allumé, éteint, et ainsi de suite,
//! pour comparer dans une seule partie ; le journal dit à quelle image du rapport de latence chaque fenêtre commence.
//!
//! `LARP_HNH_DEPART_JUSTE=observe` mesure les durées sur le fil des tours, sans jamais retenir son départ.

mod observation;
mod place;

use std::sync::atomic::{
    AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use place::{Depart, Suite, Tour};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// Entre deux lignes du journal, en µs.
const LIGNE: i64 = 10_000_000;

/// Où le jeu écrit les heures de son attente : il arrive, le fil de rendu est libre. 0 : on ne le sait pas.
static HEURES: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// Où le jeu écrit, à chaque tour, les heures (`QueryPerformanceCounter`) où il commence et finit d'attendre son fil de
/// rendu. À dire avant tout code du jeu ; une adresse mal alignée est refusée.
///
/// # Safety
/// Chacune est la place de huit octets lisibles jusqu'à la fin du programme, que seul le fil des tours du jeu écrit.
pub unsafe fn rendez_vous(arrive: usize, libre: usize) {
    if arrive != 0 && libre != 0 && arrive != libre && arrive % 8 == 0 && libre % 8 == 0 {
        HEURES[1].store(libre, Relaxed);
        // La première adresse publie la paire, avant le premier tour.
        HEURES[0].store(arrive, Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Regle {
    Coupe,
    Allume,
    Observe,
    /// Tour à tour, par fenêtres d'autant de µs.
    Alterne(i64),
}

fn lire(v: &str) -> Option<Regle> {
    let v = v.trim().to_ascii_lowercase();
    if v == "observe" {
        return Some(Regle::Observe);
    }
    match v.split_once(':').unwrap_or((v.as_str(), "")) {
        ("" | "0" | "off" | "false", "") => Some(Regle::Coupe),
        ("1" | "on" | "true", "") => Some(Regle::Allume),
        ("alterne", "") => Some(Regle::Alterne(10_000_000)),
        ("alterne", s) => s.parse().ok().filter(|s| (2..=600).contains(s)).map(|s: i64| Regle::Alterne(s * 1_000_000)),
        _ => None,
    }
}

fn regle() -> Regle {
    static REGLE: OnceLock<Regle> = OnceLock::new();
    *REGLE.get_or_init(|| {
        let Ok(v) = std::env::var("LARP_HNH_DEPART_JUSTE") else { return Regle::Coupe };
        let regle = lire(&v);
        let sait = HEURES[0].load(Acquire) != 0;
        match regle {
            None => tracing::warn!(v, "départ juste (HNH, LARP_HNH_DEPART_JUSTE) : 1, 0, observe, alterne ou alterne:<2 à 600 s> ; laissé coupé"),
            Some(Regle::Coupe) => {}
            Some(_) if !sait => {
                tracing::warn!("départ juste (HNH) : cette version du jeu ne dit pas où il attend son fil de rendu ; laissé coupé")
            }
            Some(Regle::Observe) => tracing::info!(
                "départ juste (HNH, LARP_HNH_DEPART_JUSTE) en observation seule, aucune retenue supplémentaire"
            ),
            Some(r) => tracing::info!(
                "départ juste (HNH, LARP_HNH_DEPART_JUSTE) : {} ; un tour qui attendrait le fil de rendu attend avant de lire les \
                 touches, {} ms au plus",
                if r == Regle::Allume { "allumé" } else { "allumé et éteint tour à tour" },
                place::AU_PLUS / 1_000
            ),
        }
        regle.filter(|_| sait).unwrap_or(Regle::Coupe)
    })
}

struct Etat {
    depart: Depart,
    /// Quand le tour en cours est parti, et si on l'a retenu.
    debut: Option<i64>,
    retenu: bool,
    /// L'alternance : sa première heure, la fenêtre en cours.
    origine: Option<i64>,
    fenetre: Option<i64>,
    compte: Compte,
}

static ETAT: Mutex<Etat> = Mutex::new(Etat {
    depart: Depart::neuf(),
    debut: None,
    retenu: false,
    origine: None,
    fenetre: None,
    compte: Compte::neuf(),
});

fn etat() -> MutexGuard<'static, Etat> {
    ETAT.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Etat {
    /// Le réglage sert pour le tour prêt à `t`, celui de l'image `image`.
    fn sert(&mut self, regle: Regle, t: i64, image: u64) -> bool {
        let Regle::Alterne(duree) = regle else { return regle == Regle::Allume };
        let fenetre = (t - *self.origine.get_or_insert(t)) / duree;
        let allume = matches!(fenetre.rem_euclid(4), 1 | 2);
        if self.fenetre.replace(fenetre) != Some(fenetre) {
            tracing::info!("départ juste (HNH) : {} à partir de l'image {image}", if allume { "allumé" } else { "éteint" });
        }
        allume
    }
}

/// Le pilote laisse partir un tour, celui de l'image `image` : attend encore s'il arriverait trop tôt au rendez-vous. Rend
/// cette attente, en µs. Sur le fil des tours du jeu.
pub(super) fn retenir(image: u64) -> u64 {
    retenir_selon(regle(), image)
}

fn retenir_selon(regle: Regle, image: u64) -> u64 {
    match regle {
        Regle::Coupe => return 0,
        Regle::Observe => {
            observation::commencer(image);
            return 0;
        }
        Regle::Allume | Regle::Alterne(_) => {}
    }
    let mut etat = etat();
    let pret = maintenant();
    let part = if etat.sert(regle, pret, image) { etat.depart.partir(pret) } else { pret };
    etat.retenu = part > pret;
    if etat.retenu {
        crate::hnh_cadence::attendre(Duration::from_micros((part - pret) as u64));
    }
    let debut = maintenant();
    etat.debut = Some(debut);
    let tenu = if etat.retenu { debut - pret } else { 0 };
    etat.compte.part(tenu);
    tenu as u64
}

/// Ce tour est fini, sur le même fil : les heures que le jeu y a écrites disent quand le suivant devra partir.
pub(super) fn finir() {
    match regle() {
        Regle::Coupe => return,
        Regle::Observe => return observation::finir(),
        Regle::Allume | Regle::Alterne(_) => {}
    }
    let mut etat = etat();
    let Some(debut) = etat.debut.take() else { return };
    let [arrive, libre] = heures();
    let fini = maintenant();
    let retenu = etat.retenu;
    let suite = etat.depart.finir(Tour { debut, arrive, libre, fini });
    if let Some(phrase) = etat.compte.finit(fini, suite, retenu) {
        tracing::info!("départ juste (HNH) : {phrase}");
    }
}

/// Seulement sur le fil des tours et après le contrôle de la paire dans `regle`.
fn heures() -> [i64; 2] {
    // SAFETY: d'après le contrat de `rendez_vous`, sans quoi la règle est `Coupe` ; ce fil est celui qui les écrit.
    HEURES.each_ref().map(|h| en_us(unsafe { (h.load(Relaxed) as *const i64).read_volatile() }))
}

/// Une heure de `QueryPerformanceCounter`, en µs.
fn en_us(t: i64) -> i64 {
    static PAR_SECONDE: OnceLock<i64> = OnceLock::new();
    let par_seconde = *PAR_SECONDE.get_or_init(|| {
        let mut f = 0;
        // SAFETY: écrit dans une variable d'ici.
        unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    (i128::from(t) * 1_000_000 / i128::from(par_seconde)) as i64
}

fn maintenant() -> i64 {
    let mut t = 0;
    // SAFETY: écrit dans une variable d'ici.
    unsafe { QueryPerformanceCounter(&mut t) };
    en_us(t)
}

/// Pour la ligne du journal, depuis la dernière.
struct Compte {
    depuis: Option<i64>,
    tours: u32,
    retenus: u32,
    tenu: i64,
    plus_long: i64,
    /// Ce que les tours ont encore attendu en leur milieu.
    attente: i64,
    tards: u32,
    oublies: u32,
}

impl Compte {
    const fn neuf() -> Self {
        Self { depuis: None, tours: 0, retenus: 0, tenu: 0, plus_long: 0, attente: 0, tards: 0, oublies: 0 }
    }

    fn part(&mut self, tenu: i64) {
        self.retenus += u32::from(tenu > 0);
        self.tenu += tenu;
        self.plus_long = self.plus_long.max(tenu);
    }

    fn finit(&mut self, t: i64, suite: Suite, retenu: bool) -> Option<String> {
        self.tours += 1;
        match suite {
            Suite::Attente(us) => self.attente += us,
            Suite::Aucune => self.tards += u32::from(retenu),
            Suite::Oublie => self.oublies += 1,
        }
        if t - *self.depuis.get_or_insert(t) < LIGNE {
            return None;
        }
        let c = std::mem::replace(self, Self { depuis: Some(t), ..Self::neuf() });
        let ms = |us: i64, n: u32| us as f64 / 1e3 / f64::from(n.max(1));
        Some(format!(
            "{} tours, {} retenus avant de lire les touches, {:.1} ms en moyenne, {:.1} au plus ; attente qui reste au milieu \
             d'un tour {:.1} ms ; {} arrivés trop tard ; {} oubliés",
            c.tours,
            c.retenus,
            ms(c.tenu, c.retenus),
            ms(c.plus_long, 1),
            ms(c.attente, c.tours),
            c.tards,
            c.oublies
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_variable_se_lit() {
        assert_eq!(lire("1"), Some(Regle::Allume));
        assert_eq!(lire(" On "), Some(Regle::Allume));
        assert_eq!(lire("0"), Some(Regle::Coupe));
        assert_eq!(lire(" Observe "), Some(Regle::Observe));
        assert_eq!(lire("observe:"), None);
        assert_eq!(lire("observe:1"), None);
        assert_eq!(lire(""), Some(Regle::Coupe));
        assert_eq!(lire("alterne"), Some(Regle::Alterne(10_000_000)));
        assert_eq!(lire("alterne:15"), Some(Regle::Alterne(15_000_000)));
        for v in ["2", "1:5", "alterne:1", "alterne:601", "alterne:-5", "alterne:x"] {
            assert_eq!(lire(v), None, "{v}");
        }
    }

    #[test]
    fn observer_ne_demande_aucune_retenue() {
        // Sans lecture des heures externes ni changement de la variable d'environnement.
        for image in [0, 1, 10_000, u64::MAX] {
            assert_eq!(retenir_selon(Regle::Observe, image), 0);
        }
    }

    /// Chaque moitié d'une paire de fenêtres est allumée une fois sur deux en premier.
    #[test]
    fn l_alternance_est_equilibree() {
        let mut etat = Etat {
            depart: Depart::neuf(),
            debut: None,
            retenu: false,
            origine: None,
            fenetre: None,
            compte: Compte::neuf(),
        };
        let vus: Vec<bool> = (0..8).map(|k| etat.sert(Regle::Alterne(10_000_000), 5 + k * 10_000_000, k as u64)).collect();
        assert_eq!(vus, [false, true, true, false, false, true, true, false]);
        assert!(etat.sert(Regle::Allume, 0, 0) && !etat.sert(Regle::Coupe, 0, 0));
    }

    /// Les heures lues à la place dite, avec la vraie horloge : un tour qui attend 12 ms en son milieu en attend bientôt
    /// presque autant avant de partir.
    #[test]
    fn les_heures_du_jeu_font_partir_plus_tard() {
        static JEU: [std::sync::atomic::AtomicI64; 2] = [const { std::sync::atomic::AtomicI64::new(0) }; 2];
        let brut = || {
            let mut t = 0;
            // SAFETY: écrit dans une variable d'ici.
            unsafe { QueryPerformanceCounter(&mut t) };
            t
        };
        let mut depart = Depart::neuf();
        let (mut fini, mut attentes) = (maintenant(), Vec::new());
        for _ in 0..24 {
            let rendu = fini + 15_000;
            let pret = maintenant();
            let part = depart.partir(pret);
            crate::hnh_cadence::attendre(Duration::from_micros((part - pret) as u64));
            let debut = maintenant();
            crate::hnh_cadence::attendre(Duration::from_micros(3_000));
            JEU[0].store(brut(), Relaxed);
            crate::hnh_cadence::attendre(Duration::from_micros((rendu - maintenant()).max(0) as u64));
            JEU[1].store(brut(), Relaxed);
            let [arrive, libre] = JEU.each_ref().map(|h| en_us(h.load(Relaxed)));
            fini = maintenant();
            depart.finir(Tour { debut, arrive, libre, fini });
            attentes.push(libre - arrive);
        }
        let au_debut = attentes[1];
        attentes[12..].sort_unstable();
        // La machine peut être chargée : la médiane, et une large borne.
        assert!(au_debut > 9_000 && attentes[18] < 5_000, "{au_debut} puis {:?}", &attentes[12..]);
    }

    #[test]
    fn la_ligne_du_journal_compte_dix_secondes() {
        let mut c = Compte::neuf();
        let mut phrases = Vec::new();
        for i in 0..=300i64 {
            c.part(if i % 3 == 0 { 12_000 } else { 0 });
            let suite = if i % 3 == 1 { Suite::Aucune } else { Suite::Attente(1_500) };
            phrases.extend(c.finit(i * 40_000, suite, i % 3 == 0));
        }
        assert_eq!(phrases.len(), 1);
        assert!(phrases[0].starts_with("251 tours, 84 retenus avant de lire les touches, 12.0 ms en moyenne, 12.0 au plus"), "{}", phrases[0]);
        assert!(phrases[0].contains("0 arrivés trop tard ; 0 oubliés"), "{}", phrases[0]);
    }
}
