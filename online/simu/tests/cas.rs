// SPDX-License-Identifier: GPL-3.0-or-later
//! Les cas limites de la demande, avec la vraie session.
use hnh_contrat::*;
use hnh_simu::reelle::Reelle;
use hnh_simu::modules::modules;
use hnh_simu::partie::{Partie, entree, exigences};
use hnh_simu::reseau::Profil;
use hnh_simu::tirage::chercher;
use serde_json::json;
use std::collections::BTreeMap;

const LOIN: Profil = Profil { aller_retour_ms: 120, gigue_ms: 30, perte_pct: 5, relais_ms: 0 };

fn partie(n: usize) -> Partie<'static> {
    Partie::nouvelle(&Reelle, n, LOIN, 42)
}

fn point(p: &mut Partie, i: usize, n: u64) {
    p.demander(i, "quete", json!({ "k": "objectif", "n": n }));
    p.avancer(2000);
}

fn sans_faute(mut p: Partie) {
    assert_eq!(p.verifier(), Vec::<String>::new());
}

#[test]
fn le_meme_siege_demande_a_deux() {
    let mut p = partie(3);
    p.demander(1, "quete", json!({ "k": "siege", "n": 0 }));
    p.demander(2, "quete", json!({ "k": "siege", "n": 0 }));
    p.demander(1, "quete", json!({ "k": "ramasser", "objet": "cle" }));
    p.demander(2, "quete", json!({ "k": "ramasser", "objet": "cle" }));
    p.avancer(3000);
    let refus: Vec<String> = p.joueurs.iter().flat_map(|j| j.refus.clone()).collect();
    assert_eq!(refus.iter().filter(|r| *r == "siege.pris").count(), 1, "{refus:?}");
    assert_eq!(refus.iter().filter(|r| *r == "objet.pris").count(), 1, "{refus:?}");
    sans_faute(p);
}

#[test]
fn coupure_juste_apres_un_objectif() {
    let mut p = partie(2);
    p.demander(1, "quete", json!({ "k": "objectif", "n": 1 }));
    // La demande est chez l'hote, la reponse pas encore chez l'invite.
    p.avancer(100);
    p.couper(0, 1);
    p.avancer(5000);
    p.lier(0, 1);
    p.avancer(5000);
    assert_eq!(p.etat(1, "bourse")["argent"], 100);
    sans_faute(p);
}

#[test]
fn objectif_demande_pendant_la_coupure() {
    let mut p = partie(2);
    p.couper(0, 1);
    point(&mut p, 1, 1);
    p.lier(0, 1);
    p.avancer(5000);
    assert_eq!(p.etat(0, "bourse")["argent"], 100);
    sans_faute(p);
}

#[test]
fn coupure_d_un_seul_cote_puis_retour() {
    for (a, b) in [(0, 1), (1, 0)] {
        let mut p = partie(2);
        p.boucher(a, b);
        p.demander(1, "quete", json!({ "k": "objectif", "n": 1 }));
        p.avancer(30_000);
        p.lier(0, 1);
        p.avancer(5000);
        assert_eq!(p.etat(0, "bourse")["argent"], 100);
        sans_faute(p);
    }
}

#[test]
fn retour_apres_la_cinematique_et_scene_bornee() {
    let mut p = partie(3);
    for n in 1..=3 {
        point(&mut p, 0, n);
    }
    p.couper(0, 2);
    // Le joueur 1 ne finit jamais sa scene : elle s'arrete quand meme.
    p.avancer(40_000);
    assert_eq!(p.etat(0, "quete")["chapitre"], 1);
    p.lier(0, 2);
    p.avancer(5000);
    assert_eq!(p.etat(2, "quete")["chapitre"], 1);
    assert_eq!(p.etat(2, "bourse")["argent"], 300);
    sans_faute(p);
}

#[test]
fn depart_volontaire_de_l_hote_puis_ancien_hote_revenu() {
    let mut p = partie(3);
    point(&mut p, 1, 1);
    p.ceder(1);
    p.avancer(20_000);
    assert_eq!(p.hote(), 1);
    p.partir(0);
    point(&mut p, 2, 2);
    p.rejoindre(0, 1, entree(&exigences()));
    p.avancer(20_000);
    assert_eq!(p.etat(0, "bourse")["argent"], 200);
    assert_eq!(p.hote(), 1);
    sans_faute(p);
}

