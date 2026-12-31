// SPDX-License-Identifier: GPL-3.0-or-later
//! Le HNH Club : qui est là, entre amis qui se sont ajoutés tous les deux, les invitations et les demandes d'ami. Aucun serveur à nous.
//! Le relais ne remet les paquets d'une clé qu'à sa prise la plus neuve : un seul programme de ce PC tient donc la ligne. C'est la
//! bibliothèque du jeu pendant une partie en ligne, et le launcher (`hnh-online.exe club`) le reste du temps. L'autre montre ce que le
//! premier sait, et lui passe les clics de son joueur (`fichiers`).

pub mod cahier;
#[cfg(test)]
mod essais;
pub mod fichiers;
mod phrases;

pub use cahier::nom_par_defaut;
use crate::ordre::maintenant;
use crate::reseau::Partie;
use crate::reseau::salon::{Route, club as fil};
use cahier::{Action, Avis, Cahier, Dits, Issue, Ms, Sens, Soiree, Suite, Tableau, VueAmi};
use fichiers::{Souvenirs, Verrou};
use hnh_contrat::{Chemin, EDITION, Faire, Genre, JoueurId, Ordre, Refus, Regles, ecrire_ligne, nom_propre};
use hnh_social::{Amis, Blocages, Personnage, bloquer};
use iroh::SecretKey;
use phrases::Phrase;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

/// Le module de ses lignes entre le jeu et la bibliothèque.
pub const MODULE: &str = "club";
/// Posée par le launcher à chaque lancement en ligne : le dossier de HNH Online.
pub const VARIABLE: &str = "HNH_ONLINE_RACINE";
const BATTRE: Duration = Duration::from_millis(100);
const RELIRE: Ms = 1_000;
/// Un passage chez un ami attend la fin d'une mission ou d'une scène, puis se périme.
const PASSAGE: Duration = Duration::from_secs(300);
/// Une demande que l'autre programme n'a pas prise.
const PRISE: Duration = Duration::from_secs(4);
const LIGNES_MAX: usize = 1024;
/// Clics en attente d'un même joueur.
const CLICS_MAX: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Launcher,
    Jeu,
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// L'ordre prêt pour entrer chez un ami, ou pour ouvrir ma partie.
struct Passage {
    id: JoueurId,
    ordre: Ordre,
    nom: String,
    fin: Instant,
}

/// Ce que le jeu a déjà lu : seul ce qui change lui est redit.
#[derive(Default)]
struct Ecran {
    /// Il a demandé la liste au moins une fois : un menu qui ne connaît pas le Club ne reçoit rien.
    ouvert: bool,
    /// Il la redemande : tout lui est redit.
    tout: bool,
    ferme: bool,
    moi: Option<Value>,
    amis: BTreeMap<JoueurId, VueAmi>,
    autres: BTreeMap<JoueurId, (&'static str, String)>,
    invitations: BTreeMap<(JoueurId, Sens), (Issue, String)>,
    /// L'heure de la dernière phrase dite, celles du Club et celles de ce programme.
    dits: [u64; 2],
    lignes: VecDeque<String>,
}

/// Le travail lent du Club, sur son fil : fichiers et passerelle.
#[derive(Default)]
struct Atelier {
    listes: Option<[Option<(SystemTime, u64)>; 3]>,
    relu: Ms,
    garde: Souvenirs,
    miroir_lu: Option<(SystemTime, u64)>,
    /// Le miroir laissé par l'autre avant que je tienne la ligne, et quand je l'ai vu ainsi.
    perime: Option<(Option<(SystemTime, u64)>, Instant)>,
    tenait: bool,
    ferme: bool,
    montre: Option<Tableau>,
    confiees: Vec<(PathBuf, Instant)>,
}

pub struct Club {
    /// Rien : le launcher n'a pas donné le dossier, ou il n'est pas bon. Le Club dit alors « launcher fermé ».
    racine: Option<PathBuf>,
    role: Role,
    debut: Instant,
    cahier: Mutex<Cahier>,
    pub(crate) reveil: Notify,
    /// Le jeu : il tient la ligne. Le launcher : le jeu la tient.
    ligne: Mutex<Option<Verrou>>,
    jeu_tient: AtomicBool,
    /// Le jeu tourne avec la bibliothèque en ligne : il peut recevoir un départ.
    #[allow(dead_code)]
    present: Option<Verrou>,
    jeu_present: AtomicBool,
    launcher_present: AtomicBool,
    jeu_dit: AtomicBool,
    miroir: Mutex<Option<Tableau>>,
    clics: Mutex<Vec<Value>>,
    /// Les phrases de ce programme, quand l'autre tient la ligne ou n'est pas là.
    ici: Mutex<Dits>,
    atelier: Mutex<Atelier>,
    ecran: Mutex<Ecran>,
    /// Vers le launcher : une partie à ouvrir ou à rejoindre.
    departs: Mutex<Vec<Action>>,
    /// Les invitations confiées au jeu qui va démarrer : une partie annulée les reprend.
    promises: Mutex<Vec<(JoueurId, PathBuf)>>,
    /// La dernière partie ouverte dans ce jeu, par quelque chemin que ce soit : la suivante se fait sur elle.
    modele: Mutex<Option<Ordre>>,
    /// Le relais que le joueur a accepté pour le Club, dans son launcher.
    relais: Mutex<Option<String>>,
    passage: Mutex<Option<Passage>>,
    fin: AtomicBool,
}

impl Club {
    fn nouveau(racine: Option<PathBuf>, role: Role, moi: JoueurId) -> Arc<Self> {
        let racine = racine.filter(|r| std::fs::create_dir_all(r.join("club")).is_ok());
        let present = racine.as_ref().filter(|_| role == Role::Jeu).and_then(|r| fichiers::prendre(&r.join("club").join("jeu.present")));
        let c = Arc::new(Self {
            cahier: Mutex::new(Cahier::nouveau(moi, EDITION, millis())),
            racine, role, present, debut: Instant::now(), reveil: Notify::new(), ligne: Mutex::default(), jeu_tient: AtomicBool::new(false), jeu_present: AtomicBool::new(false), launcher_present: AtomicBool::new(false),
            jeu_dit: AtomicBool::new(role == Role::Jeu), miroir: Mutex::default(), clics: Mutex::default(), ici: Mutex::default(), atelier: Mutex::default(), ecran: Mutex::default(),
            departs: Mutex::default(), promises: Mutex::default(), modele: Mutex::default(), relais: Mutex::default(), passage: Mutex::default(), fin: AtomicBool::new(false),
        });
        c.se_souvenir();
        c
    }
    fn sous(&self, nom: &str) -> Option<PathBuf> {
        Some(self.racine.as_ref()?.join("club").join(nom))
    }
    fn ms(&self) -> Ms {
        self.debut.elapsed().as_millis() as u64
    }
    fn cahier(&self) -> MutexGuard<'_, Cahier> {
        let mut c = verrou(&self.cahier);
        c.il_est(self.ms(), millis());
        c
    }

