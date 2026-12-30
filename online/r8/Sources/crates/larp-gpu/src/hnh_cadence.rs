//! HNH, 28 déc. 2026 : une image prête en avance est retenue un peu, pour que les images se suivent
//! à intervalles plus réguliers (`LARP_HNH_CADENCE=1`, coupé par défaut).
//!
//! Le kit de NVIDIA place les images générées entre deux vraies d'après l'écart qu'il voit : quand cet
//! écart saute d'une image à l'autre, elles tombent mal, et le mouvement semble trembler. Dans la
//! partie du 28 déc. à 13h44, il change de 2,37 ms d'une image à la suivante (médiane), 8,85 ms une
//! fois sur vingt. Sur le papier (`cadence.py`), retenir une image prête jusqu'à 0,95 fois la médiane
//! des 30 derniers écarts, 4 ms au plus, donne 1,15 et 6,42 ms, pour 0,9 ms de retard en moyenne et
//! autant d'images par seconde.
//!
//! Ce n'est vrai que si l'attente n'est pas sur le fil du jeu : seules les images que
//! `larp-submit-ahead` présente sont retenues ([`crate::hnh_generation`], `LARP_HNH_DEUX_ETAGES`).
//! Tout leur travail est déjà parti à la carte ; les envois de la suivante attendent derrière, 4 ms
//! au plus. Les autres images sont seulement comptées.
//!
//! Avec `LARP_HNH_CADENCE` ou `LARP_HNH_GENERATION_DERRIERE`, une ligne du journal toutes les 600
//! images dit la régularité, sans et avec la retenue.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::hnh_essais::{Essai, allume, prevu};

/// Les écarts gardés pour la médiane.
const SUIVIS: usize = 30;
/// La part de la médiane, en centièmes, avant laquelle une image est en avance.
const PART: u64 = 95;
/// Le plus longtemps qu'une image est retenue, en µs.
const AU_PLUS_US: u64 = 4_000;
/// Un écart plus long (un chargement, une pause) fait tout recompter.
const TROU_US: u64 = 100_000;
/// La fin d'une attente se fait éveillé : Windows réveille un fil un peu tard.
const EVEILLE_US: u64 = 600;
/// Les images d'une ligne du journal.
const LIGNE: usize = 600;

/// Les heures, en µs depuis un même début.
struct Cadence {
    /// La dernière image prête ; aucune au départ.
    prete: Option<u64>,
    /// Quand la dernière est partie.
    partie: u64,
    /// Les derniers écarts entre deux images prêtes, le plus vieux remplacé le premier.
    ecarts: [u32; SUIVIS],
    /// Combien ont été vus depuis le dernier trou.
    vus: usize,
}

impl Cadence {
    const fn neuve() -> Self {
        Self { prete: None, partie: 0, ecarts: [0; SUIVIS], vus: 0 }
    }

    /// Une image est prête à `t` : de combien la retenir, en µs. [`Self::partie`] est à noter ensuite.
    fn prete(&mut self, t: u64) -> u64 {
        let ecart = self.prete.replace(t).map(|avant| t.saturating_sub(avant));
        let Some(ecart) = ecart.filter(|&e| e <= TROU_US) else {
            self.vus = 0;
            return 0;
        };
        self.ecarts[self.vus % SUIVIS] = ecart as u32;
        self.vus += 1;
        if self.vus < SUIVIS {
            return 0;
        }
        let mut ranges = self.ecarts;
        ranges.sort_unstable();
        let mediane = u64::from(ranges[SUIVIS / 2 - 1] + ranges[SUIVIS / 2]) / 2;
        (self.partie + mediane * PART / 100).saturating_sub(t).min(AU_PLUS_US)
    }
}

/// Ce que dit la ligne du journal (celle de `crate::hnh_fluidite` aussi).
pub(crate) struct Compte {
    /// L'image d'avant : prête, partie.
    avant: Option<(u64, u64)>,
    /// Les deux écarts d'avant : entre images prêtes, entre images parties.
    ecarts: Option<(u64, u64)>,
    /// De combien ils ont changé d'une image à la suivante, en µs.
    prets: Vec<u32>,
    partis: Vec<u32>,
    retenues: u64,
    retenu_us: u64,
    au_plus_us: u64,
}

impl Compte {
    pub(crate) const fn neuf() -> Self {
        Self {
            avant: None,
            ecarts: None,
            prets: Vec::new(),
            partis: Vec::new(),
            retenues: 0,
            retenu_us: 0,
            au_plus_us: 0,
        }
    }

