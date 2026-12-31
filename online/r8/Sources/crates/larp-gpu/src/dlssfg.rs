//! Frame generation between the title's presented frames, by one of two
//! generators: NVIDIA's DLSS frame generation, through NVIDIA Streamline
//! ([`crate::streamline`]), or AMD's FSR frame generation
//! ([`crate::fsrfg`]). How many frames are generated to each of
//! the title's (none, or one, two or three: 2x to 4x) and by which
//! generator are asked for at any time ([`ask`], [`ask_generator`], from the
//! layer's settings: at the start and from its menu), within what the
//! generator offers ([`offered`]: DLSS up to three, FSR one); off until
//! asked. Unless one is named, DLSS generates where Streamline is loaded
//! and offers it, else FSR where AMD's runtime does. Either generator works
//! with either of the layer's upscalers: both answer the title's upscaler
//! dispatch, which gives frame generation its inputs.
//!
//! The two differ in who shows the frames. With DLSS, Streamline does: the
//! swap chain is its proxy, a frame's camera and inputs are given to it
//! ([`streamline_frame`]) and the title's present, made as it always is,
//! becomes the generated frames and the title's own, each shown at its time
//! by Streamline's pacing. With FSR the layer does: the context is made and
//! driven through AMD's runtime ([`crate::ffx`]), it writes into pictures of
//! ours, and a thread of ours shows them (below). Both need the same three
//! things of each of the title's frames:
//!
//! - its depth and motion vectors, which the title names in its upscaler
//!   dispatch and may write again before its present: [`dispatched`] copies
//!   them, in the title's list where the dispatch stands, into textures of
//!   ours;
//! - its camera, read from the title's viewport record at the same point
//!   (through what `apps/larp` set with [`set_camera_source`]);
//! - its final picture, which is what the title presents: [`present`].
//!
//! The title records a frame's dispatch, submits its lists and presents on
//! different threads, and it records the next frame while this one is still
//! to be presented; so what [`dispatched`] gathers waits by title list until
//! that list is submitted ([`submitted`], on the thread that also presents).
//!
//! With FSR, at a present the frames between the last picture and this one
//! are generated on a list of ours and the first is shown at once; the others
//! and the title's own picture, kept in a texture of ours, are shown at
//! even steps of the title's frame time by a thread of ours ([`pacer`]).
//! The title's present call never waits for any of it.
//!
//! Where the title presents more planes than its picture (`crate::planes`:
//! its interface, of another size), frames are generated from the picture
//! alone, at its own size. The other planes are copied into textures of
//! ours at the present, since the title draws into its own again before
//! the last of the frame's pictures is shown, and every picture shown is
//! drawn over the window with those copies blended over it: the generated
//! ones carry the interface of the frame they lead up to, and no interface
//! goes through the generation.
//!
//! A count asked for is taken at the title's next present ([`switch`]),
//! the one point where nothing of ours is between two of its frames but
//! what still waits to be shown of the last, which every present catches
//! up with:
//!
//! - FSR on: the presenting side ([`Presenting`]) is made there and the
//!   pacer started; inputs gathered before are let go, so the first frame
//!   generated to is one whose dispatch was copied after; the context is
//!   made at the first frame with inputs;
//! - FSR off: what waits of the last frame is caught up with, our lists are
//!   waited for, and the presenting side, the context, our pictures and
//!   input copies are released; the title's presents go the plain way, as
//!   in a run that never had frame generation;
//! - DLSS on, off, or from one count to another: Streamline is given the
//!   new options ([`crate::streamline::dlssg`]); it keeps its resources
//!   while off;
//! - from one generator to the other: the one before goes off first, then
//!   the other comes on as above; the generation starts anew.
//!
//! FSR given up after failures ([`give_up`]) goes off at the next
//! present and stays off: a count asked of it later is not taken, and
//! [`offered`] says why. A context AMD's runtime refuses to make is not
//! asked of it again for the same picture, render size and flags; FSR
//! steps aside meanwhile, and DLSS does not take over.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_FENCE_FLAG_NONE, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_FLAG_NONE,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET,
    D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATES, ID3D12CommandAllocator, ID3D12Fence,
    ID3D12GraphicsCommandList, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain3;
use windows::core::Interface;

use crate::host::{Host, HostList, transition};
use crate::object::This;

/// The most frames generated to one of the title's (a 4x rate).
const MOST_GENERATED: u32 = 3;

mod c22_vk;
pub(crate) mod c23;
pub fn c23_sl_ready()->bool {crate::streamline::c23::ready()}

// Selection is intentionally lock-free and independent of SDK availability.
// A failed FSR provider leaves ordinary Vulkan active.
pub(crate) fn vulkan_fsr_compatible() -> bool {
    c22_vk::enabled() && (!crate::streamline::c23::requested() || ASKED_GENERATOR.load(Relaxed)==2) && c22_vk::compatible(
        ASKED_GENERATOR.load(Relaxed), asked(), running() == Some(Generator::Fsr), SL_EACH.load(Relaxed) != 0,
    )
}

fn c22_counts(reason: &'static str, n: u64) {
    if n == 1 || n % 300 == 0 {
        tracing::info!(
            reason,
            interpolated = c22_vk::INTERPOLATED.load(Relaxed),
            kept = c22_vk::KEPT.load(Relaxed),
            pairs = c22_vk::PAIRS.load(Relaxed),
            rejected = c22_vk::REJECTED.load(Relaxed),
            source_requests = c22_vk::SOURCE.load(Relaxed),
            warmup = c22_vk::WARMUP.load(Relaxed),
            cancelled = c22_vk::CANCELLED.load(Relaxed),
            "hnh c22 FSR Vulkan WSI cumulative"
        );
    }
}

/// The state our input copies are in between the lists that use them.
const INPUT_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;

/// The state our pictures (the kept frame and the generated ones) are in
/// between the lists that use them: the two they are shown from, a copy
/// where a picture has the window's size and nothing lies over it, a draw
/// where not.
const PICTURE_REST: D3D12_RESOURCE_STATES =
    D3D12_RESOURCE_STATES(D3D12_RESOURCE_STATE_COPY_SOURCE.0 | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0);

/// The state our copies of the planes over the picture are in between the
/// lists that use them: the one they are drawn from.
const OVER_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;

/// Evaluations that fail in a row before a generator is given up for the
/// run.
const FAILURES_TO_GIVE_UP: u32 = 8;

/// The frames FSR generates to one of the title's: the one between two of
/// them (`frame-interpolation.md`).
const FSR_MOST: u32 = 1;

/// What generates the frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generator {
    /// NVIDIA's, through Streamline ([`crate::streamline`]), which also
    /// shows the frames.
    Dlss,
    /// AMD's, through its FidelityFX runtime ([`crate::fsrfg`]).
    Fsr,
}

impl Generator {
    const BOTH: [Generator; 2] = [Generator::Dlss, Generator::Fsr];

    fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Generator::Dlss => "DLSS",
            Generator::Fsr => "FSR",
        }
    }
}

/// The count last given to [`ask`].
static ASKED: AtomicU32 = AtomicU32::new(0);

/// The generator last given to [`ask_generator`]: 1 DLSS, 2 FSR, 3 XeSS,
/// 0 the default.
static ASKED_GENERATOR: AtomicU32 = AtomicU32::new(0);

/// [`prepare`]'s findings by generator: the most frames it generates to one
/// of the title's, or why it is not there.
static OFFERED: [OnceLock<Result<u32, String>>; 2] = [OnceLock::new(), OnceLock::new()];

/// The versions of FSR frame generation AMD's runtime offers on the card,
/// newest first; and the one it runs for the last context made.
static FSR_VERSIONS: OnceLock<Vec<String>> = OnceLock::new();
static FSR_RUNS: Mutex<Option<String>> = Mutex::new(None);

/// Why a generator was given up for the run, once it was.
static GAVE_UP: [OnceLock<String>; 2] = [OnceLock::new(), OnceLock::new()];

/// Frame generation does without [`prepare`] only where the layer does not
/// answer the title's upscaler.
const NO_UPSCALER: &str =
    "the layer does not answer the title's upscaler, and the frame's depth and motion vectors come from its dispatch";

const NO_CAMERA_HOOK: &str = "no hook for this build (the title's viewport records): no camera";

/// `generator` can generate in this run.
fn can(generator: Generator) -> bool {
    GAVE_UP[generator.index()].get().is_none() && matches!(OFFERED[generator.index()].get(), Some(Ok(_)))
}

/// The most frames `generator` can generate to one of the title's, or why
/// it cannot in this run.
fn offered_by(generator: Generator) -> Result<u32, String> {
    if let Some(why) = GAVE_UP[generator.index()].get() {
        return Err(format!("given up for the rest of the run: {why}"));
    }
    OFFERED[generator.index()]
        .get()
        .cloned()
        .unwrap_or_else(|| Err(NO_UPSCALER.to_owned()))
        .map(|most| most_now(generator, most))
}

/// The most frames DLSS generates to one of the title's, the highest
/// Streamline has said with its frame generation on (0: not said yet).
/// [`prepare`] asks before the swap chain is made, when Streamline may not
/// know. Only ever raised ([`raise_most`]), while an explicit driver step-down
/// cap (`streamline::stepped_down_max`) acts as a hard ceiling.
static DLSS_MOST: AtomicU32 = AtomicU32::new(0);

/// Takes `most`, a count Streamline just said, into `known` only where it
/// is more: a transient 1 (or 0) on resume or on a first poll never lowers
/// a 4x it said before.
fn raise_most(known: &AtomicU32, most: u32) {
    known.fetch_max(most, Relaxed);
}

/// `offered`, what [`prepare`] found for `generator`, or for DLSS what
/// Streamline has said since (capped only if Streamline explicitly stepped down).
fn most_now(generator: Generator, offered: u32) -> u32 {
    let base = most_for(generator, offered, DLSS_MOST.load(Relaxed));
    match (generator, crate::streamline::stepped_down_max()) {
        (Generator::Dlss, Some(cap)) => base.min(cap),
        _ => base,
    }
}

/// For DLSS the more of `offered` and `said` (what Streamline has said,
/// 0 not yet), held to [`MOST_GENERATED`]: a later lower report never takes
/// back an offered multiplier. For FSR `offered`.
fn most_for(generator: Generator, offered: u32, said: u32) -> u32 {
    match generator {
        Generator::Dlss => offered.max(said).min(MOST_GENERATED),
        Generator::Fsr => offered,
    }
}

/// The generator [`ask_generator`] named; unless it named one, DLSS where it
/// can generate, else FSR where it can.
fn chosen() -> Generator {
    match ASKED_GENERATOR.load(Relaxed) {
        1 => Generator::Dlss,
        2 => Generator::Fsr,
        0 if c22_vk::enabled() => Generator::Fsr,
        _ if !can(Generator::Dlss) && can(Generator::Fsr) => Generator::Fsr,
        _ => Generator::Dlss,
    }
}

/// The generator that generates when frames are asked for, and the most
/// frames it can generate to one of the title's (DLSS 1 to 3, FSR 1); or
/// why there is no frame generation in this run (no upscaler of the
/// layer's, no camera hook, no Streamline, no AMD runtime, given up after
/// failures, ...).
pub fn offered() -> Result<(Generator, u32), String> {
    let generator = chosen();
    offered_by(generator).map(|most| (generator, most)).map_err(|why| {
        if ASKED_GENERATOR.load(Relaxed) == 0 && !c22_vk::enabled() {
            let fsr = offered_by(Generator::Fsr).err().unwrap_or_default();
            format!("DLSS: {why}; FSR: {fsr}")
        } else {
            format!("{}: {why}", generator.name())
        }
    })
}

// Do not silently downgrade an explicit preference after a device/driver change.
// The profile remains intact. Legacy sessions keep their own clamp.
fn selected_count(asked:u32, most:u32, strict:bool)->u32 {
    if strict && asked>most {0} else {asked.min(most)}
}
fn strict_profile()->bool {
    static STRICT:OnceLock<bool>=OnceLock::new();
    *STRICT.get_or_init(|| std::env::var("HNH_GPT_C21_SCHEMA").as_deref()==Ok("1"))
}
#[test]
fn c21_saved_choice_survives_device_change(){
    for asked in 0..=3 {
        for max in 0..=3 {
            assert_eq!(selected_count(asked,max,true),if asked<=max{asked}else{0});
            assert_eq!(selected_count(asked,max,false),asked.min(max));
        }
    }
}
pub fn intel_at_start()->bool{ASKED_GENERATOR.load(Relaxed)==3}
/// Menu snapshot. No device call, no extra polling, no inferred support
/// from the number of images actually presented in the last interval.
/// None = waiting for initial vendor enumeration. Zero = unavailable.
pub fn menu_capacity_v1() -> Option<u32> {
    if crate::streamline::c23::requested() && ASKED_GENERATOR.load(Relaxed)==0 {return Some(0);}
    if c22_vk::enabled() && !matches!(ASKED_GENERATOR.load(Relaxed), 0 | 2)
        && !(ASKED_GENERATOR.load(Relaxed)==1 && c23_sl_ready()) { return Some(0); }
    if ASKED_GENERATOR.load(Relaxed)==3 {return Some(asked_xess_multiplier().saturating_sub(1));}
    let g=chosen();
    OFFERED[g.index()].get()?;
    Some(match OFFERED[g.index()].get() {
        Some(Ok(max)) if can(g) => most_now(g, *max),
        _=>0
    })
}

/// Asks for `count` frames generated to each of the title's (0: off), from
/// any thread at any time; taken at the title's next present. What will be
/// generated: `count` within what [`offered`] says, 0 where it offers none.
pub fn ask(count: u32) -> u32 {
    ASKED.store(count.min(MOST_GENERATED), Relaxed);
    wanted().1
}

/// Asks for a generator (1 DLSS, 2 FSR, 3 XeSS; `None`: the default, DLSS
/// where it can generate, else FSR), from any thread at any time; taken at the
/// title's next present (XeSS is picked up at startup by [`crate::xefg`]).
pub fn ask_generator(which: Option<u32>) {
    ASKED_GENERATOR.store(
        match which {
            Some(n @ (1..=3)) => n,
            _ => 0,
        },
        Relaxed,
    );
}

/// Multiplier (`2..=4`) requested via `settings.ini` when `frame_generator = xess`
/// (`3`) and `frame_generation` is non-zero (`1..=3` generated frames), else `0`.
pub(crate) fn asked_xess_multiplier() -> u32 {
    if ASKED_GENERATOR.load(Relaxed) != 3 {
        return 0;
    }
    let generated = ASKED.load(Relaxed);
    if (1..=3).contains(&generated) { generated + 1 } else { 0 }
}

/// HNH build (`LARP_HNH_KIT_PARESSEUX`, `crate::streamline`'s `init`): the
/// count and the generator asked for so far ([`ask`], [`ask_generator`]): at
/// the start, the settings'.
pub(crate) fn asked_so_far() -> (u32, u32) {
    (ASKED.load(Relaxed), ASKED_GENERATOR.load(Relaxed))
}

/// HNH build (`LARP_HNH_KIT_PARESSEUX`), for the settings menu: DLSS frame generation is not in this run only because
/// nothing asked for it at the start, so a choice made now counts from the next one. The most frames it may then be
/// asked to generate to each of the title's ([`next_start_most`]); `None` where a choice counts in this run.
pub fn at_next_start() -> Option<u32> {
    // (3: Intel's, which `crate::xefg` takes at the start.)
    if ASKED_GENERATOR.load(Relaxed) == 3 || chosen() != Generator::Dlss || !crate::streamline::left_for_next_start() {
        return None;
    }
    Some(next_start_most(std::env::var("LARP_HNH_FG_MAX").ok().as_deref()))
}

/// `LARP_HNH_FG_MAX`, the card's highest multiplier (4 for `4x`) as the launcher knows it, in frames generated to each
/// of the title's. Streamline alone could say it, and it is not loaded: without the variable, one (every card with DLSS
/// frame generation has 2x); 0 or 1, a card without it.
fn next_start_most(multiplier: Option<&str>) -> u32 {
    match multiplier.map(|v| v.trim().trim_end_matches('x').parse::<u32>()) {
        Some(Ok(n)) => n.saturating_sub(1).min(MOST_GENERATED),
        _ => 1,
    }
}

fn unavailable_status(why: &str) -> String {
    if let Some(reason) = why
        .strip_prefix("DLSS: ")
        .and_then(|s| s.strip_prefix(crate::streamline::SUPPORT_RESULT))
    {
        return format!("DLSS error {reason}.");
    }
    // HNH build (`LARP_HNH_KIT_PARESSEUX`): Streamline was left on the disk
    // at this start. The choice is in settings.ini; the next start loads it.
    if why.strip_prefix("DLSS: ").is_some_and(|s| s.starts_with(crate::streamline::LAZY)) {
        return crate::streamline::LAZY_MENU.to_owned();
    }
    format!("Not there: {why}.")
}

/// For the settings menu: how frame generation stands against what was
/// asked for, and which generator generates; empty while none is asked for.
pub fn status() -> String {
    if crate::xefg::presents() {
        let cap_note = match crate::xefg::capped() {
            Some((req, cap)) => format!(" ({req}x requested; Intel caps XeSS FG at {cap}x on non-Intel GPUs — 3x/4x require Intel Arc)"),
            None => String::new(),
        };
        return match crate::xefg::status() {
            Some((version, shown)) => {
                format!("Intel XeSS {version} {shown}x generates (chosen at startup){cap_note}; these entries count in a run without it.")
            }
            None => format!("Intel XeSS frame generation is on (chosen at startup){cap_note}, waiting for the upscaler's frames; these entries count in a run without it."),
        };
    }
    let asked = asked();
    if asked == 0 {
        return String::new();
    }
    if ASKED_GENERATOR.load(Relaxed) == 3 {
        return "XeSS frame generation is unavailable. Enable it at startup with libxess_fg.dll and libxell.dll installed.".to_owned();
    }
    let (generator, most) = match offered() {
        Ok(found) => found,
        Err(why) => return unavailable_status(&why),
    };
    // The layer's upscaler, whose dispatch gives the inputs: as the title
    // was last told, without fixing what it is told first.
    if !crate::dlss::on() {
        return "Needs the layer's upscaler (DLSS or FSR) on.".to_owned();
    }
    if strict_profile() && asked>most {
        return format!("{} x{} demande, maximum x{}. Desactive, preference conservee.",generator.name(),asked+1,most+1);
    }
    let count = asked.min(most);
    let active = (running(), generated_each()) == (Some(generator), count);
    if generator == Generator::Dlss {
        let d=dlss_status(asked, most, active.then(|| SL_PRESENTS.load(Relaxed)));
        if crate::streamline::c23::requested(){
            if !c23_sl_ready(){return "DLSS-G Vulkan indisponible sur cette sortie.".into();}
            return format!("Vulkan / {d}");
        }
        return d;
    }
    if c22_vk::enabled() {
        return c22_vk::status(active, crate::host::c22_vulkan_image());
    }
    let mut said = if active {
        format!("FSR generates {count} to each frame ({}x), by {}.", count + 1, fsr_version())
    } else {
        format!("{}: taken at the title's next present.", generator.name())
    };
    if asked > most {
        said.push_str(&format!(" Its most is {}x.", most + 1));
    }
    said
}

