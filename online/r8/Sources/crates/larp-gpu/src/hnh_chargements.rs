//! HNH build, fluidity team (14 Dec 2026), G0 of the loading work (chantier 3
//! of `PLAN-3-JOURS.md`): `LARP_HNH_SONDE_CHARGEMENTS`, off by default.
//! Without it this build does what `hnh-vodka-071` does; each call site
//! below then costs one load of a value set once.
//!
//! **Why.** Sixteen of the twenty freezes of 100 ms or more in 134 minutes
//! of play (13 Dec 2026) are place loads: one frame of 105 to 209 ms, a
//! little over half of its excess in the layer's preparation, the rest time
//! no counter of the layer sees. During them the DirectStorage workers
//! decompress up to eight times their usual load. Whether the title then
//! waits for our reads or our decompression needs a trace with
//! administrator rights (WPR), unless the layer counts it itself: the
//! title's reads and its decompression are ours to serve (`larp-hle`'s
//! `dstorage` and `files` modules), and so are its waits for them.
//!
//! **What.** By thread, without a lock or an allocation on the hot path (a
//! slot of relaxed atomic counters per thread that comes here, [`FILS`] at
//! most):
//! - the bytes read from files and the time reading them: by the
//!   DirectStorage workers (the sources of requests), and by the title's
//!   own synchronous reads (`ReadFile`, `fread`), which its thread waits for;
//! - each worker's time inflating (zlib) and unpacking (BCPack), and its
//!   requests with their whole time;
//! - the time a title thread waits for a request we serve: its loop that
//!   polls a status entry and sleeps (`IsComplete` pending, `Sleep`,
//!   `IsComplete` again: [`ds_sondage`], [`sommeil`]), a full queue it
//!   cannot add to, a queue it closes;
//! - over all queues: the most requests waiting for a worker (at a Submit),
//!   the most running at once, and each status entry's time from the
//!   title's Submit to its writing (a batch's time).
//!
//! The threads are told apart by what they do here (the roles, [`ROLES`])
//! and by their thread id, which the bench's thread table also has
//! (`processeur.fils.csv`).
//!
//! **The lines** (INFO, read by `chargements.py`, beside the study's
//! scripts in `journal\atelier\plan\un-pourcent-bas-scripts`):
//! `hnh chargement image dt_ms=...` after the hitch line of each frame of
//! at least the threshold (none while the start-up builds pipelines, as for
//! the hitch line), and `hnh chargement 5s duree_s=... images=...` every
//! five seconds; the fields are those of [`champs`]. The hitch line itself
//! is left as it is.
//!
//! **Values.** Unset, empty, `0`, `off`, `false`, `no`: off. `1`, `on`,
//! `true`, `yes`: on, a line for each frame of 100 ms or more. A whole
//! number from 20 to 10000: on, that threshold in ms (35 also gives the
//! slow frames of the 1 % low their own line). Anything else warns and is
//! off.
//!
//! Part of the HNH build, on VODKA (skuza) and larp, GPL-3.0-or-later.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The switch.
const SWITCH: &str = "LARP_HNH_SONDE_CHARGEMENTS";

/// The frame line's threshold with an on word.
const SEUIL_DEFAUT_MS: u32 = 100;

/// The threshold `raw` asks for, in ms (0: off); `None` for a value that is
/// neither an on word, an off word nor a threshold.
fn parse(raw: Option<&str>) -> Option<u32> {
    let Some(raw) = raw else { return Some(0) };
    let value = raw.trim().to_ascii_lowercase();
    match value.as_str() {
        "" | "0" | "off" | "false" | "no" => Some(0),
        "1" | "on" | "true" | "yes" => Some(SEUIL_DEFAUT_MS),
        _ => value.parse::<u32>().ok().filter(|ms| (20..=10_000).contains(ms)),
    }
}

/// The frame line's threshold in ms; 0 when the probe is off.
fn seuil_ms() -> u32 {
    static SEUIL: OnceLock<u32> = OnceLock::new();
    *SEUIL.get_or_init(|| {
        let raw = std::env::var(SWITCH).ok();
        let ms = parse(raw.as_deref()).unwrap_or_else(|| {
            tracing::warn!(
                value = raw.as_deref().unwrap_or(""),
                "{SWITCH}: expected 1, on, true, yes, 0, off, false, no or a threshold from 20 to 10000 ms; off"
            );
            0
        });
        if ms > 0 {
            // The clock's origin, before any count takes the time.
            let _ = ns();
        }
        ms
    })
}

