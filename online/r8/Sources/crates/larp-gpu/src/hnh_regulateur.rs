//! HNH, 29 déc. 2026 : tenir la cadence (F10 « Tenir la cadence », `hnh_hold_fps` ; `LARP_HNH_REGULATEUR=<images par
//! seconde>`). Coupé par défaut : une lecture par image, et rien d'autre.
//!
//! Avec des réglages légers, en ville, c'est le calcul du jeu qui fait la durée de l'image, et sa seule prise connue est le
//! nombre de gens et de voitures. Ce module mesure chaque image, dit qui la tient, et la [`loi`] baisse ou remonte
//! doucement trois lignes de F10 : la foule, le trafic, et en dernier la distance d'affichage. Il multiplie la valeur du
//! joueur, sans la changer ni l'écrire. Un menu, une pause, une cinématique ou un chargement rendent tout aussitôt.
//!
//! `LARP_HNH_REGULATEUR_BORNES=foule:50-100,trafic:50-100,dessin:70-100` : jusqu'où, en pour cent de la valeur du joueur.
//! Le temps de la carte vient du rapport du pilote (`LARP_HNH_LATENCE=1`) : sans lui, rien ne baisse.
//!
//! Journal : une ligne toutes les 10 s et à chaque changement de sens, « cadence (HNH) ». Deux fils passent ici, celui
//! des tours du jeu ([`tour_commence`]) et celui qui prend les réglages ([`niveaux`]), une fois chacun par image.

pub mod loi;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use loi::{Arret, Bornes, Decision, Geste, Loi, Niveaux, Tient, Visee};

/// Ce que le joueur peut viser ; au-delà, refusé.
pub const CIBLES: std::ops::RangeInclusive<f64> = 20.0..=240.0;
/// Entre deux lignes du journal quand rien ne change de sens.
const LIGNE: Duration = Duration::from_secs(10);
/// Le monde absent depuis plus longtemps : un chargement. Revenu depuis moins longtemps : pas encore fini.
const ABSENT: Duration = Duration::from_secs(1);
const POSE: Duration = Duration::from_secs(5);

/// Les images par seconde à tenir ; 0 : coupé.
static CIBLE: AtomicU32 = AtomicU32::new(0);
/// Coupé, mais le jeu a encore nos niveaux.
static A_RENDRE: AtomicBool = AtomicBool::new(false);
static ETAT: Mutex<Option<Etat>> = Mutex::new(None);

struct Etat {
    loi: Loi,
    depart: Instant,
    /// Le tour en cours, puis fini : quand il a commencé, et sa durée en ms.
    tour: Option<(Instant, Option<f32>)>,
    arret: Option<Arret>,
    /// Depuis quand le monde n'est plus dessiné, et s'il faut attendre qu'il se pose.
    absent: Option<Instant>,
    charge: bool,
    derniere: Option<Decision>,
    /// Le dernier sens : vers le haut ou non.
    monte: Option<bool>,
    dite: Option<Instant>,
}

impl Etat {
    fn neuf(bornes: Bornes) -> Self {
        Self {
            loi: Loi::neuve(bornes),
            depart: Instant::now(),
            tour: None,
            arret: None,
            absent: None,
            charge: false,
            derniere: None,
            monte: None,
            dite: None,
        }
    }

    fn heure(&self, maintenant: Instant) -> f64 {
        maintenant.saturating_duration_since(self.depart).as_secs_f64()
    }

    /// Le monde manque depuis un moment, ou vient seulement de revenir. Une image vide de temps en temps n'y change rien.
    fn chargement(&mut self, maintenant: Instant, monde: Option<Duration>) -> bool {
        match monde {
            None => self.charge |= maintenant.saturating_duration_since(*self.absent.get_or_insert(maintenant)) >= ABSENT,
            Some(depuis) => {
                self.absent = None;
                self.charge &= depuis < POSE;
            }
        }
        self.charge
    }

