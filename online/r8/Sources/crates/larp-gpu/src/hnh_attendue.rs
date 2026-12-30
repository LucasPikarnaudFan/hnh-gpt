//! HNH, 29 déc. 2026 : les cœurs rapides prêtés au traducteur que quelqu'un attend
//! (`LARP_HNH_ATTENDUE_RAPIDE=1`, coupé par défaut ; `=2` à `=32` : à combien de traducteurs à la
//! fois, au lieu de [`PLAFOND`]). Sans objet sans `LARP_HNH_LISTES_ECONOMES=1`.
//!
//! Nos traducteurs restent sur les cœurs économes : les rapides sont au jeu. Mais quand le jeu envoie
//! ses listes, notre fil d'envoi s'endort jusqu'à ce que les dernières soient traduites, et la carte
//! attend derrière lui. Dans la partie du 28 décembre (15h10), il attend ainsi 6,3 ms par image ; entre
//! la préparation du lancer de rayons et l'envoi suivant, 1,9 ms sur 2,4. Pendant ce temps, deux à six
//! traducteurs finissent chacun leur liste, et les seize places rapides n'ont que zéro à trois ouvriers
//! du jeu. La même fonction dure 1,27 fois plus longtemps sur un cœur économe (mesuré).
//!
//! Quand notre fil d'envoi va s'endormir, et seulement alors, chaque traducteur qu'il attend reçoit les
//! places rapides, et les rend avec le cran qu'on lui avait déjà donné (`crate::list`, `WorkerSlot`). Le
//! dernier cœur rapide reste à la phase qui le garde ([`crate::hnh_places`]) : un fil à nous y dort au rang
//! le plus haut, un traducteur y resterait bloqué.
//!
//! Les ouvriers du jeu passent devant nos traducteurs. S'ils tiennent toutes les places rapides, un
//! traducteur qui n'aurait plus qu'elles attendrait que l'un d'eux finisse : 14 à 120 ms au lieu de 1 dans
//! le petit banc (seize ouvriers occupés sans arrêt). Il ne les a donc seules que [`SEULES`], le temps d'en
//! prendre une libre ; puis les économes lui sont rendues, et Windows l'y remet s'il attend encore
//! ([`Pret::elargir`]). Dans le banc, la même liste dure alors 0,78 ms au lieu de 0,97 quand il y a de la
//! place, et 1,01 à 1,26 au lieu de 0,97 à 1,21 quand il n'y en a aucune. Rendues tout de suite, il n'irait
//! pas : Windows préfère un cœur économe vide à l'autre moitié d'un rapide.
//!
//! L'essai `attendue` de `LARP_HNH_ESSAIS` le compare pendant une partie : le fil d'envoi demande [`allume`] juste avant
//! de prêter ; un prêt commencé s'élargit et se rend comme d'habitude. Éteint, il fait ce qu'il faisait sans.
//!
//! Rien d'autre ne change : mêmes listes, même ordre, mêmes octets pour la carte ; seul l'endroit où un
//! de nos fils calcule.

use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Relaxed},
};
use std::time::{Duration, Instant};

use crate::hnh_essais::{Essai, prevu, suit};
use crate::hnh_places::Coeur;

/// À combien de traducteurs à la fois : le jeu garde au moins trois des sept cœurs rapides.
const PLAFOND: usize = 4;
/// Moins de places que cela à prêter : le jeu n'en aurait plus assez.
const PLACES_AU_MOINS: u32 = 4;
/// Le temps, après le dernier prêt, où un traducteur n'a que les places rapides : ce qu'il lui faut pour
/// passer sur une qui est libre (10 à 60 µs se valent dans le banc).
const SEULES: Duration = Duration::from_micros(15);

struct Reglages {
    /// Les places prêtées, seules d'abord.
    rapides: usize,
    /// Les mêmes et les économes : ce qu'il garde ensuite.
    toutes: usize,
    /// À combien de traducteurs à la fois.
    plafond: usize,
}

