//! HNH build (29 Dec. 2026), `LARP_HNH_SOURIS_MENUS=1`: the mouse in the
//! title's menus. Absent, nothing here runs and the menus' mouse is as it was
//! (`menumouse`, and `mouselook`'s hook on the screens being pushed).
//!
//! What was wrong (read in the title's code, b99f876b). The hover hook sits on
//! the routine that gives a screen its focus as it is pushed
//! (`0x1422bf310`, from `0x14583fe00` only): it does not run while a menu is
//! used. And it asks "can this be focused" (`0x14232f250`, `0x142a295f0`) of
//! the focus node, where the title asks it of the node's widget: a node just
//! pushed answers no. So the arrow selected nothing, and a click pressed A on
//! whatever the keys had selected.
//!
//! Here: once per interface frame each view's update (`0x14530d380`) is met as
//! it starts. The title comes there two ways, and both are met (30 Dec. 2026).
//! With no world, one thread goes through the views (`0x142a81192`). In the
//! world each view is a job of its workers, several at once and in another
//! order every frame (`0x142a810f4`). Only the first was met until then: the
//! loading screens, and nothing of the pause menu or of a shop.
//!
//! When the arrow moved, or a click waits, the focus trees of the
//! view's screens are walked: nodes to their children, a last node to its
//! items by the title's own visitor (`[vt+0x330]`), each one judged by the
//! title (`0x140c80b90`) and placed by it (`0x14108abf0`). The smallest item
//! under the arrow is selected as the d-pad would: in the same list, its three
//! writes (`0x1423303f0`); in another, "the item nearest to this point"
//! (`0x14232ed00`, `0x142a28130`), given the item's own centre.
//!
//! A click waits for that answer and presses A only on the item under the
//! arrow: every view is asked, the newest screen with an item there selects
//! it, and the selection stays put until the title has read A. Nothing is
//! pressed with items on the screen but none there, on one the title refuses,
//! under a window of the title's that came without any ("A: yes, B: no"), after
//! a stall of over [`ABANDON`]. Elsewhere, where nothing is known to select, A
//! goes as before: no view met (the net, [`repond`]), or no item on any screen.
//! The mouse is never worse there than without the switch.
//!
//! The log is the point: one line as each menu closes, its pages each with
//! their counts, one per click; and with `LARP_HNH_MENU_RELEVE=<folder>` a file
//! per page with its widgets, taken a few at a time and written by a thread of
//! its own.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use larp_loader::callhook::{self, Regs};

use super::menumouse::{self, UiMode};

