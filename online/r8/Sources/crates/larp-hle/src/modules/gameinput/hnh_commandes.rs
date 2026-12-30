//! HNH build (29 Dec. 2026), `LARP_HNH_COMMANDES=auto|clavier|manette`: which
//! of the player's devices the title listens to. Read once, at the start.
//!
//! `auto` (the default, and any other word): as before the switch. The
//! host's pads, the keyboard and the mouse make the title's one gamepad
//! together, and the button pictures follow the last one used.
//!
//! `clavier`: the host's pads are as if unplugged. None is read (`Hub::poll`;
//! the PlayStation pads' own reader is off, as with `LARP_DUALSENSE=0`), none
//! vibrates (`Hub::rumble`), and the pictures start as keys
//! (`xinput_connected`). The pad of `LARP_INPUT_SCRIPT` is not the host's: it
//! still plays.
//!
//! `manette`: from the first press on a pad of the host's to its unplugging
//! (or its sleep), the keyboard and the mouse do nothing in the title
//! ([`clavier_coupe`]): no key in the keyboard's reading, none on the pad
//! (`mnk::sample`), none in the title's own slots (`native_actions`), no
//! click, wheel or look, and no arrow over the picture. Before that press and
//! after the unplugging they work as in `auto`: a pad that never answers (a
//! virtual one, one left asleep) cannot leave the player without a way to
//! play. The layer's own keys (F4, F7, F9, F10) and windows are served before
//! the title and stay.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use super::{PADS, PadState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Choix {
    #[default]
    Auto,
    Clavier,
    Manette,
}

/// The switch's word, spaces and case aside; `None` for one it does not have.
fn lire(mot: &str) -> Option<Choix> {
    match mot.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => Some(Choix::Auto),
        "clavier" => Some(Choix::Clavier),
        "manette" => Some(Choix::Manette),
        _ => None,
    }
}

fn choix() -> Choix {
    static CHOIX: OnceLock<Choix> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let mot = std::env::var("LARP_HNH_COMMANDES").unwrap_or_default();
        let Some(choix) = lire(&mot) else {
            tracing::warn!("controls (HNH, LARP_HNH_COMMANDES): {mot:?} is none of auto, clavier, manette; auto");
            return Choix::Auto;
        };
        match choix {
            Choix::Auto => {}
            Choix::Clavier => tracing::info!(
                "controls (HNH, LARP_HNH_COMMANDES=clavier): keyboard and mouse only; the host's pads are not read"
            ),
            Choix::Manette => tracing::info!(
                "controls (HNH, LARP_HNH_COMMANDES=manette): pad only; the keyboard and the mouse stop at its first \
                 press and work again when it is unplugged"
            ),
        }
        choix
    })
}

/// `clavier`: the host's pads are as if unplugged.
pub(super) fn manettes_coupees() -> bool {
    choix() == Choix::Clavier
}

/// A pad of the host's has pressed something since it came, and is there.
static EN_MAIN: AtomicBool = AtomicBool::new(false);

/// `manette`, with a pad in the player's hands: the keyboard and the mouse
/// are not the title's.
pub(crate) fn clavier_coupe() -> bool {
    choix() == Choix::Manette && EN_MAIN.load(Relaxed)
}

/// Which of the host's pads have pressed something since they came: the
/// slots', and the PlayStation pads' own reader's.
#[derive(Default)]
struct Servies {
    slots: [bool; PADS],
    hid: bool,
}

impl Servies {
    /// A poll's pads, before the script's; whether one is in use.
    fn voir(&mut self, pads: &[Option<PadState>; PADS], hid: &[(u64, PadState)]) -> bool {
        for (servie, pad) in self.slots.iter_mut().zip(pads) {
            *servie = pad.is_some_and(|p| *servie || p.pressed());
        }
        self.hid = hid.iter().any(|(_, p)| self.hid || p.pressed());
        self.hid || self.slots.contains(&true)
    }
}

/// The poll's pads, for `manette`; nothing without it.
pub(super) fn vues(pads: &[Option<PadState>; PADS], hid: &[(u64, PadState)]) {
    if choix() != Choix::Manette {
        return;
    }
    static SERVIES: std::sync::Mutex<Servies> = std::sync::Mutex::new(Servies { slots: [false; PADS], hid: false });
    let en_main = super::lock(&SERVIES).voir(pads, hid);
    if EN_MAIN.swap(en_main, Relaxed) != en_main {
        tracing::info!(en_main, "controls (HNH, LARP_HNH_COMMANDES=manette): the title listens to the pad alone, or to all");
    }
}

