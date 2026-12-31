// SPDX-License-Identifier: GPL-3.0-or-later
//! Le monde partage. Un maitre decrit sa foule, l'hote la porte a ceux qui en dependent, eux seuls la montrent.
//! Ici : qui depend de qui, ce qui merite de partir avec le peu d'octets d'une ligne, et la foule lissee chez celui qui regarde.

use std::collections::{BTreeMap, BTreeSet};

use crate::lissage::{Echantillon, Tampon, W_IMPULSIONS, rue_arretee};
use crate::message::{Element, TAILLE_DISPARU, TAILLE_IDENTITE, taille_monde};
use crate::{G_VEHICULE, HnhMonde, JOUEURS, MONDE_MAX, SANS_CIBLE, W_BAGARRE, W_MISSION, W_TIRE, W_VISE};

/// On entre dans le monde d'un autre a la premiere distance, on en sort a la seconde : tourner sur la limite ne change rien.
const ENTREE_M: f32 = 150.0;
const SORTIE_M: f32 = 220.0;
/// Entre deux changements de maitre d'une meme place : toute la foule de ce joueur change avec. Moins si son maitre s'etait seulement tu.
const ENTRE_MAITRES_MS: u64 = 3000;
const APRES_UN_MUET_MS: u64 = 1000;
/// L'ancien maitre compte encore pendant ce temps : ce qu'il a dit etait deja en route.
pub const MAITRE_D_AVANT_MS: u64 = 1500;
/// Jusqu'ou une entite se montre, en entrant puis en sortant.
const PORTEE_PIETON_M: [f32; 2] = [130.0, 145.0];
const PORTEE_VEHICULE_M: [f32; 2] = [220.0, 240.0];
/// Au plus par joueur qui regarde : une 1.16.0, puis nous.
const PAR_JOUEUR: [usize; 2] = [48, 96];
/// Ce qu'une 1.16.0 accepte de connaitre d'un maitre.
const MONDE_MAX_1160: usize = 96;
const CHOISIR_MS: u64 = 200;
/// Sans nouvelle depuis ce temps, une entite n'est plus montree. Une 1.16.0 oublie apres 2,5 s.
pub const OUBLI_MS: u64 = 6000;
/// Ce que la foule prend a une ligne, en octets par seconde, selon son frein. Les joueurs et leurs voitures passent toujours avant.
pub const BUDGET: [f64; 4] = [14_000.0, 2500.0, 1000.0, 0.0];
/// Sous un frein : au moins cela, meme si les joueurs prennent tout le reste.
pub const BUDGET_MIN: [f64; 4] = [0.0, 1000.0, 800.0, 0.0];
/// Personne ne sait ce qu'un relais laisse passer. On part de ce debit, eprouve en vraie partie ; il monte tant que la ligne suit et que la foule
/// en demande plus. La ligne attend : on retombe, et on ne revient que lentement au debit qui l'a bouchee.
const DEBIT_AU_DEPART: f64 = 5000.0;
const DEBIT_MIN: f64 = 1500.0;
const MONTEE: f64 = 1000.0;
const RETOUR: f64 = 100.0;
/// Des que nos envois attendent autant, bien avant le premier frein, la foule cede : ainsi la file se vide sans que les joueurs ralentissent.
const CEDER_MS: f64 = 45.0;
const ENTRE_CEDER_MS: u64 = 700;
/// Des ralentissements plus rapproches que cela n'en font qu'un.
const MEME_RALENTI_MS: u64 = 3000;
/// Une foule neuve est inutile a moitie dite : ces octets s'ajoutent une fois, etales pour ne pas faire de bosse chez le relais.
const D_AVANCE: f64 = 6000.0;
const D_AVANCE_PAR_S: f64 = 30_000.0;
/// Ce qu'une ligne garde d'octets non depenses, en secondes de budget.
const RESERVE_S: f64 = 0.25;
/// Redire tout le monde une fois par seconde ne prend jamais plus que cette part : le reste est pour qui arrive, court ou se bat.
const PART_DU_TOUR: f64 = 0.6;
/// Une entite dite depuis ce temps repasse devant : chacune au moins une fois par seconde, le temps que sa nouvelle arrive.
const ECHEANCE_MS: u64 = 700;
/// Celle qui ne bouge pas et ne fait rien : redite vite, au cas ou la premiere nouvelle se perd, puis toutes les deux secondes environ. Trois
/// de suite peuvent se perdre avant qu'on l'oublie.
const ECHEANCES_POSEE_MS: [u64; 3] = [300, ECHEANCE_MS, 1800];

