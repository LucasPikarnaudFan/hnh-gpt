// SPDX-License-Identifier: GPL-3.0-or-later
use hnh_contrat::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Un objet unique se ramasse une fois.
#[derive(Default)]
struct Objets(BTreeSet<u64>);

impl Module for Objets {
    fn nom(&self) -> &str { "objets" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        let n = quoi["n"].as_u64().ok_or_else(|| Refus::nouveau("objet.faux", "Objet inconnu."))?;
        if self.0.contains(&n) { return Err(Refus::nouveau("objet.pris", "Quelqu'un l'a déjà pris.")); }
        let gain = if n == 99 { 1000 } else { 10 };
        Ok(vec![json!({"k": "pris", "n": n, "effets": [{"module": "bourse", "k": "gagner", "gain": gain, "cle": format!("objet:{n}")}]})])
    }
    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        self.0.insert(f.quoi["n"].as_u64().ok_or_else(|| Refus::nouveau("fait.faux", ""))?);
        Ok(())
    }
    fn instantane(&self) -> Value { json!(self.0) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        self.0 = if e.is_null() { BTreeSet::new() } else { serde_json::from_value(e.clone()).map_err(|e| Refus::nouveau("etat.faux", e.to_string()))? };
        Ok(())
    }
}

/// Une bourse que « objets » remplit, une seule fois par cle.
#[derive(Default)]
struct Bourse { total: u64, cles: BTreeSet<String> }

