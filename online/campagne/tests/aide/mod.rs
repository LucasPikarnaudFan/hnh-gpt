// SPDX-License-Identifier: GPL-3.0-or-later
//! Une partie d'essai : le vrai registre, le vrai module « campagne », et de faux modules qui disent ce qu'on leur dicte.
#![allow(dead_code)]
use hnh_campagne::{Campagne, Coffre, ModuleCampagne, Point};
use hnh_contrat::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn j(n: u8) -> JoueurId {
    JoueurId([n; 32])
}

pub struct Faux(&'static str);

impl Module for Faux {
    fn nom(&self) -> &str { self.0 }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, q: &Value) -> Result<Vec<Value>, Refus> { Ok(q["faits"].as_array().cloned().unwrap_or_default()) }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { Ok(()) }
    // Un nombre a virgule, comme une position : il doit revenir exactement pareil du disque.
    fn instantane(&self) -> Value { json!({"x": 0.1 + 0.2, "y": 1234.567_890_123_4}) }
    fn restaurer(&mut self, _: u32, _: &Value) -> Result<(), Refus> { Ok(()) }
}

pub struct Partie {
    pub r: Registre,
    pub gens: Vec<Participant>,
}

pub fn exigences(mods: &[&str]) -> Exigences {
    let un = |id: &&str| ExigenceMod {
        id: id.to_string(), nom: id.to_string(), role: RoleMod::Commun, version: Version(1, 0, 0), empreinte: Empreinte::de(id.as_bytes()),
        dependances: vec![], parametres: BTreeMap::new(), sauvegarde: 1, redistribuable: true, octets: 10,
    };
    Exigences { jeu: "1".into(), hnh: "2".into(), protocole: PROTOCOLE, api_mods: API_MODS, mods: mods.iter().map(un).collect() }
}

/// Une campagne neuve de J1, sans coffre.
pub fn neuve() -> Instantane {
    let c = Campagne::nouvelle(Id([7; 16]), "Vice à deux", j(1), "J1").unwrap();
    let campagne = EtatModule { version: 1, etat: serde_json::to_value(c).unwrap() };
    Instantane { protocole: PROTOCOLE, epoque: 0, seq: 0, modules: BTreeMap::from([("campagne".to_owned(), campagne)]), vus: vec![] }
}

pub fn code<T>(r: Result<T, Refus>) -> String {
    r.err().map_or_else(|| "oui".to_owned(), |r| r.code)
}

