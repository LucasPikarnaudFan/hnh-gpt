// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce sur quoi toutes les parties de HNH Online s'accordent : identites, registre commun, fiche de session, lignes du jeu.
//! Ici, aucun reseau, aucun disque, aucune horloge : le temps et les octets viennent de l'appelant.
#![forbid(unsafe_code)]

mod droits;
mod ids;
mod ligne;
mod ordre;
mod registre;
mod session;

pub use droits::{mods_de_la_partie, mods_permis, permis_dans, sans_mods_a_lui};
pub use ids::{Empreinte, Id, JoueurId, Version};
pub use ligne::{ecrire_ligne, lire_ligne};
pub use ordre::{Chemin, Faire, Ordre};
pub use registre::{Contexte, EtatModule, Fait, Instantane, Intention, Module, Rattrapage, Registre, Reponse, Suite};
pub use session::{
    Combat, Droits, Entree, ExigenceMod, Exigences, FicheSession, Genre, ModPret, Paquet, Participant, Regles, ResumeCampagne, Role, RoleMod, cachee, nom_propre,
};

/// Les numeros de fait et d'epoque restent en dessous : aucun fichier ni aucun langage n'en perd un, et compter ne deborde jamais.
pub const NUMERO_MAX: u64 = 1 << 53;
/// Le protocole de HNH Online. Deux numeros differents ne jouent pas ensemble. Il est ecrit dans les campagnes gardees : le changer les rendrait
/// illisibles.
pub const PROTOCOLE: u32 = 2;
/// L'edition de HNH. Deux editions differentes ne jouent pas ensemble : le premier mot entre deux PC la dit, avant toute invitation.
pub const EDITION: u32 = 1170;
/// La place d'un joueur ne change jamais ; etre l'hote est un role. Faux : au canal rapide, l'hote est toujours a la place 0, et la partie repart de
/// rien quand il change, comme en 1.16. Le meme pour tous : c'est une constante, pas un reglage.
pub const PLACES_FIXES: bool = true;
/// L'interface offerte aux mods declaratifs.
pub const API_MODS: Version = Version(1, 0, 0);

/// Non, et pourquoi : `code` pour les programmes (« siege.pris »), `texte` en francais pour le joueur.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Refus {
    pub code: String,
    pub texte: String,
}

impl Refus {
    pub fn nouveau(code: &str, texte: impl Into<String>) -> Self {
        Self { code: code.into(), texte: texte.into() }
    }
}

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.texte, self.code)
    }
}

impl std::error::Error for Refus {}
