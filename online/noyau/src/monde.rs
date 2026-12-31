// SPDX-License-Identifier: GPL-3.0-or-later
//! Le monde partage. Un maitre decrit sa foule, l'hote la porte a ceux qui en dependent, eux seuls la montrent.
//! Ici : qui depend de qui, ce qui merite de partir avec le peu d'octets d'une ligne, et la foule lissee chez celui qui regarde.

use std::collections::{BTreeMap, BTreeSet};

use crate::lissage::Tampon;
use crate::message::{Element, TAILLE_DISPARU, TAILLE_IDENTITE, taille_monde};
use crate::{G_VEHICULE, HnhMonde, JOUEURS, MONDE_MAX, SANS_CIBLE, W_BAGARRE, W_MISSION, W_TIRE, W_VISE};

/// On entre dans le monde d'un autre a la premiere distance, on en sort a la seconde : tourner sur la limite ne change rien.
const ENTREE_M: f32 = 150.0;
const SORTIE_M: f32 = 220.0;
/// Entre deux changements de maitre d'une meme place : toute la foule de ce joueur change avec.
const ENTRE_MAITRES_MS: u64 = 3000;
/// Jusqu'ou une entite se montre, en entrant puis en sortant.
const PORTEE_PIETON_M: [f32; 2] = [130.0, 145.0];
const PORTEE_VEHICULE_M: [f32; 2] = [220.0, 240.0];
/// Au plus par joueur qui regarde.
const PAR_JOUEUR: usize = 48;
const CHOISIR_MS: u64 = 200;
/// Sans nouvelle depuis ce temps, une entite n'est plus montree.
pub const OUBLI_MS: u64 = 2500;
/// Ce que la foule prend a une ligne, en octets par seconde, selon son frein. Les joueurs et leurs voitures passent toujours avant.
const BUDGET: [f64; 4] = [5000.0, 2500.0, 1000.0, 0.0];
/// Ce qu'une ligne garde d'octets non depenses, en secondes de budget.
const RESERVE_S: f64 = 0.25;
/// Redire tout le monde une fois par seconde ne prend jamais plus que cette part : le reste est pour qui arrive, court ou se bat.
const PART_DU_TOUR: f64 = 0.6;
/// Une entite dite depuis ce temps repasse devant : chacune au moins une fois par seconde, le temps que sa nouvelle arrive.
const ECHEANCE_MS: u64 = 700;

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

// ---- qui depend de qui

/// Chez l'hote : le maitre de chaque place presente. Un maitre est toujours son propre maitre.
#[derive(Default)]
pub struct Maitres {
    de: [Option<usize>; JOUEURS],
    change: [Option<u64>; JOUEURS],
}

impl Maitres {
    /// `yeux` : ou est chaque joueur qui peut partager son monde ; `None`, il reste seul avec le sien. Vrai : quelqu'un a change.
    pub fn choisir(&mut self, presents: u32, yeux: &[Option<[f32; 3]>; JOUEURS], maintenant: u64) -> bool {
        let avant = self.de;
        for p in 0..JOUEURS {
            if presents & 1 << p == 0 {
                (self.de[p], self.change[p]) = (None, None);
                continue;
            }
            let actuel = avant[p];
            // Celui que suit maintenant son ancien maitre compte comme le sien : deux amis cote a cote changent de monde ensemble.
            let sien = |m: usize| actuel.is_some_and(|a| a == m || a != p && self.de[a] == Some(m));
            let pres = |m: usize| matches!((yeux[p], yeux[m]), (Some(a), Some(b)) if distance(a, b) < if sien(m) { SORTIE_M } else { ENTREE_M });
            let voulu = (0..p).find(|m| self.de[*m] == Some(*m) && pres(*m)).unwrap_or(p);
            if actuel == Some(voulu) {
                continue;
            }
            let perdu = actuel.is_none_or(|a| a != p && (self.de[a] != Some(a) || yeux[p].is_none() || yeux[a].is_none()));
            if perdu || self.change[p].is_none_or(|t| maintenant >= t + ENTRE_MAITRES_MS) {
                self.de[p] = Some(voulu);
                self.change[p] = actuel.map(|_| maintenant);
            }
        }
        self.de != avant
    }

