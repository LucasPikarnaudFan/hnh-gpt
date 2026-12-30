// SPDX-License-Identifier: GPL-3.0-or-later
//! Une partie de 2 a 4 joueurs : les noeuds, le reseau, l'horloge, et les regles qui ne plient jamais.
use crate::modules::{CINE_MAX_MS, SOMME, modules};
use crate::noeud::{Fabrique, Noeud, Sortie};
use crate::reseau::{Profil, Reseau};
use hnh_contrat::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Le battement des sessions (10 par seconde).
pub const PAS_MS: u64 = 100;

/// Les modules du PC du joueur `i`.
pub type Modules = Rc<dyn Fn(usize) -> Vec<Box<dyn Module>>>;

pub fn id(i: usize) -> JoueurId {
    JoueurId([i as u8 + 1; 32])
}

pub fn exigences() -> Exigences {
    Exigences { jeu: "jeu-1".into(), hnh: "hnh-1".into(), protocole: PROTOCOLE, api_mods: API_MODS, mods: Vec::new() }
}

pub fn entree(x: &Exigences) -> Entree {
    Entree {
        nom: "ami".into(),
        protocole: x.protocole,
        jeu: x.jeu.clone(),
        hnh: x.hnh.clone(),
        mods: x.mods.iter().map(|m| ModPret { id: m.id.clone(), version: m.version, empreinte: m.empreinte }).collect(),
    }
}

fn fiche(x: Exigences, places: u8) -> FicheSession {
    FicheSession { session: Id([7; 16]), nom: "essai".into(), hote: "hote".into(), genre: Genre::Invitation, places, presents: 1, regles: Regles::default(), campagne: None, exigences: x }
}

#[derive(Default)]
pub struct Joueur {
    pub noeud: Option<Box<dyn Noeud>>,
    /// Le dernier point ecrit sur ce PC (chez un invite : la copie de la campagne, imitee).
    pub disque: Option<Instantane>,
    pub enregistrements: u64,
    /// Recompenses vues depuis le dernier etat entier.
    cles: BTreeSet<String>,
    /// Intentions sans reponse, avec leur heure.
    pub attentes: BTreeMap<Id, u64>,
    pub refus: Vec<String>,
    /// La porte s'est fermee devant lui.
    pub ferme: Option<String>,
    pub calcul: Duration,
    /// La session a dit « pause » et pas encore « reprise ».
    pub en_pause: bool,
    /// Les dernieres annonces de la session, pour expliquer une faute.
    pub annonces: Vec<String>,
}

pub struct Partie<'f> {
    fabrique: &'f dyn Fabrique,
    pub ms: u64,
    pub joueurs: Vec<Joueur>,
    pub reseau: Reseau,
    hotes: BTreeMap<u64, usize>,
    /// Liaisons que la session demande de couper, une fois parti ce qui precede.
    a_fermer: Vec<(u64, usize, usize)>,
    /// Coupures voulues par le scenario : rien ne les refait seul.
    pannes: BTreeSet<(usize, usize)>,
    pub fautes: Vec<String>,
    /// De la demande d'un invite a la reponse.
    pub delais: Vec<u64>,
    pub disque_plein: bool,
    exigences: Exigences,
    graine: u64,
    modules: Modules,
}

fn etat(n: &dyn Noeud, module: &str) -> Value {
    n.registre().module(module).map_or(Value::Null, |m| m.instantane())
}

/// Les cles deja payees, « module/cle » : la bourse d'essai ou la campagne.
fn payees(reg: &Registre) -> BTreeSet<String> {
    let lire = |m: &str| reg.module(m).map_or(Value::Null, |m| m.instantane());
    let mut c: BTreeSet<String> = cles(&lire("bourse")).into_iter().map(|c| format!("quete/{c}")).collect();
    c.extend(lire("campagne")["payees"].as_object().into_iter().flatten().map(|(k, _)| k.clone()));
    c
}

fn cles(bourse: &Value) -> BTreeSet<String> {
    bourse["cles"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_owned)).collect()
}

impl<'f> Partie<'f> {
    /// Le joueur 0 heberge, les autres rejoignent ; trois secondes passent.
    pub fn nouvelle(fabrique: &'f dyn Fabrique, n: usize, profil: Profil, graine: u64) -> Self {
        Self::avec(fabrique, n, profil, graine, exigences())
    }

