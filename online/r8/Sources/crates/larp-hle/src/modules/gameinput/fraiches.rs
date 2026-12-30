//! HNH build (chantier 7, 15 Dec. 2026), `LARP_HNH_TOUCHES_FRAICHES=1`
//! (`on`, `true`; off by default): the title's read of its pad gets the
//! keyboard and the mouse as they are at that instant.
//!
//! The poll thread reads the host every 8 ms (`super::POLL`) and the title
//! reads its pad's current reading once a frame, so the keys behind a
//! reading are up to 8 ms old when the title reads them, 4 on average. With
//! the switch, a current reading of the pad first reads the keyboard and the
//! mouse again, on the title's thread, and makes the pad's reading from them
//! (`Hub::refresh`, `State::refresh`): what the poll does with them, over the
//! host's pads as its last poll joined them. The taps (`super::taps`) see
//! one more sample, as they see the poll's: a press between two reads still
//! reaches one read, and two presses reach three reads as down, up, down.
//!
//! What is left to the poll, as before: the host's pads, the keyboard's own
//! reading, the device callbacks, the layer's menu and its keys (F10, F9,
//! F7), the title's own menus and map, and a title held for its pipelines.
//! A read that finds the poll reading does not wait for it (its reading
//! comes within the poll; the two never cross: one sampler at a time,
//! `Hub::sampling`), and one that comes under a millisecond after a sample
//! takes that sample.
//!
//! A read asks the host about the keys a poll has found held since the
//! start, not about the whole keyboard ([`watched`]): 244 queries a read
//! would cost the title's thread what they cost the poll's (measured out of
//! the game: `the_keyboard_query_cost_is_printed`), and a key nobody has
//! pressed yet is up. Its first press comes with the poll's next sample, as
//! without the switch; from then on each read asks about it.
//!
//! `LARP_HNH_TOUCHES_VITE` (`super::hnh_vite`) holds this switch and lifts
//! both limits: a read asks about every key of a game's keyboard, and waits
//! for the poll thread's sample when one is under way.
//!
//! A line every five seconds says what the reads cost on the title's thread
//! and how old the keys would have been without them ([`line`]).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// Whether `LARP_HNH_TOUCHES_FRAICHES` is `1` (`on`, `true`).
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_TOUCHES_FRAICHES")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
            // HNH: `LARP_HNH_TOUCHES_VITE` holds this switch too.
            || super::hnh_vite::on();
        if on {
            tracing::info!(
                "keys (HNH, LARP_HNH_TOUCHES_FRAICHES): on; the title's read of its pad gets the keyboard and the \
                 mouse as they are at that instant, not as the poll last read them (every {} ms); a line every {} s",
                super::POLL.as_millis(),
                LINE_EVERY_US / 1_000_000,
            );
        }
        on
    })
}

/// A sample this young is taken as it is: microseconds.
pub(super) const RECENT_US: u64 = 1_000;

const LINE_EVERY_US: u64 = 5_000_000;

/// Why a read of the pad left the keys as the poll made them.
#[derive(Clone, Copy)]
pub(super) enum Skip {
    /// Sampled under [`RECENT_US`] before.
    Recent = 0,
    /// The poll thread is reading the host.
    Busy = 1,
    /// The layer's menu is open, or its key is held.
    Menu = 2,
    /// The title's own menus or its map have the mouse.
    Ui = 3,
    /// The title is held for its pipelines, or the pad has no reading yet.
    Hold = 4,
}
const SKIPS: usize = 5;

/// When the keyboard and the mouse were last sampled, by the poll or by a
/// read (`super::now`'s microseconds).
static SAMPLED_AT: AtomicU64 = AtomicU64::new(0);

/// Since the last line: reads of the pad, those that sampled, their
/// nanoseconds and the longest, the age the keys had before them in
/// microseconds and the oldest, those that changed the pad's reading, and
/// the reads left as they were, by [`Skip`].
static READS: AtomicU64 = AtomicU64::new(0);
static FRESH: AtomicU64 = AtomicU64::new(0);
static COST_NS: AtomicU64 = AtomicU64::new(0);
static COST_MOST_NS: AtomicU64 = AtomicU64::new(0);
static AGE_US: AtomicU64 = AtomicU64::new(0);
static AGE_MOST_US: AtomicU64 = AtomicU64::new(0);
static CHANGED: AtomicU64 = AtomicU64::new(0);
static SKIPPED: [AtomicU64; SKIPS] = [const { AtomicU64::new(0) }; SKIPS];
/// When the next line is due, and when the counts began (microseconds).
static LINE_AT: AtomicU64 = AtomicU64::new(0);
static SINCE: AtomicU64 = AtomicU64::new(0);