    // ---- celui du jeu ----

    /// Un seul par dossier dans ce programme : avec ou sans partie, c'est le même. Il vit sur son fil, tant que quelqu'un s'en sert.
    pub fn du_jeu(racine: Option<&Path>, moi: Option<JoueurId>) -> Arc<Self> {
        static TOUS: Mutex<Vec<(Option<PathBuf>, Weak<Club>)>> = Mutex::new(Vec::new());
        let racine = racine.map(Path::to_owned);
        let mut tous = verrou(&TOUS);
        tous.retain(|(_, c)| c.strong_count() > 0);
        if let Some(c) = tous.iter().find(|(r, _)| *r == racine).and_then(|(_, c)| c.upgrade()) {
            return c;
        }
        let moi = moi.or_else(|| crate::identite::charger_ou_creer(&racine.as_ref()?.join("identite")).ok().map(|(_, q)| q));
        let c = Self::nouveau(racine.clone().filter(|_| moi.is_some()), Role::Jeu, moi.unwrap_or(JoueurId([0; 32])));
        tous.push((racine, Arc::downgrade(&c)));
        let faible = Arc::downgrade(&c);
        let _ = std::thread::Builder::new().name("hnh-club".into()).spawn(move || {
            while let Some(c) = faible.upgrade() {
                c.battre();
                drop(c);
                std::thread::sleep(BATTRE);
            }
        });
        c
    }

    /// Cette partie passe par le relais : le Club se sert de sa prise, et mes amis voient qu'elle est ouverte.
    pub(crate) fn suivre(p: &Arc<Partie>, racine: &Path, ordre: &Ordre) {
        let c = Self::du_jeu(Some(racine), Some(p.moi()));
        c.retenir(ordre);
        p.suivre_le_club(c);
    }
    fn retenir(&self, ordre: &Ordre) {
        *verrou(&self.modele) = Some(Ordre { code: None, reprise: false, campagne: None, ..ordre.clone() });
    }
    pub(crate) fn soiree(&self, s: Option<Soiree>) {
        self.cahier().soiree(s);
    }
    pub(crate) fn attendu(&self, qui: &JoueurId) -> bool {
        self.cahier().attendu(qui)
    }

    /// Ce programme prend la ligne, et relit ce que l'autre a laissé.
    pub(crate) fn prendre_la_ligne(self: &Arc<Self>) -> Ligne {
        // Avant de la prendre : dès qu'elle est à moi, l'écran montre mon carnet. Vide, il dirait tous mes amis absents.
        let laisse = self.laisse_par_le_launcher();
        self.cahier().reprendre(&laisse);
        if self.role == Role::Jeu {
            *verrou(&self.ligne) = self.sous("jeu.verrou").and_then(|f| fichiers::prendre(&f));
        }
        self.se_souvenir();
        let mut c = self.cahier();
        // Avant le premier mot : un ami lirait « launcher ouvert » de quelqu'un qui joue.
        c.jouer(self.role == Role::Jeu);
        // Encore : ce carnet me croyait peut-être caché jusqu'à cette relecture.
        c.reprendre(&laisse);
        drop(c);
        Ligne(self.clone())
    }
    /// Mes amis, tels que le launcher de ce PC les montre. Rien s'il est fermé, ou s'il n'a rien récrit depuis ma partie précédente : mon carnet en sait
    /// alors plus que lui.
    fn laisse_par_le_launcher(&self) -> Vec<VueAmi> {
        let (Some(f), Some(present)) = (self.sous("launcher.json"), self.sous("launcher.present")) else { return Vec::new() };
        let vieux = verrou(&self.atelier).perime.is_some_and(|(m, _)| m == fichiers::marque(&f));
        if self.role != Role::Jeu || vieux || !fichiers::occupe(&present) {
            return Vec::new();
        }
        fichiers::lire::<Tableau>(&f).map(|vu| vu.amis).unwrap_or_default()
    }
    fn tient(&self) -> bool {
        match self.role {
            Role::Launcher => !self.jeu_tient.load(SeqCst),
            Role::Jeu => verrou(&self.ligne).is_some(),
        }
    }

    // ---- le fil du réseau (`reseau::salon::club`) ----