/// The version of FSR frame generation that runs: the one AMD's runtime
/// named for the last context made, else the newest it offers, which it
/// makes unless told otherwise.
fn fsr_version() -> String {
    held(&FSR_RUNS).clone().unwrap_or_else(|| {
        FSR_VERSIONS.get().and_then(|v| v.first()).map_or_else(|| "?".to_owned(), |v| format!("{v} (offered)"))
    })
}

/// What was asked for.
fn asked() -> u32 {
    ASKED.load(Relaxed)
}

/// HNH build (`LARP_HNH_DEUX_ETAGES=presentation`, P1 step 3): frames asked
/// for or generated by the layer's generators. The present then stays on the
/// title's thread, as before.
pub(crate) fn asked_or_running() -> bool {
    asked() != 0 || generated_each() != 0
}

pub(crate) fn idle() -> bool {
    SL_EACH.load(std::sync::atomic::Ordering::Acquire) == 0 && running().is_none()
}

/// FSR asked for on the Vulkan output and not running yet: [`present_vulkan`]
/// starts it on the title's thread alone, so that present must not go behind.
pub(crate) fn vulkan_start_pending() -> bool {
    c22_vk::enabled() && asked() != 0 && idle() && generated_each() == 0
}

/// Whether what is [`wanted`] is pictures of DLSS-G's.
fn asks_dlss((generator, count): (Generator, u32)) -> bool {
    generator == Generator::Dlss && count != 0
}

/// The generator asked for, and the count asked for within what it offers.
/// For XeSS, 0 (FSR's, which turns the layer's generation off): that is
/// Intel's swap chain (`crate::xefg`), taken at startup, and the layer's
/// own generators never stand in for it.
fn wanted() -> (Generator, u32) {
    // HNH : une image confiée à `larp-submit-ahead` garde le nombre décidé pour elle.
    if let Some(count) = crate::hnh_generation::portee() {
        return (Generator::Dlss, count);
    }
    if ASKED_GENERATOR.load(Relaxed) == 3 {
        return (Generator::Fsr, 0);
    }
    let generator = chosen();
    match OFFERED[generator.index()].get() {
        Some(Ok(most)) if can(generator) => (generator, selected_count(asked(),most_now(generator,*most),strict_profile())),
        _ => (generator, 0),
    }
}

/// HNH ([`crate::hnh_generation`]) : où en est la génération, vue du fil du jeu quand aucune présentation n'est en vol.
pub(crate) fn regime() -> crate::hnh_generation::Regime {
    let (generator, count) = wanted();
    crate::hnh_generation::Regime {
        demande: if generator == Generator::Dlss { count } else { 0 },
        sert: SL_EACH.load(Relaxed),
        annonce: generated_each(),
        dlss: running() == Some(Generator::Dlss),
        donne: crate::streamline::dlssg_given(),
        montre: SL_PRESENTS.load(Relaxed).to_ne_bytes().into_iter().any(|shown| shown >= 2),
        devant: SL_WAS_FOCUSED.load(Relaxed),
    }
}

/// Whether DLSS Frame Generation through Streamline is currently requested.
pub(crate) fn dlss_wanted() -> bool {
    !crate::xefg::on() && {
        let (generator, count) = wanted();
        generator == Generator::Dlss && count != 0
    }
}

/// The frames generated to each of the title's as of its last present (0:
/// off), and the generator (its index and one; 0: off); changed only by
/// [`switch`], under the lock of [`PRESENTING`], which holds a presenting
/// side exactly while they are not 0.
static GENERATED_EACH: AtomicU32 = AtomicU32::new(0);
static RUNNING: AtomicU32 = AtomicU32::new(0);

/// The frames generated to each of the title's now (0: off).
pub fn generated_each() -> u32 {
    GENERATED_EACH.load(Relaxed)
}

/// The generator that generates now.
pub fn running() -> Option<Generator> {
    Generator::BOTH.into_iter().find(|g| g.index() as u32 + 1 == RUNNING.load(Relaxed))
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The title's camera for the frame it is drawing: its camera matrix (rows
/// right, up, back and position in the world; a point of the camera's
/// space times the matrix is the point in the world) and its projection's
/// near and far distance, vertical field of view in degrees and aspect.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub matrix: [[f32; 4]; 4],
    pub near: f32,
    pub far: f32,
    pub fov_degrees: f32,
    pub aspect: f32,
}

static CAMERA_SOURCE: OnceLock<fn() -> Option<Camera>> = OnceLock::new();

/// Sets what reads the title's camera on the thread that records its
/// upscaler dispatch. Without one no frame is generated.
pub fn set_camera_source(source: fn() -> Option<Camera>) {
    let _ = CAMERA_SOURCE.set(source);
}

/// Asks each generator whether it is there, and keeps the answers for
/// [`offered`]: Streamline, set up when the host device was made, and AMD's
/// runtime, once [`crate::ffx::prepare`] loaded it. The lines to print:
/// each generator's answer, and what frame generation starts with.
pub fn prepare() -> Vec<String> {
    let mut lines = Vec::new();
    for generator in Generator::BOTH {
        let found = OFFERED[generator.index()]
            .get_or_init(|| match generator {
                Generator::Dlss => available_dlss(),
                Generator::Fsr => available_fsr(),
            })
            .clone();
        let name = generator.name();
        lines.push(match found {
            Ok(most) => format!(
                "frame generation by {name} available: at most {most} generated to each frame of the title ({}x){}",
                most + 1,
                match generator {
                    Generator::Dlss => String::new(),
                    Generator::Fsr => format!("; versions {}", FSR_VERSIONS.get().map_or(String::new(), |v| v.join(", "))),
                }
            ),
            Err(why) => format!("frame generation by {name} not there: {why}"),
        });
    }
    let ((generator, start), asked) = (wanted(), asked());
    let name = generator.name();
    lines.push(format!(
        "frame generation {}; changed in the layer's menu, made at the first present it is on for",
        match start {
            0 => "off at the start".to_owned(),
            n if n < asked => format!("by {name} at the start, {n} generated to each frame ({}x; asked {}x)", n + 1, asked + 1),
            n => format!("by {name} at the start, {n} generated to each frame ({}x)", n + 1),
        },
    ));
    lines
}

/// The most frames DLSS generates to one of the title's, or why it is not
/// there: Streamline with its frame generation, which it loads only on a
/// card and driver that support it.
fn available_dlss() -> Result<u32, String> {
    if !crate::streamline::active() {
        return Err(crate::streamline::status().unwrap_or_else(|| "Streamline is not set up".to_owned()));
    }
    if CAMERA_SOURCE.get().is_none() {
        return Err(NO_CAMERA_HOOK.to_owned());
    }
    // The MFG Unlocker generates up to 4x whatever Streamline reports (#198).
    if crate::streamline::mfg_unlocker_loaded() {
        return Ok(MOST_GENERATED);
    }
    // One until Streamline says more ([`DLSS_MOST`]).
    Ok(crate::streamline::dlssg_state().map_or(1, |(_, _, most)| most.clamp(1, MOST_GENERATED)))
}

/// The most frames FSR generates to one of the title's, or why it is not
/// there: AMD's runtime, and a version of its frame generation for the card.
fn available_fsr() -> Result<u32, String> {
    crate::ffx::prepare().map_err(|why| format!("AMD's FidelityFX runtime is not there: {why}"))?;
    if CAMERA_SOURCE.get().is_none() {
        return Err(NO_CAMERA_HOOK.to_owned());
    }
    let versions: Vec<String> = crate::ffx::versions(crate::ffx::CREATE_FRAMEGENERATION).into_iter().map(|(_, name)| name).collect();
    if versions.is_empty() {
        return Err("AMD's FidelityFX runtime offers no frame generation on this card".to_owned());
    }
    let _ = FSR_VERSIONS.set(versions);
    Ok(FSR_MOST)
}

/// What the layer's answer to the title's upscaler dispatch (DLSS's or
/// FSR's) knows of the frame.
pub(crate) struct Dispatched {
    /// The title's depth and motion vector textures.
    pub depth: This,
    pub vectors: This,
    pub render: [u32; 2],
    pub upscale: [u32; 2],
    pub vectors_scale: [f32; 2],
    /// As passed to the upscaler, in render pixels.
    pub jitter: [f32; 2],
    pub reset: bool,
    /// The two plane distances of the description (the title swaps them
    /// when its depth is inverted) and its vertical field of view, radians.
    pub planes: [f32; 2],
    pub fov: f32,
    pub depth_inverted: bool,
    pub vectors_jittered: bool,
    pub vectors_at_output: bool,
}

/// Our copies of a frame's depth and motion vectors. Whoever names them in
/// a list holds a share until the list has run.
struct InputCopies {
    depth: ID3D12Resource,
    vectors: ID3D12Resource,
    made_for: [D3D12_RESOURCE_DESC; 2],
}

/// A frame's inputs, from its dispatch to its present.
struct Inputs {
    copies: Arc<InputCopies>,
    render: [u32; 2],
    /// The part of the motion vector texture the frame uses.
    vectors_size: [u32; 2],
    vectors_scale: [f32; 2],
    jitter: [f32; 2],
    reset: bool,
    planes: [f32; 2],
    fov: f32,
    depth_inverted: bool,
    vectors_jittered: bool,
    vectors_at_output: bool,
    camera: Option<Camera>,
    consumed: crate::framewarp::ConsumedInput,
    // An NR activation and its dispatch. Zero means NR was inactive.
    serial: u64,
    nr_epoch: u64,
}

/// A slot with no references outside the pool is safe to write again.
/// Sized with headroom for record-ahead lists, submitted inputs, and pacer/SL holds.
const COPY_SLOTS: usize = 12;
static COPIES: Mutex<Vec<Arc<InputCopies>>> = Mutex::new(Vec::new());

#[derive(Debug, PartialEq, Eq)]
enum CopySlot {
    Reuse(usize),
    Replace(usize),
    New,
}

fn copy_slot<T>(pool: &[Arc<T>], fits: impl Fn(&T) -> bool) -> Option<CopySlot> {
    let mut idle = None;
    for (index, copies) in pool.iter().enumerate() {
        if Arc::strong_count(copies) == 1 {
            if fits(copies) {
                return Some(CopySlot::Reuse(index));
            }
            idle = Some(index);
        }
    }
    idle.map(CopySlot::Replace).or_else(|| (pool.len() < COPY_SLOTS).then_some(CopySlot::New))
}

/// Inputs by title list until submission, or `None` if the upscale or
/// the input copy failed.
static PENDING: Mutex<Vec<(usize, Option<Inputs>)>> = Mutex::new(Vec::new());
static PENDING_ANY: AtomicBool = AtomicBool::new(false);

/// The last submitted dispatch, until present. Some(None) is an explicit
/// miss: a recovery before that same present cannot reuse pre-miss history.
static SUBMITTED: Mutex<Option<Option<Inputs>>> = Mutex::new(None);

fn take_submitted() -> Option<Inputs> {
    let submitted = held(&SUBMITTED).take();
    if matches!(submitted, Some(None)) && crate::framewarp::active() {
        crate::framewarp::missed_present();
    }
    submitted.flatten()
}

/// `None` means no earlier dispatch. A failed copy, like an explicit cut,
/// breaks continuity even if a later dispatch supplies usable resources.
fn carry_reset<T>(
    previous: Option<&mut Option<T>>,
    next: &mut Option<T>,
    reset: impl Fn(&mut T) -> &mut bool,
) {
    if let (Some(prior), Some(input)) = (previous, next) {
        *reset(input) |= prior.as_mut().is_none_or(|earlier| *reset(earlier));
    }
}

// Since the last report.
/// By generator ([`Generator::index`]).
static GENERATED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static PRESENTED: AtomicU64 = AtomicU64::new(0);
static TITLE_FRAMES: AtomicU64 = AtomicU64::new(0);
/// By generator.
static FAILED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static NO_INPUTS: AtomicU64 = AtomicU64::new(0);
static NO_CAMERA: AtomicU64 = AtomicU64::new(0);
static STEPPED_ASIDE: AtomicU64 = AtomicU64::new(0);
static RESETS: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static COPIED: AtomicU64 = AtomicU64::new(0);
static UNSUBMITTED: AtomicU64 = AtomicU64::new(0);
/// Since the start; by generator.
static FEATURES: AtomicU64 = AtomicU64::new(0);
static COPIES_MADE: AtomicU64 = AtomicU64::new(0);

fn describe(texture: &ID3D12Resource) -> (D3D12_RESOURCE_DESC, (u64, u32, i32)) {
    // SAFETY: a live resource.
    let desc = unsafe { texture.GetDesc() };
    (desc, (desc.Width, desc.Height, desc.Format.0))
}

/// A texture of ours like `desc`, in `state`.
fn texture(desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES) -> Option<ID3D12Resource> {
    let host = crate::host::host()?;
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a texture.
    match unsafe { host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut made) } {
        Ok(()) => made.inspect(|t| crate::hostmem::committed(crate::hostmem::Pool::FrameGen, &heap, t)),
        Err(e) => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!(
                    error = %e,
                    width = desc.Width,
                    height = desc.Height,
                    format = desc.Format.0,
                    "frame generation: a texture of ours could not be made (said once)"
                );
            }
            None
        }
    }
}

/// Reuses idle copies of the same shape, or makes a pair in a free slot.
/// If all six are held by lists or presents, this frame skips generation.
fn input_copies(depth: &ID3D12Resource, vectors: &ID3D12Resource) -> Option<Arc<InputCopies>> {
    let (depth_desc, depth_key) = describe(depth);
    let (vectors_desc, vectors_key) = describe(vectors);
    // As the title's, less what only its own use needs: a copy is written
    // by copies and read by the feature.
    let like = |mut desc: D3D12_RESOURCE_DESC| {
        desc.Alignment = 0;
        desc.Flags &= D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL;
        desc
    };
    let made_for = [like(depth_desc), like(vectors_desc)];
    let mut pool = held(&COPIES);
    let replace = match copy_slot(&pool, |copies| copies.made_for == made_for)? {
        CopySlot::Reuse(index) => return Some(pool[index].clone()),
        CopySlot::Replace(index) => Some(index),
        CopySlot::New => None,
    };
    let made = Arc::new(InputCopies {
        depth: texture(&made_for[0], INPUT_REST)?,
        vectors: texture(&made_for[1], INPUT_REST)?,
        made_for,
    });
    COPIES_MADE.fetch_add(1, Relaxed);
    tracing::debug!(
        depth = format_args!("{}x{} format {}", depth_key.0, depth_key.1, depth_key.2),
        motion_vectors = format_args!("{}x{} format {}", vectors_key.0, vectors_key.1, vectors_key.2),
        "frame generation: copies of the frame's depth and motion vectors made"
    );
    if let Some(index) = replace {
        pool[index] = made.clone();
    } else {
        pool.push(made.clone());
    }
    Some(made)
}

fn wants_inputs() -> bool {
    generated_each() != 0 || crate::xefg::presents() || crate::framewarp::wants_inputs() || crate::dlss::nr::epoch() != 0
}

// CopyResource reads every mip, slice and plane. The submitted layout alone
// can be stale at this dispatch, even when it covers the whole texture.
fn guide_transitions(
    [mips, slices, planes]: [u32; 3],
    mut layout_now: impl FnMut(u32) -> Option<u32>,
    mut transition: impl FnMut([u32; 6], u32),
) -> Option<()> {
    for index in 0..mips.checked_mul(slices)?.checked_mul(planes)? {
        let layout = layout_now(index)?;
        if !crate::barriers::holds(layout, crate::barriers::ACCESS_COPY_SOURCE) {
            transition([index, 0, 0, 0, 0, 0], layout);
        }
    }
    Some(())
}

/// The title's upscaler dispatch was answered on `list`, the host side of
/// `title_list`: the frame's depth and motion vectors are copied where the
/// dispatch stands, and its camera is read.
pub(crate) fn dispatched(list: &HostList, title_list: This, d: &Dispatched) {
    if !wants_inputs() {
        return;
    }
    let _zone = larp_tracy::zone!("frame generation: copy the frame's inputs");
    let (Some(depth), Some(vectors)) = (crate::resource::host_copy(d.depth), crate::resource::host_copy(d.vectors)) else {
        missed_upscale(Some(title_list));
        return;
    };
    let Some(copies) = input_copies(&depth.texture, &vectors.texture) else {
        missed_upscale(Some(title_list));
        return;
    };
    use crate::barriers::{ACCESS_COPY_SOURCE, ACCESS_SHADER_RESOURCE, around, holds, record_textures};
    let (mut read, mut restore) = (Vec::new(), Vec::new());
    let distinct_vectors = (depth.texture != vectors.texture).then_some(&vectors);
    for source in std::iter::once(&depth).chain(distinct_vectors) {
        // HostList::uses manages legacy states for layer-owned resources.
        if source.rest().is_some() {
            continue;
        }
        let result = guide_transitions(source.shape(), |i| list.layout_of_now(source, i), |sub, layout| {
            let [mut to, mut back] = around(&source.texture, sub, layout, ACCESS_COPY_SOURCE);
            if holds(layout, ACCESS_SHADER_RESOURCE) {
                to.access[0] = ACCESS_SHADER_RESOURCE;
                back.access[1] = ACCESS_SHADER_RESOURCE;
            }
            read.push(to);
            restore.push(back);
        });
        if result.is_none() {
            missed_upscale(Some(title_list));
            return;
        }
    }
    list.uses(d.depth, &depth, ACCESS_COPY_SOURCE);
    list.uses(d.vectors, &vectors, ACCESS_COPY_SOURCE);
    list.flush_pending_barriers();
    record_textures(&list.list, &read);
    // SAFETY: both guides are copy-readable here. Every list returns our
    // destinations to their resting state and restores the guides below.
    unsafe {
        list.list.ResourceBarrier(&[
            transition(&copies.depth, INPUT_REST, D3D12_RESOURCE_STATE_COPY_DEST),
            transition(&copies.vectors, INPUT_REST, D3D12_RESOURCE_STATE_COPY_DEST),
        ]);
        list.list.CopyResource(&copies.depth, &depth.texture);
        list.list.CopyResource(&copies.vectors, &vectors.texture);
        list.list.ResourceBarrier(&[
            transition(&copies.depth, D3D12_RESOURCE_STATE_COPY_DEST, INPUT_REST),
            transition(&copies.vectors, D3D12_RESOURCE_STATE_COPY_DEST, INPUT_REST),
        ]);
    }
    record_textures(&list.list, &restore);
    list.hold(Box::new(copies.clone()));
    COPIED.fetch_add(1, Relaxed);
    // COPIED resets at each diagnostics report and cannot identify a frame.
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let nr_epoch = crate::dlss::nr::epoch();
    let serial = if nr_epoch == 0 { 0 } else { SERIAL.fetch_add(1, Relaxed) + 1 };
    let inputs = Inputs {
        copies,
        render: d.render,
        vectors_size: if d.vectors_at_output { d.upscale } else { d.render },
        vectors_scale: d.vectors_scale,
        jitter: d.jitter,
        reset: d.reset,
        planes: d.planes,
        fov: d.fov,
        depth_inverted: d.depth_inverted,
        vectors_jittered: d.vectors_jittered,
        vectors_at_output: d.vectors_at_output,
        camera: CAMERA_SOURCE.get().and_then(|read| read()),
        consumed: crate::framewarp::snapshot_consumed(),
        serial,
        nr_epoch,
    };
    let warp = crate::framewarp::active().then(|| {
        let view = inputs.camera.as_ref().filter(|_| !inputs.reset).and_then(|c| View::of(c, &inputs));
        (view, inputs.consumed)
    });
    let cut = pending_input(title_list, Some(inputs));
    if let Some((view, consumed)) = warp {
        crate::framewarp::publish_view(view.filter(|_| !cut), consumed);
    }
}

