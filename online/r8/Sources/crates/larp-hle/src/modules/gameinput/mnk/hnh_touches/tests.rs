//! The check: in every situation, every icon of the title, the key drawn on it pressed alone has to press the icon's control,
//! with the default bindings, the player's and unusual ones. `--nocapture` prints the table of what does not hold.
use std::fmt::Write as _;

use super::*;

/// The player's own file (key lines only).
const PLAYER: &str = "\
NativeAim = 1\nKeyboardDriving = 1\nVehicleAutoCenter = off\nNativeActions = 1\nWheelWeaponSwitch = 1\n\
Headlights = H\nQuickThrow = G\nSwitchShoulder = X\nDive = Ctrl\nVehicleAim = Mouse2\nHandbrake = Space\n\
AircraftYawLeft = Q\nAircraftYawRight = E\nFocus = CapsLock, Mouse4\nRightStickMouse = Alt\n\
MoveUp = W\nMoveDown = S\nMoveLeft = A\nMoveRight = D\nSprint = none\nSprintMode = tap\nRT = Mouse1\nLT = Mouse2\n\
A = Shift, Enter\nB = R, Backspace\nX = Space, X\nY = F\nLB = Tab\nRB = Q, Mouse5\nLS = Ctrl\nRS = C, Mouse3\n\
Menu = Esc\nView = V\nDpadUp = Up\nDpadDown = Down\nDpadLeft = Left\nDpadRight = E, Right\n\
LookUp = I\nLookDown = K\nLookLeft = J\nLookRight = L\nAircraftPitchForward = W\nAircraftPitchBack = S\n";

fn defaults() -> Bindings {
    parse(DEFAULT_BINDINGS_INI).unwrap()
}

/// [`DEFAULT_BINDINGS_INI`] with some of its lines replaced.
fn changed(lines: &[(&str, &str)]) -> Bindings {
    let mut text = String::new();
    for line in DEFAULT_BINDINGS_INI.lines() {
        let key = line.split('=').next().unwrap().trim();
        match lines.iter().find(|(name, _)| *name == key) {
            Some((name, value)) => writeln!(text, "{name} = {value}").unwrap(),
            None => writeln!(text, "{line}").unwrap(),
        }
    }
    parse(&text).unwrap()
}

fn unusual() -> Vec<(&'static str, Bindings)> {
    vec![
        ("ZQSD", changed(&[("MoveUp", "Z"), ("MoveLeft", "Q"), ("RB", "A, Mouse5"), ("AircraftYawLeft", "A")])),
        ("fleches", changed(&[
            ("MoveUp", "Up"), ("MoveDown", "Down"), ("MoveLeft", "Left"), ("MoveRight", "Right"),
            ("DpadUp", "W"), ("DpadDown", "S"), ("DpadLeft", "A"), ("DpadRight", "D"),
        ])),
        ("gachettes au clavier", changed(&[("RT", "O"), ("LT", "U"), ("VehicleAim", "U")])),
        ("sans klaxon ni train", changed(&[("Horn", "none"), ("AircraftGear", "none")])),
        ("sans regard au clavier", changed(&[("LookUp", "none"), ("LookDown", "none"), ("LookLeft", "none"), ("LookRight", "none")])),
        ("saut et sprint echanges", changed(&[("A", "Space, Enter"), ("X", "Shift, X"), ("Handbrake", "B"), ("Horn", "H"), ("Headlights", "L")])),
        ("pilotage au cote gauche", changed(&[("AircraftPitchForward", "LShift"), ("AircraftPitchBack", "LCtrl")])),
        ("un seul cote", changed(&[("A", "LShift"), ("LS", "LCtrl"), ("AircraftPitchForward", "RShift"), ("AircraftPitchBack", "RCtrl")])),
    ]
}

struct Situation {
    name: &'static str,
    scene: Scene,
    layout: PadLayout,
    /// Held besides the key that opens the scene.
    with: &'static [u8],
    /// Foot controls and labels, as `sample` gives them only there.
    on_foot: bool,
}

