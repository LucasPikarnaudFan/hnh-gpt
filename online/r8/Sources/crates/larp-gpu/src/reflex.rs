//! Reflex (NVIDIA's low latency mode): the driver holds the title's update
//! thread at the start of a game tick until the card can take the frame that
//! tick makes, so the frame's input is read as late as it can be and no
//! frame waits in the queue behind another.
//!
//! The driver needs two things from an application: a call in which it may
//! sleep, just before a frame's simulation reads its input, and markers that
//! say where a frame's simulation, its submission and its present begin and
//! end, each with the frame's number. The title has neither (a console has
//! no such driver), so the layer gives both from what it knows of the
//! title's frame:
//!
//! - The sleep and the simulation's markers stand around the title's
//!   in-game tick (`larp_game::hooks::Hooks::ingame_tick`), on its update
//!   thread: the tick runs the job graph that reads the pads, updates the
//!   game, then waits for the render thread and builds the frame's draws.
//! - The submission begins where the title's submit thread begins a frame
//!   (the origin event, [`crate::frame`]) and ends at its present; the
//!   present's markers stand around the layer's present of it. With frame
//!   generation that is where the frame is handed over: the driver puts the
//!   number on the swap chain's next present, whichever picture that shows.
//!
//! A frame's number is given at its tick and has to stand on its present,
//! which another thread makes a tick or two later. It goes there with the
//! frame, by the three places where the title hands a frame on:
//!
//! - The update thread flips the frame heaps once in the tick, when the
//!   render thread has finished the frame before and before it is let into
//!   this one ([`frame_built`]): the tick's number waits there for the
//!   render thread. A number still waiting from an earlier flip is of a
//!   frame the render thread never began.
//! - The render thread begins a frame by posting its token item to the
//!   submit thread ([`frame_posted`], `Hooks::post_frame_token`): the
//!   number joins a queue in the items' order, or with no number waiting
//!   (a frame no tick built: the loading screen) a new one does.
//! - The submit thread runs that item as the origin event and takes the
//!   queue's oldest number; the present that follows carries it.
//!
//! A tick that builds no frame (a change of the game's state) marks a
//! simulation whose number no present takes.
//!
//! The calls are NVAPI's (`nvapi64.dll`): the driver's own on Windows, and
//! under Proton dxvk-nvapi's, which hands them to vkd3d-proton's low latency
//! device (`VK_NV_low_latency2`). dxvk-nvapi numbers the frames anew in the
//! order it first sees each; vkd3d-proton takes the number 0 as none,
//! expects the presents' numbers to rise, and gives each submission the
//! lowest number of a simulation start above the last present's end. Numbers
//! from one counter, first marked at their ticks and presented in the ticks'
//! order, meet all of it; where frames of ticks and frames of none mix (into
//! and out of the loading screen) a present can come out of order, and
//! vkd3d-proton then leaves it without a number.
//!
//! The mode is asked for ([`set`]: off, on, or on with boost, which also
//! holds the card at its highest clock whatever the load) by the layer's
//! settings, at the start and from its menu while the title runs. What is
//! asked for is given to the driver by the title's thread that next comes
//! to a tick, an origin event or a present, so these calls are first made
//! where the host device is sure to be there. Under Proton NVAPI is not
//! loaded at all while the mode stays off; on Windows the driver profile
//! has loaded it before the device (`crate::nvprofile`).
//!
//! HNH build (latency team, 14 Dec. 2026), `LARP_HNH_LATENCE=1`, off by
//! default: the driver's own report of the frames' latency
//! (`NvAPI_D3D_GetLatency`, the last 64 frames' stamps) is read about once
//! a second by a thread of its own, off the title's threads, and a line
//! every [`LINE_EVERY`] gives, over the rendered frames of a tick, the PC
//! latency (from the input's reading, else the simulation's start, to the
//! end of the card's work, as NVIDIA's overlay counts it) and its parts,
//! on average and at the 95th percentile ([`latency_line`]). With it the
//! title's input reading in a tick is marked too (`INPUT_SAMPLE`,
//! [`input_sampled`]), through NVAPI only. With Streamline set up the report
//! is read all the same, through NVAPI, without that marker.
//!
//! HNH build (chantier 7, 15 Dec. 2026), `LARP_HNH_LATENCE_KIT=1` with it,
//! off by default ([`latence_kit`]): with Streamline set up the input's
//! reading is marked too, through Streamline; the latency line then ends
//! with the way Reflex goes and the frame's waits between its present and
//! the card ([`waits`]), with Streamline or without, for the two runs to be
//! set side by side.
//!
//! HNH build (28 Dec. 2026), `LARP_HNH_ESSAIS` with `reperes`, `sommeil` or
//! `elan`, off by default ([`hnh_sommeil`]): three trials of what makes the
//! driver hold the title with DLSS frame generation. What they change is
//! decided and given to the driver at a tick's beginning only.
//!
//! HNH build (29 Dec. 2026), `LARP_HNH_DEPART_JUSTE=1`, off by default
//! ([`hnh_depart`]): a tick that would wait for the render thread after it
//! has read the pads waits before it reads them, behind the driver's sleep.
//!
//! HNH build (30 Dec. 2026), `LARP_HNH_REFLEX_AVANCE=<us>`, off by default
//! ([`hnh_avance`]): with DLSS frame generation the title leaves a little
//! before the driver's sleep ends, where the card waits for its lists.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::core::Interface;

pub(crate) mod hnh_avance;
mod hnh_fin;
mod hnh_depart;
pub(crate) mod hnh_sommeil;

pub use hnh_depart::rendez_vous;

/// NVAPI's functions, by their numbers for `nvapi_QueryInterface`.
const INITIALIZE: u32 = 0x0150_E828;
const SET_SLEEP_MODE: u32 = 0xAC1C_A9E0;
const SLEEP: u32 = 0x852C_D1D2;
const SET_LATENCY_MARKER: u32 = 0xD998_4C05;
/// HNH build (`LARP_HNH_LATENCE`): `NvAPI_D3D_GetLatency`.
const GET_LATENCY: u32 = 0x1A58_7F9C;

/// `NV_SET_SLEEP_MODE_PARAMS_V1`.
#[repr(C)]
struct SleepMode {
    version: u32,
    low_latency: u8,
    boost: u8,
    /// The shortest frame the driver's sleep allows, 0 for no limit.
    minimum_interval_us: u32,
    use_markers: u8,
    use_min_queue_time: u8,
    reserved: [u8; 30],
}

/// `NV_LATENCY_MARKER_PARAMS_V1`.
#[repr(C)]
struct Marker {
    version: u32,
    frame: u64,
    kind: u32,
    reserved0: u64,
    reserved: [u8; 56],
}

const _: () = assert!(size_of::<SleepMode>() == 44 && size_of::<Marker>() == 88);

/// HNH build (`LARP_HNH_LATENCE`): `NV_LATENCY_RESULT_PARAMS_V1`'s
/// `FrameReport`, one frame's stamps in the driver's clock (microseconds),
/// 0 for a stamp the frame did not have.
#[derive(Clone, Copy)]
#[repr(C)]
struct FrameReport {
    frame: u64,
    input_sample: u64,
    sim_start: u64,
    sim_end: u64,
    submit_start: u64,
    submit_end: u64,
    present_start: u64,
    present_end: u64,
    driver_start: u64,
    driver_end: u64,
    os_queue_start: u64,
    os_queue_end: u64,
    gpu_start: u64,
    gpu_end: u64,
    /// The card's time on the frame between its start and end, without the
    /// idle time in between.
    gpu_active_us: u32,
    /// From the frame before's end of the card's work to this one's.
    gpu_frame_us: u32,
    reserved: [u8; 120],
}

/// `NV_LATENCY_RESULT_PARAMS_V1`: the last 64 frames' reports.
#[repr(C)]
struct LatencyResult {
    version: u32,
    reports: [FrameReport; 64],
    reserved: [u8; 32],
}

const _: () = assert!(size_of::<FrameReport>() == 240 && size_of::<LatencyResult>() == 15400);

/// `NvAPI_D3D_GetLatency`'s signature.
type GetLatency = unsafe extern "C" fn(*mut c_void, *mut LatencyResult) -> i32;

/// A structure's version word: its size, and version 1 above it.
pub(crate) const fn version<T>() -> u32 {
    size_of::<T>() as u32 | 1 << 16
}

/// `NV_LATENCY_MARKER_TYPE`.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Kind {
    SimulationStart = 0,
    SimulationEnd = 1,
    SubmitStart = 2,
    SubmitEnd = 3,
    PresentStart = 4,
    PresentEnd = 5,
    /// HNH build (`LARP_HNH_LATENCE`): the title reads its input.
    InputSample = 6,
}

struct Api {
    /// The host device (it lives as long as the process), as NVAPI takes it.
    device: usize,
    set_sleep_mode: unsafe extern "C" fn(*mut c_void, *mut SleepMode) -> i32,
    sleep: unsafe extern "C" fn(*mut c_void) -> i32,
    marker: unsafe extern "C" fn(*mut c_void, *mut Marker) -> i32,
    /// HNH build: looked for only with `LARP_HNH_LATENCE=1`.
    get_latency: Option<GetLatency>,
}

/// HNH build: whether `LARP_HNH_LATENCE` is `1` (`on`, `true`): the
/// driver's latency report and the input's marker. Off by default.
pub(crate) fn latence() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HNH_LATENCE")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// HNH build: whether `LARP_HNH_LATENCE_KIT` is `1` (`on`, `true`), with
/// `LARP_HNH_LATENCE`: where Reflex goes through Streamline, the driver's
/// latency report is read all the same and the input's reading is marked
/// through Streamline, for a latency line to set beside the one of a run
/// without Streamline. The report is read through NVAPI on the report's
/// thread: it is the driver's, whichever way the markers went (Streamline's
/// `sl.reflex` gives them to NVAPI's `SetLatencyMarker` with the frame's
/// number), and Streamline's own reading of it (`slReflexGetState`) is not
/// for a thread of its own (`sl_reflex.h`: not thread safe; and a failed
/// status read there turns its sleep and markers off). Off by default: with
/// Streamline, then, the report is read without the input's marker.
pub(crate) fn latence_kit() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        latence()
            && std::env::var("LARP_HNH_LATENCE_KIT")
                .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// HNH build: whether `LARP_HNH_PLAFOND` is `1` (`on`, `true`): the frame
