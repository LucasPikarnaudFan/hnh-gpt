// SPDX-License-Identifier: GPL-3.0-or-later
//! L'etat d'une campagne : ce qui est a tous (`commun`) d'un cote, ce qui est a chacun (`Affaires`) de l'autre.
use crate::point::{MembreVu, Point};
use hnh_contrat::{Combat, Droits, EtatModule, Id, Instantane, JoueurId, Refus, Role, cachee, nom_propre};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Le nom du module dans le registre.
pub const MODULE: &str = "campagne";
/// La forme de l'etat : a changer des qu'un champ change.
pub(crate) const VERSION: u32 = 1;

pub(crate) const ARGENT_MAX: u64 = 1_000_000_000_000;
pub(crate) const NOMBRE_MAX: u32 = 9_999;
/// Tout ce qu'un mod peut donner dans une campagne.
pub(crate) const MOD_TOTAL_MAX: u64 = 1_000_000;
pub(crate) const MEMBRES_MAX: usize = 32;
pub(crate) const HORS_MAX: usize = 256;
pub(crate) const CLES_MAX: usize = 20_000;
pub(crate) const ELEMENTS_MAX: usize = 4_096;
/// Les hebergements dont un etat se souvient ; au-dela, il oublie les plus vieux. L'en-tete d'un point tient toujours dans sa place.
pub(crate) const LIGNEE_MAX: usize = 2_000;

/// Un porte-monnaie et un sac : « commun », ou ceux d'un joueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compte {
    Commun,
    Joueur(JoueurId),
}

impl fmt::Display for Compte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Commun => f.write_str("commun"),
            Self::Joueur(j) => j.fmt(f),
        }
    }
}

impl Serialize for Compte {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'d> Deserialize<'d> for Compte {
    fn deserialize<D: Deserializer<'d>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        if t == "commun" { Ok(Self::Commun) } else { t.parse().map(Self::Joueur).map_err(serde::de::Error::custom) }
    }
}

/// Un choix de l'histoire ou le compteur d'un mod. Jamais un nombre a virgule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Valeur {
    Oui(bool),
    Nombre(i64),
    Texte(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reglages {
    pub combat: Combat,
    pub passif_permis: bool,
    /// Un simple membre peut prendre dans la caisse commune.
    pub caisse_ouverte: bool,
}

/// A tous.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Commun {
    pub argent: u64,
    /// Les missions reussies, et le numero du fait qui l'a dit.
    pub missions: BTreeMap<String, u64>,
    pub progres: BTreeMap<String, Valeur>,
    pub objets: BTreeMap<String, u32>,
    /// Un seul exemplaire dans toute la campagne, et chez qui il est.
    pub uniques: BTreeMap<String, Compte>,
    pub reglages: Reglages,
}