/// The keys a poll has found held since the start, a bit a virtual key: the
/// ones a read asks the host about ([`watched`]).
static SEEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// The layer's own keys (F10 the menu, F9 the panel, F7 the first person): a
/// read asks about them from the start, to leave them to the poll.
const OURS: [u8; 3] = [0x79, 0x78, 0x76];

/// The poll found `vk` held.
pub(super) fn seen(vk: u8) {
    let (word, bit) = (&SEEN[usize::from(vk >> 6)], 1u64 << (vk & 63));
    if word.load(Relaxed) & bit == 0 {
        word.fetch_or(bit, Relaxed);
    }
}

/// Whether a read asks the host about `vk`: a key a poll has found held
/// since the start, or one of the layer's own. Any other key is taken as up,
/// as every poll so far found it.
pub(super) fn watched(vk: u8) -> bool {
    OURS.contains(&vk)
        || SEEN[usize::from(vk >> 6)].load(Relaxed) & (1u64 << (vk & 63)) != 0
        // HNH (`LARP_HNH_TOUCHES_VITE`): the first press of a key too.
        || (super::hnh_vite::on() && super::hnh_vite::du_clavier(vk))
}

/// How many keys a read asks the host about now.
fn asked_about() -> u64 {
    (0..=u8::MAX).filter(|&vk| watched(vk)).count() as u64
}

/// The keyboard and the mouse were sampled at `at`.
pub(super) fn sampled(at: u64) {
    SAMPLED_AT.fetch_max(at, Relaxed);
}

/// How old the last sample is at `now`, in microseconds.
pub(super) fn age(now: u64) -> u64 {
    now.saturating_sub(SAMPLED_AT.load(Relaxed))
}

/// A read of the pad left the keys as they were.
pub(super) fn skipped(why: Skip, now: u64) {
    READS.fetch_add(1, Relaxed);
    SKIPPED[why as usize].fetch_add(1, Relaxed);
    said(now);
}

/// A read of the pad sampled the keyboard and the mouse: it took `cost` on
/// the title's thread, the keys were `age_us` old before it, and the pad's
/// reading changed or not.
pub(super) fn refreshed(cost: Duration, age_us: u64, changed: bool, now: u64) {
    let ns = cost.as_nanos() as u64;
    READS.fetch_add(1, Relaxed);
    FRESH.fetch_add(1, Relaxed);
    COST_NS.fetch_add(ns, Relaxed);
    COST_MOST_NS.fetch_max(ns, Relaxed);
    AGE_US.fetch_add(age_us, Relaxed);
    AGE_MOST_US.fetch_max(age_us, Relaxed);
    CHANGED.fetch_add(u64::from(changed), Relaxed);
    said(now);
}

/// What was counted since the last line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Counts {
    reads: u64,
    fresh: u64,
    cost_ns: u64,
    cost_most_ns: u64,
    age_us: u64,
    age_most_us: u64,
    changed: u64,
    skipped: [u64; SKIPS],
    /// The keys a read asks the host about, when the line is written.
    asked: u64,
}

/// Writes the line when it is due: by the first read past the time.
fn said(now: u64) {
    let due = LINE_AT.load(Relaxed);
    if due == 0 {
        // The first read: the counts begin here.
        if LINE_AT
            .compare_exchange(0, now + LINE_EVERY_US, Relaxed, Relaxed)
            .is_ok()
        {
            SINCE.store(now, Relaxed);
        }
        return;
    }
    if now < due
        || LINE_AT
            .compare_exchange(due, now + LINE_EVERY_US, Relaxed, Relaxed)
            .is_err()
    {
        return;
    }
    let counts = Counts {
        reads: READS.swap(0, Relaxed),
        fresh: FRESH.swap(0, Relaxed),
        cost_ns: COST_NS.swap(0, Relaxed),
        cost_most_ns: COST_MOST_NS.swap(0, Relaxed),
        age_us: AGE_US.swap(0, Relaxed),
        age_most_us: AGE_MOST_US.swap(0, Relaxed),
        changed: CHANGED.swap(0, Relaxed),
        skipped: std::array::from_fn(|i| SKIPPED[i].swap(0, Relaxed)),
        asked: asked_about(),
    };
    let since = SINCE.swap(now, Relaxed);
    tracing::info!("{}", line(&counts, now.saturating_sub(since) as f64 / 1e6));
}