    /// Le maitre de cette place, si ce n'est pas elle-meme.
    pub fn autre(&self, place: usize) -> Option<usize> {
        self.de[place].filter(|m| *m != place)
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
    parti: Option<u64>,
    /// La part de son tour deja gagnee depuis son dernier depart ; a 1, elle peut repartir.
    cumul: f64,
}

#[derive(Default)]
pub struct Suivi {
    maitre: Option<usize>,
    connus: BTreeMap<u16, Connu>,
    credit: f64,
    compte: u64,
    prochain_choix: u64,
    dernier: u64,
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
        (self.maitre, self.prochain_choix) = (maitre, 0);
    }

    /// Rien d'autre ne part en ce moment : la foule seule merite un paquet, mais pas a chaque tour.
    pub fn presse(&self, maintenant: u64) -> bool {
        self.maitre.is_some() && maintenant >= self.dernier + 40
    }

    /// Ce qui part maintenant : `sur` recoit ce qui ne doit pas se perdre, le reste est rendu. `yeux` : ceux qui regarderont.
    pub fn dire(&mut self, foule: &Foule, yeux: &[[f32; 3]], frein: usize, maintenant: u64, sur: &mut Vec<Element>) -> Vec<Element> {
        let Some(maitre) = self.maitre.map(|m| m as u8) else { return Vec::new() };
        let ecoule = maintenant.saturating_sub(self.compte).min(1000) as f64 / 1000.0;
        self.compte = maintenant;
        self.credit = (self.credit + BUDGET[frein] * ecoule).min(BUDGET[frein] * RESERVE_S);
        // La ligne est bouchee : ne rien dire du tout, pas meme les departs. Ce que l'autre sait reste vrai de part et d'autre.
        if BUDGET[frein] == 0.0 || yeux.is_empty() {
            return Vec::new();
        }
        let loin = |e: &HnhMonde| yeux.iter().map(|o| distance(*o, e.pos)).fold(f32::MAX, f32::min);
        if maintenant >= self.prochain_choix {
            self.prochain_choix = maintenant + CHOISIR_MS;
            let gardes = self.choisir(foule, &loin, PAR_JOUEUR * yeux.len(), BUDGET[frein] * PART_DU_TOUR);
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
                c.cumul += frequence(&e, d) * ecoule;
            }
            let g = groupes.entry(tete).or_default();
            g.0 = g.0.max(c.urgence(&qui, &e, d, maintenant));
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
            let repos = e.dans != 0 && pareils(&c.dit, &e) && c.parti.is_some_and(|t| maintenant < t + ECHEANCE_MS - CHOISIR_MS);
            if c.parti.is_some() && (repos || e.temps_ms <= c.dit.temps_ms) {
                continue;
            }
            e.maitre = maitre;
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
    fn choisir(&self, foule: &Foule, loin: &impl Fn(&HnhMonde) -> f32, au_plus: usize, octets_max: f64) -> BTreeSet<u16> {
        let mut groupes: BTreeMap<u16, (f32, f64, Vec<u16>)> = BTreeMap::new();
        let prets = || foule.0.keys().filter_map(|n| foule.entite(*n).map(|(_, e)| (*n, e)));
        for (n, e) in prets().filter(|(_, e)| e.dans == 0) {
            let (d, connu) = (loin(&e), self.connus.contains_key(&n));
            let portee = if e.genre == G_VEHICULE { PORTEE_VEHICULE_M } else { PORTEE_PIETON_M };
            if d < portee[usize::from(connu)] {
                let rang = d * if connu { 0.85 } else { 1.0 } * if se_bat(&e) { 0.5 } else { 1.0 };
                // Aucun jeu ne montre ce qui est d'une mission : cela ne prend la place de personne.
                let rang = if e.drapeaux & W_MISSION == 0 { rang } else { rang + 1000.0 };
                groupes.insert(n, (rang, taille_monde(&e) as f64, vec![n]));
            }
        }
        for (n, e) in prets().filter(|(_, e)| e.dans != 0) {
            // Assis dans une voiture que son maitre ne decrit pas : personne ne saurait ou le mettre.
            if let Some(g) = groupes.get_mut(&e.dans).filter(|_| foule.entite(e.dans).is_some_and(|v| v.0.genre == G_VEHICULE)) {
                g.1 += taille_monde(&e) as f64;
                g.2.push(n);
            }
        }
        let mut ordre: Vec<_> = groupes.into_values().collect();
        ordre.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut gardes, mut octets) = (BTreeSet::new(), 0.0);
        for (_, taille, membres) in ordre {
            if gardes.len() + membres.len() <= au_plus.min(MONDE_MAX) && octets + taille <= octets_max {
                octets += taille;
                gardes.extend(membres);
            }
        }
        gardes
    }
}

