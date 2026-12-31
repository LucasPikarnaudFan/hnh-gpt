// SPDX-License-Identifier: GPL-3.0-or-later
//! L'ordre que le launcher ecrit apres un clic du joueur, et que le jeu lit une seule fois.
use crate::{Exigences, Genre, Id, Refus, Regles, nom_propre};
use serde::{Deserialize, Serialize};

const ORDRE_MAX: usize = 256 * 1024;
const VALABLE: u64 = 600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chemin {
    /// Rien ne sort de ce PC.
    #[default]
    CePc,
    Maison,
    Direct,
    Relais,
}

impl Chemin {
    /// Ce que le joueur doit savoir avant de choisir.
    pub fn dit(self) -> &'static str {
        match self {
            Self::CePc => "Sur ce PC seulement : rien ne sort.",
            Self::Maison => "Dans la maison : seuls les PC de ton réseau peuvent te joindre.",
            Self::Direct => "Direct par internet : chaque joueur de la partie peut voir ton adresse internet.",
            Self::Relais => "Par un relais : les joueurs ne voient pas ton adresse. Le relais voit les adresses et les heures, pas le contenu.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Faire {
    Creer,
    Rejoindre,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ordre {
    pub v: u32,
    pub faire: Faire,
    pub nom: String,
    pub genre: Genre,
    pub places: u8,
    pub regles: Regles,
    pub campagne: Option<Id>,
    pub code: Option<String>,
    pub profil: String,
    pub exigences: Exigences,
    #[serde(default)]
    pub chemin: Chemin,
    pub relais: Option<String>,
    /// Le joueur a clique sur un chemin qui sort de ce PC, apres avoir lu `Chemin::dit`.
    #[serde(default)]
    pub accord: bool,
    /// Secondes depuis 1970.
    pub cree_a: u64,
    /// Le jeu s'etait arrete d'un coup : la meme partie. L'hote rouvre avec le code d'avant, l'invite attend l'hote aussi longtemps qu'il faut.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reprise: bool,
}

impl Ordre {
    pub fn lire(texte: &str, maintenant: u64) -> Result<Self, Refus> {
        let faux = |t: &str| Refus::nouveau("ordre.faux", t);
        if texte.len() > ORDRE_MAX {
            return Err(faux("L'ordre du launcher est trop long."));
        }
        let o: Self = serde_json::from_str(texte).map_err(|_| faux("L'ordre du launcher est illisible."))?;
        o.verifier(maintenant)?;
        Ok(o)
    }

    pub fn verifier(&self, maintenant: u64) -> Result<(), Refus> {
        let faux = |t: &str| Refus::nouveau("ordre.faux", t);
        if self.v != 1 {
            return Err(faux("L'ordre vient d'une autre version du launcher."));
        }
        if maintenant.abs_diff(self.cree_a) > VALABLE {
            return Err(Refus::nouveau("ordre.vieux", "Cet ordre a plus de dix minutes : relance depuis le launcher."));
        }
        if self.chemin != Chemin::CePc && !self.accord {
            return Err(Refus::nouveau("ordre.accord", "Jouer hors de ce PC demande ton accord dans le launcher."));
        }
        if self.chemin == Chemin::Relais && !self.relais.as_deref().is_some_and(|r| r.starts_with("https://") && r.len() <= 200) {
            return Err(faux("Il manque l'adresse du relais."));
        }
        match self.faire {
            Faire::Creer => {
                nom_propre(&self.nom)?;
                if !(2..=4).contains(&self.places) {
                    return Err(faux("Une partie va de 2 à 4 joueurs."));
                }
            }
            Faire::Rejoindre if !self.code.as_deref().is_some_and(|c| (1..=512).contains(&c.len())) => return Err(faux("Il manque le code de la partie.")),
            Faire::Rejoindre => {}
        }
        Ok(())
    }
}