    /// Un tour commence : celui d'avant et son image sont complets.
    fn commencer(&mut self, maintenant: Instant, visee: Visee) {
        let avant = self.tour.replace((maintenant, None));
        if self.arret.is_some() {
            return;
        }
        if let Some((debut, Some(tour))) = avant {
            self.loi.image(ms(maintenant.saturating_duration_since(debut)), tour);
        }
        let Some(decision) = self.loi.decider(self.heure(maintenant), visee, None) else { return };
        let monte = match decision.geste {
            Geste::Rien => None,
            Geste::Baisse | Geste::BaisseDessin => Some(false),
            Geste::Remonte | Geste::RemonteDessin => Some(true),
        };
        let demi_tour = monte.is_some() && monte != self.monte;
        self.monte = monte.or(self.monte);
        self.derniere = Some(decision);
        if demi_tour || self.dite.is_none_or(|dite| maintenant.saturating_duration_since(dite) >= LIGNE) {
            self.dite = Some(maintenant);
            tracing::info!("cadence (HNH) : {}", phrase(&decision, visee));
        }
    }

    /// Ce qui arrête tout, ou plus rien. Au premier passage, tout est déjà rendu.
    fn arreter(&mut self, maintenant: Instant, visee: Visee, arret: Option<Arret>) {
        if arret == self.arret {
            return;
        }
        match arret {
            Some(raison) => {
                self.loi.decider(self.heure(maintenant), visee, Some(raison));
                self.derniere = None;
                let raison = match raison {
                    Arret::Menu => "menu ou pause",
                    Arret::Cinematique => "cinématique",
                    Arret::Chargement => "chargement",
                };
                tracing::info!("cadence (HNH) : {raison}, tout est à la valeur du joueur");
            }
            None => {
                self.loi.decider(self.heure(maintenant), visee, None);
                // L'image de la reprise compte la pause.
                (self.tour, self.dite, self.monte) = (None, Some(maintenant), None);
                let n = self.loi.niveaux();
                tracing::info!("cadence (HNH) : le jeu reprend, {}", parts(&n));
            }
        }
        self.arret = arret;
    }
}

fn ms(duree: Duration) -> f32 {
    duree.as_secs_f32() * 1000.0
}

fn etat() -> MutexGuard<'static, Option<Etat>> {
    ETAT.lock().unwrap_or_else(|e| e.into_inner())
}

/// `LARP_HNH_REGULATEUR_BORNES`, une fois ; refusée, ou absente : celles de la loi.
fn bornes() -> Bornes {
    static BORNES: OnceLock<Bornes> = OnceLock::new();
    *BORNES.get_or_init(|| {
        let texte = std::env::var("LARP_HNH_REGULATEUR_BORNES").unwrap_or_default();
        Bornes::lire(&texte).unwrap_or_else(|refus| {
            tracing::warn!("cadence (HNH, LARP_HNH_REGULATEUR_BORNES) : {refus} ; les bornes d'origine restent");
            Bornes::default()
        })
    })
}

/// La cible, sous le plafond d'images du moment. `None` : coupé.
fn visee() -> Option<Visee> {
    let ips = CIBLE.load(Relaxed);
    (ips != 0).then(|| Visee::neuve(ips, crate::overlay::advisor::frame_cap()))
}

/// F10 ou `LARP_HNH_REGULATEUR` : les images par seconde à tenir ; `None`, 0 ou une valeur hors de [`CIBLES`] : coupé, et tout
/// est rendu. Dès l'image suivante ; une autre cible garde les niveaux du moment.
pub fn demander(valeur: Option<f64>) {
    let ips = valeur.filter(|v| CIBLES.contains(v)).map_or(0, |v| v.round() as u32);
    // Sous le verrou : la loi neuve d'une cible, et celle qu'une coupure retire, ne se croisent pas.
    let mut garde = etat();
    if CIBLE.swap(ips, Relaxed) == ips {
        return;
    }
    if ips == 0 {
        *garde = None;
        A_RENDRE.store(true, Relaxed);
        tracing::info!("cadence (HNH) : coupée, tout est à la valeur du joueur");
        return;
    }
    garde.get_or_insert_with(|| Etat::neuf(bornes()));
    drop(garde);
    tracing::info!("cadence (HNH) : tenir {ips} images par seconde, {:?}", bornes());
    if !crate::reflex::latence() {
        tracing::warn!("cadence (HNH) : sans LARP_HNH_LATENCE=1, pas de rapport du pilote sur la carte : rien ne baissera");
    }
}

