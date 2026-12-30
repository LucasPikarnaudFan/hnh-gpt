// SPDX-License-Identifier: GPL-3.0-or-later
//! Passants, circulation et police : qui simule, qui recoit, et les numeros. Des fonctions pures ; le temps vient de l'appelant.
//! La premiere version du jeu ne partage pas encore les passants : rien n'appelle ceci.
use crate::Cle;
use hnh_contrat::Refus;
use std::collections::{BTreeMap, VecDeque};

pub type Pos = [f32; 3];

/// Delai minimal entre deux passages d'un proprietaire present a un autre.
pub const ENTRE_PASSAGES_MS: u64 = 2000;
/// Sans reponse de l'ancien proprietaire, le nouveau commence quand meme.
pub const LACHER_MS: u64 = 500;
/// En-tetes comptes par paquet (noyau et UDP).
const ENTETE: u32 = 36;
const PAQUET: u32 = 1100;

/// Un joueur relie. Les absents ne sont pas dans la liste.
#[derive(Clone, Copy, Debug)]
pub struct Joueur {
    pub place: u8,
    pub pos: Pos,
    /// Direction de la camera.
    pub regard: Pos,
}

fn distance(a: Pos, b: Pos) -> f32 {
    let d: f32 = (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum::<f32>().sqrt();
    if d.is_finite() { d } else { f32::MAX }
}

/// Decide par l'hote seul. `tour` change a chaque passage : un message d'un ancien tour est jete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Possession {
    Tient { qui: u8, tour: u16, depuis_ms: u64 },
    /// L'ancien doit lacher ; personne ne simule en attendant.
    Passe { de: u8, vers: u8, tour: u16, depuis_ms: u64 },
}

impl Possession {
    pub fn simulateur(self) -> Option<u8> {
        match self {
            Self::Tient { qui, .. } => Some(qui),
            Self::Passe { .. } => None,
        }
    }

    pub fn accepte(self, de: u8, tour_recu: u16) -> bool {
        matches!(self, Self::Tient { qui, tour, .. } if qui == de && tour == tour_recu)
    }
}

/// Le proprietaire est le conducteur, sinon l'hote. A appeler a chaque battement de l'hote ; `presents` : les places reliees.
/// `lache` : l'ancien a confirme qu'il ne simule plus. Un depart ne retire jamais l'objet : un autre le reprend aussitot.
pub fn proprietaire(avant: Possession, conducteur: Option<u8>, presents: &[u8], hote: u8, ms: u64, lache: bool) -> Possession {
    let voulu = conducteur.filter(|c| presents.contains(c)).unwrap_or(hote);
    match avant {
        Possession::Tient { qui, tour, depuis_ms } => {
            if !presents.contains(&qui) {
                Possession::Tient { qui: voulu, tour: tour.wrapping_add(1), depuis_ms: ms }
            } else if voulu == qui || ms.saturating_sub(depuis_ms) < ENTRE_PASSAGES_MS {
                avant
            } else {
                Possession::Passe { de: qui, vers: voulu, tour: tour.wrapping_add(1), depuis_ms: ms }
            }
        }
        Possession::Passe { de, vers, tour, depuis_ms } => {
            if lache || !presents.contains(&de) || ms.saturating_sub(depuis_ms) >= LACHER_MS {
                let qui = if presents.contains(&vers) { vers } else { voulu };
                Possession::Tient { qui, tour, depuis_ms: ms }
            } else if !presents.contains(&vers) {
                // Celui qui devait prendre est parti : l'ancien garde, avec un tour neuf.
                Possession::Tient { qui: de, tour: tour.wrapping_add(1), depuis_ms: ms }
            } else {
                avant
            }
        }
    }
}

/// Un passant ou une voiture, tel que l'hote le connait.
#[derive(Clone, Copy, Debug)]
pub struct Objet {
    pub numero: u32,
    pub pos: Pos,
    /// Taille de son element dans le message.
    pub octets: u16,
    /// Frappe, en fuite, qui poursuit : suivi comme s'il etait tout pres.
    pub urgent: bool,
}

/// La periode voulue pour cet objet vu par ce joueur.
pub fn periode_ms(joueur: &Joueur, objet: &Objet) -> u64 {
    let d = distance(joueur.pos, objet.pos);
    if objet.urgent || d < 25.0 {
        return 50;
    }
    let p = if d < 75.0 { 100 } else if d < 200.0 { 250 } else if d < 500.0 { 1000 } else { 2000 };
    let devant: f32 = (0..3).map(|i| (objet.pos[i] - joueur.pos[i]) * joueur.regard[i]).sum();
    if devant < 0.0 { p * 2 } else { p }
}

