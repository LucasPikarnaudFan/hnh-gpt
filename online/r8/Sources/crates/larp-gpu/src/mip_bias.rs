//! `LARP_MIP_BIAS`: an opt-in texture LOD bias added to the samplers the title
//! makes (`CreateSampler` and `CreateSamplerX`), off by default. Unset or
//! empty: the title's own bias, the descriptor untouched.
//!
//! - `auto`: NVIDIA's advice for DLSS (Programming Guide 3.5, `DlssMipLevelBias
//!   = NativeBias + log2(render width / display width) - 1.0`): the title's
//!   bias plus `log2(ratio) - 1`, only while an upscaler (DLSS/FSR) is active
//!   (else nothing). At 720 to 1080, 1440, 2160: -1.585, -2.0, -2.585.
//! - `auto-soft`: `log2(ratio)` only (the guide's bound when `auto` flickers;
//!   Intel's XeSS / AMD FSR formula): -0.585, -1.0, -1.585.
//! - a number (`-1.5`, `0.5`): that offset.
//!
//! The offset is added to the title's incoming `desc.MipLODBias` (so it stacks
//! on top of any in-game `manual_mip_bias` or title upscaler bias already
//! written into the descriptor) and the sum is clamped to the D3D12 range.
//! Kept as the title made them: comparison samplers, minimum and maximum
//! reduction samplers, samplers whose LOD range is flat (no mip filter, or
//! `min_lod >= max_lod`), and point samplers (point minification and
//! magnification, not anisotropic).
//!
//! Timing: `auto` and `auto-soft` read the active render/display ratio at the
//! moment `host::make` builds the sampler (`dlss::resetting` / `dlss::dispatch`
//! populate the ratio). Samplers created before the first upscaler reset or
//! dispatch receive offset `0.0` until recreated; static samplers in root
//! signatures are not touched. One INFO line logs the mode; once, after 30 s
//! or 256 samplers, a second logs the histogram of incoming title biases and
//! changed/kept counts, after which the enabled path is lock-free.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::{AcqRel, Relaxed, Release}};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
#[path = "route42.rs"]
mod route42;
fn stable_surface(mut d: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    static LEVEL: OnceLock<u32> = OnceLock::new();
    let level = *LEVEL.get_or_init(|| match std::env::var("HNH_GPT_1942_ROAD").as_deref() {
        Ok("4") => 4, Ok("8") => 8, Ok("16") => 16, _ => 0
    });
    if level == 0 {return d;}
    if let Some((aniso, bias)) = route42::choose(d.Filter.0,d.AddressU.0,d.AddressV.0,
        d.MinLOD,d.MaxLOD,d.MipLODBias,d.MaxAnisotropy,level) {
        static FIRST: std::sync::Once = std::sync::Once::new();
        FIRST.call_once(|| tracing::info!("hnh 1942 repeating surface filter applied tier={}",level));
        d.Filter=D3D12_FILTER_ANISOTROPIC;
        d.MaxAnisotropy=aniso;
        d.MipLODBias=bias;
    }
    d
}

/// HNH, `hnh_anisotropy` : le filtrage demandé pour le décor vu de loin ou en biais, 8, 16 ou [`PARTOUT`] ; 0, comme avant
/// ([`stable_surface`]).
static DEMANDE: AtomicU32 = AtomicU32::new(0);
/// « 16x partout » : en plus des matières répétées, celles dont les bords sont tenus, une image posée une seule fois (un marquage
/// au sol, une affiche, une enseigne). Une partie des textures des personnages garde le réglage écrit dans leurs programmes, un
/// échantillonneur fixe : rien d'ici ne l'atteint.
const PARTOUT: u32 = 17;
/// Il vient de changer : les échantillonneurs que le jeu a déjà donnés sont à refaire ([`a_l_image`]).
static A_REFAIRE: AtomicBool = AtomicBool::new(false);

