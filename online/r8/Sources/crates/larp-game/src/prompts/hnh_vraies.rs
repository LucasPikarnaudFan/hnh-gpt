//! HNH build (`LARP_HNH_TOUCHES_VRAIES=1`): an icon shows a key that presses its control in the scene of the moment.
//!
//! The labels are drawn once, as the title loads its icons, yet some scenes give a drawn key another job: Shift and Ctrl lean in
//! a vehicle, the mouse is the pointer on the menus and the map. The input side works out, by trying its own keys, what each icon
//! has to show in each scene where today's label is wrong ([`give`]), and names the scene at every poll ([`show`]). Each such
//! label is one more look of that icon alone, picked like the others. Without the switch nothing is given, and the movie and the
//! answers are the ones made before.
//!
//! The title keeps the movie it loaded, so a key changed during the game cannot be drawn then: the movie carries a cap for every
//! key name from the start, and [`change`] has the icons whose label became wrong show one.
#![cfg_attr(not(any(windows, test)), allow(dead_code))]

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use larp_core::pad::PadControl;

use super::{
    Glyph, ICONS, KeyCapLayout, LITERAL_A_SLOT, LOOK_MARKERS, LOOKS, PAD_ICONS, Refusal, Style, add_gameplay_caps,
    alternate_platform, controls, draw_key_caps, icon_class, icon_number, key_label, labels_for,
};

/// The most looks of its own one icon gets; past them it shows the title's picture, never a key that does nothing.
const MOST: usize = 6;
/// Scenes the input side can name; scene 0 leaves every icon as it is.
pub const SCENES: usize = 32;

/// The class each icon with labels of its own looks up, its number after it.
const PROBE: &[u8] = b"larp_look.Hnh";
pub(super) const MARKERS: [&[u8]; MOST] =
    [b"larp_look.H0", b"larp_look.H1", b"larp_look.H2", b"larp_look.H3", b"larp_look.H4", b"larp_look.H5"];
const PLATFORMS: [&[u8]; MOST] = [
    b"platform_vraie0", b"platform_vraie1", b"platform_vraie2", b"platform_vraie3", b"platform_vraie4", b"platform_vraie5",
];

/// Whether the switch is on, read once.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_TOUCHES_VRAIES").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true")))
}

/// The title's icons: their numbers and the controls each pictures.
#[must_use]
pub fn icons() -> &'static [(u32, &'static [PadControl])] {
    ICONS
}

/// The name a key cap gives `vk`, if it has one.
#[must_use]
pub fn name(vk: u8) -> Option<&'static str> {
    key_label(vk)
}

/// The input that icon `number` stands for in `KeyCapLayout`, for the sixteen the layout can move.
#[must_use]
pub fn source(number: u32) -> Option<u8> {
    PAD_ICONS.iter().position(|&icon| icon == number).and_then(|at| u8::try_from(at).ok())
}

/// What an icon shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// These keys, one for each control.
    Keys(Vec<u8>),
    /// The mouse's motion.
    Mouse,
    /// The title's own gamepad picture.
    Picture,
}

type Bound = [(PadControl, Vec<u8>)];

fn first_keys(bound: &Bound, wanted: &[PadControl]) -> Shown {
    if labels_for(Some(bound), wanted).is_none() {
        return Shown::Picture;
    }
    let first = |&control: &PadControl| {
        bound.iter().filter(|(to, _)| *to == control).flat_map(|(_, keys)| keys).copied().find(|&key| key_label(key).is_some())
    };
    wanted.iter().map(first).collect::<Option<_>>().map_or(Shown::Mouse, Shown::Keys)
}

/// What icon `number` shows today under `caps`, found through the very classes its live icon holds.
#[must_use]
pub fn shown(bound: &Bound, driving: &Bound, caps: KeyCapLayout, number: u32) -> Shown {
    let mut classes = LOOKS.map(|style| icon_class(alternate_platform(style), number)).to_vec();
    let look = source(number).map_or(1, |source| {
        let literal_a = labels_for(Some(driving), &[LITERAL_A_SLOT]).is_some();
        let driving_icons = [16, 30, 31, 32, 35, 36, 37].iter().fold(u64::from(literal_a) << 33, |all, icon| all | 1 << icon);
        add_gameplay_caps(&mut classes, number, u64::MAX, driving_icons);
        caps.marker(source)
    });
    let class = &classes[look];
    let Some(controls) = icon_number(class).and_then(controls) else { return Shown::Picture };
    if class.starts_with(alternate_platform(Some(Style::KeyCaps))) {
        first_keys(bound, controls)
    } else if class.starts_with(super::DRIVE_PLATFORM) {
        first_keys(driving, controls)
    } else {
        Shown::Picture
    }
}

