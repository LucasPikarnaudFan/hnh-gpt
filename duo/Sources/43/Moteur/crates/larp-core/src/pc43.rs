// SPDX-License-Identifier: GPL-3.0-or-later
//! Native PC policy for the common X/S engine. No guest config, files or
//! memory limits are changed. All settings are fixed before first use.
use std::io::Read;
use std::sync::OnceLock;
pub const FILES: u8 = 1;
pub const STREAM: u8 = 2;
pub const SUBMIT: u8 = 4;
pub const HEAPS: u8 = 8;
pub const ALL: u8 = FILES | STREAM | SUBMIT | HEAPS;
/// Split only immutable reads. The loader itself does one share, leaving
/// CPU time for the driver. This never changes the live PSO pool's RAM cap.
pub fn scan_width(count: usize, logical: usize, headroom: Option<(u64,u64)>) -> usize {
    let Some((commit, physical))=headroom else {return 1};
    let room = commit.min(physical) >> 30;
    if room < 3 || logical < 4 || count < 512 {return 1;}
    let budget = if room < 6 {2} else if room < 10 {4} else {8};
    (logical/2).min(budget).min(count.div_ceil(512).max(2)).max(1)
}
/// No borrowed Rc or mutable shader object leaves the owner. Each worker
/// writes only its disjoint output chunk. Spawn failures fall back locally.
pub fn ordered_scan<T:Sync>(items:&[T],width:usize,keep:impl Fn(&T)->bool+Sync)->(Vec<u8>,usize) {
    let mut flags=vec![0u8;items.len()];
    let mut used=1usize;
    let chunk=items.len().div_ceil(width.clamp(1,8)).max(1);
    let run=|part:&[T],out:&mut [u8]| {
        for (x,y) in part.iter().zip(out.iter_mut()){*y=u8::from(keep(x));}
    };
    std::thread::scope(|scope|{
        let run=&run;
        let mut jobs=items.chunks(chunk).zip(flags.chunks_mut(chunk)).enumerate();
        let local=jobs.next();
        let mut redo=Vec::new();
        for (i,(part,out)) in jobs{
            match std::thread::Builder::new().name(format!("hnh-pso-scan-{i}")).spawn_scoped(scope,move|| run(part,out)){
                Ok(_)=>used+=1,
                Err(_)=>redo.push(i),
            }
        }
        if let Some((_,(part,out)))=local {run(part,out);}
        redo
    }).into_iter().for_each(|i|{
        let end=((i+1)*chunk).min(items.len());
        run(&items[i*chunk..end],&mut flags[i*chunk..end]);
    });
    (flags,used)
}
#[test]
fn parallel_scan_preserves_order() {
    for n in [0,1,7,511,512,1025,4096,5137,65535] {
        let data:Vec<_>=(0..n).collect();
        let width=scan_width(n,32,Some((20<<30,16<<30)));
        let (actual,used)=ordered_scan(&data,width,|v| v%7==3);
        assert_eq!(actual,data.iter().map(|n|u8::from(n%7==3)).collect::<Vec<_>>());
        assert_eq!(used,width);
    }
    assert_eq!(scan_width(65535,32,Some((20<<30,16<<30))),8);
    assert_eq!(scan_width(65535,32,Some((2<<30,16<<30))),1);
    assert_eq!(scan_width(65535,32,Some((4<<30,16<<30))),2);
    assert_eq!(scan_width(65535,32,None),1);
}
/// Choose the smallest reusable spare under pressure, independent of slot
/// order. The caller excludes the current buffer, pending cuts and fences.
pub fn spare_index(candidates:impl Iterator<Item=(usize,u64)>)->Option<usize>{
    candidates.min_by_key(|(_,bytes)| *bytes).map(|(i,_)|i)
}
#[test]
fn spare_order_is_not_size_order(){
    assert_eq!(spare_index([(9,16),(2,8),(3,4),(1,4)].into_iter()),Some(3));
    assert_eq!(spare_index(std::iter::empty()),None);
}
/// Limit only *spare* upload buffers. Requests that are already queued and
/// the current arena are never recycled here. An arena made outside the
/// lock must still accept any regular piece, not just the initial request.
#[inline]
pub fn upload_limits(pressure: bool, piece:u64, max_piece:u64, block:u64, spares:usize) -> (u64,usize) {
    if !pressure || max_piece == 0 || block < max_piece { return (block,spares); }
    let size=if piece<=max_piece/16 {max_piece}
        else if piece<=max_piece/2 {max_piece.saturating_mul(2).min(block)}
        else {block};
    (size,spares.min(1))
}
#[test]
fn upload_limits_preserve_full_cut_capacity(){
    let max=4u64<<20;
    for size in [0,1,16,262144,262145,max/2,max/2+1,max] {
        assert_eq!(upload_limits(false,size,max,4*max,4),(4*max,4));
        let (block,spares)=upload_limits(true,size,max,4*max,4);
        assert!(block>=max && block<=4*max && spares==1);
        if size<=262144 {assert_eq!(block,max);}
        if size>max/2 {assert_eq!(block,4*max);}
    }
}
/// Same discontinuity threshold as the original Vulkan FSR path.
/// Only used for a presentation which has valid generation inputs.
pub fn history_gap(previous: u64, now: u64) -> bool {
    previous == u64::MAX || now < previous || now - previous > 100
}
/// Warming the temporal history must not increment the interpolated count.
pub fn keep_original(pc43: bool, fsr: bool, vulkan: bool, reset: bool) -> bool {
    pc43 && fsr && !vulkan && reset
}
fn select(profile: bool, value: Option<&str>) -> u8 {
    if !profile || cfg!(feature = "diagnostics") {
        return 0;
    }
    match value {
        Some("files") => FILES,
        Some("stream") => STREAM,
        Some("submit") => SUBMIT,
        Some("heaps") => HEAPS,
        Some("1" | "all") => ALL,
        _ => 0,
    }
}
/// Gate speculative growth only. The shared budget is the relevant one
/// for upload buffers. On a unified device with no separate host budget,
/// stay with the native memory rules. Never release a live allocation.
pub fn pause_ahead(last: bool, video: Option<[u64; 4]>, quantum: u64) -> bool {
    let Some([_, _, budget, used]) = video else {
        return false;
    };
    if budget == 0 || quantum == 0 {
        return false;
    }
    let reserve = (budget / 32).clamp(128 << 20, 512 << 20);
    let min_free = reserve.saturating_add(quantum.saturating_mul(if last { 3 } else { 1 }));
    budget.saturating_sub(used) < min_free
}
static ACTIVE: OnceLock<u8> = OnceLock::new();
const PROFILE_BYTES: u64 = 512;

