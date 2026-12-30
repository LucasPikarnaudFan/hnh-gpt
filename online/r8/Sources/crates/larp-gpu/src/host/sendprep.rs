//! Split a large immediate title submission at dependency-closed list
//! boundaries so the GPU can run one group while the CPU prepares the next.
//! Each group uses the normal late flight path. The title queue and host
//! submission locks keep the groups ordered across concurrent calls.
//!
//! A cut must keep unknown title writes and setup syncs in the first group.
//! Later preparations must neither change what an earlier preparation
//! reads nor consume writes produced by an earlier group's flight. Duplicate
//! title lists use the original batch so they share their detached recording.
//!
//! `LARP_SEND_AS_PREPARED` defaults to live. Set it to `0` or `off` to disable
//! splitting, or `report` to time proposed cuts in a single submission.
//! `LARP_SEND_AS_PREPARED_PARTS` allows two or three groups. The default three
//! target a quarter, a quarter and a half of the batch's preparation weight.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::object::This;

mod early_cap;
mod scratch;
mod cut43;
static EARLY_CAP: early_cap::Cap = early_cap::Cap::new();

#[inline]
fn early_limit() -> u64 {
    static LIMIT: OnceLock<u64> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        let request = std::env::var("LARP_HNH_C33_EARLY_CAP").ok();
        if request.is_none() { return 0; }
        early_cap::select(
            request.as_deref(), crate::c32_profile::selected("SCHED"),
            super::c26::lean() && !super::c26::automatic(),
            cfg!(feature = "diagnostics"), larp_tracy::fine(),
        )
    })
}

const OFF: u8 = 0;
const REPORT: u8 = 1;
const LIVE: u8 = 2;

/// A call below this weight (steps and 64 KiB units of bytes) is not split.
/// Defaults to 512 on <=16T CPUs to avoid over-splitting into 10-12 submits/frame
/// while CPU-bound, and 256 on larger CPUs (`LARP_SEND_AS_PREPARED_MIN_WEIGHT`).
fn min_weight() -> u64 {
    static MIN: OnceLock<u64> = OnceLock::new();
    *MIN.get_or_init(|| {
        std::env::var("LARP_SEND_AS_PREPARED_MIN_WEIGHT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or_else(|| {
                let logical = crate::host::effective_frame_threads();
                if logical <= 16 { 512 } else { 256 }
            })
    })
}

/// Boundaries looked at and found not closed, at most, in one call.
const MAX_TRIES: usize = 4;

/// The switch's value, read once.
fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        let m = match std::env::var("LARP_SEND_AS_PREPARED").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
            "0" | "off" => OFF,
            "report" => REPORT,
            _ => LIVE,
        };
        if m != OFF {
            FIRST_FRAME.store(crate::frame::current(), Relaxed);
            tracing::info!(
                mode = name(m),
                parts = parts(),
                min_weight = min_weight(),
                "send as prepared: {}",
                if m == REPORT {
                    "groups planned and timed, behaviour unchanged"
                } else {
                    "each group of a submission goes to the queue once prepared"
                }
            );
        }
        m
    })
}

fn name(m: u8) -> &'static str {
    match m {
        REPORT => "report",
        LIVE => "1",
        _ => "off",
    }
}

/// `LARP_SEND_AS_PREPARED_PARTS`: the most groups a call is split into.
/// Defaults to 2 on <=12T CPUs (cuts extra ExecuteCommandLists overhead while
/// still overlapping GPU work) and 3 on >12T CPUs.
fn parts() -> usize {
    static PARTS: OnceLock<usize> = OnceLock::new();
    *PARTS.get_or_init(|| {
        let default = if crate::host::effective_frame_threads() <= 12 {
            2usize
        } else {
            3usize
        };
        std::env::var("LARP_SEND_AS_PREPARED_PARTS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(default)
            .clamp(2, 3)
    })
}

// The counters, since the start.
const CALLS: usize = 0;
const SMALL: usize = 1;
const SPLIT: usize = 2;
const GROUPS: usize = 3;
const EARLY: usize = 4;
const ADVANCE_US: usize = 5;
const SUBMITS: usize = 6;
const OUTSIDE_US: usize = 7;
const PLAN_US: usize = 8;
// Cut-offs: a boundary where a cut was due and could not be made, by the
// first reason found (in this order).
const CUT_TWICE: usize = 9;
const CUT_RUN: usize = 10;
const CUT_TITLE_WRITE: usize = 11;
const CUT_READ_REFRESH: usize = 12;
const CUT_READ_FILL: usize = 13;
const CUT_READ_HOST: usize = 14;
const CUT_READ_COPY: usize = 15;
const MISSED: usize = 16;
const LATER_BLOCKED: usize = 17;
const UNMATCHED: usize = 18;
const ORDER_BAD: usize = 19;
const DEP_UNSENT: usize = 20;
/// Otherwise splittable calls kept whole for a texture readback.
const CUT_READBACK: usize = 21;
const N: usize = 22;

static TOTAL: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
static FIRST_FRAME: AtomicU64 = AtomicU64::new(0);

fn add(i: usize, n: u64) {
    TOTAL[i].fetch_add(n, Relaxed);
}

/// Says a must-be-zero event, the first few times.
fn said(counter: &str, what: std::fmt::Arguments) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if SAID.fetch_add(1, Relaxed) < 40 {
        tracing::warn!("send as prepared (LARP_SEND_AS_PREPARED={}): {counter}: {what}", name(mode()));
    }
}

#[cfg(feature = "diagnostics")]
fn reason_name(r: usize) -> &'static str {
    match r {
        CUT_TWICE => "a list named twice",
        CUT_RUN => "a later list may write unknown title memory or order the submission across queues",
        CUT_TITLE_WRITE => "a later preparation writes what an earlier list reads",
        CUT_READ_REFRESH => "a later refresh of another copy over what an earlier list's shaders write",
        CUT_READ_FILL => "a later fill reads what an earlier list writes",
        CUT_READ_HOST => "a later read on the CPU of what an earlier list writes",
        CUT_READ_COPY => "a later title buffer copy touches what an earlier list writes",
        _ => "?",
    }
}

// Read kinds of a list's steps.
const K_REFRESH: u8 = 0;
const K_FILL: u8 = 1;
const K_HOST: u8 = 2;
const K_COPY: u8 = 3;

/// What a title list's host lists do at submission, as the checks need it.
#[derive(Default)]
struct Summary {
    weight: u64,
    /// A step that may write title memory anywhere.
    run: bool,
    /// What its steps read: (copy for a refresh, else 0; from; to; kind).
    reads: Vec<(usize, usize, usize, u8)>,
    /// What it writes for later preparation to see: shaders' declared
    /// writes, read-backs, card copies (owner, from, to; owner 0 matches
    /// every copy).
    writes: Vec<(usize, usize, usize)>,
    /// Title memory its buffer copies write (from, to).
    title_writes: Vec<(usize, usize)>,
}

/// Resource keys only, collected across all title lists in the call.
type TextureWrites = smallvec::SmallVec<[usize; 32]>;

/// The summary of `hosts` (one title list's host lists). With `line` (the
/// flights' writes in the air, joined, and by copy), what planning may take
/// to the card is counted among the writes: copies that meet the flights'
/// writes, and the bytes other copies' flights write under a refresh (a
/// refresh followed by card copies closes them as that copy's writes).
fn summary<'a>(
    hosts: impl IntoIterator<Item = &'a super::HostList>,
    line: Option<(&[(usize, usize)], &super::c35_refresh::Flights<'_>)>,
    textures: &mut TextureWrites,
) -> Summary {
    let mut s = Summary::default();
    fill_summary(&mut s, hosts, line, textures);
    s
}

