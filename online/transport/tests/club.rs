// SPDX-License-Identifier: GPL-3.0-or-later
//! Le HNH Club par un relais imité, sur 127.0.0.1 : trois PC, leurs identités d'essai, leurs vrais fichiers, le vrai réseau d'iroh et la vraie
//! séance. Rien ne sort de ce PC.
#[path = "../../essais/relais_d_essai.rs"]
mod relais;

use hnh_contrat::{Chemin, Exigences, Faire, Genre, JoueurId, Ordre, PROTOCOLE, Regles, Version, lire_ligne};
use hnh_online::club::fichiers::occupe;
use hnh_online::club::{Club, tenir_pour_le_launcher};
use hnh_online::modules::{Permis, assembler};
use hnh_online::ordre::{MARQUE, maintenant};
use hnh_online::reseau::{Partie, Reglages};
use hnh_online::seance::executer;
use hnh_social::{Amis, Blocages, Personnage, bloquer};
use iroh::SecretKey;
use relais::Relais;
use serde_json::{Value, json};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const LOCAL: Reglages = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };

/// Un essai à la fois : les délais se mesurent.
fn seul() -> MutexGuard<'static, ()> {
    static UN: Mutex<()> = Mutex::new(());
    UN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Un PC : son dossier, son identité, ses listes.
struct Pc {
    _d: tempfile::TempDir,
    racine: PathBuf,
    cle: SecretKey,
    id: JoueurId,
    nom: &'static str,
    relais: String,
}

