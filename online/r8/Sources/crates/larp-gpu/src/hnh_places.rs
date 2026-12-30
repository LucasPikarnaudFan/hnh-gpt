//! HNH, 23 déc. 2026 : les cœurs rapides à ce qui retient l'image. Deux réglages, coupés par
//! défaut, alternés pendant une partie (`LARP_HNH_ESSAIS=enreg`, `coeur`) ou fixes
//! (`LARP_HNH_ENREG_ECONOMES=1`, `LARP_HNH_COEUR_RT=1`).
//!
//! La sonde du 23 déc. (une image de 32 ms) montre deux chaînes de travaux de même longueur :
//! la préparation du lancer de rayons (une seule phase, un seul fil d'enregistrement), et la
//! simulation du jeu (ses ouvriers). Les autres phases, que huit fils enregistrent, ne
//! retiennent pas l'image, mais prennent les mêmes huit cœurs rapides. Or un cœur rapide
//! partagé en deux donne à chacun bien moins que la moitié d'un cœur de plus.
//!
//! - `enreg` : les fils d'enregistrement passent sur les cœurs économes, et ne reviennent que
//!   pour la phase qui retient l'image ;
//! - `coeur` : cette phase a un cœur rapide pour elle seule. Son fil prend le rang le plus haut
//!   d'un programme ordinaire et une place fixe ; un fil à nous tient l'autre place du même cœur
//!   en y dormant, dans l'état où un cœur donne tout à son voisin (`TPAUSE`). Aucun fil du jeu
//!   n'est déplacé.
//!
//! Ni l'un ni l'autre ne change l'image, ni ce que la carte reçoit, ni l'ordre des phases.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicBool, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetThreadPriority, SetThreadAffinityMask, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};

use crate::hnh_essais::{Essai, allume, prevu};

/// Ce que répond `GetThreadPriority` quand il ne sait pas (`THREAD_PRIORITY_ERROR_RETURN`).
const RANG_INCONNU: i32 = i32::MAX;

/// Un cœur rapide : sa place gardée, et ses autres places (0 : il n'en a qu'une).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coeur {
    pub place: usize,
    pub voisines: usize,
}

static ECONOMES: AtomicUsize = AtomicUsize::new(0);
static COEUR: OnceLock<Coeur> = OnceLock::new();

/// À appeler une fois, avant tout code du jeu, quand un de ces réglages est prévu.
pub(crate) fn demarrer(economes: usize, coeur: Option<Coeur>) {
    ECONOMES.store(economes, Relaxed);
    let Some(coeur) = coeur else { return };
    if prevu(Essai::Coeur) && COEUR.set(coeur).is_ok() && coeur.voisines != 0 {
        garde::demarrer(coeur.voisines);
    }
}

thread_local! {
    /// Le masque que ce fil avait avant de passer sur les cœurs économes ; 0 : il n'y est pas.
    static AVANT: Cell<usize> = const { Cell::new(0) };
}

/// Autour d'une tâche d'un fil d'enregistrement du jeu. `retient` : c'est la phase qui retient
/// l'image.
#[inline]
pub fn tache<R>(retient: bool, faire: impl FnOnce() -> R) -> R {
    if !prevu(Essai::Enreg) && !prevu(Essai::Coeur) {
        return faire();
    }
    ecarter(allume(Essai::Enreg) && !retient);
    match COEUR.get() {
        Some(coeur) if retient && allume(Essai::Coeur) => seule(*coeur, faire),
        _ => faire(),
    }
}

/// Met le fil courant sur les cœurs économes, ou le rend à ceux qu'il avait. Rien n'est demandé
/// à Windows tant qu'il est déjà au bon endroit.
fn ecarter(veut: bool) {
    let avant = AVANT.get();
    if veut == (avant != 0) {
        return;
    }
    let masque = if veut { ECONOMES.load(Relaxed) } else { avant };
    if masque == 0 {
        return;
    }
    // SAFETY: le fil courant ; un masque des cœurs de ce programme, ou celui qu'il avait.
    let ancien = unsafe { SetThreadAffinityMask(GetCurrentThread(), masque) };
    if ancien != 0 {
        AVANT.set(if veut { ancien } else { 0 });
    }
}

