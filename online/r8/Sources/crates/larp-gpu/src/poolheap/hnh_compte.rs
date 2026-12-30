//! HNH, 29 déc. 2026 : ce que le partage des cibles du jeu rendrait sur cette carte, sans le faire (`LARP_HNH_ALIAS_COMPTE=1`,
//! éteint par défaut : rien n'est calculé).
//!
//! Sur une carte de 10 Gio ou plus, chaque cible de rendu du jeu a sa mémoire à elle (`crate::cardmem::share_pool`).
//! `LARP_ALIAS_SHARE=1` leur ferait partager la même, comme sur la console, quand leurs passes ne se croisent pas : c'est la
//! seule double place d'une taille utile, mais personne n'a mesuré ce qu'elle tient avec nos réglages. Allumé, le vrai plan
//! ([`super::try_layout`]) est fait une fois par réserve, arrêté avant de créer un tas, puis chaque cible que le jeu utilise est
//! notée : ce qu'elles tiennent, moins le tas commun, est ce que le partage rendrait. L'image ne peut pas changer.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock, PoisonError};

use super::{AliasPolicy, Why, state, try_layout};

const M: u64 = 1 << 20;

/// Le plan d'une réserve du jeu.
#[derive(Default)]
pub(super) struct Plan {
    range: (usize, usize),
    placement: u64,
    /// Ce que chaque cible tient à part, par adresse.
    pub(super) tailles: HashMap<usize, u64>,
    /// Ce que le tas commun tiendrait, et les pages que le jeu leur donne.
    pub(super) ensemble: u64,
    pub(super) pages: u64,
    /// Celles dont une copie a été demandée, et ce qu'elles tiennent à part.
    vues: HashSet<usize>,
    a_part: u64,
}

impl Plan {
    fn est(&self, range: (usize, usize), placement: u64) -> bool {
        self.range == range && self.placement == placement
    }

    fn voir(&mut self, address: usize) {
        if let Some(octets) = self.tailles.get(&address)
            && self.vues.insert(address)
        {
            self.a_part += octets;
        }
    }

    /// Ce que le partage rendrait, en Mio ; sous zéro, il coûterait.
    fn rendrait(&self) -> i64 {
        (self.a_part as i64 - self.ensemble as i64) / M as i64
    }
}

static PLANS: Mutex<Vec<Plan>> = Mutex::new(Vec::new());

fn allume() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_ALIAS_COMPTE").as_deref() == Ok("1"))
}

/// Le jeu utilise ce qui est à `address`, dans la réserve `range`, et rien n'est partagé (`super::place`, avant le verrou des
/// cibles, qui se prend après celui d'ici).
pub(super) fn demandee(range: (usize, usize), address: usize) {
    if !allume() {
        return;
    }
    let placement = crate::regions::pool_placements();
    let mut plans = PLANS.lock().unwrap_or_else(PoisonError::into_inner);
    if !plans.iter().any(|p| p.est(range, placement)) {
        let mut plan = Plan { range, placement, ..Plan::default() };
        {
            let etat = state();
            let Some(s) = etat.as_ref() else { return };
            let fait = try_layout(&s.members, range, placement, AliasPolicy::current(), Some(&mut plan));
            // Les pages du jeu ne se lisent pas en ce moment : à la prochaine demande.
            if matches!(fait, Err(Why::Busy)) {
                return;
            }
        }
        plans.retain(|p| p.placement == placement);
        plans.push(plan);
    }
    if let Some(plan) = plans.iter_mut().find(|p| p.est(range, placement)) {
        plan.voir(address);
    }
}

/// Avec le résumé de la mémoire de la carte (`crate::cardmem`, toutes les 900 images).
pub(crate) fn ligne() {
    if !allume() {
        return;
    }
    for p in PLANS.lock().unwrap_or_else(PoisonError::into_inner).iter() {
        tracing::info!(
            cibles = p.tailles.len(),
            utilisees = p.vues.len(),
            a_part_mio = p.a_part / M,
            ensemble_mio = p.ensemble / M,
            pages_du_jeu_mio = p.pages / M,
            rendrait_mio = p.rendrait(),
            "cibles du jeu (HNH), si elles partageaient leur place"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_cible_compte_une_fois_et_une_inconnue_jamais() {
        let mut p = Plan { tailles: HashMap::from([(1, 30 * M), (2, 50 * M), (3, 400 * M)]), ensemble: 60 * M, ..Plan::default() };
        assert_eq!(p.rendrait(), -60);
        for address in [1, 2, 1, 2, 9] {
            p.voir(address);
        }
        assert_eq!((p.vues.len(), p.a_part, p.rendrait()), (2, 80 * M, 20));
    }

    #[test]
    fn un_plan_vaut_pour_sa_reserve_et_sa_mise_en_place() {
        let p = Plan { range: (16, 32), placement: 2, ..Plan::default() };
        assert!(p.est((16, 32), 2) && !p.est((16, 32), 3) && !p.est((16, 48), 2));
    }
}
