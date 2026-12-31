// SPDX-License-Identifier: GPL-3.0-or-later
//! Chez l'hote : la garde (`hnh-garde`) branchee sur le canal rapide. Le noyau connait des places, la garde connait des joueurs.

use crate::api::JOUEURS;
use hnh_contrat::JoueurId;
use hnh_garde::{Avis, Coup, Garde, Geste, Vu};
use hnh_noyau::{GENRE_COUP, HnhEtat, HnhEvenement, Juge, Noyau};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

struct Etat {
    garde: Garde,
    places: [Option<JoueurId>; JOUEURS],
    /// La place de l'hote : il n'est pas dans la table des places.
    hote: usize,
    ici: [[f32; 3]; JOUEURS],
    /// Ceux qu'un autre joueur peut blesser, d'apres les regles de la partie.
    blessables: [bool; JOUEURS],
}

/// Partage entre le fil du reseau et la seance : tenu quelques microsecondes, et toujours pris en dernier.
#[derive(Clone)]
pub struct Arbitre(Arc<Mutex<Etat>>);

impl Default for Arbitre {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Etat { garde: Garde::nouvelle(|_| false), places: [None; JOUEURS], hote: 0, ici: [[0.0; 3]; JOUEURS], blessables: [false; JOUEURS] })))
    }
}

impl Arbitre {
    fn etat(&self) -> MutexGuard<'_, Etat> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Un coeur d'hote qui demande son avis a la garde, a cette place.
    pub fn noyau(&self, place: u32, ms: u64) -> Noyau {
        let mut n = Noyau::hote_a(place, ms);
        self.juger(&mut n);
        n
    }
    /// Ce coeur-la tient la partie a partir d'ici : il demande son avis a la garde.
    pub fn juger(&self, n: &mut Noyau) {
        self.etat().hote = n.chef() as usize;
        n.juger_par(Box::new(self.clone()));
    }
    // Ici seuls les invités sont observés. Même un hôte habituel est jugé comme les autres quand il rejoint.
    /// Qui n'a plus sa place, ou change d'hote, n'a plus rien de ce que l'hote avait allume chez lui.
    pub fn asseoir(&self, places: &[Option<JoueurId>; JOUEURS]) {
        let mut s = self.etat();
        let avant = std::mem::replace(&mut s.places, *places);
        for q in avant.iter().zip(places).filter(|(a, b)| a != b).filter_map(|(a, _)| a.as_ref()) {
            s.garde.geste(q, Geste::Proteger(false), 0);
        }
    }
    fn geste(&self, place: u32, g: Geste, ms: u64) {
        let mut s = self.etat();
        if let Some(q) = s.places.get(place as usize).copied().flatten() {
            s.garde.geste(&q, g, ms);
        }
    }
    pub fn blessables(&self, qui: [bool; JOUEURS]) {
        self.etat().blessables = qui;
    }
    pub fn deplacement_voulu(&self, ms: u64) {
        self.etat().garde.deplacement_voulu(ms);
    }
    pub fn avis(&self) -> Vec<Avis> {
        self.etat().garde.avis()
    }
}

impl Juge for Arbitre {
    fn ou_est(&mut self, place: u32, e: &HnhEtat, ms: u64) -> [f32; 3] {
        let mut s = self.etat();
        let i = place as usize;
        let Some(qui) = s.places.get(i).copied().flatten() else { return e.pos };
        let v = Vu {
            temps_ms: e.temps_ms, drapeaux: e.drapeaux, pos: e.pos, vitesse: e.vitesse, modele: e.modele, sante: e.sante, armure: e.armure, assis: e.vehicule != 0,
        };
        let ici = s.garde.etat(&qui, &v, ms);
        s.ici[i] = ici;
        ici
    }

    fn degats(&mut self, e: &HnhEvenement, ms: u64) {
        let mut s = self.etat();
        let (de, vers) = (e.de as usize, e.vers as usize);
        // L'hote qui tire n'est pas dans la table des places : un nom a lui, jamais celui d'un invite.
        let tireur = if de == s.hote { Some(JoueurId([0; 32])) } else { s.places.get(de).copied().flatten() };
        let (Some(tireur), Some(Some(victime)), Some(true)) = (tireur, s.places.get(vers).copied(), s.blessables.get(vers).copied()) else { return };
        let distance = (0..3).map(|k| (e.pos[k] - s.ici[vers][k]).powi(2)).sum::<f32>().sqrt();
        s.garde.coup(&tireur, &victime, &Coup { suite: e.a as u32, de_pres: e.a >> 32 == GENRE_COUP, force: e.force, distance }, ms);
    }

    /// Les actions de `hnh_online_pouvoirs.hpp` qu'une garde prendrait pour une triche. Courir ou sauter plus fort reste bien en dessous de
    /// ce qu'elle laisse passer.
    fn action(&mut self, e: &HnhEvenement, ms: u64) {
        let geste = match (e.numero & 0xFFFF, e.a) {
            (1, _) => Geste::Amener,
            (2 | 3, _) => Geste::Soigner,
            (5, 0 | 1) => Geste::Proteger(e.a == 1),
            (13, _) => Geste::Proteger(false),
            // L'etat voulu (1.17) : les deux premiers bits sont l'invincible. Un ami qui revient l'est de nouveau, sans attendre.
            (0x20, a) => Geste::Proteger(a & 0x3 != 0),
            _ => return,
        };
        self.geste(e.vers, geste, ms);
    }

