//! C27: controls for isolated HNH tests. The main 26 comparisons keep their original code.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};
use std::time::Instant;

pub(super) const PREFIX: u8 = 1;
pub(super) const WEIGHT: u8 = 2;
pub(super) const SUMMARY: u8 = 4;
pub(super) const TIMESTAMPS: u8 = 8;
pub(super) const COUNT: u8 = 16;
pub(super) const DETACHED: u8 = 32;
const ALL: u8 = 63;

#[derive(Debug, Clone, Copy)]
struct Options {
    cpu: u8,
    gate: bool,
    direct: bool,
    trace: bool,
    prep29: bool,
}
fn select(cpu: bool, mask: Option<&str>) -> (u8, &'static str) {
    match mask {
        None => (if cpu { ALL } else { 0 }, "preset"),
        Some(s) if cpu && !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            match s.parse::<u8>() {
                Ok(n) if n <= ALL => (n, "mask"),
                _ => (0, "invalid_mask"),
            }
        }
        Some(_) if !cpu => (0, "standard"),
        _ => (0, "invalid_mask"),
    }
}
fn options() -> &'static Options {
    static O: OnceLock<Options> = OnceLock::new();
    O.get_or_init(||{
        let on=|key|std::env::var(key).as_deref()==Ok("1");
        let (cpu,source)=select(super::c26::lean(),std::env::var("LARP_HNH_C27_CPU_MASK").ok().as_deref());
        let gate=on("LARP_HNH_C27_BOUND") && super::c26::automatic();
        let direct=on("LARP_HNH_C27_PARTS");
        let trace=on("LARP_HNH_C27_GROUP_LOG");
        let requested=match std::env::var("LARP_HNH_C26_SUBMIT").as_deref() {
            Ok("off")=>"off", Ok("cpu")=>"cpu", Ok("auto")=>"auto",
            Err(_)=>"unset", _=>"invalid"
        };
        tracing::info!("hnh c27 controls requested={} cpu_mask={} origin={} bounded={} parts={} group_clock={}",requested,cpu,source,gate,direct,trace);
        // A single, unambiguous reading of the applied C27 flags. No per-frame log.
        let scan=on("LARP_HNH_C27_THIN_DRAIN");
        let wake=matches!(std::env::var("LARP_HNH_C27_DRAIN").as_deref(),Ok("filtre")|Ok("filtre+mesure"));
        let selected=match (requested,cpu,gate,scan,wake,direct){
            ("off",0,false,false,false,false)=>"off",
            ("cpu",ALL,false,false,false,false)=>"cpu",
            ("auto",ALL,false,false,false,false)=>"auto",
            ("cpu",ALL,false,true,false,false)=>"reprise",
            ("cpu",ALL,false,false,true,false)=>"reveil",
            ("auto",ALL,true,false,false,false)=>"borne",
            _=>"custom",
        };
        tracing::info!("hnh c27 applied={}",selected);
        let prep29 = on("LARP_HNH_C29_PREP");
        tracing::info!("hnh c29 prep enabled={} group_clock={}", prep29, trace);
        Options{cpu,gate,direct,trace,prep29}
    })
}
#[inline]
pub(super) fn enabled(bit: u8) -> bool {
    options().cpu & bit != 0
}
#[inline]
pub(super) fn direct() -> bool {
    options().direct
}
#[inline]
pub(super) fn prep29() -> bool {
    options().prep29
}
pub(super) fn bounded() -> bool {
    options().gate
}

static LATE: AtomicU64 = AtomicU64::new(0);
static ACCESS: AtomicU64 = AtomicU64::new(0);
static EARLY: AtomicU64 = AtomicU64::new(0);
static BASE: AtomicU64 = AtomicU64::new(0);
const STOP_US: u64 = 2500;

#[derive(PartialEq, Eq, Debug)]
enum Decision {
    Base,
    Early,
    Expired,
    Access,
    Join,
}
fn decide(
    auto: bool,
    age: u64,
    cap: bool,
    planning: u64,
    access: impl FnOnce() -> bool,
) -> Decision {
    if !auto {
        return Decision::Base;
    }
    if age < super::c26::LAG_US {
        return Decision::Early;
    }
    if cap {
        if age.saturating_add(planning) >= STOP_US {
            return Decision::Expired;
        }
        if access() {
            return Decision::Access;
        }
    }
    Decision::Join
}
pub(super) fn allow(auto: bool, age: u64, plan: Instant, access: impl FnOnce() -> bool) -> bool {
    let cap = bounded();
    let elapsed = if cap {
        plan.elapsed().as_micros().min(u64::MAX as u128) as u64
    } else {
        0
    };
    match decide(auto, age, cap, elapsed, access) {
        Decision::Join => return true,
        Decision::Base => {
            BASE.fetch_add(1, Relaxed);
        }
        Decision::Early => {
            EARLY.fetch_add(1, Relaxed);
        }
        Decision::Expired => {
            LATE.fetch_add(1, Relaxed);
        }
        Decision::Access => {
            ACCESS.fetch_add(1, Relaxed);
        }
    }
    false
}
pub(super) fn report() {
    crate::c29_flow::report();
    tracing::info!(
        "hnh c27 preserved cumulative base={} early={} late={} access={} stop_us={}",
        BASE.load(Relaxed),
        EARLY.load(Relaxed),
        LATE.load(Relaxed),
        ACCESS.load(Relaxed),
        STOP_US
    );
}

