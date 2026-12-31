// SPDX-License-Identifier: GPL-3.0-or-later
//! Une partie ou tout le monde n'a pas la meme version. A cote : le noyau de la 1.15.9, copie telle quelle et jamais retouchee (`crate::`), avec
//! le meme numero de version que celui des 1.16 ; celui d'aujourd'hui est `hnh_noyau`. Ils se refusent des le premier message, des deux cotes, et
//! ceux qui ont la meme version que l'hote jouent comme si de rien n'etait.
#![forbid(unsafe_code)]
#![allow(dead_code)]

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

// ---- les deux versions ensemble

use hnh_noyau as neuf;

enum Un {
    Vieux(Box<Noyau>),
    Neuf(Box<neuf::Noyau>),
}

/// Les deux versions ont les memes structures : chaque champ passe de l'une a l'autre.
macro_rules! passer {
    ($de:expr => $($vers:ident)::+ { $($champ:ident),* }) => {{ let d = $de; $($vers)::+ { $($champ: d.$champ),* } }};
}
macro_rules! etat {
    ($e:expr => $($t:ident)::+) => { passer!($e => $($t)::+ { temps_ms, drapeaux, pos, vitesse, cap, vise, modele, arme, sante, armure, vehicule, siege }) };
}
macro_rules! evenement {
    ($e:expr => $($t:ident)::+) => { passer!($e => $($t)::+ { sorte, de, vers, numero, pos, force, a, b }) };
}

impl Un {
    fn recevoir(&mut self, de: u32, sur: bool, octets: &[u8], ici: u64) -> Result<(), i32> {
        match self {
            Un::Vieux(n) => n.recevoir(de, if sur { Canal::Sur } else { Canal::Rapide }, octets, ici).map_err(|r| r.0),
            Un::Neuf(n) => n.recevoir(de, if sur { neuf::Canal::Sur } else { neuf::Canal::Rapide }, octets, ici).map_err(|r| r.0),
        }
    }
    fn a_envoyer(&mut self, ici: u64) -> Vec<(usize, bool, Vec<u8>)> {
        match self {
            Un::Vieux(n) => n.a_envoyer(ici).into_iter().map(|e| (e.vers as usize, e.canal == Canal::Sur, e.octets)).collect(),
            Un::Neuf(n) => n.a_envoyer(ici).into_iter().map(|e| (e.vers as usize, e.canal == neuf::Canal::Sur, e.octets)).collect(),
        }
    }
    fn depart(&mut self, place: u32, ici: u64) {
        match self {
            Un::Vieux(n) => n.depart(place, ici),
            Un::Neuf(n) => n.depart(place, ici),
        }
    }
    fn poser_etat(&mut self, e: HnhEtat, ici: u64) {
        match self {
            Un::Vieux(n) => n.poser_etat(&e, ici).unwrap(),
            Un::Neuf(n) => n.poser_etat(&etat!(e => neuf::HnhEtat), ici).unwrap(),
        }
    }
    fn poser_vehicule(&mut self, v: HnhVehicule, ici: u64) {
        match self {
            Un::Vieux(n) => n.poser_vehicule(&v, ici).unwrap(),
            Un::Neuf(n) => {
                let v = passer!(v => neuf::HnhVehicule { temps_ms, numero, modele, pos, orientation, vitesse, rotation, volant, gaz, frein, moteur, caisse, drapeaux, fait_foi });
                n.poser_vehicule(&v, ici).unwrap();
            }
        }
    }
    fn poser_evenement(&mut self, e: HnhEvenement) {
        match self {
            Un::Vieux(n) => n.poser_evenement(&e).unwrap(),
            Un::Neuf(n) => n.poser_evenement(&evenement!(e => neuf::HnhEvenement)).unwrap(),
        }
    }
    fn evenement(&mut self) -> Option<HnhEvenement> {
        match self {
            Un::Vieux(n) => n.evenement(),
            Un::Neuf(n) => n.evenement().map(|e| evenement!(e => HnhEvenement)),
        }
    }
    fn lire_etat(&self, place: u32, ici: u64) -> Option<HnhEtat> {
        match self {
            Un::Vieux(n) => n.lire_etat(place, ici),
            Un::Neuf(n) => n.lire_etat(place, ici).map(|e| etat!(e => HnhEtat)),
        }
    }
    fn presents(&self) -> u32 {
        match self {
            Un::Vieux(n) => n.presents(),
            Un::Neuf(n) => n.presents(),
        }
    }
    fn maitres(&self) -> u16 {
        match self {
            Un::Vieux(_) => 0xFFFF,
            Un::Neuf(n) => n.maitres(),
        }
    }
    fn savent(&self) -> u32 {
        match self {
            Un::Vieux(_) => 0,
            Un::Neuf(n) => n.savent(),
        }
    }
    fn foule_lue(&self, ici: u64) -> usize {
        match self {
            Un::Vieux(_) => 0,
            Un::Neuf(n) => n.lire_monde(ici).len(),
        }
    }
}