/// HNH : choisit ce filtrage (`None` ou une autre valeur : comme avant), dès l'image suivante. Rien ne change dans les
/// ombres, les tables, les effets d'écran ni les échantillonneurs fixes.
pub fn ask_anisotropy(niveau: Option<f64>) {
    let niveau = match niveau {
        Some(8.0) => 8,
        Some(16.0) => 16,
        Some(17.0) => PARTOUT,
        _ => 0,
    };
    if DEMANDE.swap(niveau, Relaxed) != niveau {
        A_REFAIRE.store(true, Release);
    }
}

/// À chaque image présentée, deux ou trois lectures ; quand le filtrage vient de changer, les échantillonneurs du jeu sont refaits.
pub(crate) fn a_l_image() {
    inventaire_a_l_image();
    if !A_REFAIRE.load(Relaxed) || !A_REFAIRE.swap(false, AcqRel) {
        return;
    }
    let refaits = crate::host::remake_samplers();
    match DEMANDE.load(Relaxed) {
        0 => tracing::info!("textures au loin (HNH) : comme avant ; {refaits} échantillonneurs refaits"),
        PARTOUT => tracing::info!("textures au loin (HNH) : 16x partout, bords tenus compris ; {refaits} échantillonneurs refaits"),
        n => tracing::info!("textures au loin (HNH) : {n}x sur le décor ; {refaits} échantillonneurs refaits"),
    }
}

/// La ligne d'état de F10 (74 signes au plus).
pub fn anisotropy_status() -> String {
    match DEMANDE.load(Relaxed) {
        0 => String::new(),
        PARTOUT => "Actif : 16x partout, marquages, affiches et enseignes compris.".to_owned(),
        niveau => format!("Actif : {niveau}x sur les matières répétées, routes, murs et sols."),
    }
}

/// HNH : une matière du décor (répétée, avec ses niveaux de détail, [`route42::choose`]) filtrée en `niveau`x. Le biais
/// du jeu ne bouge pas : avec le DLSS c'est déjà celui que NVIDIA conseille, log2(rendu / sortie) - 1. [`PARTOUT`] : une
/// matière aux bords tenus aussi ; elle garde sa façon de tenir le bord.
fn net_au_loin(mut d: D3D12_SAMPLER_DESC, niveau: u32) -> D3D12_SAMPLER_DESC {
    if let Some(force) = force(&d, niveau) {
        d.Filter = D3D12_FILTER_ANISOTROPIC;
        d.MaxAnisotropy = force;
    }
    d
}

/// La force que [`net_au_loin`] donne à ce réglage ; `None` : il le laisse.
fn force(d: &D3D12_SAMPLER_DESC, niveau: u32) -> Option<u32> {
    // Un bord tenu (le dernier point répété, une couleur de bord, un seul miroir) passe pour une matière répétée.
    let sens = |a: D3D12_TEXTURE_ADDRESS_MODE| match a {
        D3D12_TEXTURE_ADDRESS_MODE_CLAMP | D3D12_TEXTURE_ADDRESS_MODE_BORDER | D3D12_TEXTURE_ADDRESS_MODE_MIRROR_ONCE
            if niveau == PARTOUT =>
        {
            D3D12_TEXTURE_ADDRESS_MODE_WRAP.0
        }
        a => a.0,
    };
    let (u, v) = (sens(d.AddressU), sens(d.AddressV));
    route42::choose(d.Filter.0, u, v, d.MinLOD, d.MaxLOD, d.MipLODBias, d.MaxAnisotropy, niveau.min(16)).map(|(force, _)| force)
}

/// L'inventaire (HNH) : les réglages de lecture différents que le jeu a donnés, dits une fois au journal après
/// [`INVENTAIRE_IMAGES`] images agrandies par le DLSS ou le FSR, si le filtrage est demandé. Il répond à « le 16x sert-il
/// partout ? ». Après cette ligne, plus aucun verrou.
static INVENTORIE: AtomicBool = AtomicBool::new(false);
static INVENTAIRE: Mutex<Vec<D3D12_SAMPLER_DESC>> = Mutex::new(Vec::new());
static IMAGES: AtomicU32 = AtomicU32::new(0);
const INVENTAIRE_IMAGES: u32 = 1800;
/// Au plus autant de réglages différents gardés (un tas d'échantillonneurs en a 2048 places).
const INVENTAIRE_PLACES: usize = 256;

