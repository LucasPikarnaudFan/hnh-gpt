// SPDX-License-Identifier: GPL-3.0-or-later
//! L'horloge commune (celle de l'hote) par aller-retour, et un compteur de debit (seau a jetons).

use std::collections::VecDeque;

const MESURES: usize = 64;
/// Au-delà du trajet le plus court, une mesure a attendu dans une file : elle ne dit plus l'heure.
const FILE_MS: f64 = 150.0;
/// Une route durablement plus longue est réapprise après ce temps.
const REAPPRENDRE_MS: u64 = 60_000;
/// Les mesures perdues depuis ce temps disent si la ligne perd des paquets.
const PERTES_MS: u64 = 15_000;
/// Un doute de tant : mesurer plus souvent, pour savoir plus vite.
const DOUTE_MS: f64 = 60.0;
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
    /// Les deux derniers aller-retour, files d'attente comprises.
    recents: VecDeque<(f64, f64)>,
    /// Le départ de la plus récente mesure revenue : les plus vieilles encore en vol sont perdues.
    repondu: u64,
    /// La dernière mesure qui a servi à l'heure.
    saine: u64,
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
    fn plus_court(&self) -> f64 {
        self.mesures.iter().map(|m| m.0 + m.1).fold(f64::MAX, f64::min)
    }
    /// Ce que nos envois attendent avant d'arriver, en plus de leur trajet le plus court : confirmé par deux mesures de suite, puis
    /// d'après la dernière seule. Ni le retard de ce que l'autre nous envoie, ni une heure encore mal apprise ne comptent.
    pub fn attentes(&self, maintenant: u64) -> (f64, f64) {
        let Some(derniere) = self.recents.back().filter(|_| self.recents.len() == 2) else { return (0.0, 0.0) };
        let court = self.plus_court();
        let (aller, retour) = self.mesures.iter().fold((f64::MAX, f64::MAX), |m, x| (m.0.min(x.0), m.1.min(x.1)));
        let revenues = self.recents.iter().map(|m| (m.0 + m.1 - court).min(m.0 - aller).max(0.0));
        // Une mesure sans réponse depuis plus longtemps que la route attend encore : inutile d'attendre qu'elle revienne le dire.
        // Sauf si la ligne en perd : il faut alors autant de silences de plus.
        let en_retour = (derniere.1 - retour).max(0.0);
        let assez = if self.mesures.len() > 8 { 2 } else { 0 };
        let muettes = self.en_vol.iter().filter(|v| v.1 > self.repondu).skip(self.perdues(maintenant)).take(assez);
        let muettes = muettes.map(|v| (maintenant.saturating_sub(v.1) as f64 - court - en_retour).max(0.0));
        let suite: Vec<f64> = revenues.chain(muettes).collect();
        let confirmee = suite.windows(2).map(|p| p[0].min(p[1])).fold(0.0, f64::max);
        (confirmee, suite.iter().skip(1).take(2).copied().fold(0.0, f64::max))
    }
    /// Les mesures récentes qui ne reviendront pas : une plus jeune est déjà rentrée.
    fn perdues(&self, maintenant: u64) -> usize {
        self.en_vol.iter().filter(|v| v.1 <= self.repondu && v.1 + PERTES_MS > maintenant).count()
    }
    /// Cette ligne perd des paquets, ou on ne le sait pas encore.
    pub fn perd(&self, maintenant: u64) -> bool {
        self.mesures.len() <= 8 || self.perdues(maintenant) > 0
    }
    /// Le numero du prochain aller-retour, s'il est l'heure d'en lancer un.
    pub fn lancer(&mut self, maintenant: u64) -> Option<u32> {
        if maintenant < self.prochain && (maintenant + 150 < self.prochain || self.attentes(maintenant).1 <= DOUTE_MS) {
            return None;
        }
        let presse = self.mesures.len() < 8 || self.attentes(maintenant).1 > DOUTE_MS;
        self.prochain = maintenant + if presse { 100 } else { 250 };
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
        self.repondu = self.repondu.max(parti);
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
        self.recents.push_back((aller, retour));
        if self.recents.len() > 2 {
            self.recents.pop_front();
        }
        // Une file ne retient souvent qu'un sens. La moitié de son retard passerait dans l'heure commune, et l'hôte croirait
        // les invités en retard. Garder l'heure apprise avant elle, sauf si la route a changé pour de bon.
        if rtt > self.plus_court() + FILE_MS {
            if maintenant.saturating_sub(self.saine) < REAPPRENDRE_MS {
                return;
            }
            self.mesures.clear();
        }
        self.saine = maintenant;
        self.mesures.push_back((aller, retour));
        if self.mesures.len() > MESURES {
            self.mesures.pop_front();
        }
        // Le trajet le plus court de chaque sens, pris a part : le retard au hasard s'y annule presque.
        let limite = self.plus_court() + FILE_MS;
        let (aller, retour) = self.mesures.iter().filter(|m| m.0 + m.1 <= limite).fold((f64::MAX, f64::MAX), |m, x| (m.0.min(x.0), m.1.min(x.1)));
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
