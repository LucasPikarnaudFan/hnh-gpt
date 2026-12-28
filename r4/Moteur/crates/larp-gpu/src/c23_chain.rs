//! C23 A3. Chronologie locale expérimentale, sans lecture GPU supplémentaire.
//! Les appels de la sonde ne remplacent aucun test de disponibilité du moteur.
use std::{
    cell::Cell,
    collections::hash_map::RandomState,
    hash::BuildHasher,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::Instant,
};

#[inline]
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    crate::c23_gate::active() && *ON.get_or_init(|| std::env::var("LARP_HNH_C23_CHAIN").as_deref() == Ok("1"))
}

fn ordinal() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Relaxed)
}

thread_local! {
    static THREAD: u64 = ordinal();
    static FIFO: Cell<u64> = const { Cell::new(0) };
    static SUBMIT: Cell<u64> = const { Cell::new(0) };
}
fn thread() -> u64 {
    THREAD.with(|v| *v)
}

#[inline]
pub(crate) fn ticket() -> u64 {
    if enabled() { FIFO.get() } else { 0 }
}

pub(crate) struct Scope(&'static std::thread::LocalKey<Cell<u64>>, u64);

impl Drop for Scope {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

pub(crate) fn taking(ticket: u64, queued: Instant) -> Option<Scope> {
    enabled().then(|| {
        let guard = Scope(&FIFO, FIFO.replace(ticket));
        push(2, [ns(queued), 0, 0, 0, 0, 0, 0, 0]);
        guard
    })
}

pub(crate) fn submitting(id: u64) -> Option<Scope> {
    enabled().then(|| Scope(&SUBMIT, SUBMIT.replace(id)))
}

fn ns(at: Instant) -> u64 {
    static BASE: OnceLock<Instant> = OnceLock::new();
    let base = *BASE.get_or_init(|| at);
    at.checked_duration_since(base)
        .map_or(0, |v| v.as_nanos() as u64 + 1)
}

#[inline]
pub(crate) fn now() -> u64 {
    if enabled() { ns(Instant::now()) } else { 0 }
}

const CAP: usize = 4096;
const CHUNK: usize = 8;
type Row = [u64; 12];

struct Pipe {
    session: u64,
    lost: AtomicU64,
    packet: AtomicU64,
    send: SyncSender<Row>,
    read: Mutex<Receiver<Row>>,
}

fn pipe() -> &'static Pipe {
    static PIPE: OnceLock<Pipe> = OnceLock::new();
    PIPE.get_or_init(|| {
        let (send, read) = sync_channel(CAP);
        Pipe {
            session: RandomState::new().hash_one(0_u64).max(1),
            lost: AtomicU64::new(0),
            packet: AtomicU64::new(1),
            send,
            read: Mutex::new(read),
        }
    })
}

// Champs fixes. Aucun nom, adresse, TID, chemin ou contenu de commande.
fn push(kind: u64, payload: [u64; 8]) {
    if !enabled() { return; }
    let mut row = [
        kind,
        ns(Instant::now()),
        thread(),
        FIFO.get(),
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    row[4..].copy_from_slice(&payload);
    let dst = pipe();
    if dst.send.try_send(row).is_err() {
        dst.lost.fetch_add(1, Relaxed);
    }
}

pub(crate) fn queued(ticket: u64, at: Instant) {
    if enabled() {
        push(1, [ticket, ns(at), 0, 0, 0, 0, 0, 0]);
    }
}

pub(crate) fn completed(end: u64) {
    if end != 0 {
        push(3, [end, 0, 0, 0, 0, 0, 0, 0]);
    }
}

pub(crate) fn drain(why: u8, first: u64, target: u64, start: u64, calls: u64) {
    if start != 0 {
        push(4, [u64::from(why), first, target, start, calls, 0, 0, 0]);
    }
}

// Un numéro moteur est publié après l'incrément existant. En mode direct,
// les bornes FIFO sont relues de part et d'autre du drain, sans le prolonger.
pub(crate) fn frame(frame: u64, before: u64, after: u64) {
    crate::c23_gate::poll();
    if !enabled() {
        return;
    }
    push(5, [frame, before, after, 0, 0, 0, 0, 0]);
    let dst = pipe();
    let Ok(reader) = dst.read.try_lock() else {
        return;
    };
    let mut batch = [[0; 12]; CHUNK];
    for _ in 0..(CAP / CHUNK) {
        let mut count = 0;
        for row in &mut batch {
            let Ok(r) = reader.try_recv() else { break };
            *row = r;
            count += 1;
        }
        if count == 0 {
            break;
        }
        let seq = dst.packet.fetch_add(1, Relaxed);
        tracing::info!(
            "hnh c23 chain v=1 session={} packet={} lost={} rows={:?}",
            dst.session,
            seq,
            dst.lost.load(Relaxed),
            &batch[..count]
        );
        if count < CHUNK {
            break;
        }
    }
}

// Une instance par nouvel enregistrement HNH. Les ID ne suivent jamais les
// pointeurs réutilisés. Aucun événement par dessin ou fragment de commande.
// A1. Aucun compteur initialisé en jeu ordinaire. Le booléen immuable
// distingue le mode témoin forcé et laisse une niche pour Option.
pub(crate) struct Recording(Option<Counters>);

#[derive(Default)]
pub(crate) struct Counters {
    live: bool,
    id: u64,
    producer: u64,
    born: u64,
    close: AtomicU64,
    closer: AtomicU64,
    calls: AtomicU64,
    words: AtomicU64,
    finished: AtomicU64,
    translator: AtomicU64,
    waited: AtomicBool,
}

impl Recording {
    #[inline]
    pub(crate) fn new() -> Self {
        static EAGER: OnceLock<bool> = OnceLock::new();
        if enabled() {
            let id = ordinal();
            Self(Some(Counters {
                live: id != 0,
                id,
                producer: thread(),
                born: now(),
                ..Counters::default()
            }))
        } else if *EAGER.get_or_init(|| std::env::var("HNH_PC43_C23_LAZY").as_deref() == Ok("0")) {
            Self(Some(Counters::default()))
        } else {
            Self(None)
        }
    }

    pub(crate) fn hand(&self, words: usize) {
        if let Some(row) = &self.0 && row.live {
            row.words.fetch_add(words as u64, Relaxed);
        }
    }

    pub(crate) fn close(&self) {
        if let Some(row) = &self.0 && row.live {
            row.closer.store(thread(), Relaxed);
            row.close.store(now(), Relaxed);
        }
    }

    pub(crate) fn translated(&self, calls: u64) {
        if let Some(row) = &self.0 && row.live {
            row.calls.fetch_add(calls, Relaxed);
        }
    }

    pub(crate) fn publishing(&self) {
        if let Some(row) = &self.0 && row.live {
            row.translator.store(thread(), Relaxed);
            row.finished.store(now(), Relaxed);
        }
    }

    pub(crate) fn wait(
        &self,
        start: u64,
        returned: u64,
        signalled: bool,
        done: bool,
        pending: usize,
        timeout_us: u64,
        rank: u64,
    ) {
        // Un lot né avant l’armement reste sans identifiant, mais son
        // attente observée après armement doit toujours être publiée.
        let id = self.0.as_ref().map_or(0, |row| {
            row.waited.store(true, Relaxed);
            row.id
        });
        push(
            6,
            [
                id,
                start,
                returned,
                u64::from(signalled),
                u64::from(done),
                pending as u64,
                timeout_us,
                rank,
            ],
        );
    }

    // Après lecture acquire du drapeau done, avant détachement, sur le
    // chemin des listes closes. Détail systématique des attentes et 1/32
    // des valeurs de presented() observées, hors association par proximité.
    #[inline]
    pub(crate) fn visible(&self, detail: bool) -> Option<&Counters> {
        self.0.as_ref().filter(|row| row.live && (detail || row.waited.load(Relaxed)))
    }
}

impl Counters {
    pub(crate) fn resolve(&self, slot: usize, chunks: u64) {
        push(
            7,
            [
                self.id,
                slot as u64,
                self.producer,
                self.born,
                self.closer.load(Relaxed),
                self.close.load(Relaxed),
                self.translator.load(Relaxed),
                self.finished.load(Relaxed),
            ],
        );
        push(
            8,
            [
                self.id,
                slot as u64,
                self.calls.load(Relaxed),
                self.words.load(Relaxed),
                chunks,
                0,
                0,
                0,
            ],
        );
    }

    pub(crate) fn part(&self, tag: &AtomicU64, host_id: u64, slot: usize, rank: usize) {
        tag.store(self.id, Relaxed);
        push(9, [self.id, host_id, slot as u64, rank as u64, 0, 0, 0, 0]);
    }
}

pub(crate) fn batch(
    t0: Instant,
    closed: std::time::Duration,
    start: u64,
    slots: usize,
    incomplete: usize,
    waits: u64,
    detail: bool,
) {
    if enabled() {
        push(
            10,
            [
                ns(t0),
                closed.as_nanos() as u64,
                start,
                slots as u64,
                incomplete as u64,
                waits,
                u64::from(detail),
                0,
            ],
        );
    }
}

// Une dépendance n'est publiée qu'après succès du Wait déjà présent.
pub(crate) fn dependency(queue: usize, other: usize, value: u64, reason: usize) {
    if enabled() {
        push(
            11,
            [
                SUBMIT.get(),
                queue as u64,
                other as u64,
                value,
                reason as u64,
                0,
                0,
                0,
            ],
        );
    }
}

pub(crate) fn sent(
    id: u64,
    queue: usize,
    fence: u64,
    ready: u64,
    issued: u64,
    own: bool,
    count: usize,
    locked: Instant,
    started: Instant,
    prepared: Instant,
    after: [u64; 2],
) {
    push(
        12,
        [
            id,
            queue as u64,
            fence,
            ready,
            issued,
            u64::from(own),
            count as u64,
            ns(prepared),
        ],
    );
    push(
        13,
        [id, ns(locked), ns(started), after[0], after[1], 0, 0, 0],
    );
}

pub(crate) fn run(id: u64, index: usize, host_id: u64, tag: &AtomicU64) {
    let recording = tag.load(Relaxed);
    if recording != 0 {
        push(14, [id, index as u64, host_id, recording, 0, 0, 0, 0]);
    }
}

pub(crate) fn landed(id: u64, queue: usize, fence: u64, observed: Instant) {
    if enabled() {
        push(15, [id, queue as u64, fence, ns(observed), 0, 0, 0, 0]);
    }
}
