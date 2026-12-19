//! Same presenting thread only. No allocations or queue operations per submission.
//! Durations in microseconds, at most eight named ranks and one overflow rank.
//! The observer never waits for a worker or for a timestamp on the GPU.
const BINS: usize = 9;
#[derive(Default, Debug)]
pub(super) struct Window {
    pub frames: u64,
    pub rejected: u64,
    pub calls: u64,
    pub wall: u64,
    pub present: u64,
    pub before: u64,
    pub inside: u64,
    pub between: u64,
    pub after: u64,
    pub over_60: u64,
    pub over_30: u64,
    pub ge100: u64,
    pub peak: u64,
    pub worst_between: u64,
    pub worst_call: u64,
    pub by_rank: [u64; BINS],
    pub gaps: [u64; BINS],
    pub counts: [u64; BINS],
}
#[derive(Default, Debug)]
pub(super) struct Split {
    opened: Option<u64>,
    returned: Option<u64>,
    n: u64,
    bad: bool,
    max_between: u64,
    max_call: u64,
    inside: [u64; BINS],
    gaps: [u64; BINS],
    counts: [u64; BINS],
}
fn rank(i: u64) -> usize {
    i.min((BINS - 1) as u64) as usize
}
impl Split {
    pub fn enter(&mut self, now: u64) {
        if self.bad || self.opened.is_some() {
            self.bad = true;
            return;
        }
        if let Some(last) = self.returned {
            let Some(delta) = now.checked_sub(last) else {
                self.bad = true;
                return;
            };
            // Gap after the previous submission. The first leading gap is separate.
            self.gaps[rank(self.n - 1)] += delta;
            self.max_between = self.max_between.max(delta);
        }
        self.opened = Some(now);
    }
    pub fn leave(&mut self, now: u64) {
        let Some(length) = self.opened.take().and_then(|start| now.checked_sub(start)) else {
            self.bad = true;
            return;
        };
        if self.bad {
            return;
        }
        let bin = rank(self.n);
        self.inside[bin] += length;
        self.counts[bin] += 1;
        self.max_call = self.max_call.max(length);
        self.n += 1;
        self.returned = Some(now);
    }
    // Called with already validated present <= exit <= first <= last <= next.
    pub fn finish(self, bounds: [u64; 5], calls: u64, stats: &mut Window) {
        let [start, exit, first, last, end] = bounds;
        let returned = self.returned.unwrap_or_default();
        if self.bad
            || self.opened.is_some()
            || self.n == 0
            || self.n != calls
            || returned < last
            || returned > end
            || bounds.windows(2).any(|p| p[0] > p[1])
        {
            stats.rejected += 1;
            return;
        }
        let inside = self.inside.iter().sum::<u64>();
        let between = self.gaps.iter().sum::<u64>();
        if inside.checked_add(between) != Some(returned - first) {
            stats.rejected += 1;
            return;
        }
        let wall = end - start;
        stats.frames += 1;
        stats.calls += calls;
        stats.wall += wall;
        stats.present += exit - start;
        stats.before += first - exit;
        stats.inside += inside;
        stats.between += between;
        stats.after += end - returned;
        stats.over_60 += u64::from(wall > 1_000_000 / 60);
        stats.over_30 += u64::from(wall > 1_000_000 / 30);
        stats.ge100 += u64::from(wall >= 100_000);
        stats.peak = stats.peak.max(wall);
        stats.worst_between = stats.worst_between.max(self.max_between);
        stats.worst_call = stats.worst_call.max(self.max_call);
        for i in 0..BINS {
            stats.by_rank[i] += self.inside[i];
            stats.gaps[i] += self.gaps[i];
            stats.counts[i] += self.counts[i];
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c30_split_telescope_and_ranks() {
        let mut v = Window::default();
        for n in 1..=64u64 {
            let mut s = Split::default();
            let start = n * 100_000;
            let first = start + 180;
            for k in 0..n {
                let t = first + 30 * k;
                s.enter(t);
                s.leave(t + 9);
            }
            let last = first + (n - 1) * 30;
            s.finish([start, start + 100, first, last, last + 11], n, &mut v);
        }
        assert_eq!((v.frames, v.calls, v.rejected), (64, 2080, 0));
        assert_eq!(v.counts[..8], [64, 63, 62, 61, 60, 59, 58, 57]);
        assert_eq!(v.counts[8], 1596);
        assert_eq!(v.gaps[0], 63 * 21);
        assert_eq!(v.inside, 2080 * 9);
        assert_eq!(v.between, (2080 - 64) * 21);
        assert_eq!(v.after, 64 * 2);
        assert_eq!(
            v.wall,
            v.before + v.present + v.inside + v.between + v.after
        );
        assert_eq!((v.worst_call, v.worst_between), (9, 21));
    }
    #[test]
    fn c30_split_rejects_reentrancy_missing_return_and_clock_regression() {
        let mut v = Window::default();
        let mut s = Split::default();
        s.enter(4);
        s.enter(5);
        s.leave(6);
        s.leave(7);
        s.finish([1, 2, 4, 5, 9], 2, &mut v);
        let mut s = Split::default();
        s.enter(4);
        s.finish([1, 2, 4, 4, 9], 1, &mut v);
        let mut s = Split::default();
        s.enter(4);
        s.leave(3);
        s.finish([1, 2, 4, 4, 9], 1, &mut v);
        let mut s = Split::default();
        s.enter(4);
        s.leave(7);
        s.enter(6);
        s.leave(8);
        s.finish([1, 2, 4, 6, 9], 2, &mut v);
        let mut s = Split::default();
        s.enter(4);
        s.leave(8);
        s.finish([1, 2, 4, 4, 7], 1, &mut v);
        assert_eq!((v.rejected, v.frames, v.inside, v.wall), (5, 0, 0, 0));
    }
    #[test]
    fn c30_split_thresholds_and_zero_duration_call() {
        let mut v = Window::default();
        for end in [16666, 16667, 33333, 33334, 99999, 100000] {
            let mut s = Split::default();
            s.enter(5);
            s.leave(5);
            s.finish([0, 5, 5, 5, end], 1, &mut v);
        }
        assert_eq!((v.over_60, v.over_30, v.ge100, v.peak), (5, 3, 1, 100000));
        assert_eq!((v.frames, v.rejected, v.inside), (6, 0, 0));
    }
}