/// A une seule personne, et la suit partout.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Affaires {
    pub argent: u64,
    /// Les missions auxquelles elle a pris part.
    pub missions: BTreeMap<String, u64>,
    pub objets: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Membre {
    pub nom: String,
    pub role: Role,
    /// Celui dont l'invitation a ete acceptee.
    pub invite_par: Option<JoueurId>,
    pub affaires: Affaires,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invitation {
    pub nom: String,
    pub role: Role,
    pub par: JoueurId,
}

/// Qui heberge, et ce que cet etat comprend des hebergements d'avant.
/// Chaque hebergement est un « fil » tire au hasard ; les numeros de faits y montent. C'est ce qui distingue une suite d'une autre branche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hotes {
    pub fil: Id,
    pub par: JoueurId,
    /// Pour chaque fil d'avant, le dernier fait compris ici.
    pub avant: BTreeMap<Id, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Campagne {
    /// Aucune : on joue librement, sans campagne.
    pub id: Option<Id>,
    pub nom: String,
    pub commun: Commun,
    pub membres: BTreeMap<JoueurId, Membre>,
    /// Les affaires de ceux qui ne sont pas (ou plus) membres : elles les attendent.
    pub hors: BTreeMap<JoueurId, Affaires>,
    pub invitations: BTreeMap<JoueurId, Invitation>,
    pub hotes: Option<Hotes>,
    /// Les recompenses deja payees, et le fait qui les a payees.
    pub payees: BTreeMap<String, u64>,
    /// Ce que chaque mod a deja donne en argent.
    pub dons: BTreeMap<String, u64>,
    /// Les mods charges dans cette partie : « mod:<id> ».
    pub mods: BTreeSet<String>,
    /// L'etat des mods qui manquent aujourd'hui, garde tel quel.
    pub mods_absents: BTreeMap<String, EtatModule>,
}

fn inconnue() -> Refus {
    Refus::nouveau("campagne.inconnue", "Cette campagne contient quelque chose que cette version de HNH ne connaît pas. Rien n'a été changé.")
}

/// Le role que `lui` peut donner : en invitant, au moment ou l'invite dit oui, et dans une copie qui vient de lui.
pub(crate) fn peut_donner(lui: Role, role: Role) -> bool {
    match role {
        Role::Membre | Role::Invite => lui.droits().inviter,
        Role::Gestionnaire => lui.droits().gerer,
        Role::Proprietaire => lui == Role::Proprietaire,
        Role::Inconnu => false,
    }
}

/// Un texte montrable, de 1 a `max` lettres, sans caractere cache.
pub(crate) fn visible(t: &str, max: usize) -> Option<String> {
    let t = t.trim();
    ((1..=max).contains(&t.chars().count()) && !t.chars().any(cachee)).then(|| t.to_owned())
}

/// Le nom d'une campagne.
pub(crate) fn titre(t: &str) -> Result<String, Refus> {
    visible(t, 40).ok_or_else(|| Refus::nouveau("campagne.nom", "Ce nom ne va pas : 1 à 40 lettres visibles."))
}

/// Le nom d'un objet, d'une mission ou d'une cle.
pub(crate) fn bon_nom(n: &str) -> bool {
    (1..=160).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.:-/".contains(&c))
}

/// « mod:<id> » dans « mod:<id>:<nom> ».
pub(crate) fn mod_de(n: &str) -> Option<&str> {
    let reste = n.strip_prefix("mod:")?;
    Some(reste.find(':').map_or(n, |i| &n[..4 + i]))
}

fn nom_du_role(r: Role) -> &'static str {
    match r {
        Role::Proprietaire => "propriétaire",
        Role::Gestionnaire => "gérant",
        Role::Membre => "membre",
        Role::Invite => "invité",
        Role::Inconnu => "inconnu",
    }
}

impl Campagne {
    pub fn nouvelle(id: Id, nom: &str, proprietaire: JoueurId, son_nom: &str) -> Result<Self, Refus> {
        let p = Membre { nom: nom_propre(son_nom)?, role: Role::Proprietaire, invite_par: None, affaires: Affaires::default() };
        Ok(Self {
            id: Some(id),
            nom: titre(nom)?,
            membres: BTreeMap::from([(proprietaire, p)]),
            hotes: Some(Hotes { fil: Id::tire(), par: proprietaire, avant: BTreeMap::new() }),
            ..Self::default()
        })
    }

    /// Ce qu'un en-tete dit des membres, quand le reste du point est illisible.
    pub(crate) fn selon(p: &Point) -> Self {
        let un = |v: &MembreVu| Membre { nom: v.nom.clone(), role: v.role, invite_par: None, affaires: Affaires::default() };
        Self { id: Some(p.campagne), nom: p.nom.clone(), membres: p.membres.iter().map(|(j, v)| (*j, un(v))).collect(), ..Self::default() }
    }

    /// La campagne d'un instantane du registre.
    pub fn de(i: &Instantane) -> Result<Self, Refus> {
        let m = i.modules.get(MODULE).ok_or_else(|| Refus::nouveau("campagne.aucune", "Cette partie n'a pas de campagne."))?;
        Self::lire(m.version, &m.etat)
    }

    /// Une forme plus recente, un champ inconnu, un nombre impossible : refus, jamais une lecture a moitie.
    pub fn lire(version: u32, etat: &Value) -> Result<Self, Refus> {
        if version > VERSION {
            return Err(Refus::nouveau("campagne.recente", "Cette campagne vient d'une version plus récente de HNH Online : mets HNH à jour pour la reprendre."));
        }
        let c: Self = serde_json::from_value(etat.clone()).map_err(|_| inconnue())?;
        // Rien ne se perd en silence : ce qu'on a compris doit redonner exactement ce qu'on a lu.
        if version != VERSION || serde_json::to_value(&c).ok().as_ref() != Some(etat) {
            return Err(inconnue());
        }
        c.verifier()?;
        Ok(c)
    }

    pub(crate) fn poser(&self, i: &mut Instantane) {
        let etat = serde_json::to_value(self).expect("un etat s'ecrit toujours");
        i.modules.insert(MODULE.to_owned(), EtatModule { version: VERSION, etat });
    }

