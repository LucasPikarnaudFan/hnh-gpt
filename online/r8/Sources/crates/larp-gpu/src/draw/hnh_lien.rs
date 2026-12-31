//! HNH, 31 déc. 2026 : la garde de la pose d'un pipeline (`LARP_HNH_LIEN_GARDE`, `0` la coupe).
//!
//! Une partie est tombée dans le pilote NVIDIA (`nvwgf2umx.dll+0x460b97`, lecture en 0x444) : `SetPipelineState` y lit
//! le bloc d'un programme que le pilote avait vidé. Le moteur tenait pourtant un pipeline fini, chargé au démarrage. Qui a vidé
//! ce bloc n'est pas prouvé : cette garde traite la faute, pas sa cause.
//!
//! Cette seule lecture est rattrapée (`d3d12ma/seh_guard.c`), et ce pipeline n'est plus lié de la partie : ce qu'il dessinait
//! manque, le jeu continue. La liste, à moitié changée, est remise à zéro par `draw::State::bind`, qui y repose tout.
//!
//! Non couvert : un pipeline vidé alors qu'une liste ouverte l'a déjà lié. Le pilote relit son bloc à la pose suivante, et même
//! dans `ClearState` : cette liste ne peut plus continuer, le jeu tombe comme avant.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12PipelineState};
use windows::core::Interface;

use crate::pipeline::host::HostPipeline;

/// Les pipelines que le pilote a vidés. Tenus, pour que leur adresse ne serve pas à un autre.
static VIDES: Mutex<Vec<ID3D12PipelineState>> = Mutex::new(Vec::new());
/// Leur nombre : zéro, une partie normale ne lit que lui.
static COMBIEN: AtomicUsize = AtomicUsize::new(0);

/// Le pilote a vidé ce pipeline : ne plus le lier.
#[inline]
pub(super) fn vide(p: &HostPipeline) -> bool {
    COMBIEN.load(Ordering::Acquire) != 0 && connu(&p.pso)
}

#[cold]
fn connu(pso: &ID3D12PipelineState) -> bool {
    VIDES.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|v| v.as_raw() == pso.as_raw())
}

fn retirer(pso: &ID3D12PipelineState) {
    let mut vides = VIDES.lock().unwrap_or_else(|e| e.into_inner());
    if vides.iter().all(|v| v.as_raw() != pso.as_raw()) {
        vides.push(pso.clone());
        COMBIEN.store(vides.len(), Ordering::Release);
    }
}

/// `SetPipelineState`. Faux : le pilote a fauté en route, le pipeline est retiré et la liste est à remettre à zéro.
#[inline]
pub(super) fn poser(list: &ID3D12GraphicsCommandList, p: &HostPipeline) -> bool {
    #[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
    if garde::marche() {
        return garde::poser(list, &p.pso, garde::PILOTE, &p.name);
    }
    // SAFETY: an open list and a live pipeline.
    unsafe { list.SetPipelineState(&p.pso) };
    true
}

#[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
mod garde {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    use windows::core::{PCWSTR, w};

    use super::*;

    /// Le seul pilote où la faute est prouvée. Ailleurs, ce nom n'est pas chargé et rien n'est rattrapé.
    pub(super) const PILOTE: PCWSTR = w!("nvwgf2umx.dll");

    #[repr(C)]
    #[derive(Default)]
    struct Faute {
        instruction: usize,
        module: usize,
        lecture: usize,
    }

    unsafe extern "C" {
        fn larp_guard_bind(list: *mut c_void, pipeline: *mut c_void, driver: PCWSTR, fault: *mut Faute) -> i32;
    }

    pub(super) fn marche() -> bool {
        static MARCHE: OnceLock<bool> = OnceLock::new();
        crate::perf_flags::env_bool(&MARCHE, "LARP_HNH_LIEN_GARDE", "garde de la pose d'un pipeline")
    }