/// Replace inputs from an earlier dispatch on this list. Clear the
/// submitted slot only if the list itself actually reaches submission.
pub(crate) fn missed_upscale(title_list: Option<This>) {
    if let Some(title_list) = title_list && wants_inputs() {
        pending_input(title_list, None);
    }
    if crate::framewarp::active() {
        crate::framewarp::publish_view(None, crate::framewarp::snapshot_consumed());
    }
}

fn pending_input(title_list: This, mut inputs: Option<Inputs>) -> bool {
    // (The list the submission will name: with calls written down, not the
    // title's, `crate::list::thin`.)
    let key = crate::list::submitted_as(title_list) as usize;
    if key == 0 {
        return true;
    }
    let mut pending = held(&PENDING);
    let prior = pending.iter_mut().find(|(k, _)| *k == key).map(|(_, item)| item);
    carry_reset(prior, &mut inputs, |i| &mut i.reset);
    let cut = inputs.as_ref().is_none_or(|i| i.reset);
    record_pending(&mut pending, key, inputs);
    PENDING_ANY.store(true, Relaxed);
    cut
}

fn discard_pending<T>(pending: &mut Vec<(usize, Option<T>)>, key: usize) {
    pending.retain(|(k, _)| *k != key);
}

/// A discarded recording never reaches submitted(). Its pointer can be
/// reused for a list with no upscale at all, including a recycled back list.
pub(crate) fn discard_recording(list: This) {
    if PENDING_ANY.load(Relaxed) {
        let mut pending = held(&PENDING);
        let before = pending.len();
        discard_pending(&mut pending, list as usize);
        if pending.len() < before {
            UNSUBMITTED.fetch_add(1, Relaxed);
        }
        PENDING_ANY.store(!pending.is_empty(), Relaxed);
    }
}

fn record_pending<T>(pending: &mut Vec<(usize, Option<T>)>, key: usize, inputs: Option<T>) {
    // One entry per live recording, removed at submit, list reset or drop.
    // The copy pool limits the GPU resources. Misses still need their list
    // identity, since other recordings can be submitted first or abandoned.
    discard_pending(pending, key);
    pending.push((key, inputs));
}

/// The title submits `lists`, in this order, on the thread that presents:
/// on the card's queue now, or held by their queue and run by the next
/// present at the latest (`crate::queue::release_held`).
pub(crate) fn submitted(lists: &[This]) {
    if !PENDING_ANY.load(Relaxed) {
        return;
    }
    let mut pending = held(&PENDING);
    submit_pending(&mut pending, lists, |mut inputs| {
        let mut submitted = held(&SUBMITTED);
        // A dispatch no present took: its reset still counts.
        carry_reset(submitted.as_mut(), &mut inputs, |i| &mut i.reset);
        *submitted = Some(inputs);
    });
    PENDING_ANY.store(!pending.is_empty(), Relaxed);
}

fn submit_pending<T>(pending: &mut Vec<(usize, Option<T>)>, lists: &[This], mut submit: impl FnMut(Option<T>)) {
    for &list in lists {
        if let Some(i) = pending.iter().position(|(k, _)| *k == list as usize) {
            submit(pending.remove(i).1);
        }
    }
}

/// HNH build (chantier 7, `LARP_HNH_FG_DEUX_ETAGES=1`, `on` or `true`; off
/// by default): with `LARP_HNH_DEUX_ETAGES=presentation` (or `1`), a present
/// with the layer's own frame generation (FSR's, its pictures shown by
/// [`pacer`]) is made on `larp-submit-ahead` behind the frame's submissions,
/// as a present without it already is (`crate::queue`'s `present_behind`),
/// instead of on the title's thread after a drain of everything sent ahead.
/// Streamline's (DLSS-G), Intel's swap chain and Frame Warp keep the title's
/// thread, as before.
///
/// What it changes besides: a present takes the inputs of the last
/// submission ([`take_submitted`]). With the present behind, the title's
/// thread may submit the next frame's lists before that present is made;
/// so the inputs a submission names are taken out of the pending ones on the
/// title's thread at its call ([`resolve_submitted`]: the title may record
/// its lists again at once), and become the last submitted on
/// `larp-submit-ahead`, in line with the presents ([`store_submitted`]).
/// Without the variable: VODKA's way, to the call.
pub(crate) fn fg_deux_etages() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_FG_DEUX_ETAGES")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"));
        if on {
            tracing::info!(
                "frame generation (HNH, LARP_HNH_FG_DEUX_ETAGES): with LARP_HNH_DEUX_ETAGES=presentation, a present \
                 with the layer's own generation (FSR) is made on larp-submit-ahead too, each submission's inputs \
                 reaching the presents in line"
            );
        }
        on
    })
}

/// HNH build (chantier 7, FG-7, `LARP_HNH_FG_SL_DEUX_ETAGES=1`, `on` or
/// `true`; off by default): Streamline is set up at the start wherever its
/// files are beside the executable, whatever is asked (`host`'s
/// `needs_streamline`), and P1 keeps every present on the title's thread
/// while it is (`crate::queue`'s `plain_present`): with Streamline in the
/// package, the two stages of `LARP_HNH_DEUX_ETAGES=presentation` would be
/// lost even with frame generation off. With the variable, a present while
/// DLSS-G is not in use ([`dlss_in_use`]) may be made behind as without
/// Streamline. Without it: P1's rule, to the call.
pub(crate) fn fg_sl_deux_etages() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_FG_SL_DEUX_ETAGES")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"));
        if on {
            tracing::info!(
                "frame generation (HNH, LARP_HNH_FG_SL_DEUX_ETAGES): with Streamline set up and DLSS-G not in use, a \
                 present may be made on larp-submit-ahead (LARP_HNH_DEUX_ETAGES=presentation)"
            );
        }
        on
    })
}

/// HNH build (FG-7): DLSS-G asked for, running, or still given to
/// Streamline (the last count given not 0: it goes off at the title's next
/// present, made on its thread).
pub(crate) fn dlss_in_use() -> bool {
    dlss_wanted() || SL_EACH.load(Relaxed) != 0 || running() == Some(Generator::Dlss)
}

/// `LARP_HNH_FG_DEUX_ETAGES`: the inputs a title submission names, in the
/// order of its lists ([`resolve_submitted`]).
pub(crate) struct Resolved(Vec<Option<Inputs>>);

/// `LARP_HNH_FG_DEUX_ETAGES`: [`submitted`]'s first half, on the title's
/// thread at its call: the pending inputs of `lists` taken out, in their
/// order; `None` where none of them named any.
pub(crate) fn resolve_submitted(lists: &[This]) -> Option<Resolved> {
    if !PENDING_ANY.load(Relaxed) {
        return None;
    }
    let mut pending = held(&PENDING);
    let taken = take_pending(&mut pending, lists);
    PENDING_ANY.store(!pending.is_empty(), Relaxed);
    (!taken.is_empty()).then_some(Resolved(taken))
}

/// `LARP_HNH_FG_DEUX_ETAGES`: [`submitted`]'s second half, on
/// `larp-submit-ahead` behind the submission's lists: what was taken
/// becomes the last submitted, as [`submitted`] makes it.
pub(crate) fn store_submitted(resolved: Resolved) {
    let mut submitted = held(&SUBMITTED);
    for inputs in resolved.0 {
        store_inputs(&mut *submitted, inputs, |i: &mut Inputs| &mut i.reset);
    }
}

/// The pending inputs of `lists`, taken out in their order ([`submit_pending`]).
fn take_pending<T>(pending: &mut Vec<(usize, Option<T>)>, lists: &[This]) -> Vec<Option<T>> {
    let mut taken = Vec::new();
    submit_pending(pending, lists, |inputs| taken.push(inputs));
    taken
}

/// One submission's inputs become the last submitted: what [`submitted`]
/// does with each (a dispatch no present took: its reset still counts).
fn store_inputs<T>(submitted: &mut Option<Option<T>>, mut inputs: Option<T>, reset: impl Fn(&mut T) -> &mut bool) {
    carry_reset(submitted.as_mut(), &mut inputs, reset);
    *submitted = Some(inputs);
}

/// What XeSS frame generation ([`crate::xefg`]) takes of the frame the title presents next.
pub(crate) struct XefgInputs {
    pub(crate) depth: ID3D12Resource,
    pub(crate) vectors: ID3D12Resource,
    pub(crate) vectors_size: [u32; 2],
    pub(crate) vectors_scale: [f32; 2],
    pub(crate) jitter: [f32; 2],
    pub(crate) reset: bool,
    pub(crate) depth_inverted: bool,
    pub(crate) vectors_jittered: bool,
    pub(crate) vectors_at_output: bool,
    pub(crate) camera: Option<([[f32; 4]; 4], [[f32; 4]; 4])>,
}

/// What neural rendering ([`crate::dlss::nr`]) reads of the frame the title
/// presents next.
pub(crate) struct NrInputs {
    pub(crate) depth: ID3D12Resource,
    pub(crate) vectors: ID3D12Resource,
    /// The part of the depth texture the frame uses.
    pub(crate) render: [u32; 2],
    /// The part of the motion vector texture the frame uses.
    pub(crate) vectors_size: [u32; 2],
    pub(crate) vectors_scale: [f32; 2],
    pub(crate) reset: bool,
    pub(crate) depth_inverted: bool,
    /// Which dispatch they are of ([`Inputs::serial`]).
    pub(crate) serial: u64,
    /// The share of the copies: kept until the list that names them has
    /// run, or the pool writes them again.
    pub(crate) hold: Box<dyn std::any::Any + Send>,
}

/// The inputs of the last frame submitted, for neural rendering, which
/// runs at the present before any generator or Frame Warp: left where they
/// are, for the generator or warp that takes them at the same present, and
/// taken where none will (so a reset no present took is not counted
/// twice). Our copies rest in [`INPUT_REST`] between lists.
pub(crate) fn peek_for_nr(epoch: u64) -> Option<NrInputs> {
    let taken_later = crate::xefg::presents()
        || wanted().1 != 0
        || generated_each() != 0
        || crate::framewarp::active();
    read_nr(&mut held(&SUBMITTED), taken_later, |i| {
        if i.nr_epoch != epoch {
            return None;
        }
        Some(NrInputs {
            depth: i.copies.depth.clone(),
            vectors: i.copies.vectors.clone(),
            render: i.render,
            vectors_size: i.vectors_size,
            vectors_scale: i.vectors_scale,
            reset: i.reset,
            depth_inverted: i.depth_inverted,
            serial: i.serial,
            hold: Box::new(i.copies.clone()),
        })
    })
}

// Preserve both the input and an explicit miss for a later consumer.
// In particular take_submitted must still notify Frame Warp on a miss.
fn read_nr<T, R>(submitted: &mut Option<Option<T>>, shared: bool, read: impl FnOnce(&T) -> Option<R>) -> Option<R> {
    let result = submitted.as_ref().and_then(Option::as_ref).and_then(read);
    if !shared {
        *submitted = None;
    }
    result
}

pub(crate) fn release_nr_inputs() {
    if !wants_inputs() && wanted().1 == 0 {
        forget_inputs();
        // Other references on recorded or submitted lists still own their
        // resources until the corresponding fences pass.
        held(&COPIES).clear();
    }
}

/// The inputs of the last frame submitted, taken. Our copies rest in [`INPUT_REST`] between lists.
pub(crate) fn take_for_xefg() -> Option<XefgInputs> {
    let i = take_submitted()?;
    let camera = i
        .camera
        .as_ref()
        .and_then(|c| View::of(c, &i))
        .map(|v| (single(&v.from_world), single(&v.to_clip)));
    Some(XefgInputs {
        depth: i.copies.depth.clone(),
        vectors: i.copies.vectors.clone(),
        vectors_size: i.vectors_size,
        vectors_scale: i.vectors_scale,
        jitter: i.jitter,
        reset: i.reset,
        depth_inverted: i.depth_inverted,
        vectors_jittered: i.vectors_jittered,
        vectors_at_output: i.vectors_at_output,
        camera,
    })
}

/// Takes the submitted upscaler depth + camera inputs for Reflex 2 Frame Warp
/// when frame generation is not consuming them.
pub(crate) fn take_for_framewarp() -> Option<crate::framewarp::WarpFrameInputs> {
    let i = take_submitted()?;
    let view = i.camera.as_ref().and_then(|c| View::of(c, &i))?;
    Some(crate::framewarp::WarpFrameInputs {
        depth: i.copies.depth.clone(),
        depth_size: i.render,
        depth_inverted: i.depth_inverted,
        reset: i.reset,
        view,
        consumed: i.consumed,
    })
}

/// Warped HUDless texture produced inside `streamline_frame` when Frame Warp is
/// active alongside DLSS FG / MFG-Unlocker, consumed immediately by `host::present`
/// so Streamline's `HUDLessColor` tag and the swapchain backbuffer stay identical.
static SL_WARPED: Mutex<Option<ID3D12Resource>> = Mutex::new(None);

pub(crate) fn take_streamline_warped() -> Option<ID3D12Resource> {
    held(&SL_WARPED).take()
}

/// The state our input copies rest in between lists.
pub(crate) const XEFG_INPUT_STATE: D3D12_RESOURCE_STATES = INPUT_REST;

type M4 = [[f64; 4]; 4];

fn mul(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

fn single(m: &M4) -> [[f32; 4]; 4] {
    m.map(|row| row.map(|v| v as f32))
}

/// A camera as the feature wants it. Vectors are rows and a matrix stands
/// to their right, as in the title: translation in the fourth row.
#[derive(Clone, Copy)]
pub(crate) struct View {
    /// Camera space to the world, and back.
    pub(crate) to_world: M4,
    pub(crate) from_world: M4,
    /// Camera space to clip space without jitter, and back.
    pub(crate) to_clip: M4,
    pub(crate) from_clip: M4,
    pub(crate) near: f32,
    pub(crate) far: f32,
    /// Radians.
    pub(crate) fov: f32,
    pub(crate) aspect: f32,
}

impl View {
    /// From the title's camera, if it is one: finite, its axes of length
    /// one and at right angles, and its projection the one the dispatch
    /// names.
    fn of(camera: &Camera, inputs: &Inputs) -> Option<View> {
        View::named(camera, inputs.planes, inputs.fov, inputs.depth_inverted)
    }

    /// HNH build : [`View::of`] sur les seules valeurs que le départ du jeu nomme (sans ses textures : les essais).
    fn named(camera: &Camera, planes: [f32; 2], named_fov: f32, depth_inverted: bool) -> Option<View> {
        let m = camera.matrix;
        let axis = |i: usize| [f64::from(m[i][0]), f64::from(m[i][1]), f64::from(m[i][2])];
        let (right, up, back, at) = (axis(0), axis(1), axis(2), axis(3));
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let all = [right, up, back, at];
        if !all.iter().flatten().all(|v| v.is_finite()) {
            return None;
        }
        let unit = |a: [f64; 3]| (dot(a, a) - 1.0).abs() < 0.02;
        let square = |a: [f64; 3], b: [f64; 3]| dot(a, b).abs() < 0.02;
        if !(unit(right) && unit(up) && unit(back) && square(right, up) && square(up, back) && square(back, right)) {
            return None;
        }
        // Whichever way round the record has them (the title swaps the
        // dispatch's two when its depth is inverted).
        let (near, far) = (f64::from(camera.near.min(camera.far)), f64::from(camera.near.max(camera.far)));
        let fov = f64::from(camera.fov_degrees).to_radians();
        let aspect = f64::from(camera.aspect);
        if !(near > 0.0 && far > near && far.is_finite() && fov > 0.01 && fov < 3.1 && aspect > 0.1 && aspect < 10.0) {
            return None;
        }
        // The dispatch's planes and field of view come from this record.
        let (least, most) = (f64::from(planes[0].min(planes[1])), f64::from(planes[0].max(planes[1])));
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-3 * a.abs().max(b.abs());
        if !(close(near, least) && close(far, most) && close(fov, f64::from(named_fov))) {
            return None;
        }
        let to_world = [
            [right[0], right[1], right[2], 0.0],
            [up[0], up[1], up[2], 0.0],
            [back[0], back[1], back[2], 0.0],
            [at[0], at[1], at[2], 1.0],
        ];
        // The inverse of a rotation and a translation.
        let from_world = [
            [right[0], up[0], back[0], 0.0],
            [right[1], up[1], back[1], 0.0],
            [right[2], up[2], back[2], 0.0],
            [-dot(at, right), -dot(at, up), -dot(at, back), 1.0],
        ];
        // The camera looks down its negative third axis; depth runs from 0
        // at the near plane to 1 at the far one, or the other way round.
        let (sx, sy) = (1.0 / ((fov / 2.0).tan() * aspect), 1.0 / (fov / 2.0).tan());
        let (a, b) = if depth_inverted {
            (near / (far - near), near * far / (far - near))
        } else {
            (far / (near - far), near * far / (near - far))
        };
        let to_clip = [[sx, 0.0, 0.0, 0.0], [0.0, sy, 0.0, 0.0], [0.0, 0.0, a, -1.0], [0.0, 0.0, b, 0.0]];
        let from_clip = [[1.0 / sx, 0.0, 0.0, 0.0], [0.0, 1.0 / sy, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0 / b], [0.0, 0.0, -1.0, a / b]];
        Some(View { to_world, from_world, to_clip, from_clip, near: near as f32, far: far as f32, fov: fov as f32, aspect: aspect as f32 })
    }

    /// This camera's clip space to `other`'s.
    pub(crate) fn clip_to_clip_of(&self, other: &View) -> M4 {
        mul(&mul(&mul(&self.from_clip, &self.to_world), &other.from_world), &other.to_clip)
    }

    // On a reset both transforms must use the current camera, even if a
    // previous present left a view behind (vaststudios #672, e52c97c1).
    fn set_history(&self, constants: &mut crate::streamline::Constants, earlier: Option<&View>, reset: bool) -> bool {
        let previous = earlier.filter(|_| !reset);
        let before = previous.unwrap_or(self);
        constants.clip_to_prev_clip = single(&self.clip_to_clip_of(before));
        constants.prev_clip_to_clip = single(&before.clip_to_clip_of(self));
        constants.reset = u8::from(previous.is_none());
        previous.is_none()
    }

    /// The camera in the world: its right, up and forward axes and its
    /// position.
    fn axes(&self) -> [[f32; 3]; 4] {
        let row = |i: usize, sign: f64| [0, 1, 2].map(|j| (self.to_world[i][j] * sign) as f32);
        [row(0, 1.0), row(1, 1.0), row(2, -1.0), row(3, 1.0)]
    }
}

/// HNH build : ce que le départ du jeu dit de son image, pour [`constants_of`].
#[derive(Clone, Copy)]
struct Said {
    jitter: [f32; 2],
    vectors_scale: [f32; 2],
    vectors_size: [u32; 2],
    depth_inverted: bool,
    vectors_jittered: bool,
}

/// Streamline's constants for a frame seen by `view` after `earlier`, and whether the history starts anew.
/// (HNH build : des valeurs seules, sans carte ni Streamline, pour que les essais les suivent de bout en bout.)
fn constants_of(view: &View, earlier: Option<&View>, reset: bool, said: &Said) -> (crate::streamline::Constants, bool) {
    let [right, up, forward, position] = view.axes();
    let scale = |v: f32| if v == 0.0 { 1.0 } else { v };
    let mut constants = crate::streamline::Constants::default();
    constants.view_to_clip = single(&view.to_clip);
    constants.clip_to_view = single(&view.from_clip);
    let reset = view.set_history(&mut constants, earlier, reset);
    constants.jitter = said.jitter;
    // Streamline wants the vectors normalised (a screen's width is 1): the
    // upscaler's scale (to pixels of the vectors' texture) over that size,
    // as Darner gives it.
    constants.mvec_scale = [
        scale(said.vectors_scale[0]) / said.vectors_size[0].max(1) as f32,
        scale(said.vectors_scale[1]) / said.vectors_size[1].max(1) as f32,
    ];
    constants.position = position;
    constants.up = up;
    constants.right = right;
    constants.forward = forward;
    constants.near = view.near;
    constants.far = view.far;
    constants.fov = view.fov;
    constants.aspect = view.aspect;
    constants.depth_inverted = u8::from(said.depth_inverted);
    constants.camera_motion_included = 1;
    constants.motion_vectors_3d = 0;
    constants.motion_vectors_jittered = u8::from(said.vectors_jittered);
    (constants, reset)
}

/// HNH build (`LARP_HNH_FG_SEPARATION=<nombre>`, de 0,1 à 1000 ; absent ou autre chose = 40, la valeur de NVIDIA, au bit
/// près) : l'écart de profondeur à partir duquel DLSS-G tient deux surfaces voisines à l'écran pour deux objets. Streamline le
/// compte en 1 / profondeur quand elle est inversée, soit en longueurs de plan proche : celui du jeu va de 0,05 à 0,08 m, 40
/// font donc 2,0 à 3,2 m, et la route qu'on voit juste sous un pare-chocs est plus près que cela. UN ESSAI, pas une cause
/// prouvée. Un seul nombre pour toute la partie : rien ne dit si le modèle le relit à chaque image.
fn separation() -> Option<f32> {
    static ASKED: OnceLock<Option<f32>> = OnceLock::new();
    *ASKED.get_or_init(|| read_separation(std::env::var("LARP_HNH_FG_SEPARATION").ok().as_deref()))
}

fn read_separation(value: Option<&str>) -> Option<f32> {
    let value = value?.trim().replace(',', ".").parse::<f32>().ok()?;
    (0.1..=1000.0).contains(&value).then_some(value)
}

/// A list of ours and its allocator, and our fence's value behind its
/// last run.
struct OwnList {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    sent: u64,
}

/// The pictures of ours a frame goes through: the title's own, kept until
/// it is shown, and the generated ones; and our copies of the planes the
/// title lays over its picture, each with the format it is read in.
struct Pictures {
    kept: ID3D12Resource,
    generated: Vec<ID3D12Resource>,
    over: Vec<(ID3D12Resource, DXGI_FORMAT)>,
    made_for: (u32, u32, i32),
    /// Width, height and format of each of the title's planes over it.
    over_for: Vec<(u64, u32, i32)>,
}

/// What FSR's context is made for: one is made again when any of it
/// changes.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Made {
    /// The pictures' width, height and format.
    picture: (u32, u32, i32),
    render: [u32; 2],
    /// FSR's creation flags ([`crate::fsrfg::flags`]).
    flags: u32,
}