pub fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

// ---- qui depend de qui

/// Ou est un joueur qui peut partager son monde, et si son jeu se tait depuis peu (une image longue, le menu pause, une coupure).
#[derive(Clone, Copy)]
pub struct Oeil {
    pub pos: [f32; 3],
    pub muet: bool,
}

/// Chez l'hote : le maitre de chaque place presente. Un maitre est toujours son propre maitre.
pub struct Maitres {
    /// Dans quel ordre les places menent : l'hote, puis les autres, du plus ancien au dernier venu. Qui arrive rejoint la rue, il ne la change pas.
    rangs: [usize; JOUEURS],
    de: [Option<usize>; JOUEURS],
    /// Jusqu'a quand il garde son maitre d'aujourd'hui, sauf s'il le perd.
    tenu: [u64; JOUEURS],
    /// Le maitre d'avant, et quand il a cesse de l'etre.
    avant: [Option<(usize, u64)>; JOUEURS],
}

impl Default for Maitres {
    fn default() -> Self {
        Self { rangs: std::array::from_fn(|p| p), de: [None; JOUEURS], tenu: [0; JOUEURS], avant: [None; JOUEURS] }
    }
}

impl Maitres {
    /// Chez le nouvel hote : la liste que l'ancien avait dite. Ceux qui suivaient un joueur encore la le suivent toujours.
    pub fn reprendre(mot: u16, chef: usize) -> Self {
        let de: [Option<usize>; JOUEURS] = std::array::from_fn(|p| maitre_de(mot, p));
        let suivi = |m: usize| (0..JOUEURS).any(|p| p != m && de[p] == Some(m));
        let mut rangs: [usize; JOUEURS] = std::array::from_fn(|p| p);
        rangs.sort_by_key(|p| (*p != chef, !suivi(*p), *p));
        Self { rangs, de, ..Self::default() }
    }

    /// Celui-ci vient d'arriver : il passe derriere les autres.
    pub fn arrivee(&mut self, place: usize) {
        self.rangs[1..].sort_by_key(|p| *p == place);
    }

    /// `yeux` : `None`, il reste seul avec son monde. Un muet ne mene personne, mais il garde son maitre : il retrouve sa rue telle qu'il
    /// l'a laissee, au lieu de la voir changer deux fois. Vrai : quelqu'un a change.
    pub fn choisir(&mut self, presents: u32, yeux: &[Option<Oeil>; JOUEURS], maintenant: u64) -> bool {
        let (avant, rangs) = (self.de, self.rangs);
        for (rang, p) in rangs.into_iter().enumerate() {
            if presents & 1 << p == 0 {
                (self.de[p], self.tenu[p], self.avant[p]) = (None, 0, None);
                continue;
            }
            let actuel = avant[p];
            // Celui que suit maintenant son ancien maitre compte comme le sien : deux amis cote a cote changent de monde ensemble.
            let sien = |m: usize| actuel.is_some_and(|a| a == m || a != p && self.de[a] == Some(m));
            let mene = |m: usize| yeux[m].filter(|o| !o.muet);
            let pres = |m: usize| match (yeux[p], mene(m)) {
                (Some(a), Some(b)) => (!a.muet || sien(m)) && distance(a.pos, b.pos) < if sien(m) { SORTIE_M } else { ENTREE_M },
                _ => false,
            };
            let voulu = rangs[..rang].iter().copied().find(|m| self.de[*m] == Some(*m) && pres(*m)).unwrap_or(p);
            if actuel == Some(voulu) {
                continue;
            }
            let perdu = actuel.is_none_or(|a| a != p && (self.de[a] != Some(a) || yeux[p].is_none() || mene(a).is_none()));
            if perdu || maintenant >= self.tenu[p] {
                self.de[p] = Some(voulu);
                // Son maitre s'est tu : des qu'il reparle, on y retourne. Trois secondes ne servent qu'a qui passe et repasse la limite.
                let muet = actuel.is_some_and(|a| yeux[a].is_some_and(|o| o.muet));
                self.tenu[p] = if actuel.is_none() { 0 } else { maintenant + if muet { APRES_UN_MUET_MS } else { ENTRE_MAITRES_MS } };
                self.avant[p] = actuel.map(|a| (a, maintenant));
            }
        }
        self.de != avant
    }

    /// Le maitre de cette place, si ce n'est pas elle-meme.
    pub fn autre(&self, place: usize) -> Option<usize> {
        self.de[place].filter(|m| *m != place)
    }

