//! HNH, 23 déc. 2026 : des réglages du processeur comparés pendant UNE seule partie
//! (`LARP_HNH_ESSAIS`, coupé par défaut).
//!
//! Deux parties ne se comparent pas : ni le trajet ni la charge ne se répètent. Ici les
//! réglages demandés s'allument et s'éteignent toutes les quelques secondes pendant que
//! le joueur joue, dans un ordre équilibré ([`ordre`]) : les deux fenêtres d'une paire
//! sont l'inverse l'une de l'autre, donc comparées dans le même endroit de la ville, et
//! l'effet de chaque réglage se sépare de celui des autres. Un fichier garde une ligne
//! par image.
//!
//! - `LARP_HNH_ESSAIS=pilote,listes,priorite` : les réglages à alterner, chacun pour soi ;
//!   `pilote+enreg,priorite` : les deux premiers toujours ensemble, comme un seul ;
//! - `LARP_HNH_ESSAIS_CSV=<fichier neuf>` : obligatoire, sinon rien n'alterne ;
//! - `LARP_HNH_ESSAIS_S=<secondes>` : durée d'une fenêtre (1 par défaut : sur de vraies parties, trois
//!   fois moins de jeu qu'avec 3 s pour la même certitude) ;
//! - `LARP_HNH_ESSAIS_JUGE=<fichier>` : le moteur juge lui-même, garde ce qui gagne et laisse le
//!   reste ([`juge`]) ; sans lui, l'alternance dure toute la partie.
//!
//! Les mêmes réglages, fixes : `LARP_HNH_PILOTE_ECONOMES=1`, `LARP_HNH_LISTES_ECONOMES=1`,
//! `LARP_RECORD_PRIORITY=1`, `LARP_HNH_ENREG_ECONOMES=1`, `LARP_HNH_COEUR_RT=1` (ces deux-là :
//! [`crate::hnh_places`]), `LARP_HNH_ENVOI_ENTIER=1`, `LARP_HNH_DIVERS_ECONOMES=1`,
//! `LARP_HNH_OUVRIERS_PARTOUT=1`, `LARP_HNH_RENDU_HAUT=1`, `LARP_HNH_DEUX_ETAGES=1` (sans
//! `LARP_HNH_DIRECT_PRESENT` ; avec `LARP_HNH_FG_SL_DEUX_ETAGES=1` si le kit de NVIDIA est chargé),
//! `LARP_HNH_COPIE_DEPORTEE=1` ([`crate::shadow::recopie`]), `LARP_HNH_PASSE_LEGERE=1`
//! ([`crate::draw::hnh_passe`]), `LARP_HNH_ORDRE_PAR_PLAGE=1` (`crate::heapfeed`),
//! `LARP_HNH_ANNONCES_PAR_BANDE=1` (`crate::heapfeed::direct::hnh_bandes` ; ces deux-là avec
//! `LARP_HEAP_DIRECT=1`), `LARP_HNH_STRUCTURES_DERRIERE=1` ([`crate::rt::hnh_derriere`]), `LARP_HNH_OBJETS_RANGES=1`
//! ([`crate::shadow::hnh_objets`]), `LARP_HNH_TEXTURES_RANGEES=1` ([`crate::residency::hnh_textures`]).
//! Aucun ne change l'image, ni les ordres que la carte reçoit ; `envoi` change en combien de paquets
//! elle les reçoit, `presente` quel fil présente, `copie` qui lui écrit les grosses tables du jeu,
//! `passe` où l'on attend que ses vues de tampons soient à jour, `ordre` et `annonces` quelles écritures
//! du tas du jeu s'attendent (`annonces` aussi en combien de copies elles lui arrivent ; l'un ou l'autre,
//! jamais les deux), `derriere` quels fils préparent la construction des structures du lancer de rayons, et en
//! combien d'ordres la carte les reçoit, `objets` et `textures` dans quelle mémoire de la carte vont les copies
//! des objets du décor et les textures neuves du jeu.
//! Ils ne valent que dans le monde : pendant un chargement, ou une seconde après la dernière image,
//! tout reste comme sans eux.
//!
//! Pourquoi eux : dans les parties du 20 décembre, à nombre de dessins égal, une image
//! dure 1,35 ms de plus par fil de fond occupé (relation mesurée, cause non prouvée), et
//! ces fils tournent sur tous les cœurs, dont les cœurs rapides où le jeu a les siens.

mod juge;

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetExitCodeThread, GetProcessIdOfThread, GetThreadId, GetThreadPriority,
    OpenThread, SetThreadAffinityMask, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_HIGHEST,
    THREAD_PRIORITY_LOWEST, THREAD_QUERY_INFORMATION, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_LIMITED_INFORMATION,
};

/// Un réglage qu'on peut alterner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Essai {
    /// Les fils que le pilote de la carte a mis lui-même en priorité basse (il y refait des
    /// shaders) gardés sur les cœurs économes.
    Pilote = 0,
    /// Nos fils qui traduisent les listes du jeu gardés sur les cœurs économes.
    Listes = 1,
    /// Les fils du jeu en priorité haute pendant qu'ils enregistrent une phase.
    Priorite = 2,
    /// Les fils d'enregistrement du jeu sur les cœurs économes, sauf pour la phase qui retient
    /// l'image.
    Enreg = 3,
    /// Cette phase avec un cœur rapide pour elle seule.
    Coeur = 4,
    /// Les appels d'envoi du jeu laissés entiers (`LARP_HNH_ENVOI_COUPE` les coupe en trois au
    /// plus) : moins d'envois à la carte, donc moins de travail pour notre fil d'envoi ; la carte
    /// commence chacun plus tard.
    Envoi = 5,
    /// Les fils que le jeu a mis lui-même sous la priorité normale (son travail de fond) gardés
    /// sur les cœurs économes.
    Divers = 6,
    /// Les ouvriers du jeu (ses fils à la priorité la plus haute) libres d'aller aussi sur les
    /// cœurs économes quand les rapides sont pris.
    Ouvriers = 7,
    /// Le fil de rendu du jeu, un cran sous ses ouvriers, mis à leur rang.
    Rendu = 8,
    /// Le fil du jeu qui présente une image passe à la suivante sans attendre que ses envois soient
    /// partis : notre fil d'envoi la présente derrière eux (`crate::queue`). Une seule en vol.
    Presente = 9,
    /// Les grosses tables que le jeu referme recopiées vers la carte par deux fils à nous, au lieu du
    /// sien ([`crate::shadow::recopie`]).
    Copie = 10,
    /// La mise à jour, une fois par image, des vues de tampons choisies par un indice n'arrête plus les
    /// autres listes : leur envoi l'attend à leur place ([`crate::draw::hnh_passe`]).
    Passe = 11,
    /// Deux annonces du tas graphique du jeu qui n'écrivent pas aux mêmes endroits ne s'attendent plus.
    Ordre = 12,
    /// Et plus aucune ne passe par un verrou commun à toutes : chacune prend les bandes du tas qu'elle
    /// touche (`crate::heapfeed::direct::hnh_bandes`).
    Annonces = 13,
    /// Les structures du lancer de rayons que le jeu demande à chaque image, préparées par nos fils au lieu du
    /// sien, et ses demandes qui se suivent réunies ([`crate::rt::hnh_derriere`]).
    Derriere = 14,
    /// Les copies des objets du décor rangées dans de grands blocs faits d'avance, au lieu d'une réservation chacune
    /// ([`crate::shadow::hnh_objets`]).
    Objets = 15,
    /// Les textures neuves que le jeu a remplies, taillées dans la place libre des tas qui sont déjà là : l'envoi n'attend
    /// plus qu'elles arrivent ([`crate::residency::hnh_textures`]).
    Textures = 16,
    /// Des ouvriers de plus pour la simulation du jeu, sur les cœurs économes, quand les siens ne suffisent pas
    /// ([`crate::hnh_renforts`]).
    Renforts = 17,
}

const NOMS: [&str; 18] = [
    "pilote", "listes", "priorite", "enreg", "coeur", "envoi", "divers", "ouvriers", "rendu", "presente", "copie", "passe",
    "ordre", "annonces", "derriere", "objets", "textures", "renforts",
];

/// Ceux qui demandent des cœurs économes à part.
const VEULENT_DES_ECONOMES: u32 = 1 << Essai::Pilote as u32
    | 1 << Essai::Listes as u32
    | 1 << Essai::Enreg as u32
    | 1 << Essai::Divers as u32
    | 1 << Essai::Ouvriers as u32
    | 1 << Essai::Renforts as u32;