impl Pc {
    fn nouveau(nom: &'static str, r: &Relais) -> Self {
        let d = tempfile::tempdir().unwrap();
        let racine = d.path().join("hnh");
        std::fs::create_dir_all(racine.join("social")).unwrap();
        std::fs::write(racine.join(MARQUE), "").unwrap();
        let (cle, id) = hnh_online::identite::charger_ou_creer(&racine.join("identite")).unwrap();
        std::fs::write(racine.join("social").join("personnage.json"), serde_json::to_vec(&Personnage { nom: nom.into(), ..Personnage::default() }).unwrap()).unwrap();
        Self { _d: d, racine, cle, id, nom, relais: r.adresse.clone() }
    }
    fn social(&self) -> PathBuf {
        self.racine.join("social")
    }
    fn ajoute(&self, ami: &Pc) {
        Amis::ouvrir(&self.social()).ajouter(ami.id, ami.nom).unwrap();
    }
    fn bloque(&self, qui: &Pc) {
        bloquer(&mut Blocages::ouvrir(&self.social()), &mut Amis::ouvrir(&self.social()), qui.id, qui.nom).unwrap();
    }
    fn octets(&self) -> [u8; 32] {
        self.id.0
    }
    fn ordre(&self, faire: Faire, code: Option<String>, genre: Genre) -> Ordre {
        let exigences = Exigences { jeu: "1".into(), hnh: "2.0.0".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
        Ordre {
            v: 1, faire, nom: "Session privée".into(), genre, places: 4, regles: Regles::default(), campagne: None, code, profil: "Sans mods".into(), exigences,
            chemin: Chemin::Relais, relais: Some(self.relais.clone()), accord: true, cree_a: maintenant(), reprise: false,
        }
    }
}

fn amis(l: &[&Pc]) {
    for a in l {
        l.iter().filter(|b| b.id != a.id).for_each(|b| a.ajoute(b));
    }
}

/// `hnh-online.exe club`, vu par le launcher.
struct Launcher {
    vers: Option<Sender<Value>>,
    de: Receiver<Value>,
    etat: Value,
    evenements: Vec<Value>,
    fil: Option<JoinHandle<()>>,
}

impl Launcher {
    fn ouvrir(pc: &Pc) -> Self {
        let ((vers, entree), (sortie, de)) = (channel(), channel());
        let (racine, cle, relais) = (pc.racine.clone(), pc.cle.clone(), pc.relais.clone());
        let fil = std::thread::spawn(move || {
            let premiere = json!({"chemin": "relais", "relais": relais, "accord": true});
            tenir_pour_le_launcher(&racine, cle, true, premiere, &entree, |l| sortie.send(l).is_ok()).unwrap();
        });
        Self { vers: Some(vers), de, etat: Value::Null, evenements: Vec::new(), fil: Some(fil) }
    }
    fn dire(&self, quoi: Value) {
        self.vers.as_ref().unwrap().send(quoi).unwrap();
    }
    fn lire(&mut self) {
        while let Ok(l) = self.de.try_recv() {
            if l["etat"] == "club" { self.etat = l } else { self.evenements.push(l) }
        }
    }
    /// Rend le temps qu'il a fallu.
    fn attendre(&mut self, secondes: u64, quoi: &str, mut f: impl FnMut(&Self) -> bool) -> Duration {
        let t = Instant::now();
        loop {
            self.lire();
            if f(self) {
                println!("  {quoi} : {:.1} s", t.elapsed().as_secs_f64());
                return t.elapsed();
            }
            assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain : {quoi}\n{:#}\n{:#?}", self.etat, self.evenements);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn ami(&self, qui: &Pc) -> Value {
        self.etat["amis"].as_array().into_iter().flatten().find(|a| a["id"] == qui.id.to_string()).cloned().unwrap_or_default()
    }
    fn voit(&mut self, secondes: u64, qui: &Pc, etat: &str) -> Duration {
        self.attendre(secondes, &format!("{} {etat}", qui.nom), |l| l.ami(qui)["etat"] == etat)
    }
    fn invitation(&self, sens: &str) -> Value {
        self.etat["invitations"].as_array().into_iter().flatten().find(|i| i["sens"] == sens).cloned().unwrap_or_default()
    }
    fn depart(&mut self, k: &str) -> Value {
        self.attendre(8, &format!("départ {k}"), |l| l.evenements.iter().any(|e| e["etat"] == "partir" && e["quoi"]["k"] == k));
        self.evenements.iter().rev().find(|e| e["quoi"]["k"] == k).unwrap()["quoi"].clone()
    }
    fn phrase(&self) -> &str {
        self.evenements.iter().rev().find(|e| e["etat"] == "phrase").and_then(|e| e["code"].as_str()).unwrap_or_default()
    }
}
impl Drop for Launcher {
    fn drop(&mut self) {
        self.vers = None;
        let _ = self.fil.take().unwrap().join();
    }
}

/// Le jeu d'un joueur : sa partie, et les lignes du Club que son menu lit.
struct Jeu {
    club: Arc<Club>,
    partie: Option<Arc<Partie>>,
    lues: Vec<String>,
}

impl Jeu {
    fn ouvrir(pc: &Pc, ordre: Ordre) -> Self {
        let mut j = Self { club: Club::du_jeu(Some(&pc.racine), Some(pc.id)), partie: None, lues: Vec::new() };
        j.jouer(pc, ordre);
        j
    }
    fn heberger(pc: &Pc, genre: Genre) -> Self {
        let mut j = Self::ouvrir(pc, pc.ordre(Faire::Creer, None, genre));
        j.attendre(10, "partie ouverte", |j| !j.partie().code().is_empty());
        j
    }
    fn partie(&self) -> &Arc<Partie> {
        self.partie.as_ref().unwrap()
    }
    /// Comme le menu quand il lit « club partir » : il quitte, puis rouvre avec l'ordre que la bibliothèque garde.
    fn jouer(&mut self, pc: &Pc, ordre: Ordre) {
        self.quitter();
        let a = assembler(Some(&pc.racine), &ordre, pc.id, Permis::default()).unwrap();
        self.partie = Some(executer(ordre, pc.cle.clone(), a, LOCAL).unwrap());
    }
    fn quitter(&mut self) {
        if let Some(p) = self.partie.take() {
            p.quitter();
        }
    }
    fn dire(&self, ligne: &str) {
        let (module, quoi) = lire_ligne(ligne).unwrap();
        assert_eq!(module, "club");
        assert!(self.club.demander(quoi));
    }
    fn attendre(&mut self, secondes: u64, quoi: &str, mut f: impl FnMut(&Self) -> bool) -> Duration {
        let t = Instant::now();
        loop {
            while let Some(l) = self.club.ligne(|l| (true, l.to_owned())) {
                self.lues.push(l);
            }
            if f(self) {
                println!("  {quoi} : {:.1} s", t.elapsed().as_secs_f64());
                return t.elapsed();
            }
            assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain : {quoi}\n{:#?}", self.lues);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    /// Une ligne qui commence ainsi et contient tout cela. Les clés n'ont pas d'ordre promis.
    fn recoit(&mut self, secondes: u64, debut: &str, dedans: &[&str]) -> String {
        let trouve = |j: &Self| j.lues.iter().find(|l| l.starts_with(debut) && dedans.iter().all(|d| l.contains(d))).cloned();
        self.attendre(secondes, &format!("{} {dedans:?}", debut.replace('\t', " ")), |j| trouve(j).is_some());
        trouve(self).unwrap()
    }
    fn a_lu(&self, debut: &str) -> usize {
        self.lues.iter().filter(|l| l.starts_with(debut)).count()
    }
}
impl Drop for Jeu {
    fn drop(&mut self) {
        self.quitter();
    }
}

#[test]
fn trois_launchers_et_personne_d_autre() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom, max, zoe) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r), Pc::nouveau("Max", &r), Pc::nouveau("Zoe", &r));
    amis(&[&lea, &tom]);
    // Max les a mis tous les deux dans sa liste : Léa ne le connaît pas, Tom l'a bloqué. Zoé, retirée par Léa après avoir été son amie.
    max.ajoute(&lea);
    max.ajoute(&tom);
    tom.bloque(&max);
    amis(&[&lea, &zoe]);
    let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    assert!(l.voit(30, &tom, "launcher") < Duration::from_secs(10) && t.voit(30, &lea, "launcher") < Duration::from_secs(10));
    l.dire(json!({"k": "retirer", "id": zoe.id}));
    l.attendre(3, "Zoé retirée", |l| l.ami(&zoe).is_null());
    // La question déjà partie quand Léa l'a retirée finit de se perdre.
    std::thread::sleep(Duration::from_secs(5));
    let avant = [(&lea, &max), (&tom, &max), (&lea, &zoe)].map(|(qui, vers)| r.passes(&qui.octets(), &vers.octets()));
    assert_eq!(avant, [0, 0, 0], "leurs launchers sont fermés : rien ne leur est jamais arrivé");
    let (mut m, mut z) = (Launcher::ouvrir(&max), Launcher::ouvrir(&zoe));
    l.attendre(15, "demande de Max", |l| l.etat["demandes"].as_array().is_some_and(|d| d.iter().any(|j| j["id"] == max.id.to_string())));
    z.attendre(15, "Zoé a cherché Léa", |_| r.passes(&zoe.octets(), &lea.octets()) > 2);
    m.attendre(15, "Max a cherché Tom", |_| r.passes(&max.octets(), &tom.octets()) > 2);
    std::thread::sleep(Duration::from_secs(12));
    m.lire();
    z.lire();
    t.lire();
    l.lire();
    for (qui, vers) in [(&lea, &max), (&tom, &max), (&lea, &zoe)] {
        assert_eq!(r.passes(&qui.octets(), &vers.octets()), 0, "{} n'envoie pas un seul paquet à {}", qui.nom, vers.nom);
    }
    assert_eq!((m.ami(&lea)["etat"].as_str(), m.ami(&tom)["etat"].as_str(), z.ami(&lea)["etat"].as_str()), (Some("absent"), Some("absent"), Some("absent")));
    assert_eq!((l.etat["demandes"].as_array().unwrap().len(), t.etat["demandes"].as_array().unwrap().len()), (1, 0), "une demande chez Léa ; ni bloqué ni retirée");
    // Léa accepte Max : les deux se voient, et Max prend son vrai nom.
    l.dire(json!({"k": "ajouter", "id": format!("mon identifiant : {} !", max.id)}));
    l.voit(10, &max, "launcher");
    m.voit(10, &lea, "launcher");
    l.attendre(5, "son vrai nom", |l| l.ami(&max)["nom"] == "Max" && l.etat["demandes"].as_array().unwrap().is_empty());
    let garde = std::fs::read_to_string(lea.racine.join("club").join("souvenirs.json")).unwrap();
    assert!(garde.contains(&zoe.id.to_string()), "Zoé reste écartée");
}

#[test]
fn la_presence_est_juste_en_moins_de_trente_secondes() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    l.voit(10, &tom, "launcher");
    t.dire(json!({"k": "jeu", "oui": true}));
    assert!(l.voit(30, &tom, "en_jeu") < Duration::from_secs(5));
    // Fermé proprement : il le dit.
    drop(t);
    assert!(l.voit(30, &tom, "absent") < Duration::from_secs(4));
    t = Launcher::ouvrir(&tom);
    assert!(l.voit(30, &tom, "launcher") < Duration::from_secs(10));
    // Coupé d'un coup, sans un mot.
    r.couper(&tom.octets(), true);
    l.voit(30, &tom, "absent");
    t.attendre(20, "Tom sait qu'il est coupé", |t| t.etat["en_ligne"] == false);
    r.couper(&tom.octets(), false);
    l.voit(30, &tom, "launcher");
    t.voit(30, &lea, "launcher");
}

#[test]
fn une_invitation_du_launcher_ouvre_les_deux_jeux() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    l.voit(10, &tom, "launcher");
    // Premier clic : Léa n'a pas de partie, son launcher en ouvre une.
    l.dire(json!({"k": "inviter", "id": tom.id}));
    assert_eq!(l.depart("creer")["id"], tom.id.to_string());
    assert_eq!(l.invitation("envoyee")["etat"], "attend");
    l.dire(json!({"k": "jeu", "oui": true}));
    std::thread::sleep(Duration::from_secs(2));
    let mut jl = Jeu::heberger(&lea, Genre::Invitation);
    let recue = t.attendre(20, "invitation chez Tom", |t| t.invitation("recue")["etat"] == "attend");
    assert!(recue < Duration::from_secs(10));
    assert_eq!(t.invitation("recue")["fr"], "Lea t'invite dans sa partie.");
    // Le launcher de Léa montre ce que le jeu sait, et ne tient plus la ligne.
    l.attendre(5, "la ligne au jeu", |l| l.etat["jeu_tient"] == true && l.etat["hote"] == true && l.ami(&tom)["etat"] == "launcher");
    // Second clic, chez Tom : aucun code à copier.
    t.dire(json!({"k": "accepter", "id": lea.id}));
    let depart = t.depart("rejoindre");
    assert_eq!(depart["code"], jl.partie().code());
    let mut jt = Jeu::ouvrir(&tom, tom.ordre(Faire::Rejoindre, depart["code"].as_str().map(str::to_owned), Genre::Code));
    jt.attendre(10, "Tom est dans la partie", |j| j.partie().phase() == hnh_online::api::DEDANS);
    assert!(jl.partie().ligne(|l| (!l.starts_with("entree\t"), l.starts_with("entree\t"))) != Some(true), "l'hôte n'a rien eu à valider");
    l.voit(5, &tom, "dans_la_partie");
    t.voit(5, &lea, "dans_la_partie");
    l.attendre(5, "deux joueurs", |l| l.ami(&tom)["joueurs"] == 2);
    // Les deux jeux se ferment : les launchers reprennent la ligne, et se revoient.
    jt.quitter();
    jl.quitter();
    l.attendre(10, "la ligne au launcher", |l| l.etat["jeu_tient"] == false);
    l.voit(30, &tom, "en_jeu");
}

