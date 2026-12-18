//! C27 isolated WSI probe. The hot path does not request, poll or wait
//! for GPU work. C++ resolves the old pair after the normal slot fence.
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

unsafe extern "C" {
    fn hv_c27(ctx: *mut c_void, values: *mut u64, len: usize) -> i32;
    fn hv_qpc27() -> u64;
}
const N: usize = 28;
fn qpc() -> u64 {
    // SAFETY: no inputs or side effects.
    unsafe { hv_qpc27() }
}
pub(super) struct Probe {
    owner: u64,
    pub(super) row: [u64; N],
    issued: u64,
    pub(super) bad: u64,
}
fn valid(r: &[u64; N], issued: u64) -> bool {
    if issued <= 3 {
        return r[0] == 0;
    }
    let ordered = [17, 18, 19, 20, 4, 5, 6, 7, 8, 9, 10].map(|i| r[i]);
    r[0] == issued - 3 && r[3] == (r[0] - 1) % 3 && r[15] == 0
        && r[23] > 0 && ordered[0] != 0 && ordered.windows(2).all(|p| p[0] <= p[1])
}
impl Probe {
    pub(super) fn open(handle: NonNull<c_void>) -> Option<Self> {
        if std::env::var("LARP_HNH_C27_VK_TIMING").as_deref() != Ok("1") {
            return None;
        }
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut p = Self { owner: NEXT.fetch_add(1, Relaxed), row: [0; N], issued: 0, bad: 0 };
        if !p.snapshot(handle) {
            tracing::warn!("hnh c27 Vulkan timing ABI unavailable");
            return None;
        }
        let a = &p.row;
        tracing::info!(owner=p.owner, valid_bits=a[21], period_ps=a[22], qpc_hz=a[23],
                       reason=a[24], "hnh c27 vk clock");
        Some(p)
    }
    fn snapshot(&mut self, handle: NonNull<c_void>) -> bool {
        // SAFETY: live bridge, exclusive presenter, fixed word count checked by C++.
        unsafe { hv_c27(handle.as_ptr(), self.row.as_mut_ptr(), N) == 1 }
    }
    pub(super) fn begin(&mut self) {
        self.row[17] = qpc();
    }
    pub(super) fn acquired(&mut self) {
        self.row[18] = qpc();
    }
    pub(super) fn packed(&mut self) {
        self.row[19] = qpc();
    }
    pub(super) fn before_signal(&mut self) {
        self.row[1] = crate::queue::presented();
        self.row[2] = crate::frame::current();
        self.row[20] = qpc();
    }
    pub(super) fn after(&mut self, handle: NonNull<c_void>) {
        self.issued += 1;
        if !self.snapshot(handle) {
            self.bad += 1;
            return;
        }
        let r = &self.row;
        if r[24] != 0 && r[0] == 0 {return;}
        let consistent = valid(r, self.issued);
        if !consistent {self.bad += 1;}
        if r[0] == 0 {return;}
        // Relative GPU ticks and QPC intentionally remain separate.
        tracing::info!(owner=self.owner, serial=r[0], presented=r[1], frame=r[2], slot=r[3],
            back_qpc=r[17], acquired_qpc=r[18], packed_qpc=r[19], signal_call_qpc=r[20],
            slot_qpc=r[4], ready_qpc=r[5], wsi_qpc=r[6], submit_qpc=r[7], submitted_qpc=r[8],
            present_qpc=r[9], returned_qpc=r[10], vk_result=r[11] as i64,
            first_tick=r[12], last_tick=r[13], transfer_ns=r[14], status=r[15],
            blit=r[16], consistent, "hnh c27 vk resolved");
    }
    pub(super) fn finish(&self) {
        tracing::info!(owner=self.owner, issued=self.issued, bad=self.bad, reason=self.row[24],
            samples=self.row[25], rejected=self.row[26], pending=self.row[27], "hnh c27 vk end");
    }
}

#[test]
fn c27_no_early_recycled_or_reordered_rows() {
    let mut r = [0; N];
    for n in 1..=3 {assert!(valid(&r,n));}
    assert!(!valid(&r,4));
    r[0]=1;
    r[23]=10_000_000;
    for (i,j) in [17,18,19,20,4,5,6,7,8,9,10].into_iter().enumerate(){r[j]=i as u64+1;}
    assert!(valid(&r,4));
    assert!(!valid(&r,5));
    r[3]=1;
    assert!(!valid(&r,4));
    r[0]=2;
    assert!(valid(&r,5));
    r[15]=1;
    assert!(!valid(&r,5));
    r[15]=0;
    r[9]=1;
    assert!(!valid(&r,5));
}