/// The net (30 Dec. 2026, see [`repond`]). With no view of the title's met for
/// this long on the menu now open, or none since it opened, these hooks see
/// nothing there and a click is A as before.
const FILET_MS: u64 = 300;
/// The title has read its pad this often meanwhile. Fewer, and it is the game
/// that stalls: no A would be read, and the click waits for the views.
const FILET_LECTURES: u32 = 3;
/// Where the views are met, a stall of the game included: the interface's
/// answer or nothing, the click dropped after this long.
const ABANDON: Duration = Duration::from_millis(1000);
/// An A the title does not read is let go after this long: more than the
/// second a short press is kept for its next read (`taps`).
const NON_LU: Duration = Duration::from_millis(2000);
/// Once A is read, the selection stays this many frames more: the title acts
/// on A in its own update.
const TOURS_TENUS: u32 = 3;
/// With a window of the title's open, only the screens that came with it, give
/// or take this, are under the arrow.
const MODALE_MS: u64 = 500;
/// A validated click presses A this long at least (as `menumouse`'s pulse).
const APPUI: Duration = Duration::from_millis(80);
/// The arrow must have moved this far (of the window) to select again, so a
/// mouse that shivers does not take the selection back from the keys.
const TREMBLEMENT: f32 = 0.0015;
/// A focus tree's depth, a node's children, a list's items, at most.
const PROFONDEUR: usize = 8;
const ENFANTS: usize = 256;
const CASES: usize = 512;
/// The widgets under a click on nothing are looked for this long a frame.
const FOUILLE_US: u64 = 1_500;
/// In the world the views are updated several at once: one waits this long for
/// the one before it here, then goes on without. Never longer: it is a worker
/// of the title's, and what the other runs under our lock is the title's code.
const PARTAGE: Duration = Duration::from_micros(1_500);
/// A manager whose view was not met of late is looked at again this often.
const SOMMET_MS: u64 = 100;
/// A menu with nothing known this long after it opened is surveyed all the
/// same: so many views of each kind of menu, and in all.
const SANS_PAGE_MS: u64 = 1_000;
const SANS_PAGE_PAR_MENU: usize = 8;
const RELEVES_SANS_PAGE: usize = 24;
/// The log's lines for clicks, a run of the title.
const LIGNES_DE_CLIC: u32 = 300;
/// The survey: files a run, widgets a file, widgets looked at and kept a frame.
const RELEVES: usize = 20;
const RANGS: usize = 2_000;
const REGARDES_PAR_IMAGE: usize = 600;
const GARDES_PAR_IMAGE: usize = 150;
/// A menu's page is looked at this often with the arrow still: what the log
/// and the survey say of it. The survey waits for two looks alike.
const REGARD_MS: u64 = 500;
/// A menu open this long says where it is at (the game may end in a menu).
const POINT: Duration = Duration::from_secs(60);
/// The lines for menus, and for items the title refused, a run.
const LIGNES_DE_MENU: u32 = 300;
const LIGNES_DE_REFUS: u32 = 40;

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The lock if it is free: the poll holds the pad's state, and the interface's
/// thread runs the title's code under this one. Neither waits for the other.
fn essayer<T>(m: &'static Mutex<T>) -> Option<MutexGuard<'static, T>> {
    match m.try_lock() {
        Ok(g) => Some(g),
        Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// [`essayer`], for [`PARTAGE`] at most.
fn attendre<T>(m: &'static Mutex<T>) -> Option<MutexGuard<'static, T>> {
    let debut = Instant::now();
    loop {
        let pris = essayer(m);
        if pris.is_some() || debut.elapsed() >= PARTAGE {
            return pris;
        }
        std::thread::yield_now();
    }
}

fn depuis_le_debut_ms() -> u64 {
    static DEBUT: OnceLock<Instant> = OnceLock::new();
    DEBUT.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// The switch, read once.
pub(crate) fn actif() -> bool {
    static ACTIF: OnceLock<bool> = OnceLock::new();
    *ACTIF.get_or_init(|| {
        let on = std::env::var("LARP_HNH_SOURIS_MENUS").is_ok_and(|v| v.trim() == "1");
        if !on && std::env::var_os("LARP_HNH_MENU_RELEVE").is_some() {
            tracing::warn!("menu mouse (HNH, LARP_HNH_MENU_RELEVE): no survey without LARP_HNH_SOURIS_MENUS=1");
        }
        on
    })
}

/// Every hook is in: the clicks wait for the interface, and `mouselook`'s hook
/// on a pushed screen leaves the selection to this module.
static EN_PLACE: AtomicBool = AtomicBool::new(false);

pub(crate) fn en_place() -> bool {
    EN_PLACE.load(Relaxed)
}

/// Where the survey goes, if asked.
fn dossier_du_releve() -> Option<&'static PathBuf> {
    static DOSSIER: OnceLock<Option<PathBuf>> = OnceLock::new();
    DOSSIER
        .get_or_init(|| {
            let d = std::env::var("LARP_HNH_MENU_RELEVE").ok()?;
            let d = d.trim();
            (!d.is_empty() && d != "0").then(|| PathBuf::from(d))
        })
        .as_ref()
}

// ---- What is counted, from three threads, for the line at a menu's end ----

#[derive(Clone, Copy)]
#[repr(usize)]
enum N {
    Mouvements,
    Choisies,
    DejaChoisies,
    Refusees,
    SansCase,
    HorsDuCadre,
    Muettes,
    Onglets,
    Clics,
    Valides,
    ClicsOnglet,
    Vides,
    SansChoix,
    ClicsRefuses,
    Fermes,
    SansReponse,
    Abandonnes,
    Ignores,
    Droits,
    Crans,
    /// Views met, by the routine that came to them, and those passed over.
    EnLigne,
    EnTravaux,
    Manquees,
    Images,
    TravailUs,
    PireUs,
    Fin,
}

static COMPTES: [AtomicU32; N::Fin as usize] = [const { AtomicU32::new(0) }; N::Fin as usize];

fn compter(n: N, de: u32) {
    COMPTES[n as usize].fetch_add(de, Relaxed);
}

fn compte(n: N) -> u32 {
    COMPTES[n as usize].load(Relaxed)
}

/// What the window's thread saw on a menu (nothing while the switch is off).
pub(super) fn mouvement() {
    if actif() {
        compter(N::Mouvements, 1);
    }
}

pub(super) fn clic_droit() {
    if actif() {
        compter(N::Droits, 1);
    }
}

pub(super) fn crans(n: i32) {
    if actif() {
        compter(N::Crans, n.unsigned_abs());
    }
}

/// A click that goes its old way: on the map, or without the hooks.
pub(super) fn clic_comme_avant() {
    if actif() {
        compter(N::Clics, 1);
    }
}

// ---- A click's question and its answer ----

#[derive(Clone, Copy, Debug)]
enum Clic {
    Rien,
    /// The interface is asked what is under `place`.
    Attend { id: u32, depuis: Instant, place: [f32; 2] },
    /// A is pressed; `lu`, the title has read it down.
    Appuie { depuis: Instant, lu: bool },
}

/// What became of a click at a poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Issue {
    Suite,
    /// No view is met any more: A, as before.
    CommeAvant,
    /// The interface did not answer: nothing.
    Abandonne,
    /// The title did not read A: let go.
    NonLu,
}

struct Demande {
    clic: Clic,
    id: u32,
}

static DEMANDE: Mutex<Demande> = Mutex::new(Demande { clic: Clic::Rien, id: 0 });
/// The waiting click's number, 0 for none: what each view's update reads first.
static CLIC_ATTENDU: AtomicU32 = AtomicU32::new(0);
/// The click's A is down in the pad.
static APPUYE: AtomicBool = AtomicBool::new(false);
/// When a view's update was last met on the menu now open (as
/// [`depuis_le_debut_ms`]), 0 for never since it opened.
static VUE_MS: AtomicU64 = AtomicU64::new(0);
/// How often the title has read its pad since.
static LECTURES: AtomicU32 = AtomicU32::new(0);
/// The selection is where A was pressed: [`LIBRE`], [`A_LIRE`] until the title
/// reads that A, then [`LU`] until its interface has had [`TOURS_TENUS`].
static TENUE: AtomicU32 = AtomicU32::new(LIBRE);
const LIBRE: u32 = 0;
const A_LIRE: u32 = 1;
const LU: u32 = 2;

/// Each view's update says so, on a menu.
fn vue_rencontree() {
    LECTURES.store(0, Relaxed);
    VUE_MS.store(depuis_le_debut_ms(), Release);
}

/// Whether the title's interface answers on the menu now open. It did not on
/// the player's pause menu of 30 Dec.: views met on the loading screens, then
/// none in the world, and each of his 47 clicks waited a second for nothing.
fn repond() -> bool {
    let ms = VUE_MS.load(Acquire);
    ms != 0 && (depuis_le_debut_ms().saturating_sub(ms) < FILET_MS || LECTURES.load(Relaxed) < FILET_LECTURES)
}

impl Demande {
    /// The new click's number. `None` while the A of the one before is not
    /// read: it is still for the item it was pressed on.
    fn demander(&mut self, place: [f32; 2], maintenant: Instant) -> Option<u32> {
        if matches!(self.clic, Clic::Appuie { lu: false, .. }) {
            return None;
        }
        self.id = self.id.wrapping_add(1).max(1);
        self.clic = Clic::Attend { id: self.id, depuis: maintenant, place };
        Some(self.id)
    }

    /// The interface's answer to click `id`: press A or not. `false` if that
    /// click no longer waits.
    fn repondre(&mut self, id: u32, appuyer: bool, maintenant: Instant) -> bool {
        match self.clic {
            Clic::Attend { id: attendu, .. } if attendu == id => {
                self.clic = if appuyer { Clic::Appuie { depuis: maintenant, lu: false } } else { Clic::Rien };
                true
            }
            _ => false,
        }
    }

    /// The title has read A down.
    fn lire(&mut self) {
        if let Clic::Appuie { lu, .. } = &mut self.clic {
            *lu = true;
        }
    }

    /// Whether A is pressed now, `tenu` the button still down and `vues` the
    /// title's views met ([`repond`]); and what became of the click.
    fn bouton_a(&mut self, tenu: bool, vues: bool, maintenant: Instant) -> (bool, Issue) {
        match self.clic {
            Clic::Rien => (false, Issue::Suite),
            Clic::Attend { depuis, .. } => {
                if !vues {
                    self.clic = Clic::Appuie { depuis: maintenant, lu: true };
                    (true, Issue::CommeAvant)
                } else if maintenant.duration_since(depuis) >= ABANDON {
                    self.clic = Clic::Rien;
                    (false, Issue::Abandonne)
                } else {
                    (false, Issue::Suite)
                }
            }
            Clic::Appuie { depuis, lu } => {
                let age = maintenant.duration_since(depuis);
                if age < APPUI || (lu && tenu) || (!lu && age < NON_LU) {
                    return (true, Issue::Suite);
                }
                self.clic = Clic::Rien;
                (false, if lu { Issue::Suite } else { Issue::NonLu })
            }
        }
    }
}

/// A left click on a menu. `true`: nothing is pressed until the interface
/// answers. `false`, the net: no view is met on this menu, and the caller
/// presses A as without the switch.
pub(super) fn demander(place: [f32; 2]) -> bool {
    compter(N::Clics, 1);
    if !repond() {
        lacher();
        compter(N::SansReponse, 1);
        ligne_de_clic(format_args!(
            "at {:.3},{:.3}, no view of the title's met on this menu{}: A pressed, as before",
            place[0],
            place[1],
            if VUE_MS.load(Relaxed) == 0 { "" } else { " any more" },
        ));
        return false;
    }
    let mut d = lock(&DEMANDE);
    if let Some(id) = d.demander(place, Instant::now()) {
        CLIC_ATTENDU.store(id, Release);
        return true;
    }
    drop(d);
    compter(N::Ignores, 1);
    ligne_de_clic(format_args!("the title has not read the A of the click before: nothing pressed"));
    true
}

/// The pad's A as the menu's click makes it, for the poll.
pub(super) fn bouton_a(tenu: bool) -> bool {
    let mut d = lock(&DEMANDE);
    let (a, issue) = d.bouton_a(tenu, repond(), Instant::now());
    APPUYE.store(a, Release);
    if issue == Issue::Suite {
        return a;
    }
    CLIC_ATTENDU.store(0, Release);
    TENUE.store(LIBRE, Release);
    drop(d);
    match issue {
        Issue::CommeAvant => {
            compter(N::SansReponse, 1);
            ligne_de_clic(format_args!(
                "no view of the title's met for {FILET_MS} ms while it waited: A pressed, as before"
            ));
        }
        Issue::Abandonne => {
            compter(N::Abandonnes, 1);
            ligne_de_clic(format_args!("no answer in {} ms: nothing pressed", ABANDON.as_millis()));
        }
        _ => ligne_de_clic(format_args!("the title did not read A in {} ms: let go", NON_LU.as_millis())),
    }
    a
}

/// The title has just read the pad, `boutons` down in it.
pub(super) fn lu(boutons: u32) {
    // The pad's own tests read an A as well, on their threads and at the same
    // time: only the test that holds the click answers for it.
    #[cfg(test)]
    if !tests::a_moi() {
        return;
    }
    LECTURES.fetch_add(1, Relaxed);
    if boutons & super::A != 0 && TENUE.load(Acquire) == A_LIRE && APPUYE.load(Acquire) {
        lock(&DEMANDE).lire();
        let _ = TENUE.compare_exchange(A_LIRE, LU, AcqRel, Relaxed);
    }
}

/// The mode changed, or the focus went: what waited or was pressed is not a
/// click in what comes next.
pub(super) fn oublier_le_clic() {
    if actif() {
        lacher();
    }
}

fn lacher() {
    lock(&DEMANDE).clic = Clic::Rien;
    CLIC_ATTENDU.store(0, Release);
    APPUYE.store(false, Release);
    TENUE.store(LIBRE, Release);
}

/// `false`: the click no longer waited, nothing comes of it.
fn repondre(id: u32, appuyer: bool) -> bool {
    let mut d = lock(&DEMANDE);
    if d.repondre(id, appuyer, Instant::now()) {
        CLIC_ATTENDU.store(0, Release);
        // From now, before the poll even presses it.
        TENUE.store(if appuyer { A_LIRE } else { LIBRE }, Release);
        return true;
    }
    false
}

fn clic_attendu() -> Option<(u32, [f32; 2])> {
    if CLIC_ATTENDU.load(Acquire) == 0 {
        return None;
    }
    match lock(&DEMANDE).clic {
        Clic::Attend { id, place, .. } => Some((id, place)),
        _ => None,
    }
}

fn ligne_de_clic(quoi: std::fmt::Arguments<'_>) {
    static LIGNES: AtomicU32 = AtomicU32::new(0);
    match LIGNES.fetch_add(1, Relaxed) {
        n if n < LIGNES_DE_CLIC => tracing::info!("menu mouse (HNH): click: {quoi}"),
        LIGNES_DE_CLIC => tracing::info!("menu mouse (HNH): {LIGNES_DE_CLIC} clicks told, the rest only counted"),
        _ => {}
    }
}

// ---- A menu from its opening to its end: the poll's thread ----

/// 0 the world, 1 a menu, 2 the map; what each view's update reads first.
static MODE: AtomicU32 = AtomicU32::new(0);

struct Session {
    mode: u32,
    ouverte: Instant,
    raisons: Vec<&'static str>,
    /// Its last line, or its opening.
    dite: Instant,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Each poll says what the mouse is for now; a menu's end writes its line.
pub(super) fn suivre(ui: UiMode) {
    if !actif() {
        return;
    }
    let mode = match ui {
        UiMode::None => 0,
        UiMode::Menu => 1,
        UiMode::Map => 2,
    };
    MODE.store(mode, Release);
    let mut session = lock(&SESSION);
    if session.as_ref().map_or(0, |s| s.mode) != mode {
        // Taken: the next poll, 8 ms from here.
        let Some(mut interface) = essayer(&INTERFACE) else { return };
        if let Some(finie) = session.take() {
            let pages = interface.fermer();
            interface.rien_de_connu(&finie);
            fermer(&finie, &pages);
        }
        if mode != 0 {
            for n in &COMPTES {
                n.store(0, Relaxed);
            }
            FLECHE_VUE.store(0, Relaxed);
            FLECHE_A_REVOIR.store(true, Release);
            VUE_MS.store(0, Release);
            interface.ouvrir();
            let maintenant = Instant::now();
            *session = Some(Session { mode, ouverte: maintenant, raisons: Vec::new(), dite: maintenant });
        }
    }
    if let Some(s) = session.as_mut() {
        if let Some(raison) = crate::mouselook::menu_or_paused()
            && !s.raisons.contains(&raison)
        {
            s.raisons.push(raison);
        }
        if s.dite.elapsed() >= POINT
            && let Some(interface) = essayer(&INTERFACE)
        {
            s.dite = Instant::now();
            let pages = interface.pages();
            ligne_de_menu(&ligne_de_session(s, "still open", s.ouverte.elapsed(), &pages));
        }
    }
}

fn fermer(s: &Session, pages: &str) {
    let duree = s.ouverte.elapsed();
    let touchee = compte(N::Mouvements) + compte(N::Clics) + compte(N::Droits) + compte(N::Crans) != 0;
    // A flicker between two screens is not a menu.
    if touchee || duree >= Duration::from_millis(300) {
        ligne_de_menu(&ligne_de_session(s, "closed", duree, pages));
    }
}

fn ligne_de_menu(ligne: &str) {
    static LIGNES: AtomicU32 = AtomicU32::new(0);
    match LIGNES.fetch_add(1, Relaxed) {
        n if n < LIGNES_DE_MENU => tracing::info!("menu mouse (HNH): {ligne}"),
        LIGNES_DE_MENU => tracing::info!("menu mouse (HNH): {LIGNES_DE_MENU} menus told, no more"),
        _ => {}
    }
}

fn ligne_de_session(s: &Session, quoi: &str, duree: Duration, pages: &str) -> String {
    let c = compte;
    let mut t = String::new();
    let _ = write!(
        t,
        "{} {quoi}: {}, {:.1} s, arrow {}, {} moves, {} right clicks, {} wheel notches",
        if s.mode == 2 { "map" } else { "menu" },
        if s.raisons.is_empty() { "no reason seen".to_owned() } else { s.raisons.join("+") },
        duree.as_secs_f32(),
        ["not looked at", "shown", "hidden"][FLECHE_VUE.load(Relaxed).min(2) as usize],
        c(N::Mouvements),
        c(N::Droits),
        c(N::Crans),
    );
    if s.mode == 2 {
        let _ = write!(t, ", {} clicks (A as the button comes up, as before)", c(N::Clics));
        return t;
    }
    let _ = write!(
        t,
        "; under the arrow: {} items selected, {} already so, {} refused by the title, {} times none, {} out of their \
         list's frame, {} in a list whose input is off, {} on a tab bar (left alone); {} clicks: {} pressed A on the item, \
         {} went to a tab; nothing pressed: {} on nothing, {} refused, {} under a window of the title's or with the \
         input off, {} dropped without an answer, {} while an A was unread; A as before: {} with no item known, {} with \
         no view met",
        c(N::Choisies),
        c(N::DejaChoisies),
        c(N::Refusees),
        c(N::SansCase),
        c(N::HorsDuCadre),
        c(N::Muettes),
        c(N::Onglets),
        c(N::Clics),
        c(N::Valides),
        c(N::ClicsOnglet),
        c(N::Vides),
        c(N::ClicsRefuses),
        c(N::Fermes),
        c(N::Abandonnes),
        c(N::Ignores),
        c(N::SansChoix),
        c(N::SansReponse),
    );
    let _ = write!(t, "; {pages}; {}", vues_rencontrees());
    t
}

/// Which of the title's two routines came to its views on this menu.
fn vues_rencontrees() -> String {
    let (en_ligne, en_travaux) = (compte(N::EnLigne), compte(N::EnTravaux));
    if en_ligne + en_travaux == 0 {
        return "NO VIEW MET, neither by the title's one thread nor by its workers: the arrow selects nothing, every click \
                is A as before"
            .to_owned();
    }
    format!(
        "views met: {en_ligne} by the title's one thread, {en_travaux} by its workers, {} passed over, {:.3} ms at worst, \
         {:.4} ms each",
        compte(N::Manquees),
        compte(N::PireUs) as f32 / 1000.0,
        compte(N::TravailUs) as f32 / 1000.0 / compte(N::Images).max(1) as f32,
    )
}

// ---- The arrow: shown as a menu opens, hidden back in the world ----

struct Fleche {
    menus: bool,
    depuis: Option<Instant>,
    postes: usize,
}

static FLECHE: Mutex<Fleche> = Mutex::new(Fleche { menus: false, depuis: None, postes: 0 });
/// What Windows said of the arrow a moment after the menu opened: 1 shown, 2
/// not.
static FLECHE_VUE: AtomicU32 = AtomicU32::new(0);
/// A menu opened, maybe from another (the map from the pause menu) or as the
/// window came back to the front: the arrow is asked for and looked at again.
static FLECHE_A_REVOIR: AtomicBool = AtomicBool::new(false);
/// The window is asked for its cursor again at these times after the change:
/// the look may take or leave the mouse a poll or two later than the menu.
const FLECHE_MS: [u64; 3] = [0, 120, 400];

impl Fleche {
    fn recommencer(&mut self, maintenant: Instant) {
        (self.depuis, self.postes) = (Some(maintenant), 0);
    }

    /// Which of the times to ask it is now, if one.
    fn due(&mut self, menus: bool, maintenant: Instant) -> Option<usize> {
        if self.menus != menus {
            *self = Fleche { menus, depuis: Some(maintenant), postes: 0 };
        }
        let depuis = self.depuis?;
        if maintenant.duration_since(depuis) < Duration::from_millis(FLECHE_MS[self.postes]) {
            return None;
        }
        self.postes += 1;
        if self.postes == FLECHE_MS.len() {
            self.depuis = None;
        }
        Some(self.postes - 1)
    }
}

/// Each poll, after the look took or left the mouse: Windows asks for a
/// window's cursor only as the mouse moves, so a menu opened under a still
/// mouse showed no arrow. The window is asked at once (`mnk::window_message`
/// answers: the arrow on a menu, none while the look holds the mouse).
pub(super) fn fleche(hwnd: *mut std::ffi::c_void, menus: bool) {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    if !actif() {
        return;
    }
    let fois = {
        let (mut f, maintenant) = (lock(&FLECHE), Instant::now());
        if FLECHE_A_REVOIR.swap(false, AcqRel) {
            f.recommencer(maintenant);
        }
        f.due(menus, maintenant)
    };
    let Some(fois) = fois else { return };
    // SAFETY: plain queries, then a cursor refresh posted to our own window in
    // front, only if the mouse is over its client area.
    unsafe {
        if menus && fois + 1 == FLECHE_MS.len() {
            // The times before were answered: is it there?
            let mut c: wm::CURSORINFO = std::mem::zeroed();
            c.cbSize = size_of::<wm::CURSORINFO>() as u32;
            if wm::GetCursorInfo(&mut c) != 0 {
                let vue = c.flags & wm::CURSOR_SHOWING != 0 && !c.hCursor.is_null();
                FLECHE_VUE.store(if vue { 1 } else { 2 }, Relaxed);
            }
        }
        let mut pid = 0;
        wm::GetWindowThreadProcessId(hwnd, &mut pid);
        let mut point = POINT::default();
        let mut rect = RECT::default();
        if hwnd.is_null()
            || pid != std::process::id()
            || wm::GetForegroundWindow() != hwnd
            || wm::GetCursorPos(&mut point) == 0
            || wm::WindowFromPoint(point) != hwnd
            || ScreenToClient(hwnd, &mut point) == 0
            || wm::GetClientRect(hwnd, &mut rect) == 0
            || !(0..rect.right).contains(&point.x)
            || !(0..rect.bottom).contains(&point.y)
        {
            return;
        }
        wm::PostMessageW(hwnd, wm::WM_SETCURSOR, hwnd as usize, wm::HTCLIENT as isize);
    }
}

// ---- The title's focus trees ----

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && at & 3 == 0
}

/// Bytes of the title's, read through the system, which refuses where a plain
/// read would fault: an object that is not what it looked like, or one another
/// thread takes down meanwhile. The walk then ends there.
fn lire<const O: usize>(at: u64) -> Option<[u8; O]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let (mut octets, mut lus) = ([0u8; O], 0usize);
    // SAFETY: our own process, into `octets`; the call checks where it reads.
    let fait =
        unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, octets.as_mut_ptr().cast(), O, &mut lus) };
    (fait != 0 && lus == O).then_some(octets)
}

