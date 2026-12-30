// SPDX-License-Identifier: GPL-3.0-or-later
//! Deux petits modules d'essai : « quete » (sieges, objet unique, points, cinematique) et « bourse » (recompenses par effets).
use hnh_contrat::{Contexte, Fait, Module, Participant, Refus};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Une cinematique ne retient jamais le groupe plus longtemps.
pub const CINE_MAX_MS: u64 = 30_000;
pub const SOMME: u64 = 100;

fn non(code: &str) -> Refus {
    Refus::nouveau(code, "Impossible pour le moment.")
}

fn faux() -> Refus {
    Refus::nouveau("etat.faux", "Partie abîmée.")
}

#[derive(Default)]
pub struct Bourse {
    argent: u64,
    cles: BTreeSet<String>,
    /// Une recompense presentee deux fois : reste a zero si tout va bien.
    doubles: u64,
}

impl Module for Bourse {
    fn nom(&self) -> &str {
        "bourse"
    }
    fn version(&self) -> u32 {
        1
    }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> {
        Err(non("droit"))
    }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> {
        Err(non("droit"))
    }
    fn verifier_effet(&self, source: &str, e: &Value) -> Result<(), Refus> {
        if source == "quete" && e["cle"].is_string() && e["somme"].is_u64() { Ok(()) } else { Err(non("effet.refuse")) }
    }
    fn appliquer_effet(&mut self, _: &Fait, e: &Value) -> Result<(), Refus> {
        let cle = e["cle"].as_str().ok_or_else(faux)?;
        if self.cles.insert(cle.to_owned()) {
            self.argent += e["somme"].as_u64().ok_or_else(faux)?;
        } else {
            self.doubles += 1;
        }
        Ok(())
    }
    fn instantane(&self) -> Value {
        json!({ "argent": self.argent, "cles": self.cles, "doubles": self.doubles })
    }
    fn restaurer(&mut self, _: u32, etat: &Value) -> Result<(), Refus> {
        if etat.is_null() {
            *self = Self::default();
            return Ok(());
        }
        let cles: BTreeSet<String> = etat["cles"].as_array().ok_or_else(faux)?.iter().map(|c| c.as_str().map(str::to_owned)).collect::<Option<_>>().ok_or_else(faux)?;
        *self = Self { argent: etat["argent"].as_u64().ok_or_else(faux)?, cles, doubles: etat["doubles"].as_u64().ok_or_else(faux)? };
        Ok(())
    }
}

#[derive(Default)]
pub struct Quete {
    chapitre: u64,
    point: u64,
    /// Heure du debut de la cinematique en cours.
    cine: Option<u64>,
    vues: BTreeSet<String>,
    sieges: BTreeMap<u64, String>,
    objets: BTreeMap<String, String>,
}

