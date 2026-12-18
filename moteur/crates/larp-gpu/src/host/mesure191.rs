//! GPT 191. Keep the ordered intervals before the percentile sort.
//! The regular slow-frame log remains readable by previous offline tools.
use std::fmt::Write as _;
const DETAIL_MIN_US: u32 = 49_950;

#[derive(Default)]
pub(super) struct Window {
    active: bool,
    first: u64,
    line: String,
}
impl Window {
    pub(super) fn from_env() -> Self {
        Self {
            active: std::env::var("HNH_GPT_EXP_WINDOW").as_deref()==Ok("1"),
            ..Default::default()
        }
    }

    #[inline]
    pub(super) fn short(&self, dt_us:u32) -> bool {
        self.active && dt_us < DETAIL_MIN_US
    }

    fn encode(&mut self, values: &[u32], extra: u64) {
        self.line.clear();
        let start = self.first;
        self.first += values.len() as u64;
        let _ = write!(self.line, "first={} count={} extra={} us=", start, values.len(), extra);
        for (i, &v) in values.iter().enumerate() {
            if i>0 {self.line.push(',');}
            let _=write!(self.line,"{v}");
        }
    }
    pub(super) fn close(&mut self, values:&[u32], extra:u64) {
        if self.active && !values.is_empty() {
            self.encode(values,extra);
            tracing::info!("hnh gpt191 intervals {}", self.line);
            if self.line.capacity()>65536 { self.line=String::new(); }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt191_full_detail_includes_rounded_boundary() {
        let w=Window {active:true,..Default::default()};
        assert!(w.short(49_949));
        for v in [49_950,50_000,99_999,100_000,u32::MAX] {assert!(!w.short(v));}
        assert!(!Window::default().short(20_001));
    }
    #[test]
    fn gpt191_order_and_reuse() {
        let mut w=Window {active:true,..Default::default()};
        let frames=[100_000,15_999,17_002,3_123_456,u32::MAX,0];
        w.encode(&frames,2);
        assert_eq!(w.line,"first=0 count=6 extra=2 us=100000,15999,17002,3123456,4294967295,0");
        let capacity=w.line.capacity();
        w.encode(&[11],0);
        assert_eq!(w.line,"first=6 count=1 extra=0 us=11");
        assert_eq!(w.line.capacity(),capacity);
        w.close(&[],0);
        assert_eq!(w.first,7);
    }
    #[test]
    fn gpt191_disabled_does_not_allocate() {
        let mut w=Window::default();
        w.close(&[30_000],0);
        assert_eq!(w.first,0);
        assert_eq!(w.line.capacity(),0);
    }
}