/// Allumé, ou à rendre : [`niveaux`] a quelque chose à dire.
#[inline]
pub fn en_service() -> bool {
    CIBLE.load(Relaxed) != 0 || A_RENDRE.load(Relaxed)
}

/// À chaque image, là où le jeu prend ses réglages : ce qui multiplie les valeurs du joueur. `arret` : ce que le jeu montre
/// à la place de la partie, s'il le sait.
pub fn niveaux(arret: Option<Arret>) -> Niveaux {
    let mut garde = etat();
    let (Some(e), Some(visee)) = (garde.as_mut(), visee()) else {
        A_RENDRE.store(false, Relaxed);
        return Niveaux::PLEINS;
    };
    let maintenant = Instant::now();
    let charge = e.chargement(maintenant, crate::world_drawn_for());
    e.arreter(maintenant, visee, arret.or(charge.then_some(Arret::Chargement)));
    e.loi.niveaux()
}

/// Un tour du jeu commence, le sommeil du pilote derrière lui ([`crate::reflex::tick_begin`]).
#[inline]
pub(crate) fn tour_commence() {
    let Some(visee) = visee() else { return };
    if let Some(e) = etat().as_mut() {
        e.commencer(Instant::now(), visee);
    }
}

/// Le tour est fini ([`crate::reflex::tick_end`]).
#[inline]
pub(crate) fn tour_fini() {
    if CIBLE.load(Relaxed) == 0 {
        return;
    }
    if let Some(e) = etat().as_mut() {
        e.tour = e.tour.map(|(debut, duree)| (debut, duree.or_else(|| Some(ms(debut.elapsed())))));
    }
}

/// Les images d'une lecture du rapport du pilote : la carte occupée et l'envoi, en µs. Une fois par seconde.
pub(crate) fn rapport(images: impl Iterator<Item = (u32, u32)>) {
    if CIBLE.load(Relaxed) == 0 {
        return;
    }
    if let Some(e) = etat().as_mut() {
        let t = e.heure(Instant::now());
        for (carte, envoi) in images {
            e.loi.rapport(t, carte as f32 / 1000.0, envoi as f32 / 1000.0);
        }
    }
}

fn parts(n: &Niveaux) -> String {
    format!("foule {:.0} %, trafic {:.0} %, distance {:.0} %", n.foule * 100.0, n.trafic * 100.0, n.dessin * 100.0)
}

/// Une fenêtre en une ligne du journal.
fn phrase(d: &Decision, visee: Visee) -> String {
    let v = &d.vue;
    let pilote = v.rapport.map_or("pas de rapport du pilote".into(), |(carte, envoi)| {
        format!("carte {carte:.1} (95e {:.1}), envoi {envoi:.1}", v.carte_95)
    });
    let tient = match d.tient {
        Tient::Cadence => "la cadence est tenue",
        Tient::Jeu => "le jeu tient l'image",
        Tient::Envoi => "l'envoi tient l'image",
        Tient::Carte => "la carte tient l'image",
        Tient::Autre => "ni le jeu, ni l'envoi, ni la carte",
        Tient::Inconnu => "on ne sait pas qui tient l'image",
    };
    let geste = match d.geste {
        Geste::Rien => "rien ne change",
        Geste::Baisse => "moins de gens et de voitures",
        Geste::Remonte => "les gens et les voitures reviennent",
        Geste::BaisseDessin => "distance réduite",
        Geste::RemonteDessin => "la distance revient",
    };
    format!(
        "visée {:.1} ms{}, image {:.1} (95e {:.1}), tour {:.1} (95e {:.1}), trou {:.1}, {pilote} ; {tient}, {geste} : {}",
        visee.ms,
        if visee.plafond { " (le plafond d'images)" } else { "" },
        v.image,
        v.image_95,
        v.tour,
        v.tour_95,
        v.trou,
        parts(&d.niveaux)
    )
}

