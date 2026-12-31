//! HNH, 28 déc. 2026 : la fenêtre du menu de mods du mode solo. Rien n'existe et rien ne s'allume tant que
//! `LARP_HNH_MENU_MODS` ne charge pas un menu qui la connaît (`apps/larp`, `hnh_mods.rs`) ; un menu plus ancien garde son
//! panneau de texte ([`super::hnh_mods`]).
//!
//! Le menu dit ce qu'il a ([`modele`]) : des pages, des options, leurs valeurs, leurs aides. La fenêtre, la souris, le
//! clavier et la saisie sont ici ; elle lui rend des ordres (« agir », « régler »), qu'il exécute depuis le fil de scripts
//! du jeu. Une valeur est donc ramenée dans ses bornes deux fois : ici, puis chez lui.
//!
//! Qui fait quoi :
//! - le fil de la fenêtre du jeu donne la souris ([`souris`]), le relevé du clavier donne les touches ([`touche`]) ;
//! - un fil à elle dessine, quand quelque chose a changé, une image et la carte des endroits où l'on clique
//!   ([`dessin`]) : on clique donc toujours sur ce que l'on voit ;
//! - la présentation ne fait que poser cette image par-dessus le jeu ([`carte`]). Fenêtre fermée, elle lit un drapeau.
//!
//! La même fenêtre sert au menu des réglages, F10 ([`reglages`]) : chacun a la sienne, avec sa page et sa place, et une
//! seule est ouverte à la fois. On la déplace en tirant sa barre ; deux clics dessus la remettent au milieu, et sa place se
//! retrouve d'une partie à l'autre ([`places`]).

pub(super) mod carte;
mod dessin;
mod modele;
mod places;
mod police;
pub mod reglages;
mod toile;

#[cfg(test)]
mod carte_essais;
#[cfg(test)]
mod essais;
#[cfg(test)]
mod essais_place;
#[cfg(test)]
mod essais_reglages;
#[cfg(test)]
mod essais_club;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use modele::{Genre, Modele, Page, Rangee};
use toile::Boite;

/// Sans nouvelles du menu depuis ce temps (un chargement, une pause), la fenêtre le dit ; elle reste ouverte.
const MUET: Duration = Duration::from_millis(1500);
/// Une valeur changée ici se montre tout de suite ; sans réponse du menu après ce temps, c'est la sienne qui revient.
const ATTENTE: Duration = Duration::from_millis(1500);
/// Pendant qu'on glisse un curseur, une valeur part au plus tous les tant.
const GLISSER: Duration = Duration::from_millis(90);
/// Le clignotement du trait de saisie.
const CLIGNOTER: Duration = Duration::from_millis(530);
/// Glisser un curseur change la fenêtre sans arrêt : au plus un dessin tous les tant, le jeu garde ses cœurs.
const DESSIN: Duration = Duration::from_millis(16);
/// Deux clics sur la barre plus rapprochés que ça, au même endroit, remettent la fenêtre au milieu.
const DOUBLE: Duration = Duration::from_millis(450);
/// Le nom, chez nous, de la ligne « options avancées ».
const REPLI: &str = "\u{1}repli";
/// Le numéro d'une valeur que la souris tient encore : pas partie, elle n'expire pas.
const EN_MAIN: u32 = u32::MAX;
/// Au-delà, une liste se cherche en tapant.
pub(super) const CHERCHER: usize = 12;

/// Une touche, par son numéro Windows.
mod vk {
    pub const RETOUR: u8 = 0x08;
    pub const TAB: u8 = 0x09;
    pub const CLAIR: u8 = 0x0C;
    pub const ENTREE: u8 = 0x0D;
    pub const ECHAP: u8 = 0x1B;
    pub const ESPACE: u8 = 0x20;
    pub const PAGE_AVANT: u8 = 0x21;
    pub const PAGE_APRES: u8 = 0x22;
    pub const FIN: u8 = 0x23;
    pub const DEBUT: u8 = 0x24;
    pub const GAUCHE: u8 = 0x25;
    pub const HAUT: u8 = 0x26;
    pub const DROITE: u8 = 0x27;
    pub const BAS: u8 = 0x28;
    pub const SUPPR: u8 = 0x2E;
    pub const PAVE_0: u8 = 0x60;
    pub const PAVE_2: u8 = 0x62;
    pub const PAVE_4: u8 = 0x64;
    pub const PAVE_5: u8 = 0x65;
    pub const PAVE_6: u8 = 0x66;
    pub const PAVE_8: u8 = 0x68;
    pub const PAVE_9: u8 = 0x69;
    pub const PAVE_MOINS: u8 = 0x6D;
    pub const PAVE_POINT: u8 = 0x6E;
}

/// Un endroit de la fenêtre, pour la souris ou pour les flèches.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Cible {
    Fermer,
    /// La barre de titre : elle déplace la fenêtre.
    Barre,
    Page(usize),
    Repli,
    Rangee(String),
    /// L'interrupteur, le bouton, ou la case d'un choix.
    Commande(String),
    Piste(String),
    Valeur(String),
    Avant(String),
    Apres(String),
    Bouton(String, usize),
    /// Un choix de la liste ouverte, par son rang.
    Choix(usize),
    Liste,
    Ascenseur,
    AscenseurListe,
    Fond,
}

