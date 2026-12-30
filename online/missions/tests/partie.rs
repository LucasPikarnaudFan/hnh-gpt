// SPDX-License-Identifier: GPL-3.0-or-later
//! La mission jouee a deux puis a trois : un registre chez l'hote, un par invite, qui suivent les memes faits.
use hnh_contrat::{Contexte, Fait, Id, Intention, JoueurId, Module, Participant, Refus, Registre, Reponse, Role, ecrire_ligne};
use hnh_missions::{COLIS, Definition, ModuleMissions};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Une fausse campagne : elle paie une fois par cle.
#[derive(Default)]
struct Campagne {
    cles: BTreeSet<String>,
    argent: u64,
}

impl Module for Campagne {
    fn nom(&self) -> &str {
        "campagne"
    }
    fn version(&self) -> u32 {
        1
    }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> {
        Ok(Vec::new())
    }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> {
        Ok(())
    }
    fn verifier_effet(&self, _: &str, _: &Value) -> Result<(), Refus> {
        Ok(())
    }
    fn appliquer_effet(&mut self, _: &Fait, e: &Value) -> Result<(), Refus> {
        if self.cles.insert(e["cle"].as_str().unwrap_or("").to_owned()) {
            self.argent += e["argent"].as_u64().unwrap_or(0);
        }
        Ok(())
    }
    fn instantane(&self) -> Value {
        json!({"cles": self.cles, "argent": self.argent})
    }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        self.cles = e["cles"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
        self.argent = e["argent"].as_u64().unwrap_or(0);
        Ok(())
    }
}

fn registre() -> Registre {
    let d = Definition::lire(COLIS).unwrap();
    Registre::nouveau(vec![Box::new(ModuleMissions::nouveau(vec![d])), Box::new(Campagne::default())])
}

fn id(n: u8) -> JoueurId {
    JoueurId([n; 32])
}

fn ici() -> Value {
    json!({"x": 101, "y": 200, "z": 10})
}

fn la_bas() -> Value {
    json!({"x": 400, "y": 250, "z": 10})
}

struct Table {
    hote: Registre,
    invites: Vec<Registre>,
    qui: Vec<Participant>,
    ms: u64,
    /// Tous les faits, dans l'ordre.
    faits: Vec<Fait>,
}

impl Table {
    fn de(n: u8) -> Self {
        let mut hote = registre();
        hote.ouvrir_epoque(1).unwrap();
        let invites = (1..n).map(|_| {
            let mut r = registre();
            r.restaurer(&hote.instantane()).unwrap();
            r
        }).collect();
        let qui = (0..n).map(|i| Participant {
            id: id(i), place: i, nom: format!("J{i}"), role: if i == 0 { Role::Proprietaire } else { Role::Membre }, present: true,
        }).collect();
        Self { hote, invites, qui, ms: 1000, faits: Vec::new() }
    }

    fn partage(&mut self, faits: Vec<Fait>) {
        for f in &faits {
            ecrire_ligne(&f.module, &f.quoi).unwrap();
            for r in &mut self.invites {
                r.recevoir(f.clone()).unwrap();
            }
        }
        for r in &self.invites {
            assert_eq!(r.empreinte(), self.hote.empreinte(), "quelqu'un a diverge");
        }
        self.faits.extend(faits);
    }

    fn dit(&mut self, j: u8, quoi: Value) -> Result<(), String> {
        let ctx = Contexte { maintenant_ms: self.ms, participants: &self.qui, hote: self.qui[0].id };
        let (r, faits) = self.hote.proposer(&ctx, &id(j), Intention { id: Id::tire(), module: "mission".into(), quoi });
        self.partage(faits);
        match r {
            Reponse::Refuse { refus, .. } => Err(refus.code),
            _ => Ok(()),
        }
    }

    fn bat(&mut self) {
        let ctx = Contexte { maintenant_ms: self.ms, participants: &self.qui, hote: self.qui[0].id };
        let faits = self.hote.battre(&ctx).unwrap();
        self.partage(faits);
    }

    fn partie(&self) -> Value {
        self.hote.instantane().modules["mission"].etat["partie"].clone()
    }

    fn argent(&self) -> u64 {
        self.hote.instantane().modules["campagne"].etat["argent"].as_u64().unwrap()
    }

    fn etape(&self) -> u64 {
        self.partie()["etape"].as_u64().unwrap()
    }