/// What icon `number` has to show in `scene` in place of today's label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub scene: u8,
    pub number: u32,
    pub shown: Shown,
}

/// Every label of [`give`], as looks: per scene and icon 0 as today, 1 the title's picture, 2 and on a label of its own.
#[derive(Debug)]
pub struct Table {
    codes: [[u8; 64]; SCENES],
    labels: Vec<(&'static [PadControl], Vec<Vec<u8>>)>,
}

impl Table {
    #[must_use]
    pub fn new(drawn: &[Drawn]) -> Self {
        let mut table = Self { codes: [[0; 64]; SCENES], labels: Vec::new() };
        for Drawn { scene, number, shown } in drawn {
            let Some(controls) = controls(*number) else { continue };
            let code = match shown {
                Shown::Keys(keys) => {
                    // Icons of the same controls share their labels.
                    let at = table.labels.iter().position(|(of, _)| *of == controls).unwrap_or_else(|| {
                        table.labels.push((controls, Vec::new()));
                        table.labels.len() - 1
                    });
                    let known = &mut table.labels[at].1;
                    let look = known.iter().position(|label| label == keys).unwrap_or(known.len());
                    if look == known.len() && look < MOST {
                        known.push(keys.clone());
                    }
                    if look < MOST { look as u8 + 2 } else { 1 }
                }
                Shown::Mouse | Shown::Picture => 1,
            };
            if let Some(kept) = table.codes.get_mut(usize::from(*scene)).and_then(|codes| codes.get_mut(*number as usize)) {
                *kept = code;
            }
        }
        table
    }

    /// Whether icon `number` can show something else than today: in some scene, or when the game's layout leaves it no key.
    pub(super) fn changes(&self, number: u32) -> bool {
        source(number).is_some() || self.codes.iter().any(|codes| codes.get(number as usize).is_some_and(|&code| code != 0))
    }

    /// How many labels of its own icon `number` has.
    pub(super) fn looks(&self, number: u32) -> usize {
        let wanted = controls(number);
        self.labels.iter().find(|(of, _)| Some(*of) == wanted).map_or(0, |(_, labels)| labels.len())
    }

    /// The most labels of its own an icon has.
    pub(super) fn most(&self) -> usize {
        self.labels.iter().map(|(_, labels)| labels.len()).max().unwrap_or(0)
    }

    /// The keys icon `number` shows in `scene`; `None` when it shows what it shows today.
    #[must_use]
    pub fn shown(&self, scene: u8, number: u32) -> Option<Shown> {
        match *self.codes.get(usize::from(scene))?.get(number as usize)? {
            0 => None,
            1 => Some(Shown::Picture),
            look => {
                let wanted = controls(number);
                let (_, labels) = self.labels.iter().find(|(of, _)| Some(*of) == wanted)?;
                labels.get(usize::from(look) - 2).cloned().map(Shown::Keys)
            }
        }
    }

    /// The marker of the look icon `number` shows with key caps on.
    fn marker(&self, Now { scene, without }: Now, caps: KeyCapLayout, number: u32) -> &'static [u8] {
        let code = self.codes.get(usize::from(scene)).and_then(|codes| codes.get(number as usize)).copied().unwrap_or(0);
        match code {
            0 => LOOK_MARKERS[source(number).map_or(1, |source| if without & (1 << source) != 0 { 0 } else { caps.marker(source) })],
            1 => LOOK_MARKERS[0],
            look => MARKERS[usize::from(look) - 2],
        }
    }

    /// The text of label `look` of the icons of `wanted`: two rows as soon as one key's name is a word.
    fn text(&self, wanted: &[PadControl], look: usize) -> Option<Vec<&'static str>> {
        let keys = self.labels.iter().find(|(of, _)| *of == wanted)?.1.get(look)?;
        let names: Vec<&'static str> = keys.iter().map(|&key| key_label(key)).collect::<Option<_>>()?;
        let words = names.iter().any(|name| name.chars().count() > 1);
        Some(match names[..] {
            [up, down] if words => vec![up, "", down, ""],
            [a, b, c, d] if words => vec![spaced(a), b, spaced(c), d],
            _ => names,
        })
    }
}

