//! Local scratch for one write-watch query. Never remember a previous
//! submission's coverage. Keep the existing sort, ranges and kernel calls.
use super::{BLOCK, Guards, PAGE, PUBLISHED, guards_read, light_refresh};
use std::sync::OnceLock;
type Span = (usize, usize);
const MAX: usize = 8192;
thread_local! {
    static POOL:std::cell::Cell<Vec<Span>>=const{std::cell::Cell::new(Vec::new())};
}
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_197_WATCH").as_deref() == Ok("1"))
}
pub(super) struct Scratch(pub(super) Vec<Span>, bool);
impl Scratch {
    pub(super) fn new(pool: bool) -> Self {
        Self(if pool { POOL.take() } else { Vec::new() }, pool)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if self.1 && self.0.capacity() <= MAX {
            self.0.clear();
            POOL.set(std::mem::take(&mut self.0));
        }
    }
}
pub(super) fn known(g: &Guards, block: usize) -> bool {
    g.is_covered(block, block + 1)
        || g.views.contains(&block)
        || g.protected.contains(&block)
        || g.absent.contains(&block)
}
fn chunks<G>(
    v: &mut Vec<Span>,
    mut published: impl FnMut(usize) -> bool,
    mut guard: impl FnMut() -> G,
    mut check: impl FnMut(&G, usize) -> bool,
) {
    let mut dst = 0;
    for offset in (0..v.len()).step_by(32) {
        let mut held = None;
        for i in offset..v.len().min(offset + 32) {
            let span = v[i];
            let b = span.0 * PAGE / BLOCK;
            if published(b) || check(held.get_or_insert_with(&mut guard), b) {
                continue;
            }
            v[dst] = span;
            dst += 1;
        }
    }
    v.truncate(dst);
}
pub(super) fn filter(v: &mut Vec<Span>) {
    let light = light_refresh();
    // Acquire the read lock lazily for at most 32 lookups. No other lock,
    // logging, kernel query or allocation is performed while it is held.
    chunks(
        v,
        |b| light && PUBLISHED.all(b, b + 1),
        guards_read,
        |g, b| known(g, b),
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt197_random_and_duplicate_ranges_match_scalar() {
        for n in [0, 1, 2, 31, 32, 33, 63, 64, 65, 1234] {
            let mut list: Vec<_> = (0..n).map(|i| ((i * 891 % 59) * BLOCK / PAGE, i)).collect();
            let expected: Vec<_> = list
                .iter()
                .copied()
                .filter(|(p, _)| {
                    let b = p * PAGE / BLOCK;
                    b % 3 != 0 && b % 7 != 2
                })
                .collect();
            let mut locks = 0;
            chunks(
                &mut list,
                |b| b % 3 == 0,
                || {
                    locks += 1;
                    7
                },
                |m, b| b % m == 2,
            );
            assert_eq!(expected, list);
            assert!(locks <= n.div_ceil(32));
        }
    }
    #[test]
    fn gpt197_published_needs_no_lock() {
        let mut a = vec![(0, 1); 40];
        chunks(&mut a, |_| true, || panic!("guard"), |_: &(), _| false);
        assert!(a.is_empty());
    }
    #[test]
    fn gpt197_no_reuse_of_live_data() {
        let mut outer = Scratch::new(true);
        outer.0.push((1, 9));
        let mut nested = Scratch::new(true);
        assert!(nested.0.is_empty());
        nested.0.push((3, 4));
        drop(nested);
        assert_eq!(outer.0, [(1, 9)]);
        drop(outer);
        let pooled = Scratch::new(true);
        assert!(pooled.0.is_empty() && pooled.0.capacity() > 0);
        drop(pooled);
        let mut overflow = Scratch::new(true);
        overflow.0.reserve(MAX + 1);
        drop(overflow);
        assert_eq!(Scratch::new(true).0.capacity(), 0);
    }
}