impl Connu {
    /// Sous 1, rien ne part. L'echeance passe avant tout : personne n'attend plus d'une seconde.
    fn urgence(&self, qui: &Identite, e: &HnhMonde, distance: f32, maintenant: u64) -> f64 {
        let Some(parti) = self.parti else { return 7.0 - f64::from(distance) / 100.0 };
        let (neuf, depuis) = (e.temps_ms > self.dit.temps_ms, maintenant.saturating_sub(parti));
        if neuf && depuis >= ECHEANCE_MS {
            return 20.0 + depuis as f64 / 1000.0;
        }
        let d = &self.dit;
        let change = (e.drapeaux, e.dans, e.siege, e.cible) != (d.drapeaux, d.dans, d.siege, d.cible) || e.sante.abs_diff(d.sante) >= 20;
        if self.qui != Some(*qui) || neuf && change && depuis >= 50 {
            return 8.0;
        }
        if neuf { self.cumul } else { 0.0 }
    }
}

fn se_bat(e: &HnhMonde) -> bool {
    e.cible != SANS_CIBLE || e.drapeaux & (W_VISE | W_TIRE | W_BAGARRE) != 0
}

/// Combien de fois par seconde la dire : dix de pres, deux de loin, plus souvent si elle va vite ou se bat.
fn frequence(e: &HnhMonde, distance: f32) -> f64 {
    let vite = e.vitesse[0].hypot(e.vitesse[1]);
    let f = 250.0 / distance.max(25.0) + vite / 5.0;
    f64::from(if se_bat(e) { f.max(8.0) } else { f }.clamp(2.0, 10.0))
}

fn immobile(e: &HnhMonde) -> bool {
    e.vitesse.iter().all(|v| v.abs() < 0.1)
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
}

/// Par maitre et numero : pendant un changement de maitre, deux foules se croisent sur la ligne.
#[derive(Default)]
pub struct Copies(BTreeMap<(u8, u16), Copie>);

impl Copies {
    /// Faux : plus d'entites que notre code n'en annonce jamais.
    pub fn identite(&mut self, maitre: u8, numero: u16, qui: Identite, maintenant: u64) -> bool {
        let connue = self.0.get(&(maitre, numero)).is_some_and(|c| c.qui.is_some());
        if !connue && self.0.values().filter(|c| c.qui.is_some()).count() >= MONDE_MAX {
            return false;
        }
        let c = self.0.entry((maitre, numero)).or_insert_with(|| Copie { qui: None, tampon: Tampon::new(), vu: maintenant });
        // Le meme numero pour une autre : rien de l'ancienne ne se melange a la neuve.
        if c.qui.is_some_and(|a| (a.genre, a.modele) != (qui.genre, qui.modele)) {
            c.tampon = Tampon::new();
        }
        c.qui = Some(qui);
        true
    }

    pub fn etat(&mut self, e: HnhMonde, commun: f64, maintenant: u64) {
        let cle = (e.maitre, e.numero);
        if !self.0.contains_key(&cle) && self.0.len() >= 2 * MONDE_MAX {
            return;
        }
        let c = self.0.entry(cle).or_insert_with(|| Copie { qui: None, tampon: Tampon::new(), vu: maintenant });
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
        self.0.retain(|_, c| c.qui.is_some() || c.vu + OUBLI_MS >= maintenant);
    }

    /// La foule de ce maitre a cet instant, les vehicules d'abord : le jeu les pose avant d'y asseoir quelqu'un.
    pub fn lire(&self, maitre: usize, commun: f64, maintenant: u64) -> Vec<HnhMonde> {
        let vue = |((m, numero), c): (&(u8, u16), &Copie)| {
            if usize::from(*m) != maitre || c.vu + OUBLI_MS < maintenant {
                return None;
            }
            let (qui, e) = (c.qui?, c.tampon.afficher(commun)?);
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