/// FSR's context, AMD's runtime's, and what it was made for.
struct Feature {
    context: crate::fsrfg::Context,
    made_for: Made,
}

/// One of our pictures to show.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Generated(usize),
    Kept,
}

#[derive(Clone)]
enum Output {
    Dxgi(IDXGISwapChain3),
    Vulkan(crate::host::FsrOutput),
}

/// Everything the presenting side has, under one lock: the thread that
/// presents the title's frames and [`pacer`] take turns.
struct Presenting {
    output: Output,
    pair: c22_vk::Pair,
    /// The size and format of the swap chain's buffers.
    window: ([u32; 2], DXGI_FORMAT),
    fence: ID3D12Fence,
    /// The value last signalled behind a list of ours.
    sent: u64,
    lists: Vec<OwnList>,
    pictures: Option<Arc<Pictures>>,
    feature: Option<Arc<Feature>>,
    /// What a feature that could not be made was asked for: not asked again.
    refused: Option<Made>,
    warp_field: Option<crate::framewarp::field::Field>,
    field_refused: bool,
    /// Things lists of ours name, each until our fence passes its value.
    retiring: Vec<(u64, Box<dyn std::any::Any + Send>)>,
    /// The pictures still to show of the title's last frame, with their times.
    waiting: VecDeque<(Instant, Shown)>,
    /// The title's last present, and the time between its presents.
    last: Option<Instant>,
    interval: Duration,
    /// The last frame's camera, if the frame before this one was generated to.
    earlier: Option<View>,
    /// The next evaluation starts anew: the frame before it was not given
    /// to the feature.
    anew: bool,
    /// The time between the title's last two presents.
    step: Duration,
    failures: u32,
}

// SAFETY: host objects that are free-threaded (a swap chain, a fence, lists
// used by whoever holds the lock) and plain values.
unsafe impl Send for Presenting {}

static PRESENTING: Mutex<Option<Presenting>> = Mutex::new(None);

/// Told when [`Presenting::waiting`] gains a picture.
static WAITING: Condvar = Condvar::new();

impl Presenting {
    fn new(host: &Host, output: Output, window: ([u32; 2], DXGI_FORMAT)) -> Option<Presenting> {
        // SAFETY: plain object creation.
        let fence = unsafe { host.device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) }.ok()?;
        Some(Presenting {
            output,
            pair: c22_vk::Pair::default(),
            window,
            fence,
            sent: 0,
            lists: Vec::new(),
            pictures: None,
            feature: None,
            refused: None,
            warp_field: None,
            field_refused: false,
            retiring: Vec::new(),
            waiting: VecDeque::new(),
            last: None,
            interval: Duration::from_micros(33_333),
            earlier: None,
            anew: true,
            step: Duration::from_micros(33_333),
            failures: 0,
        })
    }

    fn reap(&mut self) -> u64 {
        // SAFETY: our fence.
        let finished = unsafe { self.fence.GetCompletedValue() };
        self.retiring.retain(|(value, _)| *value > finished);
        finished
    }

    /// Records with `record` into a list of ours whose last run has
    /// finished (a new one if none has), runs it on the graphics queue and
    /// signals our fence behind it. False if there was no list or it did
    /// not run.
    fn run(&mut self, host: &Host, record: impl FnOnce(&ID3D12GraphicsCommandList)) -> bool {
        let finished = self.reap();
        let index = match self.lists.iter().position(|l| l.sent <= finished) {
            Some(i) => i,
            None => {
                // SAFETY: plain object creation.
                let made = unsafe {
                    (|| -> windows::core::Result<OwnList> {
                        let allocator: ID3D12CommandAllocator = host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                        let list: ID3D12GraphicsCommandList =
                            host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
                        list.Close()?;
                        Ok(OwnList { allocator, list, sent: 0 })
                    })()
                };
                match made {
                    Ok(list) => {
                        self.lists.push(list);
                        self.lists.len() - 1
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "frame generation: no host list");
                        return false;
                    }
                }
            }
        };
        let own = &mut self.lists[index];
        // HNH ([`crate::hnh_generation::confiee`]) : si `record` panique, la liste reste ouverte et n'est plus jamais reprise.
        let sent = std::mem::replace(&mut own.sent, u64::MAX);
        // SAFETY: the list's last run has finished and `record` records into an open list.
        let recorded = unsafe {
            (|| -> windows::core::Result<()> {
                own.allocator.Reset()?;
                own.list.Reset(&own.allocator, None)?;
                record(&own.list);
                own.list.Close()
            })()
        };
        own.sent = sent;
        if let Err(error) = recorded {
            tracing::warn!(%error, "frame generation: a list of ours did not record");
            return false;
        }
        // The queue may have accepted the list before signaling failed.
        // Its resources cannot be reclaimed without a completion fence.
        if let Err(error) = host.run_own(&own.list, &self.fence, self.sent + 1) {
            crate::host::fail(format_args!("frame generation: a submitted list could not be tracked ({error})"));
        }
        self.sent += 1;
        own.sent = self.sent;
        true
    }

    /// Keeps `thing` until the list of ours run last has finished.
    fn retire(&mut self, thing: Box<dyn std::any::Any + Send>) {
        self.retiring.push((self.sent, thing));
    }

    /// Shows one of our pictures: put into the swap chain's buffer on a
    /// list of ours, with the planes over it, then presented.
    fn show(&mut self, host: &Host, shown: Shown) -> bool {
        let vk = matches!(self.output, Output::Vulkan(_));
        let ok = self.show_one(host, shown);
        if vk {
            // show_one has already released the native lease. Update counters
            // and the per-owner pending pair while still under PRESENTING.
            let generated = matches!(shown, Shown::Generated(_));
            let complete = self.pair.record(generated, ok);
            if !ok {
                self.anew = true;
                self.earlier = None;
                c22_counts("rejected", c22_vk::rejected());
            } else {
                PRESENTED.fetch_add(1, Relaxed);
                crate::overlay::perf::presented();
                if generated {
                    c22_vk::INTERPOLATED.fetch_add(1, Relaxed);
                } else {
                    c22_vk::KEPT.fetch_add(1, Relaxed);
                }
                if complete {
                    GPT_EXTRA.fetch_add(1, Relaxed);
                    c22_counts("pair", c22_vk::complete());
                }
            }
        }
        ok
    }

    fn show_one(&mut self, host: &Host, shown: Shown) -> bool {
        let Some(pictures) = self.pictures.clone() else { return false };
        let source = match shown {
            Shown::Kept => &pictures.kept,
            Shown::Generated(i) => &pictures.generated[i],
        };
        // Acquire while holding PRESENTING. Never re-enter Host::presenter
        // or PRESENTING from within this lease. The pacer uses the same path.
        let endpoint = match &self.output {
            Output::Vulkan(v) => Some(v.clone()),
            Output::Dxgi(_) => None,
        };
        let mut frame = endpoint.as_ref().and_then(|v| v.begin());
        let back = match &self.output {
            Output::Vulkan(_) => {
                let Some(f) = frame.as_ref() else { return false };
                f.back().clone()
            }
            Output::Dxgi(chain) => {
                // SAFETY: our swap chain.
                let Ok(back) = (unsafe {
                    chain.GetBuffer::<ID3D12Resource>(chain.GetCurrentBackBufferIndex())
                }) else { return false };
                back
            }
        };
        let mut composed = true;
        let (size, format) = self.window;
        // Copied where it has the window's size, drawn stretched where not.
        let whole = [pictures.made_for.0, pictures.made_for.1] == size;
        // The layer's panel over the picture, if one shows: its buffer.
        let mut panel = None;
        let ran = self.run(host, |list| {
            let mut state = D3D12_RESOURCE_STATE_PRESENT;
            let to = |state: &mut D3D12_RESOURCE_STATES, next: D3D12_RESOURCE_STATES| {
                if *state != next {
                    // SAFETY: an open list of ours and the swap chain's
                    // current buffer, in the state the list left it in.
                    unsafe { list.ResourceBarrier(&[transition(&back, *state, next)]) };
                    *state = next;
                }
            };
            // SAFETY: an open list of ours, the swap chain's current buffer
            // and textures of ours in their states of rest.
            unsafe {
                if whole {
                    to(&mut state, D3D12_RESOURCE_STATE_COPY_DEST);
                    list.CopyResource(&back, source);
                }
                if !whole || !pictures.over.is_empty() {
                    to(&mut state, D3D12_RESOURCE_STATE_RENDER_TARGET);
                    if !whole {
                        let viewed = DXGI_FORMAT(pictures.made_for.2);
                        composed = if frame.is_some() {
                            crate::planes::record_scaled(host, list, &back, size, format, source, viewed,
                                [pictures.made_for.0, pictures.made_for.1], false)
                        } else {
                            crate::planes::record(host, list, &back, size, format, source, viewed, false)
                        };
                    }
                    for (plane, viewed) in &pictures.over {
                        composed &= crate::planes::record(host, list, &back, size, format, plane, *viewed, true);
                    }
                }
                if crate::overlay::shown() {
                    to(&mut state, D3D12_RESOURCE_STATE_COPY_DEST);
                    panel = crate::overlay::record(host, list, &back, format, size[0], size[1]);
                }
                to(&mut state, D3D12_RESOURCE_STATE_PRESENT);
                if let Some(v) = frame.as_mut() {
                    v.record(list);
                }
            }
        });
        if let Some(panel) = panel {
            // Until that list has run (or at once, if it did not).
            self.retire(Box::new(panel));
        }
        if let Some(v) = frame {
            // Failed recording, submission, or composition revokes the
            // acquisition through Drop. Never show an incomplete image.
            return ran && composed && v.show();
        }
        if ran {
            self.present(shown);
        }
        ran
    }

    fn present(&self, shown: Shown) {
        let Output::Dxgi(chain) = &self.output else { return };
        let _zone = larp_tracy::zone!("frame generation: swap chain Present");
        let (sync_interval, flags) = crate::host::present_params();
        // SAFETY: our swap chain, whose current buffer a list on the queue writes.
        let result = unsafe { chain.Present(sync_interval, flags) };
        if result.0 == 0 && matches!(shown, Shown::Generated(_)) {
            GPT_EXTRA.fetch_add(1, Relaxed);
        }
        crate::host::presented(result);
        PRESENTED.fetch_add(1, Relaxed);
    }

    /// The title's next frame is here: of what still waits, the generated
    /// pictures are let go and the title's own picture is shown now.
    fn catch_up(&mut self, host: &Host) {
        while let Some((_, shown)) = self.waiting.pop_front() {
            match shown {
                Shown::Generated(_) => {
                    DROPPED.fetch_add(1, Relaxed);
                }
                Shown::Kept => {
                    LATE.fetch_add(1, Relaxed);
                    self.show(host, Shown::Kept);
                }
            }
        }
    }

    /// Waits until every list of ours has run (bounded: a removed device
    /// never signals).
    fn wait(&self) {
        let until = Instant::now() + Duration::from_secs(2);
        // SAFETY: our fence.
        while unsafe { self.fence.GetCompletedValue() } < self.sent && Instant::now() < until {
            std::thread::sleep(Duration::from_micros(200));
        }
    }

    /// Our pictures for a frame of this size and format, with `count`
    /// generated ones, and our copies for the planes `over` it.
    fn pictures_for(&mut self, size: [u32; 2], format: DXGI_FORMAT, count: usize, over: &[Over]) -> Option<Arc<Pictures>> {
        let key = (size[0], size[1], format.0);
        let (over_descs, over_for): (Vec<_>, Vec<_>) = over.iter().map(|plane| describe(&plane.0.texture)).unzip();
        if let Some(p) =
            self.pictures.as_ref().filter(|p| p.made_for == key && p.generated.len() == count && p.over_for == over_for)
        {
            return Some(p.clone());
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size[0]),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let kept = texture(&desc, PICTURE_REST)?;
        let generated = (0..count).map(|_| texture(&desc, PICTURE_REST)).collect::<Option<Vec<_>>>()?;
        // As the title's, less what only its own use needs: a copy is
        // written by copies and read by the draw.
        let over = over_descs
            .into_iter()
            .zip(over)
            .map(|(mut desc, plane)| {
                desc.Alignment = 0;
                desc.Flags = D3D12_RESOURCE_FLAG_NONE;
                Some((texture(&desc, OVER_REST)?, plane.1))
            })
            .collect::<Option<Vec<_>>>()?;
        let made = Arc::new(Pictures { kept, generated, over, made_for: key, over_for });
        if let Some(old) = self.pictures.replace(made.clone()) {
            self.retire(Box::new(old));
        }
        Some(made)
    }
}

/// Makes FSR's context for `made`.
fn make_feature(made: Made) -> Option<Feature> {
    let _zone = larp_tracy::zone!("frame generation: make the feature");
    let (picture, render) = (made.picture, made.render);
    // (What the context takes of the card is in no pool of the account:
    // the system's figures around its making say it.)
    let memory = |when| {
        if let Some(host) = crate::host::host() {
            host.log_video_memory(when);
        }
    };
    memory("right before the frame generation feature is made");
    let context = crate::fsrfg::Context::make([picture.0, picture.1], DXGI_FORMAT(picture.2), render, made.flags);
    memory("right after the frame generation feature is made");
    let context = match context {
        Ok(context) => context,
        Err(why) => {
            tracing::error!(
                picture = format_args!("{}x{} format {}", picture.0, picture.1, picture.2),
                render = format_args!("{}x{}", render[0], render[1]),
                flags = format_args!("{:#x}", made.flags),
                "FSR frame generation: {why}; the title's frames are presented as they are"
            );
            return None;
        }
    };
    FEATURES.fetch_add(1, Relaxed);
    *held(&FSR_RUNS) = Some(context.provider.clone());
    tracing::info!(
        picture = format_args!("{}x{} format {}", picture.0, picture.1, picture.2),
        render = format_args!("{}x{}", render[0], render[1]),
        flags = format_args!("{:#x}", made.flags),
        version = %context.provider,
        card_memory_mb = context.memory / (1 << 20),
        "FSR frame generation: context made"
    );
    Some(Feature { context, made_for: made })
}

/// A plane the title lays over its picture (a title texture's host copy)
/// and the format it is read in.
pub(crate) type Over<'a> = (&'a crate::resource::HostTexture, DXGI_FORMAT);

/// HNH : les images que notre liste lit, celle du jeu et ses plans, tenues jusqu'à ce qu'elle ait fini, comme le font déjà
/// `crate::hnh_couleurs` et `crate::dlss::nr`. Notre liste n'est pas un vol ([`Host::run_own`]) : si le jeu rend une image quand
/// ses propres envois sont finis, `crate::host::retire` la détruit tout de suite, alors que notre liste, derrière eux sur la même
/// file, peut encore la lire ; la carte s'arrête sur une adresse qui n'existe plus.
fn tenues(shown: &crate::resource::HostTexture, over: &[Over]) -> Vec<crate::hnh_couleurs::Lue> {
    let images = std::iter::once(shown).chain(over.iter().map(|plan| plan.0));
    images.map(|image| crate::hnh_couleurs::Lue(Some(image.texture.clone()))).collect()
}

#[cfg(test)]
mod hnh_tenues_essais;

/// `generator` goes off at the title's next present ([`switch`]) and stays
/// off: what failed would fail again.
fn give_up(generator: Generator, why: std::fmt::Arguments) {
    if GAVE_UP[generator.index()].set(why.to_string()).is_ok() {
        let after = if ASKED_GENERATOR.load(Relaxed) == 0 && !c22_vk::enabled() {
            "the other generator takes over where it can"
        } else {
            "the title's frames are presented as they are"
        };
        tracing::error!("{} frame generation is off for the rest of the run: {why}; {after}", generator.name());
    }
}

/// Inputs gathered so far are let go: no present takes them.
fn forget_inputs() {
    // Changing generators must not discard queued NR or shared warp guides.
    if crate::dlss::nr::epoch() != 0 {
        return;
    }
    {
        let mut pending = held(&PENDING);
        pending.clear();
        PENDING_ANY.store(false, Relaxed);
        *held(&SUBMITTED) = None;
    }
    held(&COPIES).retain(|copies| Arc::strong_count(copies) > 1);
}

