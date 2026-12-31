// SPDX-License-Identifier: GPL-3.0-or-later
//! L'horloge commune (celle de l'hote) par aller-retour, et un compteur de debit (seau a jetons).

use std::collections::VecDeque;

const MESURES: usize = 64;
/// Délai d'affichage du dernier RTT valide. Ne concerne pas la datation des états.
pub(crate) const PING_VALIDE_MS: u64 = 5_000;

#[derive(Default)]
pub struct Horloge {
    /// commun - local, en ms.
    decalage: f64,
    cible: f64,
    connue: bool,
    mesures: VecDeque<(f64, f64)>,
    en_vol: VecDeque<(u32, u64)>,
    suivant: u32,
    prochain: u64,
    aller_retour: f64,
    dernier_pong: Option<u64>,
}

impl Horloge {
    /// L'horloge de l'hote : elle part de 1 000 ms a l'ouverture.
    pub fn hote(maintenant: u64) -> Self {
        Self { decalage: 1000.0 - maintenant as f64, connue: true, ..Self::default() }
    }
    pub fn connue(&self) -> bool {
        self.connue
    }
    pub fn commun(&self, local: u64) -> f64 {
        local as f64 + self.decalage
    }
    fn ping_frais(&self, maintenant: u64) -> bool {
        self.dernier_pong.is_some_and(|vu| maintenant.saturating_sub(vu) < PING_VALIDE_MS)
    }
    pub fn ping_ms(&self, maintenant: u64) -> u32 {
        if self.ping_frais(maintenant) { self.aller_retour as u32 } else { 0 }
    }
    /// Le numero du prochain aller-retour, s'il est l'heure d'en lancer un.
    pub fn lancer(&mut self, maintenant: u64) -> Option<u32> {
        if maintenant < self.prochain {
            return None;
        }
        self.prochain = maintenant + if self.mesures.len() < 8 { 100 } else { 250 };
        self.suivant = self.suivant.wrapping_add(1);
        self.en_vol.push_back((self.suivant, maintenant));
        if self.en_vol.len() > MESURES {
            self.en_vol.pop_front();
        }
        Some(self.suivant)
    }
    /// Une reponse : `recu` et `rendu` sont a l'horloge de l'autre. Un numero jamais lance est ignore.
    pub fn reponse(&mut self, id: u32, recu: u32, rendu: u32, maintenant: u64) {
        let Some(i) = self.en_vol.iter().position(|v| v.0 == id) else { return };
        let Some((_, parti)) = self.en_vol.remove(i) else { return };
        let tenue = rendu.wrapping_sub(recu);
        let duree = maintenant.saturating_sub(parti) as f64;
        if tenue > 1000 || duree > 5000.0 {
            return;
        }
        let rtt = (duree - f64::from(tenue)).max(0.0);
        let aller = f64::from(recu) - parti as f64;
        let retour = maintenant as f64 - f64::from(rendu);
        // Un doublon ou un aller-retour refusé plus haut ne prolonge pas
        // l'affichage. Après expiration, repartir de la première mesure valide
        // sans vider les mesures qui servent à synchroniser le temps de jeu.
        self.aller_retour = if self.ping_frais(maintenant) { self.aller_retour * 0.8 + rtt * 0.2 } else { rtt };
        self.dernier_pong = Some(maintenant);
        self.mesures.push_back((aller, retour));
        if self.mesures.len() > MESURES {
            self.mesures.pop_front();
        }
        // Le trajet le plus court de chaque sens, pris a part : le retard au hasard s'y annule presque.
        let (aller, retour) = self.mesures.iter().fold((f64::MAX, f64::MAX), |m, x| (m.0.min(x.0), m.1.min(x.1)));
        self.cible = (aller - retour) / 2.0;
        if !self.connue || self.mesures.len() <= 8 {
            self.decalage = self.cible;
            self.connue = true;
        }
    }
    /// Rejoint la cible sans a-coup : 5 % du temps ecoule au plus, sauf ecart enorme.
    pub fn glisser(&mut self, ecoule: f64) {
        if self.mesures.is_empty() {
            return;
        }
        let ecart = self.cible - self.decalage;
        self.decalage += if ecart.abs() > 500.0 { ecart } else { ecart.clamp(-0.05 * ecoule, 0.05 * ecoule) };
    }
}

#[cfg(test)]
mod tests_ping {
    use super::*;

    #[test]
    fn ping_expire_sans_changer_le_temps_commun() {
        let mut h = Horloge::default();
        assert_eq!(h.ping_ms(0), 0);
        let id = h.lancer(0).unwrap();
        let trop_tard = h.lancer(100).unwrap();
        h.reponse(id, 1300, 1300, 4000);
        assert_eq!(h.ping_ms(4000), 4000);
        let heure = h.commun(9000);
        h.reponse(id, 4000, 4000, 5000); // doublon
        h.reponse(trop_tard, 5100, 5100, 5101);
        let invalide = h.lancer(5200).unwrap();
        h.reponse(invalide, 5700, 6701, 6800); // traitement annoncé trop long
        assert_eq!(h.ping_ms(8999), 4000);
        assert_eq!(h.ping_ms(9000), 0);
        assert!(h.connue());
        assert_eq!(h.commun(9000), heure);
        assert_eq!(h.mesures.len(), 1);
        let neuf = h.lancer(9000).unwrap();
        h.reponse(neuf, 9035, 9035, 9070);
        assert_eq!(h.ping_ms(9070), 70); // pas de résidu du pic à 4000 ms
        assert_eq!(h.mesures.len(), 2);
    }
}

/// Un debit limite : `capacite` d'un coup, puis `debit` par seconde.
pub struct Seau {
    jetons: f64,
    capacite: f64,
    debit: f64,
    dernier: u64,
}

impl Seau {
    pub fn new(capacite: f64, debit: f64, maintenant: u64) -> Self {
        Self { jetons: capacite, capacite, debit, dernier: maintenant }
    }
    fn remplir(&mut self, maintenant: u64) {
        let ecoule = maintenant.saturating_sub(self.dernier) as f64 / 1000.0;
        self.dernier = self.dernier.max(maintenant);
        self.jetons = (self.jetons + ecoule * self.debit).min(self.capacite);
    }
    pub fn prendre(&mut self, maintenant: u64) -> bool {
        self.remplir(maintenant);
        let assez = self.jetons >= 1.0;
        if assez {
            self.jetons -= 1.0;
        }
        assez
    }
    /// Prend ce qui reste, au plus `voulu`.
    pub fn prendre_au_plus(&mut self, voulu: f64, maintenant: u64) -> f64 {
        self.remplir(maintenant);
        let pris = voulu.min(self.jetons).max(0.0);
        self.jetons -= pris;
        pris
    }
}