impl Module for Quete {
    fn nom(&self) -> &str {
        "quete"
    }
    fn version(&self) -> u32 {
        1
    }
    fn juger(&self, _: &Contexte, de: &Participant, q: &Value) -> Result<Vec<Value>, Refus> {
        let moi = de.id.to_string();
        let fait = match q["k"].as_str() {
            Some("siege") => {
                let n = q["n"].as_u64().filter(|n| *n < 4).ok_or_else(|| non("siege.faux"))?;
                if self.sieges.contains_key(&n) {
                    return Err(non("siege.pris"));
                }
                if self.sieges.values().any(|v| *v == moi) {
                    return Err(non("siege.deja"));
                }
                json!({ "k": "assis", "n": n, "qui": moi })
            }
            Some("descendre") => {
                let n = self.sieges.iter().find(|(_, v)| **v == moi).map(|(n, _)| *n).ok_or_else(|| non("siege.aucun"))?;
                json!({ "k": "libere", "n": n })
            }
            Some("ramasser") => {
                let o = q["objet"].as_str().filter(|o| o.len() <= 32).ok_or_else(|| non("objet.faux"))?;
                if self.objets.contains_key(o) {
                    return Err(non("objet.pris"));
                }
                json!({ "k": "ramasse", "objet": o, "qui": moi })
            }
            Some("objectif") => {
                let n = q["n"].as_u64().ok_or_else(|| non("objectif.faux"))?;
                if self.cine.is_some() || n != self.point + 1 {
                    return Err(non("objectif.pas_maintenant"));
                }
                let cle = format!("c{}-p{n}", self.chapitre);
                json!({ "k": "point", "n": n, "enregistrer": "point", "effets": [{ "module": "bourse", "k": "recompense", "cle": cle, "somme": SOMME }] })
            }
            Some("cine_vue") => {
                if self.cine.is_none() || self.vues.contains(&moi) {
                    return Err(non("cine.non"));
                }
                json!({ "k": "vue", "qui": moi })
            }
            Some("restaurer") => {
                if !de.role.droits().restaurer {
                    return Err(non("droit.restaurer"));
                }
                json!({ "k": "restaure" })
            }
            _ => return Err(non("demande.inconnue")),
        };
        Ok(vec![fait])
    }
    fn battre(&self, ctx: &Contexte) -> Vec<Value> {
        let present = |id: &String| ctx.participants.iter().any(|p| p.present && p.id.to_string() == *id);
        let mut f: Vec<Value> = self.sieges.iter().filter(|(_, v)| !present(v)).map(|(n, _)| json!({ "k": "libere", "n": n })).collect();
        if let Some(debut) = self.cine {
            let tous = ctx.participants.iter().filter(|p| p.present).all(|p| self.vues.contains(&p.id.to_string()));
            if tous || ctx.maintenant_ms.saturating_sub(debut) >= CINE_MAX_MS {
                f.push(json!({ "k": "fin_cine", "enregistrer": "cinematique" }));
            }
        }
        f
    }
    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        let q = &f.quoi;
        let texte = |c: &str| q[c].as_str().map(str::to_owned).ok_or_else(faux);
        let nombre = |c: &str| q[c].as_u64().ok_or_else(faux);
        match q["k"].as_str() {
            Some("assis") => drop(self.sieges.insert(nombre("n")?, texte("qui")?)),
            Some("libere") => drop(self.sieges.remove(&nombre("n")?)),
            Some("ramasse") => drop(self.objets.insert(texte("objet")?, texte("qui")?)),
            Some("point") => {
                self.point = nombre("n")?;
                if self.point == 3 {
                    self.cine = Some(f.ms);
                    self.vues.clear();
                }
            }
            Some("vue") => {
                self.vues.insert(texte("qui")?);
            }
            Some("fin_cine") => {
                (self.cine, self.point) = (None, 0);
                self.chapitre += 1;
            }
            Some("restaure") => {}
            _ => return Err(faux()),
        }
        Ok(())
    }
    fn instantane(&self) -> Value {
        let sieges: BTreeMap<String, &String> = self.sieges.iter().map(|(n, v)| (n.to_string(), v)).collect();
        json!({ "chapitre": self.chapitre, "point": self.point, "cine": self.cine, "vues": self.vues, "sieges": sieges, "objets": self.objets })
    }
    fn restaurer(&mut self, _: u32, etat: &Value) -> Result<(), Refus> {
        if etat.is_null() {
            *self = Self::default();
            return Ok(());
        }
        let table = |c: &str| -> Result<BTreeMap<String, String>, Refus> {
            etat[c].as_object().ok_or_else(faux)?.iter().map(|(k, v)| Ok((k.clone(), v.as_str().ok_or_else(faux)?.to_owned()))).collect()
        };
        let sieges: BTreeMap<u64, String> = table("sieges")?.into_iter().map(|(n, v)| Ok((n.parse().map_err(|_| faux())?, v))).collect::<Result<_, Refus>>()?;
        let vues: BTreeSet<String> = etat["vues"].as_array().ok_or_else(faux)?.iter().map(|c| c.as_str().map(str::to_owned)).collect::<Option<_>>().ok_or_else(faux)?;
        *self = Self {
            chapitre: etat["chapitre"].as_u64().ok_or_else(faux)?,
            point: etat["point"].as_u64().ok_or_else(faux)?,
            cine: etat["cine"].as_u64(),
            vues,
            sieges,
            objets: table("objets")?,
        };
        Ok(())
    }
}

pub fn modules() -> Vec<Box<dyn Module>> {
    vec![Box::new(Bourse::default()), Box::new(Quete::default())]
}
