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
    buffer: Buffer42,
    anchor: Option<(u32, u64)>,
    last: Option<(u64, u64)>,
    path: Trail,
    poses: VecDeque<(u64, wire::State)>,
}

// Keep the legacy sampling function deterministic and unchanged for diagnostics.
// Fit the active buffer from timestamped arrivals only. Never extrapolate or
// turn packet gaps into additional lifetime. Slew at most 5% either way.
#[derive(Default)]
struct Buffer42 {
    spacing: u64,
    variation: u64,
    delay: u64,
    step: i64,
    at: u64,
}
impl Buffer42 {
    fn at(&self, now: u64) -> u64 {
        let age = now.saturating_sub(self.at).min(60_000);
        (self.delay as i64 + self.step * age as i64 / 60_000).max(0) as u64
    }
    fn observe(&mut self, old: Option<(u64, u64)>, t: u64, rx: u64) {
        if let Some((prev, arrived)) =
            old.filter(|&(p, r)| self.delay != 0 && t - p <= MAX_AGE && rx - r <= MAX_AGE)
        {
            let space = t - prev;
            let jitter = space.abs_diff(rx - arrived).min(60_000);
            self.spacing = (7 * self.spacing + space.clamp(30_000, 75_000)) / 8;
            self.variation = (7 * self.variation + jitter) / 8;
            // Keep one full gap plus 12 ms for mailbox polling and a
            // variable margin for jitter. No positions beyond the last point.
            let goal = (self.spacing + 12_000 + 3 * self.variation).clamp(48_000, DELAY);
            self.delay = self.at(rx);
            self.step = (goal as i64 - self.delay as i64).clamp(-3000, 3000);
            self.at = rx;
        } else {
            *self = Self {
                spacing: 34000,
                variation: 0,
                delay: 55000,
                step: 0,
                at: rx,
            };
        }
    }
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
        // Preserve the sender's cadence. A single high-latency first packet
        // must not offset the two clocks for hours. Accepted packets only.
        // Shift the low envelope toward earlier arrivals over several ticks,
        // allow a slow oscillator (+250 ppm) only on sustained late arrivals.
        let mut next = t;
        if let Some((prev, _)) = track.last {
            let elapsed = (t - prev).min(100_000);
            if t.saturating_sub(received_us) > 1_000 {
                next -= ((t - received_us - 1_000) / 4).min(elapsed / 20);
            } else if received_us.saturating_sub(t) > 1_000 {
                next = next.saturating_add(elapsed / 4000);
            }
        }
        track.anchor = Some((s.t_ms, next));
        track.buffer.observe(track.last, t, received_us);
        track.last = Some((t, received_us));
        if s.flags != (wire::PLAY | wire::FOOT) {
            track.buffer = Buffer42::default();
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
        self.render(slot, now_us, DELAY)
    }
    pub(crate) fn live(&self, slot: u8, now_us: u64) -> Option<Pose> {
        let track = self.tracks.get(slot as usize)?;
        let (_, rx) = track.last?;
        if now_us.checked_sub(rx)? > MAX_AGE {
            return None;
        }
        self.render(slot, now_us, track.buffer.at(now_us))
    }
    fn render(&self, slot: u8, now_us: u64, delay: u64) -> Option<Pose> {
        let actor = self.roster.actor(slot)?;
        if actor == 0 {
            return None;
        }
        let track = &self.tracks[slot as usize];
        let target = now_us.checked_sub(delay)?;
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
