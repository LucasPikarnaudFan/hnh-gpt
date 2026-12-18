//! HNH build, chantier 7 (the modes): `LARP_HNH_MODES_AU_DELA_60`, frames
//! beyond 60 a second. Off (unset, empty, `0`, `off`, or a value it cannot
//! read): VODKA as it is, one 60 Hz mode reported to the title
//! ([`crate::dxgi`]) and the frame clock at the interval the title asks
//! ([`crate::frame`]).
//!
//! Why 60 holds (study `journal\etudes\20261212-au-dela-de-60.md`, Series X
//! 1.0.2.1): the title takes its frame interval from a table chosen by the
//! refresh rates of the modes it is given. With no mode at exactly 120 Hz,
//! every cadence of 60 or more asks 16,667 us; with one, a cadence of 120
//! asks 8,333 us (and 40 asks 25,000, 30 asks 33,333, but 20 asks 33,333
//! too). The title's timers never step less than 1 / its cadence
//! (`frame_rate`, field 0x660): frames faster than the cadence would run
//! the game fast. So here the clock is never faster than the cadence.
//!
//! - `1` or `on`: a 120 Hz mode is reported beside the 60 Hz one when the
//!   host's display really runs at 120 Hz or more (its current refresh rate,
//!   read once); the clock never runs faster than the title's cadence
//!   (`LARP_FRAME_RATE` or `frame_rate`; 60 when none is set), nor than the
//!   display: a shorter interval is lengthened to 1 / cadence. With
//!   `LARP_FRAME_RATE=120` the title asks 8,333 us and gets it. The title's
//!   table asks 8,333 us at the least: 120 a second is the most.
//! - `annonce`: the 120 Hz mode only, the clock at 60 a second at most: what
//!   the title does with its 120 Hz table, without a frame faster than 60.
//!
//! The cadence: `LARP_FRAME_RATE` or `frame_rate` when set; with
//! `frame_rate = default`, the title's own cap, read in its settings block at
//! each apply (`larp-hle` `settings::applying`, then
//! [`crate::frame::note_title_fps`]), which comes before its first frame
//! interval; a clock that ran faster meanwhile is held to it at once. 60 only
//! while none is known.

use std::sync::OnceLock;
use std::time::Duration;

/// The environment variable.
pub(crate) const SWITCH: &str = "LARP_HNH_MODES_AU_DELA_60";

/// The refresh rate the title looks for to take its 120 Hz table.
pub(crate) const TABLE_120_HZ: u32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// VODKA as it is.
    Off,
    /// The 120 Hz mode reported, the clock at 60 a second at most.
    Announce,
    /// The 120 Hz mode reported, the clock up to the cadence and the display.
    On,
}

/// The mode a value names; anything else is off.
pub(crate) fn parse(value: &str) -> Mode {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "oui" | "yes" | "true" => Mode::On,
        "annonce" | "announce" => Mode::Announce,
        _ => Mode::Off,
    }
}

/// The mode asked, read once.
pub(crate) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = std::env::var(SWITCH).map_or(Mode::Off, |v| parse(&v));
        if mode != Mode::Off {
            let hz = host_refresh();
            tracing::info!(
                switch = SWITCH,
                ?mode,
                host_refresh_hz = ?hz,
                announced_120_hz = announces(mode, hz),
                most_frames_a_second = ?most_fps(mode, hz),
                "HNH modes: frames beyond 60 (the clock is never faster than the title's cadence)"
            );
        }
        mode
    })
}

/// Whether the switch is on (`1`, `on` or `annonce`).
pub(crate) fn active() -> bool {
    mode() != Mode::Off
}

/// The host's primary display's current refresh rate in Hz, read once
/// (`None` if Windows does not say).
fn host_refresh() -> Option<u32> {
    static HZ: OnceLock<Option<u32>> = OnceLock::new();
    *HZ.get_or_init(|| {
        use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
        let mut dm = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        // SAFETY: a DEVMODEW with its size set; a null name is the display
        // the calling thread is on (the primary display).
        let ok = unsafe { EnumDisplaySettingsW(windows::core::PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut dm) };
        // 0 and 1 mean "the hardware's default".
        (ok.as_bool() && dm.dmDisplayFrequency > 1).then_some(dm.dmDisplayFrequency)
    })
}

/// Whether the 120 Hz mode is reported, for `mode` and the display's rate.
pub(crate) fn announces(mode: Mode, host_hz: Option<u32>) -> bool {
    mode != Mode::Off && host_hz.is_some_and(|hz| hz >= TABLE_120_HZ)
}

/// The most frames a second the clock lets through (`None`: no bound of
/// ours, VODKA's clock as it is).
pub(crate) fn most_fps(mode: Mode, host_hz: Option<u32>) -> Option<u32> {
    match mode {
        Mode::Off => None,
        Mode::Announce => Some(60),
        Mode::On => Some(host_hz.unwrap_or(60).max(60)),
    }
}