/// Les lignes d'état de F10 (74 signes au plus), que `larp_hle` dit dans la langue de la fenêtre.
pub const PHRASES: [&str; 5] = [
    "Sans effet : le pilote ne dit pas le temps de la carte.",
    "Demandée. Elle se met en place en quelques secondes de jeu.",
    "Elle agit : un peu moins de passants et de voitures en ce moment.",
    "La carte graphique limite les FPS : la ville reste pleine.",
    "Rien à faire en ce moment : la ville est à ta valeur.",
];

/// L'une d'elles ; vide quand c'est coupé.
pub fn status() -> String {
    if CIBLE.load(Relaxed) == 0 {
        return String::new();
    }
    let laquelle = match etat().as_ref().and_then(|e| e.derniere) {
        _ if !crate::reflex::latence() => 0,
        None => 1,
        Some(d) if d.niveaux != Niveaux::PLEINS => 2,
        Some(d) if d.tient == Tient::Carte => 3,
        Some(_) => 4,
    };
    PHRASES[laquelle].into()
}

#[cfg(test)]
mod essais {
    use super::*;

    fn seconde(e: &Etat, s: f64) -> Instant {
        e.depart + Duration::from_secs_f64(s)
    }

    /// Des tours de 26 ms sans trou, à partir de `de`, pendant `duree` secondes.
    fn jouer(e: &mut Etat, visee: Visee, de: f64, duree: f64) -> f64 {
        let mut t = de;
        while t < de + duree {
            let debut = seconde(e, t);
            e.commencer(debut, visee);
            if let Some((_, tour)) = &mut e.tour {
                *tour = Some(25.9);
            }
            e.loi.rapport(t, 17.0, 12.0);
            t += 0.026;
        }
        t
    }

    /// Le monde absent une seconde est un chargement, qui finit cinq secondes après son retour ; une image vide, non.
    #[test]
    fn un_chargement_se_voit_au_monde_absent() {
        let mut e = Etat::neuf(Bornes::default());
        let mut voir = |t: f64, monde: Option<f64>| {
            let maintenant = seconde(&e, t);
            e.chargement(maintenant, monde.map(Duration::from_secs_f64))
        };
        assert!(!voir(0.0, None) && !voir(0.9, None) && voir(1.1, None) && voir(30.0, None));
        assert!(voir(31.0, Some(0.0)) && voir(35.0, Some(4.0)) && !voir(36.1, Some(5.1)) && !voir(60.0, Some(29.0)));
        // Une image vide au milieu de la partie, puis le monde.
        assert!(!voir(61.0, None) && !voir(61.02, Some(0.0)) && !voir(62.5, Some(1.5)) && !voir(63.0, None) && !voir(63.9, None));
        assert!(voir(64.1, None));
    }

    /// Les tours d'une ville trop lourde font baisser la foule ; un menu rend tout dans la même image, et la reprise ne
    /// compte pas la pause comme une image.
    #[test]
    fn les_tours_deviennent_des_niveaux() {
        let visee = Visee::neuve(45, 60);
        let mut e = Etat::neuf(Bornes::default());
        let t = jouer(&mut e, visee, 0.0, 20.0);
        let avant = e.loi.niveaux();
        assert!(avant.foule < 0.95 && avant.foule > 0.5 && avant.foule == avant.trafic && avant.dessin == 1.0, "{avant:?}");
        let d = e.derniere.unwrap();
        assert!((25.9..26.1).contains(&d.vue.image) && (25.8..26.0).contains(&d.vue.tour) && d.tient == Tient::Jeu, "{d:?}");

        let menu = seconde(&e, t);
        e.arreter(menu, visee, Some(Arret::Menu));
        assert_eq!((e.loi.niveaux(), e.derniere), (Niveaux::PLEINS, None));
        let t = jouer(&mut e, visee, t, 10.0);
        assert_eq!(e.loi.niveaux(), Niveaux::PLEINS);
        let reprise = seconde(&e, t);
        e.arreter(reprise, visee, None);
        assert_eq!(e.loi.niveaux(), avant);
        assert!(e.tour.is_none());
        jouer(&mut e, visee, t + 0.2, 2.6);
        let d = e.derniere.unwrap();
        assert!(d.vue.image_95 < 26.1, "{d:?}");
    }

