//! HNH, 22 déc. 2026 : le chemin critique du processeur (`LARP_HNH_CHEMIN=<fichier>`,
//! coupé par défaut).
//!
//! La chronologie C23 dit QUAND chaque liste du jeu est faite. Dans la partie B du
//! 20 décembre, une seule liste commence près de 17 ms après que son fil s'est libéré, et
//! retient l'envoi de la moitié de l'image. Elle ne dit pas ce que ce fil attendait.
//! Cette sonde le dit : pour chaque attente d'un fil du jeu, sa durée, l'endroit du jeu
//! qui attend, le fil qui l'a réveillé, d'où et quand ; pour chaque phase de rendu, son
//! numéro, son fil, sa durée et le temps de processeur qu'elle a vraiment eu.
//!
//! Tout se passe dans de courtes fenêtres (`LARP_HNH_CHEMIN_FENETRE=<durée>/<période>` en
//! secondes, 2/60 par défaut). Hors d'une fenêtre, un appel ne coûte qu'une lecture. Sans
//! la variable, aucune fonction du jeu n'est remplacée et rien n'est réservé.
//!
//! Une attente de moins de 20 us n'est pas écrite. Le réveil connu est le PREMIER signal du
//! même objet depuis que quelqu'un s'est mis à l'attendre, avec le nombre de signaux passés
//! depuis : c'est le bon s'il n'y en a qu'un, une indication sinon (une file partagée, ou deux
//! objets dans la même case). Chaque ligne porte le temps de processeur de son fil à ses deux
//! bouts : entre deux lignes, on voit s'il travaillait ou s'il attendait autrement (un verrou).
//! Aucun contenu du jeu n'est écrit : des instants, des numéros et des décalages dans son
//! programme. Le fichier reste sur ce PC.
//!
//! 23 déc. : chaque travail des ouvriers du jeu y a aussi sa ligne (sa fonction, sa file, ceux
//! qui l'attendent, les places où il commence et finit), et un second fichier, `<nom>-fils.csv`,
//! dit juste après chaque fenêtre combien de processeur prend CHAQUE fil du programme, les nôtres
//! et ceux de Direct3D compris. Un fil à nous regarde aussi, pendant la fenêtre, à quelle adresse
//! sont les fils occupés du jeu, nos traducteurs et notre fil d'envoi ([`regard`]) ;
//! `<nom>-modules.csv` dit à quel fichier elles sont. Chaque
//! écriture du jeu arrêtée par nos gardes de la mémoire a aussi sa ligne ([`garde`]), et chaque
//! appel de la couche ou du jeu qui change la carte mémoire du programme ([`systeme`]) : il
//! interrompt tous les cœurs où un fil du programme tourne. Chaque envoi à la carte y a la sienne
//! aussi, avec ce qu'il porte ([`envoi`]).
//!
//! 24 déc. : `<nom>-comptes.csv` dit combien de dessins, de tables et de recherches nos traducteurs
//! ont faits pendant la fenêtre, et ce qui a vidé leurs mémoires ([`comptes`]).
//!
//! 28 déc. : six travaux sur dix du jeu ne font qu'exécuter une tâche d'un de ses graphes. Leur ligne dit
//! maintenant laquelle (`d` : sa vraie fonction ; `e` : le nom que le jeu lui donne, un nombre, et le bas de
//! l'adresse de sa fiche), et chaque tâche d'un graphe a sa ligne ([`tache`]) : un travail en enchaîne plusieurs.

mod comptes;
pub(crate) mod regard;

use std::cell::Cell;
use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
    fence,
};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
use windows_sys::Win32::System::Threading::{GetCurrentProcessorNumber, GetCurrentThread, GetCurrentThreadId};

/// Ce qu'une ligne raconte, son premier champ.
const ATTENTE: u64 = 1;
const PHASE: u64 = 2;
const APPEL: u64 = 3;
const IMAGE: u64 = 4;
const SOMMEIL: u64 = 5;
const TRAVAIL: u64 = 7;
const REGARD: u64 = 8;
const GARDE: u64 = 9;
const SYSTEME: u64 = 10;
const ENVOI: u64 = 11;
const TACHE: u64 = 12;

/// La préparation du lancer de rayons : la phase qui retient l'image.
const PHASE_RT: u32 = 78;
/// Le début de l'image : la première phase, sur le fil qui la finira.
const PHASE_DEBUT: u32 = 62;

/// Un appel du jeu dans la couche, mesuré quand il dure ([`appel`]).
#[derive(Clone, Copy)]
#[repr(u64)]
pub enum Appel {
    /// Construction de structures de lancer de rayons ; leur nombre.
    Structures = 1,
    /// La liste de toutes les structures connues, refaite pour une structure du haut ; son
    /// nombre d'entrées.
    Table = 2,
    /// La fin d'un appel de construction, faite par le fil qui traduit sa liste
    /// ([`crate::rt::hnh_derriere`]) ; leur nombre.
    Derriere = 3,
}

/// Les parties d'un appel [`Appel::Structures`] ou [`Appel::Derriere`], dans l'ordre du fichier (deux par
/// colonne : `c`, `d`, `e`, `cycles_signal`).
#[derive(Clone, Copy)]
pub(crate) enum Partie {
    /// La description du jeu, lue et traduite.
    Lecture = 0,
    /// La taille de la structure (signature, et question au pilote).
    Taille = 1,
    /// Sa place et sa mémoire de travail.
    Place = 2,
    /// La liste ouverte pour nos ordres.
    Ouverture = 3,
    /// Les données du jeu mises à jour dans la mémoire de la carte.
    Donnees = 4,
    /// Tout le reste avant les ordres : décodages, génération d'avant, publication.
    Preparation = 5,
    /// Les ordres qui recopient les positions.
    Copies = 6,
    /// Les ordres de construction.
    Ordres = 7,
}
const PARTIES: usize = 8;

/// Les attentes et les appels plus courts ne sont pas écrits.
const SEUIL_NS: u64 = 20_000;

const MOTS: usize = 13;
/// Une seconde d'une scène chargée en remplit jusqu'à 590 000 (28 déc., avec les tâches).
const LIGNES: usize = 1 << 20;
const REVEILS: usize = 1 << 12;
/// Fils nommés dans le fichier ; ceux d'après ont un numéro, sans identifiant.
const FILS_MAX: usize = 512;
/// Niveaux d'appel gardés, parmi ceux qui sont dans le programme du jeu.
const PILE: usize = 4;

const COUPE: u32 = 0;
const ENREGISTRE: u32 = 1;
const VIDE: u32 = 2;

/// Le second fichier : un fil par ligne. `numero` : le sien dans le premier (0 : aucun) ;
/// `cycles` sur `duree`, les deux au compteur du processeur ; `noyau_us` : depuis sa naissance,
/// son temps dans le noyau de Windows (surveillance de la mémoire, réveils), et `calcul_us` le
/// reste. Entre deux fenêtres, leur différence est précise ; dans une seule, non (15,6 ms).
const ENTETE_FILS: &str = "fenetre,tid,numero,priorite,places,cycles,duree,noyau_us,calcul_us,module,nom\n";
/// Le troisième : où chaque fichier du programme est en mémoire.
const ENTETE_MODULES: &str = "fenetre,debut,taille,nom\n";
/// Sur combien de temps le second fichier mesure chaque fil.
const RELEVE: Duration = Duration::from_millis(400);

const ENTETE: &str = "fenetre,sorte,fil,image,debut_ns,fin_ns,a,b,c,d,e,p1,p2,p3,p4,cycles_debut,cycles_fin,cycles_signal\n";

/// Une ligne : le premier mot est écrit en dernier, 0 = pas encore écrite.
struct Ligne([AtomicU64; MOTS]);

/// Le premier signal d'un objet depuis qu'on s'est mis à l'attendre : l'objet (écrit en
/// dernier, 0 pendant l'écriture), l'instant, le fil et l'endroit, la pile au-dessus, combien
/// de signaux depuis, et le temps de processeur du fil qui l'a donné.
struct Reveil([AtomicU64; 6]);

/// Ce qu'une attente sait du signal qui l'a finie (tout à 0 : rien).
#[derive(Clone, Copy, Default)]
struct Signal {
    quand: u64,
    /// Le fil, et l'endroit du jeu dans les 32 bits du haut.
    qui: u64,
    pile: u64,
    combien: u64,
    cycles: u64,
}