    pub(crate) fn en_ligne(&self, oui: bool) {
        self.cahier().en_ligne(oui);
    }
    pub(crate) fn frappe(&self, qui: &JoueurId) -> bool {
        self.cahier().frappe(qui)
    }
    pub(crate) fn recu(&self, qui: &JoueurId, octets: &[u8]) -> Option<Vec<u8>> {
        self.cahier().recu(qui, octets)
    }
    pub(crate) fn a_dire(&self, places: usize) -> Vec<(JoueurId, Vec<u8>, Suite)> {
        self.cahier().a_dire(places)
    }
    pub(crate) fn reponse(&self, qui: &JoueurId, suite: Suite, octets: Option<&[u8]>) {
        self.cahier().reponse(qui, suite, octets);
    }
    pub(crate) fn adieux(&self) -> Vec<(JoueurId, Vec<u8>)> {
        self.cahier().adieux()
    }
    pub(crate) fn adieux_dus(&self) -> Option<Vec<(JoueurId, Vec<u8>)>> {
        self.cahier().adieux_dus()
    }
    /// Le launcher se ferme, et le jeu ne prend pas la suite : les amis doivent le savoir.
    pub(crate) fn dit_adieu(&self) -> bool {
        self.fin.load(SeqCst) && !self.jeu_tient.load(SeqCst)
    }

    // ---- les listes et les souvenirs ----

    fn se_souvenir(&self) {
        let Some(f) = self.sous("souvenirs.json") else { return };
        let s: Souvenirs = fichiers::lire(&f).unwrap_or_default();
        let mut a = verrou(&self.atelier);
        {
            let mut c = self.cahier();
            c.souvenirs(s.vus.clone(), s.demandes.clone(), s.rencontres.clone(), s.invitations.clone());
            c.se_montrer(!s.cache);
            // Relu, pas cliqué : celui qui tenait la ligne a déjà dit au revoir. Le redire montrerait à mes amis que je suis là.
            let _ = c.adieux_dus();
        }
        (a.garde, a.listes) = (s, None);
        self.relire_les_listes(&mut a);
    }
    fn relire_les_listes(&self, a: &mut Atelier) {
        let Some(social) = self.racine.as_ref().map(|r| r.join("social")) else { return };
        let marques = ["amis.jsonl", "blocages.jsonl", "personnage.json"].map(|n| fichiers::marque(&social.join(n)));
        if a.listes == Some(marques) {
            return;
        }
        let (amis, bloques) = (Amis::ouvrir(&social), Blocages::ouvrir(&social));
        // Une liste illisible n'est pas une liste vide : on garde l'ancienne.
        if amis.lisible().is_err() || bloques.lisible().is_err() {
            return;
        }
        let l = amis.tous().map(|(q, n)| (*q, n.to_owned())).collect();
        self.cahier().listes(Personnage::lire(&social).nom, l, bloques.tous().map(|(q, _)| *q).collect(), a.garde.ecartes.iter().copied().collect());
        a.listes = Some(marques);
        self.reveil.notify_one();
    }
    fn garder(&self, a: &mut Atelier) {
        let Some(f) = self.sous("souvenirs.json") else { return };
        let s = {
            let c = self.cahier();
            let (demandes, rencontres, invitations) = c.a_garder();
            Souvenirs { cache: !c.est_visible(), vus: c.vus().clone(), ecartes: a.garde.ecartes.clone(), demandes: demandes.to_vec(), rencontres: rencontres.to_vec(), invitations: invitations.to_vec() }
        };
        // Une heure plus neuve de quelques minutes ne vaut pas une écriture.
        let g = &a.garde;
        let memes = s.vus.len() == g.vus.len() && s.vus.iter().zip(&g.vus).all(|((p, x), (q, y))| p == q && x.abs_diff(*y) < 300);
        let sans = |s: &Souvenirs| Souvenirs { vus: BTreeMap::new(), ..s.clone() };
        if !(memes && sans(&s) == sans(g)) && fichiers::ecrire(&f, &s) {
            a.garde = s;
        }
    }

    // ---- toutes les cent millisecondes ----

    pub fn battre(&self) {
        let clics = std::mem::take(&mut *verrou(&self.clics));
        let Some(club) = self.racine.as_ref().map(|r| r.join("club")) else {
            clics.into_iter().for_each(|q| self.traiter(q));
            return self.montrer();
        };
        let (moi, lui) = if self.role == Role::Jeu { ("jeu", "launcher") } else { ("launcher", "jeu") };
        // Regardés avant la ligne, que le jeu peut rendre pendant ce passage. Si je la tiens encore ensuite, ce miroir date d'avant.
        let f = club.join(format!("{lui}.json"));
        let marque = fichiers::marque(&f);
        self.launcher_present.store(self.role == Role::Jeu && fichiers::occupe(&club.join("launcher.present")), SeqCst);
        let mut a = verrou(&self.atelier);
        if self.ms() >= a.relu + RELIRE {
            a.relu = self.ms();
            self.relire_les_listes(&mut a);
            self.noter_les_noms();
        }
        if self.role == Role::Launcher {
            self.jeu_present.store(fichiers::occupe(&club.join("jeu.present")), SeqCst);
            let tenait = self.jeu_tient.swap(fichiers::occupe(&club.join("jeu.verrou")), SeqCst);
            if tenait != self.jeu_tient.load(SeqCst) {
                a.miroir_lu = None;
                if !tenait {
                    self.cahier().confie();
                }
            }
            self.cahier().jouer(self.jeu_dit.load(SeqCst) || self.jeu_present.load(SeqCst));
        }
        // La ligne revient au launcher : d'abord relire ce que le jeu a laissé. Une demande faite avant effacerait les joueurs qu'il a croisés.
        let revient = self.role == Role::Launcher && self.tient() && !a.tenait;
        a.tenait = self.tient();
        drop(a);
        if revient {
            self.se_souvenir();
            // Mes amis restent à l'écran comme le jeu les montrait, le temps que chacun me réponde.
            let laisse = verrou(&self.miroir).take();
            if let Some(vu) = laisse {
                self.cahier().reprendre(&vu.amis);
            }
        }
        clics.into_iter().for_each(|q| self.traiter(q));
        for q in fichiers::recevoir(&club.join(format!("vers-{moi}"))) {
            self.obeir(q);
        }
        let tient = self.tient();
        let mut a = verrou(&self.atelier);
        // Plus de launcher, et plus de partie : ce jeu ne sait plus qui est là, et son carnet date.
        let ferme = !tient && self.ferme();
        let seul = ferme && !a.ferme;
        a.ferme = ferme;
        if tient || ferme {
            a.perime = Some((marque, Instant::now()));
        }
        if tient {
            *verrou(&self.miroir) = None;
            let actions = self.cahier().actions();
            for x in actions {
                self.agir(x, &club);
            }
            self.garder(&mut a);
        } else if ferme {
            *verrou(&self.miroir) = None;
        } else {
            // Le miroir d'avant la partie montrerait une vieille invitation. Le neuf vient dans l'instant ; sinon, celui-là vaut mieux que rien.
            let vieux = a.perime.is_some_and(|(m, vu)| m == marque && vu.elapsed() < PRISE);
            if !vieux && (marque != a.miroir_lu || verrou(&self.miroir).is_none())
                && let Some(vu) = fichiers::lire(&f)
            {
                *verrou(&self.miroir) = Some(vu);
                a.miroir_lu = marque;
            }
        }
        self.surveiller(&mut a);
        // Ce que l'autre programme a besoin de voir : seulement de celui qui tient la ligne.
        let vu = tient.then(|| self.voir());
        if vu.is_some() && a.montre != vu && vu.as_ref().is_some_and(|v| fichiers::ecrire(&club.join(format!("{moi}.json")), v)) {
            a.montre = vu;
        } else if !tient {
            a.montre = None;
        }
        drop(a);
        if seul {
            self.se_souvenir();
            self.cahier().ne_sait_plus();
        }
        self.montrer();
    }