    /// Le maitre que cette place vient de quitter.
    pub fn d_avant(&self, place: usize, maintenant: u64) -> Option<usize> {
        self.avant[place].filter(|(_, quand)| maintenant < quand + MAITRE_D_AVANT_MS).map(|a| a.0)
    }

    /// Quatre bits par place ; 15 : personne.
    pub fn mot(&self) -> u16 {
        (0..JOUEURS).fold(0, |mot, p| mot | (self.de[p].unwrap_or(15) as u16) << (4 * p))
    }
}

/// Le maitre d'une place dans ce mot ; `None` : pas connu.
pub fn maitre_de(mot: u16, place: usize) -> Option<usize> {
    Some(usize::from(mot >> (4 * place) & 15)).filter(|m| *m < JOUEURS)
}

// ---- la foule d'un maitre, chez celui qui la porte

/// Ce qui ne change presque jamais d'une entite : dit une fois, par le canal sur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Identite {
    pub genre: u8,
    pub modele: u64,
    pub arme: u32,
    pub habit: u32,
}

struct Entite {
    qui: Option<Identite>,
    etat: Option<HnhMonde>,
    /// La derniere fois qu'elle a ete decrite, meme sans rien de neuf.
    vu: u64,
    /// Combien de listes de suite sans elle.
    absences: u8,
}

/// Le dernier etat de chacun, date a l'heure commune.
#[derive(Default)]
pub struct Foule(BTreeMap<u16, Entite>);

impl Foule {
    fn fiche(&mut self, numero: u16, vu: u64) -> &mut Entite {
        self.0.entry(numero).or_insert(Entite { qui: None, etat: None, vu, absences: 0 })
    }

    /// Mon jeu : toute sa liste, deja verifiee et datee. Deux listes de suite sans une entite, et elle n'existe plus.
    pub fn poser(&mut self, liste: &[HnhMonde], commun: u32, maintenant: u64) {
        self.0.values_mut().for_each(|f| f.absences += 1);
        for e in liste {
            let f = self.fiche(e.numero, maintenant);
            (f.vu, f.absences) = (maintenant, 0);
            f.qui = Some(Identite { genre: e.genre, modele: e.modele, arme: e.arme, habit: e.habit });
            match &mut f.etat {
                // Le jeu ne l'a pas relue. Immobile ou assise, elle est toujours la : sans date neuve, elle s'effacerait chez les autres.
                Some(d) if e.temps_ms <= d.temps_ms => {
                    if (d.dans != 0 || immobile(d)) && commun > d.temps_ms + CHOISIR_MS as u32 {
                        d.temps_ms = commun;
                    }
                }
                etat => *etat = Some(*e),
            }
        }
        self.0.retain(|_, f| f.absences < 2);
    }

    /// L'hote : un invite dit ce qu'est une entite. Faux : il en annonce plus qu'un maitre n'en a le droit.
    pub fn identite(&mut self, numero: u16, qui: Identite, maintenant: u64) -> bool {
        let connue = self.0.get(&numero).is_some_and(|f| f.qui.is_some());
        if !connue && self.0.values().filter(|f| f.qui.is_some()).count() >= MONDE_MAX {
            return false;
        }
        self.fiche(numero, maintenant).qui = Some(qui);
        true
    }

    pub fn etat(&mut self, e: HnhMonde, maintenant: u64) {
        // Un etat peut doubler son identite. Il l'attend, mais la file d'attente a une fin.
        if !self.0.contains_key(&e.numero) && self.0.len() >= 2 * MONDE_MAX {
            return;
        }
        let f = self.fiche(e.numero, maintenant);
        if f.etat.is_none_or(|d| e.temps_ms > d.temps_ms) {
            (f.etat, f.vu) = (Some(e), maintenant);
        }
    }

    pub fn disparu(&mut self, numero: u16) {
        if numero == 0 { self.0.clear() } else { self.0.remove(&numero); }
    }

    /// Une identite reste tant que son maitre ne l'a pas retiree : il croit qu'on la sait encore, et ne la redirait pas.
    pub fn purger(&mut self, maintenant: u64) {
        self.0.values_mut().filter(|f| f.vu + OUBLI_MS < maintenant).for_each(|f| f.etat = None);
        self.0.retain(|_, f| f.qui.is_some() || f.etat.is_some());
    }

