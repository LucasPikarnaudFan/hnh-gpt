//! C27 isolated trial. All mutable fields are protected by the existing LINE.
//! Flags are conservative: a spurious wake or timeout may leave a stale true.
//! The sole worker consumes flags only when the old predicate requests a wake.
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode { Original, Measure, Filter, Both }
impl Mode {
    fn parse(v: Option<&str>) -> Self {
        match v {
            Some("mesure") => Self::Measure,
            Some("filtre") => Self::Filter,
            Some("filtre+mesure") => Self::Both,
            _ => Self::Original,
        }
    }
    pub(super) fn track(self) -> bool { self != Self::Original }
    pub(super) fn measure(self) -> bool { matches!(self, Self::Measure | Self::Both) }
    pub(super) fn filter(self) -> bool { matches!(self, Self::Filter | Self::Both) }
}
#[inline]
pub(super) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| Mode::parse(std::env::var("LARP_HNH_C27_DRAIN").ok().as_deref()))
}

pub(super) struct Channels {
    pub(super) sleeping: bool,
    pub(super) ran: bool,
    pub(super) address: bool,
    pub(super) stats: [u64; 6],
}
impl Channels {
    pub(super) const fn new() -> Self {
        Self { sleeping: false, ran: false, address: false, stats: [0; 6] }
    }
    #[inline]
    fn permit(&mut self, policy: Mode, index: usize, armed: bool) -> bool {
        if policy.measure() {
            self.stats[index] = self.stats[index].saturating_add(1);
            if !armed {
                self.stats[index+1] = self.stats[index+1].saturating_add(1);
            }
        }
        armed || !policy.filter()
    }
    #[inline]
    pub(super) fn given(&mut self, policy: Mode) -> bool {
        self.permit(policy, 0, self.sleeping)
    }
    #[inline]
    pub(super) fn completion(&mut self, policy: Mode, notify: bool, direct: bool) -> (bool,bool) {
        if !notify { return (false,false); }
        if !policy.track() { return (true,true); }
        let ran = std::mem::take(&mut self.ran);
        let address = std::mem::take(&mut self.address);
        let ran = self.permit(policy, 2, ran);
        // Original notify() would be a no-op when direct is false.
        let addr = !direct || self.permit(policy, 4, address);
        (addr, ran)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c27_drain_inactive_by_default() {
        for s in [None, Some(""), Some("1"), Some("filtre "), Some("on")] {
            assert_eq!(Mode::parse(s), Mode::Original);
        }
        let mut c = Channels::new();
        assert!(c.given(Mode::Original));
        assert_eq!(c.completion(Mode::Original,true,true),(true,true));
        assert_eq!(c.stats,[0;6]);
    }
    #[test]
    fn c27_drain_no_early_consumption() {
        for mode in [Mode::Filter,Mode::Both,Mode::Measure] {
            for arms in 0..8 {
                let mut c = Channels::new();
                c.sleeping = arms & 1 != 0;
                c.ran = arms & 2 != 0;
                c.address = arms & 4 != 0;
                assert_eq!(c.given(mode),!mode.filter() || arms & 1 != 0);
                assert_eq!(c.completion(mode,false,true),(false,false));
                assert_eq!(c.completion(mode,true,true),(!mode.filter() || arms & 4 != 0,!mode.filter() || arms & 2 != 0));
                assert!(!c.ran && !c.address);
                if mode.measure() {
                    assert_eq!(c.stats,[1,u64::from(arms&1==0),1,u64::from(arms&2==0),1,u64::from(arms&4==0)]);
                } else {
                    assert_eq!(c.stats,[0;6]);
                }
            }
        }
    }
}