    /// Ce qui n'aboutit pas se dit : une demande que l'autre programme n'a pas prise, un départ que le jeu n'a pas pu suivre à temps.
    fn surveiller(&self, a: &mut Atelier) {
        let avant = a.confiees.len();
        let mut muettes = 0;
        a.confiees.retain(|(f, depuis)| {
            let tard = f.exists() && depuis.elapsed() > PRISE;
            if tard && std::fs::remove_file(f).is_ok() {
                muettes += 1;
            }
            f.exists() && !tard
        });
        if avant > 0 && muettes > 0 {
            self.dire_ici(&phrases::LAUNCHER_MUET, "");
        }
        let perime = verrou(&self.passage).take_if(|p| Instant::now() > p.fin);
        if let Some(p) = perime {
            self.dire_ici(&phrases::TROP_TARD, &p.nom);
            // « Recommence », dit cette phrase : si le launcher gardait la demande, le même clic n'ouvrirait plus rien.
            self.demander(json!({"k": "annuler", "id": p.id}));
        }
    }

    /// Un ami ajouté par son identifiant seul prend le nom qu'il s'est choisi, une fois pour toutes.
    fn noter_les_noms(&self) {
        let Some(social) = self.racine.as_ref().filter(|_| self.tient()).map(|r| r.join("social")) else { return };
        let appris = self.cahier().noms_appris();
        if !appris.is_empty() {
            let mut amis = Amis::ouvrir(&social);
            for (q, nom) in appris {
                let _ = amis.lisible().and_then(|()| amis.ajouter(q, &nom));
            }
        }
    }

    /// Ce que ce programme montre : ce qu'il sait, ou ce que sait celui qui tient la ligne.
    fn voir(&self) -> Tableau {
        let vu = if self.tient() { None } else { verrou(&self.miroir).clone() };
        vu.unwrap_or_else(|| self.cahier().tableau())
    }
    /// Le jeu, sans partie en ligne et sans launcher : personne ne sait qui est là. Un miroir pas encore lu ne le dit pas : juste après une partie, le
    /// launcher est ouvert et prend les demandes avant d'avoir récrit le sien.
    fn ferme(&self) -> bool {
        self.role == Role::Jeu && !self.tient() && !self.launcher_present.load(SeqCst)
    }
    fn dire_ici(&self, p: &Phrase, nom: &str) {
        verrou(&self.ici).dire(millis(), p.code, p.mots(nom));
    }

    // ---- ce que le joueur demande ----

    /// Un clic, du launcher ou du jeu. Rend la main tout de suite. Faux : trop de clics en attente.
    pub fn demander(&self, quoi: Value) -> bool {
        let mut l = verrou(&self.clics);
        let place = l.len() < CLICS_MAX;
        if place {
            l.push(quoi);
        }
        place
    }

    /// Fait ici si ce programme tient la ligne, sinon confié à l'autre.
    fn traiter(&self, quoi: Value) {
        if self.role == Role::Jeu && quoi["k"] == "annuler" && let Some(q) = quoi["id"].as_str().and_then(identifiant) {
            // Le départ est gardé dans ce jeu, même quand le launcher tient la ligne : ma prochaine partie inviterait encore cet ami…
            self.cahier().annuler(&q);
            // … et le joueur lirait, cinq minutes après avoir annulé, que ce départ a trop attendu.
            verrou(&self.passage).take_if(|p| p.id == q);
        }
        let boite = if self.role == Role::Jeu { "vers-launcher" } else { "vers-jeu" };
        match quoi["k"].as_str() {
            Some("lister") => {
                let mut e = verrou(&self.ecran);
                (e.ouvert, e.tout) = (true, true);
            }
            Some("jeu") => self.jeu_dit.store(quoi["oui"] == true, SeqCst),
            _ if self.ferme() => self.dire_ici(&phrases::LAUNCHER_FERME, ""),
            _ if self.tient() => self.obeir(quoi),
            _ => match self.sous(boite).and_then(|b| fichiers::envoyer(&b, quoi, None)) {
                Some(f) => verrou(&self.atelier).confiees.push((f, Instant::now())),
                None => self.dire_ici(&phrases::PANNE, ""),
            },
        }
    }