    /// Une entite prete a partir : on sait ce qu'elle est et ou elle est.
    fn entite(&self, numero: u16) -> Option<(Identite, HnhMonde)> {
        let f = self.0.get(&numero)?;
        let (qui, mut e) = (f.qui?, f.etat?);
        if (qui.genre == G_VEHICULE) != (e.genre == G_VEHICULE) {
            return None;
        }
        e.genre = qui.genre;
        Some((qui, e))
    }
}

// ---- ce qui part vers une place

/// Ce que cette place sait d'une entite. `qui` est le miroir de sa table : le canal sur ne perd rien et garde l'ordre.
#[derive(Clone, Copy, Default)]
struct Connu {
    qui: Option<Identite>,
    dit: HnhMonde,
    /// L'etat dit avant : avec lui, on devine ce que l'autre bout devine en ce moment.
    dit_avant: Option<HnhMonde>,
    parti: Option<u64>,
    /// Combien de fois de suite cet etat pose a deja ete dit.
    fois: usize,
    /// La part de son tour deja gagnee depuis son dernier depart ; a 1, elle peut repartir.
    cumul: f64,
}

/// La ligne vers cette place, et ce qu'il y a au bout.
#[derive(Clone, Copy)]
pub struct Ligne {
    pub frein: usize,
    /// Sous un frein, ce que les joueurs laissent, en octets par seconde.
    pub reste: f64,
    /// Il a la 1.16.1 : une foule plus grande, et rien a redire de ce qui ne bouge pas.
    pub grande: bool,
    /// Cette foule vient d'un autre joueur : elle a deja attendu son tour chez lui, elle ne l'attend pas deux fois.
    pub relais: bool,
}

pub struct Suivi {
    maitre: Option<usize>,
    connus: BTreeMap<u16, Connu>,
    credit: f64,
    /// Le debit du moment, jusqu'ou il peut monter, et ce qui reste de l'avance d'une foule neuve.
    debit: f64,
    plafond: f64,
    avance: f64,
    /// Le debit et le plafond d'avant le dernier ralentissement.
    avant_frein: (f64, f64),
    freinait: bool,
    cede: Option<u64>,
    compte: u64,
    prochain_choix: u64,
    dernier: u64,
}

impl Default for Suivi {
    fn default() -> Self {
        let (debit, plafond) = (DEBIT_AU_DEPART, BUDGET[0]);
        Self { maitre: None, connus: BTreeMap::new(), credit: 0.0, debit, plafond, avance: 0.0, avant_frein: (debit, plafond), freinait: false, cede: None, compte: 0, prochain_choix: 0, dernier: 0 }
    }
}

impl Suivi {
    /// Cette place regarde maintenant la foule de ce maitre, ou plus aucune. L'ancienne s'en va d'un mot.
    pub fn suivre(&mut self, maitre: Option<usize>, sur: &mut Vec<Element>) {
        if self.maitre == maitre {
            return;
        }
        if let Some(m) = self.maitre && self.connus.values().any(|c| c.qui.is_some()) {
            sur.push(Element::Disparu { maitre: m as u8, numero: 0 });
        }
        self.connus.clear();
        self.avance = if maitre.is_some() { D_AVANCE } else { 0.0 };
        (self.maitre, self.prochain_choix) = (maitre, 0);
    }

    /// Ce frein ne venait pas de la ligne : elle porte toujours ce qu'elle portait.
    pub fn pardonner(&mut self) {
        if self.freinait || self.cede.is_some() {
            (self.debit, self.plafond) = self.avant_frein;
            (self.freinait, self.cede) = (false, None);
        }
    }

    /// Ce que nos envois attendent en ce moment sur la ligne, sans frein : la foule prend moins tant que la file dure.
    pub fn ceder(&mut self, attente: f64, maintenant: u64) {
        let depuis = self.cede.map_or(u64::MAX, |t| maintenant.saturating_sub(t));
        if attente > CEDER_MS && depuis >= ENTRE_CEDER_MS && self.maitre.is_some() {
            if depuis > MEME_RALENTI_MS { self.avant_frein = (self.debit, self.plafond); }
            self.plafond = (self.debit * 0.85).max(DEBIT_MIN);
            self.debit = (self.debit * 0.7).max(DEBIT_MIN);
            self.cede = Some(maintenant);
        } else if depuis != u64::MAX && depuis > MEME_RALENTI_MS {
            self.cede = None;
        }
    }

    pub fn actif(&self) -> bool {
        self.maitre.is_some()
    }

