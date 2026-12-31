//! HNH, 31 déc. 2026 : la garde du relevé des contacts (`LARP_HNH_CONTACT_GARDE`, `0` la coupe).
//!
//! Après la physique, les ouvriers du jeu se partagent les paires de corps qui se touchent, une par appel de `0x115100`.
//! Cette fonction vérifie en entrant que la paire a ses deux blocs de contact, suit le premier, puis relit l'adresse du
//! second sans la vérifier de nouveau. Si un autre fil vide la paire entre les deux, elle lit le champ 0x58 d'un bloc absent
//! et le jeu se ferme. Ce cas peut toucher plusieurs fils à la fois.
//!
//! Une paire vidée n'a plus rien à relever : le fil reprend à la sortie de la fonction ([`SORTIE`]), par où le jeu passe
//! lui-même quand la paire est déjà vide en entrant. Trois lectures voisines, de la même paire et avec le même manque, sont
//! gardées aussi ; elles n'ont jamais été vues. Toute autre faute ferme le jeu comme avant.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD, ReadProcessMemory};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

#[cfg(test)]
mod tests;

/// Le jeu d'origine, version 1.0.2.1 : le seul d'où viennent ces adresses.
const JEU: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// La sortie de la fonction : elle rend sa pile et ses registres, quel que soit l'endroit d'où l'on vient après son entrée.
const SORTIE: usize = 0x11_5485;
const SORTIE_CODE: [u8; 8] = [0x90, 0x48, 0x81, 0xC4, 0xA8, 0, 0, 0];

/// `vmovss xmm0, [rdx + 0x58]` : l'écart du second bloc. La faute des deux parties.
const BLOC: usize = 0x11_5465;
const BLOC_CODE: [u8; 5] = [0xC5, 0xFA, 0x10, 0x42, 0x58];
/// `movzx r12d, byte [rdi + 0x155]`, puis `movzx r10d, byte [rbx + 0x155]` : la sorte de chacun des deux corps, absent s'il
/// vient d'être retiré.
const CORPS_A: usize = 0x11_5189;
const CORPS_A_CODE: [u8; 8] = [0x44, 0x0F, 0xB6, 0xA7, 0x55, 1, 0, 0];
const CORPS_B: usize = 0x11_5191;
const CORPS_B_CODE: [u8; 8] = [0x44, 0x0F, 0xB6, 0x93, 0x55, 1, 0, 0];
/// `movzx ebx, word [rcx + rax*2 + 0x28]` : la pièce touchée du premier (`rax` 0) ou du second corps (1), dans une petite
/// fonction que beaucoup d'autres appellent. Elle n'est gardée que pour le relevé : [`RETOURS`], où elle revient alors.
const PIECE: usize = 0x4F2_0ED0;
const PIECE_CODE: [u8; 5] = [0x0F, 0xB7, 0x5C, 0x41, 0x28];
const RETOURS: [usize; 2] = [0x201_6C82, 0x201_6C98];
/// Où est cette adresse de retour, depuis la pile de la petite fonction.
const RETOUR: usize = 0x38;
/// Ce que le jeu écrit là quand le contact ne touche aucune pièce.
const AUCUNE_PIECE: u64 = 0xFFFF;

/// Où est le jeu en mémoire ; 0 : la garde ne sert pas.
static BASE: AtomicUsize = AtomicUsize::new(0);
static FOIS: AtomicU64 = AtomicU64::new(0);

/// Met la garde en service pour ce programme, à appeler avant qu'il tourne. Faux : ce n'est pas celui attendu, rien ne change.
pub fn garder_contacts(hash: &str, base: usize) -> bool {
    let oui = hash == JEU && est_le_jeu(base);
    BASE.store(if oui { base } else { 0 }, Relaxed);
    oui
}

fn est_le_jeu(base: usize) -> bool {
    base != 0
        && lire(base + SORTIE) == Some(SORTIE_CODE)
        && lire(base + BLOC) == Some(BLOC_CODE)
        && lire(base + CORPS_A) == Some(CORPS_A_CODE)
        && lire(base + CORPS_B) == Some(CORPS_B_CODE)
        && lire(base + PIECE) == Some(PIECE_CODE)
}

/// Windows vérifie l'adresse : rien si elle ne se lit pas.
fn lire<const N: usize>(adresse: usize) -> Option<[u8; N]> {
    let mut octets = [0; N];
    let mut lus = 0;
    // SAFETY: Windows vérifie la source ; la destination est un tableau vivant de N octets.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), adresse as *const _, octets.as_mut_ptr().cast(), N, &mut lus)
    };
    (ok != 0 && lus == N).then_some(octets)
}

/// Vrai : la faute est l'une de celles d'ici, et le fil peut reprendre.
pub(crate) fn reprendre(faute: &EXCEPTION_RECORD, fil: &mut CONTEXT) -> bool {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return false;
    }
    let Some(ou) = rattraper(base, faute, fil) else {
        return false;
    };
    let fois = FOIS.fetch_add(1, Relaxed) + 1;
    // La 1re, la 2e, la 4e, la 8e… : le journal garde le compte sans se remplir. Le fil était dans le code du jeu, il ne
    // tient donc aucun verrou d'ici.
    if fois.is_power_of_two() {
        tracing::warn!(
            fois,
            ou = format_args!("{ou:#x}"),
            "HNH, contacts : paire vidée pendant son relevé (LARP_HNH_CONTACT_GARDE), le jeu continue"
        );
    }
    true
}

/// Remet le fil sur ses pieds et dit où il était ; rien, et rien de changé, si ce n'est pas une de ces lectures.
fn rattraper(base: usize, faute: &EXCEPTION_RECORD, fil: &mut CONTEXT) -> Option<usize> {
    let [lecture, adresse] = [faute.ExceptionInformation[0], faute.ExceptionInformation[1]];
    if faute.ExceptionCode != EXCEPTION_ACCESS_VIOLATION
        || faute.ExceptionFlags != 0
        || faute.NumberParameters != 2
        || lecture != 0
        || faute.ExceptionAddress as usize != fil.Rip as usize
    {
        return None;
    }
    let ici = fil.Rip as usize;
    let ou = ici.checked_sub(base)?;
    match ou {
        BLOC if fil.Rdx == 0 && adresse == 0x58 && lire(ici) == Some(BLOC_CODE) => {}
        CORPS_A if fil.Rdi == 0 && adresse == 0x155 && lire(ici) == Some(CORPS_A_CODE) => {}
        CORPS_B if fil.Rbx == 0 && adresse == 0x155 && lire(ici) == Some(CORPS_B_CODE) => {}
        PIECE if fil.Rcx == 0 && lire(ici) == Some(PIECE_CODE) => {
            let lequel = fil.Rax as usize;
            let retour = usize::from_le_bytes(lire((fil.Rsp as usize).checked_add(RETOUR)?)?);
            if adresse != 0x28 + 2 * lequel || retour.checked_sub(base) != RETOURS.get(lequel).copied() {
                return None;
            }
            // « Aucune pièce », et la suite : elle sait déjà quoi en faire, puis le relevé trouve la paire vide.
            fil.Rbx = AUCUNE_PIECE;
            fil.Rip += PIECE_CODE.len() as u64;
            return Some(ou);
        }
        _ => return None,
    }
    if lire(base + SORTIE) != Some(SORTIE_CODE) {
        return None;
    }
    fil.Rip = (base + SORTIE) as u64;
    Some(ou)
}
