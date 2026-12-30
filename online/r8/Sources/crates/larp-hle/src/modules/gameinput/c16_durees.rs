//! C16. Mesure agrégée locale à un travailleur, sans horodatage ni contenu.
//! Un compteur par étape et par file. Évaluer actif() à l'initialisation,
//! avant toute prise de temps. Aucun appel OS dans le chemin de comptage.
//! À la fin de la fenêtre, clore puis fusionner les bilans hors du worker.
//! Ne publier que les agrégats de fenêtres assez peuplées. Aucun journal ici.
use std::sync::OnceLock;
use std::time::Duration;

/// Interrupteur privé lu une fois par processus. Inactif par défaut.
pub fn actif() -> bool {
    static ACTIF: OnceLock<bool> = OnceLock::new();
    *ACTIF.get_or_init(|| std::env::var("HNH_GPT_LATENCY_DUREES").as_deref() == Ok("1"))
}

/// Bornes inférieures incluses. Dernière classe ouverte à droite.
pub const BORNES_NS: [u128; 22] = [
    0,
    1_000,
    4_000,
    16_000,
    64_000,
    125_000,
    250_000,
    500_000,
    1_000_000,
    2_000_000,
    4_000_000,
    8_000_000,
    12_000_000,
    16_666_667,
    20_000_000,
    25_000_000,
    33_330_001,
    50_000_000,
    100_000_000,
    250_000_000,
    500_000_000,
    1_000_000_000,
];
pub const BORNES_PROFONDEURS: [usize; 16] =
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 16, 24, 32, 64, 128];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bilan {
    pub n_durees: u64,
    pub somme_ns: u128,
    pub max_ns: u128,
    pub hist_ns: [u64; BORNES_NS.len()],
    pub n_profondeurs: u64,
    pub somme_profondeurs: u128,
    pub max_profondeur: usize,
    pub hist_profondeurs: [u64; BORNES_PROFONDEURS.len()],
    /// Si vrai, conserver le diagnostic et ne publier aucune moyenne.
    pub sature: bool,
}

#[inline]
fn ajouter(cible: &mut u64, valeur: u64, sature: &mut bool) {
    let (total, deborde) = cible.overflowing_add(valeur);
    *cible = if deborde { u64::MAX } else { total };
    *sature |= deborde;
}

#[inline]
fn cumuler(cible: &mut u128, valeur: u128, sature: &mut bool) {
    let (total, deborde) = cible.overflowing_add(valeur);
    *cible = if deborde { u128::MAX } else { total };
    *sature |= deborde;
}

impl Bilan {
    /// Combiner uniquement les mêmes étapes, unités et fenêtres disjointes
    /// en observations. La fusion conserve la pondération par observation.
    #[cfg(test)]
    pub fn fusionner(&mut self, autre: Self) {
        self.sature |= autre.sature;
        ajouter(&mut self.n_durees, autre.n_durees, &mut self.sature);
        cumuler(&mut self.somme_ns, autre.somme_ns, &mut self.sature);
        self.max_ns = self.max_ns.max(autre.max_ns);
        ajouter(
            &mut self.n_profondeurs,
            autre.n_profondeurs,
            &mut self.sature,
        );
        cumuler(
            &mut self.somme_profondeurs,
            autre.somme_profondeurs,
            &mut self.sature,
        );
        self.max_profondeur = self.max_profondeur.max(autre.max_profondeur);
        for (cible, valeur) in self.hist_ns.iter_mut().zip(autre.hist_ns) {
            ajouter(cible, valeur, &mut self.sature);
        }
        for (cible, valeur) in self.hist_profondeurs.iter_mut().zip(autre.hist_profondeurs) {
            ajouter(cible, valeur, &mut self.sature);
        }
    }

    #[cfg(test)]
    pub fn moyenne_ns(&self) -> Option<f64> {
        (!self.sature && self.n_durees != 0).then(|| self.somme_ns as f64 / self.n_durees as f64)
    }

    #[cfg(test)]
    pub fn moyenne_profondeur(&self) -> Option<f64> {
        (!self.sature && self.n_profondeurs != 0)
            .then(|| self.somme_profondeurs as f64 / self.n_profondeurs as f64)
    }
}

#[derive(Default)]
pub struct Compteur(Bilan);

impl Compteur {
    pub fn new() -> Self {
        Self::default()
    }

    /// Durée écoulée. Zéro est une observation valide. Omettre les inconnues.
    #[inline]
    pub fn duree(&mut self, duree: Duration) {
        let ns = duree.as_nanos();
        let classe = BORNES_NS.partition_point(|&borne| borne <= ns) - 1;
        let b = &mut self.0;
        ajouter(&mut b.n_durees, 1, &mut b.sature);
        cumuler(&mut b.somme_ns, ns, &mut b.sature);
        b.max_ns = b.max_ns.max(ns);
        ajouter(&mut b.hist_ns[classe], 1, &mut b.sature);
    }