/// Ceux qui ne changent que les écritures sur place dans le tas graphique du jeu (`LARP_HEAP_DIRECT`).
const VEULENT_LE_TAS_SUR_PLACE: u32 = 1 << Essai::Ordre as u32 | 1 << Essai::Annonces as u32;

/// Ceux qui choisissent des fils du jeu par la priorité qu'il leur donne.
const SUIVENT_LES_RANGS: u32 = 1 << Essai::Divers as u32 | 1 << Essai::Ouvriers as u32 | 1 << Essai::Rendu as u32;

const ENTETE: &str = "image,mur_ms,duree_us,dessins,allumes,monde,fenetre,fils_pilote\n";

/// Les réglages allumés en ce moment, un bit chacun.
static ALLUMES: AtomicU32 = AtomicU32::new(0);
/// Ceux qui peuvent l'être pendant cette partie.
static PREVUS: AtomicU32 = AtomicU32::new(0);
/// Les fils du pilote gardés en ce moment sur les cœurs économes.
static DEPLACES: AtomicU32 = AtomicU32::new(0);
/// Les images passées : le fil de fond voit si le jeu en présente encore.
static IMAGES: AtomicU64 = AtomicU64::new(0);
/// Ce que le jeu a donné à ses fils depuis le dernier passage de nos réglages. Tenu pendant qu'il
/// le donne, et pendant qu'ils changent ses fils : aucun des deux ne passe au milieu de l'autre.
static RANGS: Mutex<Vec<(u32, Rang)>> = Mutex::new(Vec::new());

/// La priorité que le jeu donne à l'un de ses fils.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rang {
    /// Celle qu'il demande : elle dit à quoi sert le fil.
    pub demande: i32,
    /// Celle que le fil a reçue.
    pub donne: i32,
    /// La plus haute permise aux fils du jeu : les petits processeurs en ont une.
    pub plafond: i32,
}

/// Un réglage de cette partie veut savoir quelle priorité le jeu donne à ses fils.
pub fn suit_les_rangs() -> bool {
    PREVUS.load(Relaxed) & SUIVENT_LES_RANGS != 0
}

/// Le jeu donne `rang` à un de ses fils : `donner` est l'appel de Windows, dont la réponse est
/// rendue (0 : refusé), et `qui` dit quel fil c'est.
pub fn rang_du_jeu(rang: Rang, donner: impl FnOnce() -> i32, qui: impl FnOnce() -> u32) -> i32 {
    if !suit_les_rangs() {
        return donner();
    }
    let mut rangs = RANGS.lock().unwrap_or_else(|e| e.into_inner());
    let r = donner();
    if r != 0 {
        let tid = qui();
        if tid != 0 {
            rangs.push((tid, rang));
        }
    }
    r
}

/// `e` est allumé en ce moment.
#[inline]
pub fn allume(e: Essai) -> bool {
    ALLUMES.load(Relaxed) >> e as u32 & 1 != 0
}

/// Pour les essais du programme : `e` allumé ou éteint, sans partie.
#[cfg(test)]
pub(crate) fn forcer(e: Essai, allume: bool) {
    FORCES.fetch_or(1 << e as u32, SeqCst);
    if allume {
        ALLUMES.fetch_or(1 << e as u32, SeqCst);
    } else {
        ALLUMES.fetch_and(!(1 << e as u32), SeqCst);
    }
}
/// Ceux qu'un essai du programme a forcés, une fois au moins : ils tournent ensemble.
#[cfg(test)]
static FORCES: AtomicU32 = AtomicU32::new(0);
#[cfg(test)]
use std::sync::atomic::Ordering::SeqCst;

/// `e` peut être allumé pendant cette partie : ses points d'entrée sont à poser.
pub fn prevu(e: Essai) -> bool {
    PREVUS.load(Relaxed) >> e as u32 & 1 != 0
}

/// Le nombre de paires d'un tour de `n` réglages.
fn tour(n: usize) -> u64 {
    (n as u64 + 1).next_power_of_two()
}

/// Les réglages (`n` au plus) allumés dans la fenêtre `k`, un bit chacun. Les fenêtres 2p et
/// 2p + 1 sont l'inverse l'une de l'autre : ce que deux réglages feraient de plus ensemble est
/// des deux côtés, et s'annule. Sur un tour ([`tour`]), chacun s'allume autant de fois dans la
/// première que dans la seconde (une dérive lente ne passe pour l'effet d'aucun), et les sens de
/// deux réglages différents ne vont pas ensemble (leurs effets se séparent). Le sens s'inverse
/// d'un tour à l'autre : une même suite répétée sans fin suivrait mieux les hauts et les bas
/// d'une scène.
fn ordre(k: u64, n: u32) -> u32 {
    let (paire, tour) = (k / 2, tour(n as usize));
    let dans = (paire % tour) as u32;
    let seconds = (0..n).filter(|i| (dans & (i + 1)).count_ones() % 2 == 0).fold(0, |r, i| r | 1 << i);
    if (k % 2 == 1) != (paire / tour % 2 == 1) { seconds } else { ((1 << n) - 1) & !seconds }
}

/// Les réglages des groupes que `code` allume : son `i`-ième bit vaut pour le `i`-ième groupe.
fn poser(code: u32, groupes: &[u32]) -> u32 {
    groupes.iter().enumerate().filter(|&(i, _)| code >> i & 1 != 0).fold(0, |r, (_, g)| r | g)
}

/// Où en est l'alternance.
#[derive(Debug, Default)]
struct Horloge {
    /// Réglages alternés, par groupe qui va ensemble, et ceux qui restent allumés tout le temps.
    alternes: Vec<u32>,
    fixes: u32,
    duree_us: u64,
    /// Fenêtre en cours, et sa fin ; aucune hors du monde.
    fenetre: u64,
    fin: Option<u64>,
    /// La fenêtre d'où l'ordre se compte : la première depuis la dernière décision.
    depart: u64,
    /// Ce que le juge a décidé et qui n'est pas encore appliqué : à garder, à laisser.
    decide: (u32, u32),
}

impl Horloge {
    /// Une paire commence : ce que le juge a décidé s'applique. Jamais au milieu d'une paire, elle
    /// ne se comparerait plus.
    fn paire(&mut self) {
        let (gardes, laisses) = std::mem::take(&mut self.decide);
        if gardes | laisses != 0 {
            self.alternes.retain(|g| g & (gardes | laisses) == 0);
            self.fixes |= gardes;
            self.depart = self.fenetre;
        }
    }

    /// Les réglages qui alternent en ce moment.
    fn alternes(&self) -> u32 {
        self.alternes.iter().fold(0, |r, g| r | g)
    }

    /// Les réglages à allumer pour l'image qui commence à `t`.
    fn image(&mut self, t: u64, monde: bool) -> u32 {
        if !monde {
            if self.fin.take().is_some() {
                // La paire coupée est abandonnée : la suivante recommence entière.
                self.fenetre = (self.fenetre / 2 + 1) * 2;
            }
            return 0;
        }
        if self.alternes.is_empty() {
            return self.fixes;
        }
        match self.fin {
            None => {
                self.paire();
                self.fin = Some(t + self.duree_us);
            }
            Some(fin) if t >= fin => {
                self.fenetre += 1;
                self.fin = Some(t + self.duree_us);
                if self.fenetre.is_multiple_of(2) {
                    self.paire();
                }
            }
            Some(_) => {}
        }
        if self.alternes.is_empty() {
            return self.fixes;
        }
        self.fixes | poser(ordre(self.fenetre - self.depart, self.alternes.len() as u32), &self.alternes)
    }
}

/// Ce qu'une image donne au fichier.
#[derive(Clone, Copy, Debug)]
struct Ligne {
    image: u64,
    mur_ms: u64,
    duree_us: u64,
    dessins: u64,
    allumes: u32,
    /// Ceux qui alternaient (pas dans le fichier : deux fenêtres voisines le disent).
    alternes: u32,
    monde: bool,
    fenetre: u64,
    fils_pilote: u32,
}

impl Ligne {
    fn ecrire(&self, sortie: &mut impl Write) -> std::io::Result<()> {
        let Self { image, mur_ms, duree_us, dessins, allumes, monde, fenetre, fils_pilote, .. } = *self;
        writeln!(sortie, "{image},{mur_ms},{duree_us},{dessins},{allumes},{},{fenetre},{fils_pilote}", u8::from(monde))
    }
}

