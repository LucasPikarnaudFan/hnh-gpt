//! Optional per-batch CPU time of the recording claims made by the submitter.
//! No changes to the queue, ordering, completions or worker code.
use std::sync::OnceLock;
pub(super) fn threshold_us() -> u64 {
    static US: OnceLock<u64> = OnceLock::new();
    *US.get_or_init(|| parse(std::env::var("HNH_GPT_1912_INLINE_MS").ok().as_deref()))
}
fn parse(s: Option<&str>) -> u64 {
    s.and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|v| (1..=5000).contains(v))
        .unwrap_or(0)
        * 1000
}
#[derive(Default, Debug)]
pub(super) struct Batch {
    // All times are elapsed wall time. Weight counts chunks, not draws or calls.
    pub first_ns: u64,
    pub first_chunks: u64,
    pub first_n: u64,
    pub stolen_ns: u64,
    pub stolen_chunks: u64,
    pub stolen_n: u64,
    pub peak_ns: u64,
    pub peak_chunks: u64,
    pub peak_order: u64,
}
impl Batch {
    #[inline]
    pub(super) fn record(&mut self, first: bool, chunks: u64, ns: u64) {
        let (n, c, t) = if first {
            (
                &mut self.first_n,
                &mut self.first_chunks,
                &mut self.first_ns,
            )
        } else {
            (
                &mut self.stolen_n,
                &mut self.stolen_chunks,
                &mut self.stolen_ns,
            )
        };
        *n += 1;
        *t = t.saturating_add(ns);
        *c = c.saturating_add(chunks);
        // Earliest wins ties. A zero-duration claim is still a claim.
        if self.peak_order == 0 || ns > self.peak_ns {
            self.peak_order = self.first_n + self.stolen_n;
            self.peak_ns = ns;
            self.peak_chunks = chunks;
        }
    }
    #[inline]
    pub(super) fn fields(&self) -> [u64; 9] {
        [
            self.first_n,
            self.first_ns,
            self.first_chunks,
            self.stolen_n,
            self.stolen_ns,
            self.stolen_chunks,
            self.peak_order,
            self.peak_ns,
            self.peak_chunks,
        ]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off_is_default_and_bounds_are_explicit() {
        for raw in [
            None,
            Some("0"),
            Some("5001"),
            Some("-1"),
            Some("on"),
            Some("18446744073709551615"),
        ] {
            assert_eq!(parse(raw), 0)
        }
        assert_eq!(parse(Some(" 15 ")), 15000);
        assert_eq!(parse(Some("5000")), 5000000);
    }
    #[test]
    fn no_initial_claim_is_distinct_from_first_steal() {
        let mut b = Batch::default();
        assert_eq!(b.fields(), [0; 9]);
        b.record(false, 9, 0);
        assert_eq!(b.fields(), [0, 0, 0, 1, 0, 9, 1, 0, 9]);
    }
    #[test]
    fn keep_peak_and_its_own_weight_not_largest_weight() {
        let mut b = Batch::default();
        b.record(true, 200, 7);
        b.record(false, 5, 50);
        b.record(false, 8, 50);
        assert_eq!(b.fields(), [1, 7, 200, 2, 100, 13, 2, 50, 5]);
    }
    #[test]
    fn generated_batches_conserve_totals_and_identity() {
        for size in 1..129u64 {
            for has_first in [true, false] {
                let mut b = Batch::default();
                let mut v = vec![];
                for i in 0..size {
                    let ns = (i * 371 + size * 5) % 109;
                    let chunks = i % 33;
                    b.record(i == 0 && has_first, chunks, ns);
                    v.push((ns, chunks));
                }
                let top = v.iter().map(|z| z.0).max().unwrap();
                let pos = v.iter().position(|z| z.0 == top).unwrap();
                assert_eq!(
                    (b.peak_order, b.peak_ns, b.peak_chunks),
                    (pos as u64 + 1, top, v[pos].1)
                );
                assert_eq!(b.first_n + b.stolen_n, size);
                assert_eq!(b.first_ns + b.stolen_ns, v.iter().map(|z| z.0).sum::<u64>());
                assert_eq!(
                    b.first_chunks + b.stolen_chunks,
                    v.iter().map(|z| z.1).sum::<u64>()
                );
            }
        }
    }
}
