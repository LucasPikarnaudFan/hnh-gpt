// SPDX-License-Identifier: GPL-3.0-or-later
//! Des parties entieres tirees au hasard ; une faute rend sa graine et une suite d'evenements raccourcie.
use crate::hasard::Hasard;
use crate::noeud::Fabrique;
use crate::partie::Partie;
use crate::reseau::Profil;
use serde_json::json;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Siege(usize, u64),
    Descendre(usize),
    Ramasser(usize, u64),
    Point(usize),
    Voir(usize),
    Couper(usize, usize),
    Boucher(usize, usize),
    Retablir(usize, usize),
    Partir(usize),
    Revenir(usize),
    Ceder(usize),
    Tomber(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Evenement {
    pub apres_ms: u64,
    pub action: Action,
}

pub const ALLERS_RETOURS: [u64; 5] = [20, 50, 80, 120, 180];

/// 2 a 4 joueurs, un reseau, et la suite d'evenements. `releve` : l'hote peut aussi partir ou ceder.
pub fn tirer(graine: u64, releve: bool) -> (usize, Profil, Vec<Evenement>) {
    let mut h = Hasard::nouveau(graine);
    let n = 2 + h.moins_de(3) as usize;
    let profil = Profil {
        aller_retour_ms: ALLERS_RETOURS[h.moins_de(5) as usize],
        gigue_ms: h.moins_de(60),
        perte_pct: h.moins_de(11),
        relais_ms: if h.chance(20) { 30 } else { 0 },
    };
    let evenements = (0..40)
        .map(|_| {
            let (i, b) = (h.moins_de(n as u64) as usize, h.moins_de(n as u64) as usize);
            let action = match h.moins_de(if releve { 17 } else { 15 }) {
                0 | 1 => Action::Siege(i, h.moins_de(4)),
                2 => Action::Descendre(i),
                3 => Action::Ramasser(i, h.moins_de(6)),
                4..=7 => Action::Point(i),
                8 => Action::Voir(i),
                9 => Action::Couper(i, b),
                10 => Action::Boucher(i, b),
                11 | 12 => Action::Retablir(i, b),
                13 => Action::Partir(i),
                14 => Action::Revenir(i),
                15 => Action::Ceder(i),
                _ => Action::Tomber(i),
            };
            Evenement { apres_ms: h.moins_de(8000), action }
        })
        .collect();
    (n, profil, evenements)
}

fn faire(p: &mut Partie, a: Action, releve: bool) {
    match a {
        Action::Siege(i, n) => p.demander(i, "quete", json!({ "k": "siege", "n": n })),
        Action::Descendre(i) => p.demander(i, "quete", json!({ "k": "descendre" })),
        Action::Ramasser(i, o) => p.demander(i, "quete", json!({ "k": "ramasser", "objet": format!("o{o}") })),
        Action::Point(i) => {
            let n = p.etat(i, "quete")["point"].as_u64().unwrap_or(0) + 1;
            p.demander(i, "quete", json!({ "k": "objectif", "n": n }));
        }
        Action::Voir(i) => p.demander(i, "quete", json!({ "k": "cine_vue" })),
        Action::Couper(a, b) => p.couper(a, b),
        Action::Boucher(a, b) => p.boucher(a, b),
        Action::Retablir(a, b) => p.lier(a, b),
        Action::Partir(i) => {
            if releve || i != p.hote() {
                p.partir(i);
            }
        }
        Action::Revenir(i) => {
            if p.joueurs[i].noeud.is_none() {
                // Un nouveau venu ne peut frapper que chez un hote qui existe.
                if let Some(h) = p.hote_present() {
                    let e = crate::partie::entree(&crate::partie::exigences());
                    p.rejoindre(i, h, e);
                }
            }
        }
        Action::Ceder(i) => p.ceder(i),
        Action::Tomber(i) => p.tomber(i),
    }
}

/// Les fautes d'une partie (vide : tout va bien). Une panique est une faute.
pub fn jouer(fabrique: &dyn Fabrique, graine: u64, n: usize, profil: Profil, evenements: &[Evenement], releve: bool) -> Vec<String> {
    catch_unwind(AssertUnwindSafe(|| {
        let mut p = Partie::nouvelle(fabrique, n, profil, graine);
        for e in evenements {
            p.avancer(e.apres_ms);
            faire(&mut p, e.action, releve);
        }
        p.verifier()
    }))
    .unwrap_or_else(|_| vec!["panique".into()])
}

/// Retire des morceaux tant que la partie reste fautive.
pub fn reduire(fabrique: &dyn Fabrique, graine: u64, releve: bool) -> Vec<Evenement> {
    let (n, profil, mut e) = tirer(graine, releve);
    let mut taille = e.len() / 2;
    while taille > 0 {
        let mut k = 0;
        while k < e.len() {
            let mut court = e.clone();
            court.drain(k..(k + taille).min(court.len()));
            if jouer(fabrique, graine, n, profil, &court, releve).is_empty() {
                k += taille;
            } else {
                e = court;
            }
        }
        taille /= 2;
    }
    e
}

/// La premiere graine fautive parmi `0..combien`, ecrite avec sa suite raccourcie.
pub fn chercher(fabrique: &dyn Fabrique, combien: u64, releve: bool) -> Option<String> {
    (0..combien).find_map(|graine| {
        let (n, profil, e) = tirer(graine, releve);
        let fautes = jouer(fabrique, graine, n, profil, &e, releve);
        (!fautes.is_empty()).then(|| format!("graine {graine} ({n} joueurs, {profil:?}) : {fautes:?}\nsuite courte : {:?}", reduire(fabrique, graine, releve)))
    })
}
