//! HNH, 29 déc. 2026 : quand le DLSS ajoute des images, les vraies partent au pas du jeu (`LARP_HNH_FG_REGULIER=1` ;
//! `mesure` compte sans rien retenir). Coupé par défaut. Allumé, F10 choisit en jeu (« Cadence des images »,
//! `hnh_smoothness`) : « Régulière », cette règle ; « Images max », rien n'est retenu.
//!
//! Le kit de NVIDIA montre ses images entre deux vraies, à intervalles réguliers. Un à-coup se voit quand une vraie
//! image passe à l'écran plus ou moins de temps que le jeu n'en a mis entre elle et la précédente : le mouvement
//! s'arrête ou saute. Dans la partie du 29 déc. à 17h06 (183 297 images), cet écart est de 1,8 ms (médiane), 8,1 une
//! fois sur vingt, et dépasse 5 ms une image sur sept : le jeu commence ses images à 0,3 ms près, la carte les finit
//! à 2,3 ms près, parce qu'elle attend le processeur au milieu de l'image.
//!
//! Ici, le retard d'une image, de son départ dans le jeu à sa fin sur la carte, ne baisse plus d'un coup. Celle qui
//! finit en avance sur le retard de la précédente ne prend que la moitié de cette avance ([`Pas::part`]) ; celle qui
//! finit en retard part tout de suite. Calculé sur ces mêmes images : l'écart dépasse 5 ms une fois sur douze ou
//! treize, pour 1,0 à 1,7 ms de retard et 0 à 2,8 % d'images en moins. La règle de F10 (`crate::hnh_fluidite`), sur les
//! mêmes : une fois sur dix, 4,3 % d'images en moins.
//!
//! La porte et son fil sont ceux de `crate::hnh_fluidite`. Sans images ajoutées (menu, carte, chargement), la file de la
//! carte n'attend rien.
//!
//! L'arrêt du kit : à la première image sans rien à lui donner (la carte du jeu s'ouvre), son fil montre encore les
//! images de la précédente. Coupé là, il en jetait deux à quatre (49 arrêts sur 51 dans cette partie, « Couldn't lock
//! the mutex » ou « Out of order frame »). [`laisser_finir`] attend qu'il ait fini, [`FIN_US`] au plus.

use std::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::{ID3D12CommandQueue, ID3D12Device};

use crate::hnh_cadence::attendre;
use crate::hnh_fluidite::{Portier, Regle, lancer, maintenant};

/// `LARP_HNH_FG_ECRAN`, ce que l'écran a vraiment montré (coupé par défaut ; pour le banc).
pub(crate) mod ecran;

/// Une avance plus petite n'est pas retenue.
const PETIT_US: u64 = 250;
/// Une image ne reste jamais plus longtemps à la porte.
const AU_PLUS_US: u64 = 6_000;
/// Deux images plus éloignées l'une de l'autre (un gel, un chargement) : rien n'est retenu, tout est recompté.
const TROU_US: u64 = 100_000;
/// Les départs gardés : bien plus que les images en vol.
const GARDES: usize = 64;
/// Le plus que la première image d'un menu attend la fin des images du kit.
const FIN_US: u64 = 60_000;
/// Un écart plus grand se voit : la part de ces images est dans la ligne du journal.
const VISIBLE_US: u32 = 5_000;
/// Les images d'une ligne du journal.
const LIGNE: usize = 600;
/// Ce que le passage à la porte coûte à la carte même sans attendre (mesuré : partie du 30 déc. à 00h39).
const PASSAGE_US: u32 = 400;
/// Les images d'une ligne d'état de F10.
const ETAT: u32 = 100;

/// Ce que `LARP_HNH_FG_REGULIER` demande.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Choix {
    Rien,
    /// Les écarts sont comptés, aucune image n'est retenue : la référence d'une mesure.
    Mesure,
    Tenir,
}

fn lire(valeur: Option<&str>) -> Choix {
    match valeur.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true") => Choix::Tenir,
        Some("mesure") => Choix::Mesure,
        _ => Choix::Rien,
    }
}

fn choix() -> Choix {
    static CHOIX: OnceLock<Choix> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let choix = lire(std::env::var("LARP_HNH_FG_REGULIER").ok().as_deref());
        if choix != Choix::Rien {
            tracing::info!(
                "génération régulière (HNH, LARP_HNH_FG_REGULIER) : {}",
                if choix == Choix::Tenir {
                    "avec « Régulière » dans F10, une image finie en avance ne prend que la moitié de cette avance, 6 ms à la \
                     porte au plus ; à l'arrêt, le kit finit d'abord ses images"
                } else {
                    "mesure seule, rien n'est retenu"
                }
            );
        }
        choix
    })
}