/// A window message while the keyboard and the mouse are not the title's:
/// nothing takes it, and the arrow is kept off the picture (`libre`: one of
/// the layer's menus is open and wants it).
pub(super) fn message(message: u32, lparam: isize, libre: bool) -> Option<isize> {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    if libre || message != wm::WM_SETCURSOR || (lparam & 0xFFFF) as u32 != wm::HTCLIENT {
        return None;
    }
    // SAFETY: a plain Win32 call on the window's thread.
    unsafe { wm::SetCursor(std::ptr::null_mut()) };
    Some(1)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};

    use windows_sys::Win32::UI::WindowsAndMessaging as wm;

    use super::super::{
        A, AutoHid, B, Feedback, GAMEPAD_KIND, HOST_PAD_USED, Hub, KEYBOARD, KEYBOARD_KIND, KeyState, LastInput, PAD,
        Rumbler, S_OK, Source, Value, X, current_reading, last_input, lock, mnk, reading, reading_release,
        xinput_connected,
    };
    use super::*;

    const ENTER: u8 = 0x0D;
    const W: u8 = b'W';

    fn pad(buttons: u32) -> Option<PadState> {
        Some(PadState { buttons, ..PadState::default() })
    }

    #[test]
    fn the_switch_has_three_words_and_the_rest_is_none_of_them() {
        assert_eq!(lire(""), Some(Choix::Auto));
        for (mot, choix) in [
            ("auto", Choix::Auto),
            ("clavier", Choix::Clavier),
            (" Clavier \r\n", Choix::Clavier),
            ("MANETTE", Choix::Manette),
        ] {
            assert_eq!(lire(mot), Some(choix), "{mot:?}");
        }
        for mot in ["1", "0", "on", "off", "clavier,manette", "keyboard", "pad"] {
            assert_eq!(lire(mot), None, "{mot:?}");
        }
        assert_eq!(Choix::default(), Choix::Auto);
    }

    #[test]
    fn a_pad_counts_from_its_first_press_to_its_unplugging() {
        let mut servies = Servies::default();
        let aucune = [None; PADS];
        let un = |slot: usize, pad| {
            let mut pads = aucune;
            pads[slot] = pad;
            pads
        };
        // There, never pressed (a virtual pad, one on the table): not in use.
        assert!(!servies.voir(&aucune, &[]));
        assert!(!servies.voir(&un(2, pad(0)), &[]));
        // A stick at rest off its centre is not a press.
        assert!(!servies.voir(&un(2, Some(PadState { left_x: 0.2, ..PadState::default() })), &[]));
        // Its first press, then at rest again: still in use.
        assert!(servies.voir(&un(2, pad(A)), &[]));
        assert!(servies.voir(&un(2, pad(0)), &[]));
        // Another idle pad beside it changes nothing; alone, it does not take over.
        let mut deux = un(2, pad(0));
        deux[0] = pad(0);
        assert!(servies.voir(&deux, &[]));
        assert!(!servies.voir(&un(0, pad(0)), &[]), "the pad in use went: the idle one is not in use");
        // Back in the same slot: from its first press again.
        assert!(!servies.voir(&un(2, pad(0)), &[]));
        assert!(servies.voir(&un(2, pad(B)), &[]));
        // The PlayStation pads' own reader, the same way.
        assert!(!servies.voir(&aucune, &[(7, PadState::default())]));
        assert!(servies.voir(&aucune, &[(7, PadState { left_trigger: 0.9, ..PadState::default() })]));
        assert!(servies.voir(&aucune, &[(7, PadState::default())]));
        assert!(!servies.voir(&aucune, &[]));
    }

    #[test]
    fn the_arrow_stays_off_the_picture_unless_a_menu_wants_it() {
        let image = wm::HTCLIENT as isize;
        assert_eq!(message(wm::WM_SETCURSOR, image, false), Some(1));
        assert_eq!(message(wm::WM_SETCURSOR, image, true), None);
        // The window's frame, and every other message, go on to the window.
        assert_eq!(message(wm::WM_SETCURSOR, wm::HTCAPTION as isize, false), None);
        for other in [wm::WM_LBUTTONDOWN, wm::WM_MOUSEWHEEL, wm::WM_KEYDOWN, wm::WM_INPUT, wm::WM_KILLFOCUS] {
            assert_eq!(message(other, image, false), None);
        }
    }

    /// What the test puts on the host: its pad in slot 1, its keys, and what
    /// its motors were told.
    #[derive(Default)]
    struct Faux {
        pad: Mutex<Option<PadState>>,
        keys: Mutex<Vec<u8>>,
        reads: AtomicU32,
        motors: AtomicU32,
        script: Mutex<Option<u32>>,
    }

    struct FauxHote(Arc<Faux>);

    impl Source for FauxHote {
        fn pad(&mut self, slot: usize) -> Option<(PadState, u32)> {
            self.0.reads.fetch_add(1, Ordering::Relaxed);
            (slot == 1).then(|| *lock(&self.0.pad)).flatten().map(|pad| (pad, 0))
        }
        // So that the poll never opens a real PlayStation pad of this machine.
        fn pad_is_playstation(&self, slot: usize) -> bool {
            slot == 3
        }
        fn apply_script(&mut self, slot_zero: &mut Option<PadState>) -> bool {
            if let Some(buttons) = *lock(&self.0.script) {
                *slot_zero = pad(buttons);
            }
            false
        }
        fn keys(&mut self) -> Vec<KeyState> {
            lock(&self.0.keys).iter().map(|&virtual_key| KeyState { virtual_key, ..Default::default() }).collect()
        }
        fn rumbler(&self) -> Rumbler {
            let faux = Arc::clone(&self.0);
            Box::new(move |_, _| {
                faux.motors.fetch_add(1, Ordering::Relaxed);
            })
        }
    }

    /// The title's own reads after one poll of `pad` and `keys`: its pad's
    /// buttons, its keyboard's keys.
    fn lu(hub: &'static Hub, auto: &mut AutoHid, faux: &Faux, pad: Option<PadState>, keys: &[u8]) -> (u32, Vec<u8>) {
        *lock(&faux.pad) = pad;
        *lock(&faux.keys) = keys.to_vec();
        hub.poll(auto, &mut Vec::new());
        let read = |kind, device: usize| {
            let mut out = std::ptr::null();
            assert_eq!(current_reading(&hub.object, kind, &hub.devices[device], &mut out), S_OK);
            let value = match &reading(out.cast()).value {
                Value::Pad(pad) => (pad.buttons, Vec::new()),
                Value::Keys(keys) => (0, keys.iter().map(|k| k.virtual_key).collect()),
            };
            reading_release(out.cast());
            value
        };
        (read(GAMEPAD_KIND, PAD).0, read(KEYBOARD_KIND, KEYBOARD).1)
    }

    /// The whole of it, from the environment's word to the title's reads, in
    /// a process of its own: the switch, the last device and the bindings are
    /// the process's. With `LARP_MNK=0` the keyboard's stand-in table answers
    /// (Enter is A): a key on the title's pad with no window of ours in front.
    #[test]
    fn each_word_gives_the_title_its_devices_and_no_other() {
        const ENFANT: &str = "HNH_ESSAI_COMMANDES";
        const NOM: &str = "modules::gameinput::hnh_commandes::tests::each_word_gives_the_title_its_devices_and_no_other";
        let Ok(mot) = std::env::var(ENFANT) else {
            for mot in ["absent", "auto", "bidon", "clavier", "manette"] {
                let mut enfant = std::process::Command::new(std::env::current_exe().unwrap());
                enfant
                    .args(["--exact", NOM, "--nocapture"])
                    .env(ENFANT, mot)
                    .env("LARP_MNK", "0")
                    .env_remove("LARP_HNH_COMMANDES")
                    .env_remove("LARP_HNH_TOUCHES_FRAICHES")
                    .env_remove("LARP_INPUT_SCRIPT")
                    .env_remove("LARP_DUALSENSE");
                if mot != "absent" {
                    enfant.env("LARP_HNH_COMMANDES", mot);
                }
                let out = enfant.output().unwrap();
                let dit = String::from_utf8_lossy(&out.stdout);
                assert!(out.status.success(), "{mot}: {dit}{}", String::from_utf8_lossy(&out.stderr));
                assert!(dit.contains("1 passed"), "{mot}: the child ran no test: {dit}");
            }
            return;
        };

        let faux = Arc::new(Faux::default());
        let hub = Hub::new(Box::new(FauxHote(Arc::clone(&faux))));
        let mut auto = AutoHid::default();
        let mut lu = |pad, keys: &[u8]| lu(hub, &mut auto, &faux, pad, keys);
        let (clavier, manette) = (mot == "clavier", mot == "manette");
        assert_eq!(manettes_coupees(), clavier);

        // Keys alone, a pad on the table: the title has them, whatever the word.
        assert_eq!(lu(pad(0), &[W, ENTER]), (A, vec![W, ENTER]));
        assert_eq!(last_input(), Some(LastInput::KeyboardMouse));
        assert!(!clavier_coupe());

        // The pad's first press, a key held beside it.
        let (boutons, touches) = lu(pad(X), &[W]);
        assert_eq!(boutons, if clavier { 0 } else { X });
        assert_eq!(touches, if manette { vec![] } else { vec![W] });
        assert_eq!(last_input(), Some(if clavier { LastInput::KeyboardMouse } else { LastInput::Pad }));
        assert_eq!(HOST_PAD_USED.load(Ordering::Relaxed), !clavier);
        assert_eq!(clavier_coupe(), manette);

        // The pad at rest, Enter pressed: the pictures stay the pad's in
        // `manette`. (The stand-in table stops with a pad in use, as before.)
        assert_eq!(lu(pad(0), &[ENTER]), (if clavier { A } else { 0 }, if manette { vec![] } else { vec![ENTER] }));
        assert_eq!(last_input(), Some(if manette { LastInput::Pad } else { LastInput::KeyboardMouse }));

        // The title asks for a rumble.
        hub.rumble.store(Feedback::current().motors(0x8000, 0x8000).0, Ordering::Relaxed);
        hub.rumble(&mut Feedback::default(), &mut Vec::new());
        assert_eq!(faux.motors.load(Ordering::Relaxed) != 0, !clavier, "motors told");

        // The pad goes: the keyboard is the title's again.
        assert_eq!(lu(None, &[W]), (0, vec![W]));
        assert!(!clavier_coupe());
        assert_eq!(last_input(), Some(LastInput::KeyboardMouse));

        // The script's pad is not the host's: it plays, and cuts nothing.
        *lock(&faux.script) = Some(B);
        assert_eq!(lu(None, &[W]), (B, vec![W]));
        assert!(!clavier_coupe());

        // The host's pads were not even asked about in `clavier`.
        assert_eq!(faux.reads.load(Ordering::Relaxed) == 0, clavier);
        if clavier {
            assert!(!xinput_connected(), "the pictures start as keys");
        }
    }

    /// The mouse's messages, with the bindings on (a private file).
    #[test]
    fn a_click_is_the_titles_except_beside_a_pad_in_use() {
        const ENFANT: &str = "HNH_ESSAI_COMMANDES_SOURIS";
        const NOM: &str = "modules::gameinput::hnh_commandes::tests::a_click_is_the_titles_except_beside_a_pad_in_use";
        let Ok(mot) = std::env::var(ENFANT) else {
            for mot in ["auto", "clavier", "manette"] {
                let ini = std::env::temp_dir().join(format!("hnh-commandes-{mot}-{}.ini", std::process::id()));
                std::fs::write(&ini, "MoveUp = W\nA = Space\n").unwrap();
                let out = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", NOM, "--nocapture"])
                    .env(ENFANT, mot)
                    .env("LARP_MNK", "1")
                    .env("LARP_MNK_BINDINGS", &ini)
                    .env("LARP_HNH_COMMANDES", mot)
                    .env_remove("LARP_DUALSENSE")
                    .output()
                    .unwrap();
                std::fs::remove_file(&ini).unwrap();
                let dit = String::from_utf8_lossy(&out.stdout);
                assert!(out.status.success(), "{mot}: {dit}{}", String::from_utf8_lossy(&out.stderr));
                assert!(dit.contains("1 passed"), "{mot}: the child ran no test: {dit}");
            }
            return;
        };
        assert!(mnk::enabled());
        let clic = || {
            super::super::note_input(LastInput::Pad);
            let rendu = mnk::window_message(std::ptr::null_mut(), wm::WM_LBUTTONDOWN, 0, 0);
            assert_eq!(rendu, None, "every message goes on to the window");
            let compte = last_input() == Some(LastInput::KeyboardMouse);
            assert_eq!(mnk::window_message(std::ptr::null_mut(), wm::WM_LBUTTONUP, 0, 0), None);
            compte
        };
        let fleche = || mnk::window_message(std::ptr::null_mut(), wm::WM_SETCURSOR, 0, wm::HTCLIENT as isize);
        assert!(clic(), "before a pad is in use the mouse is the player's");
        let mut pads = [None; PADS];
        pads[0] = pad(A);
        vues(&pads, &[]);
        assert_eq!(clavier_coupe(), mot == "manette");
        assert_eq!(clic(), mot != "manette");
        assert_eq!(fleche(), (mot == "manette").then_some(1));
        // F10 open: the arrow is its own.
        mnk::MENU_OPEN.store(true, Ordering::Release);
        assert_eq!(fleche(), None);
        mnk::MENU_OPEN.store(false, Ordering::Release);
        vues(&[None; PADS], &[]);
        assert!(!clavier_coupe());
        assert!(clic(), "the pad unplugged, the mouse is back");
    }
}