    /// Une demande sur l'etape en cours.
    fn joue(&mut self, j: u8, k: &str, plus: Value) -> Result<(), String> {
        let p = self.partie();
        let mut q = json!({"k": k, "partie": p["cle"], "essai": p["essai"], "etape": p["etape"]});
        for (c, v) in plus.as_object().into_iter().flatten() {
            q[c.as_str()] = v.clone();
        }
        self.dit(j, q)
    }

    fn accepte(&mut self, j: u8) -> Result<(), String> {
        let v = self.partie()["parts_v"].clone();
        self.dit(j, json!({"k": "accepter", "version": v}))
    }

    /// Un invite propose, chacun se dit pret et accepte, l'hote lance.
    fn lance(n: u8) -> Self {
        let mut t = Self::de(n);
        t.dit(1, json!({"k": "proposer", "mission": "colis"})).unwrap();
        t.dit(0, json!({"k": "pret", "pret": true, "role": "eclaireur"})).unwrap();
        t.dit(1, json!({"k": "pret", "pret": true, "role": "porteur"})).unwrap();
        for j in 2..n {
            t.dit(j, json!({"k": "pret", "pret": true})).unwrap();
        }
        for j in 0..n {
            t.accepte(j).unwrap();
        }
        t.dit(0, json!({"k": "demarrer"})).unwrap();
        t
    }

    fn presents(&self) -> Vec<u8> {
        self.qui.iter().filter(|p| p.present).map(|p| p.place).collect()
    }

    fn tous(&mut self, k: &str, plus: Value) {
        for j in self.presents() {
            self.joue(j, k, plus.clone()).unwrap();
        }
    }

    fn colis(&mut self) {
        for (j, a) in [(0, "colis_1"), (1, "colis_2"), (0, "colis_3")] {
            self.joue(j, "fait", json!({"action": a})).unwrap();
        }
    }
}

fn entiere(n: u8) {
    let mut t = Table::lance(n);
    t.tous("arrive", ici());
    assert_eq!(t.etape(), 1);
    t.colis();
    assert_eq!(t.etape(), 2);
    t.tous("cine_fini", json!({}));
    assert_eq!(t.etape(), 4);
    assert!(t.faits.iter().any(|f| f.enregistrer() == Some("point de reprise")));
    t.tous("arrive", la_bas());
    assert!(t.partie().is_null());
    assert_eq!(t.argent(), 500);
    let fins: Vec<_> = t.faits.iter().filter(|f| f.quoi["k"] == "reussie").collect();
    assert_eq!(fins.len(), 1);
    let parts = fins[0].quoi["effets"][0]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), usize::from(n));
    assert_eq!(parts.iter().map(|p| p["part"].as_u64().unwrap()).sum::<u64>(), 100);
}

#[test]
fn a_deux() {
    entiere(2);
}

#[test]
fn a_trois() {
    entiere(3);
}

#[test]
fn droits_roles_et_une_seule_mission() {
    let mut t = Table::de(3);
    let proposer = json!({"k": "proposer", "mission": "colis"});
    t.dit(1, proposer.clone()).unwrap();
    assert_eq!(t.dit(0, proposer), Err("mission.occupee".into()));
    t.dit(0, json!({"k": "pret", "pret": true, "role": "eclaireur"})).unwrap();
    assert_eq!(t.dit(1, json!({"k": "demarrer"})), Err("mission.droit".into()));
    assert_eq!(t.dit(0, json!({"k": "demarrer"})), Err("mission.peu".into()));
    t.dit(1, json!({"k": "pret", "pret": true, "role": "eclaireur"})).unwrap();
    assert_eq!(t.dit(2, json!({"k": "pret", "pret": true, "role": "eclaireur"})), Err("role.pris".into()));
    assert_eq!(t.dit(0, json!({"k": "demarrer"})), Err("role.manquant".into()));
    t.dit(1, json!({"k": "pret", "pret": true, "role": "porteur"})).unwrap();
    t.accepte(0).unwrap();
    t.accepte(1).unwrap();
    // Le troisieme, present mais sans reponse, ne bloque rien.
    t.dit(0, json!({"k": "demarrer"})).unwrap();
}

