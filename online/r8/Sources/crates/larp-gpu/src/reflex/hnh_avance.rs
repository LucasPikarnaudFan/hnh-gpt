//! HNH, 30 déc. 2026 : partir un peu avant la place que Reflex donne, à chaque image (`LARP_HNH_REFLEX_AVANCE=<µs>` ; coupé
//! par défaut). `=1` prend la valeur équilibrée ; `=<µs>:<secondes>` l'allume une fenêtre sur deux, pour le banc.
//!
//! Avec la génération d'images, le pilote fait partir une image du jeu toutes les « travail de la carte + 2 à 3 ms », et
//! compte dans ce travail une part des vides. La carte finit donc le début de l'image, puis attend la suite (4,6 ms par
//! image dans la partie du 30 déc. à 00h39), pendant que le fil du jeu dort. Le vide ne peut pas baisser tant que les
//! départs restent aussi espacés, même si les listes arrivent plus tôt : c'est l'intervalle qu'il faut raccourcir.
//!
//! Comment : le sommeil du pilote est confié à notre fil ([`super::hnh_sommeil`]) ; le jeu attend qu'il finisse, ou l'heure
//! que donne la règle ([`regle`]), un peu avant. Aucun sommeil n'est sauté, chacun a son jeton, et les repères se donnent
//! aux mêmes endroits, comme avec l'essai `sommeil` (un quart d'heure de jeu sans « Reflex not seen »).
//!
//! Le retard ajouté aux commandes a trois gardes : la valeur, que le compte ne dépasse jamais, et le compte prend toute
//! avance pour du retard ; aucune avance si la carte a déjà plus d'une demi-image présentée devant elle (il faut
//! `LARP_HNH_FG_REGULIER`, qui les compte) ; et la demande redescend quand le vide est petit. Rien non plus sans génération
//! d'images, hors du monde, ou quand le jeu part dès qu'il est prêt. Elle ne monte que si le vide est mesuré
//! (`LARP_HNH_LATENCE=1`).
//!
//! Avec la règle de F10 seule (`crate::hnh_fluidite`), qui tient un intervalle, il ne sert pas : elle rendrait l'avance.
//! `LARP_HNH_FG_REGULIER`, qui suit le pas du jeu, s'entend avec lui.

mod regle;

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};

use self::regle::{Conduite, Debut, Reglage, attendre, place_devant};
use super::hnh_sommeil::{LIMITE, RELAIS, valent};
use super::{GIVEN, Parts};
use crate::hnh_fluidite::maintenant;
use crate::hnh_regulier;

/// DLSS-G donne son état une ou deux images plus tard.
const PROCHES: u32 = 12;

/// Coupé pour de bon : DLSS-G ne voit plus Reflex, ou un sommeil ne finit pas.
static COUPEE: AtomicBool = AtomicBool::new(false);
/// Quand le dernier sommeil du pilote a fini. Écrit par le fil qui dort, avant de dire qu'il a fini.
static FINI_US: AtomicU64 = AtomicU64::new(0);
/// Depuis la dernière mesure : le vide dans les images, en µs, et leur nombre. Écrit par le fil du rapport.
static VIDE_US: AtomicU64 = AtomicU64::new(0);
static VIDES: AtomicU32 = AtomicU32::new(0);
/// Combien de tours il reste où un « Reflex not seen » lui serait dû.
static SUSPECT: AtomicU32 = AtomicU32::new(0);
/// La fenêtre du banc au tour d'avant.
static FENETRE: AtomicBool = AtomicBool::new(false);

fn reglage() -> Reglage {
    static REGLAGE: OnceLock<Reglage> = OnceLock::new();
    *REGLAGE.get_or_init(|| Reglage::lire(std::env::var("LARP_HNH_REFLEX_AVANCE").ok().as_deref()))
}

/// Le réglage est demandé pour cette partie.
pub(crate) fn prevue() -> bool {
    reglage().borne != 0
}