/// Une image passée : son départ dans le jeu, sa fin sur la carte, son départ vers l'écran.
#[derive(Clone, Copy)]
struct Passee {
    depart: u64,
    finie: u64,
    partie: u64,
}

/// La règle. Les heures sont en µs, celles de [`maintenant`].
struct Pas {
    /// L'image servie peut être retenue : F10 demande « Régulière ».
    tenir: bool,
    /// Le départ dans le jeu de l'image servie ; 0 : le kit n'ajoute rien autour d'elle.
    depart: u64,
    avant: Option<Passee>,
    compte: Compte,
    etat: Etat,
}

impl Pas {
    const fn neuf(tenir: bool) -> Self {
        Self { tenir, depart: 0, avant: None, compte: Compte::neuf(), etat: Etat { vues: 0, retenues: 0, retenu_us: 0 } }
    }

    /// L'image servie est partie du jeu à `depart`, et peut être retenue si `tenir` : son heure, s'il y en a une.
    fn regler(&mut self, depart: u64, tenir: bool) -> Option<u64> {
        if std::mem::replace(&mut self.tenir, tenir) != tenir {
            // F10 vient de changer : une ligne du journal ne mélange pas les deux.
            self.compte = Compte::neuf();
        }
        self.depart = depart;
        self.attendue(depart)
    }

    /// L'image partie du jeu à `depart` : l'heure à laquelle elle aurait le retard de la précédente.
    fn attendue(&self, depart: u64) -> Option<u64> {
        let avant = self.avant.filter(|_| self.tenir && depart != 0)?;
        Some(depart + (avant.partie - avant.depart) - PETIT_US.min(avant.partie - avant.depart))
    }

    /// L'image partie du jeu à `depart`, finie à `finie`, est partie à `partie`. La phrase du journal, s'il y en a une.
    fn passee(&mut self, depart: u64, finie: u64, partie: u64) -> Option<String> {
        let avant = self.avant.take();
        if depart == 0 || partie < depart {
            return None;
        }
        let image = Passee { depart, finie, partie };
        let Some(avant) = avant else {
            self.avant = Some(image);
            return None;
        };
        if depart <= avant.depart || partie.saturating_sub(avant.partie) > TROU_US {
            return None;
        }
        self.avant = Some(image);
        JEU_US.store(depart - avant.depart, Relaxed);
        self.compte.noter(&avant, &image)
    }
}

impl Regle for Pas {
    fn heure(&mut self, n: u64) -> Option<u64> {
        let (depart, tenir) = departs()[n as usize % GARDES];
        self.regler(depart, tenir)
    }

    /// La moitié de l'avance, sans descendre sous [`PETIT_US`] ni dépasser [`AU_PLUS_US`].
    fn part(&self, finie: u64, heure: u64) -> u64 {
        let avance = (heure + PETIT_US).saturating_sub(finie);
        finie + (avance / 2).min(avance.saturating_sub(PETIT_US)).min(AU_PLUS_US)
    }

    fn noter(&mut self, n: u64, finie: u64, partie: u64) {
        if let Some(phrase) = self.passee(self.depart, finie, partie) {
            tracing::info!("génération régulière (HNH) : {phrase}");
        }
        if let Some((centiemes, us)) = self.etat.noter(self.tenir && self.depart != 0, partie.saturating_sub(finie)) {
            RETENU_US.store(us, Relaxed);
            RETENUES.store(centiemes, Relaxed);
        }
        PARTIE_US.store(partie, Relaxed);
        SERVIES.store(n, Release);
    }
}

/// Ce que dit la ligne d'état de F10, toutes les [`ETAT`] images.
struct Etat {
    vues: u32,
    retenues: u32,
    retenu_us: u64,
}