    /// Une image prête à `prete` est partie à `partie`. La phrase, quand il y a assez d'images.
    pub(crate) fn noter(&mut self, prete: u64, partie: u64) -> Option<String> {
        let ecarts = self
            .avant
            .replace((prete, partie))
            .map(|(p, q)| (prete.saturating_sub(p), partie.saturating_sub(q)))
            .filter(|e| e.0 <= TROU_US);
        let avant = std::mem::replace(&mut self.ecarts, ecarts);
        let retenu = partie.saturating_sub(prete);
        if retenu != 0 {
            self.retenues += 1;
            self.retenu_us += retenu;
            self.au_plus_us = self.au_plus_us.max(retenu);
        }
        let (Some(avant), Some(ecarts)) = (avant, ecarts) else { return None };
        self.prets.push(ecarts.0.abs_diff(avant.0) as u32);
        self.partis.push(ecarts.1.abs_diff(avant.1) as u32);
        if self.prets.len() < LIGNE {
            return None;
        }
        let phrase = self.phrase();
        self.prets.clear();
        self.partis.clear();
        (self.retenues, self.retenu_us, self.au_plus_us) = (0, 0, 0);
        Some(phrase)
    }

    fn phrase(&mut self) -> String {
        let ms = |us: u32| f64::from(us) / 1000.0;
        let lire = |v: &mut Vec<u32>| {
            v.sort_unstable();
            (ms(v[v.len() / 2]), ms(v[v.len() * 95 / 100]))
        };
        let (prets, partis) = (lire(&mut self.prets), lire(&mut self.partis));
        format!(
            "sur {} images, l'écart change de {:.2} ms d'une image à la suivante (médiane ; {:.2} une fois sur vingt) ; \
             parties : {:.2} et {:.2} ; {} retenues, {:.2} ms en moyenne, {:.2} au plus",
            self.prets.len(),
            prets.0,
            prets.1,
            partis.0,
            partis.1,
            self.retenues,
            self.retenu_us as f64 / 1000.0 / self.retenues.max(1) as f64,
            self.au_plus_us as f64 / 1000.0,
        )
    }
}

/// `LARP_HNH_CADENCE=1`.
fn demandee() -> bool {
    static DEMANDEE: OnceLock<bool> = OnceLock::new();
    *DEMANDEE.get_or_init(|| {
        let demandee = std::env::var("LARP_HNH_CADENCE")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"));
        if demandee {
            tracing::info!(
                "cadence (HNH, LARP_HNH_CADENCE) : une image prête en avance attend jusqu'à 0,95 fois la médiane des \
                 {SUIVIS} derniers écarts, {} ms au plus ; seulement si larp-submit-ahead la présente",
                AU_PLUS_US / 1000
            );
        }
        demandee
    })
}

/// La retenue peut servir pendant cette partie.
fn prevue() -> bool {
    demandee() || prevu(Essai::Cadence)
}

/// Elle sert pour cette image.
fn allumee() -> bool {
    demandee() || allume(Essai::Cadence)
}

/// Les images sont suivies, retenues ou non.
fn suivies() -> bool {
    prevue() || crate::hnh_generation::prevue()
}

/// Juste avant de montrer une image, son travail étant parti à la carte : attend si elle est en avance.
/// Sur le fil du jeu, jamais. Sous le verrou de la présentation : un seul fil à la fois.
pub(crate) fn tenir() {
    if !suivies() {
        return;
    }
    static DEPART: OnceLock<Instant> = OnceLock::new();
    static SUIVI: Mutex<(Cadence, Compte)> = Mutex::new((Cadence::neuve(), Compte::neuf()));
    let depart = *DEPART.get_or_init(Instant::now);
    let maintenant = || depart.elapsed().as_micros() as u64;
    let mut suivi = SUIVI.lock().unwrap_or_else(|e| e.into_inner());
    let (cadence, compte) = &mut *suivi;
    let prete = maintenant();
    let attente = cadence.prete(prete);
    let partie = if attente != 0 && allumee() && crate::submitahead::on_worker() {
        attendre(Duration::from_micros(attente));
        maintenant()
    } else {
        prete
    };
    cadence.partie = partie;
    if let Some(phrase) = compte.noter(prete, partie) {
        tracing::info!("cadence (HNH) : {phrase}");
    }
}

