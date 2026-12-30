//! HNH, 29 déc. 2026 : les tableaux d'instances du lancer de rayons, montés vers la carte pour la seule part que le jeu
//! vient d'écrire (`LARP_HNH_INSTANCES_JUSTES=1`, coupé par défaut ; `=compte` : compter, sans rien changer ; `memoire`
//! dans `LARP_HNH_ESSAIS` : en alternance).
//!
//! À chaque image, le jeu refait une quarantaine de structures du haut. Pour chacune (`+0x75480` de son programme), il
//! ouvre un tampon taillé pour le pire cas, 0,6 Mo en moyenne, y écrit ses instances à la suite depuis le début, 64 octets
//! chacune, le referme, puis demande aussitôt, du même fil, la taille de la structure : cette question dit où est le tampon
//! et combien d'instances viennent d'y entrer. À la fermeture, la couche recopiait le tampon ENTIER
//! ([`super::taken_written`]) : 22 à 24 Mo par image, presque tous de vieux octets que plus rien ne lit, sur le fil du jeu
//! qui prépare le lancer de rayons et sous le verrou que l'envoi attend, puis une seconde fois par la file de copie.
//!
//! Ici, la fermeture d'un tampon déjà reconnu attend la question, et seules les instances comptées montent.
//!
//! La carte lit les mêmes octets : la construction ne lit que les instances comptées, et les shaders du jeu que les numéros
//! d'instance qu'une structure leur rend. Au-delà, la copie garde ce qu'elle avait. Sur la console aussi, ces octets sont
//! les restes d'une image d'avant.
//!
//! Au premier doute, le tampon monte en entier, tel que le jeu l'a refermé. Un tampon refermé est donc monté avant que quoi
//! que ce soit le lise ou le change :
//! - à la fermeture même, tant qu'aucune question n'a parlé de lui (la première le fait reconnaître) ;
//! - si un envoi à la carte passe avant la question ([`avant_l_envoi`]) ;
//! - si le jeu le rouvre pour y écrire ([`avant_d_ecrire`]), ou le rend ([`avant_de_rendre`]) ;
//! - si une construction lit un tampon qui attend encore, ou plus d'instances qu'il n'en est monté ([`lues`]).
//!
//! Et un doute fait oublier le tampon : ses fermetures d'après montent en entier, comme avant, jusqu'à une nouvelle question.
//! Chacun de ces cas est compté dans `play.log` ([`ligne`]).

use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use super::{Shadow, Upload, buffers, owned_upload_part};
use crate::hnh_essais::{Essai, allume};

/// Les octets d'une instance.
const INSTANCE: u64 = 64;
/// [`Tableau::montes`] : le tampon entier.
const TOUT: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Coupe,
    Compte,
    Juste,
}

fn lire(v: Option<&str>) -> Mode {
    match v.map(str::trim) {
        Some("1" | "on" | "true") => Mode::Juste,
        Some("compte") => Mode::Compte,
        _ => Mode::Coupe,
    }
}

fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    let demande = *MODE.get_or_init(|| {
        let mode = lire(std::env::var("LARP_HNH_INSTANCES_JUSTES").ok().as_deref());
        if mode != Mode::Coupe {
            tracing::info!("tableaux d'instances du lancer de rayons (HNH, LARP_HNH_INSTANCES_JUSTES) : {mode:?}");
        }
        mode
    });
    if allume(Essai::Memoire) { Mode::Juste } else { demande }
}

/// Ce que la copie d'un tampon pris sait des instances qu'on y lit.
pub(super) struct Tableau {
    /// Le jeu a demandé la taille d'une structure du haut sur ce tampon, et rien n'en a fait douter depuis.
    connu: AtomicBool,
    /// Ses fermetures qui ont attendu une question.
    fermetures: AtomicU32,
    /// Les octets montés depuis la dernière, à partir du début.
    montes: AtomicU64,
}

impl Tableau {
    pub(super) fn neuf() -> Tableau {
        Tableau { connu: AtomicBool::new(false), fermetures: AtomicU32::new(0), montes: AtomicU64::new(TOUT) }
    }
}

