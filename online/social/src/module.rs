// SPDX-License-Identifier: GPL-3.0-or-later
//! La part commune : groupes, marqueurs, prets, passif, apparence. L'hote juge, tous appliquent.
use crate::{Avatar, Cadence, Catalogue};
use hnh_contrat::{Contexte, Fait, JoueurId, Module, Participant, Refus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub mod bornes {
    pub const GROUPES: usize = 64;
    pub const MEMBRES: usize = 16;
    pub const INVITATIONS: usize = 8;
    pub const INVITATION_MS: u64 = 60_000;
    pub const MARQUEURS_PAR_JOUEUR: usize = 4;
    pub const MARQUEURS: usize = 128;
    pub const MARQUEUR_S: u64 = 600;
    pub const MARQUEUR_DEFAUT_S: u64 = 120;
    pub const GENRES_MARQUEUR: u64 = 8;
    pub const COORD: i64 = 10_000_000;
    pub const SORTIE_PASSIF_MS: u64 = 10_000;
    pub const COMBAT_MS: u64 = 30_000;
    /// Joueurs dont on garde l'apparence, le combat ou la tenue.
    pub const JOUEURS: usize = 128;
    /// Demandes acceptees par joueur en dix secondes.
    pub const DEMANDES: u32 = 30;
}
use bornes::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Groupe {
    pub chef: JoueurId,
    /// Dans l'ordre d'arrivee : le chef passe au suivant.
    pub membres: Vec<JoueurId>,
    /// Invite : par qui, et jusqu'a quand.
    pub invites: BTreeMap<JoueurId, (JoueurId, u64)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marqueur {
    pub de: JoueurId,
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub genre: u64,
    /// `None` : visible de tous.
    pub groupe: Option<u32>,
    pub fin_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Etat {
    pub groupes: BTreeMap<u32, Groupe>,
    pub marqueurs: BTreeMap<u32, Marqueur>,
    pub dernier_groupe: u32,
    pub dernier_marqueur: u32,
    pub prets: BTreeSet<JoueurId>,
    /// Passif ; `Some` : en sortie, jusqu'a cette heure.
    pub passifs: BTreeMap<JoueurId, Option<u64>>,
    pub combats: BTreeMap<JoueurId, u64>,
    pub avatars: BTreeMap<JoueurId, Avatar>,
    /// Tenues imposees par une mission, par-dessus l'avatar qui reste intact.
    pub tenues: BTreeMap<JoueurId, Avatar>,
    /// Apparences changees par une mission, pas encore dites au jeu.
    pub a_dire: BTreeSet<JoueurId>,
    pub rythme: BTreeMap<JoueurId, Cadence>,
}

/// Echu, ou pose avec une autre horloge (un autre hote) : loin dans le futur.
fn echu(fin: u64, ms: u64, duree_max: u64) -> bool {
    fin <= ms || fin - ms > duree_max
}

impl Etat {
    pub fn groupe_de(&self, id: &JoueurId) -> Option<u32> {
        self.groupes.iter().find(|(_, g)| g.membres.contains(id)).map(|(n, _)| *n)
    }

    pub fn voit(&self, qui: &JoueurId, m: &Marqueur) -> bool {
        m.de == *qui || m.groupe.is_none_or(|g| self.groupes.get(&g).is_some_and(|g| g.membres.contains(qui)))
    }

    pub fn est_passif(&self, id: &JoueurId) -> bool {
        self.passifs.contains_key(id)
    }

    pub fn en_combat(&self, id: &JoueurId, ms: u64) -> bool {
        self.combats.get(id).is_some_and(|&fin| !echu(fin, ms, COMBAT_MS))
    }

    /// Ce que ce PC montre pour ce joueur : la tenue imposee, sinon son avatar, sinon le repli.
    pub fn apparence(&self, id: &JoueurId, c: &Catalogue) -> Avatar {
        self.tenues.get(id).or_else(|| self.avatars.get(id)).map_or_else(|| c.repli(), |a| a.montrer(c))
    }

    fn dans_les_bornes(&self) -> bool {
        self.groupes.len() <= GROUPES
            && self.groupes.values().all(|g| !g.membres.is_empty() && g.membres.len() <= MEMBRES && g.invites.len() <= INVITATIONS && g.membres.contains(&g.chef))
            && self.marqueurs.len() <= MARQUEURS
            && [self.prets.len(), self.passifs.len(), self.combats.len(), self.avatars.len(), self.tenues.len(), self.a_dire.len(), self.rythme.len()]
                .into_iter()
                .all(|n| n <= 2 * JOUEURS)
            && self.rythme.values().all(|c| c.taille() <= DEMANDES as usize)
    }

    fn retirer_membre(&mut self, n: u32, qui: &JoueurId) {
        let Some(g) = self.groupes.get_mut(&n) else { return };
        g.membres.retain(|m| m != qui);
        self.marqueurs.retain(|_, m| !(m.groupe == Some(n) && m.de == *qui));
        match g.membres.first() {
            Some(&suivant) if g.chef == *qui => g.chef = suivant,
            Some(_) => {}
            None => {
                self.groupes.remove(&n);
                self.marqueurs.retain(|_, m| m.groupe != Some(n));
            }
        }
    }
}

pub struct ModuleSocial {
    passif_permis: bool,
    /// Ce que l'hote accepte comme apparence.
    catalogue: Catalogue,
    etat: Etat,
}

fn non(code: &str, texte: &str) -> Refus {
    Refus::nouveau(code, texte)
}

fn faux() -> Refus {
    non("social.faux", "Demande incomprise.")
}

fn joueur(v: &Value) -> Result<JoueurId, Refus> {
    v.get("qui").and_then(Value::as_str).ok_or_else(faux)?.parse()
}

fn numero(v: &Value, cle: &str) -> Result<u32, Refus> {
    v.get(cle).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(faux)
}

fn coord(v: &Value, cle: &str) -> Result<i64, Refus> {
    v.get(cle).and_then(Value::as_i64).filter(|n| (-COORD..=COORD).contains(n)).ok_or_else(|| non("marqueur.loin", "Ce point est hors de la carte."))
}

fn oui_non(v: &Value, cle: &str) -> Result<bool, Refus> {
    v.get(cle).and_then(Value::as_bool).ok_or_else(faux)
}

fn fait_apparence(qui: &JoueurId, a: Avatar, imposee: bool) -> Value {
    let mut v = serde_json::to_value(a).expect("des numeros s'ecrivent toujours");
    v["k"] = json!("apparence");
    v["qui"] = json!(qui);
    v["imposee"] = json!(imposee);
    v
}

impl ModuleSocial {
    pub fn nouveau(passif_permis: bool, catalogue: Catalogue) -> Self {
        Self { passif_permis, catalogue, etat: Etat::default() }
    }

    fn mon_groupe(&self, id: &JoueurId) -> Result<(u32, &Groupe), Refus> {
        self.etat
            .groupe_de(id)
            .and_then(|n| self.etat.groupes.get(&n).map(|g| (n, g)))
            .ok_or_else(|| non("groupe.aucun", "Vous n'êtes dans aucun groupe."))
    }

    fn marquer(&self, ms: u64, moi: JoueurId, quoi: &Value) -> Result<Vec<Value>, Refus> {
        let e = &self.etat;
        let (x, y, z) = (coord(quoi, "x")?, coord(quoi, "y")?, coord(quoi, "z")?);
        let genre = quoi.get("genre").and_then(Value::as_u64).filter(|g| *g < GENRES_MARQUEUR).ok_or_else(faux)?;
        let duree = match quoi.get("duree_s") {
            None => MARQUEUR_DEFAUT_S,
            Some(d) => d.as_u64().filter(|d| (1..=MARQUEUR_S).contains(d)).ok_or_else(|| non("marqueur.duree", "Un marqueur dure de 1 seconde à 10 minutes."))?,
        };
        let groupe = if oui_non(quoi, "tous")? { None } else { Some(self.mon_groupe(&moi)?.0) };
        let miens: Vec<u32> = e.marqueurs.iter().filter(|(_, m)| m.de == moi).map(|(n, _)| *n).collect();
        let mut faits = Vec::new();
        if miens.len() >= MARQUEURS_PAR_JOUEUR {
            // Le plus ancien fait place au neuf.
            faits.push(json!({"k": "marqueur_retire", "m": miens[0]}));
        } else if e.marqueurs.len() >= MARQUEURS {
            return Err(non("marqueur.trop", "Il y a trop de marqueurs sur la carte."));
        }
        let m = e.dernier_marqueur.checked_add(1).ok_or_else(faux)?;
        let mut f = json!({"k": "marqueur", "m": m, "qui": moi, "x": x, "y": y, "z": z, "genre": genre, "fin": ms.saturating_add(duree * 1000)});
        if let Some(g) = groupe {
            f["g"] = json!(g);
        }
        faits.push(f);
        Ok(faits)
    }
}

impl Module for ModuleSocial {
    fn nom(&self) -> &str {
        "social"
    }

    fn version(&self) -> u32 {
        1
    }

    fn juger(&self, ctx: &Contexte, de: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        let (e, moi, ms) = (&self.etat, de.id, ctx.maintenant_ms);
        if e.rythme.get(&moi).is_some_and(|c| !c.permet(ms)) {
            return Err(non("social.vite", "Trop de demandes d'un coup : attendez un instant."));
        }
        let un = |f: Value| Ok(vec![f]);
        let k = quoi.get("k").and_then(Value::as_str).ok_or_else(faux)?;
        if matches!(k, "creer" | "inviter" | "accepter" | "marquer" | "pret") {
            ctx.agir(de)?;
        }
        match k {
            "creer" => {
                if e.groupe_de(&moi).is_some() {
                    return Err(non("groupe.deja", "Quittez d'abord votre groupe."));
                }
                if e.groupes.len() >= GROUPES {
                    return Err(non("groupe.trop", "Il y a trop de groupes."));
                }
                un(json!({"k": "groupe", "g": e.dernier_groupe.checked_add(1).ok_or_else(faux)?, "qui": moi}))
            }
            "inviter" => {
                let lui = joueur(quoi)?;
                let (n, g) = self.mon_groupe(&moi)?;
                if !ctx.qui(&lui).is_some_and(|p| p.present) {
                    return Err(non("groupe.absent", "Ce joueur n'est pas là."));
                }
                if g.membres.contains(&lui) {
                    return Err(non("groupe.membre", "Ce joueur est déjà dans le groupe."));
                }
                if g.invites.contains_key(&lui) {
                    return Err(non("groupe.invite", "Ce joueur est déjà invité."));
                }
                if g.membres.len() >= MEMBRES || g.invites.len() >= INVITATIONS {
                    return Err(non("groupe.plein", "Le groupe est plein."));
                }
                un(json!({"k": "invite", "g": n, "qui": lui, "par": moi, "fin": ms.saturating_add(INVITATION_MS)}))
            }
            k @ ("accepter" | "decliner") => {
                let n = numero(quoi, "g")?;
                let g = e.groupes.get(&n);
                if !g.and_then(|g| g.invites.get(&moi)).is_some_and(|&(_, fin)| !echu(fin, ms, INVITATION_MS)) {
                    return Err(non("groupe.sans_invitation", "Cette invitation n'existe plus."));
                }
                if k == "decliner" {
                    return un(json!({"k": "invitation_finie", "g": n, "qui": moi}));
                }
                if e.groupe_de(&moi).is_some() {
                    return Err(non("groupe.deja", "Quittez d'abord votre groupe."));
                }
                if g.is_some_and(|g| g.membres.len() >= MEMBRES) {
                    return Err(non("groupe.plein", "Le groupe est plein."));
                }
                un(json!({"k": "entre", "g": n, "qui": moi}))
            }
            "quitter" => un(json!({"k": "sorti", "g": self.mon_groupe(&moi)?.0, "qui": moi})),
            "ecarter" => {
                let lui = joueur(quoi)?;
                let (n, g) = self.mon_groupe(&moi)?;
                if g.chef != moi {
                    return Err(non("groupe.chef", "Seul le chef du groupe peut écarter quelqu'un."));
                }
                if lui == moi || !g.membres.contains(&lui) {
                    return Err(non("groupe.membre", "Ce joueur n'est pas dans votre groupe."));
                }
                un(json!({"k": "sorti", "g": n, "qui": lui}))
            }
            "marquer" => self.marquer(ms, moi, quoi),
            "effacer" => {
                let m = numero(quoi, "m")?;
                if !e.marqueurs.get(&m).is_some_and(|x| x.de == moi) {
                    return Err(non("marqueur.autre", "Ce marqueur n'est pas à vous."));
                }
                un(json!({"k": "marqueur_retire", "m": m}))
            }
            "pret" => un(json!({"k": "pret", "qui": moi, "oui": oui_non(quoi, "oui")?})),
            "passif" => {
                let actif = oui_non(quoi, "actif")?;
                if !self.passif_permis {
                    return Err(non("passif.interdit", "Le mode passif n'est pas permis dans cette partie."));
                }
                if e.en_combat(&moi, ms) {
                    return Err(non("passif.combat", "Impossible au milieu d'un combat."));
                }
                // Sinon l'etat enregistre deborderait ce que `restaurer` accepte.
                if actif && e.passifs.len() >= JOUEURS && !e.passifs.contains_key(&moi) {
                    return Err(non("passif.trop", "Trop de joueurs sont restés passifs dans cette partie."));
                }
                match (actif, e.passifs.get(&moi)) {
                    (true, None | Some(Some(_))) => un(json!({"k": "passif", "qui": moi, "actif": true})),
                    (false, Some(None)) => un(json!({"k": "passif_sortie", "qui": moi, "fin": ms.saturating_add(SORTIE_PASSIF_MS)})),
                    _ => Err(non("passif.deja", "C'est déjà fait.")),
                }
            }
            // Mon jeu dit que je me bats : cela ne retient que moi.
            "combat" => {
                if e.combats.len() >= JOUEURS && !e.combats.contains_key(&moi) {
                    return Err(faux());
                }
                un(json!({"k": "combat", "qui": moi, "fin": ms.saturating_add(COMBAT_MS)}))
            }
            "avatar" => {
                if e.tenues.contains_key(&moi) {
                    return Err(non("avatar.mission", "La mission impose votre tenue pour le moment."));
                }
                let a = Avatar::lire(quoi)?;
                a.valider(&self.catalogue)?;
                if e.avatars.len() >= JOUEURS && !e.avatars.contains_key(&moi) {
                    return Err(non("avatar.trop", "Trop d'apparences gardées dans cette partie."));
                }
                un(fait_apparence(&moi, a, false))
            }
            _ => Err(faux()),
        }
    }

    fn battre(&self, ctx: &Contexte) -> Vec<Value> {
        let (e, ms) = (&self.etat, ctx.maintenant_ms);
        let present = |id: &JoueurId| ctx.qui(id).is_some_and(|p| p.present);
        let mut f = Vec::new();
        for (n, g) in &e.groupes {
            for (qui, &(_, fin)) in &g.invites {
                if echu(fin, ms, INVITATION_MS) {
                    f.push(json!({"k": "invitation_finie", "g": n, "qui": qui}));
                }
            }
            if !present(&g.chef)
                && let Some(suivant) = g.membres.iter().find(|m| present(m)) {
                f.push(json!({"k": "chef", "g": n, "qui": suivant}));
            }
        }
        for (m, x) in &e.marqueurs {
            if echu(x.fin_ms, ms, MARQUEUR_S * 1000) {
                f.push(json!({"k": "marqueur_retire", "m": m}));
            }
        }
        for qui in e.prets.iter().filter(|q| !present(q)) {
            f.push(json!({"k": "pret", "qui": qui, "oui": false}));
        }
        for (qui, sortie) in &e.passifs {
            let fini = sortie.is_some_and(|fin| echu(fin, ms, SORTIE_PASSIF_MS) && !e.en_combat(qui, ms));
            if fini || !self.passif_permis {
                f.push(json!({"k": "passif", "qui": qui, "actif": false}));
            }
        }
        for qui in &e.a_dire {
            let tenue = e.tenues.get(qui);
            let a = tenue.or_else(|| e.avatars.get(qui)).copied().unwrap_or_default();
            f.push(fait_apparence(qui, a, tenue.is_some()));
        }
        f
    }

    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        let (q, e) = (&f.quoi, &mut self.etat);
        match q.get("k").and_then(Value::as_str).ok_or_else(faux)? {
            "groupe" => {
                let (n, chef) = (numero(q, "g")?, joueur(q)?);
                e.dernier_groupe = e.dernier_groupe.max(n);
                e.groupes.insert(n, Groupe { chef, membres: vec![chef], invites: BTreeMap::new() });
            }
            "invite" => {
                let (n, qui, fin) = (numero(q, "g")?, joueur(q)?, q["fin"].as_u64().ok_or_else(faux)?);
                let par = q["par"].as_str().ok_or_else(faux)?.parse()?;
                if let Some(g) = e.groupes.get_mut(&n) {
                    g.invites.insert(qui, (par, fin));
                }
            }
            "invitation_finie" => {
                let (n, qui) = (numero(q, "g")?, joueur(q)?);
                if let Some(g) = e.groupes.get_mut(&n) {
                    g.invites.remove(&qui);
                }
            }
            "entre" => {
                let (n, qui) = (numero(q, "g")?, joueur(q)?);
                if let Some(g) = e.groupes.get_mut(&n) {
                    g.invites.remove(&qui);
                    g.membres.push(qui);
                }
            }
            "sorti" => {
                let (n, qui) = (numero(q, "g")?, joueur(q)?);
                e.retirer_membre(n, &qui);
            }
            "chef" => {
                let (n, qui) = (numero(q, "g")?, joueur(q)?);
                if let Some(g) = e.groupes.get_mut(&n) {
                    g.chef = qui;
                }
            }
            "marqueur" => {
                let n = numero(q, "m")?;
                let m = Marqueur {
                    de: joueur(q)?,
                    x: coord(q, "x")?,
                    y: coord(q, "y")?,
                    z: coord(q, "z")?,
                    genre: q["genre"].as_u64().ok_or_else(faux)?,
                    groupe: q.get("g").map(|_| numero(q, "g")).transpose()?,
                    fin_ms: q["fin"].as_u64().ok_or_else(faux)?,
                };
                e.dernier_marqueur = e.dernier_marqueur.max(n);
                e.marqueurs.insert(n, m);
            }
            "marqueur_retire" => {
                e.marqueurs.remove(&numero(q, "m")?);
            }
            "pret" => {
                let qui = joueur(q)?;
                if oui_non(q, "oui")? {
                    e.prets.insert(qui);
                } else {
                    e.prets.remove(&qui);
                }
            }
            "passif" => {
                let qui = joueur(q)?;
                if oui_non(q, "actif")? {
                    e.passifs.insert(qui, None);
                } else {
                    e.passifs.remove(&qui);
                }
            }
            "passif_sortie" => {
                e.passifs.insert(joueur(q)?, Some(q["fin"].as_u64().ok_or_else(faux)?));
            }
            "combat" => {
                e.combats.retain(|_, &mut fin| !echu(fin, f.ms, COMBAT_MS));
                e.combats.insert(joueur(q)?, q["fin"].as_u64().ok_or_else(faux)?);
            }
            "apparence" => {
                let qui = joueur(q)?;
                // Dit par `battre` (sans auteur) : la tenue d'une mission est deja dans l'etat.
                if f.par.is_some() {
                    let mut o = q.as_object().ok_or_else(faux)?.clone();
                    o.remove("qui");
                    o.remove("imposee");
                    e.avatars.insert(qui, Avatar::lire(&Value::Object(o))?);
                }
                e.a_dire.remove(&qui);
            }
            _ => return Err(faux()),
        }
        if let Some(qui) = f.par {
            e.rythme.retain(|_, c| c.active(f.ms));
            e.rythme.entry(qui).or_insert_with(|| Cadence::nouvelle(DEMANDES, 10_000)).noter(f.ms);
        }
        Ok(())
    }

    /// La mission impose ou rend une tenue ; la mission et le monde disent qui se bat ; la mission remet les « prets » a zero.
    fn verifier_effet(&self, source: &str, effet: &Value) -> Result<(), Refus> {
        let refus = || non("effet.refuse", "Ce changement n'est pas permis.");
        let place = |deja: bool, n: usize| if deja || n < JOUEURS { Ok(()) } else { Err(refus()) };
        match (source, effet.get("k").and_then(Value::as_str)) {
            ("mission", Some("tenue")) => {
                let qui = joueur(effet)?;
                Avatar::lire(effet.get("avatar").ok_or_else(faux)?)?;
                place(self.etat.tenues.contains_key(&qui), self.etat.tenues.len())
            }
            // Sans « qui » : tout le monde.
            ("mission", Some("tenue_rendue")) => effet.get("qui").map_or(Ok(()), |_| joueur(effet).map(drop)),
            ("mission", Some("prets_remis")) => Ok(()),
            ("mission" | "monde", Some("combat")) => {
                let qui = joueur(effet)?;
                place(self.etat.combats.contains_key(&qui), self.etat.combats.len())
            }
            _ => Err(refus()),
        }
    }

    fn appliquer_effet(&mut self, f: &Fait, effet: &Value) -> Result<(), Refus> {
        let e = &mut self.etat;
        match effet.get("k").and_then(Value::as_str).ok_or_else(faux)? {
            "tenue" => {
                let qui = joueur(effet)?;
                e.tenues.insert(qui, Avatar::lire(&effet["avatar"])?);
                e.a_dire.insert(qui);
            }
            "tenue_rendue" => {
                let rendus: Vec<JoueurId> = match effet.get("qui") {
                    Some(_) => vec![joueur(effet)?],
                    None => e.tenues.keys().copied().collect(),
                };
                for qui in rendus {
                    if e.tenues.remove(&qui).is_some() {
                        e.a_dire.insert(qui);
                    }
                }
            }
            "prets_remis" => e.prets.clear(),
            "combat" => {
                e.combats.retain(|_, &mut fin| !echu(fin, f.ms, COMBAT_MS));
                e.combats.insert(joueur(effet)?, f.ms.saturating_add(COMBAT_MS));
            }
            _ => return Err(faux()),
        }
        Ok(())
    }

    fn instantane(&self) -> Value {
        serde_json::to_value(&self.etat).expect("un etat s'ecrit toujours")
    }

    fn montrer(&self) -> Vec<Value> {
        let e = &self.etat;
        let mut f = Vec::new();
        for (n, g) in &e.groupes {
            f.push(json!({"k": "groupe", "g": n, "qui": g.chef}));
            f.extend(g.membres.iter().filter(|m| **m != g.chef).map(|qui| json!({"k": "entre", "g": n, "qui": qui})));
            f.extend(g.invites.iter().map(|(qui, (par, fin))| json!({"k": "invite", "g": n, "qui": qui, "par": par, "fin": fin})));
        }
        for (n, x) in &e.marqueurs {
            let mut v = json!({"k": "marqueur", "m": n, "qui": x.de, "x": x.x, "y": x.y, "z": x.z, "genre": x.genre, "fin": x.fin_ms});
            if let Some(g) = x.groupe {
                v["g"] = json!(g);
            }
            f.push(v);
        }
        f.extend(e.prets.iter().map(|qui| json!({"k": "pret", "qui": qui, "oui": true})));
        for (qui, sortie) in &e.passifs {
            f.push(json!({"k": "passif", "qui": qui, "actif": true}));
            if let Some(fin) = sortie {
                f.push(json!({"k": "passif_sortie", "qui": qui, "fin": fin}));
            }
        }
        let habilles: BTreeSet<&JoueurId> = e.avatars.keys().chain(e.tenues.keys()).collect();
        for qui in habilles {
            let tenue = e.tenues.get(qui);
            if let Some(&a) = tenue.or_else(|| e.avatars.get(qui)) {
                f.push(fait_apparence(qui, a, tenue.is_some()));
            }
        }
        f
    }

    fn restaurer(&mut self, version: u32, etat: &Value) -> Result<(), Refus> {
        if etat.is_null() {
            self.etat = Etat::default();
            return Ok(());
        }
        let abime = || non("social.abime", "Les groupes enregistrés sont illisibles.");
        if version != 1 {
            return Err(non("social.version", "Cette partie vient d'une autre version."));
        }
        let lu = Etat::deserialize(etat).map_err(|_| abime())?;
        if !lu.dans_les_bornes() {
            return Err(abime());
        }
        self.etat = lu;
        Ok(())
    }
}
