//! HNH : ce que le jeu fixe à six contextes de calcul, pour cet exécutable exact (`LARP_HNH_CALCUL_A_PART`).
//! Le mécanisme et l'ordre sont dans `apps/larp` `hnh_calcul.rs`.
//!
//! Le jeu numérote ce que la carte finit par un jeton : l'octet du haut dit QUI (0 à 4 : ses files ; 5 et plus :
//! un contexte de calcul), le reste dit la combientième. Il a six numéros de contexte de calcul, 5 à 10.

use crate::mips::CallSite;
use crate::subrender::Site;

/// Ce qui est compté ou rangé par contexte de calcul.
#[derive(Debug, Clone, Copy)]
pub struct Calcul {
    /// Le premier numéro d'un contexte de calcul, et combien le jeu en a.
    pub first: u8,
    pub built: usize,
    /// `mov byte [masque], 0x3F` : un bit par contexte de calcul libre. Le jeu prend le plus bas SANS regarder s'il en
    /// reste : masque vide, il donne le numéro 4, celui d'une file de calcul (`cctx_create`, `+0x1C2B7B1`).
    pub mask: Site,
    /// `lea ecx, [rax - 0xB]; cmp ecx, -7; ja` : « ce jeton est à un contexte de calcul », à la lecture et à l'attente.
    pub bounds: [Site; 2],
    /// `mov ecx, 0xC60` : la taille des anneaux de l'ordonnanceur, un par contexte.
    pub rings: Site,
    /// Dans l'ordonnanceur : où est l'adresse des anneaux, le premier numéro (octet) et le nombre (32 bits).
    pub rings_at: usize,
    pub first_at: usize,
    pub count_at: usize,
    /// Un anneau : sa taille, ses cases (64), la fin déjà vue et le compte pris.
    pub ring: usize,
    pub done_at: usize,
    pub taken_at: usize,
    /// `lea rax, [derniers jetons]` : onze mots, un par numéro, avec d'autres données juste derrière.
    pub last: [Site; 2],
    /// L'appel du constructeur de l'ordonnanceur (le même que `Subrender::async_queue`).
    pub construct: CallSite,
    /// `mov ecx, 8; jmp` : « l'étape des particules (`ptx_prerender`) est-elle à part ? ». Trois appelants, et eux seuls :
    /// le module à son démarrage, son départ (fin de l'éclairage, `+0x3373CE0`), sa récolte (phase 11, `+0x3373EB0`).
    pub particules: Site,
}

/// La table pour le programme de `subrender::SUBRENDER` (même empreinte).
pub const CALCUL: Calcul = Calcul {
    first: 5,
    built: 6,
    mask: Site { rva: 0x247_1140, old: &[0xC6, 0x05, 0xCE, 0x6A, 0x17, 0x05, 0x3F] },
    bounds: [
        Site { rva: 0x4DA_D00A, old: &[0x8D, 0x48, 0xF5, 0x83, 0xF9, 0xF9] },
        Site { rva: 0x4FB_0A5D, old: &[0x8D, 0x48, 0xF5, 0x83, 0xF9, 0xF9] },
    ],
    rings: Site { rva: 0x247_A6E1, old: &[0xB9, 0x60, 0x0C, 0x00, 0x00] },
    rings_at: 0x18,
    first_at: 0x20,
    count_at: 0x24,
    ring: 0x210,
    done_at: 0x200,
    taken_at: 0x208,
    last: [
        Site { rva: 0x9_451E, old: &[0x48, 0x8D, 0x05, 0x2B, 0xAB, 0x54, 0x07] },
        Site { rva: 0x4FB_3B33, old: &[0x48, 0x8D, 0x05, 0x16, 0xB5, 0x62, 0x02] },
    ],
    construct: CallSite { rva: 0x247_89C8, bytes: [0xE8, 0xA3, 0x1C, 0x00, 0x00] },
    particules: Site { rva: 0x15D_E0E0, old: &[0xB9, 0x08, 0x00, 0x00, 0x00] },
};