    /// Rien d'autre ne part en ce moment : la foule seule merite un paquet, mais pas a chaque tour.
    pub fn presse(&self, maintenant: u64) -> bool {
        self.maitre.is_some() && maintenant >= self.dernier + if self.avance > 0.0 { 15 } else { 40 }
    }

    /// Ce que la foule peut prendre cette fois, d'apres ce que la ligne a supporte jusqu'ici.
    fn gagner(&mut self, frein: usize, reste: f64, ecoule: f64) -> f64 {
        if frein > 0 && !self.freinait {
            if self.cede.is_none() { self.avant_frein = (self.debit, self.plafond); }
            self.plafond = (self.debit * 0.7).max(DEBIT_MIN);
            self.debit = self.plafond.min(DEBIT_AU_DEPART);
        } else if frein == 0 {
            self.plafond = (self.plafond + RETOUR * ecoule).min(BUDGET[0]);
            // Il reste de quoi dire : la foule n'en demande pas plus.
            if self.credit < self.debit * RESERVE_S / 2.0 {
                self.debit = (self.debit + MONTEE * ecoule).min(self.plafond);
            }
        }
        self.freinait = frein > 0;
        let budget = if frein == 0 { self.debit } else { reste };
        self.credit = (self.credit + budget * ecoule).min(budget * RESERVE_S);
        if frein == 0 && self.credit < D_AVANCE_PAR_S * ecoule {
            let avance = self.avance.min(D_AVANCE_PAR_S * ecoule);
            self.avance -= avance;
            self.credit += avance;
        }
        // Une petite foule n'en a pas besoin : ce qui n'a pas servi en trois secondes ne servira plus.
        self.avance = (self.avance - D_AVANCE / 3.0 * ecoule).max(0.0);
        budget
    }

    /// Ce qui part maintenant : `sur` recoit ce qui ne doit pas se perdre, le reste est rendu. `yeux` : ceux qui regarderont.
    pub fn dire(&mut self, foule: &Foule, yeux: &[[f32; 3]], ligne: Ligne, maintenant: u64, sur: &mut Vec<Element>) -> Vec<Element> {
        let Some(maitre) = self.maitre.map(|m| m as u8) else { return Vec::new() };
        let ecoule = maintenant.saturating_sub(self.compte).min(1000) as f64 / 1000.0;
        self.compte = maintenant;
        let budget = self.gagner(ligne.frein, ligne.reste, ecoule);
        // La ligne est bouchee : ne rien dire du tout, pas meme les departs. Ce que l'autre sait reste vrai de part et d'autre.
        if budget == 0.0 || yeux.is_empty() {
            return Vec::new();
        }
        let loin = |e: &HnhMonde| yeux.iter().map(|o| distance(*o, e.pos)).fold(f32::MAX, f32::min);
        if maintenant >= self.prochain_choix {
            // Une foule neuve arrive par morceaux : ne pas faire attendre les derniers.
            self.prochain_choix = maintenant + if self.avance > 0.0 { CHOISIR_MS / 4 } else { CHOISIR_MS };
            let au_plus = (PAR_JOUEUR[usize::from(ligne.grande)] * yeux.len()).min(if ligne.grande { MONDE_MAX } else { MONDE_MAX_1160 });
            let gardes = self.choisir(foule, &loin, au_plus, budget * PART_DU_TOUR, ligne.grande);
            let mut partis = 0;
            self.connus.retain(|n, c| {
                let garde = gardes.contains(n);
                if !garde && c.qui.is_some() {
                    sur.push(Element::Disparu { maitre, numero: *n });
                    partis += TAILLE_DISPARU;
                }
                garde
            });
            self.credit -= partis as f64;
            gardes.into_iter().for_each(|n| _ = self.connus.entry(n).or_default());
        }

        // Une voiture et ses occupants partent ensemble : la plus pressee des nouvelles du groupe decide pour tous.
        let mut groupes: BTreeMap<u16, (f64, Vec<u16>)> = BTreeMap::new();
        for (n, c) in &mut self.connus {
            let Some((qui, e)) = foule.entite(*n) else { continue };
            let tete = if e.dans == 0 { *n } else { e.dans };
            let Some((_, ou)) = foule.entite(tete) else { continue };
            let d = loin(&ou);
            if !pareils(&c.dit, &e) {
                c.cumul += frequence(&e, d, c.surprise(&e, d)) * ecoule;
            }
            let g = groupes.entry(tete).or_default();
            g.0 = g.0.max(c.urgence(&qui, &e, d, ligne, maintenant));
            if e.dans == 0 { g.1.insert(0, *n) } else { g.1.push(*n) }
        }
        let mut ordre: Vec<_> = groupes.into_values().filter(|g| g.0 >= 1.0).collect();
        ordre.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut partent = Vec::new();
        for n in ordre.into_iter().flat_map(|g| g.1) {
            if self.credit <= 0.0 {
                break;
            }
            let (Some(c), Some((qui, mut e))) = (self.connus.get_mut(&n), foule.entite(n)) else { continue };
            if c.qui != Some(qui) {
                sur.push(Element::Identite { maitre, numero: n, qui });
                self.credit -= TAILLE_IDENTITE as f64;
                c.qui = Some(qui);
            }
            // L'occupant qui n'a rien de neuf laisse sa place : sa voiture le porte.
            let repos = e.dans != 0 && pareils(&c.dit, &e) && c.parti.is_some_and(|t| maintenant < t + c.echeance(&e, ligne.grande).saturating_sub(CHOISIR_MS));
            if c.parti.is_some() && (repos || e.temps_ms <= c.dit.temps_ms) {
                continue;
            }
            e.maitre = maitre;
            c.fois = if c.parti.is_some() && pareils(&c.dit, &e) { c.fois + 1 } else { 0 };
            c.dit_avant = c.parti.map(|_| c.dit);
            (c.dit, c.parti, c.cumul) = (e, Some(maintenant), 0.0);
            self.credit -= taille_monde(&e) as f64;
            partent.push(Element::Monde(e));
        }
        if !partent.is_empty() {
            self.dernier = maintenant;
        }
        partent
    }