    fn depart(&mut self, place: u32, ms: u64) {
        self.geste(place, Geste::Proteger(false), ms);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use hnh_garde::Genre;
    use hnh_noyau::{EV_DEGATS, EV_MESSAGE, FAMILLE_HOTE, GENRE_TIR};

    const B: JoueurId = JoueurId([2; 32]);
    const C: JoueurId = JoueurId([3; 32]);
    const ASSIS: [Option<JoueurId>; JOUEURS] = [None, Some(B), Some(C), None];

    /// Chez l'hote, une partie ou l'on peut se blesser : B a la place 1, C a la 2.
    struct Table {
        a: Arbitre,
        ms: u64,
        suite: u64,
    }

    impl Table {
        fn nouvelle() -> Self {
            let mut t = Self { a: Arbitre::default(), ms: 10_000, suite: 0 };
            t.a.asseoir(&ASSIS);
            t.a.blessables([false, true, true, false]);
            t.dire(1, 0.0);
            t.dire(2, 0.0);
            t
        }
        fn ordre(&mut self, vers: &[u32], action: u32, a: u64) {
            for vers in vers.iter().copied() {
                self.a.action(&HnhEvenement { sorte: EV_MESSAGE, vers, numero: FAMILLE_HOTE << 16 | action, a, ..HnhEvenement::default() }, self.ms);
            }
        }
        /// Ce joueur dit etre a `x`. Vrai : l'hote le croit.
        fn dire(&mut self, place: u32, x: f32) -> bool {
            self.ms += 50;
            let e = HnhEtat { temps_ms: self.ms as u32, drapeaux: 1, pos: [x, 0.0, 0.0], sante: 1000, ..HnhEtat::default() };
            self.a.ou_est(place, &e, self.ms) == e.pos
        }
        /// Une minute de balles, dix par seconde, sur deux joueurs que rien ne blesse. Qui est signale ?
        fn mitrailler(mut self) -> Vec<JoueurId> {
            for _ in 0..600 {
                self.suite += 1;
                for vers in [1, 2] {
                    self.dire(vers, 0.0);
                    self.a.degats(&HnhEvenement { sorte: EV_DEGATS, vers, force: 90.0, a: GENRE_TIR << 32 | self.suite, ..HnhEvenement::default() }, self.ms);
                }
            }
            let avis = self.a.avis();
            assert!(avis.iter().all(|a| a.genre == Genre::Vie));
            [B, C].into_iter().filter(|q| avis.iter().any(|a| a.qui == *q)).collect()
        }
    }

    /// Pour chaque facon d'eteindre, celui que l'hote avait rendu invincible est juge comme avant.
    #[test]
    fn l_invincible_de_l_hote_n_est_pas_suspect() {
        let apres = |faire: &dyn Fn(&mut Table)| {
            let mut t = Table::nouvelle();
            faire(&mut t);
            t.mitrailler()
        };
        assert_eq!(apres(&|_| {}), [B, C], "sans ordre, les deux se voient");
        assert_eq!(apres(&|t| t.ordre(&[1], 5, 1)), [C], "lui seul");
        assert_eq!(apres(&|t| t.ordre(&[1, 2], 5, 1)), [], "tout le monde");
        assert_eq!(apres(&|t| t.ordre(&[1], 0x20, 0x7)), [C], "l'etat voulu, avec l'invincible dedans");
        assert_eq!(apres(&|t| t.ordre(&[1, 2], 0x20, 0xF_0000_0000_000C)), [B, C], "et sans lui");
        assert_eq!(apres(&|t| [1, 4, 6, 7, 8, 9, 10, 11, 12].iter().for_each(|n| t.ordre(&[1, 2], *n, 1))), [B, C], "les autres actions n'y changent rien");
        for (quoi, eteindre) in [
            ("il l'eteint", &(|t: &mut Table| t.ordre(&[1], 5, 0)) as &dyn Fn(&mut Table)),
            ("il arrete tout", &|t| t.ordre(&[1, 2], 13, 0)),
            ("il ne le veut plus", &|t| t.ordre(&[1], 0x20, 0x4)),
            ("B s'en va", &|t| t.a.depart(1, t.ms)),
            ("sa place change de main, puis il revient", &|t| [[None, Some(C), None, None], ASSIS].iter().for_each(|l| t.a.asseoir(l))),
            ("l'hote change", &|t| [[None; JOUEURS], ASSIS].iter().for_each(|l| t.a.asseoir(l))),
        ] {
            let l = apres(&|t| {
                t.ordre(&[1], 5, 1);
                eteindre(t);
            });
            assert_eq!(l, [B, C], "{quoi}");
        }
    }

    /// L'ordre excuse le saut de celui qu'il nomme, et de lui seul.
    #[test]
    fn l_hote_amene_celui_qu_il_nomme() {
        for (vers, croit) in [(&[1][..], [true, false]), (&[2], [false, true]), (&[1, 2], [true, true]), (&[0, 3, 4, 99], [false, false])] {
            let mut t = Table::nouvelle();
            t.ordre(vers, 1, 0);
            t.ms += 12_000;
            // Un etat chacun d'abord : sans cela, c'est leur silence qui les excuserait.
            for _ in 0..40 {
                t.dire(1, 0.0);
                t.dire(2, 0.0);
            }
            assert_eq!([t.dire(1, 4_000.0), t.dire(2, 4_000.0)], croit, "{vers:?}");
        }
    }
}
