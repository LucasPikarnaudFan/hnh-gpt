// SPDX-License-Identifier: GPL-3.0-or-later
//! Local observer, embedded under the real A5 Trip. No network or storage.
use super::{Intent, Trip, Vehicle};
use crate::reprise::{Observation, Point, Ride, Stage};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Channel {
    pub peer: u8,
    pub session: u32,
    pub epoch: u32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Lease {
    channel: Channel,
    generation: u32,
}
struct Active {
    lease: Lease,
    ride: Ride,
    trip: Trip,
    point: Point,
    observed: u64,
}

pub(crate) struct Guard {
    local: u8,
    seen: HashSet<u32>,
    link: Option<Channel>,
    last: u32,
    present: bool,
    generation: u32,
    active: Option<Active>,
    frozen: bool,
}

impl Guard {
    pub(crate) fn new(local: u8) -> Option<Self> {
        (local < 2).then(|| Self {
            local,
            seen: HashSet::new(),
            link: None,
            last: 0,
            present: false,
            generation: 0,
            active: None,
            frozen: false,
        })
    }
    pub(crate) fn open(&mut self, c: Channel) -> bool {
        if self.link.is_some()
            || c.peer != 1 - self.local
            || c.session == 0
            || c.epoch == 0
            || self.seen.len() >= 4096
            || !self.seen.insert(c.session)
        {
            return false;
        }
        self.link = Some(c);
        self.last = 0;
        self.frozen = false;
        self.present = false;
        true
    }
    fn retire(&mut self, c: Channel) {
        self.present = false;
        if let Some(mut old) = self.active.take() {
            old.trip.host.lost(c.peer);
            old.ride.disconnect(c.peer);
            debug_assert_eq!(old.trip.host.world.seats, [None; 4]);
            debug_assert_eq!(old.ride.stage(), Stage::Closed);
        }
    }
    pub(crate) fn presence(&mut self, c: Channel, seq: u32, visible: bool) -> bool {
        if self.link != Some(c) || seq <= self.last {
            return false;
        }
        self.last = seq;
        if visible {
            self.present = true;
        } else {
            self.retire(c);
        }
        true
    }
    pub(crate) fn absent(&mut self, c: Channel, last: u32) -> bool {
        if self.link != Some(c) || self.last > last {
            return false;
        }
        self.last = last;
        self.retire(c);
        true
    }
    pub(crate) fn down(&mut self, c: Channel) -> bool {
        if self.link != Some(c) {
            return false;
        }
        self.retire(c);
        self.link = None;
        true
    }
    pub(crate) fn status(&self) -> &'static str {
        if self.link.is_none() {
            "down"
        } else if self.frozen {
            "unresolved"
        } else if !self.present {
            "absent"
        } else {
            "foot"
        }
    }
    // A movement observation never commits a choice, an object or an objective.
    // Persistent progress remains in the host's own game outside this API.
    pub(crate) fn saves(&self) -> bool {
        false
    }
    pub(crate) fn progress(&self) -> u32 {
        self.active.as_ref().map_or(0, |x| x.ride.progress())
    }
    pub(crate) fn seats(&self) -> [Option<u8>; 2] {
        self.active
            .as_ref()
            .and_then(|a| a.trip.snapshot())
            .map_or([None; 2], |s| s.seats)
    }
    // Neither the socket, nor the local event bridge below, can invoke these
    // operations. Caller must independently match point and vehicle on P1.
    fn local_match(&mut self, c: Channel, host: Point, guest: Point, object: u32) -> Option<Lease> {
        if self.local != 0
            || self.link != Some(c)
            || !self.present
            || self.frozen
            || self.active.is_some()
            || host.story == 0
            || object == 0
        {
            return None;
        }
        if host != guest {
            self.frozen = true;
            return None;
        }
        self.generation = self.generation.checked_add(1)?;
        let lease = Lease {
            channel: c,
            generation: self.generation,
        };
        // A5's internal mission starts at epoch 1. Its identity is also
        // bound to both TLS context fields and this local lease generation.
        let id = Vehicle {
            session: (u64::from(c.session) << 32) | u64::from(c.epoch),
            epoch: 1,
            object,
            generation: lease.generation,
        };
        self.active = Some(Active {
            lease,
            ride: Ride::new(host),
            trip: Trip::new(id),
            point: host,
            observed: 0,
        });
        Some(lease)
    }
    fn active(&mut self, l: Lease) -> Option<&mut Active> {
        if self.local != 0 || self.link != Some(l.channel) || !self.present || self.frozen {
            return None;
        }
        self.active.as_mut().filter(|a| a.lease == l)
    }
    fn local_seat(&mut self, l: Lease, occupant: u8, seq: u64, seat: Option<u8>) -> bool {
        let Some(a) = self.active(l) else {
            return false;
        };
        let action = seat.map_or(Intent::Exit, Intent::Board);
        if !a.trip.ask(occupant, a.trip.state.id, seq, action) {
            return false;
        }
        // A departure followed by re-boarding between two observations cannot
        // stand in for uninterrupted travel. Keep the sequence watermark.
        if matches!(a.ride.stage(), Stage::Riding(_)) {
            a.ride = Ride::new(a.point);
        }
        true
    }
    fn observe(&mut self, l: Lease, seq: u64, point: Point, arrival: bool) -> bool {
        let Some(a) = self.active(l) else {
            return false;
        };
        if seq <= a.observed {
            return false;
        }
        a.observed = seq;
        if a.point != point {
            self.frozen = true;
            self.retire(l.channel);
            return false;
        }
        let [driver, passenger] = a.trip.state.seats;
        let observation = Observation {
            point,
            vehicle: u64::from(a.trip.state.id.object),
            driver: driver.unwrap_or(255),
            passenger: passenger.unwrap_or(255),
            at_destination: arrival,
        };
        a.ride.observe(a.ride.epoch(), seq, observation)
    }
    fn failed(&mut self, l: Lease, seq: u64) -> bool {
        let Some(a) = self.active(l) else {
            return false;
        };
        if seq <= a.observed || a.ride.failed(a.ride.epoch(), seq).is_none() {
            return false;
        }
        self.frozen = true;
        self.retire(l.channel);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const C: Channel = Channel {
        peer: 1,
        session: 101,
        epoch: 3409558501,
    };
    const NEW: Channel = Channel {
        peer: 1,
        session: 102,
        epoch: 440,
    };
    const START: Point = Point {
        story: 3,
        checkpoint: 4,
    };
    const NEXT: Point = Point {
        story: 3,
        checkpoint: 5,
    };
    fn pair() -> (Guard, Lease) {
        let mut g = Guard::new(0).unwrap();
        assert!(g.open(C));
        assert!(g.local_match(C, START, START, 7).is_none());
        assert!(g.presence(C, 1, true));
        let l = g.local_match(C, START, START, 7).unwrap();
        (g, l)
    }
    #[test]
    fn duo_seat_conflict_then_absence_invalidates_every_old_seat() {
        let (mut g, l) = pair();
        assert!(g.local_seat(l, 1, 1, Some(0)));
        assert!(!g.local_seat(l, 0, 1, Some(0)));
        assert!(g.local_seat(l, 0, 2, Some(1)));
        assert_eq!(g.seats(), [Some(1), Some(0)]);
        assert!(g.absent(C, 1));
        assert_eq!(g.seats(), [None; 2]);
        assert!(!g.presence(C, 1, true));
        assert!(g.presence(C, 2, true));
        assert!(!g.absent(C, 1));
        let fresh = g.local_match(C, START, START, 7).unwrap();
        assert_ne!(l, fresh);
        assert!(!g.local_seat(l, 1, 1, Some(0)));
        assert!(g.local_seat(fresh, 1, 1, Some(0)));
        assert!(g.presence(C, 3, false));
        assert_eq!(g.seats(), [None; 2]);
    }
    #[test]
    fn duo_disconnect_rejoin_cannot_replay_or_transfer_authority() {
        let (mut g, l) = pair();
        assert!(g.local_seat(l, 0, 1, Some(0)));
        assert!(!g.open(NEW));
        assert!(!g.down(NEW));
        assert!(g.down(C));
        assert!(!g.open(C));
        assert!(g.open(NEW));
        assert_eq!(g.status(), "absent");
        assert!(!g.presence(C, 999, true));
        assert!(g.presence(NEW, 1, true));
        assert!(!g.down(C));
        let fresh = g.local_match(NEW, START, START, 7).unwrap();
        assert!(!g.local_seat(l, 1, 1, Some(0)));
        assert!(g.local_seat(fresh, 1, 1, Some(0)));
        let mut p2 = Guard::new(1).unwrap();
        assert!(!p2.open(C));
        let remote = Channel { peer: 0, ..C };
        assert!(p2.open(remote));
        assert!(p2.presence(remote, 1, true));
        assert!(p2.local_match(remote, START, START, 7).is_none());
        assert!(!p2.local_seat(fresh, 0, 1, Some(0)));
        assert!(p2.down(remote));
        assert!(!p2.saves() && !g.saves());
    }
    #[test]
    fn duo_arrival_is_not_progress_and_failure_freezes_both_seats() {
        let (mut g, l) = pair();
        assert!(g.local_seat(l, 1, 1, Some(0)));
        assert!(g.local_seat(l, 0, 1, Some(1)));
        assert!(g.observe(l, 1, START, false));
        assert!(g.observe(l, 2, START, true));
        assert_eq!(
            g.active(l).unwrap().ride.stage(),
            Stage::AwaitingStoryEvidence
        );
        assert!(!g.saves());
        assert_eq!(g.progress(), 0);
        assert!(g.failed(l, 3));
        assert_eq!(g.status(), "unresolved");
        assert_eq!(g.seats(), [None; 2]);
        assert!(g.presence(C, 2, true));
        assert!(g.local_match(C, START, START, 7).is_none());
        assert!(g.down(C));
        assert!(g.open(NEW));
        assert!(g.presence(NEW, 1, true));
        assert!(g.local_match(NEW, NEXT, NEXT, 7).is_some());
        assert_eq!(g.progress(), 0);
        assert!(!g.saves());
    }
    #[test]
    fn duo_boarding_again_requires_fresh_observations() {
        let (mut g, l) = pair();
        assert!(g.local_seat(l, 1, 1, Some(0)));
        assert!(g.local_seat(l, 0, 1, Some(1)));
        assert!(g.observe(l, 10, START, false));
        assert!(g.local_seat(l, 1, 2, None));
        assert!(g.local_seat(l, 1, 3, Some(0)));
        assert!(!g.observe(l, 9, NEXT, true));
        assert!(!g.failed(l, 10));
        assert!(!g.observe(l, 11, START, true));
        assert!(g.observe(l, 12, START, false));
        assert!(g.observe(l, 13, START, true));
        assert_eq!(
            g.active(l).unwrap().ride.stage(),
            Stage::AwaitingStoryEvidence
        );
        assert_eq!(g.progress(), 0);
        assert!(!g.saves());
    }
    #[test]
    fn duo_mismatched_checkpoint_and_guest_goals_fail_closed() {
        let (mut g, l) = pair();
        assert!(!g.observe(l, 1, NEXT, true));
        assert_eq!(g.status(), "unresolved");
        assert!(g.down(C));
        assert!(g.open(NEW));
        assert!(g.presence(NEW, 1, true));
        assert!(g.local_match(NEW, NEXT, START, 7).is_none());
        assert_eq!(g.status(), "unresolved");
        assert!(!g.saves());
        assert_eq!(g.progress(), 0);
        let mut host = crate::mission::Mission::new(0, 3);
        for action in [
            crate::mission::Action::Advance(1),
            crate::mission::Action::Object {
                id: 1,
                present: true,
            },
        ] {
            assert_eq!(
                host.apply(1, 1, 1, action),
                Err(crate::mission::Rejection::HostOnly)
            );
        }
        assert_eq!(host.progress(), 0);
        assert_eq!(host.object(1), Some(false));
    }
}