struct Sonde {
    base: Instant,
    duree: u64,
    periode: u64,
    etat: AtomicU32,
    fin: AtomicU64,
    prochaine: AtomicU64,
    fenetre: AtomicU32,
    image: AtomicU64,
    suivant: AtomicUsize,
    perdues: AtomicU64,
    lignes: Box<[Ligne]>,
    reveils: Box<[Reveil]>,
    /// Début et taille du programme du jeu en mémoire.
    jeu: (AtomicUsize, AtomicUsize),
    /// Où finit son code, en décalage dans le programme.
    code: AtomicUsize,
}

thread_local! {
    static FIL: Cell<u32> = const { Cell::new(0) };
    /// Questions de taille de structures posées au pilote dans la phase en cours, et leur durée.
    static QUESTIONS: Cell<(u32, u64)> = const { Cell::new((0, 0)) };
    /// Les parties de l'appel en cours, en nanosecondes.
    static PARTIE: Cell<[u32; PARTIES]> = const { Cell::new([0; PARTIES]) };
}

/// Compte le temps des parties d'un appel ; muet hors fenêtre.
pub(crate) struct Chrono(Option<(&'static Sonde, u64)>, #[cfg(test)] Option<Instant>);

impl Chrono {
    pub(crate) fn neuf() -> Self {
        Self(
            en_cours().map(|s| (s, s.ns())),
            #[cfg(test)]
            banc::depart(),
        )
    }

    /// Le temps passé depuis la borne d'avant va à `partie`.
    #[inline]
    pub(crate) fn borne(&mut self, partie: Partie) {
        #[cfg(test)]
        banc::borne(&mut self.1, partie);
        if let Some((s, avant)) = &mut self.0 {
            let t = s.ns();
            compter(partie, t.saturating_sub(*avant));
            *avant = t;
        }
    }
}

/// Les mêmes parties, additionnées pour les bancs, hors de toute fenêtre.
#[cfg(test)]
pub(crate) mod banc {
    use super::{PARTIES, Partie};
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
    use std::time::Instant;

    const NOMS: [&str; PARTIES] = ["lecture", "taille", "place", "ouverture", "données", "préparation", "copies", "ordres"];
    /// Où vont les temps : le rang d'une ligne, plus un ; zéro : nulle part.
    static VERS: AtomicUsize = AtomicUsize::new(0);
    static SOMMES: [[AtomicU64; PARTIES]; 4] = [const { [const { AtomicU64::new(0) }; PARTIES] }; 4];

    pub(crate) fn vers(ligne: Option<usize>) {
        VERS.store(ligne.map_or(0, |l| l + 1), Relaxed);
    }

    pub(super) fn depart() -> Option<Instant> {
        (VERS.load(Relaxed) != 0).then(Instant::now)
    }

    pub(super) fn borne(avant: &mut Option<Instant>, partie: Partie) {
        let (Some(d), Some(ligne)) = (avant, VERS.load(Relaxed).checked_sub(1)) else { return };
        let t = Instant::now();
        SOMMES[ligne][partie as usize].fetch_add((t - *d).as_nanos() as u64, Relaxed);
        *d = t;
    }

    /// Les parties d'une ligne, en µs par chose comptée, et remises à zéro.
    pub(crate) fn dire(ligne: usize, combien: f64) -> String {
        let us = SOMMES[ligne].each_ref().map(|s| s.swap(0, Relaxed) as f64 / 1e3 / combien);
        let tout: Vec<String> = NOMS.iter().zip(us).map(|(nom, us)| format!("{nom} {us:.1}")).collect();
        format!("{:.1} µs : {}", us.iter().sum::<f64>(), tout.join(", "))
    }
}

fn compter(partie: Partie, ns: u64) {
    let mut p = PARTIE.get();
    let v = &mut p[partie as usize];
    *v = v.saturating_add(ns.min(u64::from(u32::MAX)) as u32);
    PARTIE.set(p);
}

/// Les identifiants de Windows des fils vus, dans l'ordre de leur numéro (le premier a le
/// numéro 1), et leur nombre. Ni verrou ni réservation : c'est un fil du jeu qui écrit.
static FILS: [AtomicU32; FILS_MAX] = [const { AtomicU32::new(0) }; FILS_MAX];
static VUS: AtomicU32 = AtomicU32::new(0);

fn fil() -> u32 {
    FIL.with(|f| {
        if f.get() == 0 {
            let numero = VUS.fetch_add(1, Relaxed) + 1;
            if let Some(place) = FILS.get(numero as usize - 1) {
                // SAFETY: sans condition.
                place.store(unsafe { GetCurrentThreadId() }, Relaxed);
            }
            f.set(numero);
        }
        f.get()
    })
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
}

/// Le temps de processeur d'un fil (0 : Windows ne le dit pas).
///
/// # Safety
/// `fil` est une poignée ouverte avec le droit de lecture, ou celle du fil courant.
pub(crate) unsafe fn cycles_de(fil: *mut core::ffi::c_void) -> u64 {
    let mut c = 0;
    // SAFETY: d'après le contrat, et une adresse valable pendant l'appel.
    if unsafe { QueryThreadCycleTime(fil, &mut c) } == 0 { 0 } else { c }
}

fn cycles() -> u64 {
    // SAFETY: le fil courant.
    unsafe { cycles_de(GetCurrentThread() as _) }
}

/// La place (le processeur) où le fil courant tourne en ce moment.
fn place() -> u64 {
    // SAFETY: sans condition.
    u64::from(unsafe { GetCurrentProcessorNumber() })
}

pub(crate) fn tsc() -> u64 {
    // SAFETY: présent sur tout processeur x86-64.
    unsafe { core::arch::x86_64::_rdtsc() }
}

impl Sonde {
    fn neuve(lignes: usize, duree: Duration, periode: Duration) -> Self {
        Self {
            base: Instant::now(),
            duree: duree.as_nanos() as u64,
            periode: periode.as_nanos() as u64,
            etat: AtomicU32::new(COUPE),
            fin: AtomicU64::new(0),
            prochaine: AtomicU64::new(periode.as_nanos() as u64),
            fenetre: AtomicU32::new(0),
            image: AtomicU64::new(0),
            suivant: AtomicUsize::new(0),
            perdues: AtomicU64::new(0),
            lignes: (0..lignes).map(|_| Ligne([const { AtomicU64::new(0) }; MOTS])).collect(),
            reveils: (0..REVEILS).map(|_| Reveil([const { AtomicU64::new(0) }; 6])).collect(),
            jeu: (AtomicUsize::new(0), AtomicUsize::new(0)),
            code: AtomicUsize::new(0),
        }
    }

    #[inline]
    fn active(&self) -> bool {
        self.etat.load(Relaxed) == ENREGISTRE
    }

    fn ns(&self) -> u64 {
        self.base.elapsed().as_nanos() as u64 + 1
    }

    /// Les endroits du jeu au-dessus de l'appel, du plus proche au plus lointain, en
    /// décalages dans son programme (0 : aucun de plus).
    fn pile(&self, cadres_lus: usize) -> [u32; PILE] {
        let mut r = [0; PILE];
        let (base, taille) = (self.jeu.0.load(Relaxed), self.jeu.1.load(Relaxed));
        if base == 0 {
            return r;
        }
        let mut cadres = [std::ptr::null_mut(); 12];
        let demandes = cadres_lus.min(cadres.len()) as u32;
        // SAFETY: autant de places que demandé ; la lecture s'arrête au premier cadre inconnu.
        let n = unsafe { RtlCaptureStackBackTrace(1, demandes, cadres.as_mut_ptr(), std::ptr::null_mut()) };
        let dans = cadres[..usize::from(n)].iter().filter_map(|&c| (c as usize).checked_sub(base).filter(|&d| d < taille));
        for (place, d) in r.iter_mut().zip(dans) {
            *place = d as u32;
        }
        r
    }

    fn ecrire(&self, sorte: u64, mots: [u64; MOTS - 1]) {
        self.ecrire_pour(fil(), sorte, mots);
    }

    /// Une ligne sur le fil `numero`, écrite par lui ou par un autre.
    fn ecrire_pour(&self, numero: u32, sorte: u64, mots: [u64; MOTS - 1]) {
        let k = self.suivant.fetch_add(1, Relaxed);
        let Some(ligne) = self.lignes.get(k) else {
            self.perdues.fetch_add(1, Relaxed);
            return;
        };
        for (place, mot) in ligne.0[1..].iter().zip(mots) {
            place.store(mot, Relaxed);
        }
        let image = self.image.load(Relaxed) & 0xFFFF_FFFF;
        ligne.0[0].store(sorte | u64::from(numero) << 8 | image << 32, Release);
    }

    /// Une ligne qui a duré, avec la pile du jeu au-dessus ; `temps` : le temps de processeur
    /// du fil à son début, à sa fin, et celui du fil qui l'a réveillé.
    fn ligne_longue(&self, sorte: u64, debut: u64, fin: u64, champs: [u64; 5], temps: [u64; 3]) {
        let p = self.pile(12).map(u64::from);
        let [a, b, c, d, e] = champs;
        self.ecrire(sorte, [debut, fin, a, b, c, d, e, p[0] | p[1] << 32, p[2] | p[3] << 32, temps[0], temps[1], temps[2]]);
    }

    /// `objet` 0 : plusieurs objets à la fois, dont le signal n'est pas cherché.
    fn attente(&self, objet: usize, ms: u32, attendre: impl FnOnce() -> u32) -> u32 {
        self.oublier(objet);
        let avant = cycles();
        let debut = self.ns();
        let r = attendre();
        let fin = self.ns();
        if fin - debut >= SEUIL_NS && self.active() {
            let apres = cycles();
            let s = self.signal(objet, debut, fin).unwrap_or_default();
            let reponse = u64::from(r) | u64::from(ms.min(0xFFFF)) << 32 | s.combien.min(0xFFFF) << 48;
            self.ligne_longue(ATTENTE, debut, fin, [objet as u64, s.quand, s.qui, s.pile, reponse], [avant, apres, s.cycles]);
        }
        r
    }

    /// Une attente de `objet` commence : le prochain signal est le premier.
    fn oublier(&self, objet: usize) {
        let tete = &self.reveils[case(objet)].0[0];
        if tete.load(Relaxed) == objet as u64 {
            tete.store(0, Relaxed);
        }
    }

    /// Avant le signal lui-même, pour que le fil réveillé le trouve toujours écrit.
    fn reveil(&self, objet: usize) {
        let w = &self.reveils[case(objet)].0;
        if w[0].load(Relaxed) == objet as u64 {
            w[4].fetch_add(1, Relaxed);
            return;
        }
        let p = self.pile(8).map(u64::from);
        w[0].store(0, Relaxed);
        fence(Release);
        w[1].store(self.ns(), Relaxed);
        w[2].store(u64::from(fil()) | p[0] << 32, Relaxed);
        w[3].store(p[1] | p[2] << 32, Relaxed);
        w[4].store(1, Relaxed);
        w[5].store(cycles(), Relaxed);
        w[0].store(objet as u64, Release);
    }

    /// Le signal de `objet` donné pendant une attente de `debut` à `fin`. Un signal d'avant
    /// l'aurait rendue immédiate : il n'est pas le sien.
    fn signal(&self, objet: usize, debut: u64, fin: u64) -> Option<Signal> {
        let w = &self.reveils[case(objet)].0;
        if objet == 0 || w[0].load(Acquire) != objet as u64 {
            return None;
        }
        let [quand, qui, pile, combien, cycles] = [1, 2, 3, 4, 5].map(|i| w[i].load(Relaxed));
        fence(Acquire);
        let entier = w[0].load(Relaxed) == objet as u64;
        (entier && (debut..=fin).contains(&quand)).then_some(Signal { quand, qui, pile, combien, cycles })
    }

    /// Une fonction du jeu en décalage dans son programme ; une des nôtres (un morceau de
    /// phase découpée) par le bas de son adresse, avec le bit 63.
    fn fonction(&self, adresse: usize) -> u64 {
        let (base, taille) = (self.jeu.0.load(Relaxed), self.jeu.1.load(Relaxed));
        match adresse.checked_sub(base).filter(|&d| d < taille) {
            Some(d) => d as u64,
            None => 1 << 63 | adresse as u64 & 0xFFFF_FFFF,
        }
    }

    fn phase<R>(&self, p: Phase, faire: impl FnOnce() -> R) -> R {
        QUESTIONS.set((0, 0));
        let avant = cycles();
        let depart = place();
        let debut = self.ns();
        let r = regard::occupe(if p.numero == PHASE_RT { regard::RETIENT } else { regard::ENREGISTRE }, faire);
        if p.numero == PHASE_DEBUT {
            regard::entre_deux();
        }
        let fin = self.ns();
        let apres = cycles();
        let (n, ns) = QUESTIONS.replace((0, 0));
        if self.active() {
            let rang = u64::from(p.numero) | u64::from(p.dependance) << 31 | u64::from(p.rang) << 32;
            let questions = u64::from(n) | ns << 32;
            let places = depart | place() << 32;
            self.ecrire(PHASE, [debut, fin, rang, self.fonction(p.fonction), questions, 0, 0, places, 0, avant, apres, 0]);
        }
        r
    }

    /// Chaque travail a sa ligne, même court : ceux qui en attendent un autre ne se retrouvent
    /// que si aucun ne manque.
    fn travail<R>(&self, t: Travail, faire: impl FnOnce() -> R) -> R {
        let depart = place();
        let debut = self.ns();
        let r = regard::occupe(regard::OCCUPE, faire);
        let fin = self.ns();
        if self.active() {
            let fiche = t.fiche as u64 & 0xFFFF_FFFF | u64::from(t.file) << 32 | u64::from(t.combien) << 40;
            let s = t.suivants.map(u64::from);
            let places = depart | place() << 32;
            let (vraie, nom) = t.tache.map_or((0, 0), |t| (self.fonction(t.fonction), t.nommee()));
            self.ecrire(TRAVAIL, [debut, fin, self.fonction(t.fonction), fiche, places, vraie, nom, s[0] | s[1] << 32, s[2] | s[3] << 32, 0, 0, 0]);
        }
        r
    }

    /// Une tâche d'un graphe du jeu, dans un travail ou non.
    fn tache<R>(&self, t: Tache, faire: impl FnOnce() -> R) -> R {
        let depart = place();
        let debut = self.ns();
        let r = faire();
        let fin = self.ns();
        if self.active() {
            let places = depart | place() << 32;
            self.ecrire(TACHE, [debut, fin, self.fonction(t.fonction), t.nommee(), places, 0, 0, 0, 0, 0, 0, 0]);
        }
        r
    }

    fn appel<R>(&self, quoi: Appel, combien: impl FnOnce(&R) -> u64, faire: impl FnOnce() -> R) -> R {
        // Une table est refaite dans une construction : les parties restent celles de l'appel
        // du dehors. Une fin de construction peut être faite dans une autre : chacune les siennes.
        let dehors = matches!(quoi, Appel::Structures | Appel::Derriere);
        let d_avant = if dehors { PARTIE.replace([0; PARTIES]) } else { [0; PARTIES] };
        let avant = cycles();
        let debut = self.ns();
        let r = faire();
        let fin = self.ns();
        if fin - debut >= SEUIL_NS && self.active() {
            let apres = cycles();
            let p = if dehors { PARTIE.get().map(u64::from) } else { [0; PARTIES] };
            let deux = |i: usize| p[i] | p[i + 1] << 32;
            self.ligne_longue(APPEL, debut, fin, [quoi as u64, combien(&r), deux(0), deux(2), deux(4)], [avant, apres, deux(6)]);
        }
        if dehors {
            PARTIE.set(d_avant);
        }
        r
    }

    fn sommeil(&self, ms: u32, dormir: impl FnOnce()) {
        let avant = cycles();
        let debut = self.ns();
        dormir();
        let fin = self.ns();
        if fin - debut >= SEUIL_NS && self.active() {
            let apres = cycles();
            self.ligne_longue(SOMMEIL, debut, fin, [u64::from(ms), 0, 0, 0, 0], [avant, apres, 0]);
        }
    }

    /// La couche garde le bloc de 64 Kio de `at` pour savoir s'il change : `ouvrir` note l'écriture
    /// et rend la main au jeu. `endroit` : l'instruction qui écrit. Le passage par Windows, avant et
    /// après, n'est pas compté.
    fn garde<R>(&self, at: usize, endroit: usize, ouvrir: impl FnOnce() -> R) -> R {
        let debut = self.ns();
        let r = ouvrir();
        let fin = self.ns();
        self.ecrire(GARDE, [debut, fin, self.fonction(endroit), at as u64 >> 16, place(), 0, 0, 0, 0, 0, 0, 0]);
        r
    }

    fn systeme<R>(&self, faire: impl FnOnce() -> R, sorte: impl FnOnce(&R) -> u64) -> R {
        let debut = self.ns();
        let r = faire();
        let fin = self.ns();
        self.ecrire(SYSTEME, [debut, fin, sorte(&r), 0, place(), 0, 0, 0, 0, 0, 0, 0]);
        r
    }

    /// Une image vient d'être présentée, à `t`. Vrai quand une fenêtre se ferme : le fil
    /// d'écriture peut la vider.
    fn image(&self, numero: u64, t: u64) -> bool {
        self.image.store(numero, Relaxed);
        match self.etat.load(Acquire) {
            COUPE if t >= self.prochaine.load(Relaxed) => {
                self.prochaine.store(t + self.periode, Relaxed);
                self.fin.store(t + self.duree, Relaxed);
                self.suivant.store(0, Relaxed);
                self.perdues.store(0, Relaxed);
                self.fenetre.fetch_add(1, Relaxed);
                self.etat.store(ENREGISTRE, Release);
                self.ecrire(IMAGE, [t, t, numero, tsc(), 0, 0, 0, 0, 0, 0, 0, 0]);
                false
            }
            ENREGISTRE => {
                self.ecrire(IMAGE, [t, t, numero, tsc(), 0, 0, 0, 0, 0, 0, 0, 0]);
                let finie = t >= self.fin.load(Relaxed);
                if finie {
                    self.etat.store(VIDE, Release);
                }
                finie
            }
            _ => false,
        }
    }

    /// Écrit la fenêtre fermée et rend la place. Le nombre de lignes écrites.
    fn vider(&self, sortie: &mut impl Write) -> std::io::Result<usize> {
        let fenetre = self.fenetre.load(Relaxed);
        let n = self.suivant.load(Acquire).min(self.lignes.len());
        let mut texte = String::with_capacity(n * 112);
        let mut ecrites = 0;
        for ligne in &self.lignes[..n] {
            // Remise à zéro d'abord : une place dont le fil n'a pas fini d'écrire est laissée.
            let tete = ligne.0[0].swap(0, Acquire);
            if tete == 0 {
                continue;
            }
            use std::fmt::Write as _;
            let m: [u64; MOTS - 1] = std::array::from_fn(|i| ligne.0[i + 1].load(Relaxed));
            let _ = writeln!(
                texte,
                "{fenetre},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                tete & 0xFF, tete >> 8 & 0xFF_FFFF, tete >> 32,
                m[0], m[1], m[2], m[3], m[4], m[5], m[6],
                m[7] & 0xFFFF_FFFF, m[7] >> 32, m[8] & 0xFFFF_FFFF, m[8] >> 32, m[9], m[10], m[11],
            );
            ecrites += 1;
        }
        let perdues = self.perdues.load(Relaxed);
        let murale = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        // Sorte 0 : la fenêtre elle-même (instant, heure murale en ms, compteur du
        // processeur, lignes, lignes perdues).
        let maintenant = self.ns();
        texte.push_str(&format!("{fenetre},0,0,0,{maintenant},{maintenant},{murale},{},{ecrites},{perdues},0,0,0,0,0,0,0,0\n", tsc()));
        // Sorte 6 : les fils connus (numéro, identifiant de Windows, priorité).
        let vus = VUS.load(Relaxed) as usize;
        for (k, tid) in FILS.iter().take(vus).map(|f| f.load(Relaxed)).enumerate() {
            texte.push_str(&format!("{fenetre},6,{},0,0,0,{tid},{},0,0,0,0,0,0,0,0,0,0\n", k + 1, priorite(tid)));
        }
        sortie.write_all(texte.as_bytes())?;
        sortie.flush()?;
        self.etat.store(COUPE, Release);
        Ok(ecrites)
    }
}

/// Priorité du fil décalée de 100 (100 = normale), 0 s'il n'existe plus.
fn priorite(tid: u32) -> i32 {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetThreadPriority, OpenThread, THREAD_QUERY_LIMITED_INFORMATION};
    // SAFETY: lecture seule d'un fil de ce programme ; la poignée est fermée ici.
    unsafe {
        let fil = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
        if fil.is_null() {
            return 0;
        }
        let p = GetThreadPriority(fil);
        CloseHandle(fil);
        if p == i32::MAX { 0 } else { p + 100 }
    }
}

/// Le temps d'un fil dans le noyau et hors de lui depuis sa naissance, en microsecondes.
///
/// # Safety
/// `fil` est une poignée ouverte avec le droit de lecture, ou celle du fil courant.
pub(crate) unsafe fn temps_de(fil: *mut core::ffi::c_void) -> (u64, u64) {
    use windows_sys::Win32::Foundation::FILETIME;
    let mut t = [FILETIME::default(); 4];
    let [ne, fini, noyau, calcul] = &mut t;
    // SAFETY: d'après le contrat, et quatre adresses valables pendant l'appel.
    if unsafe { windows_sys::Win32::System::Threading::GetThreadTimes(fil, ne, fini, noyau, calcul) } == 0 {
        return (0, 0);
    }
    let us = |f: &FILETIME| (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) / 10;
    (us(noyau), us(calcul))
}

/// Combien de processeur chaque fil du programme prend pendant `duree`, à partir de maintenant.
/// Ceux qui n'ont presque rien pris (moins d'un deux-millième) ne sont pas écrits.
fn releve_des_fils(fenetre: u32, duree: Duration, sortie: &mut impl Write) -> std::io::Result<usize> {
    use crate::hnh_essais::{Fil, fils_du_programme, masque};
    // SAFETY: des poignées de fils de ce programme, ouvertes avec le droit de lecture par `ouvrir`.
    let fils: Vec<(Fil, u64)> =
        fils_du_programme().into_iter().filter_map(Fil::ouvrir).map(|f| (unsafe { cycles_de(f.poignee as _) }, f)).map(|(c, f)| (f, c)).collect();
    let debut = tsc();
    std::thread::sleep(duree);
    let ecoule = tsc() - debut;
    let mut ecrits = 0;
    for (f, avant) in &fils {
        // SAFETY: comme ci-dessus.
        let (pris, places, (noyau, calcul)) =
            unsafe { (cycles_de(f.poignee as _).saturating_sub(*avant), masque(f.poignee), temps_de(f.poignee as _)) };
        if pris.saturating_mul(2_000) < ecoule {
            continue;
        }
        let numero = FILS.iter().position(|v| v.load(Relaxed) == f.tid).map_or(0, |k| k + 1);
        let module = f.module().unwrap_or_default().replace(',', " ");
        let nom = nom_du_fil(f).replace([',', '\n', '\r'], " ");
        writeln!(sortie, "{fenetre},{},{numero},{},{places:#x},{pris},{ecoule},{noyau},{calcul},{module},{nom}", f.tid, priorite(f.tid))?;
        ecrits += 1;
    }
    sortie.flush()?;
    Ok(ecrits)
}

/// Le nom qu'un fil s'est donné auprès de Windows ; vide s'il n'en a pas.
pub(crate) fn nom_du_fil(fil: &crate::hnh_essais::Fil) -> String {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::System::Threading::GetThreadDescription;
    let mut texte = std::ptr::null_mut::<u16>();
    // SAFETY: une poignée ouverte avec le droit de lecture ; le texte, terminé par un zéro, est
    // lu puis rendu à Windows.
    unsafe {
        if GetThreadDescription(fil.poignee, &mut texte) < 0 || texte.is_null() {
            return String::new();
        }
        let n = (0..256).take_while(|&i| *texte.add(i) != 0).count();
        let nom = String::from_utf16_lossy(std::slice::from_raw_parts(texte, n));
        LocalFree(texte.cast());
        nom
    }
}

/// Où chaque fichier du programme est en mémoire en ce moment : son début, sa taille, son nom.
pub(crate) fn modules() -> Vec<(usize, usize, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE,
    };
    let mut lus = Vec::new();
    // SAFETY: la liste des fichiers de ce programme, lue puis fermée ici ; la fiche a sa taille.
    unsafe {
        let liste = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, 0);
        if liste == INVALID_HANDLE_VALUE || liste.is_null() {
            return lus;
        }
        let mut fiche = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut encore = Module32FirstW(liste, &mut fiche) != 0;
        while encore {
            let n = fiche.szModule.iter().position(|&c| c == 0).unwrap_or(fiche.szModule.len());
            let nom = String::from_utf16_lossy(&fiche.szModule[..n]).replace([',', '\n', '\r'], " ");
            lus.push((fiche.modBaseAddr as usize, fiche.modBaseSize as usize, nom));
            encore = Module32NextW(liste, &mut fiche) != 0;
        }
        CloseHandle(liste);
    }
    lus
}

