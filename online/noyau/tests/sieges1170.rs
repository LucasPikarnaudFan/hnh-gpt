// SPDX-License-Identifier: GPL-3.0-or-later
//! Les sieges, a quatre, sur un mauvais reseau (1.17) : deux demandes au meme instant, une coupure et un retour, une place rendue. Le jeu de l'hote
//! decide ; ici, un juge aussi simple que possible tient sa place. Tous les PC doivent dire la meme table, vite, et jamais deux joueurs sur un siege.

use hnh_noyau::*;

const MODELE: u64 = 0xCAFE;

struct Vol { arrive: u64, de: usize, vers: usize, canal: Canal, octets: Vec<u8> }
struct Banc {
    t: u64,
    noyaux: [Noyau; 4],
    relies: [bool; 4],
    vols: Vec<Vol>,
    dernier_sur: [[u64; 4]; 4],
    hasard: u64,
    perte: u64,
    /// Le jeu de l'hote : (voiture, siege, joueur), et combien il a refuse.
    juge: Vec<(u32, i32, u32)>,
    refuses: u32,
}

impl Banc {
    fn new(graine: u64, perte: u64) -> Self {
        let mut b = Self {
            t: 0,
            noyaux: std::array::from_fn(|i| if i == 0 { Noyau::hote(0) } else { Noyau::invite(0) }),
            relies: [true, false, false, false], vols: Vec::new(), dernier_sur: [[0; 4]; 4], hasard: graine, perte: 0, juge: Vec::new(), refuses: 0,
        };
        (1..4).for_each(|i| b.relier(i));
        b.avancer(2000);
        b.perte = perte;
        b
    }
    fn sous(&mut self, n: u64) -> u64 {
        self.hasard = self.hasard.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.hasard >> 33) % n
    }
    fn relier(&mut self, i: usize) {
        self.relies[i] = true;
        (self.dernier_sur[0][i], self.dernier_sur[i][0]) = (0, 0);
        self.noyaux[0].arrivee(i as u32, self.t);
    }
    fn couper(&mut self, i: usize) {
        self.relies[i] = false;
        self.vols.retain(|v| v.de != i && v.vers != i);
        self.noyaux[0].depart(i as u32, self.t);
        self.noyaux[i].depart(0, self.t);
    }
    fn avancer(&mut self, ms: u64) {
        for _ in 0..ms {
            self.t += 1;
            let mut arrives: Vec<Vol> = Vec::new();
            let mut i = 0;
            while i < self.vols.len() {
                if self.vols[i].arrive <= self.t { arrives.push(self.vols.remove(i)) } else { i += 1 }
            }
            arrives.sort_by_key(|v| v.arrive);
            for v in arrives {
                self.noyaux[v.vers].recevoir(v.de as u32, v.canal, &v.octets, self.t).expect("un message honnete passe");
            }
            if self.t.is_multiple_of(16) {
                for i in (0..4).filter(|i| self.relies[*i]) {
                    let etat = HnhEtat { drapeaux: VIVANT, pos: [i as f32 * 3.0, 0.0, 0.0], modele: 7 + i as u64, sante: 1000, ..HnhEtat::default() };
                    self.noyaux[i].poser_etat(&etat, self.t).unwrap();
                }
            }
            if self.t.is_multiple_of(5) {
                for i in (0..4).filter(|i| self.relies[*i]).collect::<Vec<_>>() {
                    for e in self.noyaux[i].a_envoyer(self.t) { self.partir(i, e); }
                }
            }
            for i in 0..4 {
                while let Some(e) = self.noyaux[i].evenement() { if i == 0 { self.juger(e) } }
            }
        }
    }
    fn partir(&mut self, de: usize, e: Envoi) {
        let vers = e.vers as usize;
        if !self.relies[vers] { return }
        let mut arrive = self.t + 40 + self.sous(60);
        if e.canal == Canal::Sur {
            while self.sous(100) < self.perte { arrive += 200; }
            arrive = arrive.max(self.dernier_sur[de][vers]);
            self.dernier_sur[de][vers] = arrive;
        } else if self.sous(100) < self.perte { return }
        self.vols.push(Vol { arrive, de, vers, canal: e.canal, octets: e.octets });
    }
    fn juger(&mut self, e: HnhEvenement) {
        match e.sorte {
            EV_DEPART | EV_DESCENDRE => self.juge.retain(|a| a.2 != e.de),
            EV_MONTER => {
                let m = Mot::lire(e.b).unwrap();
                assert!(!m.reponse && m.joueur == e.de, "un invite ne demande que pour lui");
                let accorde = !self.juge.iter().any(|a| (a.0, a.1) == (e.numero, m.siege) && a.2 != e.de);
                if accorde {
                    self.juge.retain(|a| a.2 != e.de);
                    self.juge.push((e.numero, m.siege, e.de));
                } else { self.refuses += 1 }
                let b = Mot { reponse: true, accorde, ..m }.ecrire();
                let vers = if accorde { TOUS } else { e.de };
                self.noyaux[0].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers, numero: e.numero, a: MODELE, b, ..HnhEvenement::default() }).unwrap();
            }
            _ => {}
        }
    }
    fn demander(&mut self, i: usize, numero: u32, siege: i32) {
        let b = Mot { siege, joueur: i as u32, passagers: 3, reponse: false, accorde: false }.ecrire();
        self.noyaux[i].poser_evenement(&HnhEvenement { sorte: EV_MONTER, numero, a: MODELE, b, ..HnhEvenement::default() }).unwrap();
    }
    fn descendre(&mut self, i: usize, numero: u32, siege: i32) {
        let b = Mot { siege, joueur: i as u32, passagers: 0, reponse: false, accorde: false }.ecrire();
        self.noyaux[i].poser_evenement(&HnhEvenement { sorte: EV_DESCENDRE, vers: TOUS, numero, b, ..HnhEvenement::default() }).unwrap();
    }
    /// Ce que le PC `i` montre des autres : (joueur, voiture, siege).
    fn vu(&self, i: usize) -> Vec<(u32, u32, i32)> {
        (0..4).filter_map(|j| self.noyaux[i].lire_etat(j, self.t).filter(|e| e.vehicule != 0).map(|e| (j, e.vehicule, e.siege))).collect()
    }
    /// Combien de temps avant que tous les PC relies disent la table du juge.
    fn jusqu_a_l_accord(&mut self, au_plus: u64) -> u64 {
        for ms in 0..=au_plus {
            let mut vrai: Vec<_> = self.juge.iter().map(|a| (a.2, a.0, a.1)).collect();
            vrai.sort_unstable();
            if (0..4).filter(|i| self.relies[*i]).all(|i| self.vu(i) == vrai.iter().copied().filter(|a| a.0 != i as u32).collect::<Vec<_>>()) { return ms }
            self.avancer(1);
        }
        panic!("apres {au_plus} ms : juge {:?}, vus {:?}", self.juge, (0..4).map(|i| self.vu(i)).collect::<Vec<_>>());
    }
}