/// The situations a player meets, each as `sample` hands it to `eval_pad`.
fn situations() -> Vec<Situation> {
    let foot = |name, routes: &[(u8, u8)], with| Situation {
        name, scene: Scene::default(), layout: PadLayout::with_routes(routes), with, on_foot: true,
    };
    let other = |name, scene| Situation { name, scene, layout: PadLayout::default(), with: &[], on_foot: false };
    let seat = |seat| Scene { seat, ..Scene::default() };
    const STANDARD: &[(u8, u8)] = &[(6, 10), (10, 5), (5, 7), (7, 6)];
    let mut all = vec![
        foot("a pied", &[], &[]),
        foot("a pied, Standard", STANDARD, &[]),
        foot("a pied, X et A echanges", &[(6, 7), (7, 6)], &[]),
        foot("a pied, gachettes et boutons de tranche echanges", &[(9, 8), (8, 9), (12, 11), (11, 12)], &[]),
        foot("a pied, quatre boutons tournes", &[(6, 7), (7, 5), (5, 4), (4, 6)], &[]),
        foot("a pied en visant", &[], &[2]),
        foot("a pied en visant, Standard", STANDARD, &[2]),
        other("mini-jeu", Scene::default()),
        other("passager", seat(Seat::Passenger)),
        other("passager, camera de cinema", Scene { cinematic: true, ..seat(Seat::Passenger) }),
        other("navigation rapide a pied", Scene { quick_nav: true, ..Scene::default() }),
        other("roue des armes a pied", Scene { wheel: true, ..Scene::default() }),
        other("menus", Scene { ui: UiMode::Menu, ..Scene::default() }),
        other("carte", Scene { ui: UiMode::Map, ..Scene::default() }),
    ];
    for (names, at) in [
        (["voiture ou moto", "voiture, camera de cinema", "voiture, navigation rapide", "voiture, roue des armes",
          "voiture, navigation rapide et cinema", "voiture, roue des armes et cinema"], Seat::Driver),
        (["bateau", "bateau, camera de cinema", "bateau, navigation rapide", "bateau, roue des armes",
          "bateau, navigation rapide et cinema", "bateau, roue des armes et cinema"], Seat::BoatDriver),
        (["avion ou helicoptere", "avion, camera de cinema", "avion, navigation rapide", "avion, roue des armes",
          "avion, navigation rapide et cinema", "avion, roue des armes et cinema"], Seat::AircraftPilot),
    ] {
        for (name, (cinematic, quick_nav, wheel)) in names.into_iter().zip([
            (false, false, false), (true, false, false), (false, true, false), (false, false, true), (true, true, false), (true, false, true),
        ]) {
            all.push(other(name, Scene { cinematic, quick_nav, wheel, ..seat(at) }));
        }
    }
    all
}

struct Tried<'a> {
    b: &'a Bindings,
    /// With the switch: the labels of [`drawn`].
    table: Option<drawing::Table>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Gap {
    number: u32,
    drawn: String,
    does: String,
    works: String,
}

fn controls_named(controls: &[C]) -> String {
    if controls.is_empty() {
        return "rien".into();
    }
    controls.iter().map(|control| format!("{control:?}")).collect::<Vec<_>>().join("+")
}