/// Whether the probe is on.
#[inline]
pub fn on() -> bool {
    seuil_ms() != 0
}

/// Nanoseconds since the probe's clock began, plus one: never 0, which the
/// starts below keep for "not timed".
fn ns() -> u64 {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}

// A thread's counters, each summed since the start.
/// Bytes a DirectStorage worker read from files (the sources of requests).
const DS_LU_OCTETS: usize = 0;
/// Its nanoseconds reading them.
const DS_LU_NS: usize = 1;
/// The title's own file reads (`ReadFile`, `fread`), their bytes and their
/// nanoseconds: its thread waits for each.
const FIC_N: usize = 2;
const FIC_OCTETS: usize = 3;
const FIC_NS: usize = 4;
/// A worker's nanoseconds inflating zlib streams and unpacking BCPack.
const INFLATE_NS: usize = 5;
const BCPACK_NS: usize = 6;
/// A worker's requests, and their nanoseconds from start to end (read,
/// decode, write, the mip landing).
const REQ_N: usize = 7;
const REQ_NS: usize = 8;
/// A title thread's nanoseconds waiting for us: in its loop polling a
/// status entry, at a full queue, at a queue it closes.
const ATT_DS_NS: usize = 9;
const ATT_PLEINE_NS: usize = 10;
const ATT_FERME_NS: usize = 11;
/// Its polls of a status entry that found it pending.
const SONDAGES: usize = 12;
const N: usize = 13;

// What a thread does here (its role bits).
/// Counts the title's frames (the frame meter's present).
const R_IMAGE: u32 = 1;
/// Makes the title's `ExecuteCommandLists` or its present.
const R_ENVOI: u32 = 2;
/// Polls a DirectStorage status entry.
const R_SONDE: u32 = 4;
/// Reads files for the title (`ReadFile`, `fread`).
const R_FICHIER: u32 = 8;
/// A DirectStorage worker.
const R_OUVRIER: u32 = 16;
/// Waited at a full queue or at a queue it closed.
const R_PLEINE: u32 = 32;
/// The roles' letters in the lines.
const ROLES: [(u32, char); 6] =
    [(R_IMAGE, 'P'), (R_ENVOI, 'E'), (R_SONDE, 'S'), (R_FICHIER, 'F'), (R_OUVRIER, 'W'), (R_PLEINE, 'Q')];

/// A thread's slot: its id (0 for the last slot, which the threads past
/// the others share), its roles and its counters.
struct Fil {
    tid: AtomicU32,
    role: AtomicU32,
    c: [AtomicU64; N],
}

/// Slots at most.
const FILS: usize = 64;

static TABLE: [Fil; FILS] = [const {
    Fil { tid: AtomicU32::new(0), role: AtomicU32::new(0), c: [const { AtomicU64::new(0) }; N] }
}; FILS];

/// Slots handed out (past [`FILS`]: the last one is shared).
static PRIS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// This thread's slot, once it has one.
    static MOI: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// This thread's slot, taken the first time.
fn fil() -> &'static Fil {
    let at = MOI.get();
    if at != usize::MAX {
        return &TABLE[at];
    }
    let at = PRIS.fetch_add(1, Relaxed).min(FILS - 1);
    if at < FILS - 1 {
        // SAFETY: plain call.
        TABLE[at].tid.store(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }, Relaxed);
    }
    MOI.set(at);
    &TABLE[at]
}

fn ajoute(fil: &Fil, k: usize, v: u64) {
    if v > 0 {
        fil.c[k].fetch_add(v, Relaxed);
    }
}

fn role(fil: &Fil, bit: u32) {
    if fil.role.load(Relaxed) & bit == 0 {
        fil.role.fetch_or(bit, Relaxed);
    }
}