/// Trois invites demandent le meme siege a la meme milliseconde, trente fois : un seul l'a, chez tout le monde, et les deux autres le savent.
#[test]
fn memes_demandes_au_meme_instant() {
    let mut pire = 0;
    for graine in 0..10 {
        let mut b = Banc::new(graine, 20);
        for tour in 0..3 {
            b.refuses = 0;
            (1..4).for_each(|i| b.demander(i, 9, 0));
            b.avancer(60);
            let ms = b.jusqu_a_l_accord(3000);
            while b.refuses < 2 || b.juge.len() != 1 { b.avancer(1); }
            pire = pire.max(ms + 60).max(60 + b.jusqu_a_l_accord(3000));
            let qui = b.juge[0].2 as usize;
            // Les refuses prennent les places d'a cote : trois joueurs, trois sieges.
            for (rang, i) in (1..4).filter(|i| *i != qui).enumerate() { b.demander(i, 9, rang as i32 + 1); }
            while b.juge.len() < 3 { b.avancer(1); }
            b.jusqu_a_l_accord(3000);
            let mut places: Vec<_> = b.juge.iter().map(|a| a.1).collect();
            places.sort_unstable();
            assert_eq!(places, [0, 1, 2], "graine {graine}, tour {tour}");
            for a in b.juge.clone() { b.descendre(a.2 as usize, a.0, a.1); }
            while !b.juge.is_empty() { b.avancer(1); }
            b.jusqu_a_l_accord(3000);
        }
    }
    println!("sieges 1.17 : la meme table partout, au pire {pire} ms apres trois demandes simultanees");
    assert!(pire <= 2000);
}

