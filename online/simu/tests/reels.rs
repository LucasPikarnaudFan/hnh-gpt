// SPDX-License-Identifier: GPL-3.0-or-later
//! La vraie session avec les vrais modules (campagne, mission, monde, social, mod « Convoi ») a 2, 4 et 8.
use hnh_apimods::{ModDeclaratif, Observation, Observations};
use hnh_campagne::{Campagne, ModuleCampagne};
use hnh_contrat::*;
use hnh_missions::{COLIS, Definition, ModuleMissions};
use hnh_mods::{Changement, Portee, Profils};
use hnh_monde::{ModuleMonde, RegleRecherche};
use hnh_simu::partie::{Modules, Partie, entree, exigences, id};
use hnh_simu::reelle::Reelle;
use hnh_simu::reseau::Profil;
use hnh_social::{Catalogue, ModuleSocial};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;

const CONTENU: &str = include_str!("../../exemples/convoi/contenu.json");
const CONVOI: &str = "mod:hnh.convoi";
const POINTS: [f64; 3] = [100.0, 250.0, 400.0];

/// Ecrit sans passer par la capture des essais.
fn ecrire(ligne: String) {
    let _ = writeln!(std::io::stdout(), "{ligne}");
}

fn lecteur(octets: &[u8]) -> Result<Portee, Refus> {
    let texte = std::str::from_utf8(octets).map_err(|_| Refus::nouveau("mod.faux", "illisible"))?;
    let m = ModDeclaratif::lire(texte)?;
    Ok(Portee { id: m.id().to_owned(), commune: m.module().is_some() })
}

