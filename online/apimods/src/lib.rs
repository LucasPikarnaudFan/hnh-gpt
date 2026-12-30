// SPDX-License-Identifier: GPL-3.0-or-later
//! Lit le `contenu.json` d'un mod HNH (des donnees, jamais du code) et fait vivre son defi a plusieurs.
//! Le fichier est une donnee hostile : taille bornee avant de lire, nombres et textes bornes, cle inconnue refusee.
#![forbid(unsafe_code)]

mod defi;

pub use defi::{Observation, Observations};

use hnh_contrat::{API_MODS, Module, Refus, Version, cachee};
use serde::Deserialize;

/// La taille la plus grande d'un `contenu.json`.
pub const CONTENU_MAX: usize = 32 * 1024;
/// La recompense la plus grande qu'un defi peut demander.
pub const ARGENT_MAX: u32 = 10_000;
const POINTS_MAX: usize = 32;
const MARQUEURS_MAX: usize = 32;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Contenu {
    api: Version,
    id: String,
    local: Option<Local>,
    defi: Option<Defi>,
}

/// Ce qui ne regarde que ce PC.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Local {
    pub palette: Option<Palette>,
    pub tailles: Option<Tailles>,
    pub textes: Option<Textes>,
}

/// Des couleurs « #RRGGBB ».
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub marqueur: Option<String>,
    pub marqueur_suivant: Option<String>,
    pub texte: Option<String>,
    pub contour: Option<String>,
}