/// `faire`, avec un cœur rapide pour elle seule. Le fil retrouve ensuite son rang et ses places.
fn seule<R>(coeur: Coeur, faire: impl FnOnce() -> R) -> R {
    struct Rendre {
        rang: i32,
        masque: usize,
    }
    impl Drop for Rendre {
        fn drop(&mut self) {
            garde::baisser();
            // Ses places d'abord : redescendu alors qu'il n'a que celle-là, il attendrait derrière
            // un ouvrier du jeu, d'un rang plus haut, avant de dire que la phase est finie.
            // SAFETY: le fil courant, avec ce qu'il avait avant.
            unsafe {
                SetThreadAffinityMask(GetCurrentThread(), self.masque);
                SetThreadPriority(GetCurrentThread(), self.rang);
            }
        }
    }
    // SAFETY: le fil courant ; une place des cœurs rapides de ce programme.
    let _rendre = unsafe {
        let rang = GetThreadPriority(GetCurrentThread());
        if rang == RANG_INCONNU {
            return faire();
        }
        // Son rang d'abord, pour la même raison : il prend la place à qui s'y trouve.
        if rang < THREAD_PRIORITY_TIME_CRITICAL {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        }
        let masque = SetThreadAffinityMask(GetCurrentThread(), coeur.place);
        if masque == 0 {
            SetThreadPriority(GetCurrentThread(), rang);
            return faire();
        }
        Rendre { rang, masque }
    };
    garde::lever();
    faire()
}

/// Le fil qui tient l'autre place du cœur gardé.
pub(crate) mod garde {
    use super::{
        AtomicBool, Acquire, GetCurrentThread, OnceLock, Release, SetThreadAffinityMask, SetThreadPriority,
        THREAD_PRIORITY_TIME_CRITICAL,
    };

    /// La place est à tenir.
    static LEVEE: AtomicBool = AtomicBool::new(false);
    static FIL: OnceLock<std::thread::Thread> = OnceLock::new();
    /// Une phase plus longue rend la place aux autres : 60 ms aux 3,2 GHz du compteur.
    const PLUS_LONG: u64 = 192_000_000;
    /// Un sommeil : ~9 us. Le fil regarde alors si la phase est finie.
    const SOMMEIL: u64 = 30_000;

    /// Le processeur sait dormir un instant en laissant tout son cœur à l'autre place.
    pub(crate) fn possible() -> bool {
        // CPUID 7, ECX bit 5 : WAITPKG.
        core::arch::x86_64::__cpuid(0).eax >= 7 && core::arch::x86_64::__cpuid_count(7, 0).ecx >> 5 & 1 != 0
    }

    pub(crate) fn tsc() -> u64 {
        // SAFETY: présent sur tout processeur x86-64.
        unsafe { core::arch::x86_64::_rdtsc() }
    }

    pub(crate) fn dormir(fin: u64) {
        // SAFETY: `tpause ecx` avec ecx = 0 (l'état le plus profond) ; ne change que les
        // drapeaux. `possible` a été vérifié avant que ce fil existe.
        unsafe {
            core::arch::asm!(
                ".byte 0x66, 0x0f, 0xae, 0xf1",
                in("ecx") 0u32,
                in("edx") (fin >> 32) as u32,
                in("eax") fin as u32,
                options(nomem, nostack)
            );
        }
    }

