//! `LARP_HNH_UNE_COPIE=1` (HNH, chantier 1, piece M1 step 2; off by default):
//! one copy per big title buffer that shaders never write. Ideas of the
//! reference architecture the player follows (one home per memory zone, the
//! CPU writes straight into card memory over the large BAR); this file is
//! ours, on top of VODKA 0.7.1 (GPL-3.0-or-later, copyright and licence kept).
//!
//! VODKA 0.7.1 gives a title buffer of 1 MiB or more three holders: title
//! memory (the game's, in the PC's RAM), the CPU side of the copy
//! (`Card::staging`, as large, in the PC's RAM) and the card side. Every
//! submission copies the changed ranges from the CPU side to the card side
//! (`Host::card_before`). The CPU side exists because shaders may write the
//! copy and the CPU must then read what they wrote.
//!
//! With the switch, a copy of such a buffer is made as ONE buffer in card
//! memory the CPU maps (GPU upload heap, large BAR), like the windows over
//! loose title memory: the refresh writes title memory's changed pages into
//! it, shaders read it in card memory, nothing is staged or copied up. The
//! CPU never reads it. That holds only while no shader writes it:
//!
//! - the first declaration of a shader write to such a copy (`writing`,
//!   `closing`, `gpu_writes` of `crate::shadow`) learns the range
//!   ([`note_written`]): a copy made later for the same range is a normal one
//!   at once, and flags the copy ([`crate::shadow::Shadow::demote_wanted`]);
//! - [`mover`], called where `placeline::mover` is (under the submission
//!   lock, before any new flight is planned), swaps a flagged copy for a
//!   normal copy of VODKA's (`shadow::demote_one_copy`, the swap
//!   `place_move` makes) once no flight in the air may write the range and
//!   the copy has nothing pending. Until then it works as a mapped window
//!   shaders write does (the CPU reads it over the bus: slow, never wrong).
//!
//! Off, nothing here runs: [`wants`] answers no, [`note`] and [`mover`] return.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::shadow::Shadow;

/// Smallest buffer the single copy applies to: VODKA's `CARD_LEAST` (1 MiB).
pub(crate) const LEAST: u64 = 1 << 20;
/// Largest: VODKA's card copies stop below 1 GiB.
pub(crate) const MOST_ONE: u64 = 1 << 30;
/// Bytes of single copies alive, at most (VODKA's `CARD_MOST`).
pub(crate) const CAP_BASE: u64 = 1024 << 20;
const CAP_MOST_MB: u64 = 8 * 1024;

/// Single copies alive (bytes), made, swapped for normal ones, refused, then
/// those the mover dropped: the table no longer held them, or their
/// replacement came out a single copy again (`shadow::Demoted`).
static STATS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

// M1 admissions were counted before mapping. Record the lookup paths
// and actual results separately, without changing eligibility or the cap.
#[derive(Clone, Copy)]
pub(crate) enum Route {
    Uploaded, Owned, Fed, Mirrored, Small, Large, NoBar, NoBudget, MapFailed, Mapped,
}

static ROUTES: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];

pub(crate) fn note_route(route: Route) {
    ROUTES[route as usize].fetch_add(1, Relaxed);
}

pub(crate) fn in_range(len: u64) -> bool {
    // Match mirrored()'s 64 KiB rounding, including lengths immediately
    // below 1 MiB or 1 GiB. Never allocate or change the actual buffer.
    let size = len.saturating_add(65535) & !65535;
    (LEAST..MOST_ONE).contains(&size)
}

fn route_line() {
    use Route::*;
    let n = |r: Route| ROUTES[r as usize].load(Relaxed);
    tracing::info!(
        uploaded = n(Uploaded), owned = n(Owned), fed = n(Fed), mirrored = n(Mirrored),
        small = n(Small), large = n(Large), no_bar = n(NoBar), no_budget = n(NoBudget),
        map_failed = n(MapFailed), mapped = n(Mapped), "hnh buffer routes"
    );
    crate::poolheap::hnh_alias_line();
}

/// `LARP_HNH_UNE_COPIE=1`: read once.
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HNH_UNE_COPIE").is_ok_and(|v| {
            let v = v.trim();
            v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true")
        })
    })
}

/// The cap of single copies in bytes from `LARP_HNH_UNE_COPIE_MB` (megabytes;
/// unreadable or zero: 1,024 MB; above 8 GB: 8 GB).
pub(crate) fn cap_from(mb: Option<&str>) -> u64 {
    match mb.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(mb) if mb > 0 => mb.min(CAP_MOST_MB) << 20,
        _ => CAP_BASE,
    }
}