    pub fn avec(fabrique: &'f dyn Fabrique, n: usize, profil: Profil, graine: u64, x: Exigences) -> Self {
        Self::complete(fabrique, n, profil, graine, x, Rc::new(|_| modules()), None)
    }

    /// Avec d'autres modules ; `genese` : l'etat avec lequel l'hote ouvre la partie.
    pub fn complete(fabrique: &'f dyn Fabrique, n: usize, profil: Profil, graine: u64, x: Exigences, mods: Modules, genese: Option<Instantane>) -> Self {
        let mut p = Self {
            fabrique,
            ms: 0,
            joueurs: (0..n).map(|_| Joueur::default()).collect(),
            reseau: Reseau::nouveau(n, profil, graine),
            hotes: BTreeMap::new(),
            a_fermer: Vec::new(),
            pannes: BTreeSet::new(),
            fautes: Vec::new(),
            delais: Vec::new(),
            disque_plein: false,
            exigences: x,
            graine,
            modules: mods,
        };
        let mut reg = p.registre(0);
        if let Some(g) = genese
            && let Err(r) = reg.restaurer(&g)
        {
            p.fautes.push(format!("genese : {r}"));
        }
        p.heberger(0, reg);
        for i in 1..n {
            p.rejoindre(i, 0, entree(&p.exigences.clone()));
        }
        p.avancer(3000);
        p
    }

    fn registre(&self, i: usize) -> Registre {
        Registre::nouveau((self.modules)(i))
    }

    fn heberger(&mut self, i: usize, reg: Registre) {
        match self.fabrique.heberger(id(i), "hote", fiche(self.exigences.clone(), self.joueurs.len().max(4) as u8), reg, self.ms) {
            Ok(n) => self.joueurs[i].noeud = Some(n),
            Err(r) => self.fautes.push(format!("heberger : {r}")),
        }
    }

    pub fn rejoindre(&mut self, i: usize, hote: usize, e: Entree) {
        let (n, s) = self.fabrique.rejoindre(id(i), e, id(hote), self.registre(i), self.ms);
        let j = &mut self.joueurs[i];
        (j.noeud, j.ferme) = (Some(n), None);
        j.cles.clear();
        j.attentes.clear();
        self.traiter(i, s);
        for b in 0..self.joueurs.len() {
            if b != i && self.joueurs[b].noeud.is_some() {
                self.lier(i, b);
            }
        }
    }

    fn appel(&mut self, i: usize, f: impl FnOnce(&mut dyn Noeud, u64) -> Vec<Sortie>) {
        let ms = self.ms;
        let j = &mut self.joueurs[i];
        let Some(n) = j.noeud.as_mut() else { return };
        let t = Instant::now();
        let s = f(n.as_mut(), ms);
        j.calcul += t.elapsed();
        self.traiter(i, s);
    }

