// SPDX-License-Identifier: GPL-3.0-or-later
//! Une mission ecrite en JSON. Un fichier de mod est une donnee hostile : taille bornee avant lecture, tout est verifie.
use hnh_contrat::Refus;
use serde::Deserialize;

const FICHIER_MAX: usize = 32 * 1024;
const TEXTE_MAX: usize = 200;

#[derive(Clone, Debug, Deserialize)]
pub struct Definition {
    pub id: String,
    pub titre: String,
    pub resume: String,
    pub min: u8,
    pub max: u8,
    /// Argent gagne a la reussite, partage selon les parts.
    pub argent: u32,
    pub roles: Vec<RoleMission>,
    pub etapes: Vec<Etape>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RoleMission {
    pub id: String,
    pub nom: String,
    pub min: u8,
    pub max: u8,
}

/// Les positions sont en metres entiers.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "genre", rename_all = "snake_case")]
pub enum Etape {
    Trajet {
        texte: String,
        x: i32,
        y: i32,
        z: i32,
        rayon: u32,
        /// Combien doivent y etre ; 0 : tous ceux qui jouent.
        #[serde(default)]
        combien: u8,
        #[serde(default)]
        a_verifier: bool,
    },
    /// Chaque action compte une fois, qui que ce soit qui la fasse.
    Objectif { texte: String, actions: Vec<String> },
    Cinematique { nom: String, texte: String, delai_s: u32 },
    /// Franchie toute seule : la campagne s'enregistre.
    Reprise {},
}

fn nom(n: &str) -> bool {
    !n.is_empty() && n.len() <= 32 && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn texte(t: &str) -> bool {
    !t.is_empty() && t.len() <= TEXTE_MAX && !t.chars().any(char::is_control)
}

impl Definition {
    pub fn lire(json: &str) -> Result<Self, Refus> {
        let faux = |pourquoi: &str| Refus::nouveau("mission.fausse", format!("Mission mal écrite : {pourquoi}."));
        if json.len() > FICHIER_MAX {
            return Err(faux("fichier trop gros"));
        }
        let d: Self = serde_json::from_str(json).map_err(|_| faux("fichier illisible"))?;
        if !nom(&d.id) || !texte(&d.titre) || !texte(&d.resume) {
            return Err(faux("nom ou texte"));
        }
        if d.min == 0 || d.min > d.max || d.max > 32 {
            return Err(faux("nombre de joueurs"));
        }
        if d.roles.is_empty() || d.roles.len() > 8 || d.roles.iter().any(|r| !nom(&r.id) || !texte(&r.nom) || r.min > r.max || r.max == 0) {
            return Err(faux("rôles"));
        }
        let places: u32 = d.roles.iter().map(|r| u32::from(r.max)).sum();
        let tenus: u32 = d.roles.iter().map(|r| u32::from(r.min)).sum();
        if places < u32::from(d.min) || tenus > u32::from(d.max) {
            return Err(faux("rôles et joueurs ne vont pas ensemble"));
        }
        let reprise = |e: &Etape| matches!(e, Etape::Reprise {});
        if d.etapes.is_empty() || d.etapes.len() > 32 || d.etapes.first().is_some_and(reprise) || d.etapes.last().is_some_and(reprise)
            || d.etapes.windows(2).any(|w| reprise(&w[0]) && reprise(&w[1]))
        {
            return Err(faux("suite des étapes"));
        }
        for e in &d.etapes {
            let bonne = match e {
                Etape::Trajet { texte: t, rayon, .. } => texte(t) && (1..=1000).contains(rayon),
                Etape::Objectif { texte: t, actions } => texte(t) && (1..=32).contains(&actions.len()) && actions.iter().all(|a| nom(a)),
                Etape::Cinematique { nom: n, texte: t, delai_s } => nom(n) && texte(t) && (1..=600).contains(delai_s),
                Etape::Reprise {} => true,
            };
            if !bonne {
                return Err(faux("une étape"));
            }
        }
        Ok(d)
    }
}
