// SPDX-License-Identifier: GPL-3.0-or-later
//! Ouvrir, jouer, se couper n'importe quand, partir, recommencer : aucun appel du jeu ne doit jamais attendre.
//! HNH_TOURS : combien de parties (25 sinon).

use hnh_online::api::*;
use hnh_online::reseau::{Partie, Reglages};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LOCAL: Reglages = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 30_000 };

struct Montre {
    debut: Instant,
    /// Par joueur : quand son appel en cours a commence, en ms ; 0 : aucun.
    en_cours: [AtomicU64; 4],
    pires: Mutex<BTreeMap<&'static str, Duration>>,
}

impl Montre {
    fn appel<R>(&self, qui: usize, nom: &'static str, f: impl FnOnce() -> R) -> R {
        let t = Instant::now();
        self.en_cours[qui].store(self.debut.elapsed().as_millis() as u64 + 1, SeqCst);
        let r = f();
        self.en_cours[qui].store(0, SeqCst);
        let d = t.elapsed();
        let mut p = self.pires.lock().unwrap();
        let pire = p.entry(nom).or_default();
        *pire = d.max(*pire);
        r
    }
    fn plus_long(&self) -> u64 {
        let ms = self.debut.elapsed().as_millis() as u64;
        self.en_cours.iter().map(|c| c.load(SeqCst)).filter(|c| *c != 0).map(|c| ms.saturating_sub(c)).max().unwrap_or(0)
    }
}

struct Hasard(u32);
impl Hasard {
    fn de(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// Le jeu d'un joueur : tous les appels, sans repit, pendant `duree` ; puis il part et continue d'appeler un moment.
fn jouer(m: &Montre, moi: usize, p: &Partie, duree: Duration, mut h: Hasard) {
    let t = Instant::now();
    let mut parti = false;
    let mut n = 0_u32;
    while t.elapsed() < duree + Duration::from_millis(60) {
        n += 1;
        if !parti && t.elapsed() > duree {
            m.appel(moi, "quitter", || p.quitter());
            parti = true;
        }
        m.appel(moi, "phase", || p.phase());
        m.appel(moi, "statut", || p.statut().texte(false));
        m.appel(moi, "code", || p.code());
        let place = m.appel(moi, "place", || p.place());
        m.appel(moi, "presents", || p.presents());
        m.appel(moi, "ping_ms", || p.ping_ms(n % 5));
        let temps_ms = t.elapsed().as_millis() as u32 + 1;
        let etat = HnhEtat { temps_ms, pos: [n as f32 * 0.01, 0.0, 0.0], sante: 1000, ..Default::default() };
        let _ = m.appel(moi, "poser_etat", || p.poser_etat(&etat));
        let auto = HnhVehicule { temps_ms, numero: place + 1, orientation: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
        let _ = m.appel(moi, "poser_vehicule", || p.poser_vehicule(&auto));
        let e = HnhEvenement { sorte: 1 + h.de(13), vers: if h.de(2) == 0 { TOUS } else { h.de(4) }, numero: n, ..Default::default() };
        let _ = m.appel(moi, "poser_evenement", || p.poser_evenement(&e));
        for q in 0..4 {
            m.appel(moi, "lire_etat", || p.lire_etat(q));
        }
        m.appel(moi, "lire_vehicules", || p.lire_vehicules());
        while m.appel(moi, "evenement", || p.evenement()).is_some() {}
        match h.de(400) {
            0 => p.couper_pour_essai(h.de(4) as usize),
            1 => p.figer_pour_essai(true),
            2..20 => p.figer_pour_essai(false),
            _ => {}
        }
        std::thread::sleep(Duration::from_micros(u64::from(h.de(900))));
    }
}

#[test]
fn aucun_appel_ne_bloque_le_jeu() {
    let tours = std::env::var("HNH_TOURS").ok().and_then(|v| v.parse().ok()).unwrap_or(25);
    let m = Arc::new(Montre { debut: Instant::now(), en_cours: std::array::from_fn(|_| AtomicU64::new(0)), pires: Mutex::default() });
    let garde = m.clone();
    std::thread::spawn(move || {
        while garde.plus_long() < 3000 {
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("BLOQUE : un appel dure depuis plus de 3 s ; pires : {:?}", garde.pires.lock().unwrap());
        std::process::abort();
    });
    let mut entres = 0;
    for tour in 0..tours {
        let mut h = Hasard(0x9E37_79B9 ^ (tour * 7919 + 1));
        let hote = m.appel(0, "heberger", || Partie::heberger(LOCAL)).unwrap();
        while hote.code().is_empty() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut p = vec![hote];
        for i in 1..4 {
            let c = p[0].code();
            p.push(m.appel(i, "rejoindre", || Partie::rejoindre(&c, LOCAL)).unwrap());
        }
        std::thread::sleep(Duration::from_millis(u64::from(h.de(150))));
        std::thread::scope(|s| {
            for (i, x) in p.iter().enumerate() {
                let (m, duree, h) = (&m, Duration::from_millis(200 + u64::from(h.de(500))), Hasard(h.de(u32::MAX) | 1));
                s.spawn(move || jouer(m, i, x, duree, h));
            }
        });
        entres += p.iter().filter(|x| x.refus.load(SeqCst) == 0).count();
    }
    println!("{tours} parties ouvertes et fermees ; {entres} joueurs sans un seul message refuse ; le plus long de chaque appel : {:?}", m.pires.lock().unwrap());
}