    fn traiter(&mut self, i: usize, sorties: Vec<Sortie>) {
        for s in sorties {
            match s {
                Sortie::Envoyer { vers, paquet } => {
                    let v = vers.0[0] as usize - 1;
                    if v < self.joueurs.len() && vers == id(v) {
                        let o = serde_json::to_vec(&paquet).expect("un paquet s'ecrit");
                        self.reseau.envoyer(i, v, o, self.ms);
                    }
                }
                Sortie::Applique(f) => {
                    let hote = self.joueurs[i].noeud.as_ref().is_some_and(|n| n.hote() == id(i));
                    for (_, e) in f.effets().unwrap_or_default() {
                        if let Some(c) = e["cle"].as_str()
                            && !self.joueurs[i].cles.insert(format!("{}/{c}", f.module))
                        {
                            self.fautes.push(format!("joueur {i} : recompense {c} en double"));
                        }
                    }
                    if !hote && f.enregistrer().is_some() {
                        let copie = self.joueurs[i].noeud.as_ref().map(|n| n.registre().instantane());
                        self.joueurs[i].disque = copie;
                    }
                }
                Sortie::EtatNeuf => {
                    let j = &mut self.joueurs[i];
                    if let Some(n) = j.noeud.as_ref() {
                        j.cles = payees(n.registre());
                        j.en_pause = false;
                    }
                }
                Sortie::Reponse(r) => {
                    let (rid, refus) = match r {
                        Reponse::Accepte { id, .. } | Reponse::DejaFait { id, .. } => (id, None),
                        Reponse::Refuse { id, refus } => (id, Some(refus.code)),
                    };
                    let hote = self.joueurs[i].noeud.as_ref().is_some_and(|n| n.hote() == id(i));
                    let j = &mut self.joueurs[i];
                    if let Some(t) = j.attentes.remove(&rid)
                        && !hote
                    {
                        self.delais.push(self.ms - t);
                    }
                    j.refus.extend(refus);
                }
                Sortie::Enregistrer { etat, .. } => {
                    if !self.disque_plein {
                        self.joueurs[i].disque = Some(*etat);
                        self.joueurs[i].enregistrements += 1;
                    }
                }
                Sortie::Demande { de, .. } => self.appel(i, |n, ms| n.repondre_a(de, true, Role::Membre, ms)),
                Sortie::Annonce { code, .. } => {
                    let a = &mut self.joueurs[i].annonces;
                    a.push(format!("{code}@{}", self.ms));
                    if a.len() > 6 {
                        a.remove(0);
                    }
                    match code.as_str() {
                        "pause" => self.joueurs[i].en_pause = true,
                        "pause.fin" => self.joueurs[i].en_pause = false,
                        _ => {}
                    }
                    if code.contains("enregistre") && self.joueurs[i].disque.is_none() {
                        self.fautes.push(format!("joueur {i} : « {code} » sans rien sur le disque"));
                    }
                }
                Sortie::Fermer { vers, .. } => {
                    let v = vers.0[0] as usize - 1;
                    if v < self.joueurs.len() {
                        let quand = self.reseau.dernier(i, v).max(self.ms);
                        self.a_fermer.push((quand, i, v));
                    }
                }
                Sortie::Message { .. } => {}
            }
        }
    }

    pub fn demander(&mut self, i: usize, module: &str, quoi: Value) {
        let ms = self.ms;
        let j = &mut self.joueurs[i];
        let Some(n) = j.noeud.as_mut() else { return };
        let t = Instant::now();
        let (rid, s) = n.demander(module, quoi, ms);
        j.calcul += t.elapsed();
        j.attentes.insert(rid, ms);
        self.traiter(i, s);
    }

    pub fn lier(&mut self, a: usize, b: usize) {
        self.pannes.remove(&(a.min(b), a.max(b)));
        self.relier(a, b);
    }

    fn relier(&mut self, a: usize, b: usize) {
        if self.joueurs[a].noeud.is_none() || self.joueurs[b].noeud.is_none() {
            return;
        }
        if self.reseau.retablir(a, b, self.ms) {
            self.appel(a, |n, ms| n.relie(id(b), ms));
            self.appel(b, |n, ms| n.relie(id(a), ms));
        }
    }

    fn delier(&mut self, a: usize, b: usize) {
        self.appel(a, |n, ms| n.delie(id(b), ms));
        self.appel(b, |n, ms| n.delie(id(a), ms));
    }

    /// Coupure nette, vue des deux cotes.
    pub fn couper(&mut self, a: usize, b: usize) {
        self.pannes.insert((a.min(b), a.max(b)));
        self.rompre(a, b);
    }

    fn rompre(&mut self, a: usize, b: usize) {
        if self.reseau.couper(a, b) {
            self.delier(a, b);
        }
    }

    /// Coupure d'un seul cote : de `a` vers `b` plus rien ne passe.
    pub fn boucher(&mut self, a: usize, b: usize) {
        self.pannes.insert((a.min(b), a.max(b)));
        self.reseau.boucher(a, b, self.ms);
    }

    fn disparaitre(&mut self, i: usize) {
        self.joueurs[i].noeud = None;
        self.joueurs[i].attentes.clear();
        for b in 0..self.joueurs.len() {
            self.rompre(i, b);
        }
    }

    /// Le PC s'eteint sans rien dire.
    pub fn tomber(&mut self, i: usize) {
        self.disparaitre(i);
    }

