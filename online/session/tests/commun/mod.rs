// SPDX-License-Identifier: GPL-3.0-or-later
//! Un petit monde pour les essais : des sessions, des liaisons qui tiennent ou cassent, et une horloge tournee a la main.
#![allow(dead_code)]
use hnh_contrat::*;
use hnh_session::{Session, Sortie};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Des objets uniques. « prendre » en prend un ; « lot » en prend trois d'un coup, en trois faits. Le 10, le 20... sont des points de reprise.
#[derive(Default)]
pub struct Objets {
    pris: BTreeSet<u64>,
    /// Un PC en panne : l'objet 13 s'y perd sans bruit, l'objet 14 n'y passe pas.
    pub malade: bool,
}

fn faux(code: &str) -> Refus { Refus::nouveau(code, format!("Essai : {code}.")) }

impl Module for Objets {
    fn nom(&self) -> &str { "objets" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        let n = quoi["n"].as_u64().ok_or_else(|| faux("objet.faux"))?;
        let l = if quoi["k"] == "lot" { n..n + 3 } else { n..n + 1 };
        if l.clone().any(|n| self.pris.contains(&n)) { return Err(faux("objet.pris")); }
        Ok(l.map(|n| {
            let mut q = json!({"k": "pris", "n": n, "effets": [{"module": "bourse", "k": "gagner", "gain": 10, "cle": format!("objet:{n}")}]});
            if n % 10 == 0 { q["enregistrer"] = json!("Objet rare"); }
            q
        }).collect())
    }
    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        let n = f.quoi["n"].as_u64().ok_or_else(|| faux("fait.faux"))?;
        if self.malade && n == 14 { return Err(faux("fait.malade")); }
        if !(self.malade && n == 13) { self.pris.insert(n); }
        Ok(())
    }
    fn instantane(&self) -> Value { json!(self.pris) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        self.pris = if e.is_null() { Default::default() } else { serde_json::from_value(e.clone()).map_err(|_| faux("etat.faux"))? };
        Ok(())
    }
}

/// Ce que « objets » rapporte, une fois par cle ; `double` compte ce qui aurait ete paye deux fois.
#[derive(Default)]
pub struct Bourse { total: u64, cles: BTreeSet<String>, double: u64 }

impl Module for Bourse {
    fn nom(&self) -> &str { "bourse" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> { Err(faux("bourse.fermee")) }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { Ok(()) }
    fn verifier_effet(&self, source: &str, _: &Value) -> Result<(), Refus> { if source == "objets" { Ok(()) } else { Err(faux("effet.refuse")) } }
    fn appliquer_effet(&mut self, _: &Fait, e: &Value) -> Result<(), Refus> {
        if self.cles.insert(e["cle"].as_str().unwrap_or_default().to_owned()) { self.total += e["gain"].as_u64().unwrap_or(0); } else { self.double += 1; }
        Ok(())
    }
    fn instantane(&self) -> Value { json!([self.total, self.cles, self.double]) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        (self.total, self.cles, self.double) = if e.is_null() { Default::default() } else { serde_json::from_value(e.clone()).map_err(|_| faux("etat.faux"))? };
        Ok(())
    }
}

/// Un fait par seconde commune, ecrit par l'hote tout seul : s'ils etaient deux, cela se verrait.
#[derive(Default)]
pub struct Horloge { heure: u64, coups: u64 }

impl Module for Horloge {
    fn nom(&self) -> &str { "horloge" }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, _: &Value) -> Result<Vec<Value>, Refus> { Err(faux("horloge.seule")) }
    fn battre(&self, ctx: &Contexte) -> Vec<Value> { if ctx.maintenant_ms >= self.heure + 1000 { vec![json!({"k": "coup"})] } else { vec![] } }
    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        if f.ms < self.heure { return Err(faux("horloge.recule")); }
        (self.heure, self.coups) = (f.ms, self.coups + 1);
        Ok(())
    }
    fn instantane(&self) -> Value { json!([self.heure, self.coups]) }
    fn restaurer(&mut self, _: u32, e: &Value) -> Result<(), Refus> {
        (self.heure, self.coups) = if e.is_null() { (0, 0) } else { serde_json::from_value(e.clone()).map_err(|_| faux("etat.faux"))? };
        Ok(())
    }
}

pub fn registre(malade: bool, horloge: bool) -> Registre {
    let mut l: Vec<Box<dyn Module>> = vec![Box::new(Objets { malade, ..Default::default() }), Box::new(Bourse::default())];
    if horloge { l.push(Box::new(Horloge::default())); }
    Registre::nouveau(l)
}