/// clock's interval is given to the driver as the low latency mode's minimum
/// interval (`SetSleepMode`), so that the update thread's sleep paces the
/// frames, before the input is read, and the submit thread no longer waits
/// for the clock's tick before a frame (`frame::wait`). Off by default.
pub(crate) fn plafond() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HNH_PLAFOND")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// The interval given to the driver (`LARP_HNH_PLAFOND`), in microseconds; 0
/// if none, and whether the driver has the mode on with it through NVAPI.
static PACE_US: AtomicU32 = AtomicU32::new(0);
static PACED: AtomicBool = AtomicBool::new(false);

/// `LARP_HNH_PLAFOND`: the frames went faster than the interval, so the
/// driver does not keep it: the clock's wait is back for the rest of the run.
static DISTRUSTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn distrust() {
    DISTRUSTED.store(true, Relaxed);
}

/// `LARP_HNH_PLAFOND`: the frame clock's interval is now `us` microseconds.
/// Given to the driver at the next call that asks for the mode.
pub(crate) fn pace(us: u32) {
    if plafond() {
        BASE_US.store(us, Relaxed);
        apply_pace();
    }
}

/// The interval given to the driver: the clock's (`BASE_US`), or with
/// `LARP_HNH_PLAFOND_ADAPTATIF` the adaptive one when it is longer.
fn apply_pace() {
    let base = BASE_US.load(Relaxed);
    let wanted = if adaptive() && base > 0 { base.max(ADAPT_US.load(Relaxed)) } else { base };
    if PACE_US.swap(wanted, Relaxed) != wanted {
        GIVEN.store(NONE, Relaxed);
    }
}

/// HNH build: whether `LARP_HNH_PLAFOND_ADAPTATIF` is `1` (`on`, `true`), with
/// `LARP_HNH_PLAFOND=1`: the cap follows the recent frame time (1.05 times
/// its 75th percentile, never under the clock's interval), so that the card
/// is not saturated by the heavy frames, whose queue is the peaks of the
/// latency. Off by default.
pub(crate) fn adaptive() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        plafond()
            && std::env::var("LARP_HNH_PLAFOND_ADAPTATIF")
                .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// HNH build: `LARP_HNH_REFLEX_BOOST=1` asks Reflex's Boost mode (the card
/// held at its highest clock) where the mode would be On. Off by default, and
/// with the trial `elan`, which asks for it in turns ([`hnh_sommeil`]).
fn boost_asked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HNH_REFLEX_BOOST")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    }) && !crate::hnh_essais::prevu(crate::hnh_essais::Essai::Elan)
}

/// The clock's interval, the adaptive one, and the time slept by the driver
/// since the last present (`LARP_HNH_PLAFOND_ADAPTATIF`).
static BASE_US: AtomicU32 = AtomicU32::new(0);
static ADAPT_US: AtomicU32 = AtomicU32::new(0);
static SLEPT_SINCE: AtomicU64 = AtomicU64::new(0);
/// When the adaptive cap last changed.
static CHANGED: Mutex<Option<Instant>> = Mutex::new(None);

/// Frames' work times taken before a new target (a half second at 60).
const ADAPT_EVERY: usize = 30;
const ADAPT_KEEP: usize = 120;
/// A frame longer than this (a load, a menu) is not a sample.
const ADAPT_LONGEST_US: u64 = 200_000;
/// The target never goes above this (20 frames a second).
const ADAPT_MOST_US: u32 = 50_000;
/// The most the cap may rise in a second, in us, whatever its value. Review of
/// lot 2100 (C6 minor): at 10 % a second alone, work inflated by waits that
/// are not Reflex's (a Present that blocks, a wait for the card) took it from
/// 16.7 to 50 ms in about 15 s; with this, a minute at least.
const ADAPT_RISE_US_PER_S: u64 = 500;
/// The longest time since the last change a rise counts, in ms: a step is then
/// at most 3 ms, above the 5 % a change needs where the cap is highest (2.5 ms
/// at [`ADAPT_MOST_US`]), and no long calm gives a jump.
const ADAPT_RISE_CREDIT_MS: u64 = 6_000;

/// The adaptive interval for these frames' work times (us): 1.05 times the
/// 75th percentile, between `base` and [`ADAPT_MOST_US`] (at least `base`).
fn adaptive_target(work_us: &[u32], base: u32) -> u32 {
    if work_us.is_empty() {
        return base;
    }
    let mut v = work_us.to_vec();
    v.sort_unstable();
    let p75 = v[(v.len() * 3 / 4).min(v.len() - 1)];
    let p50 = v[v.len() / 2];
    // Never above twice the median: a wait that is not work (a load, a menu
    // the title makes slow) cannot pull the cap up without a limit.
    let target = (u64::from(p75) * 105 / 100).min(u64::from(p50) * 2) as u32;
    target.clamp(base, ADAPT_MOST_US.max(base))
}

/// The most the cap may rise: 10 % of its value and at most
/// [`ADAPT_RISE_US_PER_S`] for each second since the last change, counted for
/// [`ADAPT_RISE_CREDIT_MS`] at most (it falls as fast as the frames get
/// lighter).
fn adaptive_rise(current: u32, target: u32, since: Duration) -> u32 {
    let ms = (since.as_millis() as u64).min(ADAPT_RISE_CREDIT_MS);
    let room = (u64::from(current) * ms / 10_000).min(ADAPT_RISE_US_PER_S * ms / 1_000);
    target.min(current.saturating_add(room.min(u64::from(u32::MAX)) as u32))
}

/// Whether the target differs from the given interval enough (5 %) to give it
/// to the driver again.
fn adaptive_changed(current: u32, target: u32) -> bool {
    u64::from(current.abs_diff(target)) * 20 > u64::from(current.max(1))
}

/// The cap to give for `target` when the given one is `current` and the last
/// change (or the first target) was `since` ago: bounded by
/// [`adaptive_rise`], and only for a change of more than 5 %
/// ([`adaptive_changed`]); `None` keeps the given one.
fn adaptive_next(current: u32, target: u32, since: Duration) -> Option<u32> {
    let next = adaptive_rise(current, target, since);
    adaptive_changed(current, next).then_some(next)
}

/// `LARP_HNH_PLAFOND_ADAPTATIF`, at each present: the frame's work time is the
/// time since the last present less what the driver made the update thread
/// sleep (the cap's own wait, which must not feed the next cap).
fn adapt_sample() {
    static STATE: Mutex<(Option<Instant>, Vec<u32>, usize)> = Mutex::new((None, Vec::new(), 0));
    let mut st = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    let slept = SLEPT_SINCE.swap(0, Relaxed);
    let Some(last) = st.0.replace(now) else { return };
    let interval = now.duration_since(last).as_micros() as u64;
    if interval > ADAPT_LONGEST_US {
        return;
    }
    let work = interval.saturating_sub(slept).max(1_000) as u32;
    st.1.push(work);
    if st.1.len() > ADAPT_KEEP {
        st.1.remove(0);
    }
    st.2 += 1;
    if st.1.len() < ADAPT_KEEP / 2 || st.2 < ADAPT_EVERY {
        return;
    }
    st.2 = 0;
    let base = BASE_US.load(Relaxed);
    if base == 0 {
        return;
    }
    let current = ADAPT_US.load(Relaxed).max(base);
    // The time a rise counts starts at the first target (not a fixed second:
    // at 0.5 ms a second, that never reached the 5 % a change needs).
    let mut changed = CHANGED.lock().unwrap_or_else(PoisonError::into_inner);
    let since = changed.get_or_insert_with(Instant::now).elapsed();
    if let Some(target) = adaptive_next(current, adaptive_target(&st.1, base), since) {
        *changed = Some(Instant::now());
        drop(changed);
        ADAPT_US.store(target, Relaxed);
        tracing::info!(
            interval_us = target,
            base_us = base,
            "plafond adaptatif (HNH, LARP_HNH_PLAFOND_ADAPTATIF): the cap given to Reflex follows 1.05 x the p75 of the frames' work time and rises by at most 0.5 ms a second"
        );
        apply_pace();
    }
}

/// `LARP_HNH_PLAFOND`: whether the driver itself keeps the frames at the
/// interval (NVAPI's mode on and given with it), so that the clock's wait
/// before a frame is not needed. False with Streamline, with the mode off or
/// refused, or before the first sleep mode is given: the clock then keeps the
/// frames as it always did.
pub(crate) fn driver_paces() -> bool {
    plafond() && !DISTRUSTED.load(Relaxed) && PACED.load(Relaxed) && ACTIVE.load(Relaxed) && GIVEN.load(Relaxed) == wanted_now()
}

/// What the driver's low latency mode is asked to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Mode {
    Off = 0,
    On = 1,
    /// On, and the card held at its highest clock.
    Boost = 2,
}

/// NVAPI's calls, or why there are none; looked for when the mode is first
/// asked to be on.
static API: OnceLock<Result<Api, String>> = OnceLock::new();
/// The mode asked for, the one last given to the driver (`NONE` before the
/// first), and whether the driver has the mode on.
static WANTED: AtomicU8 = AtomicU8::new(Mode::On as u8);
static GIVEN: AtomicU8 = AtomicU8::new(NONE);
static ACTIVE: AtomicBool = AtomicBool::new(false);
const NONE: u8 = u8::MAX;

/// Asks for `mode`, from any thread at any time.
pub fn set(mode: Mode) {
    WANTED.store(mode as u8, Relaxed);
}

/// For the settings menu: how the mode stands now.
pub fn status() -> String {
    let wanted = WANTED.load(Relaxed);
    if crate::xefg::on() && !reflex_with_xefg() {
        return if wanted != Mode::Off as u8 {
            "Paused while XeSS frame generation uses Intel XeLL.".to_owned()
        } else {
            String::new()
        };
    }
    if GIVEN.load(Relaxed) != wanted && !hnh_sommeil::donne() {
        return "Given to the driver at the title's next frame.".to_owned();
    }
    match API.get() {
        Some(Err(why)) if wanted != Mode::Off as u8 => format!("Not there: {why}."),
        _ if wanted != Mode::Off as u8 && !ACTIVE.load(Relaxed) => "The driver refused the mode.".to_owned(),
        _ => String::new(),
    }
}

/// `LARP_REFLEX_WITH_XEFG=1` overrides the automatic pause of NVAPI Reflex while
/// Intel XeSS Frame Generation (which runs its own XeLL pacer and doubles DXGI
/// presents) is active.
fn reflex_with_xefg() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LARP_REFLEX_WITH_XEFG").is_some_and(|v| v == "1"))
}