    /// La ligne du journal dit la visée, les durées, qui tient et les niveaux ; F10 a la place de chaque phrase d'état.
    #[test]
    fn la_ligne_du_journal_dit_tout() {
        let vue = loi::Vue { images: 100, image: 26.12, image_95: 30.0, tour: 26.0, tour_95: 29.5, trou: 0.1, collees: 0.9, rapport: Some((17.2, 12.3)), carte_95: 18.4 };
        let niveaux = Niveaux { foule: 0.85, trafic: 0.8, dessin: 1.0 };
        let d = Decision { vue, tient: Tient::Jeu, geste: Geste::Baisse, niveaux };
        assert_eq!(
            phrase(&d, Visee::neuve(45, 60)),
            "visée 22.2 ms, image 26.1 (95e 30.0), tour 26.0 (95e 29.5), trou 0.1, carte 17.2 (95e 18.4), envoi 12.3 ; le jeu tient l'image, \
             moins de gens et de voitures : foule 85 %, trafic 80 %, distance 100 %"
        );
        let sans = Decision { vue: loi::Vue { rapport: None, ..vue }, tient: Tient::Inconnu, geste: Geste::Rien, niveaux };
        let dit = phrase(&sans, Visee::neuve(60, 60));
        assert!(dit.starts_with("visée 16.7 ms (le plafond d'images), ") && dit.contains("pas de rapport du pilote ; on ne sait pas"), "{dit}");
        assert!(PHRASES.iter().all(|p| p.chars().count() <= 74));
    }

    /// De bout en bout, dans un programme à part : coupé, rien n'est mesuré ; allumé, un arrêt et une coupure rendent tout, et
    /// une coupure le dit une fois au jeu.
    #[test]
    fn coupe_il_ne_fait_rien() {
        const ENFANT: &str = "LARP_TEST_HNH_REGULATEUR";
        if std::env::var_os(ENFANT).is_none() {
            let sortie = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(ENFANT, "1")
                .env("LARP_HNH_REGULATEUR_BORNES", "foule:80-90")
                .output()
                .unwrap();
            let dit = String::from_utf8_lossy(&sortie.stdout);
            assert!(sortie.status.success() && dit.contains("1 passed;"), "{dit}{}", String::from_utf8_lossy(&sortie.stderr));
            return;
        }
        let passer = || {
            tour_commence();
            tour_fini();
            rapport([(1000, 1000)].into_iter());
        };
        passer();
        assert!(!en_service() && etat().is_none() && status().is_empty());
        for refusee in [None, Some(0.0), Some(5.0), Some(1000.0), Some(f64::NAN)] {
            demander(refusee);
            assert!(!en_service() && etat().is_none(), "{refusee:?}");
        }

        demander(Some(60.0));
        assert!(en_service() && !status().is_empty());
        assert_eq!(visee(), Some(Visee::neuve(60, 0)));
        passer();
        passer();
        assert!(etat().as_ref().unwrap().tour.is_some());
        // La borne du haut vaut dès le départ, mais un menu rend tout.
        assert_eq!(niveaux(Some(Arret::Menu)), Niveaux::PLEINS);
        let n = niveaux(None);
        assert_eq!((n.foule, n.trafic, n.dessin), (0.9, 1.0, 1.0));
        // Une autre cible garde la loi en cours, une coupure l'oublie.
        etat().as_mut().unwrap().depart -= Duration::from_secs(7);
        demander(Some(45.0));
        assert!(etat().as_ref().unwrap().depart.elapsed() >= Duration::from_secs(7));
        demander(None);
        assert!(en_service(), "le jeu a encore nos niveaux");
        assert_eq!(niveaux(None), Niveaux::PLEINS);
        assert!(!en_service() && etat().is_none());
    }
}