/// Tout ce qui distingue ici deux réglages.
fn distinct(d: &D3D12_SAMPLER_DESC) -> [u32; 8] {
    [
        d.Filter.0 as u32,
        d.AddressU.0 as u32,
        d.AddressV.0 as u32,
        d.MaxAnisotropy,
        d.MipLODBias.to_bits(),
        d.ComparisonFunc.0 as u32,
        d.MinLOD.to_bits(),
        d.MaxLOD.to_bits(),
    ]
}

fn noter(liste: &mut Vec<D3D12_SAMPLER_DESC>, d: &D3D12_SAMPLER_DESC) {
    if liste.len() < INVENTAIRE_PLACES && !liste.iter().any(|v| distinct(v) == distinct(d)) {
        liste.push(*d);
    }
}

fn inventaire_a_l_image() {
    if INVENTORIE.load(Relaxed) || DEMANDE.load(Relaxed) == 0 || render_ratio().is_none() {
        return;
    }
    if IMAGES.fetch_add(1, Relaxed) + 1 < INVENTAIRE_IMAGES || INVENTORIE.swap(true, AcqRel) {
        return;
    }
    let liste = std::mem::take(&mut *INVENTAIRE.lock().unwrap_or_else(|e| e.into_inner()));
    tracing::info!("textures au loin (HNH), inventaire : {}", inventaire(&liste, DEMANDE.load(Relaxed)));
}

/// Les réglages du jeu, par sorte : ceux que `niveau` change, les bords tenus que [`PARTOUT`] changerait, et les autres.
fn inventaire(liste: &[D3D12_SAMPLER_DESC], niveau: u32) -> String {
    let (mut servis, mut tenus, mut autres) = (Vec::new(), Vec::new(), 0u32);
    for d in liste {
        if force(d, 16).is_some() {
            servis.push(d);
        } else if force(d, PARTOUT).is_some() {
            tenus.push(d);
        } else {
            autres += 1;
        }
    }
    let dire = |v: &[&D3D12_SAMPLER_DESC]| {
        let mut dits: Vec<String> = v
            .iter()
            .map(|d| format!("{}x biais {:+.2}", if d.Filter == D3D12_FILTER_ANISOTROPIC { d.MaxAnisotropy } else { 1 }, d.MipLODBias))
            .collect();
        dits.sort();
        dits.dedup();
        dits.truncate(12);
        dits.join(", ")
    };
    format!(
        "{} réglages de lecture différents donnés par le jeu ; {} de matières répétées, filtrés en {}x (le jeu demandait : {}) ; \
         {} aux bords tenus, {} (le jeu demandait : {}) ; {autres} autres, laissés (ombres, points, un seul niveau)",
        liste.len(),
        servis.len(),
        niveau.min(16),
        dire(&servis),
        tenus.len(),
        if niveau == PARTOUT { "filtrés en 16x aussi" } else { "laissés : « 16x partout » de F10 les prend" },
        dire(&tenus),
    )
}

/// The environment variable name.
pub(crate) const SWITCH: &str = "LARP_MIP_BIAS";

/// Samplers seen after which the summary is logged (or [`SUMMARY_AFTER`]).
const SUMMARY_SAMPLERS: u64 = 256;
const SUMMARY_AFTER: Duration = Duration::from_secs(30);
/// The most an offset can be (the D3D12 range's size).
const MAX_OFFSET: f32 = 16.0;

/// The scene's width over the display's width while DLSS/FSR is active, as f32
/// bits (`0`: upscaler off or unknown). Updated by `crate::dlss` via [`set_scale`].
static RENDER_RATIO: AtomicU32 = AtomicU32::new(0);
/// Set once the one-time histogram summary has been logged so steady-state
/// sampler creation never touches the stats mutex.
static SUMMARISED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    Off,
    Auto,
    AutoSoft,
    Offset(f32),
}