#[test]
fn du_jeu_au_jeu_sans_launcher() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (mut jl, mut jt) = (Jeu::heberger(&lea, Genre::Code), Jeu::heberger(&tom, Genre::Code));
    std::thread::sleep(Duration::from_millis(500));
    jl.attendre(1, "rien avant d'être demandé", |j| j.lues.is_empty());
    jl.dire("club\tlister");
    jt.dire("club\tlister");
    jl.recoit(2, "club\tmoi", &["nom=\"Lea", "visible=true"]);
    jl.recoit(2, "club\tfin", &[]);
    jl.recoit(20, "club\tami", &["nom=\"Tom", "etat=\"en_jeu", "partie=\"ouverte", "joueurs=1", "rejoindre=true"]);
    // Un ami sans changement n'est pas redit.
    let n = jl.a_lu("club\tami");
    std::thread::sleep(Duration::from_secs(5));
    jl.attendre(1, "le silence", |j| j.a_lu("club\tami") == n);
    // Léa invite, Tom accepte : son jeu quitte sa partie et entre chez Léa.
    jl.dire(&format!("club\tinviter\tid=\"{}", tom.id));
    jt.recoit(8, "club\tinvitation", &["sens=\"recue", "etat=\"attend", "texte=\"Lea t'invite dans sa partie."]);
    jl.recoit(8, "club\tinvitation", &["sens=\"envoyee", "Invitation envoyée à Tom"]);
    jt.dire(&format!("club\taccepter\tid=\"{}", lea.id));
    jt.recoit(8, "club\tpartir", &["nom=\"Lea"]);
    let ordre = jt.club.prendre_le_passage().unwrap();
    assert_eq!((ordre.faire, ordre.code.as_deref()), (Faire::Rejoindre, Some(jl.partie().code().as_str())));
    assert!(jt.club.prendre_le_passage().is_none(), "pris une fois");
    jt.jouer(&tom, ordre);
    jt.attendre(10, "Tom est chez Léa", |j| j.partie().phase() == hnh_online::api::DEDANS);
    jl.recoit(8, "club\tinvitation", &["sens=\"envoyee", "etat=\"acceptee", "Tom arrive."]);
    jl.recoit(5, "club\tami", &["etat=\"dans_la_partie", "joueurs=2"]);
    jt.recoit(5, "club\tami", &["etat=\"dans_la_partie", "joueurs=2"]);
}