/// Where the calls go: Streamline's where it is set up
/// (`crate::streamline`: DLSS frame generation needs Reflex to go through
/// it), else NVAPI's.
#[derive(Clone, Copy)]
enum Backend {
    Nvapi(&'static Api),
    Streamline,
}

/// Effective Reflex mode:
/// - While Intel XeSS FG is active (running its own XeLL pacer on a proxy swap
///   chain), pause raw NVAPI Reflex so the two sleepers do not fight over
///   mismatched DXGI present counts (#224).
/// - While NVIDIA DLSS Frame Generation through Streamline is enabled, promote
///   `Off` to `On` because DLSS-G requires Reflex.
/// - HNH build: with what the trials of this tick change ([`hnh_sommeil`]:
///   Boost for On, and [`hnh_sommeil::SANS_REPERES`] beside the mode).
fn wanted_now() -> u8 {
    let wanted = WANTED.load(Relaxed);
    if crate::xefg::on() && !reflex_with_xefg() {
        if wanted != Mode::Off as u8 {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::info!(
                    "Reflex: paused while XeSS frame generation uses Intel XeLL (set LARP_REFLEX_WITH_XEFG=1 to force both)"
                );
            }
        }
        return Mode::Off as u8;
    }
    hnh_sommeil::regler(if wanted == Mode::Off as u8 && crate::streamline::active() && crate::dlssfg::dlss_wanted() {
        Mode::On as u8
    } else if wanted == Mode::On as u8 && boost_asked() {
        Mode::Boost as u8
    } else {
        wanted
    })
}

/// The calls while the mode is on. A change of what is asked for is given
/// to the driver first.
fn api() -> Option<Backend> {
    let wanted = wanted_now();
    if GIVEN.load(Relaxed) != wanted {
        give(wanted);
    }
    if !ACTIVE.load(Relaxed) {
        return None;
    }
    if crate::streamline::active() {
        return Some(Backend::Streamline);
    }
    API.get()?.as_ref().ok().map(Backend::Nvapi)
}

/// The frame the present being made carries (0: none), for its constants
/// (`crate::dlssfg`, with Streamline).
static PRESENTING: AtomicU64 = AtomicU64::new(0);

pub(crate) fn presenting_frame() -> u64 {
    PRESENTING.load(Relaxed)
}

/// Held by the thread that gives the driver a mode ([`give`]): one at a time.
static GIVING: Mutex<()> = Mutex::new(());

/// Gives the mode asked for to the driver: one thread at a time.
#[cold]
fn give(wanted: u8) {
    let _one = GIVING.lock().unwrap_or_else(PoisonError::into_inner);
    // HNH: a trial of this tick may have changed it since this thread read it.
    let wanted = hnh_sommeil::relire(wanted);
    if GIVEN.load(Relaxed) != wanted {
        give_now(wanted);
    }
}

/// [`give`], with [`GIVING`] held.
fn give_now(wanted: u8) {
    let on = wanted != Mode::Off as u8;
    if crate::streamline::active() {
        // Through Streamline, whose markers DLSS-G needs whatever the mode:
        // they are given with the mode off too.
        let mode = wanted & hnh_sommeil::MODE;
        let markers = wanted & hnh_sommeil::SANS_REPERES == 0;
        let given = crate::streamline::reflex_mode(u32::from(mode), markers);
        if given {
            if hnh_sommeil::a_dire(wanted) {
                tracing::info!(
                    mode = ?[Mode::Off, Mode::On, Mode::Boost][usize::from(mode.min(2))],
                    "Reflex: through Streamline; the update thread sleeps before each game tick as it says"
                );
            }
        } else {
            tracing::warn!("Reflex: Streamline refused the mode; no sleep and no markers");
        }
        if given && on && latence() {
            // HNH build: Streamline owns all Reflex mode changes, sleeps and
            // markers; only the driver's read-only latency report is asked
            // for here, with `LARP_HNH_LATENCE` alone as with
            // `LARP_HNH_LATENCE_KIT`. NVAPI's calls are looked for for the
            // report alone and kept apart from [`API`]: the mode, the sleep,
            // the markers and the menu's line stay Streamline's. An
            // unsupported or empty report leaves the measurement absent.
            static REPORT: OnceLock<Result<Api, String>> = OnceLock::new();
            static SAID: AtomicBool = AtomicBool::new(false);
            match REPORT.get_or_init(load) {
                Ok(api) => {
                    if latence_kit() && !SAID.swap(true, Relaxed) {
                        // The line's start is the one of the line without
                        // the switch: the bench's readers look for it.
                        tracing::info!(
                            "latency (HNH, LARP_HNH_LATENCE): Reflex goes through Streamline here; with LARP_HNH_LATENCE_KIT the driver's latency report is read through NVAPI all the same, and the input's reading is marked through Streamline"
                        );
                    }
                    start_report(api);
                }
                Err(why) => {
                    if !SAID.swap(true, Relaxed) {
                        tracing::warn!("latency (HNH, LARP_HNH_LATENCE): NVAPI is not there ({why}); no latency line");
                    }
                }
            }
        }
        ACTIVE.store(given, Relaxed);
        PACED.store(false, Relaxed);
        GIVEN.store(wanted, Relaxed);
        return;
    }
    // Off with NVAPI never loaded: nothing to tell the driver.
    let api = if on { Some(API.get_or_init(load)) } else { API.get() };
    // `LARP_HNH_PLAFOND`: the interval this call gives the driver.
    let mut sent_us = 0u32;
    let active = match api {
        None => false,
        Some(Err(why)) => {
            if on {
                tracing::info!("Reflex: not available: {why}");
            }
            false
        }
        Some(Ok(api)) => {
            let boost = wanted == Mode::Boost as u8;
            sent_us = if plafond() { PACE_US.load(Relaxed) } else { 0 };
            let mut mode = SleepMode {
                version: version::<SleepMode>(),
                low_latency: u8::from(on),
                boost: u8::from(boost),
                minimum_interval_us: sent_us,
                use_markers: 1,
                use_min_queue_time: 0,
                reserved: [0; 30],
            };
            // SAFETY: the host device and a structure of the version it
            // names. The mode is the device's: a swap chain made later
            // takes it.
            let status = unsafe { (api.set_sleep_mode)(api.device as *mut c_void, &mut mode) };
            if status != 0 {
                tracing::warn!(status, "Reflex: NvAPI_D3D_SetSleepMode refused the low latency mode (status -3: the driver has none)");
                false
            } else if on {
                tracing::info!(
                    boost,
                    minimum_interval_us = mode.minimum_interval_us,
                    "Reflex: low latency mode on; the update thread sleeps before each game tick for as long as the driver says"
                );
                if latence() {
                    start_report(api);
                }
                true
            } else {
                tracing::info!("Reflex: low latency mode off");
                false
            }
        }
    };
    ACTIVE.store(active, Relaxed);
    PACED.store(active && plafond() && sent_us > 0, Relaxed);
    // `pace()` may have changed the interval while it was being given: then
    // the mode is given again at the next call, with the new one.
    GIVEN.store(if plafond() && active && PACE_US.load(Relaxed) != sent_us { NONE } else { wanted }, Relaxed);
}

/// NVAPI's one export, which takes a function's number and returns the
/// function or null.
pub(crate) type Query = unsafe extern "C" fn(u32) -> *mut c_void;

/// NVAPI (`nvapi64.dll`), loaded and initialised: its export, for this
/// module's calls and the driver profile's (`crate::nvprofile`). `Err`
/// where the library or its driver is not there.
pub(crate) fn interface() -> Result<Query, String> {
    static QUERY: OnceLock<Result<Query, String>> = OnceLock::new();
    QUERY
        .get_or_init(|| {
            use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
            let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
            // SAFETY: a terminated name.
            let module = unsafe { LoadLibraryW(name.as_ptr()) };
            if module.is_null() {
                return Err("no nvapi64.dll: the card's driver is not NVIDIA's".into());
            }
            // SAFETY: a loaded module and a terminated name.
            let query = unsafe { GetProcAddress(module, c"nvapi_QueryInterface".as_ptr().cast()) }
                .ok_or("nvapi64.dll has no nvapi_QueryInterface")?;
            // SAFETY: the export is of that signature.
            let query: Query = unsafe { std::mem::transmute(query) };
            // SAFETY: as above.
            let initialize = unsafe { query(INITIALIZE) };
            if initialize.is_null() {
                return Err("NVAPI has no NvAPI_Initialize".into());
            }
            // SAFETY: NVAPI's initialisation, which takes nothing.
            let status = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> i32>(initialize)() };
            if status != 0 {
                return Err(format!("NvAPI_Initialize: status {status}"));
            }
            Ok(query)
        })
        .clone()
}

fn load() -> Result<Api, String> {
    let host = crate::host::host().ok_or("no host device")?;
    if !larp_shader::emit::host_nvidia() {
        return Err("Reflex requires an NVIDIA adapter".to_owned());
    }
    let query = interface()?;
    let find = |id: u32, name: &str| {
        // SAFETY: NVAPI's export ([`Query`]).
        let f = unsafe { query(id) };
        if f.is_null() { Err(format!("NVAPI has no {name}")) } else { Ok(f) }
    };
    // SAFETY: each is NVAPI's function of that number, with its signature
    // from NVAPI's header.
    let (set_sleep_mode, sleep, marker) = unsafe {
        (
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *mut SleepMode) -> i32>(find(
                SET_SLEEP_MODE,
                "NvAPI_D3D_SetSleepMode",
            )?),
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> i32>(find(SLEEP, "NvAPI_D3D_Sleep")?),
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *mut Marker) -> i32>(find(
                SET_LATENCY_MARKER,
                "NvAPI_D3D_SetLatencyMarker",
            )?),
        )
    };
    // HNH build: the latency report's call, only where it is asked for; a
    // driver without it leaves the mode as it was.
    let get_latency = if latence() {
        // SAFETY: NVAPI's function of that number, with its signature from
        // NVAPI's header (`NV_LATENCY_RESULT_PARAMS_V1`).
        find(GET_LATENCY, "NvAPI_D3D_GetLatency")
            .map(|f| unsafe { std::mem::transmute::<*mut c_void, GetLatency>(f) })
            .map_err(|why| tracing::warn!("latency (HNH, LARP_HNH_LATENCE): {why}; no latency line"))
            .ok()
    } else {
        None
    };
    Ok(Api { device: host.device.as_raw() as usize, set_sleep_mode, sleep, marker, get_latency })
}

/// The counter the frames' numbers come from (the first is 1).
static LAST: AtomicU64 = AtomicU64::new(0);

fn number() -> u64 {
    LAST.fetch_add(1, Relaxed) + 1
}

