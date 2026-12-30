// SPDX-License-Identifier: GPL-3.0-or-later
//! Le module « campagne » du registre.
//!
//! Ce qu'un joueur demande (`k`) : `renommer{nom}`, `regler{combat, passif_permis, caisse_ouverte}`, `inviter{joueur, nom, role}`, `desinviter{joueur}`,
//! `accepter`, `refuser`, `se_nommer{nom}`, `role{joueur, role}`, `retirer{joueur}` (soi-meme : partir), `virer{depuis, vers, montant}`,
//! `donner{objet, nombre, depuis, vers}`, `utiliser{objet, nombre}`. `depuis` et `vers` : « commun » ou un joueur.
//!
//! Ce qui en sort dit toujours la NOUVELLE valeur, a plat, pour le jeu : `argent{de, nom, total}`, `objet{de, nom, objet, nombre}`, `unique{objet, de, nom}`,
//! `membre{joueur, nom, role}`, `parti{joueur, nom}`, `invitation{…}`, `sans_invitation{joueur}`, `nom{nom}`, `reglages{…}`. `montrer` redit la meme chose,
//! avec `mission{mission}` et `progres{nom, valeur}`, et les invitations en attente. Une invitation ne vaut que ce que son auteur peut encore donner.
//!
//! Ce que les autres modules donnent (`effets`, « module » : « campagne ») :
//!   recompense {cle, argent, parts?: [{joueur, part}], mission?}   parts en pour cent, 100 en tout, sinon tout a la caisse ; le reste de la division aussi
//!   objet {cle, objet, nombre?, pour?} ; unique {cle, objet, pour?} ; progres {nom, valeur} ; payer {cle, argent, qui} (jamais un mod)
//! Une cle ne paie qu'une fois, dans un seul fait. Un mod (« mod:<id> ») ne touche que ce qui porte son nom, et donne peu.
use crate::etat::{
    ARGENT_MAX, Affaires, CLES_MAX, Campagne, Compte, ELEMENTS_MAX, HORS_MAX, Invitation, MEMBRES_MAX, MOD_TOTAL_MAX, MODULE, Membre, NOMBRE_MAX, Reglages,
    VERSION, Valeur, bon_nom, mod_de, peut_donner, titre,
};
use hnh_contrat::{Combat, Contexte, Fait, Id, JoueurId, Module, Participant, Refus, Role, nom_propre};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const GAIN_MAX: u64 = 10_000_000;
/// Un mod, par recompense.
const MOD_GAIN_MAX: u64 = 10_000;
/// Les seuls motifs qui peuvent attendre le point suivant (`Coffre::enregistrer`) : tout autre dit un objectif reussi ou une recompense.
pub(crate) const MEMBRES: &str = "Membres modifiés";
pub(crate) const REGLAGES: &str = "Réglages modifiés";
const MOD_NOMBRE_MAX: u32 = 99;
const MOD_CLES_MAX: usize = 1_000;
const MOD_PROGRES_MAX: usize = 64;
/// Un fait porte 16 effets au plus : de la place pour eux tous.
const MARGE: usize = 64;

fn non(code: &str, texte: impl Into<String>) -> Refus {
    Refus::nouveau(code, texte)
}

fn lire<T: DeserializeOwned>(v: Value) -> Result<T, Refus> {
    serde_json::from_value(v).map_err(|e| non("campagne.demande", format!("Demande mal écrite ({e}).")))
}

fn un() -> u32 {
    1
}