fn cap() -> u64 {
    static CAP: OnceLock<u64> = OnceLock::new();
    *CAP.get_or_init(|| cap_from(std::env::var("LARP_HNH_UNE_COPIE_MB").ok().as_deref()))
}

/// Whether a copy of `size` bytes (a multiple of 64 KiB) may be a single
/// copy: the switch is on, the size is in range, shaders never wrote the
/// range, and `live` bytes of single copies plus `size` fit `cap`.
pub(crate) fn eligible(on: bool, size: u64, written: bool, live: u64, cap: u64) -> bool {
    on && (LEAST..MOST_ONE).contains(&size) && !written && live.saturating_add(size) <= cap
}

static WRITTEN: Mutex<Option<HashSet<(u64, u64)>>> = Mutex::new(None);

/// HNH (`LARP_HNH_UNE_COPIE_REGISTRE`, coupe par defaut, a poser avec `LARP_HNH_UNE_COPIE`): the ranges shaders wrote are
/// kept from one run to the next, in a text file of `start len` lines in hex (default: beside the executable,
/// `une-copie-plages.txt`; `LARP_HNH_UNE_COPIE_REGISTRE=<full path>` to choose it; a relative path is refused with a
/// WARN). A range read there is made as a normal copy from the start of the run, so no single copy pays the bus reads
/// before its swap. A wrong line only costs a normal copy.
fn registry_path() -> Option<std::path::PathBuf> {
    static PATH: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        let asked = std::env::var("LARP_HNH_UNE_COPIE_REGISTRE").ok();
        let beside = || std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("une-copie-plages.txt")));
        registry_path_from(asked.as_deref(), beside).unwrap_or_else(|why| {
            tracing::warn!(
                "one copy (LARP_HNH_UNE_COPIE_REGISTRE): {why}; no registry, the ranges are learned for this run only"
            );
            None
        })
    })
    .clone()
}

/// The registry's file, from the variable: `Ok(None)` off (unset, empty, `0`, `off`, `false`, `no`); `1`, `on`, `true`:
/// beside the executable; else a full path. A relative path is refused (`Err`, the reason): it would land in whatever
/// folder the game was started from (review of the 15:12 batch, as for M2's zones file).
pub(crate) fn registry_path_from(
    var: Option<&str>,
    beside: impl FnOnce() -> Option<std::path::PathBuf>,
) -> Result<Option<std::path::PathBuf>, String> {
    match var.map(str::trim) {
        None | Some("") | Some("0") => Ok(None),
        Some(v) if ["off", "false", "no"].iter().any(|w| v.eq_ignore_ascii_case(w)) => Ok(None),
        Some(v) if v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true") => Ok(beside()),
        Some(v) => {
            let path = std::path::PathBuf::from(v);
            if path.is_absolute() {
                Ok(Some(path))
            } else {
                Err(format!(
                    "'{v}' is a relative path (it would land in the folder the game was started from); give a full path, \
                     or 1 for the file beside the executable"
                ))
            }
        }
    }
}

/// The ranges of a registry's text: `start len` per line in hex, `#` lines and bad lines left out.
pub(crate) fn parse_registry(text: &str) -> HashSet<(u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.starts_with('#') {
                return None;
            }
            let mut it = l.split_whitespace();
            let a = u64::from_str_radix(it.next()?.trim_start_matches("0x"), 16).ok()?;
            let b = u64::from_str_radix(it.next()?.trim_start_matches("0x"), 16).ok()?;
            (it.next().is_none() && b > 0).then_some((a, b))
        })
        .collect()
}

pub(crate) fn registry_line(start: u64, len: u64) -> String {
    format!("{start:#x} {len:#x}\n")
}

/// Loaded once, at the first use, when the registry is on.
fn registry_loaded() -> &'static OnceLock<()> {
    static LOADED: OnceLock<()> = OnceLock::new();
    &LOADED
}

fn load_registry() {
    registry_loaded().get_or_init(|| {
        if let Some(path) = registry_path() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let known = parse_registry(&text);
                tracing::info!("one copy (HNH): {} ranges shaders wrote, read from {}", known.len(), path.display());
                WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).extend(known);
            }
        }
    });
}

/// A shader (or a card copy) writes the copy of title range `[start, start + len)`.
pub(crate) fn note_written(start: u64, len: u64) {
    load_registry();
    let new = WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert((start, len));
    if new {
        if let Some(path) = registry_path() {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .and_then(|mut f| f.write_all(registry_line(start, len).as_bytes()));
        }
    }
}