/// `name` with a space after it; kept for the run, a few bytes once per start.
fn spaced(name: &str) -> &'static str {
    Box::leak(format!("{name} ").into_boxed_str())
}

/// The scene, and the pad inputs (bits in the order of `KeyCapLayout`) that no key presses under the game's layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    pub scene: u8,
    pub without: u16,
}

static TABLE: OnceLock<Table> = OnceLock::new();
/// [`Now`] in one word, so that the title's thread never reads half of a change.
static NOW: AtomicU32 = AtomicU32::new(0);

/// Has the icons of `drawn` show those labels in those scenes. Called once, before the hook is placed.
pub fn give(drawn: &[Drawn]) -> bool {
    TABLE.set(Table::new(drawn)).is_ok()
}

/// The package of the caps of the stock, one class for each name a key can have.
const STOCK_PLATFORM: &[u8] = b"platform_touche";

/// A key of each name, in the order of the caps.
fn stock() -> &'static [u8] {
    static STOCK: OnceLock<Vec<u8>> = OnceLock::new();
    STOCK.get_or_init(|| {
        let mut names = HashSet::new();
        (1..=u8::MAX).filter(|&vk| key_label(vk).is_some_and(|name| names.insert(name))).collect()
    })
}

/// The caps that every movie served with this module's looks holds, as bits.
static HELD: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// The icons of a single control: each carries one cap of the stock in each of its movies.
fn singles() -> impl Iterator<Item = u32> {
    ICONS.iter().filter(|(_, controls)| controls.len() == 1).map(|&(number, _)| number)
}

/// The place in the stock of the cap that icon `number` carries in the stock's movie `part`.
pub(super) fn stocked(part: usize, number: u32) -> Option<usize> {
    let at = part * singles().count() + singles().position(|single| single == number)?;
    (at < stock().len()).then_some(at)
}

/// The class name of the cap at place `at` of the stock.
pub(super) fn stock_class(at: usize) -> Vec<u8> {
    icon_class(STOCK_PLATFORM, at as u32)
}

/// Notes which caps `movie`, served to the title, really holds.
pub(super) fn note_stock(movie: &[u8]) {
    let movie = larp_formats::gfx::Movie::parse(movie);
    for (_, name) in movie.as_ref().and_then(larp_formats::gfx::Movie::classes).unwrap_or_default() {
        let at = name.strip_prefix(STOCK_PLATFORM).and_then(|_| icon_number(name));
        if let Some((held, at)) = at.and_then(|at| Some((HELD.get(at as usize / 64)?, at % 64))) {
            held.fetch_or(1 << at, Ordering::Relaxed);
        }
    }
}

/// What each icon shows once a key changed, by its number: 0 as drawn at the start, 1 the title's picture, else a [`cap`].
pub type Changed = [u8; 64];
static CHANGED: RwLock<Option<&'static Changed>> = RwLock::new(None);

/// The code in [`Changed`] of the cap that names `vk`.
#[must_use]
pub fn cap(vk: u8) -> Option<u8> {
    let name = key_label(vk)?;
    let at = stock().iter().position(|&known| key_label(known) == Some(name))?;
    u8::try_from(at + 2).ok()
}

/// A key of the name that the cap of `code` shows.
#[must_use]
pub fn capped(code: u8) -> Option<u8> {
    stock().get(usize::from(code).checked_sub(2)?).copied()
}

/// Has the icons show `codes` over the drawings of the start.
pub fn change(codes: &'static Changed) {
    let mut changed = CHANGED.write().unwrap_or_else(PoisonError::into_inner);
    if !changed.is_some_and(|now| std::ptr::eq(now, codes)) {
        *changed = Some(codes);
    }
}

/// The class that `code` has an icon show; `None` for its drawing of the start. A cap no movie holds is the title's picture.
fn answer(code: u8) -> Option<&'static [u8]> {
    static CLASSES: OnceLock<Vec<Box<[u8]>>> = OnceLock::new();
    let at = match code {
        0 => return None,
        1 => return Some(LOOK_MARKERS[0]),
        cap => usize::from(cap) - 2,
    };
    let held = HELD.get(at / 64).is_some_and(|held| held.load(Ordering::Relaxed) & (1 << (at % 64)) != 0);
    let classes = CLASSES.get_or_init(|| (0..stock().len()).map(|at| stock_class(at).into_boxed_slice()).collect());
    Some(classes.get(at).filter(|_| held).map_or(LOOK_MARKERS[0], |class| &**class))
}

