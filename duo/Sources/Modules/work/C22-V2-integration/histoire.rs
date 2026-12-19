//! C22 V2 - validate ordered, host-committed events on loopback.
//! A separate lane is mandatory. The old UDP snapshot contains neither
//! a transition epoch nor authority over progression. No disk operations.
use crate::mission::{Action, Mission};
pub(crate) const LEN: usize = 24;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub epoch: u64,
    pub seq: u64,
    pub slot: u8,
    pub action: Action,
}
impl Event {
    pub(crate) fn encode(self) -> [u8; LEN] {
        let mut b = [0; LEN];
        b[0] = 2;
        b[1] = self.slot;
        b[4..12].copy_from_slice(&self.epoch.to_le_bytes());
        b[12..20].copy_from_slice(&self.seq.to_le_bytes());
        match self.action {
            Action::Advance(value) => {
                b[2] = 1;
                b[20..24].copy_from_slice(&value.to_le_bytes())
            }
            Action::Object { id, present } => {
                b[2] = 2;
                b[20] = id;
                b[21] = u8::from(present)
            }
            Action::BeginTransition => b[2] = 3,
            Action::Ready => b[2] = 4,
        }
        b
    }
    fn decode(b: &[u8]) -> Option<Self> {
        if b.len() != LEN || b[0] != 2 || b[1] >= 4 || b[3] != 0 {
            return None;
        }
        let epoch = u64::from_le_bytes(b[4..12].try_into().ok()?);
        let seq = u64::from_le_bytes(b[12..20].try_into().ok()?);
        let value = u32::from_le_bytes(b[20..24].try_into().ok()?);
        if epoch == 0 || seq == 0 {
            return None;
        }
        let action = match b[2] {
            1 => Action::Advance(value),
            2 if b[20] < 64 && b[21] <= 1 && value < 512 => Action::Object {
                id: b[20],
                present: b[21] == 1,
            },
            3 if value == 0 => Action::BeginTransition,
            4 if value == 0 => Action::Ready,
            _ => return None,
        };
        Some(Self {
            slot: b[1],
            epoch,
            seq,
            action,
        })
    }
}
/// Source is the channel's admission, never an identity from the payload.
/// An unbound caller must not be able to access this entry point.
pub(crate) fn receive_on_host(session: &mut Mission, source: u8, bytes: &[u8]) -> bool {
    Event::decode(bytes).is_some_and(|e| {
        source == e.slot && session.apply(e.slot, e.epoch, e.seq, e.action).is_ok()
    })
}
/// This lane accepts only a commit from the existing host connection.
pub(crate) fn receive_commit(session: &mut Mission, source: u8, bytes: &[u8]) -> bool {
    source == 0
        && Event::decode(bytes)
            .is_some_and(|e| session.apply(e.slot, e.epoch, e.seq, e.action).is_ok())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::time::Duration;
    fn pair() -> (TcpStream, TcpStream) {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let a =
            TcpStream::connect_timeout(&l.local_addr().unwrap(), Duration::from_secs(2)).unwrap();
        let (b, remote) = l.accept().unwrap();
        assert!(remote.ip().is_loopback() && remote == a.local_addr().unwrap());
        for x in [&a, &b] {
            x.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            x.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
            x.set_nodelay(true).unwrap();
        }
        (a, b)
    }
    fn transfer(a: &mut TcpStream, b: &mut TcpStream, m: &[u8; LEN]) -> [u8; LEN] {
        a.write_all(&m[..5]).unwrap();
        a.write_all(&m[5..]).unwrap();
        let mut packet = [0; LEN];
        b.read_exact(&mut packet).unwrap();
        packet
    }
    #[test]
    fn c22_story_three_clients_ordered_loopback() {
        let mut channels = [pair(), pair(), pair()];
        let mut replicas: [Mission; 3] = std::array::from_fn(|_| Mission::new(0, 15));
        let mut h = Mission::new(0, 15);
        let items = [
            (0, 1, 1, Action::Advance(1)),
            (
                0,
                1,
                2,
                Action::Object {
                    id: 5,
                    present: true,
                },
            ),
            (0, 1, 3, Action::BeginTransition),
            (2, 2, 1, Action::Ready),
            (0, 2, 1, Action::Ready),
            (3, 2, 1, Action::Ready),
            (1, 2, 1, Action::Ready),
            (0, 3, 1, Action::Advance(2)),
        ];
        for (slot, epoch, seq, action) in items {
            let wire = Event {
                slot,
                epoch,
                seq,
                action,
            }
            .encode();
            let data = if slot == 0 {
                wire
            } else {
                let (c, s) = &mut channels[(slot - 1) as usize];
                transfer(c, s, &wire)
            };
            assert!(receive_on_host(&mut h, slot, &data));
            assert!(!receive_on_host(&mut h, slot, &data));
            for ((client, server), replica) in channels.iter_mut().zip(&mut replicas) {
                let committed = transfer(server, client, &data);
                assert!(!receive_commit(replica, 2, &committed));
                assert!(receive_commit(replica, 0, &committed));
                assert_eq!(
                    (h.progress(), h.object(5), h.epoch(), h.live()),
                    (
                        replica.progress(),
                        replica.object(5),
                        replica.epoch(),
                        replica.live()
                    )
                );
            }
        }
        assert_eq!(h.progress(), 2);
        assert!(h.live());
        assert_eq!(h.epoch(), 3);
        for c in &mut replicas {
            c.disconnect(0);
            assert!(c.closed());
        }
    }
    #[test]
    fn c22_story_rejects_bad_actor_bad_wire_and_duplicates() {
        let mut m = Mission::new(0, 15);
        let mut data = Event {
            slot: 0,
            seq: 1,
            epoch: 1,
            action: Action::Object {
                id: 1,
                present: true,
            },
        }
        .encode();
        for n in 0..LEN {
            assert!(!receive_on_host(&mut m, 0, &data[..n]));
        }
        assert!(!receive_on_host(&mut m, 2, &data));
        data[1] = 2;
        assert!(!receive_on_host(&mut m, 2, &data));
        data[1] = 0;
        for (i, v) in [(0, 1), (1, 4), (2, 0), (3, 2), (20, 64), (21, 2), (23, 1)] {
            let mut b = data;
            b[i] = v;
            assert!(!receive_on_host(&mut m, 0, &b));
        }
        assert!(receive_on_host(&mut m, 0, &data));
        assert!(!receive_on_host(&mut m, 0, &data));
    }
}