    /// Les plus proches d'abord, un vehicule avec tous ses occupants ou pas du tout. Qui est deja montre y reste un peu plus facilement.
    fn choisir(&self, foule: &Foule, loin: &impl Fn(&HnhMonde) -> f32, au_plus: usize, octets_max: f64, grande: bool) -> BTreeSet<u16> {
        // Ce que coute une entite par seconde, dite au plus lentement.
        let cout = |e: &HnhMonde| taille_monde(e) as f64 * if grande && calme(e) { 0.5 } else { 1.0 };
        let mut groupes: BTreeMap<u16, (f32, f64, Vec<u16>)> = BTreeMap::new();
        let prets = || foule.0.keys().filter_map(|n| foule.entite(*n).map(|(_, e)| (*n, e)));
        for (n, e) in prets().filter(|(_, e)| e.dans == 0) {
            let (d, connu) = (loin(&e), self.connus.contains_key(&n));
            let portee = if e.genre == G_VEHICULE { PORTEE_VEHICULE_M } else { PORTEE_PIETON_M };
            if d < portee[usize::from(connu)] {
                let rang = d * if connu { 0.85 } else { 1.0 } * if se_bat(&e) { 0.5 } else { 1.0 };
                // Aucun jeu ne montre ce qui est d'une mission : cela ne prend la place de personne.
                let rang = if e.drapeaux & W_MISSION == 0 { rang } else { rang + 1000.0 };
                groupes.insert(n, (rang, cout(&e), vec![n]));
            }
        }
        for (n, e) in prets().filter(|(_, e)| e.dans != 0) {
            // Assis dans une voiture que son maitre ne decrit pas : personne ne saurait ou le mettre.
            if let Some(g) = groupes.get_mut(&e.dans).filter(|_| foule.entite(e.dans).is_some_and(|v| v.0.genre == G_VEHICULE)) {
                g.1 += cout(&e);
                g.2.push(n);
            }
        }
        let mut ordre: Vec<_> = groupes.into_values().collect();
        ordre.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut gardes, mut octets) = (BTreeSet::new(), 0.0);
        for (_, taille, membres) in ordre {
            if gardes.len() + membres.len() <= au_plus && octets + taille <= octets_max {
                octets += taille;
                gardes.extend(membres);
            }
        }
        gardes
    }
}