/// What a situation hands to `eval_pad`, and what each icon shows in it.
struct Setting {
    scene: Scene,
    controls: GameplayControls,
    caps: KeyCapLayout,
    holding: Vec<u8>,
    icons: Vec<(u32, &'static [C], Shown)>,
}

/// Reads `eval_pad` on its own, sharing nothing with [`presses`], which also picks the labels: a fault there must not hide here.
/// Each side of a Shift, Ctrl or Alt named on a key has to do it, and not only because the scene's key is held.
fn really_presses(b: &Bindings, at: &Setting, vk: u8, control: C) -> bool {
    let mouse = |vk: u8| matches!(vk, 0x01 | 0x02 | 0x04..=0x06 | 0x0E | 0x0F);
    let sides = match vk {
        0x10 => vec![0xA0, 0xA1],
        0x11 => vec![0xA2, 0xA3],
        0x12 => vec![0xA4, 0xA5],
        vk => vec![vk],
    };
    let does = |down: Vec<u8>| {
        let keys: Vec<KeyState> = down.iter().filter(|&&vk| !mouse(vk))
            .map(|&virtual_key| KeyState { virtual_key, ..Default::default() }).collect();
        let held = |vk: u8| match vk {
            0x10 => down.iter().any(|down| (0xA0..=0xA1).contains(down)),
            0x11 => down.iter().any(|down| (0xA2..=0xA3).contains(down)),
            0x12 => down.iter().any(|down| (0xA4..=0xA5).contains(down)),
            vk => (at.scene.ui == UiMode::None || !mouse(vk)) && down.contains(&vk),
        };
        let Scene { seat, cinematic, wheel, ui, .. } = at.scene;
        let cinematic = cinematic && (seat == Seat::Driver || seat == Seat::BoatDriver);
        let pad = eval_pad(b, held, &keys, seat, cinematic, wheel, ui, PadState::default(), 0, [0.0; 2], at.controls);
        let name = match control {
            C::LeftTrigger => return pad.left_trigger == 1.0,
            C::RightTrigger => return pad.right_trigger == 1.0,
            C::LeftStickUp => return pad.left_y == 1.0,
            C::LeftStickDown => return pad.left_y == -1.0,
            C::LeftStickLeft => return pad.left_x == -1.0,
            C::LeftStickRight => return pad.left_x == 1.0,
            C::RightStickUp => return pad.right_y == 1.0,
            C::RightStickDown => return pad.right_y == -1.0,
            C::RightStickLeft => return pad.right_x == -1.0,
            C::RightStickRight => return pad.right_x == 1.0,
            C::Up => "DpadUp".to_string(),
            C::Down => "DpadDown".to_string(),
            C::Left => "DpadLeft".to_string(),
            C::Right => "DpadRight".to_string(),
            C::LeftShoulder => "LB".to_string(),
            C::RightShoulder => "RB".to_string(),
            C::LeftStick => "LS".to_string(),
            C::RightStick => "RS".to_string(),
            other => format!("{other:?}"),
        };
        let (_, bit) = BUTTONS.iter().find(|(known, _)| *known == name).unwrap();
        pad.buttons & bit != 0
    };
    let opens = at.holding.contains(&vk);
    (opens || !does(at.holding.clone())) && sides.into_iter().all(|side| does([&at.holding[..], &[side]].concat()))
}

impl Tried<'_> {
    fn setting(&self, at: &Situation) -> Setting {
        let b = self.b;
        let layout = if at.on_foot { on_foot_layout(b, at.layout) } else { at.layout };
        let scene = Scene { moved: at.scene.follows_layout() && layout != PadLayout::default(), ..at.scene };
        let caps = if at.on_foot { foot_caps(layout) } else if at.scene.follows_layout() {
            driving_caps(b, at.scene.seat, layout)
        } else {
            at.scene.caps(b)
        };
        let controls = GameplayControls {
            layout, shoulder_bound: at.on_foot, true_keys: self.table.is_some(), ..GameplayControls::default()
        };
        let (bound, driving) = (bound_keys_of(b), driving_keys_of(b));
        let mut holding: Vec<u8> = at.scene.holding(b).into_iter().collect();
        holding.extend(at.with);
        let without = if self.table.is_some() && scene.moved { without_key(b, scene, layout, caps) } else { 0 };
        let icons = drawing::icons().iter().map(|&(number, wanted)| {
            let own = self.table.as_ref().and_then(|table| {
                let none = drawing::source(number).is_some_and(|source| without & (1 << source) != 0);
                table.shown(scene.number(), number).or(none.then_some(Shown::Picture))
            });
            (number, wanted, own.unwrap_or_else(|| drawing::shown(&bound, &driving, caps, number)))
        }).collect();
        Setting { scene, controls, caps, holding, icons }
    }