/// Le sommeil des tours de jeu passe par ici ([`dormir`]) : réglage demandé, et pas coupé pour de bon.
pub(super) fn sert() -> bool {
    prevue() && !COUPEE.load(Relaxed)
}

pub(super) fn couper(pourquoi: &str) {
    if sert() && !COUPEE.swap(true, Relaxed) {
        tracing::warn!("avance sur Reflex (HNH) : coupée pour la partie, {pourquoi}");
    }
}

/// Le sommeil de l'image `image`, au début de son tour, sur le fil du jeu ; celui du tour d'avant a fini, et le jeu l'a
/// attendu `attendu_us`. Rend le contrôle à la place donnée par le pilote, ou un peu avant. Faux : le kit l'a refusé.
pub(super) fn dormir(image: u64, attendu_us: u64) -> bool {
    static CONDUITE: OnceLock<Mutex<Conduite>> = OnceLock::new();
    let conduite = CONDUITE.get_or_init(|| {
        let borne = reglage().borne;
        tracing::info!("avance sur Reflex (HNH, LARP_HNH_REFLEX_AVANCE) : le jeu part avant sa place, {borne} µs de retard au plus");
        Mutex::new(Conduite::neuve(borne))
    });
    let conduite = || conduite.lock().unwrap_or_else(PoisonError::into_inner);
    let t = maintenant();
    let prete = t.saturating_sub(attendu_us);
    let fenetre = reglage().allume(t);
    if FENETRE.swap(fenetre, Relaxed) != fenetre {
        tracing::info!("avance sur Reflex (HNH) : {} à partir de l'image {image}", if fenetre { "allumée" } else { "éteinte" });
    }
    let retenue_ailleurs = crate::hnh_fluidite::demandee() && !hnh_regulier::en_place();
    let debut = Debut {
        prete,
        place: FINI_US.load(Relaxed),
        permis: valent() && crate::dlssfg::regime().montre && !retenue_ailleurs,
        fenetre,
        vu: (GIVEN.load(Relaxed), crate::dlssfg::dlss_in_use()),
        porte: hnh_regulier::coute_us(),
    };
    let mesure = || (VIDE_US.swap(0, Relaxed), VIDES.swap(0, Relaxed));
    let (limite, phrase) = conduite().tour(debut, mesure, |l| place_devant(hnh_regulier::en_vol(), l));
    if let Some(phrase) = phrase {
        tracing::info!("avance sur Reflex (HNH) : {phrase}");
    }
    let Some(jeton) = crate::streamline::reflex_token(image) else { return false };
    // Sans avance, le chemin d'avant : ce fil dort lui-même.
    let mut bien = true;
    match limite {
        Some(limite) if RELAIS.confier(jeton) => {
            // Ce sommeil est celui de ce tour, pas du suivant.
            RELAIS.reprendre();
            SUSPECT.store(PROCHES, Relaxed);
            attendre(limite, maintenant, || RELAIS.en_vol(), |duree| {
                RELAIS.attendre(duree.min(LIMITE));
            });
        }
        _ => {
            SUSPECT.store(SUSPECT.load(Relaxed).saturating_sub(1), Relaxed);
            bien = crate::streamline::reflex_sleep_with(jeton);
            fini();
        }
    }
    conduite().avance.partir(prete, maintenant());
    bien
}

/// Un sommeil vient de finir, sur le fil qui l'a dormi.
pub(super) fn fini() {
    if prevue() {
        FINI_US.store(maintenant(), Relaxed);
    }
}

/// Une image du rapport du pilote (`super::parts`) : le vide de la carte entre son début et sa fin.
pub(super) fn mesure(p: &Parts) {
    if prevue() {
        VIDE_US.fetch_add(u64::from(p[5].saturating_sub(p[6])), Relaxed);
        VIDES.fetch_add(1, Relaxed);
    }
}

/// DLSS-G ne voit plus Reflex : si une image vient de partir avant sa place, plus aucune ne le fera.
pub(super) fn reflex_pas_vu() {
    if SUSPECT.load(Relaxed) != 0 {
        couper("DLSS-G ne voit plus Reflex");
    }
}
