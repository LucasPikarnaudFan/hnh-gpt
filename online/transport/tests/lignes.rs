// SPDX-License-Identifier: GPL-3.0-or-later
//! Les trois fonctions C qui portent une seance, comme le jeu les appelle. Un seul essai : la bibliotheque n'a qu'une partie par programme.

use hnh_contrat::{PROTOCOLE, Version};
use hnh_online::api::*;
use hnh_online::ordre::{MARQUE, VARIABLE, maintenant};
use hnh_online::*;
use serde_json::{Value, json};
use std::ffi::CString;
use std::time::{Duration, Instant};

fn ordre() -> Value {
    json!({
        "v": 1, "faire": "creer", "nom": "Soirée", "genre": "amis", "places": 4, "regles": {"combat": "cooperation", "passif_permis": true},
        "campagne": null, "code": null, "profil": "A",
        "exigences": {"jeu": "1", "hnh": "1", "protocole": PROTOCOLE, "api_mods": Version(1, 0, 0), "mods": []},
        "chemin": "ce_pc", "relais": null, "accord": false, "cree_a": maintenant(),
    })
}
fn ouvrir(o: &Value) -> i32 {
    let t = CString::new(o.to_string()).unwrap();
    unsafe { hnh_online_ouvrir(t.as_ptr()) }
}
fn demander(l: &str) -> i32 {
    let t = CString::new(l).unwrap();
    unsafe { hnh_online_demander(t.as_ptr()) }
}
fn ligne(taille: usize) -> (i32, String) {
    let mut o = vec![0u8; taille];
    let n = unsafe { hnh_online_ligne(o.as_mut_ptr().cast(), taille as u32) };
    (n, String::from_utf8_lossy(&o[..n.max(0) as usize]).into_owned())
}
fn attendre(debut: &str) -> String {
    let t = Instant::now();
    loop {
        match ligne(4097) {
            (1.., l) if l.starts_with(debut) => return l,
            (0, _) => std::thread::sleep(Duration::from_millis(2)),
            _ => {}
        }
        assert!(t.elapsed() < Duration::from_secs(10), "attendu en vain : {debut}");
    }
}

#[test]
fn comme_le_jeu() {
    // SAFETY : avant tout autre fil de ce programme.
    unsafe {
        std::env::set_var("HNH_ONLINE_LOCAL", "1");
        std::env::remove_var(VARIABLE);
    }
    assert_eq!((demander("chat\tdire\ttexte=\"a"), ligne(4097).0), (-1, 0), "rien n'est ouvert");
    let avec = |cle: &str, v: Value| {
        let mut o = ordre();
        o[cle] = v;
        o
    };
    assert_eq!(ouvrir(&json!({})), -2);
    assert_eq!(ouvrir(&avec("cree_a", json!(1000))), -2, "un vieil ordre");
    assert_eq!(ouvrir(&avec("chemin", json!("direct"))), -1, "sans accord");
    let mut dehors = avec("chemin", json!("direct"));
    dehors["accord"] = json!(true);
    assert_eq!(ouvrir(&dehors), -1, "ce PC reste en local, meme avec l'accord");
    let mut texte = vec![0u8; 512];
    assert!(unsafe { hnh_online_statut(texte.as_mut_ptr().cast(), 512, 0) } > 0);
    assert!(String::from_utf8_lossy(&texte).contains("Rien n'est sorti"));

    // Par le fichier du launcher : la premiere fois, l'identite de ce PC est creee a cote.
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(MARQUE), "").unwrap();
    let f = d.path().join("ordre.json");
    // SAFETY : aucun autre fil ne lit l'environnement ici.
    unsafe { std::env::set_var(VARIABLE, &f) };
    assert_eq!(unsafe { hnh_online_ouvrir(std::ptr::null()) }, -2, "aucun ordre");
    std::fs::write(&f, ordre().to_string()).unwrap();
    assert_eq!(unsafe { hnh_online_ouvrir(std::ptr::null()) }, 0);
    assert!(!f.exists() && d.path().join("identite").join("cle.bin").is_file());
    assert_eq!(ouvrir(&ordre()), -3, "une seule partie a la fois");

    let prete = attendre("invitation\tprete\t");
    assert!(prete.contains("numero=1") && hnh_online_phase() == HOTE);
    // Trop petit : la ligne reste, et sa longueur est dite.
    assert_eq!(demander("chat\tdire\ttexte=\"Bonjour"), 0);
    let t = Instant::now();
    let voulue = loop {
        let n = ligne(8).0;
        if n < 0 {
            break -n;
        }
        assert!(n == 0 && t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(2));
    };
    let (n, l) = ligne(voulue as usize);
    assert_eq!(n + 1, voulue);
    assert_eq!(l.len(), n as usize);
    if !l.starts_with("chat\tdit\t") {
        attendre("chat\tdit\t");
    }
    for faux in ["", "chat", "chat\tdire\ttexte", "chat\tdire\ttexte=[1]", "ch at\tdire"] {
        assert_eq!(demander(faux), -2, "{faux:?}");
    }
    assert_eq!(unsafe { hnh_online_demander(std::ptr::null()) }, -2);
    hnh_online_quitter();
    assert_eq!((hnh_online_phase(), demander("chat\tdire\ttexte=\"a")), (COUPE, -1));

    // Une identite abimee ne se remplace pas : rien ne s'ouvre.
    std::fs::write(d.path().join("identite").join("cle.bin"), "abimee").unwrap();
    std::fs::write(&f, ordre().to_string()).unwrap();
    assert_eq!(unsafe { hnh_online_ouvrir(std::ptr::null()) }, -5);
    assert_eq!(std::fs::read(d.path().join("identite").join("cle.bin")).unwrap(), b"abimee");
}
