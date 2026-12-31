// SPDX-License-Identifier: GPL-3.0-or-later
//! Toute la chaine sur 127.0.0.1 : l'ordre du launcher, la vraie session, et les lignes que le jeu ecrit et lit.

use hnh_campagne::{Campagne, Coffre};
use hnh_contrat::{
    Combat, Chemin, Contexte, Empreinte, Exigences, Faire, Fait, Genre, ModPret, Module, Ordre, PROTOCOLE, Participant, Refus, Registre, Regles, Version, lire_ligne,
};
use hnh_online::api::*;
use hnh_online::identite::joueur;
use hnh_online::modules::{Assemblage, Permis, assembler};
use hnh_online::ordre::maintenant;
use hnh_online::reseau::salon::{Route, fiche_avec};
use hnh_online::reseau::{Partie, Reglages};
use hnh_online::seance::executer;
use hnh_online::statut::Statut;
use hnh_social::{Amis, Catalogue, ModuleSocial};
use iroh::SecretKey;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[path = "seance/releve.rs"]
mod releve;

const LOCAL: Reglages = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };

/// Des jetons uniques : le premier qui demande l'a.
#[derive(Default)]
struct Jetons(BTreeSet<u64>);

impl Module for Jetons {
    fn nom(&self) -> &str {
        "jetons"
    }
    fn version(&self) -> u32 {
        1
    }
    fn juger(&self, _: &Contexte, _: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        let n = quoi["n"].as_u64().ok_or_else(|| Refus::nouveau("jeton.faux", "Quel jeton ?"))?;
        if self.0.contains(&n) { Err(Refus::nouveau("jeton.pris", "Déjà pris.")) } else { Ok(vec![json!({"k": "pris", "n": n})]) }
    }
    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        self.0.insert(f.quoi["n"].as_u64().unwrap_or(0));
        Ok(())
    }
    fn instantane(&self) -> Value {
        json!(self.0)
    }
    fn montrer(&self) -> Vec<Value> {
        self.0.iter().map(|n| json!({"k": "pris", "n": n})).collect()
    }
    fn restaurer(&mut self, _: u32, etat: &Value) -> Result<(), Refus> {
        self.0 = if etat.is_null() { BTreeSet::new() } else { serde_json::from_value(etat.clone()).map_err(|_| Refus::nouveau("etat.faux", "Jetons illisibles."))? };
        Ok(())
    }
}

