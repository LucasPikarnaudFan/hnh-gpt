// SPDX-License-Identifier: GPL-3.0-or-later
//! Garder le pas du réseau indépendant de l'image. Une nouvelle position peut
//! interrompre l'attente, sans mettre le calcul de l'envoi sur le fil du jeu.

use std::time::Duration;

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::null;
    use std::time::Duration;

    type Handle = *mut c_void;
    const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x2;
    const TIMER_MODIFY_STATE: u32 = 2;
    const SYNCHRONIZE: u32 = 0x0010_0000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateWaitableTimerExW(attr: *const c_void, name: *const u16, flags: u32, access: u32) -> Handle;
        fn SetWaitableTimer(timer: Handle, due: *const i64, period: i32, callback: *const c_void, arg: *const c_void, resume: i32) -> i32;
        fn WaitForMultipleObjects(count: u32, handles: *const Handle, all: i32, ms: u32) -> u32;
    }

    pub(super) struct Attente {
        signal: OwnedHandle,
        timer: OwnedHandle,
    }

    impl Attente {
        pub(super) fn nouvelle(pas: Duration) -> Option<Self> {
            let period = i32::try_from(pas.as_millis()).ok().filter(|n| *n > 0)?;
            let due = -i64::from(period) * 10_000;
            // SAFETY : objets privés, anonymes et non hérités. Chacun est confié
            // une seule fois à OwnedHandle après contrôle de la valeur renvoyée.
            unsafe {
                let signal = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_MODIFY_STATE | SYNCHRONIZE);
                if signal.is_null() {
                    return None;
                }
                let signal = OwnedHandle::from_raw_handle(signal);
                let timer = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_MODIFY_STATE | SYNCHRONIZE);
                if timer.is_null() {
                    return None;
                }
                let timer = OwnedHandle::from_raw_handle(timer);
                // SAFETY : due reste valide pendant l'appel, pas de callback.
                if SetWaitableTimer(timer.as_raw_handle(), &due, period, null(), null(), 0) == 0 {
                    return None;
                }
                Some(Self { signal, timer })
            }
        }

        pub(super) fn signaler(&self) {
            // Le menu pose les véhicules après les joueurs dans la même image.
            // Grouper pendant 0,6 ms évite de placer la voiture derrière le délai
            // du groupe suivant. Le pas régulier indépendant reste le plafond.
            let due: i64 = -6000;
            // SAFETY : poignée privée vivante, due lu pendant l'appel, pas de callback.
            unsafe { SetWaitableTimer(self.signal.as_raw_handle(), &due, 0, null(), null(), 0) };
        }

        pub(super) fn attendre(&self) -> bool {
            let handles = [self.signal.as_raw_handle(), self.timer.as_raw_handle()];
            // SAFETY : deux poignées valides pendant toute l'attente, bornée.
            unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, 20) < 2 }
        }
    }
}

pub(crate) struct Cadence {
    pas: Duration,
    #[cfg(windows)]
    attente: Option<windows::Attente>,
}

impl Cadence {
    pub(crate) fn nouvelle(pas: Duration) -> Self {
        Self {
            pas,
            #[cfg(windows)]
            attente: windows::Attente::nouvelle(pas),
        }
    }

    pub(crate) fn signaler(&self) {
        #[cfg(windows)]
        if let Some(attente) = &self.attente {
            attente.signaler();
        }
    }

    pub(crate) fn attendre(&self) {
        #[cfg(windows)]
        if self.attente.as_ref().is_some_and(|a| a.attendre()) {
            return;
        }
        // Windows sans minuterie haute résolution, ou autre plateforme.
        std::thread::sleep(self.pas);
    }
}