static REGLAGES: OnceLock<Reglages> = OnceLock::new();
/// Combien en ont maintenant.
static PRETES: AtomicUsize = AtomicUsize::new(0);
/// Depuis la dernière ligne : prêts, refus faute de place, refus de Windows, microsecondes prêtées, prêts
/// rendus depuis un cœur économe.
static COMPTES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

fn plafond(texte: Option<&str>) -> Option<usize> {
    match texte?.trim() {
        "1" | "on" | "true" => Some(PLAFOND),
        autre => autre.parse().ok().filter(|n| (2..=32).contains(n)),
    }
}

/// À combien de traducteurs à la fois, si c'est demandé, ou si un essai de cette partie le fera.
fn demande() -> Option<usize> {
    static DEMANDE: OnceLock<Option<usize>> = OnceLock::new();
    *DEMANDE.get_or_init(|| {
        plafond(std::env::var("LARP_HNH_ATTENDUE_RAPIDE").ok().as_deref())
            .or_else(|| prevu(Essai::Attendue).then_some(PLAFOND))
    })
}

/// Les droits à ajouter à la poignée d'un traducteur pour qu'un autre fil puisse le déplacer.
#[cfg(windows)]
pub(crate) fn droits() -> u32 {
    use windows_sys::Win32::System::Threading::THREAD_QUERY_LIMITED_INFORMATION;
    if demande().is_some() {
        THREAD_QUERY_LIMITED_INFORMATION
    } else {
        0
    }
}

/// Les places à prêter : celles du jeu, sans le cœur qu'une phase garde pour elle seule. 0 : trop peu.
fn rapides(programme: usize, economes: usize, coeur: Option<Coeur>) -> usize {
    let garde = coeur.map_or(0, |c| c.place | c.voisines);
    let reste = programme & !economes & !garde;
    if programme & economes == 0 || reste.count_ones() < PLACES_AU_MOINS {
        0
    } else {
        reste
    }
}

#[cfg(windows)]
fn places_du_programme() -> usize {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessAffinityMask};
    let (mut programme, mut machine) = (0, 0);
    // SAFETY: deux mots à nous ; la poignée du programme est toujours bonne.
    let su = unsafe {
        GetProcessAffinityMask(GetCurrentProcess(), &raw mut programme, &raw mut machine)
    };
    if su != 0 { programme } else { 0 }
}

#[cfg(not(windows))]
fn places_du_programme() -> usize {
    0
}

/// Donne au fil les places `masque` et rend celles qu'il avait ; 0 si Windows refuse.
#[cfg(windows)]
fn deplacer(poignee: usize, soi: bool, masque: usize) -> usize {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    let fil = match poignee {
        // SAFETY: une poignée permanente, pour le fil qui appelle.
        0 if soi => unsafe { GetCurrentThread() },
        0 => return 0,
        _ => poignee as _,
    };
    // SAFETY: le fil qui appelle, ou un traducteur dont le poste tient la poignée ouverte.
    unsafe { SetThreadAffinityMask(fil, masque) }
}

#[cfg(not(windows))]
fn deplacer(_poignee: usize, _soi: bool, _masque: usize) -> usize {
    0
}

/// À appeler une fois, avant le premier traducteur, avec ce que reçoit [`crate::hnh_places`].
pub(crate) fn demarrer(economes: usize, coeur: Option<Coeur>) {
    let Some(plafond) = demande() else { return };
    let rapides = rapides(places_du_programme(), economes, coeur);
    if rapides == 0 {
        tracing::warn!(
            "listes attendues (HNH, LARP_HNH_ATTENDUE_RAPIDE) : sans objet, pas assez de cœurs rapides à prêter"
        );
        return;
    }
    if REGLAGES.set(Reglages { rapides, toutes: rapides | economes, plafond }).is_ok() {
        tracing::info!(
            places = format!("{rapides:#x}"),
            plafond,
            "listes attendues (HNH, LARP_HNH_ATTENDUE_RAPIDE) : le traducteur qu'on attend passe sur les cœurs rapides"
        );
    }
}

