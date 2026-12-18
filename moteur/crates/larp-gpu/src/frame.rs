//! Frame pacing: the title sets a frame interval and waits for each frame
//! to begin. Ours is a clock started by the first interval set, ticking
//! once per interval; the token is the frame number. Each event kind
//! (origin, vblank, flip) happens once per tick, so two waits for the same
//! kind never end on the same tick: the title polls the origin
//! with "token on time-out" (starting its next frame at once) and is paced
//! by a blocking wait for the flip before each present.
//!
//! shortcut: event offsets are ignored (every event is at the tick); tie
//! the clock to presentation if a title paces by them.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::object::{HRESULT, S_FALSE, S_OK, This};

/// What a wait returns when its time is up first.
const TIMEOUT: HRESULT = S_FALSE;
/// The frame-origin event: the one that starts frames and makes tokens.
const ORIGIN: u32 = 0;
/// Make the frame's token even if the wait times out (the title starts the
/// frame early).
const TOKEN_ON_TIMEOUT: u32 = 2;
const SIXTIETH: Duration = Duration::from_micros(16_667);
/// Final spin-wait margin before a frame-wait deadline (`1.5 ms`), absorbing
/// Windows `sleep()` timer overshoot (~0.5–1.5 ms) for smooth 30/40/60 FPS cap
/// frame pacing.
const SPIN_MARGIN: Duration = Duration::from_micros(1500);

/// Splits a wait duration into `(coarse_sleep, spin_tail)`: sleeps up to
/// [`SPIN_MARGIN`] before the deadline and spins the remaining tail.
fn sleep_spin_split(wait: Duration) -> (Duration, Duration) {
    if wait.is_zero() {
        return (Duration::ZERO, Duration::ZERO);
    }
    if wait > SPIN_MARGIN {
        (wait - SPIN_MARGIN, SPIN_MARGIN)
    } else {
        (Duration::ZERO, wait)
    }
}

