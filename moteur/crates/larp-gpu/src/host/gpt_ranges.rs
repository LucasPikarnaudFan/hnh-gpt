//! Only for the already canonical in-flight indexes, under the existing line lock.
//! Frame-local unnormalised lists still use the original full sort.
use std::sync::OnceLock;
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_FLIGHT_INDEX").as_deref() == Ok("1");
        if on {
            tracing::info!("hnh flight index: incremental, order and fences unchanged");
        }
        on
    })
}
trait Span: Copy + Ord {
    fn valid(self) -> bool;
    fn before(self, next: Self) -> bool;
    fn merge(&mut self, next: Self);
}
impl Span for (usize, usize) {
    fn valid(self) -> bool {
        self.0 < self.1
    }
    fn before(self, next: Self) -> bool {
        self.1 < next.0
    }
    fn merge(&mut self, next: Self) {
        self.1 = self.1.max(next.1);
    }
}
impl Span for (usize, usize, usize) {
    fn valid(self) -> bool {
        self.1 < self.2
    }
    fn before(self, next: Self) -> bool {
        self.0 < next.0 || (self.0 == next.0 && self.2 < next.1)
    }
    fn merge(&mut self, next: Self) {
        self.2 = self.2.max(next.2);
    }
}

// Reuse the canonical prefix. For empty flights there is nothing to scan or sort.
// With one new range, merge just its neighbours without sorting either half.
fn add<T: Span>(ranges: &mut Vec<T>, more: impl IntoIterator<Item = T>) {
    let n = ranges.len();
    ranges.extend(more.into_iter().filter(|r| r.valid()));
    if n == ranges.len() {
        return;
    }
    if ranges.len() == n + 1 {
        let mut item = ranges.pop().unwrap();
        let start = ranges.partition_point(|r| r.before(item));
        if start == n {
            ranges.push(item);
            return;
        }
        if item.before(ranges[start]) {
            ranges.insert(start, item);
            return;
        }
        let first = ranges[start];
        if item < first {
            item.merge(first)
        } else {
            let old = item;
            item = first;
            item.merge(old);
        }
        let mut end = start + 1;
        while end < n && !item.before(ranges[end]) {
            item.merge(ranges[end]);
            end += 1;
        }
        ranges[start] = item;
        if end > start + 1 {
            ranges.drain(start + 1..end);
        }
        return;
    }
    let earliest = *ranges[n..].iter().min().unwrap();
    let start = ranges[..n].partition_point(|r| r.before(earliest));
    ranges[start..].sort_unstable();
    let mut used = start + 1;
    for i in start + 1..ranges.len() {
        let next = ranges[i];
        if ranges[used - 1].before(next) {
            ranges[used] = next;
            used += 1;
        } else {
            ranges[used - 1].merge(next);
        }
    }
    ranges.truncate(used);
}
pub(super) fn addresses(
    dst: &mut Vec<(usize, usize)>,
    more: impl IntoIterator<Item = (usize, usize)>,
) {
    if enabled() {
        add(dst, more)
    } else {
        super::join_ranges(dst, more)
    }
}
pub(super) fn copies(
    dst: &mut Vec<(usize, usize, usize)>,
    more: impl IntoIterator<Item = (usize, usize, usize)>,
) {
    if enabled() {
        add(dst, more)
    } else {
        super::join_copy_ranges(dst, more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_same_unions_in_both_indexes() {
        let (mut original, mut indexed, mut by_owner, mut indexed_by_owner) =
            (vec![], vec![], vec![], vec![]);
        let mut x = 0x1870ab19u64;
        let mut rand = || {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            (x >> 32) as usize
        };
        for round in 0..6000 {
            if round % 103 == 0 {
                original.clear();
                indexed.clear();
                by_owner.clear();
                indexed_by_owner.clear();
            }
            let count = match round % 6 {
                0 => 0,
                1..=3 => 1,
                _ => rand() % 17,
            };
            let v: Vec<_> = (0..count)
                .map(|_| {
                    let base = rand() % 256;
                    (rand() % 11, base, base.saturating_sub(3) + rand() % 17)
                })
                .collect();
            let it = v.iter().map(|&(_, a, b)| (a, b));
            super::super::join_ranges(&mut original, it.clone());
            add(&mut indexed, it);
            super::super::join_copy_ranges(&mut by_owner, v.iter().copied());
            add(&mut indexed_by_owner, v);
            assert_eq!(original, indexed);
            assert_eq!(by_owner, indexed_by_owner);
        }
    }
    #[test]
    fn bridge_owner_zero_and_end_of_address_space() {
        let m = usize::MAX;
        let mut a = vec![(0, 1, 2), (0, 4, 10), (0, 12, 16), (2, 1, 2)];
        add(&mut a, [(0, 2, 12)]);
        assert_eq!(a, [(0, 1, 16), (2, 1, 2)]);
        add(&mut a, [(2, 0, m), (1, 5, 5), (0, 17, m)]);
        assert_eq!(a, [(0, 1, 16), (0, 17, m), (2, 0, m)]);
    }
}