/// L'image en cours : son début, et ce qui a été décidé pour elle à ce moment.
#[derive(Clone, Copy, Debug)]
struct Debut {
    t: u64,
    /// Dessins comptés jusque-là.
    dessins: u64,
    allumes: u32,
    alternes: u32,
    fenetre: u64,
    /// Celle d'avant était dans le monde : celle-ci a commencé dans une fenêtre.
    monde: bool,
}

struct Etat {
    horloge: Horloge,
    base: Instant,
    debut: Option<Debut>,
    lignes: Option<SyncSender<Ligne>>,
}

impl Etat {
    /// L'image `numero` finit à `t` et la suivante commence : la ligne de celle qui finit, et
    /// les réglages de la suivante. La ligne porte ce que l'image avait à son DÉBUT : un
    /// réglage coupé pendant un long arrêt ne met pas cet arrêt au compte de l'autre état.
    fn passer(&mut self, numero: u64, t: u64, dessins: u64, monde: bool) -> (Option<Ligne>, u32) {
        let allumes = self.horloge.image(t, monde);
        let suivante = Debut { t, dessins, allumes, alternes: self.horloge.alternes(), fenetre: self.horloge.fenetre, monde };
        let ligne = self.debut.replace(suivante).map(|d| Ligne {
            image: numero,
            mur_ms: 0,
            duree_us: t - d.t,
            dessins: dessins.saturating_sub(d.dessins),
            allumes: d.allumes,
            alternes: d.alternes,
            monde: monde && d.monde,
            fenetre: d.fenetre,
            fils_pilote: DEPLACES.load(Relaxed),
        });
        (ligne, allumes)
    }
}

static ETAT: OnceLock<Mutex<Etat>> = OnceLock::new();
/// Lignes perdues parce que le fil d'écriture était en retard.
static PERDUES: AtomicU64 = AtomicU64::new(0);

/// Les groupes de réglages nommés dans `texte` (« a+b,c » : a et b ensemble, c pour soi), ou le
/// premier nom inconnu. Un réglage nommé deux fois reste dans son premier groupe.
fn lire(texte: &str) -> Result<Vec<u32>, String> {
    let mut groupes = Vec::new();
    let mut vus = 0;
    for groupe in texte.split(',') {
        let mut g = 0;
        for nom in groupe.split('+').map(str::trim).filter(|n| !n.is_empty() && *n != "0") {
            let bit = NOMS.iter().position(|n| n.eq_ignore_ascii_case(nom)).ok_or_else(|| nom.to_owned())?;
            g |= 1 << bit;
        }
        g &= !vus;
        vus |= g;
        if g != 0 {
            groupes.push(g);
        }
    }
    Ok(groupes)
}

fn oui(nom: &str) -> bool {
    std::env::var(nom).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"))
}

/// À appeler une fois, avant tout code du jeu. `economes` : les cœurs où le jeu n'est pas
/// placé (0 : cette machine n'en a pas de deux sortes, les réglages qui y envoient des fils sont
/// sans objet) ; `coeur` : le cœur rapide que `coeur` garde.
pub fn demarrer(economes: usize, coeur: Option<crate::hnh_places::Coeur>) {
    let mut fixes = 0;
    if oui("LARP_HNH_PILOTE_ECONOMES") {
        fixes |= 1 << Essai::Pilote as u32;
    }
    if oui("LARP_HNH_LISTES_ECONOMES") {
        fixes |= 1 << Essai::Listes as u32;
    }
    if oui("LARP_HNH_ENREG_ECONOMES") {
        fixes |= 1 << Essai::Enreg as u32;
    }
    if oui("LARP_HNH_COEUR_RT") {
        fixes |= 1 << Essai::Coeur as u32;
    }
    if oui("LARP_HNH_ENVOI_ENTIER") {
        fixes |= 1 << Essai::Envoi as u32;
    }
    if oui("LARP_HNH_DIVERS_ECONOMES") {
        fixes |= 1 << Essai::Divers as u32;
    }
    if oui("LARP_HNH_OUVRIERS_PARTOUT") {
        fixes |= 1 << Essai::Ouvriers as u32;
    }
    if oui("LARP_HNH_RENDU_HAUT") {
        fixes |= 1 << Essai::Rendu as u32;
    }
    if oui("LARP_HNH_COPIE_DEPORTEE") {
        fixes |= 1 << Essai::Copie as u32;
    }
    if oui("LARP_HNH_PASSE_LEGERE") {
        fixes |= 1 << Essai::Passe as u32;
    }
    if oui("LARP_HNH_ORDRE_PAR_PLAGE") {
        fixes |= 1 << Essai::Ordre as u32;
    }
    if oui("LARP_HNH_ANNONCES_PAR_BANDE") {
        fixes |= 1 << Essai::Annonces as u32;
    }
    if oui("LARP_HNH_STRUCTURES_DERRIERE") {
        fixes |= 1 << Essai::Derriere as u32;
    }
    if oui("LARP_HNH_OBJETS_RANGES") {
        fixes |= 1 << Essai::Objets as u32;
    }
    if oui("LARP_HNH_TEXTURES_RANGEES") {
        fixes |= 1 << Essai::Textures as u32;
    }
    if oui("LARP_HNH_RENFORTS") {
        fixes |= 1 << Essai::Renforts as u32;
    }
    let mut alternes = match std::env::var("LARP_HNH_ESSAIS") {
        Ok(texte) => lire(&texte).unwrap_or_else(|nom| {
            tracing::warn!("essais (HNH, LARP_HNH_ESSAIS) : réglage inconnu « {nom} » ({} connus) ; aucun essai", NOMS.join(", "));
            Vec::new()
        }),
        Err(_) => Vec::new(),
    };
    let demandes = fixes | alternes.iter().fold(0, |r, g| r | g);
    let sans = [
        (demandes & 1 << Essai::Annonces as u32 != 0, 1 << Essai::Ordre as u32, "avec `annonces`, le chemin qu'il change ne sert plus"),
        (economes == 0, VEULENT_DES_ECONOMES, "ce processeur n'a pas deux sortes de cœurs"),
        (coeur.is_none(), 1 << Essai::Coeur as u32, "aucun cœur rapide à garder, les fils ne sont pas placés"),
        (!crate::heapfeed::direct_wanted(), VEULENT_LE_TAS_SUR_PLACE, "sans LARP_HEAP_DIRECT=1"),
        (!crate::bufobj::direct_wanted(), 1 << Essai::Objets as u32, "sans LARP_OBJECT_DIRECT=1"),
    ];
    for (_, masque, pourquoi) in sans.into_iter().filter(|s| s.0) {
        let laisses = (fixes | alternes.iter().fold(0, |r, g| r | g)) & masque;
        if laisses != 0 {
            tracing::warn!(laisses = noms(laisses), "essais (HNH) : sans objet ici ({pourquoi})");
            fixes &= !masque;
            alternes.iter_mut().for_each(|g| *g &= !masque);
            alternes.retain(|&g| g != 0);
        }
    }
    let mut fichier = None;
    if !alternes.is_empty() {
        match std::env::var("LARP_HNH_ESSAIS_CSV").ok().filter(|c| !c.trim().is_empty()) {
            // Jamais par-dessus un fichier existant : une mesure ne s'efface pas.
            Some(chemin) => match std::fs::OpenOptions::new().write(true).create_new(true).open(&chemin) {
                Ok(f) => fichier = Some(std::io::BufWriter::new(f)),
                Err(e) => tracing::warn!("essais (HNH) : fichier non créé, rien n'alterne : {e}"),
            },
            None => tracing::warn!("essais (HNH) : sans LARP_HNH_ESSAIS_CSV, rien n'alterne"),
        }
        if fichier.is_none() {
            alternes.clear();
        }
    }
    // Un réglage alterné ne peut pas rester allumé.
    fixes &= !alternes.iter().fold(0, |r, g| r | g);
    // Le juge, et ce qu'il a déjà décidé dans les parties d'avant.
    let mut juge = None;
    if let Some(chemin) = std::env::var_os("LARP_HNH_ESSAIS_JUGE").filter(|c| !c.is_empty() && !alternes.is_empty()) {
        match juge::Juge::ouvrir(chemin.as_ref(), &alternes) {
            Ok((j, gardes, laisses)) => {
                alternes.retain(|g| g & (gardes | laisses) == 0);
                fixes |= gardes;
                tracing::info!(
                    gardes = noms(gardes),
                    laisses = noms(laisses),
                    paires = j.paires(),
                    "essais (HNH, juge) : repris des parties d'avant"
                );
                juge = Some(j);
            }
            Err(e) => tracing::warn!("essais (HNH, juge) : fichier illisible, les essais alternent sans être jugés : {e}"),
        }
    }
    let tous = alternes.iter().fold(0, |r, g| r | g);
    if fixes | tous == 0 {
        return;
    }
    let secondes = std::env::var("LARP_HNH_ESSAIS_S")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| (0.5..=120.0).contains(v))
        .unwrap_or(1.0);
    let ecrit = fichier.is_some();
    let (lignes, recues) = sync_channel(4096);
    let fil = std::thread::Builder::new().name("hnh-essais".into()).spawn(move || {
        crate::host::background_thread(true);
        travailler(&recues, fichier, juge, economes);
    });
    if let Err(e) = fil {
        tracing::warn!("essais (HNH) : fil non créé, aucun réglage : {e}");
        return;
    }
    let groupes: Vec<String> = alternes.iter().map(|&g| noms(g)).collect();
    let horloge = Horloge { alternes, fixes, duree_us: (secondes * 1e6) as u64, ..Horloge::default() };
    let etat = Etat { horloge, base: Instant::now(), debut: None, lignes: ecrit.then_some(lignes) };
    if ETAT.set(Mutex::new(etat)).is_ok() {
        PREVUS.store(fixes | tous, Relaxed);
        crate::hnh_places::demarrer(economes, coeur);
        if prevu(Essai::Copie) {
            crate::shadow::recopie::demarrer(economes);
        }
        if prevu(Essai::Derriere) {
            crate::rt::hnh_derriere::groupe::demarrer(economes);
        }
        if prevu(Essai::Objets) {
            crate::shadow::hnh_objets::demarrer(economes);
        }
        if prevu(Essai::Renforts) {
            crate::hnh_renforts::demarrer(economes);
        }
        tracing::info!(
            alternes = groupes.join(", "),
            fixes = noms(fixes),
            fenetre_s = secondes,
            "essais (HNH, LARP_HNH_ESSAIS) : réglages du processeur"
        );
    }
}