    fn gaps(&self, at: &Situation) -> (Vec<Gap>, usize) {
        let b = self.b;
        let Setting { controls, holding, icons, .. } = self.setting(at);
        let (mut gaps, mut pictures) = (Vec::new(), 0);
        for (number, wanted, shown) in icons {
            let works = || {
                let keys: Vec<&str> = wanted.iter()
                    .map(|&c| key_for(b, at.scene, controls, &holding, c, None).and_then(drawing::name).unwrap_or("aucune")).collect();
                keys.join(" ")
            };
            match shown {
                Shown::Keys(keys) => {
                    assert_eq!(keys.len(), wanted.len());
                    let does: Vec<Vec<C>> = keys.iter().map(|&vk| presses(b, at.scene, controls, &holding, vk)).collect();
                    if does.iter().zip(wanted).any(|(does, control)| !does.contains(control)) {
                        gaps.push(Gap {
                            number,
                            drawn: keys.iter().map(|&vk| drawing::name(vk).unwrap()).collect::<Vec<_>>().join(" "),
                            does: does.iter().map(|does| controls_named(does)).collect::<Vec<_>>().join(" / "),
                            works: works(),
                        });
                    }
                }
                Shown::Mouse if at.scene.ui != UiMode::None => gaps.push(Gap {
                    number, drawn: "Mouse".into(), does: "deplace le curseur".into(), works: works(),
                }),
                Shown::Mouse => {}
                Shown::Picture => pictures += 1,
            }
        }
        (gaps, pictures)
    }

    fn report(&self, title: &str, situations: &[Situation]) -> (usize, usize) {
        let (mut wrong, mut pictures) = (0, 0);
        println!("\n### {title}");
        for at in situations {
            let (gaps, without) = self.gaps(at);
            wrong += gaps.len();
            pictures += without;
            // Icons of the same controls say the same thing.
            let mut lines: Vec<(Vec<u32>, Gap)> = Vec::new();
            for gap in gaps {
                match lines.iter_mut().find(|(_, known)| Gap { number: gap.number, ..known.clone() } == gap) {
                    Some((numbers, _)) => numbers.push(gap.number),
                    None => lines.push((vec![gap.number], gap)),
                }
            }
            println!("| {} | {} | images de manette {without}", at.name, if lines.is_empty() { "aucun ecart" } else { "ECARTS" });
            for (numbers, gap) in lines {
                let wanted = drawing::icons().iter().find(|(n, _)| *n == numbers[0]).unwrap().1;
                println!("|   {numbers:?} {} | {} | {} | {}", controls_named(wanted), gap.drawn, gap.does, gap.works);
            }
        }
        println!("total {title} : {wrong} ecarts, {pictures} images de manette");
        (wrong, pictures)
    }
}

fn with_switch(b: &Bindings) -> Tried<'_> {
    Tried { b, table: Some(drawing::Table::new(&drawn(b))) }
}

/// Every key drawn presses its control once the switch is on.
#[test]
fn every_drawn_key_presses_its_control_with_the_switch() {
    let mut all = vec![("reglages par defaut", defaults()), ("reglages du joueur", parse(PLAYER).unwrap())];
    all.extend(unusual());
    for (name, b) in &all {
        let (wrong, _) = with_switch(b).report(&format!("avec l'interrupteur, {name}"), &situations());
        assert_eq!(wrong, 0, "{name}");
        let with = with_switch(b);
        for at in &situations() {
            let setting = with.setting(at);
            for (number, wanted, shown) in &setting.icons {
                let Shown::Keys(keys) = shown else { continue };
                for (&vk, &control) in keys.iter().zip(*wanted) {
                    assert!(really_presses(b, &setting, vk, control), "{name}, {}, icon {number}: {vk:#x} for {control:?}", at.name);
                }
            }
        }
    }
}

/// The same check on the labels of today: it does find what the switch mends, and nothing on foot.
#[test]
fn todays_labels_fail_the_same_check_only_where_a_key_changes_jobs() {
    for (name, b) in [("reglages par defaut", defaults()), ("reglages du joueur", parse(PLAYER).unwrap())] {
        let today = Tried { b: &b, table: None };
        let (wrong, _) = today.report(&format!("aujourd'hui, {name}"), &situations());
        assert!(wrong > 0, "{name}");
        for at in situations().iter().filter(|at| at.scene.number() == 0) {
            assert_eq!(today.gaps(at).0, [], "{name}, {}", at.name);
        }
    }
}