/// Ce que ce module demande d'une copie (les essais en ont une sans carte).
trait Tampon: Clone {
    fn debut(&self) -> u64;
    fn octets(&self) -> u64;
    fn tableau(&self) -> &Tableau;
    fn est(&self, autre: &Self) -> bool;
    /// Monte ses octets de `de` à `a`, tels que le jeu les a maintenant.
    fn envoyer(&self, de: u64, a: u64);
}

impl Tampon for Arc<Shadow> {
    fn debut(&self) -> u64 {
        self.start
    }

    fn octets(&self) -> u64 {
        self.len
    }

    fn tableau(&self) -> &Tableau {
        &self.instances
    }

    fn est(&self, autre: &Self) -> bool {
        Arc::ptr_eq(self, autre)
    }

    fn envoyer(&self, de: u64, a: u64) {
        owned_upload_part(self, Upload::Written, de, a - de);
    }
}

// Ce que compte une [`File`] des tampons reconnus, à part pour ceux qui montent entiers ([`Mode::Compte`]) et ceux dont la
// part écrite monte seule ([`Mode::Juste`]) : combien refermés ; leur place ; les instances que le jeu y a écrites, en
// octets ; les octets montés ; et les ns de tout cela sur le fil du jeu.
const FERMES: usize = 0;
const PLACE: usize = 1;
const ECRITS: usize = 2;
const MONTES: usize = 3;
const NS: usize = 4;
const COMPTES: usize = 5;
// Les montés en entier au premier doute, par raison ; puis les tampons reconnus.
const ENVOI: usize = 0;
const CONSTRUCTION: usize = 1;
const ROUVERT: usize = 2;
const RENDU: usize = 3;
const RECONNU: usize = 4;
const DOUTES: usize = 5;

/// Les tampons refermés dont la question n'est pas encore venue : un ou aucun, presque toujours. Un tampon n'en sort qu'une
/// fois monté : qui ne l'y trouve plus a ses octets devant lui.
struct File<T> {
    /// Un tampon y a déjà attendu : jusque-là, aucune construction ne demande rien ici.
    servie: AtomicBool,
    /// Combien : sans aucun, personne ne prend le verrou.
    combien: AtomicUsize,
    /// Pris avant celui des montées en attente ([`super::OWNED_SENDS`]), jamais après.
    attente: Mutex<Vec<T>>,
    /// Entiers, puis justes.
    comptes: [[AtomicU64; COMPTES]; 2],
    doutes: [AtomicU64; DOUTES],
}

static FILE: File<Arc<Shadow>> = File::neuve();

impl<T: Tampon> File<T> {
    const fn neuve() -> Self {
        File {
            servie: AtomicBool::new(false),
            combien: AtomicUsize::new(0),
            attente: Mutex::new(Vec::new()),
            comptes: [const { [const { AtomicU64::new(0) }; COMPTES] }; 2],
            doutes: [const { AtomicU64::new(0) }; DOUTES],
        }
    }

    fn verrou(&self) -> MutexGuard<'_, Vec<T>> {
        self.attente.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn compter(&self, mode: Mode, quoi: usize, combien: u64) {
        self.comptes[usize::from(mode == Mode::Juste)][quoi].fetch_add(combien, Relaxed);
    }

    /// Monte `t` de `de` à `a` ; ce qui est avant l'est déjà.
    fn monter(&self, mode: Mode, t: &T, de: u64, a: u64) {
        if de < a {
            t.envoyer(de, a);
            self.compter(mode, MONTES, a - de);
        }
        t.tableau().montes.store(if a < t.octets() { a } else { TOUT }, Relaxed);
    }

    fn douter(&self, t: &T, doute: usize) {
        self.doutes[doute].fetch_add(1, Relaxed);
        t.tableau().connu.store(false, Relaxed);
    }

    /// Ceux de `quels` qui attendent montent en entier. Le verrou est tenu jusqu'au bout : un autre fil qui ne les trouve
    /// plus les sait montés. S'il y en avait.
    fn entiers(&self, doute: usize, quels: impl Fn(&T) -> bool) -> bool {
        if self.combien.load(Acquire) == 0 {
            return false;
        }
        let mut attente = self.verrou();
        let avant = attente.len();
        attente.retain(|t| {
            let monte = quels(t);
            if monte {
                self.douter(t, doute);
                self.monter(Mode::Juste, t, 0, t.octets());
            }
            !monte
        });
        self.combien.store(attente.len(), Release);
        attente.len() != avant
    }