    fn obeir(&self, quoi: Value) {
        let k = quoi["k"].as_str().unwrap_or_default();
        // L'autre programme a fait le chemin, il reste à partir.
        if let ("partir", Ok(x)) = (k, Action::deserialize(&quoi["quoi"])) {
            if let Some(r) = quoi["relais"].as_str() {
                *verrou(&self.relais) = Some(r.to_owned());
            }
            return self.partir(x);
        }
        let texte = quoi["id"].as_str().unwrap_or_default();
        let qui = identifiant(texte);
        if let ("inviter_plus_tard", Some(qui)) = (k, qui) {
            return self.cahier().inviter_plus_tard(&qui);
        }
        if !self.tient() {
            // La ligne a changé de main pendant le trajet.
            return self.traiter(quoi);
        }
        match (k, qui) {
            ("visible", _) => self.cahier().se_montrer(quoi["oui"] == true),
            ("inviter", Some(q)) => self.cahier().inviter(&q),
            ("accepter", Some(q)) => self.cahier().accepter(&q),
            ("refuser", Some(q)) => self.cahier().refuser(&q),
            ("rejoindre", Some(q)) => self.cahier().rejoindre(&q),
            ("annuler", Some(q)) => {
                self.cahier().annuler(&q);
                verrou(&self.promises).retain(|(qui, f)| *qui != q || std::fs::remove_file(f).is_err() && f.exists());
            }
            ("ajouter" | "ecarter" | "retirer" | "bloquer" | "debloquer", Some(q)) => {
                if let Err(r) = self.classer(k, q, quoi["nom"].as_str().unwrap_or_default()) {
                    // La phrase de la liste : pleine, illisible, disque.
                    self.cahier().dire_tel_quel(&r.texte);
                }
            }
            ("ajouter", None) => self.cahier().dire(&phrases::IDENTIFIANT, ""),
            _ => self.cahier().dire(&phrases::INCONNUE, ""),
        }
        self.reveil.notify_one();
    }

    /// Les listes de ce PC : ami, écarté, bloqué.
    fn classer(&self, k: &str, qui: JoueurId, nom: &str) -> Result<(), Refus> {
        let Some(social) = self.racine.as_ref().map(|r| r.join("social")) else { return Ok(()) };
        let (mut amis, mut bloques) = (Amis::ouvrir(&social), Blocages::ouvrir(&social));
        amis.lisible()?;
        bloques.lisible()?;
        let mut a = verrou(&self.atelier);
        let (moi, connu) = {
            let c = self.cahier();
            (c.moi(), c.nom_de(&qui))
        };
        let nom = nom_propre(nom).or_else(|_| nom_propre(&connu)).unwrap_or_else(|_| nom_par_defaut(&qui));
        let ecarte = match k {
            "ajouter" if qui == moi => {
                self.cahier().dire(&phrases::MOI, "");
                return Ok(());
            }
            "ajouter" if bloques.contient(&qui) => {
                self.cahier().dire(&phrases::BLOQUE, "");
                return Ok(());
            }
            "ajouter" => amis.ajouter(qui, &nom).map(|()| false)?,
            "debloquer" => bloques.retirer(&qui).map(|()| false)?,
            "bloquer" => bloquer(&mut bloques, &mut amis, qui, &nom).map(|()| true)?,
            // Retiré ou refusé : il peut frapper encore longtemps, le joueur n'en entend plus parler.
            _ if amis.contient(&qui) => amis.retirer(&qui).map(|()| true)?,
            _ => true,
        };
        let mut ecartes: BTreeSet<_> = a.garde.ecartes.iter().copied().collect();
        if ecarte { ecartes.insert(qui) } else { ecartes.remove(&qui) };
        a.garde.ecartes = ecartes.into_iter().collect();
        if let Some(f) = self.sous("souvenirs.json") {
            fichiers::ecrire(&f, &a.garde);
        }
        a.listes = None;
        self.relire_les_listes(&mut a);
        Ok(())
    }

    /// Le réseau a répondu : la partie s'ouvre dans le jeu s'il est en ligne sur ce PC, sinon par le launcher.
    fn agir(&self, x: Action, club: &Path) {
        if self.role == Role::Jeu {
            return self.partir(x);
        }
        let boite = club.join("vers-jeu");
        if self.jeu_present.load(SeqCst) {
            fichiers::envoyer(&boite, json!({"k": "partir", "quoi": x, "relais": *verrou(&self.relais)}), None);
            return;
        }
        if let Action::Creer { id, .. } = &x {
            // Le jeu le lira en ouvrant la partie.
            let promise = fichiers::envoyer(&boite, json!({"k": "inviter_plus_tard", "id": id}), Some(fichiers::PATIENTE));
            let mut l = verrou(&self.promises);
            l.retain(|(_, f)| f.exists());
            l.extend(promise.map(|f| (*id, f)));
        }
        verrou(&self.departs).push(x);
    }

