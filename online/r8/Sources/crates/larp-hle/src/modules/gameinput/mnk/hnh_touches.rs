//! HNH build (`LARP_HNH_TOUCHES_VRAIES=1`): the keys drawn on screen are keys that press what is asked.
//!
//! The title's icons get one label each at the start (`bound_keys_of`), and the layout in use moves some of them. In a vehicle, a
//! menu or the map the same key can have another job. Here every icon's key is tried through [`eval_pad`] itself, in each scene,
//! once at the start: where it does not press the icon's control, the first key that does is drawn instead in that scene; where
//! none does, the title's own gamepad picture. A key changed during the game (F10, or `bindings.ini` saved by an editor) leaves the
//! labels of the start as they were drawn: [`after_change`] then tries them again with the new keys, scene by scene. Without the
//! switch nothing is tried, drawn or pressed differently.

use larp_core::pad::PadControl as C;
use larp_game::prompts::KeyCapLayout;
use larp_game::prompts::hnh_vraies::{self as drawing, Changed, Drawn, Now, Shown, Table};

use super::*;

pub(super) fn on() -> bool {
    drawing::on()
}

/// What decides which job a key has, as [`sample`] knows it at each poll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Scene {
    pub(super) seat: Seat,
    pub(super) cinematic: bool,
    pub(super) wheel: bool,
    pub(super) quick_nav: bool,
    pub(super) ui: UiMode,
    /// Driving, the game's layout has moved some of the pad's inputs.
    pub(super) moved: bool,
}

impl Scene {
    /// The scene's number in the drawings; 0 where today's labels all hold: on foot, passenger, minigames.
    fn number(self) -> u8 {
        let seat = match (self.ui, self.seat) {
            (UiMode::Menu, _) => return 1,
            (UiMode::Map, _) => return 2,
            (UiMode::None, Seat::Driver) => 0,
            (UiMode::None, Seat::BoatDriver) => 1,
            (UiMode::None, Seat::AircraftPilot) => 2,
            (UiMode::None, Seat::None | Seat::Passenger) => return 0,
        };
        if self.moved && self.follows_layout() {
            return 21 + seat;
        }
        let over = if self.wheel { 2 } else { u8::from(self.quick_nav) };
        3 + seat * 6 + over * 2 + u8::from(self.cinematic && seat != 2)
    }

    /// Every scene with a number of its own.
    fn all() -> Vec<Self> {
        let mut all = Vec::new();
        for seat in [Seat::Driver, Seat::BoatDriver] {
            let plain = Self { seat, ..Self::default() };
            all.extend([plain, Self { moved: true, ..plain }]);
        }
        all.extend([UiMode::Menu, UiMode::Map].map(|ui| Self { ui, ..Self::default() }));
        for seat in [Seat::Driver, Seat::BoatDriver] {
            let filmed = Self { seat, cinematic: true, ..Self::default() };
            for scene in [filmed, Self { cinematic: false, ..filmed }] {
                all.extend([Self { quick_nav: true, ..scene }, Self { wheel: true, ..scene }]);
            }
            all.push(filmed);
        }
        let flying = Self { seat: Seat::AircraftPilot, ..Self::default() };
        all.extend([flying, Self { quick_nav: true, ..flying }, Self { wheel: true, ..flying }]);
        all
    }

    /// Driving with nothing over it: the pad's sixteen inputs follow the game's layout, and `driving_caps` their labels.
    fn follows_layout(self) -> bool {
        self.ui == UiMode::None && matches!(self.seat, Seat::Driver | Seat::BoatDriver)
            && !self.cinematic && !self.wheel && !self.quick_nav
    }

    /// The labels [`sample`] shows in this scene today.
    fn caps(self, b: &Bindings) -> KeyCapLayout {
        if self.follows_layout() {
            driving_caps(b, self.seat, PadLayout::default())
        } else if self.ui == UiMode::None && self.seat == Seat::AircraftPilot && !self.wheel && !self.quick_nav {
            b.flight.caps
        } else {
            KeyCapLayout::default()
        }
    }

    /// The key that holds this scene open, if one does.
    fn holding(self, b: &Bindings) -> Option<u8> {
        let bit = if self.wheel { LEFT_SHOULDER } else if self.quick_nav { DOWN } else { return None };
        b.buttons.iter().find(|&&(vk, button)| button == bit && vk != 0).map(|&(vk, _)| vk)
    }
}