/// While driving, the game can move an action to another input. The sixteen labels then follow `driving_caps`, as before; an
/// input left without an action shows the title's picture, and the sticks show the scene's keys.
#[test]
fn a_moved_driving_layout_keeps_every_label_true() {
    let moved = |name, seat, routes: &[(u8, u8)]| Situation {
        name, scene: Scene { seat, ..Scene::default() }, layout: PadLayout::with_routes(routes), with: &[], on_foot: false,
    };
    let layouts = [
        moved("voiture, frein a main sur X", Seat::Driver, &[(6, 7)]),
        moved("voiture, frein a main sur RB et tir sur A", Seat::Driver, &[(6, 11), (11, 6)]),
        moved("voiture, klaxon sur A et frein a main sur LS", Seat::Driver, &[(10, 6), (6, 10)]),
        moved("voiture, klaxon et frein a main sur A", Seat::Driver, &[(10, 6)]),
        moved("voiture, accelerer sur X", Seat::Driver, &[(12, 7)]),
        moved("voiture, freiner sur LB", Seat::Driver, &[(9, 8)]),
        moved("voiture, accelerer sur RB et tirer sur RT", Seat::Driver, &[(12, 11), (11, 12)]),
        moved("bateau, tirer sur X", Seat::BoatDriver, &[(11, 7)]),
        moved("bateau, accelerer sur RB et tirer sur RT", Seat::BoatDriver, &[(12, 11), (11, 12)]),
    ];
    for (name, b) in [("reglages par defaut", defaults()), ("reglages du joueur", parse(PLAYER).unwrap())] {
        Tried { b: &b, table: None }.report(&format!("aujourd'hui, dispositions de conduite, {name}"), &layouts);
        let (wrong, pictures) = with_switch(&b).report(&format!("avec l'interrupteur, dispositions de conduite, {name}"), &layouts);
        assert_eq!((wrong, pictures > 0), (0, true), "{name}");
    }
    // One action moved anywhere, another in its place or not, for every set of bindings.
    let mut sets = vec![defaults(), parse(PLAYER).unwrap()];
    sets.extend(unusual().into_iter().map(|(_, b)| b));
    const MOVED: [u8; 6] = [4, 10, 6, 9, 11, 12];
    let mut tried = 0;
    for b in &sets {
        let with = with_switch(b);
        for seat in [Seat::Driver, Seat::BoatDriver] {
            for (from, to) in MOVED.into_iter().flat_map(|from| (4..14).map(move |to| (from, to))) {
                for other in MOVED {
                    let layout = PadLayout::with_routes(&[(from, to), (other, from)]);
                    let at = Situation { name: "", scene: Scene { seat, ..Scene::default() }, layout, with: &[], on_foot: false };
                    assert_eq!(with.gaps(&at).0, [], "{from} -> {to}, {other} -> {from}, {seat:?}");
                    tried += 1;
                }
            }
        }
    }
    println!("{tried} dispositions de conduite essayees");
}

