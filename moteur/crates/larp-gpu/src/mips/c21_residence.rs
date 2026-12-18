//! C21 v1. Accounting only, inside the existing lock on Store. No texture,
//! address or descriptor enters the ledger. Two amounts are coalescible
//! precisely when the original retention predicate is identical for them.
use std::collections::VecDeque;
use std::sync::OnceLock;
type Entry = (u64, u64, u64);

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_HNH_C21_RESIDENCE").as_deref() == Ok("1"))
}

#[inline]
pub(super) fn account(ledger: &mut VecDeque<Entry>, entry: Entry) {
    insert(ledger, entry, enabled());
}

#[inline]
fn insert(ledger: &mut VecDeque<Entry>, (submission, frame, bytes): Entry, on: bool) {
    if on
        && let Some(last) = ledger.back_mut()
        && (last.0, last.1) == (submission, frame)
        && let Some(total) = last.2.checked_add(bytes)
    {
        last.2 = total;
        return;
    }
    ledger.push_back((submission, frame, bytes));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn total(q: &VecDeque<Entry>) -> u128 {
        q.iter().map(|x| u128::from(x.2)).sum()
    }
    fn prune(q: &mut VecDeque<Entry>, finished: u64, frame: u64) {
        q.retain(|&(started, at, _)| finished < started || frame < at + 3);
    }
    #[test]
    fn c21_only_equal_tickets_and_frames() {
        let mut a = VecDeque::new();
        for v in [(1, 3, 5), (1, 3, 7), (2, 3, 9), (2, 4, 4), (1, 3, 5)] {
            insert(&mut a, v, true);
        }
        assert_eq!(a, [(1, 3, 12), (2, 3, 9), (2, 4, 4), (1, 3, 5)]);
        prune(&mut a, 1, 6);
        assert_eq!(total(&a), 13);
        prune(&mut a, 2, 6);
        assert_eq!(total(&a), 4);
        prune(&mut a, 2, 7);
        assert!(a.is_empty());
    }
    #[test]
    fn c21_overflow_and_switch_off_keep_each_entry() {
        let mut a = VecDeque::new();
        for v in [(17, 33, u64::MAX), (17, 33, 1)] {
            insert(&mut a, v, true);
        }
        assert_eq!(a.len(), 2);
        insert(&mut a, (17, 33, 7), false);
        assert_eq!(a.len(), 3);
    }
    #[test]
    fn c21_equivalent_release_through_wraparound_and_bursts() {
        let (mut original, mut grouped) = (VecDeque::new(), VecDeque::new());
        let mut x = 123456_u64;
        for i in 0..65536u64 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            let d = (i / 6, i / 47, (x >> 44) * 4096);
            original.push_back(d);
            insert(&mut grouped, d, true);
            if i % 20 == 0 {
                for q in [&mut original, &mut grouped] {
                    prune(q, d.0.saturating_sub((x >> 60) * 2), d.1);
                }
            }
            assert_eq!(total(&original), total(&grouped));
            assert!(grouped.len() <= original.len());
        }
        for q in [&mut original, &mut grouped] {
            prune(q, u64::MAX, u64::MAX);
            assert!(q.is_empty());
        }
    }
    #[test]
    fn c21_unmodified_order_with_out_of_order_generation_and_real_switch() {
        let mut a = VecDeque::new();
        for v in [(13, 0, 1), (13, 0, 2), (2, 1, 5), (2, 1, 5)] {
            account(&mut a, v);
        }
        assert_eq!(a.len(), if enabled() { 2 } else { 4 });
        prune(&mut a, 2, 4);
        assert_eq!(total(&a), 3);
    }
}
