// SPDX-License-Identifier: GPL-3.0-or-later
//! Two-party checkpoint barrier and observation-only ride. No progression or save API.
use crate::{
    histoire::{self, Event},
    mission::{Action, Mission},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Point {
    pub story: u32,
    pub checkpoint: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stage {
    AwaitingPickup,
    Riding(u64),
    AwaitingStoryEvidence,
    Failed,
    Transition,
    Unresolved,
    Closed,
}

/// Created by the host simulation adapter only, never populated from a guest declaration.
#[derive(Clone, Copy)]
pub(crate) struct Observation {
    pub point: Point,
    pub vehicle: u64,
    pub driver: u8,
    pub passenger: u8,
    pub at_destination: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Ready {
    pub point: Point,
    pub playable: bool,
    pub available: bool,
    pub regrouped: bool,
    pub neutral: bool,
}

pub(crate) struct Ride {
    point: Point,
    story: Mission,
    stage: Stage,
    observed: u64,
}

impl Ride {
    pub(crate) fn new(point: Point) -> Self {
        Self {
            point,
            story: Mission::new(0, 3),
            stage: Stage::AwaitingPickup,
            observed: 0,
        }
    }

    pub(crate) fn stage(&self) -> Stage {
        self.stage
    }
    pub(crate) fn epoch(&self) -> u64 {
        self.story.epoch()
    }
    pub(crate) fn progress(&self) -> u32 {
        self.story.progress()
    }

    /// Ordered host samples. Seeing an arrival alone cannot establish who drove the vehicle.
    pub(crate) fn observe(&mut self, epoch: u64, sequence: u64, o: Observation) -> bool {
        if !self.story.live()
            || self.epoch() != epoch
            || sequence <= self.observed
            || !matches!(self.stage, Stage::AwaitingPickup | Stage::Riding(_))
        {
            return false;
        }
        self.observed = sequence;
        if o.point != self.point {
            self.stage = Stage::Unresolved;
            return false;
        }
        if o.vehicle == 0 || o.driver != 1 || o.passenger != 0 {
            self.stage = Stage::AwaitingPickup;
            return false;
        }
        if !o.at_destination {
            self.stage = Stage::Riding(o.vehicle);
            return true;
        }
        if self.stage != Stage::Riding(o.vehicle) {
            self.stage = Stage::AwaitingPickup;
            return false;
        }
        self.stage = Stage::AwaitingStoryEvidence;
        true
    }

    /// A loss reported by the host adapter freezes the session immediately.
    /// A transport proposal must never be treated as an observed failure.
    pub(crate) fn failed(&mut self, epoch: u64, sequence: u64) -> Option<[u8; histoire::LEN]> {
        if self.epoch() != epoch
            || sequence <= self.observed
            || !matches!(
                self.stage,
                Stage::AwaitingPickup | Stage::Riding(_) | Stage::AwaitingStoryEvidence
            )
        {
            return None;
        }
        let bytes = Event {
            slot: 0,
            epoch,
            seq: 1,
            action: Action::BeginTransition,
        }
        .encode();
        if !histoire::receive_on_host(&mut self.story, 0, &bytes) {
            return None;
        }
        self.stage = Stage::Failed;
        self.observed = sequence;
        Some(bytes)
    }

    /// The host selects the reload point only once, before any participant can acknowledge.
    pub(crate) fn reload(&mut self, epoch: u64, point: Point) -> bool {
        if self.stage != Stage::Failed || epoch != self.epoch() || point.story != self.point.story {
            return false;
        }
        self.point = point;
        self.stage = Stage::Transition;
        true
    }

    /// Only Ready reaches the generic mission lane. Never forward a raw progress request.
    /// Channel identity and session binding are supplied by the coordinator.
    pub(crate) fn ready(
        &mut self,
        channel: u8,
        e: Event,
        signals: Ready,
    ) -> Option<[u8; histoire::LEN]> {
        if self.stage != Stage::Transition
            || channel > 1
            || e.slot != channel
            || e.epoch != self.epoch()
            || e.action != Action::Ready
            || e.seq != 1
        {
            return None;
        }
        if signals.point != self.point {
            self.stage = Stage::Unresolved;
            return None;
        }
        if !(signals.playable && signals.available && signals.regrouped && signals.neutral) {
            return None;
        }
        let bytes = e.encode();
        if !histoire::receive_on_host(&mut self.story, channel, &bytes) {
            return None;
        }
        if self.story.live() {
            self.observed = 0;
            self.stage = Stage::AwaitingPickup;
        }
        Some(bytes)
    }

    pub(crate) fn disconnect(&mut self, slot: u8) {
        self.story.disconnect(slot);
        if self.story.closed() {
            self.stage = Stage::Closed;
        }
    }
}