/// Hybrid sleep + `SPIN_MARGIN` spin tail wait; returns immediately when
/// `wait` is zero.
fn sleep_then_spin(wait: Duration) {
    if wait.is_zero() {
        return;
    }
    let Some(deadline) = Instant::now().checked_add(wait) else {
        return;
    };
    let (coarse, _) = sleep_spin_split(wait);
    if !coarse.is_zero() {
        std::thread::sleep(coarse);
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

struct Clock {
    start: Instant,
    interval: Duration,
    /// The tick number at `start` (ticks go on across interval changes).
    first: u64,
}

// Change the cap and restart the clock under the same lock. A concurrent
// SetFrameIntervalX must not restore an interval chosen before an F10 edit.
#[derive(Default)]
struct FrameClock {
    timer: Option<Clock>,
    configured_fps: Option<u32>,
    live: Option<(Duration, u64)>,
    /// HNH build, `LARP_HNH_MODES_AU_DELA_60`: the title's own cap, given
    /// back when no cap is configured, or read in its settings block at each
    /// apply ([`note_title_fps`]); used only with the switch on (and by the
    /// probe).
    title_fps: Option<u32>,
    /// HNH build, `LARP_HNH_MODES_AU_DELA_60`: the interval the title asked
    /// last (VODKA's rules applied, before the floor), to floor the running
    /// clock again when the cadence becomes known.
    asked: Option<Duration>,
}

static CLOCK: Mutex<FrameClock> = Mutex::new(FrameClock {
    timer: None,
    configured_fps: None,
    live: None,
    title_fps: None,
    asked: None,
});
static FRAME: AtomicU64 = AtomicU64::new(0);

/// Remember the effective setting at boot without starting the title's clock.
pub fn configure_fps(fps: Option<u32>) {
    clock().configured_fps = fps;
}

/// Apply a live F10 cap immediately, including the title's commit window.
pub fn apply_live_fps(fps: Option<u32>) {
    clock().apply(fps, None, current());
}

/// Returning to the title's own value still needs the brief commit
/// protection, but must not leave a configured cap behind.
pub fn restore_title_fps(fps: Option<u32>) {
    clock().apply(None, fps, current());
}

/// HNH build, `LARP_HNH_MODES_AU_DELA_60`: the title's own cap as its
/// settings block holds it at an apply, given only when no cap of ours is
/// configured (`frame_rate = default`): the cadence its timers step by. With
/// the switch on, a clock running faster than it is held to it at once (the
/// title's 120 Hz table asks 33,333 us for 20 a second, and the floor took
/// 60 while the cadence was unknown). Off: only kept, VODKA's clock as it is.
pub fn note_title_fps(fps: Option<u32>) {
    let held = clock().note_title(fps, crate::au_dela_60::active(), crate::au_dela_60::interval, current());
    if let Some((cadence, interval)) = held {
        tracing::info!(
            cadence,
            ?interval,
            "frame interval: held to the title's own cadence (LARP_HNH_MODES_AU_DELA_60, frame_rate = default)"
        );
    }
}

impl FrameClock {
    fn apply(&mut self, configured: Option<u32>, title: Option<u32>, frame: u64) {
        self.configured_fps = configured;
        self.title_fps = title.filter(|&f| f > 0);
        let Some(fps) = configured.or(title).filter(|&f| f > 0) else {
            self.live = None;
            return;
        };
        let us = (1_000_000u64 + u64::from(fps) / 2) / u64::from(fps);
        // HNH build, `LARP_HNH_MODES_AU_DELA_60`: never faster than the display
        // lets through (off: as it is).
        let interval = crate::au_dela_60::interval(Duration::from_micros(us), Some(fps));
        // The title reads the previous value just before committing the
        // changed settings block. Absorb stale requests for four frames (#219).
        self.live = Some((interval, frame.saturating_add(4)));
        self.restart(interval);
        tracing::info!(fps, ?interval, "frame interval: applied live frame_rate setting");
    }

    fn restart(&mut self, interval: Duration) {
        // HNH build, `LARP_HNH_PLAFOND`: the driver's low latency mode paces too.
        crate::reflex::pace(u32::try_from(interval.as_micros()).unwrap_or(0));
        // A new interval starts from now, after the last tick handed out.
        let first = LAST.iter().map(|t| t.load(Ordering::Relaxed)).max().unwrap_or(0);
        self.timer = Some(Clock { start: Instant::now(), interval, first });
    }

    /// HNH build, `LARP_HNH_MODES_AU_DELA_60`: the cadence the title's timers
    /// step by (the configured cap, else the title's own; `None`: unknown).
    fn cadence(&self) -> Option<u32> {
        self.configured_fps.filter(|&f| f > 0).or(self.title_fps)
    }

    /// HNH build, `LARP_HNH_MODES_AU_DELA_60`: keeps the title's own cap
    /// (`fps`, read in its settings block); with the switch `on` and no cap
    /// configured, the running clock is floored again by `floor` (the
    /// title's last ask, the cadence now known), outside a live F10 window
    /// (whose interval is already the cap's). The cadence and the new
    /// interval when the clock changed.
    fn note_title(
        &mut self,
        fps: Option<u32>,
        on: bool,
        floor: impl Fn(Duration, Option<u32>) -> Duration,
        frame: u64,
    ) -> Option<(u32, Duration)> {
        let fps = fps.filter(|&f| f > 0);
        if self.title_fps == fps {
            return None;
        }
        self.title_fps = fps;
        if !on || self.configured_fps.is_some_and(|f| f > 0) {
            return None;
        }
        if let Some((_, until)) = self.live && frame <= until {
            return None;
        }
        let asked = self.asked?;
        let now = self.timer.as_ref()?.interval;
        let interval = floor(asked, self.cadence());
        if interval == now {
            return None;
        }
        self.restart(interval);
        Some((self.cadence().unwrap_or(0), interval))
    }

    fn effective_interval_us(&self, asked_us: u32, frame: u64) -> Duration {
        if let Some((interval, until)) = self.live && frame <= until {
            return interval;
        }
        // Adapted from @Anon0ne's #1073. Series S can request 60 Hz for a
        // configured 40 FPS at boot and on later display commits (#1023).
        match asked_us {
            16_667 if self.configured_fps == Some(40) => Duration::from_micros(25_000),
            0 => SIXTIETH,
            us => Duration::from_micros(u64::from(us)),
        }
    }
}

fn clock() -> std::sync::MutexGuard<'static, FrameClock> {
    CLOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Device method: a frame every `length` microseconds. The period is how
/// many intervals a frame may take to reach the display (pipeline depth),
/// not part of the rate.
pub(crate) extern "system" fn set_interval(
    _: This,
    _output: This,
    length: u32,
    _period: u32,
    _flags: u32,
) -> HRESULT {
    let interval = {
        let mut clock = clock();
        let interval = clock.effective_interval_us(length, current());
        // HNH build, `LARP_HNH_MODES_AU_DELA_60`: never shorter than 1 / the
        // cadence (the title's 120 Hz table asks 33,333 us for 20 a second);
        // the cadence is the configured cap, else the title's own (its
        // settings block, `note_title_fps`); off: as it is.
        clock.asked = Some(interval);
        let interval = crate::au_dela_60::interval(interval, clock.cadence());
        clock.restart(interval);
        interval
    };
    tracing::info!(?interval, asked_us = length, "frame interval: asked by the title");
    S_OK
}

/// `LARP_HNH_PLAFOND`: whether `count` frames in `elapsed` went faster than
/// 0.95 of `interval` (the driver does not keep the cap).
fn too_fast(count: u64, elapsed: Duration, interval: Duration) -> bool {
    count > 0 && elapsed.as_nanos() < u128::from(count) * interval.as_nanos() * 95 / 100
}

/// `LARP_HNH_PLAFOND`: the origin waits were last begun without the clock.
static WAS_PACED: AtomicBool = AtomicBool::new(false);

/// `LARP_HNH_PLAFOND`: frames begun without the clock's wait each took one
/// tick of the origin event (`last`), so after N of them the next tick is N
/// intervals ahead of the real time. When the clock takes over again, it is
/// put back on the time: its next tick is at most one interval away.
fn resync_clock() {
    let interval = clock_interval();
    clock().restart(interval);
}

/// `LARP_HNH_PLAFOND`'s guard: frames begun without the clock's wait are
/// counted over 2 s windows; a window whose mean interval stays under 0.95 of
/// the interval gives the wait back to the clock (said once).
fn guard_plafond() {
    static WINDOW: Mutex<Option<(Instant, u64, Duration)>> = Mutex::new(None);
    let interval = clock_interval();
    let mut w = WINDOW.lock().unwrap_or_else(|e| e.into_inner());
    let (start, count, was) = w.get_or_insert_with(|| (Instant::now(), 0, interval));
    if *was != interval {
        (*start, *count, *was) = (Instant::now(), 0, interval);
    }
    *count += 1;
    let elapsed = start.elapsed();
    if elapsed >= Duration::from_secs(2) {
        if too_fast(*count, elapsed, interval) {
            tracing::warn!(
                frames = *count,
                ?elapsed,
                ?interval,
                "LARP_HNH_PLAFOND: frames faster than 0.95 of the interval, the driver does not keep the cap; the clock's wait is back"
            );
            crate::reflex::distrust();
        }
        *w = None;
    }
}

/// The clock's interval now (a sixtieth before the title set one).
fn clock_interval() -> Duration {
    clock().timer.as_ref().map_or(SIXTIETH, |c| c.interval)
}

/// HNH build (`LARP_HNH_SONDE_TEMPS`): the cadence the clock knows (0 when
/// none) and its interval now, for the probe of the title's clocks.
pub fn hnh_probe_state() -> (u32, Duration) {
    let clock = clock();
    let cadence = clock.cadence().unwrap_or(0);
    (cadence, clock.timer.as_ref().map_or(SIXTIETH, |c| c.interval))
}

// The title can request 16,667 us even with a higher frame_rate override.
// Measure host headroom without changing its settings or simulation step.
// Only full waits are synthetic. Polls keep their original timeout and
// TOKEN_ON_TIMEOUT behavior, and a successful wait still consumes one tick.
#[cfg(feature = "replay")]
fn diagnostic_wait(unpaced: bool, blocking: bool, wait: Duration) -> Duration {
    if unpaced && blocking { Duration::ZERO } else { wait }
}

#[cfg(feature = "replay")]
fn unpaced() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| {
        let active = std::env::var("LARP_REPLAY_UNPACED").as_deref() == Ok("1");
        if active {
            tracing::warn!("CPU diagnostic: bypassing blocking frame-event waits, title simulation unchanged");
        }
        active
    })
}