impl Etat {
    /// Une image retenue `us` µs. Combien sur cent ont attendu et combien de µs en moyenne, plus un : 0 dit que la règle
    /// n'agit pas (le kit ne montre rien, ou F10 ne la demande pas).
    fn noter(&mut self, agit: bool, us: u64) -> Option<(u32, u32)> {
        if !agit {
            *self = Self { vues: 0, retenues: 0, retenu_us: 0 };
            return Some((0, 0));
        }
        self.vues += 1;
        self.retenues += u32::from(us != 0);
        self.retenu_us += us;
        if self.vues < ETAT {
            return None;
        }
        let dit = (self.retenues * 100 / self.vues + 1, (self.retenu_us / u64::from(self.vues)) as u32);
        *self = Self { vues: 0, retenues: 0, retenu_us: 0 };
        Some(dit)
    }
}

/// Pour F10 : combien d'images sur cent ont attendu, plus un (0 : la règle n'agit pas), et combien de µs en moyenne.
static RETENUES: AtomicU32 = AtomicU32::new(0);
static RETENU_US: AtomicU32 = AtomicU32::new(0);

/// La ligne d'état de F10 quand cette règle a pris la place de la sienne (74 signes au plus). Rien : le réglage est absent.
pub(crate) fn status() -> Option<String> {
    dire(choix(), RETENUES.load(Relaxed), RETENU_US.load(Relaxed))
}

fn dire(choix: Choix, retenues: u32, us: u32) -> Option<String> {
    match (choix, retenues) {
        (Choix::Rien, _) => None,
        (Choix::Mesure, _) => Some("Mesure seule (banc) : aucune image n'attend.".to_owned()),
        (Choix::Tenir, 0) => Some("Demandée. Elle agit quand le DLSS ajoute des images.".to_owned()),
        (Choix::Tenir, n) => Some(format!("Active : {} % des images ont attendu, {:.1} ms en moyenne.", n - 1, f64::from(us) / 1000.0)),
    }
}

/// Ce que dit la ligne du journal.
struct Compte {
    /// L'écart de chaque image entre son temps à l'écran et celui du jeu, en µs : à la fin de la carte, puis à la porte.
    finies: Vec<u32>,
    parties: Vec<u32>,
    retenues: u32,
    retenu_us: u64,
}

impl Compte {
    const fn neuf() -> Self {
        Self { finies: Vec::new(), parties: Vec::new(), retenues: 0, retenu_us: 0 }
    }

    fn noter(&mut self, avant: &Passee, image: &Passee) -> Option<String> {
        let jeu = image.depart - avant.depart;
        let ecart = |de: u64, a: u64| a.saturating_sub(de).abs_diff(jeu).min(u64::from(u32::MAX)) as u32;
        self.finies.push(ecart(avant.finie, image.finie));
        self.parties.push(ecart(avant.partie, image.partie));
        let retenu = image.partie.saturating_sub(image.finie);
        self.retenues += u32::from(retenu != 0);
        self.retenu_us += retenu;
        if self.finies.len() < LIGNE {
            return None;
        }
        let phrase = self.phrase();
        self.finies.clear();
        self.parties.clear();
        (self.retenues, self.retenu_us) = (0, 0);
        Some(phrase)
    }

    fn phrase(&mut self) -> String {
        let images = self.finies.len();
        let lire = |ecarts: &mut Vec<u32>| {
            ecarts.sort_unstable();
            let ms = |rang: usize| f64::from(ecarts[rang.min(images - 1)]) / 1000.0;
            let visibles = images - ecarts.partition_point(|&e| e <= VISIBLE_US);
            format!(
                "{:.2} ms, {:.2} une fois sur vingt, {:.1} % au-delà de 5",
                ms(images / 2),
                ms(images * 95 / 100),
                visibles as f64 * 100.0 / images as f64
            )
        };
        let (finies, parties) = (lire(&mut self.finies), lire(&mut self.parties));
        format!(
            "sur {images} images, l'écart entre l'écran et le jeu est de {finies} à la fin de la carte ; à la porte, \
             {parties} ; {} retenues, {:.2} ms par image en moyenne",
            self.retenues,
            self.retenu_us as f64 / 1000.0 / images as f64,
        )
    }
}

/// Le départ dans le jeu des dernières images de Reflex : leur numéro, l'heure.
static TOURS: Mutex<[(u64, u64); GARDES]> = Mutex::new([(0, 0); GARDES]);
/// Celui des images passées à la porte, par leur numéro à elle (0 : le kit n'ajoute rien autour de celle-là), et si F10
/// demandait alors de les retenir.
static DEPARTS: Mutex<[(u64, bool); GARDES]> = Mutex::new([(0, false); GARDES]);
/// La dernière image passée à la porte, la dernière servie, l'heure à laquelle elle est partie, et le pas du jeu.
static PASSEES: AtomicU64 = AtomicU64::new(0);
static SERVIES: AtomicU64 = AtomicU64::new(0);
static PARTIE_US: AtomicU64 = AtomicU64::new(0);
static JEU_US: AtomicU64 = AtomicU64::new(0);