    /// Dans le jeu : l'ordre se fait sur celui de la partie d'avant, et le menu l'ouvre quand son joueur est libre.
    fn partir(&self, x: Action) {
        if self.role != Role::Jeu {
            return verrou(&self.departs).push(x);
        }
        let (Action::Rejoindre { nom, id, .. } | Action::Creer { nom, id }) = &x;
        let (nom, id) = (nom.clone(), *id);
        let (modele, relais) = (verrou(&self.modele).clone(), verrou(&self.relais).clone());
        let Some(mut ordre) = modele.filter(|o| o.chemin == Chemin::Relais || relais.is_some()) else { return self.dire_ici(&phrases::JEU_PAS_PRET, &nom) };
        if ordre.chemin != Chemin::Relais {
            // Une partie restée sur son réseau, puis un ami du Club : celle-ci passe par le relais qu'il a accepté pour le Club.
            (ordre.chemin, ordre.relais, ordre.accord) = (Chemin::Relais, relais, true);
        }
        let creer = matches!(x, Action::Creer { .. });
        // Les mods de l'autre partie ne sont pas ceux de celle-ci : l'hôte dira ce qu'il faut.
        match x {
            Action::Rejoindre { code, .. } => {
                (ordre.faire, ordre.code) = (Faire::Rejoindre, Some(code));
                ordre.exigences.mods.clear();
            }
            Action::Creer { .. } => {
                if ordre.faire != Faire::Creer {
                    (ordre.faire, ordre.genre, ordre.places, ordre.regles) = (Faire::Creer, Genre::Code, crate::api::JOUEURS as u8, Regles::default());
                    ordre.exigences.mods.clear();
                }
                if nom_propre(&ordre.nom).is_err() {
                    ordre.nom = "Session privée".into();
                }
                self.cahier().inviter_plus_tard(&id);
            }
        }
        *verrou(&self.passage) = Some(Passage { id, ordre, nom: nom.clone(), fin: Instant::now() + PASSAGE });
        // `creer` : c'est ma partie qui s'ouvre. Le menu ne ferme pas pour cela celle où l'on joue sans que son joueur l'ait dit.
        poser(&mut verrou(&self.ecran), MODULE, &json!({"k": "partir", "id": id, "nom": nom, "creer": creer}));
    }
    /// Pris une fois : `hnh_online_ouvrir` l'ouvre à la place de l'ordre du launcher.
    pub fn prendre_le_passage(&self) -> Option<Ordre> {
        let p = verrou(&self.passage).take().filter(|p| Instant::now() <= p.fin)?;
        Some(Ordre { cree_a: maintenant(), ..p.ordre })
    }

    // ---- les lignes du jeu ----

    /// La plus ancienne ; `prendre` dit si elle tient, sinon elle reste.
    pub fn ligne<R>(&self, prendre: impl FnOnce(&str) -> (bool, R)) -> Option<R> {
        let mut e = verrou(&self.ecran);
        let (prise, r) = prendre(e.lignes.front()?);
        if prise {
            e.lignes.pop_front();
        }
        Some(r)
    }

    fn montrer(&self) {
        if self.role != Role::Jeu {
            return;
        }
        let (vu, ferme, relais, ici) = (self.voir(), self.ferme(), self.tient(), verrou(&self.ici).tous());
        let e = &mut *verrou(&self.ecran);
        if e.lignes.len() > LIGNES_MAX {
            // Le jeu ne lit plus : tout lui sera redit quand il redemandera.
            *e = Ecran { dits: e.dits, ..Ecran::default() };
        }
        let phrases: [Vec<Avis>; 2] = [vu.avis.clone(), ici];
        if !e.ouvert {
            // Ce qu'il n'a pas demandé à voir ne lui sera pas dit plus tard.
            for (d, l) in e.dits.iter_mut().zip(&phrases) {
                *d = l.last().map_or(*d, |x| x.n.max(*d));
            }
            return;
        }
        let tout = std::mem::take(&mut e.tout);
        if tout {
            // Un départ en attente se redit ; les phrases d'avant, non.
            let partir = std::mem::take(&mut e.lignes).into_iter().filter(|l| l.starts_with("club\tpartir\t") || l.starts_with("refus\t")).collect();
            *e = Ecran { ouvert: true, dits: e.dits, lignes: partir, ..Ecran::default() };
        }
        // `relais` : ma partie passe par le relais du Club. Sinon, y inviter un ami en ouvre une autre.
        let moi = vu.moi.as_ref().map(|m| json!({"k": "moi", "id": m.id, "nom": m.nom, "visible": vu.visible, "relais": relais}));
        if e.moi != moi && let Some(m) = &moi {
            poser(e, MODULE, m);
        }
        let amis: BTreeMap<JoueurId, VueAmi> = vu.amis.into_iter().map(|a| (a.id, a)).collect();
        let mut autres = BTreeMap::new();
        for (k, l) in [("demande", vu.demandes), ("rencontre", vu.rencontres)] {
            autres.extend(l.into_iter().map(|j| (j.id, (k, j.nom))));
        }
        let partis: BTreeSet<_> = e.amis.keys().chain(e.autres.keys()).filter(|q| !amis.contains_key(q) && !autres.contains_key(q)).copied().collect();
        for q in partis {
            poser(e, MODULE, &json!({"k": "parti", "id": q}));
        }
        for (q, a) in &amis {
            if e.amis.get(q) != Some(a) {
                let depuis = if a.depuis == 0 { 0 } else { maintenant().saturating_sub(a.depuis) };
                let mut l = json!({"k": "ami", "id": q, "nom": a.nom, "etat": a.etat, "partie": a.partie, "joueurs": a.joueurs, "depuis": depuis, "rejoindre": a.rejoindre});
                if a.attente {
                    l["attente"] = true.into();
                }
                poser(e, MODULE, &l);
            }
        }
        for (q, (k, nom)) in &autres {
            if e.autres.get(q) != Some(&(*k, nom.clone())) {
                poser(e, MODULE, &json!({"k": k, "id": q, "nom": nom}));
            }
        }
        let invitations: BTreeMap<_, _> = vu.invitations.iter().map(|i| ((i.id, i.sens), (i.etat, i.fr.clone()))).collect();
        // Annulée, ou refusée dans le launcher : elle n'est plus dans la liste, et le menu la montrerait toujours en attente.
        let oubliees: Vec<_> = e.invitations.iter().filter(|(k, (etat, _))| *etat == Issue::Attend && !invitations.contains_key(k))
            .filter_map(|((q, sens), _)| Some((*q, *sens, amis.get(q)?.nom.clone()))).collect();
        for (q, sens, nom) in oubliees {
            let mut l = json!({"k": "invitation", "id": q, "nom": nom, "sens": sens, "etat": Issue::Expiree});
            if sens == Sens::Envoyee {
                (l["texte"], l["texte_en"]) = { let (fr, en) = phrases::ANNULEE.mots(&nom); (fr.into(), en.into()) };
            }
            poser(e, MODULE, &l);
        }
        for i in &vu.invitations {
            if e.invitations.get(&(i.id, i.sens)) != invitations.get(&(i.id, i.sens)) {
                poser(e, MODULE, &json!({"k": "invitation", "id": i.id, "nom": i.nom, "sens": i.sens, "etat": i.etat, "texte": i.fr, "texte_en": i.en}));
            }
        }
        (e.moi, e.amis, e.autres, e.invitations) = (moi, amis, autres, invitations);
        for (qui, l) in phrases.into_iter().enumerate() {
            for x in l {
                if x.n > e.dits[qui] {
                    e.dits[qui] = x.n;
                    poser(e, "refus", &json!({"k": x.code, "texte": x.fr, "texte_en": x.en}));
                }
            }
        }
        if ferme && (tout || !e.ferme) {
            let (fr, en) = phrases::LAUNCHER_FERME.mots("");
            poser(e, "refus", &json!({"k": format!("club.{}", phrases::LAUNCHER_FERME.code), "texte": fr, "texte_en": en}));
        }
        e.ferme = ferme;
        if tout {
            poser(e, MODULE, &json!({"k": "fin"}));
        }
    }
}