/// Device method: events are scheduled at every tick.
pub(crate) extern "system" fn schedule(
    _: This,
    _kind: u32,
    _offset: u32,
    _list: *const u8,
    _flags: u32,
) -> HRESULT {
    S_OK
}

/// Frames begun so far (frame waits that ended).
pub fn current() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

/// Per event kind (origin, vblank, flip and later kinds): the last tick a
/// wait for it ended on.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn last(kind: u32) -> &'static AtomicU64 {
    &LAST[(kind as usize).min(LAST.len() - 1)]
}

/// The next tick after now and after the last one a wait for `kind` ended
/// on (an event happens once per tick: a wait woken a little early must not
/// let the next one end on the same tick), and how long until it.
fn next_tick(kind: u32) -> (u64, Duration) {
    let mut clock = clock();
    let c = clock.timer.get_or_insert_with(|| Clock {
        start: Instant::now(),
        interval: SIXTIETH,
        first: 0,
    });
    let elapsed = c.start.elapsed().as_nanos();
    let interval = c.interval.as_nanos().max(1);
    let tick =
        (c.first + (elapsed / interval + 1) as u64).max(last(kind).load(Ordering::Relaxed) + 1);
    let at = u128::from(tick - c.first) * interval;
    (
        tick,
        Duration::from_nanos(at.saturating_sub(elapsed) as u64),
    )
}