struct Partie {
    t: u64,
    noyaux: Vec<Un>,
    vols: Vec<(u64, usize, usize, bool, Vec<u8>)>,
    graine: u64,
    perte: u64,
    dernier: [[u64; 4]; 4],
    /// Numero de la voiture que chacun conduit ; 0 : a pied.
    autos: [u32; 4],
    recus: [Vec<HnhEvenement>; 4],
    partis: (u64, u64),
    /// Un bit par place : sa version, puis sa liaison coupee, et combien de messages il a fallu pour s'en rendre compte.
    neufs: u32,
    coupes: u32,
    refus: Vec<(usize, usize)>,
}

impl Partie {
    /// `neufs` : un bit par place qui a la version d'aujourd'hui.
    fn nouvelle(neufs: u32, graine: u64, perte: u64) -> Self {
        let un = |i: usize| match (neufs >> i & 1 == 1, i) {
            (true, 0) => Un::Neuf(Box::new(neuf::Noyau::hote(0))),
            (true, _) => Un::Neuf(Box::new(neuf::Noyau::invite(0))),
            (false, 0) => Un::Vieux(Box::new(Noyau::hote(0))),
            (false, _) => Un::Vieux(Box::new(Noyau::invite(0))),
        };
        let mut noyaux: Vec<Un> = (0..4).map(un).collect();
        for i in 1..4 {
            match &mut noyaux[0] {
                Un::Vieux(n) => n.arrivee(i, 0),
                Un::Neuf(n) => n.arrivee(i, 0),
            }
        }
        Self { t: 0, noyaux, vols: Vec::new(), graine, perte, dernier: [[0; 4]; 4], autos: [0; 4], recus: Default::default(), partis: (0, 0), neufs, coupes: 0, refus: Vec::new() }
    }
    fn alea(&mut self, n: u64) -> u64 {
        self.graine = self.graine.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.graine >> 33) % n
    }
    fn ou(i: usize, t: u64) -> [f32; 3] {
        let s = t as f32 / 1000.0;
        [i as f32 * 10.0 + 8.0 * (s * 0.8).sin(), 8.0 * (s * 0.8).cos(), 3.0]
    }
    fn jouer(&mut self) {
        let t = self.t;
        if !t.is_multiple_of(33) {
            return;
        }
        for i in 0..4 {
            let (pos, vitesse) = (Self::ou(i, t), [6.4 * (t as f32 * 0.0008).cos(), -6.4 * (t as f32 * 0.0008).sin(), 0.0]);
            self.noyaux[i].poser_etat(HnhEtat { drapeaux: VIVANT, pos, vitesse, modele: 7, sante: 1000, ..HnhEtat::default() }, t);
            if self.autos[i] != 0 {
                let v = HnhVehicule { numero: self.autos[i], modele: 10, pos, vitesse, orientation: [0.0, 0.0, 0.0, 1.0], moteur: 1000, caisse: 1000, ..HnhVehicule::default() };
                self.noyaux[i].poser_vehicule(v, t);
            }
            // Chaque jeu neuf decrit sa foule : quatre-vingt-dix passants autour de lui.
            if let Un::Neuf(n) = &mut self.noyaux[i] && t.is_multiple_of(132) {
                let passant = |k: u16| {
                    let a = t as f32 / 4000.0 + f32::from(k);
                    let pos = [pos[0] + a.cos() * (10.0 + f32::from(k)), pos[1] + a.sin() * (10.0 + f32::from(k)), 3.0];
                    (neuf::HnhMonde { numero: k, genre: neuf::G_PIETON, modele: 5, pos, vitesse: [1.0, 0.5, 0.0], sante: 1000, cible: neuf::SANS_CIBLE, ..neuf::HnhMonde::default() }, t)
                };
                let _ = n.poser_monde(&(1..=90).map(passant).collect::<Vec<_>>());
            }
        }
    }
    /// Aucun message d'une meme version n'est refuse, chez personne. Celui d'une autre l'est toujours, et coupe la liaison, comme le transport.
    fn avancer(&mut self, ms: u64) {
        for _ in 0..ms {
            self.t += 1;
            let t = self.t;
            let (mut la, reste): (Vec<_>, Vec<_>) = std::mem::take(&mut self.vols).into_iter().partition(|v| v.0 <= t);
            self.vols = reste;
            la.sort_by_key(|v| v.0);
            for (_, de, vers, sur, octets) in la {
                let invite = de.max(vers);
                if self.coupes >> invite & 1 == 1 { continue; }
                let r = self.noyaux[vers].recevoir(de as u32, sur, &octets, t);
                if self.neufs >> de & 1 == self.neufs >> vers & 1 {
                    assert_eq!(r, Ok(()), "de {de} vers {vers}");
                } else {
                    assert_eq!(r, Err(-9), "de {de} vers {vers} : un message d'une autre version ne passe jamais");
                    self.refus.push((de, vers));
                    self.coupes |= 1 << invite;
                    self.noyaux[0].depart(invite as u32, t);
                    self.noyaux[invite].depart(0, t);
                }
            }
            self.jouer();
            if t.is_multiple_of(5) {
                for de in 0..4 {
                    for (vers, sur, octets) in self.noyaux[de].a_envoyer(t) {
                        if de == 0 {
                            self.partis = (self.partis.0 + octets.len() as u64, self.partis.1 + 1);
                        }
                        let mut arrive = t + 30 + self.alea(10);
                        if sur {
                            while self.alea(100) < self.perte {
                                arrive += 200;
                            }
                            arrive = arrive.max(self.dernier[de][vers]);
                            self.dernier[de][vers] = arrive;
                        } else if self.alea(100) < self.perte {
                            continue;
                        }
                        self.vols.push((arrive, de, vers, sur, octets));
                    }
                }
            }
            for i in 0..4 {
                while let Some(e) = self.noyaux[i].evenement() {
                    self.recus[i].push(e);
                }
            }
        }
    }
    fn conduire(&mut self) {
        for joueur in 0..4_u32 {
            let b = Mot { siege: -1, joueur, passagers: 3, reponse: true, accorde: true }.ecrire();
            self.noyaux[0].poser_evenement(HnhEvenement { sorte: EV_MONTER, vers: TOUS, numero: joueur + 1, a: 10, b, ..HnhEvenement::default() });
        }
        self.avancer(500);
        self.autos = [1, 2, 3, 4];
    }
}

