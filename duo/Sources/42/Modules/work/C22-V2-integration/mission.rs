//! C22 V2: a volatile, single-session state machine. No game handles, file
//! writes, clock, networking or host migration. The caller must bind each
//! slot to an authenticated participant and reject traffic from other sessions.
//! Slots are 0..=3. Each participant uses its own contiguous sequence from
//! 1 in every epoch. A rejection consumes no sequence number.

const SLOTS: usize = 4;
const MASK: u8 = 0b1111;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Advance exactly one logical step.
    Advance(u32),
    /// Change one of 64 abstract, session-only mission flags.
    Object {
        id: u8,
        present: bool,
    },
    BeginTransition,
    /// Explicit consent in the frozen epoch, including the host.
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Closed,
    UnknownParticipant,
    WrongEpoch,
    Replay,
    Gap,
    HostOnly,
    Frozen,
    NoTransition,
    AlreadyReady,
    InvalidProgress,
    InvalidObject,
    Unchanged,
    Exhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    InvalidRoster,
    HostLost,
    ParticipantLost,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Phase {
    Live,
    Frozen { ready: u8 },
    Closed(Stop),
}

#[cfg_attr(test, derive(Clone))]
#[derive(Debug, PartialEq, Eq)]
pub struct Mission {
    host: u8,
    participants: u8,
    phase: Phase,
    epoch: u64,
    received: [u64; SLOTS],
    progress: u32,
    objects: u64,
}

fn bit(slot: u8) -> Option<u8> {
    (usize::from(slot) < SLOTS).then(|| 1u8 << slot)
}

impl Mission {
    /// Invalid rosters produce an inert, permanently closed instance.
    pub fn new(host: u8, participants: u8) -> Self {
        let valid = participants & !MASK == 0
            && participants.count_ones() >= 2
            && bit(host).is_some_and(|host_bit| participants & host_bit != 0);
        Self {
            host,
            participants,
            phase: if valid {
                Phase::Live
            } else {
                Phase::Closed(Stop::InvalidRoster)
            },
            epoch: 1,
            received: [0; SLOTS],
            progress: 0,
            objects: 0,
        }
    }

    pub fn live(&self) -> bool {
        self.phase == Phase::Live
    }

    pub fn frozen(&self) -> bool {
        matches!(self.phase, Phase::Frozen { .. })
    }

    pub fn closed(&self) -> bool {
        matches!(self.phase, Phase::Closed(_))
    }