pub fn jid(i: usize) -> JoueurId { JoueurId([i as u8 + 1; 32]) }
fn rang(j: &JoueurId) -> usize { j.0[0] as usize - 1 }

pub fn convoi() -> ExigenceMod {
    ExigenceMod {
        id: "hnh.convoi".into(), nom: "Convoi".into(), role: RoleMod::Commun, version: Version(1, 2, 0), empreinte: Empreinte([7; 32]), dependances: vec![],
        parametres: BTreeMap::new(), sauvegarde: 0, redistribuable: true, octets: 1000,
    }
}

pub fn fiche(places: u8) -> FicheSession {
    let mods = vec![convoi(), ExigenceMod { id: "hnh.trafic".into(), nom: "Trafic".into(), role: RoleMod::Hote, ..convoi() }];
    FicheSession {
        session: Id([5; 16]), nom: "Soirée".into(), hote: String::new(), genre: Genre::Amis, places, presents: 0, regles: Regles::default(), campagne: None,
        exigences: Exigences { jeu: "1.0".into(), hnh: "1.14.0".into(), protocole: PROTOCOLE, api_mods: API_MODS, mods },
    }
}

pub fn entree(i: usize) -> Entree {
    let mods = fiche(4).exigences.mods.iter().map(|m| ModPret { id: m.id.clone(), version: m.version, empreinte: m.empreinte }).collect();
    Entree { nom: format!("Joueur{i}"), protocole: PROTOCOLE, jeu: "1.0".into(), hnh: "1.14.0".into(), mods }
}

pub struct Monde {
    pub ms: u64,
    /// `None` : le processus est mort.
    pub joueurs: Vec<Option<Session>>,
    /// Une file par sens ; elle existe tant que la liaison tient. `None` : la liaison se ferme.
    fils: BTreeMap<(usize, usize), VecDeque<(u64, Option<Paquet>)>>,
    pub latence: u64,
    /// Dans ce sens, la liaison tient mais rien n'arrive plus : tout attend, dans l'ordre.
    pub bouches: BTreeSet<(usize, usize)>,
    /// Ce que l'appelant de chaque session a vu, sans les envois.
    pub vu: Vec<Vec<Sortie>>,
    /// Le role que l'hote donne d'office a qui frappe ; `None` : personne ne repond.
    pub accepter: Option<Role>,
    pub livres: usize,
    /// Au message de ce numero, juste avant qu'il arrive : cette panne.
    pub panne: Option<(usize, Panne)>,
    /// Le module « horloge » est de la partie.
    pub horloge: bool,
    /// La releve automatique est allumee chez tous.
    pub releve: bool,
    /// Comme en vrai : un invite n'est relie qu'a son hote.
    pub etoile: bool,
    /// Qui a juge dans quelle epoque, et la derniere epoque ou quelqu'un a juge.
    juges: BTreeMap<u64, usize>,
    derniere: u64,
    /// Un joueur a repris la partie de son cote : deux versions vivent, c'est voulu.
    pub a_part: bool,
    /// Ce que l'essai a fait, et les hotes successifs : dit seulement en cas d'echec.
    pub trace: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Panne {
    /// La liaison qui portait ce message.
    Liaison,
    /// Toutes les liaisons de ce joueur.
    Isoler(usize),
    /// Son processus.
    Tuer(usize),
}

impl Monde {
    /// L'hote est le 0 ; les autres sont relies a tout le monde et entres comme membres.
    pub fn neuf(n: usize) -> Self { Self::avec(n, Role::Membre) }
    pub fn a_l_heure(n: usize) -> Self { Self::remplir(Self::ouvert(true), n, Role::Membre) }
    pub fn avec(n: usize, role: Role) -> Self { Self::remplir(Self::seul(), n, role) }

    /// Avec la releve automatique, et l'horloge.
    pub fn releve(n: usize) -> Self {
        let mut m = Self::ouvert(true);
        m.releve = true;
        m.s(0).releve_automatique(true);
        Self::remplir(m, n, Role::Membre)
    }
    /// Un invite n'est relie qu'a son hote ; avec l'horloge.
    pub fn en_etoile(n: usize, role: Role) -> Self {
        let mut m = Self::ouvert(true);
        m.etoile = true;
        Self::remplir(m, n, role)
    }

    fn remplir(mut m: Self, n: usize, role: Role) -> Self {
        m.accepter = Some(role);
        for i in 1..n { m.arriver(i, false); }
        m.avancer(1000);
        for i in 0..n { assert_eq!(m.s(i).participants().len(), n, "tout le monde est entre"); }
        m
    }