/// Tous les melanges possibles, hote compris. Le premier message de l'autre version est refuse, dans un sens comme dans l'autre : rien n'en est
/// montre ni rendu au jeu. Le reste de la partie continue.
#[test]
fn les_deux_versions_se_refusent_proprement() {
    for neufs in 0..16_u32 {
        let mut p = Partie::nouvelle(neufs, 7 + u64::from(neufs), 3);
        let meme = |i: usize| neufs >> i & 1 == neufs & 1;
        p.avancer(400);
        let restent: u32 = (0..4).filter(|i| meme(*i)).map(|i| 1 << i).sum();
        assert_eq!(p.coupes, 15 & !restent, "versions {neufs:04b} : coupes en moins d'une demi-seconde");
        assert_eq!(p.refus.len() as u32, (15 & !restent).count_ones(), "un seul message suffit : {:?}", p.refus);
        p.avancer(4600);
        for de in (0..4).filter(|i| meme(*i)) {
            p.noyaux[de].poser_evenement(HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, numero: 0x4854_0001, a: 70 + de as u64, ..HnhEvenement::default() });
        }
        for _ in 0..100 {
            p.avancer(50);
            for i in 0..4 {
                assert_eq!(p.noyaux[i].presents(), if meme(i) { restent } else { 0 }, "versions {neufs:04b}, place {i}");
                for j in (0..4).filter(|j| *j != i) {
                    let vu = p.noyaux[i].lire_etat(j as u32, p.t);
                    assert_eq!(vu.is_some(), meme(i) && meme(j), "versions {neufs:04b} : {i} voit {j}");
                    let Some(vu) = vu else { continue };
                    let vrai = Partie::ou(j, u64::from(vu.temps_ms).saturating_sub(1000));
                    let ecart = (0..3).map(|k| (vu.pos[k] - vrai[k]).powi(2)).sum::<f32>().sqrt();
                    assert!(ecart < 0.5, "versions {neufs:04b}, {i} voit {j} a {ecart} m");
                }
            }
        }
        for i in 0..4 {
            let messages: Vec<_> = p.recus[i].iter().filter(|e| e.sorte == EV_MESSAGE && e.numero >> 16 == 0x4854).map(|e| e.de as usize).collect();
            let attendus = (0..4).filter(|j| *j != i && meme(i) && meme(*j)).count();
            assert!(messages.len() == attendus && messages.iter().all(|j| meme(*j)), "versions {neufs:04b}, place {i} : {messages:?}");
        }
    }
}