    pub fn stop_reason(&self) -> Option<Stop> {
        match self.phase {
            Phase::Closed(reason) => Some(reason),
            _ => None,
        }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn progress(&self) -> u32 {
        self.progress
    }

    pub fn object(&self, id: u8) -> Option<bool> {
        1u64.checked_shl(u32::from(id))
            .map(|k| self.objects & k != 0)
    }

    fn member(&self, slot: u8) -> Option<u8> {
        bit(slot).filter(|mask| self.participants & mask != 0)
    }

    /// The coordinator calls this for a confirmed departure or timeout.
    /// A departure never reduces the quorum or promotes another host.
    pub fn disconnect(&mut self, slot: u8) {
        if self.closed() || self.member(slot).is_none() {
            return;
        }
        let reason = if slot == self.host {
            Stop::HostLost
        } else {
            Stop::ParticipantLost
        };
        self.phase = Phase::Closed(reason);
        self.received = [0; SLOTS];
        self.epoch = self.epoch.saturating_add(1);
        // Keep only the last accepted in-memory result until the instance
        // is dropped. A close cannot advance, commit or resume this result.
    }

    fn next_epoch(&mut self, phase: Phase) -> Result<(), Rejection> {
        self.epoch = self.epoch.checked_add(1).ok_or(Rejection::Exhausted)?;
        self.received = [0; SLOTS];
        self.phase = phase;
        Ok(())
    }

    /// Host decisions are authoritative, guests can consent only. All errors
    /// leave state unchanged. Messages are delivered on an ordered lane.
    pub fn apply(
        &mut self,
        slot: u8,
        epoch: u64,
        sequence: u64,
        action: Action,
    ) -> Result<(), Rejection> {
        use self::Rejection::*;
        if self.closed() {
            return Err(Closed);
        }
        let actor = self.member(slot).ok_or(UnknownParticipant)?;
        if epoch != self.epoch {
            return Err(WrongEpoch);
        }
        let previous = self.received[usize::from(slot)];
        if sequence <= previous {
            return Err(Replay);
        }
        if previous.checked_add(1) != Some(sequence) {
            return Err(Gap);
        }
        if action != Action::Ready && slot != self.host {
            return Err(HostOnly);
        }

        match (self.phase, action) {
            (Phase::Closed(_), _) => return Err(Closed),
            (Phase::Frozen { ready }, Action::Ready) => {
                if ready & actor != 0 {
                    return Err(AlreadyReady);
                }
                let agreed = ready | actor;
                if agreed == self.participants {
                    // Invalidate packets from both the old playing epoch
                    // and the frozen epoch before enabling mutations again.
                    return self.next_epoch(Phase::Live);
                }
                self.phase = Phase::Frozen { ready: agreed };
            }
            (Phase::Frozen { .. }, _) => return Err(Frozen),
            (Phase::Live, Action::Ready) => return Err(NoTransition),
            (Phase::Live, Action::BeginTransition) => {
                // Reserve enough epochs for the barrier and its release.
                self.epoch.checked_add(2).ok_or(Exhausted)?;
                return self.next_epoch(Phase::Frozen { ready: 0 });
            }
            (Phase::Live, Action::Advance(next)) => {
                if self.progress.checked_add(1).ok_or(Exhausted)? != next {
                    return Err(InvalidProgress);
                }
                self.progress = next;
            }
            (Phase::Live, Action::Object { id, present }) => {
                let flag = 1u64.checked_shl(u32::from(id)).ok_or(InvalidObject)?;
                if (self.objects & flag != 0) == present {
                    return Err(Unchanged);
                }
                self.objects ^= flag;
            }
        }
        self.received[usize::from(slot)] = sequence;
        debug_assert!(self.live() || self.frozen());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Action::*;
    use super::Rejection::*;
    use super::*;

    fn reject(m: &mut Mission, slot: u8, epoch: u64, seq: u64, a: Action, reason: Rejection) {
        let before = m.clone();
        assert_eq!(m.apply(slot, epoch, seq, a), Err(reason));
        assert_eq!(*m, before, "a rejected command mutated the session");
    }

    #[test]
    fn mission_all_rosters_and_host_slots_fail_closed_unless_valid() {
        for mask in 0u8..=u8::MAX {
            for host in 0u8..=u8::MAX {
                let allowed =
                    host < 4 && mask < 16 && mask.count_ones() >= 2 && mask & (1 << host) != 0;
                let mut m = Mission::new(host, mask);
                assert_eq!(m.live(), allowed);
                if !allowed {
                    assert_eq!(m.stop_reason(), Some(Stop::InvalidRoster));
                    reject(&mut m, host, 1, 1, Advance(1), Closed);
                }
            }
        }
    }

    #[test]
    fn mission_host_only_and_slot_bounds() {
        let mut m = Mission::new(2, 0b1101);
        for slot in [0, 3] {
            for action in [
                Advance(1),
                Object {
                    id: 8,
                    present: true,
                },
                BeginTransition,
            ] {
                reject(&mut m, slot, 1, 1, action, HostOnly);
            }
        }
        for slot in [1, 4, u8::MAX] {
            reject(&mut m, slot, 1, 1, Ready, UnknownParticipant);
            m.disconnect(slot);
            assert!(m.live());
        }
        m.apply(2, 1, 1, Advance(1)).unwrap();
        assert_eq!(m.progress(), 1);
    }

    #[test]
    fn mission_object_flags_are_bounded_and_host_owned() {
        let mut m = Mission::new(1, 3);
        for id in [64, u8::MAX] {
            assert_eq!(m.object(id), None);
            reject(&mut m, 1, 1, 1, Object { id, present: true }, InvalidObject);
        }
        for id in 0u8..64 {
            let seq = u64::from(id) + 1;
            m.apply(1, 1, seq, Object { id, present: true }).unwrap();
            assert_eq!(m.object(id), Some(true));
            reject(
                &mut m,
                1,
                1,
                seq + 1,
                Object { id, present: true },
                Unchanged,
            );
            reject(&mut m, 0, 1, 1, Object { id, present: false }, HostOnly);
        }
        assert_eq!(m.objects, u64::MAX);
        m.apply(
            1,
            1,
            65,
            Object {
                id: 63,
                present: false,
            },
        )
        .unwrap();
        assert_eq!(m.objects, u64::MAX >> 1);
    }

    #[test]
    fn mission_replay_skipped_sequence_and_stage_rollbacks_do_not_consume_a_slot() {
        let mut m = Mission::new(3, 0b1010);
        reject(&mut m, 3, 1, 0, Advance(1), Replay);
        reject(&mut m, 3, 1, 2, Advance(1), Gap);
        reject(&mut m, 3, 1, 1, Advance(2), InvalidProgress);
        m.apply(3, 1, 1, Advance(1)).unwrap();
        reject(&mut m, 3, 1, 1, Advance(2), Replay);
        reject(&mut m, 3, 1, 2, Advance(0), InvalidProgress);
        m.apply(3, 1, 2, Advance(2)).unwrap();
        assert_eq!(m.progress(), 2);
    }

    #[test]
    fn mission_transition_requires_unanimity_including_host() {
        for mask in 0u8..16 {
            for host in 0u8..4 {
                let mut original = Mission::new(host, mask);
                if !original.live() {
                    continue;
                }
                original.apply(host, 1, 1, Advance(1)).unwrap();
                original
                    .apply(
                        host,
                        1,
                        2,
                        Object {
                            id: 0,
                            present: true,
                        },
                    )
                    .unwrap();
                original.apply(host, 1, 3, BeginTransition).unwrap();
                for last in 0u8..4 {
                    if mask & (1 << last) == 0 {
                        continue;
                    }
                    let mut m = original.clone();
                    assert!(m.frozen() && !m.live() && !m.closed());
                    for x in [
                        Advance(2),
                        Object {
                            id: 0,
                            present: false,
                        },
                        BeginTransition,
                    ] {
                        reject(&mut m, host, 2, 1, x, Frozen);
                    }
                    for slot in 0u8..4 {
                        if slot != last && mask & (1 << slot) != 0 {
                            m.apply(slot, 2, 1, Ready).unwrap();
                            reject(&mut m, slot, 2, 1, Ready, Replay);
                            reject(&mut m, slot, 2, 2, Ready, AlreadyReady);
                            assert!(m.frozen());
                        }
                    }
                    m.apply(last, 2, 1, Ready).unwrap();
                    assert!(m.live() && !m.frozen() && !m.closed());
                    assert_eq!((m.epoch(), m.progress(), m.object(0)), (3, 1, Some(true)));
                    m.apply(host, 3, 1, Advance(2)).unwrap();
                }
            }
        }
    }

    #[test]
    fn mission_rejects_earlier_and_future_epochs_across_two_transitions() {
        let mut m = Mission::new(0, 3);
        reject(&mut m, 0, 1, 1, Ready, NoTransition);
        for start in [1, 3] {
            m.apply(0, start, 1, BeginTransition).unwrap();
            reject(&mut m, 1, start, 1, Ready, WrongEpoch);
            reject(&mut m, 0, start + 2, 1, Advance(1), WrongEpoch);
            m.apply(0, start + 1, 1, Ready).unwrap();
            m.apply(1, start + 1, 1, Ready).unwrap();
            reject(&mut m, 0, start + 1, 2, Advance(1), WrongEpoch);
            reject(&mut m, 1, start + 1, 1, Ready, WrongEpoch);
        }
        assert_eq!(m.epoch(), 5);
    }

    #[test]
    fn mission_disconnect_never_counts_as_consent_or_advancement() {
        for lost in [0, 1, 2, 3] {
            for frozen in [false, true] {
                let mut m = Mission::new(0, 15);
                m.apply(0, 1, 1, Advance(1)).unwrap();
                m.apply(
                    0,
                    1,
                    2,
                    Object {
                        id: 7,
                        present: true,
                    },
                )
                .unwrap();
                if frozen {
                    m.apply(0, 1, 3, BeginTransition).unwrap();
                    for participant in 0..4 {
                        if participant != lost {
                            m.apply(participant, 2, 1, Ready).unwrap();
                        }
                    }
                }
                let last = m.epoch();
                m.disconnect(lost);
                assert!(m.closed() && !m.live() && !m.frozen());
                assert_eq!(
                    m.stop_reason(),
                    Some(if lost == 0 {
                        Stop::HostLost
                    } else {
                        Stop::ParticipantLost
                    })
                );
                assert_eq!((m.progress(), m.object(7)), (1, Some(true)));
                reject(&mut m, 0, last + 1, 1, Advance(2), Closed);
                reject(&mut m, lost, last, 1, Ready, Closed);
                let closed = m.clone();
                m.disconnect(0);
                assert_eq!(m, closed);
            }
        }
    }

    #[test]
    fn mission_counters_never_wrap() {
        let mut m = Mission::new(0, 3);
        m.epoch = u64::MAX - 1;
        reject(&mut m, 0, u64::MAX - 1, 1, BeginTransition, Exhausted);
        m.progress = u32::MAX;
        reject(&mut m, 0, u64::MAX - 1, 1, Advance(0), Exhausted);
        m.epoch = u64::MAX;
        m.received[0] = u64::MAX;
        reject(&mut m, 0, u64::MAX, 1, BeginTransition, Replay);
        m.disconnect(1);
        assert!(m.closed());
        assert_eq!(m.epoch(), u64::MAX);
    }
}
