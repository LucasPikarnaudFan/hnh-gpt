// SPDX-License-Identifier: GPL-3.0-or-later
//! Chez l'hote : ce qu'un invite dit de lui est-il possible ? Logique pure : les etats, et l'heure de l'hote, viennent de l'appelant.
//! D'abord la version de l'hote l'emporte, en silence : une position impossible n'est ni montree aux autres ni comptee dans une mission, tant
//! que le trajet n'a pas pu se faire. Si cela se repete, un avertissement, et l'hote decide. Rien ici ne fait sortir quelqu'un.
//! Tout est regle pour ne pas se tromper sur un joueur honnete : ce qui n'est que suspect passe.
#![forbid(unsafe_code)]

use hnh_contrat::JoueurId;
use std::collections::{BTreeMap, VecDeque};

/// Metres par seconde que rien ne depasse dans le jeu, avion et chute compris, avec une marge.
const VITE: f32 = 170.0;
/// A pied, quand son jeu ne dit pas aller plus vite : porte par un bateau, un train, un camion.
const A_PIED: f32 = 45.0;
/// Le trajet qu'une ligne capricieuse peut rendre d'un coup : tant de secondes, et tant de metres.
const AVANCE_S: f32 = 1.5;
const MARGE_M: f32 = 15.0;
/// Pas un mot depuis ce temps : ligne coupee, ou jeu qui charge. Ce qu'il a fait entre-temps ne se sait pas.
const SILENCE_MS: u64 = 1_500;
/// Au retour, un etat d'avant la coupure peut arriver le premier, avec celui d'apres : le temps passe compte encore un instant.
const RETOUR_MS: u64 = 1_000;
/// Au-dela, sa position est crue quoi qu'il en soit : mieux vaut un tricheur vu qu'un ami fige.
const TENIR_MS: u64 = 30_000;
/// Un deplacement que l'hote connait (depart, reprise d'une mission) peut suivre de tant.
const VOULU_MS: u64 = 20_000;
/// Celui que l'hote amene : son jeu essaie douze secondes, attend le sol huit de plus, et le ramene d'ou il vient s'il n'y en a pas.
const AMENE_MS: u64 = 25_000;
/// Une raison que seul son jeu dit (mort, mission de l'histoire, autre heros, menu Pause) vaut tant, et tant de fois par fenetre.
const RAISON_MS: u64 = 12_000;
const RAISONS: usize = 20;
/// Un simple silence excuse bien moins souvent : se teleporter fait aussi charger le jeu.
const SILENCES: usize = 3;
/// Mort depuis moins longtemps, personne n'est encore emmene ailleurs.
const MORT_MS: u64 = 1_000;

/// Un avertissement apres tant d'ecarts, espaces, dans cette fenetre ; puis plus rien pendant un moment.
const REPETE: usize = 3;
const FENETRE_MS: u64 = 600_000;
const ESPACE_MS: u64 = 5_000;
const REDIT_MS: u64 = 300_000;

/// Trois vies recues, en cinq secondes au moins, sans qu'un seul etat montre une blessure.
const SANS_MAL: f32 = 3_000.0;
const SANS_MAL_MS: u64 = 5_000;
const BLESSURE: u32 = 20;
/// De retour a la vie, son jeu refuse les coups pendant trois secondes.
const REPIT_MS: u64 = 5_000;
/// Plus loin, son jeu peut refuser le coup (6 m et 350 m chez lui).
const PORTEE_COUP_M: f32 = 5.0;
const PORTEE_TIR_M: f32 = 300.0;

/// Au plus tant de joueurs suivis : ceux que l'hote a fait entrer.
const JOUEURS: usize = 64;

/// Les drapeaux de `HnhEtat` lus ici.
pub const VIVANT: u32 = 1;
pub const EN_MISSION: u32 = 1 << 14;
pub const PAUSE: u32 = 1 << 15;