    /// Le jeu referme `t`. Faux : à l'appelant de monter ses octets, comme avant.
    fn fermer(&self, mode: Mode, t: &T) -> bool {
        if !t.tableau().connu.load(Relaxed) {
            return false;
        }
        if mode == Mode::Coupe {
            // (Allumé plus tôt dans la partie.)
            t.tableau().montes.store(TOUT, Relaxed);
            return false;
        }
        let debut = Instant::now();
        self.compter(mode, FERMES, 1);
        self.compter(mode, PLACE, t.octets());
        if mode == Mode::Compte {
            self.monter(mode, t, 0, t.octets());
        } else {
            let mut attente = self.verrou();
            self.servie.store(true, Relaxed);
            t.tableau().fermetures.fetch_add(1, Relaxed);
            if !attente.iter().any(|a| a.est(t)) {
                attente.push(t.clone());
                self.combien.store(attente.len(), Release);
            }
        }
        self.compter(mode, NS, debut.elapsed().as_nanos() as u64);
        true
    }

    /// Le jeu demande la taille d'une structure du haut sur les `combien` instances à `at`, écrites depuis la fermeture.
    fn question(&self, mode: Mode, at: u64, combien: u32, pris: impl FnOnce() -> Option<T>) {
        // (Le réglage peut s'éteindre entre une fermeture et sa question.)
        let attendent = self.combien.load(Acquire) != 0;
        if at == 0 || mode == Mode::Coupe && !attendent {
            return;
        }
        let debut = Instant::now();
        let octets = u64::from(combien) * INSTANCE;
        let trouve = attendent
            .then(|| self.verrou().iter().find(|t| t.debut() == at).map(|t| (t.clone(), t.tableau().fermetures.load(Relaxed))))
            .flatten();
        if let Some((t, fermetures)) = trouve {
            let octets = octets.min(t.octets());
            self.compter(Mode::Juste, ECRITS, octets);
            // Sans le verrou : la mémoire d'envoi peut être à faire, et un envoi à la carte attendrait. Il monterait le
            // tampon aussi, en entier.
            self.monter(Mode::Juste, &t, 0, octets);
            let mut attente = self.verrou();
            if t.tableau().fermetures.load(Relaxed) == fermetures {
                attente.retain(|a| !a.est(&t));
                self.combien.store(attente.len(), Release);
            }
            drop(attente);
            self.compter(Mode::Juste, NS, debut.elapsed().as_nanos() as u64);
        } else if let Some(t) = pris() {
            if !t.tableau().connu.swap(true, Relaxed) {
                self.doutes[RECONNU].fetch_add(1, Relaxed);
            } else if mode == Mode::Compte {
                self.compter(mode, ECRITS, octets.min(t.octets()));
            }
        }
    }

    /// Le jeu construit une structure du haut sur les `octets` octets d'instances à `at`, dans `copie` : ce qui n'en serait
    /// pas monté monte ici.
    fn lues(&self, at: u64, octets: u64, copie: impl FnOnce() -> Option<T>) {
        if octets == 0 || !self.servie.load(Relaxed) {
            return;
        }
        let Some(t) = copie() else { return };
        if self.entiers(CONSTRUCTION, |a| a.est(&t)) {
            return;
        }
        let besoin = at.saturating_sub(t.debut()).saturating_add(octets).min(t.octets());
        let montes = t.tableau().montes.load(Relaxed);
        if montes < besoin {
            // La suite seule : la carte a pu retoucher ce qui était monté.
            self.douter(&t, CONSTRUCTION);
            self.monter(Mode::Juste, &t, montes, t.octets());
        }
    }

    fn avant_l_envoi(&self) {
        self.entiers(ENVOI, |_| true);
    }