/// The mode a value names; anything unreadable is off.
pub(crate) fn parse(value: &str) -> Mode {
    let value = value.trim();
    if value.eq_ignore_ascii_case("auto") {
        return Mode::Auto;
    }
    if value.eq_ignore_ascii_case("auto-soft") {
        return Mode::AutoSoft;
    }
    match value.parse::<f32>() {
        Ok(v) if v.is_finite() => Mode::Offset(v.clamp(-MAX_OFFSET, MAX_OFFSET)),
        _ => Mode::Off,
    }
}

/// The mode configured by `LARP_MIP_BIAS` at startup.
fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| std::env::var(SWITCH).map_or(Mode::Off, |v| parse(&v)))
}

/// Updates the render-to-display width ratio used by `LARP_MIP_BIAS=auto`
/// and `auto-soft`. Pass `Some(render_width / display_width)` while an
/// upscaler is active, or `None` when off.
pub(crate) fn set_scale(ratio: Option<f32>) {
    let bits = ratio.filter(|r| r.is_finite() && *r > 0.0).map_or(0, f32::to_bits);
    RENDER_RATIO.store(bits, Relaxed);
}

fn render_ratio() -> Option<f32> {
    let bits = RENDER_RATIO.load(Relaxed);
    (bits != 0).then(|| f32::from_bits(bits))
}

fn describe(mode: Mode) -> String {
    match mode {
        Mode::Off => "off, the title's own bias".into(),
        Mode::Auto => "auto, log2(render/display) - 1 with upscaler on, else 0".into(),
        Mode::AutoSoft => "auto-soft, log2(render/display) with upscaler on, else 0".into(),
        Mode::Offset(v) => format!("offset {v:+.3}"),
    }
}

/// The offset to add for `mode`, given the scene's width over the display's
/// (`None`: upscaler off). Always finite.
pub(crate) fn offset(mode: Mode, ratio: Option<f32>) -> f32 {
    let log = |ratio: Option<f32>| ratio.filter(|r| r.is_finite() && *r > 0.0).map(f32::log2);
    let v = match mode {
        Mode::Off => 0.0,
        Mode::Auto => log(ratio).map_or(0.0, |l| l - 1.0),
        Mode::AutoSoft => log(ratio).unwrap_or(0.0),
        Mode::Offset(v) => v,
    };
    if v.is_finite() {
        v.clamp(-MAX_OFFSET, MAX_OFFSET)
    } else {
        0.0
    }
}

/// What became of one sampler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Changed,
    /// The offset was 0 or the sum clamped back to the same bias.
    Same,
    Comparison,
    Reduction,
    FlatLod,
    Point,
}

/// `desc` with `offset` added to its bias, or as it was when it is one of the
/// kinds kept.
fn apply(mut desc: D3D12_SAMPLER_DESC, offset: f32) -> (D3D12_SAMPLER_DESC, Verdict) {
    let filter = desc.Filter.0;
    let reduction = (filter >> 7) & 3;
    let verdict = if reduction == 1 || desc.ComparisonFunc != D3D12_COMPARISON_FUNC_NEVER {
        Verdict::Comparison
    } else if reduction != 0 {
        Verdict::Reduction
    } else if desc.MinLOD >= desc.MaxLOD {
        Verdict::FlatLod
    } else if filter & 0x40 == 0 && filter & 0x14 == 0 {
        Verdict::Point
    } else if offset == 0.0 {
        Verdict::Same
    } else {
        let bias = if desc.MipLODBias.is_nan() { 0.0 } else { desc.MipLODBias };
        let new = (bias + offset).clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX);
        if new == desc.MipLODBias {
            Verdict::Same
        } else {
            desc.MipLODBias = new;
            Verdict::Changed
        }
    };
    (desc, verdict)
}

/// Bucket edges of the title's own biases (upper bounds, the last open).
const EDGES: [f32; 6] = [-1.0, -0.5, -0.01, 0.01, 0.5, 1.0];
const LABELS: [&str; 7] = ["<-1", "-1..-0.5", "-0.5..0", "0", "0..0.5", "0.5..1", ">1"];