#[derive(Default)]
pub(super) struct GroupClock {
    call: u64,
    present: u64,
    frame: u64,
    planned: i64,
    before_lock: i64,
    locked: i64,
    source_groups: usize,
    join: bool,
}
fn qpc() -> i64 {
    let mut stamp = 0;
    // SAFETY: stamp is valid for one LARGE_INTEGER and the call never retains it.
    if unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut stamp) } == 0
    {
        0
    } else {
        stamp
    }
}
impl GroupClock {
    // Same QPC domain as planned and after_signal. Never request a stamp
    // without the bench-only group log. These are CPU milestones.
    #[inline]
    pub(super) fn stamp() -> i64 {
        if options().trace { qpc() } else { 0 }
    }

    pub(super) fn new(groups: usize, join: bool, before_lock: i64, locked: i64) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !options().trace {
            return Self::default();
        }
        Self {
            call: NEXT.fetch_add(1, Relaxed),
            present: crate::queue::presented(),
            frame: crate::frame::current(),
            planned: qpc(),
            before_lock,
            locked,
            source_groups: groups,
            join,
        }
    }
    pub(super) fn sent(
        &self,
        g: usize,
        first: Option<Instant>,
        last: Option<Instant>,
        now: Instant,
        queue: usize,
        number: u64,
        fence: u64,
    ) {
        if self.call == 0 {
            return;
        }
        let sent = qpc();
        let ago = |i: Option<Instant>| {
            i.and_then(|x| now.checked_duration_since(x))
                .map(|d| d.as_micros() as i64)
                .unwrap_or(-1)
        };
        tracing::info!(
            "hnh c27 split call={} before={} frame={} original={} merged={} group={} queue={} submission={} fence={} planned_qpc={} after_signal_qpc={} first_ready_age_us={} last_ready_age_us={} before_lock_qpc={} locked_qpc={}",
            self.call,
            self.present,
            self.frame,
            self.source_groups,
            self.join,
            g,
            queue,
            number,
            fence,
            self.planned,
            sent,
            ago(first),
            ago(last),
            self.before_lock,
            self.locked
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c27_no_experiment_in_standard() {
        assert_eq!(select(false, None).0, 0);
        for n in 0..=255 {
            let s = n.to_string();
            assert_eq!(select(false, Some(&s)).0, 0);
            assert_eq!(select(true, Some(&s)).0, if n <= 63 { n } else { 0 });
        }
        for s in ["-1", "1 ", "+1", "∞", "", "300"] {
            assert_eq!(select(true, Some(s)).0, 0);
        }
        assert_eq!(select(true, None).0, 63);
    }
    #[test]
    fn c27_guard_budget_and_order() {
        for n in [0, 1499, 1500, 2400, 2499, 2500, u64::MAX] {
            assert_eq!(decide(false, n, true, 0, || panic!()), Decision::Base);
            assert_eq!(
                decide(true, n, false, 1000, || panic!()) == Decision::Join,
                n >= 1500
            );
        }
        assert_eq!(decide(true, 1500, true, 999, || false), Decision::Join);
        assert_eq!(decide(true, 1500, true, 999, || true), Decision::Access);
        assert_eq!(
            decide(true, 1500, true, 1000, || panic!()),
            Decision::Expired
        );
        assert_eq!(
            decide(true, u64::MAX, true, 10, || panic!()),
            Decision::Expired
        );
    }
}

// Exercises the production selectors in a fresh test process per case.
// No simulated frame times. All time-dependent expectations concern rejection.
#[test]
#[ignore = "run one process per isolated configuration"]
fn c27_matrix_actual_controls() {
    let val = |s: &str| std::env::var(s).expect("isolation matrix");
    let mask: u8 = val("HNH_B3_EXPECT_MASK").parse().unwrap();
    let policy = val("HNH_B3_EXPECT_POLICY");
    assert_eq!(super::c26::automatic(), policy != "aucun");
    assert_eq!(bounded(), policy == "borne");
    assert!(!direct());
    assert!(!options().trace);
    for bit in [PREFIX, WEIGHT, SUMMARY, TIMESTAMPS, COUNT, DETACHED] {
        assert_eq!(enabled(bit), mask & bit != 0);
    }
    let schedule = |age,conflict,elapsed|{
        let _scope = super::c26::enter(age);
        let mut cuts = vec![0,3,7,10];
        let stamp = Instant::now()-std::time::Duration::from_millis(elapsed);
        super::c26::schedule(&mut cuts,10,stamp,||conflict);
        cuts
    };
    let whole = vec![0,3,7,10];
    let joined = vec![0,3,10];
    assert_eq!(schedule(1499,false,0), whole);
    for cuts in [schedule(1500,true,0), schedule(1500,false,3), schedule(u64::MAX,false,0)] {
        assert_eq!(&cuts, if policy=="auto" {&joined} else {&whole});
    }
    if policy!="borne" {
        assert_eq!(schedule(1500,false,0), if policy=="auto" {joined} else {whole});
    } else {
        assert_eq!(decide(true,1500,true,999,||false),Decision::Join);
        assert_eq!(decide(true,1500,true,1000,||false),Decision::Expired);
    }
}



#[test]
fn c27_verified_candidat() {
    assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ends_with("1931-RC3/src/crates/larp-gpu"));
}

#[test]
fn c29_group_stamps_follow_the_bench_switch() {
    let pre = GroupClock::stamp();
    let locked = GroupClock::stamp();
    let clock = GroupClock::new(3, false, pre, locked);
    if options().trace {
        assert!(pre > 0 && pre <= locked && locked <= clock.planned);
        assert_eq!((clock.before_lock, clock.locked), (pre, locked));
    } else {
        assert_eq!((pre, locked, clock.call, clock.planned), (0, 0, 0, 0));
    }
    assert_eq!(prep29(), std::env::var("LARP_HNH_C29_PREP").as_deref()==Ok("1"));
}