#[test]
fn groupe_separe_puis_reuni() {
    let mut p = partie(4);
    p.demander(2, "quete", json!({ "k": "siege", "n": 1 }));
    p.avancer(1000);
    p.couper(0, 2);
    p.couper(0, 3);
    point(&mut p, 1, 1);
    p.lier(0, 2);
    p.lier(0, 3);
    p.avancer(5000);
    assert_eq!(p.etat(3, "bourse")["argent"], 100);
    assert_eq!(p.etat(2, "quete")["sieges"], json!({}), "le siege d'un absent est rendu");
    sans_faute(p);
}

#[test]
fn reprise_le_lendemain_sans_le_premier_hote() {
    let mut p = partie(3);
    point(&mut p, 1, 1);
    point(&mut p, 2, 2);
    p.reprendre(1, &[2]);
    assert_eq!(p.etat(2, "bourse")["argent"], 200);
    point(&mut p, 2, 3);
    assert_eq!(p.etat(1, "bourse")["argent"], 300);
    sans_faute(p);
}

#[test]
fn disque_plein_rien_n_est_dit_enregistre() {
    let mut p = partie(2);
    p.disque_plein = true;
    point(&mut p, 0, 1);
    assert_eq!(p.joueurs[0].enregistrements, 0);
    sans_faute(p);
}

#[test]
fn restauration_sans_droit_refusee() {
    let mut p = partie(2);
    p.demander(1, "quete", json!({ "k": "restaurer" }));
    p.avancer(3000);
    assert_eq!(p.joueurs[1].refus, ["droit.restaurer"]);
    sans_faute(p);
}

fn mod_commun() -> ExigenceMod {
    ExigenceMod {
        id: "convoi".into(),
        nom: "Convoi".into(),
        role: RoleMod::Commun,
        version: Version(1, 0, 0),
        empreinte: Empreinte::de(b"contenu"),
        dependances: vec![("socle".into(), Version(1, 0, 0))],
        parametres: BTreeMap::new(),
        sauvegarde: 1,
        redistribuable: true,
        octets: 7,
    }
}

/// La vraie porte de la session. Reglages et ordre ne voyagent pas dans `Entree` : ils relevent de `mods::comparer`.
#[test]
fn paquet_manquant_version_contenu_dependance() {
    let mut x = exigences();
    x.mods.push(mod_commun());
    x.mods.push(ExigenceMod { id: "socle".into(), nom: "Socle".into(), dependances: Vec::new(), ..mod_commun() });
    let bon = entree(&x);
    let porte = |f: &dyn Fn(&mut Entree)| {
        let mut p = Partie::avec(&Reelle, 2, LOIN, 3, x.clone());
        let mut e = bon.clone();
        f(&mut e);
        p.partir(1);
        p.rejoindre(1, 0, e);
        p.avancer(5000);
        p.joueurs[1].ferme.clone()
    };
    assert_eq!(porte(&|_| {}), None);
    assert_eq!(porte(&|e| drop(e.mods.remove(0))), Some("mods.differents".into()));
    assert_eq!(porte(&|e| e.mods[0].version = Version(1, 0, 1)), Some("mods.differents".into()));
    assert_eq!(porte(&|e| e.mods[0].empreinte = Empreinte::de(b"autre")), Some("mods.differents".into()));
    assert_eq!(porte(&|e| drop(e.mods.pop())), Some("mods.differents".into()), "la dependance est elle-meme exigee");
}

#[test]
fn objet_moddé_sans_son_mod() {
    let mut i = Registre::nouveau(modules()).instantane();
    i.modules.insert("mod:convoi".into(), EtatModule { version: 1, etat: json!({ "point": 2 }) });
    let mut r = Registre::nouveau(modules());
    let avant = r.empreinte();
    assert_eq!(r.restaurer(&i).map_err(|e| e.code), Err("module.absent".into()));
    assert_eq!(r.empreinte(), avant);
}

#[test]
fn une_heure_de_partie_et_la_meme_graine_redonne_la_meme() {
    let jouer = || {
        let mut p = partie(4);
        for k in 0..360 {
            let i = k % 4;
            let n = p.etat(i, "quete")["point"].as_u64().unwrap_or(0) + 1;
            p.demander(i, "quete", json!({ "k": "objectif", "n": n }));
            p.avancer(10_000);
        }
        assert_eq!(p.verifier(), Vec::<String>::new());
        (p.ms, p.delais.clone(), p.etat(0, "quete"), p.etat(0, "bourse"), p.reseau.envoyes(0))
    };
    assert_eq!(jouer(), jouer());
}

#[test]
fn des_centaines_de_parties_au_hasard() {
    assert_eq!(chercher(&Reelle, 300, false), None);
}

#[test]
fn des_centaines_de_parties_ou_l_hote_part_aussi() {
    assert_eq!(chercher(&Reelle, 200, true), None);
}