/// Releases stopped FSR state only after its last submitted list finishes.
fn drop_finished(presenting: &mut Option<Presenting>) {
    if presenting.as_mut().is_some_and(|p| p.reap() >= p.sent) {
        *presenting = None;
    }
}

/// Takes up `wanted`, the generator and count asked for, at this present
/// of the title's where they are not the ones in use (the module's comment
/// says what each change does); the count in use after.
fn switch(
    presenting: &mut Option<Presenting>,
    host: &Host,
    output: &Output,
    window: ([u32; 2], DXGI_FORMAT),
    (generator, wanted): (Generator, u32),
) -> u32 {
    let current = generated_each();
    if wanted == current && (wanted == 0 || running() == Some(generator)) {
        return current;
    }
    if wanted == 0 {
        if let Some(p) = presenting.as_mut() {
            // Show the last frame's own picture before the caller presents this one.
            p.catch_up(host);
        }
        drop_finished(presenting);
        forget_inputs();
        GENERATED_EACH.store(0, Relaxed);
        RUNNING.store(0, Relaxed);
        tracing::info!("frame generation: off; the title's frames are presented as they are");
        return 0;
    }
    match presenting {
        Some(p) => {
            p.anew = true;
            p.earlier = None;
            p.failures = 0;
        }
        None => {
            // Of frames before it was on, and maybe of one long before.
            forget_inputs();
            let Some(made) = Presenting::new(host, output.clone(), window) else {
                give_up(generator, format_args!("no fence"));
                return 0;
            };
            *presenting = Some(made);
            static PACER: Once = Once::new();
            static STARTED: AtomicBool = AtomicBool::new(false);
            PACER.call_once(|| {
                let ok = std::thread::Builder::new().name("larp-frame-pacer".into()).spawn(pacer).is_ok();
                STARTED.store(ok, Relaxed);
            });
            if matches!(output, Output::Vulkan(_)) && !STARTED.load(Relaxed) {
                give_up(generator, format_args!("Vulkan FSR pacing thread unavailable"));
                *presenting = None;
                return 0;
            }
        }
    }
    GENERATED_EACH.store(wanted, Relaxed);
    RUNNING.store(generator.index() as u32 + 1, Relaxed);
    tracing::info!(
        generated_each = wanted,
        "{} frame generation: on, {wanted} generated to each frame of the title ({}x)",
        generator.name(),
        wanted + 1
    );
    wanted
}

/// The title presents `shown` (a title texture's host copy of `size`)
/// with the planes `over` it, in a window of `window`; `format` is the
/// swap chain's, which fits `shown`. True: its picture is shown by us,
/// after the frames generated before it. False: the caller presents it as
/// it always did (`plain`: it has to, the frame is read back at once), and
/// nothing of ours waits to be shown.
pub(crate) fn present(
    host: &Host,
    swap_chain: &IDXGISwapChain3,
    shown: &crate::resource::HostTexture,
    over: &[Over],
    size: [u32; 2],
    window: [u32; 2],
    format: DXGI_FORMAT,
    plain: bool,
) -> bool {
    if crate::xefg::presents() {
        // Intel's swap chain generates (`crate::xefg`): one generator at a time.
        return false;
    }
    // The title queued a plain frame. A later F10 request belongs to the
    // next frame, which drains this worker before changing the generator.
    // Never call a generator's configuration API on this worker.
    // HNH: one exception, the pause of a frame handed over by `crate::hnh_generation`; switching it
    // on again goes back to the title's thread.
    let target = wanted();
    let trial = crate::cadence_gpt::trial();
    if (trial || (fg_sl_deux_etages() && asks_dlss(target))) && crate::submitahead::on_worker()
        && crate::streamline::active() && idle() && generated_each() == 0
    {
        if let Some(side) = held(&SL_SIDE).as_mut() {
            side.reap();
        }
        drop_finished(&mut held(&PRESENTING));
        if trial {
            crate::cadence_gpt::deferred();
        }
        return false;
    }
    // DLSS: Streamline generates, presents and paces.
    if target.0 == Generator::Dlss {
        {
            // The layer's own generation (FSR's) goes off first.
            let mut presenting = held(&PRESENTING);
            if running() == Some(Generator::Fsr) {
                switch(&mut presenting, host, &Output::Dxgi(swap_chain.clone()), (window, format), (Generator::Fsr, 0));
            } else {
                drop_finished(&mut presenting);
            }
        }
        return streamline_frame(host, swap_chain, shown, over, size, window, format, plain, target.1);
    }
    let mut consumed_failure = false;
    present_fsr(host, || Output::Dxgi(swap_chain.clone()), shown, over, size, window,
        format, plain, target, &mut consumed_failure)
}

/// None: presentation was already attempted and failed; do not retry an
/// acquire on this source. Some(false): the host should show the original.
/// Some(true): an interpolated image was accepted, its source is scheduled.
#[allow(clippy::too_many_arguments)]
pub(crate) fn present_vulkan(
    host: &Host,
    output: crate::host::FsrOutput,
    shown: &crate::resource::HostTexture,
    over: &[Over],
    size: [u32; 2],
    window: [u32; 2],
    format: DXGI_FORMAT,
    plain: bool,
) -> Option<bool> {
    if c23::update() { return Some(false); }
    if !c22_vk::enabled() || crate::xefg::presents() || crate::xefg::on()
        || crate::framewarp::active() || SL_EACH.load(Relaxed) != 0
    {
        return Some(false);
    }
    // A queued plain frame must never activate FSR on the submission
    // worker due to a request arriving after it was queued.
    if crate::submitahead::on_worker() && idle() && generated_each() == 0 {
        return Some(false);
    }
    let requested = vulkan_fsr_compatible() && asked() == 1;
    let count = u32::from(requested && wanted() == (Generator::Fsr, 1));
    let mut consumed_failure = false;
    let took = present_fsr(host, || Output::Vulkan(output), shown, over, size, window,
        format, plain, (Generator::Fsr, count), &mut consumed_failure);
    if consumed_failure {
        return None;
    }
    if requested && !took {
        c22_counts("source", c22_vk::fallback());
    }
    Some(took)
}

// Both presenters share the same FSR dispatch, source copies, camera
// validation, list fences and pacing thread. Acquire no output when idle.
#[allow(clippy::too_many_arguments)]
fn present_fsr(
    host: &Host,
    endpoint: impl FnOnce() -> Output,
    shown: &crate::resource::HostTexture,
    over: &[Over],
    size: [u32; 2],
    window: [u32; 2],
    format: DXGI_FORMAT,
    plain: bool,
    target: (Generator, u32),
    consumed_failure: &mut bool,
) -> bool {
    // FSR, shown by the layer; Streamline's goes off first.
    if SL_EACH.load(Relaxed) != 0 {
        streamline_off();
    } else if crate::streamline::active() && let Some(side) = held(&SL_SIDE).as_mut() {
        side.reap();
    }
    let mut presenting = held(&PRESENTING);
    if target.1 == 0 && generated_each() == 0 {
        drop_finished(&mut presenting);
        return false;
    }
    let _zone = larp_tracy::zone!("frame generation: present");
    let output = endpoint();
    let vk = matches!(output, Output::Vulkan(_));
    let each = switch(&mut presenting, host, &output, (window, format), target);
    if each == 0 {
        return false;
    }
    let generator = target.0;
    if crate::framewarp::active() {
        // FSR FG takes no distortion field, and this path records no warp.
        crate::framewarp::note(crate::framewarp::WarpState::BlockedByFg);
    }
    let Some(p) = presenting.as_mut() else { return false };
    if std::mem::discriminant(&output) != std::mem::discriminant(&p.output) {
        DROPPED.fetch_add(p.waiting.len() as u64, Relaxed);
        p.waiting.clear();
        p.anew = true;
        p.earlier = None;
        p.refused = None;
        c22_vk::reset(&mut p.pair);
    }
    p.output = output;
    // What still waits is shown in the window as it was when it was made.
    p.catch_up(host);
    // Even a present with no captured inputs must free finished slots.
    p.reap();
    p.window = (window, format);
    TITLE_FRAMES.fetch_add(1, Relaxed);
    let now = Instant::now();
    let pc43=larp_core::pc43::enabled(larp_core::pc43::SUBMIT);
    if let Some(last) = p.last.replace(now) {
        p.step = now.duration_since(last);
        // Half the last step and half the one before: one long frame does
        // not double the next frame's steps.
        let step = p.step.clamp(Duration::from_millis(4), Duration::from_millis(100));
        // A loading pause is not a sample of the new animation cadence.
        // Keep the previous estimate until the next real frame arrives.
        if !(pc43 && generator==Generator::Fsr && p.step>Duration::from_millis(100)) {
            p.interval = (p.interval + step) / 2;
        }
    }
    let inputs = take_submitted();
    // Why this frame is presented as it is, if it is.
    let aside = |p: &mut Presenting, counter: &AtomicU64| {
        counter.fetch_add(1, Relaxed);
        p.anew = true;
        p.earlier = None;
        false
    };
    if plain {
        return aside(p, &STEPPED_ASIDE);
    }
    let Some(inputs) = inputs else { return aside(p, &NO_INPUTS) };
    let Some(view) = inputs.camera.as_ref().and_then(|camera| View::of(camera, &inputs)) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::warn!(
                camera = ?inputs.camera,
                planes = ?inputs.planes,
                fov = inputs.fov,
                "frame generation: the title's viewport record is not the camera of its upscaler dispatch (no \
                 record, axes not of length one and at right angles, or other planes or field of view); such frames \
                 are presented as they are (said once; counted)"
            );
        }
        return aside(p, &NO_CAMERA);
    };
    {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::debug!(
                camera = ?inputs.camera,
                render = format_args!("{}x{}", inputs.render[0], inputs.render[1]),
                motion_vectors = format_args!("{}x{} scale {} {}", inputs.vectors_size[0], inputs.vectors_size[1], inputs.vectors_scale[0], inputs.vectors_scale[1]),
                jitter = format_args!("{} {}", inputs.jitter[0], inputs.jitter[1]),
                depth_inverted = inputs.depth_inverted,
                picture = format_args!("{}x{} format {}", size[0], size[1], format.0),
                window = format_args!("{}x{}", window[0], window[1]),
                planes_over = over.len(),
                "frame generation: the first frame with inputs"
            );
        }
    }
    let failed = &FAILED[generator.index()];
    let picture = (size[0], size[1], format.0);
    let wanted = Made {
        picture,
        render: inputs.render,
        flags: crate::fsrfg::flags(inputs.depth_inverted, inputs.vectors_jittered, inputs.vectors_at_output, format),
    };
    if p.refused == Some(wanted) {
        return aside(p, failed);
    }
    let Some(pictures) = p.pictures_for(size, format, each as usize, over) else {
        give_up(generator, format_args!("no textures for the generated frames"));
        return aside(p, failed);
    };
    let mut feature = p.feature.clone().filter(|f| f.made_for == wanted);
    let reset = p.anew || inputs.reset || p.earlier.is_none()
        || (pc43 && generator==Generator::Fsr && p.step>Duration::from_millis(100))
        || (vk && (feature.is_none() || p.step > Duration::from_millis(100)));
    let mut made = None;
    // Why the generation failed, if it did.
    let mut failure: Option<String> = None;
    // The FSR dispatch is manual (NO_SWAPCHAIN_CONTEXT_NOTIFY).
    // No implicit DXGI presentation or dummy swapchain is created.
    let swap_chain = match &p.output {
        Output::Dxgi(chain) => chain.as_raw(),
        Output::Vulkan(_) => std::ptr::null_mut(),
    };
    let frame_ms = if pc43 && generator==Generator::Fsr && p.step>Duration::from_millis(100) {
        p.interval.clamp(Duration::from_millis(4),Duration::from_millis(100))
    }else{p.step}.as_secs_f32() * 1000.0;
    let ran = p.run(host, |list| {
        if feature.is_none() {
            made = Some(make_feature(wanted).map(Arc::new));
            feature = made.clone().flatten();
        }
        // SAFETY: an open list of ours; the title's textures, read where
        // the layouts they have hold a copy's read or bracketed to where
        // one does (`crate::barriers::bracket`); our pictures and copies in
        // their states of rest, which they are left in.
        unsafe {
            let (mut read, mut unread) = crate::barriers::bracket(shown, crate::barriers::ACCESS_COPY_SOURCE);
            for plane in over {
                let (there, from) = crate::barriers::bracket(plane.0, crate::barriers::ACCESS_COPY_SOURCE);
                read.extend(there);
                unread.extend(from);
            }
            crate::barriers::record_textures(list, &read);
            list.ResourceBarrier(&[transition(&pictures.kept, PICTURE_REST, D3D12_RESOURCE_STATE_COPY_DEST)]);
            list.CopyResource(&pictures.kept, &shown.texture);
            for ((ours, _), plane) in pictures.over.iter().zip(over) {
                list.ResourceBarrier(&[transition(ours, OVER_REST, D3D12_RESOURCE_STATE_COPY_DEST)]);
                list.CopyResource(ours, &plane.0.texture);
                list.ResourceBarrier(&[transition(ours, D3D12_RESOURCE_STATE_COPY_DEST, OVER_REST)]);
            }
            crate::barriers::record_textures(list, &unread);
            list.ResourceBarrier(&[transition(
                &pictures.kept,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            )]);
            if let Some(feature) = &feature {
                let to_write: Vec<_> = pictures
                    .generated
                    .iter()
                    .map(|g| transition(g, PICTURE_REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS))
                    .collect();
                list.ResourceBarrier(&to_write);
                let [right, up, forward, position] = view.axes();
                let frame = crate::fsrfg::Frame {
                    swap_chain,
                    depth: &inputs.copies.depth,
                    vectors: &inputs.copies.vectors,
                    picture: &pictures.kept,
                    output: &pictures.generated[0],
                    size,
                    format,
                    render: inputs.render,
                    jitter: inputs.jitter,
                    vectors_scale: inputs.vectors_scale,
                    planes: inputs.planes,
                    fov: inputs.fov,
                    frame_ms,
                    reset,
                    position,
                    up,
                    right,
                    forward,
                };
                failure = feature.context.generate(list, &frame).err();
                let to_show: Vec<_> = pictures
                    .generated
                    .iter()
                    .map(|g| transition(g, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, PICTURE_REST))
                    .collect();
                list.ResourceBarrier(&to_show);
            }
            list.ResourceBarrier(&[transition(&pictures.kept, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, PICTURE_REST)]);
        }
    });
    // What the list names, until it has run.
    p.retire(Box::new((pictures.clone(), inputs.copies.clone(), feature.clone())));
    // NR can release its output on the very next present. Its own fence
    // covers evaluation, while this list has a later, independent fence.
    p.retire(Box::new(tenues(shown, over)));
    match made {
        Some(Some(new)) => {
            if let Some(old) = p.feature.replace(new) {
                p.retire(Box::new(old));
            }
        }
        Some(None) => p.refused = Some(wanted),
        None => {}
    }
    if !ran {
        // Nothing of ours ran: the caller's copy shows the frame.
        give_up(generator, format_args!("a list of ours did not run"));
        return aside(p, failed);
    }
    if feature.is_none() || failure.is_some() {
        failed.fetch_add(1, Relaxed);
        if let Some(why) = failure {
            static SAID: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
            if !SAID[generator.index()].swap(true, Relaxed) {
                tracing::error!(
                    "{} frame generation: {why}; the frame is presented as it is (said once; counted)",
                    generator.name()
                );
            }
            p.failures += 1;
            if p.failures >= FAILURES_TO_GIVE_UP {
                give_up(generator, format_args!("{FAILURES_TO_GIVE_UP} generations failed in a row, the last: {why}"));
            }
        }
        // The title's picture is in ours: shown from there, once.
        p.anew = true;
        p.earlier = None;
        if vk {
            // No acquisition yet. Let the original path show the title
            // once, including its ordinary diagnostics and any readback.
            return false;
        }
        p.show(host, Shown::Kept);
        return true;
    }
    p.failures = 0;
    p.anew = false;
    p.earlier = Some(view);
    RESETS.fetch_add(u64::from(reset), Relaxed);
    if larp_core::pc43::keep_original(pc43,generator==Generator::Fsr,vk,reset) {
        // DXGI: the feature saw a real frame for its new history. Present
        // that original exactly once. Do not enqueue an interpolated copy.
        p.show(host, Shown::Kept);
        return true;
    }
    if vk && reset {
        // The FSR dispatch seeded history. Its reset output must not
        // appear as an interpolated frame, or be shown a second time.
        c22_vk::WARMUP.fetch_add(1, Relaxed);
        return false;
    }
    GENERATED[generator.index()].fetch_add(u64::from(each), Relaxed);
    // The first generated frame now; the others and the title's own at
    // even steps of its frame time.
    if !p.show(host, Shown::Generated(0)) && vk {
        *consumed_failure = true;
        return false;
    }
    let step = p.interval / (each + 1);
    for k in 1..each {
        p.waiting.push_back((now + step * k, Shown::Generated(k as usize)));
    }
    p.waiting.push_back((now + step * each, Shown::Kept));
    drop(presenting);
    WAITING.notify_one();
    true
}

/// DLSS, through Streamline: the frames generated to each of the title's
/// as last given to it (0: off); the camera of the last frame given to
/// DLSS-G; our lists (and the HUD-less picture) for the tags, which are not
/// shown by us and start no pacer.
static SL_EACH: AtomicU32 = AtomicU32::new(0);
static SL_EARLIER: Mutex<Option<View>> = Mutex::new(None);
/// Whether the window had the focus at the last present given to DLSS-G.
static SL_WAS_FOCUSED: AtomicBool = AtomicBool::new(true);
// Independent timestamps for DXGI and Vulkan. Only checked on a DLSS-G
// presentation, never on a frame rendered without generation. Sampling
// precedes the reset test so a reset frame itself seeds the next interval.
#[inline]
fn pc43_gap(vulkan: bool) -> bool {
    if !larp_core::pc43::enabled(larp_core::pc43::SUBMIT) {return false;}
    static LAST: [AtomicU64;2] = [const {AtomicU64::new(u64::MAX)};2];
    let now = crate::host::now_ms();
    larp_core::pc43::history_gap(LAST[usize::from(vulkan)].swap(now,Relaxed),now)
}
static SL_SIDE: Mutex<Option<Presenting>> = Mutex::new(None);

// The presentation thread keeps the last eight valid Streamline counts, one
// per byte. F10 can read a single snapshot without another SDK call or lock.
static SL_PRESENTS: AtomicU64 = AtomicU64::new(0);

// Number of extra presents in the current report interval. Do not infer this
// from the selected multiplier, including directly after focus recovery.
static GPT_EXTRA: AtomicU64 = AtomicU64::new(0);
pub(crate) fn gpt_extra_presents() -> u64 {
    GPT_EXTRA.swap(0, Relaxed)
}

fn gpt_reported_extra(continuous: bool, state: Option<(u32, u32, u32)>) -> u64 {
    match state {
        Some((0, shown @ 2..=4, _)) if continuous => u64::from(shown - 1),
        _ => 0,
    }
}

#[test]
fn gpt_counts_only_reported_extra_frames() {
    assert_eq!(gpt_reported_extra(true, Some((0, 4, 3))), 3);
    assert_eq!(gpt_reported_extra(true, Some((0, 2, 3))), 1);
    assert_eq!(gpt_reported_extra(false, Some((0, 3, 3))), 0);
    for state in [None, Some((0, 1, 3)), Some((2, 3, 3)), Some((0, 5, 3))] {
        assert_eq!(gpt_reported_extra(true, state), 0);
    }
}