/// Device method: blocks until the next tick (or the time-out); an origin
/// wait then hands out the new frame's token. Other events keep the token
/// the title passes. Ticks are absolute (start plus whole intervals), so
/// lateness never accumulates.
pub(crate) extern "system" fn wait(
    _: This,
    kind: u32,
    timeout_ms: u32,
    _list: *const u8,
    flags: u32,
    token: *mut u64,
) -> HRESULT {
    larp_tracy::title_thread_name("title: waits for frame events");
    let _zones = crate::submitzones::enter(crate::submitzones::Place::FrameWait);
    // HNH build (`LARP_HNH_DEUX_ETAGES`, counts): the frame clock, not the layer's work.
    let _clock = crate::deuxetages::call(crate::deuxetages::Kind::FrameClock);
    let origin = kind == ORIGIN;
    if origin && !crate::reflex::driver_paces() && WAS_PACED.swap(false, Ordering::Relaxed) {
        resync_clock();
    }
    let (mut tick, mut wait) = next_tick(kind);
    let limit = Duration::from_millis(u64::from(timeout_ms));
    // A poll: its time is up before the clock's next tick can come.
    let poll = limit < clock_interval();
    let _timed = crate::framewaits::call(if poll {
        crate::framewaits::Call::EventPoll
    } else {
        crate::framewaits::Call::EventWait
    });
    // A blocking wait for an event that has happened since the last wait
    // for it ended (a frame took longer than a tick) ends at once, on the
    // tick that passed: sleeping on to the next one cost 17 ms of every
    // 730 ms frame (one run: "2.0 frame waits sleeping 16.8 ms"). Polls (a
    // time-out shorter than a tick) answer as before.
    if limit >= wait
        && tick > last(kind).load(Ordering::Relaxed) + 1
    {
        tick -= 1;
        wait = Duration::ZERO;
    }
    // HNH build, `LARP_HNH_PLAFOND`: where the driver's sleep keeps the frames
    // at the interval, a frame is not held again at the origin event (it
    // took the frame's time after the work, and the input was sampled before).
    if origin && !poll && crate::reflex::driver_paces() {
        tick = last(kind).load(Ordering::Relaxed) + 1;
        wait = Duration::ZERO;
        WAS_PACED.store(true, Ordering::Relaxed);
        guard_plafond();
    }
    #[cfg(feature = "replay")]
    let wait = diagnostic_wait(unpaced(), !poll, wait);
    let wait_us = wait.min(limit).as_micros() as u64;
    crate::framewaits::slept(wait_us);
    crate::host::note_hitch_us(crate::host::HITCH_FRAME_WAIT, wait_us);
    let hr = if wait > limit {
        sleep_then_spin(limit);
        TIMEOUT
    } else {
        sleep_then_spin(wait);
        last(kind).fetch_max(tick, Ordering::Relaxed);
        S_OK
    };
    #[cfg(feature = "diagnostics")]
    {
        use crate::copystat::{C, add};
        add(C::PaceWaits, 1);
        add(C::PaceUs, wait.min(limit).as_micros() as u64);
    }
    // A frame begun on a time-out takes no tick: its flip still does.
    if origin && (hr == S_OK || flags & TOKEN_ON_TIMEOUT != 0) {
        // Tokens count frames (consecutive), not ticks.
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        // The title's frame as it begins one: the origin event's new token.
        larp_tracy::frame_mark_named!("title frame (origin event)");
        crate::host::tick();
        crate::cardmem::pressure_tick(frame);
        crate::stall::start();
        crate::reflex::submit_begin();
        if !token.is_null() {
            // SAFETY: checked non-null; the title passes its token.
            unsafe { token.write(frame) };
        }
    }
    #[cfg(feature = "diagnostics")]
    tracing::trace!(
        kind,
        timeout_ms,
        flags,
        hr,
        tick,
        wait_us = wait.as_micros() as u64,
        frame = current(),
        "frame wait: returned"
    );
    hr
}