/// [`modules`], écrits pour la fenêtre `fenetre`.
fn releve_des_modules(fenetre: u32, sortie: &mut impl Write) -> std::io::Result<usize> {
    let lus = modules();
    for (debut, taille, nom) in &lus {
        writeln!(sortie, "{fenetre},{debut},{taille},{nom}")?;
    }
    sortie.flush()?;
    Ok(lus.len())
}

fn case(objet: usize) -> usize {
    // Les poignées de Windows vont de 4 en 4.
    objet >> 2 & (REVEILS - 1)
}

/// Ce que la phase appelée dit d'elle dans sa fiche.
#[derive(Clone, Copy)]
pub struct Phase {
    pub numero: u32,
    /// Son rang dans l'image.
    pub rang: u32,
    /// Elle dépend d'une tâche du jeu.
    pub dependance: bool,
    /// L'adresse de sa fonction.
    pub fonction: usize,
}

/// Un travail des ouvriers du jeu, lu dans sa fiche avant qu'il commence.
#[derive(Clone, Copy)]
pub struct Travail {
    /// L'adresse de sa fiche, et celle de sa fonction.
    pub fiche: usize,
    pub fonction: usize,
    /// Sa file : le groupe d'ouvriers qui peut le faire.
    pub file: u8,
    /// Combien de travaux l'attendent, et le bas de l'adresse de la fiche des quatre premiers.
    pub combien: u8,
    pub suivants: [u32; 4],
    /// Ce qu'il exécute, si sa fonction ne fait que cela.
    pub tache: Option<Tache>,
}

