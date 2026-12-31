// SPDX-License-Identifier: GPL-3.0-or-later
//! Un juge branche chez l'hote : ce qu'il ne croit pas ne part chez personne. Sans juge, rien ne change (`quatre.rs`).
use hnh_noyau::*;
use std::sync::{Arc, Mutex};

type Notes = Arc<Mutex<Vec<(u32, u32, f32)>>>;

/// Ne croit rien au-dela de 100 m, et note les degats portes.
struct Severe(Notes);

impl Juge for Severe {
    fn ou_est(&mut self, _: u32, e: &HnhEtat, _: u64) -> [f32; 3] {
        if e.pos[0] > 100.0 { [100.0, 0.0, 0.0] } else { e.pos }
    }
    fn degats(&mut self, e: &HnhEvenement, _: u64) {
        self.0.lock().unwrap().push((e.de, e.vers, e.force));
    }
}

/// Croit tout, et note ce que l'hote fait aux autres, et qui s'en va.
struct Temoin(Arc<Mutex<Vec<String>>>);

impl Juge for Temoin {
    fn ou_est(&mut self, _: u32, e: &HnhEtat, _: u64) -> [f32; 3] {
        e.pos
    }
    fn degats(&mut self, _: &HnhEvenement, _: u64) {}
    fn action(&mut self, e: &HnhEvenement, ms: u64) {
        self.0.lock().unwrap().push(format!("action {} vers {} a {ms}", e.numero & 0xFFFF, e.vers));
    }
    fn depart(&mut self, place: u32, ms: u64) {
        self.0.lock().unwrap().push(format!("depart {place} a {ms}"));
    }
}

/// Un hote, son juge, et deux invites, sur une ligne parfaite.
struct Table {
    h: Noyau,
    inv: [Noyau; 2],
    ms: u64,
    notes: Notes,
}

impl Table {
    fn nouvelle() -> Self {
        let (mut h, notes) = (Noyau::hote(0), Notes::default());
        h.juger_par(Box::new(Severe(notes.clone())));
        h.arrivee(1, 0);
        h.arrivee(2, 0);
        let mut t = Self { h, inv: [Noyau::invite(0), Noyau::invite(0)], ms: 0, notes };
        t.jouer(3_000, 40.0, None);
        t
    }
    /// Le premier invite dit etre a `x`, et sa voiture a `auto` ; le second ne bouge pas.
    fn jouer(&mut self, duree: u64, x: f32, auto: Option<f32>) {
        for _ in 0..duree / 5 {
            let ms = self.ms;
            for e in self.h.a_envoyer(ms) {
                self.inv[e.vers as usize - 1].recevoir(0, e.canal, &e.octets, ms).unwrap();
            }
            for (i, n) in self.inv.iter_mut().enumerate() {
                for e in n.a_envoyer(ms) {
                    self.h.recevoir(i as u32 + 1, e.canal, &e.octets, ms).unwrap();
                }
            }
            if ms.is_multiple_of(30) {
                let e = HnhEtat { drapeaux: VIVANT, pos: [x, 0.0, 0.0], vitesse: [50.0, 0.0, 0.0], sante: 1000, ..HnhEtat::default() };
                // Pas encore relies : refuse, et c'est normal.
                let _ = self.inv[0].poser_etat(&e, ms);
                let _ = self.inv[1].poser_etat(&HnhEtat { pos: [90.0, 0.0, 0.0], vitesse: [0.0; 3], ..e }, ms);
                if let Some(x) = auto {
                    let v = HnhVehicule { numero: 7, modele: 0xCAFE, pos: [x, 0.0, 0.0], orientation: [0.0, 0.0, 0.0, 1.0], moteur: 1000, caisse: 1000, drapeaux: 1, ..HnhVehicule::default() };
                    self.inv[0].poser_vehicule(&v, ms).unwrap();
                }
            }
            self.ms += 5;
        }
    }
    /// Ou l'hote, puis l'autre invite, voient le premier.
    fn vu(&self) -> [Option<f32>; 2] {
        [self.h.ou_est(1, self.ms), self.inv[1].lire_etat(1, self.ms)].map(|e| e.map(|e| e.pos[0]))
    }
    fn voiture(&self) -> [Vec<f32>; 2] {
        [&self.h, &self.inv[1]].map(|n| n.lire_vehicules(self.ms).iter().map(|v| v.pos[0]).collect())
    }
}

