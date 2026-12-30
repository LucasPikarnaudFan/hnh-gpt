// SPDX-License-Identifier: GPL-3.0-or-later
//! `mod.json`, la carte d'identite d'un mod. Une donnee hostile : tout est borne, une cle inconnue est refusee.
use crate::{court, disque::chemin_faux, faux, texte_propre};
use hnh_contrat::{API_MODS, Empreinte, Refus, RoleMod, Version};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const FICHE: &str = "mod.json";
pub(crate) const CONTENU: &str = "contenu.json";
pub(crate) const FICHE_MAX: u64 = 64 * 1024;
pub(crate) const FICHIERS_MAX: usize = 256;
pub(crate) const FICHIER_MAX: u64 = 16 << 20;
pub(crate) const TOTAL_MAX: u64 = 64 << 20;
pub(crate) const PARAMETRES_MAX: usize = 32;
const LIENS_MAX: usize = 16;
/// L'espace de noms des greffons arrives sans `mod.json`.
pub(crate) const INCONNU: &str = "inconnu.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreMod {
    /// Des donnees que HNH lit (`contenu.json`). Jamais de code.
    Declaratif,
    /// Un programme `.asi` pour Script Hook VI. Il peut tout faire : en solo seulement, et sur un accord explicite.
    Greffon,
    /// Rien que des reglages.
    Reglages,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fichier {
    pub chemin: String,
    pub octets: u64,
    pub empreinte: Empreinte,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependance {
    pub id: String,
    /// La plus vieille qui convient.
    pub version: Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sorte {
    /// De `min` a `max`. Pas de nombre a virgule : deux PC doivent tomber sur la meme valeur.
    Entier,
    OuiNon,
    /// Un des textes de `choix`.
    Choix,
    /// « #rrggbb »
    Couleur,
}

/// Un reglage : pas de texte libre, donc rien de personnel ne peut s'y glisser.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parametre {
    pub nom: String,
    #[serde(rename = "type")]
    pub sorte: Sorte,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choix: Vec<String>,
    pub defaut: Value,
    /// Change la partie : le meme chez tous, dit dans les exigences.
    #[serde(default)]
    pub partie: bool,
    /// Part avec un profil exporte.
    #[serde(default = "oui")]
    pub partageable: bool,
}

fn oui() -> bool {
    true
}

impl Parametre {
    pub fn accepte(&self, v: &Value) -> bool {
        match self.sorte {
            Sorte::Entier => v.as_i64().is_some_and(|n| self.min.is_some_and(|m| n >= m) && self.max.is_some_and(|m| n <= m)),
            Sorte::OuiNon => v.is_boolean(),
            Sorte::Choix => v.as_str().is_some_and(|c| self.choix.iter().any(|x| x == c)),
            Sorte::Couleur => v.as_str().and_then(|c| c.strip_prefix('#')).is_some_and(|h| h.len() == 6 && h.bytes().all(|o| o.is_ascii_hexdigit())),
        }
    }

    /// Ce qu'on peut y mettre, pour le joueur.
    pub fn bornes(&self) -> String {
        match self.sorte {
            Sorte::Entier => format!("un nombre entier de {} à {}", self.min.unwrap_or_default(), self.max.unwrap_or_default()),
            Sorte::OuiNon => "oui ou non".into(),
            Sorte::Choix => format!("un de ces choix : {}", self.choix.join(", ")),
            Sorte::Couleur => "une couleur, par exemple « #ffcc00 »".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifeste {
    /// « auteur.nom », le meme que dans `contenu.json`.
    pub id: String,
    pub nom: String,
    pub auteur: String,
    pub version: Version,
    pub api_mods: Version,
    pub role: RoleMod,
    pub genre: GenreMod,
    #[serde(default)]
    pub description: String,
    pub licence: String,
    #[serde(default)]
    pub redistribuable: bool,
    /// D'ou il vient, en texte : montre tel quel, jamais suivi comme une adresse.
    #[serde(default)]
    pub provenance: String,
    #[serde(default)]
    pub dependances: Vec<Dependance>,
    /// Les ids avec lesquels il ne va pas.
    #[serde(default)]
    pub conflits: Vec<String>,
    /// Ce qu'il veut etre seul a changer, « genre.nom » : deux mods qui prennent la meme chose ne vont pas ensemble.
    #[serde(default)]
    pub ressources: Vec<String>,
    #[serde(default)]
    pub parametres: BTreeMap<String, Parametre>,
    /// La forme de ce qu'il enregistre dans une campagne ; 0 : rien.
    #[serde(default)]
    pub sauvegarde: u32,
    /// Tous les fichiers du dossier sauf celui-ci. Ecrit par `sceller`, pas a la main.
    #[serde(default)]
    pub fichiers: Vec<Fichier>,
}

impl Manifeste {
    pub fn lire(octets: &[u8]) -> Result<Self, Refus> {
        if octets.len() as u64 > FICHE_MAX {
            return Err(faux("mod.lourd", "mod.json est trop gros : 64 Ko au plus."));
        }
        let m: Self = serde_json::from_slice(octets.strip_prefix(b"\xef\xbb\xbf").unwrap_or(octets)).map_err(|e| illisible(&e))?;
        m.verifier()?;
        Ok(m)
    }

    /// Le poids de ses fichiers.
    pub fn octets(&self) -> u64 {
        self.fichiers.iter().fold(0, |n: u64, f| n.saturating_add(f.octets))
    }

    /// Arrive sans `mod.json` : personne ne dit ce qu'il fait.
    pub fn inconnu(&self) -> bool {
        self.id.starts_with(INCONNU)
    }

    /// Les valeurs en vigueur : celles du joueur, sinon celles du mod. `partie` : seulement ce qui change la partie.
    pub fn valeurs(&self, choisies: &BTreeMap<String, Value>, partie: bool) -> BTreeMap<String, Value> {
        self.parametres.iter().filter(|(_, p)| p.partie || !partie).map(|(c, p)| (c.clone(), choisies.get(c).unwrap_or(&p.defaut).clone())).collect()
    }

    /// Chaque valeur existe dans ce mod et tient dans ses bornes.
    pub fn accepter(&self, valeurs: &BTreeMap<String, Value>) -> Result<(), Refus> {
        for (cle, v) in valeurs {
            let p = self.parametres.get(cle).ok_or_else(|| faux("reglage.inconnu", format!("« {} » n'a pas de réglage « {} ».", self.nom, court(cle))))?;
            if !p.accepte(v) {
                return Err(faux("reglage.hors_bornes", format!("« {} », réglage « {} » : il faut {}.", self.nom, p.nom, p.bornes())));
            }
        }
        Ok(())
    }

    pub(crate) fn verifier(&self) -> Result<(), Refus> {
        if !id_valide(&self.id) {
            return Err(faux("mod.fiche", "« id » s'écrit « auteur.nom » : minuscules sans accent, chiffres, - et _, 48 caractères au plus."));
        }
        texte_propre("Le nom du mod", &self.nom, 48)?;
        texte_propre("L'auteur du mod", &self.auteur, 48)?;
        texte_propre("La licence du mod", &self.licence, 48)?;
        for (quoi, t, max) in [("La description du mod", &self.description, 400), ("La provenance du mod", &self.provenance, 200)] {
            if !t.is_empty() {
                texte_propre(quoi, t, max)?;
            }
        }
        if self.api_mods.0 != API_MODS.0 || self.api_mods > API_MODS {
            return Err(faux("mod.api", format!("« {} » demande l'API de mods {} ; ce HNH a la {API_MODS}.", self.nom, self.api_mods)));
        }
        if self.genre == GenreMod::Greffon && self.role != RoleMod::Commun {
            return Err(faux("mod.portee", "Un greffon est un programme, il peut tout changer : son rôle est « commun »."));
        }
        self.verifier_fichiers()?;
        self.verifier_liens()?;
        self.verifier_parametres()
    }

    fn verifier_fichiers(&self) -> Result<(), Refus> {
        if self.fichiers.len() > FICHIERS_MAX || self.fichiers.iter().any(|f| f.octets > FICHIER_MAX) || self.octets() > TOTAL_MAX {
            return Err(faux("mod.lourd", "Ce mod est trop gros : 256 fichiers, 16 Mo par fichier et 64 Mo en tout au plus."));
        }
        let greffon = self.genre == GenreMod::Greffon;
        let mut vus = BTreeSet::new();
        for f in &self.fichiers {
            let c = f.chemin.to_ascii_lowercase();
            if !chemin_valide(&f.chemin) || c == FICHE || greffon && a_hnh(&c) {
                return Err(chemin_faux(&f.chemin));
            }
            let permis = match c.rsplit_once('.').map_or("", |(_, fin)| fin) {
                "json" | "txt" | "md" | "png" | "wav" | "ogg" => true,
                "ini" | "cfg" | "toml" => greffon,
                "asi" => greffon && c.starts_with("plugins/") && c.matches('/').count() == 1,
                _ => false,
            };
            if !permis {
                return Err(faux("mod.fichier", format!("« {} » : HNH ne prend pas ce genre de fichier ici.", f.chemin)));
            }
            if !vus.insert(c) {
                return Err(faux("mod.fichier", format!("« {} » est annoncé deux fois.", f.chemin)));
            }
        }
        // L'orthographe exacte : c'est ce fichier-la, et aucun autre, que l'API des mods relit a l'import.
        let contenu = self.fichiers.iter().any(|f| f.chemin == CONTENU);
        let manque = match self.genre {
            GenreMod::Declaratif if !contenu => "Un mod déclaratif met ce qu'il fait dans « contenu.json », et mod.json doit l'annoncer.",
            GenreMod::Reglages if vus.contains(CONTENU) => "Un mod de réglages n'a pas de « contenu.json ».",
            GenreMod::Greffon if !vus.iter().any(|c| c.ends_with(".asi")) => "Un greffon a au moins un fichier « plugins/….asi ».",
            _ => return Ok(()),
        };
        Err(faux("mod.fiche", manque))
    }

    fn verifier_liens(&self) -> Result<(), Refus> {
        let ids: BTreeSet<_> = self.dependances.iter().map(|d| d.id.as_str()).collect();
        let bon = ids.len() == self.dependances.len()
            && ids.len() <= LIENS_MAX
            && self.conflits.len() <= 2 * LIENS_MAX
            && self.ressources.len() <= 4 * LIENS_MAX
            && ids.iter().copied().chain(self.conflits.iter().map(String::as_str)).all(|i| id_valide(i) && i != self.id)
            && self.conflits.iter().all(|c| !ids.contains(c.as_str()))
            && self.ressources.iter().all(|r| id_valide(r));
        if bon { Ok(()) } else { Err(faux("mod.fiche", "Dépendances, conflits ou ressources mal écrits : des noms « auteur.nom », chacun une fois, jamais le mod lui-même.")) }
    }

    fn verifier_parametres(&self) -> Result<(), Refus> {
        if self.parametres.len() > PARAMETRES_MAX {
            return Err(faux("mod.fiche", "Trop de réglages : 32 au plus."));
        }
        for (cle, p) in &self.parametres {
            texte_propre("Le nom d'un réglage", &p.nom, 48)?;
            let bornes = match p.sorte {
                Sorte::Entier => matches!((p.min, p.max), (Some(a), Some(b)) if a <= b),
                Sorte::Choix => (1..=32).contains(&p.choix.len()) && p.choix.iter().all(|c| texte_propre("Un choix", c, 48).is_ok()),
                Sorte::OuiNon | Sorte::Couleur => true,
            };
            if !cle_valide(cle) || !bornes || !p.accepte(&p.defaut) {
                return Err(faux("mod.fiche", format!("Réglage « {} » mal écrit : une clé en minuscules, des bornes, et un « defaut » qui tient dedans.", court(cle))));
            }
            if p.partie && self.role == RoleMod::Personnel {
                return Err(faux("mod.portee", format!("« {} » se dit personnel, mais son réglage « {} » change la partie.", self.nom, p.nom)));
            }
        }
        Ok(())
    }
}

/// Ce qui ne va pas dans le fichier, dit au createur.
pub(crate) fn illisible(e: &serde_json::Error) -> Refus {
    let m = e.to_string();
    let nom = court(m.split('`').nth(1).unwrap_or_default());
    let quoi = if m.starts_with("unknown field") {
        format!("clé inconnue « {nom} »")
    } else if m.starts_with("missing field") {
        format!("il manque « {nom} »")
    } else {
        "vérifie les virgules, les guillemets et les valeurs".into()
    };
    faux("mod.fiche", format!("mod.json ne se lit pas (ligne {}) : {quoi}.", e.line()))
}

/// « auteur.nom » : sert aussi de nom de dossier.
pub(crate) fn id_valide(id: &str) -> bool {
    id.len() <= 48
        && id.contains('.')
        && id.split('.').all(|m| !m.is_empty() && !reserve(m) && m.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || matches!(o, b'-' | b'_')))
}

pub(crate) fn cle_valide(c: &str) -> bool {
    (1..=32).contains(&c.len()) && c.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || o == b'_')
}

/// `dossier/fichier.txt` : rien qui sorte du dossier, aucun flux cache, aucun nom que Windows garde pour lui.
fn chemin_valide(c: &str) -> bool {
    c.len() <= 100 && c.matches('/').count() <= 5 && c.split('/').all(nom_valide)
}

pub(crate) fn nom_valide(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.bytes().all(|o| o.is_ascii_alphanumeric() || matches!(o, b'.' | b'_' | b'-' | b' '))
        && !n.starts_with([' ', '.'])
        && !n.ends_with([' ', '.'])
        && !reserve(n)
}

fn reserve(n: &str) -> bool {
    let base = n.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || base.strip_prefix("COM").or_else(|| base.strip_prefix("LPT")).is_some_and(|r| r.len() == 1 && r.as_bytes()[0].is_ascii_digit())
}

/// Dans `shvi\`, ce qui est au chargeur et au menu de HNH : aucun greffon ne prend leur place.
fn a_hnh(c: &str) -> bool {
    ["hnh_", "trainer", "plugins/trainer", "natives/", "crossmap/", "denylist"].iter().any(|d| c.starts_with(d))
}