/// Une tâche d'un graphe du jeu.
#[derive(Clone, Copy)]
pub struct Tache {
    /// L'adresse de sa vraie fonction, et celle de sa fiche (0 : aucune).
    pub fonction: usize,
    pub fiche: usize,
    /// Le nombre que le jeu met à la place de son nom.
    pub nom: u32,
}

impl Tache {
    fn nommee(&self) -> u64 {
        u64::from(self.nom) | (self.fiche as u64) << 32
    }
}

struct Demande {
    sonde: Sonde,
    comptes: comptes::Comptes,
    fermee: SyncSender<()>,
    /// Le fil de [`regard`], à réveiller quand une fenêtre s'ouvre.
    regard: Option<std::thread::Thread>,
}

fn lire_fenetre(texte: Option<&str>) -> (Duration, Duration) {
    let defaut = (Duration::from_secs(2), Duration::from_secs(60));
    let Some((duree, periode)) = texte.and_then(|t| t.split_once('/')) else { return defaut };
    let lire = |t: &str| t.trim().parse::<f64>().ok().filter(|v| (0.1..=3600.0).contains(v)).map(Duration::from_secs_f64);
    match (lire(duree), lire(periode)) {
        (Some(d), Some(p)) if d < p => (d, p),
        _ => defaut,
    }
}