/// Ce que l'hote envoie en tout a trois invites, avant et maintenant. La foule prend au plus 14 Ko par seconde et par invite (5 en 1.16.0),
/// et le pire est ici : quatre-vingt-dix passants qui ne vont jamais ou leur vitesse le dit, donc que personne ne peut deviner.
#[test]
fn debit_de_l_hote_a_quatre() {
    for (dit, perte, conduisent) in [("a pied", 0, false), ("a pied, 1 % de pertes", 1, false), ("quatre au volant", 0, true), ("quatre au volant, 1 % de pertes", 1, true)] {
        let mesure = |neufs| {
            let mut p = Partie::nouvelle(neufs, 5, perte);
            p.avancer(5000);
            if conduisent {
                p.conduire();
            }
            p.avancer(3000);
            p.partis = (0, 0);
            p.avancer(20_000);
            (p.partis.0 as f64 / 20_000.0, p.partis.1 as f64 / 20.0)
        };
        let (avant, apres) = (mesure(0), mesure(15));
        println!("{dit} : 1.15.9 {:.1} ko/s en {:.0} messages/s, maintenant {:.1} ko/s en {:.0} messages/s", avant.0, avant.1, apres.0, apres.1);
        // Quand la ligne perd, les redites dependent des pertes qu'on a vues : a quelques centiemes pres d'une version a l'autre.
        let redites = if perte == 0 { 1.01 } else { 1.05 };
        assert!(apres.0 < avant.0 * redites + 3.0 * 14.5 && apres.1 < avant.1 * 1.05 + 5.0, "{avant:?} {apres:?}");
    }
}