/// The scene now; called at every poll.
pub fn show(now: Now) {
    let word = u32::from(now.without) << 8 | u32::from(now.scene);
    if NOW.load(Ordering::Relaxed) != word {
        NOW.store(word, Ordering::Relaxed);
    }
}

fn now() -> Now {
    let word = NOW.load(Ordering::Relaxed);
    Now { scene: word as u8, without: (word >> 8) as u16 }
}

/// The icon movie redrawn with each look of a table, and with the caps of the stock: a part's number and its movie.
pub(super) struct Drawings {
    movies: Vec<Vec<u8>>,
    stock: Vec<(usize, Vec<u8>)>,
}

impl Drawings {
    pub(super) fn with<'a>(&'a self, table: &'a Table) -> Own<'a> {
        Own { table, movies: &self.movies, stock: &self.stock }
    }
}

/// The table given and the drawings it needs.
#[derive(Clone, Copy)]
pub(crate) struct Own<'a> {
    pub(super) table: &'a Table,
    movies: &'a [Vec<u8>],
    stock: &'a [(usize, Vec<u8>)],
}

/// The drawings of `table`; `None` when a look could not be drawn: every icon then stays as it is.
pub(super) fn draw(table: &Table, original: &[u8], glyph: &dyn Fn(char) -> Option<Glyph>) -> Option<Drawings> {
    let movies = movies(table, original, glyph)?;
    let parts = stock().len().div_ceil(singles().count());
    let stock = (0..parts).filter_map(|part| {
        let labels = |wanted: &[PadControl]| {
            let &(number, _) = ICONS.iter().find(|(_, controls)| *controls == wanted)?;
            Some(vec![key_label(stock()[stocked(part, number)?])?])
        };
        Some((part, draw_key_caps(original, glyph, &labels).ok()?))
    });
    Some(Drawings { movies, stock: stock.collect() })
}

/// `original` drawn once per look of `table`; `None` when one could not be: every icon then stays as it is.
fn movies(table: &Table, original: &[u8], glyph: &dyn Fn(char) -> Option<Glyph>) -> Option<Vec<Vec<u8>>> {
    let glyph = |character| {
        glyph(character).or_else(|| (character == ' ').then(|| Glyph { contours: Vec::new(), advance_ems: 0.25 }))
    };
    let mut all = Vec::with_capacity(table.most());
    for look in 0..table.most() {
        all.push(draw_key_caps(original, &glyph, &|controls| table.text(controls, look)).ok()?);
    }
    Some(all)
}

/// The table given, if any.
pub fn given() -> Option<&'static Table> {
    TABLE.get()
}

/// What asks for an icon's class: a movie, that may animate around it (a press repeated, a key held), or the title's own code, for
/// an icon alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asker {
    Movie,
    Title,
}

/// Logs, once for each icon and asker, that the title shows it: which icons a game meets, where, and by which way.
pub(super) fn note_asked(name: &[u8], by: Asker) {
    static ASKED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
    if !name.starts_with(super::ICON_CLASS) || !on() {
        return;
    }
    let Some(number) = icon_number(name).filter(|&number| number < u64::BITS) else { return };
    if ASKED[by as usize].fetch_or(1 << number, Ordering::Relaxed) & (1 << number) == 0 {
        tracing::info!(icon = number, ?by, scene = now().scene, "prompts: an icon shown for the first time");
    }
}

/// The icons of the title's movie: how many get a key, those of a known control that keep the title's picture (several images, or
/// a shape shared with another), and the numbers that picture no control known here.
pub(super) fn inventory(original: &[u8]) -> Option<(usize, Vec<String>, Vec<u32>)> {
    let icons = super::read_icons(original).ok()?;
    let sprites = icons.movie.sprites()?;
    let (mut seen, mut pictures, mut unknown) = (HashSet::new(), Vec::new(), Vec::new());
    for (id, name) in icons.movie.classes()? {
        let Some(number) = name.strip_prefix(super::ICON_CLASS).and_then(|_| icon_number(name)) else { continue };
        if !seen.insert(number) || icons.icons.iter().any(|&(drawn, _)| drawn == number) {
            continue;
        }
        if controls(number).is_none() {
            unknown.push(number);
            continue;
        }
        let placed = sprites.iter().find(|sprite| sprite.id == id).map_or(&[][..], |sprite| &sprite.placements);
        let images = placed.iter().map(|placement| placement.frame + 1).max().unwrap_or(0);
        pictures.push(format!("{number}: {images} images, {} poses", placed.len()));
    }
    Some((icons.icons.len(), pictures, unknown))
}