#[test]
fn les_parts_se_montrent_s_acceptent_et_se_figent() {
    let mut t = Table::de(2);
    t.dit(0, json!({"k": "proposer", "mission": "colis"})).unwrap();
    t.dit(0, json!({"k": "pret", "pret": true, "role": "eclaireur"})).unwrap();
    t.dit(1, json!({"k": "pret", "pret": true, "role": "porteur"})).unwrap();
    let vue = t.partie()["parts_v"].clone();
    t.accepte(1).unwrap();
    assert_eq!(t.dit(1, json!({"k": "parts", "p0": 0, "p1": 100})), Err("mission.droit".into()));
    assert_eq!(t.dit(0, json!({"k": "parts", "p0": 60, "p1": 60})), Err("parts.fausses".into()));
    t.dit(0, json!({"k": "parts", "p0": 70, "p1": 30})).unwrap();
    assert_eq!(t.dit(1, json!({"k": "accepter", "version": vue})), Err("parts.changees".into()));
    t.accepte(0).unwrap();
    assert_eq!(t.dit(0, json!({"k": "demarrer"})), Err("parts.attente".into()));
    t.accepte(1).unwrap();
    t.dit(0, json!({"k": "demarrer"})).unwrap();
    assert_eq!(t.dit(0, json!({"k": "parts", "p0": 100, "p1": 0})), Err("parts.figees".into()));
    assert_eq!(t.partie()["parts"][id(1).to_string()], 30);
}

#[test]
fn refus_et_double_declenchement() {
    let mut t = Table::lance(2);
    assert_eq!(t.joue(0, "arrive", json!({"x": 0, "y": 0, "z": 0})), Err("trajet.loin".into()));
    assert_eq!(t.joue(0, "arrive", json!({"x": i64::MIN, "y": i64::MAX, "z": 0})), Err("trajet.loin".into()));
    assert_eq!(t.joue(0, "fait", json!({"action": "colis_1"})), Err("mission.genre".into()));
    let cle = t.partie()["cle"].clone();
    t.joue(0, "arrive", ici()).unwrap();
    assert_eq!(t.joue(0, "arrive", ici()), Err("mission.deja".into()));
    t.joue(1, "arrive", ici()).unwrap();
    // Le meme « arrive » parti avant le changement d'etape.
    let tard = json!({"k": "arrive", "partie": cle, "essai": 0, "etape": 0, "x": 100, "y": 200, "z": 10});
    assert_eq!(t.dit(1, tard), Err("etape.passee".into()));
    assert_eq!(t.faits.iter().filter(|f| f.quoi["k"] == "etape" && f.quoi["etape"] == 1).count(), 1);
    t.joue(0, "fait", json!({"action": "colis_1"})).unwrap();
    assert_eq!(t.joue(1, "fait", json!({"action": "colis_1"})), Err("mission.deja".into()));
    assert_eq!(t.joue(1, "fait", json!({"action": "autre"})), Err("action.inconnue".into()));
}

#[test]
fn un_depart_n_echoue_pas_et_le_vote_continue_a_effectif_reduit() {
    let mut t = Table::lance(3);
    t.joue(0, "arrive", ici()).unwrap();
    t.joue(1, "arrive", ici()).unwrap();
    assert_eq!(t.joue(0, "continuer", json!({"choix": "reduit"})), Err("vote.inutile".into()));
    t.qui[2].present = false;
    t.bat();
    assert_eq!(t.etape(), 0);
    assert_eq!(t.partie()["attente"], true);
    t.joue(0, "continuer", json!({"choix": "reduit"})).unwrap();
    assert_eq!(t.etape(), 0);
    t.joue(1, "continuer", json!({"choix": "reduit"})).unwrap();
    assert_eq!(t.etape(), 1);
    // Role garde ; au retour il recompte.
    assert_eq!(t.partie()["roles"].as_object().unwrap().len(), 3);
    t.qui[2].present = true;
    t.bat();
    assert!(t.partie()["ecartes"].as_array().unwrap().is_empty());
}

#[test]
fn quitter_apres_l_objectif_puis_finir() {
    let mut t = Table::lance(2);
    t.tous("arrive", ici());
    t.colis();
    t.dit(1, json!({"k": "quitter"})).unwrap();
    t.joue(0, "cine_fini", json!({})).unwrap();
    assert_eq!(t.etape(), 4);
    t.joue(0, "arrive", la_bas()).unwrap();
    assert_eq!(t.etape(), 4);
    t.joue(0, "continuer", json!({"choix": "reduit"})).unwrap();
    assert!(t.partie().is_null());
    assert_eq!(t.argent(), 500);
}