#[derive(Default)]
struct Stats {
    first: Option<Instant>,
    announced: bool,
    summarised: bool,
    total: u64,
    buckets: [u64; 7],
    changed: u64,
    same: u64,
    kept: [u64; 4],
}

impl Stats {
    fn add(&mut self, own: f32, verdict: Verdict) {
        self.total += 1;
        let own = if own.is_nan() { 0.0 } else { own };
        self.buckets[EDGES.iter().position(|&e| own < e).unwrap_or(EDGES.len())] += 1;
        match verdict {
            Verdict::Changed => self.changed += 1,
            Verdict::Same => self.same += 1,
            Verdict::Comparison => self.kept[0] += 1,
            Verdict::Reduction => self.kept[1] += 1,
            Verdict::FlatLod => self.kept[2] += 1,
            Verdict::Point => self.kept[3] += 1,
        }
    }

    fn summary(&self) -> String {
        let hist = LABELS
            .iter()
            .zip(self.buckets)
            .map(|(l, n)| format!("{l}: {n}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "LARP_MIP_BIAS: {} samplers; the title's own biases {hist}; changed {}, unchanged by the sum {}, kept: comparison {}, min/max {}, flat LOD range {}, point {}",
            self.total, self.changed, self.same, self.kept[0], self.kept[1], self.kept[2], self.kept[3]
        )
    }
}

fn stats() -> &'static Mutex<Stats> {
    static STATS: OnceLock<Mutex<Stats>> = OnceLock::new();
    STATS.get_or_init(Mutex::default)
}

pub(crate) fn adjust_console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    adjust(crate::sampler::console(words))
}