/// The frame of the tick being run (only the update thread ticks), and the
/// last one whose heaps flipped.
static TICK: AtomicU64 = AtomicU64::new(0);
static FLIPPED: AtomicU64 = AtomicU64::new(0);

/// The frame the update thread has built and the render thread has not
/// begun, 0 for none.
static BUILT: AtomicU64 = AtomicU64::new(0);

/// A frame's number, and whether a tick gave it.
type Frame = (u64, bool);

/// Frames whose token item the render thread has posted and the submit
/// thread has not run, oldest first, and the frame the submit thread is in.
#[derive(Default)]
struct Submitting {
    posted: VecDeque<Frame>,
    current: Option<Frame>,
}

/// The render thread ends a frame only when the submit thread has made the
/// present before last (one present is in flight), so more posted frames
/// than this are of items that did not come to the origin event.
const POSTED: usize = 4;

fn submitting() -> std::sync::MutexGuard<'static, Submitting> {
    static SUBMITTING: OnceLock<Mutex<Submitting>> = OnceLock::new();
    SUBMITTING.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// Since the last line: sleeps, their microseconds and the longest; presents
/// that carried a tick's number and those that carried their own; built
/// frames the render thread did not begin and posted ones the submit thread
/// did not; calls NVAPI refused.
static SLEEPS: AtomicU64 = AtomicU64::new(0);
static SLEPT_US: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);
static OF_A_TICK: AtomicU64 = AtomicU64::new(0);
static OF_THEIR_OWN: AtomicU64 = AtomicU64::new(0);
static NOT_BEGUN: AtomicU64 = AtomicU64::new(0);
static NOT_RUN: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);

fn mark(api: Backend, frame: u64, kind: Kind) {
    let given = match api {
        Backend::Streamline => crate::streamline::marker(kind as u32, frame),
        Backend::Nvapi(api) => {
            let mut marker = Marker { version: version::<Marker>(), frame, kind: kind as u32, reserved0: 0, reserved: [0; 56] };
            // SAFETY: the host device and a structure of the version it names.
            unsafe { (api.marker)(api.device as *mut c_void, &mut marker) == 0 }
        }
    };
    if !given {
        REFUSED.fetch_add(1, Relaxed);
    }
}

/// The title's update thread is about to run a game tick: the driver's
/// sleep, then the simulation of a new frame begins.
pub fn tick_begin() {
    // HNH: the trials of this tick are decided and given here, and only here.
    let tour = hnh_sommeil::tour();
    let Some(api) = api() else {
        hnh_depart::retenir(0);
        // HNH (`LARP_HNH_REGULATEUR`): with no driver's sleep, the tick begins here.
        crate::hnh_regulateur::tour_commence();
        return;
    };
    // Numbered first: Streamline's sleep is for the frame about to begin.
    let frame = number();
    {
        let _zone = larp_tracy::zone!("Reflex: the driver's sleep before the game tick");
        let before = Instant::now();
        let _noted = crate::stall::doing(crate::stall::Doing::ReflexSleep, frame);
        let slept_ok = match api {
            // HNH: slept by our thread since the tick before; a second would hold this frame for the next one's.
            _ if tour.sommeil == hnh_sommeil::Sommeil::Fait => true,
            Backend::Streamline if tour.sommeil == hnh_sommeil::Sommeil::Derriere => hnh_sommeil::confier(frame),
            // HNH (`LARP_HNH_REFLEX_AVANCE`): the title waits for it, or leaves a little before its end.
            Backend::Streamline if hnh_avance::sert() => hnh_avance::dormir(frame, tour.attendu_us),
            Backend::Streamline => crate::streamline::reflex_sleep(frame),
            // SAFETY: the host device.
            Backend::Nvapi(api) => unsafe { (api.sleep)(api.device as *mut c_void) == 0 },
        };
        if !slept_ok {
            REFUSED.fetch_add(1, Relaxed);
        }
        let slept = before.elapsed().as_micros() as u64 + tour.attendu_us;
        crate::host::note_hitch_us(crate::host::HITCH_REFLEX, slept);
        SLEEPS.fetch_add(1, Relaxed);
        SLEPT_US.fetch_add(slept, Relaxed);
        SLEPT_SINCE.fetch_add(slept, Relaxed);
        LONGEST_US.fetch_max(slept, Relaxed);
    }
    // HNH (`LARP_HNH_DEPART_JUSTE`): the render thread would still keep it waiting, the pads read.
    let held = hnh_depart::retenir(frame);
    if held != 0 {
        crate::host::note_hitch_us(crate::host::HITCH_REFLEX, held);
        SLEPT_SINCE.fetch_add(held, Relaxed);
    }
    TICK.store(frame, Relaxed);
    mark(api, frame, Kind::SimulationStart);
    // HNH (`LARP_HNH_FG_REGULIER`): when this frame of the title begins.
    crate::hnh_regulier::depart(frame);
    // HNH (`LARP_HNH_REGULATEUR`): from here, as the driver's marker.
    crate::hnh_regulateur::tour_commence();
    if latence() {
        SIMULATING.store(frame, Relaxed);
    }
}

/// The game tick [`tick_begin`] opened has returned.
pub fn tick_end() {
    hnh_depart::finir();
    crate::hnh_regulateur::tour_fini();
    let frame = TICK.swap(0, Relaxed);
    if latence() {
        SIMULATING.store(0, Relaxed);
    }
    if frame != 0
        && let Some(api) = api()
    {
        mark(api, frame, Kind::SimulationEnd);
    }
}

/// The update thread flips the frame heaps: the tick it is in has a frame
/// for the render thread. Outside a tick (the title's start and end) and at
/// a tick's second flip, nothing.
pub fn frame_built() {
    let frame = TICK.load(Relaxed);
    if frame != 0 {
        if FLIPPED.swap(frame, Relaxed) != frame && BUILT.swap(frame, Relaxed) != 0 {
            NOT_BEGUN.fetch_add(1, Relaxed);
        }
    }
}

/// The render thread posts a frame's token item, with the token the frame's
/// record has: 0 for a new frame, whose item the submit thread runs as the
/// origin event. A record that has its token is shown again with no origin
/// event; its present takes a number of its own.
pub fn frame_posted(token: u64) {
    let built = BUILT.swap(0, Relaxed);
    if built != 0 {
        RENDUE.store(built, Relaxed);
    }
    if token != 0 {
        NOT_BEGUN.fetch_add(u64::from(built != 0), Relaxed);
        return;
    }
    if !ACTIVE.load(Relaxed) {
        return;
    }
    let frame = if built != 0 { (built, true) } else { (number(), false) };
    let mut submitting = submitting();
    submitting.posted.push_back(frame);
    while submitting.posted.len() > POSTED {
        submitting.posted.pop_front();
        NOT_RUN.fetch_add(1, Relaxed);
    }
}

/// HNH (`crate::framewarp`, `LARP_HNH_CADRAGE`): the tick whose picture the render thread is drawing.
static RENDUE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn image_rendue() -> u64 {
    RENDUE.load(Relaxed)
}

/// The tick the update thread is in; 0 outside one, or without the mode.
pub(crate) fn tour_en_cours() -> u64 {
    TICK.load(Relaxed)
}

/// The title's submit thread begins a frame at the origin event: the oldest
/// posted one, or with none posted one of its own.
pub(crate) fn submit_begin() {
    let Some(api) = api() else { return };
    let frame = {
        let mut submitting = submitting();
        let frame = submitting.posted.pop_front().unwrap_or_else(|| (number(), false));
        submitting.current = Some(frame);
        frame.0
    };
    mark(api, frame, Kind::SubmitStart);
}

/// The title presents: the frame its submission ends and its present
/// begins with, for [`present_end`]; 0 without the mode.
pub(crate) fn present_begin() -> u64 {
    let Some(api) = api() else { return 0 };
    let (frame, ticked) = submitting().current.take().unwrap_or_else(|| (number(), false));
    if ticked { &OF_A_TICK } else { &OF_THEIR_OWN }.fetch_add(1, Relaxed);
    mark_gpt_present_begin(api, frame)
}

/// The direct and deferred paths must sample exactly once, at the actual present.
fn mark_gpt_present_begin(api: Backend, frame: u64) -> u64 {
    mark(api, frame, Kind::SubmitEnd);
    mark(api, frame, Kind::PresentStart);
    PRESENTING.store(frame, Relaxed);
    if adaptive() && PACED.load(Relaxed) && !DISTRUSTED.load(Relaxed) {
        adapt_sample();
    }
    frame
}

/// HNH build (`LARP_HNH_DEUX_ETAGES=presentation`, P1 step 3): [`present_begin`]
/// in two halves, for a present made on `larp-submit-ahead` behind the
/// frame's submissions. On the title's thread, at its present: the frame its
/// submission ends with, taken now (the next origin event begins another);
/// 0 without the mode.
pub(crate) fn present_taken() -> u64 {
    if api().is_none() {
        return 0;
    }
    let (frame, ticked) = submitting().current.take().unwrap_or_else(|| (number(), false));
    if ticked { &OF_A_TICK } else { &OF_THEIR_OWN }.fetch_add(1, Relaxed);
    frame
}

/// Where the present is made, as it begins: the frame [`present_taken`]
/// took ends its submission and begins its present there, for
/// [`present_end`]; 0 without the mode.
pub(crate) fn present_made(frame: u64) -> u64 {
    if frame == 0 {
        return 0;
    }
    let Some(api) = api() else { return 0 };
    mark_gpt_present_begin(api, frame)
}

/// The present [`present_begin`] opened has been made.
pub(crate) fn present_end(frame: u64) {
    if frame != 0 && latence() {
        crate::cadence_gpt::presented(frame);
    }
    PRESENTING.store(0, Relaxed);
    if frame != 0
        && let Some(api) = api()
    {
        mark(api, frame, Kind::PresentEnd);
    }
}

/// The log's line of what was counted since the last, while the mode is on.
pub(crate) fn line() {
    if !ACTIVE.load(Relaxed) {
        return;
    }
    hnh_sommeil::ligne();
    if latence() {
        let v = crate::cadence_gpt::snapshot();
        if v.samples != 0 || v.deferred != 0 || v.slow != 0 {
            tracing::info!(
                "hnh cadence samples={} sum_us={} peak_us={} deferred={} slow={}",
                v.samples, v.sum_us, v.peak_us, v.deferred, v.slow,
            );
        }
    }
    let sleeps = SLEEPS.swap(0, Relaxed);
    let slept = SLEPT_US.swap(0, Relaxed);
    tracing::debug!(
        "Reflex since the last line: {} sleeps before a game tick, {:.1} ms on average, the longest {:.1} ms; presents with a tick's frame number {} and with one of their own {}; built frames the render thread did not begin {} and posted ones the submit thread did not {}; calls refused {}",
        sleeps,
        slept as f64 / 1e3 / sleeps.max(1) as f64,
        LONGEST_US.swap(0, Relaxed) as f64 / 1e3,
        OF_A_TICK.swap(0, Relaxed),
        OF_THEIR_OWN.swap(0, Relaxed),
        NOT_BEGUN.swap(0, Relaxed),
        NOT_RUN.swap(0, Relaxed),
        REFUSED.swap(0, Relaxed),
    );
}

