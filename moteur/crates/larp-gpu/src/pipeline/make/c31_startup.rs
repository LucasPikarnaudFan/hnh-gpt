//! PC startup. Overlap the two independent disk reads, without changing
//! pipeline keys, acceptance, retention, priority or ordering.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Serial,
    Joined,
    Fallback,
}

pub(super) fn allowed(
    request: Option<&str>,
    drawn_only: bool,
    logical: usize,
    headroom: Option<(u64, u64)>,
    diagnostics: bool,
) -> bool {
    request == Some("1")
        && !drawn_only
        && logical >= 8
        && !diagnostics
        && headroom.is_some_and(|(ram, commit)| ram.min(commit) >= 8u64 << 30)
}

// The title records may be !Send. Only the result of reading the container
// file can cross the thread boundary. Never queue work from the helper.
// A concurrent append invalidates this preload. Drop it before replaying.
pub(super) fn read<L, T: Send, S: Eq>(
    active: bool,
    stamp: impl Fn() -> Option<S>,
    list: impl FnOnce() -> L,
    containers: impl Fn() -> T + Sync,
) -> (L, Option<T>, Mode) {
    if !active {
        return (list(), None, Mode::Serial);
    }
    let Some(before) = stamp() else {
        return (list(), None, Mode::Fallback);
    };
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("hnh-read-containers".into())
            .spawn_scoped(scope, &containers);
        let records = list();
        let data = worker.ok().and_then(|job| job.join().ok());
        if data.is_some() && stamp() == Some(before) {
            (records, data, Mode::Joined)
        } else {
            (records, None, Mode::Fallback)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc, sync::Barrier};
    #[test]
    fn c31_admission_is_explicit_and_conservative() {
        let floor = 8u64 << 30;
        for on in [None, Some("0"), Some("1"), Some("yes")] {
            for drawn in [false, true] {
                for threads in [7, 8, 16] {
                    for room in [
                        None,
                        Some((floor, floor - 1)),
                        Some((floor - 1, floor)),
                        Some((floor, floor)),
                    ] {
                        for diag in [false, true] {
                            assert_eq!(
                                allowed(on, drawn, threads, room, diag),
                                on == Some("1")
                                    && !drawn
                                    && threads >= 8
                                    && room == Some((floor, floor))
                                    && !diag
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn c31_serial_never_starts_reader() {
        let rc = Rc::new(8);
        let (r, data, mode) = read(
            false,
            || -> Option<u8> { panic!() },
            || rc.clone(),
            || -> u8 { panic!() },
        );
        assert!(Rc::ptr_eq(&r, &rc));
        assert_eq!((data, mode), (None, Mode::Serial));
    }
    #[test]
    fn c31_parallel_independent_readers_meet() {
        let gate = Barrier::new(2);
        let (l, c, m) = read(
            true,
            || Some(2),
            || {
                gate.wait();
                Rc::new(17)
            },
            || {
                gate.wait();
                23
            },
        );
        assert_eq!((*l, c, m), (17, Some(23), Mode::Joined));
    }
    #[test]
    fn c31_append_forces_existing_path() {
        let id = Cell::new(1);
        let (_, cache, mode) = read(true, || Some(id.get()), || id.set(2), || vec![1, 2, 3]);
        assert_eq!((cache, mode), (None, Mode::Fallback));
        let (_, cache, mode) = read(true, || None::<u8>, || (), || -> u8 { panic!() });
        assert_eq!((cache, mode), (None, Mode::Fallback));
    }
}
