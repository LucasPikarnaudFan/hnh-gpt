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
            .unwrap_or(12)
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

// The banner is a 504-unit surface. Its two detached labels, narrow
// rail and optional pressure note leave the scene visible in the gaps.
// Regions share the same upload. No extra texture, pass or readback.
pub(super) fn windows(width:u32,height:u32)->[(u32,u32,u32,u32);4]{
    let edge=|v:u32| ((u64::from(width)*u64::from(v)+252)/504) as u32;
    let y=|v|edge(v).min(height);
    [(0,y(6),edge(218),y(38)),(edge(266),y(6),width,y(38)),
     (edge(12),y(42),edge(492),y(48)),(0,y(52),width,if height>y(64){y(81)}else{y(52)})]
}
pub(super) fn right(width:u32,panel:u32,inset:u32)->u32{
    width.saturating_sub(panel).saturating_sub(inset)
}
#[cfg(test)]
#[test]
fn banner_and_fps_fit(){
    for scale in 8..=96 {
        let px=|n:u32|(n*scale+8)/16;
        for extra in [false,true]{
            let w=px(504);
            let h=px(if extra{86}else{64});
            let cut=windows(w,h);
            assert!(cut[0].2<cut[1].0&&cut[0].3<cut[2].1);
            for (i,(x,t,r,b)) in cut.into_iter().enumerate(){
                assert!(x<r&&r<=w&&t<=b&&b<=h);
                assert_eq!(b>t,i!=3||extra);
            }
            assert_eq!(right(w+2*px(16),w,px(16)),px(16));
        }
    }
    assert_eq!(right(1920,380,16),1524);
    assert_eq!(right(100,300,16),0);
}
