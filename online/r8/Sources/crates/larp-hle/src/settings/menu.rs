//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). The menu takes the input
//! while open and through release of the closing press. Other held inputs
//! can delay handoff only briefly. Drawn by `larp_gpu::overlay`.

mod fov;
mod c21;
mod fenetre10;

use std::time::{Duration, Instant};

use larp_game::settings::{Page, Target, When};
use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone, advisor};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::{Pick, QUEUED, State, save_choice, state};
#[cfg(test)]
use super::file;

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// F7 switches the `first_person` option even when the menu is closed.
pub const FIRST_PERSON: u32 = 0x200;
/// Keep each host slot and the selected HID input distinct from Escape
/// until we compute navigation edges. Only the closing sources get a hold.
pub(crate) const PAD_BACK: u32 = 0x400;
pub(crate) const BACK_PADS: usize = 5;
pub(crate) const SCRIPT_BACK: u32 = PAD_BACK << BACK_PADS;
const BACK_SOURCES: u32 = BACK | SCRIPT_BACK | (((1 << BACK_PADS) - 1) * PAD_BACK);

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BackPads {
    pub held: u32,
    pub ids: [u64; BACK_PADS],
}

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// Bound the wait for neutral input after closing (#1078, @oVolkra's #1118).
const SWALLOW_MAX: Duration = Duration::from_secs(2);

const COLUMNS: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 2;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;

const PICTURE_PAGE: usize = 0;
const HDR_FX_PAGE: usize = 1;
const UNTESTED_PAGE: usize = 2;
const CONTROLS_PAGE: usize = 3;
const PAGE_COUNT: usize = 4;
/// The title bar's tabs, each with its column. The advisor's alerts send the
/// player to `HDR & FX` by that name.
const PAGE_NAMES: [(u16, &str); PAGE_COUNT] =
    [(26, "IMAGE"), (34, "HDR & FX"), (45, "EXPÉRIMENTAL"), (62, "COMMANDES")];

const AIM_SENS_STEPS: &[f32] = &[
    0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050,
    0.0060,
];

const STICK_SENS_STEPS: &[f32] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

#[derive(Clone, Copy, Debug)]
enum ControlRow {
    AimSensitivity,
    StickSensitivity,
    InvertY,
    SprintMode,
    KeyboardDriving,
    VehicleAutoCenter,
    NativeActions,
    WheelWeaponSwitch,
    AutoPadLayout,
    PromptStyle,
    Bind(usize),
    ResetDefaults,
}

fn control_rows() -> Vec<ControlRow> {
    let mut rows = vec![
        ControlRow::AimSensitivity,
        ControlRow::StickSensitivity,
        ControlRow::InvertY,
        ControlRow::SprintMode,
        ControlRow::KeyboardDriving,
        ControlRow::VehicleAutoCenter,
        ControlRow::NativeActions,
        ControlRow::WheelWeaponSwitch,
        ControlRow::AutoPadLayout,
        ControlRow::PromptStyle,
    ];
    for i in 0..mnk::CONTROLS.len() {
        rows.push(ControlRow::Bind(i));
    }
    rows.push(ControlRow::ResetDefaults);
    rows
}

fn nearest_idx(steps: &[f32], cur: f32) -> usize {
    steps
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - cur).abs().total_cmp(&(*b - cur).abs()))
        .map_or(0, |(i, _)| i)
}

#[derive(Debug)]
struct Rebind {
    control_idx: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
    /// A key already down when capture starts is not the player's next press.
    ignored: Vec<u8>,
}

impl Rebind {
    fn next_key(&mut self, raw_vks: &[u8]) -> Option<u8> {
        self.ignored.retain(|key| raw_vks.contains(key));
        let mut fresh = raw_vks.iter().copied().filter(|vk| *vk != 0 && !self.ignored.contains(vk));
        fresh.clone().find(|&vk| !matches!(vk, 0x10..=0x12 | 0xA0..=0xA5)).or_else(|| fresh.next())
    }
}

struct CloseHold {
    /// Only closing buttons held continuously since close can outlast the deadline.
    sources: u32,
    deadline: Instant,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT],
    top: [usize; PAGE_COUNT],
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default on settings pages).
    edit: Option<usize>,
    /// One pointer target at a time, shared by sharpness and, on HDR & FX, FOV.
    slider: Option<fov::Slider>,
    /// While listening for a key or Mouse1..Mouse5 click to rebind.
    rebind: Option<Rebind>,
    /// What was held at the last poll.
    held: u32,
    back_ids: [u64; BACK_PADS],
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    swallow: Option<CloseHold>,
    /// A line for the next panel (status / feedback note).
    note: Option<String>,
    /// The advisor's generation the `Limiter:` row was drawn at
    /// (`larp_gpu::overlay::advisor::generation`).
    limiter_seen: u64,
    /// HNH: the same menu in the window of the mod menu (`fenetre10`), instead of the panel.
    f10: fenetre10::F10,
}

/// Split `[picture]` only in F10. New settings stay on Picture unless routed here.
fn picture_page(key: &str) -> usize {
    match key {
        "hdr" | "hdr_peak_brightness" | "hdr_black_level" | "hdr_brightness" | "hdr_paper_white"
        | "gamma" | "first_person" | "first_person_fov" | "depth_of_field" | "vignette"
        | "aim_vignette" | "dark_edges" | "heat_haze" | "motion_blur" | "motion_blur_limit"
        | "motion_blur_scale" | "scaling_mode" | "taa" | "sync_interval" | "rain_fix"
        | "panel_scale" | "perf_alerts" => HDR_FX_PAGE,
        _ => PICTURE_PAGE,
    }
}

/// Visible option indices in the settings table's order.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    (0..s.opts.len())
        .filter(|&i| {
            let def = s.opts[i].def;
            if def.at_launch() || def.ini_only() {
                return false;
            }
            match def.page {
                Page::Picture => picture_page(def.key) == page,
                Page::Untested => page == UNTESTED_PAGE,
            }
        })
        .collect()
}

fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// HNH: DLSS frame generation chosen now comes with the next start ([`c21::at_next_start`]).
pub(super) fn generation_at_next_start() -> bool {
    c21::at_next_start()
}

/// Hide Native when the active profile, output or backend cannot use it.
/// Recheck on confirmation too, in case the backend changed while editing.
fn hidden(def: &larp_game::settings::Setting, index: usize) -> bool {
    if def.target==Target::FrameGenerator {
        return c21::hidden_provider(pick(index).map(|i| def.choices[i].value));
    }
    if def.target==Target::FrameGeneration {
        return pick(index).is_some_and(|i|c21::hidden(def.choices[i].value as u32));
    }
    matches!(def.target, Target::UpscalerScale)
        && pick(index).is_some_and(|i| def.choices[i].value == 1.0)
        && !larp_gpu::dlss::native_available()
}

/// The next choice from `from` by `step` (1 or `n - 1`) of `n`, past those
/// the menu leaves out.
fn step_choice(def: &larp_game::settings::Setting, from: usize, step: usize, n: usize) -> usize {
    let mut at = from;
    for _ in 0..n {
        at = (at + step) % n;
        if !hidden(def, at) {
            break;
        }
    }
    at
}

/// The menu's share of a poll of the input (without raw keyboard keys).
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding).
/// Returns true if the title is to get no input from this poll.
pub fn input_with_keys(held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    input_with_pad_ids(held, anything, raw_vks, [0; BACK_PADS]).0
}

/// Return full capture and the individual closing presses still hidden
/// from gameplay together, using the same poll and connection identities.
pub(crate) fn input_with_pad_ids(held: u32, anything: bool, raw_vks: &[u8], ids: [u64; BACK_PADS]) -> (bool, u32) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return (false, 0);
    };
    let taken = poll_with_pad_ids(s, held, anything, raw_vks, ids);
    (taken, s.menu.swallow.as_ref().map_or(0, |hold| hold.sources))
}

fn poll_with_pad_ids(s: &mut State, held: u32, anything: bool, raw_vks: &[u8], ids: [u64; BACK_PADS]) -> bool {
    // Retire a replaced connection permanently, even if it returns during grace.
    // Leave the navigation mask alone so uninterrupted B is still one Back edge.
    if let Some(hold) = &mut s.menu.swallow {
        for (slot, (&old, &new)) in s.menu.back_ids.iter().zip(&ids).enumerate() {
            if old != new {
                hold.sources &= !(PAD_BACK << slot);
            }
        }
    }
    s.menu.back_ids = ids;
    poll(s, held, anything, raw_vks)
}

fn poll(s: &mut State, held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    fenetre10::releve(s);
    // Switching between Escape and B without releasing both is still one
    // Back action, but a different button must not prolong the closing press.
    let escape_pressed = held & BACK != 0 && s.menu.held & BACK == 0;
    let mut pressed = held & !s.menu.held & !BACK_SOURCES;
    if held & BACK_SOURCES != 0 && s.menu.held & BACK_SOURCES == 0 {
        pressed |= BACK;
    }
    s.menu.held = held;

    // F10 is reserved even while waiting for Enter/A to go up or capturing
    // a new binding. Neither a stuck key nor a simultaneous click can trap it.
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close_with(s, TOGGLE);
        } else {
            s.menu.open = true;
            s.menu.swallow = None;
            show(s);
        }
        return true;
    }

    // While listening for a rebind, capture the next keyboard key or Mouse1..Mouse5 click.
    if s.menu.open
        && let Some(rb) = &mut s.menu.rebind
    {
        // A fresh Escape cancels even on the exact poll that releases
        // Enter/A. Otherwise it becomes an ignored key and a later click
        // or keystroke can silently save a binding.
        if rb.wait_release && !escape_pressed {
            mnk::set_capturing_rebind(false);
            let _ = mnk::take_rebind_mouse_vk();
            if held & CONFIRM == 0 {
                rb.wait_release = false;
                rb.ignored.extend_from_slice(raw_vks);
                mnk::set_capturing_rebind(true);
            }
            return true;
        }
        let mouse = mnk::take_rebind_mouse_vk();
        let key_vk = if escape_pressed { Some(0x1b) } else { mouse.or_else(|| rb.next_key(raw_vks)) };
        if let Some(vk) = key_vk {
            mnk::set_capturing_rebind(false);
            let meta = mnk::CONTROLS[rb.control_idx];
            // The next poll uses rising edges against this poll's held mask.
            // The captured key cannot navigate or repeat until pressed again.
            s.menu.rebind = None;
            s.menu.repeat = None;
            if vk == 0x1B /* Esc */ {
                s.menu.note = Some("Rebind cancelled.".to_owned());
            } else if vk == 0x2E /* Delete */ {
                s.menu.note = Some(match mnk::set_binding(meta.key, None) {
                    Ok(path) => format!(
                        "Cleared {} (saved {}).",
                        meta.label,
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Cleared {}, could not save ({e}).", meta.label),
                });
            } else {
                let name = mnk::vk_name(vk);
                s.menu.note = Some(match mnk::set_binding(meta.key, Some(vk)) {
                    Ok(path) => format!(
                        "Bound {} -> {name} ({}).",
                        meta.label,
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not bind {} -> {name} ({e}).", meta.label),
                });
            }
            show(s);
        }
        return true;
    }

    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        change(s, o, Some(usize::from(!crate::firstperson::on())));
        if s.menu.open {
            show(s);
        }
    }
    if !s.menu.open {
        if let Some(hold) = &mut s.menu.swallow {
            hold.sources &= held;
            if anything && Instant::now() < hold.deadline {
                return true;
            }
            // The grace period is bounded even if Escape, F10 or a single
            // pad's B never comes up. GameInput filters just those sources.
            if hold.sources == 0 {
                s.menu.swallow = None;
            }
        }
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if fenetre10::agir(s, act, pressed, raw_vks) {
        return true;
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    } else if fov::mouse(s) || s.menu.limiter_seen != advisor::generation() {
        // The `Limiter:` row follows the advisor's samples (twice a
        // second at most, only when its text changed).
        show(s);
    }
    true
}

fn close(s: &mut State) {
    close_with(s, BACK_SOURCES);
}

fn close_with(s: &mut State, sources: u32) {
    fenetre10::fermer(s);
    fov::cancel(s);
    s.menu.slider = None;
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.rebind = None;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = Some(CloseHold {
        sources: s.menu.held & sources,
        deadline: Instant::now() + SWALLOW_MAX,
    });
    overlay::hide();
}

fn control_choice_count(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => AIM_SENS_STEPS.len(),
        ControlRow::StickSensitivity => STICK_SENS_STEPS.len(),
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::AutoPadLayout
        | ControlRow::WheelWeaponSwitch => 2,
        ControlRow::SprintMode => mnk::SprintMode::ALL.len(),
        ControlRow::VehicleAutoCenter => 3,
        ControlRow::PromptStyle => mnk::PromptMode::ALL.len(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_current_idx(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => nearest_idx(AIM_SENS_STEPS, mnk::aim_sensitivity()),
        ControlRow::StickSensitivity => nearest_idx(STICK_SENS_STEPS, mnk::stick_sensitivity()),
        ControlRow::InvertY => usize::from(mnk::invert_y()),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .iter()
            .position(|&m| m == mnk::sprint_mode())
            .unwrap_or(0),
        ControlRow::KeyboardDriving => usize::from(mnk::keyboard_driving_setting()),
        ControlRow::VehicleAutoCenter => match mnk::vehicle_auto_center_mode() {
            AutoCenterMode::Off => 0,
            AutoCenterMode::Auto => 1,
            AutoCenterMode::On => 2,
        },
        ControlRow::NativeActions => usize::from(mnk::native_actions_enabled()),
        ControlRow::WheelWeaponSwitch => usize::from(mnk::wheel_weapon_switch_enabled()),
        ControlRow::AutoPadLayout => usize::from(mnk::auto_pad_layout_enabled()),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .iter()
            .position(|&m| m == mnk::prompt_mode())
            .unwrap_or(0),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_choice_text(row: ControlRow, idx: usize) -> String {
    match row {
        ControlRow::AimSensitivity => {
            format!("{:.4}", AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)])
        }
        ControlRow::StickSensitivity => {
            format!("{:.3}", STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)])
        }
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::AutoPadLayout
        | ControlRow::WheelWeaponSwitch => {
            if idx != 0 { "on" } else { "off" }.to_owned()
        }
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::VehicleAutoCenter => match idx {
            0 => "off",
            1 => "auto (1.5s)",
            _ => "on",
        }
        .to_owned(),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => String::new(),
    }
}

