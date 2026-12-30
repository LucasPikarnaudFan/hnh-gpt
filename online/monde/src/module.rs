// SPDX-License-Identifier: GPL-3.0-or-later
//! Le module « monde ». Seul ce qui differe du monde neuf est garde, et c'est borne.
//!
//! Ce qu'un joueur demande (`k`), avec la place de la chose (`modele`, `x`, `y`, `z`) : `porte{etat}`, `prendre`, `casser`. L'hote seul : `remettre`,
//! `unique{oui}`, `delai{modele, secondes}`, `vider` (tous les objets reviennent), `recherche{cible, niveau}` ; un gerant : `heure`, `meteo`.
//! Ce qui en sort : `porte`, `pris{casse, secondes, place}`, `revenu`, `unique`, `delai`, `vide`, `recherche`, `heure`, `meteo`.
//!
//! Oubli quand c'est plein : la plus vieille porte fermee, puis la plus vieille porte ouverte. Chaque joueur a sa part d'objets ordinaires ; au bout,
//! c'est un des siens qui revient, jamais celui d'un autre : personne ne peut remplir le monde. Une porte verrouillee et un objet dit unique par l'hote
//! ne s'oublient jamais.
use hnh_contrat::{Contexte, Fait, JoueurId, Module, Participant, Refus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::{BTreeMap, BTreeSet}};

pub const PORTES_MAX: usize = 512;
pub const OBJETS_MAX: usize = 1024;
/// Les objets que l'hote declare uniques.
pub const UNIQUES_MAX: usize = 256;
/// Les objets ordinaires qu'un joueur peut tenir hors du monde. A quatre, tout tient sans que personne n'oublie rien pour un autre.
pub const PART_MAX: usize = (OBJETS_MAX - UNIQUES_MAX) / 4;
/// Modeles d'objets qui reviennent.
pub const DELAIS_MAX: usize = 64;
/// 20 km, en quarts de metre.
const LOIN: i64 = 80_000;
const DELAI_MAX_S: u32 = 86_400;
const RETOURS_PAR_BATTEMENT: usize = 32;

/// Une porte ou un objet du decor : son modele et sa place de depart au quart de metre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cle {
    pub modele: u32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Cle {
    /// Depuis la position en metres. Rien pour une position impossible.
    pub fn de(modele: u32, pos: [f32; 3]) -> Option<Self> {
        let q = |v: f32| {
            let q = (f64::from(v) * 4.0).round();
            (q.is_finite() && q.abs() <= LOIN as f64).then_some(q as i32)
        };
        Some(Self { modele, x: q(pos[0])?, y: q(pos[1])?, z: q(pos[2])? })
    }

    fn valide(self) -> bool {
        [self.x, self.y, self.z].iter().all(|&v| i64::from(v).abs() <= LOIN)
    }

    fn fait(self, mut o: Value) -> Value {
        o["modele"] = self.modele.into();
        o["x"] = self.x.into();
        o["y"] = self.y.into();
        o["z"] = self.z.into();
        o
    }
}