fn tours() -> MutexGuard<'static, [(u64, u64); GARDES]> {
    TOURS.lock().unwrap_or_else(|e| e.into_inner())
}

fn departs() -> MutexGuard<'static, [(u64, bool); GARDES]> {
    DEPARTS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Le jeu commence l'image `image` de Reflex ([`crate::reflex::tick_begin`]).
pub(crate) fn depart(image: u64) {
    if choix() != Choix::Rien {
        tours()[image as usize % GARDES] = (image, maintenant().max(1));
    }
}

/// Quand le jeu a commencé l'image `image` ; 0 : on ne sait pas.
fn depart_de(image: u64) -> u64 {
    let (celle, heure) = tours()[image as usize % GARDES];
    if image != 0 && celle == image { heure } else { 0 }
}

/// Juste avant de montrer une image, son travail étant parti à la carte sur `file`. Faux : le réglage est absent, la
/// règle de F10 reste seule. Sous le verrou de la présentation : un seul fil à la fois.
pub(crate) fn avant_de_montrer(device: &ID3D12Device, file: &ID3D12CommandQueue) -> bool {
    let choix = choix();
    if choix == Choix::Rien {
        return false;
    }
    let tenir = choix == Choix::Tenir && crate::hnh_fluidite::demandee();
    static PORTIER: OnceLock<Option<&'static Portier>> = OnceLock::new();
    if let Some(portier) = PORTIER.get_or_init(|| lancer(device, "hnh-regulier", "génération régulière", Pas::neuf(false))) {
        let ajoute = crate::dlssfg::regime().montre;
        let depart = if ajoute { depart_de(crate::reflex::presenting_frame()) } else { 0 };
        portier.passer(file, tenir && depart != 0, |n| {
            departs()[n as usize % GARDES] = (depart, tenir);
            PASSEES.store(n, Release);
        });
    }
    true
}

/// Ce réglage tient la place de la règle de F10.
pub(crate) fn en_place() -> bool {
    choix() != Choix::Rien
}

/// Pour `crate::reflex::hnh_avance` : les images passées à la porte, les finies, l'heure de la dernière finie, et le pas du
/// jeu en µs. Des zéros quand ce réglage est absent.
pub(crate) fn en_vol() -> (u64, u64, u64, u64) {
    let servies = SERVIES.load(Acquire);
    (PASSEES.load(Acquire), servies, PARTIE_US.load(Relaxed), JEU_US.load(Relaxed))
}

/// Ce que la porte prend à la carte à chaque image, en µs : ce qu'elle la retient en moyenne, et [`PASSAGE_US`]. 0 : elle
/// ne sert pas.
pub(crate) fn coute_us() -> u32 {
    if RETENUES.load(Relaxed) == 0 { 0 } else { RETENU_US.load(Relaxed) + PASSAGE_US }
}

/// Combien de µs attendre encore à `t` avant d'arrêter le kit : que la porte ait vu la dernière image (`servie`), puis
/// l'heure `fin` à laquelle il a tout montré. Jamais au-delà de `limite`.
fn encore(t: u64, limite: u64, servie: bool, fin: u64) -> u64 {
    if servie { fin.min(limite).saturating_sub(t) } else { limite.saturating_sub(t).min(1_000) }
}

/// Juste avant d'arrêter le kit, à la première image sans rien à lui donner : il finit de montrer celles d'avant.
pub(crate) fn laisser_finir() {
    if choix() != Choix::Tenir {
        return;
    }
    let debut = maintenant();
    loop {
        let t = maintenant();
        let servie = SERVIES.load(Acquire) >= PASSEES.load(Acquire);
        let fin = PARTIE_US.load(Relaxed) + JEU_US.load(Relaxed);
        let reste = encore(t, debut + FIN_US, servie, fin);
        if reste == 0 {
            break;
        }
        attendre(Duration::from_micros(reste));
        if servie {
            break;
        }
    }
    tracing::info!(
        "génération régulière (HNH) : arrêt du kit, {:.1} ms laissées aux images d'avant",
        (maintenant() - debut) as f64 / 1000.0
    );
}

#[cfg(test)]
mod tests;