/// Logs [`inventory`], as the title hands its movie over.
pub(super) fn tell_icons(original: &[u8]) {
    if let Some((keys, pictures, unknown)) = inventory(original) {
        tracing::info!(keys, ?pictures, ?unknown, "prompts: the title's icons, those that keep its picture, and the unknown numbers");
    }
}

/// The class name look `look` of icon `number` is copied under.
pub(super) fn class(look: usize, number: u32) -> Vec<u8> {
    icon_class(PLATFORMS[look], number)
}

/// The class icon `number` looks up at each frame.
pub(super) fn probe(number: u32) -> Vec<u8> {
    let mut name = PROBE.to_vec();
    name.extend(number.to_string().bytes());
    name
}

/// The marker for the class `name` when it is one of [`probe`]'s; `picked` is the look of the device used last.
pub(super) fn redirected(name: &[u8], caps: u64, picked: impl FnOnce() -> usize) -> Option<&'static [u8]> {
    let digits = name.strip_prefix(PROBE)?;
    let number = std::str::from_utf8(digits).ok()?.parse().ok()?;
    let table = TABLE.get()?;
    Some(match picked() {
        1 => {
            let changed = *CHANGED.read().unwrap_or_else(PoisonError::into_inner);
            let code = changed.and_then(|codes| codes.get(usize::try_from(number).ok()?)).copied().unwrap_or(0);
            answer(code).unwrap_or_else(|| table.marker(now(), KeyCapLayout(caps), number))
        }
        controller => LOOK_MARKERS[controller],
    })
}

/// The icons of each look of `own` that were read, as `(look, number)`.
pub(super) type Copied = HashSet<(usize, u32)>;

/// Reads the movies of `own`.
pub(super) fn read<'a>(own: Option<Own<'a>>) -> Result<Vec<super::Icons<'a>>, Refusal> {
    own.map_or(&[][..], |own| own.movies).iter().map(|movie| super::read_icons(movie)).collect()
}