/// 0 where it cannot be read, as for the next three.
unsafe fn u64_a(at: u64) -> u64 {
    lire(at).map_or(0, u64::from_le_bytes)
}

unsafe fn u32_a(at: u64) -> u32 {
    lire(at).map_or(0, u32::from_le_bytes)
}

unsafe fn u16_a(at: u64) -> u16 {
    lire(at).map_or(0, u16::from_le_bytes)
}

unsafe fn u8_a(at: u64) -> u8 {
    lire(at).map_or(0, u8::from_le_bytes)
}

/// What a widget visitor is called with: `[0]` the context, `[1]` the routine,
/// `[2]` and `[3]` the context's copy and end (the title's own, for 8 bytes).
#[repr(C)]
struct Foncteur {
    contexte: *const *mut Vec<u64>,
    appeler: unsafe extern "C" fn(*const *mut Vec<u64>, u64) -> u32,
    copier: u64,
    defaire: u64,
}

/// Notes each widget visited; 1 stops the visit.
unsafe extern "C" fn noter(contexte: *const *mut Vec<u64>, widget: u64) -> u32 {
    // SAFETY: the vector of `visiter`, alive for the visit. It has room: no
    // allocation, nothing that can unwind through the title.
    let liste = unsafe { &mut **contexte };
    if liste.len() >= CASES || liste.len() == liste.capacity() {
        return 1;
    }
    liste.push(widget);
    0
}

/// What differs between the title's two kinds of focus node (`controller`,
/// `manager`): where they keep things, and their routines.
#[derive(Clone, Copy)]
struct Genre {
    enfants: u64,
    nombre: u64,
    /// The path to what is selected: its address, then its length.
    chemin: u64,
    /// How many items a last node has.
    contenu: u64,
    a_du_contenu: unsafe extern "C" fn(u64) -> u8,
    enfant_courant: unsafe extern "C" fn(u64) -> u64,
    poser_id0: unsafe extern "C" fn(u64, i32),
    poser_id1: unsafe extern "C" fn(u64, i32),
    activer: unsafe extern "C" fn(u64, u8),
    plus_proche: unsafe extern "C" fn(u64, *const [f32; 2]) -> u8,
}

type PoseChemin = unsafe extern "C" fn(u64, u64, u64, i32, i32);
type LirePlace = unsafe extern "C" fn(u64, u64, *mut i32, *mut i32, *mut i32, *mut i32);

/// The title's routines used here, each one's first bytes checked.
#[derive(Clone, Copy)]
struct Jeu {
    base: u64,
    genres: [Genre; 2],
    cadre: unsafe extern "C" fn(u64, *mut [f32; 4]),
    choisissable: unsafe extern "C" fn(u64) -> u8,
    visiter: unsafe extern "C" fn(u64, *const Foncteur),
    place: LirePlace,
    resoudre: unsafe extern "C" fn(u64, u64, u64) -> u64,
    poser_chemin: PoseChemin,
    copier: u64,
    defaire: u64,
}

#[repr(C, align(16))]
struct Aligne([f32; 4]);

/// Where the image keeps its constants, its classes' tables with them.
const TABLES: std::ops::Range<u64> = 0x05f4_1000..0x067e_2000;

/// A focus node's widget (`0x14530dc70`).
unsafe fn widget_de(noeud: u64) -> Option<u64> {
    // SAFETY: a live node: its widget's holder at `+0x30`, checked.
    unsafe {
        let porte = u64_a(noeud + 0x30);
        if !ptr_ok(porte) {
            return None;
        }
        let w = u64_a(porte + 0x10);
        ptr_ok(w).then_some(w)
    }
}

/// The node's input is on (`0x14232f2f0`).
unsafe fn saisie_active(noeud: u64) -> bool {
    // SAFETY: checked pointers.
    unsafe {
        ptr_ok(noeud) && {
            let p = u64_a(noeud + 0x48);
            ptr_ok(p) && u8_a(p + 0x20) != 0
        }
    }
}

/// The widget at the top of a manager's page (its view's, once it hangs in
/// one), 0 if there is none to be read.
fn sommet(gestionnaire: u64) -> u64 {
    let de = |at: u64| lire(at).map(u64::from_le_bytes);
    let mut w = de(gestionnaire + 0x10).unwrap_or(0);
    for _ in 0..64 {
        // Its parent at `+0x70`.
        match de(w.wrapping_add(0x70)) {
            Some(parent) if ptr_ok(parent) && parent != w => w = parent,
            Some(_) => return w,
            None => return 0,
        }
    }
    0
}

fn dans(r: [f32; 4], x: f32, y: f32) -> bool {
    const JEU: f32 = 0.001;
    r[2] > 0.0 && r[3] > 0.0 && x >= r[0] - JEU && x <= r[0] + r[2] + JEU && y >= r[1] - JEU && y <= r[1] + r[3] + JEU
}

/// Three items or more on one line, near the view's top and thin: a bar of
/// tabs, probably. Hovering it must not turn the pages.
fn barre_d_onglets(cadres: &[[f32; 4]], vue: [f32; 4]) -> bool {
    if cadres.len() < 3 || vue[2] <= 0.0 || vue[3] <= 0.0 {
        return false;
    }
    let premier = cadres[0];
    cadres.iter().all(|c| (c[1] - premier[1]).abs() <= premier[3] * 0.25 && (c[3] - premier[3]).abs() <= premier[3] * 0.5)
        && cadres.iter().all(|c| c[1] + c[3] * 0.5 <= vue[1] + vue[3] * 0.22 && c[3] <= vue[3] * 0.15)
        && cadres.windows(2).any(|p| (p[1][0] - p[0][0]).abs() >= p[0][2] * 0.5)
}

/// The item under the arrow, and the nodes that lead to it.
#[derive(Clone, Copy, Debug)]
struct Trouvee {
    genre: usize,
    racine: u64,
    feuille: u64,
    case: u64,
    cadre: [f32; 4],
    onglet: bool,
}

#[derive(Default, Debug)]
struct Recherche {
    /// Items that can be selected, wherever they are.
    cases: u32,
    /// Items under the arrow but outside their list's frame: not shown there.
    hors_du_cadre: u32,
    /// Lists with items whose input is off.
    muettes: u32,
    /// Screens whose input is off.
    coupes: u32,
    /// The names of the nodes met, together: the page.
    page: u32,
    trouvee: Option<Trouvee>,
}

