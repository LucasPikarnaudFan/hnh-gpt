// SPDX-License-Identifier: GPL-3.0-or-later
//! Le chemin sur, imite : dans l'ordre et sans perte tant que la liaison tient ; une perte le retarde (renvoi), une coupure longue le casse.
use crate::hasard::Hasard;
use std::collections::BTreeMap;

/// Un sens bouche depuis ce temps : la liaison est declaree morte.
pub const LIAISON_MORTE_MS: u64 = 10_000;
/// En-tetes d'un envoi (IP, UDP, QUIC), estimation.
pub const EN_TETES: u64 = 60;

#[derive(Clone, Copy, Debug)]
pub struct Profil {
    pub aller_retour_ms: u64,
    pub gigue_ms: u64,
    pub perte_pct: u64,
    /// Ce qu'un relais ajoute a chaque trajet ; 0 : en direct.
    pub relais_ms: u64,
}

#[derive(Clone, Default)]
struct Sens {
    bouche: Option<u64>,
    /// Pas de depassement : rien n'arrive avant ce qui est parti avant.
    dernier: u64,
    retenus: Vec<Vec<u8>>,
    octets: u64,
}

pub struct Colis {
    pub quand: u64,
    pub de: usize,
    pub vers: usize,
    pub octets: Vec<u8>,
}

pub struct Reseau {
    n: usize,
    pub profil: Profil,
    hasard: Hasard,
    sens: Vec<Sens>,
    liees: Vec<bool>,
    file: BTreeMap<(u64, u64), Colis>,
    numero: u64,
}

impl Reseau {
    pub fn nouveau(n: usize, profil: Profil, graine: u64) -> Self {
        Self { n, profil, hasard: Hasard::nouveau(graine), sens: vec![Sens::default(); n * n], liees: vec![false; n * n], file: BTreeMap::new(), numero: 0 }
    }

    pub fn liee(&self, a: usize, b: usize) -> bool {
        self.liees[a * self.n + b]
    }

    /// Quand le dernier envoi de `a` vers `b` arrive.
    pub fn dernier(&self, a: usize, b: usize) -> u64 {
        self.sens[a * self.n + b].dernier
    }

    /// Octets partis de `a`, renvois compris.
    pub fn envoyes(&self, a: usize) -> u64 {
        (0..self.n).map(|b| self.sens[a * self.n + b].octets).sum()
    }

    pub fn recus(&self, b: usize) -> u64 {
        (0..self.n).map(|a| self.sens[a * self.n + b].octets).sum()
    }

    pub fn envoyer(&mut self, de: usize, vers: usize, octets: Vec<u8>, ms: u64) {
        if de == vers || !self.liee(de, vers) {
            return;
        }
        let i = de * self.n + vers;
        if self.sens[i].bouche.is_some() {
            self.sens[i].retenus.push(octets);
        } else {
            self.planifier(de, vers, octets, ms);
        }
    }

    fn planifier(&mut self, de: usize, vers: usize, octets: Vec<u8>, ms: u64) {
        let (i, p) = (de * self.n + vers, self.profil);
        let mut t = ms + p.aller_retour_ms / 2 + p.relais_ms + self.hasard.moins_de(p.gigue_ms + 1);
        let poids = octets.len() as u64 + EN_TETES;
        self.sens[i].octets += poids;
        for _ in 0..8 {
            if !self.hasard.chance(p.perte_pct) {
                break;
            }
            t += (2 * p.aller_retour_ms).max(200);
            self.sens[i].octets += poids;
        }
        t = t.max(self.sens[i].dernier);
        self.sens[i].dernier = t;
        self.numero += 1;
        self.file.insert((t, self.numero), Colis { quand: t, de, vers, octets });
    }

    /// Le prochain colis arrive au plus tard a `ms`.
    pub fn suivant(&mut self, ms: u64) -> Option<Colis> {
        let cle = *self.file.keys().next().filter(|c| c.0 <= ms)?;
        self.file.remove(&cle)
    }

    /// Coupure d'un seul cote : ce qui va de `de` a `vers` attend.
    pub fn boucher(&mut self, de: usize, vers: usize, ms: u64) {
        let i = de * self.n + vers;
        if self.liee(de, vers) && self.sens[i].bouche.is_none() {
            self.sens[i].bouche = Some(ms);
        }
    }

    /// Coupure nette : tout ce qui etait en route est perdu. Vrai si la liaison existait.
    pub fn couper(&mut self, a: usize, b: usize) -> bool {
        if !self.liee(a, b) {
            return false;
        }
        for i in [a * self.n + b, b * self.n + a] {
            self.liees[i] = false;
            self.sens[i].bouche = None;
            self.sens[i].retenus.clear();
        }
        self.file.retain(|_, c| !(c.de == a && c.vers == b || c.de == b && c.vers == a));
        true
    }

    /// Fin de la panne. Vrai si la liaison est a refaire (il faut le dire aux deux).
    pub fn retablir(&mut self, a: usize, b: usize, ms: u64) -> bool {
        if a == b {
            return false;
        }
        let neuve = !self.liee(a, b);
        for (de, vers) in [(a, b), (b, a)] {
            let i = de * self.n + vers;
            self.liees[i] = true;
            self.sens[i].bouche = None;
            for o in std::mem::take(&mut self.sens[i].retenus) {
                self.planifier(de, vers, o, ms);
            }
        }
        neuve
    }

    /// Les liaisons mortes d'avoir trop attendu.
    pub fn mortes(&mut self, ms: u64) -> Vec<(usize, usize)> {
        let mut m = Vec::new();
        for a in 0..self.n {
            for b in 0..self.n {
                let trop = self.sens[a * self.n + b].bouche.is_some_and(|d| ms.saturating_sub(d) >= LIAISON_MORTE_MS);
                if trop && self.couper(a, b) {
                    m.push((a, b));
                }
            }
        }
        m
    }
}