#[test]
fn vote_depuis_le_dernier_point() {
    let mut t = Table::lance(2);
    t.tous("arrive", ici());
    t.joue(0, "fait", json!({"action": "colis_1"})).unwrap();
    t.qui[1].present = false;
    t.joue(0, "continuer", json!({"choix": "point"})).unwrap();
    assert_eq!(t.etape(), 0);
    assert_eq!(t.partie()["essai"], 1);
}

#[test]
fn vote_de_cinematique_avec_un_absent_puis_retour() {
    let mut t = Table::lance(3);
    t.tous("arrive", ici());
    t.colis();
    t.qui[2].present = false;
    t.joue(0, "cine_passer", json!({})).unwrap();
    assert_eq!(t.etape(), 2);
    assert_eq!(t.joue(0, "cine_passer", json!({})), Err("mission.deja".into()));
    t.joue(1, "cine_passer", json!({})).unwrap();
    assert_eq!(t.etape(), 4);
    // Le retour : il recoit l'etat entier et arrive a la suite.
    t.qui[2].present = true;
    let mut r = registre();
    r.restaurer(&t.hote.instantane()).unwrap();
    assert_eq!(r.empreinte(), t.hote.empreinte());
    let redit: Vec<Value> = r.montrer().into_iter().filter(|(m, _)| *m == "mission").map(|(_, q)| q).collect();
    assert!(redit.iter().any(|q| q["k"] == "etape" && q["etape"] == 4));
    assert!(redit.iter().all(|q| q["genre"] != "cinematique" && q["k"] != "cine_vote"));
    assert_eq!(t.joue(2, "cine_fini", json!({})), Err("mission.genre".into()));
}

#[test]
fn le_delai_de_la_cinematique() {
    let mut t = Table::lance(2);
    t.tous("arrive", ici());
    t.colis();
    t.ms += 29_000;
    t.bat();
    assert_eq!(t.etape(), 2);
    t.ms += 1_000;
    t.bat();
    assert_eq!(t.etape(), 4);
}

#[test]
fn echec_puis_reprise_et_recompense_unique_le_lendemain() {
    let mut t = Table::lance(2);
    t.tous("arrive", ici());
    t.colis();
    t.tous("cine_fini", json!({}));
    let point = t.hote.instantane();
    t.joue(1, "echec", json!({})).unwrap();
    assert_eq!(t.joue(0, "arrive", la_bas()), Err("mission.arretee".into()));
    t.dit(0, json!({"k": "reprendre"})).unwrap();
    assert_eq!(t.etape(), 4);
    // Ce qui date d'avant la reprise ne compte plus.
    let vieux = json!({"k": "echec", "partie": t.partie()["cle"], "essai": 0, "etape": 4});
    assert_eq!(t.dit(1, vieux), Err("etape.passee".into()));
    t.tous("arrive", la_bas());
    assert_eq!(t.argent(), 500);
    // Le lendemain : depuis le point enregistre, avec les memes roles et les memes parts.
    let mut demain = registre();
    demain.restaurer(&point).unwrap();
    demain.ouvrir_epoque(2).unwrap();
    let repris = demain.instantane();
    let e = &repris.modules["mission"].etat["partie"];
    assert_eq!(e["etape"], 4);
    assert_eq!(e["roles"].as_object().unwrap().len(), 2);
    assert_eq!(e["parts"].as_object().unwrap().len(), 2);
}

#[test]
fn le_role_d_un_absent_se_reprend() {
    let mut t = Table::de(5);
    t.dit(0, json!({"k": "proposer", "mission": "colis"})).unwrap();
    for j in 0..4 {
        t.dit(j, json!({"k": "pret", "pret": true})).unwrap();
    }
    assert_eq!(t.dit(4, json!({"k": "pret", "pret": true})), Err("mission.pleine".into()));
    t.qui[1].present = false;
    t.dit(4, json!({"k": "pret", "pret": true})).unwrap();
    let roles = t.partie()["roles"].clone();
    assert!(roles[id(1).to_string()].is_null());
    assert!(roles[id(4).to_string()].is_string());
}