impl Recherche {
    /// The smallest wins.
    fn proposer(&mut self, t: Trouvee) {
        let aire = |c: [f32; 4]| c[2] * c[3];
        if self.trouvee.is_none_or(|a| aire(t.cadre) < aire(a.cadre)) {
            self.trouvee = Some(t);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choix {
    /// It was selected already.
    Deja,
    Fait,
    /// The title did not select it.
    Refuse,
}

impl Jeu {
    /// A widget of the title's, by its table, that shows (as
    /// `mouselook::widget_visible` looks at it).
    unsafe fn visible(&self, w: u64) -> bool {
        // SAFETY: guarded reads.
        ptr_ok(w)
            && TABLES.contains(&unsafe { u64_a(w) }.wrapping_sub(self.base))
            // `+0x148` without 0x400, `+0x153` and `+0x155` at 1.
            && lire::<14>(w + 0x148).is_some_and(|o| o[1] & 4 == 0 && o[0xb] == 1 && o[0xd] == 1)
    }

    unsafe fn cadre_de(&self, w: u64) -> Option<[f32; 4]> {
        let mut r = Aligne([0.0; 4]);
        // SAFETY: a live widget; the routine's first bytes were checked.
        unsafe { (self.cadre)(w, &mut r.0) };
        (r.0.iter().all(|v| v.is_finite()) && r.0[2] > 1e-4 && r.0[3] > 1e-4).then_some(r.0)
    }

    /// A last node's items: what its widget's own visitor gives.
    unsafe fn cases_de(&self, conteneur: u64, liste: &mut Vec<u64>) {
        liste.clear();
        liste.reserve(CASES);
        let cellule: *mut Vec<u64> = liste;
        let f = Foncteur { contexte: &cellule, appeler: noter, copier: self.copier, defaire: self.defaire };
        // SAFETY: a live widget, its table's `+0x330` as the title calls it.
        unsafe { (self.visiter)(conteneur, &f) };
    }

    /// Walks a focus tree for the item under (`x`, `y`), in the view's units.
    #[allow(clippy::too_many_arguments)]
    unsafe fn chercher(
        &self,
        genre: usize,
        racine: u64,
        noeud: u64,
        vue: [f32; 4],
        (x, y): (f32, f32),
        profondeur: usize,
        liste: &mut Vec<u64>,
        r: &mut Recherche,
    ) {
        let g = &self.genres[genre];
        // SAFETY: live nodes and widgets, checked as they are reached, on the
        // view's own thread with the view locked.
        unsafe {
            if profondeur > PROFONDEUR || !ptr_ok(noeud) {
                return;
            }
            let Some(w) = widget_de(noeud) else { return };
            if !self.visible(w) {
                return;
            }
            let nombre = u16_a(noeud + g.nombre) as usize;
            // The title gives the focus to a list only if its input is on
            // (`0x14232e580`), and goes through what holds lists without
            // asking (`0x14232e970`): one whose input is off is left alone.
            if !saisie_active(noeud) && (nombre == 0 || ptr_ok(u64_a(noeud + 0x48))) {
                r.muettes += u32::from(nombre != 0 || u32_a(noeud + g.contenu) != 0);
                return;
            }
            r.page = (r.page ^ u32_a(w + 0x134)).wrapping_mul(0x0100_0193).max(1);
            if nombre != 0 {
                let enfants = u64_a(noeud + g.enfants);
                if nombre > ENFANTS || !ptr_ok(enfants) {
                    return;
                }
                for i in 0..nombre as u64 {
                    let enfant = u64_a(enfants + i * 8);
                    if !ptr_ok(enfant) {
                        continue;
                    }
                    // The title's question is for the node's widget.
                    if let Some(we) = widget_de(enfant)
                        && self.visible(we)
                        && (g.a_du_contenu)(we) != 0
                    {
                        self.chercher(genre, racine, enfant, vue, (x, y), profondeur + 1, liste, r);
                    }
                }
                return;
            }
            if u32_a(noeud + g.contenu) == 0 {
                return;
            }
            let cadre_liste = self.cadre_de(w);
            self.cases_de(w, liste);
            let mut cadres: Vec<[f32; 4]> = Vec::with_capacity(liste.len().min(64));
            // The smallest under the arrow: in the list's frame, and anywhere.
            let mut ici: [Option<(u64, [f32; 4])>; 2] = [None; 2];
            // A frame that holds the middle of none of its items frames nothing.
            let mut encadre = false;
            for &case in liste.iter() {
                if !self.visible(case) || (self.choisissable)(case) == 0 {
                    continue;
                }
                let Some(c) = self.cadre_de(case) else { continue };
                r.cases += 1;
                if cadres.len() < 64 {
                    cadres.push(c);
                }
                encadre |= cadre_liste.is_some_and(|l| dans(l, c[0] + c[2] * 0.5, c[1] + c[3] * 0.5));
                if !dans(c, x, y) {
                    continue;
                }
                let montree = cadre_liste.is_none_or(|l| dans(l, x, y));
                for (partout, ici) in [false, true].into_iter().zip(&mut ici) {
                    if (montree || partout) && ici.is_none_or(|(_, a)| c[2] * c[3] < a[2] * a[3]) {
                        *ici = Some((case, c));
                    }
                }
            }
            r.hors_du_cadre += u32::from(encadre && ici[0].is_none() && ici[1].is_some());
            if let Some((case, cadre)) = ici[usize::from(!encadre)] {
                let onglet = barre_d_onglets(&cadres, vue);
                r.proposer(Trouvee { genre, racine, feuille: noeud, case, cadre, onglet });
            }
        }
    }

    /// The last node of what is selected under `racine`, and its item.
    unsafe fn courante(&self, genre: usize, racine: u64, vue: u64) -> (u64, u64) {
        let g = &self.genres[genre];
        let mut noeud = racine;
        // SAFETY: live nodes; the title's own way down (`0x14232f110`).
        unsafe {
            for _ in 0..PROFONDEUR {
                if u16_a(noeud + g.nombre) == 0 {
                    return (noeud, (self.resoudre)(u64_a(noeud + g.chemin), u64_a(noeud + g.chemin + 8), vue));
                }
                let enfant = (g.enfant_courant)(noeud);
                if !ptr_ok(enfant) {
                    break;
                }
                noeud = enfant;
            }
        }
        (0, 0)
    }

    /// Selects `t` as the d-pad would.
    unsafe fn choisir(&self, t: &Trouvee, vue: u64) -> Choix {
        let g = &self.genres[t.genre];
        // SAFETY: nodes and item just walked, on the view's thread, the view
        // locked; each routine's first bytes were checked.
        unsafe {
            let (feuille, case) = self.courante(t.genre, t.racine, vue);
            if case == t.case {
                return Choix::Deja;
            }
            if feuille == t.feuille {
                // Another item of the same list: `0x1423303f0`'s writes, less
                // its scroll (the item is under the arrow, so it shows).
                let Some(w) = widget_de(feuille) else { return Choix::Refuse };
                let (mut rang, mut sous, mut id0, mut id1) = (-1, -1, -1, -1);
                (self.place)(w, t.case, &mut rang, &mut sous, &mut id0, &mut id1);
                (self.poser_chemin)(feuille + g.chemin, vue, t.case, rang, sous);
                (g.poser_id0)(feuille, id0);
                (g.poser_id1)(feuille, id1);
                (g.activer)(feuille, 1);
            } else {
                // Another list: the title's "nearest to this point", which
                // also takes the focus there from the root down.
                let centre = [t.cadre[0] + t.cadre[2] * 0.5, t.cadre[1] + t.cadre[3] * 0.5];
                (g.plus_proche)(t.feuille, &centre);
            }
            if self.courante(t.genre, t.racine, vue).1 == t.case { Choix::Fait } else { Choix::Refuse }
        }
    }

    /// The widget's name (a hash) and its table, for the log.
    unsafe fn dire(&self, w: u64) -> String {
        // SAFETY: a live widget.
        unsafe { format!("{:08x} (table {:#x})", u32_a(w + 0x134), u64_a(w).wrapping_sub(self.base)) }
    }

    /// The widgets shown under the arrow, smallest first: what a click on
    /// nothing was on.
    unsafe fn sous_la_fleche(&self, vue: u64, cadre_vue: [f32; 4], (x, y): (f32, f32), jusque: Instant) -> String {
        const GARDES: usize = 6;
        let mut vus: Vec<(f32, u64, [f32; 4])> = Vec::with_capacity(GARDES + 1);
        let mut coupe = "";
        // SAFETY: the view's own flat list of live widgets, the view locked.
        unsafe {
            let (nombre, liste) = widgets_de(vue);
            for i in 0..nombre {
                if i % 64 == 63 && Instant::now() > jusque {
                    coupe = " (cut)";
                    break;
                }
                let w = u64_a(liste + i as u64 * 8);
                if !self.visible(w) {
                    continue;
                }
                if let Some(c) = self.cadre_de(w)
                    && dans(c, x, y)
                {
                    let aire = c[2] * c[3];
                    if aire <= cadre_vue[2] * cadre_vue[3] * 0.4 {
                        let ou = vus.partition_point(|v| v.0 <= aire);
                        if ou < GARDES {
                            vus.insert(ou, (aire, w, c));
                            vus.truncate(GARDES);
                        }
                    }
                }
            }
            let mut t = String::new();
            for (_, w, c) in &vus {
                let _ = write!(t, " [{} {:.0},{:.0} {:.0}x{:.0}", self.dire(*w), c[0], c[1], c[2], c[3]);
                for h in gestionnaires(*w).into_iter().flatten().take(4) {
                    let _ = write!(t, " +{:#x}", u64_a(h).wrapping_sub(self.base));
                }
                t.push(']');
            }
            t + coupe
        }
    }
}

/// The view's widgets, parents before children: how many, and where.
unsafe fn widgets_de(vue: u64) -> (usize, u64) {
    // SAFETY: a live view, locked.
    let (nombre, liste) = unsafe { (u32_a(vue + 0x12e4) as usize, u64_a(vue + 0x12e8)) };
    if nombre > 100_000 || !ptr_ok(liste) { (0, 0) } else { (nombre, liste) }
}

/// A widget's handlers (`+0x78`: an array and a count), six at most.
unsafe fn gestionnaires(w: u64) -> [Option<u64>; 6] {
    let mut sortie = [None; 6];
    // SAFETY: a live widget; pointers checked.
    unsafe {
        let chaine = u64_a(w + 0x78);
        if !ptr_ok(chaine) {
            return sortie;
        }
        let (tableau, nombre) = (u64_a(chaine), u16_a(chaine + 8));
        if !ptr_ok(tableau) || nombre > 64 {
            return sortie;
        }
        for (i, s) in sortie.iter_mut().enumerate().take(nombre as usize) {
            let h = u64_a(tableau + i as u64 * 8);
            *s = (ptr_ok(h) && ptr_ok(u64_a(h))).then_some(h);
        }
    }
    sortie
}

// ---- The title's layer managers: noted as they are made and unmade ----

const GESTIONNAIRES: usize = 256;
static VIVANTS: [AtomicU64; GESTIONNAIRES] = [const { AtomicU64::new(0) }; GESTIONNAIRES];
static NAISSANCES: [AtomicU64; GESTIONNAIRES] = [const { AtomicU64::new(0) }; GESTIONNAIRES];
/// One past the last place ever used.
static PLACES: AtomicU32 = AtomicU32::new(0);
static TROP: AtomicU32 = AtomicU32::new(0);

fn naitre(gestionnaire: u64) {
    for (i, place) in VIVANTS.iter().enumerate() {
        if place.load(Relaxed) == 0 {
            NAISSANCES[i].store(depuis_le_debut_ms(), Relaxed);
            if place.compare_exchange(0, gestionnaire, AcqRel, Relaxed).is_ok() {
                PLACES.fetch_max(i as u32 + 1, AcqRel);
                return;
            }
        }
    }
    TROP.fetch_add(1, Relaxed);
}

fn mourir(gestionnaire: u64) {
    for place in VIVANTS.iter().take(PLACES.load(Acquire) as usize) {
        let _ = place.compare_exchange(gestionnaire, 0, AcqRel, Relaxed);
    }
}

unsafe extern "C" fn couches_creees(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers; the address is only noted.
    naitre(unsafe { (*regs).rcx });
}

unsafe extern "C" fn couches_detruites(regs: *mut Regs) {
    // SAFETY: as above.
    mourir(unsafe { (*regs).rcx });
}

// ---- Each view's update ----

/// What is known of a manager between two frames.
#[derive(Clone, Copy, Default)]
struct Suivi {
    gestionnaire: u64,
    /// When it was made: another may come at the same place.
    naissance: u64,
    /// The widget at the top of its page, 0 for none, and when that was read.
    sommet: u64,
    sommet_ms: u64,
    /// The arrow's last move looked at here, and where it then was.
    vu: u64,
    place: [f32; 2],
    /// The layer on top, and how many screens it has.
    couche: u64,
    ecrans: u32,
    /// Since when: the screen last pushed is the one on top.
    couche_ms: u64,
    /// The page it showed at the last look, and when that was.
    page: u32,
    regard_ms: u64,
}

/// A page met during a menu.
#[derive(Clone, Copy, Default)]
struct Page {
    cle: u32,
    cases: u32,
    choisies: u32,
    refusees: u32,
    clics: u32,
}

/// Where a click has got to. Each step lasts until every view has been met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Etape {
    /// Each view is asked for an item under it.
    Demande,
    /// The newest screen that has one selects it, and answers.
    Choix,
    /// Answered: nothing there. For the log, what shows: in the views with
    /// screens,
    FouilleEcrans,
    /// then in the others.
    FouilleReste,
}

struct Enquete {
    id: u32,
    place: [f32; 2],
    etape: Etape,
    /// The views of a whole turn, which this step waits for; those met since it
    /// began; and the turn it began in. The workers take the views in another
    /// order every frame: the first one again does not mean every one.
    attendues: Vec<u64>,
    vues: Vec<u64>,
    tour: u32,
    cases: u32,
    hors_du_cadre: u32,
    /// Screens and lists whose input is off.
    coupes: u32,
    /// The screens with an item there, and the newest of them: since when, its
    /// manager's birth, its manager.
    combien: u32,
    mieux: Option<(u64, u64, u64)>,
    jusque: Instant,
    dessous: String,
}

/// What a view's update is told of the rest.
#[derive(Clone, Copy)]
struct Autour {
    /// The arrow's last move, and where it is.
    survol: u64,
    fleche: [f32; 2],
    /// A window of the title's is open: a confirmation, a warning.
    modale: bool,
}

/// One move of the arrow, over the managers asked about it.
#[derive(Clone, Copy, Default)]
struct Question {
    survol: u64,
    cases: u32,
    trouvee: bool,
    hors_du_cadre: bool,
    muettes: bool,
}

struct Interface {
    suivis: Vec<Suivi>,
    /// The views' top widgets met since the menu opened.
    sommets: Vec<u64>,
    liste: Vec<u64>,
    pages: Vec<Page>,
    enquete: Option<Enquete>,
    question: Question,
    /// The item the title last refused: not asked again by moving over it.
    refusee: u64,
    /// The views met this turn, those of the last whole one, and the turns.
    vues: Vec<u64>,
    derniers: Vec<u64>,
    tour: u32,
    ouverte_ms: u64,
    /// The turn at which A was found read.
    lu_au_tour: Option<u32>,
    /// Since when a window of the title's is open, 0 for none.
    modale_ms: u64,
    releve: Releve,
}

static INTERFACE: Mutex<Interface> = Mutex::new(Interface::neuve());

static JEU: OnceLock<Jeu> = OnceLock::new();
/// The view last passed over ([`PARTAGE`]): a click waits for it all the same.
static MANQUEE: AtomicU64 = AtomicU64::new(0);

/// With no world: the title's one thread, one view after the other.
unsafe extern "C" fn vue_en_ligne(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    unsafe { vue_mise_a_jour(&*regs, N::EnLigne) };
}

/// In the world: a job of the title's workers, which has that view alone.
unsafe extern "C" fn vue_en_travaux(regs: *mut Regs) {
    // SAFETY: as above.
    unsafe { vue_mise_a_jour(&*regs, N::EnTravaux) };
}

unsafe fn vue_mise_a_jour(regs: &Regs, par: N) {
    // Bit 0 of what the title asks is the update, bit 1 the drawing, which may
    // come alone (`0x14530d398`, `0x14530d416`).
    if MODE.load(Acquire) != 1 || !en_place() || regs.r8 & 1 == 0 {
        return;
    }
    vue_rencontree();
    compter(par, 1);
    let Some(jeu) = JEU.get() else { return };
    let vue = regs.rcx;
    let Some(mut interface) = attendre(&INTERFACE) else {
        compter(N::Manquees, 1);
        MANQUEE.store(vue, Release);
        return;
    };
    // Read once it is this view's turn: another had them later, maybe.
    let autour = Autour {
        survol: menumouse::survol(),
        fleche: menumouse::cursor_norm(),
        modale: crate::mouselook::modal_open(),
    };
    let debut = Instant::now();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: the view the title is about to update on this thread.
        unsafe { interface.vue(jeu, vue, &autour) };
    }));
    let us = debut.elapsed().as_micros() as u32;
    compter(N::Images, 1);
    compter(N::TravailUs, us);
    COMPTES[N::PireUs as usize].fetch_max(us, Relaxed);
}