/// One reading of `bindings.ini`: its revision, and where it lies, since a poll can still hold the reading before that revision.
type Reading = (u64, usize);

fn reading(b: &Bindings) -> Reading {
    (CONFIG_REV.load(Acquire), std::ptr::from_ref(b).addr())
}

/// What the title's icons were drawn from.
struct Start {
    reading: Reading,
    bound: Vec<(C, Vec<u8>)>,
    driving: Vec<(C, Vec<u8>)>,
}

static START: OnceLock<Start> = OnceLock::new();

impl Start {
    fn of(b: &Bindings) -> Self {
        Self { reading: reading(b), bound: bound_keys_of(b), driving: driving_keys_of(b) }
    }
}

/// Tells the drawings the scene of this poll, with the controls and the labels it uses.
pub(super) fn show(b: &Bindings, scene: Scene, controls: GameplayControls, caps: KeyCapLayout) {
    if !on() {
        return;
    }
    let (now, layout) = (reading(b), controls.layout);
    if let Some((start, table)) = START.get().filter(|start| start.reading != now).zip(drawing::given()) {
        drawing::change(changed_now(now, start, table, b, scene, controls, caps));
        drawing::show(Now { scene: scene.number(), without: 0 });
        return;
    }
    let without = if scene.moved && scene.follows_layout() {
        // Worked out when the layout, the seat or the bindings change, not at every poll.
        type Known = (Reading, Seat, PadLayout, u16);
        static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        match *known {
            Some((read, seat, at, without)) if (read, seat, at) == (now, scene.seat, layout) => without,
            _ => {
                let without = without_key(b, scene, layout, caps);
                *known = Some((now, scene.seat, layout, without));
                without
            }
        }
    } else {
        0
    };
    drawing::show(Now { scene: scene.number(), without });
}