    /// Depart volontaire.
    pub fn partir(&mut self, i: usize) {
        self.appel(i, |n, ms| n.quitter(ms));
        self.avancer(2000);
        self.disparaitre(i);
    }

    /// Le geste du joueur quand la partie est en pause sans retour : « continuer de mon cote ».
    pub fn reprendre_ici(&mut self, i: usize) {
        self.appel(i, |n, ms| n.ceder(Some(id(i)), ms));
    }

    pub fn ceder(&mut self, a: usize) {
        let h = self.hote();
        self.appel(h, |n, ms| n.ceder(Some(id(a)), ms));
    }

    /// L'hote, s'il y en a un.
    pub fn hote_present(&self) -> Option<usize> {
        self.hotes_presents().first().copied()
    }

    /// Le premier joueur qui se sait hote.
    pub fn hote(&self) -> usize {
        self.hotes_presents().first().copied().unwrap_or(0)
    }

    fn hotes_presents(&self) -> Vec<usize> {
        (0..self.joueurs.len()).filter(|&i| self.joueurs[i].noeud.as_ref().is_some_and(|n| n.hote() == id(i))).collect()
    }

    /// Le lendemain : tout est eteint, `h` rouvre la partie depuis son disque, les autres presents le rejoignent.
    pub fn reprendre(&mut self, h: usize, autres: &[usize]) {
        for j in &mut self.joueurs {
            j.noeud = None;
            j.attentes.clear();
            j.cles.clear();
        }
        self.hotes.clear();
        self.a_fermer.clear();
        self.pannes.clear();
        self.reseau = Reseau::nouveau(self.joueurs.len(), self.reseau.profil, self.graine ^ self.ms);
        let mut reg = self.registre(h);
        if let Some(d) = &self.joueurs[h].disque
            && let Err(r) = reg.restaurer(d)
        {
            self.fautes.push(format!("reprise : {r}"));
        }
        self.joueurs[h].cles = payees(&reg);
        self.heberger(h, reg);
        for &a in autres {
            self.rejoindre(a, h, entree(&self.exigences.clone()));
        }
        self.avancer(3000);
    }

    /// Comme le transport : toutes les secondes, on refait les liaisons entre joueurs qui se connaissent.
    fn refaire(&mut self) {
        let n = self.joueurs.len();
        for a in 0..n {
            for b in a + 1..n {
                let connait = |x: usize, y: usize| self.joueurs[x].noeud.as_ref().is_some_and(|s| s.hote() == id(y) || s.participants().iter().any(|p| p.id == id(y)));
                let libre = self.joueurs[a].ferme.is_none() && self.joueurs[b].ferme.is_none();
                if libre && !self.reseau.liee(a, b) && !self.pannes.contains(&(a, b)) && (connait(a, b) || connait(b, a)) {
                    self.relier(a, b);
                }
            }
        }
    }

    pub fn avancer(&mut self, duree: u64) {
        let fin = self.ms + duree;
        while self.ms < fin {
            let t = ((self.ms / PAS_MS + 1) * PAS_MS).min(fin);
            while let Some(c) = self.reseau.suivant(t) {
                self.ms = self.ms.max(c.quand);
                let Ok(p) = serde_json::from_slice::<Paquet>(&c.octets) else {
                    self.fautes.push("paquet illisible".into());
                    continue;
                };
                if let Paquet::Ferme(r) = &p {
                    self.joueurs[c.vers].ferme = Some(r.code.clone());
                }
                self.appel(c.vers, |n, ms| n.recevoir(id(c.de), p, ms));
            }
            self.ms = t;
            for (a, b) in self.reseau.mortes(t) {
                self.delier(a, b);
            }
            for (_, a, b) in self.a_fermer.iter().copied().filter(|f| f.0 <= t).collect::<Vec<_>>() {
                self.rompre(a, b);
            }
            self.a_fermer.retain(|f| f.0 > t);
            if t % 1000 == 0 {
                self.refaire();
            }
            if t % PAS_MS == 0 {
                for i in 0..self.joueurs.len() {
                    self.appel(i, |n, ms| n.battre(ms));
                }
            }
            self.surveiller();
        }
    }