/// A digger is driven from [`Seat::Driver`]: its arm follows the left stick up and down, its claw closes on RB. W and S drive; only
/// Shift and Ctrl push the stick and nothing else, so every icon of the stick names them, under a cinematic camera too.
#[test]
fn at_the_wheel_of_a_digger_the_arm_and_the_claw_show_the_keys_that_move_them() {
    for (name, b) in [("reglages par defaut", defaults()), ("reglages du joueur", parse(PLAYER).unwrap())] {
        let (today, with) = (Tried { b: &b, table: None }, with_switch(&b));
        let digger = |cinematic, quick_nav, routes: &[(u8, u8)]| Situation {
            name: "engin", scene: Scene { seat: Seat::Driver, cinematic, quick_nav, ..Scene::default() },
            layout: PadLayout::with_routes(routes), with: &[], on_foot: false,
        };
        for at in [
            digger(false, false, &[]), digger(false, false, &[(6, 7), (7, 6)]), digger(true, false, &[]),
            digger(false, true, &[]), digger(true, true, &[]),
        ] {
            let setting = with.setting(&at);
            let place = format!("{name}, {:?}", setting.scene);
            let mut arms = 0;
            for (number, wanted, shown) in &setting.icons {
                for (nth, control) in wanted.iter().enumerate() {
                    let key = match control {
                        C::LeftStickUp => "Shift",
                        C::LeftStickDown => "Ctrl",
                        _ => continue,
                    };
                    let Shown::Keys(keys) = shown else { panic!("{place}, icon {number}: {shown:?}") };
                    assert_eq!(drawing::name(keys[nth]), Some(key), "{place}, icon {number}");
                    arms += 1;
                }
            }
            assert_eq!(arms, 10, "{place}");
            // The arm: Shift lifts the stick, Ctrl lowers it, and neither drives.
            for (vk, stick) in [(0x10, C::LeftStickUp), (0x11, C::LeftStickDown)] {
                for control in C::ALL.iter().copied() {
                    assert_eq!(really_presses(&b, &setting, vk, control), control == stick, "{place}, {vk:#x} for {control:?}");
                }
            }
            // W and S drive, and push the stick only under a cinematic camera.
            for (vk, stick, pedal) in [(b'W', C::LeftStickUp, C::RightTrigger), (b'S', C::LeftStickDown, C::LeftTrigger)] {
                assert!(really_presses(&b, &setting, vk, pedal), "{place}, {vk:#x}");
                assert_eq!(really_presses(&b, &setting, vk, stick), at.scene.cinematic, "{place}, {vk:#x}");
            }
            // The claw: Q and Mouse5 everywhere, the left click except under a cinematic camera, where it is RT.
            for (vk, presses) in [(b'Q', true), (0x06, true), (0x01, !at.scene.cinematic)] {
                assert_eq!(really_presses(&b, &setting, vk, C::RightShoulder), presses, "{place}, {vk:#x}");
            }
            let claw = |setting: &Setting| setting.icons.iter().find(|(number, ..)| *number == 36).unwrap().2.clone();
            let drawn = if at.scene.follows_layout() { 0x01 } else { b'Q' };
            assert_eq!(claw(&setting), Shown::Keys(vec![drawn]), "{place}");
            // The labels of today already say it for the claw, and name W and S for the arm.
            let today = today.setting(&at);
            assert_eq!(claw(&today), Shown::Keys(vec![drawn]), "{place}");
            let arm = today.icons.iter().find(|(number, ..)| *number == 18).unwrap();
            assert_eq!(arm.2, Shown::Keys(vec![b'W', b'S']), "{place}");
        }
    }
}