/// [`after_change`] for this poll, worked out once per scene and layout of each reading of the bindings. The few that a game meets
/// are kept for the run: the title's thread reads them.
fn changed_now(
    now: Reading, start: &Start, table: &Table, b: &Bindings, scene: Scene, controls: GameplayControls, caps: KeyCapLayout,
) -> &'static Changed {
    type Moment = (Scene, PadLayout, bool, KeyCapLayout);
    static KNOWN: Mutex<(Reading, Vec<(Moment, &'static Changed)>)> = Mutex::new(((0, 0), Vec::new()));
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if known.0 != now {
        *known = (now, Vec::new());
    }
    let moment = (scene, controls.layout, controls.shoulder_bound, caps);
    if let Some(&(_, codes)) = known.1.iter().find(|(at, _)| *at == moment) {
        return codes;
    }
    let codes: &'static Changed = Box::leak(Box::new(after_change(start, table, b, scene, controls, caps)));
    if known.1.is_empty() {
        let (keys, pictures) = (codes.iter().filter(|&&code| code > 1).count(), codes.iter().filter(|&&code| code == 1).count());
        tracing::info!(keys, pictures, scene = scene.number(), "prompts: a key changed since the icons were drawn; they show the keys of now");
    }
    known.1.push((moment, codes));
    codes
}

/// What each icon has to show in `scene` now that the bindings are no more those of `start`: its drawing where the keys it names
/// still press its controls, else a cap of the first key that does, else the title's picture. An icon of several controls has no
/// cap and shows the picture.
fn after_change(start: &Start, table: &Table, b: &Bindings, scene: Scene, controls: GameplayControls, caps: KeyCapLayout) -> Changed {
    let controls = GameplayControls {
        layout: controls.layout, shoulder_bound: controls.shoulder_bound, true_keys: true, ..GameplayControls::default()
    };
    let holding: Vec<u8> = scene.holding(b).into_iter().collect();
    let mut codes = [0; 64];
    for &(number, wanted) in drawing::icons() {
        let drawn = table.shown(scene.number(), number)
            .unwrap_or_else(|| drawing::shown(&start.bound, &start.driving, caps, number));
        let holds = match drawn {
            Shown::Keys(keys) => keys.iter().zip(wanted)
                .all(|(&vk, control)| presses(b, scene, controls, &holding, vk).contains(control)),
            Shown::Mouse => scene.ui == UiMode::None,
            Shown::Picture => false,
        };
        if holds {
            continue;
        }
        let key = match wanted {
            [control] => key_for(b, scene, controls, &holding, *control, None),
            _ => None,
        };
        codes[number as usize] = key.and_then(drawing::cap).unwrap_or(1);
    }
    codes
}

/// The pad inputs whose label under a moved layout presses something else: the game left them no action, so no key either.
fn without_key(b: &Bindings, scene: Scene, layout: PadLayout, caps: KeyCapLayout) -> u16 {
    let controls = GameplayControls { layout, true_keys: true, ..GameplayControls::default() };
    let (bound, driving) = (bound_keys_of(b), driving_keys_of(b));
    drawing::icons().iter().fold(0, |all, &(number, wanted)| {
        let Some(source) = drawing::source(number) else { return all };
        let wrong = match drawing::shown(&bound, &driving, caps, number) {
            Shown::Keys(keys) => keys.iter().zip(wanted).any(|(&vk, control)| !presses(b, scene, controls, &[], vk).contains(control)),
            Shown::Mouse | Shown::Picture => false,
        };
        all | u16::from(wrong) << source
    })
}

/// How the light-hold keys stand in for LT and RT on the menus and the map, where the mouse is the pointer.
pub(super) fn menu_triggers(b: &Bindings, held: impl Fn(u8) -> bool) -> [f32; 2] {
    b.light_triggers.map(|vk| f32::from(u8::from(vk != 0 && held(vk))))
}

/// The pad with the keys of `down` held in `scene`, as [`sample`] would ask for it.
fn pad_with(b: &Bindings, scene: Scene, controls: GameplayControls, down: &[u8]) -> PadState {
    let keys: Vec<KeyState> = down.iter().filter(|&&vk| !pointer(vk))
        .map(|&vk| KeyState { virtual_key: vk, ..Default::default() }).collect();
    let held = |vk: u8| match vk {
        _ if pointer(vk) => scene.ui == UiMode::None && down.contains(&vk),
        _ => key_held(&keys, vk),
    };
    let driving = matches!(scene.seat, Seat::Driver | Seat::BoatDriver);
    eval_pad(
        b, held, &keys, scene.seat, driving && scene.cinematic, scene.wheel, scene.ui, PadState::default(), 0, [0.0; 2], controls,
    )
}

/// The mouse's own inputs: not keys of the keyboard.
fn pointer(vk: u8) -> bool {
    is_mouse_button(vk) || matches!(vk, WHEEL_UP | WHEEL_DOWN)
}

fn pressed(pad: &PadState, control: C) -> bool {
    let button = |bit| pad.buttons & bit != 0;
    match control {
        C::Menu => button(MENU),
        C::View => button(VIEW),
        C::A => button(A),
        C::B => button(B),
        C::X => button(X),
        C::Y => button(Y),
        C::Up => button(UP),
        C::Down => button(DOWN),
        C::Left => button(LEFT),
        C::Right => button(RIGHT),
        C::LeftShoulder => button(LEFT_SHOULDER),
        C::RightShoulder => button(RIGHT_SHOULDER),
        C::LeftStick => button(LEFT_STICK),
        C::RightStick => button(RIGHT_STICK),
        C::LeftTrigger => pad.left_trigger > 0.5,
        C::RightTrigger => pad.right_trigger > 0.5,
        C::LeftStickUp => pad.left_y > 0.5,
        C::LeftStickDown => pad.left_y < -0.5,
        C::LeftStickLeft => pad.left_x < -0.5,
        C::LeftStickRight => pad.left_x > 0.5,
        C::RightStickUp => pad.right_y > 0.5,
        C::RightStickDown => pad.right_y < -0.5,
        C::RightStickLeft => pad.right_x < -0.5,
        C::RightStickRight => pad.right_x > 0.5,
    }
}

/// What `vk` presses in `scene` that was not pressed without it; both sides of a Shift, Ctrl or Alt have to press it. `None` for
/// the key that already holds the scene open: it presses its own control for as long as the scene is there.
fn presses(b: &Bindings, scene: Scene, controls: GameplayControls, holding: &[u8], vk: u8) -> Vec<C> {
    let before = pad_with(b, scene, controls, holding);
    let with = |side: u8| {
        let mut down = holding.to_vec();
        down.push(side);
        pad_with(b, scene, controls, &down)
    };
    let already = holding.contains(&vk);
    let [left, right] = key_sides(vk).map(with);
    C::ALL.iter().copied()
        .filter(|&control| {
            pressed(&left, control) && pressed(&right, control) && (already || !pressed(&before, control))
        })
        .collect()
}

/// Every key the bindings give a job, the likely ones for `control` first.
fn candidates(b: &Bindings, control: C) -> Vec<u8> {
    let bound = bound_keys_of(b);
    let own = bound.iter().filter(|(to, _)| *to == control).flat_map(|(_, keys)| keys.clone());
    let look = match control {
        C::RightStickLeft => b.axes[6].clone(),
        C::RightStickRight => b.axes[7].clone(),
        C::RightStickDown => b.axes[8].clone(),
        C::RightStickUp => b.axes[9].clone(),
        C::LeftTrigger => vec![b.light_triggers[0]],
        C::RightTrigger => vec![b.light_triggers[1]],
        _ => Vec::new(),
    };
    let mut all: Vec<u8> = Vec::new();
    let keys = own.chain(look)
        .chain([b.horn, b.handbrake, b.aircraft_gear, b.aircraft_yaw_left, b.aircraft_yaw_right])
        .chain(b.flight.pitch.iter().flatten().copied())
        .chain([0x10, 0x11])
        .chain(b.buttons.iter().map(|&(vk, _)| vk))
        .chain(b.axes.iter().flatten().copied());
    for vk in keys {
        if vk != 0 && drawing::name(vk).is_some() && !all.contains(&vk) {
            all.push(vk);
        }
    }
    // The wheel's click and the side buttons last: not every mouse has them.
    all.sort_by_key(|vk| matches!(vk, 4..=6));
    all
}

/// The key to draw for `control` in `scene`: today's when it presses it, else the first that presses it and nothing else, else
/// the first that presses it. At the wheel the stick up and down (a digger's arm) wants a key of its own: W and S push it under
/// a cinematic camera, but drive off as well.
fn key_for(b: &Bindings, scene: Scene, controls: GameplayControls, holding: &[u8], control: C, today: Option<u8>) -> Option<u8> {
    let at_the_wheel = scene.ui == UiMode::None && matches!(scene.seat, Seat::Driver | Seat::BoatDriver);
    let alone = at_the_wheel && matches!(control, C::LeftStickUp | C::LeftStickDown);
    let does = |vk| presses(b, scene, controls, holding, vk);
    if let Some(vk) = today.filter(|&vk| if alone { does(vk) == [control] } else { does(vk).contains(&control) }) {
        return Some(vk);
    }
    let mut second = None;
    for vk in candidates(b, control) {
        let pressed = presses(b, scene, controls, holding, vk);
        if pressed == [control] {
            return Some(vk);
        }
        if second.is_none() && pressed.contains(&control) {
            second = Some(vk);
        }
    }
    second
}

/// The icons whose label of today presses something else in some scene, and what they have to show there.
pub(super) fn drawn(b: &Bindings) -> Vec<Drawn> {
    let (bound, driving) = (bound_keys_of(b), driving_keys_of(b));
    let controls = GameplayControls { true_keys: true, ..GameplayControls::default() };
    let mut all = Vec::new();
    for scene in Scene::all() {
        let caps = scene.caps(b);
        let holding: Vec<u8> = scene.holding(b).into_iter().collect();
        for &(number, wanted) in drawing::icons() {
            // The labels of the sixteen inputs then follow the layout of the moment (`driving_caps`), not one known here.
            if scene.moved && drawing::source(number).is_some() {
                continue;
            }
            let today: Vec<Option<u8>> = match drawing::shown(&bound, &driving, caps, number) {
                Shown::Keys(keys) => keys.into_iter().map(Some).collect(),
                // The mouse does move the camera; on the menus and the map it is the pointer.
                Shown::Mouse if scene.ui != UiMode::None => vec![None; wanted.len()],
                Shown::Mouse | Shown::Picture => continue,
            };
            let keys: Option<Vec<u8>> = wanted.iter().zip(&today)
                .map(|(&control, &today)| key_for(b, scene, controls, &holding, control, today)).collect();
            if keys.as_ref().is_some_and(|keys| keys.iter().copied().map(Some).eq(today.iter().copied())) {
                continue;
            }
            all.push(Drawn { scene: scene.number(), number, shown: keys.map_or(Shown::Picture, Shown::Keys) });
        }
    }
    all
}

/// Hands the drawings their labels, once, before the title loads its icons.
pub(super) fn give(b: &Bindings) {
    if on() {
        let drawn = drawn(b);
        let given = drawing::give(&drawn) && START.set(Start::of(b)).is_ok();
        tracing::info!(labels = drawn.len(), given, "prompts: icons whose key does nothing in a scene show one that works there");
    }
}

#[cfg(test)]
mod tests;