fn demander() -> Option<Demande> {
    let chemin = std::env::var("LARP_HNH_CHEMIN").ok().filter(|c| !c.trim().is_empty() && c != "0")?;
    let (duree, periode) = lire_fenetre(std::env::var("LARP_HNH_CHEMIN_FENETRE").ok().as_deref());
    // Jamais par-dessus un fichier existant : une mesure ne s'efface pas.
    let ouvert = std::fs::OpenOptions::new().write(true).create_new(true).open(&chemin).and_then(|mut f| {
        f.write_all(ENTETE.as_bytes())?;
        Ok(f)
    });
    let mut fichier = match ouvert {
        Ok(f) => std::io::BufWriter::new(f),
        Err(e) => {
            tracing::warn!("chemin critique (HNH, LARP_HNH_CHEMIN) : fichier non créé, sonde coupée : {e}");
            return None;
        }
    };
    let voisin = |quoi: &str, entete: &str| {
        let chemin = std::path::Path::new(&chemin);
        let nom = chemin.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(chemin.with_file_name(format!("{nom}-{quoi}.csv")))
            .and_then(|mut f| f.write_all(entete.as_bytes()).map(|()| std::io::BufWriter::new(f)))
            .inspect_err(|e| tracing::warn!("chemin critique (HNH) : fichier « {quoi} » non créé, la sonde s'en passe : {e}"))
            .ok()
    };
    let mut fils = voisin("fils", ENTETE_FILS);
    let mut modules = voisin("modules", ENTETE_MODULES);
    let mut comptes = voisin("comptes", comptes::ENTETE);
    let (fermee, attente) = sync_channel::<()>(1);
    let ecriture = std::thread::Builder::new().name("hnh-chemin".into()).spawn(move || {
        let mut sauts = None;
        while attente.recv().is_ok() {
            // Loin des cœurs du jeu (au démarrage de ce fil, leur partage n'est pas encore fait).
            crate::host::background_thread(true);
            // Les fils qui étaient dans la sonde à la fermeture finissent leur ligne.
            std::thread::sleep(Duration::from_millis(200));
            let Some(demande) = demande() else { return };
            let sonde = &demande.sonde;
            let fenetre = sonde.fenetre.load(Relaxed);
            if let Some(f) = &mut fils
                && let Err(e) = releve_des_fils(fenetre, RELEVE, f)
            {
                tracing::warn!("chemin critique (HNH) : relevé des fils arrêté : {e}");
                fils = None;
            }
            if let Some(f) = &mut modules
                && let Err(e) = releve_des_modules(fenetre, f)
            {
                tracing::warn!("chemin critique (HNH) : relevé des fichiers du programme arrêté : {e}");
                modules = None;
            }
            if let Some(f) = &mut comptes
                && let Err(e) = demande.comptes.ecrire(fenetre, sauts.get_or_insert_with(comptes::Sauts::neufs), f)
            {
                tracing::warn!("chemin critique (HNH) : comptes des traducteurs arrêtés : {e}");
                comptes = None;
            }
            match sonde.vider(&mut fichier) {
                Ok(n) => tracing::info!(lignes = n, perdues = sonde.perdues.load(Relaxed), "chemin critique (HNH) : fenêtre écrite"),
                Err(e) => {
                    tracing::warn!("chemin critique (HNH) : écriture impossible, sonde arrêtée : {e}");
                    return;
                }
            }
        }
    });
    if let Err(e) = ecriture {
        tracing::warn!("chemin critique (HNH) : fil d'écriture non créé, sonde coupée : {e}");
        return None;
    }
    let sans = std::env::var("LARP_HNH_CHEMIN_REGARD").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false"));
    let regard = if sans { None } else { fil_du_regard() };
    tracing::info!(
        duree_s = duree.as_secs_f64(),
        periode_s = periode.as_secs_f64(),
        regard = regard.is_some(),
        "chemin critique (HNH, LARP_HNH_CHEMIN) : demandé"
    );
    Some(Demande { sonde: Sonde::neuve(LIGNES, duree, periode), comptes: Default::default(), fermee, regard })
}

/// Le fil qui regarde les autres : il dort hors des fenêtres.
fn fil_du_regard() -> Option<std::thread::Thread> {
    let fil = std::thread::Builder::new().name("hnh-regard".into()).spawn(|| {
        loop {
            std::thread::park();
            if let Some(sonde) = sonde() {
                regard::fenetre(sonde);
            }
        }
    });
    fil.map(|f| f.thread().clone())
        .inspect_err(|e| tracing::warn!("chemin critique (HNH) : fil du regard non créé, la sonde s'en passe : {e}"))
        .ok()
}

static DEMANDE: OnceLock<Option<Demande>> = OnceLock::new();

fn demande() -> Option<&'static Demande> {
    DEMANDE.get_or_init(demander).as_ref()
}

fn sonde() -> Option<&'static Sonde> {
    demande().map(|d| &d.sonde)
}

#[inline]
fn en_cours() -> Option<&'static Sonde> {
    sonde().filter(|s| s.active())
}

/// [`en_cours`], sans jamais préparer la sonde : pour ce qui peut arriver n'importe où.
#[inline]
fn deja_en_cours() -> Option<&'static Sonde> {
    DEMANDE.get()?.as_ref().map(|d| &d.sonde).filter(|s| s.active())
}

/// Une fenêtre est ouverte : ce que nos traducteurs font est compté.
#[inline]
pub(crate) fn fenetre_ouverte() -> bool {
    deja_en_cours().is_some()
}

/// La sonde est demandée : ses points d'entrée sont à poser.
pub fn demandee() -> bool {
    demande().is_some()
}

/// Le début du programme du jeu et le décalage où finit son code ([`programme`]), sonde demandée ou non.
static JEU: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// [`JEU`], des zéros avant qu'il soit chargé.
pub(crate) fn jeu() -> regard::Code {
    let base = JEU[0].load(Acquire);
    (base, JEU[1].load(Relaxed))
}

