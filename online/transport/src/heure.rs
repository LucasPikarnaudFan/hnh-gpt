// SPDX-License-Identifier: GPL-3.0-or-later
//! L'horloge du jeu et la notre. Le jeu date ses etats a la sienne, puis nous appelle un peu apres : le plus petit retard vu sur deux
//! secondes donne l'ecart entre les deux, a une fraction de milliseconde.

use std::collections::VecDeque;

const MESURES: usize = 64;
/// Une date plus vieille que cela n'est pas l'instant de l'image : on prend maintenant moins cela.
const VIEUX_MS: f64 = 250.0;
/// Un passant n'est pas relu a chaque image. Le rajeunir le ferait reculer chez les autres : sa vraie date, jusqu'a l'oubli.
const VIEUX_PASSANT_MS: f64 = 2500.0;

#[derive(Default)]
pub struct HeureDuJeu {
    /// Une date du jeu, et notre horloge a cet instant.
    base: Option<(u32, f64)>,
    dernier: u32,
    retards: VecDeque<f64>,
    retard_min: f64,
}

impl HeureDuJeu {
    fn depuis_la_base(&self, temps: u32) -> Option<f64> {
        let (t, notre) = self.base?;
        Some(notre + f64::from(temps.wrapping_sub(t).cast_signed()))
    }

    /// Le jeu date un etat de `temps` et nous appelle a `maintenant` : l'instant que cet etat decrit, a notre horloge.
    /// Un jeu qui ne date pas (zero, ou toujours la meme date) : maintenant.
    pub fn etat(&mut self, temps: u32, maintenant: f64) -> f64 {
        if temps == 0 || self.base.is_some() && temps == self.dernier {
            return maintenant;
        }
        self.dernier = temps;
        let retard = self.depuis_la_base(temps).map_or(f64::INFINITY, |t| maintenant - t);
        // Premiere date, ou horloge repartie d'ailleurs : tout recommence ici.
        if (retard - self.retard_min).abs() > 1000.0 {
            *self = Self { base: Some((temps, maintenant)), dernier: temps, retards: [0.0].into(), retard_min: 0.0 };
            return maintenant;
        }
        self.retards.push_back(retard);
        if self.retards.len() > MESURES {
            self.retards.pop_front();
        }
        self.retard_min = self.retards.iter().copied().fold(f64::INFINITY, f64::min);
        self.instant(temps, maintenant)
    }

    /// Un vehicule est date de la meme image que l'etat : meme horloge, rien a mesurer.
    pub fn instant(&self, temps: u32, maintenant: f64) -> f64 {
        self.pas_plus_vieux(temps, maintenant, VIEUX_MS)
    }

    /// L'instant ou le jeu a lu ce passant ou cette voiture de sa foule.
    pub fn passant(&self, temps: u32, maintenant: f64) -> f64 {
        self.pas_plus_vieux(temps, maintenant, VIEUX_PASSANT_MS)
    }

    fn pas_plus_vieux(&self, temps: u32, maintenant: f64, vieux: f64) -> f64 {
        self.depuis_la_base(temps).filter(|_| temps != 0).map_or(maintenant, |t| (t + self.retard_min).clamp(maintenant - vieux, maintenant))
    }

    /// Un instant a notre horloge, dit a celle du jeu : `maintenant - temps_ms` est alors l'age de ce que le jeu lit.
    pub fn au_jeu(&self, instant: f64) -> u32 {
        let (t, notre) = self.base.unwrap_or_default();
        t.wrapping_add_signed((instant - notre - self.retard_min).round() as i32)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn l_instant_de_l_image_est_retrouve() {
        // Le jeu date ses images en millisecondes entieres, pres du tour des 32 bits, et appelle de 0,02 a 3 ms apres.
        let mut h = HeureDuJeu::default();
        let mut pire = 0.0_f64;
        for n in 0..5000_u32 {
            let vrai = 100.0 + f64::from(n) * 16.67;
            let temps = (4_294_960_000.0 + vrai) as u64 as u32;
            let appel = vrai + 0.02 + f64::from(n * 7919 % 300) / 100.0;
            let vu = h.etat(temps, appel);
            assert!(vu <= appel);
            if n > 100 {
                pire = pire.max((vu - vrai).abs());
                assert!((h.instant(temps, appel + 1.0) - vu).abs() < 1e-6);
                assert_eq!(h.au_jeu(vu).wrapping_sub(temps), 0);
                assert_eq!(temps.wrapping_sub(h.au_jeu(vu - 100.0)), 100);
            }
        }
        println!("ecart au vrai instant, au pire : {pire:.2} ms");
        assert!(pire < 1.2);
    }

    #[test]
    fn un_jeu_qui_date_mal() {
        let mut h = HeureDuJeu::default();
        assert_eq!(h.au_jeu(5.0), 5);
        assert_eq!((h.etat(0, 10.0), h.instant(77, 11.0)), (10.0, 11.0));
        assert_eq!((h.etat(1000, 20.0), h.etat(1000, 53.0)), (20.0, 53.0));
        // Son horloge repart de zero : l'ecart est refait, pas moyenne.
        assert_eq!((h.etat(5, 100.0), h.au_jeu(100.0)), (100.0, 5));
        // Une date restee en arriere : jamais plus de 250 ms.
        assert_eq!(h.instant(1, 1000.0), 750.0);
        // Un passant que le jeu n'a pas relu garde sa date.
        assert_eq!((h.passant(1, 1000.0), h.passant(1, 9000.0)), (96.0, 6500.0));
        // Une date du futur : maintenant.
        assert_eq!(h.instant(5000, 1000.0), 1000.0);
    }
}