impl Interface {
    const fn neuve() -> Self {
        Interface {
            suivis: Vec::new(),
            sommets: Vec::new(),
            liste: Vec::new(),
            pages: Vec::new(),
            enquete: None,
            question: Question { survol: 0, cases: 0, trouvee: false, hors_du_cadre: false, muettes: false },
            refusee: 0,
            vues: Vec::new(),
            derniers: Vec::new(),
            tour: 0,
            ouverte_ms: 0,
            lu_au_tour: None,
            modale_ms: 0,
            releve: Releve::neuf(),
        }
    }

    fn ouvrir(&mut self) {
        self.suivis.clear();
        self.sommets.clear();
        self.pages.clear();
        self.enquete = None;
        self.question = Question::default();
        self.refusee = 0;
        self.vues.clear();
        self.derniers.clear();
        self.tour = 0;
        self.ouverte_ms = depuis_le_debut_ms();
        self.lu_au_tour = None;
        self.modale_ms = 0;
    }

    /// The menu closes.
    fn fermer(&mut self) -> String {
        self.fin_de_question();
        self.releve.interrompre();
        self.pages()
    }

    /// A menu closed with none of its pages known: a file says what there was,
    /// once a run for each kind of menu.
    fn rien_de_connu(&mut self, s: &Session) {
        let raison = s.raisons.first().copied().unwrap_or("none");
        if s.mode != 1
            || !self.pages.is_empty()
            || s.ouverte.elapsed() < Duration::from_millis(SANS_PAGE_MS)
            || dossier_du_releve().is_none()
            || self.releve.muets.contains(&raison)
        {
            return;
        }
        self.releve.muets.push(raison);
        self.releve.envoyer(Fichier {
            numero: 90 + self.releve.muets.len(),
            cle: 0,
            raison,
            vue: 0,
            widgets: 0,
            caches: 0,
            images: 0,
            noeuds: Vec::new(),
            rangs: Vec::new(),
            coupe: false,
            notes: notes(&self.derniers),
        });
    }

    /// The menu's pages, for its line.
    fn pages(&self) -> String {
        let vivants = VIVANTS.iter().filter(|v| v.load(Relaxed) != 0).count();
        let mut t = format!("{} pages", self.pages.len());
        for p in self.pages.iter().take(12) {
            let _ = write!(
                t,
                " [{:08x}: {} items, {} selected, {} refused, {} clicked]",
                p.cle, p.cases, p.choisies, p.refusees, p.clics
            );
        }
        let dans = self.suivis.iter().filter(|s| self.sommets.contains(&s.sommet)).count();
        let avec = self.suivis.iter().filter(|s| s.couche != 0).count();
        let _ = write!(t, " of {vivants} layer managers, {dans} in the views met, {avec} with a screen");
        let trop = TROP.load(Relaxed);
        if trop != 0 {
            let _ = write!(t, " ({trop} more not followed)");
        }
        if dossier_du_releve().is_some() {
            let _ = write!(t, ", {} surveys begun, {} lost", self.releve.commences, self.releve.perdus);
        }
        t
    }

    /// The last move of the arrow has been put to every manager.
    fn fin_de_question(&mut self) {
        let q = std::mem::take(&mut self.question);
        if !q.trouvee {
            if q.hors_du_cadre {
                compter(N::HorsDuCadre, 1);
            } else if q.muettes {
                compter(N::Muettes, 1);
            } else if q.cases != 0 {
                compter(N::SansCase, 1);
            }
        }
    }

    fn page(&mut self, cle: u32) -> Option<&mut Page> {
        if cle == 0 {
            return None;
        }
        if let Some(i) = self.pages.iter().position(|p| p.cle == cle) {
            return self.pages.get_mut(i);
        }
        if self.pages.len() < 64 {
            self.pages.push(Page { cle, ..Default::default() });
            return self.pages.last_mut();
        }
        None
    }

    /// One view's update: its managers' screens under the arrow, a click's
    /// answer, the survey.
    ///
    /// # Safety
    /// `vue` is a live view the title is about to update, on the thread that
    /// does it: no other has that view meanwhile.
    unsafe fn vue(&mut self, jeu: &Jeu, vue: u64, autour: &Autour) {
        if !ptr_ok(vue) {
            return;
        }
        let Autour { survol, fleche, .. } = *autour;
        // One of this turn's views again: another turn.
        if self.vues.contains(&vue) {
            std::mem::swap(&mut self.derniers, &mut self.vues);
            self.vues.clear();
            self.tour = self.tour.wrapping_add(1);
            let manquee = MANQUEE.swap(0, AcqRel);
            if manquee != 0 && !self.derniers.contains(&manquee) {
                self.derniers.push(manquee);
            }
        }
        if self.vues.len() < 512 {
            self.vues.push(vue);
        }
        if !self.sommets.contains(&(vue + 0x18)) && self.sommets.len() < 256 {
            self.sommets.push(vue + 0x18);
        }
        let maintenant = depuis_le_debut_ms();
        self.modale_ms = match (autour.modale, self.modale_ms) {
            (false, _) => 0,
            (true, 0) => self.age(maintenant),
            (true, ms) => ms,
        };
        // Until the title has acted on A, neither the arrow nor a click moves
        // the selection: the click waits its turn.
        let tenue = self.tenue();
        // SAFETY: the caller's.
        unsafe { self.suivre_le_clic(jeu, vue, if tenue { None } else { clic_attendu() }) };
        if self.question.survol != survol {
            self.fin_de_question();
            self.question.survol = survol;
        }
        let places = PLACES.load(Acquire) as usize;
        if self.suivis.len() < places {
            self.suivis.resize(places, Suivi::default());
        }
        for i in 0..places {
            let gestionnaire = VIVANTS[i].load(Acquire);
            // One being made is left alone a moment.
            if gestionnaire == 0 || maintenant.saturating_sub(NAISSANCES[i].load(Relaxed)) < 50 {
                continue;
            }
            // SAFETY: a live manager of this view, checked as read.
            let dessus = unsafe { self.couche_du_dessus(jeu, vue, i, gestionnaire, maintenant, (survol, fleche)) };
            let Some((couche, ecrans)) = dessus else { continue };
            let s = self.suivis[i];
            // What was there before a window of the title's is under it.
            if self.modale_ms != 0 && s.couche_ms + MODALE_MS < self.modale_ms {
                continue;
            }
            let bouge = s.vu != survol
                && ((fleche[0] - s.place[0]).abs() >= TREMBLEMENT || (fleche[1] - s.place[1]).abs() >= TREMBLEMENT);
            let clic = if tenue { None } else { clic_attendu() };
            if let Some((id, place)) = clic {
                // The click says where the arrow is.
                self.suivis[i].vu = survol;
                self.suivis[i].place = fleche;
                let rang = (s.couche_ms, NAISSANCES[i].load(Relaxed), gestionnaire);
                // SAFETY: as above.
                unsafe { self.interroger(jeu, vue, couche, ecrans, rang, id, place) };
            } else if bouge && !tenue {
                self.suivis[i].vu = survol;
                self.suivis[i].place = fleche;
                // SAFETY: as above.
                unsafe { self.survoler(jeu, vue, couche, ecrans, fleche) };
            } else if s.regard_ms == 0 || maintenant.saturating_sub(s.regard_ms) >= REGARD_MS {
                // SAFETY: as above.
                unsafe {
                    let page = self.parcourir(jeu, vue, couche, ecrans, fleche).0.page;
                    self.suivis[i].page = page;
                    self.suivis[i].regard_ms = maintenant;
                    if page != 0 && page == s.page {
                        self.releve.proposer(jeu, vue, page, couche, ecrans);
                    }
                }
            }
        }
        // Nothing known a while after the menu opened: this view as it is.
        if self.pages.is_empty() && self.tour >= 2 && maintenant.saturating_sub(self.ouverte_ms) >= SANS_PAGE_MS {
            // SAFETY: as above.
            unsafe { self.releve.proposer_sans_page(jeu, vue, &self.derniers) };
        }
        // SAFETY: as above.
        if let Some(f) = unsafe { self.releve.avancer(jeu, vue) } {
            self.releve.envoyer(f);
        }
    }

    /// When something met now came: all that was there as the menu opened (its
    /// first two turns) is of one age.
    fn age(&self, maintenant: u64) -> u64 {
        if self.tour < 2 { 1 } else { maintenant.max(2) }
    }

    /// Whether the selection is to stay where A was pressed: until the title
    /// has read it, and [`TOURS_TENUS`] turns more; and as long as it is down.
    fn tenue(&mut self) -> bool {
        match TENUE.load(Acquire) {
            LIBRE => self.lu_au_tour = None,
            LU => {
                let lu = *self.lu_au_tour.get_or_insert(self.tour);
                if self.tour.wrapping_sub(lu) < TOURS_TENUS {
                    return true;
                }
                self.lu_au_tour = None;
                let _ = TENUE.compare_exchange(LU, LIBRE, AcqRel, Relaxed);
            }
            _ => {
                self.lu_au_tour = None;
                return true;
            }
        }
        APPUYE.load(Acquire)
    }