fn ordre(faire: Faire, code: Option<String>) -> Ordre {
    let exigences = Exigences { jeu: "1".into(), hnh: "1".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
    Ordre {
        v: 1,
        faire,
        nom: "Soirée".into(),
        genre: Genre::Invitation,
        places: 4,
        // Celles de l'invite ne comptent pas : il doit lire celles de l'hote.
        regles: if faire == Faire::Creer { Regles { combat: Combat::TirAllie, passif_permis: true } } else { Regles::default() },
        campagne: None,
        code,
        profil: "Sans mods".into(),
        exigences,
        chemin: Chemin::CePc,
        relais: None,
        accord: false,
        cree_a: maintenant(),
        reprise: false,
    }
}

/// Un PC : sa partie, et toutes les lignes que son jeu a lues.
struct Pc {
    p: Arc<Partie>,
    lues: Mutex<Vec<String>>,
}

impl Pc {
    fn nouveau(o: Ordre, nom: &str, cle: &SecretKey) -> Self {
        Self::chez(None, o, nom, cle)
    }
    fn chez(racine: Option<&Path>, o: Ordre, nom: &str, cle: &SecretKey) -> Self {
        Self::avec(racine, o, nom, cle, Vec::new(), Permis::default())
    }
    fn avec(racine: Option<&Path>, o: Ordre, nom: &str, cle: &SecretKey, mods: Vec<ModPret>, permis: Permis) -> Self {
        let registre = Registre::nouveau(vec![Box::new(Jetons::default()), Box::new(ModuleSocial::nouveau(false, Catalogue::default()))]);
        let a = Assemblage { racine: racine.map(Path::to_path_buf), nom: nom.into(), registre, mods, permis, ..Assemblage::default() };
        Self { p: executer(o, cle.clone(), a, LOCAL).unwrap(), lues: Mutex::default() }
    }
    fn hote() -> Self {
        Self::hote_de(Genre::Invitation, None)
    }
    fn hote_de(genre: Genre, racine: Option<&Path>) -> Self {
        let h = Self::chez(racine, Ordre { genre, ..ordre(Faire::Creer, None) }, "A", &SecretKey::generate());
        h.recoit("invitation\tprete", "numero=1");
        h
    }
    fn invite(code: String, nom: &str, cle: &SecretKey) -> Self {
        Self::nouveau(ordre(Faire::Rejoindre, Some(code)), nom, cle)
    }
    fn demande(&self, ligne: &str) {
        let (module, quoi) = lire_ligne(ligne).unwrap();
        assert!(self.p.demander(module, quoi));
    }
    fn lire(&self) {
        let mut l = self.lues.lock().unwrap();
        while let Some(x) = self.p.ligne(|l| (true, l.to_owned())) {
            l.push(x);
        }
    }
    fn oublier(&self) {
        self.lire();
        self.lues.lock().unwrap().clear();
    }
    fn a_lu(&self, debut: &str, dedans: &str) -> Option<String> {
        self.lire();
        self.lues.lock().unwrap().iter().find(|l| l.starts_with(debut) && l.contains(dedans)).cloned()
    }
    /// Attend une ligne qui commence ainsi et contient cela, et la rend. Les cles n'ont pas d'ordre promis.
    fn recoit(&self, debut: &str, dedans: &str) -> String {
        let t = Instant::now();
        loop {
            if let Some(l) = self.a_lu(debut, dedans) {
                return l;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "attendu en vain : {debut} {dedans}\nlu : {:#?}\n{:?}", self.lues.lock().unwrap(), self.p.statut());
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    fn attendre(&self, quoi: &str, f: impl FnMut(&Partie) -> bool) {
        self.patienter(10, quoi, f);
    }
    fn patienter(&self, secondes: u64, quoi: &str, mut f: impl FnMut(&Partie) -> bool) {
        let t = Instant::now();
        while !f(&self.p) {
            if t.elapsed() > Duration::from_secs(secondes) {
                self.lire();
                panic!("attendu en vain : {quoi} ; {:?}\nlu : {:#?}", self.p.statut(), self.lues.lock().unwrap());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    /// Dit oui au premier qui frappe.
    fn laisse_entrer(&self) {
        let l = self.recoit("entree\tdemande", "");
        let id = lire_ligne(&l).unwrap().1["id"].as_str().unwrap().to_owned();
        self.demande(&format!("entree\toui\tid=\"{id}\trole=\"membre"));
        self.oublier();
    }
}

/// Un etat toutes les 30 ms, `secondes` durant.
fn marcher(de: &Pc, jeu: Instant, x: f32, secondes: u64) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secondes) {
        let e = HnhEtat { temps_ms: jeu.elapsed().as_millis() as u32, drapeaux: 1, pos: [x, 0.0, 10.0], sante: 1000, siege: -1, ..HnhEtat::default() };
        let _ = de.p.poser_etat(&e);
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn les_droits_se_disent_et_les_mods_des_autres_restent_dehors() {
    let h = Pc::avec(None, ordre(Faire::Creer, None), "A", &SecretKey::generate(), Vec::new(), Permis(|_| true));
    h.recoit("invitation\tprete", "numero=1");
    h.recoit("droits\tmoi", "mods=true");
    assert_eq!(h.p.phase(), HOTE);
    h.oublier();
    // Il annonce un mod que la partie ne demande pas : la porte dit non, avant meme que l'hote soit derange.
    let a_lui = ModPret { id: "hnh.triche".into(), version: Version(1, 0, 0), empreinte: Empreinte([3; 32]) };
    let c = Pc::avec(None, ordre(Faire::Rejoindre, Some(h.p.code())), "C", &SecretKey::generate(), vec![a_lui], Permis::default());
    c.attendre("dehors", |p| format!("{:?}", p.statut()).contains("Tes mods sont coupés"));
    assert!(h.a_lu("entree\tdemande", "").is_none());

    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    h.laisse_entrer();
    b.recoit("etat\tneuf", "");
    b.recoit("joueur\tla", "nom=\"A");
    let lues = b.lues.lock().unwrap().clone();
    let neuf = lues.iter().rposition(|l| l == "etat\tneuf").unwrap();
    assert!(lues[..neuf].contains(&"droits\tmoi\tmods=false".to_owned()) && lues[neuf..].contains(&"droits\tmoi\tmods=false".to_owned()), "{lues:#?}");
    // Le demander ne le donne pas.
    b.oublier();
    b.demande("droits\tmoi\tmods=true");
    b.recoit("refus", "");
    assert!(b.a_lu("droits", "mods=true").is_none() && h.a_lu("droits", "mods=false").is_none());
}

/// Une teleportation : l'hote, donc les missions et les autres joueurs, le voit encore la ou il etait.
#[test]
fn l_hote_ne_croit_pas_une_teleportation() {
    // Une identité autorisée, une fois invitée, reste soumise à la même validation du déplacement.
    for permis in [Permis::default(), Permis(|_| true)] {
        let h = Pc::avec(None, ordre(Faire::Creer, None), "A", &SecretKey::generate(), Vec::new(), permis);
        h.recoit("invitation\tprete", "numero=1");
        let b = Pc::avec(None, ordre(Faire::Rejoindre, Some(h.p.code())), "B", &SecretKey::generate(), vec![], permis);
        h.laisse_entrer();
        b.attendre("dedans", |p| p.phase() == DEDANS);
        let jeu = Instant::now();
        marcher(&b, jeu, 5.0, 2);
        assert!(h.p.ou_est(1).is_some_and(|e| (e.pos[0] - 5.0).abs() < 1.0));
        marcher(&b, jeu, 5_000.0, 2);
        assert_eq!(h.p.ou_est(1).map(|e| e.pos[0] > 1_000.0), Some(false));
        assert!(b.a_lu("droits\tmoi", "mods=true").is_none());
    }
}

#[test]
fn frapper_entrer_demander() {
    let h = Pc::hote();
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    h.recoit("entree\tdemande", "nom=\"B");
    let regles = |pc: &Pc| assert_eq!(pc.recoit("regles\t", ""), "regles\t{\"combat\":\"tir_allie\",\"passif_permis\":true}");
    regles(&h);
    b.attendre("la patience", |p| p.statut() == Statut::Attend);
    assert_eq!((b.p.phase(), h.p.presents()), (REJOINT, 1), "tant que l'hote n'a pas dit oui");
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS && p.presents() == 0b11);
    b.recoit("etat\tneuf", "");
    regles(&b);
    let la = b.recoit("joueur\tla", "nom=\"A");
    assert_eq!(b.p.place(), 1);
    assert!(la.contains("place=0") && la.contains(&format!("id=\"{}", h.p.moi())), "{la}");
    // Une demande de l'invite : le meme fait chez les deux.
    b.demande("jetons\tprendre\tn=3");
    for pc in [&h, &b] {
        pc.recoit("jetons\tpris", "n=3");
    }
    // Le meme jeton, demande par l'hote : non, et l'invite n'en sait rien.
    b.oublier();
    h.demande("jetons\tprendre\tn=3");
    h.recoit("refus\tjeton.pris", "texte=\"Déjà pris.");
    h.demande("jetons\tprendre\tn=4");
    b.recoit("jetons\tpris", "n=4");
    assert!(b.a_lu("refus", "").is_none());
    // Le chat, avec le nom que l'hote connait.
    b.demande("chat\tdire\ttexte=\"Salut !\tgroupe=false");
    let dit = h.recoit("chat\tdit", "texte=\"Salut !");
    assert!(dit.contains("nom=\"B") && dit.contains("place=1"), "{dit}");
    // Ce qui n'existe pas se dit, sans rien casser.
    b.demande("joueur\tdanser");
    b.recoit("refus\tligne.inconnue", "");
    b.demande("joueur\tsortir\tplace=0");
    b.recoit("refus\thote.seul", "");
    b.p.quitter();
    h.recoit("joueur\tparti", "place=1");
    h.attendre("sa place", |p| p.presents() == 1);
}

#[test]
fn non_sortir_et_bloquer() {
    let h = Pc::hote();
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    let l = h.recoit("entree\tdemande", "");
    let id = lire_ligne(&l).unwrap().1["id"].as_str().unwrap().to_owned();
    h.demande(&format!("entree\tnon\tid=\"{id}"));
    b.attendre("le non", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("pas accepté")));
    h.oublier();
    let cle = SecretKey::generate();
    let c = Pc::invite(h.p.code(), "C", &cle);
    h.laisse_entrer();
    c.attendre("dedans", |p| p.phase() == DEDANS);
    h.demande("joueur\tsortir\tplace=1\ttexte=\"trop de bruit");
    c.attendre("dehors", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("trop de bruit")));
    h.recoit("joueur\tparti", "place=1");
    h.attendre("sa place", |p| p.presents() == 1);
    let encore = Pc::invite(h.p.code(), "C", &cle);
    encore.attendre("la porte fermee", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("ne te laisse pas entrer")));
    h.demande("joueur\tbloquer\tplace=2");
    h.recoit("refus\tjoueur.absent", "");
}

/// Ouverte au code : il entre aussitot, en invite, sans deranger l'hote. Sorti, le code ne lui sert plus a rien.
#[test]
fn le_code_suffit() {
    let h = Pc::hote_de(Genre::Code, None);
    let cle = SecretKey::generate();
    let b = Pc::invite(h.p.code(), "B", &cle);
    b.attendre("dedans", |p| p.phase() == DEDANS);
    h.recoit("joueur\tla\t", "role=\"invite");
    assert!(h.a_lu("entree\tdemande", "").is_none() && b.a_lu("annonce\tentree.attente", "").is_none());
    h.demande("joueur\tsortir\tplace=1\ttexte=\"trop de bruit");
    b.attendre("dehors", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("trop de bruit")));
    let encore = Pc::invite(h.p.code(), "B", &cle);
    encore.attendre("la porte fermee", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("ne te laisse pas entrer")));
}

