//! HNH, 29 déc. 2026 : ce que l'écran a vraiment montré (`LARP_HNH_FG_ECRAN=1`, coupé par défaut ; pour le banc, pas
//! pour jouer).
//!
//! Tout ce qu'on sait des images ajoutées s'arrête à la fin de la carte : le kit de NVIDIA les place ensuite tout
//! seul. Windows, lui, dit pour la dernière image arrivée à l'écran son numéro et le rafraîchissement où elle y est
//! arrivée. Un fil le lui demande toutes les millisecondes environ : la durée de chaque image à l'écran, vraies et
//! ajoutées ensemble, et celles qui n'y sont jamais passées.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, Once, OnceLock};
use std::time::Duration;

use windows::Win32::Graphics::Dxgi::{DXGI_FRAME_STATISTICS, IDXGISwapChain3};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::core::Interface;

use crate::hnh_fluidite::maintenant;

/// Entre deux questions ; et entre deux regards quand le kit ne montre rien.
const PAS: Duration = Duration::from_millis(1);
const REPOS: Duration = Duration::from_millis(50);
/// Sans image du kit depuis autant, la chaîne est rendue : Windows n'en veut qu'une par fenêtre, et le moteur doit
/// pouvoir la refaire.
const RENDUE_US: u64 = 200_000;
/// Les durées gardées pour connaître l'ordinaire du moment.
const SUIVIES: usize = 32;
/// Une durée plus longue est un gel ou un chargement : elle ne compte pas.
const TROU_US: u64 = 100_000;
/// Un écart à l'ordinaire plus grand se voit. Entre deux pas d'un écran à 400 Hz (2,5 et 5 ms), pour que le compte ne
/// dépende pas de quelques microsecondes.
const VISIBLE_US: u32 = 4_000;
/// Les images affichées d'une ligne du journal.
const LIGNE: usize = 2_400;
/// Autant de refus de suite : le fil se tait et n'insiste plus.
const REFUS: u32 = 5_000;

/// L'heure d'un rafraîchissement, d'après le dernier que Windows a daté.
#[derive(Default)]
struct Horloge {
    /// Le dernier rafraîchissement daté : son numéro, son heure en µs ; et la durée de l'un à l'autre.
    dernier: Option<(u32, u64)>,
    duree: u64,
}

impl Horloge {
    /// Windows a daté le rafraîchissement `numero` de `heure` : l'heure de celui où l'image est arrivée, `arrivee`.
    fn heure(&mut self, numero: u32, heure: u64, arrivee: u32) -> u64 {
        if let Some((avant, quand)) = self.dernier.replace((numero, heure)) {
            let n = u64::from(numero.wrapping_sub(avant));
            if (1..1_000).contains(&n) && heure > quand {
                self.duree = (heure - quand) / n;
            }
        }
        heure.saturating_sub(u64::from(numero.wrapping_sub(arrivee).min(100)) * self.duree)
    }
}

/// Les images vues à l'écran, et ce que la ligne du journal en dit.
#[derive(Default)]
struct Ecran {
    derniere: Option<(u32, u64)>,
    suivies: VecDeque<u32>,
    durees: Vec<u32>,
    ecarts: Vec<u32>,
    jamais: u32,
}

impl Ecran {
    /// L'image `image` est arrivée à l'écran à `heure` (µs). La phrase du journal, quand il y a assez d'images.
    fn noter(&mut self, image: u32, heure: u64) -> Option<String> {
        let (avant, quand) = *self.derniere.get_or_insert((image, heure));
        let passees = image.wrapping_sub(avant);
        if passees == 0 {
            return None;
        }
        self.derniere = Some((image, heure));
        let duree = heure.saturating_sub(quand);
        if passees > 1_000 || duree > TROU_US {
            self.suivies.clear();
            return None;
        }
        self.jamais += passees - 1;
        let duree = duree as u32;
        if self.suivies.len() == SUIVIES {
            let mut rangees: Vec<u32> = self.suivies.iter().copied().collect();
            rangees.sort_unstable();
            self.durees.push(duree);
            self.ecarts.push(duree.abs_diff(rangees[SUIVIES / 2]));
            self.suivies.pop_front();
        }
        self.suivies.push_back(duree);
        (self.durees.len() >= LIGNE).then(|| self.phrase())
    }