    /// Les bornes que tout etat respecte, d'ou qu'il vienne.
    pub(crate) fn verifier(&self) -> Result<(), Refus> {
        let liste = |m: &BTreeMap<String, u64>| m.len() <= ELEMENTS_MAX && m.keys().all(|n| bon_nom(n));
        let sac = |s: &BTreeMap<String, u32>| s.len() <= ELEMENTS_MAX && s.iter().all(|(n, k)| bon_nom(n) && (1..=NOMBRE_MAX).contains(k));
        let affaires = |a: &Affaires| a.argent <= ARGENT_MAX && liste(&a.missions) && sac(&a.objets);
        let nom = |n: &str| nom_propre(n).is_ok_and(|p| p == n);
        let connu = |c: &Compte| match c {
            Compte::Commun => true,
            Compte::Joueur(j) => self.membres.contains_key(j),
        };
        let texte = |v: &Valeur| !matches!(v, Valeur::Texte(t) if t.len() > 200);
        let c = &self.commun;
        let bon = c.argent <= ARGENT_MAX
            && liste(&c.missions)
            && sac(&c.objets)
            && c.progres.len() <= ELEMENTS_MAX
            && c.progres.iter().all(|(n, v)| bon_nom(n) && texte(v))
            && c.uniques.len() <= ELEMENTS_MAX
            && c.uniques.iter().all(|(n, de)| bon_nom(n) && connu(de))
            && self.membres.len() <= MEMBRES_MAX
            && self.membres.values().all(|m| nom(&m.nom) && m.role != Role::Inconnu && affaires(&m.affaires))
            && self.hors.len() <= HORS_MAX + MEMBRES_MAX
            && self.hors.values().all(affaires)
            && self.invitations.len() <= MEMBRES_MAX
            && self.invitations.values().all(|i| nom(&i.nom) && i.role != Role::Inconnu)
            && self.payees.len() <= CLES_MAX
            && self.payees.keys().all(|k| k.len() <= 400)
            && self.dons.len() <= ELEMENTS_MAX
            && self.dons.values().all(|d| *d <= MOD_TOTAL_MAX)
            && self.mods.len() <= ELEMENTS_MAX
            && self.hotes.as_ref().is_none_or(|h| h.avant.len() < LIGNEE_MAX)
            && match self.id {
                Some(_) => self.proprietaires() > 0 && titre(&self.nom).is_ok_and(|t| t == self.nom),
                None => self.membres.is_empty() && self.nom.is_empty(),
            };
        if bon { Ok(()) } else { Err(Refus::nouveau("campagne.fausse", "Cette campagne est mal écrite.")) }
    }

    pub(crate) fn proprietaires(&self) -> usize {
        self.membres.values().filter(|m| m.role == Role::Proprietaire).count()
    }

    /// Le role dans CETTE campagne ; qui n'en est pas est un inconnu.
    pub fn role(&self, j: &JoueurId) -> Role {
        self.membres.get(j).map_or(Role::Inconnu, |m| m.role)
    }

    pub fn droits(&self, j: &JoueurId) -> Droits {
        self.role(j).droits()
    }

    /// Le nom a montrer pour ce compte.
    pub fn nom_de(&self, c: &Compte) -> String {
        match c {
            Compte::Commun => "Caisse commune".to_owned(),
            Compte::Joueur(j) => self.membres.get(j).map_or_else(String::new, |m| m.nom.clone()),
        }
    }

    /// Un objet dont le mod manque aujourd'hui attend a part : ni montre, ni donne, ni utilise, jamais perdu.
    pub fn disponible(&self, objet: &str) -> bool {
        mod_de(objet).is_none_or(|m| self.mods.contains(m))
    }

    /// Un autre hebergement commence : tout ce qui a ete dit jusqu'a `seq` est compris dans la suite.
    pub(crate) fn passer_a(&mut self, fil: Id, par: JoueurId, seq: u64) {
        let avant = self.lignee(seq).map(|(_, l)| l).unwrap_or_default();
        self.suivre(fil, par, avant);
    }

    /// Cet hebergement comprend tout ce que dit `avant`. Trop long : les plus vieux s'oublient, pareil chez tous.
    pub(crate) fn suivre(&mut self, fil: Id, par: JoueurId, mut avant: BTreeMap<Id, u64>) {
        while avant.len() >= LIGNEE_MAX {
            let vieux = avant.iter().min_by_key(|(f, s)| (**s, **f)).map(|(f, _)| *f);
            vieux.and_then(|f| avant.remove(&f));
        }
        self.hotes = Some(Hotes { fil, par, avant });
    }

    /// Le fil en cours, et tout ce que cet etat comprend quand il en est au fait `seq`.
    pub(crate) fn lignee(&self, seq: u64) -> Option<(Id, BTreeMap<Id, u64>)> {
        let h = self.hotes.as_ref()?;
        let mut l = h.avant.clone();
        l.insert(h.fil, seq);
        Some((h.fil, l))
    }