    pub(super) fn demarrer(voisines: usize) {
        if !possible() {
            tracing::info!("places (HNH) : ce processeur n'a pas TPAUSE ; l'autre place du cœur reste aux autres fils");
            return;
        }
        let fil = std::thread::Builder::new().name("hnh-coeur".into()).spawn(move || {
            // SAFETY: le fil courant ; des places des cœurs rapides de ce programme.
            unsafe {
                if SetThreadAffinityMask(GetCurrentThread(), voisines) == 0 {
                    return;
                }
                SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            }
            loop {
                while !LEVEE.load(Acquire) {
                    std::thread::park();
                }
                tenir(PLUS_LONG);
                // Trop longue : la place est rendue jusqu'à la fin de la phase.
                while LEVEE.load(Acquire) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
        });
        match fil {
            Ok(fil) => {
                let _ = FIL.set(fil.thread().clone());
            }
            Err(e) => tracing::warn!("places (HNH) : fil non créé, l'autre place du cœur reste aux autres fils : {e}"),
        }
    }

    /// Dort sur la place tant qu'elle est à tenir, `cycles` au plus.
    pub(super) fn tenir(cycles: u64) {
        let limite = tsc() + cycles;
        while LEVEE.load(Acquire) {
            let t = tsc();
            if t >= limite {
                return;
            }
            dormir(t + SOMMEIL);
        }
    }

    pub(super) fn lever() {
        if let Some(fil) = FIL.get() {
            LEVEE.store(true, Release);
            fil.unpark();
        }
    }

    pub(super) fn baisser() {
        if FIL.get().is_some() {
            LEVEE.store(false, Release);
        }
    }

    #[cfg(test)]
    pub(super) fn levee(v: bool) {
        LEVEE.store(v, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masque() -> usize {
        // SAFETY: le fil courant.
        unsafe { crate::hnh_essais::masque(GetCurrentThread()) }
    }

    fn rang() -> i32 {
        // SAFETY: le fil courant.
        unsafe { GetThreadPriority(GetCurrentThread()) }
    }

    /// Un fil écarté retrouve exactement ses places, et rien n'est demandé deux fois.
    #[test]
    fn un_fil_ecarte_retrouve_ses_places() {
        let depart = masque();
        ECONOMES.store(1 << depart.trailing_zeros(), Relaxed);
        ecarter(false);
        assert_eq!((AVANT.get(), masque()), (0, depart), "déjà chez lui");
        ecarter(true);
        assert_eq!((AVANT.get(), masque()), (depart, 1 << depart.trailing_zeros()));
        ecarter(true);
        assert_eq!(AVANT.get(), depart, "le premier masque reste celui à rendre");
        ecarter(false);
        assert_eq!((AVANT.get(), masque()), (0, depart));
    }

    /// Pendant la phase, le rang et la place ; après, ceux d'avant, même après une panique.
    #[test]
    fn la_phase_seule_rend_son_rang_et_ses_places() {
        let (depart, avant) = (masque(), rang());
        let place = 1usize << (usize::BITS - 1 - depart.leading_zeros());
        let coeur = Coeur { place, voisines: 0 };
        let r = seule(coeur, || {
            assert_eq!((masque(), rang()), (place, THREAD_PRIORITY_TIME_CRITICAL));
            7
        });
        assert_eq!((r, masque(), rang()), (7, depart, avant));
        let r = std::panic::catch_unwind(|| seule(coeur, || panic!("voulue")));
        assert!(r.is_err());
        assert_eq!((masque(), rang()), (depart, avant));
    }

    /// Le fil qui tient la place s'arrête dès que la phase finit, et de lui-même si elle dure.
    #[test]
    fn la_place_est_rendue() {
        if !garde::possible() {
            return;
        }
        garde::levee(true);
        let t = std::time::Instant::now();
        garde::tenir(3_200_000);
        assert!(t.elapsed() >= std::time::Duration::from_micros(300), "elle dort vraiment");
        let autre = std::thread::spawn(|| garde::tenir(u64::MAX / 2));
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(!autre.is_finished());
        garde::levee(false);
        autre.join().unwrap();
    }

    /// Sans réglage prévu, une tâche passe telle quelle.
    #[test]
    fn sans_reglage_rien_ne_bouge() {
        let depart = (masque(), rang());
        assert_eq!(tache(true, || (masque(), rang())), depart);
        assert_eq!(tache(false, || (masque(), rang())), depart);
    }
}