#[test]
fn le_jeu_apres_quitter_passe_par_le_launcher() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let mut l = Launcher::ouvrir(&lea);
    let mut jt = Jeu::heberger(&tom, Genre::Code);
    let mut jl = Jeu::heberger(&lea, Genre::Code);
    jl.dire("club\tlister");
    jl.recoit(20, "club\tami", &["nom=\"Tom", "rejoindre=true"]);
    jl.quitter();
    l.attendre(10, "la ligne au launcher", |l| l.etat["jeu_tient"] == false && l.etat["jeu_present"] == true);
    // Plus de partie, mais les amis sont toujours là : le launcher les voit pour le jeu.
    jl.lues.clear();
    jl.dire("club\tlister");
    jl.recoit(3, "club\tfin", &[]);
    jl.recoit(20, "club\tami", &["nom=\"Tom", "partie=\"ouverte", "rejoindre=true"]);
    // « Rejoindre » dans le jeu : le launcher demande, le jeu part.
    jl.dire(&format!("club\trejoindre\tid=\"{}", tom.id));
    jl.recoit(8, "club\tpartir", &["nom=\"Tom"]);
    let ordre = jl.club.prendre_le_passage().unwrap();
    assert_eq!(ordre.code.unwrap(), jt.partie().code());
    assert!(l.evenements.iter().all(|e| e["etat"] != "partir"), "le launcher ne lance pas un second jeu");
    // Launcher fermé : une phrase, puis le jeu continue ; rouvert, la liste revient d'elle-même.
    jl.lues.clear();
    drop(l);
    jl.recoit(5, "refus\tclub.ferme", &["Le launcher est fermé"]);
    // Plus personne ne sait si Tom est là : le menu ne le montre pas connecté.
    jl.recoit(2, "club\tami", &["nom=\"Tom", "etat=\"absent"]);
    jl.lues.clear();
    jl.dire(&format!("club\tinviter\tid=\"{}", tom.id));
    let t = jl.attendre(8, "une réponse quand même", |j| j.a_lu("refus\tclub.ferme") == 1);
    assert!(t < Duration::from_secs(2));
    jl.lues.clear();
    let l = Launcher::ouvrir(&lea);
    jl.recoit(25, "club\tami", &["nom=\"Tom", "partie=\"ouverte"]);
    drop(l);
    // Un launcher fermé pendant une partie ne change rien pour elle.
    let l = Launcher::ouvrir(&tom);
    std::thread::sleep(Duration::from_secs(1));
    drop(l);
    assert_eq!(jt.partie().phase(), hnh_online::api::HOTE);
    jt.dire("club\tlister");
    jt.recoit(3, "club\tfin", &[]);
    assert_eq!(jt.a_lu("refus\tclub.ferme"), 0);
}