/// HNH build (`LARP_HNH_LATENCE`): the frame whose simulation has begun
/// and not ended (its start marked), 0 for none, and the last frame whose
/// input reading was marked.
static SIMULATING: AtomicU64 = AtomicU64::new(0);
static INPUT_MARKED: AtomicU64 = AtomicU64::new(0);
/// Input markers made and their nanoseconds since the last latency line;
/// markers NVAPI refused (after [`INPUT_REFUSALS`] no more are made).
static INPUT_CALLS: AtomicU64 = AtomicU64::new(0);
static INPUT_NS: AtomicU64 = AtomicU64::new(0);
static INPUT_REFUSED: AtomicU64 = AtomicU64::new(0);
const INPUT_REFUSALS: u64 = 8;

/// HNH build (`LARP_HNH_LATENCE`): the title reads its input (GameInput's
/// current reading, on any thread). The first reading while a tick's
/// simulation runs marks that frame's `INPUT_SAMPLE`, through NVAPI, or
/// through Streamline with `LARP_HNH_LATENCE_KIT` where Reflex goes through
/// it; nothing without the switch.
pub fn input_sampled() {
    if !latence() {
        return;
    }
    let frame = SIMULATING.load(Relaxed);
    if frame == 0 || INPUT_MARKED.load(Relaxed) >= frame {
        return;
    }
    if INPUT_MARKED.fetch_max(frame, Relaxed) >= frame {
        return;
    }
    crate::cadence_gpt::read(frame);
    if INPUT_REFUSED.load(Relaxed) >= INPUT_REFUSALS {
        return;
    }
    let (began, given, by) = match api() {
        Some(Backend::Nvapi(api)) => {
            let began = Instant::now();
            let mut marker =
                Marker { version: version::<Marker>(), frame, kind: Kind::InputSample as u32, reserved0: 0, reserved: [0; 56] };
            // SAFETY: the host device and a structure of the version it names.
            (began, unsafe { (api.marker)(api.device as *mut c_void, &mut marker) == 0 }, "NVAPI")
        }
        // HNH build (`LARP_HNH_LATENCE_KIT`): through Streamline where Reflex
        // goes through it. Its `PCLMarker` no longer names 6 (`sl_pcl.h`:
        // deprecated), but `sl.pcl` and `sl.reflex` 2.14.16 give the number
        // as it is to NVAPI's `SetLatencyMarker` (`implSetMarker`,
        // `slSetData`, `Generic::setReflexMarker`), where it is
        // `INPUT_SAMPLE`. Without the switch: no marker, as before.
        Some(Backend::Streamline) if latence_kit() => {
            let began = Instant::now();
            (began, crate::streamline::marker(Kind::InputSample as u32, frame), "Streamline")
        }
        _ => return,
    };
    INPUT_NS.fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    INPUT_CALLS.fetch_add(1, Relaxed);
    if !given && INPUT_REFUSED.fetch_add(1, Relaxed) + 1 == INPUT_REFUSALS {
        tracing::info!(
            "latency (HNH, LARP_HNH_LATENCE): {by} refused the input marker {INPUT_REFUSALS} times; no more are made, the PC latency starts at the simulation's start"
        );
    }
}

/// HNH build: how often the latency line is written, and how often the
/// driver's report is read (its 64 frames are a second at 64 frames a
/// second).
const LINE_EVERY: Duration = Duration::from_secs(5);
const READ_EVERY: Duration = Duration::from_secs(1);

/// One rendered frame's parts, in microseconds: PC latency, simulation,
/// from the simulation's end to the submission's start, render submission,
/// present, the card from start to end, the card busy, the card's end after
/// the present's end.
type Parts = [u32; PARTS];
const PARTS: usize = 8;

/// Starts the report's thread, once.
fn start_report(api: &'static Api) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let Some(get) = api.get_latency else { return };
        let device = api.device;
        let spawned = std::thread::Builder::new()
            .name("larp: Reflex latency report (HNH)".into())
            .spawn(move || report_thread(get, device));
        match spawned {
            Ok(_) => tracing::info!(
                "latency (HNH, LARP_HNH_LATENCE): the driver's latency report is read every {} s on a thread of its own, a line every {} s",
                READ_EVERY.as_secs(),
                LINE_EVERY.as_secs()
            ),
            Err(e) => tracing::warn!("latency (HNH, LARP_HNH_LATENCE): no thread for the report ({e}); no latency line"),
        }
    });
}

/// What the reads since the last latency line found.
struct Window {
    since: Instant,
    frames: Vec<Parts>,
    /// `LARP_HNH_LATENCE_CSV`: each frame taken, with its number and the
    /// simulation's start in microseconds of the report's clock; emptied at
    /// each read by [`write_rows`].
    rows: Vec<(u64, u64, Parts)>,
    /// HNH: with it, the frames left out, whole ([`left_out_row`]).
    left_out_rows: Vec<[u64; 16]>,
    /// Optional sidecar only. No extra allocation without the C35 switch.
    c35_rows: Vec<C35Latency>,
    fins: Vec<hnh_fin::Fin>,
    /// Of them, frames whose input reading was marked.
    inputs: u64,
    /// Frames of the reports that were not rendered frames of a tick.
    left_out: u64,
    empty_reads: u64,
    no_present_end: u64,
    no_gpu_end: u64,
    reads: u64,
    refused: u64,
    status: i32,
    cost: Duration,
    /// `LARP_HNH_LATENCE_KIT`: the same frames' waits ([`waits`]); empty
    /// without the switch.
    waits: Vec<Waits>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            frames: Vec::with_capacity(512),
            rows: Vec::new(),
            left_out_rows: Vec::new(),
            c35_rows: Vec::new(),
            fins: Vec::new(),
            inputs: 0,
            left_out: 0,
            empty_reads: 0,
            no_present_end: 0,
            no_gpu_end: 0,
            reads: 0,
            refused: 0,
            status: 0,
            cost: Duration::ZERO,
            waits: Vec::new(),
        }
    }
}

impl Window {
    /// Takes the reports of the frames after `seen`, up to the newest whose
    /// card's work has ended (those after it are read again the next time);
    /// returns the newest frame taken.
    fn take(&mut self, reports: &[FrameReport], seen: u64, per_us: &mut Option<u64>) -> u64 {
        let mut new: Vec<&FrameReport> = reports.iter().filter(|r| r.frame > seen).collect();
        // Observations per read. The same incomplete report may be seen again.
        if new.is_empty(){self.empty_reads+=1;}
        for r in &new {
            self.no_present_end+=u64::from(r.present_end==0);
            self.no_gpu_end+=u64::from(r.gpu_end==0);
        }
        new.sort_unstable_by_key(|r| r.frame);
        while new.last().is_some_and(|r| r.gpu_end == 0 || r.present_end == 0) {
            new.pop();
        }
        let Some(newest) = new.last().map(|r| r.frame) else { return seen };
        if per_us.is_none() {
            *per_us = clock_unit(&new);
            // Do not mix units in the same window. Retry this batch on a later
            // read once enough complete driver reports are available.
            if per_us.is_none() { return seen; }
        }
        let before = self.frames.len();
        for r in new {
            match parts(r, per_us.unwrap_or(1)) {
                Some((p, input)) => {
                    if csv_path().is_some() {
                        self.rows.push((r.frame, r.sim_start / per_us.unwrap_or(1).max(1), p));
                        if hnh_fin::actif()
                            && let Some(fin) = hnh_fin::Fin::lire(r.frame, r.sim_start, r.present_end, per_us.unwrap_or(1))
                        {
                            self.fins.push(fin);
                        }
                        if c35_latency() {
                            self.c35_rows.push(C35Latency::from_parts(r, *per_us, p[0], input));
                        }
                    }
                    hnh_avance::mesure(&p);
                    self.frames.push(p);
                    self.inputs += u64::from(input);
                    if latence_kit() {
                        self.waits.push(waits(r, per_us.unwrap_or(1)));
                    }
                }
                None => {
                    self.left_out += 1;
                    if csv_path().is_some() {
                        self.left_out_rows.push(left_out_row(r, per_us.unwrap_or(1)));
                    }
                }
            }
        }
        // HNH (`LARP_HNH_REGULATEUR`): the card busy and the submission, frame by frame.
        crate::hnh_regulateur::rapport(self.frames[before..].iter().map(|p| (p[6], p[3])));
        newest
    }
}

/// HNH build (`LARP_HNH_LATENCE_KIT`): where a rendered frame waited between
/// its present and the card, in microseconds: in the driver (from its start
/// on the frame to its end), in the system's render queue (from the frame's
/// entry to the card's start on it), and from the present's start to the
/// card's start. A frame Streamline's swap chain or its pacer holds back is
/// long in the present ([`Parts`]) or here; one the card is late on is not.
type Waits = [u32; WAITS];
const WAITS: usize = 3;

/// A report's waits ([`Waits`]) with its stamps divided by `per_us`; 0 for a
/// wait whose stamps are missing or out of order.
fn waits(r: &FrameReport, per_us: u64) -> Waits {
    let us = |a: u64, b: u64| {
        if a == 0 || b < a { 0 } else { u32::try_from((b - a) / per_us.max(1)).unwrap_or(u32::MAX) }
    };
    [us(r.driver_start, r.driver_end), us(r.os_queue_start, r.os_queue_end), us(r.present_start, r.gpu_start)]
}

/// `LARP_HNH_LATENCE_KIT`: what the latency line says after the rest with the
/// switch: which way Reflex goes, and each wait's average and 95th
/// percentile in milliseconds. Empty without frames (and without the switch,
/// when none are kept).
fn waits_said(frames: &[Waits], through_streamline: bool) -> String {
    if frames.is_empty() {
        return String::new();
    }
    let mut values: Vec<u32> = Vec::with_capacity(frames.len());
    let s: [[f64; 2]; WAITS] = std::array::from_fn(|i| {
        values.clear();
        values.extend(frames.iter().map(|f| f[i]));
        values.sort_unstable();
        let average = values.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / values.len() as f64;
        let p95 = values[(values.len() * 95).div_ceil(100) - 1];
        [average / 1e3, f64::from(p95) / 1e3]
    });
    format!(
        "; LARP_HNH_LATENCE_KIT: Reflex through {}; in the driver {:.1} / {:.1}; in the system's render queue {:.1} / {:.1}; \
         from the present's start to the card's start {:.1} / {:.1}",
        if through_streamline { "Streamline" } else { "NVAPI" },
        s[0][0],
        s[0][1],
        s[1][0],
        s[1][1],
        s[2][0],
        s[2][1],
    )
}

