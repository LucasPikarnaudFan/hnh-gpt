// SPDX-License-Identifier: GPL-3.0-or-later
//! Les fichiers de CE PC. Rien ne part d'ici. Ecrits a cote puis renommes ; une ligne abimee ne perd qu'elle.
use crate::{Avatar, Catalogue};
use hnh_contrat::{JoueurId, Refus, nom_propre};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FICHIER_MAX: u64 = 256 * 1024;
const SIGNALEMENTS_MAX: u32 = 200;
const NOTE_MAX: usize = 500;
const MESSAGES_MAX: usize = 20;
const MESSAGE_MAX: usize = 300;

fn disque(_: std::io::Error) -> Refus {
    // Jamais le message de Windows : il porte des chemins.
    Refus::nouveau("disque", "Impossible d'enregistrer sur ce PC.")
}

fn ecrire(chemin: &Path, octets: &[u8]) -> Result<(), Refus> {
    let neuf = chemin.with_extension("neuf");
    if let Some(d) = chemin.parent() {
        fs::create_dir_all(d).map_err(disque)?;
    }
    let fait = (|| {
        let mut f = File::create(&neuf)?;
        f.write_all(octets)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&neuf, chemin)
    })();
    if fait.is_err() {
        let _ = fs::remove_file(&neuf);
    }
    fait.map_err(disque)
}