fn poser(e: &mut Ecran, module: &str, quoi: &Value) {
    if let Ok(l) = ecrire_ligne(module, quoi) {
        e.lignes.push_back(l);
    }
}

/// La ligne est à ce programme tant que ceci existe.
pub(crate) struct Ligne(Arc<Club>);
impl Drop for Ligne {
    fn drop(&mut self) {
        let c = &self.0;
        let mut a = verrou(&c.atelier);
        {
            let mut cahier = c.cahier();
            cahier.en_ligne(false);
            if c.role == Role::Jeu {
                cahier.soiree(None);
            }
        }
        // Le launcher reprend d'ici. Lui, quand le jeu a déjà pris la ligne, n'écrit plus par-dessus.
        if c.tient() {
            c.garder(&mut a);
        }
        *verrou(&c.ligne) = None;
    }
}

/// Un identifiant, même au milieu d'une phrase copiée.
pub fn identifiant(texte: &str) -> Option<JoueurId> {
    if texte.len() > 4096 {
        return None;
    }
    let mut trouves = texte.split(|c: char| !c.is_ascii_alphanumeric()).filter(|m| m.len() == 64).filter_map(|m| m.to_ascii_lowercase().parse().ok());
    let un = trouves.next()?;
    // Deux identifiants différents : lequel serait le bon ?
    trouves.all(|q: JoueurId| q == un).then_some(un)
}

// ---- le jeu : l'interface C (`lib.rs`) ----

/// Le Club de ce jeu. Il naît sur un autre fil : celui du jeu n'attend jamais le disque.
#[derive(Default)]
struct Guichet {
    club: Option<Arc<Club>>,
    clics: Vec<Value>,
    lance: bool,
}
static GUICHET: Mutex<Guichet> = Mutex::new(Guichet { club: None, clics: Vec::new(), lance: false });

fn ouvrir_le_guichet(racine: Option<&Path>) {
    let c = Club::du_jeu(racine, None);
    let mut g = verrou(&GUICHET);
    let c = g.club.get_or_insert(c).clone();
    for q in std::mem::take(&mut g.clics) {
        c.demander(q);
    }
}

/// Une partie s'ouvre : le Club vit maintenant avec ce jeu, jusqu'à sa fin.
pub(crate) fn accueillir_le_jeu(racine: Option<&Path>, ordre: &Ordre) {
    let Some(r) = racine else { return };
    if verrou(&GUICHET).club.as_ref().is_none_or(|c| c.racine.is_none()) {
        verrou(&GUICHET).club = None;
        ouvrir_le_guichet(Some(r));
    }
    let c = verrou(&GUICHET).club.clone();
    if let Some(c) = c {
        c.retenir(ordre);
    }
}
pub(crate) fn prendre_le_passage() -> Option<Ordre> {
    let c = verrou(&GUICHET).club.clone()?;
    c.prendre_le_passage()
}
/// 0 : pris ; -3 : trop de demandes d'un coup.
pub(crate) fn demander(quoi: Value) -> i32 {
    let mut g = verrou(&GUICHET);
    if let Some(c) = &g.club {
        return if c.demander(quoi) { 0 } else { -3 };
    }
    if g.clics.len() >= CLICS_MAX {
        return -3;
    }
    g.clics.push(quoi);
    if !std::mem::replace(&mut g.lance, true) {
        let ouvre = std::thread::Builder::new().name("hnh-club-ouvre".into()).spawn(|| {
            let racine = std::env::var_os(VARIABLE).map(PathBuf::from).filter(|r| fichiers::racine_sure(r));
            ouvrir_le_guichet(racine.as_deref());
        });
        g.lance = ouvre.is_ok();
    }
    0
}
pub(crate) fn ligne<R>(prendre: impl FnOnce(&str) -> (bool, R)) -> Option<R> {
    let c = verrou(&GUICHET).club.clone()?;
    c.ligne(prendre)
}

// ---- le launcher : `hnh-online.exe club` ----