/// Un PC avec sa bibliotheque, « Convoi » importe et actif dans le profil « soiree ».
fn avec_convoi(dossier: &Path) -> Profils {
    let mut p = Profils::ouvrir(dossier, "jeu-1", "hnh-1").unwrap();
    p.importer(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../exemples/convoi"), &lecteur).unwrap();
    p.creer("soiree", None).unwrap();
    let c: Changement = serde_json::from_value(json!({ "actif": true })).unwrap();
    p.regler("soiree", "hnh.convoi", &c).unwrap();
    p
}

fn exigences_convoi() -> Exigences {
    let d = tempfile::tempdir().unwrap();
    avec_convoi(d.path()).exigences("soiree").unwrap()
}

fn genese() -> Instantane {
    let c = Campagne::nouvelle(Id([9; 16]), "essai", id(0), "hote").unwrap();
    let version = ModuleCampagne::nouveau(id(0)).version();
    let modules = BTreeMap::from([(hnh_campagne::MODULE.to_owned(), EtatModule { version, etat: serde_json::to_value(c).unwrap() })]);
    Instantane { protocole: PROTOCOLE, epoque: 0, seq: 0, modules, vus: Vec::new() }
}

fn partie(n: usize, profil: Profil, graine: u64, x: Exigences) -> (Partie<'static>, Vec<Observations>) {
    let mods: Vec<ModDeclaratif> = (0..n).map(|_| ModDeclaratif::lire(CONTENU).unwrap()).collect();
    let vues = mods.iter().map(ModDeclaratif::observations).collect();
    let modules: Modules = Rc::new(move |i| {
        vec![
            Box::new(ModuleCampagne::nouveau(id(i))) as Box<dyn Module>,
            Box::new(ModuleMissions::nouveau(vec![Definition::lire(COLIS).unwrap()])),
            Box::new(ModuleMonde::nouveau(id(i), RegleRecherche::ParJoueur)),
            Box::new(ModuleSocial::nouveau(true, Catalogue::default())),
            mods[i].module().unwrap(),
        ]
    });
    (Partie::complete(&Reelle, n, profil, graine, x, modules, Some(genese())), vues)
}

/// `secondes` de jeu : chacun pose un marqueur par seconde, l'hote ouvre ou ferme une porte, et l'equipe (volant, passager) reste au point.
fn jouer(p: &mut Partie, vues: &[Observations], equipe: Option<(usize, usize, usize)>, secondes: u64) {
    for s in 0..secondes * 2 {
        if let Some((volant, passager, k)) = equipe {
            for v in vues {
                for (siege, j) in [(0, volant), (1, passager)] {
                    v.noter(id(j), Observation { x: POINTS[k], y: 0.0, z: 10.0, vehicule: Some(1), siege }, p.ms);
                }
            }
        }
        if s % 2 == 0 {
            for i in 0..p.joueurs.len() {
                p.demander(i, "social", json!({ "k": "marquer", "x": i, "y": s, "z": 0, "genre": 1, "tous": true }));
            }
            let etat = if s % 4 == 0 { "ouverte" } else { "fermee" };
            p.demander(p.hote(), "monde", json!({ "k": "porte", "modele": 1, "x": 1, "y": 2, "z": 0, "etat": etat }));
        }
        p.avancer(500);
    }
}

fn etape(p: &Partie, i: usize) -> u64 {
    p.etat(i, CONVOI)["etape"].as_u64().unwrap_or(0)
}

/// Une soiree entiere. Rend la ligne du tableau et les fautes.
fn soiree(n: usize, aller_retour_ms: u64, perte_pct: u64, x: &Exigences) -> (String, Vec<String>) {
    let graine = n as u64 * 100_000 + aller_retour_ms * 100 + perte_pct;
    let profil = Profil { aller_retour_ms, gigue_ms: aller_retour_ms / 5, perte_pct, relais_ms: 0 };
    let chrono = std::time::Instant::now();
    let (mut p, vues) = partie(n, profil, graine, x.clone());
    let mut fautes = Vec::new();
    // Debit en regime etabli, sur 20 s.
    jouer(&mut p, &vues, None, 2);
    let avant: Vec<(u64, u64)> = (0..n).map(|i| (p.reseau.envoyes(i), p.reseau.recus(i))).collect();
    jouer(&mut p, &vues, None, 20);
    let debit = |i: usize| ((p.reseau.envoyes(i) - avant[i].0) / 20, (p.reseau.recus(i) - avant[i].1) / 20);
    let (hote, invite) = (debit(0), debit(n - 1));
    for k in 0..2 {
        jouer(&mut p, &vues, Some((0, 1, k)), 6);
    }
    if etape(&p, 0) != 2 {
        fautes.push(format!("apres deux points, etape {}", etape(&p, 0)));
    }
    // Le passager perd Internet 10 s, puis revient.
    for b in 0..n {
        if b != 1 {
            p.couper(1, b);
        }
    }
    jouer(&mut p, &vues, None, 10);
    for b in 0..n {
        if b != 1 {
            p.lier(1, b);
        }
    }
    jouer(&mut p, &vues, None, 10);
    if etape(&p, 1) != 2 {
        fautes.push(format!("le passager revenu voit l'etape {}", etape(&p, 1)));
    }
    // Le PC de l'hote s'eteint.
    let chute = p.ms;
    p.tomber(0);
    let mut releve = None;
    let mut a_la_main = false;
    for _ in 0..120 {
        jouer(&mut p, &vues, None, 1);
        // A deux, la session ne fait jamais deux hotes seule : l'invite demande a continuer.
        if n == 2 && p.ms - chute >= 30_000 && !a_la_main {
            a_la_main = true;
            p.reprendre_ici(1);
        }
        if p.joueurs[p.hote()].noeud.is_some() && p.hote() != 0 {
            releve = Some(p.ms - chute);
            break;
        }
    }
    // L'ancien hote revient, et le convoi se termine.
    let h = if releve.is_some() { p.hote() } else { 1 };
    p.rejoindre(0, h, entree(x));
    jouer(&mut p, &vues, None, 20);
    if releve.is_none() {
        fautes.push("aucune releve en 2 minutes".into());
    }
    jouer(&mut p, &vues, Some((1, 0, 2)), 10);
    jouer(&mut p, &vues, Some((1, 0, 2)), 5);
    fautes.extend(p.verifier());
    let campagne = p.etat(p.hote(), hnh_campagne::MODULE);
    let payees = campagne["payees"].as_object().map_or(0, serde_json::Map::len);
    for i in 0..n {
        if etape(&p, i) != 3 {
            fautes.push(format!("joueur {i} : convoi a l'etape {}", etape(&p, i)));
        }
    }
    if payees != 1 {
        fautes.push(format!("{payees} recompenses payees au lieu d'une"));
    }
    let ligne = format!(
        "| {n} | {aller_retour_ms:>3} | {perte_pct} % | {:>6} | hote {:>5} / {:>5} | invite {:>4} / {:>5} | {} | {payees} | {} | {} | {:.1} s |",
        releve.map_or("aucune".into(), |ms| format!("{:.1} s{}", ms as f64 / 1000.0, if a_la_main { " (geste)" } else { "" })),
        hote.0,
        hote.1,
        invite.0,
        invite.1,
        etape(&p, p.hote()),
        campagne["commun"]["argent"],
        fautes.len(),
        chrono.elapsed().as_secs_f32(),
    );
    (ligne, fautes.into_iter().take(3).map(|f| format!("graine {graine} ({n} j, {aller_retour_ms} ms, {perte_pct} %) : {f}")).collect())
}

fn matrice(n: usize) {
    let x = exigences_convoi();
    let mut fautes = Vec::new();
    ecrire("| j | a-r ms | perte | releve | hote o/s envoyes / recus | invite o/s envoyes / recus | etape | payees | argent | fautes | calcul |".into());
    for aller_retour_ms in [20, 50, 80, 120, 180] {
        for perte_pct in [2, 5] {
            let (ligne, f) = soiree(n, aller_retour_ms, perte_pct, &x);
            ecrire(ligne);
            f.iter().for_each(|f| ecrire(format!("FAUTE {f}")));
            fautes.extend(f);
        }
    }
    assert!(fautes.is_empty(), "{:#?}", &fautes[..fautes.len().min(8)]);
}

#[test]
fn a_deux() {
    matrice(2);
}

#[test]
fn a_quatre() {
    matrice(4);
}

#[test]
fn a_huit() {
    matrice(8);
}

#[test]
fn sans_le_mod_refuse_ligne_par_ligne_puis_retour_sans_mods() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let x = avec_convoi(a.path()).exigences("soiree").unwrap();
    let mut chez_b = Profils::ouvrir(b.path(), "jeu-1", "hnh-1").unwrap();
    chez_b.creer("solo", None).unwrap();
    let lignes = chez_b.comparer(&x, "solo").unwrap();
    for l in &lignes {
        ecrire(format!("comparaison : {} {} bloque={} « {} »", l.id, json!(l.statut), l.bloque, l.quoi_faire));
    }
    assert!(lignes.iter().any(|l| l.id == "hnh.convoi" && l.bloque && json!(l.statut) == Value::from("manquant")), "{}", lignes.len());

    let profil = Profil { aller_retour_ms: 80, gigue_ms: 16, perte_pct: 2, relais_ms: 0 };
    let (mut p, vues) = partie(2, profil, 5, x.clone());
    p.partir(1);
    p.rejoindre(1, 0, entree(&exigences()));
    jouer(&mut p, &vues, None, 5);
    assert_eq!(p.joueurs[1].ferme.as_deref(), Some("mods.differents"));

    // Une autre soiree, sans mods : le meme invite entre.
    let mut sans = Partie::nouvelle(&Reelle, 2, profil, 6);
    sans.avancer(5000);
    assert_eq!(sans.joueurs[1].ferme, None);
    assert_eq!(sans.verifier(), Vec::<String>::new());
    assert!(chez_b.precedent().is_ok() || chez_b.actif() == "Sans mods");
}