/// The sampler the title made, with the switch's offset on its bias. Off (the
/// default): `desc` as it came, at the cost of one `OnceLock` read.
pub(crate) fn adjust(desc: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    let mode = mode();
    let niveau = DEMANDE.load(Relaxed);
    let desc = if niveau == 0 {
        desc
    } else {
        if !INVENTORIE.load(Relaxed) {
            noter(&mut INVENTAIRE.lock().unwrap_or_else(|e| e.into_inner()), &desc);
        }
        net_au_loin(desc, niveau)
    };
    if mode == Mode::Off {
        return if niveau == 0 { stable_surface(desc) } else { desc };
    }
    let ratio = render_ratio();
    let (out, verdict) = apply(desc, offset(mode, ratio));
    if SUMMARISED.load(Relaxed) {
        return out;
    }
    let mut stats = stats().lock().unwrap_or_else(|e| e.into_inner());
    let first = *stats.first.get_or_insert_with(Instant::now);
    if !stats.announced {
        stats.announced = true;
        tracing::info!(
            "LARP_MIP_BIAS: {}; offset now {:+.3} (render/display {})",
            describe(mode),
            offset(mode, ratio),
            ratio.map_or("n/a, upscaler off".to_string(), |r| format!("{r:.3}"))
        );
    }
    stats.add(desc.MipLODBias, verdict);
    if !stats.summarised && (stats.total >= SUMMARY_SAMPLERS || first.elapsed() >= SUMMARY_AFTER) {
        stats.summarised = true;
        SUMMARISED.store(true, Relaxed);
        tracing::info!("{}", stats.summary());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(words: impl FnOnce(&mut [u32; 27])) -> D3D12_SAMPLER_DESC {
        let mut w = [0u32; 27];
        w[1] = 1; // bilinear
        w[2] = 1;
        w[3] = 2; // linear mips
        w[10] = 1000.0f32.to_bits();
        words(&mut w);
        crate::sampler::console(&w)
    }

    #[test]
    fn the_switch_parses() {
        assert_eq!(parse(""), Mode::Off);
        assert_eq!(parse("nonsense"), Mode::Off);
        assert_eq!(parse("NaN"), Mode::Off);
        assert_eq!(parse("inf"), Mode::Off);
        assert_eq!(parse(" auto "), Mode::Auto);
        assert_eq!(parse("AUTO-SOFT"), Mode::AutoSoft);
        assert_eq!(parse("-1.5"), Mode::Offset(-1.5));
        assert_eq!(parse("0.5"), Mode::Offset(0.5));
        assert_eq!(parse("-99"), Mode::Offset(-MAX_OFFSET));
    }

    #[test]
    fn the_offsets_follow_the_guide() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let r = |render: f32, display: f32| Some(render / display);
        assert!(close(offset(Mode::Auto, r(720.0, 1080.0)), -1.585));
        assert!(close(offset(Mode::Auto, r(720.0, 1440.0)), -2.0));
        assert!(close(offset(Mode::Auto, r(720.0, 2160.0)), -2.585));
        assert!(close(offset(Mode::AutoSoft, r(720.0, 1080.0)), -0.585));
        assert!(close(offset(Mode::AutoSoft, r(720.0, 1440.0)), -1.0));
        assert!(close(offset(Mode::AutoSoft, r(720.0, 2160.0)), -1.585));
        // Without upscaler, or an unusable ratio: nothing.
        for ratio in [None, Some(0.0), Some(-1.0), Some(f32::NAN), Some(f32::INFINITY)] {
            assert_eq!(offset(Mode::Auto, ratio), 0.0, "{ratio:?}");
            assert_eq!(offset(Mode::AutoSoft, ratio), 0.0, "{ratio:?}");
        }
        assert_eq!(offset(Mode::Offset(0.5), None), 0.5);
        assert_eq!(offset(Mode::Offset(f32::NAN), None), 0.0);
        assert_eq!(offset(Mode::Off, r(720.0, 1080.0)), 0.0);
    }

    #[test]
    fn the_offset_adds_to_the_titles_bias_and_clamps() {
        let own = desc(|w| w[11] = (-0.5f32).to_bits());
        let (d, v) = apply(own, -1.5);
        assert_eq!((d.MipLODBias, v), (-2.0, Verdict::Changed));
        // Everything else is as it was.
        let mut back = d;
        back.MipLODBias = own.MipLODBias;
        assert_eq!(format!("{back:?}"), format!("{own:?}"));
        let (d, _) = apply(own, -100.0);
        assert_eq!(d.MipLODBias, D3D12_MIP_LOD_BIAS_MIN);
        let (d, _) = apply(own, 100.0);
        assert_eq!(d.MipLODBias, D3D12_MIP_LOD_BIAS_MAX);
        let (d, v) = apply(own, 0.0);
        assert_eq!((d.MipLODBias, v), (-0.5, Verdict::Same));
        // A bias already at the end the offset pushes towards stays.
        let at_min = desc(|w| w[11] = (-16.0f32).to_bits());
        assert_eq!(apply(at_min, -1.0).1, Verdict::Same);
    }

    #[test]
    fn the_kinds_kept_keep_the_titles_bias() {
        let bias = 0.25f32.to_bits();
        let kept = |d: D3D12_SAMPLER_DESC, why: Verdict| {
            let (out, v) = apply(d, -2.0);
            assert_eq!(v, why);
            assert_eq!(out.MipLODBias, 0.25);
        };
        kept(desc(|w| (w[11], w[16]) = (bias, 4)), Verdict::Comparison);
        kept(desc(|w| (w[11], w[5]) = (bias, 1)), Verdict::Reduction);
        kept(desc(|w| (w[11], w[5]) = (bias, 2)), Verdict::Reduction);
        kept(desc(|w| (w[11], w[3]) = (bias, 0)), Verdict::FlatLod);
        kept(desc(|w| (w[11], w[9], w[10]) = (bias, 3.0f32.to_bits(), 3.0f32.to_bits())), Verdict::FlatLod);
        kept(desc(|w| (w[11], w[1], w[2]) = (bias, 0, 0)), Verdict::Point);
        // Point magnification alone, or anisotropic, are biased.
        assert_eq!(apply(desc(|w| (w[11], w[1], w[2]) = (bias, 0, 1)), -2.0).1, Verdict::Changed);
        assert_eq!(apply(desc(|w| (w[11], w[1], w[2], w[13]) = (bias, 3, 3, 8)), -2.0).1, Verdict::Changed);
    }

    /// Off (the default) hands the description back as it came.
    #[test]
    fn unset_leaves_the_descriptor_alone() {
        if mode() != Mode::Off {
            return; // the environment sets it
        }
        for d in [
            desc(|w| w[11] = (-0.75f32).to_bits()),
            desc(|w| w[16] = 4),
            desc(|w| w[3] = 0),
        ] {
            assert_eq!(format!("{:?}", adjust(d)), format!("{d:?}"));
        }
        assert_eq!(stats().lock().unwrap_or_else(|e| e.into_inner()).total, 0);
    }

    /// HNH : seul le décor change, et seulement son filtrage. (Sans toucher à la demande, que d'autres essais lisent.)
    #[test]
    fn hnh_le_filtrage_du_loin_ne_touche_qu_au_decor_et_garde_le_biais_du_jeu() {
        // Une matière du jeu : répétée dans les deux sens, avec le biais que donne le DLSS en Qualité.
        let matiere = |change: fn(&mut [u32; 27])| {
            desc(|w| {
                (w[6], w[7], w[8], w[11]) = (1, 1, 1, (-1.585f32).to_bits());
                change(w);
            })
        };
        let decor = matiere(|_| ());
        assert_eq!((decor.Filter.0, decor.AddressU.0, decor.MipLODBias), (0x15, 1, -1.585));
        for niveau in [8, 16] {
            let d = net_au_loin(decor, niveau);
            assert_eq!((d.Filter, d.MaxAnisotropy, d.MipLODBias), (D3D12_FILTER_ANISOTROPIC, niveau, -1.585));
            // Tout le reste est comme avant.
            let mut avant = d;
            (avant.Filter, avant.MaxAnisotropy) = (decor.Filter, decor.MaxAnisotropy);
            assert_eq!(format!("{avant:?}"), format!("{decor:?}"));
        }
        // Un filtrage plus fort donné par le jeu reste.
        let fort = matiere(|w| (w[1], w[2], w[13]) = (3, 3, 16));
        assert_eq!((fort.Filter, fort.MaxAnisotropy), (D3D12_FILTER_ANISOTROPIC, 16));
        assert_eq!(net_au_loin(fort, 8).MaxAnisotropy, 16);
        // Ombres, minimum et maximum, bords tenus, un seul niveau, points : rien ne bouge.
        for d in [
            matiere(|w| w[16] = 4),
            matiere(|w| w[5] = 1),
            matiere(|w| (w[6], w[7]) = (3, 3)),
            matiere(|w| w[7] = 3),
            matiere(|w| w[3] = 0),
            matiere(|w| (w[1], w[2], w[3]) = (0, 0, 1)),
        ] {
            assert_eq!(format!("{:?}", net_au_loin(d, 16)), format!("{d:?}"));
        }
        // Rien n'est demandé au départ.
        assert!(anisotropy_status().is_empty());
    }

    /// HNH : « 16x partout » prend aussi les bords tenus, sans changer leur façon de tenir le bord, et rien d'autre de plus.
    #[test]
    fn hnh_seize_partout_prend_aussi_les_bords_tenus_et_l_inventaire_les_compte() {
        let matiere = |change: fn(&mut [u32; 27])| {
            desc(|w| {
                (w[6], w[7], w[8], w[11]) = (1, 1, 1, (-1.38f32).to_bits());
                change(w);
            })
        };
        let texte = |d: D3D12_SAMPLER_DESC| format!("{d:?}");
        // Une matière répétée : la même chose qu'en 16x.
        let sol = matiere(|_| ());
        assert_eq!(texte(net_au_loin(sol, PARTOUT)), texte(net_au_loin(sol, 16)));
        assert_eq!(net_au_loin(sol, PARTOUT).MaxAnisotropy, 16);
        // Une affiche, un marquage : seulement « partout ».
        for (affiche, bord) in [
            (matiere(|w| (w[6], w[7]) = (3, 3)), D3D12_TEXTURE_ADDRESS_MODE_CLAMP),
            (matiere(|w| w[7] = 3), D3D12_TEXTURE_ADDRESS_MODE_CLAMP),
            (matiere(|w| (w[6], w[7]) = (4, 4)), D3D12_TEXTURE_ADDRESS_MODE_BORDER),
        ] {
            assert_eq!(affiche.AddressV, bord);
            assert_eq!(texte(net_au_loin(affiche, 16)), texte(affiche));
            let d = net_au_loin(affiche, PARTOUT);
            assert_eq!((d.Filter, d.MaxAnisotropy, d.MipLODBias), (D3D12_FILTER_ANISOTROPIC, 16, -1.38));
            assert_eq!((d.AddressU, d.AddressV, d.AddressW), (affiche.AddressU, affiche.AddressV, affiche.AddressW));
        }
        // Ombres, minimum et maximum, un seul niveau, points : jamais, même aux bords tenus.
        let restes = [
            matiere(|w| (w[6], w[7], w[16]) = (3, 3, 4)),
            matiere(|w| (w[6], w[7], w[5]) = (3, 3, 1)),
            matiere(|w| (w[6], w[7], w[3]) = (3, 3, 0)),
            matiere(|w| (w[1], w[2], w[3]) = (0, 0, 1)),
        ];
        for d in restes {
            assert_eq!(texte(net_au_loin(d, PARTOUT)), texte(d));
        }

        // L'inventaire : chaque réglage une fois, rangé par sorte, avec ce que le jeu demandait.
        let mut liste = Vec::new();
        let murs = matiere(|w| (w[1], w[2], w[13]) = (3, 3, 8));
        for d in [sol, murs, sol, matiere(|w| (w[6], w[7]) = (3, 3)), restes[0], restes[3], murs] {
            noter(&mut liste, &d);
        }
        assert_eq!(liste.len(), 5);
        let dit = inventaire(&liste, 16);
        assert!(dit.starts_with("5 réglages de lecture différents donnés par le jeu ; 2 de matières répétées, filtrés en 16x"), "{dit}");
        assert!(dit.contains("(le jeu demandait : 1x biais -1.38, 8x biais -1.38)"), "{dit}");
        assert!(dit.contains("1 aux bords tenus, laissés") && dit.contains("; 2 autres, laissés"), "{dit}");
        assert!(inventaire(&liste, PARTOUT).contains("1 aux bords tenus, filtrés en 16x aussi"));
        // Une liste pleine ne grandit plus.
        let mut pleine = vec![sol; INVENTAIRE_PLACES];
        noter(&mut pleine, &murs);
        assert_eq!(pleine.len(), INVENTAIRE_PLACES);
    }

    #[test]
    fn the_histogram_buckets_the_titles_biases() {
        let mut s = Stats::default();
        for (own, v) in [
            (-2.0, Verdict::Changed),
            (-1.0, Verdict::Changed),
            (0.0, Verdict::Same),
            (0.0, Verdict::Point),
            (0.4, Verdict::Comparison),
            (7.0, Verdict::Reduction),
            (f32::NAN, Verdict::FlatLod),
        ] {
            s.add(own, v);
        }
        assert_eq!(s.buckets, [1, 1, 0, 3, 1, 0, 1]);
        assert_eq!((s.total, s.changed, s.same, s.kept), (7, 2, 1, [1, 1, 1, 1]));
        assert!(s.summary().contains("7 samplers"));
    }

    #[test]
    fn set_scale_updates_and_clears_render_ratio() {
        set_scale(Some(0.6667));
        assert_eq!(render_ratio(), Some(0.6667));
        set_scale(Some(0.0));
        assert_eq!(render_ratio(), None);
        set_scale(Some(-0.5));
        assert_eq!(render_ratio(), None);
        set_scale(Some(f32::NAN));
        assert_eq!(render_ratio(), None);
        set_scale(Some(0.5));
        assert_eq!(render_ratio(), Some(0.5));
        set_scale(None);
        assert_eq!(render_ratio(), None);
    }
}
