// SPDX-License-Identifier: GPL-3.0-or-later
//! Le vrai `hnh-online.exe club`, dans son propre processus, par le relais imité de ce PC : ce que le launcher écrit et lit, et ce qui se
//! passe quand l'un des deux programmes s'arrête d'un coup. Puis les quatre programmes d'une soirée : deux launchers, deux jeux.
#[path = "../../essais/relais_d_essai.rs"]
mod relais;

use hnh_contrat::{Ordre, lire_ligne};
use liaison::club::Club as ClubDuJeu;
use liaison::identite::charger_ou_creer;
use liaison::modules::{Permis, assembler};
use liaison::reseau::Reglages;
use liaison::seance::executer;
use relais::Relais;
use serde_json::{Value, json};
use std::ffi::CString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

fn commande(racine: &Path, nom: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hnh-online"));
    c.args(["--dossier".as_ref(), racine.as_os_str(), nom.as_ref()]).env("HNH_ONLINE_LOCAL", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    c
}
/// Une commande courte, comme le launcher l'appelle.
fn appeler(racine: &Path, nom: &str, demande: &Value) -> Value {
    let mut p = commande(racine, nom).spawn().unwrap();
    writeln!(p.stdin.take().unwrap(), "{demande}").unwrap();
    let sortie = p.wait_with_output().unwrap();
    serde_json::from_slice(&sortie.stdout).unwrap()
}

struct Club {
    p: Child,
    vers: Option<ChildStdin>,
    de: Receiver<Value>,
    etat: Value,
    autres: Vec<Value>,
}
impl Club {
    fn ouvrir(racine: &Path, relais: &str) -> Self {
        let mut p = commande(racine, "club").spawn().unwrap();
        let (sortie, de) = channel();
        let lecture = BufReader::new(p.stdout.take().unwrap());
        std::thread::spawn(move || lecture.lines().map_while(Result::ok).all(|l| sortie.send(serde_json::from_str(&l).unwrap()).is_ok()));
        let mut c = Self { vers: p.stdin.take(), p, de, etat: Value::Null, autres: Vec::new() };
        c.dire(&json!({"chemin": "relais", "relais": relais, "accord": true}));
        c
    }
    fn dire(&mut self, quoi: &Value) {
        writeln!(self.vers.as_mut().unwrap(), "{quoi}").unwrap();
    }
    fn attendre(&mut self, secondes: u64, quoi: &str, mut f: impl FnMut(&Self) -> bool) -> Duration {
        let t = Instant::now();
        loop {
            while let Ok(l) = self.de.try_recv() {
                if l["r"]["etat"] == "club" { self.etat = l["r"].clone() } else { self.autres.push(l) }
            }
            if f(self) {
                println!("  {quoi} : {:.1} s", t.elapsed().as_secs_f64());
                return t.elapsed();
            }
            assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain : {quoi}\n{:#}\n{:#?}", self.etat, self.autres);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn etat_de(&self, id: &str) -> &str {
        self.etat["amis"].as_array().into_iter().flatten().find(|a| a["id"] == id).and_then(|a| a["etat"].as_str()).unwrap_or_default()
    }
    /// L'entrée se ferme : il finit tout seul.
    fn fermer(mut self) -> i32 {
        self.vers = None;
        self.p.wait().unwrap().code().unwrap()
    }
}
impl Drop for Club {
    fn drop(&mut self) {
        let _ = self.p.kill();
        let _ = self.p.wait();
    }
}

/// Le jeu, sans le jeu : ce même programme, dans son propre processus. Il n'appelle que les fonctions de `hnh_online_api.h`, à chaque image.
/// Celui qui héberge par le relais passe à côté d'elles : le relais de l'essai n'est pas en https, et l'ordre du launcher le veut.
#[test]
#[ignore = "lancé par les autres essais, dans son propre processus"]
fn jeu_d_essai() {
    if std::env::var_os("HNH_JEU_ESSAI").is_none() {
        return;
    }
    let par_le_relais = |f: &PathBuf| std::fs::read_to_string(f).unwrap().contains("http://127.0.0.1:");
    let hote = std::env::var_os("HNH_ONLINE_ORDRE").map(PathBuf::from).filter(par_le_relais).map(|f| {
        let racine = PathBuf::from(std::env::var_os("HNH_ONLINE_RACINE").unwrap());
        let ordre: Ordre = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        let (cle, id) = charger_ou_creer(&racine.join("identite")).unwrap();
        let club = ClubDuJeu::du_jeu(Some(&racine), Some(id));
        let a = assembler(Some(&racine), &ordre, id, Permis::default()).unwrap();
        (club, executer(ordre, cle, a, Reglages::lire()).unwrap())
    });
    let (envoyer, demandes) = channel();
    std::thread::spawn(move || std::io::stdin().lines().map_while(Result::ok).all(|l| envoyer.send(l).is_ok()));
    let (mut phase, mut t) = (u32::MAX, vec![0u8; 4097]);
    loop {
        match (demandes.try_recv(), &hote) {
            (Ok(l), Some((club, _))) => assert!(club.demander(lire_ligne(&l).unwrap().1)),
            (Ok(l), None) => {
                let rendu = match l.as_str() {
                    "ouvrir" => unsafe { liaison::hnh_online_ouvrir(std::ptr::null()) },
                    "quitter" => {
                        liaison::hnh_online_quitter();
                        0
                    }
                    _ => {
                        let l = CString::new(l).unwrap();
                        unsafe { liaison::hnh_online_demander(l.as_ptr()) }
                    }
                };
                println!("@rendu {rendu}");
            }
            (Err(TryRecvError::Disconnected), _) => return liaison::hnh_online_quitter(),
            (Err(TryRecvError::Empty), _) => (),
        }
        let p = hote.as_ref().map_or_else(|| liaison::hnh_online_phase(), |(_, p)| p.phase());
        if p != phase {
            phase = p;
            println!("@phase {p}");
        }
        while let Some(l) = match &hote {
            Some((club, _)) => club.ligne(|l| (true, l.to_owned())),
            None => match unsafe { liaison::hnh_online_ligne(t.as_mut_ptr().cast(), t.len() as u32) } {
                n if n > 0 => Some(std::str::from_utf8(&t[..n as usize]).unwrap().to_owned()),
                _ => None,
            },
        } {
            println!("@{l}");
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

struct Jeu {
    p: Child,
    vers: ChildStdin,
    de: Receiver<String>,
    lignes: Vec<String>,
}
impl Jeu {
    /// Comme le launcher : le dossier du Club, et l'ordre s'il ouvre ou rejoint une partie.
    fn lancer(racine: &Path, ordre: Option<&str>) -> Self {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "jeu_d_essai", "--ignored", "--nocapture"]).env("HNH_JEU_ESSAI", "1").env("HNH_ONLINE_LOCAL", "1").env("HNH_ONLINE_RACINE", racine);
        match ordre {
            Some(o) => c.env("HNH_ONLINE_ORDRE", o),
            None => c.env_remove("HNH_ONLINE_ORDRE"),
        };
        let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (sortie, de) = channel();
        let lecture = BufReader::new(p.stdout.take().unwrap());
        std::thread::spawn(move || lecture.lines().map_while(Result::ok).filter_map(|l| l.split_once('@').map(|x| x.1.to_owned())).all(|l| sortie.send(l).is_ok()));
        Self { vers: p.stdin.take().unwrap(), p, de, lignes: Vec::new() }
    }
    /// Un clic dans le menu. Tout ce qui suit est neuf.
    fn dire(&mut self, quoi: &str) {
        self.lignes.extend(self.de.try_iter());
        self.lignes.clear();
        writeln!(self.vers, "{quoi}").unwrap();
    }
    /// La dernière ligne de ce genre, sur ce joueur s'il est nommé, contient-elle tout cela ? (Les clés viennent dans n'importe quel ordre.)
    fn lu(&self, debut: &str, id: &str, avec: &[&str]) -> bool {
        let qui = format!("id=\"{id}");
        let mots = |l: &str, x: &str| l.split('\t').any(|m| m == x);
        self.lignes.iter().rfind(|l| l.starts_with(debut) && (id.is_empty() || mots(l, &qui))).is_some_and(|l| avec.iter().all(|x| mots(l, x)))
    }
    fn attendre(&mut self, secondes: u64, quoi: &str, f: impl Fn(&Self) -> bool) {
        let t = Instant::now();
        loop {
            self.lignes.extend(self.de.try_iter());
            if f(self) {
                return println!("  {quoi} : {:.1} s", t.elapsed().as_secs_f64());
            }
            assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain dans le jeu : {quoi}\n{:#?}", self.lignes);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Jeu {
    fn drop(&mut self) {
        let _ = self.p.kill();
        let _ = self.p.wait();
    }
}

/// B invite depuis son launcher, A accepte dans son jeu : tout passe par les vrais programmes et l'interface du menu, sans aucun code.
#[test]
fn deux_launchers_et_deux_jeux() {
    let r = Relais::ouvrir(0);
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ra, rb) = (a.path().join("a"), b.path().join("b"));
    let [ia, ib] = [(&ra, "Lea"), (&rb, "Tom")].map(|(r, nom)| {
        assert_eq!(appeler(r, "moi-nommer", &json!({"nom": nom}))["ok"], true);
        appeler(r, "moi", &json!({}))["r"]["id"].as_str().unwrap().to_owned()
    });
    assert_eq!(appeler(&ra, "ami-ajouter", &json!({"id": ib}))["ok"], true);
    assert_eq!(appeler(&rb, "ami-ajouter", &json!({"id": ia}))["ok"], true);
    let (mut ca, mut cb) = (Club::ouvrir(&ra, &r.adresse), Club::ouvrir(&rb, &r.adresse));
    ca.attendre(15, "les deux launchers se voient", |c| c.etat_de(&ib) == "launcher");

    // A joue déjà, dans une partie restée sur son PC : son menu montre ses amis, et B voit qu'il joue.
    let sans = |r: &Path| appeler(r, "profils", &json!({}))["r"].as_array().unwrap().iter().find(|p| p["sans_mods"] == true).unwrap()["nom"].clone();
    let creer = |r: &Path, chemin: &str, relais: Value| {
        let o = appeler(r, "ordre-creer", &json!({"nom": "Partie d'essai", "genre": "code", "places": 4, "profil": sans(r), "chemin": chemin, "relais": relais, "accord": true}));
        o["r"]["ordre"].as_str().unwrap_or_else(|| panic!("{o}")).to_owned()
    };
    let mut ja = Jeu::lancer(&ra, Some(&creer(&ra, "ce_pc", Value::Null)));
    ja.dire("ouvrir");
    ja.attendre(20, "A joue sur son PC", |j| j.lu("phase", "", &["phase 2"]));
    ja.dire("club\tlister");
    ja.attendre(8, "la liste dans le menu", |j| j.lu("club\tmoi", &ia, &["nom=\"Lea", "visible=true"]) && j.lu("club\tami", &ib, &["nom=\"Tom", "etat=\"launcher"]) && j.lu("club\tfin", "", &[]));
    cb.attendre(8, "B voit A en jeu", |c| c.etat_de(&ia) == "en_jeu");

    // Le launcher de A s'arrête d'un coup : le menu le dit, le jeu continue ; rouvert, tout revient.
    ca.p.kill().unwrap();
    drop(ca);
    ja.attendre(8, "launcher fermé, dit dans le menu", |j| j.lu("refus\tclub.ferme", "", &[]));
    let mut ca = Club::ouvrir(&ra, &r.adresse);
    ja.lignes.clear();
    ja.attendre(10, "launcher rouvert, B revenu dans le menu", |j| j.lu("club\tami", &ib, &["etat=\"launcher"]));

    // Le premier clic de B : sa partie n'est pas ouverte, son launcher l'ouvre. Il n'y en a pas de deuxième.
    cb.dire(&json!({"k": "inviter", "id": ia}));
    cb.attendre(8, "le launcher de B ouvre sa partie", |c| c.autres.iter().any(|l| l["r"]["etat"] == "partir" && l["r"]["quoi"]["k"] == "creer"));
    let ordre = creer(&rb, "relais", "https://relais.essai/".into());
    std::fs::write(&ordre, std::fs::read_to_string(&ordre).unwrap().replace("https://relais.essai/", &r.adresse)).unwrap();
    let mut jb = Jeu::lancer(&rb, Some(&ordre));
    jb.attendre(20, "la partie de B est ouverte", |j| j.lu("phase", "", &["phase 2"]));
    ja.attendre(15, "l'invitation est dans le menu de A", |j| j.lu("club\tinvitation", &ib, &["sens=\"recue", "etat=\"attend"]));
    ca.attendre(5, "et dans son launcher", |c| c.etat["invitations"].as_array().is_some_and(|l| l.iter().any(|i| i["id"] == *ib && i["etat"] == "attend")));

    // Le deuxième clic, celui de A.
    ja.dire(&format!("club\taccepter\tid=\"{ib}"));
    ja.attendre(8, "le menu de A part chez B", |j| j.lu("club\tpartir", &ib, &["nom=\"Tom"]));
    jb.dire("club\tlister");
    ja.dire("quitter");
    ja.dire("ouvrir");
    ja.attendre(20, "A est dans la partie", |j| j.lu("phase", "", &["phase 4"]));
    jb.attendre(10, "B le voit dans sa partie", |j| j.lu("club\tami", &ia, &["etat=\"dans_la_partie"]));
    assert!(ja.lignes.iter().chain(&jb.lignes).all(|l| !l.contains("HNH1")), "aucun code n'arrive jusqu'au menu");

    // A quitte : son menu voit encore ses amis, la partie de B reste ouverte, et un clic l'y ramène.
    ja.dire("quitter");
    ja.dire("club\tlister");
    ja.attendre(30, "après « Quitter », la partie de B se voit encore", |j| j.lu("club\tami", &ib, &["partie=\"ouverte", "rejoindre=true"]));
    ja.dire(&format!("club\trejoindre\tid=\"{ib}"));
    ja.attendre(8, "rejoindre d'un clic", |j| j.lu("club\tpartir", &ib, &[]));
    ja.dire("ouvrir");
    ja.attendre(20, "A est revenu", |j| j.lu("phase", "", &["phase 4"]));

    // Le jeu de B s'arrête d'un coup : son launcher reprend la ligne, A apprend qu'il n'y a plus de partie.
    drop(jb);
    cb.attendre(15, "le launcher de B reprend la main", |c| c.etat["jeu_tient"] == false && c.etat["en_ligne"] == true);
    ja.dire("quitter");
    ja.dire("club\tlister");
    ja.attendre(30, "A voit B sans partie", |j| j.lu("club\tami", &ib, &["partie=\"aucune"]));
}

#[test]
fn le_launcher_ouvre_ferme_et_s_arrete_d_un_coup() {
    let r = Relais::ouvrir(0);
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ra, rb) = (a.path().join("a"), b.path().join("b"));
    let (ia, ib) = (appeler(&ra, "moi", &json!({})), appeler(&rb, "moi", &json!({})));
    let (ia, ib) = (ia["r"]["id"].as_str().unwrap().to_owned(), ib["r"]["id"].as_str().unwrap().to_owned());
    let (mut ca, mut cb) = (Club::ouvrir(&ra, &r.adresse), Club::ouvrir(&rb, &r.adresse));
    ca.attendre(10, "liste vide", |c| c.etat["en_ligne"] == true && c.etat["amis"].as_array().is_some_and(Vec::is_empty));
    // Une liste changée par une autre commande du launcher se voit aussi.
    ca.dire(&json!({"k": "ajouter", "id": ib}));
    assert_eq!(appeler(&rb, "ami-ajouter", &json!({"id": ia, "nom": "Lea"}))["ok"], true);
    ca.attendre(15, "B est là", |c| c.etat_de(&ib) == "launcher");
    cb.attendre(15, "A est là", |c| c.etat_de(&ia) == "launcher");
    // Un deuxième launcher ne prend pas la place du premier.
    let mut double = Club::ouvrir(&ra, &r.adresse);
    double.attendre(10, "déjà ouvert", |c| c.autres.iter().any(|l| l["refus"]["code"] == "club.deja"));
    assert_eq!(double.fermer(), 1);
    // Fermé : l'ami l'apprend aussitôt.
    assert_eq!(cb.fermer(), 0);
    assert!(ca.attendre(10, "B parti", |c| c.etat_de(&ib) == "absent") < Duration::from_secs(3));
    // Tué : Windows rend ses verrous, il se rouvre tout de suite, et l'ami le revoit.
    let mut cb = Club::ouvrir(&rb, &r.adresse);
    ca.attendre(15, "B revenu", |c| c.etat_de(&ib) == "launcher");
    cb.p.kill().unwrap();
    drop(cb);
    let mut cb = Club::ouvrir(&rb, &r.adresse);
    cb.attendre(15, "B rouvert après un arrêt brutal", |c| c.etat_de(&ia) == "launcher");
    let _ = cb.fermer();
}

#[test]
fn sans_accord_ou_par_un_autre_relais_rien_ne_s_ouvre() {
    let d = tempfile::tempdir().unwrap();
    let racine = d.path().join("a");
    let cas = [
        (json!({"chemin": "relais", "relais": "http://127.0.0.1:9/", "accord": false}), "ordre.accord"),
        (json!({"chemin": "relais", "relais": "https://relais.essai/", "accord": true}), "chemin.interdit"),
        (json!({"chemin": "direct", "relais": null, "accord": true}), "ordre.accord"),
        (json!({"chemin": "relais", "relais": "http://127.0.0.1:9/", "accord": true, "autre": 1}), "club.demande"),
    ];
    for (demande, code) in cas {
        let r = appeler(&racine, "club", &demande);
        assert_eq!(r["refus"]["code"], code, "{r}");
    }
}
