//! Under FEED, a single stripe needs no second lookup to commit its stamp.
//! Keep copy and direct marks independent, including for repeated notices.
use super::{SPAN, Verdict, may_write};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[inline]
pub(super) fn single(from: usize, to: usize) -> bool {
    from < to && from / SPAN == (to - 1) / SPAN
}

#[inline]
pub(super) fn commit(
    copy: &AtomicU64,
    direct: &AtomicU64,
    finished: u64,
    cut: u64,
    totals: &mut (u64, u64),
) -> Verdict {
    let c = copy.load(Relaxed);
    let d = direct.load(Relaxed);
    if !may_write(c, d, finished, cut) {
        return if c > finished {
            Verdict::CopyPending
        } else {
            Verdict::InFlight
        };
    }
    // Only the mark is monotone. Neither the payload nor its synchronization
    // can be skipped. This is the only stripe, hence no late rejection.
    totals.0 += 1;
    if d > cut {
        totals.1 += 1;
    } else {
        direct.fetch_max(cut + 1, Relaxed);
    }
    Verdict::InPlace
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_upload_boundaries() {
        assert!(single(0, SPAN));
        assert!(single(SPAN, SPAN + 1));
        assert!(!single(SPAN - 1, SPAN + 1));
        assert!(!single(0, 0));
    }
    #[test]
    fn c29_upload_equivalence() {
        for cut in 0..8 {
            for done in 0..=cut {
                for c in [0, done, done + 1, cut, u64::MAX] {
                    for d in [0, done, done + 1, cut, cut + 1, cut + 2] {
                        let stamp = AtomicU64::new(d);
                        let mut stats = (0, 0);
                        let got = commit(&AtomicU64::new(c), &stamp, done, cut, &mut stats);
                        let ok = may_write(c, d, done, cut);
                        let expected = if ok {
                            Verdict::InPlace
                        } else if c > done {
                            Verdict::CopyPending
                        } else {
                            Verdict::InFlight
                        };
                        assert_eq!(got, expected);
                        assert_eq!(stamp.load(Relaxed), if ok { d.max(cut + 1) } else { d });
                        assert_eq!(stats, (ok as u64, (ok && d > cut) as u64));
                    }
                }
            }
        }
    }
    #[test]
    fn c29_upload_recheck_every_notice() {
        let c = AtomicU64::new(0);
        let d = AtomicU64::new(0);
        let mut stats = (0, 0);
        assert_eq!(commit(&c, &d, 0, 1, &mut stats), Verdict::InPlace);
        assert_eq!(commit(&c, &d, 0, 1, &mut stats), Verdict::InPlace);
        c.store(u64::MAX, Relaxed);
        assert_eq!(commit(&c, &d, 0, 1, &mut stats), Verdict::CopyPending);
        c.store(1, Relaxed);
        assert_eq!(commit(&c, &d, 1, 2, &mut stats), Verdict::InFlight);
        assert_eq!(commit(&c, &d, 2, 2, &mut stats), Verdict::InPlace);
        assert_eq!(stats, (3, 1));
        assert_eq!(d.load(Relaxed), 3);
    }
}
