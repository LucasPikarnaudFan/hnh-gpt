//! HNH 1.17, 31 déc. 2026 : la carte laisse à Windows de quoi vivre.
//!
//! Ce que la couche pose sur la carte compte aussi dans la réserve de Windows (la mémoire vive et le fichier d'échange
//! ensemble) : chez l'hôte, l'entrée dans le monde a pris 8,2 Go à la carte et 12,3 à cette réserve. Le budget que la carte
//! annonce n'en sait rien. Sur un PC de 16 Go, la couche remplit donc la carte jusqu'à ce que Windows refuse, et le refus
//! tombe où il veut, dans le pilote compris.
//!
//! `LARP_HNH_RESERVE_WINDOWS=<Mo>` (coupé d'office) : une fois le jeu chargé, le budget que suit la couche ne dépasse plus ce
//! que la carte tient déjà, plus ce que la réserve a de libre au-dessus de ce plancher. La suite est celle d'une carte pleine,
//! et elle existait : les caches d'abord, puis les textures lointaines et moyennes un cran moins fines. Deux bornes : jamais
//! sous ce que la carte tient, donc les textures proches gardent leur finesse ; ni sous cinq huitièmes de son budget.
//!
//! Windows agrandit un fichier d'échange automatique quand il reste un dixième de la réserve. Un plancher de 1 536 Mo le laisse
//! faire d'abord, dès que la réserve entière fait 15 Go : la couche ne se prive que s'il n'a pas pu.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Le plafond du moment, en octets ; 0 : aucun.
static PLAFOND: AtomicU64 = AtomicU64::new(0);
/// Le chargement est fini. Avant, le jeu règle ses propres réserves sur le budget, une fois pour toute la partie.
static CHARGE: AtomicBool = AtomicBool::new(false);
/// Entre deux lignes du journal, au moins.
const SILENCE_MS: u64 = 10_000;

fn lire(texte: Option<&str>) -> Option<u64> {
    texte?.trim().parse::<u64>().ok().filter(|mo| (256..=16_384).contains(mo)).map(|mo| mo << 20)
}

fn plancher() -> Option<u64> {
    static OCTETS: OnceLock<Option<u64>> = OnceLock::new();
    *OCTETS.get_or_init(|| lire(std::env::var("LARP_HNH_RESERVE_WINDOWS").ok().as_deref()))
}

/// Le plafond, pour une carte qui tient `pris` et une réserve qui a `libre`. `None` : le budget de la carte suffit.
fn plafond(plancher: u64, budget: u64, pris: u64, libre: u64) -> Option<u64> {
    let place = pris.saturating_add(libre.saturating_sub(plancher));
    (place < budget).then(|| place.max(budget / 8 * 5))
}

/// Le budget de la carte, borné par le plafond du moment. Le plafond date de la seconde ; `pris`, ce que la carte tient, est relu
/// à chaque image : ce qu'elle a pris entre les deux n'est pas un débordement, et les textures proches gardent leur finesse.
pub(super) fn borne(budget: u64, pris: u64) -> u64 {
    sous(PLAFOND.load(Relaxed), budget, pris)
}

fn sous(plafond: u64, budget: u64, pris: u64) -> u64 {
    if plafond == 0 { budget } else { budget.min(plafond.max(pris)) }
}

/// Le plafond vaut quelque chose en ce moment.
pub(super) fn agit() -> bool {
    PLAFOND.load(Relaxed) != 0
}

/// Le jeu a fini son chargement.
pub(crate) fn jeu_charge() {
    CHARGE.store(true, Relaxed);
}