/// Rien : absent. Une erreur : il est la, mais illisible en ce moment (un autre programme le tient) ; ce n'est pas un fichier vide.
/// Jamais plus de `FICHIER_MAX` + 1 octets lus : un de trop dit « trop gros ».
fn lire(chemin: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut essais = 20;
    loop {
        let mut o = Vec::new();
        match File::open(chemin).and_then(|f| f.take(FICHIER_MAX + 1).read_to_end(&mut o)) {
            Ok(_) => return Ok(Some(o)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if essais == 0 => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
        essais -= 1;
    }
}

#[derive(Serialize, Deserialize)]
struct Ligne {
    id: JoueurId,
    nom: String,
}

/// Une liste de joueurs, par cle : amis (0), blocages (1), sourdines (2).
#[derive(Debug)]
pub struct Liste<const GENRE: u8> {
    chemin: PathBuf,
    qui: BTreeMap<JoueurId, String>,
    /// Le fichier est la, mais n'a pas pu se lire : `qui` est vide faute de mieux, et rien ne s'ecrit par-dessus.
    illisible: bool,
}

pub type Amis = Liste<0>;
pub type Blocages = Liste<1>;
pub type Sourdines = Liste<2>;

impl<const GENRE: u8> Liste<GENRE> {
    const MAX: usize = if GENRE == 0 { 256 } else { 1024 };

    pub fn ouvrir(racine: &Path) -> Self {
        let chemin = racine.join(match GENRE {
            0 => "amis.jsonl",
            1 => "blocages.jsonl",
            _ => "sourdines.jsonl",
        });
        let (mut qui, lu) = (BTreeMap::new(), lire(&chemin));
        let illisible = lu.is_err();
        if let Ok(Some(octets)) = lu {
            let mut abime = octets.len() as u64 > FICHIER_MAX;
            let octets = if abime { Vec::new() } else { octets };
            for l in octets.split(|&o| o == b'\n').filter(|l| !l.trim_ascii().is_empty()) {
                match serde_json::from_slice::<Ligne>(l) {
                    Ok(l) if qui.len() < Self::MAX => {
                        let nom = nom_propre(&l.nom).unwrap_or_else(|_| "Inconnu".to_owned());
                        qui.insert(l.id, nom);
                    }
                    _ => abime = true,
                }
            }
            if abime {
                // On garde l'original de cote avant qu'un prochain enregistrement ne l'ecrase.
                let _ = fs::copy(&chemin, chemin.with_extension("abime"));
            }
        }
        Self { chemin, qui, illisible }
    }

    /// A demander avant de se fier a une liste vide : un blocage illisible n'est pas un blocage leve.
    pub fn lisible(&self) -> Result<(), Refus> {
        if self.illisible { Err(Refus::nouveau("disque", "Cette liste est illisible en ce moment : rien n'est changé. Réessaie.")) } else { Ok(()) }
    }

    pub fn contient(&self, id: &JoueurId) -> bool {
        self.qui.contains_key(id)
    }

    pub fn tous(&self) -> impl Iterator<Item = (&JoueurId, &str)> {
        self.qui.iter().map(|(i, n)| (i, n.as_str()))
    }

    pub fn ajouter(&mut self, id: JoueurId, nom: &str) -> Result<(), Refus> {
        let nom = nom_propre(nom)?;
        if !self.contient(&id) && self.qui.len() >= Self::MAX {
            return Err(Refus::nouveau("liste.pleine", "Cette liste est pleine."));
        }
        let avant = self.qui.insert(id, nom);
        self.enregistrer().inspect_err(|_| match avant {
            Some(n) => drop(self.qui.insert(id, n)),
            None => drop(self.qui.remove(&id)),
        })
    }

    pub fn retirer(&mut self, id: &JoueurId) -> Result<(), Refus> {
        self.lisible()?;
        let Some(nom) = self.qui.remove(id) else { return Ok(()) };
        self.enregistrer().inspect_err(|_| drop(self.qui.insert(*id, nom)))
    }

    fn enregistrer(&self) -> Result<(), Refus> {
        self.lisible()?;
        let mut t = String::new();
        for (id, nom) in &self.qui {
            t.push_str(&serde_json::to_string(&Ligne { id: *id, nom: nom.clone() }).map_err(|e| disque(e.into()))?);
            t.push('\n');
        }
        ecrire(&self.chemin, t.as_bytes())
    }
}

/// Bloquer retire aussi des amis. Le blocage d'abord : c'est lui qui protege.
pub fn bloquer(blocages: &mut Blocages, amis: &mut Amis, id: JoueurId, nom: &str) -> Result<(), Refus> {
    blocages.ajouter(id, nom)?;
    amis.retirer(&id)
}

/// Faut-il montrer son message (ou jouer sa voix) ?
pub fn entend(de: &JoueurId, blocages: &Blocages, sourdines: &Sourdines) -> bool {
    !blocages.contient(de) && !sourdines.contient(de)
}

/// Le personnage enregistre sur ce PC.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Personnage {
    pub nom: String,
    pub avatar: Avatar,
}

impl Personnage {
    /// Absent ou abime : un personnage vide (l'avatar 0 se montre comme le repli).
    pub fn lire(racine: &Path) -> Self {
        let chemin = racine.join("personnage.json");
        let lu = lire(&chemin).ok().flatten().and_then(|o| serde_json::from_slice::<Self>(&o).ok()).filter(|p| nom_propre(&p.nom).is_ok());
        if lu.is_none() && chemin.exists() {
            let _ = fs::copy(&chemin, chemin.with_extension("abime"));
        }
        lu.unwrap_or_default()
    }

    pub fn enregistrer(&self, racine: &Path, c: &Catalogue) -> Result<(), Refus> {
        self.avatar.valider(c)?;
        let p = Self { nom: nom_propre(&self.nom)?, avatar: self.avatar };
        ecrire(&racine.join("personnage.json"), &serde_json::to_vec(&p).map_err(|e| disque(e.into()))?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motif {
    Insultes,
    Harcelement,
    Triche,
    NomTrompeur,
    Autre,
}

/// Ce que le joueur a choisi d'y mettre. Reste sur ce PC.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signalement {
    pub contre: JoueurId,
    pub nom: String,
    pub motif: Motif,
    pub note: String,
    pub messages: Vec<String>,
    /// Secondes depuis 1970, donnees par l'appelant.
    pub quand: u64,
}

/// Rend le numero du fichier ecrit dans `signalements`. N'ecrase jamais un signalement.
pub fn signaler(racine: &Path, s: &Signalement) -> Result<u32, Refus> {
    if s.note.chars().count() > NOTE_MAX || s.messages.len() > MESSAGES_MAX || s.messages.iter().any(|m| m.chars().count() > MESSAGE_MAX) || s.nom.chars().count() > 24 {
        return Err(Refus::nouveau("signalement.long", "Ce signalement est trop long."));
    }
    let dossier = racine.join("signalements");
    let (n, chemin) = (0..SIGNALEMENTS_MAX)
        .map(|n| (n, dossier.join(format!("signalement-{n:03}.json"))))
        .find(|(_, c)| !c.exists())
        .ok_or_else(|| Refus::nouveau("signalement.plein", "Trop de signalements gardés : videz le dossier."))?;
    ecrire(&chemin, &serde_json::to_vec_pretty(s).map_err(|e| disque(e.into()))?)?;
    Ok(n)
}
