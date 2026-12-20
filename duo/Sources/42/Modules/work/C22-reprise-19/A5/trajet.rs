// SPDX-License-Identifier: GPL-3.0-or-later
// Local module extension for C22 V2 monde.rs. No network, asset, or game ID.
use super::{Decision, Host, Mission};
use crate::acteurs::Roster;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Vehicle {
    session: u64,
    epoch: u64,
    object: u32,
    generation: u32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Snapshot {
    id: Vehicle,
    revision: u64,
    seats: [Option<u8>; 2],
    distance_mm: u32,
    stopped: bool,
    gate: bool,
}
#[derive(Clone, Copy, Debug)]
enum Intent {
    Board(u8),
    Exit,
    OpenGate,
}
struct Trip {
    host: Host,
    state: Snapshot,
    heard: [u64; 2],
}
impl Trip {
    fn new(id: Vehicle) -> Self {
        let mut host = Host::new();
        host.story = Mission::new(0, 0b11);
        assert_eq!(id.epoch, host.story.epoch());
        assert!(id.session != 0 && id.object != 0 && id.generation != 0);
        Self {
            host,
            heard: [0; 2],
            state: Snapshot {
                id,
                revision: 0,
                seats: [None; 2],
                distance_mm: 0,
                stopped: true,
                gate: false,
            },
        }
    }
    fn ready(&self, id: Vehicle) -> bool {
        id == self.state.id
            && id.epoch == self.host.story.epoch()
            && self.host.story.live()
            && self.host.world.regrouped
            && self.state.revision < u64::MAX
    }
    fn snapshot(&self) -> Option<Snapshot> {
        self.ready(self.state.id).then_some(self.state)
    }
    // Per-admission ordered intents. The actor is bound locally, not selected
    // by the message. An adjudicated conflict cannot succeed on a later replay.
    fn ask(&mut self, peer: u8, id: Vehicle, seq: u64, intent: Intent) -> bool {
        if !self.ready(id) {
            return false;
        }
        let Some(last) = self.heard.get_mut(usize::from(peer)) else {
            return false;
        };
        if last.checked_add(1) != Some(seq) {
            return false;
        }
        *last = seq;
        if !self.state.stopped {
            return false;
        }
        let event = match intent {
            Intent::Board(seat) if seat < 2 => Decision::Board { who: peer, seat },
            Intent::Exit => Decision::Leave { who: peer },
            Intent::OpenGate
                if self.state.seats[1] == Some(peer)
                    && self.state.distance_mm == 10_000
                    && !self.state.gate =>
            {
                self.state.gate = true;
                self.state.revision += 1;
                return true;
            }
            _ => return false,
        };
        let Some(next) = self.host.world.seq.checked_add(1) else {
            return false;
        };
        // The V2 simulation authorizes only the host. This fixture uses
        // synthetic host ticks and a separate sequence for confirmed seat changes.
        if !self
            .host
            .apply(0, id.epoch, next, self.state.revision + 1, event)
        {
            return false;
        }
        self.state
            .seats
            .copy_from_slice(&self.host.world.seats[..2]);
        self.state.revision += 1;
        true
    }
    // Only the host simulation provides movement. Passengers cannot move the vehicle.
    fn step(&mut self, authority: u8, id: Vehicle, rev: u64, mm: u32, stopped: bool) -> bool {
        if authority != 0
            || !self.ready(id)
            || self.state.seats[0].is_none()
            || self.state.revision + 1 != rev
            || mm < self.state.distance_mm
            || mm > 20_000
            || (mm > 10_000 && !self.state.gate)
        {
            return false;
        }
        self.state.distance_mm = mm;
        self.state.stopped = stopped;
        self.state.revision = rev;
        true
    }
}
struct View {
    id: Vehicle,
    closed: bool,
    roster: Roster,
    seen: Option<Snapshot>,
}
impl View {
    fn new(local: u8, id: Vehicle) -> Self {
        assert!(local < 2);
        let mut roster = Roster::new(local);
        assert!(roster.join(1 - local));
        Self {
            id,
            closed: false,
            roster,
            seen: None,
        }
    }
    // Called locally after a terminal disconnect or transition. Never unseal
    // a stale view: re-admit and bind a new session or generation instead.
    fn close(&mut self) {
        self.closed = true;
        self.seen = None;
    }
    // A snapshot is state, never an instruction to re-run the shared interaction.
    fn receive(&mut self, authority: u8, state: Snapshot) -> bool {
        if self.closed
            || authority != 0
            || state.id != self.id
            || state.distance_mm > 20_000
            || (!state.gate && state.distance_mm > 10_000)
            || (state.gate && state.distance_mm < 10_000)
            || (!state.stopped && state.seats[0].is_none())
            || state
                .seats
                .iter()
                .flatten()
                .any(|&who| self.roster.actor(who).is_none())
            || (state.seats[0].is_some() && state.seats[0] == state.seats[1])
            || self.seen.is_some_and(|s| {
                s.revision >= state.revision
                    || s.distance_mm > state.distance_mm
                    || (s.gate && !state.gate)
            })
        {
            return false;
        }
        self.seen = Some(state);
        true
    }
    fn roles(&self) -> Option<[Option<u8>; 2]> {
        Some(
            self.seen?
                .seats
                .map(|id| id.and_then(|n| self.roster.actor(n))),
        )
    }
    fn diverged(&self, reference: Snapshot) -> bool {
        self.seen != Some(reference)
    }
}

#[cfg(test)]
mod tests {
    use super::{Intent::*, *};
    use crate::mission::Action;
    const ID: Vehicle = Vehicle {
        session: 11,
        epoch: 1,
        object: 4,
        generation: 2,
    };
    #[test]
    fn a5_two_views_trip_gate_once_and_exit() {
        for driver in 0..=1 {
            let passenger = 1 - driver;
            let mut t = Trip::new(ID);
            let (mut h, mut g) = (View::new(0, ID), View::new(1, ID));
            assert!(t.ask(driver, ID, 1, Board(0)));
            assert!(!t.ask(passenger, ID, 1, Board(0)));
            assert!(t.ask(passenger, ID, 2, Board(1)));
            let start = t.snapshot().unwrap();
            assert!(h.receive(0, start) && g.receive(0, start));
            assert_eq!(h.roles(), Some([Some(driver), Some(passenger)]));
            assert_eq!(g.roles(), Some([Some(passenger), Some(driver)]));
            assert!(!t.step(1, ID, 3, 5000, false));
            assert!(t.step(0, ID, 3, 5000, false));
            assert!(!t.ask(passenger, ID, 3, Exit));
            assert!(t.step(0, ID, 4, 10000, true));
            assert!(!t.step(0, ID, 5, 20000, true));
            assert!(!t.ask(driver, ID, 2, OpenGate));
            assert!(t.ask(passenger, ID, 4, OpenGate));
            let gate = t.snapshot().unwrap();
            assert!(!t.ask(passenger, ID, 4, OpenGate));
            assert!(!t.ask(passenger, ID, 5, OpenGate));
            assert_eq!(t.snapshot(), Some(gate));
            assert!(h.receive(0, gate));
            assert!(g.diverged(gate)); // omitted two movement records and the gate
            assert!(!g.receive(1, gate));
            assert!(g.receive(0, gate));
            assert!(!g.receive(0, gate) && !g.receive(0, start));
            assert_eq!(h.seen, g.seen);
            assert!(t.step(0, ID, 6, 15000, false));
            let moving = t.snapshot().unwrap();
            assert!(h.receive(0, moving) && g.receive(0, moving));
            assert_eq!(h.seen, g.seen);
            assert!(t.step(0, ID, 7, 20000, true));
            assert!(t.ask(driver, ID, 3, Exit));
            assert!(t.ask(passenger, ID, 6, Exit));
            assert!(!t.ask(passenger, ID, 1, Board(0))); // stale conflict, seat now free
            let end = t.snapshot().unwrap();
            assert!(h.receive(0, end) && g.receive(0, end));
            assert_eq!(h.seen, g.seen);
            assert_eq!(end.seats, [None, None]);
            assert_eq!((end.revision, end.distance_mm, end.gate), (9, 20_000, true));
            assert_eq!(t.host.story.progress(), 0);
        }
    }
    #[test]
    fn a5_invalidate_views_while_old_frames_are_in_flight() {
        let mut t = Trip::new(ID);
        let mut v = View::new(1, ID);
        assert!(t.ask(0, ID, 1, Board(0)));
        assert!(v.receive(0, t.snapshot().unwrap()));
        assert!(t.ask(1, ID, 1, Board(1)));
        let delayed = t.snapshot().unwrap();
        v.close();
        assert!(v.roles().is_none());
        assert!(!v.receive(0, delayed));
        let new_id = Vehicle {
            generation: ID.generation + 1,
            ..ID
        };
        let mut replacement = View::new(1, new_id);
        assert!(!replacement.receive(0, delayed));
        assert!(replacement.receive(0, Trip::new(new_id).snapshot().unwrap()));
        assert_eq!(replacement.roles(), Some([None, None]));
    }
    #[test]
    fn a5_invalid_identity_gaps_and_checkpoint() {
        let mut t = Trip::new(ID);
        let mut v = View::new(1, ID);
        for id in [
            Vehicle { session: 22, ..ID },
            Vehicle { epoch: 3, ..ID },
            Vehicle { object: 5, ..ID },
            Vehicle {
                generation: 3,
                ..ID
            },
        ] {
            assert!(!t.ask(1, id, 1, Board(0)));
            assert!(!v.receive(0, Snapshot { id, ..t.state }));
        }
        assert!(!t.ask(2, ID, 1, Board(0)) && !t.ask(1, ID, 2, Board(0)));
        assert!(!v.receive(
            0,
            Snapshot {
                seats: [Some(0), Some(0)],
                ..t.state
            }
        ));
        assert!(t.ask(1, ID, 1, Board(0)));
        assert!(t.host.story(0, 1, 1, Action::BeginTransition));
        assert!(!t.ask(1, ID, 2, Exit));
        assert!(t.snapshot().is_none());
    }
    #[test]
    fn a5_disconnect_fences_both_sides() {
        for who in 0..=1 {
            let mut t = Trip::new(ID);
            assert!(t.ask(0, ID, 1, Board(0)) && t.ask(1, ID, 1, Board(1)));
            t.host.lost(who);
            assert!(t.snapshot().is_none());
            assert_eq!(t.host.world.seats, [None; 4]);
            assert!(!t.step(0, ID, 3, 1000, false) && !t.ask(1, ID, 2, Exit));
        }
    }
}
