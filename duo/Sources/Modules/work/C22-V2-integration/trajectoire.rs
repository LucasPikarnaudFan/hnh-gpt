// SPDX-License-Identifier: GPL-3.0-or-later
// HNH C22 V2, 2026-12-19. Adapted from the HNH coop-a / coop-b module
// crates/larp-hle/src/coop/ghost.rs (Step, Path::push, Path::at, lerp3).
// Position-only variant for synthetic inputs. No engine or network access.

use std::collections::VecDeque;

const KEEP_US: u64 = 4_000_000;
const MAX_SAMPLES: usize = 2_048;
const MAX_GAP_US: u64 = 250_000;
const MAX_JUMP_M: f64 = 8.0;

#[derive(Debug, Clone, Copy)]
struct Point {
    us: u64,
    pos: [f32; 3],
}

/// One participant, one monotonic clock in microseconds, coordinates in metres.
/// The caller handles clock alignment and any display delay.
#[derive(Debug)]
pub struct Trail {
    points: VecDeque<Point>,
}

impl Default for Trail {
    fn default() -> Self {
        Self::new()
    }
}

impl Trail {
    pub fn new() -> Self {
        Self {
            points: VecDeque::with_capacity(MAX_SAMPLES),
        }
    }

    /// False leaves the history unchanged, even for an invalid future point.
    pub fn push(&mut self, us: u64, pos: [f32; 3]) -> bool {
        if !pos.iter().all(|v| v.is_finite())
            || self.points.back().is_some_and(|last| us <= last.us)
        {
            return false;
        }
        while self.points.len() >= MAX_SAMPLES
            || self.points.front().is_some_and(|p| us - p.us > KEEP_US)
        {
            self.points.pop_front();
        }
        self.points.push_back(Point { us, pos });
        true
    }

    /// Sample at an already aligned target time. Never interpolate a jump or
    /// long gap. Hold the preceding point for at most 250 ms, then hide it.
    pub fn sample(&self, us: u64) -> Option<[f32; 3]> {
        let after = self.points.partition_point(|p| p.us <= us);
        let a = self.points.get(after.checked_sub(1)?)?;
        let age = us - a.us;
        if age > MAX_GAP_US {
            return None;
        }
        let Some(b) = self.points.get(after) else {
            return Some(a.pos);
        };
        let dt = b.us - a.us;
        if age == 0 || dt > MAX_GAP_US {
            return Some(a.pos);
        }
        // Compute in f64 so even extreme but finite f32 inputs remain finite.
        let delta: [f64; 3] =
            std::array::from_fn(|i| f64::from(b.pos[i]) - f64::from(a.pos[i]));
        let distance_sq: f64 = delta.iter().map(|d| d * d).sum();
        if distance_sq > MAX_JUMP_M * MAX_JUMP_M {
            return Some(a.pos);
        }
        let fraction = age as f64 / dt as f64;
        Some(std::array::from_fn(|i| {
            (f64::from(a.pos[i]) + delta[i] * fraction) as f32
        }))
    }

    /// Call on participant replacement, session restart or clock reset.
    pub fn clear(&mut self) {
        self.points.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolate_three_axes_at_target_time() {
        let mut trail = Trail::new();
        assert_eq!(trail.sample(0), None);
        assert!(trail.push(1_000_000, [-1., 1., 0.]));
        assert!(trail.push(1_100_000, [1., 5., -4.]));
        assert_eq!(trail.sample(999_999), None);
        assert_eq!(trail.sample(1_000_000), Some([-1., 1., 0.]));
        assert_eq!(trail.sample(1_025_000), Some([-0.5, 2., -1.]));
        assert_eq!(trail.sample(1_100_000), Some([1., 5., -4.]));
        assert_eq!(trail.sample(1_350_000), Some([1., 5., -4.]));
        assert_eq!(trail.sample(1_350_001), None);
    }

    #[test]
    fn late_duplicate_and_nonfinite_data_do_not_evict_points() {
        let mut trail = Trail::new();
        assert!(trail.push(10, [2.; 3]));
        assert!(!trail.push(9, [3.; 3]));
        assert!(!trail.push(10, [4.; 3]));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!trail.push(u64::MAX, [0., bad, 0.]));
        }
        assert!(trail.push(20, [4.; 3]));
        assert_eq!(trail.sample(15), Some([3.; 3]));
    }

    #[test]
    fn gaps_and_jumps_hold_then_expire_and_resume() {
        let mut trail = Trail::new();
        trail.push(0, [0.; 3]);
        trail.push(500_000, [1.; 3]);
        trail.push(600_000, [6.; 3]); // 5 m on each axis, over 8 m in 3D.
        assert_eq!(trail.sample(250_000), Some([0.; 3]));
        assert_eq!(trail.sample(250_001), None);
        assert_eq!(trail.sample(499_999), None);
        assert_eq!(trail.sample(550_000), Some([1.; 3]));
        assert_eq!(trail.sample(600_000), Some([6.; 3]));
        trail.push(850_000, [6., 6., 14.]);
        assert_eq!(trail.sample(725_000), Some([6., 6., 10.]));
    }

    #[test]
    fn preserve_hnh_replay_and_four_second_window() {
        let mut trail = Trail::new();
        for k in 0..=40 {
            trail.push(k * 100_000, [k as f32 * 0.15, 0., 10.]);
        }
        assert!(trail.sample(0).is_some());
        assert!((trail.sample(1_050_000).unwrap()[0] - 1.575).abs() < 1e-4);
        trail.push(4_000_001, [6., 0., 10.]);
        assert_eq!(trail.sample(0), None);
        assert!(trail.sample(100_000).is_some());
    }

    #[test]
    fn capacity_wrap_and_reset_do_not_mix_participants() {
        let mut trail = Trail::default();
        for i in 0..(3 * MAX_SAMPLES) {
            trail.push(i as u64, [i as f32, 0., 0.]);
        }
        assert_eq!(trail.points.len(), MAX_SAMPLES);
        let first = (2 * MAX_SAMPLES) as u64;
        assert!(trail.sample(first - 1).is_none());
        assert_eq!(trail.sample(first), Some([first as f32, 0., 0.]));
        trail.clear();
        assert!(trail.sample(first).is_none());
        assert!(trail.push(0, [7.; 3]));
        assert_eq!(trail.sample(0), Some([7.; 3]));
    }

    #[test]
    fn clock_and_position_extremes_remain_bounded() {
        let mut trail = Trail::new();
        trail.push(0, [0.; 3]);
        trail.push(u64::MAX - 2, [-f32::MAX; 3]);
        trail.push(u64::MAX, [f32::MAX; 3]);
        assert_eq!(trail.sample(0), None);
        assert_eq!(trail.sample(u64::MAX - 1), Some([-f32::MAX; 3]));
        assert_eq!(trail.sample(u64::MAX), Some([f32::MAX; 3]));
    }
}