/// Pour les amis : ceux de sa liste frappent, et l'hote dit encore oui. Les autres ne le derangent pas.
#[test]
fn les_amis_seulement() {
    let (d, cle) = (tempfile::tempdir().unwrap(), SecretKey::generate());
    Amis::ouvrir(&d.path().join("social")).ajouter(joueur(&cle), "B").unwrap();
    let h = Pc::hote_de(Genre::Amis, Some(d.path()));
    let c = Pc::invite(h.p.code(), "C", &SecretKey::generate());
    c.attendre("refuse", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("réservée aux amis")));
    c.recoit("annonce\tamis.seulement", "");
    let b = Pc::invite(h.p.code(), "B", &cle);
    h.recoit("entree\tdemande", "nom=\"B");
    assert!(h.a_lu("entree\tdemande", "nom=\"C").is_none());
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS);
}

/// Un nom se choisit, une cle non : l'hote lit a qui il a affaire. Et qui est sorti ne revient pas sous un autre nom par le meme code.
#[test]
fn qui_frappe() {
    let (d, cle) = (tempfile::tempdir().unwrap(), SecretKey::generate());
    Amis::ouvrir(&d.path().join("social")).ajouter(joueur(&cle), "Mon ami").unwrap();
    let h = Pc::hote_de(Genre::Invitation, Some(d.path()));
    let code = h.p.code();
    let b = Pc::invite(code.clone(), "Lou", &cle);
    let l = h.recoit("entree\tdemande", "ami=\"Mon ami");
    assert!(l.contains(&format!("repere=\"{}", hnh_social::repere(&joueur(&cle)))) && l.contains("nom=\"Lou") && !l.contains("nom_d_ami"), "{l}");
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS);
    let c = Pc::invite(code.clone(), "M0n AMI", &SecretKey::generate());
    let l = h.recoit("entree\tdemande", "nom_d_ami=true");
    assert!(!l.contains("\tami="), "{l}");
    c.p.quitter();
    h.demande("joueur\tsortir\tplace=1");
    h.recoit("invitation\tfermee", "numero=1");
    h.recoit("invitation\tprete", "numero=2");
    let d = Pc::invite(code, "Un autre", &SecretKey::generate());
    d.attendre("le vieux code", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("annulée")));
    let _e = Pc::invite(h.p.code(), "Lou", &SecretKey::generate());
    h.recoit("entree\tdemande", "nom=\"Lou");
    assert!(h.a_lu("entree\tdemande", "nom=\"Lou").unwrap().contains("nom_d_ami=true"), "le nom d'un joueur sorti");
}