pub(crate) fn was_written(start: u64, len: u64) -> bool {
    load_registry();
    WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.contains(&(start, len)))
}

/// Takes room for a single copy of `size` bytes for title range
/// `[start, start + len)`, if it may be one. Give it back with [`release`].
pub(crate) fn wants(start: u64, len: u64, size: u64) -> bool {
    if !enabled() {
        return false;
    }
    if size < LEAST {
        note_route(Route::Small);
    } else if size >= MOST_ONE {
        note_route(Route::Large);
    }
    let written = was_written(start, len);
    let cap = cap();
    loop {
        let live = STATS[0].load(Relaxed);
        if !eligible(true, size, written, live, cap) {
            if (LEAST..MOST_ONE).contains(&size) {
                STATS[3].fetch_add(1, Relaxed);
            }
            return false;
        }
        if STATS[0].compare_exchange(live, live + size, Relaxed, Relaxed).is_ok() {
            STATS[1].fetch_add(1, Relaxed);
            return true;
        }
    }
}

/// A single copy of `size` bytes is gone (or was not made after all).
pub(crate) fn release(size: u64) {
    STATS[0].fetch_sub(size, Relaxed);
}

static TRACKED: Mutex<Vec<Weak<Shadow>>> = Mutex::new(Vec::new());

/// A copy was stored in the table, with neither table locked.
pub(crate) fn note(copy: &Arc<Shadow>) {
    if copy.one_copy() {
        TRACKED.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::downgrade(copy));
    }
}

/// Called under the submission lock before planning any new flight: swaps the
/// flagged single copies that nothing writes now for normal copies.
pub(crate) fn mover() {
    if !enabled() {
        return;
    }
    let frame = crate::frame::current();
    let flagged: Vec<Arc<Shadow>> = {
        let mut tracked = TRACKED.lock().unwrap_or_else(|e| e.into_inner());
        if tracked.is_empty() {
            return;
        }
        let mut flagged = Vec::new();
        tracked.retain(|weak| match weak.upgrade() {
            Some(copy) if copy.demote_wanted() => {
                flagged.push(copy);
                true
            }
            Some(_) => true,
            None => false,
        });
        flagged
    };
    for copy in flagged {
        let (start, len) = copy.span();
        if crate::host::flights_write(start as usize, (start + len) as usize) || copy.writes_pending() {
            continue;
        }
        // Swapped, or answered for good (no longer in the table, or a
        // replacement that would be a single copy again): off the list, so
        // no replacement is made and thrown away at every submission.
        let counter = match crate::shadow::demote_one_copy(&copy, frame) {
            crate::shadow::Demoted::Later => continue,
            crate::shadow::Demoted::Swapped => 2,
            crate::shadow::Demoted::Gone => 4,
            crate::shadow::Demoted::Kept => 5,
        };
        STATS[counter].fetch_add(1, Relaxed);
        TRACKED.lock().unwrap_or_else(|e| e.into_inner()).retain(|w| w.upgrade().is_some_and(|c| !Arc::ptr_eq(&c, &copy)));
    }
}