/// The interval the clock keeps: `vodka`'s (the title's ask, or VODKA's
/// live and 40 a second rules), never shorter than 1 / the cadence
/// (`configured`, 60 when none), the cadence bounded by [`most_fps`].
pub(crate) fn floor(vodka: Duration, configured: Option<u32>, mode: Mode, host_hz: Option<u32>) -> Duration {
    let Some(most) = most_fps(mode, host_hz) else { return vodka };
    let cadence = configured.filter(|&f| f > 0).unwrap_or(60).min(most).max(1);
    let least = Duration::from_micros((1_000_000u64 + u64::from(cadence) / 2) / u64::from(cadence));
    vodka.max(least)
}

/// [`floor`] with the switch and the display as they are.
pub(crate) fn interval(vodka: Duration, configured: Option<u32>) -> Duration {
    match mode() {
        Mode::Off => vodka,
        mode => floor(vodka, configured, mode, host_refresh()),
    }
}

/// Whether the title is given the 120 Hz mode beside the 60 Hz one.
pub(crate) fn report_120() -> bool {
    match mode() {
        Mode::Off => false,
        mode => announces(mode, host_refresh()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, announces, floor, most_fps, parse};
    use std::time::Duration;

    const US: fn(u64) -> Duration = Duration::from_micros;

    #[test]
    fn off_values_leave_vodka_as_it_is() {
        for value in ["", "0", "off", "non", "2", "plus"] {
            assert_eq!(parse(value), Mode::Off, "{value:?}");
        }
        assert!(!announces(Mode::Off, Some(400)));
        assert_eq!(most_fps(Mode::Off, Some(400)), None);
        // Off: the clock is VODKA's whatever is configured.
        for asked in [8_333, 16_667, 25_000, 33_333, 50_000] {
            assert_eq!(floor(US(asked), Some(120), Mode::Off, Some(400)), US(asked));
            assert_eq!(floor(US(asked), Some(20), Mode::Off, Some(400)), US(asked));
        }
    }

    #[test]
    fn on_reports_120_hz_only_on_a_display_that_runs_it() {
        assert_eq!(parse("1"), Mode::On);
        assert_eq!(parse(" ON "), Mode::On);
        assert_eq!(parse("annonce"), Mode::Announce);
        assert!(announces(Mode::On, Some(400)));
        assert!(announces(Mode::On, Some(120)));
        assert!(announces(Mode::Announce, Some(144)));
        assert!(!announces(Mode::On, Some(60)));
        assert!(!announces(Mode::On, Some(100)));
        assert!(!announces(Mode::On, None));
    }

    #[test]
    fn the_clock_is_never_faster_than_the_titles_cadence() {
        let on = |asked: u64, fps: Option<u32>| floor(US(asked), fps, Mode::On, Some(400));
        // The 120 Hz table's asks (study, lock 2) and the cadence they come from.
        assert_eq!(on(8_333, Some(120)), US(8_333)); // 120: as asked
        assert_eq!(on(16_667, Some(60)), US(16_667)); // 60: as asked
        assert_eq!(on(25_000, Some(40)), US(25_000)); // 40: as asked
        assert_eq!(on(33_333, Some(30)), US(33_333)); // 30: as asked
        assert_eq!(on(33_333, Some(20)), US(50_000)); // 20: the table says 30, the timers step 1/20
        assert_eq!(on(8_333, Some(90)), US(11_111)); // 90: the table says 120, the timers step 1/90
        assert_eq!(on(8_333, Some(144)), US(8_333)); // 144: the table stops at 120
        assert_eq!(on(8_333, None), US(16_667)); // no cadence set: 60
        // A 60 Hz table (no 120 Hz mode reported) keeps 60.
        assert_eq!(on(16_667, Some(120)), US(16_667));
    }

    #[test]
    fn announce_alone_never_goes_beyond_60_and_the_display_bounds_on() {
        let ann = |asked: u64, fps: Option<u32>| floor(US(asked), fps, Mode::Announce, Some(400));
        assert_eq!(ann(8_333, Some(120)), US(16_667));
        assert_eq!(ann(16_667, Some(60)), US(16_667));
        assert_eq!(ann(33_333, Some(20)), US(50_000));
        assert_eq!(most_fps(Mode::Announce, Some(400)), Some(60));
        // On, bounded by the display: a 100 Hz display holds 100 at most.
        assert_eq!(floor(US(8_333), Some(120), Mode::On, Some(100)), US(10_000));
        assert_eq!(most_fps(Mode::On, Some(400)), Some(400));
        assert_eq!(most_fps(Mode::On, None), Some(60));
        assert_eq!(most_fps(Mode::On, Some(50)), Some(60));
    }
}
