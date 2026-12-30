// SPDX-License-Identifier: GPL-3.0-or-later
//! Le defi commun d'un mod. L'hote juge un passage avec ce que SON PC voit des joueurs, jamais avec ce qu'un invite affirme.
use crate::{Defi, Point, Siege};
use hnh_contrat::{Contexte, Fait, JoueurId, Module, Participant, Refus};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Au-dela, une position n'est plus une preuve.
const FRAICHE_MS: u64 = 3000;
/// Ecart de hauteur accepte entre un joueur et un point.
const HAUTEUR: f64 = 20.0;

/// Ou est un joueur. `siege` 0 : au volant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vehicule: Option<u32>,
    pub siege: u8,
}

/// Les dernieres positions vues par ce PC. Une copie partage le meme contenu.
#[derive(Clone, Debug, Default)]
pub struct Observations(Arc<Mutex<BTreeMap<JoueurId, (Observation, u64)>>>);

impl Observations {
    fn carte(&self) -> MutexGuard<'_, BTreeMap<JoueurId, (Observation, u64)>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn noter(&self, qui: JoueurId, o: Observation, ms: u64) {
        if o.x.is_finite() && o.y.is_finite() && o.z.is_finite() {
            self.carte().insert(qui, (o, ms));
        }
    }

    pub fn oublier(&self, qui: &JoueurId) {
        self.carte().remove(qui);
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Etat {
    /// Le nombre de points deja passes.
    etape: usize,
    /// Le vehicule du dernier passage, qui porte la livree.
    vehicule: Option<u32>,
}

/// Qui passe le point, et avec quoi.
struct Equipe {
    vehicule: Option<u32>,
    membres: Vec<JoueurId>,
}

pub(crate) struct ModuleDefi {
    nom: String,
    defi: Defi,
    observations: Observations,
    etat: Etat,
}

fn non(code: &str, texte: impl Into<String>) -> Refus {
    Refus::nouveau(code, texte)
}

impl ModuleDefi {
    pub(crate) fn nouveau(id: &str, defi: Defi, observations: Observations) -> Self {
        Self { nom: format!("mod:{id}"), defi, observations, etat: Etat::default() }
    }

    fn equipe(&self, ctx: &Contexte, p: &Point) -> Result<Equipe, Refus> {
        // Les joueurs presents qui ont un role, vus recemment dans le cercle.
        let proches: Vec<(JoueurId, Observation)> = {
            let carte = self.observations.carte();
            ctx.participants.iter().filter(|j| j.present && ctx.agit(j)).filter_map(|j| {
                let &(o, ms) = carte.get(&j.id)?;
                let (dx, dy) = (o.x - p.x, o.y - p.y);
                let dedans = dx * dx + dy * dy <= p.rayon * p.rayon && (o.z - p.z).abs() <= HAUTEUR;
                (ctx.maintenant_ms.saturating_sub(ms) <= FRAICHE_MS && dedans).then_some((j.id, o))
            }).collect()
        };
        if proches.is_empty() {
            return Err(non("point.loin", "Personne n'est encore arrivé au point."));
        }
        if self.defi.roles.iter().all(|r| r.siege == Siege::Libre) {
            let (min, max) = self.defi.roles.first().map_or((1, u8::MAX), |r| (r.min.max(1), r.max));
            return match proches.len() {
                n if n < min.into() => Err(non("equipe.incomplete", format!("Il faut être {min} au point."))),
                n if n > max.into() => Err(non("equipe.trop", format!("Il faut être {max} au plus au point."))),
                _ => Ok(Equipe { vehicule: None, membres: proches.iter().map(|j| j.0).collect() }),
            };
        }
        let mut manque = non("equipe.incomplete", "Il faut quelqu'un au volant.");
        for (_, chef) in proches.iter().filter(|j| j.1.siege == 0 && j.1.vehicule.is_some()) {
            let bord: Vec<_> = proches.iter().filter(|j| j.1.vehicule == chef.vehicule).collect();
            let faux = self.defi.roles.iter().find_map(|r| {
                let n = bord.iter().filter(|j| (j.1.siege == 0) == (r.siege == Siege::Conducteur)).count();
                let qui = if r.siege == Siege::Conducteur { "conducteur" } else { "passager" };
                if n < r.min.into() {
                    Some(non("equipe.incomplete", format!("Il manque du monde à bord : {} {qui} au moins.", r.min)))
                } else {
                    (n > r.max.into()).then(|| non("equipe.trop", format!("Trop de monde à bord : {} {qui} au plus.", r.max)))
                }
            });
            match faux {
                Some(f) => manque = f,
                None => return Ok(Equipe { vehicule: chef.vehicule, membres: bord.iter().map(|j| j.0).collect() }),
            }
        }
        Err(manque)
    }

    /// Ce que le jeu lit du passage du point `n` (a partir de 1).
    fn dit(&self, n: usize, vehicule: Option<u32>) -> Value {
        let sur = self.defi.points.len();
        let fini = n == sur;
        let mut q = json!({"k": if fini { "reussi" } else { "passe" }, "etape": n, "sur": sur});
        q["texte"] = json!(if fini { &self.defi.reussite } else { &self.defi.points[n - 1].texte });
        if let Some(v) = vehicule {
            q["vehicule"] = json!(v);
            if let Some(l) = &self.defi.livree {
                (q["couleur"], q["couleur2"], q["repli"]) = (json!(l.couleur), json!(l.couleur2), json!(l.repli));
            }
        }
        if let Some(s) = self.defi.points.get(n) {
            (q["x"], q["y"], q["z"], q["rayon"]) = (json!(s.x), json!(s.y), json!(s.z), json!(s.rayon));
        }
        q
    }

    /// Le fait du passage du prochain point : ce qui se lit, plus l'enregistrement et la recompense a la fin.
    fn passage(&self, equipe: &Equipe) -> Value {
        let n = self.etat.etape + 1;
        let mut q = self.dit(n, equipe.vehicule);
        if n == self.defi.points.len() {
            q["enregistrer"] = json!(format!("Défi réussi : {}", self.defi.titre));
            if let Some(r) = &self.defi.recompense {
                q["effets"] = json!([{"module": "campagne", "k": "recompense", "cle": self.nom, "argent": r.argent}]);
            }
        }
        q
    }
}

impl Module for ModuleDefi {
    fn nom(&self) -> &str {
        &self.nom
    }

    fn version(&self) -> u32 {
        1
    }

    /// « passer » : le jeu demande ou on en est ; la reponse dit ce qui manque.
    fn juger(&self, ctx: &Contexte, de: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        ctx.agir(de)?;
        let n = quoi["etape"].as_u64().filter(|_| quoi["k"] == "passer" && quoi.as_object().is_some_and(|o| o.len() == 2))
            .ok_or_else(|| non("demande.fausse", "Demande inconnue pour ce défi."))?;
        let fait = self.etat.etape as u64;
        if n == 0 || n > self.defi.points.len() as u64 {
            return Err(non("point.inconnu", "Ce point n'existe pas."));
        }
        if n <= fait {
            return Err(non("point.deja", "Ce point est déjà compté."));
        }
        if n > fait + 1 {
            return Err(non("point.ordre", format!("Passe d'abord par le point {}.", fait + 1)));
        }
        let equipe = self.equipe(ctx, &self.defi.points[self.etat.etape])?;
        if !equipe.membres.contains(&de.id) {
            return Err(non("equipe.pas_toi", "Tu n'es pas avec l'équipe au point."));
        }
        Ok(vec![self.passage(&equipe)])
    }

    fn battre(&self, ctx: &Contexte) -> Vec<Value> {
        let Some(p) = self.defi.points.get(self.etat.etape) else { return Vec::new() };
        self.equipe(ctx, p).map(|e| vec![self.passage(&e)]).unwrap_or_default()
    }

    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        let n = self.etat.etape + 1;
        let attendu = if n == self.defi.points.len() { "reussi" } else { "passe" };
        if n > self.defi.points.len() || f.quoi["etape"].as_u64() != Some(n as u64) || f.quoi["k"] != attendu {
            return Err(non("fait.faux", "Le défi ne suit plus."));
        }
        let vehicule = f.quoi["vehicule"].as_u64().and_then(|v| u32::try_from(v).ok());
        self.etat = Etat { etape: n, vehicule };
        Ok(())
    }

    fn instantane(&self) -> Value {
        json!({"etape": self.etat.etape, "vehicule": self.etat.vehicule})
    }

    /// Un fait par point deja passe ; le dernier dit ou aller et porte la livree. Les roles sont dans le fichier du mod.
    fn montrer(&self) -> Vec<Value> {
        (1..=self.etat.etape).map(|n| self.dit(n, self.etat.vehicule)).collect()
    }

    fn restaurer(&mut self, version: u32, etat: &Value) -> Result<(), Refus> {
        let faux = || non("etat.faux", "La progression de ce défi ne correspond pas à ce mod.");
        let neuf = if etat.is_null() { Etat::default() } else { Etat::deserialize(etat).map_err(|_| faux())? };
        if version != 1 {
            return Err(faux());
        }
        // Le mod a perdu des points depuis : fini, plutot qu'une campagne entiere qui ne s'ouvre plus.
        self.etat = Etat { etape: neuf.etape.min(self.defi.points.len()), ..neuf };
        Ok(())
    }
}