    fn phrase(&mut self) -> String {
        let images = self.durees.len();
        let visibles = self.ecarts.iter().filter(|&&e| e > VISIBLE_US).count();
        self.durees.sort_unstable();
        self.ecarts.sort_unstable();
        let ms = |v: &[u32], centiemes: usize| f64::from(v[images * centiemes / 100]) / 1000.0;
        let phrase = format!(
            "{images} images arrivées à l'écran : chacune y reste {:.2} ms (médiane), {:.2} à {:.2} neuf fois sur dix ; écart à \
             l'ordinaire {:.2} ms (médiane), {:.2} une fois sur vingt, {:.1} % au-delà de 4 ; {} jamais montrées",
            ms(&self.durees, 50),
            ms(&self.durees, 5),
            ms(&self.durees, 95),
            ms(&self.ecarts, 50),
            ms(&self.ecarts, 95),
            visibles as f64 * 100.0 / images as f64,
            self.jamais,
        );
        self.durees.clear();
        self.ecarts.clear();
        self.jamais = 0;
        phrase
    }
}

fn demande() -> bool {
    static DEMANDE: OnceLock<bool> = OnceLock::new();
    *DEMANDE.get_or_init(|| {
        std::env::var("LARP_HNH_FG_ECRAN").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// La chaîne par laquelle le kit montre ses images, et quand il en a reçu une pour la dernière fois.
static CHAINE: Mutex<Option<Chaine>> = Mutex::new(None);
static MONTREE_US: AtomicU64 = AtomicU64::new(0);
/// Notre fil s'est arrêté : plus personne ne rendrait la chaîne. Se lit et s'écrit sous le verrou de [`CHAINE`].
static FINI: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
struct Chaine(IDXGISwapChain3);

// SAFETY : DXGI prend son propre verrou à chaque appel ; notre fil ne fait que lire ses compteurs.
unsafe impl Send for Chaine {}

fn chaine() -> MutexGuard<'static, Option<Chaine>> {
    CHAINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Quand le fil s'arrête, quelle qu'en soit la cause, la chaîne est rendue pour de bon.
struct Fin;

impl Drop for Fin {
    fn drop(&mut self) {
        let mut gardee = chaine();
        FINI.store(true, Relaxed);
        *gardee = None;
    }
}

/// Le kit montre une image par cette chaîne : un fil suit ce qui arrive à l'écran tant que ça dure.
pub(crate) fn suivre(montre: &IDXGISwapChain3) {
    if !demande() {
        return;
    }
    MONTREE_US.store(maintenant(), Relaxed);
    let mut gardee = chaine();
    if FINI.load(Relaxed) {
        return;
    }
    if gardee.as_ref().is_none_or(|c| c.0.as_raw() != montre.as_raw()) {
        *gardee = Some(Chaine(montre.clone()));
    }
    drop(gardee);
    static FIL: Once = Once::new();
    FIL.call_once(|| match std::thread::Builder::new().name("hnh-ecran".into()).spawn(regarder) {
        Ok(_) => tracing::info!("écran (HNH, LARP_HNH_FG_ECRAN) : la durée de chaque image à l'écran est suivie (banc)"),
        Err(e) => {
            tracing::warn!("écran (HNH) : pas de fil, rien n'est suivi : {e}");
            drop(Fin);
        }
    });
}

fn regarder() {
    let _fin = Fin;
    let mut frequence = 0;
    // SAFETY : une lecture simple.
    if unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut frequence) } == 0 || frequence <= 0 {
        return;
    }
    // SAFETY : la poignée de ce fil pour lui-même. Il dort presque toujours, et un réveil tardif lui ferait manquer une image.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let (mut horloge, mut ecran, mut refus) = (Horloge::default(), Ecran::default(), 0);
    while refus < REFUS {
        let vue = {
            let mut gardee = chaine();
            if maintenant().saturating_sub(MONTREE_US.load(Relaxed)) > RENDUE_US {
                *gardee = None;
            }
            gardee.clone()
        };
        let Some(vue) = vue else {
            (horloge.dernier, ecran.derniere) = (None, None);
            std::thread::sleep(REPOS);
            continue;
        };
        let mut vu = DXGI_FRAME_STATISTICS::default();
        // SAFETY : la chaîne est gardée le temps de l'appel, et la structure est à nous.
        let lu = unsafe { vue.0.GetFrameStatistics(&mut vu) };
        drop(vue);
        std::thread::sleep(PAS);
        if let Err(e) = lu {
            // Un changement de mode de l'écran coupe la suite des compteurs.
            (horloge.dernier, ecran.derniere) = (None, None);
            refus += 1;
            if refus == REFUS {
                tracing::warn!("écran (HNH) : Windows ne dit pas quand les images arrivent, rien n'est suivi : {e}");
            }
            continue;
        }
        refus = 0;
        let heure = (vu.SyncQPCTime as u128 * 1_000_000 / frequence as u128) as u64;
        let arrivee = horloge.heure(vu.SyncRefreshCount, heure, vu.PresentRefreshCount);
        if let Some(phrase) = ecran.noter(vu.PresentCount, arrivee) {
            tracing::info!("écran (HNH) : {phrase}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'heure d'arrivée compte les rafraîchissements passés depuis, avec leur durée mesurée.
    #[test]
    fn l_heure_d_arrivee_se_compte_en_rafraichissements() {
        let mut horloge = Horloge::default();
        assert_eq!(horloge.heure(100, 1_000_000, 100), 1_000_000);
        assert_eq!(horloge.heure(104, 1_010_000, 103), 1_007_500);
        // La même date relue : la durée connue reste.
        assert_eq!(horloge.heure(104, 1_010_000, 102), 1_005_000);
        // Les compteurs de Windows repassent par zéro.
        horloge.dernier = Some((u32::MAX, 2_000_000));
        assert_eq!(horloge.heure(1, 2_005_000, 0), 2_002_500);
    }

    /// Des images de 7,5 et 10 ms, une sur vingt en retard de 10, une jamais montrée : la ligne les compte.
    #[test]
    fn la_ligne_compte_les_images_qui_trainent_et_celles_qui_manquent() {
        let mut ecran = Ecran::default();
        let (mut image, mut heure) = (40u32, 5_000_000u64);
        let mut dites = Vec::new();
        for i in 0..SUIVIES + LIGNE + 1 {
            assert!(ecran.noter(image, heure).is_none() || i == SUIVIES + LIGNE);
            // La même image, relue avant la suivante, ne compte pas.
            assert_eq!(ecran.noter(image, heure + 1_000), None);
            image += if i == 500 { 2 } else { 1 };
            heure += if i % 20 == 10 { 18_750 } else if i % 2 == 0 { 7_500 } else { 10_000 };
            if i == SUIVIES + LIGNE - 1 {
                dites.extend(ecran.noter(image, heure));
            }
        }
        assert_eq!(dites.len(), 1);
        assert!(dites[0].starts_with("2400 images arrivées à l'écran"), "{}", dites[0]);
        assert!(dites[0].contains("5.0 % au-delà de 4 ; 1 jamais montrées"), "{}", dites[0]);
    }

    /// Un gel, ou une autre chaîne d'images : ni l'image, ni ce qu'on savait de l'ordinaire.
    #[test]
    fn un_gel_ne_compte_pas() {
        let mut ecran = Ecran::default();
        for i in 0..40 {
            ecran.noter(i, 1_000_000 + u64::from(i) * 8_000);
        }
        let comptees = ecran.durees.len();
        assert!(comptees > 0);
        ecran.noter(40, 2_000_000);
        assert_eq!((ecran.durees.len(), ecran.suivies.len()), (comptees, 0));
        ecran.noter(9, 2_008_000);
        assert_eq!(ecran.jamais, 0);
    }
}