    /// A manager of this view with screens: its top layer's, noted as new when
    /// they changed. `None` for any other.
    unsafe fn couche_du_dessus(
        &mut self,
        jeu: &Jeu,
        vue: u64,
        i: usize,
        gestionnaire: u64,
        maintenant: u64,
        (survol, fleche): (u64, [f32; 2]),
    ) -> Option<(u64, u32)> {
        let age = self.age(maintenant);
        let naissance = NAISSANCES[i].load(Relaxed);
        let s = &mut self.suivis[i];
        if (s.gestionnaire, s.naissance) != (gestionnaire, naissance) {
            *s = Suivi { gestionnaire, naissance, ..Default::default() };
        }
        // This view's is asked for its top again each time, in case its page
        // was taken out. Another view's is left to the thread that has that
        // view, unless none came of late: a page is made apart, then hung, and
        // may go from one view to another.
        if s.sommet == vue + 0x18 || s.sommet_ms == 0 || maintenant.saturating_sub(s.sommet_ms) >= SOMMET_MS {
            s.sommet = sommet(gestionnaire);
            s.sommet_ms = maintenant;
        }
        if s.sommet != vue + 0x18 {
            return None;
        }
        // SAFETY: the manager lives (its end takes it off the table first) in
        // this thread's view; its table, widget, layers and screens are
        // checked as they are read.
        unsafe {
            if u64_a(gestionnaire) != jeu.base + COUCHES_TABLE as u64 || !jeu.visible(u64_a(gestionnaire + 0x10)) {
                return None;
            }
            let (nombre, couches) = (u32_a(gestionnaire + 0x5c), u64_a(gestionnaire + 0x60));
            if !(1..=64).contains(&nombre) || !ptr_ok(couches) {
                s.couche = 0;
                return None;
            }
            let couche = u64_a(couches + u64::from(nombre - 1) * 8);
            if !ptr_ok(couche) {
                return None;
            }
            let ecrans = u32_a(couche + 0x2c);
            if !(1..=64).contains(&ecrans) || !ptr_ok(u64_a(couche + 0x30)) {
                s.couche = 0;
                return None;
            }
            if (s.couche, s.ecrans) != (couche, ecrans) {
                // A new screen: the arrow selects there once it moves, not
                // because it happens to rest on something.
                s.couche = couche;
                s.ecrans = ecrans;
                s.couche_ms = age;
                s.vu = survol;
                s.place = fleche;
                s.page = 0;
                s.regard_ms = 0;
            }
            Some((couche, ecrans))
        }
    }

    /// This layer's screens walked for what is under `place`: what was found,
    /// and that place in the view's units.
    unsafe fn parcourir(
        &mut self,
        jeu: &Jeu,
        vue: u64,
        couche: u64,
        ecrans: u32,
        place: [f32; 2],
    ) -> (Recherche, (f32, f32)) {
        let mut r = Recherche::default();
        // SAFETY: the view's live objects, checked as they are reached.
        unsafe {
            let cadre_vue = jeu.cadre_de(vue + 0x18).unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let point = (cadre_vue[0] + place[0] * cadre_vue[2], cadre_vue[1] + place[1] * cadre_vue[3]);
            let mut liste = std::mem::take(&mut self.liste);
            let (racines, coupes) = racines(couche, ecrans);
            r.coupes = coupes;
            for (genre, racine) in racines {
                jeu.chercher(genre, racine, racine, cadre_vue, point, 0, &mut liste, &mut r);
            }
            self.liste = liste;
            if let Some(p) = self.page(r.page) {
                p.cases = p.cases.max(r.cases);
            }
            (r, point)
        }
    }

    /// The arrow moved: what is under it on this layer's screens is selected.
    unsafe fn survoler(&mut self, jeu: &Jeu, vue: u64, couche: u64, ecrans: u32, place: [f32; 2]) {
        // SAFETY: the view's live objects, checked as they are reached.
        unsafe {
            let r = self.parcourir(jeu, vue, couche, ecrans, place).0;
            self.question.cases += r.cases;
            self.question.hors_du_cadre |= r.hors_du_cadre != 0;
            self.question.muettes |= r.muettes != 0;
            self.question.trouvee |= r.trouvee.is_some();
            let Some(t) = r.trouvee else { return };
            if t.onglet {
                compter(N::Onglets, 1);
                return;
            }
            // Refused, and refused again: moving the mouse no longer asks.
            if t.case == self.refusee || (compte(N::Refusees) >= 8 && compte(N::Choisies) == 0) {
                return;
            }
            let choix = jeu.choisir(&t, vue);
            self.refusee = if choix == Choix::Refuse { t.case } else { 0 };
            compter(
                match choix {
                    Choix::Deja => N::DejaChoisies,
                    Choix::Fait => N::Choisies,
                    Choix::Refuse => N::Refusees,
                },
                1,
            );
            if choix != Choix::Deja
                && let Some(p) = self.page(r.page)
            {
                let n = if choix == Choix::Fait { &mut p.choisies } else { &mut p.refusees };
                *n += 1;
            }
            if choix == Choix::Refuse {
                self.dire_le_refus(jeu, vue, &t, r.page);
            }
        }
    }

    /// Click `id` waits: whether this layer has an item there; or, if it is
    /// the newest that has, the item selected and the click answered.
    #[allow(clippy::too_many_arguments)]
    unsafe fn interroger(
        &mut self,
        jeu: &Jeu,
        vue: u64,
        couche: u64,
        ecrans: u32,
        rang: (u64, u64, u64),
        id: u32,
        place: [f32; 2],
    ) {
        let Some(etape) = self.enquete.as_ref().filter(|q| q.id == id).map(|q| q.etape) else { return };
        if etape == Etape::Choix && self.enquete.as_ref().and_then(|q| q.mieux).is_none_or(|m| m.2 != rang.2) {
            return;
        }
        // SAFETY: the view's live objects, checked as they are reached.
        unsafe {
            let (r, point) = self.parcourir(jeu, vue, couche, ecrans, place);
            if etape == Etape::Demande {
                if let Some(q) = self.enquete.as_mut() {
                    q.cases += r.cases;
                    q.hors_du_cadre += r.hors_du_cadre;
                    q.coupes += r.coupes + r.muettes;
                    if r.trouvee.is_some() {
                        q.combien += 1;
                        q.mieux = q.mieux.max(Some(rang));
                    }
                }
                return;
            }
            // Gone since: the end of the turn says so.
            let Some(t) = r.trouvee else { return };
            let choix = jeu.choisir(&t, vue);
            let combien = self.enquete.take().map_or(0, |q| q.combien);
            let (quoi, appuyer) = match (choix, t.onglet) {
                (Choix::Refuse, _) => (N::ClicsRefuses, false),
                (Choix::Fait, true) => (N::ClicsOnglet, false),
                _ => (N::Valides, true),
            };
            if !repondre(id, appuyer) {
                ligne_de_clic(format_args!("answered after it was dropped: nothing pressed"));
                return;
            }
            compter(quoi, 1);
            if appuyer && let Some(p) = self.page(r.page) {
                p.clics += 1;
            }
            if choix == Choix::Refuse {
                self.dire_le_refus(jeu, vue, &t, r.page);
            }
            let c = t.cadre;
            ligne_de_clic(format_args!(
                "at {:.3},{:.3}, page {:08x}, item {} {:.0},{:.0} {:.0}x{:.0} (at {:.2} of its width){}: {}",
                place[0],
                place[1],
                r.page,
                jeu.dire(t.case),
                c[0],
                c[1],
                c[2],
                c[3],
                (point.0 - c[0]) / c[2],
                if combien > 1 { ", of the newest of several screens with one there" } else { "" },
                match (choix, t.onglet) {
                    (Choix::Refuse, _) => "the title did not select it: nothing pressed",
                    (Choix::Fait, true) => "a tab, probably: selected, A not pressed (a second click presses it)",
                    (Choix::Fait, false) => "selected, A pressed",
                    (Choix::Deja, _) => "already selected, A pressed",
                },
            ));
        }
    }

    /// An item the title did not select when told: which, and what stayed.
    unsafe fn dire_le_refus(&self, jeu: &Jeu, vue: u64, t: &Trouvee, page: u32) {
        static LIGNES: AtomicU32 = AtomicU32::new(0);
        if LIGNES.fetch_add(1, Relaxed) >= LIGNES_DE_REFUS {
            return;
        }
        // SAFETY: the view's live objects, just walked.
        unsafe {
            let (feuille, case) = jeu.courante(t.genre, t.racine, vue);
            tracing::info!(
                "menu mouse (HNH): the title did not select item {} of page {page:08x} (kind {}, {} list); still {}",
                jeu.dire(t.case),
                t.genre,
                if feuille == t.feuille { "the same" } else { "another" },
                if ptr_ok(case) { jeu.dire(case) } else { "nothing".to_owned() },
            );
        }
    }

    /// Follows a click from view to view, a turn a step: every view asked, then
    /// the newest screen with an item there; or, with none, the answer here,
    /// and for the log what does show there.
    ///
    /// # Safety
    /// As [`Self::vue`].
    unsafe fn suivre_le_clic(&mut self, jeu: &Jeu, vue: u64, clic: Option<(u32, [f32; 2])>) {
        if let Some((id, place)) = clic
            && self.enquete.as_ref().is_none_or(|q| q.id != id)
        {
            self.enquete = Some(Enquete {
                id,
                place,
                etape: Etape::Demande,
                attendues: self.derniers.clone(),
                vues: vec![vue],
                tour: self.tour,
                cases: 0,
                hors_du_cadre: 0,
                coupes: 0,
                combien: 0,
                mieux: None,
                jusque: Instant::now(),
                dessous: String::new(),
            });
            return;
        }
        let Some(q) = self.enquete.as_mut() else { return };
        if clic.is_none() && matches!(q.etape, Etape::Demande | Etape::Choix) {
            // Dropped by the clock, or forgotten with its menu.
            self.enquete = None;
            return;
        }
        // Every view met since this step began; one that is gone is not waited
        // for past a second turn.
        let fini = self.tour.wrapping_sub(q.tour) >= 2
            || (!q.attendues.is_empty() && q.attendues.iter().all(|v| q.vues.contains(v)));
        if fini {
            q.vues.clear();
        }
        q.vues.push(vue);
        if fini {
            q.attendues.clone_from(&self.derniers);
            q.tour = self.tour;
            q.jusque = Instant::now() + Duration::from_micros(FOUILLE_US);
            match q.etape {
                Etape::Demande if q.mieux.is_some() => {
                    q.etape = Etape::Choix;
                    return;
                }
                Etape::Demande => {
                    // On a menu where items were known, the title's window that
                    // came without any may ask "yes or no": a click there is
                    // not a yes, nor as the screen under it goes off.
                    let connu = self.pages.iter().any(|p| p.cases != 0);
                    let (quoi, dit) = if q.cases != 0 {
                        (N::Vides, "on nothing that can be selected: nothing pressed")
                    } else if connu && self.modale_ms > 1 {
                        (N::Fermes, "a window of the title's came, with no item known: nothing pressed")
                    } else if connu && q.coupes != 0 {
                        (N::Fermes, "no item known, a screen's input is off: nothing pressed")
                    } else {
                        (N::SansChoix, "no item known there: A pressed, as before")
                    };
                    if repondre(q.id, matches!(quoi, N::SansChoix)) {
                        compter(quoi, 1);
                    }
                    ligne_de_clic(format_args!(
                        "at {:.3},{:.3}, {dit}; {} items to select elsewhere, {} there but out of their list's frame",
                        q.place[0], q.place[1], q.cases, q.hors_du_cadre,
                    ));
                    q.etape = Etape::FouilleEcrans;
                }
                Etape::Choix => {
                    if repondre(q.id, false) {
                        compter(N::Vides, 1);
                    }
                    ligne_de_clic(format_args!("the item under it went before it was selected: nothing pressed"));
                    self.enquete = None;
                    return;
                }
                Etape::FouilleEcrans => q.etape = Etape::FouilleReste,
                Etape::FouilleReste => {
                    ligne_de_clic(format_args!(
                        "shown there:{}",
                        if q.dessous.is_empty() { " nothing" } else { q.dessous.as_str() }
                    ));
                    self.enquete = None;
                    return;
                }
            }
        }
        let a_des_ecrans = self.suivis.iter().any(|s| s.sommet == vue + 0x18 && s.couche != 0);
        let fouille = match q.etape {
            Etape::Demande | Etape::Choix => false,
            Etape::FouilleEcrans => a_des_ecrans,
            Etape::FouilleReste => !a_des_ecrans,
        };
        if !fouille || q.dessous.len() > 1_500 {
            return;
        }
        // SAFETY: the caller's: a live view, locked.
        unsafe {
            let cadre_vue = jeu.cadre_de(vue + 0x18).unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let point = (cadre_vue[0] + q.place[0] * cadre_vue[2], cadre_vue[1] + q.place[1] * cadre_vue[3]);
            let dessous = jeu.sous_la_fleche(vue, cadre_vue, point, q.jusque);
            if !dessous.is_empty() {
                let _ = write!(q.dessous, " view {:08x}:{dessous}", u32_a(vue + 0x18 + 0x134));
            }
        }
    }
}