impl Connu {
    /// Sous 1, rien ne part. L'echeance passe avant tout : personne n'attend plus d'une seconde.
    fn urgence(&self, qui: &Identite, e: &HnhMonde, distance: f32, ligne: Ligne, maintenant: u64) -> f64 {
        let Some(parti) = self.parti else { return 7.0 - f64::from(distance) / 100.0 };
        let (neuf, depuis) = (e.temps_ms > self.dit.temps_ms, maintenant.saturating_sub(parti));
        if neuf && depuis >= self.echeance(e, ligne.grande) {
            return 20.0 + depuis as f64 / 1000.0;
        }
        let d = &self.dit;
        let change = (e.drapeaux, e.dans, e.siege, e.cible) != (d.drapeaux, d.dans, d.siege, d.cible) || e.sante.abs_diff(d.sante) >= 20;
        if self.qui != Some(*qui) || neuf && change && depuis >= 50 {
            return 8.0;
        }
        if !neuf || depuis < 50 {
            return 0.0;
        }
        // La-bas, on la devine a cote de la ou elle est : la corriger avant de redire celles qu'on devine bien.
        let surprise = self.surprise(e, distance);
        if surprise > 1.0 {
            return 2.0 + f64::from(surprise).min(4.0);
        }
        if ligne.relais && self.cumul >= 0.5 { 1.0 + self.cumul } else { self.cumul }
    }

    fn echeance(&self, e: &HnhMonde, grande: bool) -> u64 {
        if grande && calme(e) && pareils(&self.dit, e) { ECHEANCES_POSEE_MS[self.fois.min(2)] } else { ECHEANCE_MS }
    }

    /// De combien se trompe celui qui la devine la-bas depuis le dernier etat dit, dans les trois dixiemes de seconde qui viennent.
    /// Au-dessus de 1, cela se voit.
    fn surprise(&self, e: &HnhMonde, eloignee: f32) -> f32 {
        if self.parti.is_none() || e.dans != 0 || self.dit.dans != 0 || e.temps_ms <= self.dit.temps_ms {
            return 0.0;
        }
        let secondes = (e.temps_ms - self.dit.temps_ms) as f32 / 1000.0;
        let la = self.dit.prolonge_depuis(self.dit_avant.as_ref(), secondes, false);
        let erreur = distance(la.pos, e.pos) + 0.3 * distance(la.vitesse, e.vitesse);
        let permis = if e.genre == G_VEHICULE { 0.3 + eloignee / 200.0 } else { 0.2 + eloignee / 400.0 };
        erreur / permis
    }
}

fn se_bat(e: &HnhMonde) -> bool {
    e.cible != SANS_CIBLE || e.drapeaux & (W_VISE | W_TIRE | W_BAGARRE) != 0
}

/// Combien de fois par seconde la dire : dix de pres, deux ou trois de loin, plus souvent si elle va vite ou se bat. Celle qu'on devine sans se
/// tromper laisse une partie de ses tours aux autres.
fn frequence(e: &HnhMonde, distance: f32, surprise: f32) -> f64 {
    let vite = e.vitesse[0].hypot(e.vitesse[1]);
    let f = 250.0 / distance.max(25.0) + vite / 5.0;
    let f = if se_bat(e) { f.max(8.0) } else { f * (0.7 + 0.3 * surprise).min(1.0) };
    f64::from(f.clamp(2.5, 10.0))
}

fn immobile(e: &HnhMonde) -> bool {
    e.vitesse.iter().all(|v| v.abs() < 0.1)
}

/// Rien de ce qu'elle fait ne s'arreterait faute de nouvelle.
fn calme(e: &HnhMonde) -> bool {
    !se_bat(e) && e.drapeaux & W_IMPULSIONS == 0 && (e.dans != 0 || immobile(e))
}

/// Rien a redire entre ces deux etats : elle n'a pas bouge. Assise, c'est sa voiture qui bouge.
fn pareils(a: &HnhMonde, b: &HnhMonde) -> bool {
    let angle = |x: f32, y: f32| ((x - y + 540.0).rem_euclid(360.0) - 180.0).abs();
    let meme_place = || {
        immobile(a) && immobile(b) && distance(a.pos, b.pos) < 0.05 && angle(a.cap, b.cap) < 3.0
            && angle(a.tangage, b.tangage).max(angle(a.roulis, b.roulis)) < 2.0
    };
    (a.drapeaux, a.dans, a.siege, a.cible) == (b.drapeaux, b.dans, b.siege, b.cible) && (a.dans != 0 || meme_place())
}

// ---- la foule montree ici

struct Copie {
    qui: Option<Identite>,
    tampon: Tampon<HnhMonde>,
    vu: u64,
    /// Cette identite vient de l'hote d'avant : le neuf la redira, ou elle ne vaut plus rien.
    a_redire: bool,
}

impl Copie {
    fn neuve(vu: u64) -> Self {
        Self { qui: None, tampon: Tampon::new(), vu, a_redire: false }
    }
}