/// The line of `counts` over `seconds`.
fn line(c: &Counts, seconds: f64) -> String {
    let fresh = c.fresh.max(1) as f64;
    format!(
        "keys (HNH, LARP_HNH_TOUCHES_FRAICHES): {} reads of the pad in {:.1} s, {} with the keyboard and the mouse read \
         at that instant; cost {:.0} us a read on the title's thread, at most {:.0}; the keys were {:.1} ms old before \
         it on average, {:.1} at most; {} of these reads changed the pad's reading; left as the poll made them: {} \
         sampled under 1 ms before, {} with the poll reading, {} in the layer's menu, {} in the title's menus or map, \
         {} with the title held or no reading yet; {} keys asked about a read",
        c.reads,
        seconds,
        c.fresh,
        c.cost_ns as f64 / 1e3 / fresh,
        c.cost_most_ns as f64 / 1e3,
        c.age_us as f64 / 1e3 / fresh,
        c.age_most_us as f64 / 1e3,
        c.changed,
        c.skipped[Skip::Recent as usize],
        c.skipped[Skip::Busy as usize],
        c.skipped[Skip::Menu as usize],
        c.skipped[Skip::Ui as usize],
        c.skipped[Skip::Hold as usize],
        c.asked,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `LARP_HNH_TOUCHES_FRAICHES` is not set in the tests: the title's
    /// reads sample nothing.
    #[test]
    fn off_without_the_switch() {
        assert!(std::env::var_os("LARP_HNH_TOUCHES_FRAICHES").is_none());
        assert!(!on());
    }

    #[test]
    fn the_line_gives_the_cost_and_the_age_per_sampling_read() {
        let counts = Counts {
            reads: 200,
            fresh: 160,
            cost_ns: 160 * 31_400,
            cost_most_ns: 212_000,
            age_us: 160 * 4_100,
            age_most_us: 8_300,
            changed: 12,
            skipped: [20, 5, 9, 4, 2],
            asked: 27,
        };
        assert_eq!(
            line(&counts, 5.0),
            "keys (HNH, LARP_HNH_TOUCHES_FRAICHES): 200 reads of the pad in 5.0 s, 160 with the keyboard and the mouse \
             read at that instant; cost 31 us a read on the title's thread, at most 212; the keys were 4.1 ms old \
             before it on average, 8.3 at most; 12 of these reads changed the pad's reading; left as the poll made \
             them: 20 sampled under 1 ms before, 5 with the poll reading, 9 in the layer's menu, 4 in the title's \
             menus or map, 2 with the title held or no reading yet; 27 keys asked about a read"
        );
        // No sampling read: no division by nothing.
        assert!(
            line(
                &Counts {
                    reads: 3,
                    skipped: [3, 0, 0, 0, 0],
                    ..Counts::default()
                },
                5.0
            )
            .contains("cost 0 us")
        );
    }

    /// A read asks about the layer's keys from the start, and about a key
    /// once a poll has found it held; a key nobody pressed is not asked
    /// about.
    #[test]
    fn a_read_asks_about_the_keys_a_poll_has_found_held() {
        // F10, F9 and F7, before any poll.
        assert!(watched(0x79) && watched(0x78) && watched(0x76));
        // Pause/Break (0x13) and Scroll Lock (0x91): no other test holds them.
        assert!(!watched(0x13) && !watched(0x91));
        let before = asked_about();
        seen(0x13);
        seen(0x13);
        assert!(watched(0x13) && !watched(0x91));
        assert_eq!(asked_about(), before + 1);
        // The highest and the lowest keys have their bits too.
        seen(0xFE);
        seen(0x08);
        assert!(watched(0xFE) && watched(0x08) && !watched(0x91));
    }

    /// The last sample's time only goes forward, whichever thread says it.
    #[test]
    fn the_newest_sample_counts() {
        sampled(5_000_000_000);
        sampled(4_999_999_000);
        assert_eq!(age(5_000_000_400), 400);
        assert_eq!(age(4_000_000_000), 0);
    }
}
