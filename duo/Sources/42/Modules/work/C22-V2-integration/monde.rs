//! C22 V2 - abstract coordination of a single shared vehicle, health and
//! regroup. Uses the Mission gate, four logical roles and 4PlayersCoop's
//! automatic recovery delay (probe/story_probe.cpp, kAutoReviveDelayMs).
//! Local tests only. No engine handles, packet-supplied damage or world IDs.
use crate::{
    MAX,
    mission::{Action, Mission},
};

const AUTO_MS: u64 = 5000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Board { who: u8, seat: u8 },
    Leave { who: u8 },
    // Result confirmed independently in the host simulation.
    Damage { who: u8, amount: u8 },
    Recover { who: u8 },
    Regroup,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct World {
    hp: [u8; MAX],
    down: [Option<u64>; MAX],
    seats: [Option<u8>; MAX],
    epoch: u64,
    seq: u64,
    last_ms: u64,
    regrouped: bool,
    recovery_after: u64,
}
struct Host {
    story: Mission,
    world: World,
}
impl Host {
    fn new() -> Self {
        Self {
            story: Mission::new(0, 15),
            world: World {
                hp: [100; MAX],
                down: [None; MAX],
                seats: [None; MAX],
                epoch: 1,
                seq: 0,
                last_ms: 0,
                regrouped: true,
                recovery_after: 0,
            },
        }
    }
    fn story(&mut self, source: u8, epoch: u64, seq: u64, event: Action) -> bool {
        if self.story.apply(source, epoch, seq, event).is_err() {
            return false;
        }
        let w = &mut self.world;
        if self.story.epoch() != w.epoch {
            w.seats.fill(None);
            w.regrouped = false;
            w.epoch = self.story.epoch();
            w.seq = 0;
        }
        true
    }
    fn lost(&mut self, who: u8) {
        self.story.disconnect(who);
        if self.story.closed() {
            self.world.seats.fill(None);
            self.world.regrouped = false
        }
    }
    // Invoked on the authoritative simulation thread. Source and clock must
    // be bound locally. A guest may ask separately, but cannot commit.
    fn apply(&mut self, source: u8, epoch: u64, seq: u64, now: u64, event: Decision) -> bool {
        if source != 0 || !self.story.live() || epoch != self.story.epoch() {
            return false;
        }
        let w = &mut self.world;
        if epoch != w.epoch
            || now < w.last_ms
            || w.seq.checked_add(1) != Some(seq)
            || (!w.regrouped && event != Decision::Regroup)
        {
            return false;
        }
        match event {
            Decision::Board { who, seat } => {
                if w.hp.get(who as usize).copied().unwrap_or(0) == 0 || w.seats.contains(&Some(who))
                {
                    return false;
                }
                let Some(slot) = w.seats.get_mut(seat as usize) else {
                    return false;
                };
                if slot.is_some() {
                    return false;
                }
                *slot = Some(who);
            }
            Decision::Leave { who } => {
                let Some(seat) = w.seats.iter_mut().find(|x| **x == Some(who)) else {
                    return false;
                };
                *seat = None;
            }
            Decision::Damage { who, amount } => {
                let Some(hp) = w.hp.get_mut(who as usize) else {
                    return false;
                };
                if *hp == 0 || amount == 0 {
                    return false;
                }
                *hp = hp.saturating_sub(amount);
                if *hp == 0 {
                    w.down[who as usize] = Some(now);
                    for s in &mut w.seats {
                        if *s == Some(who) {
                            *s = None
                        }
                    }
                }
            }
            Decision::Recover { who } => {
                // The protagonist's own recovery remains owned by the game.
                let Some(Some(since)) = w.down.get(who as usize) else {
                    return false;
                };
                if who == 0
                    || w.hp[0] == 0
                    || now < w.recovery_after
                    || now.saturating_sub(*since) < AUTO_MS
                {
                    return false;
                }
                w.hp[who as usize] = 100;
                w.down[who as usize] = None;
            }
            Decision::Regroup => {
                if w.regrouped || w.hp[0] == 0 {
                    return false;
                }
                let Some(after) = now.checked_add(1000) else {
                    return false;
                };
                w.regrouped = true;
                w.recovery_after = after;
            }
        }
        w.seq = seq;
        w.last_ms = now;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::{Decision::*, *};
    #[test]
    fn c22_seat_conflicts_and_replays() {
        let mut h = Host::new();
        assert!(!h.apply(2, 1, 1, 0, Board { who: 2, seat: 0 }));
        assert!(h.apply(0, 1, 1, 0, Board { who: 2, seat: 0 }));
        let copy = h.world;
        for cmd in [
            Board { who: 1, seat: 0 },
            Board { who: 2, seat: 1 },
            Board { who: 1, seat: 4 },
            Board { who: 4, seat: 2 },
            Leave { who: 3 },
        ] {
            assert!(!h.apply(0, 1, 2, 1, cmd));
            assert_eq!(copy, h.world);
        }
        assert!(h.apply(0, 1, 2, 1, Leave { who: 2 }));
        assert!(!h.apply(0, 1, 2, 2, Board { who: 2, seat: 0 }));
        assert!(h.apply(0, 1, 3, 2, Board { who: 1, seat: 0 }));
    }
    #[test]
    fn c22_host_health_recovery_after_regroup() {
        let mut h = Host::new();
        assert!(h.apply(0, 1, 1, 0, Board { who: 2, seat: 1 }));
        let hit = Damage {
            who: 2,
            amount: 110,
        };
        assert!(!h.apply(2, 1, 2, 1, hit));
        assert!(h.apply(0, 1, 2, 1, hit));
        assert_eq!(h.world.seats, [None; 4]);
        assert!(!h.apply(0, 1, 3, 5000, Recover { who: 2 }));
        assert!(h.story(0, 1, 1, Action::BeginTransition));
        assert!(!h.apply(0, 2, 1, 5100, Regroup));
        for s in 0..4 {
            assert!(h.story(s, 2, 1, Action::Ready));
        }
        assert!(!h.apply(0, 3, 1, 5200, Recover { who: 2 }));
        assert!(h.apply(0, 3, 1, 5200, Regroup));
        assert!(!h.apply(0, 3, 2, 6199, Recover { who: 2 }));
        assert!(h.apply(0, 3, 2, 6200, Recover { who: 2 }));
        assert_eq!(h.world.hp[2], 100);
        assert!(!h.apply(0, 3, 3, 6201, Recover { who: 2 }));
    }
    #[test]
    fn c22_world_disconnect_bars_reentry_and_never_grants_story_items() {
        for who in 0..4 {
            let mut h = Host::new();
            assert!(h.story(
                0,
                1,
                1,
                Action::Object {
                    id: 1,
                    present: true
                }
            ));
            assert!(h.apply(0, 1, 1, 1, Board { who, seat: 0 }));
            h.lost(who);
            assert!(!h.apply(0, 2, 1, 2, Regroup));
            assert_eq!(h.world.seats, [None; 4]);
            assert!(!h.story(0, 2, 1, Action::Advance(1)));
            assert_eq!(h.story.progress(), 0);
            assert_eq!(h.story.object(1), Some(true));
        }
    }
}