/// Un etat recu d'un invite. `assis` vient de la table des sieges de l'hote ; le reste, c'est son jeu qui le dit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vu {
    pub temps_ms: u32,
    pub drapeaux: u32,
    pub pos: [f32; 3],
    pub vitesse: [f32; 3],
    pub modele: u64,
    pub sante: u16,
    pub armure: u16,
    pub assis: bool,
}

/// Un degat que l'hote vient de porter a sa victime. `distance` : entre celui qui frappe, d'apres son message, et elle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coup {
    pub suite: u32,
    pub de_pres: bool,
    pub force: f32,
    pub distance: f32,
}

/// Ce que l'hote fait lui-meme a un joueur, et qui de loin ressemble a une triche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Geste {
    /// Il l'amene ailleurs.
    Amener,
    /// Il lui rend sa vie ou son gilet : la blessure d'avant peut ne s'etre jamais vue.
    Soigner,
    /// Plus rien ne le blesse, ou de nouveau.
    Proteger(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Deplacement,
    Vie,
}

/// Pour l'hote seul.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Avis {
    pub qui: JoueurId,
    pub genre: Genre,
    pub fois: usize,
}

impl Avis {
    pub fn texte(&self, nom: &str) -> String {
        let quoi = match self.genre {
            Genre::Deplacement => format!("{nom} change de place d'une façon impossible ({} fois en dix minutes).", self.fois),
            Genre::Vie => format!("{nom} reçoit des coups et n'est jamais blessé ({} fois en dix minutes).", self.fois),
        };
        format!("{quoi} C'est toi qui décides : le faire sortir, ou laisser.")
    }
}

#[derive(Default)]
struct Suivi {
    /// La derniere position crue, et quand. Rien : la prochaine est crue.
    ici: Option<([f32; 3], u64)>,
    /// Metres d'avance.
    credit: f32,
    /// Le dernier etat recu, cru ou non.
    dernier: Option<(Vu, u64)>,
    /// Revenu d'un silence depuis peu, jusque-la.
    retour: u64,
    mort: Option<u64>,
    /// Changer de place d'un coup a une raison jusque-la.
    raison: u64,
    raisons: VecDeque<u64>,
    silences: VecDeque<u64>,
    /// Sa position est tenue : cet ecart-la est deja compte.
    tenu: bool,
    ecarts: VecDeque<u64>,
    dit: Option<u64>,
    /// Ce qu'il a recu depuis `depuis`, et sa vie la plus haute depuis.
    recu: f32,
    depuis: u64,
    haute: u32,
    repit: u64,
    /// L'hote l'amene : changer de place est voulu jusque-la.
    amene: u64,
    /// L'hote le rend invincible en ce moment.
    protege: bool,
    /// Le dernier coup de chacun : un numero deja vu ne compte pas.
    suites: BTreeMap<JoueurId, u32>,
}

/// Une fois de plus dans la fenetre, si `max` n'est pas atteint.
fn encore(l: &mut VecDeque<u64>, max: usize, ms: u64) -> bool {
    l.retain(|t| ms < t + FENETRE_MS);
    let oui = l.len() < max;
    if oui {
        l.push_back(ms);
    }
    oui
}