/// La question de Léa, écrite avant qu'elle joue, cherche encore Tom quand il ouvre son launcher : elle arrive après la bonne réponse.
#[test]
fn une_question_en_retard_ne_ment_pas() {
    let _un = seul();
    for attente in [1_100, 1_600, 2_100] {
        let r = Relais::ouvrir(0);
        let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
        amis(&[&lea, &tom]);
        let l = Launcher::ouvrir(&lea);
        std::thread::sleep(Duration::from_millis(700));
        l.dire(json!({"k": "jeu", "oui": true}));
        std::thread::sleep(Duration::from_millis(attente));
        let mut t = Launcher::ouvrir(&tom);
        t.voit(10, &lea, "en_jeu");
        let fin = Instant::now() + Duration::from_secs(5);
        while Instant::now() < fin {
            t.lire();
            assert_eq!(t.ami(&lea)["etat"], "en_jeu", "Tom arrivé {attente} ms après");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Elle quitte sa partie et invite à l'instant même. Son launcher est ouvert, mais son miroir tarde d'une seconde et demie : illisible, ou encore celui
/// d'avant la partie.
#[test]
fn le_premier_clic_apres_la_partie_part_quand_meme() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom, zoe) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r), Pc::nouveau("Zoe", &r));
    amis(&[&lea, &tom, &zoe]);
    let mut l = Launcher::ouvrir(&lea);
    let mut autres = [Launcher::ouvrir(&tom), Launcher::ouvrir(&zoe)];
    [&tom, &zoe].iter().for_each(|ami| drop(l.voit(20, ami, "launcher")));
    let mut jl = Jeu::heberger(&lea, Genre::Code);
    for (ami, t) in [&tom, &zoe].into_iter().zip(&mut autres) {
        jl.dire("club\tlister");
        jl.recoit(20, "club\tami", &[&format!("nom=\"{}", ami.nom), "etat=\"launcher"]);
        l.attendre(10, "la ligne au jeu", |l| l.etat["jeu_tient"] == true);
        // 0 : personne ne le lit ni ne le remplace, comme sous un antivirus. 1 : il se lit, mais le launcher ne peut pas encore le changer.
        let partage = u32::from(ami.id == zoe.id);
        let miroir = std::fs::File::options().read(true).share_mode(partage).open(lea.racine.join("club").join("launcher.json")).unwrap();
        jl.quitter();
        while occupe(&lea.racine.join("club").join("jeu.verrou")) {
            std::thread::sleep(Duration::from_millis(1));
        }
        jl.lues.clear();
        jl.dire(&format!("club\tinviter\tid=\"{}", ami.id));
        let libre = Instant::now() + Duration::from_millis(1_500);
        jl.recoit(8, "club\tpartir", &[&format!("nom=\"{}", ami.nom)]);
        jl.attendre(8, "le miroir se libère", |_| Instant::now() >= libre);
        drop(miroir);
        let fin = Instant::now() + Duration::from_secs(1);
        jl.attendre(8, "le miroir neuf", |_| Instant::now() >= fin);
        assert_eq!(jl.a_lu("refus"), 0, "{:#?}", jl.lues);
        assert!(!jl.lues.iter().any(|l| l.contains("annulée")), "{:#?}", jl.lues);
        let ordre = jl.club.prendre_le_passage().unwrap();
        jl.jouer(&lea, ordre);
        t.attendre(10, "invitation reçue", |t| t.invitation("recue")["etat"] == "attend");
    }
}

