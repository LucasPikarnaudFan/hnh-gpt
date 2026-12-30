//! HNH, 29 déc. 2026 : la tête d'un envoi part pendant que sa suite se traduit
//! (`LARP_HNH_TETE_EN_AVANCE=1`, coupé par défaut ; `=2` à `=8` : combien d'envois la carte peut avoir
//! encore devant elle, au lieu de [`VOLS`]). Sans objet sans `LARP_HNH_DEUX_ETAGES=envoi`.
//!
//! Le jeu envoie ses listes par groupes d'une trentaine. Notre fil d'envoi attend que la dernière soit
//! traduite, puis prépare et envoie le groupe entier. Il dort ainsi 5 ms par image (partie du 29 décembre,
//! 02h09), souvent pour une ou deux longues listes, alors que celles d'avant sont prêtes ; et la carte
//! est à vide 1,3 à 1,6 ms par image avant l'envoi qui porte le décor.
//!
//! Ici, quand il va dormir, il envoie d'abord les listes déjà traduites du début du groupe. La suite part
//! après, dans un envoi à elle. C'est ce que donnerait le même groupe envoyé par le jeu en deux appels :
//! mêmes listes, même ordre, sur la même file, chacune une fois ; rien ne se glisse entre les deux sur la
//! file du jeu, puisque notre fil fait un appel à la fois. (`LARP_SEND_AS_PREPARED` coupe aux mêmes
//! endroits ; ses règles, qui veulent toutes les listes, évitent des attentes, pas des fautes : le second
//! envoi attend de lui-même ce que le premier écrit et qu'il lit.)
//!
//! Un envoi de plus coûte à notre fil et à la carte. La tête ne part donc que si l'attente qui reste, d'après
//! les mots à traduire et l'allure des dernières fois, dure au moins autant que la préparer ([`COUT`]) ; si la
//! carte n'a presque plus rien devant elle ; et si la tête pèse assez. Elle ne part jamais si la file du jeu
//! retient déjà quelque chose, au-delà d'une liste qui attend une valeur en mémoire, si une liste est nommée deux
//! fois dans l'envoi (la seconde ne repasse que ses synchronisations), ni si elle écrit une texture que le jeu
//! relit sans attendre (l'exposition : sa copie doit rester derrière l'envoi entier).
//!
//! `LARP_HNH_MORCEAUX=1`, avec le premier : la liste attendue part elle aussi, par morceaux, pendant qu'elle se
//! traduit. Le fil d'envoi le demande ; celui qui la traduit finit alors sa liste à nous entre deux appels du jeu,
//! comme il le fait déjà là où elle attend une valeur en mémoire (`crate::list::cut` : tout ce que le jeu avait réglé
//! est réglé à nouveau dans la suivante), et donne ce qui est fait. Même suite d'appels, même ordre, chacun une fois.
//! Un morceau à la fois, et jamais d'une liste qui attend une valeur ou écrit une texture que le jeu relit.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use super::sendprep;
use crate::list::{Detached, host_parts_of};
use crate::object::This;

/// Les envois que la carte peut avoir encore devant elle : au-delà, elle a de quoi faire.
const VOLS: usize = 1;
/// Ce que la tête doit peser (`sendprep` : ses pas, et ses octets par 64 Kio).
const POIDS: u64 = 64;
/// L'attente qui reste, au moins, en microsecondes.
const ATTENTE_US: u64 = 400;
/// Moins de mots que cela n'apprennent rien sur l'allure : le temps du réveil y compte trop.
const MOTS_AU_MOINS: u64 = 384;

/// Nanosecondes pour traduire un mot, et microsecondes pour envoyer une tête : moyennes des dernières fois.
/// Un seul fil les écrit, celui des envois.
static ALLURE: AtomicU64 = AtomicU64::new(260);
static COUT: AtomicU64 = AtomicU64::new(500);