/// Des grossissements, de 0,5 a 3.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tailles {
    pub marqueur: Option<f64>,
    pub texte: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Textes {
    pub titre: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defi {
    pub titre: String,
    /// Le message quand tout est passe.
    pub reussite: String,
    /// Les points de passage, dans l'ordre.
    pub points: Vec<Point>,
    #[serde(default)]
    pub roles: Vec<RoleDefi>,
    #[serde(default)]
    pub marqueurs: Vec<Marqueur>,
    pub recompense: Option<Recompense>,
    pub livree: Option<Livree>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub texte: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rayon: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marqueur {
    pub texte: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Siege {
    Conducteur,
    Passager,
    /// A pied ou en vehicule, peu importe.
    Libre,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleDefi {
    pub siege: Siege,
    pub min: u8,
    pub max: u8,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recompense {
    pub argent: u32,
}

/// La peinture du vehicule du defi ; `repli` : la couleur unie pour un PC qui ne peut pas la montrer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Livree {
    pub couleur: String,
    pub couleur2: String,
    pub repli: String,
}

/// Un mod lu et verifie.
#[derive(Clone, Debug)]
pub struct ModDeclaratif {
    contenu: Contenu,
    observations: Observations,
}

fn faux(code: &str, texte: impl Into<String>) -> Refus {
    Refus::nouveau(code, texte)
}

impl ModDeclaratif {
    pub fn lire(texte: &str) -> Result<Self, Refus> {
        if texte.len() > CONTENU_MAX {
            return Err(faux("mod.lourd", "contenu.json est trop gros : 32 Ko au plus."));
        }
        let contenu: Contenu = serde_json::from_str(texte).map_err(|e| illisible(&e))?;
        verifier(&contenu)?;
        Ok(Self { contenu, observations: Observations::default() })
    }

    pub fn id(&self) -> &str {
        &self.contenu.id
    }

    /// Ce que ce PC applique chez lui, sans effet sur la partie des autres.
    pub fn local(&self) -> Option<&Local> {
        self.contenu.local.as_ref()
    }

    /// La partie commune, pour dessiner les points, les marqueurs et la livree.
    pub fn defi(&self) -> Option<&Defi> {
        self.contenu.defi.as_ref()
    }

    /// Chez l'hote : c'est la qu'on note ou est chaque joueur, d'apres ce que CE PC en voit.
    pub fn observations(&self) -> Observations {
        self.observations.clone()
    }

    /// Le module commun « mod:<id> », ou rien si le mod est purement personnel.
    pub fn module(&self) -> Option<Box<dyn Module>> {
        let d = self.contenu.defi.clone()?;
        Some(Box::new(defi::ModuleDefi::nouveau(&self.contenu.id, d, self.observations.clone())))
    }
}

/// L'erreur de lecture, dite au createur.
fn illisible(e: &serde_json::Error) -> Refus {
    let m = e.to_string();
    let mut noms = m.split('`').skip(1).step_by(2).map(|n| n.chars().take(32).collect::<String>());
    let premier = noms.next().unwrap_or_default();
    let ou = format!("ligne {}, colonne {}", e.line(), e.column());
    if m.starts_with("unknown field") {
        let permises = noms.collect::<Vec<_>>().join(", ");
        faux("mod.cle", format!("Clé inconnue « {premier} » ({ou}). Clés permises ici : {permises}."))
    } else if m.starts_with("missing field") {
        faux("mod.manque", format!("Il manque « {premier} » ({ou})."))
    } else if m.starts_with("duplicate field") {
        faux("mod.double", format!("« {premier} » est écrit deux fois ({ou})."))
    } else if m.starts_with("unknown variant") {
        faux("mod.valeur", format!("« {premier} » n'existe pas ({ou}). Valeurs permises : {}.", noms.collect::<Vec<_>>().join(", ")))
    } else {
        faux("mod.illisible", format!("contenu.json ne se lit pas ({ou}) : vérifie les virgules, les guillemets et le genre des valeurs."))
    }
}

fn texte_propre(quoi: &str, t: &str, max: usize) -> Result<(), Refus> {
    if t.trim().is_empty() || t.chars().count() > max || t.chars().any(cachee) {
        return Err(faux("mod.texte", format!("{quoi} : de 1 à {max} caractères visibles, sur une ligne.")));
    }
    Ok(())
}

fn couleur(c: &str) -> Result<(), Refus> {
    match c.strip_prefix('#') {
        Some(h) if h.len() == 6 && h.bytes().all(|o| o.is_ascii_hexdigit()) => Ok(()),
        _ => Err(faux("mod.couleur", "Une couleur s'écrit « #RRGGBB », par exemple « #ffcc00 ».")),
    }
}

fn position(x: f64, y: f64, z: f64) -> Result<(), Refus> {
    if x.abs() <= 20_000.0 && y.abs() <= 20_000.0 && z.abs() <= 3_000.0 {
        Ok(())
    } else {
        Err(faux("mod.position", "Position hors de la carte : x et y jusqu'à 20000, z jusqu'à 3000."))
    }
}

fn verifier(c: &Contenu) -> Result<(), Refus> {
    if c.api.0 != API_MODS.0 || c.api > API_MODS {
        return Err(faux("mod.api", format!("Ce mod demande l'interface {}, ce HNH offre la {API_MODS}.", c.api)));
    }
    let mot = |m: &str| !m.is_empty() && m.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || o == b'-' || o == b'_');
    if c.id.len() > 48 || !c.id.contains('.') || !c.id.split('.').all(mot) {
        return Err(faux("mod.id", "« id » s'écrit « auteur.nom » : minuscules sans accent, chiffres, - et _, 48 caractères au plus."));
    }
    if c.local.is_none() && c.defi.is_none() {
        return Err(faux("mod.vide", "Ce mod ne fait rien : ajoute « local » ou « defi »."));
    }
    if let Some(l) = &c.local {
        if let Some(p) = &l.palette {
            [&p.marqueur, &p.marqueur_suivant, &p.texte, &p.contour].into_iter().flatten().try_for_each(|v| couleur(v))?;
        }
        if let Some(t) = &l.tailles
            && [t.marqueur, t.texte].into_iter().flatten().any(|v| !(0.5..=3.0).contains(&v))
        {
            return Err(faux("mod.taille", "Une taille va de 0.5 à 3."));
        }
        if let Some(t) = &l.textes {
            t.titre.iter().try_for_each(|v| texte_propre("Le titre", v, 60))?;
            t.description.iter().try_for_each(|v| texte_propre("La description", v, 200))?;
        }
    }
    c.defi.as_ref().map_or(Ok(()), verifier_defi)
}

fn verifier_defi(d: &Defi) -> Result<(), Refus> {
    texte_propre("Le titre du défi", &d.titre, 60)?;
    texte_propre("Le message de réussite", &d.reussite, 120)?;
    if d.points.is_empty() || d.points.len() > POINTS_MAX || d.marqueurs.len() > MARQUEURS_MAX {
        return Err(faux("mod.nombre", "Un défi a de 1 à 32 points de passage et 32 marqueurs au plus."));
    }
    for p in &d.points {
        texte_propre("Le texte d'un point", &p.texte, 120)?;
        position(p.x, p.y, p.z)?;
        if !(1.0..=50.0).contains(&p.rayon) {
            return Err(faux("mod.rayon", "Le rayon d'un point va de 1 à 50."));
        }
    }
    for m in &d.marqueurs {
        texte_propre("Le texte d'un marqueur", &m.texte, 60)?;
        position(m.x, m.y, m.z)?;
    }
    for (i, r) in d.roles.iter().enumerate() {
        let trop = if r.siege == Siege::Conducteur { 1 } else { 16 };
        if r.min > r.max || r.max == 0 || r.max > trop || d.roles[..i].iter().any(|a| a.siege == r.siege) {
            return Err(faux("mod.role", "Un rôle par siège, min au plus égal à max ; un seul conducteur, 16 personnes au plus."));
        }
    }
    if d.roles.len() > 1 && d.roles.iter().any(|r| r.siege == Siege::Libre) {
        return Err(faux("mod.role", "Le rôle « libre » s'utilise seul."));
    }
    if d.recompense.as_ref().is_some_and(|r| r.argent == 0 || r.argent > ARGENT_MAX) {
        return Err(faux("mod.recompense", format!("La récompense va de 1 à {ARGENT_MAX}.")));
    }
    if let Some(l) = &d.livree {
        [&l.couleur, &l.couleur2, &l.repli].into_iter().try_for_each(|v| couleur(v))?;
    }
    Ok(())
}