/// A layer's screens as (kind, root node), those whose input is on; and how
/// many have it off.
unsafe fn racines(couche: u64, ecrans: u32) -> (Vec<(usize, u64)>, u32) {
    let mut sortie = Vec::with_capacity(ecrans as usize);
    let mut coupes = 0;
    // SAFETY: a live layer: its screens' envelopes (`0x1422be0e0`,
    // `0x1422bdf20`), checked.
    unsafe {
        let enveloppes = u64_a(couche + 0x30);
        for i in 0..u64::from(ecrans) {
            let e = u64_a(enveloppes + i * 8);
            if !ptr_ok(e) {
                continue;
            }
            let (racine, genre) = (u64_a(e), u8_a(e + 8));
            if genre <= 1 && saisie_active(racine) {
                sortie.push((genre as usize, racine));
            } else {
                coupes += 1;
            }
        }
    }
    (sortie, coupes)
}

// ---- The survey: a menu's widgets, for the tabs and values still to learn ----

/// A widget as surveyed.
#[derive(Clone, Copy)]
struct Rang {
    i: u32,
    parent: i32,
    table: u32,
    nom: u32,
    cadre: [f32; 4],
    /// 1: can be selected; 2: holds a focus node with items.
    choix: u8,
    gestionnaires: [u32; 6],
}

struct Noeud {
    profondeur: u8,
    genre: u8,
    saisie: bool,
    widget: i32,
    enfants: u16,
    contenu: u32,
    courante: i32,
}

struct Fichier {
    numero: usize,
    cle: u32,
    raison: &'static str,
    vue: u32,
    widgets: usize,
    caches: u32,
    images: u32,
    noeuds: Vec<Noeud>,
    rangs: Vec<Rang>,
    coupe: bool,
    /// What is told of a menu where nothing was known.
    notes: String,
}

struct EnCours {
    vue: u64,
    suivant: usize,
    fichier: Fichier,
}

struct Releve {
    faits: Vec<(u32, u32)>,
    commences: usize,
    en_cours: Option<EnCours>,
    perdus: u32,
    /// Views surveyed on menus where nothing was known, by kind of menu and
    /// name, and the kinds of menu told of as they closed.
    sans_page: Vec<(&'static str, u32)>,
    muets: Vec<&'static str>,
}

/// A menu where nothing was known: the views met in its last turn, and the
/// living managers with the view each hangs in (the title's have the table
/// 0x630f5d0), their layers, the screens on top.
fn notes(vues: &[u64]) -> String {
    let base = JEU.get().map_or(0, |j| j.base);
    let mut t = format!("# nothing known on this menu; {}\n# views met: name, table, widgets\n", vues_rencontrees());
    for &v in vues {
        // SAFETY: guarded reads.
        let (nom, table, widgets) = unsafe { (u32_a(v + 0x18 + 0x134), u64_a(v), widgets_de(v).0) };
        let _ = writeln!(t, "V\t{nom:08x}\t{:#x}\t{widgets}", table.wrapping_sub(base));
    }
    t.push_str("# layer managers: place, made (ms), its view, that view's table, widget, layers, screens\n");
    for (i, place) in VIVANTS.iter().enumerate() {
        let g = place.load(Acquire);
        if g == 0 {
            continue;
        }
        let haut = sommet(g);
        // SAFETY: guarded reads.
        unsafe {
            let (widget, couches) = (u64_a(g + 0x10), u32_a(g + 0x5c));
            let couche = u64_a(u64_a(g + 0x60).wrapping_add(u64::from(couches.max(1) - 1) * 8));
            let _ = writeln!(
                t,
                "M\t{i}\t{}\t{:08x}\t{:#x}\t{:08x}\t{couches}\t{}",
                NAISSANCES[i].load(Relaxed),
                u32_a(haut.wrapping_add(0x134)),
                u64_a(haut.wrapping_sub(0x18)).wrapping_sub(base),
                u32_a(widget.wrapping_add(0x134)),
                u32_a(couche.wrapping_add(0x2c)),
            );
        }
    }
    t
}

impl Releve {
    const fn neuf() -> Self {
        Releve { faits: Vec::new(), commences: 0, en_cours: None, perdus: 0, sans_page: Vec::new(), muets: Vec::new() }
    }

    /// A view of a menu where nothing is known: its widgets as they are, once a
    /// run.
    unsafe fn proposer_sans_page(&mut self, jeu: &Jeu, vue: u64, vues: &[u64]) {
        if self.en_cours.is_some() || self.sans_page.len() >= RELEVES_SANS_PAGE || dossier_du_releve().is_none() {
            return;
        }
        let raison = crate::mouselook::menu_or_paused().unwrap_or("none");
        // SAFETY: a live view, this thread's.
        let (marque, combien) = unsafe { ((raison, u32_a(vue + 0x18 + 0x134)), widgets_de(vue).0) };
        if combien < 2
            || self.sans_page.contains(&marque)
            || self.sans_page.iter().filter(|m| m.0 == raison).count() >= SANS_PAGE_PAR_MENU
        {
            return;
        }
        self.sans_page.push(marque);
        // SAFETY: as above; no layer, no focus tree.
        unsafe { self.commencer(jeu, vue, 0, 0, 0) };
        if let Some(e) = self.en_cours.as_mut() {
            e.fichier.notes = notes(vues);
        }
    }

    /// A screen still for a moment, not surveyed yet: its focus tree now, its
    /// widgets over the next frames.
    unsafe fn proposer(&mut self, jeu: &Jeu, vue: u64, cle: u32, couche: u64, ecrans: u32) {
        let pages = self.commences - self.sans_page.len();
        if self.en_cours.is_some() || pages >= RELEVES || dossier_du_releve().is_none() {
            return;
        }
        // SAFETY: a live view, locked.
        let marque = (unsafe { u32_a(vue + 0x18 + 0x134) }, cle);
        if self.faits.contains(&marque) {
            return;
        }
        self.faits.push(marque);
        // SAFETY: as above.
        unsafe { self.commencer(jeu, vue, cle, couche, ecrans) };
    }

    /// The menu closed on a survey: what there is goes, and the menu may be
    /// surveyed again.
    fn interrompre(&mut self) {
        if let Some(e) = self.en_cours.take() {
            self.faits.retain(|m| *m != (e.fichier.vue, e.fichier.cle));
            self.envoyer(e.fichier);
        }
    }

    fn envoyer(&mut self, f: Fichier) {
        self.perdus += u32::from(!ecrire(f));
    }

    unsafe fn commencer(&mut self, jeu: &Jeu, vue: u64, cle: u32, couche: u64, ecrans: u32) {
        let mut noeuds = Vec::new();
        // SAFETY: live objects of a locked view, checked as they are reached.
        let (widgets, nom) = unsafe {
            for (genre, racine) in racines(couche, ecrans).0 {
                jeu.noeuds(genre, racine, vue, 0, &mut noeuds);
            }
            (widgets_de(vue).0, u32_a(vue + 0x18 + 0x134))
        };
        self.commences += 1;
        self.en_cours = Some(EnCours {
            vue,
            suivant: 0,
            fichier: Fichier {
                numero: self.commences,
                cle,
                raison: crate::mouselook::menu_or_paused().unwrap_or("none"),
                vue: nom,
                widgets,
                caches: 0,
                images: 0,
                noeuds,
                rangs: Vec::with_capacity(widgets.min(RANGS)),
                coupe: true,
                notes: String::new(),
            },
        });
    }

    /// A few more widgets of the view surveyed; the survey, once whole. The
    /// list is read anew by index each frame: nothing of the title's is kept
    /// between two.
    unsafe fn avancer(&mut self, jeu: &Jeu, vue: u64) -> Option<Fichier> {
        let e = self.en_cours.as_mut().filter(|e| e.vue == vue)?;
        e.fichier.images += 1;
        // SAFETY: the view's own flat list of live widgets, the view locked.
        let fini = unsafe {
            let (nombre, liste) = widgets_de(vue);
            let (mut regardes, mut gardes) = (0, 0);
            while e.suivant < nombre
                && regardes < REGARDES_PAR_IMAGE
                && gardes < GARDES_PAR_IMAGE
                && e.fichier.rangs.len() < RANGS
            {
                let w = u64_a(liste + e.suivant as u64 * 8);
                regardes += 1;
                let i = e.suivant as u32;
                e.suivant += 1;
                if !jeu.visible(w) {
                    e.fichier.caches += 1;
                    continue;
                }
                gardes += 1;
                e.fichier.rangs.push(jeu.rang(i, w));
            }
            e.fichier.coupe = e.suivant < nombre;
            e.suivant >= nombre || e.fichier.rangs.len() >= RANGS
        };
        if fini { self.en_cours.take().map(|e| e.fichier) } else { None }
    }
}

impl Jeu {
    unsafe fn rang(&self, i: u32, w: u64) -> Rang {
        // SAFETY: a live, visible widget.
        unsafe {
            let parent = u64_a(w + 0x70);
            let choix = u8::from((self.choisissable)(w) != 0)
                | if self.genres.iter().any(|g| (g.a_du_contenu)(w) != 0) { 2 } else { 0 };
            Rang {
                i,
                parent: if ptr_ok(parent) { u32_a(parent + 0x130) as i32 } else { -1 },
                table: u64_a(w).wrapping_sub(self.base) as u32,
                nom: u32_a(w + 0x134),
                cadre: self.cadre_de(w).unwrap_or([0.0; 4]),
                choix,
                gestionnaires: gestionnaires(w).map(|h| h.map_or(0, |h| u64_a(h).wrapping_sub(self.base) as u32)),
            }
        }
    }

