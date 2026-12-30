//! HNH : la boucle des objets de l'étape 78 (les structures de rayons) lit un peu en avance
//! (`LARP_HNH_AVANCE_RAYONS=1`, coupé par défaut ; `=mesure` : une tranche d'images sur deux, pour comparer).
//!
//! Cette étape tient l'image à elle seule quand toutes les autres ont fini. Sa boucle parcourt les objets du monde, posés
//! n'importe où en mémoire, et suit pour chacun quatre adresses l'une après l'autre : 1,65 ms par image à attendre la mémoire
//! sur huit instructions (990 images légères des 27 et 28 déc.). Ici, à chaque tour, le même chemin est suivi pour les
//! objets d'après, et leur mémoire est demandée sans qu'on l'attende (`prefetcht0`) : `avance.s`.
//!
//! Le jeu ne voit rien : l'avance ne fait que lire, n'écrit que cinq registres que la boucle récrit avant de les lire, et refait
//! les deux instructions qu'elle remplace. Une lecture refusée (un objet parti entre-temps) saute à ces deux instructions
//! ([`refus`]) ; au [`REFUS_MAX`]e refus l'avance se coupe. Réglage absent : rien n'est posé.

use std::sync::OnceLock;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, EXCEPTION_IN_PAGE_ERROR};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
};

use crate::detour::{DetourError, call_stub};

std::arch::global_asm!(include_str!("avance.s"));

unsafe extern "C" {
    fn larp_avance_rayons();
    /// Les lectures sont entre les deux ; la seconde refait les instructions du jeu et rend la main.
    static larp_avance_rayons_de: u8;
    static larp_avance_rayons_a: u8;
    /// Entrées dans la boucle, objets de ses listes : depuis le dernier bilan.
    static larp_avance_tours: AtomicU64;
    static larp_avance_objets: AtomicU64;
    /// 1 : l'avance ne lit rien.
    static larp_avance_coupee: AtomicU8;
}

/// La tête de la boucle : `xor eax, eax ; cmp r13d, ebp`. Aucun saut n'entre ailleurs qu'au premier octet.
pub const TETE: [u8; 5] = [0x31, 0xC0, 0x41, 0x39, 0xED];

/// Lectures refusées avant de tout couper.
const REFUS_MAX: u32 = 64;
static REFUS: AtomicU32 = AtomicU32::new(0);
static POSEE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reglage {
    Coupe,
    Allume,
    /// Allumé une tranche d'images sur deux.
    Mesure,
}

fn lire(texte: Option<&str>) -> Reglage {
    match texte.map(str::trim) {
        Some("1") => Reglage::Allume,
        Some("mesure") => Reglage::Mesure,
        _ => Reglage::Coupe,
    }
}

fn reglage() -> Reglage {
    static LU: OnceLock<Reglage> = OnceLock::new();
    *LU.get_or_init(|| lire(std::env::var("LARP_HNH_AVANCE_RAYONS").ok().as_deref()))
}

/// L'avance est demandée.
pub fn demandee() -> bool {
    reglage() != Reglage::Coupe
}

