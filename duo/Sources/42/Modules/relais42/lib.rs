// SPDX-License-Identifier: GPL-3.0-or-later
//! Two-admission on-foot motion. The transport must authenticate its own
//! channel before opening this link. It owns the peer identity and clock.
//! This library never opens a socket, reads a game, or controls a camera.
#![deny(unsafe_op_in_unsafe_fn)]
#[allow(dead_code)]
mod acteurs;
mod cm02;
mod ffi;
mod motion;
#[cfg(test)]
mod tests;
#[allow(dead_code)]
mod trajectoire;
#[allow(dead_code)]
mod wire;

use std::collections::HashMap;
pub type Frame = [u8; cm02::LEN];
const ACTIVE: u8 = wire::PLAY | wire::FOOT;
const EXPIRE_US: u64 = 350_000;
const MIN_INTERVAL_US: u64 = 1_000_000 / 30;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pose {
    pub pos: [f32; 3],
    pub heading: f32,
    pub speed: f32,
    pub actor: u8,
    pub gait: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Admission,
    Disconnected,
    Clock,
    InvalidPose,
    InvalidFrame,
    Stale,
    Exhausted,
}

struct Link {
    source: cm02::Admission,
    epoch: u64,
    group: motion::Partners,
    permit: motion::Permit,
    first_tx: Option<u64>,
    last_tx: Option<u64>,
    last_local: Option<u64>,
    last_rx: Option<u64>,
    last_capture: Option<u64>,
    seq: u32,
}
pub struct Duo {
    local: u8,
    seen: HashMap<u32, u64>,
    link: Option<Link>,
}

impl Duo {
    pub fn new(local: u8, session: u32, epoch: u64) -> Result<Self, Error> {
        if local > 1 {
            return Err(Error::Admission);
        }
        let mut duo = Self {
            local,
            seen: HashMap::new(),
            link: None,
        };
        duo.restart(session, epoch)?;
        Ok(duo)
    }
    pub fn connected(&self) -> bool {
        self.link.is_some()
    }
    pub fn local(&self) -> u8 {
        self.local
    }

    /// The caller must retire the previous auxiliary and supply a new
    /// authenticated admission on transition. Never infer it from a frame.
    pub fn restart(&mut self, session: u32, epoch: u64) -> Result<(), Error> {
        if session == 0 || epoch == 0 || self.seen.get(&session).is_some_and(|last| epoch <= *last)
        {
            return Err(Error::Admission);
        }
        if self.seen.len() >= 4096 && !self.seen.contains_key(&session) {
            return Err(Error::Exhausted);
        }
        let peer = 1 - self.local;
        let mut group = motion::Partners::new(self.local, epoch);
        let permit = group.join(peer).ok_or(Error::Admission)?;
        self.disconnect();
        self.seen.insert(session, epoch);
        self.link = Some(Link {
            source: cm02::Admission {
                slot: peer,
                session,
            },
            epoch,
            group,
            permit,
            first_tx: None,
            last_tx: None,
            last_local: None,
            last_rx: None,
            last_capture: None,
            seq: 0,
        });
        Ok(())
    }
    pub fn disconnect(&mut self) {
        if let Some(mut old) = self.link.take() {
            old.group.leave(old.source.slot);
        }
    }

    /// Poll the simulation capture, not the presentation or generated frames.
    /// No backlog is produced if a tick was missed. A missing capture produces
    /// only neutral values. A malformed capture is rejected before serialization.
    pub fn send(&mut self, local: Option<Pose>, now_us: u64) -> Result<Option<Frame>, Error> {
        let link = self.link.as_mut().ok_or(Error::Disconnected)?;
        if link.last_local.is_some_and(|last| now_us < last) {
            return Err(Error::Clock);
        }
        link.last_local = Some(now_us);
        let p = local.unwrap_or_default();
        let origin = link.first_tx.unwrap_or(now_us);
        let elapsed = now_us - origin;
        let state = wire::State {
            seq: link.seq.checked_add(1).ok_or(Error::Exhausted)?,
            t_ms: u32::try_from(elapsed / 1_000).map_err(|_| Error::Exhausted)?,
            flags: if local.is_some() { ACTIVE } else { 0 },
            pos: p.pos,
            heading: p.heading,
            speed: p.speed,
            gait: p.gait,
        };
        if p.actor != 0 || !wire::state_holds(&state) {
            link.last_capture = None;
            return Err(Error::InvalidPose);
        }
        link.last_capture = local.map(|_| now_us);
        if let Some(last) = link.last_tx {
            // 30 Hz slots rounded down to integer microseconds. The separate
            // gap guard prevents a burst on either side of a slot boundary.
            let slot = |us: u64| (us * 30 + 29) / 1_000_000;
            if now_us - last < MIN_INTERVAL_US || slot(elapsed) <= slot(last - origin) {
                return Ok(None);
            }
        }
        let packet = wire::Packet {
            from: self.local,
            about: self.local,
            code: 0,
            session: link.source.session,
            body: wire::Body::State(state),
        };
        let frame = cm02::encode(&packet, link.epoch).ok_or(Error::InvalidPose)?;
        link.first_tx = Some(origin);
        link.last_tx = Some(now_us);
        link.seq = state.seq;
        Ok(Some(frame))
    }

    /// A rejected frame never advances the remote sequence or extends its life.
    pub fn receive(&mut self, bound_peer: u8, bytes: &[u8], now_us: u64) -> Result<(), Error> {
        let link = self.link.as_mut().ok_or(Error::Disconnected)?;
        if bound_peer != link.source.slot {
            return Err(Error::Admission);
        }
        let (epoch, got) = link
            .source
            .decode(bytes, now_us)
            .ok_or(Error::InvalidFrame)?;
        if epoch != link.epoch || got.place != bound_peer {
            return Err(Error::Admission);
        }
        let state = got.state;
        let masked = state.flags == 0
            && state.pos == [0.; 3]
            && state.heading == 0.
            && state.speed == 0.
            && state.gait == 0;
        if state.seq == 0 || !(masked || state.flags == ACTIVE) {
            return Err(Error::InvalidFrame);
        }
        if !link.group.push(&link.permit, epoch, state, got.at_us) {
            return Err(Error::Stale);
        }
        link.last_rx = Some(now_us);
        Ok(())
    }

    /// None means retire the auxiliary (including while the local capture is
    /// unavailable). Polling is read-only and cannot advance simulation time.
    pub fn sample(&self, now_us: u64) -> Option<Pose> {
        self.read(now_us, false)
    }
    pub fn live(&self, now_us: u64) -> Option<Pose> {
        self.read(now_us, true)
    }
    fn read(&self, now_us: u64, active: bool) -> Option<Pose> {
        let link = self.link.as_ref()?;
        for observed in [link.last_capture?, link.last_rx?] {
            if now_us.checked_sub(observed)? > EXPIRE_US {
                return None;
            }
        }
        let p = if active {
            link.group.live(link.source.slot, now_us)
        } else {
            link.group.sample(link.source.slot, now_us)
        }?;
        (p.actor == 1).then_some(Pose {
            actor: p.actor,
            pos: p.pos,
            heading: p.heading,
            speed: p.speed,
            gait: p.gait,
        })
    }
}