#[test]
fn ce_que_le_juge_ne_croit_pas_ne_part_chez_personne() {
    let mut t = Table::nouvelle();
    assert!(t.vu().iter().all(|x| x.is_some_and(|x| (40.0..60.0).contains(&x))), "{:?}", t.vu());
    t.jouer(3_000, 9_000.0, None);
    assert_eq!(t.vu(), [Some(100.0); 2], "tenu la ou le juge le croit, et immobile");
    let e = HnhEvenement { sorte: EV_DEGATS, vers: 2, force: 40.0, a: GENRE_TIR << 32 | 1, pos: [100.0, 0.0, 0.0], ..HnhEvenement::default() };
    t.inv[0].poser_evenement(&e).unwrap();
    t.jouer(200, 9_000.0, None);
    assert_eq!(*t.notes.lock().unwrap(), [(1, 2, 40.0)], "le juge sait qui a frappe qui");
}

#[test]
fn sa_voiture_ne_part_pas_sans_lui() {
    let mut t = Table::nouvelle();
    let b = Mot { siege: -1, joueur: 1, passagers: 3, reponse: true, accorde: true }.ecrire();
    t.h.poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: TOUS, numero: 7, a: 0xCAFE, b, ..HnhEvenement::default() }).unwrap();
    t.jouer(200, 40.0, None);
    t.jouer(2_000, 40.0, Some(41.0));
    assert_eq!(t.voiture(), [[41.0], [41.0]]);
    t.jouer(2_000, 9_000.0, Some(9_001.0));
    assert_eq!(t.voiture(), [[41.0], [41.0]], "elle reste ou elle etait, elle ne disparait pas");
    t.jouer(2_000, 200.0, Some(200.0));
    assert_eq!(t.voiture(), [[200.0], [200.0]], "a un retard pres, elle suit");
}

/// Le juge apprend une action quand elle part, jamais avant, et seulement de l'hote. Il sait aussi qui s'en va.
#[test]
fn le_juge_sait_ce_que_l_hote_fait() {
    let mut t = Table::nouvelle();
    let notes = Arc::new(Mutex::new(Vec::new()));
    t.h.juger_par(Box::new(Temoin(notes.clone())));
    let action = |famille: u32, vers, n| HnhEvenement { sorte: EV_MESSAGE, vers, numero: famille << 16 | n, ..HnhEvenement::default() };
    let hm = |vers, n| action(FAMILLE_HOTE, vers, n);
    assert_eq!(t.h.poser_evenement(&hm(3, 1)), Err(Refus::PERSONNE));
    assert_eq!(t.inv[0].poser_evenement(&hm(2, 5)), Err(Refus::RESERVE));
    assert!([hm(2, 1), hm(TOUS, 5), action(0x4854, TOUS, 5)].iter().all(|e| t.h.poser_evenement(e).is_ok()));
    t.inv[0].poser_evenement(&action(0x4854, 2, 5)).unwrap();
    t.jouer(200, 40.0, None);
    let ms = t.ms;
    t.h.depart(1, ms);
    t.h.depart(1, ms);
    // Le premier n'est plus la : un ordre pour tous ne le concerne pas.
    t.h.poser_evenement(&hm(TOUS, 1)).unwrap();
    // Le second revient d'un coup, sans etre parti : son jeu repart quand meme de rien.
    t.h.arrivee(2, ms);
    let attendu = [
        "action 1 vers 2 a 2995".to_owned(), "action 5 vers 1 a 2995".into(), "action 5 vers 2 a 2995".into(),
        format!("depart 1 a {ms}"), format!("action 1 vers 2 a {ms}"), format!("depart 2 a {ms}"),
    ];
    assert_eq!(*notes.lock().unwrap(), attendu);
}
