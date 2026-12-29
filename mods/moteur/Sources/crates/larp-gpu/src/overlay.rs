//! Panels of text the layer draws over the frame it presents: the settings
//! menu (`larp_hle::settings`) in the middle, the performance panel
//! ([`perf`]) in the right edge, the pipelines' progress
//! (`crate::pipeline`) in the middle of the top, and the performance
//! advisor's alert or limiter bar ([`advisor`]) under it, each shown and
//! hidden on its own.
//! Drawn on the host side, at the output size, after the title's frame is
//! copied into the swap chain's buffer.
//!
//! A panel is opaque. It is drawn into pixels on the processor once per
//! change of its content, into an upload buffer of its own, and each
//! present while it shows copies that buffer into the back buffer
//! (`CopyTextureRegion`), on either path a picture reaches the swap chain
//! by (`Host::present`, and frame generation's own presents). With none
//! shown, the present reads one flag and nothing else is done; nothing runs
//! on the recording threads. The performance panel is rasterized and
//! uploaded by its own worker, so a present only records the copy.

pub mod advisor;
pub mod hnh_fenetre;
pub mod hnh_mods;
mod font;
pub mod perf;
#[path = "gpt_overlay.rs"]
mod gpt_overlay;

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// The colour of a span of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Dim,
    /// A value as it stands.
    Value,
    /// A value fixed elsewhere (by the environment).
    Fixed,
    /// "Takes effect at once".
    Now,
    /// "Takes effect at the next start".
    Later,
    /// A colour of its own (the performance panel's memory pools).
    Rgb([u8; 3]),
}

/// What a row is, which sets its height and its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Band {
    Plain,
    /// The panel's title row.
    Title,
    /// The row the cursor is on.
    Selected,
    /// A menu row with an inline track between two grid columns. The mark
    /// is in 65,535ths of the track.
    Slider { selected: bool, start: u16, end: u16, mark: u16 },
    /// A thin row with a line across.
    Rule,
    /// A bar graph across the row, oldest bar first, the newest against
    /// the right margin: each bar's height (255 the row's) and colour.
    /// Its spans are not drawn.
    Bars(Vec<(u8, Tone)>),
    /// A row of two lines' height whose first span is drawn at twice the
    /// size (each of its characters takes two columns); the other spans
    /// stand on its baseline.
    Head,
    /// A thin bar across the row, `thick` pixels high before scaling, a
    /// pixel below the row's top: a dim track, the parts laid on it from
    /// the left (each's length in 65,535ths of the track, and its colour),
    /// and a light mark across the row's height at `mark` (the same
    /// scale). The row is three pixels higher than the bar. Its spans are
    /// not drawn.
    Meter { parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8 },
}

/// Text at a column of the panel's grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub column: u16,
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub band: Band,
    pub spans: Vec<Span>,
}

/// A panel: rows of spans on a grid `columns` characters wide (what is
/// past the edge is cut).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub columns: u16,
    pub rows: Vec<Row>,
}

/// A place a panel is drawn at, each with a panel of its own: the middle
/// of the output (the menu's, [`show`]), its right edge
/// ([`show_in_corner`]), the middle of its top ([`show_at_top`]) and,
/// under that, the advisor's ([`show_alert`]): never over the F9 panel,
/// made smaller to fit. While the settings menu can be drawn it is alone.
/// (HNH build: the corner's panel stands elsewhere if [`CORNER_SPOT`] asks.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Middle = 0,
    Corner = 1,
    Top = 2,
    /// In the middle of the top too, below the panel at [`Place::Top`]
    /// while that one shows (the startup progress bar is never covered).
    Alert = 3,
    /// HNH : contre le bord gauche, le menu de mods ([`hnh_mods`]).
    Left = 4,
}

const PLACES: [Place; 5] = [Place::Middle, Place::Corner, Place::Top, Place::Alert, Place::Left];

/// A place's panel: whether it shows, and the panel with its number (one
/// more at each show, over all places).
struct Slot {
    shown: AtomicBool,
    panel: Mutex<Option<(u64, Panel)>>,
}

static SLOTS: [Slot; 5] = [const { Slot { shown: AtomicBool::new(false), panel: Mutex::new(None) } }; 5];
/// Whether any panel shows: the one thing the present reads while none does.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Held while a place's flag and [`SHOWN`] change together, so that one
/// place hiding does not clear [`SHOWN`] while the other is being shown.
static CHANGING: Mutex<()> = Mutex::new(());
static NUMBER: AtomicU64 = AtomicU64::new(0);

fn put(place: Place, panel: Panel) {
    let slot = &SLOTS[place as usize];
    let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    *slot.panel.lock().unwrap_or_else(|e| e.into_inner()) = Some((number, panel));
    mark_shown(place);
}

fn mark_shown(place: Place) {
    let slot = &SLOTS[place as usize];
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    slot.shown.store(true, Ordering::Release);
    SHOWN.store(true, Ordering::Release);
}

fn take_away(place: Place) {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    SLOTS[place as usize].shown.store(false, Ordering::Release);
    SHOWN.store(SLOTS.iter().any(|s| s.shown.load(Ordering::Acquire)), Ordering::Release);
}

/// Shows `panel` in the middle from the next present on, in place of the
/// one shown there.
pub fn show(panel: Panel) {
    put(Place::Middle, panel);
}

/// Shows no panel in the middle from the next present on.
pub fn hide() {
    take_away(Place::Middle);
}

/// Shows `panel` in the right edge from the next present on, in place
/// of the one shown there.
pub(crate) fn show_in_corner(panel: Panel) {
    put(Place::Corner, panel);
}

/// Shows no panel in the corner from the next present on.
pub(crate) fn hide_corner() {
    take_away(Place::Corner);
}

/// F9 size relative to the monitor's text scale. At 96 DPI, 50% of the
/// normal 0.75 scale would be below the renderer's 0.5 glyph scale floor.
static PANEL_PERCENT: AtomicU32 = AtomicU32::new(100);

/// Resize the F9 panel on its next drawing, within 75% to 200%.
pub fn ask_panel_scale(percent: u32) {
    PANEL_PERCENT.store(percent.clamp(75, 200), Ordering::Relaxed);
    // HNH build: the settings are applied before the title runs, so the F9
    // panel's place (`LARP_HNH_COMPTEUR_POS`) is read here, and said in the
    // log from the start rather than at the first F9. Once read, one load.
    corner_spot();
}

/// The requested F9 size before fitting the panel to the output.
pub fn panel_scale() -> u32 {
    PANEL_PERCENT.load(Ordering::Relaxed)
}

/// HNH build, `LARP_HNH_COMPTEUR_POS=X,Y` (unset by default, read once):
/// where the corner's panel (F9, the performance panel) stands, so that it
/// need not cover what the title draws in its top left corner. X and Y are
/// whole percentages, 0 to 100, of the free span along each axis
/// (`copy::corner_at`): `0,0` is VODKA's top left corner, `100,100` the
/// bottom right one, and the panel is whole on the output with VODKA's
/// inset on every side, whatever its size. Unset or empty: the HNH GPT
/// place (`gpt_overlay`: the right edge), nothing said. Anything else: that
/// place too, and one warning. The menu's
/// panel and the top banner stay where they were, and so does what is
/// drawn: no pipeline, no shader (the prefix is runtime only,
/// `pipeline::manifest`).
const CORNER_SPOT: &str = "LARP_HNH_COMPTEUR_POS";

/// What [`CORNER_SPOT`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CornerSpot {
    /// Unset or empty: the default place.
    Vodka,
    /// `X,Y`: hundredths of the free span, each from 0 to 100.
    At(u32, u32),
    /// Anything else: the default place, said once.
    Unreadable,
}

/// [`CORNER_SPOT`]'s `value` read: two whole numbers from 0 to 100 with a
/// comma between them (digits only; spaces around either are left out).
/// Nothing is clamped: a number past 100 is unreadable, as a missing one.
fn corner_spot_of(value: Option<&str>) -> CornerSpot {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return CornerSpot::Vodka;
    };
    let percent = |part: &str| {
        let part = part.trim();
        // Digits only: `parse` alone would take "+5".
        let digits = part.bytes().all(|b| b.is_ascii_digit());
        part.parse::<u32>().ok().filter(|p| digits && *p <= 100)
    };
    match value.split_once(',').map(|(x, y)| (percent(x), percent(y))) {
        Some((Some(x), Some(y))) => CornerSpot::At(x, y),
        _ => CornerSpot::Unreadable,
    }
}

/// [`CORNER_SPOT`], read from the environment the first time (and said in
/// the log then, if it is set): `None` is the default place. After that, one
/// load: nothing else is added to a present that draws the panel, and
/// nothing at all to one that does not.
fn corner_spot() -> Option<(u32, u32)> {
    static SPOT: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *SPOT.get_or_init(|| {
        let value = std::env::var_os(CORNER_SPOT);
        // A value that is not Unicode is unreadable too.
        let asked = match &value {
            None => CornerSpot::Vodka,
            Some(v) => v.to_str().map_or(CornerSpot::Unreadable, |v| corner_spot_of(Some(v))),
        };
        match asked {
            CornerSpot::Vodka => None,
            CornerSpot::At(x, y) => {
                tracing::info!(
                    "HNH compteur: placed at {x}%,{y}% of the free span ({CORNER_SPOT}: the F9 panel, whole \
                     on the output; 0,0 is VODKA's top left corner, 100,100 the bottom right one)"
                );
                Some((x, y))
            }
            CornerSpot::Unreadable => {
                tracing::warn!(
                    ?value,
                    "HNH compteur: {CORNER_SPOT} is not X,Y, two whole numbers from 0 to 100; the F9 panel \
                     stays at its default place"
                );
                None
            }
        }
    })
}

/// Shows `panel` in the middle of the top from the next present on, in
/// place of the one shown there.
pub(crate) fn show_at_top(panel: Panel) {
    put(Place::Top, panel);
}

/// Shows no panel at the top from the next present on.
pub(crate) fn hide_top() {
    take_away(Place::Top);
}

/// Shows the advisor's `panel` under the top's from the next present on.
pub(crate) fn show_alert(panel: Panel) {
    put(Place::Alert, panel);
}