/// Sans perte, une place rendue est libre partout en moins de 250 ms, et celui qui la demande aussitot l'obtient.
#[test]
fn place_rendue_tout_de_suite() {
    let mut b = Banc::new(3, 0);
    b.demander(1, 5, -1);
    b.demander(2, 5, 0);
    while b.juge.len() < 2 { b.avancer(1); }
    assert!(b.jusqu_a_l_accord(1000) <= 250);
    b.descendre(1, 5, -1);
    b.demander(3, 5, -1);  // la meme milliseconde : l'hote voit d'abord la sortie, ou refuse ; jamais deux conducteurs
    b.avancer(400);
    if b.juge.iter().all(|a| a.2 != 3) { b.demander(3, 5, -1); b.avancer(400); }
    assert_eq!(b.vu(0), [(2, 5, 0), (3, 5, -1)]);
    assert_eq!(b.vu(1), [(2, 5, 0), (3, 5, -1)]);
    assert!(b.jusqu_a_l_accord(0) == 0);
    // Une fin de sortie en retard ne lui reprend pas la voiture ou il vient de monter.
    b.demander(2, 6, -1);
    b.avancer(400);
    b.descendre(2, 5, 0);
    b.avancer(400);
    assert_eq!(b.vu(1), [(2, 6, -1), (3, 5, -1)]);
}

/// Il conduit, sa connexion tombe : sa place est libre chez les autres tout de suite. Il revient, redemande, et la table est la meme partout.
#[test]
fn coupure_et_retour() {
    for graine in 0..6 {
        let mut b = Banc::new(100 + graine, 15);
        b.demander(1, 7, -1);
        b.demander(2, 7, 0);
        while b.juge.len() < 2 { b.avancer(1); }
        b.jusqu_a_l_accord(3000);
        b.couper(1);
        b.avancer(1);
        assert!(b.vu(0).iter().all(|a| a.0 != 1), "chez l'hote, sa place est libre a l'instant");
        while !b.juge.iter().all(|a| a.2 != 1) { b.avancer(1); }
        b.jusqu_a_l_accord(2000);
        // Le passager prend le volant ; l'autre revient et le demande aussi : refuse, puis a cote.
        b.demander(2, 7, -1);
        while !b.juge.contains(&(7, -1, 2)) { b.avancer(1); }
        b.noyaux[1] = Noyau::invite(b.t);
        b.relier(1);
        b.avancer(1500);
        assert_eq!(b.vu(1), [(2, 7, -1)], "graine {graine} : la table lui est redite a son retour");
        b.demander(1, 7, -1);
        b.avancer(1500);
        assert!(b.refuses >= 1 && b.juge.iter().all(|a| a.2 != 1));
        b.demander(1, 7, 0);
        while b.juge.len() < 2 { b.avancer(1); }
        b.jusqu_a_l_accord(3000);
        assert_eq!(b.vu(3), [(1, 7, 0), (2, 7, -1)]);
    }
}