impl Module for Bourse {
    fn nom(&self) -> &str { "bourse" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> { Err(Refus::nouveau("bourse.fermee", "")) }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { Ok(()) }
    fn verifier_effet(&self, source: &str, e: &Value) -> Result<(), Refus> {
        if source == "objets" && e["gain"].as_u64().is_some_and(|g| g <= 100) { Ok(()) } else { Err(Refus::nouveau("effet.refuse", "Trop.")) }
    }
    fn appliquer_effet(&mut self, _: &Fait, e: &Value) -> Result<(), Refus> {
        if self.cles.insert(e["cle"].as_str().unwrap_or_default().to_owned()) { self.total += e["gain"].as_u64().unwrap_or(0); }
        Ok(())
    }
    fn instantane(&self) -> Value { json!([self.total, self.cles]) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        (self.total, self.cles) = if e.is_null() { Default::default() } else { serde_json::from_value(e.clone()).map_err(|e| Refus::nouveau("etat.faux", e.to_string()))? };
        Ok(())
    }
}

fn registre() -> Registre { Registre::nouveau(vec![Box::new(Objets::default()), Box::new(Bourse::default())]) }
fn joueurs() -> Vec<Participant> {
    (0..2).map(|i| Participant { id: JoueurId([i; 32]), place: i, nom: format!("J{i}"), role: Role::Membre, present: true }).collect()
}
fn prendre(n: u64) -> Intention { Intention { id: Id::tire(), module: "objets".into(), quoi: json!({"k": "prendre", "n": n}) } }

#[test]
fn une_intention_n_agit_qu_une_fois_et_un_objet_ne_se_prend_qu_une_fois() {
    let (p, mut h) = (joueurs(), registre());
    let ctx = Contexte { maintenant_ms: 5, participants: &p, hote: p[0].id };
    let i = prendre(7);
    let (r, f) = h.proposer(&ctx, &p[0].id, i.clone());
    assert_eq!((r, f.len()), (Reponse::Accepte { id: i.id, premier: 1, dernier: 1 }, 1));
    let (r, f) = h.proposer(&ctx, &p[0].id, i.clone());
    assert_eq!((r, f.len()), (Reponse::DejaFait { id: i.id, premier: 1, dernier: 1 }, 0));
    let (r, f) = h.proposer(&ctx, &p[1].id, prendre(7));
    assert!(matches!(r, Reponse::Refuse { refus, .. } if refus.code == "objet.pris") && f.is_empty());
    assert!(matches!(h.proposer(&ctx, &JoueurId([9; 32]), prendre(8)).0, Reponse::Refuse { refus, .. } if refus.code == "joueur.inconnu"));
    assert_eq!(h.seq(), 1);
}

#[test]
fn un_trou_se_voit_se_rattrape_et_un_vieux_fait_ne_fait_rien() {
    let (p, mut h, mut a) = (joueurs(), registre(), registre());
    let ctx = Contexte { maintenant_ms: 0, participants: &p, hote: p[0].id };
    let faits: Vec<_> = (0..5).flat_map(|n| h.proposer(&ctx, &p[0].id, prendre(n)).1).collect();
    assert_eq!(a.recevoir(faits[0].clone()), Ok(Suite::Applique));
    assert_eq!(a.recevoir(faits[0].clone()), Ok(Suite::Vieux));
    assert_eq!(a.recevoir(faits[3].clone()), Ok(Suite::Trou { attendu: 2 }));
    let Rattrapage::Faits(suite) = h.rattraper(a.epoque(), a.seq()) else { panic!("le journal suffit") };
    assert!(suite.into_iter().all(|f| a.recevoir(f) == Ok(Suite::Applique)));
    assert_eq!((a.seq(), a.empreinte()), (h.seq(), h.empreinte()));
    assert_eq!(a.instantane(), h.instantane());
}

#[test]
fn un_ancien_hote_ne_se_fait_plus_entendre_et_rien_ne_se_paie_deux_fois() {
    let (p, mut ancien, mut neuf) = (joueurs(), registre(), registre());
    let ctx = Contexte { maintenant_ms: 0, participants: &p, hote: p[0].id };
    let i = prendre(1);
    let f = ancien.proposer(&ctx, &p[1].id, i.clone()).1;
    neuf.recevoir(f[0].clone()).unwrap();
    let perdu = ancien.proposer(&ctx, &p[1].id, prendre(2)).1;
    neuf.ouvrir_epoque(1).unwrap();
    assert!(neuf.ouvrir_epoque(1).is_err());
    assert_eq!(neuf.recevoir(perdu[0].clone()), Ok(Suite::Vieux));
    assert!(matches!(neuf.proposer(&ctx, &p[1].id, i).0, Reponse::DejaFait { premier: 1, .. }), "la reponse s'etait perdue");
    let Rattrapage::Etat(e) = neuf.rattraper(ancien.epoque(), ancien.seq()) else { panic!("l'ancien hote repart de l'etat du neuf") };
    ancien.restaurer(&e).unwrap();
    assert_eq!((ancien.epoque(), ancien.seq(), ancien.empreinte()), (1, 1, neuf.empreinte()));
    let relu: Instantane = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
    assert_eq!(relu, e);
}

#[test]
fn une_recompense_suit_son_fait_partout_et_un_effet_refuse_ne_laisse_rien() {
    let (p, mut h, mut a) = (joueurs(), registre(), registre());
    let ctx = Contexte { maintenant_ms: 0, participants: &p, hote: p[0].id };
    for n in 1..=3 { for f in h.proposer(&ctx, &p[0].id, prendre(n)).1 { a.recevoir(f).unwrap(); } }
    assert_eq!(h.module("bourse").unwrap().instantane()[0], 30);
    assert_eq!(h.empreinte(), a.empreinte());
    let avant = h.instantane();
    assert!(matches!(h.proposer(&ctx, &p[0].id, prendre(99)).0, Reponse::Refuse { .. }));
    assert_eq!(h.instantane(), avant, "ni l'objet, ni l'argent");
}

#[test]
fn une_reprise_impossible_ne_change_rien() {
    let (p, mut h) = (joueurs(), registre());
    let ctx = Contexte { maintenant_ms: 0, participants: &p, hote: p[0].id };
    h.proposer(&ctx, &p[0].id, prendre(3));
    let (avant, mut e) = (h.instantane(), h.instantane());
    e.modules.get_mut("objets").unwrap().etat = json!("abime");
    assert!(h.restaurer(&e).is_err() && h.instantane() == avant);
    let mut e = avant.clone();
    e.modules.insert("mod:absent".into(), EtatModule { version: 1, etat: Value::Null });
    assert!(matches!(h.restaurer(&e), Err(r) if r.code == "module.absent") && h.instantane() == avant);
}

#[test]
fn les_lignes_du_jeu_font_l_aller_retour() {
    let q = json!({"k": "passer", "point": 2, "x": -274.7, "fini": false, "nom": "Route\tde l'île \\ \"nord\"\n"});
    let l = ecrire_ligne("mod:hnh.convoi", &q).unwrap();
    assert_eq!(l.matches('\t').count(), 5, "{l}");
    assert_eq!(lire_ligne(&l).unwrap(), ("mod:hnh.convoi".into(), q));
    for faux in ["", "a", "a\tb\tc", "a\tb\tc=", "a\tb\tc=1\tc=2", "a\tb\tc=\"\\x", "a\tb\tc d=1"] {
        assert!(lire_ligne(faux).is_err(), "{faux:?}");
    }
    assert!(ecrire_ligne("a", &json!({"k": "b", "c": [1]})).is_err());
}

#[test]
fn les_identites_les_versions_et_les_noms() {
    let i = Id::tire();
    assert_eq!(i.to_string().parse::<Id>().unwrap(), i);
    assert!("ZZ".repeat(16).parse::<Id>().is_err() && "é".repeat(16).parse::<Id>().is_err());
    assert!("1.10.0".parse::<Version>().unwrap() > "1.9.9".parse::<Version>().unwrap());
    for faux in ["1.2", "1.2.3.4", "1..2", "+1.2.3", "1.2.3-a", ""] { assert!(faux.parse::<Version>().is_err(), "{faux}"); }
    assert_eq!(nom_propre("  Léa  ").unwrap(), "Léa");
    for faux in ["", "   ", "a\u{202e}b", "a\nb"] { assert!(nom_propre(faux).is_err(), "{faux:?}"); }
    // Des lettres vides : le nom d'un autre, au dessin pres.
    for vide in ['\u{3164}', '\u{115f}', '\u{1160}', '\u{ffa0}', '\u{2800}', '\u{ad}'] { assert!(nom_propre(&format!("Léa{vide}")).is_err(), "{vide:?}"); }
    assert!(Role::Membre.droits().heberger && !Role::Membre.droits().restaurer && !Role::Inconnu.droits().heberger);
}

#[test]
fn un_ordre_ne_sort_de_ce_pc_que_sur_un_accord() {
    let o = Ordre {
        v: 1, faire: Faire::Creer, nom: "Ce soir".into(), genre: Genre::Code, places: 2, regles: Regles::default(), campagne: None, code: None,
        profil: "sans mods".into(), exigences: Exigences { jeu: "1".into(), hnh: "2".into(), protocole: PROTOCOLE, api_mods: API_MODS, mods: vec![] },
        chemin: Chemin::CePc, relais: None, accord: false, cree_a: 1000, reprise: false,
    };
    let lu = |o: &Ordre, s| Ordre::lire(&serde_json::to_string(o).unwrap(), s).map_err(|r| r.code);
    assert_eq!(lu(&o, 1500).as_ref(), Ok(&o));
    assert_eq!(lu(&o, 1601), Err("ordre.vieux".into()));
    let code = |f: fn(&mut Ordre)| { let mut x = o.clone(); f(&mut x); lu(&x, 1000).err().unwrap_or_default() };
    assert_eq!(code(|o| o.chemin = Chemin::Direct), "ordre.accord");
    assert_eq!(code(|o| { o.chemin = Chemin::Direct; o.accord = true; }), "");
    assert_eq!(code(|o| { o.chemin = Chemin::Relais; o.accord = true; }), "ordre.faux", "aucun relais choisi d'office");
    assert_eq!(code(|o| o.places = 5), "ordre.faux");
    assert_eq!(code(|o| o.faire = Faire::Rejoindre), "ordre.faux");
    assert_eq!(code(|o| o.v = 2), "ordre.faux");
    assert!(Ordre::lire("{", 0).is_err() && Ordre::lire(&" ".repeat(300_000), 0).is_err());
}

/// Un module qui rend, a chaque battement, un fait qu'il ne sait pas appliquer.
struct Panne;

impl Module for Panne {
    fn nom(&self) -> &str { "a-panne" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> { Ok(vec![]) }
    fn battre(&self, _: &Contexte) -> Vec<Value> { vec![json!({"k": "rien"})] }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { Err(Refus::nouveau("panne", "Cassé.")) }
    fn instantane(&self) -> Value { Value::Null }
    fn restaurer(&mut self, _: u32, _: &Value) -> Result<(), Refus> { Ok(()) }
}

/// Un compteur de battements.
#[derive(Default)]
struct Pouls(u64);

impl Module for Pouls {
    fn nom(&self) -> &str { "pouls" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> { Ok(vec![]) }
    fn battre(&self, _: &Contexte) -> Vec<Value> { vec![json!({"k": "bat"})] }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { self.0 += 1; Ok(()) }
    fn instantane(&self) -> Value { json!(self.0) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> { self.0 = e.as_u64().unwrap_or(0); Ok(()) }
}

#[test]
fn un_module_en_panne_n_arrete_pas_les_autres() {
    let p = joueurs();
    let ctx = Contexte { maintenant_ms: 0, participants: &p, hote: p[0].id };
    let mut h = Registre::nouveau(vec![Box::new(Panne), Box::new(Pouls::default())]);
    for n in 1..=3 {
        assert_eq!(h.battre(&ctx).unwrap_err().code, "panne", "la panne se dit");
        assert_eq!((h.seq(), h.module("pouls").unwrap().instantane()), (n, json!(n)), "et le reste bat");
    }
    let Rattrapage::Faits(l) = h.rattraper(0, 1) else { panic!("les faits appliques se retrouvent") };
    assert_eq!(l.len(), 2);
}

#[test]
fn des_numeros_impossibles_sont_refuses() {
    let (p, mut h) = (joueurs(), registre());
    let ctx = Contexte { maintenant_ms: 0, participants: &p, hote: p[0].id };
    h.proposer(&ctx, &p[0].id, prendre(3));
    let avant = h.instantane();
    for (epoque, seq) in [(0, u64::MAX), (u64::MAX, 1), (0, NUMERO_MAX)] {
        assert!(matches!(h.restaurer(&Instantane { epoque, seq, ..avant.clone() }), Err(r) if r.code == "etat.numeros"));
        assert_eq!(h.instantane(), avant);
    }
    assert!(matches!(h.rattraper(0, u64::MAX), Rattrapage::Etat(_)), "un numero fou venu d'un autre PC");
}

#[test]
fn avant_le_oui_la_fiche_ne_dit_rien_des_autres() {
    let un_mod = |id: &str, role| ExigenceMod {
        id: id.into(), nom: id.into(), role, version: Version(1, 0, 0), empreinte: Empreinte([3; 32]), dependances: vec![], parametres: Default::default(),
        sauvegarde: 0, redistribuable: false, octets: 10,
    };
    let f = FicheSession {
        session: Id([1; 16]), nom: "Ce soir".into(), hote: "Léa".into(), genre: Genre::Code, places: 4, presents: 2, regles: Regles::default(),
        campagne: Some(ResumeCampagne {
            id: Id([2; 16]), nom: "La côte".into(), membres: vec!["Léa".into(), "Sam".into()], point: "le casse".into(), enregistree: 1_790_000_000, empreinte: Empreinte([4; 32]),
        }),
        exigences: Exigences {
            jeu: "1".into(), hnh: "2".into(), protocole: PROTOCOLE, api_mods: API_MODS,
            mods: vec![un_mod("commun", RoleMod::Commun), un_mod("tenue", RoleMod::Apparence), un_mod("outil", RoleMod::Hote)],
        },
    };
    let vue = f.avant_le_oui();
    let ecrit = serde_json::to_string(&vue).unwrap();
    for cache in ["Sam", "le casse", "1790000000", "tenue", "outil", &Id([2; 16]).to_string(), &Empreinte([4; 32]).to_string()] {
        assert!(!ecrit.contains(cache), "« {cache} » se lit avant le oui");
    }
    assert_eq!((vue.hote.as_str(), vue.places, vue.presents, vue.campagne.unwrap().nom.as_str()), ("Léa", 4, 2, "La côte"));
    assert_eq!(vue.exigences.mods, f.exigences.mods[..1]);
}