/// Caché, puis la ligne passe du launcher au jeu et revient : relire ce choix n'est pas le refaire. Un au revoir de plus dirait à Tom que je suis là.
#[test]
fn cache_le_reste_quand_la_ligne_change_de_main() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    // Le jeu tient la ligne une première fois : il a connu Tom, et se croit visible.
    let mut jl = Jeu::heberger(&lea, Genre::Code);
    t.attendre(20, "Tom voit ma partie", |t| t.ami(&lea)["partie"] == "ouverte");
    jl.quitter();
    l.attendre(10, "la ligne au launcher", |l| l.etat["jeu_tient"] == false && l.etat["jeu_present"] == true);
    jl.dire("club\tlister");
    jl.recoit(20, "club\tami", &["nom=\"Tom", "etat=\"launcher"]);
    jl.dire("club\tvisible\toui=false");
    jl.recoit(8, "club\tmoi", &["visible=false"]);
    t.voit(10, &lea, "absent");
    std::thread::sleep(Duration::from_secs(3));
    let (avant, vu) = (r.passes(&lea.octets(), &tom.octets()), t.ami(&lea)["depuis"].clone());
    // Du launcher au jeu, puis du jeu au launcher.
    jl.jouer(&lea, lea.ordre(Faire::Creer, None, Genre::Code));
    jl.attendre(10, "partie ouverte, toujours caché", |j| !j.partie().code().is_empty());
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(r.passes(&lea.octets(), &tom.octets()), avant, "le jeu a parlé à Tom");
    jl.quitter();
    l.attendre(10, "la ligne revient au launcher", |l| l.etat["jeu_tient"] == false);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(r.passes(&lea.octets(), &tom.octets()), avant, "le launcher a parlé à Tom");
    t.lire();
    assert_eq!((&t.ami(&lea)["etat"], &t.ami(&lea)["depuis"]), (&json!("absent"), &vu), "Tom ne me voit pas revenir");
    // Et caché dans le jeu, pendant une partie : le launcher qui reprend n'en dit rien non plus.
    l.dire(json!({"k": "visible", "oui": true}));
    t.voit(20, &lea, "en_jeu");
    jl.jouer(&lea, lea.ordre(Faire::Creer, None, Genre::Code));
    t.attendre(20, "Tom revoit ma partie", |t| t.ami(&lea)["partie"] == "ouverte");
    jl.dire("club\tvisible\toui=false");
    t.voit(10, &lea, "absent");
    std::thread::sleep(Duration::from_secs(3));
    let avant = r.passes(&lea.octets(), &tom.octets());
    jl.quitter();
    l.attendre(10, "la ligne encore au launcher", |l| l.etat["jeu_tient"] == false && l.etat["visible"] == false);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(r.passes(&lea.octets(), &tom.octets()), avant, "le launcher a parlé à Tom en reprenant la ligne");
    // Remontré dans le launcher, puis launcher fermé : le menu garde mon dernier choix, pas celui que le jeu connaissait.
    jl.lues.clear();
    l.dire(json!({"k": "visible", "oui": true}));
    jl.recoit(8, "club\tmoi", &["visible=true"]);
    jl.lues.clear();
    drop(l);
    jl.recoit(8, "refus\tclub.ferme", &[]);
    std::thread::sleep(Duration::from_secs(1));
    jl.attendre(1, "mon dernier choix", |j| !j.lues.iter().any(|l| l.contains("visible=false")));
}

