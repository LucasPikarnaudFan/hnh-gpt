// SPDX-License-Identifier: GPL-3.0-or-later
//! C ABI. See duo_poses.h. One thread, caller-owned disjoint aligned buffers.
//! A handle is created here and destroyed once. No object crosses the network.
use super::{Duo, Error, Frame, Pose};
const INVALID: i32 = -1;
const NONE: i32 = 0;
const OK: i32 = 1;
const DOWN: i32 = 2;
fn err(e: Error) -> i32 {
    if e == Error::Disconnected {
        DOWN
    } else {
        INVALID
    }
}
const _: () = assert!(size_of::<Pose>() == 24 && size_of::<Frame>() == 58);

#[unsafe(no_mangle)]
pub extern "C" fn duo_poses_new(local: u8, session: u32, epoch: u64) -> *mut Duo {
    Duo::new(local, session, epoch)
        .map(|d| Box::into_raw(Box::new(d)))
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn duo_poses_send(
    handle: *mut Duo,
    local: *const Pose,
    now: u64,
    out: *mut u8,
) -> i32 {
    // SAFETY: single owner and readable pose, as required by duo_poses.h.
    let Some(duo) = (unsafe { handle.as_mut() }) else {
        return INVALID;
    };
    if out.is_null() {
        return INVALID;
    }
    let capture = unsafe { local.as_ref() }.copied();
    match duo.send(capture, now) {
        Ok(Some(frame)) => {
            // SAFETY: the caller provided 58 writable, non-overlapping bytes.
            unsafe { std::ptr::copy_nonoverlapping(frame.as_ptr(), out, frame.len()) };
            OK
        }
        Ok(None) => NONE,
        Err(e) => err(e),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn duo_poses_receive(
    handle: *mut Duo,
    peer: u8,
    data: *const u8,
    n: usize,
    now: u64,
) -> i32 {
    // SAFETY: valid unique handle and caller-owned byte slice, fixed-size check first.
    let Some(duo) = (unsafe { handle.as_mut() }) else {
        return INVALID;
    };
    if data.is_null() || n != size_of::<Frame>() {
        return INVALID;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, n) };
    duo.receive(peer, bytes, now).map_or_else(err, |_| OK)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn duo_poses_sample(handle: *const Duo, now: u64, out: *mut Pose) -> i32 {
    // SAFETY: read-only for the duration of this call. No borrowed data escapes.
    let Some(duo) = (unsafe { handle.as_ref() }) else {
        return INVALID;
    };
    if out.is_null() {
        return INVALID;
    }
    if !duo.connected() {
        return DOWN;
    }
    if let Some(p) = duo.sample(now) {
        // SAFETY: the caller provided an aligned, disjoint Pose output.
        unsafe { out.write(p) };
        OK
    } else {
        NONE
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn duo_poses_disconnect(handle: *mut Duo) {
    // SAFETY: single owner as stipulated in the header.
    if let Some(duo) = unsafe { handle.as_mut() } {
        duo.disconnect();
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn duo_poses_restart(handle: *mut Duo, session: u32, epoch: u64) -> i32 {
    // SAFETY: single owner as stipulated in the header.
    let Some(duo) = (unsafe { handle.as_mut() }) else {
        return INVALID;
    };
    duo.restart(session, epoch).map_or_else(err, |_| OK)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn duo_poses_free(handle: *mut Duo) {
    if !handle.is_null() {
        // SAFETY: exactly once for a handle returned from duo_poses_new.
        unsafe { drop(Box::from_raw(handle)) };
    }
}