    fn avant_d_ecrire(&self, de: u64, octets: u64) {
        self.entiers(ROUVERT, |t| t.debut() < de.saturating_add(octets) && de < t.debut().saturating_add(t.octets()));
    }

    fn avant_de_rendre(&self, debut: u64) {
        self.entiers(RENDU, |t| t.debut() == debut);
    }
}

/// [`super::taken_written`], la copie faite : vrai si ses octets sont montés ou monteront d'ici.
pub(super) fn fermer(copie: &Arc<Shadow>) -> bool {
    FILE.fermer(mode(), copie)
}

/// `crate::rt::prebuild` : la question.
pub(crate) fn question(at: u64, combien: u32) {
    FILE.question(mode(), at, combien, || {
        let copie = buffers().range((at, 0)..=(at, usize::MAX)).map(|(_, e)| e).find(|e| e.taken)?.shadow.clone()?;
        (copie.taken && copie.readback.is_none()).then_some(copie)
    });
}

/// `crate::rt::built`, sur le fil du jeu : la construction, qui lira la copie que [`super::find`] donne.
pub(crate) fn lues(at: u64, combien: u32) {
    let octets = u64::from(combien) * INSTANCE;
    FILE.lues(at, octets, || super::find(at, octets).filter(|c| c.taken && c.readback.is_none()));
}

/// [`super::owned_sends_waiting`] : un envoi à la carte va prendre les montées en attente.
pub(super) fn avant_l_envoi() {
    FILE.avant_l_envoi();
}

/// `crate::wcheap::locked` : le jeu va pouvoir écrire ces octets.
pub(crate) fn avant_d_ecrire(de: usize, octets: usize) {
    FILE.avant_d_ecrire(de as u64, octets as u64);
}

/// [`super::let_go_taken`] : le jeu rend le tampon pris à `debut`.
pub(super) fn avant_de_rendre(debut: u64) {
    FILE.avant_de_rendre(debut);
}

/// La ligne de `play.log`, par tampon refermé : une partie qui alterne montre les deux façons côte à côte. À lire : « écrits »
/// loin sous « place » dit ce que la couche recopiait pour rien, et les µs ce que le fil du jeu y gagne. Les doutes doivent
/// rester à zéro ou presque ; un tampon est reconnu une fois, et une fois de plus après un doute.
pub(super) fn ligne(images: f64) {
    let comptes = FILE.comptes.each_ref().map(|c| c.each_ref().map(|n| n.swap(0, Relaxed)));
    let d = FILE.doutes.each_ref().map(|n| n.swap(0, Relaxed));
    let refermes = comptes[0][FERMES] + comptes[1][FERMES];
    if refermes == 0 && d.iter().all(|&n| n == 0) {
        return;
    }
    let [entiers, justes] = comptes.map(|c| {
        let par = |i: usize| c[i] as f64 / 1e3 / c[FERMES].max(1) as f64;
        format!(
            "{} de {:.1} Ko, {:.1} écrits par le jeu, {:.1} montés, {:.2} µs de son fil",
            c[FERMES],
            par(PLACE),
            par(ECRITS),
            par(MONTES),
            par(NS),
        )
    });
    tracing::info!(
        "tableaux d'instances du lancer de rayons (HNH, LARP_HNH_INSTANCES_JUSTES) : {:.1} refermés par image ; montés \
         entiers : {entiers} ; la part écrite seule : {justes} ; montés en entier au premier doute : {} avant un envoi, {} \
         avant une construction, {} rouverts, {} rendus ; {} reconnus",
        refermes as f64 / images,
        d[ENVOI],
        d[CONSTRUCTION],
        d[ROUVERT],
        d[RENDU],
        d[RECONNU],
    );
}

/// Pour les essais sur la vraie carte : ce que la file a compté quand la part écrite monte seule, et ses doutes ; puis à
/// zéro.
#[cfg(test)]
pub(crate) fn vider_les_comptes() -> [Vec<u64>; 2] {
    let vider = |c: &[AtomicU64]| c.iter().map(|n| n.swap(0, Relaxed)).collect();
    [vider(&FILE.comptes[1]), vider(&FILE.doutes)]
}

#[cfg(test)]
mod tests;