/// J'invite sans partie, la mienne va s'ouvrir, je change d'avis : la suivante n'invite personne. Celle d'après, sans annuler, invite bien.
#[test]
fn annuler_dans_le_jeu_oublie_tout() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    let mut jl = Jeu::heberger(&lea, Genre::Code);
    for annule in [true, false] {
        jl.quitter();
        l.attendre(10, "la ligne au launcher", |l| l.etat["jeu_tient"] == false && l.etat["jeu_present"] == true);
        jl.lues.clear();
        jl.dire("club\tlister");
        jl.recoit(20, "club\tami", &["nom=\"Tom", "etat=\"launcher"]);
        jl.dire(&format!("club\tinviter\tid=\"{}", tom.id));
        jl.recoit(8, "club\tinvitation", &["sens=\"envoyee", "etat=\"attend"]);
        jl.recoit(8, "club\tpartir", &["nom=\"Tom"]);
        if annule {
            jl.dire(&format!("club\tannuler\tid=\"{}", tom.id));
            // Le menu l'apprend, et montre de nouveau « Inviter ».
            jl.recoit(8, "club\tinvitation", &["sens=\"envoyee", "etat=\"expiree", "Invitation annulée"]);
            assert!(jl.club.prendre_le_passage().is_none(), "le départ annulé attend encore");
        }
        let ordre = jl.club.prendre_le_passage().unwrap_or_else(|| lea.ordre(Faire::Creer, None, Genre::Code));
        jl.jouer(&lea, ordre);
        jl.attendre(10, "ma partie suivante", |j| !j.partie().code().is_empty());
        if annule {
            std::thread::sleep(Duration::from_secs(5));
            t.lire();
            assert_eq!(t.invitation("recue"), Value::Null, "Tom est invité malgré tout");
        } else {
            t.attendre(10, "invitation chez Tom", |t| t.invitation("recue")["etat"] == "attend");
        }
    }
    // La soirée finie, le launcher ne croit pas que ma partie va encore s'ouvrir pour Tom.
    jl.lues.clear();
    jl.quitter();
    l.attendre(10, "la ligne revient au launcher", |l| l.etat["jeu_tient"] == false);
    std::thread::sleep(Duration::from_secs(2));
    l.lire();
    assert_ne!(l.invitation("envoyee")["etat"], "attend", "{:#}", l.invitation("envoyee"));
}

/// J'invite Tom, ma partie s'ouvre, la soirée finit ; je l'invite encore, bien avant un quart d'heure : une autre partie s'ouvre, à chaque fois.
#[test]
fn inviter_encore_le_meme_ami_ouvre_une_autre_partie() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    let mut jl = Jeu::heberger(&lea, Genre::Code);
    for _ in 0..3 {
        l.attendre(10, "la ligne au jeu", |l| l.etat["jeu_tient"] == true);
        jl.quitter();
        l.attendre(10, "la ligne au launcher", |l| l.etat["jeu_tient"] == false && l.etat["jeu_present"] == true);
        jl.lues.clear();
        jl.dire("club\tlister");
        jl.recoit(20, "club\tami", &["nom=\"Tom", "etat=\"launcher"]);
        jl.dire(&format!("club\tinviter\tid=\"{}", tom.id));
        jl.recoit(8, "club\tpartir", &["nom=\"Tom"]);
        let ordre = jl.club.prendre_le_passage().unwrap();
        jl.jouer(&lea, ordre);
        t.attendre(15, "invitation chez Tom", |t| t.invitation("recue")["etat"] == "attend");
        t.dire(json!({"k": "refuser", "id": lea.id}));
        t.attendre(5, "plus d'invitation", |t| t.invitation("recue") == Value::Null);
    }
}