#[inline]
fn fill_summary<'a>(
    s: &mut Summary,
    hosts: impl IntoIterator<Item = &'a super::HostList>,
    line: Option<(&[(usize, usize)], &super::c35_refresh::Flights<'_>)>,
    textures: &mut TextureWrites,
) {
    use super::Step;
    for h in hosts {
        let d = h.deferred();
        // HostList::wrote would lock again and clone every host texture.
        textures.extend(d.wrote.keys().copied());
        s.weight += 1;
        for step in &d.copies {
            s.weight += 1;
            match step {
                &Step::Copy(dst, src, len, _) => {
                    s.weight += (len >> 16) as u64;
                    s.reads.push((0, src, src + len, K_COPY));
                    s.reads.push((0, dst, dst + len, K_COPY));
                    s.title_writes.push((dst, dst + len));
                    // A copy may move to the card when it meets a flight.
                    s.writes.push((0, dst, dst + len));
                }
                &Step::Fill(_, src, len, _) => {
                    s.weight += (len >> 16) as u64;
                    s.reads.push((0, src, src + len, K_FILL));
                }
                &Step::HostRead(src, len, _) => s.reads.push((0, src, src + len, K_HOST)),
                Step::Refresh(copy, address, len, _) | Step::Exact(copy, address, len, _) => {
                    let (from, to) = (*address, *address + *len);
                    let mine = std::sync::Arc::as_ptr(copy) as usize;
                    s.reads.push((mine, from, to, K_REFRESH));
                    if matches!(step, Step::Refresh(..))
                        && let Some((w, by)) = line
                    {
                        if by.enabled {
                            if super::touches(w, from, to) {
                                let before = s.writes.len();
                                let Ok(()) = by.visit(mine, from, to, |(o, a, b)| {
                                    s.writes.push((o, a.max(from), b.min(to)));
                                    Ok::<_, std::convert::Infallible>(())
                                });
                                if s.writes.len() != before { s.title_writes.push((from, to)); }
                            }
                        } else if super::touches_other(w, by.rows, mine, from, to) {
                            s.title_writes.push((from, to));
                            for &(o, a, b) in by.rows.iter().filter(|&&(o, a, b)| o != mine && a < to && from < b) {
                                s.writes.push((o, a.max(from), b.min(to)));
                            }
                        }
                    }
                }
                Step::GpuWrite(copy, address, len) => {
                    s.writes.push((std::sync::Arc::as_ptr(copy) as usize, *address, *address + *len));
                }
                Step::Run(_) => s.run = true,
                Step::Host(_) => {}
            }
        }
        s.writes.extend(d.writes.iter().map(|&(at, _, len)| (0, at, at.saturating_add(len))));
        for &(_, at, [row, rows, pitch]) in d.backs.iter() {
            if row > 0 && rows > 0 {
                let span = rows.saturating_sub(1).saturating_mul(pitch).saturating_add(row);
                s.writes.push((0, at, at.saturating_add(span)));
            }
        }
    }
}

/// The prefix's writes and reads, joined, for the checks of what follows.
#[derive(Default)]
struct Prefix {
    written: Vec<(usize, usize)>,
    by_copy: Vec<(usize, usize, usize)>,
    read: Vec<(usize, usize)>,
}

impl Prefix {
    fn take(&mut self, summaries: &[Summary]) {
        self.take_with_reads(summaries, true);
    }

    fn take_for_rest(&mut self, summaries: &[Summary], rest: &[Summary]) {
        // Only a remaining title write can consult prefix.read. A shrinking
        // suffix cannot regain a title write after the last such write.
        if super::c27::enabled(super::c27::PREFIX) && !rest.iter().any(|s| !s.title_writes.is_empty()) {
            self.take_with_reads(summaries, false);
        } else {
            self.take(summaries);
        }
    }

    fn take_with_reads(&mut self, summaries: &[Summary], need_reads: bool) {
        let writes = || summaries.iter().flat_map(|s| s.writes.iter().copied());
        super::join_ranges(&mut self.written, writes().map(|(_, a, b)| (a, b)));
        super::join_copy_ranges(&mut self.by_copy, writes());
        if !need_reads { return; }
        super::join_ranges(
            &mut self.read,
            summaries.iter().flat_map(|s| s.reads.iter().map(|&(_, a, b, _)| (a, b))),
        );
    }
}