/// A key changed during the game: the icons keep the drawings of one set of bindings while the keys are read with another. Every
/// set after every other, in every situation and some moved layouts: no icon names a key that does not press its control, and the
/// icons of a single control show a key wherever one works.
#[test]
fn a_key_changed_during_the_game_never_leaves_a_wrong_label() {
    let mut sets = vec![("reglages par defaut", defaults()), ("reglages du joueur", parse(PLAYER).unwrap())];
    sets.extend(unusual());
    let mut at_all = situations();
    for (seat, routes) in [
        (Seat::Driver, [(6, 7), (7, 6)]), (Seat::Driver, [(12, 11), (11, 12)]), (Seat::Driver, [(6, 11), (4, 4)]), (Seat::BoatDriver, [(11, 7), (4, 4)]),
    ] {
        let layout = PadLayout::with_routes(&routes);
        at_all.push(Situation { name: "conduite, disposition changee", scene: Scene { seat, ..Scene::default() }, layout, with: &[], on_foot: false });
    }
    let mut named: Vec<(&str, Vec<u8>)> = Vec::new();
    for (vk, name) in (1..=0xFE).filter_map(|vk| Some((vk, drawing::name(vk)?))) {
        match named.iter_mut().find(|(known, _)| *known == name) {
            Some((_, keys)) => keys.push(vk),
            None => named.push((name, vec![vk])),
        }
    }
    let (mut drawn_before, mut caps_shown, mut pictures, mut without, mut stale) = (0, 0, 0, 0, 0);
    let (mut spent, mut worked_out) = (Duration::ZERO, 0);
    let starts: Vec<(&str, Start, Table)> = sets.iter().map(|(was, old)| (*was, Start::of(old), Table::new(&drawn(old)))).collect();
    for (is, b) in &sets {
        let with = with_switch(b);
        for at in &at_all {
            let setting = with.setting(at);
            for (was, start, table) in &starts {
                let clock = std::time::Instant::now();
                let codes = after_change(start, table, b, setting.scene, setting.controls, setting.caps);
                (spent, worked_out) = (spent + clock.elapsed(), worked_out + 1);
                for (number, wanted, _) in &setting.icons {
                    let place = || format!("{was} puis {is}, {}, icone {number}", at.name);
                    let drawn = table.shown(setting.scene.number(), *number)
                        .unwrap_or_else(|| drawing::shown(&start.bound, &start.driving, setting.caps, *number));
                    stale += usize::from(codes[*number as usize] != 0 && matches!(drawn, Shown::Keys(_)));
                    let names: Vec<&str> = match codes[*number as usize] {
                        0 => match drawn {
                            Shown::Keys(keys) => keys.iter().map(|&vk| drawing::name(vk).unwrap()).collect(),
                            Shown::Mouse => {
                                assert_eq!(setting.scene.ui, UiMode::None, "{}", place());
                                continue;
                            }
                            Shown::Picture => panic!("{}", place()),
                        },
                        1 => {
                            pictures += 1;
                            if let [control] = wanted {
                                without += 1;
                                assert_eq!(key_for(b, setting.scene, setting.controls, &setting.holding, *control, None), None, "{}", place());
                            }
                            continue;
                        }
                        cap => {
                            caps_shown += 1;
                            vec![drawing::name(drawing::capped(cap).unwrap()).unwrap()]
                        }
                    };
                    assert_eq!(names.len(), wanted.len(), "{}", place());
                    drawn_before += usize::from(codes[*number as usize] == 0);
                    for (name, &control) in names.iter().zip(*wanted) {
                        let (_, keys) = named.iter().find(|(known, _)| known == name).unwrap();
                        assert!(keys.iter().any(|&vk| really_presses(b, &setting, vk, control)), "{} : {name} pour {control:?}", place());
                    }
                }
            }
        }
    }
    println!("changement en jeu : {stale} dessins du debut devenus faux, {drawn_before} gardes, {caps_shown} touches neuves, {pictures} images de manette (dont {without} sans touche), {:.2} ms par situation", spent.as_secs_f64() * 1e3 / f64::from(worked_out));
    assert!(stale > 0 && caps_shown > 0 && pictures > 0);
}

/// Only the light-hold keys press something new, only on the menus and the map, and only with the switch.
#[test]
fn the_switch_gives_menus_two_trigger_keys_and_changes_nothing_else() {
    for b in [defaults(), parse(PLAYER).unwrap()] {
        for scene in Scene::all().into_iter().chain([Scene::default(), Scene { seat: Seat::Passenger, ..Scene::default() }]) {
            let holding: Vec<u8> = scene.holding(&b).into_iter().collect();
            for vk in 1..=0xFE_u8 {
                let mut down = holding.clone();
                down.push(vk);
                let with = |true_keys| pad_with(&b, scene, GameplayControls { true_keys, ..Default::default() }, &down);
                let (before, after) = (with(false), with(true));
                if scene.ui != UiMode::None && matches!(vk, b'U' | b'O') {
                    let (lt, rt) = if vk == b'U' { (1.0, 0.0) } else { (0.0, 1.0) };
                    assert_eq!((before.left_trigger, before.right_trigger), (0.0, 0.0));
                    assert_eq!((after.left_trigger, after.right_trigger, after.buttons), (lt, rt, before.buttons));
                } else {
                    assert_eq!(before, after, "{vk:#x} {scene:?}");
                }
            }
        }
    }
}