// Over all threads, summed since the start.
/// Status entries written, and their nanoseconds from the title's Submit.
static LOTS_N: AtomicU64 = AtomicU64::new(0);
static LOTS_NS: AtomicU64 = AtomicU64::new(0);
/// Nanoseconds in which at least one title thread waited for us (the union
/// of the waits of [`ATT_DS_NS`], [`ATT_PLEINE_NS`], [`ATT_FERME_NS`] and
/// [`FIC_NS`]), and where the last of them ended.
static UNION_NS: AtomicU64 = AtomicU64::new(0);
static UNION_FIN: AtomicU64 = AtomicU64::new(0);
// The most since the frame line took them.
static LOT_MAX_NS: AtomicU64 = AtomicU64::new(0);
static FILE_MAX: AtomicU64 = AtomicU64::new(0);
static EN_COURS_MAX: AtomicU64 = AtomicU64::new(0);
/// Requests running now.
static EN_COURS: AtomicU64 = AtomicU64::new(0);

/// Adds the wait `[debut, fin]` to the union `union`, `fin_atom` being where
/// the waits added so far end. The waits come in as they end, about in
/// order; one that ends before the last end adds nothing (a lower bound).
fn unir(fin_atom: &AtomicU64, union: &AtomicU64, debut: u64, fin: u64) {
    let mut avant = fin_atom.load(Relaxed);
    loop {
        if fin <= avant {
            return;
        }
        match fin_atom.compare_exchange_weak(avant, fin, Relaxed, Relaxed) {
            Ok(_) => {
                union.fetch_add(fin - debut.max(avant), Relaxed);
                return;
            }
            Err(now) => avant = now,
        }
    }
}

/// A title thread waited for us from `debut` to `fin`.
fn attente_jeu(debut: u64, fin: u64) {
    unir(&UNION_FIN, &UNION_NS, debut, fin);
}

// The title's loop that polls a status entry and sleeps.

/// A `Sleep` that begins this soon after a poll that found its entry
/// pending is that poll's loop...
const APRES_SONDAGE_NS: u64 = 1_000_000;
/// ...when the next poll of the entry comes this soon after it returned.
const APRES_SOMMEIL_NS: u64 = 2_000_000;

/// The entry this thread last found pending (0: none), when, and when the
/// one `Sleep` after it returned (0: none yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Boucle {
    cle: usize,
    sonde: u64,
    retour: u64,
}

const LIBRE: Boucle = Boucle { cle: 0, sonde: 0, retour: 0 };

thread_local! {
    static BOUCLE: Cell<Boucle> = const { Cell::new(LIBRE) };
}

/// A poll of `cle` at `maintenant` (`fini`: complete): the loop's state
/// after it, and the wait it closes (from the poll before to this one, a
/// `Sleep` of the loop between them).
fn apres_sondage(b: Boucle, cle: usize, fini: bool, maintenant: u64) -> (Boucle, Option<(u64, u64)>) {
    let attendu = (b.cle == cle && b.retour != 0 && maintenant.saturating_sub(b.retour) <= APRES_SOMMEIL_NS)
        .then_some((b.sonde, maintenant));
    let suite = if fini { LIBRE } else { Boucle { cle, sonde: maintenant, retour: 0 } };
    (suite, attendu)
}

/// Whether a `Sleep` beginning at `debut` belongs to the loop `b`; if not,
/// the loop is given up (something else ran between).
fn sommeil_de_boucle(b: Boucle, debut: u64) -> bool {
    b.cle != 0 && b.retour == 0 && debut.saturating_sub(b.sonde) <= APRES_SONDAGE_NS
}

/// The title polled the status entry `cle` (its array and index, never 0)
/// and found it complete or not.
pub fn ds_sondage(cle: usize, fini: bool) {
    if !on() {
        return;
    }
    let maintenant = ns();
    let (suite, attendu) = apres_sondage(BOUCLE.get(), cle, fini, maintenant);
    BOUCLE.set(suite);
    if attendu.is_none() && fini {
        return;
    }
    let f = fil();
    if !fini {
        role(f, R_SONDE);
        ajoute(f, SONDAGES, 1);
    }
    if let Some((debut, fin)) = attendu {
        ajoute(f, ATT_DS_NS, fin - debut);
        attente_jeu(debut, fin);
    }
}

/// The title's `Sleep`, made by `sleep`: timed when it is the one of a
/// loop polling a status entry.
#[inline]
pub fn sommeil<R>(sleep: impl FnOnce() -> R) -> R {
    if !on() {
        return sleep();
    }
    let b = BOUCLE.get();
    if b.cle == 0 {
        return sleep();
    }
    if !sommeil_de_boucle(b, ns()) {
        BOUCLE.set(LIBRE);
        return sleep();
    }
    let r = sleep();
    BOUCLE.set(Boucle { retour: ns(), ..b });
    r
}

