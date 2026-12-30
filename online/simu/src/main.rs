// SPDX-License-Identifier: GPL-3.0-or-later
//! `simu [graines]` : le tableau des couts puis des parties au hasard. Rien du vrai jeu ni du chemin rapide n'est mesure.
use hnh_simu::reelle::Reelle;
use hnh_simu::partie::Partie;
use hnh_simu::reseau::Profil;
use hnh_simu::tirage::{ALLERS_RETOURS, chercher};
use serde_json::json;

const DUREE_S: u64 = 3600;

/// Une heure de partie : un point toutes les 20 s, un passage de siege toutes les 45 s.
fn mesurer(n: usize, profil: Profil) {
    let mut p = Partie::nouvelle(&Reelle, n, profil, 1);
    for s in 1..=DUREE_S {
        p.avancer(1000);
        let i = (s / 20) as usize % n;
        if s % 20 == 0 {
            let k = p.etat(i, "quete")["point"].as_u64().unwrap_or(0) + 1;
            p.demander(i, "quete", json!({ "k": "objectif", "n": k }));
        }
        if s % 45 == 0 {
            p.demander(i, "quete", json!({ "k": if s % 90 == 0 { "descendre" } else { "siege" }, "n": i }));
        }
    }
    let fautes = p.verifier();
    let secs = p.ms / 1000;
    let cpu = |i: usize| p.joueurs[i].calcul.as_micros() as u64 / secs;
    let etat = p.joueurs[0].noeud.as_ref().map_or(0, |x| serde_json::to_string(&x.registre().instantane()).map_or(0, |t| t.len()));
    let delai = p.delais.iter().sum::<u64>() / p.delais.len().max(1) as u64;
    println!(
        "{:>3} ms {:>2} % relais {:>2} | {n} j | hote {:>5} o/s envoyes, invite {:>4} o/s envoyes {:>4} recus | calcul hote {:>4} us/s, invite {:>4} | etat {:>5} o | reponse {:>4} ms | fautes {}",
        profil.aller_retour_ms,
        profil.perte_pct,
        profil.relais_ms,
        p.reseau.envoyes(0) / secs,
        p.reseau.envoyes(1) / secs,
        p.reseau.recus(1) / secs,
        cpu(0),
        cpu(1),
        etat,
        delai,
        fautes.len()
    );
    for f in fautes.iter().take(5) {
        println!("    {f}");
    }
}

fn main() {
    println!("Vraie session. Chemin sur seul, {DUREE_S} s de partie par ligne.");
    for aller_retour_ms in ALLERS_RETOURS {
        for n in [2, 4] {
            mesurer(n, Profil { aller_retour_ms, gigue_ms: aller_retour_ms / 5, perte_pct: 2, relais_ms: 0 });
        }
    }
    mesurer(4, Profil { aller_retour_ms: 180, gigue_ms: 40, perte_pct: 10, relais_ms: 30 });
    let graines = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(300);
    let t = std::time::Instant::now();
    match chercher(&Reelle, graines, false) {
        None => println!("{graines} parties au hasard sans faute, {:.1} s", t.elapsed().as_secs_f32()),
        Some(f) => println!("FAUTE {f}"),
    }
}
