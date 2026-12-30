// SPDX-License-Identifier: GPL-3.0-or-later
use hnh_apimods::*;
use hnh_contrat::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CONVOI: &str = include_str!("../../exemples/convoi/contenu.json");
const LISIBILITE: &str = include_str!("../../exemples/lisibilite/contenu.json");

/// Fausse campagne : paie une fois par cle.
#[derive(Default)]
struct Campagne(u64, BTreeSet<String>);

impl Module for Campagne {
    fn nom(&self) -> &str { "campagne" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> { Err(Refus::nouveau("campagne.non", "")) }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { Ok(()) }
    fn verifier_effet(&self, _: &str, _: &Value) -> Result<(), Refus> { Ok(()) }
    fn appliquer_effet(&mut self, _: &Fait, e: &Value) -> Result<(), Refus> {
        if self.1.insert(e["cle"].as_str().unwrap_or_default().into()) { self.0 += e["argent"].as_u64().unwrap_or(0); }
        Ok(())
    }
    fn instantane(&self) -> Value { json!([self.0, self.1]) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        (self.0, self.1) = if e.is_null() { Default::default() } else { serde_json::from_value(e.clone()).map_err(|_| Refus::nouveau("etat.faux", ""))? };
        Ok(())
    }
}

/// Un PC : son mod, son registre.
struct Pc { m: ModDeclaratif, r: Registre }

fn pc() -> Pc {
    let m = ModDeclaratif::lire(CONVOI).unwrap();
    let r = Registre::nouveau(vec![m.module().unwrap(), Box::new(Campagne::default())]);
    Pc { m, r }
}

fn joueurs() -> Vec<Participant> {
    (0..2).map(|i| Participant { id: JoueurId([i; 32]), place: i, nom: format!("J{i}"), role: Role::Membre, present: true }).collect()
}

/// Met un joueur a l'abscisse x, dans la voiture 7.
fn placer(pc: &Pc, p: &[Participant], qui: usize, x: f64, siege: u8, ms: u64) {
    pc.m.observations().noter(p[qui].id, Observation { x, y: 0.0, z: 10.0, vehicule: Some(7), siege }, ms);
}

fn voiture(pc: &Pc, p: &[Participant], x: f64, ms: u64) {
    placer(pc, p, 0, x, 0, ms);
    placer(pc, p, 1, x, 1, ms);
}

fn passer(h: &mut Pc, p: &[Participant], qui: usize, etape: u32, ms: u64) -> Result<Vec<Fait>, String> {
    let ctx = Contexte { maintenant_ms: ms, participants: p, hote: p[0].id };
    let i = Intention { id: Id::tire(), module: "mod:hnh.convoi".into(), quoi: json!({"k": "passer", "etape": etape}) };
    match h.r.proposer(&ctx, &p[qui].id, i) {
        (Reponse::Refuse { refus, .. }, _) => Err(refus.code),
        (_, f) => Ok(f),
    }
}

fn battre(h: &mut Pc, p: &[Participant], ms: u64) -> Vec<Fait> {
    h.r.battre(&Contexte { maintenant_ms: ms, participants: p, hote: p[0].id }).unwrap()
}

fn suivre(a: &mut Pc, faits: &[Fait]) {
    for f in faits {
        assert_eq!(a.r.recevoir(f.clone()), Ok(Suite::Applique));
    }
}

fn argent(pc: &Pc) -> u64 {
    pc.r.module("campagne").unwrap().instantane()[0].as_u64().unwrap()
}

#[test]
fn le_convoi_se_joue_en_entier_avec_un_depart_un_retour_et_une_reprise_par_l_autre_pc() {
    let (mut p, mut h, mut a) = (joueurs(), pc(), pc());
    voiture(&h, &p, 100.0, 0);
    let f = battre(&mut h, &p, 0);
    assert_eq!((f.len(), f[0].quoi["etape"].as_u64(), f[0].quoi["couleur"].as_str()), (1, Some(1), Some("#ff2a6d")));
    suivre(&mut a, &f);
    assert!(battre(&mut h, &p, 100).is_empty(), "le meme point ne compte pas deux fois");
    voiture(&h, &p, 250.0, 1000);
    let f = battre(&mut h, &p, 1000);
    suivre(&mut a, &f);

    // Qui arrive apres le deuxieme point se voit tout redire, comme les vrais faits.
    let mut b = pc();
    assert!(b.r.montrer().is_empty());
    b.r.restaurer(&h.r.instantane()).unwrap();
    let redits = b.r.montrer();
    assert_eq!((redits.len(), redits[0].1["etape"].as_u64(), redits[0].0), (2, Some(1), "mod:hnh.convoi"));
    assert_eq!(redits[1].1, f[0].quoi);
    ecrire_ligne(redits[1].0, &redits[1].1).unwrap();

    // Le passager part : le conducteur seul au dernier point ne valide rien.
    p[1].present = false;
    placer(&h, &p, 0, 400.0, 0, 2000);
    assert!(battre(&mut h, &p, 2000).is_empty());
    assert_eq!(passer(&mut h, &p, 0, 3, 2000), Err("equipe.incomplete".into()));

    // Il revient sur un PC neuf, qui recoit l'etat entier.
    p[1].present = true;
    let mut a = pc();
    a.r.restaurer(&h.r.instantane()).unwrap();
    assert_eq!(a.r.empreinte(), h.r.empreinte());

    // L'hote change : l'autre PC finit avec ce qu'il voit, lui.
    a.r.ouvrir_epoque(1).unwrap();
    voiture(&a, &p, 400.0, 3000);
    let f = battre(&mut a, &p, 3000);
    assert_eq!((f[0].quoi["k"].as_str(), f[0].enregistrer().is_some(), argent(&a)), (Some("reussi"), true, 500));
    assert!(battre(&mut a, &p, 3100).is_empty());
    assert_eq!(passer(&mut a, &p, 0, 3, 3100), Err("point.deja".into()));
    assert_eq!(argent(&a), 500);
    for f in &f {
        ecrire_ligne(&f.module, &f.quoi).unwrap();
    }
}

#[test]
fn ordre_double_fausse_position_et_conducteur_seul_sont_refuses() {
    let (p, mut h, mut a) = (joueurs(), pc(), pc());
    assert_eq!(passer(&mut h, &p, 0, 1, 0), Err("point.loin".into()));
    voiture(&h, &p, 250.0, 0);
    assert_eq!(passer(&mut h, &p, 0, 2, 0), Err("point.ordre".into()));
    assert!(battre(&mut h, &p, 0).is_empty());
    // L'invite affirme y etre : seul ce que l'hote voit compte, et une vieille position ne vaut rien.
    assert_eq!(passer(&mut h, &p, 1, 1, 0), Err("point.loin".into()));
    voiture(&h, &p, 100.0, 0);
    assert_eq!(passer(&mut h, &p, 1, 1, 10_000), Err("point.loin".into()));
    // Deux voitures differentes ne font pas un equipage.
    placer(&h, &p, 0, 100.0, 0, 20_000);
    h.m.observations().noter(p[1].id, Observation { x: 100.0, y: 0.0, z: 10.0, vehicule: Some(8), siege: 1 }, 20_000);
    assert_eq!(passer(&mut h, &p, 0, 1, 20_000), Err("equipe.incomplete".into()));
    // Les conducteurs peuvent s'echanger.
    placer(&h, &p, 1, 100.0, 0, 20_000);
    placer(&h, &p, 0, 100.0, 1, 20_000);
    let f = passer(&mut h, &p, 1, 1, 20_000).unwrap();
    suivre(&mut a, &f);
    assert_eq!(a.r.recevoir(f[0].clone()), Ok(Suite::Vieux));
    assert_eq!(passer(&mut h, &p, 0, 1, 20_000), Err("point.deja".into()));
    assert_eq!(a.r.empreinte(), h.r.empreinte());
}

#[test]
fn lisibilite_reste_chez_soi() {
    let m = ModDeclaratif::lire(LISIBILITE).unwrap();
    assert!(m.module().is_none());
    assert_eq!(m.local().unwrap().tailles.as_ref().unwrap().marqueur, Some(1.6));
}

#[test]
fn les_fiches_des_exemples_et_le_plus_petit_mod_se_tiennent() {
    for (contenu, fiche) in [(CONVOI, include_str!("../../exemples/convoi/mod.json")), (LISIBILITE, include_str!("../../exemples/lisibilite/mod.json"))] {
        let v: Value = serde_json::from_str(fiche).unwrap();
        assert_eq!(v["id"], ModDeclaratif::lire(contenu).unwrap().id());
    }
    let page = include_str!("../../exemples/CREER-UN-MOD.md");
    let petit = page.split("```json").nth(1).and_then(|s| s.split("```").next()).unwrap();
    ModDeclaratif::lire(petit).unwrap();
}

#[test]
fn les_contenus_faux_sont_refuses_avec_une_phrase() {
    let code = |t: &str| ModDeclaratif::lire(t).unwrap_err().code;
    assert_eq!(code(&" ".repeat(CONTENU_MAX + 1)), "mod.lourd");
    assert_eq!(code("{"), "mod.illisible");
    assert_eq!(code(r#"{"api":"1.0.0","id":"a.a"}"#), "mod.vide");
    assert_eq!(code(r#"{"api":"1.1.0","id":"a.a","local":{}}"#), "mod.api");
    assert_eq!(code(r#"{"api":"1.0.0","id":"../a","local":{}}"#), "mod.id");
    let r = ModDeclaratif::lire(r#"{"api":"1.0.0","id":"a.a","script":"x"}"#).unwrap_err();
    assert!(r.code == "mod.cle" && r.texte.contains("script") && r.texte.contains("defi"));
    for (avant, apres, attendu) in [
        ("\"rayon\": 8", "\"rayon\": 500", "mod.rayon"),
        ("\"x\": 100", "\"x\": 1e9", "mod.position"),
        ("\"argent\": 500", "\"argent\": 999999", "mod.recompense"),
        ("#05d9e8", "rouge", "mod.couleur"),
        ("\"max\": 1 }", "\"max\": 2 }", "mod.role"),
        ("Mi-parcours", "Mi\\tparcours", "mod.texte"),
        ("\"passager\"", "\"pilote\"", "mod.valeur"),
    ] {
        assert_eq!(code(&CONVOI.replacen(avant, apres, 1)), attendu, "{apres}");
    }
}

#[test]
fn un_etat_abime_ne_change_rien() {
    let mut m = ModDeclaratif::lire(CONVOI).unwrap().module().unwrap();
    for faux in [json!({"etape": -1}), json!({"etape": 1, "autre": 2}), json!("x")] {
        assert!(m.restaurer(1, &faux).is_err(), "{faux}");
    }
    assert!(m.restaurer(2, &json!({"etape": 1, "vehicule": null})).is_err());
    assert_eq!(m.instantane()["etape"], 0);
}

#[test]
fn un_mod_raccourci_n_empeche_pas_d_ouvrir_la_campagne() {
    // Neuf points passes, puis une mise a jour du mod qui n'en a plus autant.
    let (mut h, p) = (pc(), joueurs());
    let mut i = h.r.instantane();
    i.modules.get_mut("mod:hnh.convoi").unwrap().etat = json!({"etape": 9, "vehicule": 7});
    h.r.restaurer(&i).unwrap();
    let dit = h.r.montrer();
    assert_eq!(dit.last().unwrap().1["k"], "reussi", "le defi est fini, et rien ne plante");
    voiture(&h, &p, 100.0, 1000);
    assert!(battre(&mut h, &p, 1000).is_empty());
}

#[test]
fn un_inconnu_ne_fait_pas_avancer_le_defi() {
    let (mut h, mut p) = (pc(), joueurs());
    voiture(&h, &p, 100.0, 1000);
    p[1].role = Role::Inconnu;
    assert_eq!(passer(&mut h, &p, 1, 1, 1000).unwrap_err(), "role.aucun");
    assert!(battre(&mut h, &p, 1000).is_empty(), "il ne compte pas dans l'equipe");
    p[1].role = Role::Invite;
    assert_eq!(battre(&mut h, &p, 1000).len(), 1);
}

/// Ce que la bibliotheque de mods demande a cette API en important un paquet.
fn portee(octets: &[u8]) -> Result<hnh_mods::Portee, Refus> {
    let m = ModDeclaratif::lire(std::str::from_utf8(octets).map_err(|_| Refus::nouveau("mod.illisible", ""))?)?;
    Ok(hnh_mods::Portee { id: m.id().into(), commune: m.defi().is_some() })
}

fn exemple(nom: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../exemples").join(nom)
}

#[test]
fn les_deux_exemples_se_scellent_et_s_importent() {
    let tmp = tempfile::tempdir().unwrap();
    let mut profils = hnh_mods::Profils::ouvrir(&tmp.path().join("mods"), "jeu", "hnh").unwrap();
    for nom in ["convoi", "lisibilite"] {
        let copie = tmp.path().join(nom);
        std::fs::create_dir(&copie).unwrap();
        for f in ["mod.json", "contenu.json"] {
            std::fs::copy(exemple(nom).join(f), copie.join(f)).unwrap();
        }
        assert_eq!(hnh_mods::sceller(&copie).unwrap().id, format!("hnh.{nom}"));
        profils.importer(&copie, &portee).unwrap();
    }
}

/// A la demande seulement (`-- --include-ignored`) : ecrit « fichiers » dans les exemples du depot.
#[test]
#[ignore]
fn sceller_les_exemples_du_depot() {
    for nom in ["convoi", "lisibilite"] {
        hnh_mods::sceller(&exemple(nom)).unwrap();
    }
}