/// HNH build (`LARP_HNH_LATENCE_CSV`): a frame left out of the rows because a
/// stamp is missing or out of order, whole: its number, its thirteen stamps
/// in microseconds (0: missing) and the card's two times. Half of the frames
/// too long were of those (27 December 2026), so the file did not say which
/// stage had been late.
fn left_out_row(r: &FrameReport, per_us: u64) -> [u64; 16] {
    let us = |stamp: u64| stamp / per_us.max(1);
    [
        r.frame,
        us(r.input_sample),
        us(r.sim_start),
        us(r.sim_end),
        us(r.submit_start),
        us(r.submit_end),
        us(r.present_start),
        us(r.present_end),
        us(r.driver_start),
        us(r.driver_end),
        us(r.os_queue_start),
        us(r.os_queue_end),
        us(r.gpu_start),
        us(r.gpu_end),
        u64::from(r.gpu_active_us),
        u64::from(r.gpu_frame_us),
    ]
}

const LEFT_OUT_HEADER: &str = "wall_ms,frame,input_us,sim_start_us,sim_end_us,submit_start_us,submit_end_us,present_start_us,present_end_us,\
                               driver_start_us,driver_end_us,queue_start_us,queue_end_us,card_start_us,card_end_us,card_busy_us,card_frame_us\n";

/// Adds `rows` ([`left_out_row`]) to `<base>-ecartees.csv`, made at the first.
fn write_left_out(base: &std::path::Path, wall: u128, rows: &[[u64; 16]]) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = base.file_stem().ok_or(std::io::ErrorKind::InvalidInput)?.to_os_string();
    name.push("-ecartees.csv");
    let path = base.with_file_name(name);
    let mut text = if path.exists() { String::new() } else { LEFT_OUT_HEADER.to_owned() };
    for row in rows {
        text.push_str(&wall.to_string());
        for v in row {
            text.push(',');
            text.push_str(&v.to_string());
        }
        text.push('\n');
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(text.as_bytes())
}

/// The report's clock: 1 for stamps in microseconds (NVAPI's), 1000 for
/// nanoseconds, from the card's frame times (microseconds) against the
/// stamps of the ends of its work; `None` before a tenth of a second of
/// frames.
fn clock_unit(reports: &[&FrameReport]) -> Option<u64> {
    let (mut stamps, mut times) = (0u64, 0u64);
    for pair in reports.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.gpu_end != 0 && b.gpu_end > a.gpu_end && b.gpu_frame_us != 0 {
            stamps += b.gpu_end - a.gpu_end;
            times += u64::from(b.gpu_frame_us);
        }
    }
    if times < 100_000 {
        return None;
    }
    Some(if stamps / times >= 100 { 1000 } else { 1 })
}

/// A report's parts ([`Parts`]) with its stamps divided by `per_us`, and
/// whether the input's reading started it; `None` for a frame that is not
/// a rendered frame of a tick (a stamp missing or out of order).
fn parts(r: &FrameReport, per_us: u64) -> Option<(Parts, bool)> {
    let (sim, sub, pre, gpu) =
        ([r.sim_start, r.sim_end], [r.submit_start, r.submit_end], [r.present_start, r.present_end], [r.gpu_start, r.gpu_end]);
    if [sim[0], sub[0], pre[0], gpu[0], gpu[1]].contains(&0)
        || sim[1] < sim[0]
        || sub[1] < sub[0]
        || pre[1] < pre[0]
        || gpu[1] < gpu[0]
        || sub[0] < sim[0]
        || gpu[1] < sim[0]
    {
        return None;
    }
    let input = r.input_sample != 0 && r.input_sample >= sim[0] && r.input_sample <= gpu[1];
    let from = if input { r.input_sample } else { sim[0] };
    let us = |a: u64, b: u64| u32::try_from(b.saturating_sub(a) / per_us.max(1)).unwrap_or(u32::MAX);
    Some((
        [
            us(from, gpu[1]),
            us(sim[0], sim[1]),
            us(sim[1], sub[0]),
            us(sub[0], sub[1]),
            us(pre[0], pre[1]),
            us(gpu[0], gpu[1]),
            r.gpu_active_us,
            us(pre[1], gpu[1]),
        ],
        input,
    ))
}

/// Each part's average and 95th percentile, in milliseconds.
fn summary(frames: &[Parts]) -> [[f64; 2]; PARTS] {
    let mut values: Vec<u32> = Vec::with_capacity(frames.len());
    std::array::from_fn(|i| {
        values.clear();
        values.extend(frames.iter().map(|f| f[i]));
        if values.is_empty() {
            return [0.0; 2];
        }
        values.sort_unstable();
        let average = values.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / values.len() as f64;
        let p95 = values[(values.len() * 95).div_ceil(100) - 1];
        [average / 1e3, f64::from(p95) / 1e3]
    })
}

/// The report's thread: reads the driver's report every [`READ_EVERY`]
/// while the mode is on, and writes the latency line every [`LINE_EVERY`].
/// HNH build: `LARP_HNH_LATENCE_CSV=<file>` (with `LARP_HNH_LATENCE=1`): every
/// frame of the driver's report as a line of a CSV file, to say which stage
/// makes the peaks of the 95th percentile (the lines above only give the
/// percentile of a five-second window). Off by default.
fn csv_path() -> Option<&'static std::path::PathBuf> {
    static PATH: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        let v = std::env::var_os("LARP_HNH_LATENCE_CSV")?;
        match csv_target(&v, std::env::var_os("LOCALAPPDATA").as_deref()) {
            Ok(path) => path,
            Err(why) => {
                tracing::warn!("latency (HNH, LARP_HNH_LATENCE_CSV): {why}; no per-frame file");
                None
            }
        }
    })
    .as_ref()
}

/// What `LARP_HNH_LATENCE_CSV` names: nothing (empty, `0`, `off`, `false`),
/// the default file under `%LOCALAPPDATA%\HNH` (`1`, `on`, `true`: never the
/// game's folder), or an absolute path; a relative path is refused, as the
/// file would land in the current folder (the game's, perhaps).
fn csv_target(v: &std::ffi::OsStr, local_app_data: Option<&std::ffi::OsStr>) -> Result<Option<std::path::PathBuf>, String> {
    let text = v.to_string_lossy();
    match text.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" | "false" => Ok(None),
        "1" | "on" | "true" => {
            let base = local_app_data.filter(|b| !b.is_empty()).ok_or("1 needs %LOCALAPPDATA%, which is not set")?;
            let dir = std::path::Path::new(base).join("HNH");
            std::fs::create_dir_all(&dir).map_err(|e| format!("{} cannot be made ({e})", dir.display()))?;
            Ok(Some(dir.join("latence-images.csv")))
        }
        _ => {
            let path = std::path::PathBuf::from(v);
            if path.is_absolute() {
                Ok(Some(path))
            } else {
                Err(format!("'{text}' is a relative path (it would be written in the current folder); give a full path"))
            }
        }
    }
}

/// One CSV line of a frame: wall clock (ms since 1970, of the read), frame,
/// simulation start (us), and the [`Parts`] in microseconds.
fn csv_line(wall_ms: u128, frame: u64, sim_start_us: u64, p: &Parts) -> String {
    format!(
        "{wall_ms},{frame},{sim_start_us},{},{},{},{},{},{},{},{}\n",
        p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]
    )
}

const CSV_HEADER: &str = "wall_ms,frame,sim_start_us,pc_us,simulation_us,sim_end_to_submit_us,submission_us,present_us,card_us,card_busy_us,card_end_after_present_us\n";

// C35 preserves the eleven historical columns, including the legacy
// input-or-simulation pc_us rule. All extra work is on the report thread.
fn c35_latency() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C35_LATENCY").as_deref() == Ok("1"))
}

const C35_HEADER: &str = "wall_ms,frame,sim_start_us,pc_us,pc_from_input,sim_to_gpu_us,input_to_gpu_us,sim_to_input_us\n";

struct C35Latency {
    frame: u64,
    sim_start_us: u64,
    values: [i64; 5],
}

impl C35Latency {
    // Called only for a complete row accepted by parts(). Reuse its exact
    // input decision. Do not mix the driver's clock with wall time, derive
    // the simulation delay from a saturated pc_us, or impute a missing input.
    fn from_parts(r: &FrameReport, clock: Option<u64>, pc: u32, input: bool) -> Self {
        let Some(unit @ (1 | 1000)) = clock else {
            return Self { frame: r.frame, sim_start_us: 0, values: [-1; 5] };
        };
        let delay = |a: u64, b: u64| {
            if a == 0 || b == 0 || b < a { return -1; }
            i64::try_from((b - a) / unit).unwrap_or(-1)
        };
        let sim = delay(r.sim_start, r.gpu_end);
        let sample = if input { delay(r.input_sample, r.gpu_end) } else { -1 };
        let before = if input { delay(r.sim_start, r.input_sample) } else { -1 };
        let selected = if input { sample } else { sim };
        let values = if sim < 0 || selected != i64::from(pc) || (input && before < 0) {
            [-1; 5]
        } else {
            [selected, i64::from(input), sim, sample, before]
        };
        Self { frame: r.frame, sim_start_us: r.sim_start / unit, values }
    }

    fn write(&self, out: &mut impl std::io::Write, wall: u128) -> std::io::Result<()> {
        let [pc, source, sim, sample, before] = self.values;
        writeln!(out, "{wall},{},{},{pc},{source},{sim},{sample},{before}", self.frame, self.sim_start_us)
    }
}

#[derive(Default)]
struct C35Csv {
    file: Option<std::io::BufWriter<std::fs::File>>,
    failed: bool,
}

impl C35Csv {
    fn append(&mut self, base: &std::path::Path, wall: u128, rows: &[C35Latency]) -> std::io::Result<()> {
        use std::io::Write;
        if self.file.is_none() {
            let mut name = base.file_stem().ok_or(std::io::ErrorKind::InvalidInput)?.to_os_string();
            name.push("-c35.csv");
            let file = std::fs::OpenOptions::new().create_new(true).write(true).open(base.with_file_name(name))?;
            let mut out = std::io::BufWriter::new(file);
            out.write_all(C35_HEADER.as_bytes())?;
            self.file = Some(out);
        }
        if let Some(out) = self.file.as_mut() {
            for row in rows { row.write(out, wall)?; }
            out.flush()?;
        }
        Ok(())
    }
}

