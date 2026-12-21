// SPDX-License-Identifier: GPL-3.0-or-later
// Applies once at creation, not in the draw loop. Descriptors alone cannot
// identify roads. A repeating, linearly sampled material with a mip chain
// is eligible. No comparison, min/max, mip-0-only, clamped or point taps.
pub(crate) fn choose(filter:i32,u:i32,v:i32,lo:f32,hi:f32,bias:f32,existing:u32,requested:u32)
    -> Option<(u32,f32)> {
    if !matches!(requested,4|8|16) || !matches!(filter,0x15|0x55)
        || !matches!(u,1|2) || !matches!(v,1|2) || !lo.is_finite()
        || !hi.is_finite() || hi-lo<2.0 || !bias.is_finite()
        || !(-16.0..16.0).contains(&bias) {
        return None;
    }
    let old = if filter==0x55 { existing.clamp(1,16) } else { 1 };
    let strength = old.max(requested);
    // Soften very sharp input biases without adding a second oversharpening
    // step or pushing already soft material toward coarser levels.
    let delta = if requested==16 {0.5} else {0.25};
    let adjusted = if bias<0.125 { (bias+delta).min(0.125) } else {bias};
    Some((strength,adjusted))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn exact_filters_only() {
        for f in 0..512 {
            let yes=choose(f,1,1,0.,20.,0.,1,8).is_some();
            assert_eq!(yes,f==0x15||f==0x55);
        }
    }
    #[test] fn address_and_range() {
        for u in 0..=5 {for v in 0..=5 {
            assert_eq!(choose(0x15,u,v,0.,12.,0.,1,4).is_some(),(1..=2).contains(&u)&&(1..=2).contains(&v));
        }}
        for (lo,hi) in [(0.,0.),(0.,1.),(4.,2.),(f32::NAN,3.),(0.,f32::INFINITY)] {
            assert!(choose(0x55,1,1,lo,hi,0.,1,4).is_none());
        }
    }
    #[test] fn keep_user_quality_and_bounds() {
        assert_eq!(choose(0x55,1,2,0.,20.,0.4,16,4),Some((16,0.4)));
        assert_eq!(choose(0x15,2,1,0.,20.,-1.,1,8),Some((8,-0.75)));
        assert_eq!(choose(0x55,1,1,0.,20.,-1.,2,16),Some((16,-0.5)));
        assert_eq!(choose(0x15,1,1,0.,20.,0.,1,8),Some((8,0.125)));
        for a in [0,1,2,3,7,32]{ assert!(choose(0x15,1,1,0.,20.,0.,1,a).is_none()); }
        for b in [f32::NAN,f32::INFINITY,-17.,20.]{ assert!(choose(0x15,1,1,0.,20.,b,1,8).is_none()); }
    }
}