/// Dort le plus gros de l'attente et passe la fin éveillé.
pub(crate) fn attendre(attente: Duration) {
    let fin = Instant::now() + attente;
    let dormir = attente.saturating_sub(Duration::from_micros(EVEILLE_US));
    if !dormir.is_zero() {
        std::thread::sleep(dormir);
    }
    while Instant::now() < fin {
        std::hint::spin_loop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fait passer des images prêtes tous les `ecarts` µs ; les heures de départ.
    fn passer(cadence: &mut Cadence, depart: u64, ecarts: impl IntoIterator<Item = u64>) -> Vec<(u64, u64)> {
        let mut t = depart;
        ecarts
            .into_iter()
            .map(|ecart| {
                t += ecart;
                let partie = t + cadence.prete(t);
                cadence.partie = partie;
                (t, partie)
            })
            .collect()
    }

    /// Rien n'est retenu avant 30 écarts, ni quand les images sont régulières.
    #[test]
    fn des_images_regulieres_ne_sont_pas_retenues() {
        let mut cadence = Cadence::neuve();
        for (prete, partie) in passer(&mut cadence, 1_000_000, [20_000; 200]) {
            assert_eq!(prete, partie);
        }
        let mut cadence = Cadence::neuve();
        let debut = (0..SUIVIS as u64).map(|i| if i % 2 == 0 { 30_000 } else { 10_000 });
        assert!(passer(&mut cadence, 0, debut).iter().all(|(prete, partie)| prete == partie), "pas assez d'écarts");
    }

    /// Une image en avance attend 0,95 fois la médiane depuis le départ de la précédente ; jamais plus de 4 ms ; une
    /// image en retard n'attend pas.
    #[test]
    fn une_image_en_avance_attend_quatre_ms_au_plus() {
        let mut cadence = Cadence::neuve();
        passer(&mut cadence, 0, [20_000; 60]);
        let t = cadence.partie;
        // 17 ms après la précédente : jusqu'à 19 ms.
        assert_eq!(passer(&mut cadence, t, [17_000]), [(t + 17_000, t + 19_000)]);
        // 10 ms après : 9 ms de trop, 4 au plus.
        let t = cadence.partie;
        cadence.prete = Some(t);
        assert_eq!(passer(&mut cadence, t, [10_000]), [(t + 10_000, t + 14_000)]);
        // En retard : tout de suite.
        let t = cadence.partie;
        cadence.prete = Some(t);
        assert_eq!(passer(&mut cadence, t, [31_000]), [(t + 31_000, t + 31_000)]);
    }

    /// Après un chargement, il faut de nouveau 30 écarts : ceux d'avant ne disent rien de la suite.
    #[test]
    fn un_trou_fait_tout_recompter() {
        let mut cadence = Cadence::neuve();
        passer(&mut cadence, 0, [20_000; 60]);
        let t = cadence.partie;
        assert_eq!(passer(&mut cadence, t, [TROU_US + 1]), [(t + TROU_US + 1, t + TROU_US + 1)]);
        let t = cadence.partie;
        let apres = (0..SUIVIS as u64 - 1).map(|i| if i % 2 == 0 { 8_000 } else { 24_000 });
        assert!(passer(&mut cadence, t, apres).iter().all(|(prete, partie)| prete == partie));
    }

    /// Des écarts comme ceux d'une partie : bien plus réguliers une fois retenus, sans une image de moins.
    #[test]
    fn des_images_irregulieres_le_sont_moins() {
        let mut hasard = 0x9e37_79b9_u32;
        let mut tirer = || {
            hasard ^= hasard << 13;
            hasard ^= hasard >> 17;
            hasard ^= hasard << 5;
            u64::from(hasard % 5_001)
        };
        let ecarts: Vec<u64> = (0..3_000).map(|_| 18_000 + tirer()).collect();
        let mut cadence = Cadence::neuve();
        let images = passer(&mut cadence, 0, ecarts.iter().copied());
        let change = |v: Vec<u64>| {
            let mut d: Vec<u64> = v.windows(2).map(|w| w[0].abs_diff(w[1])).collect();
            d.sort_unstable();
            d[d.len() / 2]
        };
        let partis = images.windows(2).map(|w| w[1].1 - w[0].1).collect();
        let (avant, apres) = (change(ecarts), change(partis));
        assert!(apres * 100 < avant * 75, "de {avant} à {apres} µs");
        for (prete, partie) in &images {
            assert!(partie >= prete && partie - prete <= AU_PLUS_US);
        }
        let (derniere_prete, derniere_partie) = images[images.len() - 1];
        assert!(derniere_partie - derniere_prete <= AU_PLUS_US, "aucun retard ne s'accumule");
    }

    /// La ligne du journal : toutes les 600 images, puis on recommence.
    #[test]
    fn la_ligne_compte_ce_qui_a_ete_retenu() {
        let mut compte = Compte::neuf();
        let mut phrases = Vec::new();
        // Une image sur deux est prête 2 ms trop tôt, et retenue d'autant.
        for i in 0..2 * LIGNE as u64 + 2 {
            let partie = 1_000 + i * 20_000;
            let prete = if i % 2 == 0 { partie } else { partie - 2_000 };
            phrases.extend(compte.noter(prete, partie));
        }
        assert_eq!(phrases.len(), 2);
        assert!(phrases[1].starts_with("sur 600 images, l'écart change de 4.00 ms"), "{}", phrases[1]);
        assert!(phrases[1].contains("parties : 0.00 et 0.00 ; 300 retenues, 2.00 ms en moyenne, 2.00 au plus"), "{}", phrases[1]);
        // Un chargement au milieu ne compte pas pour un écart.
        let mut compte = Compte::neuf();
        for t in [0, 20_000, 40_000, 5_000_000, 5_020_000, 5_040_000] {
            assert!(compte.noter(t, t).is_none());
        }
        assert_eq!(compte.prets, [0, 0]);
    }

    /// L'attente dure au moins ce qu'on lui demande.
    #[test]
    fn l_attente_va_jusqu_au_bout() {
        for us in [200, 1_500] {
            let debut = Instant::now();
            attendre(Duration::from_micros(us));
            assert!(debut.elapsed() >= Duration::from_micros(us));
        }
    }
}