/// Shows no advisor panel from the next present on.
pub(crate) fn hide_alert() {
    take_away(Place::Alert);
}

/// Whether the settings menu shows (its panel in the middle).
pub(crate) fn menu_shown() -> bool {
    SLOTS[Place::Middle as usize].shown.load(Ordering::Acquire)
}

/// Whether a panel is to be drawn (HNH: or the mod menu's window, over the panels).
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire) || hnh_fenetre::ouverte()
}

/// A cell of the grid before scaling: the smoothed glyph (10 x 18) and a
/// pixel of space on either side and below it.
const CELL_W: u32 = 12;
const GLYPH_H: u32 = 18;
/// Rows' heights before scaling, and the panel's margin.
const ROW_H: u32 = 26;
const TITLE_H: u32 = 34;
const RULE_H: u32 = 12;
const MARGIN: u32 = 20;

/// How a panel is drawn: the scale of its pixels, and its spacing before
/// scaling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// Pixels of the picture for one before scaling; need not be whole.
    scale: f32,
    /// Around the rows, and between the panel's sides and its text.
    margin: u32,
    /// A plain row's height.
    row: u32,
    /// A line around the panel.
    border: bool,
}

impl Look {
    /// The settings menu's, at a whole scale.
    fn menu(scale: u32) -> Look {
        Look { scale: scale as f32, margin: MARGIN, row: ROW_H, border: true }
    }

    /// The corner and top banner panels: closer set, with a crisp launcher card border.
    fn corner(scale: f32) -> Look {
        Look { scale, margin: 12, row: 22, border: true }
    }

    /// A length before scaling, in the picture's pixels.
    fn px(&self, v: u32) -> u32 {
        (v as f32 * self.scale).round() as u32
    }
}

/// Theme palette for all in-game overlays (F9 performance HUD, F10 settings
/// menu, and pipeline compilation banner). The HNH night theme is the
/// default. Explicit presets and custom colour tokens remain available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OverlayPalette {
    bg: [u8; 3],
    bg_elevated: [u8; 3],
    surface: [u8; 3],
    surface_hover: [u8; 3],
    border: [u8; 3],
    border_strong: [u8; 3],
    fg: [u8; 3],
    fg_muted: [u8; 3],
    fg_subtle: [u8; 3],
    accent: [u8; 3],
    ok: [u8; 3],
    warn: [u8; 3],
    danger: [u8; 3],
}

fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round().clamp(0.0, 255.0) as u8)
}

fn parse_hex_rgb(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

impl OverlayPalette {
    const MIAMI: Self = Self {
        bg: [0x09, 0x11, 0x25],
        bg_elevated: [0x16, 0x24, 0x43],
        surface: [0x1d, 0x30, 0x50],
        surface_hover: [0x35, 0x46, 0x6a],
        border: [0x31, 0x46, 0x68],
        border_strong: [0x51, 0x6a, 0x87],
        fg: [0xff, 0xf6, 0xed],
        fg_muted: [0xbd, 0xcd, 0xe7],
        fg_subtle: [0x86, 0xa2, 0xca],
        accent: [0xff, 0x86, 0xa2],
        ok: [0x5e, 0xed, 0xda],
        warn: [0xff, 0xc3, 0x95],
        danger: [0xff, 0x79, 0x74],
    };

    const EMBER: Self = Self {
        bg: [0x0c, 0x0b, 0x0a],
        bg_elevated: [0x14, 0x12, 0x10],
        surface: [0x1c, 0x19, 0x17],
        surface_hover: [0x26, 0x22, 0x1f],
        border: [0x2a, 0x25, 0x22],
        border_strong: [0x43, 0x3b, 0x35],
        fg: [0xf5, 0xf2, 0xee],
        fg_muted: [0xa8, 0x9f, 0x96],
        fg_subtle: [0x73, 0x6a, 0x62],
        accent: [0xf9, 0x73, 0x16],
        ok: [0x4a, 0xde, 0x80],
        warn: [0xfb, 0xbf, 0x24],
        danger: [0xf8, 0x71, 0x71],
    };

    const OBSIDIAN: Self = Self {
        bg: [0x0c, 0x0c, 0x0c],
        bg_elevated: [0x12, 0x12, 0x12],
        surface: [0x18, 0x18, 0x18],
        surface_hover: [0x22, 0x22, 0x22],
        border: [0x26, 0x26, 0x26],
        border_strong: [0x3e, 0x3e, 0x3e],
        fg: [0xf2, 0xf2, 0xf2],
        fg_muted: [0xa3, 0xa3, 0xa3],
        fg_subtle: [0x6e, 0x6e, 0x6e],
        accent: [0xf5, 0xf5, 0xf5],
        ok: [0x7f, 0xa6, 0x8a],
        warn: [0xbf, 0xa0, 0x6c],
        danger: [0xbf, 0x75, 0x75],
    };

    const PAPER: Self = Self {
        bg: [0xf7, 0xf6, 0xf3],
        bg_elevated: [0xfd, 0xfd, 0xfc],
        surface: [0xef, 0xed, 0xe8],
        surface_hover: [0xe5, 0xe2, 0xdb],
        border: [0xde, 0xdb, 0xd4],
        border_strong: [0xb5, 0xb0, 0xa6],
        fg: [0x14, 0x14, 0x13],
        fg_muted: [0x52, 0x50, 0x4c],
        fg_subtle: [0x82, 0x7f, 0x78],
        accent: [0x14, 0x14, 0x13],
        ok: [0x3f, 0x6b, 0x4b],
        warn: [0x8f, 0x6c, 0x2e],
        danger: [0x94, 0x3d, 0x3d],
    };

    const ZINC: Self = Self {
        bg: [0x18, 0x18, 0x1b],
        bg_elevated: [0x1f, 0x1f, 0x23],
        surface: [0x27, 0x27, 0x2c],
        surface_hover: [0x31, 0x31, 0x38],
        border: [0x32, 0x32, 0x3a],
        border_strong: [0x4d, 0x4d, 0x59],
        fg: [0xf4, 0xf4, 0xf6],
        fg_muted: [0xa1, 0xa1, 0xaa],
        fg_subtle: [0x71, 0x71, 0x7a],
        accent: [0xf4, 0xf4, 0xf6],
        ok: [0x7e, 0xa6, 0x8d],
        warn: [0xc2, 0xa4, 0x6e],
        danger: [0xc2, 0x78, 0x7c],
    };

    const CHALK: Self = Self {
        bg: [0xe6, 0xe6, 0xe4],
        bg_elevated: [0xf0, 0xf0, 0xee],
        surface: [0xdc, 0xdc, 0xd9],
        surface_hover: [0xd0, 0xd0, 0xcc],
        border: [0xc4, 0xc4, 0xc0],
        border_strong: [0x92, 0x92, 0x8d],
        fg: [0x17, 0x17, 0x17],
        fg_muted: [0x4a, 0x4a, 0x48],
        fg_subtle: [0x72, 0x72, 0x6f],
        accent: [0x1a, 0x1a, 0x1a],
        ok: [0x38, 0x61, 0x44],
        warn: [0x87, 0x64, 0x28],
        danger: [0x8c, 0x38, 0x38],
    };

    const INK: Self = Self {
        bg: [0x00, 0x00, 0x00],
        bg_elevated: [0x08, 0x08, 0x08],
        surface: [0x11, 0x11, 0x11],
        surface_hover: [0x1d, 0x1d, 0x1d],
        border: [0x2c, 0x2c, 0x2c],
        border_strong: [0x68, 0x68, 0x68],
        fg: [0xff, 0xff, 0xff],
        fg_muted: [0xc2, 0xc2, 0xc2],
        fg_subtle: [0x80, 0x80, 0x80],
        accent: [0xff, 0xff, 0xff],
        ok: [0xff, 0xff, 0xff],
        warn: [0xb8, 0xb8, 0xb8],
        danger: [0xff, 0xff, 0xff],
    };

    fn from_preset(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "miami" => Some(Self::MIAMI),
            "ember" => Some(Self::EMBER),
            "obsidian" => Some(Self::OBSIDIAN),
            "paper" => Some(Self::PAPER),
            "zinc" => Some(Self::ZINC),
            "chalk" => Some(Self::CHALK),
            "ink" => Some(Self::INK),
            _ => None,
        }
    }

    fn parse(spec: &str) -> Self {
        let mut p = Self::EMBER;
        for part in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((key, val)) = part.split_once('=') {
                if key.eq_ignore_ascii_case("preset") {
                    if let Some(preset) = Self::from_preset(val) {
                        p = preset;
                    }
                    continue;
                }
                let Some(rgb) = parse_hex_rgb(val) else { continue };
                match key.trim().to_ascii_lowercase().as_str() {
                    "bg" => p.bg = rgb,
                    "bg-elevated" => p.bg_elevated = rgb,
                    "surface" => p.surface = rgb,
                    "surface-hover" => p.surface_hover = rgb,
                    "border" => p.border = rgb,
                    "border-strong" => p.border_strong = rgb,
                    "fg" => p.fg = rgb,
                    "fg-muted" => p.fg_muted = rgb,
                    "fg-subtle" => p.fg_subtle = rgb,
                    "accent" => p.accent = rgb,
                    "ok" => p.ok = rgb,
                    "warn" => p.warn = rgb,
                    "danger" => p.danger = rgb,
                    _ => {}
                }
            } else if let Some(preset) = Self::from_preset(part) {
                p = preset;
            }
        }
        p
    }

    fn selected_band(&self) -> [u8; 3] {
        blend(self.surface, self.accent, 0.12)
    }

    fn text(&self) -> [u8; 3] {
        blend(self.fg, self.fg_muted, 0.12)
    }
}

fn palette() -> &'static OverlayPalette {
    static PALETTE: OnceLock<OverlayPalette> = OnceLock::new();
    PALETTE.get_or_init(|| {
        std::env::var("LARP_OVERLAY_THEME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|s| OverlayPalette::parse(&s))
            .unwrap_or(OverlayPalette::MIAMI)
    })
}

pub(crate) fn accent_rgb() -> [u8; 3] {
    palette().accent
}

pub(crate) fn ok_rgb() -> [u8; 3] {
    palette().ok
}