fn apply_control_choice(s: &mut State, row: ControlRow, idx: usize) {
    let file_label = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("bindings.ini")
            .to_owned()
    };
    let res = match row {
        ControlRow::AimSensitivity => {
            let v = AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)];
            mnk::set_aim_sensitivity(v).map(|p| format!("AimSensitivity -> {v:.4} ({})", file_label(&p)))
        }
        ControlRow::StickSensitivity => {
            let v = STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)];
            mnk::set_stick_sensitivity(v).map(|p| format!("Sensitivity -> {v:.3} ({})", file_label(&p)))
        }
        ControlRow::InvertY => {
            let on = idx != 0;
            mnk::set_invert_y(on).map(|p| {
                format!("InvertY -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_sprint_mode(mode)
                .map(|p| format!("SprintMode -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::KeyboardDriving => {
            let on = idx != 0;
            mnk::set_keyboard_driving(on).map(|p| {
                format!("KeyboardDriving -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::VehicleAutoCenter => {
            let mode = match idx {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            };
            mnk::set_vehicle_auto_center_mode(mode)
                .map(|p| format!("VehicleAutoCenter -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::NativeActions => {
            let on = idx != 0;
            mnk::set_native_actions_enabled(on).map(|p| {
                format!("NativeActions -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::WheelWeaponSwitch => {
            let on = idx != 0;
            mnk::set_wheel_weapon_switch_enabled(on).map(|p| {
                format!(
                    "WheelWeaponSwitch -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::AutoPadLayout => {
            let on = idx != 0;
            mnk::set_auto_pad_layout(on).map(|p| {
                format!("AutoPadLayout -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_prompt_mode(mode).map(|p| {
                format!("Prompts -> {} (next start, {})", mode.as_str(), file_label(&p))
            })
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return,
    };
    s.menu.note = Some(match res {
        Ok(msg) => msg,
        Err(e) => format!("Could not save bindings.ini ({e})."),
    });
}

fn act_on_controls(s: &mut State, act: u32) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let Some(&row) = list.get(at) else { return };
    s.menu.note = None;

    if let Some(e) = s.menu.edit {
        let n = control_choice_count(row).max(1);
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            apply_control_choice(s, row, e);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }

    if act & UP != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (s.menu.page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (s.menu.page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() {
            s.menu.note = Some("Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).".to_owned());
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true, ignored: Vec::new() });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => format!(
                        "Reset controls to defaults ({}).",
                        p.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not reset bindings.ini ({e})."),
                });
            }
            _ => s.menu.edit = Some(control_current_idx(row)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }

    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        act_on_controls(s, act);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let def = s.opts[o].def;
        if matches!(def.target, Target::FirstPersonFov | Target::Sharpening) {
            fov::adjust(s, o, e, act);
            return;
        }
        let n = def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some(step_choice(def, e, n - 1, n));
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some(step_choice(def, e, 1, n));
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            if let Err(why)=c21::validate(s,o,pick(e)){
                s.menu.note=Some(why.into());
            } else if !hidden(def, e) {
                change(s, o, pick(e));
            }
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(format!(
                    "Fixed by {var} in the environment: not changed here."
                ))
            }
            None => {
                let opt = &s.opts[o];
                let current = index(opt.wanted);
                // A saved Native may have come from a different profile.
                // Open on the effective choice without overwriting the file.
                s.menu.edit = Some(if hidden(opt.def, current) {
                    if opt.def.target==Target::FrameGeneration { index(Some(0)) }
                    else if opt.def.target==Target::FrameGenerator {
                        index(opt.def.choices.iter().position(|c| c.text == "fsr"))
                    }
                    else {index(opt.def.choices.iter().position(|c| c.text == "quality"))}
                } else {
                    current
                });
            }
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
pub(super) fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    let text = to.map_or("default", |i| def.choices[i].text);
    if let Err(e) = save_choice(&s.path, &mut s.file, def, text) {
        // Restore the committed live value when a slider save fails.
        if matches!(def.target, Target::FirstPersonFov | Target::Sharpening) {
            super::ours(def.target, opt.written());
        }
        s.menu.note = Some("Could not save settings.ini. Check file access and try again.".into());
        tracing::warn!(path = %s.path.display(), %e, "settings: menu choice not saved");
        return;
    }
    opt.wanted = to;
    let saved = format!("written to {}", s.path.display());
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("Direct", Tone::Now),
        When::Reset => ("Rechargement", Tone::Now),
        When::Start(_) => ("Au démarrage", Tone::Later),
    }
}

fn title_bar(page: usize) -> Row {
    let mut title = vec![
        span(1, "HNH", Tone::Now),
        span(6, "RÉGLAGES", Tone::Heading),
        span(16, "/ F10", Tone::Later),
    ];
    for (i, (column, name)) in PAGE_NAMES.into_iter().enumerate() {
        title.push(span(column, name, if i == page { Tone::Value } else { Tone::Dim }));
    }
    row(Band::Title, title)
}

// UI aliases only. Keep the engine's settings, identifiers and stored
// choices untouched, including unknown options from a newer profile.
fn display_label(label: &str) -> &str {
    match label {
        "Resolution" => "Résolution",
        "Window mode" => "Mode d'affichage",
        "HDR peak brightness" => "HDR, luminosité maximale",
        "HDR black level" => "HDR, niveau des noirs",
        "HDR brightness" => "HDR, luminosité générale",
        "HDR HUD brightness" => "HDR, luminosité de l'interface",
        "Fluidite" => "Fluidité",
        "Frame-rate cap" => "Limite de FPS",
        "Upscaler" => "Reconstruction",
        "Upscaler mode" => "Qualité de reconstruction",
        "Nettete" => "Netteté",
        "Filtre de nettete DLSS" => "Filtre de netteté DLSS",
        "Lumieres" => "Lumières",
        "Lumiere et reflets ultra" => "Lumière et reflets ultra",
        "Textures au loin" => "Textures loin et en biais",
        "Weather changes" => "Changements de temps",
        "Rain and storms" => "Pluie et orages",
        "Neural Rendering (DLSS 5)" => "Rendu neuronal (DLSS 5)",
        "Neural Rendering resolution" => "Résolution du rendu neuronal",
        "Frame generation" => "Génération d'images",
        "Frame generator" => "Générateur d'images",
        "Reflex 2 Frame Warp" if larp_gpu::framewarp::a_nous() => fenetre10::textes::CAMERA[0].1,
        "Frame Warp reach" if larp_gpu::framewarp::a_nous() => fenetre10::textes::CAMERA[1].1,
        "Reflex 2 Frame Warp" => "Reflex 2 Frame Warp (test)",
        "Frame Warp reach" => "Portée de Frame Warp",
        "Texture detail" => "Qualité des textures",
        "Depth of field" => "Profondeur de champ",
        "First-person view" => "Vue à la première personne",
        "First-person FOV" => "Champ de vision",
        "Vignette" => "Vignettage",
        "Aim and speed vignette" => "Vignettage en visée et vitesse",
        "Dark screen edges" => "Bords de l'écran assombris",
        "Heat haze" => "Effet de chaleur",
        "Draw distance scale" => "Distance d'affichage",
        "Crowd density" => "Densité de la foule",
        "Traffic density" => "Densité du trafic",
        "Render scale (title's)" => "Échelle de rendu du jeu",
        "Temporal anti-aliasing" => "Anticrénelage temporel",
        "Motion blur" => "Flou de mouvement",
        "Motion blur limit" => "Limite du flou de mouvement",
        "Motion blur scale" => "Intensité du flou",
        "Sync interval" => "Intervalle de synchronisation",
        "Rain Fix override (F10)" => "Correction de la pluie (F10)",
        "Performance overlay size" => "Taille du compteur FPS",
        "Sound" => "Son",
        // The advisor's alerts name it `Perf Alerts`.
        "Perf Alerts" => "Alertes FPS (Perf Alerts)",
        _ => label,
    }
}

fn display_help<'a>(label: &str, fallback: &'a str) -> &'a str {
    match label {
        "Resolution" => "Choisissez la taille de l'image de sortie. La résolution interne dépend aussi de la reconstruction.",
        "Window mode" => "Sans bordure occupe tout l'écran. En fenêtre, vous pouvez déplacer le jeu. Alt + Entrée change de mode.",
        "HDR10" => "Sortie HDR10 en BT.2020 PQ. Activez le HDR dans Windows. Sinon, le jeu conserve la sortie SDR.",
        "HDR peak brightness" => "Luminosité des points les plus clairs en HDR, en nits. Indiquez le maximum de votre écran. Le jeu utilise 1000 par défaut.",
        "HDR black level" => "Profondeur des ombres en HDR. Une valeur basse donne des noirs plus profonds. Le jeu utilise 50 par défaut.",
        "HDR brightness" => "Luminosité générale de l'image en HDR. Les points clairs restent sous la luminosité maximale. Le jeu utilise 50 par défaut.",
        "HDR HUD brightness" => "Luminosité du HUD, des menus du jeu et des panneaux F9 et F10 en HDR, en nits. Valeur par défaut · 150.",
        "Frame-rate cap" => "Cible de FPS du jeu. Règle l'intervalle entre deux images et le pas minimum de l'horloge du jeu.",
        "Upscaler" => "Le jeu utilise TAAU par défaut. Choisissez DLSS, FSR ou XeSS pour modifier la résolution interne.",
        "Upscaler mode" => "Par défaut, Qualité sur Series S et Performance sur Series X. Natif utilise DLAA avec DLSS, en test sur Series S jusqu'en 1440p.",
        "Couleurs" => "Couleurs de la scène, pas de l'interface. Réaliste : l'image d'un bon appareil. Naturel : sans voile gris. Vif : soleil. Cinéma : film.",
        "Force des couleurs" => "De 0 % (les couleurs du jeu) à 100 % (le style entier). Sans effet quand Couleurs vaut Origine.",
        "Lumieres" => "Lampes, phares et néons rayonnent autour d'eux, surtout la nuit. Douces : un peu. Intenses : beaucoup. Va avec toutes les Couleurs.",
        "Ambiance selon le temps" => "Soleil, heure dorée, nuit, couvert, brume, pluie, orage : chacun sa lumière, en fondu avec la météo du jeu. Marquée : plus fort.",
        "Lumiere et reflets ultra" => "Seulement si Lumière indirecte est sur Ultra. Allégée : lumière un peu plus douce. Très allégée : reflets moins fins, comme la console.",
        "Textures au loin" => "Routes et murs plus nets de loin et en biais (filtrage anisotrope). 16x partout : aussi les marquages, les affiches et les enseignes.",
        "Fluidite" => "Régulière : une image finie trop tôt attend son heure, les images générées sont mieux espacées. Environ 4 % d'images en moins.",
        "Tenir la cadence" => "En ville, si le calcul du jeu est trop long : un peu moins de passants et de voitures, jusqu'à la moitié. Vos choix ne changent pas.",
        "Filtre de nettete DLSS" => "RCAS limite les halos et le bruit. CAS renforce le contraste local. Comparez les deux à netteté égale.",
        "Ray Reconstruction" => "Remplace le DLSS ordinaire : même agrandissement, avec moins de bruit dans les reflets et les ombres. Plus lourd. Demande DLSS.",
        "Neural Rendering (DLSS 5)" => "Désactivé par défaut. Demande un upscaler et ses modules. RTX 50 · NGX signé par NVIDIA. RTX 20, 30 et 40 · openNR vérifié.",
        "Neural Rendering resolution" => "Résolution de travail du modèle. La baisser allège la carte et réduit les détails fins. La résolution affichée ne change pas.",
        "Frame generation" => "Ajoute des images entre celles du jeu. Choisissez d'abord le générateur. F9 distingue les FPS réels des FPS affichés.",
        "Frame generator" => "DLSS-G sur RTX compatible, FSR ×2 ou XeSS selon le GPU et les modules installés. XeSS nécessite un redémarrage.",
        "NVIDIA Reflex" => "Synchronise le début du travail CPU avec le GPU pour réduire la latence. Boost maintient une fréquence GPU élevée.",
        "Reflex 2 Frame Warp" if larp_gpu::framewarp::a_nous() => fenetre10::textes::CAMERA_AIDE[0].1,
        "Frame Warp reach" if larp_gpu::framewarp::a_nous() => fenetre10::textes::CAMERA_AIDE[1].1,
        "Reflex 2 Frame Warp" => "Expérimental. Recale la vue 3D sur la visée, sans déplacer le HUD. RTX, nvngx_latewarp.dll et upscaler requis. Pas avec FSR ou XeSS FG.",
        "Frame Warp reach" => "Degrés dont une image peut tourner, moins en 3e personne, en véhicule ou à faible FPS. Au-delà de 1.9, les bords bavent davantage.",
        "Texture detail" => "Diminue le niveau de détail des textures chargées à toute distance pour réduire la VRAM. Surveillez la mémoire avec F9.",
        "Depth of field" => "Expérimental. Désactivez le flou de profondeur pour garder toute l'image nette.",
        "First-person view" => "Vue depuis le personnage à pied et en véhicule. F7 change de vue. Version 1.0.2.1 uniquement.",
        "First-person FOV" => "Ajustez le champ de vision horizontal de base au format 16/9. Le zoom reste disponible.",
        "Vignette" => "Expérimental. Désactiver le vignettage éclaircit les coins mais peut ralentir la passe finale.",
        "Aim and speed vignette" => "Expérimental, version 1.0.2.1. Désactivez pour garder les coins clairs et une exposition stable en visée et à grande vitesse.",
        "Dark screen edges" => "Expérimental. Désactivez pour éclaircir les bords. Réactivez ce réglage si des blocs carrés apparaissent.",
        "Heat haze" => "Expérimental. Désactivez pour retirer les déformations de chaleur tout en conservant le ciel et l'atmosphère.",
        "Draw distance scale" => "Réduire la portée de l'herbe et des objets allège le travail du processeur. Sous 100 %, davantage de petits objets disparaissent.",
        "Crowd density" => "Densité des piétons et des scènes ambiantes, de 0 à 150 %. Une valeur basse allège la simulation et le rendu. Version 1.0.2.1.",
        "Traffic density" => "Densité des véhicules en circulation et en stationnement, de 0 à 150 %. Une valeur basse allège la simulation. Version 1.0.2.1.",
        "Weather changes" => "100 % : comme le jeu. 200 % : le temps change deux fois plus souvent. L'heure, les missions et la sauvegarde ne changent pas.",
        "Rain and storms" => "Leur part du temps qu'il fait. 100 % : comme le jeu. 200 % : deux fois plus. Les missions gardent le temps qu'elles ont choisi.",
        "Render scale (title's)" => "Définit la taille du rendu interne du jeu. DLSS et FSR utilisent leur propre échelle de rendu.",
        "Temporal anti-aliasing" => "Une valeur de 0 désactive l'anticrénelage temporel. Le jeu utilise 1 par défaut.",
        "Motion blur" => "Active ou désactive le flou de mouvement du jeu.",
        "Motion blur limit" => "Limite la longueur du flou de mouvement. Valeur par défaut du jeu · 16.",
        "Motion blur scale" => "Multiplie la longueur du flou de mouvement. Valeur par défaut du jeu · 1.",
        "Gamma" => "Modifie la luminosité des tons moyens. La valeur 15 du jeu correspond à un gamma de 2,4.",
        "Sync interval" => "Nombre de rafraîchissements par image. Cette valeur détermine la cadence uniquement quand la limite de FPS vaut 0.",
        "Rain Fix override (F10)" => "Par défaut, suit le launcher. Activé ou Désactivé le remplace aussitôt. Missions et cinématiques gardent leur propre pluie.",
        "Perf Alerts" => "Auto signale un manque de VRAM, de mémoire ou des shaders en cours, F11 masque. Toujours affiche en haut ce qui limite les FPS.",
        "Performance overlay size" => "Règle la taille du compteur F9. Les grandes tailles sont réduites si nécessaire pour tenir à l'écran.",
        "Sound" => "Casque : les 12 voies du jeu autour de la tête. Enceintes : plus de graves, voix plus claires. Explosions retenues en douceur.",
        _ => fallback,
    }
}

fn display_value(text: String) -> String {
    match text.as_str() {
        "on" => "Activé".into(),
        "off" => "Désactivé".into(),
        "title" => "Jeu".into(),
        "default" => "Défaut".into(),
        "always" => "Toujours".into(),
        "max fps" => "Maximum d'images".into(),
        "regular" => "Régulière".into(),
        "quality" => "Qualité".into(),
        "balanced" => "Équilibré".into(),
        "performance" => "Performance".into(),
        "native" => "Natif".into(),
        "original" => "Origine".into(),
        "natural" => "Naturel".into(),
        "vivid" => "Vif".into(),
        "cinema" => "Cinéma".into(),
        "realistic" => "Réaliste".into(),
        "soft" => "Douces".into(),
        "intense" => "Intenses".into(),
        "real" => "Réelle".into(),
        "strong" => "Marquée".into(),
        "lighter" => "Allégée".into(),
        "16x all" => "16x partout".into(),
        "lightest" => "Très allégée".into(),
        "headphones" => "Casque".into(),
        "speakers" => "Enceintes".into(),
        "ultra quality" => "Ultra qualité".into(),
        "ultra performance" => "Ultra performance".into(),
        "Game Default (TAAU)" => "Jeu (TAAU)".into(),
        "dlss" => "DLSS".into(),
        "fsr" => "FSR".into(),
        "xess" => "XeSS".into(),
        _ if text.starts_with("default (") => format!("Défaut {}", &text[8..]),
        _ if text.starts_with("title (") => format!("Jeu {}", &text[6..]),
        _ => text,
    }
}

/// Where the limiter row's text starts: after its label, the text has
/// [`advisor::SUMMARY_MOST`] columns.
const LIMITER_AT: u16 = 10;

/// What limits the frame rate now (`larp_gpu::overlay::advisor`), under
/// the title on every page, so opening F10 says what to change.
fn limiter_row() -> Row {
    let (text, tone) = advisor::limiter();
    row(Band::Plain, vec![span(1, "Limite :", Tone::Dim), span(LIMITER_AT, text, tone)])
}

fn control_row_view(r: ControlRow) -> (&'static str, String, &'static str, &'static str) {
    match r {
        ControlRow::AimSensitivity => (
            "Sensibilité de visée",
            format!("{:.4}", mnk::aim_sensitivity()),
            "now",
            "Sensibilité native de la souris en radians par impulsion. Ajustez avec [ et ].",
        ),
        ControlRow::StickSensitivity => (
            "Sensibilité du stick",
            format!("{:.3}", mnk::stick_sensitivity()),
            "now",
            "Vitesse de la souris quand elle pilote le stick droit, y compris dans la roue des armes.",
        ),
        ControlRow::InvertY => (
            "Inverser l'axe vertical",
            if mnk::invert_y() { "on" } else { "off" }.to_owned(),
            "now",
            "Inverse le mouvement vertical de la souris en visée directe.",
        ),
        ControlRow::SprintMode => (
            "Mode de sprint",
            mnk::sprint_mode().as_str().to_owned(),
            "now",
            "Sprint automatique. Tap répète A, holda maintient A, click/hold utilise le stick gauche.",
        ),
        ControlRow::KeyboardDriving => (
            "Conduite au clavier",
            if mnk::keyboard_driving_setting() { "on" } else { "off" }.to_owned(),
            "now",
            "W/S accélérer et freiner, Maj/Ctrl incliner, Espace frein à main ou saut, Q/E pivoter, G changer de rapport. F5 active la conduite.",
        ),
        ControlRow::VehicleAutoCenter => (
            "Recentrage en véhicule",
            match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => "off",
                AutoCenterMode::Auto => "auto (1.5s)",
                AutoCenterMode::On => "on",
            }
            .to_owned(),
            if crate::vehicle::auto_center_hook_active() { "now" } else { "next start" },
            "En automatique, la caméra attend 1,5 s après un mouvement de souris. F8 change de mode.",
        ),
        ControlRow::NativeActions => (
            "Actions PC natives",
            if mnk::native_actions_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "Molette pour les armes, H phares, G lancer rapide, X épaule, Ctrl plonger, clic droit viser en voiture.",
        ),
        ControlRow::WheelWeaponSwitch => (
            "Changer d'arme à la molette",
            if mnk::wheel_weapon_switch_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "La molette change d'arme à pied et de sélection dans la roue. Le zoom de la carte et les menus restent inchangés.",
        ),
        ControlRow::AutoPadLayout => (
            "Disposition automatique",
            if mnk::auto_pad_layout_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "Adapte les touches à pied à la manette. Désactivez pour utiliser vos affectations.",
        ),
        ControlRow::PromptStyle => (
            "Icônes de commandes",
            mnk::prompt_mode().as_str().to_owned(),
            "next start",
            "Choisissez les icônes du clavier, de la Xbox ou de la PlayStation. Auto utilise les touches de bindings.ini.",
        ),
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            (m.label, mnk::format_binding(m.key), "rebind", m.about)
        }
        ControlRow::ResetDefaults => (
            "Réinitialiser les commandes",
            "Entrée".to_owned(),
            "now",
            "Rétablit les paramètres et touches d'origine du clavier et de la souris dans bindings.ini.",
        ),
    }
}

fn show_controls(s: &State) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let top = s.menu.top[CONTROLS_PAGE];
    let mut rows = Vec::new();
    rows.push(title_bar(CONTROLS_PAGE));
    rows.push(limiter_row());
    rows.push(row(
        Band::Plain,
        vec![
            span(2, "Clavier et souris", Tone::Heading),
            span(24, "Utilisez le profil Classique en jeu", Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Now),
        ],
    ));
    rows.push(rule());

    for slot in 0..VISIBLE {
        let Some(&item) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let selected = top + slot == at;
        let (label, value, when, _) = control_row_view(item);
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let (when, when_tone) = match when {
            "next start" => ("Au démarrage", Tone::Later),
            "rebind" => ("Affecter", Tone::Dim),
            _ => ("Direct", Tone::Now),
        };
        let mut spans = vec![span(LABEL_AT, label, label_tone)];
        if selected && s.menu.rebind.is_some() {
            spans.push(span(VALUE_AT, "[ Appuyez... ]", Tone::Later));
            spans.push(span(WHEN_AT, "En attente", Tone::Later));
        } else if let Some(e) = s.menu.edit.filter(|_| selected) {
            spans.push(span(VALUE_AT, format!("< {} >", display_value(control_choice_text(item, e))), Tone::Value));
            spans.push(span(WHEN_AT, when, when_tone));
        } else {
            spans.push(span(VALUE_AT, if matches!(item, ControlRow::Bind(_)) { value } else { display_value(value) }, Tone::Value));
            spans.push(span(WHEN_AT, when, when_tone));
        }
        rows.push(row(if selected { Band::Selected } else { Band::Plain }, spans));
    }

    rows.push(rule());
    let about_text = list.get(at).map_or("", |&item| control_row_view(item).3);
    let mut about = wrap(about_text, (COLUMNS - 2) as usize);
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }

    let effect_text = if s.menu.rebind.is_some() {
        "Appuyez sur une touche ou un bouton de souris (1 à 5). Échap annule, Suppr efface.".to_owned()
    } else if let Some(ControlRow::Bind(i)) = list.get(at).copied() {
        format!("Par défaut · {}. Toute modification est enregistrée dans bindings.ini.", mnk::CONTROLS[i].default_text)
    } else {
        "Réglages enregistrés dans bindings.ini. F5 déplacement, F6 curseur, F8 recentrage, [ et ] sensibilité.".to_owned()
    };
    let mut effect = wrap(&effect_text, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(
            Band::Plain,
            vec![span(1, line, if s.menu.rebind.is_some() { Tone::Later } else { Tone::Now })],
        ));
    }

    let status = s.menu.note.clone().unwrap_or_else(|| match mnk::bindings_path() {
        Some(p) => format!("Fichier · {}", p.display()),
        None => "Clavier et souris inactifs. Vérifiez LARP_MNK, Enabled et bindings.ini.".to_owned(),
    });
    let max_status = (COLUMNS - 2) as usize;
    let status = if status.chars().count() > max_status {
        let tail: String = status
            .chars()
            .rev()
            .take(max_status - 3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("...{tail}")
    } else {
        status
    };
    rows.push(row(Band::Plain, vec![span(1, status, Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.rebind.is_some() {
        "Touche ou souris 1-5     Échap annuler     Suppr effacer"
    } else if s.menu.edit.is_some() {
        "G/D choisir     A/Entrée valider     B/Échap annuler"
    } else {
        "Haut/Bas ligne   G/D onglet   Entrée modifier   Échap ou F10 fermer"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &mut State) {
    if fenetre10::montrer(s) {
        return;
    }
    let page = s.menu.page;
    s.menu.limiter_seen = advisor::generation();
    let mut previous = s.menu.slider.take();
    if page == CONTROLS_PAGE {
        show_controls(s);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let clarity = list.get(at).is_some_and(|&o| {
        s.opts[o].def.target == Target::Sharpening && s.opts[o].env.is_none()
    });
    let mut rows = Vec::new();
    rows.push(title_bar(page));
    rows.push(limiter_row());
    let about_page = match page {
        PICTURE_PAGE => "Image et performances",
        HDR_FX_PAGE => "HDR, caméra et effets",
        UNTESTED_PAGE => "Effets non vérifiés sur ce PC",
        _ => unreachable!("Controls has its own panel"),
    };
    rows.push(row(
        Band::Plain,
        vec![
            span(LABEL_AT, about_page, Tone::Heading),
            span(VALUE_AT, "Valeur", Tone::Dim),
            span(WHEN_AT, "Effet", Tone::Dim),
            span(WHEN_AT + 8, format!("{}/{}", at + 1, list.len()), Tone::Now),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = top + slot == at;
        if (clarity && selected) || (!clarity && opt.def.target == Target::FirstPersonFov) {
            let edit = s.menu.edit.filter(|_| selected);
            rows.push(fov::row(opt, selected, edit));
            if selected || s.menu.edit.is_none() {
                s.menu.slider = Some(previous.take().filter(|v| v.matches(top + slot, o))
                    .unwrap_or_else(|| fov::Slider::new(top + slot, o)));
            }
            continue;
        }
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, display_label(opt.def.label), label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, "Imposé", Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", display_value(c21::value(opt, pick(e)))),
                    Tone::Value,
                ));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, display_value(c21::value(opt, opt.wanted)), Tone::Value));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    rows.push(rule());
    let selected = list.get(at).map(|&o| &s.opts[o]);
    let mut about = selected.map_or_else(Vec::new, |o| {
        wrap(display_help(o.def.label, o.def.about), (COLUMNS - 2) as usize)
    });
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                format!("Réglage imposé par {var}={text}. La valeur du fichier est ignorée."),
                Tone::Fixed,
                if matches!(
                    o.def.target,
                    Target::UpscalerScale
                        | Target::HnhWeather
                        | Target::HnhRain
                        | Target::HnhSound
                        | Target::HnhImage(_)
                ) {
                    super::ours_status(o.def)
                } else {
                    String::new()
                },
            ),
            _ => {
                let when = o.when(s.live);
                let tone = if matches!(when, When::Now | When::Reset) {
                    Tone::Now
                } else {
                    Tone::Later
                };
                let running = if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                    format!("En cours · {}.", display_value(o.text(o.running)))
                } else {
                    super::ours_status(o.def)
                };
                let effect = match when {
                    When::Now => "Appliqué dès la validation.".to_owned(),
                    When::Reset => "Le moteur recharge les ressources graphiques après validation.".to_owned(),
                    When::Start(reason) => format!("Actif au prochain démarrage ({reason})."),
                };
                (effect, tone, running)
            }
        },
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = wrap(&effect, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().or_else(||selected.and_then(c21::info)).unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.menu.note.is_none() && s.manager.is_none() && selected.is_some_and(|o| o.def.target.in_block()) {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                "Version non prise en charge. Les réglages du jeu restent inchangés.",
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if clarity && s.menu.edit.is_some() {
        "G/D régler  Haut comparer  Bas défaut  A/Entrée sauver  B/Échap annuler"
    } else if clarity {
        "Entrée modifier   Glisser puis relâcher pour enregistrer   F10 fermer"
    } else if s.menu.edit.is_some() && selected.is_some_and(|o| o.def.target == Target::FirstPersonFov) {
        "G/D régler   Bas défaut   A/Entrée sauver   B/Échap annuler"
    } else if s.menu.edit.is_some() {
        "G/D choisir     A/Entrée valider     B/Échap annuler"
    } else {
        "Haut/Bas ligne   G/D onglet   A/Entrée modifier   B/Échap ou F10 fermer"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_menu() -> State {
        State {
            path: Default::default(),
            file: file::File::parse(""),
            opts: Vec::new(),
            menu: Menu { open: true, ..Menu::default() },
            manager: None,
            live: false,
            applied: false,
        }
    }

    pub(super) fn menu_with_options() -> State {
        let mut s = open_menu();
        s.opts = crate::settings::options(&s.path, &s.file);
        s
    }

    #[test]
    fn picture_and_hdr_fx_partition_the_visible_picture_settings() {
        let s = menu_with_options();
        let keys = |page| {
            on_page(&s, page).into_iter().map(|i| s.opts[i].def.key).collect::<Vec<_>>()
        };
        let visible = |page| {
            larp_game::settings::SETTINGS.iter()
                .filter(|def| def.page == page && !def.at_launch() && !def.ini_only())
                .map(|def| def.key)
                .collect::<Vec<_>>()
        };
        let picture = keys(PICTURE_PAGE);
        let fx = keys(HDR_FX_PAGE);
        let mut actual = [picture.as_slice(), fx.as_slice()].concat();
        let mut expected = visible(Page::Picture);
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual, expected);
        assert!(actual.windows(2).all(|pair| pair[0] != pair[1]));
        assert_eq!(keys(UNTESTED_PAGE), visible(Page::Untested));
        assert!(keys(CONTROLS_PAGE).is_empty());

        assert!(picture.starts_with(&["display_mode", "frame_rate", "upscaler", "upscaler_mode"]));
        assert!(!picture.iter().any(|key| key.starts_with("hdr")));
        for key in ["ray_reconstruction", "frame_generation", "reflex"] {
            assert!(picture[..VISIBLE].contains(&key), "{key}");
        }
        assert!(fx.starts_with(&[
            "hdr", "hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white",
        ]));
        for key in [
            "gamma", "first_person", "first_person_fov", "depth_of_field", "vignette",
            "aim_vignette", "dark_edges", "heat_haze", "motion_blur", "motion_blur_limit",
            "motion_blur_scale", "scaling_mode", "taa", "sync_interval", "rain_fix",
            "panel_scale", "perf_alerts",
        ] {
            assert!(fx.contains(&key), "{key}");
        }
        assert_eq!(picture_page("future_picture_option"), PICTURE_PAGE);
    }

    #[test]
    fn title_tabs_fit_with_room_between_spans_on_every_page() {
        let names = ["IMAGE", "HDR & FX", "EXPÉRIMENTAL", "COMMANDES"];
        for page in 0..names.len() {
            let title = title_bar(page);
            // The title's own three spans come before the tabs.
            assert_eq!(title.spans.len(), names.len() + 3);
            assert_eq!(title.spans[0].text, "HNH");
            let mut end = 0;
            for span in &title.spans {
                assert!(span.column > end, "{span:?}");
                end = span.column + span.text.chars().count() as u16;
                assert!(end < COLUMNS, "{span:?}");
            }
            for (i, name) in names.iter().enumerate() {
                let tab = &title.spans[i + 3];
                assert_eq!(tab.text, *name);
                assert_eq!(tab.tone, if i == page { Tone::Value } else { Tone::Dim });
            }
        }
    }

    #[test]
    fn page_keys_and_arrows_wrap_and_preserve_scroll_positions() {
        let mut s = menu_with_options();
        assert_eq!(s.menu.page, 0);
        for page in 0..4 {
            assert_eq!(s.menu.page, page);
            assert_eq!((s.menu.cursor[page], s.menu.top[page]), (0, 0));
            act_on(&mut s, UP);
            assert!(s.menu.top[page] > 0);
            act_on(&mut s, NEXT_PAGE);
        }
        assert_eq!(s.menu.page, 0);
        let positions = (s.menu.cursor, s.menu.top);
        for (action, order) in [
            (PREV_PAGE, [3, 2, 1, 0]),
            (RIGHT, [1, 2, 3, 0]),
            (LEFT, [3, 2, 1, 0]),
        ] {
            for page in order {
                act_on(&mut s, action);
                assert_eq!(s.menu.page, page);
                assert_eq!((s.menu.cursor, s.menu.top), positions);
            }
        }
    }

    #[test]
    fn fov_slider_activates_only_on_hdr_fx_while_its_row_is_visible() {
        let mut s = menu_with_options();
        show(&mut s);
        assert!(s.menu.slider.is_none());
        act_on(&mut s, NEXT_PAGE);
        show(&mut s);
        assert_eq!(s.menu.page, HDR_FX_PAGE);
        assert!(s.menu.slider.is_some());
        let row = on_page(&s, HDR_FX_PAGE)
            .iter()
            .position(|&i| s.opts[i].def.target == Target::FirstPersonFov)
            .unwrap();
        // Wrapping to the last row scrolls the slider out of mouse reach.
        act_on(&mut s, UP);
        show(&mut s);
        assert!(s.menu.top[HDR_FX_PAGE] > row);
        assert!(s.menu.slider.is_none());
        act_on(&mut s, DOWN);
        for _ in 0..row {
            act_on(&mut s, DOWN);
        }
        act_on(&mut s, CONFIRM);
        show(&mut s);
        assert!(s.menu.slider.is_some() && s.menu.edit.is_some());
        act_on(&mut s, CONFIRM);
        act_on(&mut s, NEXT_PAGE);
        show(&mut s);
        assert!(s.menu.slider.is_none());
        act_on(&mut s, PREV_PAGE);
        show(&mut s);
        assert_eq!(s.menu.cursor[HDR_FX_PAGE], row);
        assert!(s.menu.slider.is_some());
        overlay::hide();
    }

    #[test]
    fn c21_f10_roundtrip_real_settings() {
        // Test a locked measurement session and an ordinary request. No device, input capture or game.
        let mut s=open_menu();
        s.path=std::env::temp_dir().join(format!("c21-menu-{}.ini",std::process::id()));
        let initial="[picture]\nframe_generator = dlss\nframe_generation = off\n; garde\n";
        std::fs::write(&s.path,initial).unwrap();
        s.file=file::File::parse(initial);
        s.opts=super::super::options(&s.path,&s.file);
        let list=on_page(&s,0);
        let at=list.iter().position(|&n|s.opts[n].def.target==Target::FrameGeneration).unwrap();
        let o=list[at];
        s.menu.cursor[0]=at;
        s.opts[o].env=Some(("0".into(),0.0));
        act_on(&mut s,CONFIRM);
        assert!(s.menu.edit.is_none());
        assert_eq!(std::fs::read_to_string(&s.path).unwrap(),initial);
        s.opts[o].env=None;
        // The device is simulated. Real CONFIRM, RIGHT, OFF, disk writes, reloads.
        c21::simulated_dxgi(Some(3));
        for (next,text) in [(1,"2x"),(0,"off"),(3,"4x"),(1,"2x"),(2,"3x"),(0,"off")]{
            act_on(&mut s,CONFIRM);
            assert!(s.menu.edit.is_some());
            for _ in 0..5{
                if s.menu.edit==Some(index(Some(next))){break;}
                act_on(&mut s,RIGHT);
            }
            act_on(&mut s,CONFIRM);
            assert_eq!(s.opts[o].wanted,Some(next));
            assert_eq!(s.opts[o].written(),Some(next as f64));
            let out=std::fs::read_to_string(&s.path).unwrap();
            assert!(out.contains(&format!("frame_generation = {text}"))&&out.contains("; garde"));
            let read=super::super::options(&s.path,&file::File::parse(&out));
            assert_eq!(read[o].written(),Some(next as f64));
        }
        c21::simulated_dxgi(Some(1));
        act_on(&mut s,CONFIRM);
        act_on(&mut s,RIGHT);
        assert_eq!(s.menu.edit,Some(2));
        act_on(&mut s,RIGHT);
        assert_eq!(s.menu.edit,Some(0)); // wrap to default instead of x3 or x4
        act_on(&mut s,BACK);
        c21::simulated_dxgi(None);
        std::fs::remove_file(s.path).unwrap();
    }
    /// HNH: NVIDIA's module left on the disk at this start (`LARP_HNH_KIT_PARESSEUX`). F10 still takes the choice,
    /// within what the card has, writes it for the next start, and changes nothing of this run.
    #[test]
    fn f10_takes_dlss_generation_for_the_next_start() {
        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("hnh-suivant-{}.ini", std::process::id()));
        let initial = "[picture]\nframe_generator = dlss\nframe_generation = off\n; garde\n";
        std::fs::write(&s.path, initial).unwrap();
        s.file = file::File::parse(initial);
        s.opts = super::super::options(&s.path, &s.file);
        let list = on_page(&s, 0);
        let row = |s: &State, t| list.iter().position(|&n| s.opts[n].def.target == t).unwrap();
        let (at, generator) = (row(&s, Target::FrameGeneration), row(&s, Target::FrameGenerator));
        let (o, g) = (list[at], list[generator]);
        let choose = |s: &mut State, at: usize, next: usize| {
            s.menu.cursor[0] = at;
            act_on(s, CONFIRM);
            for _ in 0..6 {
                if s.menu.edit == Some(index(Some(next))) {
                    break;
                }
                act_on(s, RIGHT);
            }
            assert_eq!(s.menu.edit, Some(index(Some(next))), "offered");
            act_on(s, CONFIRM);
        };
        s.menu.cursor[0] = at;
        // Nothing offered (what the player met on 27 December): 2x cannot even be reached.
        c21::simulated_dxgi(Some(0));
        act_on(&mut s, CONFIRM);
        for _ in 0..6 {
            act_on(&mut s, RIGHT);
            assert!(matches!(s.menu.edit, Some(0 | 1)), "only default and off");
        }
        act_on(&mut s, BACK);
        // The same run, its module waiting on the disk of a card with 4x.
        c21::simulated_next_start(3);
        assert!(matches!(s.opts[o].when(true), When::Start(_)));
        assert!(matches!(s.opts[g].when(true), When::Now));
        let said = c21::info(&s.opts[o]).unwrap();
        assert!(said.contains("x4") && said.chars().count() <= usize::from(COLUMNS - 2), "{said}");
        let running = s.opts[o].running;
        for (next, text) in [(1, "2x"), (3, "4x"), (2, "3x"), (0, "off"), (1, "2x")] {
            choose(&mut s, at, next);
            assert_eq!((s.opts[o].wanted, s.opts[o].running), (Some(next), running), "this run stays as it is");
            assert_eq!(s.menu.note, None);
            let out = std::fs::read_to_string(&s.path).unwrap();
            assert!(out.contains(&format!("frame_generation = {text}")) && out.contains("; garde"), "{out}");
            let said = c21::info(&s.opts[o]).unwrap();
            assert_eq!(said.contains("enregistré"), next != 0, "{said}");
            assert!(said.chars().count() <= usize::from(COLUMNS - 2), "{said}");
        }
        // 2x waits for the next start: its generator stays with it until it is turned off.
        choose(&mut s, generator, 1);
        assert!(s.menu.note.as_deref().is_some_and(|n| n.contains("Desactive la generation")));
        assert!(std::fs::read_to_string(&s.path).unwrap().contains("frame_generator = dlss"));
        choose(&mut s, at, 0);
        choose(&mut s, generator, 1);
        assert_eq!(s.menu.note, None);
        assert!(std::fs::read_to_string(&s.path).unwrap().contains("frame_generator = fsr"));
        // A card with 2x is offered no more.
        c21::simulated_next_start(1);
        s.menu.cursor[0] = at;
        act_on(&mut s, CONFIRM);
        act_on(&mut s, RIGHT);
        assert_eq!(s.menu.edit, Some(index(Some(1))));
        act_on(&mut s, RIGHT);
        assert_eq!(s.menu.edit, Some(0), "wrapped to the default, past 3x and 4x");
        act_on(&mut s, BACK);
        c21::simulated_dxgi(None);
        larp_gpu::dlssfg::ask_generator(None);
        std::fs::remove_file(s.path).unwrap();
    }
    #[test]
    fn automatic_pad_layout_is_one_switch_outside_the_action_list() {
        let rows = control_rows();
        assert_eq!(rows.iter().filter(|r| matches!(r, ControlRow::AutoPadLayout)).count(), 1);
        assert_eq!(control_choice_count(ControlRow::AutoPadLayout), 2);
        assert_eq!(control_choice_text(ControlRow::AutoPadLayout, 0), "off");
        assert_eq!(control_choice_text(ControlRow::AutoPadLayout, 1), "on");
        assert!(!mnk::CONTROLS.iter().any(|m| m.key == "AutoPadLayout"));
    }

    #[test]
    fn close_returns_gameplay_at_the_deadline_and_tracks_only_the_original_press() {
        for (action, keys) in [(TOGGLE, &[0x79][..]), (BACK, &[0x1b][..]), (PAD_BACK, &[][..])] {
            let mut s = open_menu();
            // Controls accepts Back without a settings file or picture rows.
            s.menu.page = CONTROLS_PAGE;
            assert!(poll(&mut s, action, true, keys));
            assert!(!s.menu.open);
            assert!(poll(&mut s, action, true, keys));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            let mut moving = keys.to_vec();
            moving.push(b'W');
            assert!(!poll(&mut s, action | UP, true, &moving));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, action);
            assert!(!poll(&mut s, UP, true, b"W"));
            assert!(s.menu.swallow.is_none());
            assert!(!poll(&mut s, 0, false, &[]));
            assert!(!poll(&mut s, BACK, true, &[0x1b]));
        }
    }

    #[test]
    fn closing_back_follows_only_continuous_visible_connections() {
        use crate::modules::gameinput::back_sample;
        let sample = |reports: &[(u64, bool)]| back_sample(true, Some((1, true)), true, reports);
        let hid = sample(&[(8, true)]);
        let replaced = sample(&[(7, true), (8, false)]);
        let disconnected = sample(&[(7, true)]);
        let overlap = back_sample(false, Some((1, true)), false, &[(8, true)]);
        let host = back_sample(false, Some((1, true)), false, &[]);
        let script = back_sample(false, None, true, &[]);
        let script_on_idle_pad = back_sample(false, Some((1, false)), true, &[]);
        assert_eq!(script_on_idle_pad.held, SCRIPT_BACK);
        let both = back_sample(false, Some((1, true)), true, &[]);
        assert_eq!(hid.held, PAD_BACK << 4);
        assert_eq!(sample(&[(7, false), (8, true)]).held, 0);
        assert_eq!(both.held, PAD_BACK | SCRIPT_BACK);
        assert_eq!(overlap.held, PAD_BACK | (PAD_BACK << 4));
        let read = |s: &mut State, b: BackPads| poll_with_pad_ids(s, b.held, b.held != 0, &[], b.ids);
        for (first, next, last, taken) in [
            (hid, hid, hid, true),
            (hid, replaced, replaced, false),
            (hid, replaced, hid, false),
            (hid, disconnected, disconnected, false),
            (overlap, host, host, true),
            (overlap, hid, hid, true),
            (host, both, script, false),
            (script, both, host, false),
            (script_on_idle_pad, both, host, false),
            (both, script, script, true),
            (host, host, back_sample(false, Some((2, true)), false, &[]), false),
            (both, hid, hid, false),
        ] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(read(&mut s, first));
            assert!(!s.menu.open);
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now() + Duration::from_secs(3600);
            assert!(read(&mut s, next));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!read(&mut s, last));
            assert_eq!(s.menu.swallow.is_some(), taken, "{first:?} -> {next:?} -> {last:?}");
        }
    }

    fn poll_back(s: &mut State, sources: u32) -> bool {
        let keys: &[u8] = if sources & BACK != 0 { &[0x1b] } else { &[] };
        poll(s, sources, sources != 0, keys)
    }

    #[test]
    fn back_handoff_without_a_neutral_poll_keeps_only_the_grace_period() {
        for (first, second) in [(BACK, PAD_BACK), (PAD_BACK, BACK), (PAD_BACK, PAD_BACK << 1)] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(poll_back(&mut s, first));
            assert!(!s.menu.open);
            assert!(poll_back(&mut s, second));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll_back(&mut s, second));
            assert!(s.menu.swallow.is_none());
        }
    }

    #[test]
    fn back_handoff_during_overlap_waits_only_for_continuous_closing_presses() {
        for (first, second) in [(BACK, PAD_BACK), (PAD_BACK, BACK), (PAD_BACK << 4, PAD_BACK << 1)] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(poll_back(&mut s, first));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll_back(&mut s, first | second));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, first);
            assert!(!poll_back(&mut s, second));
            assert!(s.menu.swallow.is_none());

            // Both closed together. Once released, the first button cannot
            // take over again when the second is finally released.
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(poll_back(&mut s, first | second));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll_back(&mut s, second));
            assert!(!poll_back(&mut s, first | second));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, second);
            assert!(!poll_back(&mut s, first));
            assert!(s.menu.swallow.is_none());
        }
    }

    #[test]
    fn back_handoff_does_not_turn_edit_cancel_into_a_second_navigation_press() {
        let mut s = open_menu();
        // Redraw an in-memory settings row without loading live bindings.
        s.opts = crate::settings::options(&s.path, &s.file);
        s.opts.retain(|o| o.def.key == "reflection_quality");
        s.menu.page = UNTESTED_PAGE;
        s.menu.edit = Some(0);
        assert!(poll_back(&mut s, PAD_BACK));
        assert!(s.menu.open && s.menu.edit.is_none());
        let mut ids = [0; BACK_PADS];
        ids[0] = 7;
        assert!(poll_with_pad_ids(&mut s, PAD_BACK, true, &[], ids));
        assert!(s.menu.open);
        assert!(poll_back(&mut s, PAD_BACK | BACK));
        assert!(poll_back(&mut s, BACK));
        assert!(s.menu.open);
        assert!(poll_back(&mut s, 0));
        assert!(poll_back(&mut s, BACK));
        assert!(!s.menu.open);
    }

    #[test]
    fn a_neutral_poll_releases_immediately_but_drift_and_unrelated_holds_are_bounded() {
        let mut s = open_menu();
        assert!(poll(&mut s, TOGGLE, true, &[0x79]));
        assert!(!poll(&mut s, 0, false, &[]));
        assert!(!poll(&mut s, 0, true, b"W"));

        // A trigger or mild drift contributes only to "anything". Larger
        // left-stick drift also contributes a menu direction.
        for (held, keys) in [(0, &[][..]), (UP, &[][..]), (0, &b"W"[..]), (BACK, &[0x1b][..])] {
            let mut s = open_menu();
            assert!(poll(&mut s, TOGGLE | held, true, &[0x79]));
            assert!(poll(&mut s, held, true, keys));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll(&mut s, held, true, keys));
            assert!(s.menu.swallow.is_none());
            assert!(!poll(&mut s, held, true, keys));
        }
    }

    #[test]
    fn reopening_cancels_the_previous_hold_and_a_new_back_press_is_not_the_old_one() {
        let mut s = open_menu();
        assert!(poll(&mut s, TOGGLE, true, &[0x79]));
        assert!(poll(&mut s, 0, true, &[]));
        assert!(poll(&mut s, TOGGLE, true, &[0x79]));
        assert!(s.menu.open && s.menu.swallow.is_none());
        assert!(poll(&mut s, 0, false, &[]));
        s.menu.page = CONTROLS_PAGE;
        assert!(poll(&mut s, PAD_BACK, true, &[]));
        assert!(poll(&mut s, 0, true, &[]));
        s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
        assert!(!poll(&mut s, PAD_BACK, true, &[]));
    }

    #[test]
    fn escape_cancels_even_when_confirm_releases_in_the_same_poll() {
        for confirm in [0, CONFIRM] {
            let mut s = open_menu();
            s.menu.rebind = Some(Rebind { control_idx: 0, wait_release: true, ignored: Vec::new() });
            assert!(poll(&mut s, CONFIRM, true, &[0x0d]));
            assert!(poll(&mut s, confirm | BACK, true, &[0x1b]));
            assert!(s.menu.open && s.menu.rebind.is_none());
            assert_eq!(s.menu.note.as_deref(), Some("Rebind cancelled."));
            assert!(poll(&mut s, BACK, true, &[0x1b, b'K']));
            assert!(s.menu.open && s.menu.rebind.is_none());
        }
    }

    #[test]
    fn escape_beats_a_fresh_key_and_click_on_release_or_during_rebind() {
        use windows_sys::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN;

        // The bindings store and mouse queue are process-wide. An empty file
        // loads built-in defaults. Block the atomic writer even on regression.
        const CHILD: &str = "LARP_TEST_REBIND_ESCAPE";
        let Some(root) = std::env::var_os(CHILD) else {
            let root = std::env::temp_dir().join(format!("larp-rebind-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let path = root.join("bindings.ini");
            std::fs::File::create_new(&path).unwrap();
            let blocker = path.with_extension("ini.new");
            std::fs::create_dir(&blocker).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, &root)
                .env("LARP_MNK", "1")
                .env("LARP_MNK_BINDINGS", &path)
                .env("LARP_DATA_DIR", &path)
                .output();
            std::fs::remove_dir(blocker).unwrap();
            std::fs::remove_file(path).unwrap();
            std::fs::remove_dir(root).unwrap();
            let output = output.unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        };
        let root = std::path::PathBuf::from(root);
        let path = root.join("bindings.ini");
        assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
        assert_eq!(std::env::var_os("LARP_MNK_BINDINGS").as_deref(), Some(path.as_os_str()));
        assert!(path.is_file() && path.with_extension("ini.new").is_dir());
        assert_eq!(mnk::bindings_path(), Some(path));

        for (capturing, click) in [(false, false), (true, false), (true, true)] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            s.menu.cursor[CONTROLS_PAGE] = control_rows()
                .iter()
                .position(|r| matches!(r, ControlRow::Bind(0)))
                .unwrap();
            assert!(poll(&mut s, CONFIRM, true, &[0x0d, b'W']));
            assert!(s.menu.rebind.as_ref().unwrap().wait_release);
            if capturing {
                assert!(poll(&mut s, 0, true, b"W"));
                assert!(!s.menu.rebind.as_ref().unwrap().wait_release);
            }
            if click {
                assert_eq!(mnk::window_message(std::ptr::null_mut(), WM_LBUTTONDOWN, 0, 0), Some(0));
            }
            // K precedes Escape so ordinary first-key selection would try to save.
            assert!(poll(&mut s, BACK, true, &[b'W', b'K', 0x1b]));
            assert!(s.menu.open && s.menu.rebind.is_none());
            // A save attempt, including a failed one, reports a different note.
            assert_eq!(s.menu.note.as_deref(), Some("Rebind cancelled."));
            assert_eq!(mnk::take_rebind_mouse_vk(), None);
            assert!(poll(&mut s, BACK, true, &[b'W', b'K', 0x1b]));
            assert!(s.menu.open);

            // Start another edit without releasing W or K. Neither key nor
            // the cancelled click may complete it, even after both keys lift.
            assert!(poll(&mut s, CONFIRM, true, &[0x0d, b'W', b'K']));
            assert!(poll(&mut s, 0, true, b"WK"));
            assert!(poll(&mut s, 0, true, b"WK"));
            assert!(poll(&mut s, 0, false, &[]));
            let rb = s.menu.rebind.as_mut().unwrap();
            assert!(!rb.wait_release);
            assert_eq!(rb.next_key(b"K"), Some(b'K'));
            assert!(poll(&mut s, BACK, true, &[0x1b]));
            assert_eq!(s.menu.note.as_deref(), Some("Rebind cancelled."));
        }
    }

    #[test]
    fn rebind_ignores_preexisting_keys_and_f10_can_always_close() {
        let mut s = open_menu();
        s.menu.rebind = Some(Rebind { control_idx: 0, wait_release: true, ignored: Vec::new() });
        assert!(poll(&mut s, CONFIRM, true, &[0x0d, b'W']));
        assert!(poll(&mut s, 0, true, b"W"));
        let rb = s.menu.rebind.as_mut().unwrap();
        assert!(!rb.wait_release);
        assert_eq!(rb.next_key(b"W"), None);
        assert_eq!(rb.next_key(&[b'W', 0x10, b'K']), Some(b'K'));
        assert_eq!(rb.next_key(&[]), None);
        assert_eq!(rb.next_key(b"W"), Some(b'W'));
        // Escape cancels the rebind. A held Escape must not close the menu too.
        assert!(poll(&mut s, BACK, true, &[0x1b]));
        assert!(s.menu.open && s.menu.rebind.is_none());
        assert!(poll(&mut s, BACK, true, &[0x1b]));
        assert!(s.menu.open);
        assert!(poll(&mut s, BACK | TOGGLE, true, &[0x1b, 0x79]));
        assert!(!s.menu.open);
        for wait_release in [false, true] {
            let mut s = open_menu();
            s.menu.rebind = Some(Rebind { control_idx: 0, wait_release, ignored: Vec::new() });
            assert!(poll(&mut s, CONFIRM | TOGGLE, true, &[0x0d, 0x79]));
            assert!(!s.menu.open && s.menu.rebind.is_none());
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll(&mut s, TOGGLE, true, &[0x79]));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, TOGGLE);
            assert!(!poll(&mut s, CONFIRM, true, &[0x0d]));
        }
    }

    #[test]
    fn reflection_quality_waits_for_restart_in_both_directions() {
        use crate::settings::{BLOCK_SIZE, applying, load};
        use std::sync::atomic::Ordering;

        // load and applying touch process-wide settings shared with other tests.
        const CHILD: &str = "LARP_TEST_REFLECTION_RESTART";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        let root = std::env::temp_dir().join(format!("larp-reflections-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("settings.ini");
        std::fs::write(&path, "[untested]\nreflection_quality = default\n").unwrap();
        let apply = |title: i32| {
            let mut block = [0u8; BLOCK_SIZE];
            block[0x4c4..0x4c8].copy_from_slice(&title.to_le_bytes());
            // SAFETY: this test owns a complete, writable settings block.
            unsafe { applying(block.as_mut_ptr()) };
            i32::from_le_bytes(block[0x4c4..0x4c8].try_into().unwrap())
        };
        load(path.clone());
        assert_eq!(apply(0), 0);
        for (actions, saved, title, current, next) in [
            (&[LEFT][..], "ultra", 0, 0, 3),
            (&[RIGHT, RIGHT][..], "low", 1, 3, 0),
            (&[LEFT][..], "default", 1, 0, 1),
        ] {
            {
                let mut guard = state();
                let s = guard.as_mut().unwrap();
                s.live = true;
                s.menu.page = UNTESTED_PAGE;
                let rows = on_page(s, UNTESTED_PAGE);
                let row = rows.iter()
                    .position(|&i| s.opts[i].def.key == "reflection_quality")
                    .unwrap();
                s.menu.cursor[UNTESTED_PAGE] = row;
                act_on(s, CONFIRM);
                for &action in actions {
                    act_on(s, action);
                }
                act_on(s, CONFIRM);
                let opt = &s.opts[rows[row]];
                assert_eq!(when_text(opt.when(s.live)).0, "Au démarrage");
                assert_ne!(opt.wanted, opt.running);
                assert_eq!(opt.queued, None);
                assert!(!QUEUED.load(Ordering::Acquire));
            }
            assert_eq!(apply(title), current);
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                format!("[untested]\nreflection_quality = {saved}\n")
            );
            load(path.clone());
            assert_eq!(apply(1), next);
        }

        let mut guard = state();
        let s = guard.as_mut().unwrap();
        s.live = true;
        for (key, when) in [("mirror_quality", When::Reset), ("particle_quality", When::Now)] {
            let i = s.opts.iter().position(|o| o.def.key == key).unwrap();
            assert_eq!(s.opts[i].when(s.live), when);
            change(s, i, Some(1));
            assert_eq!(s.opts[i].queued, Some(Some(1)));
            assert!(QUEUED.swap(false, Ordering::AcqRel));
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn the_limiter_row_fits_and_follows_the_advisor() {
        let r = limiter_row();
        assert_eq!(r.band, Band::Plain);
        assert_eq!(r.spans[0].text, "Limite :");
        assert!(1 + r.spans[0].text.len() < usize::from(LIMITER_AT));
        assert_eq!(r.spans[1].column, LIMITER_AT);
        // Every summary the advisor makes fits the menu's width.
        assert!(usize::from(LIMITER_AT) + advisor::SUMMARY_MOST <= usize::from(COLUMNS));
        assert!(r.spans[1].text.chars().count() <= advisor::SUMMARY_MOST);
        // Drawing records the advisor's generation, so the menu redraws
        // only when the summary moves.
        let mut s = open_menu();
        s.menu.limiter_seen = u64::MAX;
        show(&mut s);
        assert_ne!(s.menu.limiter_seen, u64::MAX);
        s.menu.page = CONTROLS_PAGE;
        s.menu.limiter_seen = u64::MAX;
        show(&mut s);
        assert_ne!(s.menu.limiter_seen, u64::MAX);
        overlay::hide();
    }

    #[test]
    fn upscaler_mode_default_fits_and_resets_without_baking_in_the_profile() {
        use crate::console::{self, Console};
        // The profile and frame-reset hooks are process-wide.
        const CHILD: &str = "LARP_TEST_F10_UPSCALER";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, "1")
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success() && stdout.contains("1 passed;"), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
            return;
        }
        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-upscaler-menu-{}.ini", std::process::id()));
        let contents = "[picture]\nupscaler = off\nupscaler_mode = performance\n";
        std::fs::write(&s.path, contents).unwrap();
        s.file = file::File::parse(contents);
        s.opts = crate::settings::options(&s.path, &s.file);
        let i = s.opts.iter().position(|o| o.def.target == Target::UpscalerScale).unwrap();
        s.opts[i].env = None;
        let def = s.opts[i].def;
        assert!(on_page(&s, PICTURE_PAGE).contains(&i));
        assert!(wrap(def.about, (COLUMNS - 2) as usize).len() <= ABOUT_ROWS);
        assert!(def.label.len() < usize::from(VALUE_AT - LABEL_AT));
        for (profile, label) in [
            (Console::SeriesX, "default (performance)"),
            (Console::SeriesS, "default (quality)"),
            (Console::SeriesX, "default (performance)"),
        ] {
            console::set(profile);
            assert_eq!(s.opts[i].text(None), label);
            assert!(format!("< {label} >").len() < usize::from(WHEN_AT - VALUE_AT));
            assert_eq!(s.opts[i].text(s.opts[i].wanted), "performance");
        }
        console::set(Console::SeriesS);
        let mut request = 0_u8;
        larp_gpu::dlss::reset_hooked(&raw mut request as usize);
        larp_gpu::dlss::render_thread_hooked();
        assert_eq!(s.opts[i].when(s.live), When::Reset);
        let performance = s.opts[i].wanted;
        for choice in [None, performance, None] {
            change(&mut s, i, choice);
            assert_eq!(s.opts[i].running, choice);
            assert_eq!(s.opts[i].text(choice), if choice.is_some() { "performance" } else { "default (quality)" });
            let saved = std::fs::read_to_string(&s.path).unwrap();
            assert!(saved.contains("upscaler = off"));
            assert_eq!(crate::settings::options(&s.path, &file::File::parse(&saved))[i].running, choice);
        }
        std::fs::remove_file(s.path).unwrap();
    }

    /// HNH : ce que le launcher a écrit est lu, les mots d'avant aussi ; un choix de F10 est écrit, et vu aussitôt par
    /// `meteo.rs`.
    #[test]
    fn hnh_le_temps_change_en_direct() {
        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-hnh-meteo-{}.ini", std::process::id()));
        for (written, percent) in [
            ("hnh_weather = often", 300.0),
            ("hnh_weather = very often", 600.0),
            ("hnh_weather = original", 100.0),
            ("hnh_weather = 450%", 450.0),
            ("hnh_weather = 1000%", 1_000.0),
        ] {
            let file = file::File::parse(&format!("[picture]\n{written}\n"));
            let opts = crate::settings::options(&s.path, &file);
            assert_eq!(opts.iter().find(|o| o.def.target == Target::HnhWeather).unwrap().written(), Some(percent), "{written}");
        }
        let contents = "[picture]\nhnh_weather = often\nhnh_rain = 200%\n; keep\n";
        std::fs::write(&s.path, contents).unwrap();
        s.file = file::File::parse(contents);
        s.opts = crate::settings::options(&s.path, &s.file);
        let find = |target| s.opts.iter().position(|o| o.def.target == target).unwrap();
        let (weather, rain) = (find(Target::HnhWeather), find(Target::HnhRain));
        assert_eq!(rain, weather + 1, "l'une sous l'autre");
        for (i, now) in [(weather, 300.0), (rain, 200.0)] {
            assert!(on_page(&s, PICTURE_PAGE).contains(&i));
            assert_eq!((s.opts[i].written(), s.opts[i].when(false)), (Some(now), When::Now));
        }
        for (i, pick, expected, saved) in [
            (weather, Some(18), (1_000, 100), "hnh_weather = 1000%\n"),
            (weather, Some(1), (150, 100), "hnh_weather = 150%\n"),
            (rain, Some(0), (150, 50), "hnh_rain = 50%\n"),
            (weather, None, (100, 50), "hnh_weather = default\n"),
            (rain, None, (100, 100), "hnh_rain = default\n"),
        ] {
            change(&mut s, i, pick);
            assert_eq!((crate::settings::hnh_weather(), s.opts[i].running), (expected, pick));
            let text = std::fs::read_to_string(&s.path).unwrap();
            assert!(text.contains(saved) && text.contains("; keep"), "{text}");
        }
        std::fs::remove_file(s.path).unwrap();
        for i in [weather, rain] {
            let def = s.opts[i].def;
            assert!(crate::settings::ours_status(def).starts_with("Indisponible"));
            assert_ne!(display_label(def.label), def.label, "un nom en français");
            for help in [display_help(def.label, def.about), def.about] {
                assert!(wrap(help, (COLUMNS - 2) as usize).len() <= ABOUT_ROWS, "{help}");
            }
        }
    }

    /// HNH : ce que le launcher a écrit est lu ; un choix de F10 est écrit, et entendu au bloc de son suivant.
    #[test]
    fn hnh_le_son_change_en_direct() {
        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-hnh-son-{}.ini", std::process::id()));
        let contents = "[picture]\nhnh_sound = headphones\n; keep\n";
        std::fs::write(&s.path, contents).unwrap();
        s.file = file::File::parse(contents);
        s.opts = crate::settings::options(&s.path, &s.file);
        let i = s.opts.iter().position(|o| o.def.target == Target::HnhSound).unwrap();
        assert!(on_page(&s, PICTURE_PAGE).contains(&i));
        assert_eq!((s.opts[i].written(), s.opts[i].when(false)), (Some(1.0), When::Now));
        for (pick, saved) in [
            (Some(2), "hnh_sound = speakers\n"),
            (Some(1), "hnh_sound = headphones\n"),
            (Some(0), "hnh_sound = original\n"),
            (None, "hnh_sound = default\n"),
        ] {
            // L'essai de la fenêtre de F10 règle le même son au même moment : s'il passe entre les deux, on rechoisit.
            assert!((0..20).any(|_| {
                change(&mut s, i, if pick == Some(2) { Some(1) } else { Some(2) });
                change(&mut s, i, pick);
                crate::hnh_son::demande() == pick.unwrap_or(0) as u8
            }));
            assert_eq!(s.opts[i].running, pick);
            let text = std::fs::read_to_string(&s.path).unwrap();
            assert!(text.contains(saved) && text.contains("; keep"), "{text}");
        }
        std::fs::remove_file(s.path).unwrap();
        let def = s.opts[i].def;
        assert!(crate::settings::ours_status(def).starts_with("Le son du jeu "));
        assert!(wrap(display_help(def.label, def.about), (COLUMNS - 2) as usize).len() <= ABOUT_ROWS);
        assert_eq!(display_label(def.label), "Son");
        assert_eq!([1, 2].map(|c| display_value(def.choices[c].text.into())), ["Casque", "Enceintes"]);
    }

    #[test]
    fn rain_fix_changes_live_and_reset_restores_the_launcher_default() {
        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-rain-menu-{}.ini", std::process::id()));
        let contents = "[picture]\nrain_fix = default\n; keep\n";
        std::fs::write(&s.path, contents).unwrap();
        s.file = file::File::parse(contents);
        s.opts = crate::settings::options(&s.path, &s.file);
        let i = s.opts.iter().position(|o| o.def.target == Target::RainFix).unwrap();
        assert!(on_page(&s, HDR_FX_PAGE).contains(&i));
        assert_eq!(s.opts[i].when(false), When::Now);
        assert_eq!(s.opts[i].written(), None);
        for (pick, expected) in [(Some(1), Some(true)), (Some(0), Some(false)), (None, None)] {
            change(&mut s, i, pick);
            assert_eq!(crate::settings::rain_fix(), expected);
            let saved = std::fs::read_to_string(&s.path).unwrap();
            assert!(saved.contains("; keep"));
            let reread = crate::settings::options(&s.path, &file::File::parse(&saved));
            assert_eq!(reread[i].running, pick);
        }
        std::fs::remove_file(s.path).unwrap();
    }

    /// HNH : ce que le launcher a écrit est lu ; un choix de F10 est écrit, et donné au moteur aussitôt.
    #[test]
    fn hnh_l_image_plus_belle_change_en_direct() {
        use larp_game::settings::HnhImage;
        use larp_gpu::{hnh_couleurs, mip_bias};

        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-hnh-image-{}.ini", std::process::id()));
        let contenu = "[picture]\nhnh_colors = vivid\nhnh_colors_strength = 70%\nhnh_lights = soft\nhnh_ambiance = real\nhnh_anisotropy = 8x\n; reste\n";
        std::fs::write(&s.path, contenu).unwrap();
        s.file = file::File::parse(contenu);
        s.opts = crate::settings::options(&s.path, &s.file);
        // Les deux premières se voient sans défiler.
        assert_eq!(
            on_page(&s, PICTURE_PAGE).iter().position(|&i| s.opts[i].def.key == "hnh_colors_strength"),
            Some(VISIBLE - 1)
        );
        for (quoi, lu, choix, ecrit) in [
            (HnhImage::Couleurs, 2.0, 3, "hnh_colors = cinema\n"),
            (HnhImage::Couleurs, 3.0, 4, "hnh_colors = realistic\n"),
            (HnhImage::CouleursForce, 0.7, 5, "hnh_colors_strength = 50%\n"),
            (HnhImage::Lumieres, 1.0, 2, "hnh_lights = intense\n"),
            (HnhImage::Ambiance, 1.0, 2, "hnh_ambiance = strong\n"),
            (HnhImage::Anisotropie, 8.0, 2, "hnh_anisotropy = 16x\n"),
        ] {
            let i = s.opts.iter().position(|o| o.def.target == Target::HnhImage(quoi)).unwrap();
            assert!(on_page(&s, PICTURE_PAGE).contains(&i));
            assert_eq!((s.opts[i].written(), s.opts[i].when(false)), (Some(lu), When::Now));
            change(&mut s, i, Some(choix));
            assert_eq!(s.opts[i].running, Some(choix));
            let garde = std::fs::read_to_string(&s.path).unwrap();
            assert!(garde.contains(ecrit) && garde.contains("; reste"), "{garde}");
        }
        assert!(!hnh_couleurs::status().is_empty());
        assert!(mip_bias::anisotropy_status().contains("16x"));
        assert!(hnh_couleurs::ambiance_demandee() && !hnh_couleurs::ambiance_status(true).is_empty());
        let nos = [HnhImage::Couleurs, HnhImage::CouleursForce, HnhImage::Lumieres, HnhImage::Ambiance, HnhImage::Anisotropie];
        for target in nos.map(Target::HnhImage) {
            let i = s.opts.iter().position(|o| o.def.target == target).unwrap();
            assert!(crate::settings::ours_status(s.opts[i].def).chars().count() <= usize::from(COLUMNS - 2));
            change(&mut s, i, None);
        }
        assert!(hnh_couleurs::status().is_empty() && mip_bias::anisotropy_status().is_empty());
        assert!(!hnh_couleurs::ambiance_demandee() && hnh_couleurs::ambiance_status(false).is_empty());
        std::fs::remove_file(s.path).unwrap();
    }

    /// HNH : ce qu'une variable de lancement dit à ces réglages.
    #[test]
    fn hnh_l_image_plus_belle_se_dit_au_lancement() {
        use larp_game::settings::{HnhImage, SETTINGS};
        for (quoi, texte, valeur) in [
            (HnhImage::Couleurs, "0", Some(0.0)),
            (HnhImage::Couleurs, " Off ", Some(0.0)),
            (HnhImage::Couleurs, "original", Some(0.0)),
            (HnhImage::Couleurs, "Natural", Some(1.0)),
            (HnhImage::Couleurs, "realistic", Some(4.0)),
            (HnhImage::Lumieres, "0", Some(0.0)),
            (HnhImage::Lumieres, "Soft", Some(1.0)),
            (HnhImage::Lumieres, "intense", Some(2.0)),
            (HnhImage::Ambiance, "0", Some(0.0)),
            (HnhImage::Ambiance, " Off", Some(0.0)),
            (HnhImage::Ambiance, "1", Some(1.0)),
            (HnhImage::Ambiance, "on", Some(1.0)),
            (HnhImage::Ambiance, "Real", Some(1.0)),
            (HnhImage::Ambiance, "2", Some(2.0)),
            (HnhImage::Ambiance, "strong", Some(2.0)),
            (HnhImage::Ambiance, "3", None),
            (HnhImage::Couleurs, "belles", None),
            (HnhImage::LumiereUltra, "0", Some(0.0)),
            (HnhImage::LumiereUltra, "off", Some(0.0)),
            (HnhImage::LumiereUltra, "1", Some(1.0)),
            (HnhImage::LumiereUltra, "on", Some(1.0)),
            (HnhImage::LumiereUltra, "Lighter", Some(1.0)),
            (HnhImage::LumiereUltra, " 2 ", Some(2.0)),
            (HnhImage::LumiereUltra, "lightest", Some(2.0)),
            (HnhImage::LumiereUltra, "3", None),
            (HnhImage::CouleursForce, "0", Some(0.0)),
            (HnhImage::CouleursForce, "50 %", Some(0.5)),
            (HnhImage::Anisotropie, "0", Some(0.0)),
            (HnhImage::Anisotropie, "off", Some(0.0)),
            (HnhImage::Anisotropie, "16", Some(16.0)),
            (HnhImage::Anisotropie, "16x All", Some(17.0)),
            (HnhImage::Anisotropie, "8X", Some(8.0)),
            (HnhImage::Anisotropie, "4x", None),
            (HnhImage::Cadence, "0", Some(0.0)),
            (HnhImage::Cadence, " Off", Some(0.0)),
            (HnhImage::Cadence, "60", Some(60.0)),
            (HnhImage::Cadence, " 52.5 ", Some(52.5)),
            (HnhImage::Cadence, "10", None),
            (HnhImage::Cadence, "500", None),
            (HnhImage::Cadence, "on", None),
            (HnhImage::Cadence, "nan", None),
            (HnhImage::Fluidite, "60", None),
        ] {
            let s = SETTINGS.iter().find(|s| s.target == Target::HnhImage(quoi)).unwrap();
            assert_eq!(crate::settings::hnh_image_env(s, quoi, texte), valeur, "{quoi:?} {texte}");
        }
    }

    #[test]
    fn neural_rendering_round_trips_launcher_and_f10_choices() {
        use crate::settings::options;
        use larp_gpu::dlss::nr;

        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-nr-menu-{}.ini", std::process::id()));
        let launcher = "[picture]\nneural_rendering = off\nneural_rendering_scale = 75%\n; keep\n";
        std::fs::write(&s.path, launcher).unwrap();
        s.file = file::File::parse(launcher);
        s.opts = options(&s.path, &s.file);
        let find = |target| s.opts.iter().position(|o| o.def.target == target).unwrap();
        let on = find(Target::NeuralRendering);
        let scale = find(Target::NeuralRenderingScale);
        for index in [on, scale] {
            let opt = &s.opts[index];
            assert!(on_page(&s, PICTURE_PAGE).contains(&index));
            assert!(wrap(opt.def.about, (COLUMNS - 2) as usize).len() <= ABOUT_ROWS);
            assert!(opt.def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT));
            assert_eq!(opt.when(false), When::Now);
            crate::settings::ours(opt.def.target, opt.written());
        }
        assert!(!nr::asked());
        assert_eq!(nr::scale(), 0.75);
        change(&mut s, on, Some(1));
        change(&mut s, scale, Some(2));
        assert!(nr::asked());
        assert_eq!(nr::scale(), 0.5);
        assert!(nr::status().chars().count() <= usize::from(COLUMNS - 2));
        let saved = std::fs::read_to_string(&s.path).unwrap();
        assert!(saved.contains("; keep"));
        let reread = options(&s.path, &file::File::parse(&saved));
        assert_eq!(reread[on].written(), Some(1.0));
        assert_eq!(reread[scale].written(), Some(0.5));
        change(&mut s, on, None);
        change(&mut s, scale, None);
        assert!(!nr::asked());
        assert_eq!(nr::scale(), 1.0);
        std::fs::remove_file(s.path).unwrap();
    }

    /// The screen effects' help texts carry their warnings: each is shown whole in the
    /// panel's rows for it, and each label fits before the value's column.
    #[test]
    fn hnh_menu_aliases_fit_unscaled_columns() {
        for def in larp_game::settings::SETTINGS.iter().filter(|s| s.page == Page::Picture) {
            assert!(display_label(def.label).chars().count() < usize::from(VALUE_AT - LABEL_AT), "{}", def.label);
            let help = display_help(def.label, def.about);
            assert!(wrap(help, (COLUMNS - 2) as usize).len() <= ABOUT_ROWS, "{}", def.label);
        }
        for page in 0..PAGE_COUNT {
            let title = title_bar(page);
            for pair in title.spans.windows(2) {
                assert!(pair[0].text.chars().count() < usize::from(pair[1].column - pair[0].column));
            }
        }
    }

    /// HNH : « Fluidité » : ce qui est écrit est lu ; un choix de F10 est écrit, et donné au moteur aussitôt ; une variable
    /// de lancement le dit par un chiffre ou par son nom.
    #[test]
    fn hnh_la_fluidite_change_en_direct() {
        use larp_game::settings::HnhImage;

        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-hnh-fluidite-{}.ini", std::process::id()));
        let contenu = "[picture]\nhnh_smoothness = regular\n; reste\n";
        std::fs::write(&s.path, contenu).unwrap();
        s.file = file::File::parse(contenu);
        s.opts = crate::settings::options(&s.path, &s.file);
        let i = s.opts.iter().position(|o| o.def.target == Target::HnhImage(HnhImage::Fluidite)).unwrap();
        assert!(on_page(&s, PICTURE_PAGE).contains(&i));
        assert_eq!((s.opts[i].written(), s.opts[i].when(false)), (Some(1.0), When::Now));
        for (choix, garde) in [
            (Some(0), "hnh_smoothness = max fps\n"),
            (Some(1), "hnh_smoothness = regular\n"),
            (None, "hnh_smoothness = "),
        ] {
            change(&mut s, i, choix);
            let ecrit = std::fs::read_to_string(&s.path).unwrap();
            assert!(ecrit.contains(garde) && ecrit.contains("; reste"), "{ecrit}");
            // Le moteur l'a reçu : sa ligne d'état ne parle que s'il tient la cadence, et tient dans le panneau.
            let dit = crate::settings::ours_status(s.opts[i].def);
            assert_eq!(dit.is_empty(), choix != Some(1), "{dit}");
            assert!(dit.chars().count() <= usize::from(COLUMNS - 2), "{dit}");
        }
        for (texte, valeur) in [
            ("0", Some(0.0)),
            ("off", Some(0.0)),
            ("Max FPS", Some(0.0)),
            ("1", Some(1.0)),
            (" Regular", Some(1.0)),
            ("2", None),
        ] {
            assert_eq!(crate::settings::hnh_image_env(s.opts[i].def, HnhImage::Fluidite, texte), valeur, "{texte}");
        }
        std::fs::remove_file(s.path).unwrap();
    }

    /// HNH : « Tenir la cadence » : un choix de F10 est écrit, le moteur l'a aussitôt, et ni la foule, ni le trafic, ni la
    /// distance du joueur ne bougent dans son fichier. Dans un programme à part : l'état du moteur est le même pour tous.
    #[test]
    fn hnh_tenir_la_cadence_change_en_direct() {
        use larp_game::settings::HnhImage;

        const ENFANT: &str = "LARP_TEST_HNH_TENIR_LA_CADENCE";
        if std::env::var_os(ENFANT).is_none() {
            let sortie = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(ENFANT, "1")
                .output()
                .unwrap();
            let dit = String::from_utf8_lossy(&sortie.stdout);
            assert!(sortie.status.success() && dit.contains("1 passed;"), "{dit}{}", String::from_utf8_lossy(&sortie.stderr));
            return;
        }
        let mut s = open_menu();
        s.path = std::env::temp_dir().join(format!("larp-hnh-cadence-{}.ini", std::process::id()));
        let contenu = "[picture]\ncrowd_density = 75%\ndraw_scale = 70%\nhnh_hold_fps = 45\n; reste\n";
        std::fs::write(&s.path, contenu).unwrap();
        s.file = file::File::parse(contenu);
        s.opts = crate::settings::options(&s.path, &s.file);
        let i = s.opts.iter().position(|o| o.def.target == Target::HnhImage(HnhImage::Cadence)).unwrap();
        assert!(on_page(&s, PICTURE_PAGE).contains(&i));
        assert_eq!((s.opts[i].written(), s.opts[i].when(false)), (Some(45.0), When::Now));
        for (choix, garde) in [(Some(3), "hnh_hold_fps = 60\n"), (Some(1), "hnh_hold_fps = 40\n"), (Some(0), "hnh_hold_fps = off\n"), (None, "hnh_hold_fps = ")] {
            change(&mut s, i, choix);
            let ecrit = std::fs::read_to_string(&s.path).unwrap();
            assert!([garde, "crowd_density = 75%\n", "draw_scale = 70%\n", "; reste"].iter().all(|l| ecrit.contains(l)), "{ecrit}");
            // Le moteur l'a reçu : sa ligne d'état ne parle que s'il a une cadence à tenir, et tient dans le panneau.
            let dit = crate::settings::ours_status(s.opts[i].def);
            assert_eq!(dit.is_empty(), choix.is_none_or(|c| c == 0), "{dit}");
            assert!(larp_gpu::hnh_regulateur::en_service(), "un choix, ou des niveaux à rendre");
            assert!(dit.chars().count() <= usize::from(COLUMNS - 2), "{dit}");
        }
        std::fs::remove_file(s.path).unwrap();
    }

    /// HNH : la qualité « ultra » allégée : un choix de F10 est écrit, et ne vaut qu'au prochain démarrage ; `apps/larp` lit
    /// alors ce choix, ou celui d'une variable de lancement, et dit ce qu'il en a fait.
    #[test]
    fn hnh_l_ultra_allege_ne_change_qu_au_demarrage() {
        use crate::settings::{hnh_ultra_choisie, hnh_ultra_lighting, load, ours_status, set_hnh_ultra};
        use larp_game::settings::HnhImage;

        // `load` et la ligne d'état touchent à ce que tous les essais partagent.
        const ENFANT: &str = "LARP_TEST_HNH_ULTRA";
        if std::env::var_os(ENFANT).is_none() {
            let sortie = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(ENFANT, "1")
                .env_remove("LARP_HNH_LUMIERE_ULTRA")
                .output()
                .unwrap();
            let dit = String::from_utf8_lossy(&sortie.stdout);
            assert!(sortie.status.success() && dit.contains("1 passed;"), "{dit}{}", String::from_utf8_lossy(&sortie.stderr));
            return;
        }

        assert_eq!(hnh_ultra_lighting(), (0, String::new()), "avant de lire le fichier");
        let dossier = std::env::temp_dir().join(format!("larp-hnh-ultra-{}", std::process::id()));
        std::fs::create_dir(&dossier).unwrap();
        let chemin = dossier.join("settings.ini");
        std::fs::write(&chemin, "[picture]\n; reste\n").unwrap();
        load(chemin.clone());
        assert_eq!(hnh_ultra_lighting(), (0, "title".into()));
        assert!(!hnh_ultra_choisie(), "rien d'écrit");
        let mut avant = 0;
        for (choix, ecrit) in [(Some(2), "hnh_ultra_lighting = lightest\n"), (Some(1), "hnh_ultra_lighting = lighter\n"), (Some(0), "hnh_ultra_lighting = original\n")] {
            {
                let mut garde = state();
                let s = garde.as_mut().unwrap();
                let i = s.opts.iter().position(|o| o.def.target == Target::HnhImage(HnhImage::LumiereUltra)).unwrap();
                assert!(on_page(s, PICTURE_PAGE).contains(&i));
                change(s, i, choix);
                assert_eq!(when_text(s.opts[i].when(true)).0, "Au démarrage");
                assert_eq!((s.opts[i].wanted, s.opts[i].queued), (choix, None));
                assert!(ours_status(s.opts[i].def).is_empty());
            }
            assert_eq!(hnh_ultra_lighting().0, avant, "cette partie garde sa ligne");
            let fichier = std::fs::read_to_string(&chemin).unwrap();
            assert!(fichier.contains(ecrit) && fichier.contains("; reste"), "{fichier}");
            load(chemin.clone());
            avant = choix.unwrap() as u8;
            assert_eq!(hnh_ultra_lighting().0, avant);
            assert!(hnh_ultra_choisie(), "`original` aussi est un choix");
        }
        std::fs::write(&chemin, "[picture]\nhnh_ultra_lighting = lighter\n[untested]\nglobal_illumination_quality = ultra\n").unwrap();
        load(chemin.clone());
        assert_eq!(hnh_ultra_lighting(), (1, "ultra".into()));
        // SAFETY: ce processus n'a que cet essai.
        unsafe { std::env::set_var("LARP_HNH_LUMIERE_ULTRA", "2") };
        load(chemin.clone());
        assert_eq!(hnh_ultra_lighting(), (2, "ultra".into()));

        let def = larp_game::settings::SETTINGS.iter().find(|s| s.key == "hnh_ultra_lighting").unwrap();
        for (choix, posee, dit) in [(1, true, "est allégée"), (2, true, "est très allégée"), (1, false, "Refusée"), (2, false, "Refusée")] {
            set_hnh_ultra(choix, posee);
            let phrase = ours_status(def);
            assert!(phrase.contains(dit) && phrase.chars().count() <= usize::from(COLUMNS - 2), "{phrase}");
        }
        std::fs::remove_dir_all(dossier).unwrap();
    }

    #[test]
    fn the_screen_effects_help_fits_the_panel() {
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            let def = larp_game::settings::SETTINGS.iter().find(|s| s.key == key).expect(key);
            let about = wrap(def.about, (COLUMNS - 2) as usize);
            assert!(about.len() <= ABOUT_ROWS, "{key}: {about:?}");
            assert!(def.about.starts_with("Experimental"), "{key}");
            assert!(def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT), "{key}");
        }
    }
}