/// L'ordre compte : on oublie d'abord les fermees, puis les ouvertes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Porte {
    Fermee,
    Ouverte,
    Verrouillee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Objet {
    casse: bool,
    /// 0 : ne revient pas.
    secondes: u32,
    /// Qui l'a pris.
    place: u8,
    seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegleRecherche {
    /// La cible est la place d'un joueur.
    ParJoueur,
    /// La cible est un numero de groupe (0 a 15), donne par l'hote.
    ParGroupe,
}

#[derive(Default)]
struct Etat {
    portes: BTreeMap<Cle, (Porte, u64)>,
    objets: BTreeMap<Cle, Objet>,
    uniques: BTreeSet<Cle>,
    delais: BTreeMap<u32, u32>,
    recherche: BTreeMap<u8, u8>,
    heure: Option<u16>,
    meteo: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ecrit {
    portes: Vec<(u32, i32, i32, i32, Porte, u64)>,
    objets: Vec<(u32, i32, i32, i32, bool, u32, u8, u64)>,
    #[serde(default)]
    uniques: Vec<(u32, i32, i32, i32)>,
    delais: Vec<(u32, u32)>,
    recherche: Vec<(u8, u8)>,
    heure: Option<u16>,
    meteo: Option<u32>,
}

pub struct ModuleMonde {
    /// Ce PC. `juger` ne tourne que chez l'hote : un demandeur egal a `moi` est donc l'hote.
    moi: JoueurId,
    regle: RegleRecherche,
    etat: Etat,
    /// Chez l'hote seul, hors de l'etat commun : quand chaque objet revient (seq de la prise, heure d'ici).
    /// Un nouvel hote relance le delai en entier : les horloges de deux PC ne se comparent pas.
    retours: RefCell<BTreeMap<Cle, (u64, u64)>>,
}

fn faux() -> Refus {
    Refus::nouveau("monde.faux", "Demande incomprise.")
}

fn entier(o: &Value, c: &str, max: u64) -> Result<u64, Refus> {
    o.get(c).and_then(Value::as_u64).filter(|&v| v <= max).ok_or_else(faux)
}

fn cle(o: &Value) -> Result<Cle, Refus> {
    let q = |c: &str| o.get(c).and_then(Value::as_i64).filter(|v| (-LOIN..=LOIN).contains(v)).map(|v| v as i32).ok_or_else(faux);
    Ok(Cle { modele: entier(o, "modele", u32::MAX.into())? as u32, x: q("x")?, y: q("y")?, z: q("z")? })
}

fn oui(o: &Value) -> Result<bool, Refus> {
    o.get("oui").and_then(Value::as_bool).ok_or_else(faux)
}

fn porte(o: &Value) -> Result<Porte, Refus> {
    o.get("etat").and_then(|v| Porte::deserialize(v).ok()).ok_or_else(faux)
}

impl ModuleMonde {
    pub fn nouveau(moi: JoueurId, regle: RegleRecherche) -> Self {
        Self { moi, regle, etat: Etat::default(), retours: RefCell::default() }
    }

    fn hote(&self, de: &Participant) -> Result<(), Refus> {
        if de.id == self.moi { Ok(()) } else { Err(Refus::nouveau("monde.droit", "Seul l'hôte peut faire cela.")) }
    }

    fn gerant(&self, de: &Participant) -> Result<(), Refus> {
        if de.role.droits().gerer { Ok(()) } else { self.hote(de) }
    }

    /// La porte a oublier pour faire de la place.
    fn porte_a_oublier(&self) -> Option<Cle> {
        self.etat.portes.iter().filter(|(_, p)| p.0 != Porte::Verrouillee).min_by_key(|(_, p)| **p).map(|(c, _)| *c)
    }

    /// L'objet qui revient pour que ce joueur en prenne un autre. Sa part est pleine : un des siens. Tout est plein : un de n'importe qui.
    /// D'abord ceux qui reviendraient de toute facon, puis le plus vieux. Il y en a toujours un : les uniques n'ont pas toute la place.
    fn objet_a_oublier(&self, c: Cle, place: u8) -> Option<Cle> {
        let e = &self.etat;
        let vieux = |a_lui: bool| {
            let l = e.objets.iter().filter(|(c, o)| !e.uniques.contains(c) && (!a_lui || o.place == place));
            l.min_by_key(|(_, o)| (o.secondes == 0, o.seq)).map(|(c, _)| *c)
        };
        let siens = e.objets.iter().filter(|(c, o)| o.place == place && !e.uniques.contains(c)).count();
        if siens >= PART_MAX && !e.uniques.contains(&c) {
            vieux(true)
        } else if e.objets.len() >= OBJETS_MAX {
            vieux(false)
        } else {
            None
        }
    }

    fn plein() -> Refus {
        Refus::nouveau("monde.plein", "Trop de choses ont changé dans le monde.")
    }
}

impl Module for ModuleMonde {
    fn nom(&self) -> &str {
        "monde"
    }

    fn version(&self) -> u32 {
        1
    }

    fn juger(&self, ctx: &Contexte, de: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        let k = quoi.get("k").and_then(Value::as_str).ok_or_else(faux)?;
        let e = &self.etat;
        ctx.agir(de)?;
        Ok(match k {
            // La demande dit l'etat voulu, pas « bascule » : deux poussees au meme instant ne font qu'un changement.
            "porte" => {
                let (c, voulu) = (cle(quoi)?, porte(quoi)?);
                let la = e.portes.get(&c).map(|p| p.0);
                if voulu == Porte::Verrouillee || la == Some(Porte::Verrouillee) {
                    self.hote(de).map_err(|_| Refus::nouveau("porte.verrouillee", "Cette porte est verrouillée."))?;
                }
                if la == Some(voulu) {
                    return Ok(Vec::new());
                }
                if la.is_none() && e.portes.len() >= PORTES_MAX && self.porte_a_oublier().is_none() {
                    return Err(Self::plein());
                }
                vec![c.fait(json!({"k": "porte", "etat": voulu}))]
            }
            "prendre" | "casser" => {
                let c = cle(quoi)?;
                if e.objets.contains_key(&c) {
                    return Err(Refus::nouveau("objet.pris", "Quelqu'un l'a déjà pris."));
                }
                let secondes = e.delais.get(&c.modele).copied().unwrap_or(0);
                // Celui qu'on oublie revient dans le jeu de chacun, dans le meme lot.
                let revient = self.objet_a_oublier(c, de.place).map(|v| v.fait(json!({"k": "revenu"})));
                revient.into_iter().chain([c.fait(json!({"k": "pris", "casse": k == "casser", "secondes": secondes, "place": de.place}))]).collect()
            }
            "remettre" => {
                self.hote(de)?;
                let c = cle(quoi)?;
                if e.objets.contains_key(&c) { vec![c.fait(json!({"k": "revenu"}))] } else { Vec::new() }
            }
            "vider" => {
                self.hote(de)?;
                if e.objets.is_empty() { Vec::new() } else { vec![json!({"k": "vide"})] }
            }
            "unique" => {
                self.hote(de)?;
                let (c, oui) = (cle(quoi)?, oui(quoi)?);
                if e.uniques.contains(&c) == oui {
                    return Ok(Vec::new());
                }
                if oui && e.uniques.len() >= UNIQUES_MAX {
                    return Err(Self::plein());
                }
                vec![c.fait(json!({"k": "unique", "oui": oui}))]
            }
            "delai" => {
                self.hote(de)?;
                let m = entier(quoi, "modele", u32::MAX.into())? as u32;
                let s = entier(quoi, "secondes", DELAI_MAX_S.into())?;
                if s > 0 && e.delais.len() >= DELAIS_MAX && !e.delais.contains_key(&m) {
                    return Err(Self::plein());
                }
                vec![json!({"k": "delai", "modele": m, "secondes": s})]
            }
            "recherche" => {
                self.hote(de)?;
                let cible = entier(quoi, "cible", 15)? as u8;
                let niveau = entier(quoi, "niveau", 5)? as u8;
                if niveau > 0 && self.regle == RegleRecherche::ParJoueur && !ctx.participants.iter().any(|p| p.place == cible) {
                    return Err(Refus::nouveau("joueur.inconnu", "Ce joueur n'est pas dans la partie."));
                }
                if e.recherche.get(&cible).copied().unwrap_or(0) == niveau {
                    return Ok(Vec::new());
                }
                vec![json!({"k": "recherche", "cible": cible, "niveau": niveau})]
            }
            "heure" => {
                self.gerant(de)?;
                vec![json!({"k": "heure", "minutes": entier(quoi, "minutes", 1439)?})]
            }
            "meteo" => {
                self.gerant(de)?;
                vec![json!({"k": "meteo", "type": entier(quoi, "type", u32::MAX.into())?})]
            }
            _ => return Err(faux()),
        })
    }

    fn battre(&self, ctx: &Contexte) -> Vec<Value> {
        let mut faits = Vec::new();
        let mut retours = self.retours.borrow_mut();
        retours.retain(|c, v| self.etat.objets.get(c).is_some_and(|o| o.seq == v.0));
        for (c, o) in self.etat.objets.iter().filter(|(_, o)| o.secondes > 0) {
            let du = retours.entry(*c).or_insert((o.seq, ctx.maintenant_ms.saturating_add(u64::from(o.secondes) * 1000))).1;
            if ctx.maintenant_ms >= du && faits.len() < RETOURS_PAR_BATTEMENT {
                faits.push(c.fait(json!({"k": "revenu"})));
            }
        }
        // Un joueur retire de la partie n'est plus recherche : sa place peut servir a un autre. Un absent reste recherche.
        if self.regle == RegleRecherche::ParJoueur {
            let la = |c: u8| ctx.participants.iter().any(|p| p.place == c);
            faits.extend(self.etat.recherche.keys().filter(|&&c| !la(c)).map(|c| json!({"k": "recherche", "cible": c, "niveau": 0})));
        }
        faits
    }

    fn appliquer(&mut self, fait: &Fait) -> Result<(), Refus> {
        let q = &fait.quoi;
        match q.get("k").and_then(Value::as_str).ok_or_else(faux)? {
            "porte" => {
                let (c, p) = (cle(q)?, porte(q)?);
                if !self.etat.portes.contains_key(&c) && self.etat.portes.len() >= PORTES_MAX {
                    let v = self.porte_a_oublier().ok_or_else(Self::plein)?;
                    self.etat.portes.remove(&v);
                }
                self.etat.portes.insert(c, (p, fait.seq));
            }
            "pris" => {
                let c = cle(q)?;
                let casse = q.get("casse").and_then(Value::as_bool).ok_or_else(faux)?;
                let secondes = entier(q, "secondes", DELAI_MAX_S.into())? as u32;
                let place = entier(q, "place", u8::MAX.into())? as u8;
                if !self.etat.objets.contains_key(&c) && let Some(v) = self.objet_a_oublier(c, place) {
                    self.etat.objets.remove(&v);
                }
                self.etat.objets.insert(c, Objet { casse, secondes, place, seq: fait.seq });
            }
            "vide" => self.etat.objets.clear(),
            "unique" => {
                let c = cle(q)?;
                if !oui(q)? {
                    self.etat.uniques.remove(&c);
                } else if self.etat.uniques.contains(&c) || self.etat.uniques.len() < UNIQUES_MAX {
                    self.etat.uniques.insert(c);
                } else {
                    return Err(Self::plein());
                }
            }
            "revenu" => {
                self.etat.objets.remove(&cle(q)?);
            }
            "delai" => {
                let m = entier(q, "modele", u32::MAX.into())? as u32;
                match entier(q, "secondes", DELAI_MAX_S.into())? as u32 {
                    0 => self.etat.delais.remove(&m),
                    s => self.etat.delais.insert(m, s),
                };
            }
            "recherche" => {
                let cible = entier(q, "cible", 15)? as u8;
                match entier(q, "niveau", 5)? as u8 {
                    0 => self.etat.recherche.remove(&cible),
                    n => self.etat.recherche.insert(cible, n),
                };
            }
            "heure" => self.etat.heure = Some(entier(q, "minutes", 1439)? as u16),
            "meteo" => self.etat.meteo = Some(entier(q, "type", u32::MAX.into())? as u32),
            _ => return Err(faux()),
        }
        Ok(())
    }

    fn instantane(&self) -> Value {
        let e = &self.etat;
        serde_json::to_value(Ecrit {
            portes: e.portes.iter().map(|(c, p)| (c.modele, c.x, c.y, c.z, p.0, p.1)).collect(),
            objets: e.objets.iter().map(|(c, o)| (c.modele, c.x, c.y, c.z, o.casse, o.secondes, o.place, o.seq)).collect(),
            uniques: e.uniques.iter().map(|c| (c.modele, c.x, c.y, c.z)).collect(),
            delais: e.delais.iter().map(|(&m, &s)| (m, s)).collect(),
            recherche: e.recherche.iter().map(|(&c, &n)| (c, n)).collect(),
            heure: e.heure,
            meteo: e.meteo,
        })
        .expect("un etat s'ecrit toujours")
    }

    /// Les delais de retour et la liste des uniques restent chez l'hote : le jeu n'en fait rien.
    fn montrer(&self) -> Vec<Value> {
        let e = &self.etat;
        let mut f: Vec<Value> = e.portes.iter().map(|(c, p)| c.fait(json!({"k": "porte", "etat": p.0}))).collect();
        f.extend(e.objets.iter().map(|(c, o)| c.fait(json!({"k": "pris", "casse": o.casse, "secondes": o.secondes, "place": o.place}))));
        f.extend(e.recherche.iter().map(|(c, n)| json!({"k": "recherche", "cible": c, "niveau": n})));
        f.extend(e.heure.map(|m| json!({"k": "heure", "minutes": m})));
        f.extend(e.meteo.map(|t| json!({"k": "meteo", "type": t})));
        f
    }

    fn restaurer(&mut self, version: u32, etat: &Value) -> Result<(), Refus> {
        let abime = || Refus::nouveau("monde.abime", "L'état du monde est abîmé.");
        if etat.is_null() {
            self.etat = Etat::default();
            self.retours.borrow_mut().clear();
            return Ok(());
        }
        // Les tailles d'abord, avant de rien copier.
        let tient = |c: &str, max: usize| etat.get(c).and_then(Value::as_array).is_some_and(|l| l.len() <= max);
        if version != 1 || !tient("portes", PORTES_MAX) || !tient("objets", OBJETS_MAX) || !tient("delais", DELAIS_MAX) || !tient("recherche", 16) {
            return Err(abime());
        }
        if etat.get("uniques").is_some() && !tient("uniques", UNIQUES_MAX) {
            return Err(abime());
        }
        let l = Ecrit::deserialize(etat).map_err(|_| abime())?;
        let mut e = Etat { heure: l.heure, meteo: l.meteo, ..Etat::default() };
        for (modele, x, y, z, p, seq) in l.portes {
            let c = Cle { modele, x, y, z };
            if !c.valide() || e.portes.insert(c, (p, seq)).is_some() {
                return Err(abime());
            }
        }
        for (modele, x, y, z, casse, secondes, place, seq) in l.objets {
            let c = Cle { modele, x, y, z };
            if !c.valide() || secondes > DELAI_MAX_S || e.objets.insert(c, Objet { casse, secondes, place, seq }).is_some() {
                return Err(abime());
            }
        }
        for (modele, x, y, z) in l.uniques {
            let c = Cle { modele, x, y, z };
            if !c.valide() || !e.uniques.insert(c) {
                return Err(abime());
            }
        }
        for (m, s) in l.delais {
            if s == 0 || s > DELAI_MAX_S || e.delais.insert(m, s).is_some() {
                return Err(abime());
            }
        }
        for (c, n) in l.recherche {
            if c > 15 || n == 0 || n > 5 || e.recherche.insert(c, n).is_some() {
                return Err(abime());
            }
        }
        if e.heure.is_some_and(|h| h > 1439) {
            return Err(abime());
        }
        self.etat = e;
        self.retours.borrow_mut().clear();
        Ok(())
    }
}