fn norme(v: [f32; 3]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn ecart(a: [f32; 3], b: [f32; 3]) -> f32 {
    norme([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

impl Suivi {
    /// La position qui fait foi, et si c'est un nouvel ecart.
    fn situer(&mut self, v: &Vu, ms: u64, voulu: bool) -> ([f32; 3], bool) {
        let Some((avant, vu)) = self.dernier else {
            self.croire(v, ms);
            return (v.pos, false);
        };
        let Some((ici, quand)) = self.ici else {
            self.croire(v, ms);
            return (v.pos, false);
        };
        if ms.saturating_sub(vu) >= SILENCE_MS {
            self.retour = ms + RETOUR_MS;
        }
        let silence = ms < self.retour;
        if (avant.drapeaux ^ v.drapeaux) & (EN_MISSION | PAUSE) != 0 || avant.modele != v.modele {
            self.raison = ms + RAISON_MS;
        }
        match self.mort {
            None if v.drapeaux & VIVANT == 0 => self.mort = Some(ms),
            Some(t) if ms >= t + MORT_MS => {
                self.raison = ms + RAISON_MS;
                self.mort = self.mort.filter(|_| v.drapeaux & VIVANT == 0);
            }
            _ => self.mort = self.mort.filter(|_| v.drapeaux & VIVANT == 0),
        }
        let dite = norme(avant.vitesse).max(norme(v.vitesse));
        let vite = if v.assis || avant.assis || silence { VITE } else { (1.5 * dite + 15.0).clamp(A_PIED, VITE) };
        let ecoule = ms.saturating_sub(quand);
        let avance = if silence { f32::MAX } else { vite * AVANCE_S + MARGE_M };
        let credit = self.credit.min(avance) + vite * ecoule as f32 / 1000.0;
        let trajet = ecart(v.pos, ici);
        if trajet <= credit {
            (self.ici, self.credit, self.tenu) = (Some((v.pos, ms)), credit - trajet, false);
            return (v.pos, false);
        }
        let excuse = voulu || ms < self.raison && encore(&mut self.raisons, RAISONS, ms) || silence && encore(&mut self.silences, SILENCES, ms);
        if excuse || ecoule >= TENIR_MS {
            self.croire(v, ms);
            return (v.pos, false);
        }
        (ici, !std::mem::replace(&mut self.tenu, true))
    }

    fn croire(&mut self, v: &Vu, ms: u64) {
        (self.ici, self.credit, self.tenu) = (Some((v.pos, ms)), VITE * AVANCE_S + MARGE_M, false);
    }

    /// Vrai : trois vies de coups, et pas une egratignure.
    fn sans_mal(&mut self, v: &Vu, ms: u64) -> bool {
        let total = u32::from(v.sante) + u32::from(v.armure);
        if v.drapeaux & VIVANT == 0 {
            self.repit = ms + REPIT_MS;
        }
        let muet = self.dernier.is_none_or(|(_, vu)| ms.saturating_sub(vu) >= 1_000);
        // Blesse, mort, absent, invincible par l'hote, ou dans une scene qui le protege : on repart de zero.
        if muet || self.protege || ms < self.repit || v.drapeaux & (EN_MISSION | PAUSE) != 0 || total + BLESSURE <= self.haute {
            (self.recu, self.haute) = (0.0, total);
            return false;
        }
        self.haute = self.haute.max(total);
        let oui = self.recu >= SANS_MAL && ms >= self.depuis + SANS_MAL_MS;
        if oui {
            self.recu = 0.0;
        }
        oui
    }

    /// Un ecart de plus. Rend le compte quand il faut le dire a l'hote.
    fn compter(&mut self, ms: u64) -> Option<usize> {
        if self.ecarts.back().is_some_and(|t| ms < t + ESPACE_MS) {
            return None;
        }
        encore(&mut self.ecarts, usize::MAX, ms);
        let fois = self.ecarts.len();
        if fois < REPETE || self.dit.is_some_and(|t| ms < t + REDIT_MS) {
            return None;
        }
        self.dit = Some(ms);
        self.ecarts.clear();
        Some(fois)
    }
}

/// Tous les invites d'une partie, chez son hote.
pub struct Garde {
    permis: fn(&JoueurId) -> bool,
    joueurs: BTreeMap<JoueurId, Suivi>,
    voulu: u64,
    avis: Vec<Avis>,
}

impl Garde {
    /// `permis` : ceux qui gardent leurs mods ne sont pas juges, quel que soit l'hote.
    pub fn nouvelle(permis: fn(&JoueurId) -> bool) -> Self {
        Self { permis, joueurs: BTreeMap::new(), voulu: 0, avis: Vec::new() }
    }

    /// Chaque etat recu, dans l'ordre ou il arrive. Rend la position qui fait foi chez l'hote.
    pub fn etat(&mut self, qui: &JoueurId, v: &Vu, ms: u64) -> [f32; 3] {
        if (self.permis)(qui) {
            return v.pos;
        }
        self.faire_place(qui);
        let s = self.joueurs.entry(*qui).or_default();
        let voulu = ms < self.voulu.max(s.amene);
        // Un etat en retard, ou redit, ou qui n'est nulle part : il ne juge personne. Il garde sa place s'il est sur le chemin.
        if s.dernier.is_some_and(|(d, _)| v.temps_ms <= d.temps_ms) || !v.pos.iter().all(|x| x.is_finite()) {
            return match s.ici {
                Some((p, _)) if !(ecart(v.pos, p) <= VITE + MARGE_M) => p,
                _ => v.pos,
            };
        }
        let sans_mal = s.sans_mal(v, ms);
        let (ici, saut) = s.situer(v, ms, voulu);
        s.dernier = Some((*v, ms));
        for (oui, genre) in [(saut, Genre::Deplacement), (sans_mal, Genre::Vie)] {
            if oui && let Some(fois) = s.compter(ms) {
                self.avis.push(Avis { qui: *qui, genre, fois });
            }
        }
        ici
    }

    /// L'hote porte un coup de `de` a `vers`, et la partie permet de se blesser. Seuls comptent ceux que son jeu doit accepter : sinon
    /// un tireur ferait accuser quelqu'un avec de faux coups.
    pub fn coup(&mut self, de: &JoueurId, vers: &JoueurId, c: &Coup, ms: u64) {
        let Some(s) = self.joueurs.get_mut(vers).filter(|s| ms >= s.repit) else { return };
        let portee = if c.de_pres { PORTEE_COUP_M } else { PORTEE_TIR_M };
        let vieux = s.suites.get(de).is_some_and(|n| c.suite <= *n);
        if vieux || c.suite == 0 || !(c.force > 0.0 && c.distance <= portee) || s.suites.len() >= JOUEURS {
            return;
        }
        s.suites.insert(*de, c.suite);
        if s.recu == 0.0 {
            s.depuis = ms;
        }
        s.recu += c.force.min(1_000.0);
    }

    /// La partie elle-meme va deplacer les joueurs : depart ou reprise d'une mission.
    pub fn deplacement_voulu(&mut self, ms: u64) {
        self.voulu = ms + VOULU_MS;
    }

    /// L'hote agit sur ce joueur-la : ce qui lui arrive ensuite ne l'accuse pas. Les autres restent juges comme avant.
    pub fn geste(&mut self, qui: &JoueurId, g: Geste, ms: u64) {
        self.faire_place(qui);
        let s = self.joueurs.entry(*qui).or_default();
        match g {
            Geste::Amener => return s.amene = ms + AMENE_MS,
            Geste::Proteger(oui) if oui == s.protege => return,
            Geste::Proteger(oui) => s.protege = oui,
            Geste::Soigner => {}
        }
        // Son jeu ne l'apprend qu'un instant apres : les coups de cet instant-la ne comptent pas.
        s.repit = s.repit.max(ms + REPIT_MS);
    }

    /// Ce que l'hote doit savoir, une fois.
    pub fn avis(&mut self) -> Vec<Avis> {
        std::mem::take(&mut self.avis)
    }

    fn faire_place(&mut self, qui: &JoueurId) {
        if self.joueurs.len() >= JOUEURS && !self.joueurs.contains_key(qui) {
            let vieux = self.joueurs.iter().min_by_key(|(_, s)| s.dernier.map_or(0, |(_, t)| t)).map(|(q, _)| *q);
            if let Some(q) = vieux {
                self.joueurs.remove(&q);
            }
        }
    }
}