impl Cible {
    /// L'option qu'elle touche.
    fn option(&self) -> Option<&str> {
        match self {
            Cible::Rangee(id) | Cible::Commande(id) | Cible::Piste(id) | Cible::Valeur(id) | Cible::Avant(id) | Cible::Apres(id) | Cible::Bouton(id, _) => Some(id),
            Cible::Repli => Some(REPLI),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Saisie {
    id: String,
    texte: String,
    /// Rien n'a encore été tapé : le premier chiffre remplace tout.
    neuve: bool,
    faux: bool,
    depuis: Instant,
}

#[derive(Clone, Debug, PartialEq)]
struct Liste {
    id: String,
    filtre: String,
    /// Parmi les choix montrés.
    rang: usize,
    defile: f32,
    /// La liste doit remonter ou descendre jusqu'au rang.
    suivre: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Prise {
    Curseur { id: String, x: f32, l: f32, envoye: Instant, dernier: f64 },
    /// Où la barre est tenue, et la place que la fenêtre avait.
    Barre { dx: f32, dy: f32, avant: places::Place },
    Ascenseur { depuis: f32 },
    AscenseurListe { depuis: f32 },
    /// Un bouton de la souris appuyé, sans suite.
    Rien,
}

#[derive(Clone, Debug, PartialEq)]
struct Attendue {
    id: String,
    valeur: f64,
    ordre: u32,
    quand: Instant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Zone {
    /// Les flèches choisissent une catégorie.
    #[default]
    Colonne,
    Page,
}

/// Ce que la dernière image dessinée a appris : où l'on clique, et jusqu'où l'on défile.
#[derive(Clone, Debug, Default)]
struct Mise {
    zones: Vec<(Boite, Cible)>,
    /// Les curseurs : l'option, leur début et leur longueur.
    pistes: Vec<(String, f32, f32)>,
    defile_max: f32,
    /// La course de l'ascenseur de la page, et celui de la liste.
    course: f32,
    liste_max: f32,
    liste_course: f32,
    /// La hauteur d'une rangée, pour la molette.
    rangee: f32,
    /// Rangées visibles d'un coup dans la liste.
    liste_vues: usize,
    /// Les textes qui n'ont pas tenu dans leur place.
    #[cfg(test)]
    coupes: Vec<String>,
}

/// Tout ce que la fenêtre sait. Le dessin en prend une copie ; le modèle, lui, est partagé.
#[derive(Clone)]
struct Etat {
    ouverte: bool,
    creation_proposee: bool,
    modele: Option<Arc<Modele>>,
    texte: Arc<str>,
    vu: Option<Instant>,
    anglais: bool,
    page: usize,
    defile: Vec<f32>,
    deplies: HashSet<usize>,
    zone: Zone,
    visee: Option<String>,
    /// Dans la rangée visée : 0 pour la commande, puis ses boutons.
    sous: usize,
    survol: Option<Cible>,
    /// La page doit défiler jusqu'à la rangée visée.
    suivre: bool,
    prise: Option<Prise>,
    saisie: Option<Saisie>,
    liste: Option<Liste>,
    attendues: Vec<Attendue>,
    ordre: u32,
    /// Où est son milieu sur l'écran, de 0 à 1 ; `None` : au milieu de l'écran.
    place: places::Place,
    /// Cette place vient de changer pour de bon : à garder pour la prochaine partie.
    a_ranger: bool,
    /// Le dernier clic sur la barre, et où.
    clic_barre: Option<(Instant, (f32, f32))>,
    /// La souris, en pixels de l'écran, et si c'est elle qui a servi en dernier (sinon le clavier).
    souris: (f32, f32),
    a_la_souris: bool,
    /// Où elle était quand le clavier a pris la main : elle ne la reprend qu'en bougeant pour de bon.
    ancre: Option<(f32, f32)>,
    mise: Arc<Mise>,
    /// Les ordres à rendre au menu.
    ordres: Vec<String>,
    /// Une phrase d'ici (une valeur ramenée dans ses bornes), jusqu'au prochain résultat du menu.
    dit: Option<(String, u32)>,
}

impl Etat {
    fn new() -> Etat {
        Etat {
            ouverte: false,
            creation_proposee: false,
            modele: None,
            texte: Arc::from(""),
            vu: None,
            anglais: false,
            page: 0,
            defile: Vec::new(),
            deplies: HashSet::new(),
            zone: Zone::Colonne,
            visee: None,
            sous: 0,
            survol: None,
            suivre: false,
            prise: None,
            saisie: None,
            liste: None,
            attendues: Vec::new(),
            ordre: 0,
            place: None,
            a_ranger: false,
            clic_barre: None,
            souris: (-1.0, -1.0),
            a_la_souris: false,
            ancre: None,
            mise: Arc::default(),
            ordres: Vec::new(),
            dit: None,
        }
    }

    // ------------------------------------------------------------ ce que dit le menu

    /// Vrai si quelque chose a changé à l'image.
    fn recevoir(&mut self, texte: &str, t: Instant) -> bool {
        let muet = self.vu.is_none_or(|v| t.duration_since(v) > MUET);
        self.vu = Some(t);
        if texte == "B" || texte == &*self.texte {
            return muet;
        }
        let Some(m) = Modele::lire(texte) else { return muet };
        self.texte = Arc::from(texte);
        self.anglais = m.anglais;
        self.attendues.retain(|a| a.ordre == EN_MAIN || a.ordre > m.fait && t.duration_since(a.quand) < ATTENTE);
        if self.dit.as_ref().is_some_and(|d| m.message.as_ref().is_some_and(|x| x.0 != d.1)) {
            self.dit = None;
        }
        // Une page est apparue ou partie : chacune garde sa place par son nom, pas par son rang.
        let avant: Vec<&str> = self.modele.as_ref().map_or_else(Vec::new, |a| a.pages.iter().map(|p| &*p.id).collect());
        if !avant.iter().copied().eq(m.pages.iter().map(|p| &*p.id)) {
            let rang = |id: &str| avant.iter().position(|a| *a == id);
            let page = avant.get(self.page).and_then(|id| m.pages.iter().position(|p| p.id == *id)).unwrap_or(0);
            let defile = m.pages.iter().map(|p| rang(&p.id).and_then(|k| self.defile.get(k).copied()).unwrap_or(0.0)).collect();
            let deplies = m.pages.iter().enumerate().filter(|(_, p)| rang(&p.id).is_some_and(|k| self.deplies.contains(&k))).map(|(k, _)| k).collect();
            (self.page, self.defile, self.deplies) = (page, defile, deplies);
        }
        let retour = self.atelier() && self.option("online.perso.ouvrir").is_none() &&
            m.option("online.perso.ouvrir").is_some();
        self.modele = Some(Arc::new(m));
        if retour && let Some(i) = self.modele.as_ref().and_then(|m| m.pages.iter().position(|p| p.id == "online")) {
            self.aller_page(i);
            self.liste = None;
            self.survol = None;
            self.mise = Arc::new(Mise::default());
        }
        // Ce qui n'est plus là ne se vise plus.
        let la = |id: &str| id == REPLI || self.modele.as_ref().is_some_and(|m| m.option(id).is_some());
        if self.visee.as_deref().is_some_and(|id| !la(id)) {
            (self.visee, self.sous) = (None, 0);
        }
        if self.saisie.as_ref().is_some_and(|s| !la(&s.id)) {
            self.saisie = None;
        }
        if self.liste.as_ref().is_some_and(|l| !la(&l.id)) {
            self.liste = None;
        }
        true
    }

    fn vivant(&self, t: Instant) -> bool {
        self.vu.is_some_and(|v| t.duration_since(v) < MUET)
    }

    fn atelier(&self) -> bool {
        self.page().is_some_and(|p| p.id == "createur")
    }

    fn emplacement(&self) -> places::Place {
        self.place.or_else(|| self.atelier().then_some((0.832, 0.50)))
    }

    // Le modèle peut être répété à l'identique tant que F10 ou une saisie est prioritaire.
    // Ne jamais injecter de touche, interrompre un glissé, ni forcer une réouverture.
    fn proposer_creation(&mut self, texte: &str, disponible: bool, t: Instant) -> bool {
        if texte == "B" || self.texte.as_ref() != texte {
            return false;
        }
        let Some(m) = self.modele.as_ref() else { return false };
        if texte.lines().nth(1) != Some("A\tcreateur\t1") {
            self.creation_proposee = false;
            return false;
        }
        if !disponible || !m.monde || self.creation_proposee || self.prise.is_some() ||
            self.saisie.is_some() || self.liste.is_some() || self.ouverte {
            return false;
        }
        let Some(i) = m.pages.iter().position(|p| p.id == "createur" && p.sections.iter()
            .flat_map(|s| &s.options).any(|o| o.utilisable && o.id.starts_with("online.perso."))) else { return false };
        self.creation_proposee = true;
        self.aller_page(i);
        self.ouvrir(t);
        self.zone = Zone::Page;
        self.mise = Arc::new(Mise::default());
        if let Some(y) = self.defile.get_mut(i) { *y = 0.0; }
        true
    }

    fn page(&self) -> Option<&Page> {
        self.modele.as_ref()?.pages.get(self.page)
    }

    fn option(&self, id: &str) -> Option<&Rangee> {
        self.modele.as_ref()?.option(id)
    }

    /// La valeur à montrer : celle qu'on vient de choisir, tant que le menu n'a pas répondu.
    fn valeur(&self, r: &Rangee) -> f64 {
        self.attendues.iter().rfind(|a| a.id == r.id).map_or(r.valeur, |a| a.valeur)
    }

    /// Combien d'options sont allumées dans une page.
    fn allumees(&self, page: &Page) -> usize {
        page.sections.iter().flat_map(|s| &s.options).filter(|r| r.genre == Genre::Bascule && r.utilisable && self.valeur(r) != 0.0).count()
    }

    /// Les options avancées de la page se cachent derrière une ligne, tant qu'on ne l'a pas ouverte.
    fn depliee(&self) -> bool {
        self.deplies.contains(&self.page)
    }

    /// Les rangées où les flèches s'arrêtent, de haut en bas.
    fn arrets(&self) -> Vec<String> {
        let Some(p) = self.page() else { return Vec::new() };
        let mut a: Vec<String> = p.sections.iter().filter(|s| !s.avancee).flat_map(|s| &s.options).map(|r| r.id.clone()).collect();
        if p.sections.iter().any(|s| s.avancee) {
            a.push(REPLI.to_owned());
            if self.depliee() {
                a.extend(p.sections.iter().filter(|s| s.avancee).flat_map(|s| &s.options).map(|r| r.id.clone()));
            }
        }
        a
    }

    /// Les choix d'une option que la recherche garde : leur rang d'origine.
    fn gardes(&self, l: &Liste) -> Vec<usize> {
        let Some(r) = self.option(&l.id) else { return Vec::new() };
        let cherche = sans_accents(&l.filtre);
        r.choix.iter().enumerate().filter(|(_, c)| cherche.is_empty() || sans_accents(c).contains(&cherche)).map(|(k, _)| k).collect()
    }

    // ------------------------------------------------------------ ouvrir, fermer

    fn ouvrir(&mut self, t: Instant) {
        self.ouverte = true;
        self.lacher(t);
        (self.visee, self.sous, self.survol) = (None, 0, None);
        (self.a_la_souris, self.ancre) = (false, None);
        self.zone = Zone::Colonne;
        self.dit = None;
        self.ordonner("ouvre");
    }

    fn fermer(&mut self, t: Instant) {
        self.valider(t);
        self.ouverte = false;
        self.lacher(t);
        self.ordonner("ferme");
    }

    /// Fermée par le menu ou par une faute : ce qu'on tapait ou glissait ne part pas, et reste comme avant.
    fn abandonner(&mut self) {
        self.attendues.retain(|a| a.ordre != EN_MAIN);
        self.ouverte = false;
        self.poser_la_barre();
        (self.saisie, self.liste) = (None, None);
        self.ordonner("ferme");
    }

    /// Rien n'est plus tenu, ni tapé, ni déroulé.
    fn lacher(&mut self, t: Instant) {
        self.relacher(t);
        (self.saisie, self.liste) = (None, None);
    }

    /// Un ordre de plus pour le menu ; son numéro.
    fn ordonner(&mut self, quoi: &str) -> u32 {
        self.ordre = self.ordre.wrapping_add(1).max(1);
        self.ordres.push(format!("{}\t{quoi}", self.ordre));
        self.ordre
    }

    fn agir(&mut self, id: &str, t: Instant) {
        if self.option(id).is_some_and(|r| !r.utilisable) {
            return;
        }
        // Le menu garde les ordres d'une pause, et les ferait tous d'un coup à la reprise : dix voitures au même endroit.
        if !self.vivant(t) {
            let phrase = if self.anglais { "The game was on hold: nothing was sent. Try again." } else { "Le jeu était en attente : rien n’est parti. Recommence." };
            return self.dire(phrase.to_owned());
        }
        self.ordre = self.ordre.wrapping_add(1).max(1);
        self.ordres.push(modele::agir(self.ordre, id));
    }

    /// Une phrase d'ici, jusqu'au prochain résultat du menu.
    fn dire(&mut self, phrase: String) {
        self.dit = Some((phrase, self.modele.as_ref().and_then(|m| m.message.as_ref()).map_or(0, |m| m.0)));
    }

    fn regler(&mut self, id: &str, v: f64, t: Instant) {
        let Some(r) = self.option(id).filter(|r| r.utilisable) else { return };
        let v = match r.genre {
            Genre::Nombre => r.ramener(v, false),
            Genre::Bascule => f64::from(u8::from(v != 0.0)),
            Genre::Choix | Genre::Crans if r.a_des_choix() => v.max(0.0).trunc().min((r.choix.len() - 1) as f64),
            _ => return,
        };
        self.ordre = self.ordre.wrapping_add(1).max(1);
        self.ordres.push(modele::regler(self.ordre, id, v));
        self.attendre(id, v, self.ordre, t);
    }

    /// Montre `v` sans attendre le menu.
    fn attendre(&mut self, id: &str, v: f64, ordre: u32, t: Instant) {
        self.attendues.retain(|a| a.id != id);
        self.attendues.push(Attendue { id: id.to_owned(), valeur: v, ordre, quand: t });
    }

    // ------------------------------------------------------------ commandes

    /// Le geste principal d'une option : l'interrupteur change, le bouton agit, la liste s'ouvre, la case se tape.
    fn commander(&mut self, id: &str, t: Instant) {
        let Some(r) = self.option(id).filter(|r| r.utilisable) else { return };
        match r.genre {
            Genre::Bouton => self.agir(id, t),
            Genre::Bascule => {
                let v = if self.valeur(r) != 0.0 { 0.0 } else { 1.0 };
                self.regler(id, v, t);
            }
            Genre::Choix | Genre::Crans => self.derouler(id),
            Genre::Nombre => self.taper(id, t),
            Genre::Info => {}
        }
    }

    fn derouler(&mut self, id: &str) {
        let Some(r) = self.option(id).filter(|r| r.utilisable && !r.choix.is_empty()) else { return };
        let rang = self.valeur(r) as usize;
        self.liste = Some(Liste { id: id.to_owned(), filtre: String::new(), rang, defile: 0.0, suivre: true });
    }

    fn taper(&mut self, id: &str, t: Instant) {
        let Some(r) = self.option(id).filter(|r| r.utilisable && r.genre == Genre::Nombre) else { return };
        let texte = modele::ecrire(self.valeur(r), r.decimales, self.anglais).replace(if self.anglais { ',' } else { '\u{a0}' }, "");
        self.saisie = Some(Saisie { id: id.to_owned(), texte, neuve: true, faux: false, depuis: t });
    }

    /// La valeur tapée est prise, si c'en est une ; sinon la case le montre, et reste ouverte.
    fn valider(&mut self, t: Instant) -> bool {
        let Some(s) = self.saisie.clone() else { return true };
        if s.neuve {
            self.saisie = None;
            return true;
        }
        let lu = self.option(&s.id).and_then(|r| Some((modele::tape(&s.texte, r.decimales, self.anglais)?, r)));
        let Some((v, r)) = lu else {
            if let Some(s) = &mut self.saisie {
                s.faux = true;
            }
            return false;
        };
        let juste = r.ramener(v, false);
        if (juste - v).abs() > 1e-9 && (v < r.min || v > r.max) {
            let (min, max) = (r.ecrire(r.min, self.anglais), r.ecrire(r.max, self.anglais));
            let phrase =
                if self.anglais { format!("“{}” goes from {min} to {max}.", r.nom) } else { format!("« {} » va de {min} à {max}.", r.nom) };
            self.dire(phrase);
        }
        self.saisie = None;
        self.regler(&s.id, juste, t);
        true
    }

    /// Un pas de plus ou de moins ; `encore` : la touche est tenue depuis tant de répétitions, les pas s'allongent.
    fn pas(&mut self, id: &str, sens: f64, encore: u32, t: Instant) {
        let Some(r) = self.option(id).filter(|r| r.utilisable) else { return };
        let v = self.valeur(r);
        match r.genre {
            Genre::Nombre => {
                let fois = if encore > 60 { 20.0 } else if encore > 20 { 5.0 } else { 1.0 };
                let pas = if r.pas > 0.0 { r.pas } else { 1.0 };
                // Sur un pas rond, sauf aux deux bouts.
                let v = r.ramener(((v + sens * fois * pas) / pas).round() * pas, false);
                self.regler(id, v, t);
            }
            Genre::Choix if !r.choix.is_empty() => {
                let n = r.choix.len() as i64;
                self.regler(id, ((v as i64 + sens as i64).rem_euclid(n)) as f64, t);
            }
            // Un curseur s'arrête au bout ; une liste, elle, reprend de l'autre côté.
            Genre::Crans => {
                let pas = if encore > 20 { 2.0 } else { 1.0 };
                let la = r.ramener(v + sens * pas, true);
                if la != v {
                    self.regler(id, la, t);
                }
            }
            Genre::Bascule => self.regler(id, if sens > 0.0 { 1.0 } else { 0.0 }, t),
            _ => {}
        }
    }

    fn aller_page(&mut self, page: usize) {
        if self.modele.as_ref().is_some_and(|m| page < m.pages.len()) && page != self.page {
            self.page = page;
            (self.visee, self.sous) = (None, 0);
        }
    }

    fn replier(&mut self) {
        if !self.deplies.remove(&self.page) {
            self.deplies.insert(self.page);
        }
    }

    // ------------------------------------------------------------ souris

    fn sous(&self, x: f32, y: f32) -> Cible {
        // Une liste ouverte est au-dessus de tout : au dehors, un clic la ferme.
        self.mise.zones.iter().rev().find(|(b, _)| b.contient(x, y)).map_or(Cible::Fond, |(_, c)| c.clone())
    }

    /// La souris est là, en pixels de l'écran ; vrai si c'est elle qui a la main. Un tremblement, ou le jeu qui la remet au
    /// milieu, ne la reprend pas au clavier.
    fn suivre_souris(&mut self, ici: (f32, f32)) -> bool {
        self.souris = ici;
        if !self.a_la_souris {
            let la = *self.ancre.get_or_insert(ici);
            if (ici.0 - la.0).hypot(ici.1 - la.1) < 5.0 {
                return false;
            }
            self.a_la_souris = true;
        }
        true
    }

    /// `x`, `y` : dans l'image de la fenêtre.
    fn bouger(&mut self, x: f32, y: f32, t: Instant) -> bool {
        match self.prise.clone() {
            Some(Prise::Curseur { id, x: x0, l, envoye, dernier }) => {
                let Some(r) = self.option(&id) else { return false };
                let v = r.ramener(r.min + (r.max - r.min) * f64::from(((x - x0) / l.max(1.0)).clamp(0.0, 1.0)), true);
                if v == dernier {
                    return false;
                }
                let part = r.direct && t.duration_since(envoye) >= GLISSER;
                if part {
                    self.regler(&id, v, t);
                } else {
                    self.attendre(&id, v, EN_MAIN, t);
                }
                self.prise = Some(Prise::Curseur { id, x: x0, l, envoye: if part { t } else { envoye }, dernier: v });
                return true;
            }
            Some(Prise::Ascenseur { depuis }) => {
                let m = self.mise.clone();
                if let Some(d) = self.defile.get_mut(self.page).filter(|_| m.course > 0.0) {
                    *d = (*d + (y - depuis) / m.course * m.defile_max).clamp(0.0, m.defile_max);
                    self.prise = Some(Prise::Ascenseur { depuis: y });
                }
                return true;
            }
            Some(Prise::AscenseurListe { depuis }) => {
                let m = self.mise.clone();
                if let Some(l) = self.liste.as_mut().filter(|_| m.liste_course > 0.0) {
                    l.defile = (l.defile + (y - depuis) / m.liste_course * m.liste_max).clamp(0.0, m.liste_max);
                    self.prise = Some(Prise::AscenseurListe { depuis: y });
                }
                return true;
            }
            Some(Prise::Barre { .. } | Prise::Rien) => return false,
            None => {}
        }
        let sous = self.sous(x, y);
        if self.survol.as_ref() == Some(&sous) {
            return false;
        }
        // La souris vise comme les flèches : la même rangée s'allume, la même aide se lit.
        if self.liste.is_some() {
            if let Cible::Choix(k) = sous
                && let Some(l) = &self.liste
                && let Some(rang) = self.gardes(l).iter().position(|&g| g == k)
                && let Some(l) = &mut self.liste
            {
                l.rang = rang;
            }
        } else if self.saisie.is_none() {
            if let Some(id) = sous.option() {
                self.zone = Zone::Page;
                self.sous = if let Cible::Bouton(_, k) = &sous { k + 1 } else { 0 };
                self.visee = Some(id.to_owned());
            }
        }
        self.survol = Some(sous);
        true
    }

    fn appuyer(&mut self, x: f32, y: f32, t: Instant) {
        // Un glissé dont la fin s'est perdue finit ici : sa dernière valeur part.
        self.relacher(t);
        self.prise = Some(Prise::Rien);
        let sous = self.sous(x, y);
        if self.liste.is_some() {
            match sous {
                Cible::Choix(k) => self.choisir(k, t),
                Cible::AscenseurListe => self.prise = Some(Prise::AscenseurListe { depuis: y }),
                Cible::Liste => {}
                _ => self.liste = None,
            }
            return;
        }
        // Cliquer ailleurs prend la valeur tapée ; une valeur qui n'en est pas une est laissée.
        if self.saisie.as_ref().is_some_and(|s| !matches!(&sous, Cible::Valeur(id) if *id == s.id)) && !self.valider(t) {
            self.saisie = None;
        }
        if let Some(id) = sous.option() {
            self.zone = Zone::Page;
            self.sous = if let Cible::Bouton(_, k) = &sous { k + 1 } else { 0 };
            self.visee = Some(id.to_owned());
        }
        match sous {
            Cible::Fermer => self.fermer(t),
            Cible::Barre => {
                let la = self.souris;
                if self.clic_barre.take().is_some_and(|(quand, ici)| t.duration_since(quand) < DOUBLE && (la.0 - ici.0).hypot(la.1 - ici.1) < 8.0) {
                    self.a_ranger |= self.place.take().is_some();
                } else {
                    self.clic_barre = Some((t, la));
                    self.prise = Some(Prise::Barre { dx: x, dy: y, avant: self.place });
                }
            }
            Cible::Page(k) => {
                self.zone = Zone::Colonne;
                self.aller_page(k);
            }
            Cible::Repli => self.replier(),
            Cible::Commande(id) => self.commander(&id, t),
            // Le nom d'un interrupteur le change aussi ; celui des autres ne fait que viser.
            Cible::Rangee(id) => {
                if self.option(&id).is_some_and(|r| r.genre == Genre::Bascule) {
                    self.commander(&id, t);
                }
            }
            Cible::Valeur(id) => {
                if self.option(&id).is_some_and(|r| r.genre == Genre::Crans) {
                    self.derouler(&id);
                } else if self.saisie.is_none() {
                    self.taper(&id, t);
                }
            }
            Cible::Avant(id) => self.pas(&id, -1.0, 0, t),
            Cible::Apres(id) => self.pas(&id, 1.0, 0, t),
            Cible::Bouton(id, k) => self.bouton(&id, k, t),
            Cible::Piste(id) => {
                let piste = self.mise.pistes.iter().find(|p| p.0 == id).map(|p| (p.1, p.2));
                if let (Some((x0, l)), Some(r)) = (piste, self.option(&id).filter(|r| r.utilisable)) {
                    let dernier = self.valeur(r);
                    self.prise = Some(Prise::Curseur { id, x: x0, l, envoye: t.checked_sub(GLISSER).unwrap_or(t), dernier });
                    self.bouger(x, y, t);
                }
            }
            Cible::Ascenseur => self.prise = Some(Prise::Ascenseur { depuis: y }),
            _ => {}
        }
    }

    fn relacher(&mut self, t: Instant) {
        self.finir_curseur(t);
        self.poser_la_barre();
    }

    /// Plus rien n'est tenu ; si c'était la barre, la nouvelle place est à garder.
    fn poser_la_barre(&mut self) {
        if let Some(Prise::Barre { avant, .. }) = self.prise.take() {
            self.a_ranger |= avant != self.place;
        }
    }

    /// La barre est tenue : la fenêtre, de cette taille, suit la souris sans quitter l'écran. Vrai si elle a bougé.
    fn tirer(&mut self, ecran: [u32; 2], taille: [f32; 2]) -> bool {
        let Some(Prise::Barre { dx, dy, .. }) = self.prise else { return false };
        let place = Some(carte::place_de((self.souris.0 - dx, self.souris.1 - dy), ecran, taille));
        let bouge = place != self.place;
        self.place = place;
        bouge
    }

    /// La souris est sur la barre, ou la tient : le pointeur dit qu'elle se tire.
    fn se_tire(&self) -> bool {
        self.ouverte && (matches!(self.prise, Some(Prise::Barre { .. })) || self.a_la_souris && self.prise.is_none() && self.survol == Some(Cible::Barre))
    }

    /// La dernière valeur d'un curseur part toujours, même si on l'a bougé vite.
    fn finir_curseur(&mut self, t: Instant) {
        let Some(Prise::Curseur { id, dernier, .. }) = &self.prise else { return };
        let (id, dernier) = (id.clone(), *dernier);
        self.prise = None;
        if self.attendues.iter().any(|a| a.id == id && a.ordre == EN_MAIN) {
            self.regler(&id, dernier, t);
        }
    }

    fn molette(&mut self, crans: f32) -> bool {
        let m = self.mise.clone();
        let saut = crans * m.rangee * 2.0;
        if let Some(l) = &mut self.liste {
            l.defile = (l.defile - saut).clamp(0.0, m.liste_max);
            l.suivre = false;
            return true;
        }
        if let Some(d) = self.defile.get_mut(self.page) {
            *d = (*d - saut).clamp(0.0, m.defile_max);
            self.suivre = false;
        }
        true
    }

    fn bouton(&mut self, id: &str, k: usize, t: Instant) {
        let Some(r) = self.option(id) else { return };
        if let Some((geste, _)) = r.boutons.get(k).cloned() {
            self.agir(&geste, t);
        }
    }

    fn choisir(&mut self, k: usize, t: Instant) {
        if let Some(l) = self.liste.take() {
            self.regler(&l.id, k as f64, t);
            // Entrée de nouveau lance le premier bouton de la rangée : choisir une voiture, puis la faire apparaître.
            let boutons = self.option(&l.id).map_or(0, |r| r.boutons.len());
            (self.visee, self.sous) = (Some(l.id), usize::from(boutons > 0));
        }
    }

    // ------------------------------------------------------------ clavier

    /// Une touche de la fenêtre, appuyée ou répétée pour la `encore`-ième fois.
    fn touche(&mut self, v: u8, encore: u32, t: Instant) {
        (self.a_la_souris, self.ancre) = (false, None);
        if self.saisie.is_some() {
            return self.touche_saisie(v, t);
        }
        if self.liste.is_some() {
            return self.touche_liste(v, t);
        }
        match v {
            vk::ECHAP if encore == 0 => self.fermer(t),
            vk::HAUT | vk::PAVE_8 => self.monter(-1),
            vk::BAS | vk::PAVE_2 => self.monter(1),
            vk::PAGE_AVANT | vk::PAGE_APRES => {
                let n = self.modele.as_ref().map_or(0, |m| m.pages.len());
                if n > 0 {
                    self.aller_page(if v == vk::PAGE_APRES { (self.page + 1) % n } else { (self.page + n - 1) % n });
                    self.zone = Zone::Colonne;
                }
            }
            vk::TAB => {
                // Le bouton suivant de la rangée, puis la rangée suivante.
                let boutons = self.visee.as_deref().and_then(|id| self.option(id)).map_or(0, |r| r.boutons.len());
                if self.zone == Zone::Page && self.sous < boutons {
                    self.sous += 1;
                } else {
                    self.zone = Zone::Page;
                    self.monter(1);
                }
            }
            vk::GAUCHE | vk::PAVE_4 | vk::DROITE | vk::PAVE_6 => {
                let droite = v == vk::DROITE || v == vk::PAVE_6;
                if self.zone == Zone::Colonne {
                    if droite {
                        self.entrer();
                    }
                } else if let Some(id) = self.visee.clone() {
                    let boutons = self.option(&id).map_or(0, |r| r.boutons.len());
                    let change = self.option(&id).is_some_and(|r| matches!(r.genre, Genre::Bascule | Genre::Nombre | Genre::Choix | Genre::Crans));
                    if self.sous > 0 {
                        // Entre les boutons d'une rangée, les flèches passent de l'un à l'autre.
                        self.sous = if droite { (self.sous + 1).min(boutons) } else { self.sous - 1 };
                    } else if change {
                        self.pas(&id, if droite { 1.0 } else { -1.0 }, encore, t);
                    } else if droite {
                        self.sous = usize::from(boutons > 0);
                    } else if encore == 0 {
                        // Rien à changer ici : la gauche ramène aux catégories.
                        self.zone = Zone::Colonne;
                        self.visee = None;
                    }
                }
            }
            vk::ENTREE | vk::PAVE_5 | vk::CLAIR if encore == 0 => {
                if self.zone == Zone::Colonne {
                    self.entrer();
                } else if let Some(id) = self.visee.clone() {
                    match self.sous {
                        0 if id == REPLI => self.replier(),
                        // Une ligne qui se lit n'a rien à valider : Entrée va à son premier bouton, l'appui suivant le fait.
                        0 if self.option(&id).is_some_and(|r| r.genre == Genre::Info && !r.boutons.is_empty()) => self.sous = 1,
                        0 => self.commander(&id, t),
                        k => self.bouton(&id, k - 1, t),
                    }
                }
            }
            vk::RETOUR | vk::PAVE_0 if encore == 0 => {
                if self.zone == Zone::Page {
                    self.zone = Zone::Colonne;
                    (self.visee, self.sous) = (None, 0);
                } else {
                    self.fermer(t);
                }
            }
            _ => {}
        }
    }

    /// De la colonne des catégories à la première rangée de la page.
    fn entrer(&mut self) {
        if let Some(premiere) = self.arrets().first() {
            self.zone = Zone::Page;
            (self.visee, self.sous, self.suivre) = (Some(premiere.clone()), 0, true);
        }
    }

    fn monter(&mut self, sens: i64) {
        if self.zone == Zone::Colonne {
            let n = self.modele.as_ref().map_or(0, |m| m.pages.len()) as i64;
            if n > 0 {
                self.aller_page((self.page as i64 + sens).rem_euclid(n) as usize);
            }
            return;
        }
        let a = self.arrets();
        if a.is_empty() {
            return;
        }
        let n = a.len() as i64;
        let ici = self.visee.as_ref().and_then(|id| a.iter().position(|x| x == id));
        let la = match ici {
            Some(k) => (k as i64 + sens).rem_euclid(n),
            None if sens > 0 => 0,
            None => n - 1,
        };
        (self.visee, self.sous, self.suivre) = (Some(a[la as usize].clone()), 0, true);
    }

    fn touche_saisie(&mut self, v: u8, t: Instant) {
        let anglais = self.anglais;
        let decimales = self.saisie.as_ref().and_then(|s| self.option(&s.id)).map_or(0, |r| r.decimales);
        let Some(s) = &mut self.saisie else { return };
        s.depuis = t;
        let virgule = if anglais { '.' } else { ',' };
        let lettre = match v {
            vk::ENTREE | vk::TAB => {
                self.valider(t);
                return;
            }
            vk::ECHAP => {
                self.saisie = None;
                return;
            }
            vk::RETOUR | vk::SUPPR => {
                if s.neuve || v == vk::SUPPR {
                    s.texte.clear();
                } else {
                    s.texte.pop();
                }
                (s.neuve, s.faux) = (false, false);
                return;
            }
            0x30..=0x39 => char::from(v),
            vk::PAVE_0..=vk::PAVE_9 => char::from(v - vk::PAVE_0 + b'0'),
            vk::PAVE_MOINS | 0xBD => '-',
            // La virgule, le point-virgule (la touche du point, sur un clavier français) et le point.
            vk::PAVE_POINT | 0xBC | 0xBE => virgule,
            _ => return,
        };
        if s.neuve {
            s.texte.clear();
            s.neuve = false;
        }
        s.faux = false;
        let permis = match lettre {
            '-' => s.texte.is_empty(),
            ',' | '.' => decimales > 0 && !s.texte.contains(lettre),
            _ => true,
        };
        if permis && s.texte.len() < 12 {
            s.texte.push(lettre);
        }
    }

    fn touche_liste(&mut self, v: u8, t: Instant) {
        let vues = self.mise.liste_vues.max(1);
        let Some(l) = self.liste.clone() else { return };
        let gardes = self.gardes(&l);
        let n = gardes.len();
        let aller = |e: &mut Etat, rang: usize| {
            if let Some(l) = &mut e.liste {
                (l.rang, l.suivre) = (rang, true);
            }
        };
        match v {
            vk::ECHAP | vk::GAUCHE => self.liste = None,
            vk::ENTREE => {
                if let Some(&k) = gardes.get(l.rang.min(n.saturating_sub(1))) {
                    self.choisir(k, t);
                }
            }
            vk::HAUT if n > 0 => aller(self, (l.rang.min(n - 1) + n - 1) % n),
            vk::BAS if n > 0 => aller(self, (l.rang.min(n - 1) + 1) % n),
            vk::PAGE_AVANT => aller(self, l.rang.saturating_sub(vues)),
            vk::PAGE_APRES if n > 0 => aller(self, (l.rang + vues).min(n - 1)),
            vk::DEBUT => aller(self, 0),
            vk::FIN if n > 0 => aller(self, n - 1),
            vk::RETOUR => self.filtrer(|f| {
                f.pop();
            }),
            b'A'..=b'Z' | b'0'..=b'9' | vk::ESPACE => self.filtrer(|f| {
                if f.chars().count() < 24 {
                    f.push(char::from(v).to_ascii_lowercase());
                }
            }),
            vk::PAVE_0..=vk::PAVE_9 => self.filtrer(|f| {
                if f.chars().count() < 24 {
                    f.push(char::from(v - vk::PAVE_0 + b'0'));
                }
            }),
            _ => {}
        }
    }

    fn filtrer(&mut self, change: impl FnOnce(&mut String)) {
        if let Some(l) = &mut self.liste {
            change(&mut l.filtre);
            (l.rang, l.defile, l.suivre) = (0, 0.0, true);
        }
    }

    /// Cette touche est à la fenêtre, telle qu'elle est maintenant.
    fn veut(&self, v: u8) -> bool {
        self.saisie.is_some()
            || self.liste.is_some()
            || matches!(
                v,
                vk::ECHAP | vk::HAUT..=vk::BAS | vk::GAUCHE | vk::ENTREE | vk::RETOUR | vk::TAB | vk::CLAIR | vk::PAGE_AVANT | vk::PAGE_APRES
            )
            || matches!(v, vk::PAVE_0 | vk::PAVE_2 | vk::PAVE_4 | vk::PAVE_5 | vk::PAVE_6 | vk::PAVE_8)
    }

    /// Quand redessiner sans qu'on ait rien fait : le trait de saisie, une réponse qui ne vient pas, un menu qui se tait.
    fn reveil(&self, t: Instant) -> Option<Duration> {
        let mut r = Vec::new();
        if self.saisie.is_some() {
            r.push(CLIGNOTER);
        }
        if let Some(a) = self.attendues.iter().filter(|a| a.ordre != EN_MAIN).map(|a| a.quand).min() {
            r.push(ATTENTE.saturating_sub(t.duration_since(a)));
        }
        if let Some(vu) = self.vu.filter(|_| self.vivant(t)) {
            r.push(MUET.saturating_sub(t.duration_since(vu)));
        }
        r.into_iter().min().map(|d| d.max(Duration::from_millis(15)))
    }

    /// Oublie les valeurs que le menu n'a jamais confirmées.
    fn vieillir(&mut self, t: Instant) {
        self.attendues.retain(|a| a.ordre == EN_MAIN || t.duration_since(a.quand) < ATTENTE);
    }
}

/// Pour chercher : sans accents ni majuscules.
fn sans_accents(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '’' => '\'',
            c => c,
        })
        .collect()
}

// ---------------------------------------------------------------- la vraie, une par programme

/// Lu par la présentation des images et par les entrées : rien d'autre ne coûte quand elle est fermée.
static OUVERTE: AtomicBool = AtomicBool::new(false);
/// Une saisie ou une liste : toutes les touches sont à elle.
static TAPE: AtomicBool = AtomicBool::new(false);
/// La dernière taille de l'image présentée, et sa forme (DXGI_FORMAT, 0 : aucune image encore). Changées ensemble, sous le verrou de `COMMUN`.
static ECRAN: AtomicU64 = AtomicU64::new(0);
static FORME: AtomicI32 = AtomicI32::new(0);
/// Rien ne peut la montrer (le programme de la carte, le fil de dessin) : elle ne s'ouvre plus. Sinon elle garderait la souris sans se voir.
static IMPOSSIBLE: AtomicBool = AtomicBool::new(false);
/// C'est celle des réglages (F10) qui est ouverte.
static REGLAGES: AtomicBool = AtomicBool::new(false);
/// La souris peut tirer la fenêtre, là où elle est.
static SE_TIRE: AtomicBool = AtomicBool::new(false);
static COMMUN: LazyLock<(Mutex<Deux>, Condvar)> =
    LazyLock::new(|| (Mutex::new(Deux { mods: Etat::new(), reglages: Etat::new() }), Condvar::new()));
static ORDONNER: OnceLock<Ordonner> = OnceLock::new();

/// Un ordre pour le menu : du texte et sa longueur.
pub type Ordonner = unsafe extern "C" fn(*const u8, u32);

/// Le menu de mods (F4) et celui des réglages (F10). Une seule est ouverte à la fois : la souris, le dessin et l'écran ne
/// connaissent qu'elle, et c'est elle que donne `*e`. Fermées, c'est le menu de mods.
struct Deux {
    mods: Etat,
    reglages: Etat,
}

impl std::ops::Deref for Deux {
    type Target = Etat;
    fn deref(&self) -> &Etat {
        if self.reglages.ouverte { &self.reglages } else { &self.mods }
    }
}

impl std::ops::DerefMut for Deux {
    fn deref_mut(&mut self) -> &mut Etat {
        if self.reglages.ouverte { &mut self.reglages } else { &mut self.mods }
    }
}

impl Deux {
    /// Les deux places, si l'une vient de changer pour de bon.
    fn a_garder(&mut self) -> Option<[places::Place; 2]> {
        let oui = std::mem::take(&mut self.mods.a_ranger) | std::mem::take(&mut self.reglages.a_ranger);
        oui.then_some([self.mods.place, self.reglages.place])
    }
}

fn etat() -> MutexGuard<'static, Deux> {
    COMMUN.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// Après un changement : les drapeaux, les ordres, et le dessin. Ceux des réglages attendent qu'on vienne les prendre.
fn suite(mut e: MutexGuard<'_, Deux>, redessiner: bool) {
    OUVERTE.store(e.ouverte, Relaxed);
    REGLAGES.store(e.reglages.ouverte, Relaxed);
    TAPE.store(e.ouverte && (e.saisie.is_some() || e.liste.is_some()), Relaxed);
    SE_TIRE.store(e.se_tire(), Relaxed);
    let ordres = std::mem::take(&mut e.mods.ordres);
    drop(e);
    if let Some(&ordonner) = ORDONNER.get() {
        for o in ordres {
            // SAFETY: la fonction du menu, jamais déchargé ; un texte à nous et sa longueur, le temps de l'appel.
            unsafe { ordonner(o.as_ptr(), o.len() as u32) };
        }
    }
    if redessiner {
        COMMUN.1.notify_all();
    }
}

/// Le menu est chargé et sait recevoir des ordres : la fenêtre remplace son panneau de texte.
pub fn brancher(ordonner: Ordonner, anglais: bool) {
    let _ = ORDONNER.set(ordonner);
    etat().mods.anglais = anglais;
}

/// Les places des deux fenêtres se gardent dans ce dossier, celui des réglages : lues ici, une fois, au démarrage.
pub fn retenir(dossier: &std::path::Path) {
    if let Some([mods, reglages]) = places::ouvrir(dossier) {
        let mut e = etat();
        (e.mods.place, e.reglages.place) = (mods, reglages);
    }
}

/// La fenêtre est là pour ce menu.
pub fn branchee() -> bool {
    ORDONNER.get().is_some()
}

/// Ce que dit le menu : son modèle entier, « B » (toujours là, rien de neuf), ou rien du tout : il se cache.
pub fn recevoir(texte: &str) {
    if texte.is_empty() {
        return refermer();
    }
    let mut e = etat();
    let t = Instant::now();
    let change = e.mods.recevoir(texte, t);
    let disponible = !e.reglages.ouverte && !super::menu_shown() && branchee() && !IMPOSSIBLE.load(Relaxed);
    let ouverture = e.mods.proposer_creation(texte, disponible, t);
    let montrer = (change || ouverture) && e.mods.ouverte && !e.reglages.ouverte;
    suite(e, montrer);
    if ouverture { peintre(); }
}

/// Le menu de mods se ferme, et rend le clavier et la souris.
fn refermer() {
    let mut e = etat();
    if e.mods.ouverte {
        e.mods.abandonner();
        suite(e, true);
    }
}

/// Une faute, ici ou dans les entrées : elle ne remonte pas dans le jeu, la fenêtre se ferme.
pub fn faute(ou: &str) {
    // Une faute qui revient à chaque image ne remplit pas le journal.
    static DITES: AtomicU32 = AtomicU32::new(0);
    if DITES.fetch_add(1, Relaxed) < 10 {
        tracing::error!(ou, pour_de_bon = IMPOSSIBLE.load(Relaxed), "fenêtre du menu : une faute, elle se ferme");
    }
    reglages::panne();
    refermer();
}

/// Une des deux est ouverte, et l'ancien panneau des réglages (F10) ne la cache pas.
pub fn visible() -> bool {
    OUVERTE.load(Relaxed) && !super::menu_shown()
}

/// Ouverte, même si le menu des réglages la cache : la présentation lit ce drapeau avec celui des panneaux.
pub(super) fn ouverte() -> bool {
    OUVERTE.load(Relaxed)
}

/// Une valeur se tape, ou une liste est ouverte : toutes les touches sont à la fenêtre.
pub fn tout_a_elle() -> bool {
    TAPE.load(Relaxed)
}

pub fn basculer() {
    if !branchee() {
        return;
    }
    let mut e = etat();
    let t = Instant::now();
    // Les réglages (F10) sont devant : F4 attend qu'ils soient fermés.
    if e.reglages.ouverte {
        return;
    }
    if e.mods.ouverte {
        e.mods.fermer(t);
    } else if !IMPOSSIBLE.load(Relaxed) {
        e.mods.ouvrir(t);
    }
    let ouvrir = e.mods.ouverte;
    suite(e, true);
    if ouvrir {
        peintre();
    }
}

/// Le jeu n'a plus le clavier ni la souris (une autre fenêtre est devant) : rien ne reste tenu.
pub fn lacher() {
    if OUVERTE.load(Relaxed) {
        let mut e = etat();
        e.relacher(Instant::now());
        suite(e, true);
    }
}

/// Ce que fait la souris ; `x` et `y` de 0 à 1 sur l'image du jeu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Souris {
    Bouge(f32, f32),
    Appuie(f32, f32),
    Relache(f32, f32),
    /// Des crans : positifs vers le haut.
    Molette(f32),
}

pub fn souris(quoi: Souris) {
    if !visible() {
        return;
    }
    let t = Instant::now();
    let [lx, ly] = ecran();
    let mut e = etat();
    let clavier = !e.a_la_souris;
    let dans = |e: &Etat, x: f32, y: f32| {
        let coin = carte::coin(e.emplacement(), [lx, ly]);
        (x * lx as f32 - coin.0, y * ly as f32 - coin.1)
    };
    let change = match quoi {
        Souris::Bouge(x, y) => {
            let main = e.suivre_souris((x * lx as f32, y * ly as f32));
            if matches!(e.prise, Some(Prise::Barre { .. })) {
                // Seule sa place change : l'image, déjà faite, est posée ailleurs.
                if e.tirer([lx, ly], carte::taille()) {
                    carte::deplacer(e.emplacement());
                }
                false
            } else if main {
                let (x, y) = dans(&e, x, y);
                e.bouger(x, y, t) || clavier
            } else {
                false
            }
        }
        Souris::Appuie(x, y) => {
            (e.souris, e.a_la_souris) = ((x * lx as f32, y * ly as f32), true);
            let (x, y) = dans(&e, x, y);
            e.appuyer(x, y, t);
            carte::deplacer(e.emplacement());
            true
        }
        Souris::Relache(..) => {
            e.relacher(t);
            true
        }
        Souris::Molette(crans) => e.molette(crans),
    };
    suite(e, change);
}

/// Une touche du menu de mods ; `encore` : combien de fois elle s'est déjà répétée.
pub fn touche(v: u8, encore: u32) {
    let mut e = etat();
    if e.mods.ouverte && !e.reglages.ouverte {
        e.mods.touche(v, encore, Instant::now());
        suite(e, true);
    }
}

/// Cette touche, si on l'appuie maintenant, est au menu de mods et pas au jeu. Les réglages, eux, prennent tout le clavier.
pub fn veut(v: u8) -> bool {
    visible() && !reglages::ouverts() && etat().mods.veut(v)
}

/// La souris est sur la barre, ou la tient : le pointeur le montre.
pub fn se_tire() -> bool {
    SE_TIRE.load(Relaxed)
}

/// Celles que la fenêtre répète quand on les tient.
pub fn repete(v: u8) -> bool {
    matches!(v, vk::HAUT | vk::BAS | vk::GAUCHE | vk::DROITE | vk::PAVE_2 | vk::PAVE_4 | vk::PAVE_6 | vk::PAVE_8 | vk::PAGE_AVANT | vk::PAGE_APRES | vk::TAB)
        || v == vk::RETOUR && tout_a_elle()
}

fn ecran() -> [u32; 2] {
    let v = ECRAN.load(Relaxed);
    if v == 0 { [1920, 1080] } else { [(v >> 32) as u32, v as u32] }
}

/// L'image présentée a cette taille et cette forme ; vrai si la fenêtre devait être faite pour une autre.
fn noter_ecran(l: u32, h: u32, forme: i32) -> bool {
    let v = u64::from(l) << 32 | u64::from(h);
    if ECRAN.load(Relaxed) == v && FORME.load(Relaxed) == forme {
        return false;
    }
    {
        // Sous son verrou, le fil de dessin lit les deux ensemble, et ne s'endort pas juste avant d'être réveillé.
        let _e = etat();
        ECRAN.store(v, Relaxed);
        FORME.store(forme, Relaxed);
    }
    COMMUN.1.notify_all();
    true
}

/// Le fil qui dessine : né à la première ouverture, il dort tant que rien ne change.
fn peintre() {
    static NE: OnceLock<()> = OnceLock::new();
    NE.get_or_init(|| {
        let r = std::thread::Builder::new().name("menu de mods : dessin".into()).spawn(|| {
            let mut polices = police::Polices::new();
            let mut faite = [0u32; 2];
            loop {
                // Une place à garder s'écrit ici : ni la souris ni une image n'attendent le disque.
                let places = etat().a_garder();
                if let Some(places) = places {
                    places::garder(places);
                }
                {
                    let e = etat();
                    if !e.ouverte {
                        // Fermée : son image ne sert plus, et le fil attend.
                        carte::oublier();
                        faite = [0; 2];
                        drop(COMMUN.1.wait(e).unwrap_or_else(|e| e.into_inner()));
                        continue;
                    }
                }
                let debut = Instant::now();
                let (vue, reglages, lieu, forme) = {
                    let mut e = etat();
                    e.vieillir(debut);
                    (Etat::clone(&e), e.reglages.ouverte, ecran(), FORME.load(Relaxed))
                };
                let posee = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (toile, mise, defile, liste) = dessin::peindre(&vue, &mut polices, lieu, Instant::now());
                    let mut garde = etat();
                    // L'autre menu s'est ouvert entre-temps : ce dessin n'est pas le sien.
                    if garde.reglages.ouverte != reglages || garde.atelier() != vue.atelier() {
                        return true;
                    }
                    let e: &mut Etat = &mut garde;
                    // La page ou la liste ont pu défiler pour suivre les flèches ; un geste fait entre-temps garde le dernier mot.
                    if e.suivre == vue.suivre && e.visee == vue.visee && e.page == vue.page && e.defile == vue.defile {
                        if let Some(d) = e.defile.get_mut(vue.page) {
                            *d = defile;
                        }
                        e.suivre = false;
                    }
                    if let (Some(l), Some(d)) = (&mut e.liste, liste)
                        && vue.liste.as_ref() == Some(l)
                    {
                        (l.defile, l.suivre) = (d, false);
                    }
                    e.mise = Arc::new(mise);
                    let place = e.emplacement();
                    // Sous une souris immobile, la page a pu glisser : ce qu'elle touche maintenant s'allume.
                    if e.a_la_souris && e.prise.is_none() {
                        let c = carte::coin_de(place, lieu, [toile.l as f32, toile.h as f32]);
                        let (x, y) = (e.souris.0 - c.0, e.souris.1 - c.1);
                        e.bouger(x, y, Instant::now());
                    }
                    drop(garde);
                    carte::poser(toile, place, lieu, forme)
                }));
                // Elle ne garde pas la souris sans se voir, et une faute de dessin ne se répète pas en boucle.
                if !matches!(posee, Ok(true)) {
                    faute("dessin");
                    continue;
                }
                let e = etat();
                // Un changement pendant le dessin : on recommence, à son rythme.
                let pareil = e.ouverte == vue.ouverte
                    && e.reglages.ouverte == reglages
                    && memes(&e, &vue)
                    && (ecran(), FORME.load(Relaxed)) == (lieu, forme)
                    && faite == lieu
                    && !(e.mods.a_ranger || e.reglages.a_ranger);
                faite = lieu;
                if pareil {
                    let attendre = e.reveil(Instant::now());
                    drop(match attendre {
                        Some(d) => COMMUN.1.wait_timeout(e, d).unwrap_or_else(|e| e.into_inner()).0,
                        None => COMMUN.1.wait(e).unwrap_or_else(|e| e.into_inner()),
                    });
                } else {
                    drop(e);
                    std::thread::sleep(DESSIN.saturating_sub(debut.elapsed()));
                }
            }
        });
        if let Err(e) = r {
            tracing::error!(error = %e, "menu de mods : pas de fil pour dessiner la fenêtre");
            IMPOSSIBLE.store(true, Relaxed);
            faute("fil de dessin");
        }
    });
}

/// L'image de `a` serait celle de `b`.
fn memes(a: &Etat, b: &Etat) -> bool {
    let modele = match (&a.modele, &b.modele) {
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        (None, None) => true,
        _ => false,
    };
    modele
        && (a.page, &a.defile, &a.deplies, a.zone, &a.visee, a.sous, &a.survol) == (b.page, &b.defile, &b.deplies, b.zone, &b.visee, b.sous, &b.survol)
        && (&a.saisie, &a.attendues, &a.dit, &a.prise, a.a_la_souris) == (&b.saisie, &b.attendues, &b.dit, &b.prise, b.a_la_souris)
        && a.liste.as_ref().map(|l| (&l.id, &l.filtre, l.rang, l.defile)) == b.liste.as_ref().map(|l| (&l.id, &l.filtre, l.rang, l.defile))
}

/// Le pointeur de la fenêtre, de `cote` pixels : ses pixels (rouge, vert, bleu, transparence, couleurs multipliées).
pub fn pointeur(cote: usize) -> Vec<u8> {
    dessin::pointeur(cote).octets().to_vec()
}