    /// Longueur observée à un point fixe de la file. Définir l'unité
    /// à l'intégration, par exemple appels encore en attente après retrait.
    #[inline]
    pub fn profondeur(&mut self, profondeur: usize) {
        let classe = BORNES_PROFONDEURS.partition_point(|&borne| borne <= profondeur) - 1;
        let b = &mut self.0;
        ajouter(&mut b.n_profondeurs, 1, &mut b.sature);
        cumuler(&mut b.somme_profondeurs, profondeur as u128, &mut b.sature);
        b.max_profondeur = b.max_profondeur.max(profondeur);
        ajouter(&mut b.hist_profondeurs[classe], 1, &mut b.sature);
    }

    /// Do not clear low-traffic windows. Carry them into the next aggregate.
    pub fn suffisant(&self) -> bool {
        self.0.n_durees >= 16
    }

    /// Ferme une fenêtre, puis repart à zéro. Aucune allocation.
    #[must_use]
    pub fn clore(&mut self) -> Bilan {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vide_et_zero_sont_distincts() {
        let mut c = Compteur::new();
        assert_eq!(c.clore().moyenne_ns(), None);
        c.duree(Duration::ZERO);
        let b = c.clore();
        assert_eq!(b.moyenne_ns(), Some(0.0));
        assert_eq!(b.moyenne_profondeur(), None);
        assert_eq!(b.hist_ns[0], 1);
        c.profondeur(0);
        let b = c.clore();
        assert_eq!(b.moyenne_profondeur(), Some(0.0));
        assert_eq!(b.moyenne_ns(), None);
        assert_eq!(c.clore(), Bilan::default());
    }

    #[test]
    fn bornes_exactes_et_classe_ouverte() {
        let mut c = Compteur::new();
        for ns in BORNES_NS {
            c.duree(Duration::from_nanos(ns as u64));
        }
        for p in BORNES_PROFONDEURS {
            c.profondeur(p);
        }
        let b = c.clore();
        assert!(b.hist_ns.iter().all(|&x| x == 1));
        assert!(b.hist_profondeurs.iter().all(|&x| x == 1));
        c.duree(Duration::MAX);
        c.profondeur(usize::MAX);
        let b = c.clore();
        assert_eq!(b.hist_ns.last(), Some(&1));
        assert_eq!(b.hist_profondeurs.last(), Some(&1));
        assert_eq!(b.max_ns, Duration::MAX.as_nanos());
        assert_eq!(b.max_profondeur, usize::MAX);
        assert!(!b.sature);
    }

    #[test]
    fn seuil_strict_et_seuil_inclusif() {
        let mut c = Compteur::new();
        for ns in [33_330_000, 33_330_001, 99_999_999, 100_000_000] {
            c.duree(Duration::from_nanos(ns));
        }
        let b = c.clore();
        assert_eq!(b.hist_ns[16..].iter().sum::<u64>(), 3);
        assert_eq!(b.hist_ns[18..].iter().sum::<u64>(), 1);
    }

    #[test]
    fn fusion_ponderee_et_maxima() {
        let mut c = Compteur::new();
        c.profondeur(1);
        c.duree(Duration::from_nanos(10));
        let mut b = c.clore();
        c.profondeur(5);
        c.duree(Duration::from_nanos(20));
        c.duree(Duration::from_nanos(60));
        b.fusionner(c.clore());
        assert_eq!(b.moyenne_ns(), Some(30.0));
        assert_eq!(b.moyenne_profondeur(), Some(3.0));
        assert_eq!((b.max_ns, b.max_profondeur), (60, 5));
        assert_eq!(b.hist_ns.iter().sum::<u64>(), b.n_durees);
        assert_eq!(b.hist_profondeurs.iter().sum::<u64>(), b.n_profondeurs);
    }

    #[test]
    fn debordement_signale_sans_retour_a_zero() {
        let mut c = Compteur::new();
        c.0.n_durees = u64::MAX;
        c.0.somme_ns = u128::MAX;
        c.duree(Duration::from_nanos(1));
        let mut b = Bilan::default();
        b.fusionner(c.clore());
        assert!(b.sature);
        assert_eq!(b.n_durees, u64::MAX);
        assert_eq!(b.somme_ns, u128::MAX);
        assert_eq!(b.moyenne_ns(), None);
        assert!(!c.clore().sature);
    }
}