pub(crate) fn warn_rgb() -> [u8; 3] {
    palette().warn
}

pub(crate) fn danger_rgb() -> [u8; 3] {
    palette().danger
}

pub(crate) fn free_rgb() -> [u8; 3] {
    palette().border_strong
}

pub(crate) fn other_rgb() -> [u8; 3] {
    palette().fg_subtle
}

pub(crate) fn unnamed_rgb() -> [u8; 3] {
    palette().surface_hover
}

fn tone(t: Tone) -> [u8; 3] {
    let p = palette();
    match t {
        Tone::Heading => p.fg,
        Tone::Text => p.text(),
        Tone::Dim => p.fg_muted,
        Tone::Value => p.accent,
        Tone::Fixed => p.warn,
        Tone::Now => p.ok,
        Tone::Later => p.warn,
        Tone::Rgb(colour) => colour,
    }
}

fn row_height(band: &Band, look: &Look) -> u32 {
    match band {
        Band::Title => TITLE_H,
        Band::Rule => RULE_H,
        Band::Bars(_) | Band::Head => 2 * look.row,
        Band::Meter { thick, .. } => u32::from(*thick) + 3,
        Band::Plain | Band::Selected | Band::Slider { .. } => look.row,
    }
}

/// Where the first row starts before scaling: a title row against the
/// border, any other a margin below it.
fn top(panel: &Panel, look: &Look) -> u32 {
    if panel.rows.first().is_some_and(|r| r.band == Band::Title) { 1 } else { look.margin }
}

/// The panel's size in pixels before scaling.
fn size(panel: &Panel, look: &Look) -> (u32, u32) {
    let width = 2 * look.margin + u32::from(panel.columns) * CELL_W;
    let height = top(panel, look) + look.margin + panel.rows.iter().map(|r| row_height(&r.band, look)).sum::<u32>();
    (width, height)
}

/// The largest whole scale at which the menu's panel fits the output, from
/// one for each 1080 rows of it; 0 if it does not fit at 1.
fn scale(panel: &Panel, width: u32, height: u32) -> u32 {
    let (w, h) = size(panel, &Look::menu(1));
    let mut s = (height / 1080).max(1);
    while s > 0 && (w * s > width || h * s > height) {
        s -= 1;
    }
    s
}

/// The pointer's fractional column on the settings slider row. During a
/// drag keep tracking horizontally even if the pointer leaves the row.
/// The cursor is normalized to the client area, which may stretch the output.
pub fn menu_slider_column(output: (u32, u32), cursor: [f32; 2], dragging: bool) -> Option<f32> {
    let slot = &SLOTS[Place::Middle as usize];
    if !slot.shown.load(Ordering::Acquire) {
        return None;
    }
    let guard = slot.panel.lock().unwrap_or_else(|e| e.into_inner());
    slider_column(&guard.as_ref()?.1, output, cursor, dragging)
}

fn slider_column(panel: &Panel, (width, height): (u32, u32), [x, y]: [f32; 2], dragging: bool) -> Option<f32> {
    let s = scale(panel, width, height);
    if s == 0 {
        return None;
    }
    let look = Look::menu(s);
    let (w, h) = size(panel, &look);
    let local = |v: f32, output, extent| (v * output as f32 - ((output - extent * s) / 2) as f32) / s as f32;
    let y = local(y, height, h);
    let mut at = top(panel, &look);
    for row in &panel.rows {
        let bottom = at + row_height(&row.band, &look);
        if matches!(row.band, Band::Slider { .. }) && (dragging || (at as f32..bottom as f32).contains(&y)) {
            return Some((local(x, width, w) - look.margin as f32) / CELL_W as f32);
        }
        at = bottom;
    }
    None
}

/// A panel drawn: `width` x `height` pixels, RGB, rows top to bottom.
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<[u8; 3]>,
}

/// Draws `panel` as `look` has it. An edge is its place before scaling
/// times the look's scale, rounded to a pixel. A glyph's pixels are laid
/// over the picture by how much of each of the picture's they cover, so
/// text keeps its shape at a scale that is not whole; at a whole scale
/// every pixel is covered wholly or not at all.
fn raster(panel: &Panel, look: Look) -> Picture {
    raster_with_banner(panel,look,false)
}
fn raster_with_banner(panel: &Panel, look: Look,banner:bool) -> Picture {
    let p = palette();
    let (w, h) = size(panel, &look);
    let px = |v: u32| look.px(v);
    let (width, height) = (px(w).max(1), px(h).max(1));
    let one = px(1).max(1);
    let mut pixels = vec![p.bg; (width * height) as usize];
    let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32, colour: [u8; 3]| {
        let (x0, x1) = (x0.min(width), x1.min(width));
        for y in y0..y1.min(height) {
            let row = (y * width) as usize;
            if x0 < x1 {
                pixels[row + x0 as usize..row + x1 as usize].fill(colour);
            }
        }
    };
    if look.border {
        fill(0, 0, width, one, p.border_strong);
        fill(0, height - one, width, height, p.border_strong);
        fill(0, 0, one, height, p.border_strong);
        fill(width - one, 0, width, height, p.border_strong);
    }
    if banner {
        for x in 0..width {
            let t=x as f32/width as f32;
            fill(x,0,x+1,height,blend([55,17,60],[15,19,49],t));
        }
        fill(0,0,px(4),height,[255,82,150]);
        fill(width-px(4),0,width,height,[90,237,208]);
    }
    let mut y = top(panel, &look);
    // Text, drawn once the bands are down: column, end, top before scaling, the
    // glyphs' size (1, or 2 for a head row's first span), text, colour.
    let mut texts: Vec<(u32, u32, u32, u32, &str, [u8; 3])> = Vec::new();
    for row in &panel.rows {
        let rh = row_height(&row.band, &look);
        let (y0, y1) = (px(y), px(y + rh));
        match &row.band {
            Band::Title => {
                fill(one, y0, width - one, y1, p.bg_elevated);
                fill(one, y1.saturating_sub(one), width - one, y1, p.border);
                // Underline the active tab in addition to the coloured text.
                if let Some(active) = row.spans.iter().find(|s| s.tone == Tone::Value) {
                    let x = look.margin + u32::from(active.column) * CELL_W;
                    let end = x + active.text.chars().count() as u32 * CELL_W;
                    fill(px(x), y1.saturating_sub(px(3)), px(end), y1, p.accent);
                }
            }
            Band::Selected | Band::Slider { selected: true, .. } => {
                let left = px(look.margin / 2);
                let right = width.saturating_sub(left);
                fill(left, y0, right, y1, p.selected_band());
                fill(left, y0, left + px(3).max(1), y1, p.accent);
                fill(right.saturating_sub(px(3)), y0, right, y1, p.warn);
            }
            Band::Rule => {
                let line = px(y + rh / 2);
                fill(px(look.margin), line, width - px(look.margin), line + one, p.border);
                fill(px(look.margin), line, px(look.margin + 2 * CELL_W), line + one, p.ok);
            }
            Band::Bars(bars) => {
                // A baseline, and the bars standing on it in slots of three
                // (two of bar, one of gap) before scaling.
                let (left, right) = (look.margin, w - look.margin);
                let base = y + rh - 1;
                fill(px(left), px(base), px(right), y1, p.border);
                let shown = bars.len().min(((right - left) / 3) as usize);
                let mut x = right - shown as u32 * 3;
                for &(tall, tone_of) in &bars[bars.len() - shown..] {
                    let bar = (u32::from(tall) * (rh - 2) / 255).max(u32::from(tall > 0));
                    fill(px(x), px(base - bar), px(x + 2), px(base), tone(tone_of));
                    x += 3;
                }
                y += rh;
                continue;
            }
            Band::Meter { parts, mark, thick } => {
                let (left, right) = (px(look.margin), px(w - look.margin));
                let (top, bottom) = (px(y + 1), px(y + 1 + u32::from(*thick)));
                let bottom = bottom.max(top + 1);
                fill(left, top, right, bottom, p.surface);
                let along = |at: u64| left + (at * u64::from(right - left) / u64::from(u16::MAX)) as u32;
                if banner {
                    let done=along(parts.first().map_or(0,|part|u64::from(part.0)));
                    for x in left..right {
                        let t=(x-left) as f32/(right-left).max(1) as f32;
                        let c=if x>=done {[64,44,86]} else if done-x<=one*2 {[255,247,224]}
                            else if t<0.7 {blend([255,64,159],[255,181,98],t/0.7)}
                            else {blend([255,181,98],[77,255,218],(t-0.7)/0.3)};
                        fill(x,top,x+1,bottom,c);
                    }
                    y+=rh;
                    continue;
                }
                let mut at = 0u64;
                for &(len, colour) in parts {
                    let next = (at + u64::from(len)).min(u64::from(u16::MAX));
                    fill(along(at), top, along(next), bottom, colour);
                    at = next;
                }
                if let Some(mark) = mark {
                    let x = along(u64::from(*mark)).min(right - one);
                    fill(x, y0, x + one, y1, p.fg);
                }
                y += rh;
                continue;
            }
            Band::Plain | Band::Head | Band::Slider { selected: false, .. } => {}
        }
        if let Band::Slider { start, end, mark, .. } = row.band {
            let edge = |col| px(look.margin + u32::from(col) * CELL_W);
            let (left, right) = (edge(start), edge(end));
            let mid = y + rh / 2;
            fill(left, px(mid - 2), right, px(mid + 2), p.border_strong);
            let x = left + (u64::from(right.saturating_sub(left)) * u64::from(mark) / u64::from(u16::MAX)) as u32;
            fill(left, px(mid - 2), x, px(mid + 2), p.accent);
            fill(x.saturating_sub(px(3)), px(mid - 8), x + px(3), px(mid + 8), p.fg);
        }
        // Glyphs sit in the middle of their row. In a head row the first
        // span's are twice the size and the others stand on its baseline (a
        // glyph's is 14 of its 18 rows down).
        let head = row.band == Band::Head;
        let first = y + rh.saturating_sub(GLYPH_H * if head { 2 } else { 1 }) / 2;
        for (n, span) in row.spans.iter().enumerate() {
            let (big, at) = match (head, n) {
                (true, 0) => (2, first),
                (true, _) => (1, first + 14),
                (false, _) => (1, first),
            };
            // Text never paints across the neighbouring value/status. Clip by
            // glyph cells, not UTF-8 bytes, including double-width HUD digits.
            let end = row.spans.get(n + 1)
                .map_or(panel.columns, |next| next.column.saturating_sub(1).min(panel.columns));
            let end = match row.band {
                Band::Slider { start, .. } if span.column < start => end.min(start.saturating_sub(1)),
                _ => end,
            };
            texts.push((u32::from(span.column), u32::from(end), at, big, span.text.as_str(), tone(span.tone)));
        }
        y += rh;
    }
    if look.border {
        let stripe = px(2).max(1);
        let bottom = (one + stripe).min(height);
        // Three flat colour fields, rasterised only when a panel changes.
        let sunset = width * 5 / 8;
        let sea = width * 7 / 8;
        fill(one, one, sunset, bottom, p.accent);
        fill(sunset, one, sea, bottom, p.warn);
        fill(sea, one, width.saturating_sub(one), bottom, p.ok);
    }
    for (column, end, top, big, text, colour) in texts {
        for (i, c) in text.chars().enumerate() {
            let column = column + i as u32 * big;
            if column + big > end {
                break;
            }
            if c == ' ' {
                continue;
            }
            let glyph = font::glyph(c);
            let left = look.margin + column * CELL_W + big;
            // The picture's pixels for one of the glyph's.
            let k = look.scale * big as f32;
            let (x0, y0) = (px(left), px(top));
            // Sampling below uses the rounded origin. Rounding the far
            // edge separately can lose the final partial column or row.
            let x1 = (x0 + (glyph[0].len() as f32 * k).ceil() as u32).min(width);
            let y1 = (y0 + (GLYPH_H as f32 * k).ceil() as u32).min(height);
            for y in y0..y1 {
                let (v0, v1) = ((y - y0) as f32 / k, (y + 1 - y0) as f32 / k);
                for x in x0..x1 {
                    let (u0, u1) = ((x - x0) as f32 / k, (x + 1 - x0) as f32 / k);
                    let mut cover = 0.0f32;
                    for gy in (v0 as usize)..glyph.len().min(v1.ceil() as usize) {
                        let tall = v1.min(gy as f32 + 1.0) - v0.max(gy as f32);
                        for gx in (u0 as usize)..glyph[gy].len().min(u1.ceil() as usize) {
                            if glyph[gy][gx] {
                                cover += tall * (u1.min(gx as f32 + 1.0) - u0.max(gx as f32));
                            }
                        }
                    }
                    let cover = (cover / ((u1 - u0) * (v1 - v0))).clamp(0.0, 1.0);
                    if cover > 0.0 {
                        let at = (y * width + x) as usize;
                        let under = pixels[at];
                        pixels[at] = std::array::from_fn(|n| {
                            (f32::from(under[n]) + (f32::from(colour[n]) - f32::from(under[n])) * cover).round() as u8
                        });
                    }
                }
            }
        }
    }
    Picture {
        width,
        height,
        pixels,
    }
}

