//! C23 A2. Agrégats des seuls compteurs déjà disponibles dans cardzones::report.
use super::{Gaps, Sum};
use std::collections::{HashMap, hash_map::RandomState};
use std::fmt::Write;
use std::hash::BuildHasher;
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering},
};

const MAX_KINDS: usize = 8192;
const MAX_BYTES: usize = 524288;
const MAX_REPORTS: u64 = 128;
const MAX_TRACE: usize = 16384;
const TOP: usize = 40;
const HOT: usize = 4;
const FAMILIES: usize = 26;
const GAPS: usize = 14;
const AFTER: usize = 24;
const READBACK: usize = 25;

// Clé du processus. Aucun libellé, pointeur ou identifiant d'origine exporté.
fn local_id(q: usize, name: &str) -> u64 {
    static KEY: OnceLock<RandomState> = OnceLock::new();
    KEY.get_or_init(RandomState::new).hash_one((q, name))
}

// Les indices et les unités du protocole v1 sont figés avec gpu_familles.py.
fn segment_family(name: &str) -> usize {
    match name {
        _ if name.starts_with("draws") => 0,
        _ if name == "dispatches" || name.starts_with("compute ") || name.contains("[compute ") => {
            1
        }
        super::START => 2,
        "layer: DLSS upscale" => 3,
        "layer: DLSS Ray Reconstruction" => 4,
        "layer: the present's copy" => 5,
        "layer: title's waits for earlier work, recorded again" => 6,
        "layer: title's barriers" => 7,
        "layer: texture uploads" | "layer: uploads into texture objects" => 8,
        "layer: ray-tracing structure builds" => 9,
        _ if name.starts_with("layer: ") && name.contains("RCAS") => 10,
        _ if name.starts_with("layer: ") && (name.contains("copy") || name.contains("copies")) => {
            11
        }
        _ if name.starts_with("layer: ") => 12,
        _ => 13,
    }
}