/// Publique : sans annuaire, c'est une invitation ; l'hote dit oui a chacun.
#[test]
fn publique_attend_le_oui() {
    let h = Pc::hote_de(Genre::Publique, None);
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    b.attendre("la patience", |p| p.statut() == Statut::Attend);
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS);
}

/// Un message de groupe ne part que vers le groupe : le troisieme PC n'en recoit rien.
#[test]
fn le_chat_du_groupe() {
    let h = Pc::hote();
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS);
    h.demande("invitation\tcreer\tminutes=5");
    let l = h.recoit("invitation\tprete", "numero=2");
    let c = Pc::invite(lire_ligne(&l).unwrap().1["code"].as_str().unwrap().into(), "C", &SecretKey::generate());
    h.laisse_entrer();
    c.attendre("dedans", |p| p.phase() == DEDANS);
    b.demande("chat\tdire\ttexte=\"Personne ?\tgroupe=true");
    b.recoit("refus\tgroupe.aucun", "");
    h.demande("social\tcreer");
    h.recoit("social\tgroupe", "g=1");
    h.demande(&format!("social\tinviter\tqui=\"{}", b.p.moi()));
    b.recoit("social\tinvite", "g=1");
    b.demande("social\taccepter\tg=1");
    for pc in [&h, &b] {
        pc.recoit("social\tentre", "g=1");
    }
    b.demande("chat\tdire\ttexte=\"Entre nous\tgroupe=true");
    let dit = h.recoit("chat\tdit", "texte=\"Entre nous");
    assert!(dit.contains("groupe=true"), "{dit}");
    h.demande("chat\tdire\ttexte=\"Moi aussi\tgroupe=true");
    b.recoit("chat\tdit", "texte=\"Moi aussi");
    h.demande("chat\tdire\ttexte=\"A tous");
    c.recoit("chat\tdit", "texte=\"A tous");
    assert!(c.a_lu("chat\tdit", "groupe=true").is_none());
}

/// Le même profil autorisé n'a de droits que lorsqu'il héberge réellement.
/// Les permissions sont locales à la séance. Cette simulation ne touche aucun profil réel.
#[test]
fn droits_uniquement_pendant_hebergement() {
    for hote_initial_permis in [true, false] {
        let local = |ok| if ok { Permis(|_| true) } else { Permis(|_| false) };
        let a = Pc::avec(None, ordre(Faire::Creer, None), "A", &SecretKey::generate(), vec![], local(hote_initial_permis));
        a.recoit("invitation\tprete", "numero=1");
        a.recoit("droits\tmoi", if hote_initial_permis { "mods=true" } else { "mods=false" });
        let b = Pc::avec(None, ordre(Faire::Rejoindre, Some(a.p.code())), "B", &SecretKey::generate(), vec![], local(!hote_initial_permis));
        a.laisse_entrer();
        b.attendre("arrivé", |p| p.phase() == DEDANS);
        b.recoit("droits\tmoi", "mods=false");
        assert!(b.a_lu("droits\tmoi", "mods=true").is_none());
        if !hote_initial_permis {
            assert!(a.a_lu("droits\tmoi", "mods=true").is_none());
        } else {
            // Le menu peut avoir écarté le premier accord reçu entre deux images.
            a.oublier();
            a.patienter(5, "rappel authentifié", |_| a.a_lu("droits\tmoi", "mods=true").is_some());
        }
        // Un retour avec le même identifiant reste une arrivée comme invité.
        b.oublier();
        b.p.couper_pour_essai(0);
        b.recoit("annonce\thote.perdu", "");
        b.attendre("retour", |p| p.phase() == DEDANS && p.place() == 1);
        b.recoit("droits\tmoi", "mods=false");
        assert!(b.a_lu("droits\tmoi", "mods=true").is_none());
        un_jeton(17, &a, &[&a, &b]);
        a.oublier();
        b.oublier();
        a.demande("hote\tceder\tplace=1");
        b.recoit("hote\tpropose", "");
        b.demande("hote\toui");
        // Personne ne change de place : être l'hôte est un rôle.
        b.attendre("relève", |p| p.phase() == HOTE && (p.place(), p.place_hote()) == (1, 1));
        a.attendre("ex-hôte invité", |p| p.phase() == DEDANS && (p.place(), p.place_hote()) == (0, 1));
        a.recoit("droits\tmoi", "mods=false");
        // Jusqu'à la confirmation de la relève A pouvait encore recevoir un rappel.
        // Après la révocation, aucun rappel ne peut rétablir les droits d'un invité.
        a.lire();
        {
            let lignes = a.lues.lock().unwrap();
            let coupe = lignes.iter().position(|l| l == "droits\tmoi\tmods=false").unwrap();
            assert!(!lignes[coupe..].iter().any(|l| l == "droits\tmoi\tmods=true"));
        }
        b.recoit("droits\tmoi", if hote_initial_permis { "mods=false" } else { "mods=true" });
        if hote_initial_permis {
            assert!(b.a_lu("droits\tmoi", "mods=true").is_none());
        }
        un_jeton(18, &b, &[&a, &b]);
        b.oublier();
        b.p.quitter();
        b.recoit("droits\tmoi", "mods=false");
        a.p.quitter();
    }
}

