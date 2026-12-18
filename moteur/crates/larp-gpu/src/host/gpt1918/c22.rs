//! C22. One native presentation owner per window, shared-image mode only.
//! The application thread and the FSR pacer use the same hv_begin/pack/show.
//! A copied FsrOutput is a revocable endpoint, not another native owner.
use super::{DXGI_FORMAT, HWND, Host, ID3D12GraphicsCommandList, ID3D12Resource, Native};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        [
            "LARP_HNH_C22_VK_FSR",
            "HNH_GPT_1918_VULKAN",
            "HNH_GPT_1919_IMAGE",
            "HNH_GPT_C21_SCHEMA",
        ]
        .iter()
        .all(|k| std::env::var(k).as_deref() == Ok("1"))
    })
}

pub(super) fn selected() -> bool {
    enabled() && crate::dlssfg::vulkan_fsr_compatible()
}

pub(super) fn permitted(format: i32, hdr: bool, selected: bool, conflict: bool) -> bool {
    selected && !conflict && super::suitable(format, hdr, false)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Idle,
    Plain,
    PlainRecorded,
    Fsr,
    FsrRecorded,
}

struct Slot {
    owner: Option<Native>,
    phase: Phase,
}

impl Slot {
    fn new(owner: Native) -> Self {
        Self {
            owner: Some(owner),
            phase: Phase::Idle,
        }
    }

    fn fail(&mut self, stage: &'static str, code: i32) {
        if let Some(owner) = &mut self.owner {
            owner.error(stage, code);
        }
    }

    fn begin(&mut self, fsr: bool) -> Option<ID3D12Resource> {
        if self.phase != Phase::Idle {
            tracing::warn!(fsr, phase=?self.phase, "hnh c22 Vulkan presentation already in progress, frame rejected");
            return None;
        }
        let owner = self.owner.as_mut()?;
        if owner.failed || owner.needs_copy() {
            return None;
        }
        let back = owner.back()?;
        self.phase = if fsr { Phase::Fsr } else { Phase::Plain };
        Some(back)
    }

    fn record(&mut self, list: &ID3D12GraphicsCommandList, fsr: bool) {
        let expected = if fsr { Phase::Fsr } else { Phase::Plain };
        if self.phase != expected {
            self.fail("c22 record out of sequence", 422);
            return;
        }
        if let Some(owner) = &mut self.owner {
            owner.record(list);
            self.phase = if fsr {
                Phase::FsrRecorded
            } else {
                Phase::PlainRecorded
            };
        }
    }

    fn show(&mut self, fsr: bool) -> bool {
        let expected = if fsr {
            Phase::FsrRecorded
        } else {
            Phase::PlainRecorded
        };
        if self.phase != expected {
            self.fail("c22 presentation without a complete list", 423);
            return false;
        }
        self.phase = Phase::Idle;
        // The native side consumes its acquisition even if WSI returns
        // 401 (out of date). No second show, no success counted for 401.
        self.owner.as_mut().is_some_and(|owner| owner.show())
    }
}

#[derive(Clone)]
pub(crate) struct FsrOutput(Arc<Mutex<Slot>>);

impl FsrOutput {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.0.lock().unwrap_or_else(|e| {
            let mut slot = e.into_inner();
            slot.fail("c22 presentation owner poisoned", 424);
            slot
        })
    }

    /// The guard stays held across recording and Host::run_own, up to
    /// queue submission and Vulkan presentation. Never enter Host::presenter
    /// or take PRESENTING while holding it. The pacer already holds PRESENTING.
    pub(crate) fn begin(&self) -> Option<FsrFrame<'_>> {
        let mut slot = self.lock();
        let back = slot.begin(true)?;
        Some(FsrFrame {
            slot,
            back,
            complete: false,
        })
    }
}

/// No lifetime extension outside one acquire/submit/show pair.
pub(crate) struct FsrFrame<'a> {
    slot: MutexGuard<'a, Slot>,
    back: ID3D12Resource,
    complete: bool,
}
impl FsrFrame<'_> {
    pub(crate) fn back(&self) -> &ID3D12Resource {
        &self.back
    }

    /// Call once after the target is back in PRESENT (COMMON) on the list.
    /// The image path uses hv_pack only to mark native recording complete.
    pub(crate) fn record(&mut self, list: &ID3D12GraphicsCommandList) {
        self.slot.record(list, true);
    }

    /// Consume the lease only after run_own successfully queued the list.
    pub(crate) fn show(mut self) -> bool {
        self.complete = true;
        self.slot.show(true)
    }
}
impl Drop for FsrFrame<'_> {
    fn drop(&mut self) {
        if !self.complete {
            // hv_begin has no native cancel. Do not reuse the slot or call
            // hv_show for a failed recording. Host retires on next restart.
            self.slot.fail("c22 FSR list abandoned", 425);
        }
    }
}

