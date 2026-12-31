// SPDX-License-Identifier: GPL-3.0-or-later
//! Le coeur du jeu en ligne a 4 : un hote (place 0) et trois invites (places 1 a 3), en etoile.
//! Aucun reseau ici : le noyau recoit des octets, rend des octets, et ne croit rien de ce qu'il recoit.
#![forbid(unsafe_code)]

mod horloge;
mod lissage;
mod message;
mod monde;
mod noyau;
mod octets;
mod partage;
mod regles;
mod sieges;

pub use noyau::Noyau;
pub use sieges::Mot;

/// 2 : la 1.17. Deux versions differentes ne jouent pas ensemble : chacune refuse les messages de l'autre des le premier.
pub const VERSION: u32 = 2;
pub const JOUEURS: usize = 4;
pub const VEHICULES: usize = 32;
/// `HnhEvenement.vers` : tout le monde.
pub const TOUS: u32 = u32::MAX;
/// Taille la plus grande d'un message, sur les deux canaux.
pub const MESSAGE_MAX: usize = 1100;

/// Monde partage : ce qu'un maitre decrit au plus, et ce qu'un joueur en lit au plus.
pub const MONDE_MAX: usize = 160;
pub const MONDE_LIRE: usize = 96;

pub const VIVANT: u32 = 1;
pub const VISE: u32 = 1 << 8;
/// `HnhEtat.drapeaux` : une mission reste a celui qui la joue ; il ne montre sa foule a personne et n'en recoit pas.
pub const EN_MISSION: u32 = 1 << 14;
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

/// Les familles d'`EV_MESSAGE` que le noyau connait : les 16 bits hauts de `numero`.
/// HC, ce qu'une version sait faire : le noyau la garde pour lui. HW, un coup sur la foule d'un maitre. HM, une action de l'hote.
/// 1.16.1 : HG, un geste d'un joueur. HD, les degats d'une voiture. HB, un passant du maitre blesse un joueur.
pub const FAMILLE_CAPACITE: u32 = 0x4843;
pub const FAMILLE_COUP: u32 = 0x4857;
pub const FAMILLE_HOTE: u32 = 0x484D;
pub const FAMILLE_GESTE: u32 = 0x4847;
pub const FAMILLE_DEGAT: u32 = 0x4844;
pub const FAMILLE_BLESSURE: u32 = 0x4842;
pub const FAMILLE_PRISE: u32 = 0x4856;
/// `HnhEvenement.a` d'un degat HD : ce bit dit une voiture de la foule, son maitre au-dessus du bit 32 ; sans lui, une voiture partagee.
pub const DEGAT_FOULE: u64 = 1 << 63;

/// `HnhMonde.genre`.
pub const G_PIETON: u8 = 1;
pub const G_VEHICULE: u8 = 2;
pub const G_ANIMAL: u8 = 3;
/// `HnhMonde.drapeaux`, ceux que le noyau regarde.
pub const W_MORT: u32 = 1;
pub const W_VISE: u32 = 1 << 7;
pub const W_TIRE: u32 = 1 << 8;
pub const W_BAGARRE: u32 = 1 << 9;
pub const W_MISSION: u32 = 1 << 10;
/// `HnhMonde.cible` : personne.
pub const SANS_CIBLE: u16 = 0xFFFF;
/// `Noyau::maitres` : quatre bits par place, tous inconnus.
pub const MAITRES_INCONNUS: u16 = 0xFFFF;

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

/// Combien de passants, de voitures qui roulent, de voitures garees et de betes un PC sait montrer. Meme disposition que l'en-tete C.
/// Tout a zero : il ne l'a pas dit.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HnhBudget {
    pub pietons: u16,
    pub roulent: u16,
    pub garees: u16,
    pub betes: u16,
}

impl HnhBudget {
    pub fn dit(&self) -> bool {
        *self != Self::default()
    }
    /// Le plus petit des deux, case par case.
    pub fn commun(self, autre: Self) -> Self {
        self.avec(autre, u16::min)
    }
    /// Personne ne montre plus que ce qu'un maitre decrit.
    fn borne(self) -> Self {
        let plein = MONDE_MAX as u16;
        self.commun(Self { pietons: plein, roulent: plein, garees: plein, betes: plein })
    }
    fn avec(self, b: Self, f: fn(u16, u16) -> u16) -> Self {
        Self { pietons: f(self.pietons, b.pietons), roulent: f(self.roulent, b.roulent), garees: f(self.garees, b.garees), betes: f(self.betes, b.betes) }
    }
}

/// Un vehicule partage. Un seul proprietaire, toujours, dit par l'hote : celui qui conduit ; vide, le dernier qui l'a conduite ; parti, l'hote.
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

/// Un passant, un animal ou une voiture de la foule d'un maitre. Memes champs que `HnhMonde` de l'en-tete C.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HnhMonde {
    pub temps_ms: u32,
    pub numero: u16,
    pub genre: u8,
    pub maitre: u8,
    pub modele: u64,
    pub pos: [f32; 3],
    pub vitesse: [f32; 3],
    pub cap: f32,
    pub tangage: f32,
    pub roulis: f32,
    pub drapeaux: u32,
    pub arme: u32,
    pub habit: u32,
    pub dans: u16,
    pub siege: i16,
    pub sante: u16,
    pub cible: u16,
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
    /// Une action de l'hote (famille HM) part chez l'invite `e.vers`. Pour tous : une fois pour chacun de ceux qui sont la.
    fn action(&mut self, _e: &HnhEvenement, _maintenant_ms: u64) {}
    /// Cet invite n'est plus la. S'il revient, son jeu repart de rien : ce que l'hote y avait allume est eteint.
    fn depart(&mut self, _place: u32, _maintenant_ms: u64) {}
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