    pub(super) fn poser(list: &ID3D12GraphicsCommandList, pso: &ID3D12PipelineState, pilote: PCWSTR, nom: &str) -> bool {
        let mut faute = Faute::default();
        // SAFETY: an open list and a live pipeline; one synchronous call, never back into Rust.
        if unsafe { larp_guard_bind(list.as_raw(), pso.as_raw(), pilote, &mut faute) } != 0 {
            return true;
        }
        retirer(pso);
        tracing::error!(
            pilote = %format_args!("+{:#x}", faute.instruction - faute.module),
            lecture = %format_args!("{:#x}", faute.lecture),
            pso = %format_args!("{:p}", pso.as_raw()),
            programmes = nom,
            "HNH, pose d'un pipeline : faute du pilote rattrapée (LARP_HNH_LIEN_GARDE), il n'est plus dessiné de la partie"
        );
        false
    }

    #[cfg(test)]
    mod tests {
        use std::sync::atomic::AtomicU32;

        use windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList_Vtbl;

        use super::*;

        /// Un objet COM sans carte : `SetPipelineState` y lit à l'adresse que porte le « pipeline ».
        #[repr(C)]
        struct Faux {
            table: *const c_void,
            adresse: usize,
            tenu: AtomicU32,
        }

        unsafe extern "system" fn tenir(objet: *mut c_void) -> u32 {
            // SAFETY: a `Faux` of the test.
            unsafe { &(*objet.cast::<Faux>()).tenu }.fetch_add(1, Ordering::Relaxed) + 1
        }

        unsafe extern "system" fn lacher(objet: *mut c_void) -> u32 {
            // SAFETY: as above.
            unsafe { &(*objet.cast::<Faux>()).tenu }.fetch_sub(1, Ordering::Relaxed) - 1
        }

        unsafe extern "system" fn lire(_liste: *mut c_void, pipeline: *mut c_void) {
            // SAFETY: none for 0x444: this read is the fault under test.
            unsafe { std::ptr::read_volatile((*pipeline.cast::<Faux>()).adresse as *const u32) };
        }

        fn avec(essai: impl FnOnce(&ID3D12GraphicsCommandList, &dyn Fn(usize) -> ID3D12PipelineState)) {
            const MOT: usize = size_of::<usize>();
            // Tout est nul, sauf ce qu'appellent une pose gardée et une copie de l'objet (AddRef, Release).
            let mut table = [0usize; size_of::<ID3D12GraphicsCommandList_Vtbl>() / MOT];
            table[1] = tenir as *const () as usize;
            table[2] = lacher as *const () as usize;
            table[std::mem::offset_of!(ID3D12GraphicsCommandList_Vtbl, SetPipelineState) / MOT] = lire as *const () as usize;
            let table: *const c_void = Box::leak(Box::new(table)).as_ptr().cast();
            let objet = |adresse| {
                let faux = Faux { table, adresse, tenu: AtomicU32::new(1) };
                (&raw mut *Box::leak(Box::new(faux))).cast::<c_void>()
            };
            // SAFETY: objects that live to the end of the test, with the only methods it calls.
            let liste = unsafe { ID3D12GraphicsCommandList::from_raw(objet(0)) };
            // SAFETY: as above.
            essai(&liste, &|adresse| unsafe { ID3D12PipelineState::from_raw(objet(adresse)) });
        }

        /// Une vraie faute de lecture en 0x444, dans l'image attendue (ici, celle de l'essai) : rattrapée, le programme continue,
        /// et seul le pipeline vide est retiré.
        #[test]
        fn la_lecture_de_0x444_est_rattrapee() {
            avec(|liste, pipeline| {
                static BON: u32 = 7;
                let (sain, vide) = (pipeline(&raw const BON as usize), pipeline(0x444));
                assert!(poser(liste, &sain, PCWSTR::null(), "sain"));
                assert!(!connu(&vide));
                assert!(!poser(liste, &vide, PCWSTR::null(), "vide"));
                assert!(connu(&vide) && !connu(&sain));
                assert!(poser(liste, &sain, PCWSTR::null(), "sain"));
                assert_eq!(COMBIEN.load(Ordering::Acquire), 1);
            });
        }
    }
}