/// Pourquoi une tête n'est pas partie. Dans l'ordre de la ligne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refus {
    /// La première liste du groupe est de celles qu'on attend.
    Rien,
    /// L'attente qui reste est trop courte.
    Court,
    /// La tête ne pèse pas assez.
    Legere,
    /// La carte a encore de quoi faire.
    Carte,
    /// La file du jeu retient déjà quelque chose, ou la première liste attend une valeur.
    Retenue,
    /// Une texture que le jeu relit.
    Relue,
    /// Une liste nommée deux fois.
    Double,
}

const REFUS: usize = 7;

/// Ce que le fil d'envoi, qui attend une traduction, demande à la file du jeu (`crate::queue::en_avance`).
pub(crate) enum Avance<'a> {
    /// Envoyer ces listes, les premières de l'envoi, si elles le méritent.
    Tete(&'a [This]),
    /// Derrière ces listes, traduites et pas encore parties, la suivante peut-elle partir par morceaux ?
    Demande(&'a [This]),
    /// Envoyer ces listes, puis ces morceaux de la suivante, qui n'ont plus d'autre chemin : jamais refusé.
    Morceaux(&'a [This], Vec<Detached>),
}

impl Refus {
    /// Ce qui l'a refusée peut passer avant la fin de l'attente : à redemander.
    pub(crate) fn passager(self) -> bool {
        matches!(self, Self::Rien | Self::Legere | Self::Carte)
    }
}

/// Depuis la dernière ligne : têtes parties, leurs listes, microsecondes passées à les envoyer, d'avance sur
/// la suite, et têtes parties trop tard (la suite était prête avant la fin de leur envoi) ; puis les attentes
/// sans tête, par raison.
static COMPTES: [AtomicU64; 5 + REFUS] = [const { AtomicU64::new(0) }; 5 + REFUS];
/// De même : morceaux demandés, envois qui en portent, leurs listes à nous, microsecondes passées à les envoyer.
static MORCEAUX: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn vols(texte: Option<&str>) -> Option<usize> {
    match texte?.trim() {
        "1" | "on" | "true" => Some(VOLS),
        autre => autre.parse().ok().filter(|n| (2..=8).contains(n)),
    }
}

fn demande() -> Option<usize> {
    static DEMANDE: OnceLock<Option<usize>> = OnceLock::new();
    *DEMANDE.get_or_init(|| {
        let vols = vols(std::env::var("LARP_HNH_TETE_EN_AVANCE").ok().as_deref());
        if let Some(vols) = vols {
            tracing::info!(
                vols,
                "tête en avance (HNH, LARP_HNH_TETE_EN_AVANCE) : les listes prêtes d'un envoi partent pendant que la suite se traduit"
            );
        }
        vols
    })
}

pub(crate) fn allume() -> bool {
    demande().is_some()
}

/// `LARP_HNH_MORCEAUX=1`, avec les têtes : la liste attendue part aussi, par morceaux.
pub(crate) fn morceaux() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    let oui = *OUI.get_or_init(|| {
        let oui = allume()
            && std::env::var("LARP_HNH_MORCEAUX").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"));
        if oui {
            tracing::info!("morceaux en avance (HNH, LARP_HNH_MORCEAUX) : la liste attendue part pendant qu'elle se traduit");
        }
        oui
    });
    #[cfg(test)]
    if RETENUES.load(Relaxed) == TETES_SEULES {
        return false;
    }
    oui
}

/// Une moyenne glissante, sur les huit dernières fois.
fn moyenne(avant: u64, neuf: u64) -> u64 {
    (avant * 7 + neuf).div_ceil(8)
}

/// Le fil d'envoi a dormi `duree` pendant que les `mots` derniers mots d'une liste se traduisaient.
pub(crate) fn apprendre(mots: u64, duree: Duration) {
    if mots >= MOTS_AU_MOINS {
        let neuf = (duree.as_nanos() as u64 / mots).clamp(20, 5_000);
        ALLURE.store(moyenne(ALLURE.load(Relaxed), neuf), Relaxed);
    }
}

/// S'il reste assez à attendre, avec `mots` à traduire dans la liste la plus en retard, pour cacher l'envoi
/// d'une tête.
pub(crate) fn assez_long(mots: u64) -> bool {
    cache(mots, ALLURE.load(Relaxed), COUT.load(Relaxed))
}

fn cache(mots: u64, allure: u64, cout: u64) -> bool {
    mots.saturating_mul(allure) / 1_000 >= cout.max(ATTENTE_US)
}

/// Pour l'essai sur la carte : rien ne part en avance, ou rien que des têtes ; et combien sont partis.
#[cfg(test)]
pub(crate) static RETENUES: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
#[cfg(test)]
pub(crate) const TOUT_RETENU: u8 = 1;
#[cfg(test)]
pub(crate) const TETES_SEULES: u8 = 2;
#[cfg(test)]
pub(crate) const MORCEAUX_SEULS: u8 = 3;
#[cfg(test)]
pub(crate) fn en_tout() -> [u64; 2] {
    [COMPTES[0].load(Relaxed), MORCEAUX[1].load(Relaxed)]
}

/// Si la tête `lists` (des listes à nous, traduites, dont aucune n'attend une valeur) mérite de partir
/// maintenant sur la file `queue` de la carte.
pub(crate) fn merite(host: &super::Host, lists: &[This], queue: usize) -> Result<(), Refus> {
    #[cfg(test)]
    if RETENUES.load(Relaxed) == MORCEAUX_SEULS {
        return Err(Refus::Legere);
    }
    if sendprep::quick_weight(lists, POIDS) < POIDS {
        return Err(Refus::Legere);
    }
    libre(host, lists, queue)
}

/// Si la carte n'a presque plus rien devant elle sur sa file `queue`, et si rien dans `lists` ne doit rester
/// derrière l'envoi entier.
pub(crate) fn libre(host: &super::Host, lists: &[This], queue: usize) -> Result<(), Refus> {
    #[cfg(test)]
    if RETENUES.load(Relaxed) == TOUT_RETENU {
        return Err(Refus::Retenue);
    }
    let vols = host.flights(queue, 0, |flights, _| flights.len()).unwrap_or(0);
    if vols > demande().unwrap_or(0) {
        return Err(Refus::Carte);
    }
    if sendprep::relue(lists.iter().flat_map(|&l| host_parts_of(l))) {
        return Err(Refus::Relue);
    }
    Ok(())
}

/// Si l'une de ces listes à nous écrit une texture que le jeu relit : elles restent dans l'envoi entier.
pub(crate) fn relue<'a>(listes: impl Iterator<Item = &'a super::HostList>) -> bool {
    sendprep::relue(listes)
}