/// Une lecture refusée dans l'avance : le fil reprend aux instructions du jeu. Tout le reste passe son chemin.
unsafe extern "system" fn refus(info: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows donne l'exception en cours et la fiche du fil qui l'a eue.
    unsafe {
        let code = (*(*info).ExceptionRecord).ExceptionCode;
        if code != EXCEPTION_ACCESS_VIOLATION && code != EXCEPTION_IN_PAGE_ERROR {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let fiche = &mut *(*info).ContextRecord;
        let (de, a) = (&raw const larp_avance_rayons_de as u64, &raw const larp_avance_rayons_a as u64);
        if !(de..a).contains(&fiche.Rip) {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        if REFUS.fetch_add(1, Relaxed) + 1 >= REFUS_MAX {
            larp_avance_coupee.store(1, Relaxed);
        }
        fiche.Rip = a;
        EXCEPTION_CONTINUE_EXECUTION
    }
}

/// Pose l'avance à la tête de la boucle, `tete`. En cas d'erreur le code du jeu est comme avant.
///
/// # Safety
/// `tete` est la tête de cette boucle ([`TETE`] y est comparé), et aucun code du jeu ne tourne encore.
pub unsafe fn poser(tete: usize) -> Result<(), DetourError> {
    static GARDE: std::sync::Once = std::sync::Once::new();
    // SAFETY: la garde ne touche qu'un fil arrêté dans nos lectures.
    GARDE.call_once(|| unsafe {
        AddVectoredExceptionHandler(1, Some(refus));
    });
    // `mov rax, <l'avance> ; jmp rax` : elle rend la main à la boucle comme si celle-ci l'avait appelée.
    let mut relais = vec![0x48, 0xB8];
    relais.extend_from_slice(&(larp_avance_rayons as *const () as u64).to_le_bytes());
    relais.extend_from_slice(&[0xFF, 0xE0]);
    // SAFETY: d'après l'appelant ; l'avance n'écrit que rax, rcx, rdx, rdi, r14 et les indicateurs, que la boucle récrit
    // avant de les lire, et finit par ce que faisaient ces octets.
    unsafe { call_stub(tete, &TETE, &relais)? };
    POSEE.store(true, Relaxed);
    Ok(())
}

/// Images de suite dans le même état, avec `=mesure`.
const TRANCHE: u64 = 32;
/// Images entre deux lignes au journal.
const BILAN: u64 = 4096;
/// Un vingtième de milliseconde par case, jusqu'à 40 ms.
const CASES: usize = 800;
type Durees = [AtomicU32; CASES];
/// Sans l'avance, avec.
static DUREES: [Durees; 2] = [const { [const { AtomicU32::new(0) }; CASES] }; 2];

fn case(duree: Duration) -> usize {
    (duree.as_micros() / 50).min(CASES as u128 - 1) as usize
}

/// L'état de l'image `n`, et si sa durée compte : la première d'une tranche est à cheval.
fn etat(reglage: Reglage, n: u64) -> (bool, bool) {
    match reglage {
        Reglage::Coupe => (false, false),
        Reglage::Allume => (true, true),
        Reglage::Mesure => (n / TRANCHE % 2 == 1, !n.is_multiple_of(TRANCHE)),
    }
}

/// Combien de durées, et leur milieu en ms ; les cases sont vidées.
fn milieu(durees: &Durees) -> (u32, f64) {
    let v: Vec<u32> = durees.iter().map(|d| d.swap(0, Relaxed)).collect();
    let n: u32 = v.iter().sum();
    let mut reste = n / 2;
    let k = v.iter().position(|&d| d > reste || { reste -= d; false });
    (n, k.map_or(0.0, |k| (k as f64 + 0.5) * 0.05))
}

/// `faire`, l'étape 78 d'une image : dit à l'avance si elle lit cette fois, et note combien l'étape dure.
pub fn etape<R>(faire: impl FnOnce() -> R) -> R {
    if !POSEE.load(Relaxed) {
        return faire();
    }
    static IMAGES: AtomicU64 = AtomicU64::new(0);
    let n = IMAGES.fetch_add(1, Relaxed);
    let (avec, compte) = etat(reglage(), n);
    let trop = REFUS.load(Relaxed) >= REFUS_MAX;
    // SAFETY: une case de notre programme.
    unsafe { larp_avance_coupee.store(u8::from(!avec || trop), Relaxed) };
    let debut = Instant::now();
    let r = faire();
    if compte && !trop {
        DUREES[usize::from(avec)][case(debut.elapsed())].fetch_add(1, Relaxed);
    }
    if n % BILAN == BILAN - 1 {
        dire();
    }
    r
}

fn dire() {
    let [(sans, m_sans), (avec, m_avec)] = [0, 1].map(|k| milieu(&DUREES[k]));
    // SAFETY: deux compteurs de notre programme.
    let (tours, objets) = unsafe { (larp_avance_tours.swap(0, Relaxed), larp_avance_objets.swap(0, Relaxed)) };
    tracing::info!(
        "avance rayons (HNH, LARP_HNH_AVANCE_RAYONS) : étape 78, milieu {m_avec:.2} ms avec ({avec} images), {m_sans:.2} ms sans \
         ({sans} images) ; {} objets par passage, {tours} passages ; {} lectures refusées{}",
        objets / tours.max(1),
        REFUS.load(Relaxed),
        if REFUS.load(Relaxed) >= REFUS_MAX { " : coupée" } else { "" }
    );
}

#[cfg(test)]
mod tests;