/// Coupe, il revient seul, sans refrapper, et tout ce qu'il a manque est la.
#[test]
fn coupure_et_rattrapage() {
    let h = Pc::hote();
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS);
    b.oublier();
    b.p.couper_pour_essai(0);
    b.recoit("annonce\thote.perdu", "");
    for n in 1..=5 {
        h.demande(&format!("jetons\tprendre\tn={n}"));
    }
    b.recoit("etat\tneuf", "");
    b.recoit("jetons\tpris", "n=5");
    b.attendre("dedans encore", |p| p.phase() == DEDANS && p.place() == 1);
}

#[test]
fn un_code_de_plus_puis_annule() {
    let h = Pc::hote();
    h.oublier();
    h.demande("invitation\tcreer\tminutes=5\tusages=1");
    let l = h.recoit("invitation\tprete", "numero=2");
    let code = lire_ligne(&l).unwrap().1["code"].as_str().unwrap().to_owned();
    assert_ne!(code, h.p.code());
    h.demande("invitation\tannuler\tnumero=2");
    h.recoit("invitation\tfermee", "numero=2");
    let b = Pc::invite(code, "B", &SecretKey::generate());
    b.attendre("annulee", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("annulée")));
    h.demande("invitation\tcreer\tminutes=0");
    h.recoit("refus\tligne.fausse", "");
    h.demande("invitation\tannuler\tnumero=1");
    h.attendre("plus de code", |p| p.code().is_empty());
}

#[test]
fn sortir_de_ce_pc_est_refuse() {
    for chemin in [Chemin::Maison, Chemin::Direct, Chemin::Relais] {
        let o = Ordre { chemin, accord: true, relais: Some("https://relais.exemple/".into()), ..ordre(Faire::Creer, None) };
        assert_eq!(executer(o, SecretKey::generate(), Assemblage::default(), LOCAL).err().unwrap().code, "chemin.interdit");
    }
}

/// Un hote et deux membres, tous relies deux a deux.
fn trois() -> [Pc; 3] {
    let h = Pc::hote();
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    h.laisse_entrer();
    let c = Pc::invite(h.p.code(), "C", &SecretKey::generate());
    h.laisse_entrer();
    let trois = [h, b, c];
    for pc in &trois {
        pc.attendre("les deux autres", |p| p.vus().len() == 2);
    }
    se_voient(&trois);
    trois
}