    /// Jamais deux hotes de la meme epoque.
    fn surveiller(&mut self) {
        for i in self.hotes_presents() {
            let Some(e) = self.joueurs[i].noeud.as_ref().map(|n| n.registre().epoque()) else { continue };
            let premier = *self.hotes.entry(e).or_insert(i);
            if premier != i {
                let f = format!("deux hotes pour l'epoque {e} : {premier} et {i}");
                if !self.fautes.contains(&f) {
                    self.fautes.push(f);
                }
            }
        }
    }

    pub fn etat(&self, i: usize, module: &str) -> Value {
        self.joueurs[i].noeud.as_ref().map_or(Value::Null, |n| etat(n.as_ref(), module))
    }

    pub fn empreinte(&self, i: usize) -> Option<Empreinte> {
        self.joueurs[i].noeud.as_ref().map(|n| n.registre().empreinte())
    }

    /// Le reseau revient pour de bon, une minute passe, puis les regles sont verifiees. Rend toutes les fautes de la partie.
    pub fn verifier(&mut self) -> Vec<String> {
        for a in 0..self.joueurs.len() {
            for b in a + 1..self.joueurs.len() {
                self.lier(a, b);
            }
        }
        self.avancer(60_000);
        // Une partie en pause (moins de la moitie presente) attend un geste d'un joueur : on le fait.
        let hotes = self.hotes_presents();
        if hotes.first().is_none_or(|&h| self.joueurs[h].en_pause) {
            let qui = hotes.first().copied().or_else(|| (0..self.joueurs.len()).find(|&i| self.joueurs[i].noeud.is_some() && self.joueurs[i].ferme.is_none()));
            if let Some(i) = qui {
                self.reprendre_ici(i);
                self.avancer(20_000);
                // La session ne melange pas deux versions : les autres rejoignent celle-ci, comme le ferait le joueur.
                for k in 0..self.joueurs.len() {
                    if k != i && self.joueurs[k].noeud.as_ref().is_some_and(|n| n.hote() != id(i)) {
                        self.tomber(k);
                        let e = entree(&self.exigences.clone());
                        self.rejoindre(k, i, e);
                    }
                }
                self.avancer(40_000);
            }
        }
        let mut f = self.fautes.clone();
        let la: Vec<usize> = (0..self.joueurs.len()).filter(|&i| self.joueurs[i].noeud.is_some() && self.joueurs[i].ferme.is_none()).collect();
        let hotes = self.hotes_presents();
        // Un nouveau venu jamais admis n'a pas la partie : sans hote, il ne peut ni la tenir ni avoir de reponse.
        let la: Vec<usize> = la.into_iter().filter(|&i| !hotes.is_empty() || self.joueurs[i].noeud.as_ref().is_some_and(|n| n.registre().epoque() != 0)).collect();
        if !la.is_empty() && hotes.len() != 1 {
            f.push(format!("a la fin, hotes : {hotes:?}"));
        }
        for &i in &la {
            if let Some(&h) = hotes.first()
                && self.empreinte(i) != self.empreinte(h)
            {
                let dit = |k: usize| self.joueurs[k].noeud.as_ref().map(|n| format!("joueur {k} epoque {:x} seq {} suit {} {:?}", n.registre().epoque(), n.registre().seq(), n.hote().0[0] - 1, self.joueurs[k].annonces));
                f.push(format!("joueur {i} : etat different de l'hote ; {:?} / {:?}", dit(i), dit(h)));
            }
            let b = self.etat(i, "bourse");
            if !b.is_null() && (b["doubles"] != 0 || b["argent"].as_u64() != Some(SOMME * cles(&b).len() as u64)) {
                f.push(format!("joueur {i} : bourse fausse {b}"));
            }
            if let Some(debut) = self.etat(i, "quete")["cine"].as_u64()
                && self.ms - debut > CINE_MAX_MS + 10_000
            {
                f.push(format!("joueur {i} : cinematique sans fin"));
            }
            if !self.joueurs[i].attentes.is_empty() {
                f.push(format!("joueur {i} : {} demandes sans reponse", self.joueurs[i].attentes.len()));
            }
        }
        for (i, j) in self.joueurs.iter().enumerate() {
            if let Some(d) = &j.disque
                && let Err(r) = self.registre(i).restaurer(d)
            {
                f.push(format!("joueur {i} : point illisible : {r}"));
            }
        }
        f
    }
}