fn noms(masque: u32) -> String {
    let n: Vec<&str> = (0..NOMS.len()).filter(|&b| masque >> b & 1 != 0).map(|b| NOMS[b]).collect();
    if n.is_empty() { "aucun".to_owned() } else { n.join("+") }
}

/// Une image vient d'être présentée ; `dessins` compte ceux du jeu depuis le début.
pub(crate) fn image(numero: u64, dessins: u64, monde: bool) {
    if PREVUS.load(Relaxed) == 0 {
        return;
    }
    let Some(etat) = ETAT.get() else { return };
    let mut etat = etat.lock().unwrap_or_else(|e| e.into_inner());
    let t = etat.base.elapsed().as_micros() as u64;
    let (ligne, allumes) = etat.passer(numero, t, dessins, monde);
    ALLUMES.store(allumes, Relaxed);
    IMAGES.fetch_add(1, Relaxed);
    if let (Some(ligne), Some(lignes)) = (ligne, &etat.lignes) {
        let mur_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        if lignes.try_send(Ligne { mur_ms, ..ligne }).is_err() {
            PERDUES.fetch_add(1, Relaxed);
        }
    }
}

/// Le fil de fond : écrit les lignes, et déplace les fils du pilote quand leur réglage change.
fn travailler(
    recues: &Receiver<Ligne>,
    mut fichier: Option<std::io::BufWriter<std::fs::File>>,
    mut juge: Option<juge::Juge>,
    economes: usize,
) {
    let mut pilote = FilsDuPilote::default();
    let mut du_jeu = [
        FilsDuJeu::neufs(Essai::Divers, |rang| rang < 0, Geste::Economes),
        FilsDuJeu::neufs(Essai::Ouvriers, |rang| rang == THREAD_PRIORITY_HIGHEST, Geste::Partout),
        FilsDuJeu::neufs(Essai::Rendu, |rang| rang == THREAD_PRIORITY_ABOVE_NORMAL, Geste::Rang(THREAD_PRIORITY_HIGHEST)),
    ];
    let mut vidage = Instant::now();
    let mut vue = (0, Instant::now());
    if let Some(f) = &mut fichier
        && f.write_all(ENTETE.as_bytes()).is_err()
    {
        fichier = None;
    }
    loop {
        match recues.recv_timeout(Duration::from_millis(500)) {
            Ok(ligne) => {
                if let Some(f) = &mut fichier
                    && let Err(e) = ligne.ecrire(f)
                {
                    tracing::warn!("essais (HNH) : écriture impossible : {e}");
                    fichier = None;
                }
                let (gardes, laisses) = juge.as_mut().map_or((0, 0), |j| j.image(&ligne));
                if gardes | laisses != 0
                    && let Some(etat) = ETAT.get()
                {
                    let mut etat = etat.lock().unwrap_or_else(|e| e.into_inner());
                    etat.horloge.decide.0 |= gardes;
                    etat.horloge.decide.1 |= laisses;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // Sans fichier, l'émetteur est déjà parti : seule l'attente reste.
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(500)),
        }
        let images = IMAGES.load(Relaxed);
        if images != vue.0 {
            vue = (images, Instant::now());
        } else if vue.1.elapsed() >= Duration::from_secs(1) {
            // Un chargement, ou un long arrêt : tout est rendu. La prochaine image rallume
            // ce qu'il faut.
            ALLUMES.store(0, Relaxed);
        }
        if prevu(Essai::Pilote) {
            pilote.passer(allume(Essai::Pilote), economes);
        }
        if suit_les_rangs() {
            let mut suivis: Vec<&mut FilsDuJeu> = du_jeu.iter_mut().filter(|f| prevu(f.essai)).collect();
            suivre(&mut suivis, &mut RANGS.lock().unwrap_or_else(|e| e.into_inner()), allume, economes);
            suivis.into_iter().for_each(FilsDuJeu::dire);
        }
        if let Some(f) = &mut fichier
            && vidage.elapsed() >= Duration::from_secs(2)
        {
            vidage = Instant::now();
            let _ = f.flush();
            let perdues = PERDUES.swap(0, Relaxed);
            if perdues != 0 {
                tracing::warn!(perdues, "essais (HNH) : lignes perdues");
            }
        }
    }
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    /// Ce que Windows sait d'un fil.
    pub(crate) fn NtQueryInformationThread(
        thread: *mut core::ffi::c_void,
        class: u32,
        info: *mut core::ffi::c_void,
        len: u32,
        ret_len: *mut u32,
    ) -> i32;

    /// Le fil qui suit `apres` (vide : le premier) dans la liste d'un programme, ouvert avec ces droits.
    fn NtGetNextThread(
        programme: windows_sys::Win32::Foundation::HANDLE,
        apres: windows_sys::Win32::Foundation::HANDLE,
        droits: u32,
        attributs: u32,
        options: u32,
        fil: *mut windows_sys::Win32::Foundation::HANDLE,
    ) -> i32;
}

/// Les places d'un fil de ce programme (0 : Windows ne le dit pas).
///
/// # Safety
/// `fil` est une poignée ouverte avec le droit de lecture, ou celle du fil courant.
pub(crate) unsafe fn masque(fil: windows_sys::Win32::Foundation::HANDLE) -> usize {
    let mut places = windows_sys::Win32::System::SystemInformation::GROUP_AFFINITY::default();
    // SAFETY: d'après le contrat ; la réponse a sa taille.
    let lu = unsafe { windows_sys::Win32::System::Threading::GetThreadGroupAffinity(fil, &mut places) };
    if lu == 0 { 0 } else { places.Mask }
}

/// Un fil qui n'est pas à nous, et le masque qu'il avait avant nous (0 : pas déplacé).
pub(crate) struct Fil {
    pub(crate) tid: u32,
    pub(crate) poignee: windows_sys::Win32::Foundation::HANDLE,
    avant: usize,
}

/// Un fil qu'on oublie retrouve d'abord ses cœurs.
impl Drop for Fil {
    fn drop(&mut self) {
        self.placer(None);
        // SAFETY: notre poignée, ouverte par `ouvrir`, fermée une fois.
        unsafe { CloseHandle(self.poignee) };
    }
}

/// Ce qu'un réglage fait aux fils du jeu qu'il choisit.
#[derive(Clone, Copy, Debug)]
enum Geste {
    /// Sur les cœurs économes, et là seulement.
    Economes,
    /// Sur les cœurs économes en plus des leurs.
    Partout,
    /// À cette priorité.
    Rang(i32),
}

/// Des fils du jeu choisis par la priorité qu'il leur donne.
struct FilsDuJeu {
    essai: Essai,
    choisit: fn(i32) -> bool,
    geste: Geste,
    /// Chacun avec la priorité que le jeu lui a donnée.
    fils: Vec<(Fil, Rang)>,
    fait: bool,
    /// Le plus grand nombre dit au journal.
    dits: usize,
}

impl FilsDuJeu {
    fn neufs(essai: Essai, choisit: fn(i32) -> bool, geste: Geste) -> Self {
        Self { essai, choisit, geste, fils: Vec::new(), fait: false, dits: 0 }
    }

    /// Oublie les fils finis (Windows donne vite leur numéro à un fil neuf) et ceux que le jeu a mis
    /// à une priorité qui n'est plus à choisir : il vient de la leur donner, et `Drop` leur rend
    /// leurs cœurs.
    fn oublier(&mut self, changes: &[(u32, Rang)]) {
        if !changes.is_empty() {
            self.fils.retain(|(f, _)| f.vit() && changes.iter().all(|(tid, r)| *tid != f.tid || (self.choisit)(r.demande)));
        }
    }

    /// Suit ceux que le jeu a mis à une priorité à choisir, puis fait le geste, ou rend à chacun ce
    /// qu'il avait.
    fn passer(&mut self, veut: bool, economes: usize, changes: &[(u32, Rang)]) {
        for &(tid, rang) in changes.iter().filter(|(_, r)| (self.choisit)(r.demande)) {
            match self.fils.iter_mut().find(|(f, _)| f.tid == tid) {
                Some((_, avant)) => *avant = rang,
                None => self.fils.extend(Fil::ouvrir(tid).map(|f| (f, rang))),
            }
        }
        if !changes.is_empty() || veut != self.fait {
            self.fait = veut;
            for (fil, rang) in &mut self.fils {
                match self.geste {
                    Geste::Economes => fil.placer(veut.then_some(economes)),
                    // SAFETY: notre poignée, avec le droit de lecture.
                    Geste::Partout => match unsafe { masque(fil.poignee) } {
                        0 => {}
                        siens => fil.placer(veut.then_some(siens | economes)),
                    },
                    Geste::Rang(haut) => fil.ranger(if veut { haut.min(rang.plafond) } else { rang.donne }),
                }
            }
        }
    }

    /// Au journal, combien il en suit quand il n'en a jamais suivi autant.
    fn dire(&mut self) {
        if self.fils.len() > self.dits {
            self.dits = self.fils.len();
            tracing::info!(reglage = NOMS[self.essai as usize], fils = self.dits, "essais (HNH) : fils du jeu choisis par leur priorité");
        }
    }
}

/// Allume ou éteint ces réglages (`veut`). `rangs` : ce que le jeu a donné depuis la dernière fois,
/// vidé ; seul le dernier de chaque fil compte. Tous oublient avant qu'aucun ne prenne : un fil qui
/// passe de l'un à l'autre est d'abord rendu comme le jeu l'avait mis.
fn suivre(suivis: &mut [&mut FilsDuJeu], rangs: &mut Vec<(u32, Rang)>, veut: impl Fn(Essai) -> bool, economes: usize) {
    let mut changes: Vec<(u32, Rang)> = Vec::new();
    for change in rangs.drain(..) {
        changes.retain(|c| c.0 != change.0);
        changes.push(change);
    }
    suivis.iter_mut().for_each(|f| f.oublier(&changes));
    suivis.iter_mut().for_each(|f| f.passer(veut(f.essai), economes, &changes));
}

#[derive(Default)]
struct FilsDuPilote {
    fils: Vec<Fil>,
    places: bool,
    recherche: Option<Instant>,
    controle: Option<Instant>,
    dit: Option<usize>,
}

/// `depuis` est vieux d'au moins `duree`, ou n'a jamais eu lieu ; alors il a lieu maintenant.
fn echu(depuis: &mut Option<Instant>, duree: Duration) -> bool {
    let echu = depuis.is_none_or(|d| d.elapsed() >= duree);
    if echu {
        *depuis = Some(Instant::now());
    }
    echu
}

impl FilsDuPilote {
    /// Les met sur `economes`, ou leur rend leurs cœurs. Appelé à chaque image.
    fn passer(&mut self, veut: bool, economes: usize) {
        let cherche = veut && echu(&mut self.recherche, Duration::from_secs(10));
        if cherche {
            self.chercher(fils_du_programme());
        }
        // Un fil que le pilote vient de remonter sert un appel qu'on attend : il retrouve ses
        // cœurs (`Drop`), et n'est plus suivi.
        if veut && echu(&mut self.controle, Duration::from_millis(100)) {
            self.fils.retain(Fil::en_fond);
        }
        if cherche || veut != self.places {
            self.places = veut;
            for fil in &mut self.fils {
                fil.placer(veut.then_some(economes));
            }
        }
        DEPLACES.store(self.fils.iter().filter(|f| f.avant != 0).count() as u32, Relaxed);
    }

    /// Ajoute les fils neufs, oublie ceux qui sont finis. `vus` : tous ceux du programme
    /// (vide : Windows n'a pas répondu, rien ne change).
    fn chercher(&mut self, vus: Vec<u32>) {
        if vus.is_empty() {
            return;
        }
        self.fils.retain(Fil::vit);
        // Tous les fils en priorité basse, par fichier de départ : dit au journal, pour voir
        // pourquoi aucun n'est au pilote si c'est le cas.
        let mut en_fond: BTreeMap<String, u32> = BTreeMap::new();
        for tid in vus {
            if self.fils.iter().any(|f| f.tid == tid) {
                continue;
            }
            let Some(fil) = Fil::ouvrir(tid).filter(Fil::en_fond) else { continue };
            let module = fil.module().unwrap_or_else(|| "inconnu".to_owned());
            if du_pilote(&module) {
                self.fils.push(fil);
            } else {
                *en_fond.entry(module).or_default() += 1;
            }
        }
        if self.dit != Some(self.fils.len()) {
            self.dit = Some(self.fils.len());
            tracing::info!(
                fils = self.fils.len(),
                autres = ?en_fond,
                "essais (HNH) : fils de fond du pilote de la carte, gardés sur les cœurs économes"
            );
        }
    }
}

impl Fil {
    pub(crate) fn ouvrir(tid: u32) -> Option<Self> {
        // La lecture de l'endroit où un fil commence ([`Self::module`]) est refusée au droit
        // « limité ».
        // SAFETY: fermé par `Drop`, ici aussi s'il n'est pas de ce programme : un fil fini depuis
        // a pu laisser son numéro à un autre.
        unsafe {
            let poignee = OpenThread(THREAD_QUERY_INFORMATION | THREAD_SET_LIMITED_INFORMATION, 0, tid);
            let fil = (!poignee.is_null()).then(|| Self { tid, poignee, avant: 0 });
            fil.filter(|f| GetProcessIdOfThread(f.poignee) == GetCurrentProcessId())
        }
    }

    /// Le fil n'est pas fini.
    pub(crate) fn vit(&self) -> bool {
        let mut code = 0;
        // SAFETY: notre poignée, avec le droit de lecture ; écrit un nombre.
        unsafe { GetExitCodeThread(self.poignee, &mut code) != 0 && code == STILL_ACTIVE as u32 }
    }

    /// À la priorité `rang`.
    fn ranger(&self, rang: i32) {
        // SAFETY: notre poignée, avec le droit de changer sa priorité.
        unsafe { SetThreadPriority(self.poignee, rang) };
    }

    /// Le fil est en priorité basse. Le pilote y met ceux qui travaillent d'avance ; ceux
    /// qu'il garde en priorité normale servent des appels qu'on attend : jamais touchés.
    fn en_fond(&self) -> bool {
        // SAFETY: notre poignée, avec le droit de lecture.
        unsafe { GetThreadPriority(self.poignee) <= THREAD_PRIORITY_LOWEST }
    }

    /// Le fichier où le fil commence, en minuscules.
    pub(crate) fn module(&self) -> Option<String> {
        /// `ThreadQuerySetWin32StartAddress`.
        const DEPART: u32 = 9;
        let mut depart = 0usize;
        // SAFETY: écrit une adresse dans `depart`, de cette taille.
        let lu = unsafe {
            NtQueryInformationThread(self.poignee, DEPART, (&raw mut depart).cast(), size_of::<usize>() as u32, std::ptr::null_mut())
        };
        if lu < 0 || depart == 0 {
            return None;
        }
        let mut module = std::ptr::null_mut();
        // SAFETY: cherche le module d'une adresse, sans en prendre de référence.
        let trouve = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                depart as *const u16,
                &mut module,
            )
        };
        if trouve == 0 {
            return None;
        }
        let mut nom = [0u16; 512];
        // SAFETY: écrit au plus la taille donnée.
        let n = unsafe { GetModuleFileNameW(module, nom.as_mut_ptr(), nom.len() as u32) } as usize;
        let chemin = String::from_utf16_lossy(&nom[..n.min(nom.len())]).to_lowercase();
        Some(chemin.rsplit(['\\', '/']).next().unwrap_or_default().to_owned())
    }

    /// Sur `coeurs`, ou de retour sur ceux d'avant.
    fn placer(&mut self, coeurs: Option<usize>) {
        let masque = match coeurs {
            Some(c) if self.avant == 0 => c,
            None if self.avant != 0 => self.avant,
            _ => return,
        };
        // SAFETY: notre poignée ; un masque des cœurs de ce programme, ou celui qu'il avait.
        let ancien = unsafe { SetThreadAffinityMask(self.poignee, masque) };
        if ancien != 0 {
            self.avant = if coeurs.is_some() { ancien } else { 0 };
        }
    }
}

