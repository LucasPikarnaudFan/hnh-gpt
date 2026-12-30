// SPDX-License-Identifier: GPL-3.0-or-later
//! Une soiree a deux programmes sur 127.0.0.1, par la seule interface C du jeu. Chacun a son dossier, son identite, son profil de mods et
//! son ordre du launcher. L'ami entre, prend un objet, devient membre de la campagne, passe un defi avec l'hote, accepte une mission. L'hote
//! s'en va le premier : l'ami a son dernier point, et continue la campagne sur son PC.

use hnh_apimods::ModDeclaratif;
use hnh_campagne::{Campagne, Coffre};
use hnh_contrat::{Exigences, JoueurId, lire_ligne};
use hnh_mods::{Changement, Portee, Profils, sceller};
use hnh_online::api::*;
use hnh_online::ordre::{MARQUE, VARIABLE, maintenant};
use hnh_online::modules::Permis;
use hnh_online::*;
use hnh_social::{Amis, Avatar, Catalogue, Personnage};
use serde_json::{Value, json};
use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// Posee pour l'autre programme : ce meme essai, cote ami.
const AMI: &str = "HNH_ESSAI_AMI";
/// L'hote, seul a garder ses mods ce soir-la. Le vrai programme n'a que la liste de sa construction.
const PERMIS: &str = "HNH_ESSAI_PERMIS";

fn permis(q: &JoueurId) -> bool {
    std::env::var(PERMIS).is_ok_and(|v| v == q.to_string())
}

const MOD: &str = "hnh.convoi";

/// Ce que le jeu fait a chaque image : dire ou il est, lire ses lignes.
struct Jeu {
    debut: Instant,
    pos: [f32; 3],
    lues: Vec<String>,
}

