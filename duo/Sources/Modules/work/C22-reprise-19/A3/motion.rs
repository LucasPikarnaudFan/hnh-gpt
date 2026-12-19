// SPDX-License-Identifier: GPL-3.0-or-later
//! Remote on-foot poses. One owner on the simulation thread. Rendering is read-only.
use crate::{
    acteurs::{Intent, Roster, Ticket},
    trajectoire::Trail,
    wire,
};
use std::{
    collections::VecDeque,
    f32::consts::{PI, TAU},
};

const DELAY: u64 = 100_000;
const MAX_AGE: u64 = 250_000;

#[derive(Debug, Copy, Clone, PartialEq)]
pub(crate) struct Pose {
    pub actor: u8,
    pub pos: [f32; 3],
    pub heading: f32,
    pub speed: f32,
    pub gait: u8,
}

#[derive(Default)]
struct Track {
    anchor: Option<(u32, u64)>,
    last: Option<(u64, u64)>,
    path: Trail,
    poses: VecDeque<(u64, wire::State)>,
}

/// Keep this token with the actual admitted channel, never with a packet's claimed identity.
pub(crate) struct Permit {
    slot: u8,
    ticket: Ticket,
}

pub(crate) struct Partners {
    roster: Roster,
    epoch: u64,
    tracks: [Track; 4],
}

impl Partners {
    /// Replace the entire instance on a committed transition. All permits become obsolete.
    pub(crate) fn new(local: u8, epoch: u64) -> Self {
        Self {
            roster: Roster::new(local),
            epoch,
            tracks: std::array::from_fn(|_| Track::default()),
        }
    }

    pub(crate) fn join(&mut self, slot: u8) -> Option<Permit> {
        if self.epoch == 0 || !self.roster.join(slot) {
            return None;
        }
        Some(Permit {
            slot,
            ticket: self.roster.ticket(slot)?,
        })
    }

    pub(crate) fn leave(&mut self, slot: u8) {
        self.roster.leave(slot);
        if let Some(t) = self.tracks.get_mut(slot as usize) {
            *t = Track::default();
        }
    }

    /// Authenticated channel and matching session are prerequisites. Do not mix clock domains.
    pub(crate) fn push(
        &mut self,
        p: &Permit,
        epoch: u64,
        s: wire::State,
        received_us: u64,
    ) -> bool {
        if epoch != self.epoch || !wire::state_holds(&s) {
            return false;
        }
        let track = &mut self.tracks[p.slot as usize];
        let (origin, local) = track.anchor.unwrap_or((s.t_ms, received_us));
        let Some(t) = s
            .t_ms
            .checked_sub(origin)
            .and_then(|d| local.checked_add(u64::from(d) * 1_000))
        else {
            return false;
        };
        if received_us.saturating_sub(t) > MAX_AGE
            || t.saturating_sub(received_us) > DELAY
            || track
                .last
                .is_some_and(|(prev, rx)| t <= prev || received_us < rx)
            || self
                .roster
                .route_remote(&p.ticket, s.seq.into(), Intent::Actor)
                .is_none()
        {
            return false;
        }
        track.anchor = Some((origin, local));
        track.last = Some((t, received_us));
        if s.flags != (wire::PLAY | wire::FOOT) {
            track.path.clear();
            track.poses.clear();
            return true;
        }
        if !track.path.push(t, s.pos) {
            return false;
        }
        while track.poses.len() >= 2048
            || track
                .poses
                .front()
                .is_some_and(|(old, _)| t - old > 4_000_000)
        {
            track.poses.pop_front();
        }
        track.poses.push_back((t, s));
        true
    }

    pub(crate) fn sample(&self, slot: u8, now_us: u64) -> Option<Pose> {
        let actor = self.roster.actor(slot)?;
        if actor == 0 {
            return None;
        }
        let track = &self.tracks[slot as usize];
        let target = now_us.checked_sub(DELAY)?;
        let pos = track.path.sample(target)?;
        let after = track.poses.partition_point(|(t, _)| *t <= target);
        let &(t, a) = track.poses.get(after.checked_sub(1)?)?;
        let mut pose = Pose {
            actor,
            pos,
            heading: a.heading,
            speed: a.speed,
            gait: a.gait,
        };
        if target == t {
            return Some(pose);
        }
        if let Some(&(end, b)) = track.poses.get(after) {
            let d2: f64 = (0..3)
                .map(|k| (f64::from(b.pos[k]) - f64::from(a.pos[k])).powi(2))
                .sum();
            // Same discontinuity rule as Trail. Do not rotate or animate across a jump.
            if end - t <= MAX_AGE && d2 <= 64.0 {
                let f = (target - t) as f32 / (end - t) as f32;
                let arc = (b.heading - a.heading + PI).rem_euclid(TAU) - PI;
                pose.heading = (a.heading + arc * f + PI).rem_euclid(TAU) - PI;
                pose.speed = a.speed + (b.speed - a.speed) * f;
                return Some(pose);
            }
        }
        pose.speed = 0.0;
        pose.gait = 0;
        Some(pose)
    }
}
