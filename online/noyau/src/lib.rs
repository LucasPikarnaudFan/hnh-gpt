// SPDX-License-Identifier: GPL-3.0-or-later
//! Le coeur du jeu en ligne a 4 : un hote (place 0) et trois invites (places 1 a 3), en etoile.
//! Aucun reseau ici : le noyau recoit des octets, rend des octets, et ne croit rien de ce qu'il recoit.
#![forbid(unsafe_code)]

mod horloge;
mod lissage;
mod message;
mod noyau;
mod octets;
mod regles;
mod sieges;

pub use noyau::Noyau;
pub use sieges::Mot;

pub const VERSION: u32 = 1;
pub const JOUEURS: usize = 4;
pub const VEHICULES: usize = 32;
/// `HnhEvenement.vers` : tout le monde.
pub const TOUS: u32 = u32::MAX;
/// Taille la plus grande d'un message, sur les deux canaux.
pub const MESSAGE_MAX: usize = 1100;

pub const VIVANT: u32 = 1;
pub const VISE: u32 = 1 << 8;
pub const DETRUIT: u32 = 16;
/// `HnhEvenement.a >> 32` d'un DEGATS : 1, un coup de pres ; 2, une balle.
pub const GENRE_COUP: u64 = 1;
pub const GENRE_TIR: u64 = 2;

pub const EV_COUP: u32 = 1;
pub const EV_TIR: u32 = 2;
pub const EV_DEGATS: u32 = 3;
pub const EV_MORT: u32 = 4;
pub const EV_MONTER: u32 = 5;
pub const EV_DESCENDRE: u32 = 6;
pub const EV_METEO: u32 = 7;
pub const EV_HEURE: u32 = 8;
pub const EV_MISSION: u32 = 9;
pub const EV_MESSAGE: u32 = 10;
pub const EV_ARRIVEE: u32 = 11;
pub const EV_DEPART: u32 = 12;
pub const EV_RECHERCHE: u32 = 13;

/// Un joueur. Memes champs, memes noms et meme disposition que `HnhEtat` de l'en-tete C.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HnhEtat {
    pub temps_ms: u32,
    pub drapeaux: u32,
    pub pos: [f32; 3],
    pub vitesse: [f32; 3],
    pub cap: f32,
    pub vise: [f32; 3],
    pub modele: u64,
    pub arme: u32,
    pub sante: u16,
    pub armure: u16,
    pub vehicule: u32,
    pub siege: i32,
}

/// Un vehicule partage. Celui qui conduit fait foi, sinon l'hote.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HnhVehicule {
    pub temps_ms: u32,
    pub numero: u32,
    pub modele: u64,
    pub pos: [f32; 3],
    pub orientation: [f32; 4],
    pub vitesse: [f32; 3],
    pub rotation: [f32; 3],
    pub volant: f32,
    pub gaz: f32,
    pub frein: f32,
    pub moteur: u16,
    pub caisse: u16,
    pub drapeaux: u32,
    pub fait_foi: u32,
}

/// Un evenement : arrive toujours, dans l'ordre, une seule fois, tel que le jeu l'a pose. Les cases de chaque sorte sont dans l'en-tete C.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HnhEvenement {
    pub sorte: u32,
    pub de: u32,
    pub vers: u32,
    pub numero: u32,
    pub pos: [f32; 3],
    pub force: f32,
    pub a: u64,
    pub b: u64,
}

/// `Rapide` : peut se perdre ou arriver dans le desordre. `Sur` : arrive toujours, dans l'ordre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canal {
    Rapide,
    Sur,
}

/// Des octets a porter a une place reliee directement (etoile : un invite ne parle qu'a la place 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envoi {
    pub vers: u32,
    pub canal: Canal,
    pub octets: Vec<u8>,
}

/// Chez l'hote : ce qu'il pense de ce que dit un invite, avant de le croire et de le relayer. Sans juge, tout ce qui est dans les bornes passe.
pub trait Juge: Send {
    /// Ou est ce joueur, pour tous. `e.vehicule` et `e.siege` viennent deja de la table de l'hote.
    fn ou_est(&mut self, place: u32, e: &HnhEtat, maintenant_ms: u64) -> [f32; 3];
    /// Un degat qui part chez l'invite `e.vers`.
    fn degats(&mut self, e: &HnhEvenement, maintenant_ms: u64);
}

/// Non : le nombre que le jeu recoit, toujours negatif, et la raison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refus(pub i32, pub &'static str);

impl Refus {
    pub const PAS_EN_LIGNE: Self = Self(-1, "pas encore en ligne");
    pub const HORS_BORNES: Self = Self(-2, "hors bornes");
    pub const TROP_SOUVENT: Self = Self(-3, "trop d'evenements");
    pub const RESERVE: Self = Self(-4, "reserve a l'hote, ou dit pour un autre que soi");
    pub const PERSONNE: Self = Self(-5, "personne a cette place");
    pub const TROP_LOIN: Self = Self(-6, "trop loin, ou place inconnue");
    pub const TROP_DE_DEGATS: Self = Self(-7, "trop de degats");
    /// Un message recu d'une liaison qui n'est pas, ou plus, ouverte.
    pub const PAS_RELIE: Self = Self(-8, "liaison inconnue");
    /// Un message que notre code n'ecrit jamais : l'autre est modifie.
    pub const FAUX_MESSAGE: i32 = -9;

    const fn message(raison: &'static str) -> Self {
        Self(Self::FAUX_MESSAGE, raison)
    }
}