/// Une tête de `listes` listes est partie, en `duree`.
pub(crate) fn partie(listes: usize, duree: Duration) {
    let us = duree.as_micros() as u64;
    COUT.store(moyenne(COUT.load(Relaxed), us), Relaxed);
    COMPTES[0].fetch_add(1, Relaxed);
    COMPTES[1].fetch_add(listes as u64, Relaxed);
    COMPTES[2].fetch_add(us, Relaxed);
}

/// Un morceau de la liste attendue est demandé ; un envoi en porte `morceaux`, parti en `duree`.
pub(crate) fn morceau_demande() {
    MORCEAUX[0].fetch_add(1, Relaxed);
}
pub(crate) fn morceau_parti(morceaux: usize, duree: Duration) {
    let us = duree.as_micros() as u64;
    COUT.store(moyenne(COUT.load(Relaxed), us), Relaxed);
    MORCEAUX[1].fetch_add(1, Relaxed);
    MORCEAUX[2].fetch_add(morceaux as u64, Relaxed);
    MORCEAUX[3].fetch_add(us, Relaxed);
}

/// La suite de cette tête est traduite, `depuis` son départ. `tard` : elle l'était déjà à ce moment.
pub(crate) fn suite(depuis: Duration, tard: bool) {
    COMPTES[3].fetch_add(depuis.as_micros() as u64, Relaxed);
    COMPTES[4].fetch_add(u64::from(tard), Relaxed);
}