/// How a back buffer's texel is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Texel {
    Rgba8,
    Bgra8,
    Rgb10a2,
    /// Four half floats; the colours are made linear.
    Rgba16f,
}

impl Texel {
    pub(crate) fn bytes(self) -> usize {
        if self == Texel::Rgba16f { 8 } else { 4 }
    }
}

/// An f32 in [0, 1] as an IEEE half (normal values and zero only).
fn half(v: f32) -> u16 {
    if v <= 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    ((exp as u16) << 10) | ((bits >> 13) & 0x3FF) as u16
}

/// Writes `picture` into `to`, rows `pitch` bytes apart, as `texel`s.
/// The colours are display values: stored as they are in the eight- and
/// ten-bit formats (which the title's frame fills with display values),
/// made linear for the float one. HDR10 uploads use the paper white bits
/// captured with the output, including when a worker draws the panel later.
///
/// # Safety
/// `to` must be writable for `pitch * picture.height` bytes, and `pitch`
/// at least `picture.width * texel.bytes()`.
pub(crate) unsafe fn encode_with_white(picture: &Picture, texel: Texel, to: *mut u8, pitch: usize, pq_white: Option<u32>) {
    let pq = pq_white.map(f32::from_bits);
    let mut pq_cache: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    let linear = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    for y in 0..picture.height as usize {
        let row = &picture.pixels[y * picture.width as usize..(y + 1) * picture.width as usize];
        // SAFETY: inside the caller's rows.
        let out = unsafe { to.add(y * pitch) };
        for (x, &[r, g, b]) in row.iter().enumerate() {
            // SAFETY: as above; `x` is below the width.
            unsafe {
                match texel {
                    Texel::Rgba8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([r, g, b, 255]),
                    Texel::Bgra8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([b, g, r, 255]),
                    Texel::Rgb10a2 => {
                        let ten = |v: u8| u32::from(v) * 1023 / 255;
                        let v = match pq {
                            Some(white) => *pq_cache
                                .entry([r, g, b])
                                .or_insert_with(|| crate::hdr::pq_word([r, g, b], white)),
                            None => ten(r) | ten(g) << 10 | ten(b) << 20 | 3 << 30,
                        };
                        out.add(4 * x).cast::<u32>().write_unaligned(v);
                    }
                    Texel::Rgba16f => {
                        let v = [half(linear(r)), half(linear(g)), half(linear(b)), half(1.0)];
                        out.add(8 * x).cast::<[u16; 4]>().write_unaligned(v);
                    }
                }
            }
        }
    }
}

/// Snapshot the new panel under the same lock as its generation. Fitting,
/// rasterizing and uploading all happen after releasing the lock.
fn changed_panel(place: Place, drawn: u64) -> Option<(u64, Panel)> {
    let panel = SLOTS[place as usize].panel.lock().unwrap_or_else(|e| e.into_inner());
    let (number, panel) = panel.as_ref()?;
    (*number != drawn).then(|| (*number, panel.clone()))
}

pub(crate) use copy::record;
use copy::{Output as CornerOutput, Prepared, prepare_corner};

/// The copy of the drawn panel into the back buffer (D3D12).
mod copy {
    use std::sync::Mutex;

    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    use super::{Look, PLACES, Panel, Picture, Place, SLOTS, Texel, changed_panel, encode_with_white, perf, raster, scale, size};

    /// A place's drawn panel: an upload buffer laid out as a texture of the
    /// back buffer's format, for one output, and the number of the panel in
    /// it. A changed panel is drawn into a new buffer; the one before lives
    /// on with the lists that copy from it.
    struct Drawn {
        output: Output,
        panel: Option<Prepared>,
        number: u64,
        /// The panel of `number`, kept to fit it again when the room
        /// around it changes (the advisor's, [`Place::Alert`]).
        source: Panel,
        /// The room `look` was fitted to; [`Room::default`] but for the
        /// advisor's.
        room: Room,
        /// The look `panel` is drawn at; `None` when `source` fits nowhere.
        /// Kept, so a panel that fits nowhere costs nothing at each present
        /// until it, the output or its room changes.
        look: Option<Look>,
    }