fn name(mode: &str, series: &str, peer: Option<&str>) -> Option<&'static str> {
    match (mode, series, peer) {
        ("solo", "X", None) => Some("Solo-X.ini"),
        ("solo", "S", None) => Some("Solo-S.ini"),
        ("duo", "X", Some("X")) => Some("Duo-X.ini"),
        ("duo", "S", Some("S")) => Some("Duo-S.ini"),
        _ => None,
    }
}
fn decode(bytes: &[u8]) -> Option<u8> {
    if bytes.len() > PROFILE_BYTES as usize {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if lines.next() != Some("[HNH-PC43]") {
        return None;
    }
    let (mut seen, mut mask) = (0, 0);
    for line in lines {
        let (key, v) = line.split_once('=')?;
        let bit = match key.trim() {
            "Files" => FILES,
            "Streaming" => STREAM,
            "Submission" => SUBMIT,
            "Heaps" => HEAPS,
            _ => return None,
        };
        if seen & bit != 0 {
            return None;
        }
        seen |= bit;
        match v.trim() {
            "1" => mask |= bit,
            "0" => {}
            _ => return None,
        }
    }
    (seen == ALL).then_some(mask)
}
fn read_config() -> Option<u8> {
    let mode = std::env::var("HNH_GPT_1942_MODE").ok()?;
    let series = std::env::var("HNH_GPT_SERIE").ok()?;
    let peer = std::env::var_os("C22_DUO_SERIE");
    let filename = name(
        &mode,
        &series,
        peer.as_ref().map(|x| x.to_str().unwrap_or("")),
    )?;
    if let Some(value) = std::env::var_os("LARP_HNH_PC43") {
        return Some(select(true, value.to_str()));
    }
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    if !root.is_absolute() {
        return None;
    }
    let path = root.join("HNH-GPT").join("PC43").join(filename);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > PROFILE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    std::fs::File::open(&path)
        .ok()?
        .take(PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    decode(&bytes)
}
/// Resolve files before starting any queue. Never ask the filesystem from a
/// renderer, a file translation callback, a heap lock or a streaming worker.
pub fn initialize(pc_active: impl FnOnce() -> bool) -> u8 {
    *ACTIVE.get_or_init(|| {
        if cfg!(feature = "diagnostics") || std::env::var("LARP_HNH_C32_PC").as_deref() != Ok("1") {
            return 0;
        }
        let requested = read_config().unwrap_or(0);
        if requested != 0 && pc_active() {
            requested
        } else {
            0
        }
    })
}
#[inline]
pub fn enabled(bit: u8) -> bool {
    ACTIVE.get().is_some_and(|mask| *mask & bit != 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub workers: usize,
    pub scratch_mib: usize,
}
/// Reserve room for foreground work when storage, CPU translation and pipeline
/// compilation all wake at the same time. Counts are ceilings, not core pins.
/// A caller that explicitly requests a number of readers always wins.
pub fn streaming(
    reference: usize,
    logical: usize,
    efficiency: usize,
    translation: usize,
    pipelines: usize,
    available_mib: Option<u64>,
    manual: bool,
) -> Budget {
    let old = Budget {
        workers: reference,
        scratch_mib: 8,
    };
    let Some(free) = available_mib else {
        return old;
    };
    if manual
        || logical == 0
        || logical > 1024
        || efficiency > logical
        || reference == 0
        || translation == 0
        || translation > 64
        || pipelines == 0
        || pipelines > 64
    {
        return old;
    }
    let slots = if efficiency >= 4 {
        // Pipeline work may land on the same cores. Preserve at least two
        // readers when the reference provides them.
        efficiency.saturating_sub(pipelines.min(efficiency / 2))
    } else {
        let front = translation.saturating_add(pipelines).saturating_add(2);
        logical.saturating_sub(front).min(logical / 3)
    };
    let (cap, scratch_mib) = match free {
        0..=3071 => (2, 2),
        3072..=6143 => (4, 4),
        _ => (usize::MAX, 8),
    };
    // At nominal memory pressure, never halve the reference more than once.
    Budget {
        workers: reference
            .min(slots.max(2).max(reference.div_ceil(2)))
            .min(cap),
        scratch_mib,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discontinuity_and_warmup() {
        assert!(history_gap(u64::MAX, 0));
        assert!(history_gap(3, 2));
        assert!(!history_gap(1000, 1100));
        assert!(history_gap(1000, 1101));
        for dt in [4,8,12,16,20,25,33,40,50,80] {
            assert!(!history_gap(1300,1300+dt));
        }
        for bits in 0..16 {
            assert_eq!(keep_original(bits&1!=0,bits&2!=0,bits&4!=0,bits&8!=0),bits==11);
        }
    }
    #[test]
    fn profile_isolation_and_strict_settings() {
        assert_eq!(name("solo", "X", None), Some("Solo-X.ini"));
        assert_eq!(name("solo", "S", None), Some("Solo-S.ini"));
        assert_eq!(name("duo", "X", Some("X")), Some("Duo-X.ini"));
        assert_eq!(name("duo", "S", Some("S")), Some("Duo-S.ini"));
        for (m, s, p) in [
            ("solo", "S", Some("S")),
            ("duo", "X", None),
            ("duo", "S", Some("X")),
            ("solo", "../S", None),
        ] {
            assert!(name(m, s, p).is_none());
        }
        for n in 0..16u8 {
            let t = format!(
                "[HNH-PC43]\r\nFiles={}\r\nStreaming={}\r\nSubmission={}\r\nHeaps={}\r\n",
                n & 1,
                (n >> 1) & 1,
                (n >> 2) & 1,
                (n >> 3) & 1
            );
            assert_eq!(decode(t.as_bytes()), Some(n));
            for suffix in ["Heaps=0", "Path=x", "Override=1", "Files=off", "a"] {
                assert!(decode(format!("{t}{suffix}").as_bytes()).is_none());
            }
        }
        assert_eq!(decode(b"[HNH-PC43]\nFiles=1"), None);
        assert_eq!(decode(&[0; 513]), None);
    }
    #[test]
    fn closed_by_default() {
        assert_eq!(select(true, None), 0);
        for value in ["all", "1", "files", "submit", "stream", "heaps"] {
            assert_eq!(select(false, Some(value)), 0);
        }
        assert_eq!(select(true, Some("invalid")), 0);
        if !cfg!(feature = "diagnostics") {
            assert_eq!(select(true, Some("1")), ALL);
        }
    }
    #[test]
    fn separate_local_and_shared_and_allow_recovery() {
        let q = 64 << 20;
        let sample = |left: u64| Some([8u64 << 30, 8u64 << 30, 8u64 << 30, (8u64 << 30) - left]);
        assert!(!pause_ahead(false, None, q));
        assert!(!pause_ahead(true, Some([3, 5, 0, 0]), q));
        assert!(!pause_ahead(false, sample(1024 << 20), q));
        assert!(pause_ahead(false, sample(319 << 20), q));
        assert!(!pause_ahead(false, sample(320 << 20), q));
        assert!(pause_ahead(true, sample(320 << 20), q));
        assert!(!pause_ahead(true, sample(448 << 20), q));
        assert!(pause_ahead(false, Some([0, 0, 128, 160]), q));
    }
    #[test]
    fn hardware_cases() {
        for _series in ["X", "S"] {
            assert_eq!(streaming(12, 16, 0, 8, 4, Some(16384), false).workers, 6);
            assert_eq!(streaming(8, 24, 8, 8, 4, Some(16384), false).workers, 4);
            assert_eq!(
                streaming(2, 8, 0, 4, 2, Some(2000), false),
                Budget {
                    workers: 2,
                    scratch_mib: 2
                }
            );
            assert_eq!(
                streaming(12, 24, 12, 8, 4, Some(5000), false),
                Budget {
                    workers: 4,
                    scratch_mib: 4
                }
            );
        }
    }
    #[test]
    fn no_cap_increases_or_manual_overrides() {
        for n in 1..=96 {
            for previous in [1, 2, 4, 6, 8, 12, 16, 24, 64] {
                for e in [0, n / 2, n] {
                    for free in [
                        None,
                        Some(0),
                        Some(3071),
                        Some(3072),
                        Some(6143),
                        Some(6144),
                        Some(1 << 32),
                    ] {
                        let r = streaming(previous, n, e, 4, 2, free, false);
                        assert!(
                            (1..=previous).contains(&r.workers)
                                && [2, 4, 8].contains(&r.scratch_mib)
                        );
                        assert_eq!(
                            streaming(previous, n, e, 4, 2, free, true),
                            Budget {
                                workers: previous,
                                scratch_mib: 8
                            }
                        );
                        if free.is_none() {
                            assert_eq!(r.workers, previous);
                        }
                    }
                }
            }
        }
    }
}