/// Les suites où une liste attend les travaux d'avant de l'autre file (`list::has_setup_sync`) : partie en entier,
/// l'envoi aurait fait attendre sa tête aussi.
static TENUES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn suite_tenue() {
    TENUES.fetch_add(1, Relaxed);
}

/// Le fil d'envoi a dormi sans envoyer de tête.
pub(crate) fn refusee(pourquoi: Refus) {
    COMPTES[5 + pourquoi as usize].fetch_add(1, Relaxed);
}

/// La ligne, avec celle des images.
pub(crate) fn ligne(images: f64) {
    if !allume() {
        return;
    }
    let c: [f64; 5 + REFUS] = std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed) as f64 / images);
    let refus = &c[5..];
    tracing::info!(
        "têtes en avance (HNH) par image : {:.2} têtes, {:.1} listes, {:.2} ms à les envoyer, {:.2} ms d'avance sur \
         la suite, {:.2} trop tard ; attentes sans tête : {:.2} rien de prêt devant, {:.2} trop courtes, {:.2} trop \
         légères, {:.2} la carte occupée, {:.2} la file retenue, {:.2} une texture relue, {:.2} une liste en double ; \
         allure {} ns le mot, une tête {} µs ; {:.2} suites où une liste attend l'autre file",
        c[0], c[1], c[2] / 1000.0, c[3] / 1000.0, c[4],
        refus[0], refus[1], refus[2], refus[3], refus[4], refus[5], refus[6],
        ALLURE.load(Relaxed), COUT.load(Relaxed), TENUES.swap(0, Relaxed) as f64 / images,
    );
    if morceaux() {
        let m: [f64; 4] = std::array::from_fn(|i| MORCEAUX[i].swap(0, Relaxed) as f64 / images);
        tracing::info!(
            "morceaux en avance (HNH) par image : {:.2} demandés, {:.2} envois, {:.2} listes à nous, {:.2} ms à les envoyer",
            m[0], m[1], m[2], m[3] / 1000.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tete_lit_son_interrupteur() {
        for coupe in [None, Some(""), Some("0"), Some("off"), Some("non"), Some("9"), Some("-1")] {
            assert_eq!(vols(coupe), None, "{coupe:?}");
        }
        for allume in ["1", "on", "true", " 1 "] {
            assert_eq!(vols(Some(allume)), Some(VOLS), "{allume}");
        }
        assert_eq!(vols(Some("3")), Some(3));
    }

    #[test]
    fn tete_ne_part_que_si_l_attente_la_cache() {
        // 260 ns le mot : 1 000 mots durent 260 µs.
        assert!(!cache(0, 260, 0));
        assert!(!cache(1_500, 260, 0), "sous l'attente la plus courte");
        assert!(cache(1_539, 260, 0));
        assert!(!cache(1_539, 260, 700), "une tête dure plus que ce qui reste");
        assert!(cache(2_693, 260, 700));
        // (Jamais un débordement.)
        assert!(cache(u64::MAX, 5_000, 700));
    }

    #[test]
    fn tete_apprend_sans_s_emballer() {
        // Une seule valeur folle ne déplace la moyenne que d'un huitième, dans les bornes.
        assert_eq!(moyenne(260, 260), 260);
        assert_eq!(moyenne(260, 5_000), 853);
        assert_eq!(moyenne(260, 20), 230);
        let mut m = 260;
        for _ in 0..64 {
            m = moyenne(m, 100);
        }
        assert!((100..=107).contains(&m), "{m}");
    }

    #[test]
    fn tete_ne_redemande_que_ce_qui_peut_changer() {
        for r in [Refus::Rien, Refus::Legere, Refus::Carte] {
            assert!(r.passager());
        }
        for r in [Refus::Court, Refus::Retenue, Refus::Relue, Refus::Double] {
            assert!(!r.passager());
        }
        assert_eq!(Refus::Double as usize + 1, REFUS);
    }
}
