//! Vertical inset of the F9 panel, in output pixels. No change to other panels.
use std::sync::OnceLock;

fn position(height: u32, panel: u32, inset: u32, percent: u32) -> u32 {
    let extra = (u64::from(height) * u64::from(percent.min(35)) + 50) / 100;
    let limit = height.saturating_sub(panel).saturating_sub(inset).max(inset);
    inset.saturating_add(extra as u32).min(limit)
}

pub(super) fn origin(height: u32, panel: u32, inset: u32) -> u32 {
    static OFFSET: OnceLock<u32> = OnceLock::new();
    let percent = OFFSET.get_or_init(|| {
        std::env::var("LARP_HNH_FPS_Y_PERCENT")
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .filter(|&v| v <= 35)
            .unwrap_or(0)
    });
    position(height, panel, inset, *percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_resolutions() {
        assert_eq!(position(1080, 100, 12, 12), 142);
        assert_eq!(position(1440, 134, 16, 12), 189);
        assert_eq!(position(2160, 200, 24, 12), 283);
        assert_eq!(position(1080, 100, 12, 0), 12);
        assert_eq!(position(720, 700, 10, 12), 10);
    }

    #[test]
    fn large_panels_remain_in_frame() {
        for height in [480, 720, 1080, 1440, 2160, 4320] {
            for inset in [1, 8, 12, 16, 24, 32] {
                for h in 1..=height - inset {
                    for requested in [0, 12, 20, 35, u32::MAX] {
                        let y = position(height, h, inset, requested);
                        assert!(y >= inset && y + h <= height);
                    }
                }
            }
        }
    }
}