// Streamline reports the preceding present. Clear the old history on a
// reset and discard the reset present itself when its count arrives.
fn continuous_interval(skip_previous: &AtomicBool, reset: bool) -> bool {
    !skip_previous.swap(reset, Relaxed) && !reset
}

fn recent_presents(previous: u64, continuous: bool, state: Option<(u32, u32, u32)>) -> u64 {
    match state {
        Some((0, n @ 1..=4, _)) if continuous => (previous << 8) | u64::from(n),
        _ => 0,
    }
}

/// Counts are generated frames. Streamline's observations include the real
/// frame too. None means the requested mode hasn't taken effect yet.
fn dlss_status(asked: u32, most: u32, recent: Option<u64>) -> String {
    let configured = asked.min(most) + 1;
    let mut said = match recent {
        None => "DLSS: taken at the title's next present.".to_owned(),
        Some(0) => format!("DLSS {configured}x configured, waiting for samples."),
        Some(history) => {
            let counts = history.to_ne_bytes();
            let samples = counts.iter().filter(|&&n| n != 0).count();
            let shown: u32 = counts.into_iter().map(u32::from).sum();
            let average = f64::from(shown) / samples as f64;
            format!("DLSS {configured}x configured, recent average {average:.1}x.")
        }
    };
    if asked > most {
        said.push_str(&format!(" {}x requested, cap {}x.", asked + 1, most + 1));
    }
    said
}

/// Streamline's frame generation off, its resources kept.
fn streamline_off() {
    crate::streamline::dlssg(false, 1);
    SL_PRESENTS.store(0, Relaxed);
    SL_EACH.store(0, Relaxed);
    GENERATED_EACH.store(0, Relaxed);
    RUNNING.store(0, Relaxed);
    if let Some(side) = held(&SL_SIDE).as_mut() {
        side.reap();
    }
    forget_inputs();
    *held(&SL_EARLIER) = None;
    tracing::info!("DLSS frame generation: off; the title's frames are presented as they are");
}