enum Route {
    Legacy(Native),
    Image(FsrOutput),
}
pub(crate) struct Hybrid(Route);

impl Hybrid {
    pub(crate) fn open(
        host: &Host,
        hwnd: HWND,
        w: u32,
        h: u32,
        fmt: DXGI_FORMAT,
        no_tear: bool,
    ) -> Option<Self> {
        let native = Native::open(host, hwnd, w, h, fmt, no_tear)?;
        if enabled() && !native.needs_copy() {
            tracing::info!(
                "hnh c22 Vulkan shared-image endpoint ready, FSR generation not yet confirmed"
            );
            Some(Self(Route::Image(FsrOutput(Arc::new(Mutex::new(
                Slot::new(native),
            ))))))
        } else {
            // If shared image import failed while generation was off, the
            // legacy buffer path can still run until FSR is requested.
            Some(Self(Route::Legacy(native)))
        }
    }
    pub(crate) fn sl_inputs(&self,list:&ID3D12GraphicsCommandList, images:[&ID3D12Resource;3], frame:u64)->i32 {
        use windows::core::Interface;
        use std::ffi::c_void;
        unsafe extern "C" {
            fn hv_sl_inputs(bridge:*mut c_void,list:*mut c_void, depth:*mut c_void,motion:*mut c_void,color:*mut c_void,frame:u64)->i32;
        }
        let Route::Image(output)=&self.0 else {return -1};
        let slot=output.lock();
        if slot.phase!=Phase::Plain {return -2;}
        let Some(native)=slot.owner.as_ref() else {return -3;};
        let [d,m,h]=images.map(|r|r.as_raw());
        // SAFETY: slot's active lease covers the call and the list is open.
        unsafe{hv_sl_inputs(native.handle.as_ptr(),list.as_raw(),d,m,h,frame)}
    }
    pub(crate) fn fsr_output(&self) -> Option<FsrOutput> {
        match &self.0 {
            Route::Legacy(_) => None,
            Route::Image(output) => Some(output.clone()),
        }
    }
    pub(crate) fn restart(&self, fmt: DXGI_FORMAT) -> bool {
        match &self.0 {
            Route::Legacy(native) => {
                if native.needs_copy() && selected() {
                    tracing::warn!(
                        "hnh c22 FSR requires a shared image, retiring the buffer presenter"
                    );
                    return true;
                }
                native.restart(fmt)
            }
            Route::Image(output) => {
                // All provider checks happen before the native lock. Never
                // invert the pacer's PRESENTING -> output lock order.
                let allowed = super::compatible(fmt);
                let vsync = super::super::vsync_requested();
                let mut slot = output.lock();
                if slot.phase != Phase::Idle {
                    slot.fail("c22 interrupted Vulkan frame", 426);
                }
                !allowed
                    || slot
                        .owner
                        .as_ref()
                        .is_none_or(|n| n.failed || n.vsync != vsync)
            }
        }
    }
    pub(crate) fn back(&mut self) -> Option<ID3D12Resource> {
        match &mut self.0 {
            Route::Legacy(native) => native.back(),
            Route::Image(output) => output.lock().begin(false),
        }
    }
    pub(crate) fn needs_copy(&self) -> bool {
        match &self.0 {
            Route::Legacy(native) => native.needs_copy(),
            Route::Image(_) => false,
        }
    }
    pub(crate) fn record(&mut self, list: &ID3D12GraphicsCommandList) {
        match &mut self.0 {
            Route::Legacy(native) => native.record(list),
            Route::Image(output) => output.lock().record(list, false),
        }
    }
    pub(crate) fn show(&mut self) -> bool {
        match &mut self.0 {
            Route::Legacy(native) => native.show(),
            Route::Image(output) => output.lock().show(false),
        }
    }
}

impl Drop for Hybrid {
    fn drop(&mut self) {
        if let Route::Image(output) = &self.0 {
            // Host must drain its own flights and dlssfg::before_resize()
            // first. Any in-progress lease finishes under the lock. All
            // outstanding pacer endpoints subsequently see None, even when
            // another WSI has been started on this window.
            let retired = output.lock().owner.take();
            drop(retired);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c22_shared_image_sdr_and_exclusive() {
        for fmt in [0, 10, 24, 28, 87, 91] {
            for mask in 0..8 {
                assert_eq!(
                    permitted(fmt, mask & 1 != 0, mask & 2 != 0, mask & 4 != 0),
                    matches!(fmt, 24 | 28 | 87) && mask == 2
                );
            }
        }
    }
    #[test]
    fn c22_endpoint_has_no_alias_to_retired_owner() {
        let out = FsrOutput(Arc::new(Mutex::new(Slot {
            owner: None,
            phase: Phase::Idle,
        })));
        let old = out.clone();
        let paused = std::thread::spawn(move || old.begin().is_none());
        assert!(out.begin().is_none());
        assert!(paused.join().unwrap());
    }
}

#[cfg(test)]
mod hardware;