// The workers.

/// A DirectStorage worker begins.
pub fn ouvrier() {
    if on() {
        role(fil(), R_OUVRIER);
    }
}

/// A worker starts a request: the start to give [`ds_fin`] (0: off).
pub fn ds_debut() -> u64 {
    if !on() {
        return 0;
    }
    let running = EN_COURS.fetch_add(1, Relaxed) + 1;
    EN_COURS_MAX.fetch_max(running, Relaxed);
    ns()
}

/// The request started at `debut` ([`ds_debut`]) has run.
pub fn ds_fin(debut: u64) {
    if debut == 0 {
        return;
    }
    let _ = EN_COURS.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1));
    let f = fil();
    ajoute(f, REQ_N, 1);
    ajoute(f, REQ_NS, ns().saturating_sub(debut));
}

/// Runs `f` and charges its time to this thread's counter `k`.
fn chrono<R>(k: usize, f: impl FnOnce() -> R) -> R {
    if !on() {
        return f();
    }
    let debut = Instant::now();
    let r = f();
    ajoute(fil(), k, debut.elapsed().as_nanos() as u64);
    r
}

/// A worker reads `octets` of a request's source from its file, by `read`.
#[inline]
pub fn ds_lecture<R>(octets: usize, read: impl FnOnce() -> R) -> R {
    if !on() {
        return read();
    }
    let r = chrono(DS_LU_NS, read);
    ajoute(fil(), DS_LU_OCTETS, octets as u64);
    r
}

/// A worker inflates a zlib stream, by `f`.
#[inline]
pub fn ds_inflate<R>(f: impl FnOnce() -> R) -> R {
    chrono(INFLATE_NS, f)
}

/// A worker unpacks BCPack data, by `f`.
#[inline]
pub fn ds_bcpack<R>(f: impl FnOnce() -> R) -> R {
    chrono(BCPACK_NS, f)
}

/// The title submitted a status entry: when, for [`lot_ecrit`] (0: off).
pub fn lot_soumis() -> u64 {
    if on() { ns() } else { 0 }
}

/// The status entry submitted at `soumis` ([`lot_soumis`]) is written.
pub fn lot_ecrit(soumis: u64) {
    if soumis == 0 {
        return;
    }
    let d = ns().saturating_sub(soumis);
    LOTS_N.fetch_add(1, Relaxed);
    LOTS_NS.fetch_add(d, Relaxed);
    LOT_MAX_NS.fetch_max(d, Relaxed);
}

/// After a Submit, `en_attente` requests of all queues wait for a worker.
pub fn ds_file(en_attente: usize) {
    if on() {
        FILE_MAX.fetch_max(en_attente as u64, Relaxed);
    }
}

// The title's own waits.

/// A title thread begins a read of a file or a wait for a queue: the start
/// to give the end below (0: off).
pub fn debut() -> u64 {
    if on() { ns() } else { 0 }
}

/// The title's read of a file begun at `debut` brought `octets`.
pub fn fichier_fin(debut: u64, octets: u64) {
    if debut == 0 {
        return;
    }
    let fin = ns();
    let f = fil();
    role(f, R_FICHIER);
    ajoute(f, FIC_N, 1);
    ajoute(f, FIC_OCTETS, octets);
    ajoute(f, FIC_NS, fin.saturating_sub(debut));
    attente_jeu(debut, fin);
}

/// The title's thread waited from `debut` at a full queue (`fermeture`:
/// at a queue it closes, for the reads already running).
pub fn file_fin(debut: u64, fermeture: bool) {
    if debut == 0 {
        return;
    }
    let fin = ns();
    let f = fil();
    role(f, R_PLEINE);
    ajoute(f, if fermeture { ATT_FERME_NS } else { ATT_PLEINE_NS }, fin.saturating_sub(debut));
    attente_jeu(debut, fin);
}

/// The title's thread makes one of its frame's calls (`envoi`: an
/// `ExecuteCommandLists` or its present).
pub(crate) fn appel(envoi: bool) {
    if envoi && on() {
        role(fil(), R_ENVOI);
    }
}