/// Device method: no statistics are kept, so none are returned.
pub(crate) extern "system" fn statistics(
    _: This,
    _token: u64,
    _kinds: u32,
    count: *mut u32,
    _out: *mut u8,
) -> HRESULT {
    if !count.is_null() {
        // SAFETY: checked non-null.
        unsafe { count.write(0) };
    }
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_taking_over_after_paced_frames_does_not_wait_for_them() {
        // 200 frames begun without the clock: 200 ticks of the origin event
        // ahead. Taking over again must wait one interval at most.
        let before = last(ORIGIN).load(Ordering::Relaxed);
        last(ORIGIN).store(before + 200, Ordering::Relaxed);
        let (_, ahead) = next_tick(ORIGIN);
        assert!(ahead > Duration::from_secs(1), "the state this guards against: {ahead:?}");
        resync_clock();
        let (_, wait) = next_tick(ORIGIN);
        assert!(wait <= clock_interval(), "{wait:?}");
    }

    #[test]
    fn plafond_guard_sees_frames_faster_than_the_cap() {
        let i = Duration::from_micros(16_667);
        // 120 frames in 2 s: 60 fps, kept.
        assert!(!too_fast(120, Duration::from_secs(2), i));
        // 150 frames in 2 s (13.3 ms): the cap is not kept.
        assert!(too_fast(150, Duration::from_secs(2), i));
        // Just under the 0.95 line (15.9 ms mean) is still fast.
        assert!(too_fast(127, Duration::from_secs(2), i));
        // Slower than the cap (GPU bound) is fine; no frame, no verdict.
        assert!(!too_fast(60, Duration::from_secs(2), i));
        assert!(!too_fast(0, Duration::from_secs(2), i));
    }

    #[cfg(feature = "replay")]
    #[test]
    fn unpaced_probe_leaves_poll_timeouts_and_normal_waits_alone() {
        for wait in [Duration::ZERO, Duration::from_nanos(100), SIXTIETH, Duration::from_secs(2)] {
            assert_eq!(diagnostic_wait(false, false, wait), wait);
            assert_eq!(diagnostic_wait(false, true, wait), wait);
            assert_eq!(diagnostic_wait(true, false, wait), wait);
            assert_eq!(diagnostic_wait(true, true, wait), Duration::ZERO);
        }
    }

    #[test]
    fn sleep_spin_split_keeps_zero_overhead_and_caps_spin_tail_at_1500us() {
        assert_eq!(sleep_spin_split(Duration::ZERO), (Duration::ZERO, Duration::ZERO));
        assert_eq!(
            sleep_spin_split(Duration::from_micros(500)),
            (Duration::ZERO, Duration::from_micros(500))
        );
        assert_eq!(
            sleep_spin_split(Duration::from_micros(1500)),
            (Duration::ZERO, Duration::from_micros(1500))
        );
        assert_eq!(
            sleep_spin_split(Duration::from_micros(1501)),
            (Duration::from_micros(1), Duration::from_micros(1500))
        );
        assert_eq!(
            sleep_spin_split(SIXTIETH),
            (Duration::from_micros(16_667 - 1500), Duration::from_micros(1500))
        );

        let t0 = Instant::now();
        sleep_then_spin(Duration::ZERO);
        assert!(t0.elapsed() < Duration::from_millis(5));

        sleep_then_spin(Duration::MAX);
    }

    #[test]
    fn live_fps_override_absorbs_stale_title_set_interval_during_commit() {
        let mut clock = FrameClock::default();
        clock.apply(Some(60), None, 100);
        assert_eq!(clock.effective_interval_us(33_333, 100), SIXTIETH);
        clock.apply(Some(30), None, 100);
        assert_eq!(clock.effective_interval_us(16_667, 104), Duration::from_micros(33_333));
        assert_eq!(clock.effective_interval_us(25_000, 105), Duration::from_millis(25));
    }

    #[test]
    fn configured_40_corrects_only_the_reported_interval_at_boot_and_later() {
        let clock = FrameClock { configured_fps: Some(40), ..Default::default() };
        assert!(clock.timer.is_none());
        assert_eq!(clock.effective_interval_us(16_667, 0), Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(0, 1), SIXTIETH);
        for us in [8_333, 16_666, 20_000, 25_000, 33_333, 50_000] {
            assert_eq!(clock.effective_interval_us(us, 100), Duration::from_micros(u64::from(us)));
        }
        assert_eq!(clock.effective_interval_us(16_667, 200), Duration::from_millis(25));
        for configured_fps in [None, Some(0), Some(20), Some(30), Some(45), Some(60)] {
            let clock = FrameClock { configured_fps, ..Default::default() };
            assert_eq!(clock.effective_interval_us(16_667, 0), SIXTIETH);
        }
    }

    /// HNH build, `LARP_HNH_MODES_AU_DELA_60` on, a 400 Hz display.
    fn hnh_on(asked: Duration, cadence: Option<u32>) -> Duration {
        crate::au_dela_60::floor(asked, cadence, crate::au_dela_60::Mode::On, Some(400))
    }

    fn hnh_us(us: u64) -> Duration {
        Duration::from_micros(us)
    }

    /// The clock as `set_interval` leaves it for `asked` (the floor of `on`).
    fn hnh_asked(clock: &mut FrameClock, asked: Duration) {
        clock.asked = Some(asked);
        let interval = hnh_on(asked, clock.cadence());
        clock.restart(interval);
    }

    #[test]
    fn hnh_default_frame_rate_takes_the_titles_own_cadence() {
        // frame_rate = default: no cap of ours; the title's own comes from its
        // settings block. A configured cap wins over it.
        let mut clock = FrameClock::default();
        assert_eq!(clock.cadence(), None);
        assert_eq!(clock.note_title(Some(20), true, hnh_on, 0), None, "no clock yet: the first ask is floored");
        assert_eq!(clock.cadence(), Some(20));
        // The title's 120 Hz table asks 33,333 us for 20: held to 50,000.
        hnh_asked(&mut clock, hnh_us(33_333));
        assert_eq!(clock.timer.as_ref().unwrap().interval, hnh_us(50_000));
        let configured = FrameClock { configured_fps: Some(30), title_fps: Some(20), ..Default::default() };
        assert_eq!(configured.cadence(), Some(30));
        // 0 is no cadence (never in the title's field; unknown, so 60).
        let mut zero = FrameClock::default();
        zero.note_title(Some(0), true, hnh_on, 0);
        assert_eq!(zero.cadence(), None);
    }

    #[test]
    fn hnh_a_clock_faster_than_the_titles_cadence_is_held_to_it_at_once() {
        let mut clock = FrameClock::default();
        // The ask came before the cadence was known: floored at 60 only, so
        // 33,333 us stood (20 a second would run 1.5 times too fast).
        hnh_asked(&mut clock, hnh_us(33_333));
        assert_eq!(clock.timer.as_ref().unwrap().interval, hnh_us(33_333));
        assert_eq!(clock.note_title(Some(20), true, hnh_on, 10), Some((20, hnh_us(50_000))));
        assert_eq!(clock.timer.as_ref().unwrap().interval, hnh_us(50_000));
        // The same cadence again: nothing to do.
        assert_eq!(clock.note_title(Some(20), true, hnh_on, 11), None);
        // 30: the table's 33,333 us is its own.
        assert_eq!(clock.note_title(Some(30), true, hnh_on, 12), Some((30, hnh_us(33_333))));
        // 120 asked 8,333 us before: held at 60 while unknown, then as asked.
        let mut fast = FrameClock::default();
        hnh_asked(&mut fast, hnh_us(8_333));
        assert_eq!(fast.timer.as_ref().unwrap().interval, SIXTIETH);
        assert_eq!(fast.note_title(Some(120), true, hnh_on, 1), Some((120, hnh_us(8_333))));
        // 60 with the 60 Hz table (16,667 us): already right, untouched.
        let mut sixty = FrameClock::default();
        hnh_asked(&mut sixty, SIXTIETH);
        assert_eq!(sixty.note_title(Some(60), true, hnh_on, 1), None);
    }

    #[test]
    fn hnh_the_titles_cadence_leaves_the_clock_alone_when_off_configured_or_live() {
        // Off: kept, the clock as VODKA left it.
        let mut off = FrameClock::default();
        off.asked = Some(hnh_us(33_333));
        off.restart(hnh_us(33_333));
        assert_eq!(off.note_title(Some(20), false, hnh_on, 1), None);
        assert_eq!(off.timer.as_ref().unwrap().interval, hnh_us(33_333));
        assert_eq!(off.title_fps, Some(20));
        // A configured cap: the clock follows it, not the title's own.
        let mut set = FrameClock { configured_fps: Some(30), ..Default::default() };
        hnh_asked(&mut set, hnh_us(33_333));
        assert_eq!(set.note_title(Some(20), true, hnh_on, 1), None);
        assert_eq!(set.timer.as_ref().unwrap().interval, hnh_us(33_333));
        // A live F10 window: its interval is the cap's, kept until it ends.
        let mut live = FrameClock::default();
        live.apply(Some(40), None, 100);
        live.asked = Some(hnh_us(25_000));
        live.configured_fps = None;
        assert_eq!(live.note_title(Some(20), true, hnh_on, 104), None);
        assert_eq!(live.timer.as_ref().unwrap().interval, hnh_us(25_000));
        assert_eq!(live.note_title(Some(30), true, hnh_on, 105), Some((30, hnh_us(33_333))));
    }

    #[test]
    fn live_40_survives_display_commits_until_changed_or_cleared() {
        let mut clock = FrameClock::default();
        clock.apply(Some(40), None, 100);
        assert_eq!(clock.timer.as_ref().unwrap().interval, Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(33_333, 104), Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(33_333, 105), Duration::from_micros(33_333));
        assert_eq!(clock.effective_interval_us(16_667, 200), Duration::from_millis(25));
        clock.apply(Some(60), None, 201);
        assert_eq!(clock.effective_interval_us(25_000, 201), SIXTIETH);
        assert_eq!(clock.effective_interval_us(16_667, 300), SIXTIETH);
        clock.apply(Some(40), None, 301);
        clock.apply(None, None, 302);
        assert_eq!(clock.effective_interval_us(16_667, 302), SIXTIETH);
        clock.apply(Some(40), None, 303);
        clock.apply(None, Some(40), 304);
        assert_eq!(clock.effective_interval_us(16_667, 304), Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(16_667, 309), SIXTIETH);
    }
}