/// Par maitre et numero : pendant un changement de maitre, deux foules se croisent sur la ligne.
#[derive(Default)]
pub struct Copies(BTreeMap<(u8, u16), Copie>);

impl Copies {
    /// Faux : plus d'entites que notre code n'en annonce jamais.
    pub fn identite(&mut self, maitre: u8, numero: u16, qui: Identite, maintenant: u64) -> bool {
        let connue = self.0.get(&(maitre, numero)).is_some_and(|c| c.qui.is_some());
        if !connue && self.0.values().filter(|c| c.qui.is_some() && !c.a_redire).count() >= MONDE_MAX {
            return false;
        }
        let c = self.0.entry((maitre, numero)).or_insert_with(|| Copie::neuve(maintenant));
        // Le meme numero pour une autre : rien de l'ancienne ne se melange a la neuve.
        if c.qui.is_some_and(|a| (a.genre, a.modele) != (qui.genre, qui.modele)) {
            c.tampon = Tampon::new();
        }
        (c.qui, c.a_redire) = (Some(qui), false);
        true
    }

    /// L'hote a change : le neuf redira qui est chacune. Celles dont il ne parle plus s'en vont comme les autres.
    pub fn a_redire(&mut self) {
        self.0.values_mut().for_each(|c| c.a_redire = true);
    }

    pub fn etat(&mut self, e: HnhMonde, commun: f64, maintenant: u64) {
        let cle = (e.maitre, e.numero);
        if !self.0.contains_key(&cle) && self.0.len() >= 2 * MONDE_MAX {
            return;
        }
        let c = self.0.entry(cle).or_insert_with(|| Copie::neuve(maintenant));
        // Revenue apres une absence : elle ne glisse pas depuis l'endroit ou on l'avait perdue.
        if c.vu + OUBLI_MS < maintenant {
            c.tampon = Tampon::new();
        }
        if c.tampon.ajouter(e.temps_ms, e, commun) {
            c.vu = maintenant;
        }
    }

    pub fn disparu(&mut self, maitre: u8, numero: u16) {
        if numero == 0 { self.0.retain(|c, _| c.0 != maitre) } else { self.0.remove(&(maitre, numero)); }
    }

    pub fn glisser(&mut self, ecoule: f64) {
        self.0.values_mut().for_each(|c| c.tampon.glisser(ecoule));
    }

    /// Un etat dont l'identite n'est jamais venue. L'identite, elle, reste : l'hote ne la redira pas.
    pub fn purger(&mut self, maintenant: u64) {
        self.0.retain(|_, c| c.qui.is_some() && !c.a_redire || c.vu + OUBLI_MS >= maintenant);
    }

    /// La foule de ce maitre a cet instant, les vehicules d'abord : le jeu les pose avant d'y asseoir quelqu'un. `silence` : depuis quand le maitre
    /// lui-meme n'a plus rien dit.
    pub fn lire(&self, maitre: usize, commun: f64, silence: f64, maintenant: u64) -> Vec<HnhMonde> {
        let (perdu, allure) = rue_arretee(silence);
        let vue = |((m, numero), c): (&(u8, u16), &Copie)| {
            if usize::from(*m) != maitre || c.vu + OUBLI_MS < maintenant {
                return None;
            }
            let (qui, mut e) = (c.qui?, c.tampon.afficher(commun - perdu)?);
            if allure < 1.0 {
                (e.temps_ms, e.vitesse) = (e.temps_ms.saturating_add(perdu as u32), e.vitesse.map(|v| v * allure));
                if allure <= 0.0 { e.drapeaux &= !W_IMPULSIONS; }
            }
            ((qui.genre == G_VEHICULE) == (e.genre == G_VEHICULE))
                .then_some(HnhMonde { numero: *numero, maitre: *m, genre: qui.genre, modele: qui.modele, arme: qui.arme, habit: qui.habit, ..e })
        };
        let (mut foule, reste): (Vec<_>, Vec<_>) = self.0.iter().filter_map(vue).partition(|e| e.genre == G_VEHICULE);
        let autos: BTreeMap<u16, HnhMonde> = foule.iter().map(|v| (v.numero, *v)).collect();
        for mut e in reste {
            if e.dans != 0 {
                let Some(v) = autos.get(&e.dans) else { continue };
                (e.temps_ms, e.pos, e.vitesse, e.cap) = (v.temps_ms, v.pos, v.vitesse, v.cap);
            }
            foule.push(e);
        }
        foule
    }
}