// The lines.

/// The counters at one time: each slot's, and [`LOTS_N`], [`LOTS_NS`],
/// [`UNION_NS`].
#[derive(Clone, Copy)]
struct Cliche {
    fils: [[u64; N]; FILS],
    glob: [u64; 3],
}

const VIDE: Cliche = Cliche { fils: [[0; N]; FILS], glob: [0; 3] };

impl Cliche {
    fn lire(n: usize) -> Cliche {
        let mut c = VIDE;
        for (row, fil) in c.fils.iter_mut().zip(&TABLE).take(n) {
            *row = fil.c.each_ref().map(|v| v.load(Relaxed));
        }
        c.glob = [LOTS_N.load(Relaxed), LOTS_NS.load(Relaxed), UNION_NS.load(Relaxed)];
        c
    }
}

/// The frame lines' state, kept by the thread that counts the frames.
struct Etat {
    /// The frame before's present.
    avant: Option<Instant>,
    /// The last five-second line, and the frames since.
    depuis: Option<Instant>,
    images: u64,
    /// The counters at the frame before's end, and at the last five-second
    /// line.
    image: Cliche,
    cinq: Cliche,
    /// The most since the last five-second line: a batch's ns, requests
    /// waiting, requests running.
    max_cinq: [u64; 3],
    dit: bool,
}

static ETAT: Mutex<Etat> = Mutex::new(Etat {
    avant: None,
    depuis: None,
    images: 0,
    image: VIDE,
    cinq: VIDE,
    max_cinq: [0; 3],
    dit: false,
});

/// The five-second line's period.
const CINQ: Duration = Duration::from_secs(5);

/// The frame meter counts a frame presented at `maintenant` (the hitch
/// line's own time): the frame's line if it took the threshold or more,
/// and the five-second line when it is due.
pub(crate) fn frame(maintenant: Instant) {
    let seuil = seuil_ms();
    if seuil == 0 {
        return;
    }
    role(fil(), R_IMAGE);
    let n = PRIS.load(Relaxed).min(FILS);
    let cur = Cliche::lire(n);
    let maxima = [
        LOT_MAX_NS.swap(0, Relaxed),
        FILE_MAX.swap(0, Relaxed),
        EN_COURS_MAX.swap(EN_COURS.load(Relaxed), Relaxed),
    ];
    // Keep counters and maxima frame-accurate. Resolve labels only for a
    // logged frame or summary, and reuse them if both occur together.
    let labels = std::cell::LazyCell::new(|| {
        let mut roles = [0; FILS];
        let mut tids = [0; FILS];
        for i in 0..n {
            roles[i] = TABLE[i].role.load(Relaxed);
            tids[i] = TABLE[i].tid.load(Relaxed);
        }
        (roles, tids)
    });
    let demarrage = crate::pipeline::startup_active();
    let mut etat = ETAT.lock().unwrap_or_else(|e| e.into_inner());
    if !std::mem::replace(&mut etat.dit, true) {
        tracing::info!(
            "hnh chargement: sonde des chargements allumee ({SWITCH}, HNH, G0) : une ligne \"hnh chargement image\" pour \
             chaque image de {seuil} ms ou plus, une ligne \"hnh chargement 5s\" toutes les 5 s"
        );
    }
    let dt = etat.avant.replace(maintenant).map(|avant| maintenant.saturating_duration_since(avant));
    etat.images += 1;
    for (most, now) in etat.max_cinq.iter_mut().zip(maxima) {
        *most = (*most).max(now);
    }
    if let Some(dt) = dt
        && dt >= Duration::from_millis(u64::from(seuil))
        && !demarrage
    {
        tracing::info!(
            "hnh chargement image dt_ms={:.1} {}",
            dt.as_secs_f64() * 1e3,
            champs(&cur, &etat.image, n, &labels.0, &labels.1, maxima, demarrage)
        );
    }
    etat.image = cur;
    let depuis = *etat.depuis.get_or_insert(maintenant);
    let duree = maintenant.saturating_duration_since(depuis);
    if duree >= CINQ {
        tracing::info!(
            "hnh chargement 5s duree_s={:.2} images={} {}",
            duree.as_secs_f64(),
            etat.images,
            champs(&cur, &etat.cinq, n, &labels.0, &labels.1, etat.max_cinq, demarrage)
        );
        etat.cinq = cur;
        etat.max_cinq = [0; 3];
        etat.images = 0;
        etat.depuis = Some(maintenant);
    }
}