/// The HUD-less picture for Streamline where the title's picture is
/// stretched to the window: a render target of the window's size and
/// format, in [`PICTURE_REST`] between uses, made again when either changes.
fn sl_stretched(side: &mut Presenting, window: [u32; 2], format: DXGI_FORMAT) -> Option<ID3D12Resource> {
    static MADE: Mutex<Option<(ID3D12Resource, [u32; 2], i32)>> = Mutex::new(None);
    let mut made = held(&MADE);
    if let Some((t, w, f)) = made.as_ref()
        && *w == window
        && *f == format.0
    {
        return Some(t.clone());
    }
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(window[0]),
        Height: window[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let t = texture(&desc, PICTURE_REST)?;
    // The one made before may still be read by lists in flight.
    if let Some((old, _, _)) = made.replace((t.clone(), window, format.0)) {
        side.retire(Box::new(old));
    }
    Some(t)
}

// A field describes this frame's warp only. An unsuccessful warp can still
// have recorded GPU work, but its output must never reach either picture.
fn use_warped_picture(path: Option<crate::framewarp::WarpPath>, warped: bool, recorded: bool) -> bool {
    use crate::framewarp::WarpPath;
    warped && match path {
        Some(WarpPath::FrameGeneration) => true,
        Some(WarpPath::RotationField) => recorded,
        _ => false,
    }
}

/// The title presents a frame with DLSS chosen, `count` frames to be
/// generated to each (0: off): its camera and inputs are given to Streamline
/// for the present the caller then makes as it always does (false: the
/// caller presents), which Streamline turns into the generated frames and
/// this one, each shown at its time. A frame without inputs (a menu, the
/// loading screen, one read back at once) has DLSS-G off for its present.
#[allow(clippy::too_many_arguments)]
fn streamline_frame(
    host: &Host,
    swap_chain: &IDXGISwapChain3,
    shown: &crate::resource::HostTexture,
    over: &[Over],
    size: [u32; 2],
    window: [u32; 2],
    format: DXGI_FORMAT,
    plain: bool,
    count: u32,
) -> bool {
    let _zone = larp_tracy::zone!("frame generation: Streamline's inputs");
    let changed = count != SL_EACH.load(Relaxed);
    if changed {
        if count == 0 {
            streamline_off();
            return false;
        }
        SL_PRESENTS.store(0, Relaxed);
        SL_EACH.store(count, Relaxed);
        GENERATED_EACH.store(count, Relaxed);
        RUNNING.store(Generator::Dlss.index() as u32 + 1, Relaxed);
        tracing::info!(
            generated_each = count,
            "DLSS frame generation: on, {count} generated to each frame of the title ({}x); Streamline presents \
             and paces",
            count + 1
        );
    }
    if count == 0 {
        return false;
    }
    TITLE_FRAMES.fetch_add(1, Relaxed);
    let inputs = take_submitted();
    let frame = crate::reflex::presenting_frame();
    let mut earlier = held(&SL_EARLIER);
    let mut side = held(&SL_SIDE);
    if let Some(p) = side.as_mut() {
        p.reap();
    }
    static SL_WAS_ON: AtomicBool = AtomicBool::new(false);
    let off = |earlier: &mut Option<View>, counter: &AtomicU64, reason: &'static str| {
        counter.fetch_add(1, Relaxed);
        SL_PRESENTS.store(0, Relaxed);
        *earlier = None;
        if SL_WAS_ON.swap(false, Relaxed) {
            tracing::info!(reason, "DLSS frame generation: paused for frame");
            crate::hnh_artefacts::compter(crate::hnh_artefacts::Sorte::PauseIa);
            // HNH (`LARP_HNH_FG_REGULIER`): the kit's thread first shows what it made of the frame before.
            crate::hnh_regulier::laisser_finir();
        }
        crate::streamline::dlssg(false, count);
        false
    };
    if plain {
        return off(&mut earlier, &STEPPED_ASIDE, "plain");
    }
    let Some(inputs) = inputs else { return off(&mut earlier, &NO_INPUTS, "no_inputs") };
    let Some(view) = inputs.camera.as_ref().and_then(|camera| View::of(camera, &inputs)) else {
        return off(&mut earlier, &NO_CAMERA, "no_camera");
    };
    if frame == 0 {
        // No Reflex marker carries this present: its constants would
        // match none.
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::warn!("DLSS frame generation: a present without a Reflex frame; such frames are not generated to (said once)");
        }
        return off(&mut earlier, &FAILED[Generator::Dlss.index()], "no_reflex");
    }
    // Track window focus so Alt-Tabbing never permanently exhausts SL_STUCK_TRIES
    // and regaining focus immediately re-arms Streamline DLSS-G.
    let focused = unsafe {
        swap_chain.GetHwnd().ok().is_none_or(|hwnd| {
            let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
            fg.0.is_null() || fg == hwnd
        })
    };
    let focus_regained = focused && !SL_WAS_FOCUSED.swap(true, Relaxed);
    if !focused {
        SL_WAS_FOCUSED.store(false, Relaxed);
    }
    if focus_regained {
        *earlier = None;
    }
    let said = Said {
        jitter: inputs.jitter,
        vectors_scale: inputs.vectors_scale,
        vectors_size: inputs.vectors_size,
        depth_inverted: inputs.depth_inverted,
        vectors_jittered: inputs.vectors_jittered,
    };
    let (mut constants, reset) = constants_of(&view, earlier.as_ref(), pc43_gap(false) || inputs.reset, &said);
    if let Some(units) = separation() {
        static SAID: Once = Once::new();
        SAID.call_once(|| {
            tracing::info!(
                units,
                near = view.near,
                metres = units * view.near,
                metres_nvidia = constants.min_relative_linear_depth_object_separation * view.near,
                "DLSS frame generation (HNH, LARP_HNH_FG_SEPARATION): two surfaces this far apart are two objects"
            );
        });
        constants.min_relative_linear_depth_object_separation = units;
    }
    if !crate::streamline::set_constants(frame, &constants) {
        return off(&mut earlier, &FAILED[Generator::Dlss.index()], "set_constants");
    }
    if side.is_none() {
        *side = Presenting::new(host, Output::Dxgi(swap_chain.clone()), (window, format));
    }
    let Some(p) = side.as_mut() else { return off(&mut earlier, &FAILED[Generator::Dlss.index()], "presenting_new") };
    // The HUD-less colour, at the back buffer's size: the title's picture
    // before its interface planes and our panel go over it (a copy where it
    // has the window's size, drawn stretched where not). With it DLSS-G
    // leaves the interface and the panel out of what it moves.
    let hudless: Option<ID3D12Resource> = if size == window {
        p.pictures_for(size, format, 0, &[]).map(|pictures| pictures.kept.clone())
    } else {
        sl_stretched(p, window, format)
    };
    let stretch = size != window;
    let mut tagged = false;
    let mut warped_for_present: Option<ID3D12Resource> = None;
    // HNH: a picture that holds the interface does not turn; ours turns before `crate::hnh_flip` makes it smaller.
    let apart = crate::framewarp::interface_a_part(over.is_empty(), size);
    let path = crate::framewarp::generation_path(p.field_refused).filter(|_| apart);
    let turned_first = stretch && path.is_some() && crate::framewarp::a_nous() && crate::hnh_flip::sert();
    if crate::framewarp::active() {
        // Say why no warp is recorded under DLSS-G; a recorded one says its own.
        use crate::framewarp::{WarpState, note};
        let held = crate::framewarp::a_nous() && path.is_none();
        if hudless.is_some() && stretch && !turned_first && !held {
            note(WarpState::Stretched);
        } else if path.is_none() && apart {
            note(if p.field_refused { WarpState::FieldRefused } else { WarpState::BlockedByFg });
        }
    }
    let mut work = crate::framewarp::WarpWork::default();
    let mut field = p.warp_field.take();
    let mut field_recorded = false;
    let mut field_failed = false;
    let ran = p.run(host, |list| {
        // SAFETY: an open list of ours; the title's picture read where its
        // layout holds a copy's read or bracketed to where one does; our
        // picture and input copies in their states of rest, left in them.
        unsafe {
            if let Some(kept) = &hudless {
                if stretch && !turned_first {
                    let (read, unread) = crate::barriers::bracket(shown, crate::barriers::ACCESS_SHADER_RESOURCE);
                    crate::barriers::record_textures(list, &read);
                    list.ResourceBarrier(&[transition(kept, PICTURE_REST, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
                    if crate::hnh_flip::sert() {
                        // HNH : réduite par le filtre de `LARP_HNH_FLIP` ; la même va dans la chaîne d'images.
                        let picture = &shown.texture;
                        if crate::planes::record_scaled(host, list, kept, window, format, picture, format, size, false) {
                            warped_for_present = Some(kept.clone());
                        }
                    } else {
                        crate::planes::record(host, list, kept, window, format, &shown.texture, format, false);
                    }
                    list.ResourceBarrier(&[transition(kept, D3D12_RESOURCE_STATE_RENDER_TARGET, PICTURE_REST)]);
                    crate::barriers::record_textures(list, &unread);
                } else {
                    let target = path.and_then(|path| {
                        let fw_in = crate::framewarp::WarpFrameInputs {
                            depth: inputs.copies.depth.clone(),
                            depth_size: inputs.render,
                            depth_inverted: inputs.depth_inverted,
                            reset,
                            view,
                            consumed: inputs.consumed,
                        };
                        crate::framewarp::record_warp(
                            host,
                            list,
                            shown,
                            size,
                            format,
                            &fw_in,
                            path,
                            &mut work,
                        )
                    });
                    // After the first warp explicitly write a zero field on
                    // still frames. Never recycle the preceding rotation.
                    if path == Some(crate::framewarp::WarpPath::RotationField) && (target.is_some() || field.is_some()) {
                        match crate::framewarp::field::Field::ensure(&mut field, &host.device, window) {
                            Ok(()) => {
                                field_recorded = field.as_ref().is_some_and(|f| {
                                    work.champ(&host.device, list, f)
                                        || f.record(list, &view, &target.unwrap_or(view), constants.mvec_scale)
                                });
                                field_failed = !field_recorded;
                            }
                            Err(error) => {
                                tracing::warn!(%error, "frame warp: could not create the DLSS-G distortion field");
                                field_failed = true;
                            }
                        }
                    }
                    let fw_src = work.output.as_ref().filter(|_| use_warped_picture(path, target.is_some(), field_recorded));
                    let access = if turned_first { crate::barriers::ACCESS_SHADER_RESOURCE } else { crate::barriers::ACCESS_COPY_SOURCE };
                    let (read, unread) =
                        if fw_src.is_none() { crate::barriers::bracket(shown, access) } else { Default::default() };
                    crate::barriers::record_textures(list, &read);
                    let picture = fw_src.unwrap_or(&shown.texture);
                    let written = if turned_first { D3D12_RESOURCE_STATE_RENDER_TARGET } else { D3D12_RESOURCE_STATE_COPY_DEST };
                    list.ResourceBarrier(&[transition(kept, PICTURE_REST, written)]);
                    let given = if turned_first {
                        crate::planes::record_scaled(host, list, kept, window, format, picture, format, size, false)
                    } else {
                        list.CopyResource(kept, picture);
                        fw_src.is_some()
                    };
                    list.ResourceBarrier(&[transition(kept, written, PICTURE_REST)]);
                    crate::barriers::record_textures(list, &unread);
                    if given {
                        warped_for_present = Some(kept.clone());
                    } else if turned_first {
                        // Not drawn: the present makes its own from the title's picture, which has not turned.
                        field_recorded = false;
                    }
                }
            }
        }
        let extent = |w: u32, h: u32| crate::streamline::Extent { top: 0, left: 0, width: w, height: h };
        tagged = crate::streamline::tag(
            frame,
            list,
            crate::streamline::Tag {
                texture: &inputs.copies.depth,
                state: INPUT_REST.0 as u32,
                extent: extent(inputs.render[0], inputs.render[1]),
            },
            crate::streamline::Tag {
                texture: &inputs.copies.vectors,
                state: INPUT_REST.0 as u32,
                extent: extent(inputs.vectors_size[0], inputs.vectors_size[1]),
            },
            hudless.as_ref().map(|kept| crate::streamline::Tag {
                texture: kept,
                state: PICTURE_REST.0 as u32,
                extent: extent(window[0], window[1]),
            }),
            field.as_ref().filter(|_| field_recorded).map(|f| crate::streamline::Tag {
                texture: &f.texture,
                state: crate::framewarp::field::REST.0 as u32,
                extent: extent(f.size[0], f.size[1]),
            }),
        );
    });
    let has_hudless = hudless.is_some();
    p.retire(Box::new((hudless, inputs.copies.clone())));
    // NR can release its output on the very next present. Its own fence
    // covers evaluation, while this list has a later, independent fence.
    p.retire(Box::new(tenues(shown, &[])));
    if work.output.is_some() || field_recorded {
        p.retire(Box::new((work, field.as_ref().filter(|_| field_recorded).cloned())));
    }
    if field_failed || (field_recorded && !tagged) {
        p.field_refused = true;
        crate::framewarp::note(crate::framewarp::WarpState::FieldRefused);
        tracing::warn!("frame warp: distortion field unavailable, leaving DLSS-G unwarped until resize");
    } else {
        p.warp_field = field;
    }
    if !ran || !tagged {
        *held(&SL_WARPED) = None;
        return off(&mut earlier, &FAILED[Generator::Dlss.index()], "tag_failed");
    }
    *held(&SL_WARPED) = warped_for_present;
    static SKIP_PREVIOUS: AtomicBool = AtomicBool::new(false);
    let continuous = continuous_interval(&SKIP_PREVIOUS, reset);
    let rearm = |requested| {
        SL_PRESENTS.store(0, Relaxed);
        SKIP_PREVIOUS.store(true, Relaxed);
        crate::streamline::dlssg_rearm(requested)
    };
    let active_count = if focus_regained {
        let Some(rearmed) = rearm(count) else {
            // Focus recovery already cleared the previous view and tried Off.
            // Do not send a second slDLSSGSetOptions on this frame (#227).
            FAILED[Generator::Dlss.index()].fetch_add(1, Relaxed);
            SL_WAS_ON.store(false, Relaxed);
            tracing::warn!(
                requested = count,
                "DLSS frame generation: window focus regained; re-arm failed, will retry on the next eligible present"
            );
            return false;
        };
        tracing::info!(
            generated_each = rearmed,
            "DLSS frame generation: window focus regained; DLSS-G re-enable scheduled"
        );
        crate::hnh_artefacts::compter(crate::hnh_artefacts::Sorte::RetourIa);
        rearmed
    } else {
        let Some(active) = crate::streamline::dlssg(true, count) else {
            return off(&mut earlier, &FAILED[Generator::Dlss.index()], "dlssg_on_failed");
        };
        active
    };
    SL_WAS_ON.store(true, Relaxed);
    // HNH (`LARP_HNH_FG_ECRAN`): when each picture reached the screen (bench).
    crate::hnh_regulier::ecran::suivre(swap_chain);
    if active_count != count {
        SL_EACH.store(active_count, Relaxed);
        GENERATED_EACH.store(active_count, Relaxed);
    }
    let continuous = continuous && focused && !changed && active_count == count;
    *earlier = Some(view);
    RESETS.fetch_add(u64::from(reset), Relaxed);
    // How DLSS-G stands (as of the last present), each frame: a change of
    // status is said at once, the rest every ten seconds or so. As Darner
    // does: on, asked for 2 or more, yet showing one frame a present for
    // SL_STUCK_AFTER presents in a row, it is switched off (on again at the
    // next frame), at most SL_STUCK_TRIES times until it shows more again.
    let state = crate::streamline::dlssg_state();
    // This reading covers the preceding interval. Exclude transitions and
    // count the same accepted observations in F9, the report and diagnostics.
    let more = gpt_reported_extra(continuous, state);
    if more != 0 {
        GPT_EXTRA.fetch_add(more, Relaxed);
        GENERATED[Generator::Dlss.index()].fetch_add(more, Relaxed);
        crate::overlay::perf::presented_more(more);
    }
    SL_PRESENTS.store(recent_presents(SL_PRESENTS.load(Relaxed), continuous, state), Relaxed);
    if stretch {
        crate::hnh_flip::vue(continuous, state);
    }
    let (status, presented) = if let Some((status, presented, most)) = state {
        // What the menu offers and a count asked for is held to (monotonic: a
        // transient 1 on resume never downgrades an offered 4x).
        raise_most(&DLSS_MOST, most);
        static STATUS: AtomicU32 = AtomicU32::new(0);
        if STATUS.swap(status, Relaxed) != status {
            tracing::warn!(
                status = format_args!("{status:#x}"),
                "DLSS frame generation: DLSS-G status changed (0 fine; bits: 1 resolution too low, \
                 2 Reflex not seen, 4 HDR format, 8 constants invalid, 16 GetCurrentBackBufferIndex not called)"
            );
        }
        // HNH: once "Reflex not seen", and the trials of Reflex are cut for good.
        crate::reflex::hnh_sommeil::statut(status);
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        let mut last = held(&LAST);
        if last.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
            *last = Some(Instant::now());
            tracing::info!(
                status = format_args!("{status:#x}"),
                presented_each = presented,
                most_generated = most,
                hudless = has_hudless,
                "DLSS frame generation: running"
            );
        }
        (status, presented)
    } else {
        // Issue #205: persistent slDLSSGGetState failures must still feed stuck-FG recovery
        // rather than silently bypassing it.
        (u32::MAX, 1)
    };
    static STUCK: AtomicU32 = AtomicU32::new(0);
    static TRIES: AtomicU32 = AtomicU32::new(0);
    static LAST_RETRY: Mutex<Option<Instant>> = Mutex::new(None);
    const SL_STUCK_AFTER: u32 = 90;
    const SL_STUCK_TRIES: u32 = 3;
    const SL_RETRY_COOLDOWN: Duration = Duration::from_secs(15);
    if focus_regained || presented >= 2 {
        STUCK.store(0, Relaxed);
        TRIES.store(0, Relaxed);
        *held(&LAST_RETRY) = None;
    } else if !focused {
        // While Alt-Tabbed / unfocused, DWM pauses DLSS-G frame pacing;
        // never burn retry attempts while unfocused.
        STUCK.store(0, Relaxed);
    } else if TRIES.load(Relaxed) < SL_STUCK_TRIES {
        let stuck = STUCK.fetch_add(1, Relaxed) + 1;
        if stuck >= SL_STUCK_AFTER {
            STUCK.store(0, Relaxed);
            let tries = TRIES.fetch_add(1, Relaxed) + 1;
            *held(&LAST_RETRY) = Some(Instant::now());
            // During stuck retries keep reporting only observed presentations.
            let outcome = if rearm(active_count).is_some() {
                "DLSS-G re-enable scheduled"
            } else {
                "DLSS-G re-arm failed"
            };
            tracing::warn!(
                presents = SL_STUCK_AFTER,
                tries,
                state_ok = state.is_some(),
                status = format_args!("{status:#x}"),
                "DLSS frame generation: showed one frame per present; {outcome}"
            );
        }
    } else {
        // Issue #67 / #205: 30-fps pause/map screens or transient SDK errors can exhaust
        // SL_STUCK_TRIES while the window stays focused. After a cooldown, re-arm automatically
        // so gameplay recovers FG without needing an Alt-Tab cycle.
        let ready_to_rearm = held(&LAST_RETRY).is_some_and(|t| t.elapsed() >= SL_RETRY_COOLDOWN);
        if ready_to_rearm {
            STUCK.store(0, Relaxed);
            TRIES.store(0, Relaxed);
            *held(&LAST_RETRY) = Some(Instant::now());
            *earlier = None;
            match rearm(active_count) {
                Some(rearmed) => tracing::info!(
                    generated_each = rearmed,
                    state_ok = state.is_some(),
                    status = format_args!("{status:#x}"),
                    "DLSS frame generation: cooldown elapsed after stuck retries; DLSS-G re-enable scheduled"
                ),
                None => tracing::warn!(
                    requested = active_count,
                    state_ok = state.is_some(),
                    status = format_args!("{status:#x}"),
                    "DLSS frame generation: cooldown re-arm failed; Streamline unavailable or refused slDLSSGSetOptions"
                ),
            }
        }
    }
    false
}

/// The swap chain's buffers are about to be made again: nothing of ours
/// waits to be shown, and no list of ours that names a buffer still runs.
pub(crate) fn before_resize() {
    c23::clear();
    if crate::streamline::active() && SL_EACH.load(Relaxed) != 0 {
        // Off for the resize (DLSS-G presents on a thread of its own while
        // on); the next frame with inputs turns it on again.
        crate::streamline::resizing();
        SL_PRESENTS.store(0, Relaxed);
        *held(&SL_EARLIER) = None;
    }
    if let Some(p) = held(&SL_SIDE).as_mut() {
        p.wait();
        p.reap();
        p.warp_field = None;
        p.field_refused = false;
        crate::framewarp::clear_field_refused();
    }
    let mut presenting = held(&PRESENTING);
    let Some(p) = presenting.as_mut() else { return };
    DROPPED.fetch_add(p.waiting.len() as u64, Relaxed);
    p.waiting.clear();
    p.anew = true;
    p.earlier = None;
    p.wait();
    if matches!(p.output, Output::Vulkan(_)) {
        // Revoke pending pair credit and requests for new input copies.
        // Leave ASKED and the provider untouched so a reopened compatible
        // surface can start again after a fresh history frame.
        c22_vk::reset(&mut p.pair);
        c22_counts("resize", 1);
        p.last = None;
        p.refused = None;
        p.step = Duration::from_micros(33_333);
        p.interval = p.step;
        GENERATED_EACH.store(0, Relaxed);
        RUNNING.store(0, Relaxed);
        forget_inputs();
        drop_finished(&mut presenting);
    }
}

/// The thread that shows the pictures that wait, each at its time.
fn pacer() {
    crate::host::frame_thread();
    let Some(host) = crate::host::host() else { return };
    let mut presenting = held(&PRESENTING);
    loop {
        let due = presenting.as_ref().and_then(|p| p.waiting.front().map(|(at, _)| *at));
        presenting = match due {
            None => WAITING.wait(presenting).unwrap_or_else(|e| e.into_inner()),
            Some(at) => {
                let now = Instant::now();
                if at > now {
                    WAITING.wait_timeout(presenting, at - now).unwrap_or_else(|e| e.into_inner()).0
                } else {
                    if let Some(p) = presenting.as_mut()
                        && let Some((_, shown)) = p.waiting.pop_front()
                    {
                        let _zone = larp_tracy::zone!("frame generation: show a waiting picture");
                        p.show(host, shown);
                    }
                    presenting
                }
            }
        };
    }
}

/// The report's line (diagnostics builds): what was counted since the last;
/// none for a stretch it was off all through.
#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let seconds = held(&LAST).replace(Instant::now()).map_or(0.0, |last| last.elapsed().as_secs_f64());
    if generated_each() == 0 && TITLE_FRAMES.load(Relaxed) == 0 {
        return;
    }
    let take = |v: &AtomicU64| v.swap(0, Relaxed) as f64;
    let per_second = |v: f64| if seconds > 0.0 { v / seconds } else { 0.0 };
    let [dlss, fsr] = [Generator::Dlss, Generator::Fsr].map(|g| g.index());
    let (presented, title) = (take(&PRESENTED), take(&TITLE_FRAMES));
    tracing::debug!(
        "  frame generation {}: per second {:.1} DLSS additional presentations confirmed and {:.1} FSR frames generated, {:.1} FSR Present \
         attempts, {:.1} source frames on either path; per frame of the title {:.2} input copies, {:.2} presented as they are \
         for no submitted dispatch, {:.2} for no camera, {:.2} read back at once, {:.2} failed with DLSS and \
         {:.2} with FSR (generation, feature or list), {:.2} resets, {:.2} of its own pictures shown late (the \
         next frame was there), {:.2} generated pictures let go; {} inputs of lists never submitted; since the \
         start {} FSR contexts made, {} input copy pairs",
        match (running(), generated_each()) {
            (Some(generator), n) if n != 0 => format!("{} {}x", generator.name(), n + 1),
            _ => "off".to_owned(),
        },
        per_second(take(&GENERATED[dlss])),
        per_second(take(&GENERATED[fsr])),
        per_second(presented),
        per_second(title),
        take(&COPIED) / frames,
        take(&NO_INPUTS) / frames,
        take(&NO_CAMERA) / frames,
        take(&STEPPED_ASIDE) / frames,
        take(&FAILED[dlss]) / frames,
        take(&FAILED[fsr]) / frames,
        take(&RESETS) / frames,
        take(&LATE) / frames,
        take(&DROPPED) / frames,
        UNSUBMITTED.swap(0, Relaxed),
        FEATURES.load(Relaxed),
        COPIES_MADE.load(Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::{Arc, AtomicBool, COPY_SLOTS, CopySlot, continuous_interval, copy_slot, dlss_status, recent_presents};

    #[test]
    fn guide_copy_brackets_queue_specific_srvs_on_the_recording_list() {
        use crate::barriers::{ACCESS_SHADER_RESOURCE, holds, resolve_subresource_layout};
        let shape = [2, 2, 2];
        let entries = [([1, 0, 0, 0, 0, 0], 21), ([7, 0, 0, 0, 0, 0], 27)];
        let mut changes = Vec::new();
        super::guide_transitions(
            shape,
            |i| resolve_subresource_layout(shape, if i < 4 { 19 } else { 25 }, entries, i),
            |sub, layout| changes.push((sub[0], layout)),
        ).unwrap();
        assert_eq!(changes, [(1, 21), (7, 27)]);
        assert!(changes.iter().all(|&(_, layout)| holds(layout, ACCESS_SHADER_RESOURCE)));
    }

    #[test]
    fn frame_history_ignores_the_old_camera_on_reset_then_resumes_motion() {
        use super::View;
        let translation = |x| [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, 0.0, 0.0, 1.0]];
        let camera = |x: f64| View {
            to_world: translation(x),
            from_world: translation(-x),
            to_clip: translation(0.0),
            from_clip: translation(0.0),
            near: 0.1,
            far: 100.0,
            fov: 1.0,
            aspect: 1.0,
        };
        let mut constants = crate::streamline::Constants::default();
        let mut earlier = None;
        for (x, requested, expected_reset, motion) in [
            (2.0, false, true, 0.0),
            (5.0, false, false, 3.0),
            (90.0, true, true, 0.0),
            (91.0, false, false, 1.0),
        ] {
            let current = camera(x);
            assert_eq!(current.set_history(&mut constants, earlier.as_ref(), requested), expected_reset);
            assert_eq!(constants.reset, u8::from(expected_reset));
            assert_eq!(constants.clip_to_prev_clip, super::single(&translation(motion)));
            assert_eq!(constants.prev_clip_to_clip, super::single(&translation(-motion)));
            earlier = Some(current);
        }
    }

    /// HNH build : la caméra du jeu, comme sa fiche la donne (lignes droite, haut, arrière, position ; z du monde vers le
    /// haut) ; lacet vers la droite et tangage vers le haut, en radians. Champ, rapport et plans : lus dans une vraie partie.
    fn camera(at: [f64; 3], lacet: f64, tangage: f64, near: f32) -> super::Camera {
        let (s, c, st, ct) = (lacet.sin(), lacet.cos(), tangage.sin(), tangage.cos());
        let ligne = |v: [f64; 3], w: f32| [v[0] as f32, v[1] as f32, v[2] as f32, w];
        super::Camera {
            matrix: [
                ligne([c, -s, 0.0], 0.0),
                ligne([-s * st, -c * st, ct], 0.0),
                ligne([-s * ct, -c * ct, -st], 0.0),
                ligne(at, 1.0),
            ],
            near,
            far: 10_000.0,
            fov_degrees: 49.5,
            aspect: 16.0 / 9.0,
        }
    }

    /// L'image que le jeu calcule en DLSS Qualité à 2560 x 1440 : ses mouvements sont en points de celle-ci.
    const RENDU: [u32; 2] = [1968, 1104];

    /// Où un point du monde tombe dans l'image (en points, y vers le bas) et la profondeur que le jeu y écrit. Calculé sur les
    /// axes de la caméra et la formule de profondeur du jeu, sans aucune matrice de `View` : c'est la référence des essais.
    fn vu(c: &super::Camera, p: [f64; 3]) -> ([f64; 2], f64) {
        let le_long = |axe: usize| (0..3).map(|i| (p[i] - f64::from(c.matrix[3][i])) * f64::from(c.matrix[axe][i])).sum::<f64>();
        let z = -le_long(2);
        assert!(z > 0.5, "un point derrière la caméra n'éprouve rien");
        let demi = (f64::from(c.fov_degrees).to_radians() / 2.0).tan();
        let (x, y) = (le_long(0) / (z * demi * f64::from(c.aspect)), le_long(1) / (z * demi));
        let (near, far) = (f64::from(c.near), f64::from(c.far));
        let point = [(0.5 + 0.5 * x) * f64::from(RENDU[0]), (0.5 - 0.5 * y) * f64::from(RENDU[1])];
        (point, (far * near / z - near) / (far - near))
    }

    /// Les constantes que le moteur donnerait à Streamline pour `ici`, l'image d'avant étant `avant`.
    fn donnees(avant: &super::Camera, ici: &super::Camera) -> crate::streamline::Constants {
        let vue = |c: &super::Camera| {
            // Le départ nomme les plans dans l'autre sens quand sa profondeur est inversée.
            super::View::named(c, [c.far, c.near], c.fov_degrees.to_radians(), true).expect("une caméra du jeu")
        };
        let dit = super::Said {
            jitter: [0.25, -0.125],
            vectors_scale: [1.0, 1.0],
            vectors_size: RENDU,
            depth_inverted: true,
            vectors_jittered: false,
        };
        let (constantes, repart) = super::constants_of(&vue(ici), Some(&vue(avant)), false, &dit);
        assert!(!repart);
        constantes
    }

    /// Un point de l'image et sa profondeur, passés par une matrice de Streamline (ligne fois matrice), en points.
    fn passe(m: &[[f32; 4]; 4], ([x, y], profondeur): ([f64; 2], f64)) -> [f64; 2] {
        let (l, h) = (f64::from(RENDU[0]), f64::from(RENDU[1]));
        let v = [2.0 * x / l - 1.0, 1.0 - 2.0 * y / h, profondeur, 1.0];
        let c = |j: usize| (0..4).map(|i| v[i] * f64::from(m[i][j])).sum::<f64>();
        [(0.5 + 0.5 * c(0) / c(3)) * l, (0.5 - 0.5 * c(1) / c(3)) * h]
    }

    fn loin(a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    /// Des points fixes devant la caméra : la route, un mur, un toit, l'horizon.
    const FIXES: [[f64; 3]; 5] =
        [[-3398.0, -1190.0, 10.0], [-3402.5, -1187.0, 11.2], [-3400.0, -1170.0, 14.0], [-3380.0, -1100.0, 30.0], [-3500.0, -400.0, 10.0]];

    /// Les déplacements d'une image à la suivante qu'une partie contient à 30 images par seconde.
    fn deplacements() -> Vec<(&'static str, super::Camera, super::Camera)> {
        let ici = [-3400.0, -1200.0, 12.0];
        vec![
            ("avance à 65 km/h", camera([-3400.0, -1200.6, 12.0], 0.0, -0.1, 0.08), camera(ici, 0.0, -0.1, 0.08)),
            ("tourne à 90 degrés par seconde", camera(ici, 0.0, -0.1, 0.08), camera(ici, 0.052, -0.1, 0.08)),
            ("lève la tête", camera(ici, 0.1, -0.12, 0.08), camera(ici, 0.1, -0.1, 0.08)),
            ("avance, tourne, et son plan proche bouge", camera([-3400.1, -1200.5, 11.98], 0.03, -0.11, 0.05), camera(ici, 0.06, -0.1, 0.0807)),
        ]
    }

    /// Le plus grand écart, en points, entre l'endroit où un point fixe était et celui que les constantes en disent :
    /// d'ici vers l'image d'avant, puis de l'image d'avant vers ici.
    fn ecart(k: &crate::streamline::Constants, avant: &super::Camera, ici: &super::Camera) -> f64 {
        FIXES
            .iter()
            .flat_map(|&p| {
                let (a, b) = (vu(avant, p), vu(ici, p));
                [loin(passe(&k.clip_to_prev_clip, b), a.0), loin(passe(&k.prev_clip_to_clip, a), b.0)]
            })
            .fold(0.0, f64::max)
    }

    /// HNH build : un point fixe retombe où il était (caméra qui avance, qui tourne, dont le plan proche change), dans les deux
    /// sens ; et ce contrôle voit chacune des fautes qui laisseraient un contour derrière une voiture.
    #[test]
    fn un_point_fixe_retombe_ou_il_etait() {
        for (nom, avant, ici) in deplacements() {
            let k = donnees(&avant, &ici);
            let juste = ecart(&k, &avant, &ici);
            assert!(juste < 0.05, "{nom} : {juste} point d'écart");
            // La transformation d'écran à caméra et retour ne perd rien non plus.
            for (i, ligne) in super::mul(&k.view_to_clip.map(|l| l.map(f64::from)), &k.clip_to_view.map(|l| l.map(f64::from))).iter().enumerate() {
                for (j, v) in ligne.iter().enumerate() {
                    assert!((v - f64::from(u8::from(i == j))).abs() < 1e-5, "{nom} : view_to_clip fois clip_to_view, {i} {j} : {v}");
                }
            }
            let mut inverses = donnees(&avant, &ici);
            std::mem::swap(&mut inverses.clip_to_prev_clip, &mut inverses.prev_clip_to_clip);
            assert!(ecart(&inverses, &avant, &ici) > 1.0, "{nom} : deux matrices échangées passeraient");
            let mut couchee = donnees(&avant, &ici);
            for m in [&mut couchee.clip_to_prev_clip, &mut couchee.prev_clip_to_clip] {
                let d = *m;
                *m = std::array::from_fn(|i| std::array::from_fn(|j| d[j][i]));
            }
            assert!(!(ecart(&couchee, &avant, &ici) < 1.0), "{nom} : des matrices en colonnes passeraient");
            assert!(ecart(&donnees(&ici, &ici), &avant, &ici) > 1.0, "{nom} : une caméra d'avant oubliée passerait");
        }
    }

    /// HNH build : une voiture qui roule plus vite que la caméra. Son mouvement à elle, écrit comme le jeu l'écrit (où elle
    /// était, moins où elle est, en points de l'image calculée), la ramène à sa place ; celui de la route au même endroit la
    /// laisse à plusieurs points de là : c'est le décalage qu'aurait un bord de voiture à qui l'on donnerait la route.
    #[test]
    fn une_voiture_plus_rapide_que_la_camera_garde_son_mouvement() {
        let (avant, ici) = (camera([-3400.0, -1200.6, 12.0], 0.0, -0.1, 0.08), camera([-3400.0, -1200.0, 12.0], 0.0, -0.1, 0.08));
        let k = donnees(&avant, &ici);
        // Le coin droit du pare-chocs, 6 m devant, qui a fait 0,9 m quand la caméra en faisait 0,6.
        let (la, etait) = ([-3398.9, -1194.0, 10.9], [-3398.9, -1194.9, 10.9]);
        let (point, profondeur) = vu(&ici, la);
        let vrai = vu(&avant, etait).0;
        let mouvement = [vrai[0] - point[0], vrai[1] - point[1]];
        let ramene = |echelle: [f32; 2]| {
            [0, 1].map(|i| point[i] + mouvement[i] * f64::from(echelle[i]) * f64::from(RENDU[i]))
        };
        assert!(loin(ramene(k.mvec_scale), vrai) < 0.01, "le mouvement de la voiture ne la ramène pas");
        // Une échelle rapportée à l'image affichée, ou de signe contraire, se voit.
        assert!(loin(ramene([1.0 / 2560.0, 1.0 / 1440.0]), vrai) > 1.0);
        assert!(loin(ramene(k.mvec_scale.map(|e| -e)), vrai) > 1.0);
        // Un point fixe à la même place n'a, lui, que le mouvement de la caméra : il était 43 points plus loin.
        let route = passe(&k.clip_to_prev_clip, (point, profondeur));
        assert!(loin(route, vu(&avant, la).0) < 0.05, "le point fixe ne vient pas d'où il était");
        assert!(loin(route, vrai) > 30.0, "la voiture et la route auraient le même mouvement");
    }

    /// HNH build : ce que le jeu dit de ses mouvements arrive tel quel, et rien d'autre n'est annoncé. (Le mouvement de la
    /// caméra est dans les vecteurs du jeu : `43e24028d4a1faef` écrit la place d'avant moins celle d'ici, caméra comprise.)
    #[test]
    fn les_constantes_disent_ce_que_le_jeu_donne() {
        let c = camera([-3400.0, -1200.0, 12.0], 0.3, -0.1, 0.0561);
        let k = donnees(&c, &c);
        assert_eq!((k.depth_inverted, k.camera_motion_included, k.motion_vectors_3d), (1, 1, 0));
        assert_eq!((k.motion_vectors_dilated, k.motion_vectors_jittered, k.orthographic, k.reset), (0, 0, 0, 0));
        assert_eq!(k.jitter, [0.25, -0.125]);
        assert_eq!(k.mvec_scale, [1.0 / 1968.0, 1.0 / 1104.0]);
        assert_eq!((k.near, k.far, k.aspect), (0.0561, 10_000.0, 16.0 / 9.0));
        assert!((k.fov - 49.5f32.to_radians()).abs() < 1e-6);
        assert_eq!(k.min_relative_linear_depth_object_separation.to_bits(), 40f32.to_bits());
        for (axe, ligne, signe) in [(k.right, 0, 1.0), (k.up, 1, 1.0), (k.forward, 2, -1.0), (k.position, 3, 1.0)] {
            assert_eq!(axe, [0, 1, 2].map(|i| c.matrix[ligne][i] * signe));
        }
        // Une caméra qui n'est pas celle du départ est refusée, plutôt que donnée de travers.
        assert!(super::View::named(&c, [10_000.0, 0.08], c.fov_degrees.to_radians(), true).is_none());
        assert!(super::View::named(&c, [10_000.0, 0.0561], 1.0, true).is_none());
    }

    /// HNH build (`LARP_HNH_FG_SEPARATION`) : absent, vide ou hors bornes, la valeur de NVIDIA reste. Et ce que le nombre vaut
    /// en mètres, sur la profondeur que le jeu écrit : 40 unités font 2,0 m au plan proche de 0,05 m et 3,2 m à celui de 0,0807.
    #[test]
    fn la_separation_se_lit_en_longueurs_de_plan_proche() {
        for refuse in [None, Some(""), Some("non"), Some("0"), Some("-4"), Some("1001"), Some("NaN"), Some("inf")] {
            assert_eq!(super::read_separation(refuse), None, "{refuse:?}");
        }
        assert_eq!(super::read_separation(Some(" 12,5 ")), Some(12.5));
        assert_eq!(super::read_separation(Some("10")), Some(10.0));
        for near in [0.05f32, 0.0807] {
            let c = camera([0.0, 0.0, 0.0], 0.0, 0.0, near);
            for (z, metres) in [(4.0, 0.5), (6.0, 2.0), (12.0, 3.2)] {
                let unite = |z: f64| 1.0 / vu(&c, [0.0, z, 0.0]).1;
                let ecart = unite(z + metres) - unite(z);
                assert!((ecart * f64::from(near) / metres - 1.0).abs() < 0.01, "{near} {z} {metres} : {ecart}");
            }
        }
    }

    #[test]
    fn nr_preserves_warp_only_inputs_and_explicit_misses() {
        for value in [Some(7), None] {
            let mut slot = Some(value);
            assert_eq!(super::read_nr(&mut slot, true, |i| Some(*i)), value);
            assert_eq!(slot, Some(value));
            assert_eq!(super::read_nr(&mut slot, false, |i| Some(*i)), value);
            assert_eq!(slot, None);
            assert_eq!(super::read_nr(&mut slot, false, |i| Some(*i)), None);
        }
    }

    #[test]
    fn distortion_field_and_warped_picture_are_paired() {
        use crate::framewarp::WarpPath::{FrameGeneration, RotationField};
        for recorded in [false, true] {
            assert!(!super::use_warped_picture(None, true, recorded));
            assert!(!super::use_warped_picture(Some(RotationField), false, recorded));
            assert!(!super::use_warped_picture(Some(FrameGeneration), false, recorded));
            assert!(super::use_warped_picture(Some(FrameGeneration), true, recorded));
            assert_eq!(super::use_warped_picture(Some(RotationField), true, recorded), recorded);
        }
    }

    #[test]
    fn dlss_support_status_fits_f10_and_preserves_other_failures() {
        // settings/menu.rs reserves one column at each edge of its 76-column panel.
        for code in [2, 3, 4, 6, 7, 42, i32::MIN, i32::MAX] {
            let why = format!("DLSS: {}", crate::streamline::support_error(code));
            let text = super::unavailable_status(&why);
            assert!(text.starts_with(&format!("DLSS error {code} - ")));
            assert!(text.chars().count() <= 74, "{text}");
            assert!(super::unavailable_status(&format!("{why}; FSR: missing")).ends_with("; FSR: missing."));
        }
        for why in ["FSR: missing", "DLSS: no camera", "DLSS: no camera; FSR: missing"] {
            assert_eq!(super::unavailable_status(why), format!("Not there: {why}."));
        }
    }

    /// HNH build (`LARP_HNH_KIT_PARESSEUX`): DLSS asked for in a run that
    /// left Streamline on the disk: the menu says when it starts, on one row;
    /// another generator's own trouble is said as before.
    #[test]
    fn dlss_left_on_the_disk_says_the_next_launch_on_one_f10_row() {
        use crate::streamline::{LAZY, LAZY_MENU};
        let why = format!("DLSS: {LAZY}: no DLSS frame generation is asked for");
        assert_eq!(super::unavailable_status(&why), LAZY_MENU);
        assert_eq!(super::unavailable_status(&format!("{why}; FSR: missing")), LAZY_MENU);
        assert!(LAZY_MENU.chars().count() <= 74, "{LAZY_MENU}");
        let fsr = format!("FSR: {LAZY}");
        assert_eq!(super::unavailable_status(&fsr), format!("Not there: {fsr}."));
    }

    /// HNH build (`LARP_HNH_FG_MAX`): the choices the menu offers for the next start stay within the card's.
    #[test]
    fn the_next_start_offers_no_more_than_the_card_has() {
        use super::next_start_most;
        for (given, most) in [
            (None, 1), (Some("4"), 3), (Some(" 4x "), 3), (Some("3"), 2), (Some("2"), 1), (Some("1"), 0), (Some("0"), 0),
            (Some("9"), super::MOST_GENERATED), (Some(""), 1), (Some("beaucoup"), 1),
        ] {
            assert_eq!(next_start_most(given), most, "{given:?}");
        }
        // No device in a test: Streamline was never asked for, so nothing is left for later.
        assert_eq!(super::at_next_start(), None);
    }

    #[test]
    fn abandoned_recording_cannot_clear_or_replay_inputs_after_pointer_reuse() {
        use super::{This, discard_pending, record_pending, submit_pending};
        let ids = [0u32; 2];
        let [a, b]: [This; 2] = ids.each_ref().map(|id| std::ptr::from_ref(id).cast());
        for stale in [None, Some("discarded")] {
            let mut pending = Vec::new();
            record_pending(&mut pending, a as usize, stale);
            record_pending(&mut pending, b as usize, Some("valid"));
            discard_pending(&mut pending, a as usize);
            let mut seen = Vec::new();
            submit_pending(&mut pending, &[b, a], |input| seen.push(input));
            assert_eq!(seen, [Some("valid")]);
        }
    }

    #[test]
    fn frame_history_recovers_after_a_missed_copy_with_one_reset() {
        use super::{This, carry_reset, discard_pending, record_pending, submit_pending};

        let ids = [0u32; 2];
        let [a, b]: [This; 2] = ids.each_ref().map(|id| std::ptr::from_ref(id).cast());
        // The bool represents the input's reset flag, without GPU resources.
        let mut pending = Vec::new();
        let record = |p: &mut Vec<(usize, Option<bool>)>, list: This, mut next: Option<bool>| {
            let key = list as usize;
            let prior = p.iter_mut().find(|(k, _)| *k == key).map(|(_, input)| input);
            carry_reset(prior, &mut next, |flag| flag);
            record_pending(p, key, next);
        };
        let present = |p: &mut Vec<(usize, Option<bool>)>, lists: &[This]| {
            let mut submitted: Option<Option<bool>> = None;
            for list in lists {
                submit_pending(p, std::slice::from_ref(list), |mut input| {
                    carry_reset(submitted.as_mut(), &mut input, |flag| flag);
                    submitted = Some(input);
                });
            }
            submitted.flatten()
        };
        for previous in [None, Some(true), Some(false)] {
            for same in [true, false] {
                record(&mut pending, a, previous);
                record(&mut pending, if same { a } else { b }, Some(false));
                assert_eq!(present(&mut pending, &[a, b]), Some(previous.unwrap_or(true)));
                record(&mut pending, b, Some(false));
                assert_eq!(present(&mut pending, &[b]), Some(false));
            }
        }
        record(&mut pending, a, None);
        discard_pending(&mut pending, a as usize);
        record(&mut pending, a, Some(false));
        assert_eq!(present(&mut pending, &[a]), Some(false));
        record(&mut pending, a, Some(true));
        record(&mut pending, b, None);
        assert_eq!(present(&mut pending, &[a, b]), None);
        let others = [0u32; COPY_SLOTS];
        record(&mut pending, a, None);
        for id in &others {
            record(&mut pending, std::ptr::from_ref(id).cast(), Some(false));
        }
        record(&mut pending, b, Some(false));
        assert_eq!(present(&mut pending, &[a, b]), Some(true));
        assert_eq!(pending.len(), COPY_SLOTS);
        record(&mut pending, a, None);
        record(&mut pending, b, Some(false));
        assert_eq!(present(&mut pending, &[b, a]), None);
    }

    /// HNH build (`LARP_HNH_FG_DEUX_ETAGES`): taking a submission's inputs at
    /// its call and storing them later leaves the last submitted exactly as
    /// `submitted` leaves it (order, misses, resets carried).
    #[test]
    fn fg_in_line_store_is_submitted_split_in_two() {
        use super::{This, carry_reset, record_pending, store_inputs, submit_pending, take_pending};

        #[derive(Clone, Copy, Debug, PartialEq)]
        struct I {
            id: u32,
            reset: bool,
        }
        let ids = [0u32; 3];
        let [a, b, c]: [This; 3] = ids.each_ref().map(|id| std::ptr::from_ref(id).cast());
        let i = |id, reset| Some(I { id, reset });
        // Each case: what is pending, then the lists of each submission.
        let cases: Vec<(Vec<(This, Option<I>)>, Vec<Vec<This>>)> = vec![
            (vec![(a, i(1, false)), (b, i(2, false))], vec![vec![a, b]]),
            (vec![(a, i(1, false)), (b, None)], vec![vec![a], vec![b]]),
            (vec![(a, None), (b, i(2, false))], vec![vec![a, b]]),
            (vec![(a, i(1, true)), (b, i(2, false)), (c, i(3, false))], vec![vec![c], vec![b, a]]),
            (vec![(a, i(1, false))], vec![vec![b], vec![c]]),
            (vec![(b, i(2, false)), (a, None), (c, i(3, false))], vec![vec![a, b, c]]),
        ];
        for (pending_then, submissions) in cases {
            for earlier in [None, Some(None), Some(i(9, false))] {
                // VODKA: each submission stored at its call.
                let mut pending = Vec::new();
                for (list, input) in &pending_then {
                    record_pending(&mut pending, *list as usize, *input);
                }
                let mut direct = earlier;
                for lists in &submissions {
                    submit_pending(&mut pending, lists, |mut input| {
                        carry_reset(direct.as_mut(), &mut input, |x: &mut I| &mut x.reset);
                        direct = Some(input);
                    });
                }
                let left_direct = pending.len();
                // In two halves: taken at the call, stored later in the same order.
                let mut pending = Vec::new();
                for (list, input) in &pending_then {
                    record_pending(&mut pending, *list as usize, *input);
                }
                let taken: Vec<Vec<Option<I>>> = submissions.iter().map(|lists| take_pending(&mut pending, lists)).collect();
                let mut split = earlier;
                for inputs in taken {
                    for input in inputs {
                        store_inputs(&mut split, input, |x: &mut I| &mut x.reset);
                    }
                }
                assert_eq!(split, direct, "pending {pending_then:?}, submissions of {} lists", submissions.len());
                assert_eq!(pending.len(), left_direct);
            }
        }
    }

    /// HNH build: only pictures of DLSS-G's asked for late keep the present that
    /// was queued plain away from its configuration (`LARP_HNH_FG_SL_DEUX_ETAGES`).
    #[test]
    fn only_dlss_pictures_asked_for_count_as_a_late_start() {
        use super::{Generator, asks_dlss};
        assert!(asks_dlss((Generator::Dlss, 1)));
        assert!(!asks_dlss((Generator::Dlss, 0)));
        assert!(!asks_dlss((Generator::Fsr, 1)));
    }

    /// HNH build (`LARP_HNH_FG_DEUX_ETAGES`): with the present made behind on
    /// `larp-submit-ahead`, the title's thread submits the next frame before
    /// that present is made. Stored at the call (VODKA's way), the present
    /// would take the next frame's inputs; stored in line with the presents,
    /// each present takes its own frame's.
    #[test]
    fn fg_in_line_each_present_takes_its_own_frame() {
        use super::{This, record_pending, store_inputs, take_pending};

        #[derive(Clone, Copy, Debug, PartialEq)]
        struct I {
            frame: u32,
            reset: bool,
        }
        let ids = [0u32; 1];
        let [list]: [This; 1] = ids.each_ref().map(|id| std::ptr::from_ref(id).cast());
        enum Work {
            Store(Vec<Option<I>>),
            Present(u32),
        }
        let mut pending = Vec::new();
        let mut line = std::collections::VecDeque::new();
        // The title's thread: frames 1 to 3, each recorded on the same list,
        // submitted, then presented behind; frame 2 and 3 are submitted
        // before the worker has made the present of the frame before.
        for frame in 1..=3 {
            record_pending(&mut pending, list as usize, Some(I { frame, reset: false }));
            line.push_back(Work::Store(take_pending(&mut pending, &[list])));
            line.push_back(Work::Present(frame));
        }
        // larp-submit-ahead: the line in order.
        let mut submitted: Option<Option<I>> = None;
        let mut shown = Vec::new();
        while let Some(work) = line.pop_front() {
            match work {
                Work::Store(inputs) => {
                    for input in inputs {
                        store_inputs(&mut submitted, input, |x: &mut I| &mut x.reset);
                    }
                }
                Work::Present(frame) => {
                    let took = submitted.take().flatten().map(|i| i.frame);
                    shown.push((frame, took));
                }
            }
        }
        assert_eq!(shown, [(1, Some(1)), (2, Some(2)), (3, Some(3))]);
        // VODKA's store at the call, with the same order of calls: frame 1's
        // present (made late) would take frame 3's inputs.
        let mut pending = Vec::new();
        let mut submitted: Option<Option<I>> = None;
        for frame in 1..=3 {
            record_pending(&mut pending, list as usize, Some(I { frame, reset: false }));
            for input in take_pending(&mut pending, &[list]) {
                store_inputs(&mut submitted, input, |x: &mut I| &mut x.reset);
            }
        }
        assert_eq!(submitted.take().flatten().map(|i| i.frame), Some(3));
    }

    #[test]
    fn missed_upscale_invalidates_only_the_matching_submission() {
        use super::{This, record_pending, submit_pending};

        // Only addresses are compared. No command list or GPU resources are needed.
        let ids = [0u32; 3];
        let [a, b, unrelated]: [This; 3] = ids.each_ref().map(|id| std::ptr::from_ref(id).cast());
        let mut pending = Vec::new();
        let mut submitted = Some("previous");
        record_pending(&mut pending, a as usize, Some("stale"));
        record_pending(&mut pending, b as usize, Some("other"));
        record_pending(&mut pending, a as usize, None);
        submit_pending(&mut pending, &[unrelated], |input| submitted = input);
        assert_eq!(submitted, Some("previous"));
        submit_pending(&mut pending, &[b], |input| submitted = input);
        assert_eq!(submitted, Some("other"));
        submit_pending(&mut pending, &[a], |input| submitted = input);
        assert_eq!(submitted, None);
        assert!(pending.is_empty());

        // A later success on the same list supersedes a miss. Submission order wins.
        record_pending(&mut pending, a as usize, None);
        record_pending(&mut pending, a as usize, Some("recovered"));
        record_pending(&mut pending, b as usize, None);
        let mut events = Vec::new();
        submit_pending(&mut pending, &[b, a, b], |input| events.push(input));
        assert_eq!(events, [None, Some("recovered")]);
        assert!(pending.is_empty());
    }

    #[test]
    fn dlss_status_separates_configured_and_reported_frames() {
        assert_eq!(dlss_status(3, 1, None), "DLSS: taken at the title's next present. 4x requested, cap 2x.");
        let mut seen = 0;
        assert!(dlss_status(1, 3, Some(seen)).contains("waiting for samples"));
        // A reported 1 stays 1 even directly after rearming.
        for _ in 0..5 {
            seen = recent_presents(seen, true, Some((0, 1, 1)));
        }
        assert_eq!(dlss_status(1, 3, Some(seen)), "DLSS 2x configured, recent average 1.0x.");
        assert_eq!(
            dlss_status(3, 1, Some(seen)),
            "DLSS 2x configured, recent average 1.0x. 4x requested, cap 2x."
        );
        for _ in 0..4 {
            seen = recent_presents(seen, true, Some((0, 2, 1)));
        }
        assert!(dlss_status(1, 3, Some(seen)).ends_with("1.5x."));
        for _ in 0..4 {
            seen = recent_presents(seen, true, Some((0, 2, 1)));
        }
        assert!(dlss_status(1, 3, Some(seen)).ends_with("2.0x."));
    }

    #[test]
    fn reset_present_is_discarded_when_its_count_arrives() {
        let skip = AtomicBool::new(false);
        let mut history = 0;
        for (reset, count, expected) in [(false, 3, 3), (true, 3, 0), (false, 1, 0), (false, 3, 3)] {
            history = recent_presents(history, continuous_interval(&skip, reset), Some((0, count, 3)));
            assert_eq!(history, expected);
        }
    }

    #[test]
    fn dlss_status_discards_stale_and_unavailable_counts() {
        let prior = recent_presents(0, true, Some((0, 4, 3)));
        assert!(dlss_status(3, 3, Some(prior)).ends_with("4.0x."));
        assert_eq!(recent_presents(prior, false, Some((0, 4, 3))), 0);
        for invalid in [None, Some((1, 2, 1)), Some((0, 0, 1)), Some((0, 5, 3)), Some((0, u32::MAX, 1))] {
            assert_eq!(recent_presents(prior, true, invalid), 0);
        }
    }

    #[test]
    fn input_copy_pool_uses_only_idle_slots() {
        let pool: Vec<_> = (0..COPY_SLOTS).map(Arc::new).collect();
        let mut in_flight = pool.clone();
        assert_eq!(copy_slot(&pool[..COPY_SLOTS - 1], |_| true), Some(CopySlot::New));
        assert_eq!(copy_slot(&pool, |_| true), None);

        let last = COPY_SLOTS - 1;
        in_flight.pop();
        assert_eq!(copy_slot(&pool, |&key| key == last), Some(CopySlot::Reuse(last)));
        assert_eq!(copy_slot(&pool, |&key| key == 0), Some(CopySlot::Replace(last)));
    }
}