/// Les fichiers des pilotes NVIDIA, AMD et Intel et de D3D12 où commencent leurs fils.
fn du_pilote(module: &str) -> bool {
    ["nvwgf2um", "nvgpucomp", "amdxc", "amdxx", "igd12um", "igc64", "d3d12core.", "d3d12."].iter().any(|m| module.starts_with(m))
}

/// Les fils de ce programme, demandés un par un à Windows : un dixième de milliseconde.
///
/// Jusqu'au 28 déc. 2026, la photo de tous les fils du PC (`CreateToolhelp32Snapshot`) : ils sont six
/// mille, et chacun, à son tour, pose puis retire une vue de cette photo dans la mémoire du programme
/// qui lit. Cent millisecondes d'un cœur économe à chaque fois, toutes les deux secondes avec le
/// relevé des images longues. (Ces cent millisecondes n'ont pas expliqué d'image longue.)
pub(crate) fn fils_du_programme() -> Vec<u32> {
    let mut r = Vec::new();
    let mut fil = std::ptr::null_mut();
    loop {
        let mut suivant = std::ptr::null_mut();
        // SAFETY: ce programme, le fil rendu juste avant et encore ouvert (ou aucun), une place pour le
        // suivant ; chaque poignée rendue est fermée une fois, après avoir servi à trouver la suivante.
        unsafe {
            let fini = NtGetNextThread(GetCurrentProcess(), fil, THREAD_QUERY_LIMITED_INFORMATION, 0, 0, &mut suivant) < 0;
            if !fil.is_null() {
                CloseHandle(fil);
            }
            if fini || suivant.is_null() {
                return r;
            }
            r.push(GetThreadId(suivant));
        }
        fil = suivant;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque paire est faite d'une fenêtre et de son inverse ; sur un tour, aucun réglage n'a
    /// plus de passages « de coupé à allumé » que l'inverse, et les sens de deux réglages ne
    /// vont pas ensemble.
    #[test]
    fn l_ordre_separe_les_reglages() {
        assert_eq!([1, 2, 3, 4, 6, 7, 8].map(tour), [2, 4, 4, 8, 8, 8, 16]);
        for n in 1..=NOMS.len() as u32 {
            let paires = tour(n as usize);
            let signes: Vec<Vec<i32>> = (0..paires)
                .map(|p| {
                    let (a, b) = (ordre(2 * p, n), ordre(2 * p + 1, n));
                    assert_eq!(a ^ b, (1 << n) - 1, "paire {p}, {n} réglages");
                    (0..n).map(|i| (b >> i & 1) as i32 - (a >> i & 1) as i32).collect()
                })
                .collect();
            for i in 0..n as usize {
                assert_eq!(signes.iter().map(|s| s[i]).sum::<i32>(), 0, "réglage {i} sur {n}");
                for j in 0..i {
                    assert_eq!(signes.iter().map(|s| s[i] * s[j]).sum::<i32>(), 0, "réglages {i} et {j} sur {n}");
                }
            }
        }
    }

    /// Avec un seul réglage : coupé, allumé, allumé, coupé ; puis l'inverse.
    #[test]
    fn un_seul_reglage_fait_abba() {
        assert_eq!((0..8).map(|k| ordre(k, 1)).collect::<Vec<_>>(), [0, 1, 1, 0, 1, 0, 0, 1]);
    }

    #[test]
    fn les_bits_vont_aux_groupes_demandes() {
        assert_eq!(poser(0b11, &[0b1, 0b100]), 0b101);
        assert_eq!(poser(0b10, &[0b1, 0b100]), 0b100);
        assert_eq!(poser(0b01, &[0b1001, 0b100]), 0b1001, "un groupe va ensemble");
        assert_eq!(poser(0, &[0b1, 0b10, 0b100]), 0);
    }

    /// Un groupe s'allume et s'éteint d'un bloc, à côté des autres.
    #[test]
    fn un_groupe_va_ensemble() {
        let mut h = Horloge { alternes: lire("pilote+enreg, coeur").unwrap(), duree_us: 10, ..Horloge::default() };
        let vus: std::collections::BTreeSet<u32> = (0..80).map(|k| h.image(k * 10, true)).collect();
        assert_eq!(vus.into_iter().collect::<Vec<_>>(), [0, 0b1001, 0b10000, 0b11001]);
    }

    /// Une décision attend la fin de la paire, puis l'ordre repart avec ceux qui restent.
    #[test]
    fn une_decision_s_applique_entre_deux_paires() {
        let mut h = Horloge { alternes: vec![0b1, 0b10, 0b100], duree_us: 10, ..Horloge::default() };
        h.image(0, true);
        h.decide = (0b10, 0b100);
        assert_eq!(h.alternes(), 0b111, "la paire commencée finit comme elle a commencé");
        let premiere = h.image(5, true);
        let seconde = h.image(10, true);
        assert_eq!(premiere ^ seconde, 0b111);
        let apres = h.image(20, true);
        assert_eq!((h.alternes(), h.fixes, h.depart, h.fenetre), (0b1, 0b10, 2, 2));
        assert_eq!(apres, 0b10 | ordre(0, 1));
        // Le dernier décidé : plus rien n'alterne, ce qui est gardé reste.
        h.decide = (0b1, 0);
        assert_eq!(h.image(30, true) & !1, 0b10);
        assert_eq!((h.image(40, true), h.image(400, true), h.image(500, false)), (0b11, 0b11, 0));
    }

    /// Hors du monde tout est coupé, et la paire entamée est abandonnée.
    #[test]
    fn les_fenetres_suivent_le_monde() {
        let mut h = Horloge { alternes: vec![0b10], fixes: 0b1, duree_us: 100, ..Horloge::default() };
        assert_eq!(h.image(0, false), 0);
        assert_eq!((h.image(10, true), h.fenetre), (0b1, 0), "la première fenêtre part de la première image du monde");
        assert_eq!((h.image(109, true), h.fenetre), (0b1, 0));
        assert_eq!((h.image(110, true), h.fenetre), (0b11, 1));
        assert_eq!((h.image(210, true), h.fenetre), (0b11, 2));
        assert_eq!((h.image(250, false), h.fenetre), (0, 4));
        assert_eq!((h.image(900, true), h.fenetre), (0b11, 4));
        let mut seulement = Horloge { fixes: 0b100, ..Horloge::default() };
        assert_eq!((seulement.image(5, true), seulement.image(6, false)), (0b100, 0));
    }

    /// La ligne d'une image dit ce qu'elle avait à son début, et n'est « dans le monde » que
    /// si celle d'avant y était : la première du retour a commencé sans réglage.
    #[test]
    fn une_ligne_dit_l_etat_du_debut_de_l_image() {
        let horloge = Horloge { alternes: vec![0b1], duree_us: 100, ..Horloge::default() };
        let mut e = Etat { horloge, base: Instant::now(), debut: None, lignes: None };
        assert!(e.passer(0, 0, 1_000, true).0.is_none(), "rien avant la première");
        let mut suite = Vec::new();
        for (numero, t, monde) in [(1, 50, true), (2, 100, true), (3, 150, true), (4, 160, false), (5, 170, true), (6, 180, true)] {
            let (l, apres) = e.passer(numero, t, 1_000 + numero * 7, monde);
            let l = l.unwrap();
            assert_eq!((l.image, l.dessins), (numero, 7));
            suite.push((l.duree_us, l.allumes, l.monde, l.fenetre, apres));
        }
        assert_eq!(
            suite,
            [
                (50, 0, true, 0, 0),
                (50, 0, true, 0, 1),
                (50, 1, true, 1, 1),
                (10, 1, false, 1, 0),
                // Le retour : commencée hors du monde, sans réglage, dans la paire suivante.
                (10, 0, false, 2, ordre(2, 1)),
                (10, ordre(2, 1), true, 2, ordre(2, 1)),
            ]
        );
    }

    #[test]
    fn les_noms_se_lisent() {
        assert_eq!(lire("pilote, Priorite"), Ok(vec![0b1, 0b100]));
        assert_eq!(lire(" pilote + enreg ,coeur"), Ok(vec![0b1001, 0b10000]));
        assert_eq!(lire("pilote+enreg,enreg,priorite+pilote"), Ok(vec![0b1001, 0b100]), "un réglage n'a qu'un groupe");
        assert_eq!(lire("envoi, divers"), Ok(vec![1 << Essai::Envoi as u32, 1 << Essai::Divers as u32]));
        assert_eq!((lire(""), lire("0"), lire(",+,")), (Ok(vec![]), Ok(vec![]), Ok(vec![])));
        assert_eq!(lire("pilote,autre"), Err("autre".to_owned()));
        assert_eq!((noms(0b110).as_str(), noms(0).as_str()), ("listes+priorite", "aucun"));
    }

    #[test]
    fn une_ligne_a_les_champs_de_l_entete() {
        let mut t = Vec::new();
        let l = Ligne { image: 7, mur_ms: 8, duree_us: 9, dessins: 10, allumes: 5, alternes: 1, monde: true, fenetre: 11, fils_pilote: 12 };
        l.ecrire(&mut t).unwrap();
        let t = String::from_utf8(t).unwrap();
        assert_eq!(t, "7,8,9,10,5,1,11,12\n");
        assert_eq!(t.split(',').count(), ENTETE.split(',').count());
    }

    #[test]
    fn seuls_les_fichiers_du_pilote_comptent() {
        for m in ["nvwgf2umx.dll", "nvgpucomp64.dll", "amdxc64.dll", "igd12umd64.dll", "d3d12core.dll"] {
            assert!(du_pilote(m), "{m}");
        }
        for m in ["vodka.exe", "ntdll.dll", "nvngx_dlss.dll", "d3d12sdklayers.dll", "ucrtbase.dll", ""] {
            assert!(!du_pilote(m), "{m}");
        }
    }

    /// Tous les fils du programme et rien qu'eux, chacun une fois, même s'il en naît et en finit
    /// pendant la lecture.
    #[test]
    fn la_liste_des_fils_est_la_notre() {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        // SAFETY: rien qu'un nombre.
        let numero = || unsafe { GetCurrentThreadId() };
        let porte = std::sync::Barrier::new(41);
        let (nes, listes) = std::thread::scope(|s| {
            let (dire, su) = std::sync::mpsc::channel();
            for _ in 0..40 {
                let (dire, porte) = (dire.clone(), &porte);
                s.spawn(move || {
                    let _ = dire.send(numero());
                    porte.wait();
                });
            }
            let nes: Vec<u32> = su.iter().take(40).collect();
            s.spawn(|| (0..200).for_each(|_| drop(std::thread::spawn(|| ()).join())));
            let listes: Vec<Vec<u32>> = (0..50).map(|_| fils_du_programme()).collect();
            // Les vérifications attendent qu'ils soient partis : un essai raté ne doit pas les laisser là.
            porte.wait();
            (nes, listes)
        });
        for vus in &listes {
            assert!(vus.contains(&numero()) && nes.iter().all(|t| vus.contains(t)), "il en manque : {vus:?}");
            let uniques: std::collections::BTreeSet<_> = vus.iter().collect();
            assert_eq!(uniques.len(), vus.len(), "un fil deux fois");
        }
        // `ouvrir` ne rend que les fils de ce programme ; l'un d'eux a pu finir entre-temps.
        let vus = fils_du_programme();
        assert!(vus.iter().filter_map(|&t| Fil::ouvrir(t)).count() + 8 >= vus.len());
    }

    /// Un fil est déplacé puis retrouve exactement ses cœurs ; un fil à nous n'est jamais
    /// pris pour un fil du pilote, même en priorité basse.
    #[test]
    fn un_fil_deplace_retrouve_ses_coeurs() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority};
        let (dire, su) = std::sync::mpsc::channel();
        let (finir, fini) = std::sync::mpsc::channel::<()>();
        let fil = std::thread::spawn(move || {
            // SAFETY: le fil courant.
            unsafe {
                SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
                dire.send(GetCurrentThreadId()).unwrap();
            }
            let _ = fini.recv();
        });
        let tid = su.recv().unwrap();
        assert!(fils_du_programme().contains(&tid));
        let mut f = Fil::ouvrir(tid).unwrap();
        assert!(f.en_fond());
        let module = f.module().expect("Windows dit où le fil commence");
        assert!(module.ends_with(".exe") && !du_pilote(&module), "{module}");
        // SAFETY: notre poignée, avec le droit de lecture.
        let masque = |f: &Fil| unsafe { super::masque(f.poignee) };
        let avant = masque(&f);
        // Un cœur que le fil a déjà.
        let un = avant & avant.wrapping_neg();
        f.placer(Some(un));
        assert_eq!((masque(&f), f.avant), (un, avant));
        f.placer(Some(un));
        assert_eq!(f.avant, avant, "un deuxième placement n'oublie pas les cœurs d'origine");
        f.placer(None);
        assert_eq!((masque(&f), f.avant), (avant, 0));

        // Suivi : déplacé ; oublié avec ses cœurs dès que sa priorité remonte ; une liste de
        // fils vide ne fait rien oublier.
        let temoin = Fil::ouvrir(tid).unwrap();
        let mut suivis = FilsDuPilote { fils: vec![f], recherche: Some(Instant::now()), ..FilsDuPilote::default() };
        suivis.passer(true, un);
        suivis.chercher(Vec::new());
        assert_eq!((masque(&temoin), suivis.fils.len()), (un, 1));
        suivis.passer(false, un);
        assert_eq!((masque(&temoin), suivis.fils.len()), (avant, 1));
        suivis.passer(true, un);
        assert_eq!(masque(&temoin), un);
        // SAFETY: notre poignée, avec le droit de changer la priorité.
        unsafe { SetThreadPriority(temoin.poignee, 0) };
        suivis.controle = None;
        suivis.passer(true, un);
        assert_eq!((masque(&temoin), suivis.fils.len()), (avant, 0));
        drop(finir);
        fil.join().unwrap();
    }

    /// Un fil qui dort, sa poignée à nous, et de quoi le finir.
    fn dormeur() -> (Fil, std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>) {
        let (dire, su) = std::sync::mpsc::channel();
        let (finir, fini) = std::sync::mpsc::channel::<()>();
        let fil = std::thread::spawn(move || {
            // SAFETY: le fil courant.
            dire.send(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }).unwrap();
            let _ = fini.recv();
        });
        (Fil::ouvrir(su.recv().unwrap()).unwrap(), finir, fil)
    }

    /// Un passage d'un seul réglage, après les priorités `rangs` données par le jeu.
    fn suivre_un(d: &mut FilsDuJeu, veut: bool, economes: usize, rangs: &[(u32, i32)]) {
        suivre(&mut [d], &mut rangs.iter().map(|&(tid, r)| (tid, sans_plafond(r))).collect(), |_| veut, economes);
    }

    fn sans_plafond(rang: i32) -> Rang {
        Rang { demande: rang, donne: rang, plafond: i32::MAX }
    }

    /// Un fil du jeu passé sous la priorité normale suit le réglage ; remonté, il retrouve ses
    /// cœurs et n'est plus suivi.
    #[test]
    fn les_fils_secondaires_suivent_leur_priorite() {
        let (temoin, finir, fil) = dormeur();
        let tid = temoin.tid;
        // SAFETY: notre poignée, avec le droit de lecture.
        let masque = || unsafe { super::masque(temoin.poignee) };
        let avant = masque();
        let un = avant & avant.wrapping_neg();
        let mut d = FilsDuJeu::neufs(Essai::Divers, |rang| rang < 0, Geste::Economes);
        suivre_un(&mut d, true, un, &[]);
        assert_eq!((masque(), d.fils.len()), (avant, 0));
        suivre_un(&mut d, true, un, &[(tid, -1), (tid, -2)]);
        assert_eq!((masque(), d.fils.len()), (un, 1));
        suivre_un(&mut d, false, un, &[]);
        assert_eq!((masque(), d.fils.len()), (avant, 1));
        suivre_un(&mut d, true, un, &[]);
        assert_eq!(masque(), un);
        suivre_un(&mut d, true, un, &[(tid, 0)]);
        assert_eq!((masque(), d.fils.len()), (avant, 0));
        // Descendu puis remonté entre deux regards : jamais déplacé.
        suivre_un(&mut d, true, un, &[(tid, -1), (tid, 1)]);
        assert_eq!((masque(), d.fils.len()), (avant, 0));
        // Fini, il est oublié au prochain changement ; son numéro peut servir à un autre.
        suivre_un(&mut d, true, un, &[(tid, -1)]);
        assert_eq!(d.fils.len(), 1);
        drop(finir);
        fil.join().unwrap();
        assert!(!temoin.vit());
        suivre_un(&mut d, true, un, &[(u32::MAX, -1)]);
        assert_eq!(d.fils.len(), 0);
    }

    /// Un ouvrier garde ses cœurs et reçoit les économes en plus ; il les perd quand le réglage
    /// s'éteint.
    #[test]
    fn les_ouvriers_gardent_leurs_coeurs() {
        let (mut temoin, finir, fil) = dormeur();
        // SAFETY: notre poignée, avec le droit de lecture.
        let tous = unsafe { masque(temoin.poignee) };
        let siens = tous & tous.wrapping_neg();
        temoin.placer(Some(siens));
        let economes = tous & !siens;
        let mut d = FilsDuJeu::neufs(Essai::Ouvriers, |rang| rang == THREAD_PRIORITY_HIGHEST, Geste::Partout);
        let vus = [(temoin.tid, THREAD_PRIORITY_HIGHEST), (temoin.tid, THREAD_PRIORITY_HIGHEST)];
        // SAFETY: notre poignée, avec le droit de lecture.
        let masque = || unsafe { super::masque(temoin.poignee) };
        suivre_un(&mut d, false, economes, &vus);
        assert_eq!((masque(), d.fils.len()), (siens, 1));
        suivre_un(&mut d, true, economes, &[]);
        assert_eq!(masque(), tous);
        // Il redit la même priorité : rien ne change, et ses cœurs à lui ne sont pas oubliés.
        suivre_un(&mut d, true, economes, &vus);
        assert_eq!(masque(), tous);
        suivre_un(&mut d, false, economes, &[]);
        assert_eq!(masque(), siens);
        suivre_un(&mut d, true, economes, &[]);
        drop(d);
        assert_eq!(masque(), siens, "rendu aussi quand plus personne ne le suit");
        drop(finir);
        fil.join().unwrap();
    }

    /// Un ouvrier que le jeu met en priorité basse passe d'un réglage à l'autre : quand celui-ci
    /// s'éteint, il a les cœurs que le jeu lui avait donnés, pas ceux que le premier lui prêtait.
    #[test]
    fn un_fil_change_de_reglage() {
        let (mut temoin, finir, fil) = dormeur();
        // SAFETY: notre poignée, avec le droit de lecture.
        let tous = unsafe { masque(temoin.poignee) };
        let siens = tous & tous.wrapping_neg();
        temoin.placer(Some(siens));
        let (tid, economes) = (temoin.tid, tous & !siens);
        // SAFETY: notre poignée, avec le droit de lecture.
        let masque = || unsafe { super::masque(temoin.poignee) };
        let mut divers = FilsDuJeu::neufs(Essai::Divers, |rang| rang < 0, Geste::Economes);
        let mut ouvriers = FilsDuJeu::neufs(Essai::Ouvriers, |rang| rang == THREAD_PRIORITY_HIGHEST, Geste::Partout);
        for (rangs, veut, places) in [
            (vec![(tid, sans_plafond(2))], true, tous),
            (vec![(tid, sans_plafond(-1))], true, economes),
            (vec![], false, siens),
            (vec![], true, economes),
            (vec![(tid, sans_plafond(2))], true, tous),
            (vec![(tid, sans_plafond(0))], true, siens),
        ] {
            let mut rangs = rangs;
            suivre(&mut [&mut divers, &mut ouvriers], &mut rangs, |_| veut, economes);
            assert_eq!(masque(), places, "{veut}");
            assert!(rangs.is_empty());
        }
        drop(finir);
        fil.join().unwrap();
    }

    /// Le fil de rendu monte et redescend au rang que le jeu lui a donné, même si le jeu le
    /// change entre-temps.
    #[test]
    fn le_fil_de_rendu_retrouve_son_rang() {
        let (temoin, finir, fil) = dormeur();
        let tid = temoin.tid;
        // SAFETY: notre poignée, avec le droit de lecture.
        let rang = || unsafe { GetThreadPriority(temoin.poignee) };
        let mut d =
            FilsDuJeu::neufs(Essai::Rendu, |rang| rang == THREAD_PRIORITY_ABOVE_NORMAL, Geste::Rang(THREAD_PRIORITY_HIGHEST));
        temoin.ranger(1);
        suivre_un(&mut d, true, 0, &[(tid, 1)]);
        assert_eq!((rang(), d.fils.len()), (2, 1));
        suivre_un(&mut d, false, 0, &[]);
        assert_eq!(rang(), 1);
        suivre_un(&mut d, true, 0, &[]);
        // Le jeu lui redonne le même rang : le réglage reprend.
        temoin.ranger(1);
        suivre_un(&mut d, true, 0, &[(tid, 1)]);
        assert_eq!(rang(), 2);
        // Le jeu le descend en plusieurs fois entre deux passages : il a ce que le jeu a donné en
        // dernier, et n'est plus suivi.
        temoin.ranger(-2);
        suivre_un(&mut d, true, 0, &[(tid, 1), (tid, 0), (tid, -2)]);
        assert_eq!((rang(), d.fils.len()), (-2, 0));
        suivre_un(&mut d, false, 0, &[]);
        assert_eq!(rang(), -2);
        // Un petit processeur a un plafond : il n'est jamais dépassé, et un ouvrier que le plafond a
        // ramené au rang du rendu reste un ouvrier.
        temoin.ranger(1);
        let plafonne = |demande| (tid, Rang { demande, donne: 1, plafond: 1 });
        suivre(&mut [&mut d], &mut vec![plafonne(1)], |_| true, 0);
        assert_eq!((rang(), d.fils.len()), (1, 1));
        suivre(&mut [&mut d], &mut vec![plafonne(2)], |_| true, 0);
        assert_eq!((rang(), d.fils.len()), (1, 0));
        drop(finir);
        fil.join().unwrap();
    }

    /// Sans demande, rien n'est prévu ni allumé.
    #[test]
    fn sans_demande_tout_est_coupe() {
        image(1, 1_000, true);
        // Un essai voisin peut en forcer un pendant celui-ci : lus après, ceux-là sont tous notés.
        let allumes = ALLUMES.load(SeqCst);
        assert_eq!((PREVUS.load(Relaxed), allumes & !FORCES.load(SeqCst)), (0, 0));
        assert!(!prevu(Essai::Renforts));
        assert!(!suit_les_rangs());
        assert_eq!(rang_du_jeu(sans_plafond(-1), || 5, || panic!("personne ne veut savoir quel fil c'est")), 5);
        assert!(RANGS.lock().unwrap().is_empty(), "rien n'est retenu quand rien n'est demandé");
        assert_eq!((NOMS[Essai::Listes as usize], NOMS[Essai::Coeur as usize]), ("listes", "coeur"));
        assert_eq!((NOMS[Essai::Ouvriers as usize], NOMS[Essai::Rendu as usize]), ("ouvriers", "rendu"));
        assert_eq!((NOMS[Essai::Presente as usize], NOMS[Essai::Copie as usize]), ("presente", "copie"));
        assert_eq!((NOMS[Essai::Passe as usize], NOMS[Essai::Ordre as usize]), ("passe", "ordre"));
        assert_eq!((NOMS[Essai::Objets as usize], NOMS[Essai::Textures as usize]), ("objets", "textures"));
        assert_eq!(NOMS[Essai::Renforts as usize], "renforts");
    }
}