    pub fn seul() -> Self { Self::ouvert(false) }

    fn ouvert(horloge: bool) -> Self {
        let hote = Session::heberger(jid(0), "Joueur0", fiche(4), registre(false, horloge), 1000).unwrap();
        Self {
            ms: 1000, joueurs: vec![Some(hote)], fils: BTreeMap::new(), latence: 0, bouches: BTreeSet::new(), vu: vec![vec![]], accepter: None, livres: 0, panne: None, horloge, releve: false, etoile: false,
            juges: BTreeMap::new(), derniere: 0, a_part: false, trace: String::new(),
        }
    }

    /// Un joueur (re)lance son jeu et va chez le 0.
    pub fn arriver(&mut self, i: usize, malade: bool) { self.arriver_chez(i, 0, entree(i), malade); }

    pub fn arriver_chez(&mut self, i: usize, hote: usize, e: Entree, malade: bool) {
        while self.joueurs.len() <= i { self.joueurs.push(None); self.vu.push(vec![]); }
        let (mut s, sorties) = Session::rejoindre(jid(i), e, jid(hote), registre(malade, self.horloge), self.ms);
        s.releve_automatique(self.releve);
        self.joueurs[i] = Some(s);
        self.faire(i, sorties);
        for j in 0..self.joueurs.len() { if j != i && self.joueurs[j].is_some() { self.relier(i, j); } }
    }

    pub fn s(&mut self, i: usize) -> &mut Session { self.joueurs[i].as_mut().expect("ce joueur vit") }
    /// Ceux dont le processus vit.
    pub fn vivants(&self) -> Vec<usize> { (0..self.joueurs.len()).filter(|i| self.joueurs[*i].is_some()).collect() }
    pub fn hotes(&self) -> Vec<usize> { self.vivants().into_iter().filter(|i| self.suit(*i, *i)).collect() }
    /// L'hote de `i`, selon lui, est `j`.
    fn suit(&self, i: usize, j: usize) -> bool { self.joueurs[i].as_ref().is_some_and(|s| s.hote() == jid(j)) }
    pub fn dit(&self, i: usize, code: &str) -> bool { !self.annonces(i, code).is_empty() }
    pub fn relies(&self, a: usize, b: usize) -> bool { self.fils.contains_key(&(a, b)) }

    pub fn relier(&mut self, a: usize, b: usize) {
        if self.relies(a, b) || self.joueurs[a].is_none() || self.joueurs[b].is_none() { return; }
        if self.etoile && !self.suit(a, b) && !self.suit(b, a) { return; }
        self.fils.insert((a, b), VecDeque::new());
        self.fils.insert((b, a), VecDeque::new());
        for (i, j) in [(a, b), (b, a)] { let ms = self.ms; let l = self.s(i).relie(jid(j), ms); self.faire(i, l); }
    }

    pub fn couper(&mut self, a: usize, b: usize) {
        if self.fils.remove(&(a, b)).is_none() { return; }
        self.fils.remove(&(b, a));
        self.bouches.retain(|l| *l != (a, b) && *l != (b, a));
        for (i, j) in [(a, b), (b, a)] {
            let ms = self.ms;
            if let Some(s) = &mut self.joueurs[i] { let l = s.delie(jid(j), ms); self.faire(i, l); }
        }
    }

    pub fn isoler(&mut self, i: usize) { for j in 0..self.joueurs.len() { if i != j { self.couper(i, j); } } }
    pub fn tout_relier(&mut self) { for a in 0..self.joueurs.len() { for b in 0..a { self.relier(a, b); } } }
    pub fn tuer(&mut self, i: usize) { self.joueurs[i] = None; self.isoler(i); }

    /// Son jeu se relance : il a tout oublie, et ne joint que celui-la.
    pub fn relancer(&mut self, i: usize, chez: usize) {
        self.tuer(i);
        let (mut s, sorties) = Session::rejoindre(jid(i), entree(i), jid(chez), registre(false, self.horloge), self.ms);
        s.releve_automatique(self.releve);
        self.joueurs[i] = Some(s);
        self.faire(i, sorties);
        self.relier(i, chez);
    }

    /// Vrai : l'hote `i` a pu l'exclure.
    pub fn exclure(&mut self, i: usize, qui: usize) -> bool {
        let ms = self.ms;
        let mut l = self.s(i).exclure(jid(qui), "essai", ms);
        let fait = !l.iter().any(|x| matches!(x, Sortie::Annonce { code, .. } if code.starts_with("exclure")));
        // S'il continue sans les absents, il le dit avant de juger quoi que ce soit.
        if self.releve { l.extend(self.s(i).battre(ms)); }
        self.faire(i, l);
        fait
    }