/// The fields of a line, from the counters `avant` to `cur`, over the `n`
/// slots in use with their roles and thread ids, and the most of a batch's
/// ns, requests waiting and requests running (`maxima`). All times are sums
/// over threads (those of threads that ran at once add up), except
/// `attente_jeu_ms`:
/// - `demarrage`: 1 while the start-up builds pipelines;
/// - `lu_mo`, `lu_ms`: read from files for the title, MB and ms: by the
///   workers (`ds_lu_*`) and by the title itself (`fic_lu_*`, `fic_n`
///   reads; its thread waits for each);
/// - `inflate_ms`, `bcpack_ms`: the workers' decompression; `requetes`,
///   `ouvriers_ms`: their requests and their whole time;
/// - `lots`, `lot_moy_ms`, `lot_max_ms`: status entries written, from the
///   title's Submit to the writing (a batch);
/// - `attente_ds_ms`, `sondages`: the title's loops polling a status entry,
///   their time and their pending polls; `attente_pleine_ms`,
///   `attente_fermeture_ms`: its waits at a full queue, at a queue it closes;
/// - `attente_jeu_ms`: the time at least one title thread waited for us
///   (those loops and waits, and its own file reads; a lower bound);
///   `attente_jeu_max_ms`: the most of one thread; `attente_image_ms`: of
///   the threads that count the frames or make the title's submissions and
///   presents (roles P and E);
/// - `file_max`, `en_cours_max`: requests waiting for a worker after a
///   Submit, running at once;
/// - `fils`: last, the threads with counts, `|` between them: roles (P
///   frames, E submissions and presents, S polls, F file reads, W worker,
///   Q full or closing queue), `.`, thread id (0: threads past the 64th),
///   `:`, then `,` between those of `dslu` `dsms` `fic` `ficmo` `ficms`
///   `inf` `bcp` `req` `reqms` `ads` `apl` `afe` (MB, ms or a count) `son`
///   (polls) that are not 0.
fn champs(cur: &Cliche, avant: &Cliche, n: usize, roles: &[u32; FILS], tids: &[u32; FILS], maxima: [u64; 3], demarrage: bool) -> String {
    use std::fmt::Write;
    let d = |i: usize, k: usize| cur.fils[i][k].saturating_sub(avant.fils[i][k]);
    let somme = |k: usize| (0..n).map(|i| d(i, k)).sum::<u64>();
    let ms = |ns: u64| ns as f64 / 1e6;
    let mo = |octets: u64| octets as f64 / 1e6;
    let attente = |i: usize| d(i, ATT_DS_NS) + d(i, ATT_PLEINE_NS) + d(i, ATT_FERME_NS) + d(i, FIC_NS);
    let jeu = |i: &usize| roles[*i] & R_OUVRIER == 0;
    let max_jeu = (0..n).filter(jeu).map(attente).max().unwrap_or(0);
    let image = (0..n).filter(jeu).filter(|&i| roles[i] & (R_IMAGE | R_ENVOI) != 0).map(attente).sum::<u64>();
    let g = |k: usize| cur.glob[k].saturating_sub(avant.glob[k]);
    let (lots, lots_ns, union) = (g(0), g(1), g(2));
    let mut fils = String::new();
    for i in 0..n {
        if (0..N).all(|k| d(i, k) == 0) {
            continue;
        }
        if !fils.is_empty() {
            fils.push('|');
        }
        for (bit, letter) in ROLES {
            if roles[i] & bit != 0 {
                fils.push(letter);
            }
        }
        let _ = write!(fils, ".{}:", tids[i]);
        let mut first = true;
        let mut put = |key: &str, value: String| {
            let _ = write!(fils, "{}{key}={value}", if first { "" } else { "," });
            first = false;
        };
        for (k, key, scale) in [
            (DS_LU_OCTETS, "dslu", 0),
            (DS_LU_NS, "dsms", 1),
            (FIC_N, "fic", 2),
            (FIC_OCTETS, "ficmo", 0),
            (FIC_NS, "ficms", 1),
            (INFLATE_NS, "inf", 1),
            (BCPACK_NS, "bcp", 1),
            (REQ_N, "req", 2),
            (REQ_NS, "reqms", 1),
            (ATT_DS_NS, "ads", 1),
            (ATT_PLEINE_NS, "apl", 1),
            (ATT_FERME_NS, "afe", 1),
            (SONDAGES, "son", 2),
        ] {
            let v = d(i, k);
            if v > 0 {
                put(key, match scale {
                    0 => format!("{:.2}", mo(v)),
                    1 => format!("{:.1}", ms(v)),
                    _ => v.to_string(),
                });
            }
        }
    }
    let (ds_lu, ds_ms, fic_lu, fic_ms) = (somme(DS_LU_OCTETS), somme(DS_LU_NS), somme(FIC_OCTETS), somme(FIC_NS));
    format!(
        "demarrage={} lu_mo={:.2} lu_ms={:.1} ds_lu_mo={:.2} ds_lu_ms={:.1} fic_lu_mo={:.2} fic_lu_ms={:.1} fic_n={} \
         inflate_ms={:.1} bcpack_ms={:.1} requetes={} ouvriers_ms={:.1} lots={} lot_moy_ms={:.1} lot_max_ms={:.1} \
         attente_ds_ms={:.1} sondages={} attente_pleine_ms={:.1} attente_fermeture_ms={:.1} attente_jeu_ms={:.1} \
         attente_jeu_max_ms={:.1} attente_image_ms={:.1} file_max={} en_cours_max={} fils={}",
        u8::from(demarrage),
        mo(ds_lu + fic_lu),
        ms(ds_ms + fic_ms),
        mo(ds_lu),
        ms(ds_ms),
        mo(fic_lu),
        ms(fic_ms),
        somme(FIC_N),
        ms(somme(INFLATE_NS)),
        ms(somme(BCPACK_NS)),
        somme(REQ_N),
        ms(somme(REQ_NS)),
        lots,
        ms(lots_ns.checked_div(lots).unwrap_or(0)),
        ms(maxima[0]),
        ms(somme(ATT_DS_NS)),
        somme(SONDAGES),
        ms(somme(ATT_PLEINE_NS)),
        ms(somme(ATT_FERME_NS)),
        ms(union),
        ms(max_jeu),
        ms(image),
        maxima[1],
        maxima[2],
        if fils.is_empty() { "-" } else { &fils },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hnh_chargements_values() {
        assert_eq!(parse(None), Some(0));
        for off in ["", "0", "off", "False", " no "] {
            assert_eq!(parse(Some(off)), Some(0), "{off}");
        }
        for on in ["1", "on", "TRUE", "yes"] {
            assert_eq!(parse(Some(on)), Some(SEUIL_DEFAUT_MS), "{on}");
        }
        assert_eq!(parse(Some("35")), Some(35));
        assert_eq!(parse(Some("10000")), Some(10_000));
        for bad in ["19", "10001", "-5", "oui", "1.5"] {
            assert_eq!(parse(Some(bad)), None, "{bad}");
        }
    }

    const MS: u64 = 1_000_000;

    #[test]
    fn hnh_chargements_a_polling_loop_is_a_wait() {
        // Pending at 0, Sleep(1) from 0.01 to 1.1 ms, polled again at 1.12.
        let (b, w) = apres_sondage(LIBRE, 0x1000, false, MS);
        assert_eq!(w, None);
        assert!(sommeil_de_boucle(b, MS + MS / 100));
        let b = Boucle { retour: 2 * MS + MS / 10, ..b };
        let (b, w) = apres_sondage(b, 0x1000, false, 2 * MS + MS / 8);
        assert_eq!(w, Some((MS, 2 * MS + MS / 8)));
        // The last pass finds it complete: its wait counts, and the loop ends.
        assert!(sommeil_de_boucle(b, b.sonde + 1));
        let b = Boucle { retour: b.sonde + MS, ..b };
        let (b, w) = apres_sondage(b, 0x1000, true, b.retour + 1);
        assert_eq!(w, Some((2 * MS + MS / 8, 3 * MS + MS / 8 + 1)));
        assert_eq!(b, LIBRE);
    }

    #[test]
    fn hnh_chargements_other_work_is_not_a_wait() {
        let (b, _) = apres_sondage(LIBRE, 0x1000, false, MS);
        // A Sleep 3 ms after the pending poll: something else ran between.
        assert!(!sommeil_de_boucle(b, 4 * MS));
        // The next poll 5 ms after the Sleep returned: not the loop.
        let late = Boucle { retour: 2 * MS, ..b };
        assert_eq!(apres_sondage(late, 0x1000, false, 7 * MS).1, None);
        // Another entry, or no Sleep between: not a wait either.
        let slept = Boucle { retour: 2 * MS, ..b };
        assert_eq!(apres_sondage(slept, 0x2000, false, 2 * MS + 1).1, None);
        assert_eq!(apres_sondage(b, 0x1000, false, 2 * MS).1, None);
        // A second Sleep before the next poll gives the loop up.
        assert!(!sommeil_de_boucle(slept, 2 * MS + 1));
        // A complete entry on its first poll leaves no loop.
        assert_eq!(apres_sondage(LIBRE, 0x1000, true, MS), (LIBRE, None));
    }

    #[test]
    fn hnh_chargements_union_of_waits() {
        let (fin, union) = (AtomicU64::new(0), AtomicU64::new(0));
        unir(&fin, &union, 10, 20);
        unir(&fin, &union, 15, 30); // overlaps: 10 more
        unir(&fin, &union, 40, 45); // apart: 5 more
        unir(&fin, &union, 41, 44); // inside: nothing
        assert_eq!(union.load(Relaxed), 25);
        assert_eq!(fin.load(Relaxed), 45);
    }

    #[test]
    fn hnh_chargements_line_fields() {
        let mut avant = VIDE;
        let mut cur = VIDE;
        // A title thread polling (S) that also read a file, a worker, and
        // the submit thread (E) that waited at a full queue.
        cur.fils[0][ATT_DS_NS] = 95_200_000;
        cur.fils[0][SONDAGES] = 96;
        cur.fils[0][FIC_N] = 2;
        cur.fils[0][FIC_OCTETS] = 1_500_000;
        cur.fils[0][FIC_NS] = 3_000_000;
        cur.fils[1][DS_LU_OCTETS] = 45_000_000;
        cur.fils[1][DS_LU_NS] = 120_000_000;
        cur.fils[1][INFLATE_NS] = 310_000_000;
        cur.fils[1][REQ_N] = 812;
        cur.fils[1][REQ_NS] = 480_000_000;
        cur.fils[2][ATT_PLEINE_NS] = 4_000_000;
        cur.glob = [3, 300 * MS, 99 * MS];
        // What the line before had already counted.
        avant.fils[1][REQ_N] = 12;
        cur.fils[1][REQ_N] += 12;
        let mut roles = [0; FILS];
        roles[0] = R_SONDE | R_FICHIER;
        roles[1] = R_OUVRIER;
        roles[2] = R_ENVOI | R_PLEINE;
        let mut tids = [0; FILS];
        tids[..3].copy_from_slice(&[5812, 700, 900]);
        let line = champs(&cur, &avant, 3, &roles, &tids, [140 * MS, 640, 12], false);
        for part in [
            "demarrage=0 ",
            "lu_mo=46.50 ",
            "lu_ms=123.0 ",
            "ds_lu_mo=45.00 ",
            "fic_lu_mo=1.50 ",
            "fic_n=2 ",
            "inflate_ms=310.0 ",
            "requetes=812 ",
            "ouvriers_ms=480.0 ",
            "lots=3 lot_moy_ms=100.0 lot_max_ms=140.0 ",
            "attente_ds_ms=95.2 sondages=96 attente_pleine_ms=4.0 ",
            "attente_jeu_ms=99.0 attente_jeu_max_ms=98.2 attente_image_ms=4.0 ",
            "file_max=640 en_cours_max=12 ",
            "fils=SF.5812:fic=2,ficmo=1.50,ficms=3.0,ads=95.2,son=96|W.700:dslu=45.00,dsms=120.0,inf=310.0,req=812,reqms=480.0|EQ.900:apl=4.0",
        ] {
            assert!(line.contains(part), "{part} not in {line}");
        }
        let empty = champs(&VIDE, &VIDE, 3, &roles, &tids, [0; 3], true);
        assert!(empty.starts_with("demarrage=1 lu_mo=0.00 "), "{empty}");
        assert!(empty.ends_with(" fils=-"), "{empty}");
    }
}
