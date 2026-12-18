//! HNH build, memory team (13 Dec 2026): `LARP_HNH_RAM_FROIDE`, off by
//! default (without it this build does what VODKA 0.7.1 does).
//!
//! **Why.** The start-up's pipeline build leaves the process holding pages
//! it does not touch again: the driver's memory for pipelines made only for
//! their blob, heap blocks freed but still committed, the pages of the DXIL
//! shed after the warm-up. Windows takes such pages back only when RAM runs
//! short, while the game runs. In one play of 13 Dec 2026 (memory log of
//! `jouer.ps1`) the working set went from 13.6 to 9.2 GB in about three
//! minutes while 0.3 to 2.5 GB of RAM were available, and stayed near 9.6 GB
//! for the next hour with the private bytes unchanged: those 4 GB were
//! cold, and RAM had stayed short for an hour because of them.
//!
//! **What.** With the switch on, once the title's render phases are built
//! (`crate::pipeline::make::wait_until_all_made`: the title on its loading
//! screen, every queued pipeline made, the DXIL shed), the process's working
//! set is emptied once (`K32EmptyWorkingSet`), on a thread of its own. Pages
//! in use come back by soft faults within seconds: they wait on Windows'
//! standby or modified list, nothing is lost. The others stay out, and count
//! as available RAM once Windows has written them to the page file. Nothing
//! is freed, decommitted or written by this: no byte of the process changes,
//! so neither the picture nor the game's behaviour can.
//!
//! **The line.** `hnh cold ram` gives the working set, the private bytes and
//! the RAM available before, right after, and 30 s, 2 min and 10 min later:
//! what stayed out is the gain, read in the play's log.
//!
//! **Values.** Unset, empty, `0`, `off`, `false`, `no`: off. `1`, `on`,
//! `true`, `yes`: on. Anything else warns and is off.

use std::sync::{Once, OnceLock};
use std::time::{Duration, Instant};

/// The switch.
const SWITCH: &str = "LARP_HNH_RAM_FROIDE";

/// When the working set is read again after the trim, from the trim.
const LOOKS_AFTER: [Duration; 3] = [Duration::from_secs(30), Duration::from_secs(120), Duration::from_secs(600)];

/// Whether the switch's value turns the trim on; `None` for a value that is
/// neither an on word nor an off word.
fn parse(raw: Option<&str>) -> Option<bool> {
    let Some(raw) = raw else { return Some(false) };
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" | "false" | "no" => Some(false),
        "1" | "on" | "true" | "yes" => Some(true),
        _ => None,
    }
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let raw = std::env::var(SWITCH).ok();
        match parse(raw.as_deref()) {
            Some(on) => on,
            None => {
                tracing::warn!(value = raw.as_deref().unwrap_or(""), "{SWITCH}: expected 1, on, true, yes, 0, off, false or no; off");
                false
            }
        }
    })
}

/// What the process holds, in bytes: its working set, its private bytes,
/// and the RAM available on the host.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Held {
    pub(crate) working_set: u64,
    pub(crate) private: u64,
    pub(crate) available: u64,
}

pub(crate) fn held() -> Held {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: plain data the call fills in.
    let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: our own process and a structure of the size given; the EX form
    // begins with the plain one.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) } != 0;
    Held {
        working_set: if ok { c.WorkingSetSize as u64 } else { 0 },
        private: if ok { c.PrivateUsage as u64 } else { 0 },
        available: crate::host::available_physical_ram().unwrap_or(0),
    }
}

/// Empties this process's working set: every page it can goes to Windows'
/// standby or modified list, its content kept. Returns what the process held
/// before and after, and how long the call took; `Err` with the system's
/// error if Windows refused.
pub(crate) fn trim() -> Result<(Held, Held, Duration), std::io::Error> {
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let before = held();
    let started = Instant::now();
    // SAFETY: our own process; the call only takes pages out of its working
    // set, it frees and changes nothing.
    let done = unsafe { K32EmptyWorkingSet(GetCurrentProcess()) } != 0;
    let took = started.elapsed();
    if !done {
        return Err(std::io::Error::last_os_error());
    }
    Ok((before, held(), took))
}

fn mb(bytes: u64) -> u64 {
    bytes >> 20
}

/// Called once the title's render phases are built
/// (`crate::pipeline::make::wait_until_all_made`), on the title's thread:
/// with the switch on, the first call starts the trim on a thread of its
/// own and returns at once.
pub(crate) fn after_pipelines() {
    static STARTED: Once = Once::new();
    if !on() {
        return;
    }
    STARTED.call_once(|| {
        let spawned = std::thread::Builder::new().name("hnh-cold-ram".into()).spawn(|| match trim() {
            Ok((before, after, took)) => {
                tracing::info!(
                    before_ws_mb = mb(before.working_set),
                    after_ws_mb = mb(after.working_set),
                    private_mb = mb(after.private),
                    before_available_mb = mb(before.available),
                    after_available_mb = mb(after.available),
                    ms = took.as_millis() as u64,
                    "hnh cold ram: working set given back to Windows once the pipelines were built ({SWITCH}=1)"
                );
                let start = Instant::now();
                for at in LOOKS_AFTER {
                    std::thread::sleep(at.saturating_sub(start.elapsed()));
                    let now = held();
                    tracing::info!(
                        after_s = at.as_secs(),
                        ws_mb = mb(now.working_set),
                        back_mb = mb(now.working_set.saturating_sub(after.working_set)),
                        still_out_mb = mb(before.working_set.saturating_sub(now.working_set)),
                        private_mb = mb(now.private),
                        available_mb = mb(now.available),
                        "hnh cold ram: working set since the trim"
                    );
                }
            }
            Err(error) => tracing::warn!(%error, "hnh cold ram: Windows refused to empty the working set; nothing done"),
        });
        if let Err(error) = spawned {
            tracing::warn!(%error, "hnh cold ram: no thread for the trim; nothing done");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hnh_ram_froide_words() {
        assert_eq!(parse(None), Some(false));
        for off in ["", " ", "0", "off", "OFF", "false", "no"] {
            assert_eq!(parse(Some(off)), Some(false), "{off:?}");
        }
        for on in ["1", " 1 ", "on", "On", "true", "yes"] {
            assert_eq!(parse(Some(on)), Some(true), "{on:?}");
        }
        for other in ["2", "maybe", "oui"] {
            assert_eq!(parse(Some(other)), None, "{other:?}");
        }
    }

    /// The real call on the test's own process: touched pages leave the
    /// working set, and their bytes are all there when read again.
    #[test]
    fn hnh_ram_froide_trim_keeps_every_byte() {
        const LEN: usize = 64 << 20;
        let mut block: Vec<u8> = (0..LEN).map(|i| (i % 251) as u8).collect();
        block[LEN - 1] = 7;
        let touched = held();
        assert!(touched.working_set >= LEN as u64, "the block is in the working set: {touched:?}");
        let (before, after, _) = trim().expect("Windows empties our own working set");
        assert!(before.working_set >= LEN as u64);
        assert!(
            after.working_set + (LEN as u64) / 2 <= before.working_set,
            "at least half the block left the working set: before {before:?}, after {after:?}"
        );
        assert!(block[..LEN - 1].iter().enumerate().all(|(i, &b)| b == (i % 251) as u8));
        assert_eq!(block[LEN - 1], 7);
        block[0] = 1;
        assert_eq!(block[0], 1);
    }
}