/// Ce qu'un joueur a deja recu. Un par joueur, chez l'hote.
#[derive(Default)]
pub struct Interet {
    vus: BTreeMap<u32, u64>,
    credit: u32,
    avant_ms: Option<u64>,
}

impl Interet {
    /// Les numeros a envoyer maintenant, dans le budget. Le retard d'un objet grandit tant qu'il attend : il finit toujours par passer.
    pub fn choisir(&mut self, joueur: &Joueur, objets: &[Objet], octets_par_s: u32, ms: u64) -> Vec<u32> {
        let ecoule = self.avant_ms.map_or(100, |a| ms.saturating_sub(a).min(1000));
        self.avant_ms = Some(ms);
        let plafond = (octets_par_s / 10).max(PAQUET + ENTETE);
        self.credit = self.credit.saturating_add((u64::from(octets_par_s) * ecoule / 1000) as u32).min(plafond);
        let mut vus = BTreeMap::new();
        let mut dus = Vec::new();
        for o in objets {
            let score = match self.vus.get(&o.numero) {
                Some(&t) => {
                    vus.insert(o.numero, t);
                    ms.saturating_sub(t) * 1000 / periode_ms(joueur, o)
                }
                // Jamais envoye : comme huit periodes de retard.
                None => 8000,
            };
            if score >= 1000 {
                dus.push((score, distance(joueur.pos, o.pos), o));
            }
        }
        dus.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)).then(a.2.numero.cmp(&b.2.numero)));
        let (mut choisis, mut place) = (Vec::new(), 0);
        for (_, _, o) in dus {
            let taille = u32::from(o.octets);
            let entete = if taille > place { ENTETE } else { 0 };
            // On s'arrete au premier qui ne tient pas : un petit ne passe pas devant un gros qui attend.
            if taille + entete > self.credit {
                break;
            }
            self.credit -= taille + entete;
            place = if entete > 0 { PAQUET.saturating_sub(taille) } else { place - taille };
            vus.insert(o.numero, ms);
            choisis.push(o.numero);
        }
        self.vus = vus;
        choisis
    }
}

pub const VIVANTS_MAX: usize = 512;
pub const PAR_JOUEUR_MAX: usize = 128;
const DEMANDES_MAX: usize = 4096;

/// Les numeros des passants et des voitures, donnes par l'hote. Un numero ne ressert jamais.
#[derive(Default)]
pub struct Apparitions {
    dernier: u32,
    /// numero, demandeur, emplacement.
    vivants: BTreeMap<u32, (u8, Option<Cle>)>,
    demandes: BTreeMap<(u8, u32), u32>,
    ordre: VecDeque<(u8, u32)>,
}

impl Apparitions {
    /// `demande` : tiree par le demandeur, la meme au renvoi. `emplacement` : le meme passant vu par deux joueurs n'a qu'un numero.
    /// Rend le numero, et vrai s'il est neuf.
    pub fn demander(&mut self, place: u8, demande: u32, emplacement: Option<Cle>) -> Result<(u32, bool), Refus> {
        let plein = || Refus::nouveau("apparition.plein", "Trop de monde à la fois.");
        if let Some(&n) = self.demandes.get(&(place, demande)) {
            return if self.vivants.contains_key(&n) { Ok((n, false)) } else { Err(Refus::nouveau("apparition.finie", "Celui-ci a déjà disparu.")) };
        }
        if let Some((&n, _)) = emplacement.and_then(|c| self.vivants.iter().find(|(_, v)| v.1 == Some(c))) {
            self.retenir((place, demande), n);
            return Ok((n, false));
        }
        if self.vivants.len() >= VIVANTS_MAX || self.vivants.values().filter(|v| v.0 == place).count() >= PAR_JOUEUR_MAX {
            return Err(plein());
        }
        let n = self.dernier.checked_add(1).ok_or_else(plein)?;
        self.dernier = n;
        self.vivants.insert(n, (place, emplacement));
        self.retenir((place, demande), n);
        Ok((n, true))
    }

    /// Seulement quand le jeu de l'hote dit qu'il n'existe plus. Le depart d'un joueur ne retire rien.
    pub fn retirer(&mut self, numero: u32) -> bool {
        self.vivants.remove(&numero).is_some()
    }

    fn retenir(&mut self, d: (u8, u32), n: u32) {
        self.demandes.insert(d, n);
        self.ordre.push_back(d);
        if self.ordre.len() > DEMANDES_MAX
            && let Some(v) = self.ordre.pop_front() {
            self.demandes.remove(&v);
        }
    }
}