fn commun() -> Compte {
    Compte::Commun
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
enum Demande {
    Renommer { nom: String },
    Regler { combat: Combat, passif_permis: bool, caisse_ouverte: bool },
    Inviter { joueur: JoueurId, nom: String, role: Role },
    Desinviter { joueur: JoueurId },
    Accepter {},
    Refuser {},
    SeNommer { nom: String },
    Role { joueur: JoueurId, role: Role },
    Retirer { joueur: JoueurId },
    Virer { depuis: Compte, vers: Compte, montant: u64 },
    Donner {
        objet: String,
        #[serde(default = "un")]
        nombre: u32,
        depuis: Compte,
        vers: Compte,
    },
    Utiliser {
        objet: String,
        #[serde(default = "un")]
        nombre: u32,
    },
}

/// Un fait, ou une ligne de `montrer` : la nouvelle valeur de quelque chose.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
enum Dit {
    Nom { nom: String },
    Reglages { combat: Combat, passif_permis: bool, caisse_ouverte: bool },
    /// Membre, neuf ou deja la : son nom et son role maintenant.
    Membre { joueur: JoueurId, nom: String, role: Role },
    Parti { joueur: JoueurId, nom: String },
    Invitation { joueur: JoueurId, nom: String, role: Role, par: JoueurId },
    SansInvitation { joueur: JoueurId },
    Argent { de: Compte, nom: String, total: u64 },
    Objet { de: Compte, nom: String, objet: String, nombre: u32 },
    Unique { objet: String, de: Compte, nom: String },
    /// Pour l'ecran seulement : la progression ne change que par `effets`.
    Mission { mission: String },
    Progres { nom: String, valeur: Valeur },
    /// Ce PC prend la suite de l'hote d'avant.
    Heberger { fil: Id, par: JoueurId },
}

impl Dit {
    fn ligne(&self) -> Value {
        serde_json::to_value(self).expect("un fait s'ecrit toujours")
    }

    /// Ce qui change les membres, les invitations, les droits ou les reglages demande un point : l'ami qui vient d'accepter peut alors recevoir sa
    /// copie, et chacun sait que ca vient de l'hote d'aujourd'hui, pas de celui qui prendra sa suite.
    /// Pas un nom seul : un simple membre change le sien aussi souvent qu'il veut.
    fn fait(&self, avant: &Campagne) -> Value {
        let mut v = self.ligne();
        match self {
            Self::Membre { joueur, role, .. } if avant.role(joueur) == *role => {}
            Self::Membre { .. } | Self::Parti { .. } | Self::Invitation { .. } => v["enregistrer"] = json!(MEMBRES),
            Self::Nom { .. } | Self::Reglages { .. } => v["enregistrer"] = json!(REGLAGES),
            _ => {}
        }
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    joueur: JoueurId,
    part: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
enum Effet {
    Recompense {
        cle: String,
        argent: u64,
        #[serde(default)]
        parts: Vec<Part>,
        #[serde(default)]
        mission: Option<String>,
    },
    Payer { cle: String, argent: u64, qui: Compte },
    Objet {
        cle: String,
        objet: String,
        #[serde(default = "un")]
        nombre: u32,
        #[serde(default = "commun")]
        pour: Compte,
    },
    Unique {
        cle: String,
        objet: String,
        #[serde(default = "commun")]
        pour: Compte,
    },
    Progres { nom: String, valeur: Valeur },
}

impl Effet {
    /// Lu et borne, sans regarder l'etat : ce que l'hote refuse d'ecrire et ce que les autres refusent de croire.
    fn lire(source: &str, v: &Value) -> Result<Self, Refus> {
        let mut v = v.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("module");
        }
        let mut e: Self = serde_json::from_value(v).map_err(|e| non("effet.faux", format!("Effet mal écrit ({e}).")))?;
        // La cle d'une mission dit laquelle : « mission/<id>/<fois> ».
        if let Self::Recompense { cle, mission: m @ None, .. } = &mut e
            && source == "mission"
        {
            *m = cle.strip_prefix("mission/").and_then(|r| r.split('/').next()).map(str::to_owned);
        }
        let un_mod = source.starts_with("mod:");
        let refus = |t: String| Err(non("effet.refuse", t));
        if !un_mod && !matches!(source, "mission" | "monde") {
            return refus(format!("« {source} » ne donne rien dans une campagne."));
        }
        if !e.cle().is_none_or(bon_nom) {
            return refus("Récompense sans clé lisible.".into());
        }
        // Un mod ne touche que ce qui porte son nom, et le jeu ne touche pas aux affaires d'un mod.
        if let Some(n) = e.nom() {
            let a_lui = if un_mod { n.strip_prefix(source).is_some_and(|r| r.is_empty() || r.len() > 1 && r.starts_with(':')) } else { mod_de(n).is_none() };
            if !bon_nom(n) || !a_lui {
                return refus(format!("« {source} » ne peut pas toucher à « {} ».", n.chars().take(80).collect::<String>()));
            }
        }
        let (gain, nombres) = if un_mod { (MOD_GAIN_MAX, MOD_NOMBRE_MAX) } else { (GAIN_MAX, NOMBRE_MAX) };
        match &e {
            Self::Recompense { argent, parts, .. } => {
                let mut vus = BTreeSet::new();
                let total: u32 = parts.iter().map(|p| u32::from(p.part)).sum();
                if parts.len() > MEMBRES_MAX || !parts.is_empty() && total != 100 || !parts.iter().all(|p| vus.insert(p.joueur)) {
                    return refus("Les parts doivent faire 100 en tout, une par joueur.".into());
                }
                if *argent > gain {
                    return refus(format!("« {source} » donne trop d'argent d'un coup."));
                }
            }
            Self::Payer { argent, .. } if un_mod || *argent > gain => return refus(format!("« {source} » ne peut pas prendre cet argent.")),
            Self::Objet { nombre, .. } if !(1..=nombres).contains(nombre) => return refus(format!("« {source} » donne trop d'objets d'un coup.")),
            Self::Progres { valeur: Valeur::Texte(t), .. } if t.len() > 200 => return refus("Texte trop long.".into()),
            _ => {}
        }
        Ok(e)
    }

    fn cle(&self) -> Option<&str> {
        match self {
            Self::Recompense { cle, .. } | Self::Payer { cle, .. } | Self::Objet { cle, .. } | Self::Unique { cle, .. } => Some(cle),
            Self::Progres { .. } => None,
        }
    }

    /// Ce que cet effet nomme : un objet, une mission, un compteur.
    fn nom(&self) -> Option<&str> {
        match self {
            Self::Recompense { mission, .. } => mission.as_deref(),
            Self::Objet { objet, .. } | Self::Unique { objet, .. } => Some(objet),
            Self::Progres { nom, .. } => Some(nom),
            Self::Payer { .. } => None,
        }
    }
}

/// La campagne ouverte dans cette partie ; aucune tant que le registre n'en restaure pas une.
pub struct ModuleCampagne {
    moi: JoueurId,
    etat: Campagne,
}

impl ModuleCampagne {
    /// `moi` : le joueur de ce PC.
    pub fn nouveau(moi: JoueurId) -> Self {
        Self { moi, etat: Campagne::default() }
    }

    pub(crate) fn avec(moi: JoueurId, etat: Campagne) -> Self {
        Self { moi, etat }
    }

    pub fn campagne(&self) -> &Campagne {
        &self.etat
    }
}

impl Module for ModuleCampagne {
    fn nom(&self) -> &str {
        MODULE
    }

    fn version(&self) -> u32 {
        VERSION
    }

    fn juger(&self, _: &Contexte, de: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        Ok(self.etat.juger(de, lire(quoi.clone())?)?.iter().map(|d| d.fait(&self.etat)).collect())
    }

    /// Ce PC est l'hote (lui seul bat) et l'etat dit encore que c'est un autre : il prend la suite, une fois.
    fn battre(&self, _: &Contexte) -> Vec<Value> {
        let suite = self.etat.hotes.as_ref().is_some_and(|h| h.par != self.moi) && self.etat.droits(&self.moi).heberger;
        if suite { vec![Dit::Heberger { fil: Id::tire(), par: self.moi }.fait(&self.etat)] } else { Vec::new() }
    }

    fn appliquer(&mut self, fait: &Fait) -> Result<(), Refus> {
        let mut quoi = fait.quoi.clone();
        if let Some(o) = quoi.as_object_mut() {
            o.remove("enregistrer");
        }
        let mut neuf = self.etat.clone();
        neuf.dire(lire(quoi)?, fait.seq)?;
        neuf.verifier()?;
        self.etat = neuf;
        Ok(())
    }

    fn verifier_effet(&self, source: &str, effet: &Value) -> Result<(), Refus> {
        self.etat.permettre(source, &Effet::lire(source, effet)?)
    }

    fn appliquer_effet(&mut self, fait: &Fait, effet: &Value) -> Result<(), Refus> {
        let e = Effet::lire(&fait.module, effet)?;
        // Le meme effet ecrit deux fois dans un fait ne compte qu'une fois.
        let tous = fait.effets()?;
        let ici = tous.iter().position(|(_, x)| std::ptr::eq(*x, effet)).unwrap_or(0);
        if !tous[..ici].contains(&(MODULE, effet)) {
            self.etat.verser(&fait.module, fait.seq, e);
        }
        Ok(())
    }

    fn instantane(&self) -> Value {
        serde_json::to_value(&self.etat).expect("un etat s'ecrit toujours")
    }

    fn montrer(&self) -> Vec<Value> {
        self.etat.montrer().iter().map(Dit::ligne).collect()
    }

    fn restaurer(&mut self, version: u32, etat: &Value) -> Result<(), Refus> {
        self.etat = if etat.is_null() { Campagne::default() } else { Campagne::lire(version, etat)? };
        Ok(())
    }
}

fn sous_droit(oui: bool, texte: &str) -> Result<(), Refus> {
    if oui { Ok(()) } else { Err(non("campagne.droit", texte)) }
}

impl Campagne {
    /// Chez l'hote : ce que cette demande change, ou pourquoi non.
    fn juger(&self, de: &Participant, d: Demande) -> Result<Vec<Dit>, Refus> {
        let moi = de.id;
        if self.id.is_none() {
            return Err(non("campagne.aucune", "Aucune campagne n'est ouverte."));
        }
        // Repondre a une invitation ne demande que d'etre l'invite.
        if let Demande::Accepter {} | Demande::Refuser {} = d {
            let i = self.invitations.get(&moi).ok_or_else(|| non("campagne.invitation", "Personne ne t'a invité dans cette campagne."))?;
            return Ok(vec![if let Demande::Accepter {} = d {
                // Celui qui l'a faite a pu partir, ou perdre ce droit, depuis.
                if !peut_donner(self.role(&i.par), i.role) {
                    return Err(non("campagne.invitation", "Cette invitation ne vaut plus : celui qui l'a faite n'a plus ce droit. Demandes-en une autre."));
                }
                Dit::Membre { joueur: moi, nom: nom_propre(&de.nom)?, role: i.role }
            } else {
                Dit::SansInvitation { joueur: moi }
            }]);
        }
        // Un inconnu n'a aucun droit, meme avec l'identite d'un membre : c'est l'hote qui l'a fait entrer ainsi.
        let role = if de.role == Role::Inconnu { Role::Inconnu } else { self.role(&moi) };
        sous_droit(role != Role::Inconnu, "Seuls les membres de la campagne peuvent faire ça.")?;
        let (droits, roi) = (role.droits(), role == Role::Proprietaire);
        let cible = |j: &JoueurId| self.membres.get(j).ok_or_else(|| non("campagne.absent", "Ce joueur n'est pas membre de la campagne."));
        // On garde toujours un proprietaire, et seul un proprietaire touche a un proprietaire.
        let toucher = |m: &Membre| {
            sous_droit(m.role != Role::Proprietaire || roi, "Seul un propriétaire peut faire ça.")?;
            if m.role == Role::Proprietaire && self.proprietaires() == 1 {
                return Err(non("campagne.dernier", "Il faut au moins un propriétaire : nomme quelqu'un d'autre d'abord."));
            }
            Ok(())
        };
        Ok(match d {
            Demande::Accepter {} | Demande::Refuser {} => Vec::new(),
            Demande::Renommer { nom } => {
                sous_droit(droits.gerer, "Seul un gérant change le nom de la campagne.")?;
                let nom = titre(&nom)?;
                if nom == self.nom { Vec::new() } else { vec![Dit::Nom { nom }] }
            }
            Demande::Regler { combat, passif_permis, caisse_ouverte } => {
                sous_droit(droits.gerer, "Seul un gérant change les réglages.")?;
                let deja = self.commun.reglages == Reglages { combat, passif_permis, caisse_ouverte };
                if deja { Vec::new() } else { vec![Dit::Reglages { combat, passif_permis, caisse_ouverte }] }
            }
            Demande::Inviter { joueur, nom, role: r } => {
                sous_droit(peut_donner(role, r), "Tu ne peux pas inviter quelqu'un avec ce rôle.")?;
                if self.membres.contains_key(&joueur) {
                    return Err(non("campagne.deja", "Ce joueur est déjà dans la campagne."));
                }
                if self.membres.len() + self.invitations.len() >= MEMBRES_MAX {
                    return Err(non("campagne.pleine", "Cette campagne est pleine."));
                }
                vec![Dit::Invitation { joueur, nom: nom_propre(&nom)?, role: r, par: moi }]
            }
            Demande::Desinviter { joueur } => {
                let i = self.invitations.get(&joueur).ok_or_else(|| non("campagne.invitation", "Ce joueur n'a pas d'invitation."))?;
                sous_droit(droits.gerer || i.par == moi, "Seul un gérant retire l'invitation d'un autre.")?;
                vec![Dit::SansInvitation { joueur }]
            }
            Demande::SeNommer { nom } => {
                let nom = nom_propre(&nom)?;
                if nom == cible(&moi)?.nom { Vec::new() } else { vec![Dit::Membre { joueur: moi, nom, role }] }
            }
            Demande::Role { joueur, role: r } => {
                sous_droit(droits.gerer, "Seul un gérant change les rôles.")?;
                sous_droit(r != Role::Inconnu && (r != Role::Proprietaire || roi), "Tu ne peux pas donner ce rôle.")?;
                let m = cible(&joueur)?;
                if r == m.role {
                    return Ok(Vec::new());
                }
                toucher(m)?;
                vec![Dit::Membre { joueur, nom: m.nom.clone(), role: r }]
            }
            Demande::Retirer { joueur } => {
                sous_droit(joueur == moi || droits.gerer, "Seul un gérant retire quelqu'un.")?;
                let m = cible(&joueur)?;
                toucher(m)?;
                if self.hors.len() >= HORS_MAX {
                    return Err(non("campagne.pleine", "Trop de joueurs sont déjà partis de cette campagne."));
                }
                vec![Dit::Parti { joueur, nom: m.nom.clone() }]
            }
            Demande::Virer { depuis, vers, montant } => {
                self.prendre(moi, role, &depuis)?;
                let (a, b) = (self.argent(&depuis)?, self.argent(&vers)?);
                if depuis == vers || montant == 0 {
                    return Err(non("campagne.demande", "Rien à déplacer."));
                }
                let a = a.checked_sub(montant).ok_or_else(|| non("campagne.argent", "Il n'y a pas assez d'argent."))?;
                let b = b.checked_add(montant).filter(|b| *b <= ARGENT_MAX).ok_or_else(|| non("campagne.argent", "Ce compte est plein."))?;
                vec![self.dit_argent(depuis, a), self.dit_argent(vers, b)]
            }
            Demande::Donner { objet, nombre, depuis, vers } => {
                self.prendre(moi, role, &depuis)?;
                self.sac(&vers)?;
                self.present(&objet)?;
                if depuis == vers || nombre == 0 {
                    return Err(non("campagne.demande", "Rien à déplacer."));
                }
                if let Some(chez) = self.commun.uniques.get(&objet) {
                    if *chez != depuis || nombre != 1 {
                        return Err(pas_la());
                    }
                    return Ok(vec![Dit::Unique { objet, de: vers, nom: self.nom_de(&vers) }]);
                }
                let a = self.combien(&depuis, &objet)?.checked_sub(nombre).ok_or_else(pas_la)?;
                let b = self.combien(&vers, &objet)?.checked_add(nombre).filter(|b| *b <= NOMBRE_MAX);
                let b = b.filter(|_| self.sac(&vers).is_ok_and(|s| s.len() < ELEMENTS_MAX)).ok_or_else(|| non("campagne.objet", "Ce sac est plein."))?;
                vec![self.dit_objet(depuis, &objet, a), self.dit_objet(vers, &objet, b)]
            }
            Demande::Utiliser { objet, nombre } => {
                self.present(&objet)?;
                let a = self.combien(&Compte::Joueur(moi), &objet)?.checked_sub(nombre).filter(|_| nombre > 0).ok_or_else(pas_la)?;
                vec![self.dit_objet(Compte::Joueur(moi), &objet, a)]
            }
        })
    }

    /// Chacun prend dans ses affaires ; dans la caisse, un gerant, ou un membre si l'hote l'a ouverte.
    fn prendre(&self, moi: JoueurId, role: Role, c: &Compte) -> Result<(), Refus> {
        match c {
            Compte::Commun => sous_droit(role.droits().gerer || role == Role::Membre && self.commun.reglages.caisse_ouverte, "La caisse commune est réservée aux gérants."),
            Compte::Joueur(j) => sous_droit(*j == moi, "Ce n'est pas à toi."),
        }
    }

    fn present(&self, objet: &str) -> Result<(), Refus> {
        if self.disponible(objet) { Ok(()) } else { Err(non("campagne.objet", "Le mod de cet objet n'est pas chargé : l'objet attend à part.")) }
    }

    fn argent(&self, c: &Compte) -> Result<u64, Refus> {
        match c {
            Compte::Commun => Ok(self.commun.argent),
            Compte::Joueur(j) => self.membres.get(j).map(|m| m.affaires.argent).ok_or_else(pas_membre),
        }
    }

    fn sac(&self, c: &Compte) -> Result<&BTreeMap<String, u32>, Refus> {
        match c {
            Compte::Commun => Ok(&self.commun.objets),
            Compte::Joueur(j) => self.membres.get(j).map(|m| &m.affaires.objets).ok_or_else(pas_membre),
        }
    }

    fn combien(&self, c: &Compte, objet: &str) -> Result<u32, Refus> {
        Ok(self.sac(c)?.get(objet).copied().unwrap_or(0))
    }

    fn dit_argent(&self, de: Compte, total: u64) -> Dit {
        Dit::Argent { de, nom: self.nom_de(&de), total }
    }

    fn dit_objet(&self, de: Compte, objet: &str, nombre: u32) -> Dit {
        Dit::Objet { de, nom: self.nom_de(&de), objet: objet.to_owned(), nombre }
    }

    /// Chez tous : la nouvelle valeur. L'appelant verifie l'etat entier ensuite.
    fn dire(&mut self, d: Dit, seq: u64) -> Result<(), Refus> {
        match d {
            Dit::Nom { nom } => self.nom = nom,
            Dit::Reglages { combat, passif_permis, caisse_ouverte } => self.commun.reglages = Reglages { combat, passif_permis, caisse_ouverte },
            Dit::Membre { joueur, nom, role } => {
                let invite_par = self.invitations.remove(&joueur).map(|i| i.par);
                if let Some(m) = self.membres.get_mut(&joueur) {
                    (m.nom, m.role) = (nom, role);
                } else {
                    let affaires = self.hors.remove(&joueur).unwrap_or_default();
                    self.membres.insert(joueur, Membre { nom, role, invite_par, affaires });
                }
                self.oublier_ses_invitations(joueur);
            }
            Dit::Parti { joueur, .. } => self.partir(joueur),
            Dit::Invitation { joueur, nom, role, par } => {
                self.invitations.insert(joueur, Invitation { nom, role, par });
            }
            Dit::SansInvitation { joueur } => {
                self.invitations.remove(&joueur);
            }
            Dit::Argent { de: Compte::Commun, total, .. } => self.commun.argent = total,
            Dit::Argent { de: Compte::Joueur(j), total, .. } => self.membres.get_mut(&j).ok_or_else(pas_membre)?.affaires.argent = total,
            Dit::Objet { de, objet, nombre, .. } => {
                let sac = match de {
                    Compte::Commun => &mut self.commun.objets,
                    Compte::Joueur(j) => &mut self.membres.get_mut(&j).ok_or_else(pas_membre)?.affaires.objets,
                };
                if nombre == 0 { sac.remove(&objet) } else { sac.insert(objet, nombre) };
            }
            Dit::Unique { objet, de, .. } => {
                self.commun.uniques.insert(objet, de);
            }
            Dit::Heberger { fil, par } => self.passer_a(fil, par, seq.saturating_sub(1)),
            Dit::Mission { .. } | Dit::Progres { .. } => return Err(non("campagne.fait", "Ce fait n'existe pas.")),
        }
        Ok(())
    }

    /// Chez l'hote : cet effet peut-il avoir lieu ? Une cle deja payee, oui : elle ne fera rien.
    fn permettre(&self, source: &str, e: &Effet) -> Result<(), Refus> {
        let refus = |t: String| Err(non("effet.refuse", t));
        let a_lui = |m: &BTreeMap<String, u64>, debut: &str| m.keys().filter(|k| k.starts_with(debut)).count();
        let un_mod = source.starts_with("mod:");
        if let Some(c) = e.cle() {
            if self.payees.contains_key(&format!("{source}/{c}")) {
                return Ok(());
            }
            if self.payees.len() >= CLES_MAX - MARGE || un_mod && a_lui(&self.payees, &format!("{source}/")) >= MOD_CLES_MAX {
                return refus(format!("« {source} » a déjà donné trop de récompenses."));
            }
        }
        match e {
            Effet::Recompense { argent, .. } => {
                if un_mod && self.dons.get(source).copied().unwrap_or(0) + argent > MOD_TOTAL_MAX {
                    return refus(format!("« {source} » a déjà donné tout ce qu'un mod peut donner."));
                }
            }
            Effet::Payer { argent, qui, .. } => {
                if self.argent(qui)? < *argent {
                    return Err(non("campagne.argent", "Il n'y a pas assez d'argent."));
                }
            }
            Effet::Objet { objet, nombre, pour, .. } => {
                let sac = match pour {
                    Compte::Commun => Some(&self.commun.objets),
                    Compte::Joueur(j) => self.membres.get(j).map(|m| &m.affaires).or_else(|| self.hors.get(j)).map(|a| &a.objets),
                };
                let (deja, sortes) = sac.map_or((0, 0), |s| (s.get(objet).copied().unwrap_or(0), s.len()));
                if self.commun.uniques.contains_key(objet) || deja + nombre > NOMBRE_MAX || sortes >= ELEMENTS_MAX - MARGE {
                    return Err(non("campagne.objet", "Ce sac est plein."));
                }
            }
            Effet::Unique { objet, .. } => {
                if self.commun.uniques.contains_key(objet) {
                    return Err(non("campagne.unique", "Cet objet unique a déjà été trouvé."));
                }
                if self.commun.uniques.len() >= ELEMENTS_MAX - MARGE {
                    return refus("Trop d'objets uniques.".into());
                }
            }
            Effet::Progres { nom, .. } => {
                let p = &self.commun.progres;
                let de_mod = || p.keys().filter(|k| mod_de(k) == Some(source)).count();
                if !p.contains_key(nom) && (p.len() >= ELEMENTS_MAX - MARGE || un_mod && de_mod() >= MOD_PROGRES_MAX) {
                    return refus(format!("« {source} » retient trop de choses."));
                }
            }
        }
        Ok(())
    }

    /// Chez tous. Ne refuse plus rien : plusieurs effets d'un meme fait peuvent se gener, chaque borne tient quand meme.
    fn verser(&mut self, source: &str, seq: u64, e: Effet) {
        if source.starts_with("mod:") {
            // Il vient d'agir : il est la.
            self.mods.insert(source.to_owned());
        }
        if let Some(c) = e.cle() {
            // Une cle est payee par un seul fait ; dans ce fait, plusieurs effets peuvent la partager.
            let c = format!("{source}/{c}");
            let place = self.payees.len() < CLES_MAX || self.payees.contains_key(&c);
            if !place || *self.payees.entry(c).or_insert(seq) != seq {
                return;
            }
        }
        match e {
            Effet::Recompense { mut argent, parts, mission, .. } => {
                if source.starts_with("mod:") {
                    let donne = self.dons.entry(source.to_owned()).or_default();
                    argent = argent.min(MOD_TOTAL_MAX.saturating_sub(*donne));
                    *donne += argent;
                }
                let mut reste = argent;
                for p in &parts {
                    let part = argent * u64::from(p.part) / 100;
                    if let Some(a) = self.affaires_de(p.joueur) {
                        a.argent = (a.argent + part).min(ARGENT_MAX);
                        reste -= part;
                        if let Some(m) = &mission {
                            noter(&mut a.missions, m, seq);
                        }
                    }
                }
                self.commun.argent = (self.commun.argent + reste).min(ARGENT_MAX);
                if let Some(m) = &mission {
                    noter(&mut self.commun.missions, m, seq);
                }
            }
            Effet::Payer { argent, qui, .. } => {
                let caisse = match qui {
                    Compte::Commun => Some(&mut self.commun.argent),
                    Compte::Joueur(j) => self.membres.get_mut(&j).map(|m| &mut m.affaires.argent),
                };
                if let Some(c) = caisse {
                    *c = c.saturating_sub(argent);
                }
            }
            Effet::Objet { objet, nombre, pour, .. } => {
                let sac = match pour {
                    Compte::Commun => Some(&mut self.commun.objets),
                    Compte::Joueur(j) => self.affaires_de(j).map(|a| &mut a.objets),
                };
                if let Some(s) = sac && (s.len() < ELEMENTS_MAX || s.contains_key(&objet)) {
                    let n = s.entry(objet).or_default();
                    *n = (*n + nombre).min(NOMBRE_MAX);
                }
            }
            Effet::Unique { objet, pour, .. } => {
                // Pour quelqu'un qui n'est pas membre : a tous, l'histoire en a besoin.
                let chez = if self.sac(&pour).is_ok() { pour } else { Compte::Commun };
                if self.commun.uniques.len() < ELEMENTS_MAX {
                    self.commun.uniques.entry(objet).or_insert(chez);
                }
            }
            Effet::Progres { nom, valeur } => {
                if self.commun.progres.len() < ELEMENTS_MAX || self.commun.progres.contains_key(&nom) {
                    self.commun.progres.insert(nom, valeur);
                }
            }
        }
    }

    /// Les affaires d'un joueur, membre ou non : qui a joue garde sa part, meme absent, meme pas encore invite dans la campagne.
    fn affaires_de(&mut self, j: JoueurId) -> Option<&mut Affaires> {
        if let Some(m) = self.membres.get_mut(&j) {
            return Some(&mut m.affaires);
        }
        if self.hors.len() >= HORS_MAX && !self.hors.contains_key(&j) {
            return None;
        }
        Some(self.hors.entry(j).or_default())
    }

    fn montrer(&self) -> Vec<Dit> {
        let c = &self.commun;
        let comptes = || std::iter::once(Compte::Commun).chain(self.membres.keys().copied().map(Compte::Joueur));
        let mut l = Vec::new();
        if self.id.is_some() {
            let r = c.reglages;
            l.push(Dit::Nom { nom: self.nom.clone() });
            l.push(Dit::Reglages { combat: r.combat, passif_permis: r.passif_permis, caisse_ouverte: r.caisse_ouverte });
        }
        l.extend(self.membres.iter().map(|(j, m)| Dit::Membre { joueur: *j, nom: m.nom.clone(), role: m.role }));
        l.extend(self.invitations.iter().map(|(j, i)| Dit::Invitation { joueur: *j, nom: i.nom.clone(), role: i.role, par: i.par }));
        l.extend(comptes().filter_map(|d| self.argent(&d).ok().map(|total| self.dit_argent(d, total))));
        l.extend(c.missions.keys().map(|m| Dit::Mission { mission: m.clone() }));
        l.extend(c.progres.iter().filter(|(n, _)| self.disponible(n)).map(|(n, v)| Dit::Progres { nom: n.clone(), valeur: v.clone() }));
        for d in comptes() {
            l.extend(self.sac(&d).into_iter().flatten().filter(|(o, _)| self.disponible(o)).map(|(o, n)| self.dit_objet(d, o, *n)));
        }
        l.extend(c.uniques.iter().filter(|(o, _)| self.disponible(o)).map(|(o, de)| Dit::Unique { objet: o.clone(), de: *de, nom: self.nom_de(de) }));
        l
    }
}

fn pas_membre() -> Refus {
    non("campagne.absent", "Ce joueur n'est pas membre de la campagne.")
}

fn pas_la() -> Refus {
    non("campagne.objet", "Cet objet n'est pas là.")
}

fn noter(m: &mut BTreeMap<String, u64>, n: &str, seq: u64) {
    if m.len() < ELEMENTS_MAX || m.contains_key(n) {
        m.entry(n.to_owned()).or_insert(seq);
    }
}
