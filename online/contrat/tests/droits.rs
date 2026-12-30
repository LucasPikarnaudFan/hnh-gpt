// SPDX-License-Identifier: GPL-3.0-or-later
//! La liste est celle de la construction : ni l'environnement du joueur, ni un hote n'y ajoutent personne.
use hnh_contrat::*;
use serde_json::json;
use std::process::Command;

#[test]
fn l_environnement_du_joueur_n_ajoute_personne() {
    let moi = JoueurId([5; 32]);
    if std::env::var_os("HNH_CLES_MODS").is_none() {
        // Le meme essai, relance avec la variable posee.
        let s = Command::new(std::env::current_exe().unwrap()).arg("l_environnement").env("HNH_CLES_MODS", moi.to_string()).status().unwrap();
        assert!(s.success());
    }
    assert!(!mods_permis(&moi));
}

#[test]
fn un_hote_n_accorde_rien() {
    let mut r = Registre::nouveau(Vec::new());
    r.ouvrir_epoque(1).unwrap();
    let f = Fait { epoque: 1, seq: 1, ms: 0, par: None, cause: None, module: "droits".into(), quoi: json!({"k": "moi", "mods": true}) };
    assert_eq!(r.recevoir(f).err().map(|r| r.code).as_deref(), Some("module.absent"));
}