/// Ce qu'on redit au jeu qui arrive : les memes faits, plats.
#[test]
fn l_etat_se_redit() {
    let mut t = Table::lance(3);
    assert!(Table::de(2).hote.montrer().is_empty());
    t.tous("arrive", ici());
    t.joue(1, "fait", json!({"action": "colis_2"})).unwrap();
    t.qui[2].present = false;
    t.bat();
    t.joue(0, "continuer", json!({"choix": "reduit"})).unwrap();
    let redit = t.hote.montrer();
    for (m, q) in &redit {
        ecrire_ligne(m, q).unwrap();
    }
    let combien = |k: &str| redit.iter().filter(|(_, q)| q["k"] == k).count();
    assert_eq!((combien("joueur"), combien("part"), combien("etape")), (3, 3, 1));
    assert_eq!((combien("fait"), combien("attente"), combien("choix")), (1, 1, 1));
}

#[test]
fn un_inconnu_regarde_un_invite_joue_et_touche_sa_part() {
    let mut t = Table::de(3);
    (t.qui[1].role, t.qui[2].role) = (Role::Invite, Role::Inconnu);
    assert_eq!(t.dit(2, json!({"k": "proposer", "mission": "colis"})), Err("role.aucun".into()));
    t.dit(1, json!({"k": "proposer", "mission": "colis"})).unwrap();
    for (j, role) in [(0, "eclaireur"), (1, "porteur")] {
        t.dit(j, json!({"k": "pret", "pret": true, "role": role})).unwrap();
    }
    assert_eq!(t.dit(2, json!({"k": "pret", "pret": true})), Err("role.aucun".into()), "ni place, ni part, ni vote");
    for j in [0, 1] {
        t.accepte(j).unwrap();
    }
    t.dit(0, json!({"k": "demarrer"})).unwrap();
    assert_eq!(t.joue(2, "arrive", ici()), Err("role.aucun".into()));
    let parts = t.partie()["parts"].clone();
    assert_eq!(parts, json!({(id(0).to_string()): 50, (id(1).to_string()): 50}));
}

#[test]
fn un_role_retire_en_route_ne_bloque_pas_et_ne_se_paie_pas() {
    let mut t = Table::lance(3);
    t.qui[2].role = Role::Inconnu;
    assert_eq!(t.joue(2, "arrive", ici()), Err("role.aucun".into()));
    for j in [0, 1] {
        t.joue(j, "arrive", ici()).unwrap();
    }
    // Les autres votent de continuer sans lui, et finissent.
    for j in [0, 1] {
        t.joue(j, "continuer", json!({"choix": "reduit"})).unwrap();
    }
    t.colis();
    for j in [0, 1] {
        t.joue(j, "cine_fini", json!({})).unwrap();
    }
    for j in [0, 1] {
        t.joue(j, "arrive", la_bas()).unwrap();
    }
    let fin = t.faits.iter().find(|f| f.quoi["k"] == "reussie").unwrap();
    let parts: BTreeMap<String, u64> = fin.quoi["effets"][0]["parts"].as_array().unwrap().iter()
        .map(|p| (p["joueur"].as_str().unwrap().to_owned(), p["part"].as_u64().unwrap())).collect();
    assert_eq!((parts.len(), parts.values().sum::<u64>(), parts.contains_key(&id(2).to_string())), (2, 100, false));
    assert_eq!(t.argent(), 500);
}

#[test]
fn donnees_abimees() {
    assert!(Definition::lire("{").is_err());
    assert!(Definition::lire(&" ".repeat(40_000)).is_err());
    assert!(Definition::lire(&COLIS.replace("\"rayon\": 12", "\"rayon\": 0")).is_err());
    let mut t = Table::lance(2);
    let mut i = t.hote.instantane();
    i.modules.get_mut("mission").unwrap().etat["partie"]["etape"] = json!(99);
    assert!(t.hote.restaurer(&i).is_err());
    // Un compteur au bout : le tour d'apres deborderait.
    for (ou, quoi) in [("/lancees", u64::MAX), ("/partie/essai", u64::MAX), ("/partie/parts_v", u64::MAX)] {
        let mut i = t.hote.instantane();
        *i.modules.get_mut("mission").unwrap().etat.pointer_mut(ou).unwrap() = json!(quoi);
        assert!(t.hote.restaurer(&i).is_err(), "{ou}");
    }
    assert_eq!(t.etape(), 0);
}