/// Appends the window's rows to the file, and empties them.
fn write_rows(file: &mut Option<std::io::BufWriter<std::fs::File>>, rows: &mut Vec<(u64, u64, Parts)>) -> Option<u128> {
    use std::io::Write;
    let path = csv_path()?;
    if file.is_none() {
        let fresh = !path.exists();
        match std::fs::OpenOptions::new().create(true).append(true).open(path) {
            Ok(f) => {
                let mut w = std::io::BufWriter::new(f);
                if fresh {
                    let _ = w.write_all(CSV_HEADER.as_bytes());
                }
                *file = Some(w);
            }
            Err(e) => {
                static SAID: AtomicBool = AtomicBool::new(false);
                if !SAID.swap(true, Relaxed) {
                    tracing::warn!("latency (HNH, LARP_HNH_LATENCE_CSV): {} cannot be opened ({e}); no per-frame file", path.display());
                }
                rows.clear();
                return None;
            }
        }
    }
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    if let Some(w) = file.as_mut() {
        let mut ok = true;
        for (frame, sim_start, p) in rows.drain(..) {
            ok &= w.write_all(csv_line(wall, frame, sim_start, &p).as_bytes()).is_ok();
        }
        ok &= w.flush().is_ok();
        return ok.then_some(wall);
    }
    None
}

fn report_thread(get: GetLatency, device: usize) {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    // SAFETY: this thread's own priority.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
    // SAFETY: integers and arrays of them, for which all zeros is a value.
    let mut result: Box<LatencyResult> = Box::new(unsafe { std::mem::zeroed() });
    let mut window = Window::default();
    let mut csv: Option<std::io::BufWriter<std::fs::File>> = None;
    let mut c35 = C35Csv::default();
    let mut fins = hnh_fin::Journal::default();
    let mut seen = 0u64;
    let mut per_us: Option<u64> = None;
    loop {
        std::thread::sleep(READ_EVERY);
        if ACTIVE.load(Relaxed) {
            let began = Instant::now();
            result.version = version::<LatencyResult>();
            // SAFETY: the host device (it lives as long as the process) and
            // a structure of the version it names.
            let status = unsafe { get(device as *mut c_void, &mut *result) };
            window.reads += 1;
            if status == 0 {
                seen = window.take(&result.reports, seen, &mut per_us);
                let wall = write_rows(&mut csv, &mut window.rows);
                if !window.left_out_rows.is_empty() {
                    if let (Some(wall), Some(base)) = (wall, csv_path())
                        && let Err(e) = write_left_out(base, wall, &window.left_out_rows)
                    {
                        static SAID: AtomicBool = AtomicBool::new(false);
                        if !SAID.swap(true, Relaxed) {
                            tracing::warn!("latency (HNH, LARP_HNH_LATENCE_CSV): the frames left out cannot be written ({e})");
                        }
                    }
                    window.left_out_rows.clear();
                }
                if !window.fins.is_empty() {
                    if let (Some(wall), Some(base)) = (wall, csv_path())
                        && let Err(e) = fins.ajouter(base, wall, &window.fins)
                    {
                        tracing::warn!("HNH: fin de présentation indisponible ({e}), CSV habituel conservé");
                    }
                    window.fins.clear();
                }
                if !window.c35_rows.is_empty() {
                    if !c35.failed && let (Some(wall), Some(base)) = (wall, csv_path())
                        && c35.append(base, wall, &window.c35_rows).is_err()
                    {
                        c35.failed = true;
                        c35.file = None;
                        tracing::warn!("hnh c35 latency detail unavailable; preserving the standard CSV");
                    }
                    window.c35_rows.clear();
                }
            } else {
                window.refused += 1;
                window.status = status;
            }
            window.cost += began.elapsed();
        }
        if window.since.elapsed() >= LINE_EVERY {
            if !window.frames.is_empty() && per_us.is_some() {
                latency_line(&window, per_us);
            } else if window.reads!=0 {
                // In particular, never transform a missing GPU stamp into a 0 ms result.
                tracing::info!(reads=window.reads, refused=window.refused, status=window.status,
                    empty=window.empty_reads,missing_present=window.no_present_end,
                    missing_gpu=window.no_gpu_end,invalid=window.left_out,clock_known=per_us.is_some(),
                    "hnh gpt1919 latency unavailable");
                INPUT_CALLS.swap(0,Relaxed);
                INPUT_NS.swap(0,Relaxed);
            }
            window = Window::default();
        }
    }
}