/// S'il y a des places à prêter ; pendant un essai, si c'est aussi son tour.
#[inline]
pub(crate) fn allume() -> bool {
    REGLAGES.get().is_some() && suit(Essai::Attendue, || true)
}

/// Attend que [`SEULES`] soit passé depuis `dernier`, le dernier prêt, sauf si `fini` ne le demande plus. Le
/// fil d'envoi, qui allait dormir.
pub(crate) fn laisser_partir(dernier: Instant, mut fini: impl FnMut() -> bool) {
    while dernier.elapsed() < SEULES && !fini() {
        std::hint::spin_loop();
    }
}

/// La place où tourne le fil qui appelle.
#[cfg(windows)]
fn place() -> usize {
    // SAFETY: sans argument ni effet.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentProcessorNumber() as usize }
}

#[cfg(not(windows))]
fn place() -> usize {
    0
}

/// Ce qu'un traducteur a de prêté. Dans son poste, sous le verrou du poste : le fil qui l'attend et lui
/// ne s'y croisent pas.
pub(crate) struct Pret {
    /// Il est sur les cœurs économes ; sinon il a déjà les rapides.
    ecarte: bool,
    /// Ses places d'avant ; 0 : rien de prêté.
    avant: usize,
    /// Il n'a que les places rapides : [`Self::elargir`] est dû.
    seules: bool,
    depuis: Option<Instant>,
}

impl Pret {
    pub(crate) const fn new() -> Self {
        Self {
            ecarte: false,
            avant: 0,
            seules: false,
            depuis: None,
        }
    }

    /// Le fil qui appelle va dormir jusqu'à ce que le traducteur `poignee`, déjà relevé d'un cran, ait
    /// fini. Vrai : les places rapides, seules, lui sont prêtées à l'instant ; à [élargir](Self::elargir).
    pub(crate) fn donner(&mut self, poignee: usize) -> bool {
        self.ecarte
            && self.avant == 0
            && REGLAGES
                .get()
                .is_some_and(|reglages| self.donner_avec(reglages, &PRETES, poignee))
    }

    fn donner_avec(&mut self, reglages: &Reglages, pretes: &AtomicUsize, poignee: usize) -> bool {
        let libre = |n: usize| (n < reglages.plafond).then_some(n + 1);
        if pretes.fetch_update(AcqRel, Relaxed, libre).is_err() {
            COMPTES[1].fetch_add(1, Relaxed);
            return false;
        }
        self.avant = deplacer(poignee, false, reglages.rapides);
        if self.avant == 0 {
            pretes.fetch_sub(1, AcqRel);
            COMPTES[2].fetch_add(1, Relaxed);
            return false;
        }
        self.seules = true;
        self.depuis = Some(Instant::now());
        COMPTES[0].fetch_add(1, Relaxed);
        true
    }

    /// Après [`laisser_partir`] : les places économes en plus. Le traducteur qui tourne sur un cœur rapide
    /// y reste ; celui qui en attend un encore repart.
    pub(crate) fn elargir(&mut self, poignee: usize) {
        if let Some(reglages) = REGLAGES.get() {
            self.elargir_avec(reglages, poignee);
        }
    }

    fn elargir_avec(&mut self, reglages: &Reglages, poignee: usize) {
        // (Refusé, il garde les rapides seules jusqu'à la fin de sa liste.)
        if std::mem::take(&mut self.seules) && deplacer(poignee, false, reglages.toutes) == 0 {
            COMPTES[2].fetch_add(1, Relaxed);
        }
    }

    /// Ce traducteur, qui appelle, n'a plus son rang : il retrouve ses places d'avant.
    pub(crate) fn rendre(&mut self) {
        self.rendre_avec(&PRETES);
    }