/// Retiré ou bloqué pendant que le Club est fermé : à sa réouverture, celui-là frappera dans le vide.
pub fn ecarter(racine: &Path, qui: JoueurId) {
    let club = racine.join("club");
    let f = club.join("souvenirs.json");
    let mut s: Souvenirs = fichiers::lire(&f).unwrap_or_default();
    if !s.ecartes.contains(&qui) && std::fs::create_dir_all(&club).is_ok() {
        s.ecartes.push(qui);
        fichiers::ecrire(&f, &s);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Premiere {
    chemin: Chemin,
    relais: Option<String>,
    #[serde(default)]
    accord: bool,
    #[serde(default)]
    jeu: bool,
}

/// Vit tant que `entree` vit. `sortie` reçoit chaque état, chaque départ et chaque phrase ; faux : le launcher n'écoute plus.
pub fn tenir_pour_le_launcher(racine: &Path, cle: SecretKey, local: bool, premiere: Value, entree: &Receiver<Value>, mut sortie: impl FnMut(Value) -> bool) -> Result<(), Refus> {
    let p = Premiere::deserialize(&premiere).map_err(|_| Refus::nouveau("club.demande", "Demande du Club incorrecte."))?;
    if !p.accord || p.chemin != Chemin::Relais {
        return Err(Refus::nouveau("ordre.accord", "Accepte le relais avant d'ouvrir le Club."));
    }
    let route = Route::choisir(p.chemin, p.relais.as_deref(), local)?;
    let club = Club::nouveau(Some(racine.to_owned()), Role::Launcher, crate::identite::joueur(&cle));
    let f = club.sous("launcher.present").ok_or_else(|| Refus::nouveau("disque", "Le dossier du Club ne s'ouvre pas."))?;
    let debut = Instant::now();
    let _present = loop {
        match fichiers::prendre(&f) {
            Some(v) => break v,
            // Celui d'avant finit de dire au revoir.
            None if debut.elapsed() < Duration::from_secs(4) => {}
            None => return Err(Refus::nouveau("club.deja", "Le Club est déjà ouvert dans un autre launcher.")),
        }
    };
    club.jeu_dit.store(p.jeu, SeqCst);
    *verrou(&club.relais) = p.relais;
    club.battre();
    let sien = club.clone();
    let reseau = std::thread::Builder::new().name("hnh-club-reseau".into()).spawn(move || tenir_la_ligne(&sien, &route, &cle)).map_err(|_| Refus::nouveau("panne", "Le Club n'a pas pu démarrer."))?;
    let (mut dit, mut dits) = (None, [millis(); 2]);
    // Le jeu tenait la ligne ; quand elle a changé de main ; quand le relais répondait encore.
    let (mut tenait, mut change, mut relie) = (false, None::<Instant>, None::<Instant>);
    let recent = |quand: Option<Instant>| quand.is_some_and(|q| q.elapsed() < PRISE);
    'vie: loop {
        loop {
            match entree.try_recv() {
                Ok(q) => drop(club.demander(q)),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'vie,
            }
        }
        club.battre();
        let mut vu = club.voir();
        let tient = club.jeu_tient.load(SeqCst);
        if std::mem::replace(&mut tenait, tient) != tient {
            change = Some(Instant::now());
        }
        if vu.en_ligne {
            relie = Some(Instant::now());
        }
        // Du launcher au jeu, la liaison se rouvre en une seconde. La dire coupée ferait clignoter tous les amis.
        vu.en_ligne |= recent(change) && recent(relie);
        let phrases = [std::mem::take(&mut vu.avis), verrou(&club.ici).tous()];
        let mut lignes = Vec::new();
        for (qui, l) in phrases.into_iter().enumerate() {
            for x in l.into_iter().filter(|x| x.n > dits[qui]).collect::<Vec<_>>() {
                dits[qui] = x.n;
                lignes.push(json!({"etat": "phrase", "code": x.code, "fr": x.fr, "en": x.en}));
            }
        }
        lignes.extend(std::mem::take(&mut *verrou(&club.departs)).into_iter().map(|x| json!({"etat": "partir", "quoi": x})));
        let vu = (vu, club.jeu_tient.load(SeqCst), club.jeu_present.load(SeqCst));
        if dit.as_ref() != Some(&vu) {
            let mut l = serde_json::to_value(&vu.0).unwrap_or_default();
            (l["etat"], l["jeu_tient"], l["jeu_present"]) = ("club".into(), vu.1.into(), vu.2.into());
            lignes.insert(0, l);
            dit = Some(vu);
        }
        if !lignes.into_iter().all(&mut sortie) {
            break 'vie;
        }
        std::thread::sleep(BATTRE);
    }
    club.fin.store(true, SeqCst);
    let _ = reseau.join();
    club.battre();
    Ok(())
}

/// La prise du launcher s'ouvre quand le jeu rend la ligne, et se ferme quand il la prend.
fn tenir_la_ligne(club: &Arc<Club>, route: &Route, cle: &SecretKey) {
    let mut pause = 1;
    while !club.fin.load(SeqCst) {
        if club.jeu_tient.load(SeqCst) {
            std::thread::sleep(BATTRE);
            continue;
        }
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        // `battre` a déjà relu les souvenirs. Les relire ici effacerait ce que le joueur vient de demander.
        let ligne = Ligne(club.clone());
        let debut = Instant::now();
        let r = rt.block_on(fil::tenir(club, route, cle, || !club.fin.load(SeqCst) && !club.jeu_tient.load(SeqCst)));
        rt.shutdown_timeout(Duration::from_millis(500));
        drop(ligne);
        // La prise ne s'ouvre pas : on réessaie, de moins en moins souvent.
        pause = if r.is_ok() || debut.elapsed() > Duration::from_secs(60) { 1 } else { (pause * 2).min(30) };
        for _ in 0..if r.is_ok() { 0 } else { 10 * pause } {
            if club.fin.load(SeqCst) {
                return;
            }
            std::thread::sleep(BATTRE);
        }
    }
}