    pub fn panne(&mut self, p: Panne, porteuse: (usize, usize)) {
        match p {
            Panne::Liaison => self.couper(porteuse.0, porteuse.1),
            Panne::Isoler(i) => self.isoler(i),
            Panne::Tuer(i) => self.tuer(i),
        }
    }

    pub fn faire(&mut self, i: usize, sorties: Vec<Sortie>) {
        for x in sorties {
            match x {
                Sortie::Envoyer { vers, paquet } => {
                    // Ce qui part se relit : comme sur un vrai fil.
                    let relu = serde_json::from_slice(&serde_json::to_vec(&paquet).unwrap()).unwrap();
                    self.poser(i, rang(&vers), Some(relu));
                }
                Sortie::Fermer { vers, .. } => { self.vu[i].push(x); self.poser(i, rang(&vers), None); }
                Sortie::Demande { de, .. } => {
                    self.vu[i].push(x);
                    if let Some(role) = self.accepter { let ms = self.ms; let l = self.s(i).repondre_a(de, true, role, ms); self.faire(i, l); }
                }
                x => {
                    // L'hote continue sans les absents : s'ils en ont choisi un autre, il y a deux versions, et c'est voulu.
                    if matches!(&x, Sortie::Annonce { code, .. } if code == "pause.sans_eux") { self.a_part = true; }
                    if let Sortie::Applique(f) = &x && self.s(i).hote() == jid(i) { self.juge(i, f.epoque); }
                    if let Sortie::Annonce { code, .. } = &x && !code.starts_with("joueur") { self.trace += &format!(" [{} ms : le {i} lit {code}]", self.ms); }
                    self.vu[i].push(x);
                }
            }
        }
    }

    /// Ce joueur vient d'ecrire un fait : jamais deux dans la meme epoque, jamais apres qu'un autre a pris la suite.
    fn juge(&mut self, i: usize, epoque: u64) {
        assert_eq!(*self.juges.entry(epoque).or_insert(i), i, "deux hotes dans la meme epoque");
        if !self.a_part && epoque < self.derniere {
            let ou = self.decrire();
            panic!("le joueur {i} juge encore apres son successeur (a {} ms) :{ou}", self.ms);
        }
        if epoque > self.derniere {
            self.trace += &format!(" [{} ms : le {i} juge, {:x}]", self.ms, epoque >> 32);
            self.derniere = epoque;
        }
    }

    /// Un message brut de `i` a `j`, comme le ferait un client modifie.
    pub fn poser(&mut self, i: usize, j: usize, p: Option<Paquet>) {
        let quand = self.ms + self.latence;
        if let Some(f) = self.fils.get_mut(&(i, j)) { let q = f.back().map_or(quand, |d| d.0.max(quand)); f.push_back((q, p)); }
    }

    /// Le prochain message arrive a l'heure. Faux : plus rien en route pour l'instant.
    pub fn livrer_un(&mut self) -> bool {
        let Some((_, (i, j))) = self.fils.iter().filter(|(k, _)| !self.bouches.contains(k)).filter_map(|(k, f)| f.front().filter(|d| d.0 <= self.ms).map(|d| (d.0, *k))).min() else { return false };
        self.livres += 1;
        if let Some((_, p)) = self.panne.take_if(|p| p.0 == self.livres) { self.panne(p, (i, j)); return true; }
        match self.fils.get_mut(&(i, j)).and_then(VecDeque::pop_front) {
            Some((_, Some(p))) => { let ms = self.ms; let l = self.s(j).recevoir(jid(i), p, ms); self.faire(j, l); }
            _ => self.couper(i, j),
        }
        true
    }

    pub fn vider(&mut self) {
        for _ in 0..200_000 { if !self.livrer_un() { return; } }
        panic!("les messages tournent en rond{}", self.decrire());
    }

    pub fn battre(&mut self) {
        for i in 0..self.joueurs.len() {
            let ms = self.ms;
            if let Some(s) = &mut self.joueurs[i] { let l = s.battre(ms); self.faire(i, l); }
        }
    }

    /// Le temps passe, dix battements par seconde.
    pub fn avancer(&mut self, duree: u64) {
        self.vider();
        for _ in 0..duree / 100 { self.ms += 100; self.battre(); self.vider(); }
    }

    pub fn ceder(&mut self, i: usize, a: Option<usize>) {
        let ms = self.ms;
        let mut l = self.s(i).ceder(a.map(jid), ms);
        if a == Some(i) { l.extend(self.s(i).battre(ms)); }
        self.faire(i, l);
    }
    pub fn quitter(&mut self, i: usize) { let ms = self.ms; let l = self.s(i).quitter(ms); self.faire(i, l); }

