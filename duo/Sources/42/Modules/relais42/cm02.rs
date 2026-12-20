// SPDX-License-Identifier: GPL-3.0-or-later
// From C22-V2-integration/mouvement.rs, HEADER through Admission::decode.
// Only visibility adapted. The local ingest harness is replaced by A3.
use crate::wire;
const MAX: usize = 2;
pub(super) struct Got {
    pub(super) place: u8,
    pub(super) at_us: u64,
    pub(super) state: wire::State,
}
const HEADER: usize = 12;
pub(super) const LEN: usize = HEADER + wire::LONGEST;
const KIND: [u8; 4] = *b"CM02";

pub(super) fn encode(packet: &wire::Packet, epoch: u64) -> Option<[u8; LEN]> {
    if epoch == 0
        || packet.session == 0
        || packet.code != 0
        || packet.from != packet.about
        || usize::from(packet.from) >= MAX
    {
        return None;
    }
    let wire::Body::State(state) = packet.body else {
        return None;
    };
    if !wire::state_holds(&state) {
        return None;
    }
    let mut buffer = [0; wire::LONGEST];
    if wire::encode(packet, &mut buffer) != wire::LONGEST {
        return None;
    }
    let mut bytes = [0; LEN];
    bytes[..4].copy_from_slice(&KIND);
    bytes[4..HEADER].copy_from_slice(&epoch.to_le_bytes());
    bytes[HEADER..].copy_from_slice(&buffer);
    Some(bytes)
}

pub(super) struct Admission {
    pub(super) slot: u8,
    pub(super) session: u32,
}
impl Admission {
    pub(super) fn decode(&self, bytes: &[u8], at_us: u64) -> Option<(u64, Got)> {
        if bytes.len() != LEN
            || bytes[..4] != KIND
            || self.session == 0
            || usize::from(self.slot) >= MAX
        {
            return None;
        }
        let epoch = u64::from_le_bytes(bytes[4..HEADER].try_into().ok()?);
        let pkt = wire::decode(&bytes[HEADER..]).ok()?;
        if epoch == 0
            || pkt.session != self.session
            || pkt.from != self.slot
            || pkt.about != self.slot
            || pkt.code != 0
        {
            return None;
        }
        let wire::Body::State(state) = pkt.body else {
            return None;
        };
        Some((
            epoch,
            Got {
                place: self.slot,
                at_us,
                state,
            },
        ))
    }
}