/// Une fois par seconde (`crate::heaps::second`) : `libre`, la réserve de Windows ; `video`, le budget de la carte et ce qu'elle tient.
pub(crate) fn seconde(libre: Option<u64>, video: Option<[u64; 4]>) {
    let Some(plancher) = plancher() else { return };
    if !CHARGE.load(Relaxed) {
        return;
    }
    // Sans mesure, pas de plafond.
    let neuf = libre.zip(video).and_then(|(libre, [budget, pris, ..])| plafond(plancher, budget, pris, libre)).unwrap_or(0);
    let avant = PLAFOND.swap(neuf, Relaxed);
    static DIT: AtomicU64 = AtomicU64::new(0);
    let maintenant = crate::host::now_ms();
    let dernier = DIT.load(Relaxed);
    if (avant != 0) != (neuf != 0) && (dernier == 0 || maintenant.saturating_sub(dernier) >= SILENCE_MS) {
        DIT.store(maintenant.max(1), Relaxed);
        tracing::info!(
            agit = neuf != 0,
            plafond_mb = neuf >> 20,
            carte_mb = video.map_or(0, |v| v[1] >> 20),
            reserve_libre_mb = libre.unwrap_or(0) >> 20,
            plancher_mb = plancher >> 20,
            "réserve de Windows (HNH) : ce que la carte peut encore prendre suit la réserve libre (LARP_HNH_RESERVE_WINDOWS)"
        );
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    const MO: u64 = 1 << 20;
    const GO: u64 = 1 << 30;

    /// L'entrée dans le monde d'un PC à carte de 8 Go. La couche pose des textures tant que son budget le permet ; chaque Mo en
    /// prend un et demi à la réserve de Windows (chez l'hôte : 12,3 Go pour 8,2). Rend ce que la carte tient, et la réserve au
    /// plus bas ; `Err` : Windows a refusé.
    fn entree(plancher: Option<u64>, mut libre: u64) -> Result<(u64, u64), u64> {
        let budget = 7_100 * MO;
        let mut pris = 1_200 * MO;
        for _ in 0..600 {
            let suivi = plancher.and_then(|p| plafond(p, budget, pris, libre)).map_or(budget, |p| budget.min(p));
            let f = super::super::Figures { budget: suivi, system: budget, used: pris };
            // Ce que l'hôte a vu : 450 Mo par seconde, la mesure une fois par seconde.
            for _ in 0..9 {
                if pris + 50 * MO > f.target() {
                    break;
                }
                let Some(reste) = libre.checked_sub(75 * MO) else { return Err(pris) };
                (pris, libre) = (pris + 50 * MO, reste);
            }
        }
        Ok((pris, libre))
    }

    #[test]
    fn windows_ne_refuse_plus_rien_a_l_entree_dans_le_monde() {
        // Comme la 1.16.1 : la réserve finit avant la carte.
        assert!(entree(None, 7 * GO).is_err());
        let (pris, libre) = entree(Some(1_536 * MO), 7 * GO).unwrap();
        assert!(libre >= 1_536 * MO - 700 * MO, "réserve libre {} Mo", libre / MO);
        assert!(pris >= 4_400 * MO, "la carte sert encore : {} Mo", pris / MO);
        // Réserve au large : rien ne change.
        assert_eq!(entree(Some(1_536 * MO), 40 * GO), entree(None, 40 * GO));
    }

    #[test]
    fn les_bornes_du_plafond() {
        let (plancher, budget) = (1_536 * MO, 7_200 * MO);
        // Au large : aucun plafond, et rien de plus que le budget.
        assert_eq!(plafond(plancher, budget, 5_000 * MO, 20 * GO), None);
        assert_eq!(plafond(plancher, budget, 5_000 * MO, plancher + 2_200 * MO), None);
        // Il manque un peu : exactement ce que la réserve a au-dessus du plancher.
        assert_eq!(plafond(plancher, budget, 5_000 * MO, plancher + 1_000 * MO), Some(6_000 * MO));
        // Plus rien au-dessus du plancher : jamais sous ce que la carte tient, les textures proches ne perdent rien.
        for libre in [0, 300 * MO, plancher] {
            let plafond = plafond(plancher, budget, 6_000 * MO, libre).unwrap();
            assert_eq!(plafond, 6_000 * MO);
            let f = super::super::Figures { budget: plafond, system: budget, used: 6_000 * MO };
            assert!(!f.over_budget());
            assert!(f.used > f.target());
        }
        // Une carte presque vide garde cinq huitièmes de son budget.
        assert_eq!(plafond(plancher, budget, 900 * MO, 0), Some(4_500 * MO));
        // Pas de budget annoncé, ou déjà dépassé : la règle d'origine.
        assert_eq!(plafond(plancher, 0, 900 * MO, 0), None);
        assert_eq!(plafond(plancher, budget, 7_300 * MO, 0), None);
    }

    #[test]
    fn ce_qui_est_pris_entre_deux_mesures_n_est_pas_un_debordement() {
        let budget = 7_200 * MO;
        let chiffres = |pris| super::super::Figures { budget: sous(6_000 * MO, budget, pris), system: budget, used: pris };
        for pris in [6_000 * MO, 6_000 * MO + 1, 6_200 * MO, budget] {
            let f = chiffres(pris);
            assert!(!f.over_budget() && f.used > f.target(), "{pris}");
        }
        // Le vrai budget dépassé reste un débordement ; de la place reste de la place.
        assert!(chiffres(budget + 1).over_budget());
        assert_eq!(chiffres(5_000 * MO).budget, 6_000 * MO);
    }

    #[test]
    fn les_valeurs_de_l_interrupteur() {
        assert_eq!(lire(Some(" 1536 ")), Some(1_536 * MO));
        for non in [None, Some(""), Some("0"), Some("1"), Some("oui"), Some("-3"), Some("99999")] {
            assert_eq!(lire(non), None, "{non:?}");
        }
        // Éteint : le budget passe tel quel.
        assert_eq!(borne(7_200 * MO, 7_300 * MO), 7_200 * MO);
        assert!(!agit());
    }
}