/// The line of the frame-rate lines, when the switch is on.
pub(crate) fn line(_frames: f64) {
    if !enabled() {
        return;
    }
    static EVERY: AtomicU64 = AtomicU64::new(0);
    if EVERY.fetch_add(1, Relaxed) % 10 == 0 {
        route_line();
    }
    let s: [u64; 6] = std::array::from_fn(|i| STATS[i].load(Relaxed));
    tracing::info!(
        "one copy (HNH M1, LARP_HNH_UNE_COPIE=1): {} MB of title buffers' copies in card memory the CPU maps with no CPU side in \
         the PC's memory ({} made, {} swapped for normal copies once shaders wrote them, {} refused for the cap or for a range \
         shaders wrote); {} ranges known as shader-written; not swapped: {} the table no longer held, {} whose replacement \
         was a single copy again",
        s[0] >> 20,
        s[1],
        s[2],
        s[3],
        WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |w| w.len()),
        s[4],
        s[5],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    #[test]
    fn hnh_buffer_routes_use_rounded_mirror_sizes() {
        for len in [0, 1, LEAST - 65536, LEAST - 65535, LEAST, MOST_ONE - 65536, MOST_ONE - 1, MOST_ONE] {
            let actual = len.next_multiple_of(1 << 16);
            assert_eq!(in_range(len), eligible(true, actual, false, 0, CAP_BASE));
        }
        assert!(!in_range(u64::MAX));
    }

    #[test]
    fn eligible_needs_everything() {
        assert!(eligible(true, 16 * MB, false, 0, 1024 * MB));
        assert!(!eligible(false, 16 * MB, false, 0, 1024 * MB), "switch off");
        assert!(!eligible(true, MB - 65536, false, 0, 1024 * MB), "too small");
        assert!(eligible(true, MB, false, 0, 1024 * MB), "1 MiB is in");
        assert!(!eligible(true, 1 << 30, false, 0, 8192 * MB), "1 GiB is out");
        assert!(!eligible(true, 16 * MB, true, 0, 1024 * MB), "shaders wrote it");
        assert!(!eligible(true, 16 * MB, false, 1010 * MB, 1024 * MB), "over the cap");
        assert!(eligible(true, 16 * MB, false, 1008 * MB, 1024 * MB), "fits exactly");
    }

    #[test]
    fn the_cap_is_read_in_megabytes() {
        assert_eq!(cap_from(None), 1024 * MB);
        assert_eq!(cap_from(Some("2048")), 2048 * MB);
        assert_eq!(cap_from(Some(" 512 ")), 512 * MB);
        assert_eq!(cap_from(Some("0")), 1024 * MB);
        assert_eq!(cap_from(Some("x")), 1024 * MB);
        assert_eq!(cap_from(Some("99999")), 8192 * MB);
    }

    #[test]
    fn a_range_shaders_wrote_is_remembered_exactly() {
        assert!(!was_written(0x7000_0000, 5 * MB));
        note_written(0x7000_0000, 5 * MB);
        assert!(was_written(0x7000_0000, 5 * MB));
        assert!(!was_written(0x7000_0000, 6 * MB));
        assert!(!was_written(0x7100_0000, 5 * MB));
    }

    #[test]
    fn the_registry_round_trips() {
        let text = format!("# plages\n{}{}bad line\n0x10\n{} extra\n", registry_line(0x7000_0000, 5 * MB), registry_line(0x8000_0000, MB), "0x1 0x2 0x3");
        let known = parse_registry(&text);
        assert_eq!(known.len(), 2);
        assert!(known.contains(&(0x7000_0000, 5 * MB)));
        assert!(known.contains(&(0x8000_0000, MB)));
        assert!(parse_registry("0x10 0x0\n").is_empty(), "a range has a length");
    }

    #[test]
    fn the_registry_is_off_by_default() {
        let beside = || Some(std::path::PathBuf::from("C:\\x\\une-copie-plages.txt"));
        assert_eq!(registry_path_from(None, beside), Ok(None));
        assert_eq!(registry_path_from(Some("0"), beside), Ok(None));
        assert_eq!(registry_path_from(Some(" "), beside), Ok(None));
        for off in ["off", "OFF", "false", "False", " off ", "no", "No", " NO "] {
            assert_eq!(registry_path_from(Some(off), beside), Ok(None), "{off:?}");
        }
        assert_eq!(registry_path_from(Some("on"), beside), Ok(beside()));
        assert_eq!(registry_path_from(Some("1"), beside), Ok(beside()));
        assert_eq!(registry_path_from(Some("D:\\a.txt"), beside), Ok(Some(std::path::PathBuf::from("D:\\a.txt"))));
        assert_eq!(
            registry_path_from(Some("\\\\pc\\part\\a.txt"), beside),
            Ok(Some(std::path::PathBuf::from("\\\\pc\\part\\a.txt")))
        );
    }

    #[test]
    fn a_relative_registry_path_is_refused() {
        let beside = || Some(std::path::PathBuf::from("C:\\x\\une-copie-plages.txt"));
        for relative in ["plages.txt", ".\\plages.txt", "sous\\plages.txt", "D:plages.txt", "\\plages.txt", "yes"] {
            let why = registry_path_from(Some(relative), beside).expect_err(relative);
            assert!(why.contains("relative path"), "{relative:?}: {why}");
        }
    }

    #[test]
    fn off_nothing_is_taken() {
        // The test environment does not set the switch.
        if !enabled() {
            assert!(!wants(0x7200_0000, 8 * MB, 8 * MB));
        }
    }

    #[test]
    fn room_is_taken_and_given_back() {
        // Only this test moves the byte count (the others never take room).
        let before = STATS[0].load(Relaxed);
        STATS[0].fetch_add(4 * MB, Relaxed);
        assert_eq!(STATS[0].load(Relaxed), before + 4 * MB);
        release(4 * MB);
        assert_eq!(STATS[0].load(Relaxed), before);
    }
}
