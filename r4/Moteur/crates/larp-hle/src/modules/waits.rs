//! The title's `Sleep`, passed to the host with the call's place in the
//! title noted for the frame's waits (`larp_gpu::framewaits`): its
//! polls sleep where its render thread ends a frame and where one of its
//! pools has run out, and only the place tells those apart.
#![allow(non_snake_case)]

use super::apu::workers;
use crate::{HleExport, HleModule, hle_export, runtime};
use larp_gpu::hnh_chemin;

/// `Sleep(ms)`: the return address is the place, and it is on the stack
/// only here, before any frame of ours.
#[unsafe(naked)]
extern "system" fn Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from::<false>)
}

// Choose the entry point when registering imports. Regular Sleep calls
// have no audio bookkeeping, TLS lookups or extra timing checks.
#[unsafe(naked)]
extern "system" fn timed_Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from::<true>)
}

/// `Sleep(ms)` called from `caller`.
extern "system" fn sleep_from<const TIMED: bool>(ms: u32, caller: usize) {
    // An offset past the image's end is a caller above the title, and
    // reads as one.
    let place = runtime::main_image()
        .and_then(|base| caller.checked_sub(base))
        .unwrap_or(0);
    // HNH, G0 (`LARP_HNH_SONDE_CHARGEMENTS`): timed by the loading probe
    // when it is the `Sleep` of a loop polling a DirectStorage status entry.
    let sleep = || {
        larp_gpu::hnh_chargements::sommeil(|| {
            // SAFETY: plain wait.
            hnh_chemin::sommeil(ms, || unsafe { windows_sys::Win32::System::Threading::Sleep(ms) })
        })
    };
    larp_gpu::framewaits::title_sleep(place, ms, || {
        if TIMED {
            workers::timed_sleep(place, ms, sleep);
        } else {
            sleep();
        }
    });
}

/// HNH (`LARP_HNH_CHEMIN`): the title's own waits and signals, passed as they are to the
/// host and noted while the probe's window is open. In place of the host's functions only
/// when the probe is asked for ([`chemin`]).
extern "system" fn wait_one(object: usize, ms: u32) -> u32 {
    // SAFETY: the title's call, with its own arguments.
    hnh_chemin::attente(object, ms, || unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(object as _, ms) })
}

extern "system" fn wait_one_ex(object: usize, ms: u32, alertable: i32) -> u32 {
    // SAFETY: as above.
    hnh_chemin::attente(object, ms, || unsafe {
        windows_sys::Win32::System::Threading::WaitForSingleObjectEx(object as _, ms, alertable)
    })
}

extern "system" fn wait_many(count: u32, objects: *const usize, all: i32, ms: u32) -> u32 {
    // SAFETY: as above.
    hnh_chemin::attente(0, ms, || unsafe {
        windows_sys::Win32::System::Threading::WaitForMultipleObjects(count, objects.cast(), all, ms)
    })
}

extern "system" fn release_semaphore(object: usize, count: i32, previous: *mut i32) -> i32 {
    hnh_chemin::reveil(object);
    // SAFETY: as above.
    unsafe { windows_sys::Win32::System::Threading::ReleaseSemaphore(object as _, count, previous) }
}

extern "system" fn set_event(object: usize) -> i32 {
    hnh_chemin::reveil(object);
    // SAFETY: as above.
    unsafe { windows_sys::Win32::System::Threading::SetEvent(object as _) }
}

fn chemin() -> Vec<HleExport> {
    if !hnh_chemin::demandee() {
        return Vec::new();
    }
    vec![
        HleExport { name: "WaitForSingleObject", address: wait_one as *const () as usize },
        HleExport { name: "WaitForSingleObjectEx", address: wait_one_ex as *const () as usize },
        HleExport { name: "WaitForMultipleObjects", address: wait_many as *const () as usize },
        HleExport { name: "ReleaseSemaphore", address: release_semaphore as *const () as usize },
        HleExport { name: "SetEvent", address: set_event as *const () as usize },
    ]
}

pub(crate) fn module() -> HleModule {
    let mut export = hle_export!(Sleep);
    if workers::timing_enabled() {
        export.address = timed_Sleep as *const () as usize;
    }
    HleModule {
        name: "waits",
        dlls: &["kernel32.dll", "kernelbase.dll", "api-ms-win-core-synch-*"],
        exports: std::iter::once(export).chain(chemin()).collect(),
    }
}
