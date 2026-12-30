// SPDX-License-Identifier: GPL-3.0-or-later
//! Le module « mission » : l'etat d'une partie, ce que l'hote accepte, et ce que chaque fait change.
use crate::{Definition, Etape, RoleMission};
use hnh_contrat::{Contexte, Fait, JoueurId, Module, NUMERO_MAX, Participant, Refus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u32 = 1;
const JOUEURS_MAX: usize = 32;
const ECHEC: &str = "Mission échouée. Reprenez au dernier point.";
const ATTENTE: &str = "Un joueur est parti. Continuer sans lui, ou depuis le dernier point ?";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Preparation,
    Jeu,
    Echec,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Partie {
    mission: String,
    /// Propre a ce lancement : la cle de la recompense.
    cle: String,
    phase: Phase,
    etape: usize,
    /// Le dernier point de reprise.
    point: usize,
    /// Monte a chaque reprise : ce qui date d'avant ne compte plus.
    essai: u64,
    debut_ms: u64,
    /// La place de qui a propose, puis de chacun : pour le redire au jeu qui arrive.
    par: u8,
    places: BTreeMap<JoueurId, u8>,
    roles: BTreeMap<JoueurId, String>,
    /// En pour cent ; figees au depart, meme pour qui n'est plus la.
    parts: BTreeMap<JoueurId, u8>,
    /// Ce qu'on a accepte : la version des parts vues.
    parts_v: u64,
    accords: BTreeSet<JoueurId>,
    /// Sortis de leur plein gre : role garde.
    sortis: BTreeSet<JoueurId>,
    /// Ceux sans qui le groupe a vote de continuer.
    ecartes: BTreeSet<JoueurId>,
    attente: bool,
    /// Vote « continuer » : true, depuis le dernier point.
    choix: BTreeMap<JoueurId, bool>,
    arrives: BTreeSet<JoueurId>,
    /// Action faite, et par quelle place.
    faites: BTreeMap<String, u8>,
    finis: BTreeSet<JoueurId>,
    votes: BTreeSet<JoueurId>,
}

impl Partie {
    fn vider(&mut self) {
        self.arrives.clear();
        self.faites.clear();
        self.finis.clear();
        self.votes.clear();
    }

    fn actif(&self, ctx: &Contexte, id: &JoueurId) -> bool {
        !self.sortis.contains(id) && ctx.qui(id).is_some_and(|p| p.present && ctx.agit(p))
    }

    /// Ceux de la mission qui jouent en ce moment.
    fn actifs<'a>(&'a self, ctx: &'a Contexte) -> impl Iterator<Item = &'a JoueurId> {
        self.roles.keys().filter(move |id| self.actif(ctx, id))
    }

    /// Partis sans que le groupe ait encore dit comment continuer.
    fn manquants(&self, ctx: &Contexte) -> Vec<JoueurId> {
        self.roles.keys().filter(|id| !self.actif(ctx, id) && !self.ecartes.contains(*id)).copied().collect()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Etat {
    lancees: u64,
    partie: Option<Partie>,
}

pub struct ModuleMissions {
    definitions: BTreeMap<String, Definition>,
    etat: Etat,
}

fn non(code: &str, texte: &str) -> Refus {
    Refus::nouveau(code, texte)
}

fn faux() -> Refus {
    non("mission.demande", "Demande mal écrite.")
}

fn mot<'a>(q: &'a Value, cle: &str) -> Result<&'a str, Refus> {
    q.get(cle).and_then(Value::as_str).filter(|t| t.len() <= 80).ok_or_else(faux)
}

fn nombre(q: &Value, cle: &str) -> Result<i64, Refus> {
    q.get(cle).and_then(Value::as_i64).ok_or_else(faux)
}

fn place(q: &Value) -> Result<u8, Refus> {
    u8::try_from(nombre(q, "place")?).map_err(|_| faux())
}

fn hote(ctx: &Contexte, p: &Participant) -> Result<(), Refus> {
    if p.id == ctx.hote { Ok(()) } else { Err(non("mission.droit", "Seul l'hôte peut faire cela.")) }
}

fn mene(ctx: &Contexte, p: &Participant) -> Result<(), Refus> {
    if p.role.droits().gerer { Ok(()) } else { hote(ctx, p) }
}

fn fait_etape(d: &Definition, i: usize) -> Value {
    match d.etapes.get(i) {
        Some(Etape::Trajet { texte, x, y, z, rayon, a_verifier, .. }) => {
            json!({"k": "etape", "etape": i, "genre": "trajet", "texte": texte, "x": x, "y": y, "z": z, "rayon": rayon, "a_verifier": a_verifier})
        }
        Some(Etape::Objectif { texte, actions }) => {
            // Une reconnexion ne rejoue pas le trajet. Rendre l'objectif autonome, sans changer l'instantane
            // ni inventer de lieu si cette mission ne comporte encore aucun trajet.
            let mut fait = json!({"k": "etape", "etape": i, "genre": "objectif", "texte": texte, "total": actions.len()});
            if let Some(Etape::Trajet { x, y, z, a_verifier, .. }) = d.etapes[..i].iter().rfind(|e| matches!(e, Etape::Trajet { .. })) {
                fait["x"] = json!(x);
                fait["y"] = json!(y);
                fait["z"] = json!(z);
                fait["a_verifier"] = json!(a_verifier);
            }
            fait
        }
        Some(Etape::Cinematique { nom, texte, delai_s }) => {
            json!({"k": "etape", "etape": i, "genre": "cinematique", "nom": nom, "texte": texte, "delai_s": delai_s})
        }
        Some(Etape::Reprise {}) | None => Value::Null,
    }
}

/// Un partage egal entre ces joueurs : la version, puis la part de chacun.
fn faits_parts(ctx: &Contexte, version: u64, membres: &BTreeSet<JoueurId>) -> Vec<Value> {
    let mut faits = vec![json!({"k": "parts", "version": version})];
    let n = membres.len().clamp(1, 100);
    for (i, id) in membres.iter().enumerate() {
        let part = 100 / n + usize::from(i < 100 % n);
        faits.push(json!({"k": "part", "joueur": id, "place": ctx.qui(id).map_or(255, |p| p.place), "part": part}));
    }
    faits
}

/// L'etape en cours est-elle remplie ? Une cinematique n'attend pas les absents ; le reste attend le vote « continuer ».
fn remplie(ctx: &Contexte, d: &Definition, p: &Partie) -> bool {
    let n = p.actifs(ctx).count();
    if n == 0 {
        return false;
    }
    match d.etapes.get(p.etape) {
        Some(Etape::Trajet { combien, .. }) => {
            let besoin = if *combien == 0 { n } else { n.min(usize::from(*combien)) };
            p.manquants(ctx).is_empty() && p.actifs(ctx).filter(|id| p.arrives.contains(*id)).count() >= besoin
        }
        Some(Etape::Objectif { actions, .. }) => p.manquants(ctx).is_empty() && actions.iter().all(|a| p.faites.contains_key(a)),
        Some(Etape::Cinematique { delai_s, .. }) => {
            // Une horloge revenue en arriere (reprise sur un autre PC) : le delai est ecoule.
            ctx.maintenant_ms.checked_sub(p.debut_ms).is_none_or(|t| t >= u64::from(*delai_s) * 1000)
                || p.actifs(ctx).all(|id| p.finis.contains(id))
                || p.actifs(ctx).filter(|id| p.votes.contains(*id)).count() > n / 2
        }
        Some(Etape::Reprise {}) | None => false,
    }
}

/// Les parts a payer, figees au depart. Celui a qui l'hote a retire son role depuis n'en touche aucune : la sienne va aux autres, a proportion.
fn a_payer(ctx: &Contexte, p: &Partie) -> Vec<Value> {
    let mut l: Vec<_> = p.parts.iter().filter(|(id, _)| ctx.qui(id).is_none_or(|p| ctx.agit(p))).map(|(id, n)| (id, u32::from(*n))).collect();
    let total: u32 = l.iter().map(|x| x.1).sum();
    if total == 0 {
        return Vec::new();
    }
    l.iter_mut().for_each(|x| x.1 = x.1 * 100 / total);
    l[0].1 += 100 - l.iter().map(|x| x.1).sum::<u32>();
    l.into_iter().map(|(id, part)| json!({"joueur": id, "part": part})).collect()
}

/// Ce qui suit l'etape en cours.
fn suite(ctx: &Contexte, d: &Definition, p: &Partie) -> Vec<Value> {
    let j = p.etape + 1;
    match d.etapes.get(j) {
        None => {
            let cle = format!("mission/{}/{}", d.id, p.cle);
            vec![json!({"k": "reussie", "mission": d.id, "texte": "Mission réussie.", "argent": d.argent,
                "enregistrer": "mission réussie",
                "effets": [{"module": "campagne", "k": "recompense", "cle": cle, "argent": d.argent, "parts": a_payer(ctx, p)}]})]
        }
        Some(Etape::Reprise {}) => vec![
            json!({"k": "point", "etape": j + 1, "texte": "Point de reprise.", "enregistrer": "point de reprise"}),
            fait_etape(d, j + 1),
        ],
        Some(_) => vec![fait_etape(d, j)],
    }
}

impl ModuleMissions {
    pub fn nouveau(definitions: Vec<Definition>) -> Self {
        Self { definitions: definitions.into_iter().map(|d| (d.id.clone(), d)).collect(), etat: Etat::default() }
    }

    fn en_cours(&self) -> Result<(&Partie, &Definition), Refus> {
        let p = self.etat.partie.as_ref().ok_or_else(|| non("mission.aucune", "Aucune mission n'est en cours."))?;
        let d = self.definitions.get(&p.mission).ok_or_else(|| non("mission.inconnue", "Cette mission n'est pas installée ici."))?;
        Ok((p, d))
    }

    /// Dire oui ou non, et choisir son role. Un absent ne garde pas un role dont un present a besoin.
    fn pret(&self, ctx: &Contexte, de: &Participant, q: &Value) -> Result<Vec<Value>, Refus> {
        let (p, d) = self.en_cours()?;
        let avant = p.phase == Phase::Preparation;
        let mut membres: BTreeSet<JoueurId> = p.roles.keys().copied().collect();
        if !q.get("pret").and_then(Value::as_bool).ok_or_else(faux)? {
            if !membres.remove(&de.id) {
                return Err(non("mission.dehors", "Vous n'êtes pas dans cette mission."));
            }
            if !avant {
                return Ok(vec![json!({"k": "sorti", "joueur": de.id, "place": de.place})]);
            }
            let mut faits = vec![json!({"k": "parti", "joueur": de.id})];
            faits.extend(faits_parts(ctx, p.parts_v + 1, &membres));
            return Ok(faits);
        }
        let tenants = |role: &str| p.roles.iter().filter(|(id, r)| **id != de.id && r.as_str() == role).map(|(id, _)| *id).collect::<Vec<_>>();
        let libre = |r: &&RoleMission| tenants(&r.id).iter().filter(|id| p.actif(ctx, id)).count() < usize::from(r.max);
        // Qui revient garde son role s'il n'en demande pas un autre.
        let ancien = p.roles.get(&de.id);
        let role = if q.get("role").is_some() || ancien.is_some() {
            let voulu = match q.get("role") {
                Some(_) => mot(q, "role")?,
                None => ancien.map(String::as_str).ok_or_else(faux)?,
            };
            let r = d.roles.iter().find(|r| r.id == voulu).ok_or_else(|| non("role.inconnu", "Ce rôle n'existe pas."))?;
            if !libre(&r) {
                return Err(non("role.pris", "Ce rôle est déjà pris."));
            }
            r
        } else {
            d.roles.iter().find(libre).ok_or_else(|| non("mission.pleine", "La mission est complète."))?
        };
        membres.remove(&de.id);
        if membres.iter().filter(|id| p.actif(ctx, id)).count() >= usize::from(d.max) {
            return Err(non("mission.pleine", "La mission est complète."));
        }
        // Les absents qui laissent leur place.
        let mut partis: BTreeSet<JoueurId> = BTreeSet::new();
        let tenus = tenants(&role.id);
        let trop = (tenus.len() + 1).saturating_sub(usize::from(role.max));
        partis.extend(tenus.into_iter().filter(|id| !p.actif(ctx, id)).take(trop));
        let trop = (membres.len() + 1).saturating_sub(partis.len() + usize::from(d.max));
        let encore: Vec<_> = membres.iter().filter(|id| !p.actif(ctx, id) && !partis.contains(*id)).take(trop).copied().collect();
        partis.extend(encore);
        let mut faits: Vec<_> = partis.iter().map(|id| json!({"k": "parti", "joueur": id})).collect();
        faits.push(json!({"k": "joueur", "joueur": de.id, "place": de.place, "role": role.id}));
        // Un nouveau venu change le partage, mais seulement avant le depart.
        if avant && (ancien.is_none() || !partis.is_empty()) {
            membres.retain(|id| !partis.contains(id));
            membres.insert(de.id);
            faits.extend(faits_parts(ctx, p.parts_v + 1, &membres));
        }
        Ok(faits)
    }

    /// L'hote propose un autre partage : `p0`, `p1`... par place, 100 en tout.
    fn parts(&self, ctx: &Contexte, de: &Participant, q: &Value) -> Result<Vec<Value>, Refus> {
        hote(ctx, de)?;
        let (p, _) = self.en_cours()?;
        if p.phase != Phase::Preparation {
            return Err(non("parts.figees", "Les parts ne changent plus après le départ."));
        }
        let mauvais = || non("parts.fausses", "Les parts doivent faire 100 en tout.");
        let mut faits = vec![json!({"k": "parts", "version": p.parts_v + 1})];
        let mut total = 0;
        for id in p.roles.keys() {
            let place = ctx.qui(id).ok_or_else(mauvais)?.place;
            let part = q.get(format!("p{place}")).and_then(Value::as_u64).filter(|n| *n <= 100).ok_or_else(mauvais)?;
            total += part;
            faits.push(json!({"k": "part", "joueur": id, "place": place, "part": part}));
        }
        if total != 100 { Err(mauvais()) } else { Ok(faits) }
    }

    fn demarrer(&self, ctx: &Contexte, de: &Participant) -> Result<Vec<Value>, Refus> {
        hote(ctx, de)?;
        let (p, d) = self.en_cours()?;
        if p.phase != Phase::Preparation {
            return Err(non("mission.partie", "La mission a déjà commencé."));
        }
        // Les absents sortent d'abord : le partage change, chacun doit l'accepter de nouveau.
        let presents: BTreeSet<JoueurId> = p.actifs(ctx).copied().collect();
        if presents.len() < p.roles.len() {
            let mut faits: Vec<_> = p.roles.keys().filter(|id| !presents.contains(*id)).map(|id| json!({"k": "parti", "joueur": id})).collect();
            faits.extend(faits_parts(ctx, p.parts_v + 1, &presents));
            return Ok(faits);
        }
        if presents.len() < usize::from(d.min) {
            return Err(non("mission.peu", "Pas assez de joueurs prêts."));
        }
        for r in &d.roles {
            if p.roles.values().filter(|x| **x == r.id).count() < usize::from(r.min) {
                return Err(Refus::nouveau("role.manquant", format!("Il manque un joueur : {}.", r.nom)));
            }
        }
        if !presents.iter().all(|id| p.accords.contains(id)) {
            return Err(non("parts.attente", "Tout le monde n'a pas encore accepté les parts."));
        }
        Ok(vec![json!({"k": "depart", "partie": p.cle}), fait_etape(d, 0)])
    }

    /// Ce qu'un joueur de la mission dit de l'etape en cours.
    fn jouer(&self, ctx: &Contexte, de: &Participant, k: &str, q: &Value) -> Result<Vec<Value>, Refus> {
        let (p, d) = self.en_cours()?;
        if !p.roles.contains_key(&de.id) || p.sortis.contains(&de.id) {
            return Err(non("mission.dehors", "Vous n'êtes pas dans cette mission."));
        }
        if mot(q, "partie")? != p.cle || nombre(q, "essai")? != p.essai as i64 || nombre(q, "etape")? != p.etape as i64 {
            return Err(non("etape.passee", "Cette étape est déjà passée."));
        }
        if p.phase != Phase::Jeu {
            return Err(non("mission.arretee", "La mission n'est pas en cours."));
        }
        if k == "echec" {
            return Ok(vec![json!({"k": "echec", "texte": ECHEC})]);
        }
        let deja = || non("mission.deja", "C'est déjà compté.");
        let mut apres = p.clone();
        let mut faits = Vec::new();
        match (k, d.etapes.get(p.etape)) {
            ("arrive", Some(Etape::Trajet { x, y, z, rayon, .. })) => {
                let mut carre = 0i128;
                for (cle, but) in [("x", x), ("y", y), ("z", z)] {
                    let e = i128::from(nombre(q, cle)?) - i128::from(*but);
                    carre = carre.saturating_add(e.saturating_mul(e));
                }
                if carre > i128::from(*rayon) * i128::from(*rayon) {
                    return Err(non("trajet.loin", "Vous n'y êtes pas encore."));
                }
                if !apres.arrives.insert(de.id) {
                    return Err(deja());
                }
                faits.push(json!({"k": "arrive", "joueur": de.id, "place": de.place}));
            }
            ("fait", Some(Etape::Objectif { actions, .. })) => {
                let a = mot(q, "action")?;
                if !actions.iter().any(|x| x == a) {
                    return Err(non("action.inconnue", "Cela ne fait pas partie de l'objectif."));
                }
                if apres.faites.insert(a.to_owned(), de.place).is_some() {
                    return Err(deja());
                }
                faits.push(json!({"k": "fait", "action": a, "place": de.place, "compte": apres.faites.len(), "total": actions.len()}));
            }
            ("cine_fini", Some(Etape::Cinematique { .. })) => {
                if !apres.finis.insert(de.id) {
                    return Err(deja());
                }
                faits.push(json!({"k": "cine_fini", "joueur": de.id, "place": de.place}));
            }
            ("cine_passer", Some(Etape::Cinematique { .. })) => {
                if !apres.votes.insert(de.id) {
                    return Err(deja());
                }
                faits.push(json!({"k": "cine_vote", "joueur": de.id, "place": de.place}));
            }
            ("continuer", _) => {
                let manquants = p.manquants(ctx);
                if manquants.is_empty() {
                    return Err(non("vote.inutile", "Tout le monde est là."));
                }
                let point = match mot(q, "choix")? {
                    "reduit" => false,
                    "point" => true,
                    _ => return Err(faux()),
                };
                if apres.choix.insert(de.id, point) == Some(point) {
                    return Err(deja());
                }
                faits.push(json!({"k": "choix", "joueur": de.id, "place": de.place, "point": point}));
                let n = p.actifs(ctx).count();
                if p.actifs(ctx).filter(|id| apres.choix.get(*id) == Some(&point)).count() <= n / 2 {
                    return Ok(faits);
                }
                faits.extend(manquants.iter().map(|id| json!({"k": "ecarte", "joueur": id})));
                apres.ecartes.extend(manquants);
                if point {
                    faits.push(json!({"k": "reprise", "etape": p.point, "essai": p.essai + 1}));
                    faits.push(fait_etape(d, p.point));
                    return Ok(faits);
                }
            }
            _ => return Err(non("mission.genre", "Ce n'est pas ce que demande cette étape.")),
        }
        if remplie(ctx, d, &apres) {
            faits.extend(suite(ctx, d, &apres));
        }
        Ok(faits)
    }
}

impl Module for ModuleMissions {
    fn nom(&self) -> &str {
        "mission"
    }

    fn version(&self) -> u32 {
        VERSION
    }

    fn juger(&self, ctx: &Contexte, de: &Participant, q: &Value) -> Result<Vec<Value>, Refus> {
        if !de.present {
            return Err(non("joueur.absent", "Ce joueur n'est pas là."));
        }
        let k = mot(q, "k")?;
        if k != "quitter" {
            ctx.agir(de)?;
        }
        match k {
            "proposer" => {
                if self.etat.partie.is_some() {
                    return Err(non("mission.occupee", "Une mission est déjà en cours."));
                }
                let id = mot(q, "mission")?;
                let d = self.definitions.get(id).ok_or_else(|| non("mission.inconnue", "Cette mission n'est pas installée ici."))?;
                let partie = format!("{}-{}", self.etat.lancees + 1, ctx.maintenant_ms);
                Ok(vec![json!({"k": "proposee", "mission": d.id, "partie": partie, "titre": d.titre, "texte": d.resume,
                    "argent": d.argent, "min": d.min, "max": d.max, "place": de.place})])
            }
            "pret" => self.pret(ctx, de, q),
            "quitter" => self.pret(ctx, de, &json!({"pret": false})),
            "parts" => self.parts(ctx, de, q),
            "accepter" => {
                let (p, _) = self.en_cours()?;
                if p.phase != Phase::Preparation || !p.roles.contains_key(&de.id) {
                    return Err(non("mission.dehors", "Vous n'avez rien à accepter."));
                }
                if nombre(q, "version")? != p.parts_v as i64 {
                    return Err(non("parts.changees", "Les parts ont changé : regardez-les de nouveau."));
                }
                Ok(vec![json!({"k": "accord", "joueur": de.id, "place": de.place})])
            }
            "demarrer" => self.demarrer(ctx, de),
            "abandonner" => {
                mene(ctx, de)?;
                self.en_cours()?;
                Ok(vec![json!({"k": "abandon", "texte": "Mission abandonnée."})])
            }
            "reprendre" => {
                mene(ctx, de)?;
                let (p, d) = self.en_cours()?;
                if p.phase == Phase::Preparation {
                    return Err(non("mission.arretee", "La mission n'a pas commencé."));
                }
                Ok(vec![json!({"k": "reprise", "etape": p.point, "essai": p.essai + 1}), fait_etape(d, p.point)])
            }
            k @ ("arrive" | "fait" | "cine_fini" | "cine_passer" | "continuer" | "echec") => self.jouer(ctx, de, k, q),
            _ => Err(faux()),
        }
    }

    /// Un depart qui demande un vote, un retour, une cinematique dont le delai est ecoule.
    fn battre(&self, ctx: &Contexte) -> Vec<Value> {
        let Ok((p, d)) = self.en_cours() else { return Vec::new() };
        if p.phase != Phase::Jeu {
            return Vec::new();
        }
        if let Some(id) = p.ecartes.iter().find(|id| p.actif(ctx, id)) {
            return vec![json!({"k": "revenu", "joueur": id})];
        }
        if remplie(ctx, d, p) {
            return suite(ctx, d, p);
        }
        match (p.manquants(ctx).is_empty(), p.attente) {
            (false, false) => vec![json!({"k": "attente", "texte": ATTENTE})],
            (true, true) => vec![json!({"k": "retour", "texte": "Tout le monde est là."})],
            _ => Vec::new(),
        }
    }

    /// Le fait vient du reseau : rien n'est cru, rien ne panique.
    fn appliquer(&mut self, fait: &Fait) -> Result<(), Refus> {
        let q = &fait.quoi;
        let k = mot(q, "k")?;
        if k == "proposee" {
            let mission = mot(q, "mission")?;
            if !self.definitions.contains_key(mission) {
                return Err(non("mission.inconnue", "Cette mission n'est pas installée ici."));
            }
            self.etat.lancees = self.etat.lancees.saturating_add(1);
            self.etat.partie = Some(Partie {
                mission: mission.to_owned(),
                cle: mot(q, "partie")?.to_owned(),
                phase: Phase::Preparation,
                etape: 0,
                point: 0,
                essai: 0,
                debut_ms: fait.ms,
                par: place(q)?,
                places: BTreeMap::new(),
                roles: BTreeMap::new(),
                parts: BTreeMap::new(),
                parts_v: 0,
                accords: BTreeSet::new(),
                sortis: BTreeSet::new(),
                ecartes: BTreeSet::new(),
                attente: false,
                choix: BTreeMap::new(),
                arrives: BTreeSet::new(),
                faites: BTreeMap::new(),
                finis: BTreeSet::new(),
                votes: BTreeSet::new(),
            });
            return Ok(());
        }
        if matches!(k, "reussie" | "abandon") {
            self.etat.partie = None;
            return Ok(());
        }
        let p = self.etat.partie.as_mut().ok_or_else(faux)?;
        let longueur = self.definitions.get(&p.mission).map_or(0, |d| d.etapes.len());
        let etape = || nombre(q, "etape").and_then(|i| usize::try_from(i).ok().filter(|i| *i < longueur).ok_or_else(faux));
        let joueur = || -> Result<JoueurId, Refus> { mot(q, "joueur")?.parse() };
        match k {
            "joueur" => {
                let id = joueur()?;
                if p.roles.len() >= JOUEURS_MAX && !p.roles.contains_key(&id) {
                    return Err(faux());
                }
                if p.places.len() >= 4 * JOUEURS_MAX && !p.places.contains_key(&id) {
                    return Err(faux());
                }
                p.places.insert(id, place(q)?);
                p.roles.insert(id, mot(q, "role")?.to_owned());
                p.sortis.remove(&id);
                p.ecartes.remove(&id);
            }
            "parti" => {
                let id = joueur()?;
                p.roles.remove(&id);
                for liste in [&mut p.sortis, &mut p.ecartes, &mut p.arrives, &mut p.finis, &mut p.votes] {
                    liste.remove(&id);
                }
                p.choix.remove(&id);
            }
            "parts" => {
                p.parts_v = u64::try_from(nombre(q, "version")?).map_err(|_| faux())?;
                p.parts.clear();
                p.accords.clear();
            }
            "part" => {
                let id = joueur()?;
                let part = u8::try_from(nombre(q, "part")?).ok().filter(|n| *n <= 100).ok_or_else(faux)?;
                if !p.roles.contains_key(&id) {
                    return Err(faux());
                }
                p.parts.insert(id, part);
            }
            "accord" => {
                p.accords.insert(joueur()?);
            }
            "depart" => p.phase = Phase::Jeu,
            "etape" => {
                p.etape = etape()?;
                p.debut_ms = fait.ms;
                p.vider();
            }
            "point" => {
                p.etape = etape()?;
                p.point = p.etape;
                p.vider();
            }
            "arrive" => {
                p.arrives.insert(joueur()?);
            }
            "cine_fini" => {
                p.finis.insert(joueur()?);
            }
            "cine_vote" => {
                p.votes.insert(joueur()?);
            }
            "fait" => {
                let a = mot(q, "action")?;
                if p.faites.len() >= 64 {
                    return Err(faux());
                }
                p.faites.insert(a.to_owned(), place(q)?);
            }
            "sorti" => {
                p.sortis.insert(joueur()?);
            }
            "attente" => p.attente = true,
            "retour" => {
                p.attente = false;
                p.choix.clear();
            }
            "choix" => {
                p.choix.insert(joueur()?, q.get("point").and_then(Value::as_bool).ok_or_else(faux)?);
            }
            "ecarte" => {
                p.ecartes.insert(joueur()?);
                p.attente = false;
                p.choix.clear();
            }
            "revenu" => {
                p.ecartes.remove(&joueur()?);
            }
            "echec" => p.phase = Phase::Echec,
            "reprise" => {
                p.phase = Phase::Jeu;
                p.essai = p.essai.saturating_add(1);
                p.etape = p.point;
                p.vider();
            }
            _ => return Err(faux()),
        }
        Ok(())
    }

    fn instantane(&self) -> Value {
        json!({"lancees": self.etat.lancees, "partie": self.etat.partie})
    }

    /// La mission, les roles et les parts, puis l'etape en cours seulement : une cinematique passee ne revient pas.
    fn montrer(&self) -> Vec<Value> {
        let Ok((p, d)) = self.en_cours() else { return Vec::new() };
        let place = |id: &JoueurId| p.places.get(id).copied().unwrap_or(255);
        let de = |k: &str, id: &JoueurId| json!({"k": k, "joueur": id, "place": place(id)});
        let mut f = vec![json!({"k": "proposee", "mission": d.id, "partie": p.cle, "titre": d.titre, "texte": d.resume,
            "argent": d.argent, "min": d.min, "max": d.max, "place": p.par})];
        f.extend(p.roles.iter().map(|(id, role)| json!({"k": "joueur", "joueur": id, "place": place(id), "role": role})));
        f.push(json!({"k": "parts", "version": p.parts_v}));
        f.extend(p.parts.iter().map(|(id, part)| json!({"k": "part", "joueur": id, "place": place(id), "part": part})));
        if p.phase == Phase::Preparation {
            f.extend(p.accords.iter().map(|id| de("accord", id)));
            return f;
        }
        f.push(json!({"k": "depart", "partie": p.cle}));
        if p.essai > 0 {
            f.push(json!({"k": "reprise", "etape": p.point, "essai": p.essai}));
        }
        f.push(fait_etape(d, p.etape));
        f.extend(p.sortis.iter().map(|id| de("sorti", id)));
        f.extend(p.ecartes.iter().map(|id| json!({"k": "ecarte", "joueur": id})));
        f.extend(p.arrives.iter().map(|id| de("arrive", id)));
        if let Some(Etape::Objectif { actions, .. }) = d.etapes.get(p.etape) {
            f.extend(p.faites.iter().enumerate().map(|(i, (a, qui))| {
                json!({"k": "fait", "action": a, "place": qui, "compte": i + 1, "total": actions.len()})
            }));
        }
        f.extend(p.finis.iter().map(|id| de("cine_fini", id)));
        f.extend(p.votes.iter().map(|id| de("cine_vote", id)));
        if p.phase == Phase::Echec {
            f.push(json!({"k": "echec", "texte": ECHEC}));
        }
        if p.attente {
            f.push(json!({"k": "attente", "texte": ATTENTE}));
            f.extend(p.choix.iter().map(|(id, point)| json!({"k": "choix", "joueur": id, "place": place(id), "point": point})));
        }
        f
    }

    fn restaurer(&mut self, version: u32, etat: &Value) -> Result<(), Refus> {
        if etat.is_null() {
            self.etat = Etat::default();
            return Ok(());
        }
        let abime = || non("mission.abimee", "La mission enregistrée est illisible.");
        if version != VERSION {
            return Err(abime());
        }
        let e = Etat::deserialize(etat).map_err(|_| abime())?;
        if e.lancees >= NUMERO_MAX || e.partie.as_ref().is_some_and(|p| p.essai.max(p.parts_v) >= NUMERO_MAX) {
            return Err(abime());
        }
        if let Some(p) = &e.partie {
            let d = self.definitions.get(&p.mission).ok_or_else(|| non("mission.inconnue", "Cette mission n'est pas installée ici."))?;
            let total: u32 = p.parts.values().map(|v| u32::from(*v)).sum();
            if p.etape >= d.etapes.len() || p.point >= d.etapes.len() || p.roles.len() > JOUEURS_MAX || p.parts.len() > JOUEURS_MAX
                || total > 100 || p.places.len() > 4 * JOUEURS_MAX || p.faites.len() > 64 || p.cle.len() > 80
            {
                return Err(abime());
            }
        }
        self.etat = e;
        Ok(())
    }
}