/// Le canal rapide marche : chacun voit tous les autres.
fn se_voient(pcs: &[Pc]) {
    let t = Instant::now();
    let vus = |p: &Partie| (0..JOUEURS as u32).filter(|&i| i != p.place() && p.lire_etat(i).is_some()).count();
    while pcs.iter().any(|pc| vus(&pc.p) != pcs.len() - 1) {
        assert!(t.elapsed() < Duration::from_secs(10), "ils ne se voient pas : {:?}", pcs.iter().map(|pc| (pc.p.statut(), vus(&pc.p))).collect::<Vec<_>>());
        for pc in pcs {
            let _ = pc.p.poser_etat(&HnhEtat { temps_ms: pc.p.ms() as u32, sante: 100, ..HnhEtat::default() });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Un jeton demande par l'un arrive chez tous.
fn un_jeton(n: u32, de: &Pc, tous: &[&Pc]) {
    de.demande(&format!("jetons\tprendre\tn={n}"));
    for pc in tous {
        pc.recoit("jetons\tpris", &format!("n={n}"));
    }
}

#[test]
fn passer_la_main() {
    let trois = trois();
    let [h, b, c] = &trois;
    un_jeton(1, h, &[h, b, c]);
    let vieux = h.p.code();
    h.demande("hote\tceder\tplace=1");
    b.recoit("hote\tpropose", "nom=\"A");
    b.demande("hote\toui");
    b.attendre("hote", |p| p.phase() == HOTE && (p.place(), p.place_hote()) == (1, 1));
    for pc in [h, c] {
        pc.attendre("chez le nouvel hote", |p| p.phase() == DEDANS && p.place_hote() == 1 && p.presents() == 0b111);
    }
    assert!(h.p.code().is_empty() && b.p.code() != vieux);
    se_voient(&trois);
    un_jeton(2, c, &[h, b, c]);
    un_jeton(3, h, &[h, b, c]);

    // Le vieux code le dit ; le neuf laisse entrer, et l'etat d'avant est toujours la.
    let perdu = Pc::invite(vieux, "D", &SecretKey::generate());
    perdu.attendre("le refus", |p| p.phase() == PERDU);
    assert!(matches!(perdu.p.statut(), Statut::Refuse(t) if t.contains("a changé")), "{:?}", perdu.p.statut());
    h.p.quitter();
    b.recoit("joueur\tparti", "");
    let d = Pc::invite(b.p.code(), "D", &SecretKey::generate());
    b.laisse_entrer();
    d.recoit("jetons\tpris", "n=1");
    un_jeton(4, &d, &[b, c, &d]);
}

/// Le choix du joueur, redit tant que la session le trouve trop tot.
fn a_part(pc: &Pc) {
    for _ in 0..40 {
        pc.demande("hote\ta_part");
        std::thread::sleep(Duration::from_secs(1));
        if pc.p.phase() == HOTE {
            return;
        }
    }
    pc.attendre("chez lui", |_| false);
}

/// L'hote s'en va : personne ne le remplace. Chacun choisit de continuer ou non, et de son cote.
#[test]
fn l_hote_s_en_va_chacun_choisit() {
    let [h, b, c] = trois();
    un_jeton(1, &c, &[&h, &b, &c]);
    h.p.quitter();
    for pc in [&b, &c] {
        pc.recoit("annonce\thote.parti", "");
    }
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!((b.p.phase(), c.p.phase()), (REJOINT, REJOINT), "rien ne se decide sans eux");
    a_part(&b);
    un_jeton(2, &b, &[&b]);
    assert!(c.p.phase() == REJOINT && c.a_lu("jetons\tpris", "n=2").is_none(), "c'est la version de B, a part");
}

/// L'hote se tait d'un coup, comme un programme tue : personne ne le remplace. Il revient, et tout reprend avec lui.
#[test]
fn l_hote_tombe_puis_revient() {
    let trois = trois();
    let [h, b, c] = &trois;
    un_jeton(1, h, &[h, b, c]);
    h.p.figer_pour_essai(true);
    for pc in [b, c] {
        pc.patienter(40, "l'absence", |_| pc.a_lu("annonce\thote.absent", "").is_some());
        assert_eq!(pc.p.phase(), REJOINT, "rien ne se decide sans lui");
    }
    h.p.figer_pour_essai(false);
    for pc in [b, c] {
        pc.patienter(40, "de retour", |p| p.phase() == DEDANS);
    }
    assert_eq!(h.p.phase(), HOTE);
    se_voient(&trois);
    un_jeton(2, b, &[h, b, c]);
    un_jeton(3, h, &[h, b, c]);
}

/// A deux, personne ne remplace un hote qui se tait : c'est au joueur de choisir, et sa version est a part.
#[test]
fn a_deux_le_joueur_choisit() {
    let h = Pc::hote();
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    h.laisse_entrer();
    b.attendre("dedans", |p| p.phase() == DEDANS);
    un_jeton(1, &h, &[&h, &b]);
    h.p.figer_pour_essai(true);
    b.patienter(40, "l'absence", |_| b.a_lu("annonce\thote.absent", "").is_some());
    assert_eq!(b.p.phase(), REJOINT, "rien ne se decide sans lui");
    a_part(&b);
    un_jeton(2, &b, &[&b]);
    // L'hote revient : il garde sa partie, sans rien de l'autre.
    h.p.figer_pour_essai(false);
    un_jeton(3, &h, &[&h]);
    assert_eq!((h.p.phase(), b.p.phase()), (HOTE, HOTE));
    assert!(h.a_lu("jetons\tpris", "n=2").is_none() && b.a_lu("jetons\tpris", "n=3").is_none());
}

/// Un PC et son dossier : la vraie assemblee, campagne et copies comprises. La partie d'avant rend son dossier en quelques secondes.
fn avec_dossier(d: &Path, o: Ordre, cle: &SecretKey) -> Pc {
    let t = Instant::now();
    let a = loop {
        match assembler(Some(d), &o, joueur(cle), Permis::default()) {
            Ok(a) => break a,
            Err(r) => assert!(r.code == "campagne.en_cours" && t.elapsed() < Duration::from_secs(10), "{r:?}"),
        }
    };
    Pc { p: executer(o, cle.clone(), a, LOCAL).unwrap(), lues: Mutex::default() }
}

/// La campagne suit la main : la copie de l'hote part d'abord, la suite s'ecrit chez l'autre, et revient chez lui sans rien demander.
/// Un autre soir, un membre voit la fiche entiere avant d'entrer ; un inconnu, non.
#[test]
fn la_campagne_suit_la_main() {
    let d = tempfile::tempdir().unwrap();
    let (la, lb) = (d.path().join("a"), d.path().join("b"));
    std::fs::create_dir(&la).unwrap();
    std::fs::create_dir(&lb).unwrap();
    let (a, b) = (SecretKey::generate(), SecretKey::generate());
    let chez_a = Coffre::ouvrir(&la.join("campagnes"), joueur(&a)).unwrap();
    let id = chez_a.creer("Nos soirées", "A", &ordre(Faire::Creer, None).exigences, maintenant()).unwrap().campagne;
    let soir = || Ordre { campagne: Some(id), ..ordre(Faire::Creer, None) };
    let h = avec_dossier(&la, soir(), &a);
    h.recoit("invitation\tprete", "numero=1");
    let i = avec_dossier(&lb, ordre(Faire::Rejoindre, Some(h.p.code())), &b);
    h.laisse_entrer();
    i.attendre("dedans", |p| p.phase() == DEDANS);
    h.demande(&format!("campagne\tinviter\tjoueur=\"{}\tnom=\"B\trole=\"membre", joueur(&b)));
    i.recoit("campagne\tinvitation", "nom=\"B");
    i.demande("campagne\taccepter");
    h.recoit("campagne\tmembre", &joueur(&b).to_string());

    // Une invitation faite a l'instant, puis la main : B la tient de A.
    h.demande(&format!("campagne\tinviter\tjoueur=\"{}\tnom=\"C\trole=\"membre", joueur(&SecretKey::generate())));
    h.recoit("campagne\tinvitation", "nom=\"C");
    h.demande("hote\tceder\tplace=1");
    i.recoit("hote\tpropose", "");
    let chez_b = Coffre::ouvrir(&lb.join("campagnes"), joueur(&b)).unwrap();
    let p = chez_b.courant(id).unwrap();
    assert_eq!(chez_a.courant(id).unwrap().id, p.id, "sa copie est arrivee avant la question");
    assert_eq!(Campagne::de(&chez_b.lire(id, p.id).unwrap().etat).unwrap().invitations.len(), 1);
    i.demande("hote\toui");
    i.attendre("hote", |p| p.phase() == HOTE);
    let doucement = || std::thread::sleep(Duration::from_millis(100));
    h.attendre("la suite de B", |_| {
        doucement();
        chez_a.courant(id).is_ok_and(|p| p.par == joueur(&b))
    });
    assert!([&chez_a, &chez_b].iter().all(|c| c.branches(id).unwrap().len() == 1), "rien a choisir, chez personne");
    assert!([&h, &i].iter().all(|pc| pc.a_lu("annonce\tcampagne.a_part", "").is_none()));

    // A part le premier : il n'est plus l'hote, il n'ecrit donc pas la fin. Ensuite la campagne n'est plus en jeu, chez personne.
    h.p.quitter();
    i.p.quitter();
    drop((i, h));
    let t = Instant::now();
    while !(chez_a.connait(&joueur(&b)).unwrap() && chez_b.connait(&joueur(&a)).unwrap()) {
        assert!(t.elapsed() < Duration::from_secs(10), "la partie est finie, la campagne reste en jeu");
        doucement();
    }
    assert_eq!(chez_a.courant(id).unwrap().par, joueur(&b), "l'ancien hote n'a rien ecrit en partant");

    let h = avec_dossier(&la, soir(), &a);
    h.recoit("invitation\tprete", "numero=1");
    let voir = |cle: &SecretKey| {
        doucement();
        fiche_avec(&h.p.code(), &Route::default(), cle.clone()).ok().and_then(|f| f.campagne)
    };
    h.attendre("la fiche entiere", |_| voir(&b).is_some_and(|c| c.membres.len() == 2 && !c.point.is_empty()));
    let c = voir(&SecretKey::generate()).unwrap();
    assert_eq!((c.nom.as_str(), c.membres.len(), c.point.as_str(), c.enregistree), ("Nos soirées", 0, "", 0));
}

/// Même parcours que le bouton Quitter. Deux changements d'hôte sans recréer la session.
#[test]
fn relais1155_chaine_code() {
    let a = Pc::hote_de(Genre::Code, None);
    let ancien = a.p.code();
    let b = Pc::invite(ancien.clone(), "B", &SecretKey::generate());
    b.attendre("premier invité", |p| p.phase() == DEDANS);
    let c = Pc::invite(ancien.clone(), "C", &SecretKey::generate());
    c.attendre("deuxième invité", |p| p.phase() == DEDANS && p.presents().count_ones() == 3);
    for pc in [&a, &b, &c] { pc.p.autoriser_relais(true); }
    un_jeton(17, &c, &[&a,&b,&c]);
    std::thread::sleep(Duration::from_millis(650));
    let debut = std::time::Instant::now();
    assert!(a.p.sortir_du_salon());
    b.attendre("B prend la main", |p| p.phase() == HOTE && (p.place(), p.place_hote()) == (1, 1));
    println!("Première relève en {} ms", debut.elapsed().as_millis());
    a.attendre("A sort", |p| p.finie());
    c.attendre("C suit B", |p| p.phase() == DEDANS && p.presents().count_ones() == 2);
    assert!(!b.p.code().is_empty() && b.p.code()!=ancien);
    un_jeton(18, &c, &[&b,&c]);
    b.demande("jetons\tprendre\tn=17");
    b.recoit("refus\tjeton.pris", "");
    assert!(b.p.sortir_du_salon());
    c.attendre("C prend la main", |p| p.phase() == HOTE);
    b.attendre("B sort",|p| p.finie());
    let d = Pc::invite(c.p.code(), "D", &SecretKey::generate());
    d.attendre("D rejoint C", |p| p.phase() == DEDANS);
    d.recoit("jetons\tpris", "n=17");
    d.recoit("jetons\tpris", "n=18");
    un_jeton(19, &d, &[&c,&d]);
    d.p.quitter();
    c.p.quitter();
}

#[test]
fn relais1155_refus_et_silence() {
    let [a,b,c]=trois();
    a.p.autoriser_relais(true);
    c.p.autoriser_relais(true);
    un_jeton(7,&b,&[&a,&b,&c]);
    assert!(a.p.sortir_du_salon());
    c.attendre("C seul volontaire",|p| p.phase()==HOTE);
    a.attendre("A sorti", |p| p.finie());
    b.attendre("B suit",|p| p.phase()==DEDANS && p.presents().count_ones()==2);
    un_jeton(8,&b,&[&b,&c]);
    b.p.autoriser_relais(true);
    std::thread::sleep(Duration::from_millis(500));
    c.p.quitter(); // Simulation de panne, sans demande de relève.
    b.recoit("annonce\thote.parti","");
    assert_ne!(b.p.phase(), HOTE);
    b.p.quitter();
}

#[test]
fn relais1155_aucun_volontaire() {
    let a = Pc::hote_de(Genre::Code, None);
    let b = Pc::invite(a.p.code(), "B", &SecretKey::generate());
    b.attendre("dedans", |p| p.phase()==DEDANS);
    a.p.autoriser_relais(true);
    a.attendre("B present", |p| p.presents().count_ones()==2);
    assert!(a.p.sortir_du_salon());
    a.attendre("fin bornee",|p| p.finie());
    b.recoit("annonce\thote.parti","");
    assert_ne!(b.p.phase(), HOTE);
    b.p.quitter();
}

#[test]
fn relais1155_deux_joueurs_meme_salon() {
    let a = Pc::hote_de(Genre::Code,None);
    let b = Pc::invite(a.p.code(),"B",&SecretKey::generate());
    for pc in [&a,&b] {pc.p.autoriser_relais(true);}
    b.attendre("dedans",|p| p.phase()==DEDANS);
    a.attendre("invité accepté",|p| p.presents().count_ones()==2);
    un_jeton(42,&b,&[&a,&b]);
    assert!(a.p.sortir_du_salon());
    b.attendre("hôte", |p| p.phase()==HOTE);
    a.attendre("ancien parti",|p| p.finie());
    b.attendre("seul", |p| p.presents().count_ones()==1);
    let c = Pc::invite(b.p.code(),"C",&SecretKey::generate());
    c.attendre("entrée",|p| p.phase()==DEDANS);
    let joueurs=[b,c];
    se_voient(&joueurs);
    joueurs[1].recoit("jetons\tpris","n=42");
    for pc in &joueurs {pc.p.quitter();}
}

#[test]
fn salon1156_meme_code_apres_plus_de_trois_entrees_et_retour() {
    let a=Pc::hote_de(Genre::Code,None);
    let code=a.p.code();
    let cles: Vec<_>=(0..6).map(|_| SecretKey::generate()).collect();
    for j in [0,1,2,3,4,0,5] {
        let b=Pc::invite(code.clone(), "B",&cles[j]);
        b.attendre("entré par le code initial", |p| p.phase()==DEDANS);
        a.attendre("les deux", |p| p.presents().count_ones()==2);
        b.p.quitter();
        a.recoit("joueur\tparti","");
        a.attendre("seul",|p| p.presents()==1);
        assert!(a.p.code()==code);
        a.oublier();
    }
    a.p.quitter();
}

/// Le jeu de l'hote s'arrete d'un coup, puis repart : le code est le meme, et seulement chez lui. Une fin voulue ne laisse rien a reprendre.
#[test]
fn la_partie_se_garde_pour_etre_reprise() {
    use hnh_online::{ordre::MARQUE, reprise};
    let [a, b] = [0, 1].map(|_| tempfile::tempdir().unwrap());
    for d in [&a, &b] {
        std::fs::write(d.path().join(MARQUE), "").unwrap();
    }
    let (cle, cle_b) = (SecretKey::generate(), SecretKey::generate());
    let ouvrir = |code| {
        let h = Pc::chez(Some(a.path()), Ordre { genre: Genre::Code, ..ordre(Faire::Creer, code) }, "A", &cle);
        h.recoit("invitation\tprete", "numero=1");
        h
    };
    let h = ouvrir(None);
    let code = h.p.code();
    h.patienter(10, "la partie gardee", |_| reprise::lire(a.path()).is_some());
    let gardee = reprise::lire(a.path()).unwrap().0;
    assert_eq!((gardee.faire, gardee.code.as_deref()), (Faire::Creer, Some(code.as_str())));

    // Chez l'invite : une fois dedans, pas avant.
    let i = Pc::chez(Some(b.path()), ordre(Faire::Rejoindre, Some(code.clone())), "B", &cle_b);
    i.attendre("dedans", |p| p.phase() == DEDANS);
    i.patienter(10, "sa place gardee", |_| reprise::lire(b.path()).is_some());
    assert_eq!(reprise::lire(b.path()).unwrap().0.code.as_deref(), Some(code.as_str()));

    // L'hote ferme sa partie : plus rien a reprendre, ni chez lui ni chez l'invite.
    h.p.quitter();
    h.patienter(10, "oubliee", |_| reprise::lire(a.path()).is_none());
    // L'invite peut encore continuer de son cote ; quand il part, la sienne s'oublie aussi.
    i.p.quitter();
    i.patienter(10, "oubliee chez l'invite", |_| reprise::lire(b.path()).is_none());
    drop((h, i));

    // Repris avec l'ordre garde : le meme code, mot pour mot, et il laisse entrer.
    let t = Instant::now();
    let h = loop {
        // La prise d'avant se libere en un instant.
        std::thread::sleep(Duration::from_millis(200));
        let h = Pc::chez(Some(a.path()), Ordre { genre: Genre::Code, reprise: true, ..ordre(Faire::Creer, gardee.code.clone()) }, "A", &cle);
        h.patienter(10, "ouverte ou refusee", |p| p.phase() == HOTE || p.phase() == PERDU);
        if h.p.phase() == HOTE {
            break h;
        }
        assert!(t.elapsed() < Duration::from_secs(20), "{:?}", h.p.statut());
    };
    h.recoit("invitation\tprete", "numero=1");
    assert_eq!(h.p.code(), code);
    let i = Pc::chez(Some(b.path()), ordre(Faire::Rejoindre, Some(code.clone())), "B", &cle_b);
    i.attendre("de retour", |p| p.phase() == DEDANS);
    un_jeton(1, &i, &[&h, &i]);
    // Le code suivant, lui, est neuf.
    h.p.quitter();
    drop((h, i));

    // Le code d'un autre joueur ne se reprend pas.
    let autre = Pc::chez(None, Ordre { genre: Genre::Code, reprise: true, ..ordre(Faire::Creer, Some(code.clone())) }, "C", &SecretKey::generate());
    autre.recoit("invitation\tprete", "numero=1");
    assert_ne!(autre.p.code(), code);
}