/// Où le programme du jeu est en mémoire, pour écrire ses endroits en décalages ; `code` : le
/// décalage où finit son code.
pub fn programme(base: usize, taille: usize, code: usize) {
    JEU[1].store(code, Relaxed);
    JEU[0].store(base, Release);
    if let Some(s) = sonde() {
        s.code.store(code, Relaxed);
        s.jeu.1.store(taille, Relaxed);
        s.jeu.0.store(base, Release);
    }
}

/// Le jeu attend `objet` (0 : plusieurs à la fois) au plus `ms` ; `attendre` est la vraie
/// attente, dont la réponse est rendue.
pub fn attente(objet: usize, ms: u32, attendre: impl FnOnce() -> u32) -> u32 {
    match en_cours() {
        Some(s) => s.attente(objet, ms, attendre),
        None => attendre(),
    }
}

/// Le jeu va signaler `objet`.
pub fn reveil(objet: usize) {
    if let Some(s) = en_cours() {
        s.reveil(objet);
    }
}

/// Le jeu fait la phase `p`, lue seulement dans une fenêtre.
pub fn phase<R>(p: impl FnOnce() -> Phase, faire: impl FnOnce() -> R) -> R {
    match en_cours() {
        Some(s) => s.phase(p(), faire),
        None => faire(),
    }
}

/// Un ouvrier du jeu fait le travail `t`, lu seulement dans une fenêtre.
#[inline]
pub fn travail<R>(t: impl FnOnce() -> Travail, faire: impl FnOnce() -> R) -> R {
    match en_cours() {
        Some(s) => s.travail(t(), faire),
        None => faire(),
    }
}

/// Un graphe du jeu appelle la fonction d'une de ses tâches, lue seulement dans une fenêtre.
#[inline]
pub fn tache<R>(t: impl FnOnce() -> Tache, faire: impl FnOnce() -> R) -> R {
    match en_cours() {
        Some(s) => s.tache(t(), faire),
        None => faire(),
    }
}

/// Ce qu'un fil à nous est en train de faire ([`notre`]).
#[derive(Clone, Copy)]
pub(crate) enum Notre {
    /// Il traduit les listes du jeu.
    Traduit,
    /// Il prépare et envoie à la carte.
    Envoie,
}

/// Un travail d'un fil à nous, que la sonde regarde comme ceux du jeu ([`regard`]).
#[inline]
pub(crate) fn notre<R>(quoi: Notre, faire: impl FnOnce() -> R) -> R {
    if deja_en_cours().is_none() {
        return faire();
    }
    let fait = match quoi {
        Notre::Traduit => regard::TRADUIT,
        Notre::Envoie => regard::ENVOIE,
    };
    regard::occupe(fait, faire)
}

/// Un fil vient d'écrire à `at`, dans un bloc gardé par la couche ; `endroit` est lu seulement
/// dans une fenêtre. Appelé pendant une exception : la sonde n'y est jamais préparée.
pub(crate) fn garde<R>(at: usize, endroit: impl FnOnce() -> usize, ouvrir: impl FnOnce() -> R) -> R {
    match deja_en_cours() {
        Some(s) => s.garde(at, endroit(), ouvrir),
        None => ouvrir(),
    }
}

/// Un appel qui lit ou change la carte mémoire du programme ; `sorte` : lequel, d'après sa
/// réponse. Peut venir de l'exception d'une garde, comme [`garde`].
#[inline]
pub(crate) fn systeme<R>(faire: impl FnOnce() -> R, sorte: impl FnOnce(&R) -> u64) -> R {
    match deja_en_cours() {
        Some(s) => s.systeme(faire, sorte),
        None => faire(),
    }
}

/// Un envoi à la carte en préparation ([`envoi`]) : sa ligne s'écrit quand il est fini.
#[must_use]
pub(crate) struct Envoi(Option<EnvoiOuvert>);

struct EnvoiOuvert {
    sonde: &'static Sonde,
    debut: u64,
    cycles: u64,
    champs: [u64; 5],
}

/// Un envoi commence sur ce fil ; `compter`, ce qu'il porte, n'est appelé que dans une fenêtre.
#[inline]
pub(crate) fn envoi(compter: impl FnOnce() -> [u64; 5]) -> Envoi {
    Envoi(deja_en_cours().map(|sonde| {
        let champs = compter();
        EnvoiOuvert { sonde, debut: sonde.ns(), cycles: cycles(), champs }
    }))
}

impl Drop for Envoi {
    fn drop(&mut self) {
        if let Some(e) = self.0.take()
            && e.sonde.active()
        {
            let fin = e.sonde.ns();
            let [a, b, c, d, f] = e.champs;
            e.sonde.ecrire(ENVOI, [e.debut, fin, a, b, c, d, f, place(), 0, e.cycles, cycles(), 0]);
        }
    }
}

/// Le jeu dort `ms`.
pub fn sommeil(ms: u32, dormir: impl FnOnce()) {
    match en_cours() {
        Some(s) => s.sommeil(ms, dormir),
        None => dormir(),
    }
}

/// Un appel du jeu dans la couche, qui peut être long ; `combien` : ce qu'il a traité.
pub(crate) fn appel<R>(quoi: Appel, combien: impl FnOnce(&R) -> u64, faire: impl FnOnce() -> R) -> R {
    match en_cours() {
        Some(s) => s.appel(quoi, combien, faire),
        None => faire(),
    }
}

/// Une question de taille de structure posée au pilote, comptée dans la phase en cours.
pub(crate) fn question<R>(faire: impl FnOnce() -> R) -> R {
    let Some(s) = en_cours() else { return faire() };
    let debut = s.ns();
    let r = faire();
    let (n, ns) = QUESTIONS.get();
    QUESTIONS.set((n + 1, (ns + s.ns() - debut).min(u64::from(u32::MAX))));
    r
}