    pub fn prendre(&mut self, i: usize, n: u64) -> Id { self.demander(i, json!({"k": "prendre", "n": n})) }
    pub fn demander(&mut self, i: usize, quoi: Value) -> Id {
        let ms = self.ms;
        let (id, l) = self.s(i).demander("objets", quoi, ms);
        self.faire(i, l);
        id
    }

    pub fn total(&mut self, i: usize) -> u64 { self.s(i).registre().module("bourse").unwrap().instantane()[0].as_u64().unwrap() }
    /// Chaque objet paye une fois, jamais deux.
    pub fn compte_juste(&mut self, i: usize) {
        let b = self.s(i).registre().module("bourse").unwrap().instantane();
        let o = self.objets(i);
        assert_eq!((b[0].as_u64().unwrap(), b[2].as_u64().unwrap()), (10 * o.len() as u64, 0), "{b} {o:?}");
    }
    pub fn objets(&mut self, i: usize) -> BTreeSet<u64> { serde_json::from_value(self.s(i).registre().module("objets").unwrap().instantane()).unwrap() }
    pub fn enregistre(&self, i: usize, motif: &str) -> usize {
        self.vu[i].iter().filter(|x| matches!(x, Sortie::Enregistrer { motif: m, .. } if m == motif)).count()
    }

    /// Ou en est chacun, pour comprendre un echec.
    pub fn decrire(&mut self) -> String {
        let mut t = self.trace.clone();
        for i in 0..self.joueurs.len() {
            if self.joueurs[i].is_none() { t += &format!("\n  {i} : mort"); continue; }
            let codes: Vec<_> = self.vu[i].iter().filter_map(|x| match x { Sortie::Annonce { code, .. } if !code.starts_with("joueur") => Some(code.clone()), _ => None }).collect();
            let s = self.s(i);
            let l: Vec<_> = s.participants().iter().map(|p| format!("{}@{}{}", rang(&p.id), p.place, if p.present { "" } else { " absent" })).collect();
            t += &format!("\n  {i} : hote {}, {:x}/{}, [{}], {:?}", rang(&s.hote()), s.registre().epoque() >> 32, s.registre().seq(), l.join(", "), &codes[codes.len().saturating_sub(14)..]);
            let (ms, clair) = (self.ms, self.s(i).releve_en_clair());
            t += &format!("\n      {ms} ms : {clair}");
        }
        t
    }

    /// Meme etat, meme liste, meme hote.
    pub fn d_accord(&mut self, l: &[usize]) {
        let (e, h, p) = { let s = self.s(l[0]); (s.registre().empreinte(), s.hote(), s.participants().to_vec()) };
        for &i in l {
            let s = self.s(i);
            if (s.registre().empreinte(), s.hote(), s.participants()) != (e, h, &p[..]) { panic!("le joueur {i} ne suit pas : {}", self.decrire()); }
            self.compte_juste(i);
        }
    }

    pub fn reponses(&self, i: usize, id: Id) -> Vec<&Reponse> {
        self.vu[i].iter().filter_map(|x| match x {
            Sortie::Reponse(r) if matches!(r, Reponse::Accepte { id: k, .. } | Reponse::DejaFait { id: k, .. } | Reponse::Refuse { id: k, .. } if *k == id) => Some(r),
            _ => None,
        }).collect()
    }
    pub fn acceptee(&self, i: usize, id: Id) -> bool { self.reponses(i, id).iter().any(|r| !matches!(r, Reponse::Refuse { .. })) }
    pub fn refusee(&self, i: usize, id: Id) -> Option<String> {
        self.reponses(i, id).iter().find_map(|r| match r { Reponse::Refuse { refus, .. } => Some(refus.code.clone()), _ => None })
    }
    pub fn annonces(&self, i: usize, code: &str) -> Vec<&str> {
        self.vu[i].iter().filter_map(|x| match x { Sortie::Annonce { code: c, texte } if c == code => Some(texte.as_str()), _ => None }).collect()
    }
    pub fn demandes(&self, i: usize) -> usize { self.vu[i].iter().filter(|x| matches!(x, Sortie::Demande { .. })).count() }
    pub fn messages(&self, i: usize) -> Vec<(usize, bool, &str)> {
        self.vu[i].iter().filter_map(|x| match x { Sortie::Message { de, groupe, texte } => Some((rang(de), *groupe, texte.as_str())), _ => None }).collect()
    }
}