/// « Quitter », puis « Inviter » dans la même seconde : le réseau de l'ancienne partie se ferme encore. Tom est invité dans la suivante, pas dans celle-là.
#[test]
fn inviter_aussitot_apres_avoir_quitte() {
    let _un = seul();
    // La ligne se rend entre une demi-seconde et une seconde et demie après : un clic à chaque moment, et aucun ne se perd.
    for attente in [0, 300, 600, 900, 1_000, 1_100, 1_500] {
        let r = Relais::ouvrir(0);
        let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
        amis(&[&lea, &tom]);
        let (mut l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
        // Comme en vrai : le launcher est ouvert depuis longtemps quand le jeu arrive.
        l.voit(10, &tom, "launcher");
        let mut jl = Jeu::heberger(&lea, Genre::Code);
        jl.dire("club\tlister");
        jl.recoit(20, "club\tami", &["nom=\"Tom", "etat=\"launcher"]);
        std::thread::sleep(Duration::from_secs(1));
        println!("  invité {attente} ms après avoir quitté");
        jl.quitter();
        std::thread::sleep(Duration::from_millis(attente));
        jl.dire(&format!("club\tinviter\tid=\"{}", tom.id));
        jl.recoit(8, "club\tpartir", &["nom=\"Tom"]);
        assert_eq!((jl.a_lu("refus\tclub.fermee"), jl.a_lu("refus\tclub.ferme")), (0, 0), "{:#?}", jl.lues);
        t.lire();
        assert_eq!(t.invitation("recue"), Value::Null, "Tom est invité dans la partie qui se ferme");
        let ordre = jl.club.prendre_le_passage().unwrap();
        jl.jouer(&lea, ordre);
        t.attendre(15, "invitation chez Tom", |t| t.invitation("recue")["etat"] == "attend");
        t.dire(json!({"k": "accepter", "id": lea.id}));
        assert_eq!(t.depart("rejoindre")["code"], jl.partie().code());
    }
}

#[test]
fn par_une_liaison_lente_et_a_pertes() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    // 300 ms dans chaque sens : 600 ms aller et retour, et un paquet perdu sur vingt.
    r.ralentir(300);
    r.perdre(20);
    let (mut l, mut jt) = (Launcher::ouvrir(&lea), Jeu::heberger(&tom, Genre::Code));
    jt.dire("club\tlister");
    l.attendre(30, "Tom et sa partie", |l| l.ami(&tom)["rejoindre"] == true);
    jt.recoit(30, "club\tami", &["nom=\"Lea", "etat=\"launcher"]);
    let t = Instant::now();
    jt.dire(&format!("club\tinviter\tid=\"{}", lea.id));
    l.attendre(8, "invitation chez Léa", |l| l.invitation("recue")["etat"] == "attend");
    l.dire(json!({"k": "accepter", "id": tom.id}));
    assert_eq!(l.depart("rejoindre")["code"], jt.partie().code());
    println!("  invitée et partie en {:.1} s", t.elapsed().as_secs_f64());
    // Une minute de cette liaison : elle reste présente.
    let fin = Instant::now() + Duration::from_secs(45);
    while Instant::now() < fin {
        l.lire();
        assert_ne!(l.ami(&tom)["etat"], "absent", "une liaison lente n'est pas une absence");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn apparaitre_absent() {
    let _un = seul();
    let r = Relais::ouvrir(0);
    let (lea, tom) = (Pc::nouveau("Lea", &r), Pc::nouveau("Tom", &r));
    amis(&[&lea, &tom]);
    let (l, mut t) = (Launcher::ouvrir(&lea), Launcher::ouvrir(&tom));
    t.voit(10, &lea, "launcher");
    l.dire(json!({"k": "visible", "oui": false}));
    assert!(t.voit(10, &lea, "absent") < Duration::from_secs(3));
    std::thread::sleep(Duration::from_secs(3));
    let avant = r.passes(&lea.octets(), &tom.octets());
    t.dire(json!({"k": "inviter", "id": lea.id}));
    t.attendre(8, "absent", |t| t.phrase() == "club.absent");
    std::thread::sleep(Duration::from_secs(8));
    // Le choix survit au passage du launcher au jeu.
    drop(l);
    let mut jl = Jeu::heberger(&lea, Genre::Code);
    jl.dire("club\tlister");
    jl.recoit(3, "club\tmoi", &["visible=false"]);
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(r.passes(&lea.octets(), &tom.octets()), avant, "pas un paquet de plus vers Tom");
    jl.dire("club\tvisible\toui=true");
    jl.recoit(3, "club\tmoi", &["visible=true"]);
    t.attendre(10, "Léa revenue", |t| t.ami(&lea)["rejoindre"] == true);
}