/// Why `rest` is not closed against the prefix `p`, if it is not.
fn rest_reason(p: &Prefix, rest: &[Summary]) -> Option<usize> {
    if rest.iter().any(|s| s.run) {
        return Some(CUT_RUN);
    }
    after_run_check(p, rest)
}
fn after_run_check(p:&Prefix,rest:&[Summary])->Option<usize>{
    if rest.iter().flat_map(|s| s.title_writes.iter()).any(|&(a, b)| super::touches(&p.read, a, b)) {
        return Some(CUT_TITLE_WRITE);
    }
    if p.written.is_empty() {
        return None;
    }
    let index = super::c34_ranges::Owners::new(&p.by_copy,super::c34_index());
    for s in rest {
        for &(copy, a, b, kind) in &s.reads {
            let hit = match kind {
                K_REFRESH => super::touches(&p.written,a,b) && index.other(copy,a,b),
                _ => super::touches(&p.written, a, b),
            };
            if hit {
                return Some(match kind {
                    K_REFRESH => CUT_READ_REFRESH,
                    K_FILL => CUT_READ_FILL,
                    K_HOST => CUT_READ_HOST,
                    _ => CUT_READ_COPY,
                });
            }
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
enum Cuts {
    /// No usable cut. Leave the original submission path alone.
    Fallback,
    /// A readback vetoed a usable cut. Submit once under the planning lock.
    Whole,
    /// Title-list boundaries [0, .., n].
    Split(Vec<usize>),
}

struct Plan {
    cuts: Cuts,
    hosts: Vec<usize>,
    #[cfg(feature = "diagnostics")]
    summaries: Vec<Summary>,
}

#[derive(Default)]
struct PlanScratch {
    seen: super::FastSet<This>,
    written: Vec<(usize, usize)>,
    by_copy: Vec<(usize, usize, usize)>,
}

impl PlanScratch {
    fn clear(&mut self) {
        use super::Reuse;
        self.seen.reuse();
        self.written.reuse();
        self.by_copy.reuse();
    }
}

/// Fast zero-allocation lower-bound weight estimate for `lists` so small
/// submissions (~85%+ of calls) skip `FastSet`, `line()` locking/cloning,
/// and per-list `Summary` heap allocations completely.
pub(super) fn quick_weight(lists: &[This], threshold: u64) -> u64 {
    if super::c27::enabled(super::c27::WEIGHT) {
        quick_weight_by(lists, threshold, crate::list::host_parts_of)
    } else {
        quick_weight_by(lists, threshold, crate::list::host_lists_of)
    }
}

#[inline]
fn quick_weight_by<'a, H>(lists: &[This], threshold: u64, parts_of: impl Fn(This) -> H) -> u64
where
    H: IntoIterator<Item = &'a super::HostList>,
{
    use super::Step;
    let mut total = 0u64;
    for &l in lists {
        for h in parts_of(l) {
            let d = h.deferred();
            total += 1 + d.copies.len() as u64;
            if total >= threshold {
                return total;
            }
            for step in &d.copies {
                match step {
                    &Step::Copy(_, _, len, _) | &Step::Fill(_, _, len, _) => {
                        total += (len >> 16) as u64;
                        if total >= threshold {
                            return total;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    total
}

#[cfg(test)]
#[test]
fn c26_empty_and_detached_boundaries() {
    let null: This = std::ptr::null_mut();
    for lists in [&[][..], &[null][..], &[null, null, null][..]] {
        for threshold in [0, 1, 256, u64::MAX] {
            let direct = quick_weight_by(lists, threshold, crate::list::host_parts_of);
            let copied = quick_weight_by(lists, threshold, crate::list::host_lists_of);
            assert_eq!(direct, copied);
            assert_eq!(direct, 0);
        }
    }
    let (_, sums) = plan_detached(&[], &[(0, false), (0, true), (0, false)], 256);
    assert_eq!(sums.len(), 3);
    assert!(sums.iter().all(|s| s.weight == 0));
    assert!(!sums[0].run && sums[1].run && !sums[2].run);
}

/// Plans the cuts of `lists` (the call's lists that run at once).
#[cfg(test)]
fn plan(lists: &[This]) -> Plan {
    plan_with(lists, min_weight())
}

thread_local! {
    static SCRATCH: RefCell<PlanScratch> = RefCell::new(PlanScratch::default());
}

fn plan_with(lists: &[This], threshold: u64) -> Plan {
    let mut scratch = SCRATCH.take();
    let plan = plan_in(lists, threshold, &mut scratch);
    scratch.clear();
    SCRATCH.set(scratch);
    plan
}

fn plan_in(lists: &[This], threshold: u64, scratch: &mut PlanScratch) -> Plan {
    let PlanScratch { seen, written, by_copy } = scratch;
    if lists.iter().copied().filter(|list| !list.is_null()).any(|list| !seen.insert(list)) {
        add(CUT_TWICE, 1);
        return Plan {
            cuts: Cuts::Fallback,
            hosts: Vec::new(),
            #[cfg(feature = "diagnostics")]
            summaries: Vec::new(),
        };
    }
    let saved = (!super::c27::enabled(super::c27::SUMMARY)).then(|| {
        lists.iter().map(|&l| crate::list::host_lists_of(l)).collect::<Vec<_>>()
    });
    let mut counts = Vec::with_capacity(lists.len());
    {
        let line = super::line();
        written.extend_from_slice(&line.written);
        by_copy.extend_from_slice(&line.by_copy);
    }
    let mut textures = TextureWrites::new();
    let refresh = super::c35_refresh::Flights::new(by_copy.as_slice());
    // The line guard is gone before traversing any list or locking deferred data.
    let sums: Vec<Summary> = lists.iter().enumerate().map(|(i, &list)| {
        let mut summary = if let Some(saved) = &saved {
            counts.push(saved[i].len());
            summary(saved[i].iter().copied(), Some((written.as_slice(), &refresh)), &mut textures)
        } else {
            let mut n = 0usize;
            let hosts = crate::list::host_parts_of(list).inspect(|_| n += 1);
            let result = summary(hosts, Some((written.as_slice(), &refresh)), &mut textures);
            counts.push(n);
            result
        };
        // Keep setup syncs in the first group because they order the whole
        // submission behind earlier work on the other queue.
        summary.run |= crate::list::has_setup_sync(list);
        summary
    }).collect();
    // Check at the last planning step under host.submitted, after releasing
    // line and every deferred lock. Never hold the registry across submit.
    let cuts = cut_bounds_with(&sums, parts(), threshold, || {
        crate::copyback::buffers::will_copy(&textures)
    });
    Plan {
        cuts,
        hosts: counts,
        #[cfg(feature = "diagnostics")]
        summaries: sums,
    }
}

#[cfg(test)]
fn cut_bounds(sums: &[Summary], groups: usize) -> Vec<usize> {
    match cut_bounds_with(sums, groups, 256, || false) {
        Cuts::Split(bounds) => bounds,
        Cuts::Fallback => vec![0, sums.len()],
        Cuts::Whole => unreachable!(),
    }
}

fn cut_bounds_with(
    sums: &[Summary],
    groups: usize,
    threshold: u64,
    will_copy: impl FnOnce() -> bool,
) -> Cuts {
    let n = sums.len();
    let total: u64 = sums.iter().map(|s| s.weight).sum();
    if total < threshold {
        add(SMALL, 1);
        return Cuts::Fallback;
    }
    // The remaining cut count is also the shift for the next target:
    // one quarter then one half for three groups, just half for two.
    let mut remaining = groups - 1;
    let mut bounds = Vec::with_capacity(groups + 1);
    bounds.push(0);
    let mut weight = 0u64;
    let mut prefix = Prefix::default();
    let fast43=larp_core::pc43::enabled(larp_core::pc43::SUBMIT);
    let mut gate43=cut43::Cuts43::default();
    let mut covered = 0;
    let mut tries = 0;
    for j in 1..n {
        weight += sums[j - 1].weight;
        if remaining == 0 {
            break;
        }
        if weight < total >> remaining {
            continue;
        }
        let rest=&sums[j..];
        let reason=if fast43 && gate43.veto(rest,j,|s|s.run){
            // Preserve the veto and charge one attempt, but do not build a
            // discarded prefix. The next eligible cut folds the whole gap.
            Some(CUT_RUN)
        } else {
            prefix.take_for_rest(&sums[covered..j],rest);
            covered=j;
            if fast43 {after_run_check(&prefix,rest)} else {rest_reason(&prefix,rest)}
        };
        match reason {
            None => {
                bounds.push(j);
                while remaining != 0 && weight >= total >> remaining {
                    remaining -= 1;
                }
            }
            Some(why) => {
                add(why, 1);
                // Each look scans what follows: a few, then the rest goes
                // as one group.
                tries += 1;
                if tries >= MAX_TRIES {
                    break;
                }
            }
        }
    }
    add(MISSED, remaining as u64);
    // CUWF #1048: the title reads exposure targets without waiting. Keep
    // their copies behind the whole call, as with send-as-prepared off.
    if bounds.len() == 1 {
        return Cuts::Fallback;
    }
    if will_copy() {
        add(CUT_READBACK, 1);
        return Cuts::Whole;
    }
    bounds.push(n);
    Cuts::Split(bounds)
}

/// HNH (`LARP_HNH_TETE_EN_AVANCE`): whether `lists` write a texture that the title reads without waiting, or
/// a first copy of one is owed: as above, that copy stays behind the whole call.
pub(super) fn relue<'a>(lists: impl Iterator<Item = &'a super::HostList>) -> bool {
    let mut textures = TextureWrites::new();
    for h in lists {
        textures.extend(h.deferred().wrote.keys().copied());
    }
    crate::copyback::buffers::will_copy(&textures)
}

/// The call this thread is sending, for the hooks in `Host::submit`.
struct Call {
    mode: u8,
    #[cfg(feature = "diagnostics")]
    bounds: Vec<usize>,
    #[cfg(feature = "diagnostics")]
    summaries: Vec<Summary>,
    /// Report: where each group's runs end in the one submission.
    run_ends: Vec<usize>,
    /// Live: the group being submitted.
    group: usize,
    /// The last group sent, and the fence value behind it.
    last_sent: Option<(usize, u64)>,
    /// Live: when each group was sent.
    sends: Vec<Instant>,
    clock: super::c27::GroupClock,
    /// The submission under way: its start, and each run's preparation's end.
    begun: Option<Instant>,
    prepared: Vec<Instant>,
}

thread_local! {
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
}

/// Clears this thread's call when the send is over, however it ends.
struct Clear;
impl Drop for Clear {
    fn drop(&mut self) {
        CALL.with(|c| *c.borrow_mut() = None);
    }
}

/// From `crate::queue`'s `submit_cut`, for the lists of a call that run at
/// once, sent ahead ([`super::late`]): `false` with the switch off (the
/// caller sends them as before), else they are sent here.
pub(crate) fn execute(host: &super::Host, lists: &[This], queue: usize) -> bool {
    let m = mode();
    if m == OFF {
        return false;
    }
    line_due(false);
    add(CALLS, 1);
    if lists.len() < 2 {
        add(SMALL, 1);
        return false;
    }
    let threshold = min_weight();
    if quick_weight(lists, threshold) < threshold {
        add(SMALL, 1);
        return false;
    }
    // HNH, essai `passe`: what these lists' draws depend on, before the lock (`Host::submit`).
    for &l in lists {
        crate::draw::hnh_passe::avant_envoi(crate::list::host_parts_of(l));
    }
    let planning = Instant::now();
    let mut submitted = Some(host.submitted.lock().unwrap_or_else(|e| e.into_inner()));
    let plan = plan_with(lists, threshold);
    add(PLAN_US, planning.elapsed().as_micros() as u64);
    let bounds = match plan.cuts {
        Cuts::Fallback => return false,
        Cuts::Whole => {
            // Returning false here would release both ordering locks. A
            // signal could pass us or another call could take the owed copy.
            let (taken, order) = crate::list::detach(lists);
            drop(host.execute_late_group(taken, order, queue, [0; 2], submitted));
            return true;
        }
        Cuts::Split(bounds) => bounds,
    };
    let groups = bounds.len() - 1;
    let _clear = Clear;
    if m == REPORT {
        let (taken, order) = crate::list::detach(lists);
        let mut run_ends = Vec::with_capacity(groups);
        let mut at = 0;
        for g in 0..groups {
            at += plan.hosts[bounds[g]..bounds[g + 1]].iter().sum::<usize>();
            run_ends.push(at);
        }
        if at == order.len() && order.iter().enumerate().all(|(i, &o)| i == o) {
            CALL.with(|c| {
                *c.borrow_mut() = Some(Call {
                    mode: m,
                    #[cfg(feature = "diagnostics")]
                    bounds,
                    #[cfg(feature = "diagnostics")]
                    summaries: Vec::new(),
                    run_ends,
                    group: 0,
                    last_sent: None,
                    clock: Default::default(), sends: Vec::new(),
                    begun: None,
                    prepared: Vec::new(),
                })
            });
        } else {
            add(UNMATCHED, 1);
        }
        drop(host.execute_late_group(taken, order, queue, [0; 2], submitted));
        return true;
    }
    CALL.with(|c| {
        *c.borrow_mut() = Some(Call {
            mode: m,
            #[cfg(feature = "diagnostics")]
            bounds: bounds.clone(),
            #[cfg(feature = "diagnostics")]
            summaries: plan.summaries,
            run_ends: Vec::new(),
            group: 0,
            last_sent: None,
            clock: Default::default(), sends: Vec::new(),
            begun: None,
            prepared: Vec::new(),
        })
    });
    for g in 0..groups {
        CALL.with(|c| {
            if let Some(call) = c.borrow_mut().as_mut() {
                call.group = g;
            }
        });
        let (taken, order) = crate::list::detach(&lists[bounds[g]..bounds[g + 1]]);
        submitted = host.execute_late_group(taken, order, queue, [0; 2], submitted);
    }
    drop(submitted);
    let sends = CALL.with(|c| c.borrow_mut().as_mut().map(|call| std::mem::take(&mut call.sends))).unwrap_or_default();
    add(GROUPS, sends.len() as u64);
    if sends.len() > 1 {
        add(SPLIT, 1);
        add(EARLY, (sends.len() - 1) as u64);
        let last = sends[sends.len() - 1];
        let advance: u64 = sends[..sends.len() - 1].iter().map(|&t| last.duration_since(t).as_micros() as u64).sum();
        add(ADVANCE_US, advance);
    }
    true
}

// A LIVE submission only needs first/last for OUTSIDE_US. REPORT
// indexes arbitrary runs, so it must always keep the full sequence.
#[derive(Clone, Copy)]
pub(super) enum Samples26 { Skip, Edges, All }

impl Samples26 {
    fn select(lean: bool, active: Option<u8>) -> Self {
        match (lean, active) {
            (true, Some(LIVE)) => Self::Edges,
            (true, None) => Self::Skip,
            _ => Self::All,
        }
    }

    #[inline]
    pub(super) fn takes(self, i: usize, n: usize) -> bool {
        match self {
            Self::Skip => false,
            Self::Edges => i == 0 || i + 1 == n,
            Self::All => true,
        }
    }
}

#[cfg(test)]
#[test]
fn c26_samples_match_all_consumers() {
    for n in [0usize, 1, 2, 3, 250, 4097] {
        let picked = |kind: Samples26| (0..n).filter(|&i| kind.takes(i,n)).collect::<Vec<_>>();
        let all: Vec<_> = (0..n).collect();
        let edges = picked(Samples26::select(true, Some(LIVE)));
        assert_eq!(edges.len(), n.min(2));
        assert_eq!(edges.first(), all.first());
        assert_eq!(edges.last(), all.last());
        assert_eq!(picked(Samples26::select(true, Some(REPORT))), all);
        assert!(picked(Samples26::select(true, None)).is_empty());
        for active in [Some(REPORT), Some(LIVE), None] {
            assert_eq!(picked(Samples26::select(false, active)), all);
        }
    }
}

/// Host submission, on entry.
pub(super) fn begin() -> Samples26 {
    if mode() == OFF {
        return Samples26::Skip;
    }
    let lean = super::c27::enabled(super::c27::TIMESTAMPS);
    CALL.with(|c| {
        let mut slot = c.borrow_mut();
        if let Some(call) = slot.as_mut() {
            call.begun = Some(Instant::now());
            call.prepared.clear();
            Samples26::select(lean, Some(call.mode))
        } else {
            Samples26::select(lean, None)
        }
    })
}

/// `Host::submit`: a run's steps have run.
pub(super) fn prepared() {
    if mode() == OFF {
        return;
    }
    CALL.with(|c| {
        if let Some(call) = c.borrow_mut().as_mut() {
            call.prepared.push(Instant::now());
        }
    });
}

/// `Host::submit`: the submission's preparing waits for flights or settles
/// them (a read of what they write, a step that may write title memory, a
/// stale refresh under their writes, a fill's wait, the card's compare
/// results low). Counted for the later groups of a split call: the cost the
/// checks did not foresee.
pub(super) fn blocked() {
    if mode() != LIVE {
        return;
    }
    CALL.with(|c| {
        if let Some(call) = c.borrow().as_ref()
            && call.group > 0
        {
            add(LATER_BLOCKED, 1);
        }
    });
}

// C29. The post-send audit uses the current group, never the running
// prefix used when choosing cuts. Fold the additional ranges directly into
// the per-owner union. Flattening that union yields the exact same written
// set because join_copy_ranges discards empty ranges and closes only
// touching/overlapping ranges of a single owner. Keep owner zero intact.
// Diagnostics only since VODKA 0.7.6 (`check_sent`).
#[cfg(any(test, feature = "diagnostics"))]
fn audit_after_send(
    group: &[Summary],
    rest: &[Summary],
    actual: impl Iterator<Item = (usize, usize, usize)>,
    fused: bool,
) -> Option<usize> {
    let mut p = Prefix::default();
    if !fused {
        p.take_for_rest(group, rest);
        let more: Vec<_> = actual.collect();
        super::join_ranges(&mut p.written, more.iter().map(|&(_, a, b)| (a, b)));
        super::join_copy_ranges(&mut p.by_copy, more);
    } else {
        if rest.iter().any(|s| s.run) {
            return Some(CUT_RUN);
        }
        if rest.iter().any(|s| !s.title_writes.is_empty()) {
            super::join_ranges(
                &mut p.read,
                group.iter().flat_map(|s| s.reads.iter().map(|&(_, a, b, _)| (a, b))),
            );
        }
        if rest.iter().any(|s| !s.reads.is_empty()) {
            let writes = group.iter().flat_map(|s| s.writes.iter().copied());
            super::join_copy_ranges(&mut p.by_copy, writes.chain(actual));
            super::join_ranges(&mut p.written, p.by_copy.iter().map(|&(_, a, b)| (a, b)));
        }
    }
    rest_reason(&p, rest)
}

/// `Host::submit`: the group was sent with its fence signalled behind it.
pub(super) fn sent(sent: &super::Sent, runs: usize) {
    if mode() == OFF {
        return;
    }
    let super::Sent { queue, fence, .. } = sent;
    CALL.with(|c| {
        let mut c = c.borrow_mut();
        let Some(call) = c.as_mut() else { return };
        let now = Instant::now();
        if let Some(begun) = call.begun.take() {
            let outside = match (call.prepared.first(), call.prepared.last()) {
                (Some(&first), Some(&last)) => first.duration_since(begun) + now.duration_since(last),
                _ => now.duration_since(begun),
            };
            add(SUBMITS, 1);
            add(OUTSIDE_US, outside.as_micros() as u64);
        }
        if call.mode == REPORT {
            let groups = call.run_ends.len();
            add(GROUPS, groups as u64);
            if groups > 1 {
                add(SPLIT, 1);
                add(EARLY, (groups - 1) as u64);
            }
            if call.prepared.len() != runs || call.run_ends.last() != Some(&runs) {
                add(UNMATCHED, 1);
                return;
            }
            let advance: u64 = call.run_ends[..groups - 1]
                .iter()
                .filter(|&&end| end > 0)
                .map(|&end| now.duration_since(call.prepared[end - 1]).as_micros() as u64)
                .sum();
            add(ADVANCE_US, advance);
            return;
        }
        // Live: in order, above the group before.
        let g = call.group;
        if let Some((before, value)) = call.last_sent
            && (g <= before || *fence <= value)
        {
            add(ORDER_BAD, 1);
            said(
                "order_violations",
                format_args!("group {g} sent after group {before} (fence {fence} after {value}) on host queue {queue}"),
            );
        }
        call.clock.sent(g, call.prepared.first().copied(), call.prepared.last().copied(),
            now, *queue, sent.number, *fence);
        call.last_sent = Some((g, *fence));
        call.sends.push(now);
        #[cfg(feature = "diagnostics")]
        check_sent(call, sent, now);
    });
}

/// Check the cut against actual writes, including card copies added during preparation.
#[cfg(feature = "diagnostics")]
fn check_sent(call: &Call, sent: &super::Sent, now: Instant) {
    let g = call.group;
    let end = call.bounds[g + 1];
    let rest = &call.summaries[end..];
    if rest.is_empty() {
        return;
    }
    let group = &call.summaries[call.bounds[g]..end];
    let more = sent.back
        .iter()
        .flat_map(|(s, r)| {
            let o = std::sync::Arc::as_ptr(s) as usize;
            r.iter().map(move |&(a, b)| (o, a, b))
        })
        .chain(sent.backs.iter().map(|&(a, b)| (0, a, b)))
        .chain(super::closed_in_line(&sent.closed));
    if let Some(why) = audit_after_send(group, rest, more, super::c27::prep29()) {
        add(DEP_UNSENT, 1);
        said("sent_with_unsent_dependency", format_args!("group {g} of {}: {}", call.bounds.len() - 1, reason_name(why)));
    }
    add(PLAN_US, now.elapsed().as_micros() as u64);
}

/// The interval's line every 5 s; called at each call with the switch on
/// (`ahead`: from [`ahead_take`], said as such).
fn line_due(ahead: bool) {
    static LINE_MS: AtomicU64 = AtomicU64::new(0);
    static SHOWN: Mutex<([u64; N], u64, u64)> = Mutex::new(([0; N], 0, 0));
    let now = super::now_ms();
    let last = LINE_MS.load(Relaxed);
    if now < last + 5_000 || LINE_MS.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    let total: [u64; N] = std::array::from_fn(|i| TOTAL[i].load(Relaxed));
    let frame = crate::frame::current();
    let (d, frames, secs) = {
        let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        let d: [u64; N] = std::array::from_fn(|i| total[i].saturating_sub(shown.0[i]));
        let since = if shown.2 == 0 { FIRST_FRAME.load(Relaxed) } else { shown.1 };
        let secs = (if shown.2 == 0 { 0 } else { now.saturating_sub(shown.2) }) as f64 / 1e3;
        *shown = (total, frame, now.max(1));
        (d, frame.saturating_sub(since).max(1) as f64, secs)
    };
    if ahead {
        let cap = early_limit();
        if cap != 0 || super::c33_prepare() {
            let [whole, extra] = EARLY_CAP.counters();
            tracing::info!("hnh c33 prep={} early_cap={} cumulative kept_whole={} boundaries_avoided={}",
                super::c33_prepare(), cap, whole, extra);
        }
        say(&d, frames, &format!("under LARP_SUBMIT_AHEAD with LARP_HNH_ENVOI_COUPE=1, last {secs:.0} s"));
    } else {
        say(&d, frames, &format!("last {secs:.0} s"));
    }
}

// HNH build (13 Dec 2026, team Carte; GPL-3.0-or-later like the rest of this
// file): `LARP_HNH_ENVOI_COUPE`, the cut above kept under `LARP_SUBMIT_AHEAD`.
// That switch sends the title's submissions from its own thread
// (`crate::queue::Ahead`) and so skipped [`execute`]: a big batch went to the
// card as one, the card idle while all of it was prepared.

/// Whether the switch's value asks for it (`1`, `on`, `true`).
fn asked(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
}

/// `LARP_HNH_ENVOI_COUPE=1` (off by default, read once): under
/// `LARP_SUBMIT_AHEAD`, the lists of a submission that run at once are cut
/// as [`execute`] cuts them, on `larp-submit-ahead`. Needs this file's
/// switch live, its default.
fn ahead_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        if !asked(std::env::var("LARP_HNH_ENVOI_COUPE").ok().as_deref()) {
            return false;
        }
        if mode() != LIVE {
            tracing::warn!("envoi coupe (LARP_HNH_ENVOI_COUPE=1): needs LARP_SEND_AS_PREPARED live; off");
            return false;
        }
        tracing::info!(
            parts = parts(),
            min_weight = min_weight(),
            "envoi coupe (LARP_HNH_ENVOI_COUPE=1): under LARP_SUBMIT_AHEAD, each group of a submission goes to the \
             card once prepared, as with LARP_SEND_AS_PREPARED"
        );
        true
    })
}

/// What `larp-submit-ahead` needs to cut a submission's lists that run at
/// once, taken from the title's lists before they are detached: per title
/// list, its host lists' count and whether it has setup syncs.
pub(crate) struct AheadCut {
    lists: Vec<(usize, bool)>,
    threshold: u64,
}

/// On the title's thread, before `lists` (a submission's lists that run at
/// once) are detached whole: whether `larp-submit-ahead` is to cut them
/// ([`execute_ahead`]). None with the switch off, as for a small batch or a
/// list named twice ([`execute`]'s cases), and while the trial `envoi`
/// (`crate::hnh_essais`) keeps the title's calls whole.
pub(crate) fn ahead_take(lists: &[This]) -> Option<AheadCut> {
    if !ahead_on() || crate::hnh_essais::allume(crate::hnh_essais::Essai::Envoi) {
        return None;
    }
    line_due(true);
    add(CALLS, 1);
    if lists.len() < 2 {
        add(SMALL, 1);
        return None;
    }
    let threshold = min_weight();
    if quick_weight(lists, threshold) < threshold {
        add(SMALL, 1);
        return None;
    }
    let mut seen = super::FastSet::<This>::default();
    if lists.iter().copied().filter(|list| !list.is_null()).any(|list| !seen.insert(list)) {
        add(CUT_TWICE, 1);
        return None;
    }
    let lean = super::c27::enabled(super::c27::COUNT);
    Some(AheadCut {
        lists: lists
            .iter()
            .map(|&list| {
                let count = if lean {
                    crate::list::host_parts_of(list).count()
                } else {
                    crate::list::host_lists_of(list).len()
                };
                (count, crate::list::has_setup_sync(list))
            })
            .collect(),
        threshold,
    })
}

/// Whether lists detached whole (`taken`, run in `order`) are the title
/// lists of `lists` one by one: their host lists' counts add up, each run
/// once, in order. Else the batch goes whole.
fn fits(lists: &[(usize, bool)], taken: usize, order: &[usize]) -> bool {
    lists.iter().map(|&(count, _)| count).sum::<usize>() == taken
        && order.len() == taken
        && order.iter().enumerate().all(|(i, &o)| i == o)
}

/// `items` in groups at title-list `bounds` (`[0, .., n]`), by the title
/// lists' host lists' counts: in order, each once, the last group taking
/// whatever is left.
fn split_groups<T>(items: Vec<T>, lists: &[(usize, bool)], bounds: &[usize]) -> Vec<Vec<T>> {
    let groups = bounds.len().saturating_sub(1).max(1);
    let mut rest = items.into_iter();
    (0..groups)
        .map(|g| {
            if g + 1 == groups {
                return rest.by_ref().collect();
            }
            let count = match (bounds.get(g), bounds.get(g + 1)) {
                (Some(&from), Some(&to)) => lists.get(from..to).map_or(0, |l| l.iter().map(|&(n, _)| n).sum()),
                _ => 0,
            };
            rest.by_ref().take(count).collect()
        })
        .collect()
}

// Exact same group boundaries, but materialize groups just before use.
// At most three title cuts fit here. Larger experiments keep the old path.
// No new resource can be submitted until its original cut has passed.
enum Parts27<T> {
    Eager(std::vec::IntoIter<Vec<T>>),
    Direct { rest:std::vec::IntoIter<T>, lens:[usize;3], index:usize, count:usize }
}
impl<T> Parts27<T> {
    fn new(items:Vec<T>, lists:&[(usize,bool)], bounds:&[usize], direct:bool) -> Self {
        if !direct || !(2..=4).contains(&bounds.len()) || bounds[0]!=0
            || bounds.last()!=Some(&lists.len()) || bounds.windows(2).any(|p|p[0]>=p[1]) {
            return Self::Eager(split_groups(items, lists,bounds).into_iter());
        }
        let count=bounds.len()-1;
        let mut lens=[0;3];
        let mut remain=items.len();
        for g in 0..count-1 {
            let n=lists[bounds[g]..bounds[g+1]].iter().map(|p|p.0).sum::<usize>().min(remain);
            lens[g]=n;
            remain-=n;
        }
        lens[count-1]=remain;
        Self::Direct{rest:items.into_iter(),lens,index:0,count}
    }
}
impl<T> Iterator for Parts27<T>{
    type Item=Vec<T>;
    fn next(&mut self)->Option<Self::Item>{
        match self {
            Self::Eager(it)=>it.next(),
            Self::Direct{rest,lens,index,count}=>{
                if *index>=*count{return None;}
                let n=lens[*index];
                *index+=1;
                // Reuse the backing storage for the final part where possible.
                if *index==*count {return Some(std::mem::replace(rest,Vec::new().into_iter()).collect())}
                Some(rest.by_ref().take(n).collect())
            }
        }
    }
}
#[cfg(test)]
#[test]
fn c27_parts_order_empty_groups_and_fallback(){
    for mask in 0..243usize {
        let lists:Vec<_>=(0..5).map(|k|((mask/3usize.pow(k))%3,false)).collect();
        let n=lists.iter().map(|p|p.0).sum::<usize>();
        for bits in 0..16 {
            let mut bounds=vec![0];
            bounds.extend((1..5).filter(|i| (bits&(1<<(i-1)))!=0));
            bounds.push(5);
            let want=split_groups((0..n).collect(),&lists,&bounds);
            for direct in [true,false]{
                let got:Vec<_>=Parts27::new((0..n).collect(),&lists,&bounds,direct).collect();
                assert_eq!(got,want);
            }
        }
    }
}

/// [`plan_with`] for lists detached whole: `lists` gives, per title list,
/// its host lists' count in `taken` (in order) and its setup syncs. The
/// groups' cuts, with VODKA 0.7.1's readback check as in [`plan_with`]
/// (CUWF #1048: a texture the title reads back keeps the call whole), and
/// each title list's summary.
fn plan_detached(taken: &[crate::list::Detached], lists: &[(usize, bool)], threshold: u64) -> (Cuts, Vec<Summary>) {
    let mut textures = TextureWrites::new();
    let mut kept = SCRATCH.take();
    let sums = summaries_detached(taken, lists, &mut kept, &mut textures);
    kept.clear();
    SCRATCH.set(kept);
    // The readback check last, under host.submitted, as in `plan_with`.
    let cuts = cut_bounds_with(&sums, parts(), threshold, || crate::copyback::buffers::will_copy(&textures));
    (cuts, sums)
}

/// [`plan_detached`]'s summaries, one per title list, against the flights'
/// ranges copied to `kept` under the line's lock.
fn summaries_detached(
    taken: &[crate::list::Detached],
    lists: &[(usize, bool)],
    kept: &mut PlanScratch,
    textures: &mut TextureWrites,
) -> Vec<Summary> {
    let PlanScratch { written, by_copy, .. } = kept;
    {
        let line = super::line();
        written.extend_from_slice(&line.written);
        by_copy.extend_from_slice(&line.by_copy);
    }
    let written = written.as_slice();
    let refresh = super::c35_refresh::Flights::new(by_copy.as_slice());
    let lean = super::c27::enabled(super::c27::DETACHED);
    if super::c33_prepare() && lean {
        let mut sums = scratch::take(lists.len());
        let mut at = 0;
        for (&(count, sync), s) in lists.iter().zip(sums.iter_mut()) {
            let hosts = taken.get(at..at + count).unwrap_or(&[]).iter().map(crate::list::Detached::host);
            at += count;
            fill_summary(s, hosts, Some((written, &refresh)), textures);
            s.run |= sync;
        }
        sums
    } else {
        let mut at = 0;
        lists
            .iter()
            .map(|&(count, sync)| {
                let hosts = taken.get(at..at + count).unwrap_or(&[]).iter().map(crate::list::Detached::host);
                at += count;
                let mut summary = if lean {
                    summary(hosts, Some((written, &refresh)), textures)
                } else {
                    let saved: Vec<_> = hosts.collect();
                    summary(saved.iter().copied(), Some((written, &refresh)), textures)
                };
                // Setup syncs stay in the first group, as in `plan_with`.
                summary.run |= sync;
                summary
            })
            .collect()
    }
}

/// On `larp-submit-ahead` (`crate::queue::Ahead::run`), for lists that run
/// at once on a queue that holds nothing: the lists [`ahead_take`] looked
/// at, detached whole (`taken`, run in `order`), go to host queue `queue`
/// cut as [`execute`] cuts them, each group as soon as it is prepared. The
/// plan is made here, with the submission lock held from it to the last
/// group's send as there: it sees every flight in the air when the groups
/// go, and no other submission comes between them. One group, lists that do
/// not match the title lists, or a texture read back (VODKA 0.7.1's
/// `Cuts::Whole`): sent whole, as without the switch.
pub(crate) fn execute_ahead(host: &super::Host, taken: Vec<crate::list::Detached>, order: Vec<usize>, queue: usize, cut: AheadCut) {
    if !fits(&cut.lists, taken.len(), &order) {
        add(UNMATCHED, 1);
        host.execute_late(taken, order, queue, [0; 2]);
        return;
    }
    // HNH, essai `passe`: what these lists' draws depend on, before the lock (`Host::submit`).
    crate::draw::hnh_passe::avant_envoi(taken.iter().map(crate::list::Detached::host));
    let planning = Instant::now();
    let before_lock = super::c27::GroupClock::stamp();
    let mut submitted = Some(host.submitted.lock().unwrap_or_else(|e| e.into_inner()));
    let locked = super::c27::GroupClock::stamp();
    let (cuts, summaries) = plan_detached(&taken, &cut.lists, cut.threshold);
    add(PLAN_US, planning.elapsed().as_micros() as u64);
    // No usable cut, one group, or a texture read back (`Cuts::Whole`, as
    // `execute` sends it): the whole batch under the submission lock.
    let bounds = match cuts {
        Cuts::Split(bounds) if bounds.len() > 2 => bounds,
        Cuts::Fallback | Cuts::Whole | Cuts::Split(_) => {
            if super::c33_prepare() { scratch::put(summaries); }
            drop(host.execute_late_group(taken, order, queue, [0; 2], submitted));
            return;
        }
    };
    let mut bounds = bounds;
    let original = bounds.len()-1;
    let first = bounds[1];
    super::c26::schedule(&mut bounds, cut.lists.len(), planning, || {
        // Only a veto. The existing dependency planner always runs first.
        summaries[first..].iter().any(|s| s.run || !s.writes.is_empty()
            || !s.title_writes.is_empty() || !s.reads.is_empty())
    });
    let cap = early_limit();
    if cap != 0 && EARLY_CAP.keep_whole(cap, crate::frame::current(), &bounds) {
        if super::c33_prepare() { scratch::put(summaries); }
        drop(host.execute_late_group(taken, order, queue, [0; 2], submitted));
        return;
    }
    let reuse = super::c33_prepare();
    let group_count = bounds.len() - 1;
    let mut spare = reuse.then_some(order);
    let clock = super::c27::GroupClock::new(original, original != bounds.len()-1, before_lock, locked);
    let parts = Parts27::new(taken, &cut.lists, &bounds, reuse || super::c27::direct());
    let _clear = Clear;
    CALL.with(|c| {
        *c.borrow_mut() = Some(Call {
            mode: LIVE,
            #[cfg(feature = "diagnostics")]
            bounds,
            #[cfg(feature = "diagnostics")]
            summaries,
            run_ends: Vec::new(),
            group: 0,
            last_sent: None,
            clock, sends: Vec::new(),
            begun: None,
            prepared: Vec::new(),
        })
    });
    for (g, part) in parts.into_iter().enumerate() {
        CALL.with(|c| {
            if let Some(call) = c.borrow_mut().as_mut() {
                call.group = g;
            }
        });
        let order = super::c33_prep::order(&mut spare, part.len(), g + 1 == group_count);
        submitted = host.execute_late_group(part, order, queue, [0; 2], submitted);
    }
    drop(submitted);
    let sends = CALL.with(|c| c.borrow_mut().as_mut().map(|call| std::mem::take(&mut call.sends))).unwrap_or_default();
    add(GROUPS, sends.len() as u64);
    if sends.len() > 1 {
        add(SPLIT, 1);
        add(EARLY, (sends.len() - 1) as u64);
        let last = sends[sends.len() - 1];
        let advance: u64 = sends[..sends.len() - 1].iter().map(|&t| last.duration_since(t).as_micros() as u64).sum();
        add(ADVANCE_US, advance);
    }
    // Every group is sent. Diagnostics keep the summaries in `Call` (and c33 is off there).
    #[cfg(not(feature = "diagnostics"))]
    if reuse { scratch::put(summaries); }
}

fn say(d: &[u64; N], frames: f64, when: &str) {
    let per = |n: u64| n as f64 / frames;
    let ms = |us: u64| us as f64 / 1e3 / frames;
    let outside = if d[SUBMITS] == 0 { 0.0 } else { d[OUTSIDE_US] as f64 / 1e3 / d[SUBMITS] as f64 };
    tracing::info!(
        "send as prepared (LARP_SEND_AS_PREPARED={}) {when}: frames={frames:.0} calls={} split_calls={} small_calls={} \
         groups_per_frame={:.2} sent_early_per_frame={:.2} ms_gained_per_frame={:.2} ({}) \
         outside_steps_ms_per_submission={outside:.3} submissions={} plan_check_ms_per_frame={:.3} \
         later_groups_waited_for_flights={} unmatched={}; cut-offs: named_twice={} run={} title_write={} read_refresh={} \
         read_fill={} read_host={} read_copy={} targets_missed={} readback={}; must be zero: order_violations={} \
         sent_with_unsent_dependency={}",
        name(mode()),
        d[CALLS],
        d[SPLIT],
        d[SMALL],
        per(d[GROUPS]),
        per(d[EARLY]),
        ms(d[ADVANCE_US]),
        if mode() == REPORT {
            "upper bound: planned groups' last list prepared to the send"
        } else {
            "early groups on the queue ahead of their call's last"
        },
        d[SUBMITS],
        ms(d[PLAN_US]),
        d[LATER_BLOCKED],
        d[UNMATCHED],
        d[CUT_TWICE],
        d[CUT_RUN],
        d[CUT_TITLE_WRITE],
        d[CUT_READ_REFRESH],
        d[CUT_READ_FILL],
        d[CUT_READ_HOST],
        d[CUT_READ_COPY],
        d[MISSED],
        d[CUT_READBACK],
        d[ORDER_BAD],
        d[DEP_UNSENT],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c29_fused_audit_keeps_dependency_reason_and_owner() {
        let writes = [
            (7, 0, 4), (7, 4, 6), (0, 2, 4), (8, 3, 5),
            (8, 5, 5), (0, 7, 4), (0, usize::MAX - 1, usize::MAX), (7, 2, 3),
        ];
        for mask in 0..256 {
            let mut group = [Summary::default(), Summary::default()];
            group[0].reads.push((7, 7, 9, K_REFRESH));
            let mut extra = Vec::new();
            for (i, w) in writes.into_iter().enumerate() {
                if mask & (1 << i) != 0 {
                    if i % 2 == 0 { group[i % 3 / 2].writes.push(w); }
                    else { extra.push(w); }
                }
            }
            for (a, b) in [(0, 1), (2, 5), (5, 6), (6, 8), (9, 8), (3, 3), (usize::MAX - 1, usize::MAX)] {
                for kind in [K_REFRESH, K_FILL, K_HOST, K_COPY] {
                    for flags in 0..8 {
                        let mut rest = [Summary::default(), Summary::default()];
                        rest[1].run = flags & 1 != 0;
                        if flags & 2 != 0 { rest[1].title_writes.push((a, b)); }
                        if flags & 4 != 0 { rest[0].reads.push((7, a, b, kind)); }
                        let check = |fused| audit_after_send(&group, &rest, extra.iter().copied(), fused);
                        assert_eq!(check(true), check(false), "{mask} {a} {b} {kind} {flags}");
                    }
                }
            }
        }
    }

    #[test]
    fn c29_no_write_scan_when_only_title_writes_consult_the_prefix() {
        let mut group = Summary::default();
        group.reads.push((0, 3, 12, K_HOST));
        let mut rest = Summary::default();
        rest.title_writes.push((0, 4));
        let never = std::iter::from_fn(|| panic!("irrelevant write set visited"));
        assert_eq!(audit_after_send(&[group], &[rest], never, true), Some(CUT_TITLE_WRITE));
    }

    #[test]
    fn c26_skip_unused_reads_only_for_a_safe_suffix() {
        for mask in 0..256 {
            let sums: Vec<Summary> = (0..8).map(|i| {
                let mut s=Summary { weight: 150, ..Summary::default() };
                s.reads.push((0,i*3,i*3+12,K_HOST));
                if mask & (1<<i)!=0 { s.title_writes.push((i, i+3)); }
                if mask & (1<<((i+4)%8))!=0 { s.writes.push((0,i*3+7,i*3+10)); }
                s
            }).collect();
            let mut reference=Prefix::default();
            let mut actual=Prefix::default();
            for i in 1..8 {
                reference.take(&sums[i-1..i]);
                actual.take_for_rest(&sums[i-1..i],&sums[i..]);
                assert_eq!(rest_reason(&reference,&sums[i..]),rest_reason(&actual,&sums[i..]));
                assert_eq!(actual.by_copy,reference.by_copy);
                assert_eq!(actual.written,reference.written);
            }
        }
    }

    #[test]
    fn only_heavy_batches_are_split_at_title_list_boundaries() {
        let mut lists = [63, 64, 128].map(|weight| Summary { weight, ..Summary::default() });
        assert_eq!(cut_bounds(&lists, 3), [0, 3]);
        lists[0].weight += 1;
        assert_eq!(cut_bounds(&lists, 3), [0, 1, 2, 3]);
        assert_eq!(cut_bounds(&lists, 2), [0, 2, 3]);
    }

    #[test]
    fn readback_cancels_every_cut_but_only_checks_splittable_calls() {
        let lists = [64, 64, 128].map(|weight| Summary { weight, ..Summary::default() });
        for groups in [2, 3] {
            assert_eq!(cut_bounds_with(&lists, groups, 256, || true), Cuts::Whole);
            assert_eq!(cut_bounds_with(&lists, groups, 512, || unreachable!()), Cuts::Fallback);
        }
        let blocked = [128, 128].map(|weight| Summary { weight, run: true, ..Summary::default() });
        assert_eq!(cut_bounds_with(&blocked, 2, 256, || unreachable!()), Cuts::Fallback);
    }

    #[test]
    fn readback_veto_retains_the_submission_instead_of_returning_it_to_the_caller() {
        let lists = [128, 128].map(|weight| Summary { weight, ..Summary::default() });
        assert_eq!(cut_bounds_with(&lists, 2, 256, || false), Cuts::Split(vec![0, 1, 2]));
        assert_eq!(cut_bounds_with(&lists, 2, 256, || true), Cuts::Whole);
        assert_eq!(cut_bounds_with(&lists, 2, 257, || unreachable!()), Cuts::Fallback);
    }

    #[test]
    fn delayed_cut_consumes_all_targets_already_reached() {
        let mut lists = [65, 64, 64, 66].map(|weight| Summary {
            weight,
            ..Summary::default()
        });
        // The first boundary reaches the quarter but a setup sync blocks it.
        // The next reaches half (rounded down), satisfying both targets.
        lists[1].run = true;
        assert_eq!(cut_bounds(&lists, 3), [0, 2, 4]);
        assert_eq!(cut_bounds(&lists, 2), [0, 2, 4]);
        lists[1].run = false;
        assert_eq!(cut_bounds(&lists, 3), [0, 1, 2, 4]);
    }

    #[test]
    fn duplicate_title_lists_keep_their_single_submission() {
        // The duplicate guard returns before the title lists are inspected.
        let list: This = std::ptr::dangling();
        assert_eq!(plan(&[list, list]).cuts, Cuts::Fallback);
    }

    #[test]
    fn planner_reuses_storage_without_carrying_lists_or_flight_ranges() {
        let mut scratch = PlanScratch::default();
        let list: This = std::ptr::dangling();
        assert_eq!(plan_in(&[list, list], 512, &mut scratch).cuts, Cuts::Fallback);
        scratch.written.push((10, 20));
        scratch.by_copy.push((1, 10, 20));
        let capacities = (scratch.seen.capacity(), scratch.written.capacity(), scratch.by_copy.capacity());
        scratch.clear();
        assert!(scratch.seen.is_empty() && scratch.written.is_empty() && scratch.by_copy.is_empty());
        assert_eq!(capacities, (scratch.seen.capacity(), scratch.written.capacity(), scratch.by_copy.capacity()));
        assert!(scratch.seen.insert(list));
    }

    #[test]
    fn rejects_a_cut_with_a_dependency_in_either_direction() {
        let mut prefix = Prefix::default();
        prefix.take(&[Summary {
            reads: vec![(1, 10, 20, K_REFRESH)],
            writes: vec![(1, 30, 40)],
            ..Summary::default()
        }]);
        assert_eq!(rest_reason(&prefix, &[Summary { run: true, ..Summary::default() }]), Some(CUT_RUN));
        let write = Summary { title_writes: vec![(19, 22)], ..Summary::default() };
        assert_eq!(rest_reason(&prefix, &[write]), Some(CUT_TITLE_WRITE));
        for (kind, reason) in [(K_REFRESH, CUT_READ_REFRESH), (K_FILL, CUT_READ_FILL), (K_HOST, CUT_READ_HOST), (K_COPY, CUT_READ_COPY)] {
            let read = Summary { reads: vec![(2, 35, 45, kind)], ..Summary::default() };
            assert_eq!(rest_reason(&prefix, &[read]), Some(reason));
        }
        let read = Summary { reads: vec![(1, 35, 45, K_REFRESH), (0, 40, 50, K_HOST)], ..Summary::default() };
        assert_eq!(rest_reason(&prefix, &[read]), None);
    }

    /// HNH build, `LARP_HNH_ENVOI_COUPE`: the groups sent ahead take the
    /// head's host lists in order, each once, cut at title-list bounds
    /// only, whatever the bounds; a setup sync keeps its list in the first
    /// group.
    #[test]
    fn ahead_groups_take_the_detached_lists_in_order_and_whole() {
        // Three title lists of 2, 1 and 3 host lists, weighed as above.
        let lists = [(2, false), (1, false), (3, false)];
        let sums = [64, 64, 128].map(|weight| Summary { weight, ..Summary::default() });
        let bounds = cut_bounds(&sums, 3);
        assert_eq!(bounds, [0, 1, 2, 3]);
        let groups = split_groups((0..6).collect(), &lists, &bounds);
        assert_eq!(groups, [vec![0, 1], vec![2], vec![3, 4, 5]]);
        // Two groups; one; none named: nothing lost, nothing reordered.
        assert_eq!(split_groups((0..6).collect(), &lists, &[0, 2, 3]), [vec![0, 1, 2], vec![3, 4, 5]]);
        assert_eq!(split_groups((0..6).collect(), &lists, &[0, 3]), [vec![0, 1, 2, 3, 4, 5]]);
        assert_eq!(split_groups((0..6).collect::<Vec<i32>>(), &lists, &[]), [vec![0, 1, 2, 3, 4, 5]]);
        // The last group takes what is left, even past a wrong count.
        assert_eq!(split_groups((0..7).collect(), &lists, &bounds), [vec![0, 1], vec![2], vec![3, 4, 5, 6]]);
        // A later list with setup syncs (`plan_detached` marks it `run`): no cut before it.
        let mut synced = sums;
        synced[1].run = true;
        synced[2].run = true;
        assert_eq!(cut_bounds(&synced, 3), [0, 3]);
        // VODKA 0.7.1 (CUWF #1048): a texture read back keeps a head that
        // could be cut whole; `execute_ahead` then sends it whole.
        let sums = [64, 64, 128].map(|weight| Summary { weight, ..Summary::default() });
        assert_eq!(cut_bounds_with(&sums, 3, 256, || true), Cuts::Whole);
        assert_eq!(cut_bounds_with(&sums, 3, 256, || false), Cuts::Split(vec![0, 1, 2, 3]));
    }

    /// HNH build, `LARP_HNH_ENVOI_COUPE`: off unless asked, and a head whose
    /// detached lists do not match its title lists one by one goes whole.
    #[test]
    fn ahead_cut_is_off_by_default_and_keeps_an_unmatched_head_whole() {
        for value in [None, Some(""), Some("0"), Some("off"), Some("2")] {
            assert!(!asked(value), "{value:?}");
        }
        for value in ["1", " 1 ", "on", "TRUE"] {
            assert!(asked(Some(value)), "{value}");
        }
        let lists = [(2, false), (1, true)];
        assert!(fits(&lists, 3, &[0, 1, 2]));
        assert!(!fits(&lists, 2, &[0, 1]), "a list left out at its detach");
        assert!(!fits(&lists, 3, &[0, 1, 2, 0]), "a list run twice");
        assert!(!fits(&lists, 3, &[1, 0, 2]), "out of order");
        assert!(fits(&[], 0, &[]));
    }
}