/// Reads the stock of `own`: each part's number and its movie.
pub(super) fn read_stock<'a>(own: Option<Own<'a>>) -> Result<Vec<(usize, super::Icons<'a>)>, Refusal> {
    own.map_or(&[][..], |own| own.stock).iter().map(|(part, movie)| Ok((*part, super::read_icons(movie)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use PadControl as C;

    fn glyph(character: char) -> Option<Glyph> {
        use larp_formats::gfx::{Contour, Edge};
        (character != ' ').then(|| Glyph {
            contours: vec![Contour {
                start: [0.0, 0.0],
                edges: [[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]].map(Edge::Line).to_vec(),
            }],
            advance_ems: 0.6,
        })
    }

    fn table() -> Table {
        let lean = vec![0x10, 0x11];
        Table::new(&[
            Drawn { scene: 3, number: 18, shown: Shown::Keys(lean.clone()) },
            Drawn { scene: 4, number: 30, shown: Shown::Keys(vec![0x0D]) },
            Drawn { scene: 5, number: 30, shown: Shown::Keys(vec![0x20]) },
            Drawn { scene: 5, number: 16, shown: Shown::Picture },
            Drawn { scene: 3, number: 17, shown: Shown::Keys(vec![0x10, b'A', 0x11, b'D']) },
        ])
    }

    #[test]
    fn each_scene_picks_its_own_label_and_the_others_keep_todays() {
        let table = table();
        assert_eq!((table.looks(18), table.looks(30), table.looks(16), table.most()), (1, 2, 0, 2));
        let at = |scene| Now { scene, without: 0 };
        // 20 and 58 picture the same four directions as 17: they share the label once a scene asks for it.
        assert_eq!((table.looks(17), table.looks(20), table.changes(20), table.changes(17)), (1, 1, false, true));
        let caps = KeyCapLayout::default();
        for number in [4, 18, 30, 16] {
            assert_eq!(table.marker(at(0), caps, number), LOOK_MARKERS[1], "scene 0 is today's, {number}");
        }
        assert_eq!(table.marker(at(3), caps, 18), MARKERS[0]);
        assert_eq!(table.marker(at(4), caps, 30), MARKERS[0]);
        assert_eq!(table.marker(at(5), caps, 30), MARKERS[1]);
        assert_eq!(table.marker(at(5), caps, 16), LOOK_MARKERS[0]);
        // A layout keeps moving the labels of the icons that a scene leaves alone.
        let moved = KeyCapLayout::foot(|from| match from { 6 => 7, 7 => 6, other => other });
        assert_eq!(table.marker(at(3), moved, 30), LOOK_MARKERS[moved.marker(6)]);
        assert_ne!(moved.marker(6), 1);
        assert_eq!(table.marker(at(4), moved, 30), MARKERS[0]);
        assert_eq!(table.marker(at(255), caps, 30), LOOK_MARKERS[1], "an unknown scene changes nothing");
        // An input left without a key shows the title's picture, and that input alone.
        let no_a = Now { scene: 3, without: 1 << 6 };
        assert_eq!((table.marker(no_a, moved, 30), table.marker(no_a, caps, 31)), (LOOK_MARKERS[0], LOOK_MARKERS[1]));
        assert_eq!(table.marker(no_a, caps, 18), MARKERS[0]);
        for told in [Now::default(), no_a, Now { scene: 31, without: u16::MAX }, Now::default()] {
            show(told);
            assert_eq!(now(), told);
        }
        assert_eq!(table.shown(4, 30), Some(Shown::Keys(vec![0x0D])));
        assert_eq!((table.shown(4, 31), table.shown(5, 16)), (None, Some(Shown::Picture)));
        assert_eq!(table.text(&[C::LeftStickUp, C::LeftStickDown], 0), Some(vec!["Shift", "", "Ctrl", ""]));
        assert_eq!(table.text(controls(17).unwrap(), 0), Some(vec!["Shift ", "A", "Ctrl ", "D"]));
        assert_eq!(table.text(&[C::A], 1), Some(vec!["Space"]));
    }

    #[test]
    fn too_many_labels_end_as_the_titles_picture_not_as_a_wrong_key() {
        let drawn: Vec<Drawn> = (0..MOST as u8 + 2)
            .map(|scene| Drawn { scene, number: 30, shown: Shown::Keys(vec![b'A' + scene]) }).collect();
        let table = Table::new(&drawn);
        assert_eq!(table.looks(30), MOST);
        assert_eq!(table.shown(MOST as u8 - 1, 30), Some(Shown::Keys(vec![b'A' + MOST as u8 - 1])));
        assert_eq!(table.shown(MOST as u8 + 1, 30), Some(Shown::Picture));
    }

    #[test]
    fn the_movie_gains_only_the_looks_given_and_is_the_same_without_them() {
        use super::super::{with_alternates, with_alternates_and};
        use super::super::fixtures::{icon_movie, known_icons};
        let movie = icon_movie(&known_icons());
        let keys = Style::KeyCaps.redraw(&movie, &glyph).unwrap();
        let looks = [(None, &movie[..]), (Some(Style::KeyCaps), &keys[..])];
        let (before, _) = with_alternates(&movie, &looks, None).unwrap();
        let (same, _) = with_alternates_and(&movie, &looks, None, None).unwrap();
        assert_eq!(before, same);
        let count = |bytes: &[u8], name: &[u8]| bytes.windows(name.len()).filter(|at| *at == name).count();
        // The pool holds a marker's own name after its length, apart from its package.
        let marker = |name: &[u8]| {
            let own = &name[b"larp_look.".len()..];
            [&[own.len() as u8], own].concat()
        };
        for own in [PROBE, &marker(MARKERS[0]), PLATFORMS[0]] {
            assert_eq!(count(&before, own), 0);
        }

        let table = table();
        let drawings = draw(&table, &movie, &glyph).unwrap();
        let movies = &drawings.movies;
        assert_eq!(movies.len(), 2);
        let (made, _) = with_alternates_and(&movie, &looks, None, Some(drawings.with(&table))).unwrap();
        for &(number, _) in ICONS {
            // The name of icon 3 would be found in 30's: the pool holds each after its length. Every icon asks on its own, since
            // any label can become wrong when a key changes.
            let name = probe(number);
            let pooled = [&[name.len() as u8], &name[..]].concat();
            assert_eq!(count(&made, &pooled), 1, "{number}");
        }
        for (look, there) in [(0, true), (1, true), (2, false)] {
            assert_eq!(count(&made, &marker(MARKERS[look])) > 0, there, "{look}");
            assert_eq!(count(&made, PLATFORMS[look]) > 0, there, "{look}");
        }
        // What the title reads: its own classes, each still there once.
        let parsed = larp_formats::gfx::Movie::parse(&made).unwrap();
        let classes = parsed.classes().unwrap();
        for (name, wanted) in [(class(0, 18), 1), (class(0, 30), 1), (class(1, 30), 1), (class(1, 18), 0), (class(0, 16), 0)] {
            assert_eq!(classes.iter().filter(|(_, at)| *at == &name[..]).count(), wanted, "{}", String::from_utf8_lossy(&name));
        }
        // A label of its own is drawn, and the icons without one keep the title's picture in that movie.
        let label = |of: &[u8], number: u32| {
            let icons = super::super::read_icons(of).unwrap();
            let front = icons.icons.iter().find(|(n, _)| *n == number).unwrap().1[1];
            icons.movie.shape_look(front)
        };
        assert!(label(&movies[0], 18).is_some() && label(&keys, 18).is_some());
        assert!(label(&movies[0], 18) != label(&keys, 18), "another label than today's");
        // The fixtures' own pictures are no shape that reads.
        assert!(label(&movies[0], 31).is_none() && label(&movies[1], 18).is_none());
        // The stock: one cap for each name, each its own drawing, and noted only from a movie that holds it.
        let caps: Vec<Vec<u8>> = (0..stock().len()).map(stock_class).collect();
        for name in &caps {
            assert_eq!(classes.iter().filter(|(_, at)| *at == &name[..]).count(), 1, "{}", String::from_utf8_lossy(name));
        }
        assert_eq!(classes.iter().filter(|(_, at)| at.starts_with(STOCK_PLATFORM)).count(), caps.len());
        let carried: Vec<(usize, u32)> = (0..drawings.stock.len())
            .flat_map(|part| singles().filter_map(move |number| Some((stocked(part, number)?, number)))).collect();
        assert_eq!(carried.iter().map(|&(at, _)| at).collect::<Vec<_>>(), (0..stock().len()).collect::<Vec<_>>());
        for (at, number) in carried {
            let (_, part) = &drawings.stock[at / singles().count()];
            assert!(label(part, number).is_some(), "{at}");
        }
    }

    #[test]
    fn the_inventory_tells_the_icons_that_keep_the_titles_picture() {
        use super::super::fixtures::{icon_movie, known_icons};
        let mut icons = known_icons();
        assert_eq!(inventory(&icon_movie(&icons)), Some((ICONS.len(), Vec::new(), Vec::new())));
        // Two icons of one shape, and a number that is no control of ours.
        let shared = icons[0].1[0];
        icons[1].1[0] = shared;
        icons.push((45, vec![45_00, 45_01]));
        let told = ["4: 1 images, 3 poses".to_owned(), "5: 1 images, 3 poses".to_owned()].to_vec();
        assert_eq!(inventory(&icon_movie(&icons)), Some((ICONS.len() - 2, told, vec![45])));
        assert_eq!(inventory(b"no movie"), None);
    }

    #[test]
    fn a_changed_key_is_a_cap_only_when_the_movies_hold_it() {
        assert_eq!((stock().len(), stock().len() <= HELD.len() * 64), (82, true));
        // Both sides of a Shift share its name, and so its cap.
        assert_eq!((cap(0xA0), cap(0xA1), cap(0xB0)), (cap(0x10), cap(0x10), None));
        for vk in 1..=u8::MAX {
            let Some(name) = key_label(vk) else { continue };
            assert_eq!(key_label(capped(cap(vk).unwrap()).unwrap()), Some(name));
        }
        assert_eq!((capped(0), capped(1), capped(84)), (None, None, None));

        let code = cap(b'Z').unwrap();
        assert_eq!((answer(0), answer(1), answer(code)), (None, Some(LOOK_MARKERS[0]), Some(LOOK_MARKERS[0])));
        let at = usize::from(code) - 2;
        HELD[at / 64].fetch_or(1 << (at % 64), Ordering::Relaxed);
        assert_eq!(answer(code).map(<[u8]>::to_vec), Some(stock_class(at)));
        assert_eq!(answer(u8::MAX), Some(LOOK_MARKERS[0]), "no such cap");
        note_stock(b"no movie");
    }
}