/// The latency line of a window's frames.
fn latency_line(w: &Window, per_us: Option<u64>) {
    let s = summary(&w.frames);
    let input_calls = INPUT_CALLS.swap(0, Relaxed);
    let input_ns = INPUT_NS.swap(0, Relaxed);
    tracing::info!(
        "latency (HNH, LARP_HNH_LATENCE, the driver's Reflex report): {} rendered frames in {:.1} s, {} with the input's reading marked; \
         in ms, average / 95th percentile: PC latency (input, else simulation start, to the card's end) {:.1} / {:.1}; \
         simulation {:.1} / {:.1}; from the simulation's end to the submission's start {:.1} / {:.1}; \
         render submission {:.1} / {:.1}; present {:.1} / {:.1}; card from start to end {:.1} / {:.1}, busy {:.1} / {:.1}; \
         card's end after the present's end {:.1} / {:.1}; frames left out (no tick, or a stamp missing) {}; \
         reads {}, refused {} (last status {}); cost {:.0} us a read on the report's thread, input marker {:.1} us a frame; stamps in {}{}",
        w.frames.len(),
        w.since.elapsed().as_secs_f64(),
        w.inputs,
        s[0][0],
        s[0][1],
        s[1][0],
        s[1][1],
        s[2][0],
        s[2][1],
        s[3][0],
        s[3][1],
        s[4][0],
        s[4][1],
        s[5][0],
        s[5][1],
        s[6][0],
        s[6][1],
        s[7][0],
        s[7][1],
        w.left_out,
        w.reads,
        w.refused,
        w.status,
        w.cost.as_secs_f64() * 1e6 / w.reads.max(1) as f64,
        input_ns as f64 / 1e3 / input_calls.max(1) as f64,
        match per_us {
            Some(1) => "us",
            Some(_) => "ns",
            None => "us (not yet checked)",
        },
        // HNH build (`LARP_HNH_LATENCE_KIT`): empty without the switch.
        waits_said(&w.waits, crate::streamline::active()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_cap_follows_the_work_time_but_never_goes_under_the_clock() {
        let base = 16_667;
        // Light frames (12 ms): the clock's interval stays.
        assert_eq!(adaptive_target(&[12_000; 60], base), base);
        // Frames of 20 ms with a few heavy ones: 1.05 x the p75.
        let mut w = vec![20_000u32; 90];
        w.extend([40_000u32; 10]);
        assert_eq!(adaptive_target(&w, base), 21_000);
        // A quarter of heavy frames pulls the p75 up.
        let mut h = vec![20_000u32; 70];
        h.extend([30_000u32; 30]);
        assert_eq!(adaptive_target(&h, base), 31_500);
        // Never under 20 frames a second, nor under the base.
        assert_eq!(adaptive_target(&[90_000; 40], base), ADAPT_MOST_US);
        assert_eq!(adaptive_target(&[], base), base);
    }

    #[test]
    fn adaptive_cap_is_bound_by_the_median_and_the_rise_by_the_time() {
        let base = 16_667;
        // Half the frames are waits of 50 ms that are not work: the median
        // (20 ms) keeps the cap under 40 ms.
        let mut w = vec![20_000u32; 55];
        w.extend([50_000u32; 45]);
        assert_eq!(adaptive_target(&w, base), 40_000);
        // The rise: at most 0.5 ms a second (and 10 % a second) from the cap
        // the driver has.
        let one = Duration::from_secs(1);
        assert_eq!(adaptive_rise(20_000, 40_000, one), 20_500);
        assert_eq!(adaptive_rise(20_000, 40_000, Duration::from_millis(500)), 20_250);
        assert_eq!(adaptive_rise(4_000, 8_000, one), 4_400);
        // A fall is not bound; a small rise passes whole.
        assert_eq!(adaptive_rise(30_000, 20_000, one), 20_000);
        assert_eq!(adaptive_rise(20_000, 20_300, one), 20_300);
        // A long time since the last change gives at most 3 ms (6 s).
        assert_eq!(adaptive_rise(20_000, 40_000, Duration::from_secs(60)), 23_000);
    }

    #[test]
    fn adaptive_cap_takes_a_minute_at_least_to_climb_to_its_most() {
        // Review of lot 2100 (C6 minor): work inflated by waits that are not
        // Reflex's asks for the most at every target. A target every half
        // second, given as `adapt_sample` gives it: the time a rise counts
        // starts at the first target, and again at each change.
        let half = Duration::from_millis(500);
        let (mut current, mut t) = (16_667u32, half);
        let mut changed_at = t;
        let mut at_40 = None;
        while t < Duration::from_secs(600) && current < 47_500 {
            t += half;
            if let Some(next) = adaptive_next(current, ADAPT_MOST_US, t - changed_at) {
                current = next;
                changed_at = t;
            }
            if current >= 40_000 && at_40.is_none() {
                at_40 = Some(t);
            }
        }
        // It still follows, but slowly: 40 ms after 40 s at least (about 15 s
        // before), 47.5 ms after 55 s at least.
        assert!(current >= 47_500, "stuck at {current} us");
        assert!(at_40.is_some_and(|at| at >= Duration::from_secs(40)), "40 ms after {at_40:?}");
        assert!(t >= Duration::from_secs(55), "47.5 ms after {t:?}");
        assert!(t <= Duration::from_secs(120), "47.5 ms after {t:?}");
    }

    #[test]
    fn adaptive_cap_rises_from_the_clock_after_two_seconds() {
        // From the clock's interval, a rise of 0.5 ms a second passes the 5 %
        // a change needs (0.83 ms) after 1.67 s, not before; a fall at once.
        let base = 16_667;
        assert_eq!(adaptive_next(base, 30_000, Duration::from_secs(1)), None);
        assert_eq!(adaptive_next(base, 30_000, Duration::from_secs(2)), Some(17_667));
        assert_eq!(adaptive_next(30_000, base, Duration::ZERO), Some(base));
        assert_eq!(adaptive_next(base, base, Duration::from_secs(9)), None);
    }

    #[test]
    fn adaptive_cap_is_given_again_only_for_a_change_of_five_percent() {
        assert!(!adaptive_changed(20_000, 20_500));
        assert!(adaptive_changed(20_000, 21_100));
        assert!(adaptive_changed(20_000, 18_900));
        assert!(!adaptive_changed(0, 0));
    }

    #[test]
    fn adaptive_is_off_without_its_variable() {
        assert!(std::env::var_os("LARP_HNH_PLAFOND_ADAPTATIF").is_none());
        assert!(!adaptive());
        assert!(!boost_asked());
    }

    #[test]
    fn csv_target_cuts_refuses_or_defaults() {
        use std::ffi::OsStr;
        let none = None;
        for off in ["", "0", "off", "OFF", "false", " 0 "] {
            assert_eq!(csv_target(OsStr::new(off), none), Ok(None), "{off}");
        }
        // A relative path is refused, so is `1` without a place for the default file.
        assert!(csv_target(OsStr::new("latence.csv"), none).is_err());
        assert!(csv_target(OsStr::new("..\\x.csv"), none).is_err());
        assert!(csv_target(OsStr::new("1"), none).is_err());
        // An absolute path is kept.
        let full = if cfg!(windows) { "C:\\banc\\l.csv" } else { "/banc/l.csv" };
        assert_eq!(csv_target(OsStr::new(full), none), Ok(Some(std::path::PathBuf::from(full))));
        // `1` goes under the local application data, never the current folder.
        let tmp = std::env::temp_dir().join("hnh-csv-target-test");
        let got = csv_target(OsStr::new("1"), Some(tmp.as_os_str())).unwrap().unwrap();
        assert_eq!(got, tmp.join("HNH").join("latence-images.csv"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn csv_line_has_the_header_columns() {
        let line = csv_line(1_700_000_000_000, 42, 123_456, &[41_000, 20_000, 300, 20_300, 1_000, 21_000, 18_000, 200]);
        assert_eq!(line, "1700000000000,42,123456,41000,20000,300,20300,1000,21000,18000,200\n");
        assert_eq!(CSV_HEADER.trim_end().split(',').count(), line.trim_end().split(',').count());
    }

    /// HNH: a frame without all its stamps is written whole beside the others.
    #[test]
    fn a_frame_left_out_is_written_whole() {
        let mut r = report(42, 1_000_000);
        r.gpu_end = r.sim_start - 1; // the driver's own stamp, of the frame before
        assert!(parts(&r, 1).is_none());
        let row = left_out_row(&r, 1);
        assert_eq!((row[0], row[2], row[5], row[13]), (42, r.sim_start, r.submit_end, r.gpu_end));
        let base = std::env::temp_dir().join(format!("hnh-ecartees-{}.csv", std::process::id()));
        let path = base.with_file_name(format!("hnh-ecartees-{}-ecartees.csv", std::process::id()));
        write_left_out(&base, 7, &[row]).unwrap();
        write_left_out(&base, 8, &[row, row]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!((lines.len(), lines[0]), (4, LEFT_OUT_HEADER.trim_end()));
        assert!(lines.iter().all(|l| l.split(',').count() == 17) && lines[1].starts_with("7,42,") && lines[3].starts_with("8,42,"));
    }

    #[test]
    fn plafond_off_leaves_the_clock_to_itself() {
        // `LARP_HNH_PLAFOND` is not set in the tests: nothing is given to the
        // driver and the clock's wait stays.
        assert!(std::env::var_os("LARP_HNH_PLAFOND").is_none());
        let before = GIVEN.load(Relaxed);
        pace(25_000);
        assert_eq!(PACE_US.load(Relaxed), 0);
        assert_eq!(GIVEN.load(Relaxed), before);
        assert!(!driver_paces());
    }

    /// A rendered frame's report, its stamps in microseconds from `base`.
    fn report(frame: u64, base: u64) -> FrameReport {
        FrameReport {
            frame,
            input_sample: base + 500,
            sim_start: base,
            sim_end: base + 6_000,
            submit_start: base + 16_000,
            submit_end: base + 30_000,
            present_start: base + 30_000,
            present_end: base + 30_400,
            driver_start: 0,
            driver_end: 0,
            os_queue_start: 0,
            os_queue_end: 0,
            gpu_start: base + 18_000,
            gpu_end: base + 36_000,
            gpu_active_us: 15_000,
            gpu_frame_us: 16_667,
            reserved: [0; 120],
        }
    }

    #[test]
    fn the_report_has_nvapis_version_word() {
        assert_eq!(version::<LatencyResult>(), 15_400 | 1 << 16);
    }

    #[test]
    fn a_rendered_frames_parts() {
        let (p, input) = parts(&report(7, 1_000_000), 1).unwrap();
        assert!(input);
        assert_eq!(p, [35_500, 6_000, 10_000, 14_000, 400, 18_000, 15_000, 5_600]);
    }

    #[test]
    fn frames_without_a_tick_or_a_stamp_are_left_out() {
        let mut r = report(7, 1_000_000);
        r.sim_start = 0;
        assert!(parts(&r, 1).is_none());
        let mut r = report(7, 1_000_000);
        r.gpu_end = 0;
        assert!(parts(&r, 1).is_none());
        // Without the input's marker: from the simulation's start.
        let mut r = report(7, 1_000_000);
        r.input_sample = 0;
        let (p, input) = parts(&r, 1).unwrap();
        assert!(!input);
        assert_eq!(p[0], 36_000);
    }

    #[test]
    fn average_and_95th_percentile() {
        let frames: Vec<Parts> = (1..=100u32).map(|v| [v * 1000; PARTS]).collect();
        let s = summary(&frames);
        assert!((s[0][0] - 50.5).abs() < 1e-9);
        assert!((s[0][1] - 95.0).abs() < 1e-9);
        assert_eq!(summary(&[])[3], [0.0, 0.0]);
    }

    #[test]
    fn the_clock_is_found_from_the_cards_frame_times() {
        let us: Vec<FrameReport> = (0..20).map(|i| report(i + 1, 1_000_000 + i * 16_667)).collect();
        assert_eq!(clock_unit(&us.iter().collect::<Vec<_>>()), Some(1));
        let ns: Vec<FrameReport> = us.iter().map(|r| FrameReport { gpu_end: r.gpu_end * 1000, ..*r }).collect();
        assert_eq!(clock_unit(&ns.iter().collect::<Vec<_>>()), Some(1000));
        assert_eq!(clock_unit(&us[..2].iter().collect::<Vec<_>>()), None);
    }

    #[test]
    fn gpt1919_partial_driver_reports_are_not_zero_latency() {
        let mut reports: Vec<FrameReport> = (0..20).map(|i| report(i+1, 1_000_000 + i*16_667)).collect();
        let mut w=Window::default();
        let mut unit=None;
        assert_eq!(w.take(&reports[..2],0,&mut unit),0);
        assert!(w.frames.is_empty() && unit.is_none());
        let present=reports[19].present_end;
        reports[19].present_end=0;
        assert_eq!(w.take(&reports,0,&mut unit),19);
        assert_eq!((unit,w.no_present_end,w.no_gpu_end,w.frames.len()),(Some(1),1,0,19));
        reports[19].present_end=present;
        assert_eq!(w.take(&reports,19,&mut unit),20);
        assert_eq!(w.take(&reports,20,&mut unit),20);
        assert_eq!((w.frames.len(),w.empty_reads),(20,1));
    }

    #[test]
    fn a_read_takes_each_finished_frame_once() {
        let mut reports: Vec<FrameReport> = (0..64).map(|i| report(i + 1, 1_000_000 + i * 16_667)).collect();
        // The newest frame's card work has not ended: read again next time.
        reports[63].gpu_end = 0;
        let mut w = Window::default();
        let mut unit = None;
        let seen = w.take(&reports, 0, &mut unit);
        assert_eq!((seen, w.frames.len(), unit), (63, 63, Some(1)));
        reports[63].gpu_end = reports[63].sim_start + 36_000;
        let seen = w.take(&reports, seen, &mut unit);
        assert_eq!((seen, w.frames.len(), w.left_out), (64, 64, 0));
        // Nothing new.
        assert_eq!(w.take(&reports, seen, &mut unit), 64);
        assert_eq!(w.frames.len(), 64);
        // `LARP_HNH_LATENCE_KIT` is not set in the tests: no waits are kept,
        // and the latency line ends as it did.
        assert!(!latence_kit());
        assert!(w.waits.is_empty());
        assert_eq!(waits_said(&w.waits, true), "");
    }

    /// HNH build (`LARP_HNH_LATENCE_KIT`): a frame's waits between its
    /// present and the card; a stamp missing or out of order counts 0.
    #[test]
    fn a_rendered_frames_waits() {
        let mut r = report(7, 1_000_000);
        // The report's own frame: the card began before the present.
        assert_eq!(waits(&r, 1), [0, 0, 0]);
        r.driver_start = r.present_start + 100;
        r.driver_end = r.present_start + 900;
        r.os_queue_start = r.present_start + 900;
        r.os_queue_end = r.present_start + 21_900;
        r.gpu_start = r.present_start + 22_000;
        r.gpu_end = r.gpu_start + 18_000;
        assert_eq!(waits(&r, 1), [800, 21_000, 22_000]);
        // Stamps in nanoseconds: the same waits.
        let ns = FrameReport {
            driver_start: r.driver_start * 1000,
            driver_end: r.driver_end * 1000,
            os_queue_start: r.os_queue_start * 1000,
            os_queue_end: r.os_queue_end * 1000,
            present_start: r.present_start * 1000,
            gpu_start: r.gpu_start * 1000,
            ..r
        };
        assert_eq!(waits(&ns, 1000), [800, 21_000, 22_000]);
    }

    /// `LARP_HNH_LATENCE_KIT`: what the latency line says after the rest.
    #[test]
    fn the_waits_are_said_after_the_latency_line() {
        let frames: Vec<Waits> = (1..=100u32).map(|v| [v * 10, v * 1000, v * 2000]).collect();
        assert_eq!(
            waits_said(&frames, true),
            "; LARP_HNH_LATENCE_KIT: Reflex through Streamline; in the driver 0.5 / 0.9; in the system's render queue \
             50.5 / 95.0; from the present's start to the card's start 101.0 / 190.0"
        );
        assert!(waits_said(&frames[..1], false).starts_with("; LARP_HNH_LATENCE_KIT: Reflex through NVAPI; "));
    }
}