    fn rendre_avec(&mut self, pretes: &AtomicUsize) {
        if self.avant == 0 {
            return;
        }
        if self.avant >> (place() % usize::BITS as usize) & 1 != 0 {
            COMPTES[4].fetch_add(1, Relaxed);
        }
        if deplacer(0, true, self.avant) == 0 {
            // Il les garde, et son tour compte encore : essayé de nouveau la prochaine fois.
            static DIT: std::sync::Once = std::sync::Once::new();
            DIT.call_once(|| {
                tracing::warn!(
                    "listes attendues (HNH) : un traducteur n'a pas pu rendre les cœurs rapides"
                )
            });
            return;
        }
        self.avant = 0;
        self.seules = false;
        pretes.fetch_sub(1, AcqRel);
        if let Some(depuis) = self.depuis.take() {
            COMPTES[3].fetch_add(depuis.elapsed().as_micros() as u64, Relaxed);
        }
    }

    /// Ce traducteur, qui appelle, va passer sur les cœurs économes, ou en revenir.
    pub(crate) fn ecarter(&mut self, ecarte: bool) {
        self.rendre();
        self.ecarte = ecarte;
    }
}

/// La ligne, avec celle des images.
pub(crate) fn ligne(images: f64) {
    if REGLAGES.get().is_none() {
        return;
    }
    let [prets, pleins, refus, us, repris]: [f64; 5] =
        std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed) as f64 / images);
    tracing::info!(
        "listes attendues (HNH) par image : {prets:.1} traducteurs mis sur les cœurs rapides, {:.2} ms en tout, \
         {repris:.1} finis sur un économe faute de place ; {pleins:.1} laissés, le plafond atteint ; {refus:.1} \
         refusés par Windows",
        us / 1000.0,
    );
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// Les places qu'a le fil qui appelle.
    fn mes_places(toutes: usize) -> usize {
        let avant = deplacer(0, true, toutes);
        assert_ne!(deplacer(0, true, avant), 0);
        avant
    }

    /// Deux moitiés des places de ce programme ; rien si la machine n'en laisse qu'une.
    fn moities() -> Option<(usize, usize, usize)> {
        let toutes = places_du_programme();
        let mut basse = 0;
        for k in (0..usize::BITS)
            .filter(|k| toutes >> k & 1 != 0)
            .take(toutes.count_ones() as usize / 2)
        {
            basse |= 1 << k;
        }
        (basse != 0).then_some((toutes, basse, toutes & !basse))
    }

    #[test]
    fn attendue_lit_son_interrupteur() {
        for coupe in [
            None,
            Some(""),
            Some("0"),
            Some("off"),
            Some("non"),
            Some("33"),
            Some("-1"),
        ] {
            assert_eq!(plafond(coupe), None, "{coupe:?}");
        }
        for (texte, n) in [
            ("1", PLAFOND),
            (" on ", PLAFOND),
            ("true", PLAFOND),
            ("2", 2),
            ("8", 8),
            ("32", 32),
        ] {
            assert_eq!(plafond(Some(texte)), Some(n), "{texte}");
        }
    }

    #[test]
    fn attendue_laisse_le_coeur_garde_et_les_economes() {
        let garde = Some(Coeur {
            place: 1 << 14,
            voisines: 1 << 15,
        });
        assert_eq!(rapides(0xFFFF_FFFF, 0xFFFF_0000, garde), 0x3FFF);
        assert_eq!(rapides(0xFFFF_FFFF, 0xFFFF_0000, None), 0xFFFF);
        // Une seule sorte de cœurs, ou trop peu de rapides : rien à prêter.
        assert_eq!(rapides(0xFFFF, 0, garde), 0);
        assert_eq!(rapides(0xFFFF, 0xFFFF_0000, garde), 0);
        assert_eq!(
            rapides(
                0xFFF0_003F,
                0xFFF0_0000,
                Some(Coeur {
                    place: 1 << 4,
                    voisines: 1 << 5
                })
            ),
            0xF
        );
        assert_eq!(
            rapides(
                0xFFF0_001F,
                0xFFF0_0000,
                Some(Coeur {
                    place: 1 << 3,
                    voisines: 1 << 4
                })
            ),
            0
        );
    }

    /// Une poignée du fil qui appelle, comme celle que tient le poste d'un traducteur ; jamais fermée (un essai).
    fn ma_poignee() -> usize {
        use windows_sys::Win32::Foundation::DuplicateHandle;
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, GetCurrentThread, THREAD_QUERY_LIMITED_INFORMATION,
            THREAD_SET_INFORMATION,
        };
        let mut poignee = std::ptr::null_mut();
        // SAFETY: les poignées permanentes de ce programme et de ce fil.
        let copie = unsafe {
            let moi = GetCurrentProcess();
            let droits = THREAD_SET_INFORMATION | THREAD_QUERY_LIMITED_INFORMATION;
            DuplicateHandle(moi, GetCurrentThread(), moi, &raw mut poignee, droits, 0, 0)
        };
        assert_ne!(copie, 0);
        poignee as usize
    }

    #[test]
    fn attendue_prete_a_un_autre_fil_et_il_rend_ses_places() {
        let Some((toutes, rapides, economes)) = moities() else {
            return;
        };
        let reglages = Reglages {
            rapides,
            toutes,
            plafond: 1,
        };
        let pretes = AtomicUsize::new(0);
        let (dire, su) = mpsc::channel();
        let (etape, attendre) = mpsc::channel::<()>();
        let (vu, fait) = mpsc::channel::<()>();
        let pret = std::sync::Mutex::new(Pret::new());
        let (poste, compte) = (&pret, &pretes);
        std::thread::scope(|s| {
            s.spawn(move || {
                assert_ne!(deplacer(0, true, economes), 0);
                poste.lock().unwrap().ecarter(true);
                dire.send(ma_poignee()).unwrap();
                attendre.recv().unwrap();
                assert_eq!(mes_places(toutes), rapides, "prêté par l'autre fil, les rapides seules");
                vu.send(()).unwrap();
                attendre.recv().unwrap();
                assert_eq!(mes_places(toutes), toutes, "puis les économes en plus");
                poste.lock().unwrap().rendre_avec(compte);
                assert_eq!(mes_places(toutes), economes, "rendu");
                // Sans rien de prêté, rendre ne change rien.
                poste.lock().unwrap().rendre_avec(compte);
                assert_eq!(mes_places(toutes), economes);
                vu.send(()).unwrap();
            });
            let poignee = su.recv().unwrap();
            assert!(pret.lock().unwrap().donner_avec(&reglages, &pretes, poignee));
            {
                let p = pret.lock().unwrap();
                assert_eq!((p.avant, p.seules, pretes.load(Relaxed)), (economes, true, 1));
            }
            // Le plafond : un second n'en a pas, et garde ses places.
            let mut autre = Pret {
                ecarte: true,
                ..Pret::new()
            };
            assert!(!autre.donner_avec(&reglages, &pretes, poignee));
            autre.elargir_avec(&reglages, poignee);
            assert_eq!((autre.avant, pretes.load(Relaxed)), (0, 1));
            etape.send(()).unwrap();
            fait.recv().unwrap();
            pret.lock().unwrap().elargir_avec(&reglages, poignee);
            assert!(!pret.lock().unwrap().seules);
            etape.send(()).unwrap();
            fait.recv().unwrap();
            // Rendu depuis : l'élargir ne le déplace plus.
            pret.lock().unwrap().elargir_avec(&reglages, poignee);
        });
        assert_eq!(pretes.load(Relaxed), 0);
    }

    /// Un traducteur reçoit une seule place « rapide », tenue par un fil qui ne s'arrête pas. Vrai : il avance encore
    /// dans le temps donné. `elargir` : comme dans le jeu. Sans l'élargir, le fil qui tient la place passe devant (à
    /// égalité, Windows les ferait alterner).
    fn avance_encore(elargir: bool, temps: Duration) -> Option<bool> {
        use std::sync::atomic::AtomicBool;
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
        };
        let (_, basses, hautes) = moities()?;
        let une = 1 << basses.trailing_zeros();
        let reglages = Reglages {
            rapides: une,
            toutes: une | hautes,
            plafond: 1,
        };
        let pretes = AtomicUsize::new(0);
        let (tient, assez, fini) = (
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicBool::new(false),
        );
        let pas = AtomicUsize::new(0);
        std::thread::scope(|s| {
            s.spawn(|| {
                assert_ne!(deplacer(0, true, reglages.rapides), 0);
                if !elargir {
                    // SAFETY: le fil qui appelle.
                    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                }
                tient.store(true, Relaxed);
                while !assez.load(Relaxed) {
                    std::hint::spin_loop();
                }
            });
            let (dire, su) = mpsc::channel();
            let (pas, tient, fini) = (&pas, &tient, &fini);
            s.spawn(move || {
                assert_ne!(deplacer(0, true, hautes), 0);
                while !tient.load(Relaxed) {
                    std::thread::yield_now();
                }
                dire.send(ma_poignee()).unwrap();
                while !fini.load(Relaxed) {
                    pas.fetch_add(1, Relaxed);
                }
            });
            let poignee = su.recv().unwrap();
            let mut pret = Pret {
                ecarte: true,
                ..Pret::new()
            };
            let prete = pret.donner_avec(&reglages, &pretes, poignee);
            laisser_partir(Instant::now(), || false);
            if elargir {
                pret.elargir_avec(&reglages, poignee);
            }
            // (Les places qu'il avait, les mêmes remises : ce qu'il a le droit de faire ne dépend pas de la charge.)
            let voulues = if elargir { reglages.toutes } else { reglages.rapides };
            let places = deplacer(poignee, false, voulues);
            let (vu, debut) = (pas.load(Relaxed), Instant::now());
            while pas.load(Relaxed) < vu + 1000 && debut.elapsed() < temps {
                std::thread::yield_now();
            }
            let avance = pas.load(Relaxed) >= vu + 1000;
            assez.store(true, Relaxed);
            fini.store(true, Relaxed);
            assert!(prete);
            assert_eq!(places, voulues, "les places du traducteur prêté");
            Some(avance)
        })
    }

    #[test]
    fn attendue_ne_laisse_pas_un_traducteur_affame() {
        if moities().is_none() {
            return;
        }
        // Élargi, il avance : aussitôt s'il y a une place, à son tour quand mille autres essais les prennent toutes.
        let longtemps = Duration::from_secs(20);
        assert_eq!(avance_encore(true, longtemps), Some(true), "le traducteur prêté n'avance plus");
        // Sans l'élargir (le prêt d'avant), il attend que l'autre s'arrête : cet essai le voit. (Cinq fois : Windows
        // finit par laisser passer un fil qui attend depuis longtemps.)
        let court = Duration::from_millis(40);
        assert!(
            (0..5).any(|_| avance_encore(false, court) == Some(false)),
            "l'essai ne tient pas la place rapide"
        );
    }

    #[test]
    fn attendue_refusee_ne_compte_pas() {
        let pretes = AtomicUsize::new(0);
        let mut pret = Pret {
            ecarte: true,
            ..Pret::new()
        };
        // Aucune poignée : personne à déplacer.
        let reglages = Reglages {
            rapides: 1,
            toutes: 3,
            plafond: 4,
        };
        assert!(!pret.donner_avec(&reglages, &pretes, 0));
        assert_eq!((pret.avant, pret.seules, pretes.load(Relaxed)), (0, false, 0));
        // Coupé (aucun réglage posé dans les essais) : rien, même à la demande.
        assert!(!allume() && !pret.donner(0));
        assert_eq!(pret.avant, 0);
    }

    #[test]
    fn attendue_n_attend_pas_plus_que_prevu() {
        let debut = Instant::now();
        laisser_partir(debut, || false);
        assert!(debut.elapsed() >= SEULES);
        // Déjà passé, ou plus rien à attendre : tout de suite.
        let mut questions = 0;
        laisser_partir(debut, || {
            questions += 1;
            false
        });
        assert_eq!(questions, 0);
        // (Un dernier prêt à venir : le fil de l'essai peut perdre sa place avant la première question.)
        laisser_partir(Instant::now() + Duration::from_secs(60), || {
            questions += 1;
            true
        });
        assert_eq!(questions, 1);
    }
}