    /// Dit quels mods sont charges ce soir. L'etat de ceux qui manquent est garde a part, et revient avec eux ; leurs objets restent ou ils sont, mis de cote.
    /// Rend ceux qui manquent.
    pub(crate) fn accorder_mods(&mut self, modules: &mut BTreeMap<String, EtatModule>, mods: BTreeSet<String>) -> BTreeSet<String> {
        let absents: Vec<String> = modules.keys().filter(|n| n.starts_with("mod:") && !mods.contains(*n)).cloned().collect();
        for n in absents {
            if let Some(e) = modules.remove(&n) {
                self.mods_absents.insert(n, e);
            }
        }
        for n in &mods {
            if !modules.contains_key(n) && let Some(e) = self.mods_absents.remove(n) {
                modules.insert(n.clone(), e);
            }
        }
        self.mods = mods;
        let sacs = self.membres.values().map(|m| &m.affaires).chain(self.hors.values()).map(|a| &a.objets).chain([&self.commun.objets]);
        let objets = sacs.flat_map(BTreeMap::keys).chain(self.commun.uniques.keys());
        objets.filter(|o| !self.disponible(o)).filter_map(|o| mod_de(o)).chain(self.mods_absents.keys().map(String::as_str)).map(str::to_owned).collect()
    }

    /// L'etat d'un vieux point, sous les droits d'aujourd'hui : restaurer ne rend a personne un role perdu depuis, ni une invitation retiree.
    pub(crate) fn sous_les_droits_de(mut self, p: &Point) -> Self {
        let partis: Vec<JoueurId> = self.membres.keys().filter(|j| !p.membres.contains_key(j)).copied().collect();
        partis.into_iter().for_each(|j| self.partir(j));
        for (j, vu) in &p.membres {
            if let Some(m) = self.membres.get_mut(j) {
                (m.nom, m.role) = (vu.nom.clone(), vu.role);
            } else {
                let affaires = self.hors.remove(j).unwrap_or_default();
                self.membres.insert(*j, Membre { nom: vu.nom.clone(), role: vu.role, invite_par: None, affaires });
            }
        }
        self.invitations.clear();
        self.nom = p.nom.clone();
        self
    }

    /// Quelqu'un n'est plus membre : ses affaires l'attendent, ses objets uniques reviennent a tous, ses invitations ne valent plus.
    pub(crate) fn partir(&mut self, j: JoueurId) {
        if let Some(m) = self.membres.remove(&j) {
            self.hors.insert(j, m.affaires);
            self.commun.uniques.values_mut().filter(|c| **c == Compte::Joueur(j)).for_each(|c| *c = Compte::Commun);
        }
        self.oublier_ses_invitations(j);
    }

    /// Une invitation ne vaut que ce que celui qui l'a faite peut encore donner.
    pub(crate) fn oublier_ses_invitations(&mut self, j: JoueurId) {
        let role = self.role(&j);
        self.invitations.retain(|_, i| i.par != j || peut_donner(role, i.role));
    }

    /// Ces membres et ces invitations peuvent-ils venir de quelqu'un qui a ce role, d'apres ce que CET etat sait ? Rend ce qui ne le peut pas, en clair.
    pub(crate) fn abus(&self, neuf: &Campagne, role: Role) -> Vec<String> {
        let (gere, roi) = (role.droits().gerer, role == Role::Proprietaire);
        let mut dits = Vec::new();
        for j in self.membres.keys().chain(neuf.membres.keys().filter(|j| !self.membres.contains_key(j))) {
            let (avant, apres) = (self.membres.get(j), neuf.membres.get(j));
            let permis = match (avant.map(|m| m.role), apres.map(|m| m.role)) {
                (a, b) if a == b => true,
                (None, Some(r)) => self.invitations.get(j).is_some_and(|i| i.role == r) || peut_donner(role, r),
                (a, b) => gere && (roi || a != Some(Role::Proprietaire) && b != Some(Role::Proprietaire)),
            };
            if !permis {
                let nom = avant.or(apres).map_or("", |m| m.nom.as_str());
                dits.push(apres.map_or_else(|| format!("{nom} n'est plus membre"), |m| format!("{nom} devient {}", nom_du_role(m.role))));
            }
        }
        let invitations = neuf.invitations.iter().filter(|(j, i)| self.invitations.get(j).is_none_or(|k| (k.role, k.par) != (i.role, i.par)) && !peut_donner(role, i.role));
        dits.extend(invitations.map(|(_, i)| format!("{} est invité comme {}", i.nom, nom_du_role(i.role))));
        dits
    }
}
