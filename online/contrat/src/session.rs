// SPDX-License-Identifier: GPL-3.0-or-later
//! Qui joue, avec quels droits, dans quelle session, et ce qu'il faut avoir pour entrer.
use crate::{Empreinte, Fait, Id, Instantane, Intention, JoueurId, Refus, Reponse, Version};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// A cree la campagne.
    Proprietaire,
    Gestionnaire,
    Membre,
    /// La pour ce soir : joue, mais la campagne ne lui appartient pas.
    Invite,
    /// Entre par une partie publique.
    Inconnu,
}

/// Heberger ce soir et gerer la campagne sont deux choses differentes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Droits {
    pub heberger: bool,
    pub inviter: bool,
    pub gerer: bool,
    pub restaurer: bool,
}

impl Role {
    pub fn droits(self) -> Droits {
        let (tout, membre) = (matches!(self, Self::Proprietaire | Self::Gestionnaire), self == Self::Membre);
        Droits { heberger: tout || membre, inviter: tout || membre, gerer: tout, restaurer: tout }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Participant {
    pub id: JoueurId,
    pub place: u8,
    pub nom: String,
    pub role: Role,
    /// Relie en ce moment.
    pub present: bool,
}

/// Ce qui ne se voit pas a l'ecran, lettres vides comprises : deux noms se liraient pareil, ou une phrase changerait de sens.
pub fn cachee(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Le nom montre aux autres : 1 a 24 caracteres visibles.
pub fn nom_propre(nom: &str) -> Result<String, Refus> {
    let n = nom.trim();
    match n.chars().count() {
        1..=24 if !n.chars().any(cachee) => Ok(n.to_owned()),
        _ => Err(Refus::nouveau("nom.faux", "Ce nom ne va pas : 1 à 24 lettres visibles.")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Publique,
    Amis,
    Invitation,
    Code,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combat {
    /// Personne ne blesse un autre joueur.
    #[default]
    Cooperation,
    TirAllie,
    PvpLibre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regles {
    pub combat: Combat,
    pub passif_permis: bool,
}

/// La partie que l'on ouvre sans rien choisir : on peut se blesser des l'ouverture, et qui ne veut pas se met en passif.
impl Default for Regles {
    fn default() -> Self {
        Self { combat: Combat::TirAllie, passif_permis: true }
    }
}

/// Qui doit avoir ce mod.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleMod {
    /// Chez soi seulement, sans effet sur la partie. Ne figure jamais dans les exigences.
    Personnel,
    /// Une apparence que les autres doivent pouvoir montrer ; un repli est permis.
    Apparence,
    /// Le meme contenu chez tous, sinon on n'entre pas.
    Commun,
    /// L'hote applique ses effets ; il faut l'avoir pour prendre la suite.
    Hote,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExigenceMod {
    pub id: String,
    pub nom: String,
    pub role: RoleMod,
    pub version: Version,
    pub empreinte: Empreinte,
    /// id, version la plus basse acceptee.
    pub dependances: Vec<(String, Version)>,
    /// Seulement les reglages qui changent la partie.
    pub parametres: BTreeMap<String, Value>,
    /// La forme de ce qu'il enregistre dans une campagne ; 0 : rien.
    pub sauvegarde: u32,
    pub redistribuable: bool,
    pub octets: u64,
}

/// Ce qu'il faut avoir pour entrer. L'ordre de `mods` est l'ordre de chargement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exigences {
    pub jeu: String,
    pub hnh: String,
    pub protocole: u32,
    pub api_mods: Version,
    pub mods: Vec<ExigenceMod>,
}

impl Exigences {
    pub fn empreinte(&self) -> Empreinte {
        Empreinte::de(serde_json::to_string(self).expect("s'ecrit toujours").as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResumeCampagne {
    pub id: Id,
    pub nom: String,
    pub membres: Vec<String>,
    pub point: String,
    /// Secondes depuis 1970.
    pub enregistree: u64,
    pub empreinte: Empreinte,
}

/// Ce que le launcher montre avant d'entrer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FicheSession {
    pub session: Id,
    pub nom: String,
    pub hote: String,
    pub genre: Genre,
    pub places: u8,
    pub presents: u8,
    pub regles: Regles,
    pub campagne: Option<ResumeCampagne>,
    pub exigences: Exigences,
}

impl FicheSession {
    /// Ce qu'un PC apprend tant que l'hote n'a pas dit oui : qui recoit, combien de joueurs et de places, le nom de la campagne et les mods communs.
    /// Ni les autres membres, ni le dernier point, ni les mods des autres. Le nom de la partie, son genre et ses regles restent : l'hote les ecrit pour ca.
    pub fn avant_le_oui(&self) -> Self {
        let mut f = self.clone();
        f.campagne = f.campagne.map(|c| ResumeCampagne { id: Id([0; 16]), membres: Vec::new(), point: String::new(), enregistree: 0, empreinte: Empreinte([0; 32]), ..c });
        f.exigences.mods.retain(|m| m.role == RoleMod::Commun);
        f
    }
}

/// Un mod pret sur ce PC, tel qu'il se presente a l'hote (declare, pas prouve : un client modifie peut mentir, l'hote juge donc chaque intention).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModPret {
    pub id: String,
    pub version: Version,
    pub empreinte: Empreinte,
}

/// Ce qu'un PC dit de lui en frappant a la porte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entree {
    pub nom: String,
    pub protocole: u32,
    pub jeu: String,
    pub hnh: String,
    pub mods: Vec<ModPret>,
}

/// Tout ce qui passe entre deux PC hors des mouvements (`noyau`), dans l'ordre et sans perte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "p", content = "c", rename_all = "snake_case")]
pub enum Paquet {
    /// Vide : demander la fiche, sans entrer.
    Fiche(Option<Box<FicheSession>>),
    Entree(Entree),
    /// L'hote doit encore dire oui.
    Attente,
    Admis { place: u8, participants: Vec<Participant>, etat: Box<Instantane> },
    /// Non, et la liaison se ferme ensuite.
    Ferme(Refus),
    /// Un depart volontaire.
    Adieu,
    Participants(Vec<Participant>),
    Intention(Intention),
    Reponse(Reponse),
    Fait(Fait),
    /// « J'en suis la », pour recevoir la suite.
    Rattraper { epoque: u64, seq: u64 },
    Etat(Box<Instantane>),
    /// L'empreinte de l'etat a ce numero, pour voir une divergence.
    Controle { epoque: u64, seq: u64, empreinte: Empreinte },
    /// Le langage propre a `releve`.
    Releve(Value),
    /// Le langage propre a `campagne` (les gros morceaux passent par le canal des copies).
    Campagne(Value),
    /// Le chat. `de` est ecrit par l'hote, jamais cru venant d'un invite ; `groupe` : a son groupe seulement.
    Message { de: Option<JoueurId>, groupe: bool, texte: String },
}