impl Jeu {
    /// L'ordre est dans le fichier que nomme HNH_ONLINE_ORDRE.
    fn ouvrir() -> Self {
        assert_eq!(ouvrir_avec(None, Permis(permis)), 0, "{}", Self::statut());
        Self { debut: Instant::now(), pos: [0.0; 3], lues: Vec::new() }
    }
    fn statut() -> String {
        let mut t = [0u8; 512];
        let n = unsafe { hnh_online_statut(t.as_mut_ptr().cast(), 512, 0) };
        String::from_utf8_lossy(&t[..n.max(0) as usize]).into_owned()
    }
    fn demande(&self, ligne: &str) {
        let l = CString::new(ligne).unwrap();
        assert_eq!(unsafe { hnh_online_demander(l.as_ptr()) }, 0, "{ligne}");
    }
    fn image(&mut self) {
        let temps_ms = self.debut.elapsed().as_millis() as u32;
        let etat = HnhEtat { temps_ms, pos: self.pos, sante: 1000, siege: -1, ..Default::default() };
        unsafe { hnh_online_envoyer_etat(&etat) };
        let mut t = vec![0u8; 8192];
        loop {
            let n = unsafe { hnh_online_ligne(t.as_mut_ptr().cast(), 8192) };
            if n <= 0 {
                break;
            }
            self.lues.push(String::from_utf8(t[..n as usize].to_vec()).unwrap());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    fn jusqu_a(&mut self, quoi: &str, mut f: impl FnMut(&[String]) -> bool) {
        let t = Instant::now();
        while !f(&self.lues) {
            assert!(t.elapsed() < Duration::from_secs(20), "attendu en vain : {quoi}\nlu : {:#?}\n{}", self.lues, Self::statut());
            self.image();
        }
    }
    /// Attend une ligne qui commence ainsi et contient cela ; rend la derniere.
    fn recoit(&mut self, debut: &str, dedans: &str) -> Value {
        let bonne = |l: &String| l.starts_with(debut) && l.contains(dedans);
        self.jusqu_a(&format!("{debut} {dedans}"), |l| l.iter().any(bonne));
        lire_ligne(self.lues.iter().rfind(|l| bonne(l)).unwrap()).unwrap().1
    }
    /// Accepte le partage ou l'ami est compte.
    fn accepter_les_parts(&mut self) {
        self.recoit("mission\tpart\t", "place=1");
        let version = self.recoit("mission\tparts\t", "")["version"].clone();
        self.demande(&format!("mission\taccepter\tversion={version}"));
    }
}

/// Le dossier d'un PC, comme le launcher le laisse.
fn dossier(d: PathBuf, nom: &str, modele: u32, un_mod: &Path) -> (PathBuf, JoueurId, Exigences) {
    for sous in ["social", "mods"] {
        fs::create_dir_all(d.join(sous)).unwrap();
    }
    fs::write(d.join(MARQUE), "").unwrap();
    let c = Catalogue { modeles: [0, 5].into(), ..Catalogue::default() };
    fs::write(d.join("social").join("catalogue.json"), serde_json::to_vec(&c).unwrap()).unwrap();
    Personnage { nom: nom.into(), avatar: Avatar { modele, ..Avatar::default() } }.enregistrer(&d.join("social"), &c).unwrap();
    let mut p = Profils::ouvrir(&d.join("mods"), "1", "1").unwrap();
    let lecteur = |o: &[u8]| ModDeclaratif::lire(std::str::from_utf8(o).unwrap()).map(|m| Portee { id: m.id().to_owned(), commune: m.module().is_some() });
    p.importer(un_mod, &lecteur).unwrap();
    p.creer("Convoi", None).unwrap();
    p.regler("Convoi", MOD, &Changement { actif: Some(true), confirme: true, ..Default::default() }).unwrap();
    p.activer("Convoi").unwrap();
    let exigences = p.exigences("Convoi").unwrap();
    let cle = identite::charger_ou_creer(&d.join("identite")).unwrap().0;
    (d, identite::joueur(&cle), exigences)
}

fn ordre(d: &Path, x: &Exigences, plus: Value) {
    let mut o = json!({
        "v": 1, "nom": "Soirée", "genre": "amis", "places": 2, "regles": {"combat": "cooperation", "passif_permis": false}, "campagne": null, "code": null,
        "profil": "Convoi", "exigences": x, "chemin": "ce_pc", "relais": null, "accord": false, "cree_a": maintenant(),
    });
    o.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone());
    fs::write(d.join("ordre.json"), o.to_string()).unwrap();
}

/// L'autre programme ne survit pas a cet essai.
struct Ami(Child);
impl Drop for Ami {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

/// Le mod d'exemple, reduit a un point ou il faut etre deux, a pied.
fn le_mod(d: &Path) -> PathBuf {
    let un_mod = d.join("convoi");
    fs::create_dir(&un_mod).unwrap();
    fs::copy("../exemples/convoi/mod.json", un_mod.join("mod.json")).unwrap();
    let defi = json!({
        "titre": "Convoi", "reussite": "Arrivés !", "points": [{"texte": "Arrivée", "x": 100, "y": 0, "z": 10, "rayon": 8}],
        "roles": [{"siege": "libre", "min": 2, "max": 4}], "recompense": {"argent": 500},
    });
    fs::write(un_mod.join("contenu.json"), json!({"api": "1.0.0", "id": MOD, "defi": defi}).to_string()).unwrap();
    sceller(&un_mod).unwrap();
    un_mod
}

/// Une partie sans mods relit quand meme le profil : un mod commun reste actif ici la ferait diverger. Un PC sans profil n'ouvre rien.
#[test]
fn un_mod_commun_de_trop_se_dit_avant_d_entrer() {
    let d = tempfile::tempdir().unwrap();
    let (a, moi, mut x) = dossier(d.path().join("a"), "Hôte", 0, &le_mod(d.path()));
    x.mods.clear();
    ordre(&a, &x, json!({"faire": "creer"}));
    let texte = fs::read_to_string(a.join("ordre.json")).unwrap();
    let vide = d.path().join("vide");
    fs::create_dir(&vide).unwrap();
    let essayer = |d: &Path, faire| {
        let o = hnh_contrat::Ordre { faire, ..hnh_contrat::Ordre::lire(&texte, maintenant()).unwrap() };
        hnh_online::modules::assembler(Some(d), &o, moi, Permis(|_| true)).err().map(|r| r.code)
    };
    for n in 0..2 {
        let faire = || if n == 0 { hnh_contrat::Faire::Creer } else { hnh_contrat::Faire::Rejoindre };
        assert_eq!(essayer(&a, faire()).as_deref(), Some("exigences.non"));
        assert_eq!(essayer(&vide, faire()), None);
    }
    assert!(!vide.join("mods").exists());
}

#[test]
fn une_soiree_a_deux_programmes() {
    let d = tempfile::tempdir().unwrap();
    let un_mod = le_mod(d.path());
    let (a, moi_a, exigences_a) = dossier(d.path().join("a"), "Hôte", 0, &un_mod);
    let (b, moi_b, exigences_b) = dossier(d.path().join("b"), "Ami", 5, &un_mod);
    // La partie est pour les amis de l'hote.
    Amis::ouvrir(&a.join("social")).ajouter(moi_b, "Ami").unwrap();
    let coffre = Coffre::ouvrir(&a.join("campagnes"), moi_a).unwrap();
    let campagne = coffre.creer("Nos soirées", "Hôte", &exigences_a, maintenant()).unwrap().campagne;

    ordre(&a, &exigences_a, json!({"faire": "creer", "campagne": campagne}));
    // SAFETY : Windows garde lui-meme l'environnement entre les fils.
    unsafe {
        std::env::set_var(VARIABLE, a.join("ordre.json"));
        std::env::set_var("HNH_ONLINE_LOCAL", "1");
    }
    // Personne n'est permis : ce profil-la n'ouvre rien, meme avec un ordre ecrit a la main.
    let texte = fs::read_to_string(a.join("ordre.json")).unwrap();
    assert_eq!(unsafe { hnh_online_ouvrir(std::ptr::null()) }, -2);
    assert!(Jeu::statut().starts_with("Tes mods sont coupés"), "{}", Jeu::statut());
    fs::write(a.join("ordre.json"), texte).unwrap();
    // SAFETY : comme plus haut.
    unsafe { std::env::set_var(PERMIS, moi_a.to_string()) };
    let mut h = Jeu::ouvrir();
    h.recoit("droits\tmoi", "mods=true");
    let code = h.recoit("invitation\tprete", "numero=1")["code"].clone();
    ordre(&b, &exigences_b, json!({"faire": "rejoindre", "code": code}));
    let l_autre = Command::new(std::env::current_exe().unwrap()).args(["l_ami", "--exact", "--nocapture"]).env(VARIABLE, b.join("ordre.json")).env(AMI, "1").spawn();
    let mut ami = Ami(l_autre.unwrap());
    h.recoit("entree\tdemande", "nom=\"Ami");
    h.demande(&format!("entree\toui\tid=\"{moi_b}\trole=\"membre"));
    h.recoit("joueur\tla", "nom=\"Ami");
    h.recoit("social\tapparence", "modele=5");

    // L'ami a pris l'objet : l'hote le voit, et ne l'a pas une deuxieme fois.
    h.recoit("monde\tpris", "modele=77");
    h.demande("monde\tprendre\tmodele=77\tx=4\ty=8\tz=12");
    h.recoit("refus\tobjet.pris", "");

    // Membre de la campagne, puis le defi du mod : l'hote voit les deux au point, et la caisse le dit.
    h.demande(&format!("campagne\tinviter\tjoueur=\"{moi_b}\tnom=\"Ami\trole=\"membre"));
    h.recoit("campagne\tmembre", "nom=\"Ami");
    h.pos = [100.0, 0.0, 10.0];
    h.recoit("mod:hnh.convoi\treussi", "etape=1");
    h.recoit("campagne\targent", "total=500");
    h.jusqu_a("la copie du defi", |_| coffre.copies(campagne).is_ok_and(|c| c.len() == 1 && c[0].a_jour));

    h.demande("mission\tproposer\tmission=\"colis");
    h.recoit("mission\tproposee", "");
    h.demande("mission\tpret\tpret=true\trole=\"eclaireur");
    h.accepter_les_parts();
    h.recoit("mission\taccord", "place=0");
    h.recoit("mission\taccord", "place=1");
    h.demande("mission\tdemarrer");
    h.recoit("mission\tdepart", "");
    h.demande("chat\tdire\ttexte=\"Bonne nuit");
    h.recoit("chat\tdit", "texte=\"Merci");

    // Il s'en va : son dernier point s'ecrit, et l'ami l'a avant que la partie se ferme.
    hnh_online_quitter();
    assert!(ami.0.wait().unwrap().success());
    let fin = coffre.courant(campagne).unwrap();
    assert_eq!(fin.motif, "Fin de partie");
    let chez_lui = Coffre::ouvrir(&b.join("campagnes"), moi_b).unwrap();
    let etat = chez_lui.lire(campagne, fin.id).unwrap().etat;
    assert_eq!(Campagne::de(&etat).unwrap().commun.argent, 500);
    assert!(etat.modules["monde"].etat.to_string().contains("77"));
    assert!(etat.modules["mission"].etat.to_string().contains("colis"));
    // Ce qu'il a joue ensuite est chez lui, et chez lui seulement.
    assert_eq!(coffre.courant(campagne).unwrap().id, fin.id);
    let suite = chez_lui.courant(campagne).unwrap();
    assert!(suite.par == moi_b && suite.seq > fin.seq, "{suite:?}");
    assert!(chez_lui.lire(campagne, suite.id).unwrap().etat.modules["monde"].etat.to_string().contains("78"));
}

/// L'autre programme. Sans sa variable, rien a faire.
#[test]
fn l_ami() {
    if std::env::var_os(AMI).is_none() {
        return;
    }
    let mut j = Jeu::ouvrir();
    j.recoit("etat\tneuf", "");
    j.recoit("droits\tmoi", "mods=false");
    j.recoit("joueur\tla", "nom=\"Hôte");
    j.demande("monde\tprendre\tmodele=77\tx=4\ty=8\tz=12");
    j.recoit("monde\tpris", "modele=77");
    j.recoit("campagne\tinvitation", "nom=\"Ami");
    j.demande("campagne\taccepter");
    j.pos = [102.0, 0.0, 10.0];
    j.recoit("mod:hnh.convoi\treussi", "etape=1");
    j.recoit("campagne\targent", "total=500");
    j.recoit("mission\tjoueur", "place=0");
    j.demande("mission\tpret\tpret=true\trole=\"porteur");
    j.accepter_les_parts();
    j.recoit("mission\tdepart", "");
    j.recoit("chat\tdit", "texte=\"Bonne nuit");
    j.demande("chat\tdire\ttexte=\"Merci");
    // L'hote s'en va, et personne ne le remplace. L'ami est membre de la campagne : il choisit de continuer ici, une version a part.
    j.recoit("annonce\thote.parti", "");
    j.demande("hote\ta_part");
    j.jusqu_a("sa version", |_| hnh_online_phase() == HOTE);
    j.recoit("annonce\treleve.a_part", "");
    j.demande("monde\tprendre\tmodele=78\tx=4\ty=8\tz=12");
    j.recoit("monde\tpris", "modele=78");
    hnh_online_quitter();
    // Le jeu, lui, ne s'arrete pas avec la partie : le dernier point a le temps de s'ecrire.
    std::thread::sleep(Duration::from_secs(1));
}