    /// What the advisor's panel keeps clear of, in the output's pixels,
    /// from the panels recorded before it in the same present: the F9
    /// panel's left, right and bottom edges, and the bottom of the top's panel
    /// (0 for a panel not drawn).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct Room {
        reserve_alert: bool,
        /// HNH: F9 can stand against the right side, with the room on its left.
        corner_left: u32,
        corner_right: u32,
        corner_bottom: u32,
        top_bottom: u32,
    }

    /// Both drawing paths key their uploads by the same snapshot. A size or
    /// HDR paper white change also prevents publishing a stale F9 upload.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct Output {
        width: u32,
        height: u32,
        format: DXGI_FORMAT,
        panel_percent: Option<u32>,
        pq_white: Option<u32>,
    }

    impl Output {
        /// An existing HDR upload can stay visible while F9 redraws at a new
        /// brightness. A resize, scale change or SDR transition must discard it.
        pub(super) fn only_white_changed(self, next: Self) -> bool {
            self.pq_white.is_some() && next.pq_white.is_some()
                && self != next && Self { pq_white: next.pq_white, ..self } == next
        }

        fn new(place: Place, width: u32, height: u32, format: DXGI_FORMAT, hdr_white: Option<f32>) -> Self {
            let panel_percent = (place == Place::Corner).then(super::panel_scale);
            let pq_white = if format == DXGI_FORMAT_R10G10B10A2_UNORM { hdr_white.map(f32::to_bits) } else { None };
            Self { width, height, format, panel_percent, pq_white }
        }
    }

    #[derive(Clone)]
    pub(super) struct Prepared {
        buffer: ID3D12Resource,
        footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
        inset: u32,
    }

    /// Between the corner's panel and the output's edges, before scaling.
    const CORNER_INSET: u32 = 16;

    /// Account for monitor DPI and stretching the back buffer into the
    /// window. Keep the original eighths at 100%. Sixteenths give exact
    /// 75% and 125% steps at 96 DPI.
    fn scale_for(dpi: u32, client_height: u32, back_height: u32, percent: u32) -> f32 {
        const AT_96_DPI: f32 = 0.75;
        let stretch = if client_height > 0 { back_height as f32 / client_height as f32 } else { 1.0 };
        let asked = percent as f32 / 100.0;
        let steps = if percent == 100 { 8.0 } else { 16.0 };
        ((dpi as f32 / 96.0 * AT_96_DPI * stretch * asked * steps).round() / steps).clamp(0.5, 4.0)
    }

    static DRAWN: [Mutex<Option<Drawn>>; 5] = [const { Mutex::new(None) }; 5];

    fn texel(format: DXGI_FORMAT) -> Option<Texel> {
        Some(match format {
            DXGI_FORMAT_R8G8B8A8_UNORM => Texel::Rgba8,
            DXGI_FORMAT_B8G8R8A8_UNORM => Texel::Bgra8,
            DXGI_FORMAT_R10G10B10A2_UNORM => Texel::Rgb10a2,
            DXGI_FORMAT_R16G16B16A16_FLOAT => Texel::Rgba16f,
            _ => return None,
        })
    }

    fn corner_look(panel: &Panel, output: Output) -> Option<Look> {
        let (dpi, client_height) = crate::host::shown_dpi().unwrap_or((96, output.height));
        fit_corner(panel, output, dpi, client_height)
    }

    fn fit_corner(panel: &Panel, output: Output, dpi: u32, client_height: u32) -> Option<Look> {
        let Output { width, height, panel_percent, .. } = output;
        let at = |percent| scale_for(dpi, client_height, height, percent);
        let mut look = Look::corner(at(panel_percent.unwrap_or(100)));
        let (w, h) = size(panel, &look);
        let fits = |look: Look| {
            look.px(w + 2 * CORNER_INSET) <= width && look.px(h + 2 * CORNER_INSET) <= height
        };
        if fits(look) {
            return Some(look);
        }

        // Only F9 can shrink. Try smaller presets first, then take smaller
        // steps for tall panels on small outputs at high desktop DPI.
        let requested = panel_percent?;
        for percent in [150, 125, 100, 75] {
            if percent < requested {
                look = Look::corner(at(percent));
                if fits(look) {
                    return Some(look);
                }
            }
        }
        while look.scale > 0.5 {
            look.scale -= 1.0 / 16.0;
            if fits(look) {
                return Some(look);
            }
        }
        None
    }

    /// Where the advisor's panel goes, in the order tried.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Spot {
        /// In the middle under the top's panel, moved right of the F9 panel
        /// it would cover (left of one against the right side).
        Beside,
        /// Below the F9 panel.
        Under,
    }

    const SPOTS: [Spot; 2] = [Spot::Beside, Spot::Under];

    /// If even the smallest three-line alert cannot fit beside F9, borrow
    /// just enough of F9's top `y` to fit it underneath. Keep F9's text
    /// size and upload unchanged, including on the off-present worker path.
    fn corner_y(width: u32, height: u32, w: u32, h: u32, inset: u32, y: u32, reserve_alert: bool) -> u32 {
        if !reserve_alert {
            return y;
        }
        let small = Look::corner(0.5);
        let pad = small.px(CORNER_INSET);
        let alert_w = small.px(2 * small.margin + u32::from(super::advisor::ALERT_COLUMNS) * super::CELL_W);
        if inset + w + alert_w + 2 * pad <= width {
            return y;
        }
        let alert_h = small.px(2 * small.margin + 3 * small.row);
        y.min(height.saturating_sub(h + alert_h + pad))
    }

    /// The advisor's look: the top's own size (100% of the desktop's text
    /// scale), else smaller down to the glyph floor, at the first of
    /// [`SPOTS`] it fits at some size. `None` if it fits nowhere.
    fn fit_alert(panel: &Panel, output: Output, room: Room, dpi: u32, client_height: u32) -> Option<Look> {
        let start = Look::corner(scale_for(dpi, client_height, output.height, 100));
        let (w, h) = size(panel, &start);
        for spot in SPOTS {
            let mut look = start;
            loop {
                let (pw, ph, pad) = (look.px(w), look.px(h), look.px(CORNER_INSET));
                if place_alert(output.width, output.height, room, spot, pw, ph, pad).is_some() {
                    return Some(look);
                }
                if look.scale <= 0.5 {
                    break;
                }
                look.scale = (look.scale - 1.0 / 16.0).max(0.5);
            }
        }
        None
    }

    /// Where the advisor's panel of `w` x `h` pixels goes in a `width` x
    /// `height` output at `spot`, `pad` from its edges; `None` if it does
    /// not fit there.
    fn place_alert(width: u32, height: u32, room: Room, spot: Spot, w: u32, h: u32, pad: u32) -> Option<(u32, u32)> {
        let mut y = if room.top_bottom > 0 { room.top_bottom + pad / 2 } else { pad };
        let mut left = pad;
        let mut right = width.checked_sub(pad)?;
        if room.corner_bottom > y {
            match spot {
                Spot::Beside if room.corner_left > width.saturating_sub(room.corner_right) => {
                    right = right.min(room.corner_left.saturating_sub(pad));
                }
                Spot::Beside => left = room.corner_right + pad,
                Spot::Under => y = room.corner_bottom + pad / 2,
            }
        }
        if left + w > right || y + h + pad / 2 > height {
            return None;
        }
        Some((((width - w) / 2).clamp(left, right - w), y))
    }

    /// The first of [`SPOTS`] where the advisor's panel fits, and its place.
    fn alert_at(width: u32, height: u32, room: Room, w: u32, h: u32, pad: u32) -> Option<(Spot, u32, u32)> {
        SPOTS.into_iter().find_map(|spot| place_alert(width, height, room, spot, w, h, pad).map(|(x, y)| (spot, x, y)))
    }

    fn prepare(
        host: &crate::host::Host,
        picture: &Picture,
        output: Output,
        texel: Texel,
        inset: u32,
    ) -> Option<Prepared> {
        let pitch = (u64::from(picture.width) * texel.bytes() as u64)
            .next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
        let (buffer, data) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height))?;
        let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                Format: output.format,
                Width: picture.width,
                Height: picture.height,
                Depth: 1,
                RowPitch: pitch as u32,
            },
        };
        // SAFETY: the new mapped buffer holds pitch bytes for each row.
        unsafe { encode_with_white(picture, texel, data, pitch as usize, output.pq_white) };
        Some(Prepared { buffer, footprint, inset })
    }

    pub(super) fn prepare_corner(panel: &Panel, output: Output) -> Option<Prepared> {
        let host = crate::host::host()?;
        let format = output.format;
        let look = corner_look(panel, output)?;
        let picture = raster(panel, look);
        prepare(host, &picture, output, texel(format)?, look.px(CORNER_INSET))
    }

    /// Records into `list` the copies of the panels shown into `back` (in
    /// the copy-destination state, `width` x `height` of `format`), drawing
    /// a panel first if it changed. Returns the buffers copied from, which
    /// the caller keeps until the list has run; `None` if nothing was
    /// recorded.
    pub(crate) fn record(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Option<Vec<ID3D12Resource>> {
        let texel = texel(format)?;
        let shown = |place: Place| SLOTS[place as usize].shown.load(std::sync::atomic::Ordering::Acquire);
        // The settings menu has the advisor's `Limiter:` row itself: no
        // alert or bar over the game while it shows.
        let menu = shown(Place::Middle);
        let mut room = Room { reserve_alert: !menu && shown(Place::Alert), ..Room::default() };
        let mut buffers = Vec::new();
        // All visible panels share one snapshot, even during a live adjustment.
        let hdr_white = crate::hdr::hdr_active().then(crate::hdr::paper_white);
        // In `PLACES`' order: the advisor's panel after those it avoids.
        for place in PLACES {
            let visible = match place {
                Place::Middle => menu,
                Place::Alert => room.reserve_alert,
                Place::Left => shown(place) && super::hnh_mods::vivant(),
                _ => shown(place),
            };
            if !visible {
                continue;
            }
            let output = Output::new(place, width, height, format, hdr_white);
            let Some((buffer, [x, y, w, h])) = record_one(host, list, back, output, texel, place, room) else {
                continue;
            };
            match place {
                // F10 owns the screen while it can be drawn. At 720p the HUD can
                // otherwise cover the labels or the selected slider. Neither the
                // cached HUD nor its sampling state is cleared on menu open.
                Place::Middle => {
                    // Must stay first: a copy recorded before it would lose
                    // the buffer it reads from.
                    const { assert!(matches!(PLACES[0], Place::Middle)) }
                    return Some(vec![buffer]);
                }
                Place::Corner => {
                    (room.corner_left, room.corner_right, room.corner_bottom) = (x, x + w, y + h);
                }
                Place::Top => room.top_bottom = y + h,
                Place::Alert | Place::Left => {}
            }
            buffers.push(buffer);
        }
        // HNH: the mod menu's window, over everything but the settings menu, which returned above.
        if super::hnh_fenetre::ouverte() && !menu {
            buffers.extend(super::hnh_fenetre::carte::record(host, list, back, format, width, height));
        }
        (!buffers.is_empty()).then_some(buffers)
    }

    /// [`record`] for the panel at `place`.
    fn record_one(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        output: Output,
        texel: Texel,
        place: Place,
        room: Room,
    ) -> Option<(ID3D12Resource, [u32; 4])> {
        let Output { width, height, .. } = output;
        if place == Place::Corner && perf::off_present() {
            let ready = perf::drawn(output)?;
            return record_prepared(list, back, width, height, place, room, &ready);
        }
        let mut drawn = DRAWN[place as usize].lock().unwrap_or_else(|e| e.into_inner());
        let d = fit_panel(&mut drawn, place, output, room, |number| changed_panel(place, number))?;
        if d.panel.is_none() {
            // A panel that fits nowhere returns here until it, the output
            // or its room changes. A failed upload is tried again at the
            // next present.
            let look = d.look?;
            let picture = super::raster_with_banner(&d.source, look, place == Place::Top);
            let inset = if place == Place::Middle { 0 } else { look.px(CORNER_INSET) };
            d.panel = Some(prepare(host, &picture, output, texel, inset)?);
        }
        record_prepared(list, back, width, height, place, room, d.panel.as_ref()?)
    }

    /// Cache the generation even when it cannot fit. Changing output or
    /// available space refits the retained source without cloning it again.
    fn fit_panel(
        drawn: &mut Option<Drawn>,
        place: Place,
        output: Output,
        room: Room,
        changed: impl FnOnce(u64) -> Option<(u64, Panel)>,
    ) -> Option<&mut Drawn> {
        let room = if place == Place::Alert { room } else { Room::default() };
        let number = drawn.as_ref().map_or(0, |d| d.number);
        if let Some((number, source)) = changed(number) {
            // Even an unrenderable replacement invalidates the old upload.
            *drawn = Some(Drawn { output, panel: None, number, source, room, look: None });
        } else if drawn.as_ref().is_some_and(|d| d.output == output && d.room == room) {
            return drawn.as_mut();
        }
        let d = drawn.as_mut()?;
        let look = match place {
            Place::Middle => {
                let s = scale(&d.source, output.width, output.height);
                (s > 0).then(|| Look::menu(s))
            }
            Place::Corner | Place::Top | Place::Left => corner_look(&d.source, output),
            Place::Alert => {
                let (dpi, client_height) = crate::host::shown_dpi().unwrap_or((96, output.height));
                fit_alert(&d.source, output, room, dpi, client_height)
            }
        };
        // Moving an unchanged picture does not require another upload.
        if d.output != output || d.look != look {
            d.panel = None;
        }
        d.output = output;
        d.room = room;
        d.look = look;
        Some(d)
    }

    /// Records the copy of `panel` at `place`; the buffer copied from, and
    /// where it went: x, y, width and height.
    fn record_prepared(
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        width: u32,
        height: u32,
        place: Place,
        room: Room,
        panel: &Prepared,
    ) -> Option<(ID3D12Resource, [u32; 4])> {
        let Prepared { buffer, footprint, inset } = panel;
        let inset = *inset;
        let f = footprint.Footprint;
        if f.Width + inset > width || f.Height + inset > height {
            return None;
        }
        let (x, y) = match place {
            Place::Middle => ((width - f.Width) / 2, (height - f.Height) / 2),
            // HNH GPT: against the right edge, `LARP_HNH_FPS_Y_PERCENT` of the
            // height down, unless `LARP_HNH_COMPTEUR_POS` asks for another
            // place (one load).
            Place::Corner => match super::corner_spot() {
                None => {
                    let y = super::gpt_overlay::origin(height, f.Height, inset);
                    (
                        super::gpt_overlay::right(width, f.Width, inset),
                        corner_y(width, height, f.Width, f.Height, inset, y, room.reserve_alert),
                    )
                }
                spot => corner_at(width, height, f.Width, f.Height, inset, spot),
            },
            Place::Top => ((width - f.Width) / 2, inset),
            Place::Left => (inset, (height / 10).clamp(inset, (height - f.Height).max(inset))),
            Place::Alert => alert_at(width, height, room, f.Width, f.Height, inset).map(|(_, x, y)| (x, y))?,
        };
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(back) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        // SAFETY: an open list; the back buffer is a copy destination and
        // holds the footprint at (x, y); the caller keeps the buffer until
        // the list has run.
        if place==Place::Top {
            for (left,top,right,bottom) in super::gpt_overlay::windows(f.Width,f.Height){
                if left>=right||top>=bottom||right>f.Width||bottom>f.Height {continue;}
                let clip=D3D12_BOX{left,top,front:0,right,bottom,back:1};
                // SAFETY: the clip and destination are inside the validated footprint.
                unsafe{list.CopyTextureRegion(&to,x+left,y+top,0,&from,Some(&clip))};
            }
        }else{
            unsafe { list.CopyTextureRegion(&to, x, y, 0, &from, None) };
        }
        Some((buffer.clone(), [x, y, f.Width, f.Height]))
    }

    /// HNH build: where the corner's panel (`panel_w` x `panel_h`) goes on a
    /// `width` x `height` output, `inset` being what VODKA leaves between
    /// the panel and the output's edges. Without a `spot`, VODKA's top left
    /// corner: (`inset`, `inset`). With one (`LARP_HNH_COMPTEUR_POS`,
    /// `super::corner_spot`), its hundredths of the free span along each
    /// axis, the free span being what the output has beyond the panel and
    /// an inset on either side: 0 is against the left (or top) inset, 100
    /// against the right (or bottom) one, 50 half way (across, where the
    /// top banner is). With no free span the panel is where VODKA has it.
    /// So the panel is whole on the output wherever `spot` is, at any size
    /// the check in [`record_prepared`] lets through.
    fn corner_at(
        width: u32,
        height: u32,
        panel_w: u32,
        panel_h: u32,
        inset: u32,
        spot: Option<(u32, u32)>,
    ) -> (u32, u32) {
        let Some((x, y)) = spot else {
            return (inset, inset);
        };
        let along = |output: u32, panel: u32, percent: u32| {
            let free = output.saturating_sub(panel).saturating_sub(inset.saturating_mul(2));
            inset + (u64::from(free) * u64::from(percent.min(100)) / 100) as u32
        };
        (along(width, panel_w, x), along(height, panel_h, y))
    }

    #[cfg(test)]
    mod panel_scale_tests {
        use super::super::{Band, Row, Span, Tone, ask_panel_scale, panel_scale};
        use super::*;

        #[test]
        fn panel_scale_preserves_default_rounding_and_accounts_for_desktop_scale() {
            for (percent, expected) in [(75, 0.5625), (100, 0.75), (125, 0.9375), (150, 1.125), (200, 1.5)] {
                assert_eq!(scale_for(96, 1080, 1080, percent), expected);
            }
            assert_eq!(scale_for(120, 1080, 1080, 100), 1.0);
            assert_eq!(scale_for(144, 2160, 2160, 200), 2.25);
            assert_eq!(scale_for(144, 2160, 1080, 200), 1.125);
            assert_eq!(scale_for(96, 2160, 720, 75), 0.5);
            assert_eq!(scale_for(96, 0, 720, 100), 0.75);
        }

        #[test]
        fn only_f9_uploads_are_invalidated_by_a_panel_scale_change() {
            let output = |place| Output::new(place, 1920, 1080, DXGI_FORMAT_R8G8B8A8_UNORM, None);
            let original = PLACES.map(output);
            assert_eq!(panel_scale(), 100);
            for (asked, kept) in [(50, 75), (75, 75), (125, 125), (200, 200), (900, 200), (100, 100)] {
                ask_panel_scale(asked);
                let [menu, corner, banner, alert, left] = PLACES.map(output);
                assert_eq!(corner.panel_percent, Some(kept));
                assert_eq!(corner == original[1], kept == 100);
                assert_eq!(menu, original[0]);
                assert_eq!(banner, original[2]);
                assert_eq!(alert, original[3]);
                assert_eq!(left, original[4]);
            }
        }

        #[test]
        fn sdr_ten_bit_overlay_uses_display_values_without_a_pq_snapshot() {
            let picture = Picture { width: 1, height: 1, pixels: vec![[255, 128, 0]] };
            let mut word = 0u32;
            // SAFETY: one writable R10G10B10A2 texel.
            unsafe { encode_with_white(&picture, Texel::Rgb10a2, std::ptr::from_mut(&mut word).cast(), 4, None) };
            assert_eq!(word, 1023 | (513 << 10) | (3 << 30));
        }

        #[test]
        fn paper_white_rekeys_all_hdr10_panels_only() {
            for place in PLACES {
                let output = |format, white| Output::new(place, 1920, 1080, format, white);
                let hdr = |white| output(DXGI_FORMAT_R10G10B10A2_UNORM, white);
                let old = hdr(Some(150.0));
                let new = hdr(Some(203.0));
                assert_ne!(old, new);
                assert_eq!(old.pq_white, Some(150.0f32.to_bits()));
                assert_eq!(new.pq_white, Some(203.0f32.to_bits()));
                assert_eq!(hdr(None).pq_white, None);
                for format in [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT] {
                    assert_eq!(output(format, Some(203.0)).pq_white, None);
                }
            }
        }

        #[test]
        fn delayed_corner_upload_uses_the_captured_white() {
            let picture = Picture { width: 1, height: 1, pixels: vec![[255; 3]] };
            let snapshot = |white| Output::new(Place::Corner, 1920, 1080, DXGI_FORMAT_R10G10B10A2_UNORM, white);
            let old = snapshot(Some(150.0));
            // The panel-scale test can change the global scale concurrently.
            let new = Output { panel_percent: old.panel_percent, ..snapshot(Some(203.0)) };
            assert!(old.only_white_changed(new));
            assert!(!old.only_white_changed(snapshot(None)));
            assert!(!old.only_white_changed(Output { width: 1280, ..new }));
            assert!(!old.only_white_changed(Output { panel_percent: None, ..new }));
            let pixel = |output: Output| {
                let mut word = 0u32;
                // SAFETY: the single pixel occupies the entire four-byte destination.
                unsafe { encode_with_white(&picture, Texel::Rgb10a2, std::ptr::from_mut(&mut word).cast(), 4, output.pq_white) };
                word
            };
            assert_eq!(pixel(new), crate::hdr::pq_word([255; 3], 203.0));
            assert_eq!(pixel(old), crate::hdr::pq_word([255; 3], 150.0));
            assert_eq!(pixel(snapshot(None)), u32::MAX);
        }

        #[test]
        fn large_panels_fit_both_axes_down_to_the_glyph_floor() {
            let row = Row { spans: vec![Span { column: 0, text: "x".repeat(30), tone: Tone::Text }], band: Band::Plain };
            let panel = Panel { columns: 30, rows: vec![row; 40] };
            let fit = |width, height, dpi, panel_percent| {
                let output = Output { width, height, format: DXGI_FORMAT_R8G8B8A8_UNORM, panel_percent, pq_white: None };
                fit_corner(&panel, output, dpi, height)
            };
            for scale in [0.5, 0.5625, 0.75, 0.9375, 1.125, 1.5] {
                let look = Look::corner(scale);
                let (w, h) = size(&panel, &look);
                let width = look.px(w + 2 * CORNER_INSET);
                let height = look.px(h + 2 * CORNER_INSET);
                assert_eq!(fit(width, 2160, 96, Some(200)), Some(look));
                assert_eq!(fit(3840, height, 96, Some(200)), Some(look));
            }
            // Even 75% at 200% desktop DPI would exceed a 720p output.
            for percent in [75, 100, 200] {
                let look = fit(1280, 720, 192, Some(percent)).unwrap();
                let picture = raster(&panel, look);
                assert_eq!(look.scale, 0.75);
                assert!(picture.width + 2 * look.px(CORNER_INSET) <= 1280);
                assert!(picture.height + 2 * look.px(CORNER_INSET) <= 720);
            }
            assert!(fit(1280, 720, 192, None).is_none());
            assert!(fit(640, 360, 96, Some(200)).is_none());
        }

        /// Where the advisor's panel goes beside the F9 panel (at `f9`'s
        /// size, `None` hidden) and the top's (`top`): its look and its
        /// place, and the rectangles of F9 and of the top.
        struct Laid {
            look: Look,
            spot: Spot,
            rect: [u32; 4],
            f9: Option<[u32; 4]>,
            top: Option<[u32; 4]>,
        }

        fn lay_out_alert(
            alert: &Panel,
            (width, height, dpi): (u32, u32, u32),
            f9: Option<(&Panel, u32)>,
            top: Option<&Panel>,
        ) -> Laid {
            let format = DXGI_FORMAT_R8G8B8A8_UNORM;
            let mut room = Room::default();
            let f9 = f9.map(|(panel, percent)| {
                let output = Output { width, height, format, panel_percent: Some(percent), pq_white: None };
                let look = fit_corner(panel, output, dpi, height).expect("F9 fits");
                let (w, h) = size(panel, &look);
                let inset = look.px(CORNER_INSET);
                let y = corner_y(width, height, look.px(w), look.px(h), inset, inset, true);
                let rect = [inset, y, look.px(w), look.px(h)];
                (room.corner_right, room.corner_bottom) = (rect[0] + rect[2], rect[1] + rect[3]);
                rect
            });
            let top = top.map(|panel| {
                let output = Output { width, height, format, panel_percent: None, pq_white: None };
                let look = fit_corner(panel, output, dpi, height).expect("the top fits");
                let (w, h) = size(panel, &look);
                let rect = [(width - look.px(w)) / 2, look.px(CORNER_INSET), look.px(w), look.px(h)];
                room.top_bottom = rect[1] + rect[3];
                rect
            });
            let output = Output { width, height, format, panel_percent: None, pq_white: None };
            let look = fit_alert(alert, output, room, dpi, height)
                .unwrap_or_else(|| panic!("the alert fits {width}x{height} {dpi} DPI {room:?}"));
            let (w, h) = size(alert, &look);
            let (w, h, pad) = (look.px(w), look.px(h), look.px(CORNER_INSET));
            let (spot, x, y) = alert_at(width, height, room, w, h, pad).expect("the fitted look has a place");
            Laid { look, spot, rect: [x, y, w, h], f9, top }
        }

        #[test]
        fn the_advisor_panel_shrinks_to_fit_and_never_covers_f9_or_the_top() {
            use super::super::advisor::{Cause, alert_panel};
            let alert = alert_panel(Cause::Shaders { left: 999_999 });
            let row = Row { spans: vec![Span { column: 0, text: "x".repeat(30), tone: Tone::Text }], band: Band::Plain };
            let simple = Panel { columns: 30, rows: vec![row.clone(); 4] };
            let medium = Panel { columns: 30, rows: vec![row.clone(); 12] };
            let full = Panel { columns: 30, rows: vec![row; 40] };
            let progress = Panel { columns: 40, rows: vec![Row { band: Band::Plain, spans: Vec::new() }; 3] };
            let apart = |a: [u32; 4], b: [u32; 4]| {
                a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]
            };
            for (width, height) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
                for dpi in [96, 168, 192] {
                    for f9 in [None, Some(&simple), Some(&medium), Some(&full)] {
                        for percent in 100..=200 {
                            for top in [None, Some(&progress)] {
                                let at = (width, height, dpi);
                                let laid = lay_out_alert(&alert, at, f9.map(|p| (p, percent)), top);
                                let Laid { look, spot, rect, .. } = laid;
                                let case = format!("{width}x{height} {dpi} DPI F9 {percent}% {spot:?} {look:?} {rect:?}");
                                assert!(look.scale >= 0.5, "{case}");
                                assert!(rect[0] + rect[2] <= width && rect[1] + rect[3] <= height, "{case}");
                                // The startup progress bar is never covered.
                                assert!(laid.top.is_none_or(|t| apart(rect, t)), "{case} covers the top");
                                assert!(laid.f9.is_none_or(|f| apart(rect, f)), "{case} covers F9");
                            }
                        }
                    }
                }
            }
            // 1080p at 96 DPI alone: the top's own size, in the middle.
            let laid = lay_out_alert(&alert, (1920, 1080, 96), None, None);
            assert_eq!((laid.look.scale, laid.spot), (0.75, Spot::Beside));
            assert_eq!(laid.rect[0], (1920 - laid.rect[2]) / 2);
            // At 720p the middle would cover F9: the same size, moved right.
            let laid = lay_out_alert(&alert, (1280, 720, 96), Some((&full, 100)), None);
            let f9 = laid.f9.unwrap();
            assert_eq!((laid.look.scale, laid.spot), (0.75, Spot::Beside));
            assert!(laid.rect[0] > (1280 - laid.rect[2]) / 2 && laid.rect[0] >= f9[0] + f9[2]);
            // At 200% desktop DPI and a 200% F9 it gets smaller beside it.
            let laid = lay_out_alert(&alert, (1920, 1080, 192), Some((&full, 200)), None);
            assert!(laid.look.scale < scale_for(192, 1080, 1080, 100), "{:?}", laid.look);
            assert_eq!(laid.spot, Spot::Beside);
        }

        #[test]
        fn failed_geometry_keeps_the_generation_until_it_can_fit() {
            use super::super::advisor::{Cause, alert_panel};
            let tiny = Output { width: 320, height: 200, format: DXGI_FORMAT_R8G8B8A8_UNORM, panel_percent: None, pq_white: None };
            let normal = Output { width: 1280, height: 720, ..tiny };
            let mut drawn = None;
            let mut snapshots = 0;
            let mut fit = |generation, output, room| {
                let d = fit_panel(&mut drawn, Place::Alert, output, room, |seen| {
                    (seen != generation).then(|| {
                        snapshots += 1;
                        (generation, alert_panel(Cause::Shaders { left: 20 }))
                    })
                });
                d.unwrap().look
            };
            for _ in 0..100 {
                assert_eq!(fit(1, tiny, Room::default()), None);
            }
            assert!(fit(1, normal, Room::default()).is_some());
            let blocked = Room { corner_right: 1200, corner_bottom: 720, ..Room::default() };
            assert_eq!(fit(1, normal, blocked), None);
            assert!(fit(1, normal, Room::default()).is_some());
            assert!(fit(2, normal, Room::default()).is_some());
            assert_eq!(snapshots, 2);
        }

        #[test]
        fn the_advisor_panel_goes_under_f9_only_when_it_fits_nowhere_beside() {
            let alert = Panel { columns: 84, rows: vec![Row { band: Band::Plain, spans: Vec::new() }; 3] };
            let room = Room { corner_right: 900, corner_bottom: 300, ..Room::default() };
            let output = Output { width: 1280, height: 720, format: DXGI_FORMAT_R8G8B8A8_UNORM, panel_percent: None, pq_white: None };
            let look = fit_alert(&alert, output, room, 96, 720).unwrap();
            // Under F9 it keeps the top's own size.
            assert_eq!(look.scale, 0.75);
            let (w, h) = size(&alert, &look);
            let (w, h, pad) = (look.px(w), look.px(h), look.px(CORNER_INSET));
            assert_eq!(place_alert(1280, 720, room, Spot::Beside, w, h, pad), None);
            let (spot, _, y) = alert_at(1280, 720, room, w, h, pad).unwrap();
            assert_eq!(spot, Spot::Under);
            assert!(y >= room.corner_bottom);
            // When neither direction fits, never paint over another panel.
            let room = Room { corner_bottom: 700, ..room };
            assert_eq!(fit_alert(&alert, output, room, 96, 720), None);
            // The same F9 upload leaves enough space by moving up 17 px.
            assert_eq!(corner_y(1280, 720, 864, 648, 36, 36, false), 36);
            assert_eq!(corner_y(1280, 720, 864, 648, 36, 36, true), 19);
            // Too small an output fits it nowhere.
            let tiny = Output { width: 320, height: 200, ..output };
            assert_eq!(fit_alert(&alert, tiny, Room::default(), 96, 200), None);
        }

        #[test]
        fn hnh_the_advisor_panel_stays_left_of_an_f9_against_the_right_side() {
            let place = |room, spot, w| place_alert(2560, 1440, room, spot, w, 80, 16);
            // 390 x 135, 16 from the right side, below the top.
            let room = Room { corner_left: 2154, corner_right: 2544, corner_bottom: 324, ..Room::default() };
            // In the middle of the top, where it goes without F9.
            assert_eq!(place(room, Spot::Beside, 700), Some((930, 16)));
            assert_eq!(place(Room::default(), Spot::Beside, 700), Some((930, 16)));
            // Too wide to stay in the middle: moved left, an inset from F9.
            assert_eq!(place(room, Spot::Beside, 1900), Some((238, 16)));
            assert_eq!(place(room, Spot::Beside, 2140), None);
            assert_eq!(place(room, Spot::Under, 2140), Some((210, 332)));
            // F9 lower than its default inset only gives way when it must.
            assert_eq!(corner_y(2560, 1440, 390, 135, 16, 189, true), 189);
            assert_eq!(corner_y(1280, 720, 864, 500, 16, 189, true), 167);
        }
    }

    /// HNH build: `LARP_HNH_COMPTEUR_POS`, the corner's panel elsewhere.
    #[cfg(test)]
    mod corner_spot_tests {
        use super::super::{Band, CornerSpot, Row, Span, Tone, corner_spot_of};
        use super::*;

        /// The small F9 panel on a 2560 x 1440 output, about: 390 x 135, 16
        /// from the edges.
        fn small(spot: Option<(u32, u32)>) -> (u32, u32) {
            corner_at(2560, 1440, 390, 135, 16, spot)
        }

        #[test]
        fn unset_or_empty_is_vodkas_corner() {
            for value in [None, Some(""), Some(" "), Some("\t\r\n")] {
                assert_eq!(corner_spot_of(value), CornerSpot::Vodka, "{value:?}");
            }
            assert_eq!(small(None), (16, 16));
            // Whatever the output and the panel, even one the copy refuses.
            assert_eq!(corner_at(1920, 1080, 288, 101, 12, None), (12, 12));
            assert_eq!(corner_at(1280, 720, 1270, 715, 9, None), (9, 9));
            assert_eq!(corner_at(640, 360, 4000, 4000, 24, None), (24, 24));
            assert_eq!(corner_at(0, 0, 0, 0, 0, None), (0, 0));
        }

        #[test]
        fn zero_zero_is_vodkas_corner_too() {
            assert_eq!(corner_spot_of(Some("0,0")), CornerSpot::At(0, 0));
            assert_eq!(small(Some((0, 0))), small(None));
            assert_eq!(corner_at(1920, 1080, 288, 101, 12, Some((0, 0))), (12, 12));
            assert_eq!(corner_at(1280, 720, 1270, 715, 9, Some((0, 0))), (9, 9));
        }

        #[test]
        fn hundred_hundred_is_against_the_right_and_bottom_insets() {
            assert_eq!(corner_spot_of(Some("100,100")), CornerSpot::At(100, 100));
            let (x, y) = small(Some((100, 100)));
            assert_eq!((x, y), (2154, 1289));
            assert_eq!((x + 390 + 16, y + 135 + 16), (2560, 1440));
            // Each axis on its own.
            assert_eq!(small(Some((100, 0))), (2154, 16));
            assert_eq!(small(Some((0, 100))), (16, 1289));
            // Past 100 (never from the environment) is 100.
            assert_eq!(small(Some((250, u32::MAX))), (2154, 1289));
        }

        #[test]
        fn zero_fifteen_is_below_what_the_small_panel_covered() {
            assert_eq!(corner_spot_of(Some("0,15")), CornerSpot::At(0, 15));
            // Down the output 1440 - 135 - 2 * 16 = 1273 are free, and 15
            // hundredths of them are 190.
            assert_eq!(small(Some((0, 15))), (16, 206));
            // Against the left inset as VODKA has it, its top below where
            // its bottom was (16 + 135), and whole above the bottom inset.
            let (x, y) = small(Some((0, 15)));
            assert!(x == 16 && y >= 16 + 135 && y + 135 + 16 <= 1440);
            // At the 0.75 scale: 12 from the edges, 1281 free, 192 of them.
            assert_eq!(corner_at(2560, 1440, 390, 135, 12, Some((0, 15))), (12, 204));
            // On a 1920 x 1080 output: 1080 - 101 - 24 = 955 free, 143 of them.
            assert_eq!(corner_at(1920, 1080, 288, 101, 12, Some((0, 15))), (12, 155));
        }

        #[test]
        fn a_panel_nearly_as_large_as_the_output_stays_whole() {
            for spot in [(0, 0), (0, 15), (50, 50), (100, 100)] {
                // Two insets and the panel are the output: no free span.
                assert_eq!(corner_at(1280, 720, 1256, 696, 12, Some(spot)), (12, 12));
                // Past that, yet within what the copy lets through (the
                // panel and one inset): VODKA's corner, the panel whole.
                assert_eq!(corner_at(1280, 720, 1268, 707, 12, Some(spot)), (12, 12));
                // Larger than the output (the copy refuses it), or an inset
                // out of all measure: nothing wraps.
                assert_eq!(corner_at(1280, 720, 4000, 4000, 12, Some(spot)), (12, 12));
                assert_eq!(corner_at(100, 100, 50, 50, u32::MAX, Some(spot)), (u32::MAX, u32::MAX));
            }
            // One free pixel each way: taken at 100 only.
            assert_eq!(corner_at(1280, 720, 1255, 695, 12, Some((99, 99))), (12, 12));
            assert_eq!(corner_at(1280, 720, 1255, 695, 12, Some((100, 100))), (13, 13));
            // Tight across, free down.
            assert_eq!(corner_at(1280, 720, 1256, 100, 12, Some((100, 100))), (12, 608));
        }

        #[test]
        fn two_whole_percentages_with_a_comma_are_read() {
            for (value, x, y) in [
                ("0,0", 0, 0),
                ("0,15", 0, 15),
                ("100,100", 100, 100),
                ("100,0", 100, 0),
                ("50,7", 50, 7),
                (" 0 , 15 ", 0, 15),
                ("\t3,\t4\r\n", 3, 4),
                ("007,015", 7, 15),
            ] {
                assert_eq!(corner_spot_of(Some(value)), CornerSpot::At(x, y), "{value:?}");
            }
        }

        #[test]
        fn anything_else_is_unreadable() {
            for value in [
                "abc",
                "50",
                "120,10",
                "-1,3",
                "10,120",
                "3,-1",
                "101,0",
                "0,101",
                "1,2,3",
                "1;2",
                "1 2",
                "1.5,2",
                "1,2.0",
                "+5,3",
                "5,+3",
                ",",
                "5,",
                ",5",
                "0x10,3",
                "1e1,3",
                "a,b",
                "0,15%",
                "x=0,y=15",
                "4294967296,1",
                "99999999999999999999,1",
                // Digits that are not ASCII's.
                "\u{661},\u{662}",
            ] {
                assert_eq!(corner_spot_of(Some(value)), CornerSpot::Unreadable, "{value:?}");
            }
        }

        #[test]
        fn every_spot_keeps_a_fitted_panel_whole_within_the_insets() {
            let row = Row {
                spans: vec![Span { column: 0, text: "x".repeat(30), tone: Tone::Text }],
                band: Band::Plain,
            };
            // The small F9 panel's size, about, then a full one's.
            for rows in [5, 40] {
                let panel = Panel { columns: 30, rows: vec![row.clone(); rows] };
                // Output, desktop DPI, client height, the size F9 is asked at.
                for (width, height, dpi, client_height, asked) in [
                    (2560, 1440, 96, 1080, 100),
                    (1920, 1080, 96, 1080, 100),
                    (2560, 1440, 96, 1440, 75),
                    (1920, 1080, 96, 1080, 200),
                    (3840, 2160, 144, 2160, 150),
                    (1280, 720, 192, 720, 100),
                ] {
                    let output = Output {
                        width,
                        height,
                        format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        panel_percent: Some(asked),
                        pq_white: None,
                    };
                    let look = fit_corner(&panel, output, dpi, client_height).expect("F9 fits these");
                    let picture = raster(&panel, look);
                    let (panel_w, panel_h) = (picture.width, picture.height);
                    let inset = look.px(CORNER_INSET);
                    let at = |spot| corner_at(width, height, panel_w, panel_h, inset, spot);
                    // What the copy checks first.
                    assert!(panel_w + inset <= width && panel_h + inset <= height);
                    // The ends: VODKA's corner, and against the right and
                    // bottom insets. Half way: the middle of the output.
                    assert_eq!(at(None), (inset, inset));
                    assert_eq!(at(Some((0, 0))), (inset, inset));
                    assert_eq!(
                        at(Some((100, 100))),
                        (width - panel_w - inset, height - panel_h - inset)
                    );
                    assert_eq!(at(Some((50, 50))), ((width - panel_w) / 2, (height - panel_h) / 2));
                    let mut last = (inset, inset);
                    for percent in 0..=100 {
                        let (x, y) = at(Some((percent, percent)));
                        // Whole on the output, an inset on every side, and
                        // never back as the percentage grows.
                        assert!(inset <= x && x + panel_w + inset <= width, "{percent} of {width}");
                        assert!(inset <= y && y + panel_h + inset <= height, "{percent} of {height}");
                        assert!(last.0 <= x && last.1 <= y, "{percent}");
                        last = (x, y);
                        // An axis does not move the other.
                        assert_eq!(at(Some((percent, 0))), (x, inset));
                        assert_eq!(at(Some((0, percent))), (inset, y));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn small_f9_glyphs_keep_the_last_partial_column() {
        let look = Look::corner(0.5625); // 75% at 96 DPI.
        let mut panel = Panel { columns: 5, rows: vec![Row { band: Band::Plain, spans: vec![] }] };
        let blank = raster(&panel, look);
        panel.rows[0].spans.push(Span { column: 2, text: "H".into(), tone: Tone::Text });
        let image = raster(&panel, look);
        let x = look.px(look.margin + 2 * CELL_W + 1) + 5;
        assert!((0..image.height).any(|y| {
            let i = (y * image.width + x) as usize;
            image.pixels[i] != blank.pixels[i]
        }));
    }

    #[test]
    fn slider_hit_testing_follows_the_rendered_grid() {
        let panel = Panel {
            columns: 76,
            rows: vec![
                Row { band: Band::Title, spans: vec![] },
                Row { band: Band::Rule, spans: vec![] },
                Row {
                    band: Band::Slider { selected: true, start: 34, end: 57, mark: u16::MAX },
                    spans: vec![],
                },
            ],
        };
        for (width, height) in [(1280, 720), (1920, 1080), (3840, 2160), (3440, 1440)] {
            let output = (width, height);
            let s = scale(&panel, width, height);
            let image = raster(&panel, Look::menu(s));
            let x = (MARGIN + 57 * CELL_W) * s;
            let y = (1 + TITLE_H + RULE_H + ROW_H / 2) * s;
            assert_eq!(image.pixels[(y * image.width + x) as usize], palette().fg);
            let u = ((width - image.width) / 2 + x) as f32 / width as f32;
            let v = ((height - image.height) / 2 + y) as f32 / height as f32;
            let column = slider_column(&panel, output, [u, v], false).unwrap();
            assert!((column - 57.0).abs() < 0.001);
            assert_eq!(slider_column(&panel, output, [u, 0.0], false), None);
            assert_eq!(slider_column(&panel, output, [u, 0.0], true), Some(column));
        }
        assert_eq!(slider_column(&panel, (800, 600), [0.5; 2], true), None);
    }

    #[test]
    fn overlay_palette_parses_presets_and_token_overrides() {
        assert_eq!(OverlayPalette::parse("miami"), OverlayPalette::MIAMI);
        assert_eq!(OverlayPalette::parse("ember"), OverlayPalette::EMBER);
        assert_eq!(OverlayPalette::parse("paper"), OverlayPalette::PAPER);
        assert_eq!(OverlayPalette::parse("ink"), OverlayPalette::INK);
        assert_eq!(OverlayPalette::parse("unknown"), OverlayPalette::EMBER);

        let custom = OverlayPalette::parse("obsidian;accent=#ff5500;bg=#101010;ok=#00ff88");
        assert_eq!(custom.bg, [0x10, 0x10, 0x10]);
        assert_eq!(custom.accent, [0xff, 0x55, 0x00]);
        assert_eq!(custom.ok, [0x00, 0xff, 0x88]);
        assert_eq!(custom.fg, OverlayPalette::OBSIDIAN.fg);
    }
}