/// Two scenes never share a number, and what `sample` can meet always has one.
#[test]
fn every_scene_has_its_own_number() {
    let mut numbers: Vec<u8> = Scene::all().into_iter().map(Scene::number).collect();
    assert!(numbers.iter().all(|&number| number > 0 && usize::from(number) < drawing::SCENES));
    let count = numbers.len();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), count);
    for seat in [Seat::None, Seat::Passenger] {
        for (cinematic, wheel, quick_nav, moved) in [(true, false, false, true), (false, true, false, false), (false, false, true, false)] {
            assert_eq!(Scene { seat, cinematic, wheel, quick_nav, moved, ui: UiMode::None }.number(), 0);
        }
    }
    // The cinematic camera and the layout say nothing in an aircraft; the wheel wins over the quick navigation.
    let plane = Scene { seat: Seat::AircraftPilot, ..Scene::default() };
    assert_eq!(Scene { cinematic: true, moved: true, ..plane }.number(), plane.number());
    let car = Scene { seat: Seat::Driver, wheel: true, ..Scene::default() };
    assert_eq!(Scene { quick_nav: true, moved: true, ..car }.number(), car.number());
}

/// The title asks for some presses of two buttons at once, with the two keys side by side (« Ctrl C »). Held together, the drawn
/// keys press both, in every situation where both are drawn: that is all `hnh_combinaisons` needs to make the press the title's,
/// however far apart the keys went down. Without `LARP_HNH_COMBINAISONS=1`, and where that aid keeps out (menus, map, open wheel,
/// quick navigation), the title only takes them within 99 ms.
#[test]
fn two_drawn_keys_held_together_press_both_buttons() {
    let any_delay = std::env::var("LARP_HNH_COMBINAISONS").is_ok_and(|v| v.trim() == "1");
    let pairs = [("LS et RS", 16, 25), ("LB et RB", 34, 36), ("LT et RT", 35, 37)];
    for (name, b) in [("reglages par defaut", defaults()), ("reglages du joueur", parse(PLAYER).unwrap())] {
        let with = with_switch(&b);
        println!("\n### deux touches a la fois, avec l'interrupteur, {name}");
        for at in &situations() {
            let Setting { scene, controls, holding, icons, .. } = with.setting(at);
            let aided = any_delay && sans_combinaisons(scene.ui == UiMode::None, false, scene.wheel, scene.quick_nav, false).is_none();
            let single: Vec<(u32, C, u8)> = icons.iter().filter_map(|(number, wanted, shown)| match (wanted, shown) {
                ([control], Shown::Keys(keys)) => Some((*number, *control, keys[0])),
                _ => None,
            }).collect();
            let both = |one: &(u32, C, u8), other: &(u32, C, u8)| {
                let mut down = holding.clone();
                down.extend([key_sides(one.2)[0], key_sides(other.2)[0]]);
                let pad = pad_with(&b, scene, controls, &down);
                pressed(&pad, one.1) && pressed(&pad, other.1)
            };
            let mut line = String::new();
            for (title, first, second) in pairs {
                let find = |number| single.iter().find(|icon| icon.0 == number);
                match (find(first), find(second)) {
                    (Some(one), Some(other)) => {
                        assert!(both(one, other), "{title}, {}, {name}", at.name);
                        let verdict = if aided { "juste" } else { "juste a moins de 99 ms" };
                        write!(line, " | {title} : {} {} {verdict}", drawing::name(one.2).unwrap(), drawing::name(other.2).unwrap()).unwrap();
                    }
                    _ => write!(line, " | {title} : image de la manette").unwrap(),
                }
            }
            println!("| {}{line}", at.name);
            // Any other two buttons the title could ask for.
            let buttons: Vec<_> = single.iter().filter(|icon| drawing::source(icon.0).is_some()).collect();
            for (i, one) in buttons.iter().enumerate() {
                for other in &buttons[i + 1..] {
                    if !both(one, other) {
                        println!("|   {:?}+{:?} : {} {} ne donnent pas les deux", one.1, other.1,
                            drawing::name(one.2).unwrap(), drawing::name(other.2).unwrap());
                    }
                }
            }
        }
    }
}