    unsafe fn noeuds(&self, genre: usize, noeud: u64, vue: u64, profondeur: usize, sortie: &mut Vec<Noeud>) {
        let g = &self.genres[genre];
        if sortie.len() >= 200 || profondeur > PROFONDEUR || !ptr_ok(noeud) {
            return;
        }
        // SAFETY: a live node of a locked view.
        unsafe {
            let Some(w) = widget_de(noeud) else { return };
            let nombre = u16_a(noeud + g.nombre);
            let courante = (self.resoudre)(u64_a(noeud + g.chemin), u64_a(noeud + g.chemin + 8), vue);
            sortie.push(Noeud {
                profondeur: profondeur as u8,
                genre: genre as u8,
                saisie: saisie_active(noeud),
                widget: u32_a(w + 0x130) as i32,
                enfants: nombre,
                contenu: u32_a(noeud + g.contenu),
                courante: if ptr_ok(courante) { u32_a(courante + 0x130) as i32 } else { -1 },
            });
            let enfants = u64_a(noeud + g.enfants);
            if nombre as usize <= ENFANTS && ptr_ok(enfants) {
                for i in 0..u64::from(nombre) {
                    self.noeuds(genre, u64_a(enfants + i * 8), vue, profondeur + 1, sortie);
                }
            }
        }
    }
}

impl Fichier {
    fn texte(&self) -> String {
        let mut t = String::with_capacity(200 + self.rangs.len() * 90);
        let _ = writeln!(
            t,
            "# menu survey {} (HNH, LARP_HNH_MENU_RELEVE): reason {}, view {:08x}, screens {:08x}",
            self.numero, self.raison, self.vue, self.cle
        );
        let _ = writeln!(
            t,
            "# {} widgets in the view, {} hidden, {} here{}, over {} frames",
            self.widgets,
            self.caches,
            self.rangs.len(),
            if self.coupe { " (cut)" } else { "" },
            self.images
        );
        t.push_str(&self.notes);
        let _ = writeln!(t, "# focus nodes: depth, kind, input, widget, children, items, selected widget");
        for n in &self.noeuds {
            let _ = writeln!(
                t,
                "F\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                n.profondeur,
                n.genre,
                u8::from(n.saisie),
                n.widget,
                n.enfants,
                n.contenu,
                n.courante
            );
        }
        let _ = writeln!(t, "# widgets: number, parent, table, name, x, y, w, h, 1 can be selected | 2 holds items, handlers");
        for r in &self.rangs {
            let _ = write!(
                t,
                "W\t{}\t{}\t{:#x}\t{:08x}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t",
                r.i, r.parent, r.table, r.nom, r.cadre[0], r.cadre[1], r.cadre[2], r.cadre[3], r.choix
            );
            for h in r.gestionnaires.iter().filter(|h| **h != 0) {
                let _ = write!(t, "{h:#x} ");
            }
            t.push('\n');
        }
        t
    }
}

/// Hands a survey to its thread; `false` if that thread is behind or gone.
fn ecrire(f: Fichier) -> bool {
    use std::sync::mpsc::{SyncSender, sync_channel};
    static ECRIVAIN: OnceLock<Option<SyncSender<Fichier>>> = OnceLock::new();
    ECRIVAIN
        .get_or_init(|| {
            let dossier = dossier_du_releve()?;
            let (tx, rx) = sync_channel::<Fichier>(4);
            std::thread::Builder::new()
                .name("hnh menu survey".into())
                .spawn(move || {
                    while let Ok(f) = rx.recv() {
                        let chemin = dossier.join(format!("menu-{:02}-{}-{:08x}.tsv", f.numero, f.raison, f.cle));
                        match std::fs::create_dir_all(dossier).and_then(|()| std::fs::write(&chemin, f.texte())) {
                            Ok(()) => tracing::info!(
                                "menu mouse (HNH, LARP_HNH_MENU_RELEVE): {} ({} widgets, over {} frames)",
                                chemin.display(),
                                f.rangs.len(),
                                f.images
                            ),
                            Err(e) => tracing::warn!("menu mouse (HNH, LARP_HNH_MENU_RELEVE): {}: {e}", chemin.display()),
                        }
                    }
                })
                .ok()?;
            Some(tx)
        })
        .as_ref()
        .is_some_and(|tx| tx.try_send(f).is_ok())
}

// ---- The hooks ----

const COUCHES_TABLE: usize = 0x0619_e180;
const COUCHES_CREEES: usize = 0x0586_96b0;
const COUCHES_CREEES_DEBUT: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x20];
const COUCHES_DETRUITES: usize = 0x022b_c100;
const COUCHES_DETRUITES_DEBUT: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28];
const VUE_MISE_A_JOUR: usize = 0x0530_d380;
/// The title's calls of it, all there are: its one thread's with no world, and
/// the job of its workers in the world.
const VUE_EN_LIGNE: usize = 0x02a8_1192;
const VUE_EN_TRAVAUX: usize = 0x02a8_10f4;
/// That job up to its call: the view from `[rcx]`, what to do from `[rcx+0xc]`.
const TRAVAIL: usize = 0x02a8_10d0;
#[rustfmt::skip]
const TRAVAIL_DEBUT: [u8; VUE_EN_TRAVAUX - TRAVAIL] = [
    0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x39, 0x48, 0x89, 0xce, 0x48, 0x8b, 0x07, 0x48, 0x89, 0xf9,
    0xff, 0x50, 0x08, 0xc5, 0xfa, 0x10, 0x4e, 0x08, 0x44, 0x8a, 0x46, 0x0c, 0x48, 0x89, 0xf9, 0x45, 0x31, 0xc9,
];

/// The routines called, and each one's first 12 bytes.
#[rustfmt::skip]
const ROUTINES: [(usize, [u8; 12]); 22] = [
    (0x0108_abf0, [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x48, 0x89, 0xcf, 0x48, 0x8b]), // a widget's frame
    (0x00c8_0b90, [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0xce, 0xe8, 0x41]), // can it be selected
    (0x02a2_95e0, [0x48, 0x8b, 0x01, 0x48, 0x8b, 0x80, 0x30, 0x03, 0x00, 0x00, 0x48, 0xff]), // visit a widget's items
    (0x02a2_94d0, [0x48, 0x8b, 0x01, 0x48, 0x8b, 0x80, 0xd0, 0x02, 0x00, 0x00, 0x48, 0xff]), // an item's rank and ids
    (0x01a3_f1e0, [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d, 0x7c, 0x24, 0x20, 0x4c]), // a path's widget
    (0x0230_b6e0, [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89]), // select an item in a path
    (0x0011_67b0, [0x48, 0x85, 0xc9, 0x74, 0x06, 0x48, 0x8b, 0x02, 0x48, 0x89, 0x01, 0xc3]), // copy 8 bytes
    // The controllers', then the managers'.
    (0x0232_f250, [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d, 0x7c, 0x24, 0x24, 0x48]), // has a widget items
    (0x01a3_f180, [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0xce, 0x48, 0x8b, 0x49]), // the selected child
    (0x0232_e8f0, [0x39, 0x91, 0x9c, 0x01, 0x00, 0x00, 0x75, 0x01, 0xc3, 0x48, 0x8d, 0x81]), // the item's first id
    (0x0232_e910, [0x39, 0x91, 0xa0, 0x01, 0x00, 0x00, 0x75, 0x01, 0xc3, 0x48, 0x8d, 0x81]), // the second
    (0x0232_e930, [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8d, 0x81, 0xb1, 0x01, 0x00, 0x00]), // the node has the focus
    (0x0232_ed00, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53]), // the item nearest a point
    (0x02a2_95f0, [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d, 0x7c, 0x24, 0x24, 0x48]),
    (0x02a2_7e70, [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x89, 0xce, 0x48, 0x8b, 0x49]),
    (0x02a2_7e20, [0x48, 0x8d, 0x81, 0x90, 0x01, 0x00, 0x00, 0x89, 0x91, 0x90, 0x01, 0x00]),
    (0x02a2_7e40, [0x48, 0x8d, 0x81, 0x94, 0x01, 0x00, 0x00, 0x89, 0x91, 0x94, 0x01, 0x00]),
    (0x02a2_7ed0, [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8d, 0x81, 0x9d, 0x01, 0x00, 0x00]),
    (0x02a2_8130, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53]),
    // "Go to this child" (`0x14232e720`), called by "nearest" for a nested list.
    (0x0232_e720, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53]),
    (0x02a2_8a30, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53]),
    // A view's update: met at its calls, never called from here.
    (VUE_MISE_A_JOUR, [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38, 0xc5, 0xf8, 0x29, 0x74]),
];

unsafe fn jeu(base: usize) -> Jeu {
    let a = |i: usize| base + ROUTINES[i].0;
    // SAFETY: the routines of [`ROUTINES`], their first bytes checked by the
    // caller; each type as the title calls it.
    unsafe {
        use std::mem::transmute as t;
        let genre = |de: usize, enfants, nombre, chemin, contenu| Genre {
            enfants,
            nombre,
            chemin,
            contenu,
            a_du_contenu: t::<usize, unsafe extern "C" fn(u64) -> u8>(a(de)),
            enfant_courant: t::<usize, unsafe extern "C" fn(u64) -> u64>(a(de + 1)),
            poser_id0: t::<usize, unsafe extern "C" fn(u64, i32)>(a(de + 2)),
            poser_id1: t::<usize, unsafe extern "C" fn(u64, i32)>(a(de + 3)),
            activer: t::<usize, unsafe extern "C" fn(u64, u8)>(a(de + 4)),
            plus_proche: t::<usize, unsafe extern "C" fn(u64, *const [f32; 2]) -> u8>(a(de + 5)),
        };
        Jeu {
            base: base as u64,
            genres: [genre(7, 0x60, 0x68, 0x78, 0x1a8), genre(13, 0x58, 0x60, 0x70, 0x198)],
            cadre: t::<usize, unsafe extern "C" fn(u64, *mut [f32; 4])>(a(0)),
            choisissable: t::<usize, unsafe extern "C" fn(u64) -> u8>(a(1)),
            visiter: t::<usize, unsafe extern "C" fn(u64, *const Foncteur)>(a(2)),
            place: t::<usize, LirePlace>(a(3)),
            resoudre: t::<usize, unsafe extern "C" fn(u64, u64, u64) -> u64>(a(4)),
            poser_chemin: t::<usize, PoseChemin>(a(5)),
            copier: a(6) as u64,
            // A lone `ret`: 8 bytes copied have nothing to undo.
            defaire: (base + 0x4380) as u64,
        }
    }
}

/// The hooks, after `mouselook`'s on the menus. Any refusal leaves the menus'
/// mouse as before the switch.
///
/// # Safety
/// As `mouselook::install`: the image of its build, before the title runs.
pub(crate) unsafe fn installer(base: usize) {
    if !actif() {
        return;
    }
    // SAFETY: inside the image of that build.
    let meme = |rva: usize, octets: &[u8]| unsafe {
        std::slice::from_raw_parts((base + rva) as *const u8, octets.len()) == octets
    };
    let appel = |site: usize| {
        // SAFETY: as above.
        let code = unsafe { std::slice::from_raw_parts((base + site) as *const u8, 5) };
        callhook::is_call_to(code, base + site, base + VUE_MISE_A_JOUR)
    };
    // All of it before the first hook goes in: one byte amiss, and none does.
    let autre = ROUTINES
        .iter()
        .map(|(rva, debut)| (*rva, &debut[..]))
        .chain([
            (0x4380, &[0xc3][..]),
            (COUCHES_CREEES, &COUCHES_CREEES_DEBUT[..]),
            (COUCHES_DETRUITES, &COUCHES_DETRUITES_DEBUT[..]),
            (TRAVAIL, &TRAVAIL_DEBUT[..]),
        ])
        .find(|(rva, debut)| !meme(*rva, debut))
        .map(|(rva, _)| rva)
        .or_else(|| [VUE_EN_LIGNE, VUE_EN_TRAVAUX].into_iter().find(|site| !appel(*site)));
    if let Some(rva) = autre {
        tracing::warn!("menu mouse (HNH, LARP_HNH_SOURIS_MENUS): off, {rva:#x} is not the code expected; as before");
        return;
    }
    // SAFETY: checked above.
    let _ = JEU.set(unsafe { jeu(base) });
    // SAFETY: the title does not run yet; each entry's bytes and the call are
    // compared first.
    let mis = unsafe {
        callhook::hook_entry(base + COUCHES_DETRUITES, &COUCHES_DETRUITES_DEBUT, couches_detruites)
            .and_then(|()| callhook::hook_entry(base + COUCHES_CREEES, &COUCHES_CREEES_DEBUT, couches_creees))
            .and_then(|()| callhook::redirect_call(base + VUE_EN_LIGNE, base + VUE_MISE_A_JOUR, vue_en_ligne))
            .and_then(|()| callhook::redirect_call(base + VUE_EN_TRAVAUX, base + VUE_MISE_A_JOUR, vue_en_travaux))
    };
    match mis {
        Ok(()) => {
            EN_PLACE.store(true, Release);
            match dossier_du_releve() {
                Some(d) => tracing::info!(
                    "menu mouse (HNH, LARP_HNH_SOURIS_MENUS): on; the arrow selects, a click presses only what is under \
                     it; surveys of {RELEVES} menus at most in {}",
                    d.display()
                ),
                None => tracing::info!(
                    "menu mouse (HNH, LARP_HNH_SOURIS_MENUS): on; the arrow selects, a click presses only what is under it"
                ),
            }
        }
        Err(e) => tracing::warn!("menu mouse (HNH, LARP_HNH_SOURIS_MENUS): off ({e}); as before"),
    }
}

#[cfg(test)]
#[path = "hnh_souris_essais.rs"]
mod tests;
