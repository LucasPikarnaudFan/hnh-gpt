//! HNH C21 A4. Only the CPU representation of a submission changes.
//! The existing list ownership, lock order and GPU work remain in list.rs.
use super::{Detached, Part, Parts, ValueWait};
use std::ops::Range;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Original,
    Direct,
    Reserve,
    Both,
}
impl Mode {
    fn parse(value: Option<&str>) -> Self {
        match value {
            Some("1") => Self::Both,
            Some("direct") => Self::Direct,
            Some("reserve") => Self::Reserve,
            _ => Self::Original,
        }
    }
    pub(super) fn direct(self) -> bool {
        matches!(self, Self::Direct | Self::Both)
    }
    pub(super) fn reserve(self) -> bool {
        matches!(self, Self::Reserve | Self::Both)
    }
}

#[inline]
pub(super) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| Mode::parse(std::env::var("LARP_HNH_C21_LISTES").ok().as_deref()))
}

#[inline]
pub(super) fn recycle_enabled() -> bool {
    static ENABLE: OnceLock<bool> = OnceLock::new();
    *ENABLE.get_or_init(|| std::env::var("LARP_HNH_C21_RECYCLAGE").as_deref() == Ok("1"))
}

/// A repeated or filtered submission need not have the same order as its
/// storage. A matching slot is sufficient, never necessary.
#[inline]
pub(super) fn ran_at(ran: &[usize], i: usize, quick: bool) -> bool {
    (quick && ran.get(i) == Some(&i)) || ran.contains(&i)
}

/// Number of positions to reserve in a contiguous prefix. Use a power of
/// two so that a trailing split does not double a non-power-of-two group.
/// No speculative allocation above one MiB of detached state. This is a
/// hint, not a limit on the number of records accepted.
fn hint(len: usize, bytes: usize) -> usize {
    let n = len.min(256).min((1 << 20) / bytes.max(1));
    if n < 4 { 0 } else { 1 << n.ilog2() }
}

#[inline]
pub(super) fn reserve(lists: usize, taken: &mut Vec<Detached>, order: &mut Vec<usize>) {
    if !mode().reserve() { return; }
    let n = hint(lists, std::mem::size_of::<Detached>());
    if n != 0 {
        // Allocation failure must keep the original lazy growth policy.
        let _ = taken.try_reserve_exact(n);
        let _ = order.try_reserve_exact(n);
    }
}

/// A list can be mentioned again only if it did not cross a wait. The
/// containing entry is checked by the caller before replaying its positions.
pub(super) trait Transfer {
    type Positions;
    fn replay(order: &mut Vec<usize>, positions: &Self::Positions);
    fn append(
        parts: &mut Parts,
        earlier: Vec<Part>,
        gate: Vec<ValueWait>,
        host: std::sync::Arc<super::HostLease>,
        uploads: Vec<Vec<u8>>,
        state: crate::draw::State,
    ) -> Option<(usize, Self::Positions)>;
}

pub(super) struct Historical;
impl Transfer for Historical {
    type Positions = Vec<usize>;
    #[inline(always)]
    fn replay(order: &mut Vec<usize>, positions: &Self::Positions) {
        order.extend_from_slice(positions);
    }
    #[inline(always)]
    fn append(
        parts: &mut Parts,
        earlier: Vec<Part>,
        gate: Vec<ValueWait>,
        host: std::sync::Arc<super::HostLease>,
        uploads: Vec<Vec<u8>>,
        state: crate::draw::State,
    ) -> Option<(usize, Self::Positions)> {
        let single = gate.is_empty() && earlier.iter().all(|part| part.waits.is_empty());
        let mut pieces: Vec<(Vec<ValueWait>, Detached)> = earlier
            .into_iter()
            .map(|part| {
                (
                    part.waits,
                    Detached {
                        host: part.host,
                        _uploads: Vec::new(),
                        _state: None,
                    },
                )
            })
            .collect();
        pieces.push((
            gate,
            Detached {
                host,
                _uploads: uploads,
                _state: Some(state),
            },
        ));
        let mut places = Vec::new();
        for (waits, detached) in pieces {
            if !waits.is_empty() {
                parts.push((waits, Vec::new(), Vec::new()));
            }
            let entry = parts.len() - 1;
            let (_, taken, order) = &mut parts[entry];
            let place = taken.len();
            order.push(place);
            taken.push(detached);
            places.push(place);
        }
        single.then(|| (parts.len() - 1, places))
    }
}

pub(super) struct Direct;
impl Transfer for Direct {
    type Positions = Range<usize>;
    #[inline(always)]
    fn replay(order: &mut Vec<usize>, positions: &Self::Positions) {
        order.extend(positions.clone());
    }
    #[inline(always)]
    fn append(
        parts: &mut Parts,
        earlier: Vec<Part>,
        gate: Vec<ValueWait>,
        host: std::sync::Arc<super::HostLease>,
        uploads: Vec<Vec<u8>>,
        state: crate::draw::State,
    ) -> Option<(usize, Self::Positions)> {
        // The caller starts with one entry. No entry is removed until the
        // entire submission has been detached. Every wait starts a new entry.
        let entry = parts.len() - 1;
        let begin = parts[entry].1.len();
        for part in earlier {
            push(parts, part.waits, Detached { host: part.host, _uploads: Vec::new(), _state: None });
        }
        // Only the final part owns the descriptor state and uploads.
        push(parts, gate, Detached { host, _uploads: uploads, _state: Some(state) });
        (entry + 1 == parts.len()).then(|| (entry, begin..parts[entry].1.len()))
    }
}

#[inline(always)]
fn push(parts: &mut Parts, waits: Vec<ValueWait>, item: Detached) {
    if !waits.is_empty() {
        parts.push((waits, Vec::new(), Vec::new()));
    }
    let (_, taken, order) = parts.last_mut().expect("a submission starts with one entry");
    order.push(taken.len());
    taken.push(item);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c21_listes_bounds_and_default() {
        for raw in [None, Some("0"), Some("2"), Some("DIRECT"), Some("on"), Some("1 ")] {
            assert_eq!(Mode::parse(raw), Mode::Original);
        }
        assert!(Mode::parse(Some("1")).direct() && Mode::parse(Some("1")).reserve());
        assert!(Mode::parse(Some("reserve")).reserve() && !Mode::parse(Some("reserve")).direct());
        assert!(Mode::parse(Some("direct")).direct() && !Mode::parse(Some("direct")).reserve());
        for len in [0,1,3,4,8,17,93,128,214,256,1024,usize::MAX] {
            for size in [1,8,4096,6500,1024*1024,usize::MAX] {
                let v=hint(len,size);
                assert!(v<=len && v<=256 && v*size<=1<<20);
                assert!(v==0 || v.is_power_of_two());
            }
        }
    }
    #[test]
    fn c21_recycle_preserves_holes_and_duplicates() {
        for len in 0..=6 {
            for mut pattern in 0..4usize.pow(len) {
                let ran:Vec<_>=(0..len).map(|_| {let v=pattern&3;pattern>>=2;v}).collect();
                for i in 0..8 {
                    assert_eq!(ran_at(&ran,i,true),ran.contains(&i));
                    assert_eq!(ran_at(&ran,i,false),ran.contains(&i));
                }
            }
        }
    }
}