/// Une image vient d'être présentée.
pub(crate) fn image(numero: u64) {
    let Some(d) = demande() else { return };
    let ouverte = d.sonde.active();
    if d.sonde.image(numero, d.sonde.ns()) {
        d.comptes.fermer(numero);
        let _ = d.fermee.try_send(());
    } else if !ouverte && d.sonde.active() {
        d.comptes.ouvrir(numero);
        if let Some(regard) = &d.regard {
            regard.unpark();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

    pub(super) fn active(lignes: usize) -> Sonde {
        let s = Sonde::neuve(lignes, Duration::from_secs(1), Duration::from_secs(10));
        s.etat.store(ENREGISTRE, Relaxed);
        s
    }

    pub(super) fn table(s: &Sonde) -> Vec<Vec<u64>> {
        let mut t = Vec::new();
        s.vider(&mut t).unwrap();
        String::from_utf8(t).unwrap().lines().map(|l| l.split(',').map(|v| v.parse().unwrap()).collect()).collect()
    }

    pub(super) fn sorte(t: &[Vec<u64>], quoi: u64) -> Vec<Vec<u64>> {
        t.iter().filter(|l| l[1] == quoi).cloned().collect()
    }

    /// L'attente d'un fil porte le fil qui l'a réveillé et l'instant du signal, entre son
    /// début et sa fin.
    #[test]
    fn une_attente_porte_son_reveil() {
        let s = Arc::new(active(64));
        // SAFETY: un évènement sans nom, à remise à zéro automatique, fermé plus bas.
        let objet = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) } as usize;
        assert_ne!(objet, 0);
        let autre = s.clone();
        let reveilleur = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            autre.reveil(objet);
            // SAFETY: l'évènement ci-dessus, encore ouvert.
            unsafe { SetEvent(objet as _) };
            fil()
        });
        // SAFETY: comme ci-dessus.
        let r = s.attente(objet, 5_000, || unsafe { WaitForSingleObject(objet as _, 5_000) });
        let lui = reveilleur.join().unwrap();
        // SAFETY: plus personne ne s'en sert.
        unsafe { CloseHandle(objet as _) };
        assert_eq!(r, 0);
        let t = table(&s);
        let l = sorte(&t, ATTENTE);
        assert_eq!(l.len(), 1);
        let l = &l[0];
        assert_eq!(l.len(), ENTETE.trim_end().split(',').count());
        assert_eq!(l[2], u64::from(fil()), "le fil qui attend");
        assert!(l[5] - l[4] >= 10_000_000, "20 ms d'attente, écrites {} ns", l[5] - l[4]);
        assert_eq!(l[6], objet as u64);
        assert!((l[4]..=l[5]).contains(&l[7]), "le signal est pendant l'attente");
        assert_eq!(l[8] & 0xFFFF_FFFF, u64::from(lui), "le fil qui réveille");
        assert_eq!((l[10] >> 32 & 0xFFFF, l[10] >> 48), (5_000, 1), "le délai demandé, un seul signal");
        assert!(l[15] > 0 && l[16] >= l[15], "le temps de processeur du fil, aux deux bouts");
        assert!(l[17] > 0, "celui du fil qui réveille");
        let tid = sorte(&t, 6).iter().find(|f| f[2] == u64::from(lui)).map(|f| f[6]);
        assert!(tid.is_some_and(|t| t != 0), "les deux fils sont nommés");
    }

    /// De deux signaux pendant l'attente, c'est le premier qui l'a finie ; le compte dit
    /// qu'il y en a eu deux. Une attente qui commence oublie ceux d'avant.
    #[test]
    fn le_premier_signal_est_garde() {
        let s = active(64);
        let objet = 0x80usize;
        let deux = || {
            std::thread::sleep(Duration::from_millis(1));
            s.reveil(objet);
            let premier = s.ns();
            std::thread::sleep(Duration::from_millis(1));
            s.reveil(objet);
            premier
        };
        let mut premiers = Vec::new();
        for _ in 0..2 {
            s.attente(objet, 9, || {
                premiers.push(deux());
                0
            });
        }
        // Plusieurs objets à la fois : aucun signal donné.
        s.attente(0, 9, || {
            deux();
            0
        });
        let l = sorte(&table(&s), ATTENTE);
        assert_eq!(l.len(), 3);
        for (l, premier) in l.iter().zip(premiers) {
            assert!(l[7] >= l[4] && l[7] <= premier, "{l:?}");
            assert_eq!(l[10] >> 48, 2);
        }
        assert_eq!((l[2][6], l[2][7], l[2][10] >> 48), (0, 0, 0));
    }

    /// Le dernier signal d'un AUTRE objet de la même case, ou un signal d'avant l'attente,
    /// n'est pas donné pour le sien.
    #[test]
    fn un_reveil_etranger_n_est_pas_donne() {
        let s = active(64);
        let objet = 0x40usize;
        s.reveil(objet + REVEILS * 4);
        s.attente(objet, 1, || {
            std::thread::sleep(Duration::from_millis(2));
            258
        });
        s.reveil(objet);
        std::thread::sleep(Duration::from_millis(1));
        s.attente(objet, 1, || {
            std::thread::sleep(Duration::from_millis(2));
            258
        });
        let l = sorte(&table(&s), ATTENTE);
        assert_eq!(l.len(), 2);
        assert!(l.iter().all(|l| l[7] == 0 && l[8] == 0 && l[9] == 0 && l[10] & 0xFFFF_FFFF == 258), "{l:?}");
    }

    /// Une écriture arrêtée par une garde : l'instruction du jeu, le bloc, la durée, la réponse.
    #[test]
    fn une_garde_a_sa_ligne() {
        let s = active(16);
        s.jeu.1.store(0x1000, Relaxed);
        s.jeu.0.store(0x50_0000, Relaxed);
        let r = s.garde(0x7_1234_5678, 0x50_0123, || {
            std::thread::sleep(Duration::from_millis(1));
            7
        });
        assert_eq!(r, 7);
        let l = sorte(&table(&s), GARDE);
        assert_eq!(l.len(), 1);
        assert!(l[0][5] - l[0][4] >= 1_000_000);
        assert_eq!((l[0][2], l[0][6], l[0][7]), (u64::from(fil()), 0x123, 0x7_1234));
    }

    /// Un appel à Windows : sa sorte d'après sa réponse, qui est rendue.
    #[test]
    fn un_appel_a_windows_a_sa_ligne() {
        let s = active(16);
        assert_eq!(s.systeme(|| 5, |r| r + 1), 5);
        let l = sorte(&table(&s), SYSTEME);
        assert_eq!((l.len(), l[0][6], l[0][5] >= l[0][4]), (1, 6, true));
    }

    /// Une attente immédiate n'est pas écrite, sa réponse est rendue ; rien hors fenêtre.
    #[test]
    fn courte_ou_hors_fenetre_rien_n_est_ecrit() {
        let s = active(64);
        assert_eq!(s.attente(8, 0, || 0x102), 0x102);
        s.etat.store(COUPE, Relaxed);
        let r = s.attente(8, 0, || {
            std::thread::sleep(Duration::from_millis(1));
            7
        });
        assert_eq!(r, 7);
        assert!(sorte(&table(&s), ATTENTE).is_empty());
    }

    /// La phase porte son numéro, son rang, sa dépendance, sa fonction, et les questions
    /// posées au pilote pendant elle seulement.
    #[test]
    fn une_phase_porte_sa_fiche() {
        let s = active(64);
        s.jeu.0.store(0x1000, Relaxed);
        s.jeu.1.store(0x5000, Relaxed);
        QUESTIONS.set((9, 9));
        let p = Phase { numero: 78, rang: 41, dependance: true, fonction: 0x2234 };
        let r = s.phase(p, || {
            let (n, ns) = QUESTIONS.get();
            QUESTIONS.set((n + 3, ns + 500));
            std::hint::black_box((0..200_000u64).sum::<u64>());
            5
        });
        assert_eq!(r, 5);
        s.phase(Phase { numero: 1, rang: 42, dependance: false, fonction: 0x99 }, || ());
        let l = sorte(&table(&s), PHASE);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0][6] & 0x7FFF_FFFF, l[0][6] >> 31 & 1, l[0][6] >> 32, l[0][7]), (78, 1, 41, 0x1234));
        assert_eq!((l[0][8] & 0xFFFF_FFFF, l[0][8] >> 32), (3, 500));
        assert!(l[0][15] > 0 && l[0][16] > l[0][15], "du temps de processeur");
        assert_eq!((l[1][6] & 0x7FFF_FFFF, l[1][6] >> 31 & 1, l[1][7], l[1][8]), (1, 0, 1 << 63 | 0x99, 0));
        assert!(l[0][11] < 1_024 && l[0][12] < 1_024, "les places du début et de la fin");
    }

    /// Un travail porte sa fonction, sa file et ceux qui l'attendent, même s'il est court.
    #[test]
    fn un_travail_porte_sa_fiche() {
        let s = active(64);
        s.jeu.0.store(0x1000, Relaxed);
        s.jeu.1.store(0x5000, Relaxed);
        let t = Travail { fiche: 0x7_1234_5678, fonction: 0x2234, file: 5, combien: 6, suivants: [1, 2, 3, u32::MAX], tache: None };
        assert_eq!(s.travail(t, || 9), 9);
        let l = sorte(&table(&s), TRAVAIL);
        assert_eq!(l.len(), 1);
        let l = &l[0];
        assert!(l[5] >= l[4]);
        assert_eq!((l[6], l[7] & 0xFFFF_FFFF, l[7] >> 32 & 0xFF, l[7] >> 40), (0x1234, 0x1234_5678, 5, 6));
        assert_eq!(l[11..15], [1, 2, 3, u64::from(u32::MAX)]);
        assert!(l[8] & 0xFFFF_FFFF < 1_024 && l[8] >> 32 < 1_024, "deux places de processeur");
        assert_eq!((l[9], l[10]), (0, 0), "sa fonction est la vraie");
        s.etat.store(COUPE, Relaxed);
        assert_eq!(s.travail(t, || 8), 8);
        assert!(sorte(&table(&s), TRAVAIL).is_empty(), "rien hors fenêtre");
    }

    /// Un travail qui exécute une tâche dit laquelle, et chaque tâche a sa ligne.
    #[test]
    fn une_tache_porte_sa_vraie_fonction() {
        let s = active(64);
        s.jeu.0.store(0x1000, Relaxed);
        s.jeu.1.store(0x5000, Relaxed);
        let [une, deux] = [0x3234, 0x3334].map(|fonction| Tache { fonction, fiche: 0x7_8765_4321, nom: 0xDEAD_BEEF });
        let t = Travail { fiche: 0x40, fonction: 0x2234, file: 0, combien: 0, suivants: [0; 4], tache: Some(une) };
        assert_eq!(s.travail(t, || s.tache(une, || 3) + s.tache(deux, || 4)), 7);
        let lu = table(&s);
        let (travaux, taches) = (sorte(&lu, TRAVAIL), sorte(&lu, TACHE));
        let nommee = 0x8765_4321_DEAD_BEEF;
        assert_eq!((travaux.len(), travaux[0][6], travaux[0][9], travaux[0][10]), (1, 0x1234, 0x2234, nommee));
        assert_eq!(taches.iter().map(|l| (l[6], l[7])).collect::<Vec<_>>(), [(0x2234, nommee), (0x2334, nommee)]);
        assert!(taches.iter().all(|l| travaux[0][4] <= l[4] && l[4] <= l[5] && l[5] <= travaux[0][5]), "dans le travail");
    }

    /// Le relevé des fils voit celui qui travaille, avec son nom, et pas celui qui dort.
    #[test]
    fn le_releve_voit_les_fils_qui_travaillent() {
        use std::sync::mpsc::channel;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        // Celui qui dort attend la fin sans se réveiller : sur un PC chargé, un réveil coûterait déjà
        // assez pour être vu.
        let ((prets, attendus), (finir, fini)) = (channel(), channel::<()>());
        let fil = |nom: &str| std::thread::Builder::new().name(nom.into());
        let (encore, pret) = (stop.clone(), prets.clone());
        let a = fil("essai, actif")
            .spawn(move || {
                pret.send(()).unwrap();
                while !encore.load(Relaxed) {
                    std::hint::spin_loop();
                }
            })
            .unwrap();
        let b = fil("essai dort")
            .spawn(move || {
                prets.send(()).unwrap();
                fini.recv().unwrap_err();
            })
            .unwrap();
        attendus.recv().unwrap();
        attendus.recv().unwrap();
        // Il s'annonce AVANT de s'endormir : au milieu des autres essais, son tour pour le faire peut venir
        // bien après. On relève donc jusqu'à ce qu'il dorme ; un relevé qui montrerait un fil endormi
        // le montrerait à chaque fois.
        let mut t = String::new();
        for _ in 0..50 {
            let mut v = Vec::new();
            let n = releve_des_fils(3, Duration::from_millis(60), &mut v).unwrap();
            t = String::from_utf8(v).unwrap();
            assert_eq!(t.lines().count(), n);
            if t.contains(",essai  actif") && !t.contains("essai dort") {
                break;
            }
        }
        stop.store(true, Relaxed);
        drop(finir);
        a.join().unwrap();
        b.join().unwrap();
        let l = t.lines().find(|l| l.ends_with(",essai  actif")).unwrap_or_else(|| panic!("le fil actif manque : {t}"));
        let c: Vec<&str> = l.split(',').collect();
        assert_eq!(c.len(), ENTETE_FILS.trim_end().split(',').count(), "une virgule dans un nom ne fait pas de colonne");
        assert_eq!(c[0], "3");
        let (pris, ecoule): (u64, u64) = (c[5].parse().unwrap(), c[6].parse().unwrap());
        assert!(pris > 0 && pris <= ecoule * 11 / 10, "{pris} sur {ecoule}");
        assert!(c[4].starts_with("0x") && c[4] != "0x0", "ses places : {}", c[4]);
        assert!(!t.contains("essai dort"));
    }

    /// Le relevé des fichiers du programme dit où est celui-ci.
    #[test]
    fn le_releve_voit_ce_programme() {
        let mut t = Vec::new();
        let n = releve_des_modules(5, &mut t).unwrap();
        let t = String::from_utf8(t).unwrap();
        assert_eq!(t.lines().count(), n);
        let ici = le_releve_voit_ce_programme as *const () as usize;
        let l = t
            .lines()
            .map(|l| l.split(',').collect::<Vec<_>>())
            .find(|c| (0..c[2].parse::<usize>().unwrap()).contains(&ici.wrapping_sub(c[1].parse().unwrap())));
        let l = l.unwrap_or_else(|| panic!("ce programme manque : {t}"));
        assert_eq!((l.len(), l[0]), (ENTETE_MODULES.trim_end().split(',').count(), "5"));
        assert!(l[3].ends_with(".exe"), "{l:?}");
        assert!(t.to_lowercase().contains(",ntdll.dll"));
    }

    /// Un appel long porte ce qu'il a traité ; un court n'est pas écrit.
    #[test]
    fn un_appel_long_dit_combien() {
        let s = active(64);
        let r = s.appel(Appel::Table, |v: &Vec<u8>| v.len() as u64, || {
            std::thread::sleep(Duration::from_millis(1));
            vec![0; 7]
        });
        s.appel(Appel::Structures, |_| 9, || ());
        let l = sorte(&table(&s), APPEL);
        assert_eq!((r.len(), l.len()), (7, 1));
        assert_eq!((l[0][6], l[0][7]), (Appel::Table as u64, 7));
    }

    /// Les parties d'une construction sont sur sa ligne, chacune à sa place, sans celles de
    /// l'appel d'avant ; une table faite dedans n'y touche pas.
    #[test]
    fn un_appel_dit_ses_parties() {
        let s = active(64);
        compter(Partie::Ordres, 99);
        s.appel(Appel::Structures, |_| 16, || {
            compter(Partie::Lecture, 1);
            compter(Partie::Taille, 2);
            compter(Partie::Place, 3);
            compter(Partie::Ouverture, 4);
            compter(Partie::Donnees, 5);
            s.appel(Appel::Table, |_| 1, || std::thread::sleep(Duration::from_millis(1)));
            compter(Partie::Preparation, 6);
            compter(Partie::Copies, 7);
            compter(Partie::Ordres, 8);
            compter(Partie::Ordres, u64::MAX);
        });
        let l = sorte(&table(&s), APPEL);
        assert_eq!(l.len(), 2);
        let deux = |v: u64| (v & 0xFFFF_FFFF, v >> 32);
        assert_eq!((l[0][6], l[0][8], l[0][9], l[0][10], l[0][17]), (Appel::Table as u64, 0, 0, 0, 0));
        assert_eq!((deux(l[1][8]), deux(l[1][9]), deux(l[1][10])), ((1, 2), (3, 4), (5, 6)));
        assert_eq!(deux(l[1][17]), (7, u64::from(u32::MAX)));
        let mut muet = Chrono::neuf();
        PARTIE.set([0; PARTIES]);
        muet.borne(Partie::Copies);
        assert_eq!(PARTIE.get(), [0; PARTIES], "rien hors fenêtre");
    }

    /// Une fenêtre s'ouvre à la première image de sa période, se ferme à la première image
    /// d'après sa durée, et la suivante attend l'écriture.
    #[test]
    fn les_fenetres_s_ouvrent_et_se_ferment() {
        let s = Sonde::neuve(64, Duration::from_nanos(100), Duration::from_nanos(1_000));
        assert!(!s.image(1, 999));
        assert!(!s.active());
        assert!(!s.image(2, 1_000));
        assert!(s.active());
        assert!(!s.image(3, 1_099));
        assert!(s.image(4, 1_100), "fermée");
        assert!(!s.active());
        assert!(!s.image(5, 9_000), "pas de fenêtre avant l'écriture");
        assert!(!s.active());
        let t = table(&s);
        let images: Vec<u64> = sorte(&t, IMAGE).iter().map(|l| l[6]).collect();
        assert_eq!(images, [2, 3, 4]);
        assert_eq!(sorte(&t, 0)[0][8..10], [3, 0]);
        assert!(!s.image(6, 9_001));
        assert!(s.active(), "la suivante, après l'écriture");
        assert_eq!(sorte(&table(&s), IMAGE).iter().map(|l| l[6]).collect::<Vec<_>>(), [6]);
    }

    /// Une table pleine compte ce qu'elle perd et n'écrit pas ailleurs.
    #[test]
    fn une_table_pleine_compte_ses_pertes() {
        let s = active(3);
        for i in 0..5 {
            s.phase(Phase { numero: i, rang: i, dependance: false, fonction: 0 }, || ());
        }
        let t = table(&s);
        assert_eq!(sorte(&t, PHASE).len(), 3);
        assert_eq!(sorte(&t, 0)[0][8..10], [3, 2]);
    }

    #[test]
    fn la_fenetre_se_lit_ou_garde_son_defaut() {
        let d = (Duration::from_secs(2), Duration::from_secs(60));
        assert_eq!(lire_fenetre(None), d);
        assert_eq!(lire_fenetre(Some("0.5/30")), (Duration::from_millis(500), Duration::from_secs(30)));
        for faux in ["", "2", "60/2", "0/60", "a/b", "-1/60", "2/NaN"] {
            assert_eq!(lire_fenetre(Some(faux)), d, "{faux}");
        }
    }

    /// Sans la variable, la sonde n'existe pas et ne change rien aux réponses.
    #[test]
    fn sans_demande_tout_passe() {
        assert!(!demandee());
        assert_eq!(attente(4, 0, || 3), 3);
        assert_eq!(phase(|| unreachable!("la fiche n'est pas lue"), || 4), 4);
        assert_eq!(appel(Appel::Structures, |_| unreachable!("rien n'est compté"), || 5), 5);
        assert_eq!(question(|| 6), 6);
        assert_eq!(travail(|| unreachable!("la fiche n'est pas lue"), || 7), 7);
        reveil(4);
        image(1);
    }
}