fn gap_family(name: &str) -> Option<usize> {
    let n = name.strip_suffix(" (compute queue)").unwrap_or(name);
    if n == super::BETWEEN {
        return Some(GAPS);
    }
    // "after" est un sous-total dont le suffixe peut contenir un libellé quelconque.
    let rest = n.strip_prefix(super::BETWEEN)?.strip_prefix(": ")?;
    Some(match rest {
        s if s.starts_with("a list the queue had and not begun, after ") => AFTER,
        "lists of one submission" => 15,
        "a submission not yet sent" => 16,
        "a submission sent and not begun" => 17,
        "when a submission was sent not read" => 18,
        s if s.contains("no wait put") => 19,
        s if s.contains("copy queue") => 20,
        s if s.contains("other queue") => 21,
        s if s.contains("relay") => 22,
        s if s.contains("several kinds") => 23,
        s if s.contains("read-backs") => READBACK,
        _ => return None,
    })
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
struct Counts {
    kinds: usize,
    stretches: u128,
    ticks: u128,
}
impl Counts {
    fn add(&mut self, s: Sum) {
        self.kinds += 1;
        self.stretches += u128::from(s.stretches);
        self.ticks += u128::from(s.ticks);
    }
}

#[derive(Clone, Copy)]
struct Entry {
    q: usize,
    family: usize,
    sum: Sum,
    ms: f64,
    id: u64,
    order: usize,
}

#[derive(Default)]
struct Queue {
    hz: u64,
    source: Counts,
    total: [Counts; FAMILIES],
    visible: [Counts; FAMILIES],
    hot: [Vec<Entry>; 2],
}

#[derive(Default)]
pub(super) struct Report {
    seq: u64,
    frames: u64,
    queues: [Queue; 2],
    top: Vec<Entry>,
    bytes: usize,
    entries: usize,
    error: u8,
}

impl Report {
    pub(super) fn begin(frames: u64, sampled: bool) -> Option<Box<Self>> {
        static ACTIVE: OnceLock<bool> = OnceLock::new();
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        if !sampled
            || !*ACTIVE.get_or_init(|| std::env::var("HNH_C23_GPU_FAMILLES").as_deref() == Ok("1"))
        {
            return None;
        }
        let seq = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
        static ARMED: AtomicU64 = AtomicU64::new(0);
        if !crate::c23_gate::active() { return None; }
        let count = ARMED.fetch_add(1, Ordering::Relaxed) + 1;
        if count > MAX_REPORTS + 1 {
            return None;
        }
        Some(Box::new(Self {
            frames,
            seq,
            error: u8::from(count > MAX_REPORTS),
            ..Default::default()
        }))
    }

    pub(super) fn source(
        &mut self,
        q: usize,
        hz: Option<u64>,
        sums: Option<&HashMap<String, Sum>>,
        gaps: &Gaps,
    ) {
        if self.error != 0 {
            return;
        }
        let queue = &mut self.queues[q];
        queue.hz = hz.unwrap_or(0);
        let Some(sums) = sums else {
            if gaps.all.stretches != 0 {
                self.error = 2;
            }
            return;
        };
        if queue.hz == 0 {
            self.error = 2;
            return;
        }
        if sums.len() > MAX_KINDS || gaps.after.len() > MAX_KINDS {
            self.error = 1;
            return;
        }
        for &s in sums.values() {
            queue.source.add(s);
        }
        // Le classement PC43 ne propose que trois lignes "after" sur graphics.
        // On inclut ici tout le sous-total, aussi sur compute, une seule fois.
        for &s in gaps.after.values() {
            queue.total[AFTER].add(s);
        }
    }

    // Appelé dans l'ordre exact d'insertion du classement d'origine.
    pub(super) fn observe(&mut self, q: usize, name: &str, s: Sum, gap: bool, ms: f64) {
        if self.error != 0 {
            return;
        }
        self.entries += 1;
        self.bytes = self.bytes.saturating_add(name.len());
        if self.entries > MAX_KINDS || self.bytes > MAX_BYTES {
            self.error = 1;
            return;
        }
        if s.stretches == 0 || !ms.is_finite() || s.longest > s.ticks {
            self.error = 3;
            return;
        }
        let family = if gap {
            let Some(f) = gap_family(name) else {
                self.error = 3;
                return;
            };
            f
        } else {
            segment_family(name)
        };
        let queue = &mut self.queues[q];
        if family != AFTER {
            queue.total[family].add(s);
        }
        let entry = Entry {
            q,
            family,
            sum: s,
            ms,
            id: local_id(q, name),
            order: self.entries,
        };
        // Même ordre stable que le tri décroissant PC43, y compris les égalités.
        if self.top.len() < TOP || self.top[TOP - 1].ms < ms {
            let pos = self.top.partition_point(|x| x.ms >= ms);
            self.top.insert(pos, entry);
            self.top.truncate(TOP);
        }
        if !gap {
            for (mode, list) in queue.hot.iter_mut().enumerate() {
                let pos = list.partition_point(|x| {
                    let a = x.sum;
                    if mode == 0 {
                        a.ticks >= s.ticks
                    } else {
                        u128::from(a.ticks) * u128::from(s.stretches)
                            >= u128::from(s.ticks) * u128::from(a.stretches)
                    }
                });
                if pos < HOT {
                    list.insert(pos, entry);
                    list.truncate(HOT);
                }
            }
        }
    }

    pub(super) fn encode(&mut self, sorted: &[(f64, f64, f64, String)]) -> String {
        if self.error != 0 {
            return format!("{},{},{}", self.seq, self.frames, self.error);
        }
        let invalid = || format!("{},{},3", self.seq, self.frames);
        if self.entries != sorted.len() || self.top.len() != sorted.len().min(TOP) {
            return invalid();
        }
        for (x, row) in self.top.iter().zip(sorted) {
            // Le suffixe de file est déjà présent à l'entrée pour les intervalles.
            let name = if x.q == 1 && x.family < GAPS {
                let Some(raw) = row.3.strip_suffix(" (compute queue)") else {
                    return invalid();
                };
                raw
            } else {
                row.3.as_str()
            };
            if x.ms != row.0
                || x.id != local_id(x.q, name)
                || row.1 != x.sum.stretches as f64 / self.frames as f64
                || row.2 != x.sum.longest as f64 * 1e3 / self.queues[x.q].hz as f64
            {
                return invalid();
            }
            self.queues[x.q].visible[x.family].add(x.sum);
        }
        let mut out = format!("{},{},0", self.seq, self.frames);
        for (q, queue) in self.queues.iter().enumerate() {
            let mut check = Counts::default();
            for c in &queue.total[..GAPS] {
                check.kinds += c.kinds;
                check.stretches += c.stretches;
                check.ticks += c.ticks;
            }
            if check != queue.source {
                return invalid();
            }
            let _ = write!(
                out,
                "|q,{q},{},{},{},{}",
                queue.hz, check.kinds, check.stretches, check.ticks
            );
            for (f, (&a, &b)) in queue.total.iter().zip(&queue.visible).enumerate() {
                if b.kinds > a.kinds || b.stretches > a.stretches || b.ticks > a.ticks {
                    return invalid();
                }
                if a.kinds != 0 {
                    let _ = write!(
                        out,
                        "|f,{q},{f},{},{},{},{},{},{}",
                        a.kinds, a.stretches, a.ticks, b.kinds, b.stretches, b.ticks
                    );
                }
            }
            for (mode, list) in queue.hot.iter().enumerate() {
                for (i, entry) in list.iter().enumerate() {
                    let shown = u8::from(self.top.iter().any(|e| e.order == entry.order));
                    let _ = write!(
                        out,
                        "|h,{q},{mode},{},{},{},{},{},{},{shown}",
                        i + 1,
                        entry.family,
                        entry.id,
                        entry.sum.stretches,
                        entry.sum.ticks,
                        entry.sum.longest
                    );
                }
            }
        }
        if out.len() > MAX_TRACE {
            return format!("{},{},1", self.seq, self.frames);
        }
        out
    }
}