impl Partie {
    /// Quelqu'un qui suit la partie d'un autre.
    pub fn suivre(moi: u8, etat: &Instantane, mods: &[&'static str]) -> Self {
        let mut m: Vec<Box<dyn Module>> = vec![Box::new(ModuleCampagne::nouveau(j(moi))), Box::new(Faux("mission")), Box::new(Faux("social"))];
        for &n in mods {
            m.push(Box::new(Faux(n)));
        }
        let mut r = Registre::nouveau(m);
        r.restaurer(etat).unwrap();
        let gens = (1..=6).map(|n| Participant { id: j(n), place: n - 1, nom: format!("J{n}"), role: Role::Invite, present: true }).collect();
        Self { r, gens }
    }

    /// L'hote.
    pub fn ouvrir(moi: u8, etat: &Instantane, mods: &[&'static str]) -> Self {
        let mut p = Self::suivre(moi, etat, mods);
        p.r.ouvrir_epoque(etat.epoque + 1).unwrap();
        p
    }

    pub fn demander(&mut self, qui: u8, module: &str, quoi: Value) -> Result<Vec<Fait>, Refus> {
        let ctx = Contexte { maintenant_ms: 1, participants: &self.gens, hote: self.gens[0].id };
        let i = Intention { id: Id::tire(), module: module.to_owned(), quoi };
        match self.r.proposer(&ctx, &j(qui), i) {
            (Reponse::Accepte { .. }, faits) => Ok(faits),
            (Reponse::Refuse { refus, .. }, _) => Err(refus),
            (autre, _) => panic!("{autre:?}"),
        }
    }

    pub fn campagne_dit(&mut self, qui: u8, quoi: Value) -> Result<Vec<Fait>, Refus> {
        self.demander(qui, "campagne", quoi)
    }

    /// Un fait de `source` qui porte ces effets.
    pub fn effets(&mut self, source: &str, mut effets: Value) -> Result<Vec<Fait>, Refus> {
        for e in effets.as_array_mut().unwrap() {
            e["module"] = json!("campagne");
        }
        self.demander(1, source, json!({"k": "dicter", "faits": [{"k": "dit", "effets": effets}]}))
    }

    pub fn battre(&mut self) -> Vec<Fait> {
        self.r.battre(&Contexte { maintenant_ms: 2, participants: &self.gens, hote: self.gens[0].id }).unwrap()
    }

    pub fn entrer(&mut self, qui: u8, role: &str) {
        self.campagne_dit(1, json!({"k": "inviter", "joueur": j(qui), "nom": format!("J{qui}"), "role": role})).unwrap();
        self.campagne_dit(qui, json!({"k": "accepter"})).unwrap();
    }

    pub fn campagne(&self) -> Campagne {
        Campagne::de(&self.r.instantane()).unwrap()
    }

    pub fn argent(&self, qui: u8) -> u64 {
        self.campagne().membres[&j(qui)].affaires.argent
    }
}

pub fn recompense(cle: &str, argent: u64, parts: &[(u8, u8)]) -> Value {
    let parts: Vec<_> = parts.iter().map(|(n, p)| json!({"joueur": j(*n), "part": p})).collect();
    json!({"k": "recompense", "cle": cle, "argent": argent, "parts": parts})
}

pub struct Soir {
    pub t: tempfile::TempDir,
    pub a: Coffre,
    pub b: Coffre,
    pub id: Id,
}

/// J1 cree la campagne, J2 en est membre et a deja une copie.
pub fn soir() -> Soir {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (Coffre::ouvrir(&t.path().join("a"), j(1)).unwrap(), Coffre::ouvrir(&t.path().join("b"), j(2)).unwrap());
    let id = a.creer("Vice à deux", "J1", &exigences(&[]), 10).unwrap().campagne;
    let mut p = heberger(&a, id, 1, 20);
    p.entrer(2, "membre");
    b.attendre(id, j(1)).unwrap();
    envoyer(&a, &b, 1, 2, garder(&a, id, &p, "un nouveau membre", 30).id);
    Soir { t, a, b, id }
}

pub fn heberger(c: &Coffre, id: Id, qui: u8, secs: u64) -> Partie {
    Partie::ouvrir(qui, &c.reprendre(id, &exigences(&[]), false, secs).unwrap().etat, &[])
}

pub fn garder(c: &Coffre, id: Id, p: &Partie, motif: &str, secs: u64) -> Point {
    c.enregistrer(id, motif, &p.r.instantane(), &exigences(&[]), secs).unwrap()
}

/// Une copie part d'un PC, arrive chez l'autre, qui confirme.
pub fn envoyer(de: &Coffre, vers: &Coffre, qui: u8, a: u8, point: Empreinte) -> Point {
    let id = de.lister().unwrap()[0].id;
    let recu = vers.recevoir_copie(&de.copie(id, point).unwrap(), j(qui)).unwrap();
    de.confirmer_copie(id, recu.id, j(a)).unwrap();
    recu
}

pub fn mission(p: &mut Partie, nom: &str, argent: u64) {
    p.effets("mission", json!([recompense(&format!("mission/{nom}/1"), argent, &[(1, 50), (2, 50)])])).unwrap();
}

pub fn campagne(c: &Coffre, p: &Point) -> Campagne {
    Campagne::de(&c.lire(p.campagne, p.id).unwrap().etat).unwrap()
}
