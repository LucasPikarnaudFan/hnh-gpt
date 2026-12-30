//! HNH (`renforts`, `larp_gpu::hnh_renforts`) : les accroches dans le programme du jeu, posées avant qu'il tourne, et
//! seulement quand ce réglage est demandé.
//!
//! D'abord les cases d'un ouvrier : six petites fonctions du jeu les trouvent par son numéro, et un renfort n'en a pas ; une
//! septième les vide toutes à la fois.
//! Puis le départ de leur boucle, leurs réveils et leur fermeture. En dernier la fabrication des groupes, la seule qui fait
//! naître des renforts : si une accroche d'avant est refusée, celle-là n'est pas posée, et tout passe par le jeu tel quel.

use std::sync::atomic::{
    AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed},
};

use larp_gpu::hnh_essais::{Essai, prevu};
use larp_gpu::hnh_renforts as renforts;
use larp_loader::{DetourError, detour, replace};

/// Où sont les choses dans le jeu d'origine, version 1.0.2.1.
mod ou {
    /// Ses groupes d'ouvriers, 64 octets chacun ; le groupe 0 est le premier.
    pub const GROUPES: usize = 0x71B_FD00;
    /// Les points de vue forcés, un par ouvrier.
    pub const NIVEAUX: usize = 0x876_68A0;
    /// `() -> i32` : le numéro de l'ouvrier de ce fil, −1 si ce n'en est pas un.
    pub const NUMERO: usize = 0x502_FD60;
    /// `(groupe, identifiant, descripteur)` : fabrique un groupe à cette adresse.
    pub const FABRIQUER: usize = 0x1AD_0D60;
    /// `(groupe, combien)`.
    pub const EVEILLER: usize = 0x4DA_4240;
    /// `(taille) -> adresse`.
    pub const ALLOUER: usize = 0x4F9_7130;
    /// `(réserve, modèle)`.
    pub const PREPARER: usize = 0x4DD_4EC0;
    /// Le budget où chacun de ses ouvriers prend 64 Kio en naissant : les octets pris.
    pub const BUDGET: usize = 0x71B_FA50;
}

/// Celles que l'on remplace pour de bon : où, et leurs premiers octets.
const LIRE_NIVEAU: (usize, [u8; 9]) = (0x52E_3B40, [0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0xC2, 0xD4, 0xFF]);
const LIBERER_NIVEAU: (usize, [u8; 9]) = (0xC4_8BD0, [0x48, 0x83, 0xEC, 0x28, 0xE8, 0x87, 0x71, 0x3E, 0x04]);

/// Une fonction du jeu détournée : où, ses premiers octets, et de quoi l'appeler telle qu'elle était.
pub(crate) struct Detournee {
    ou: usize,
    entree: &'static [u8],
    avant: AtomicUsize,
}

impl Detournee {
    pub(crate) const fn neuve(ou: usize, entree: &'static [u8]) -> Self {
        Self { ou, entree, avant: AtomicUsize::new(0) }
    }

    /// # Safety
    /// Comme [`detour`] : le programme est celui des octets d'`entree`, et aucun code du jeu ne tourne encore.
    pub(crate) unsafe fn poser(&self, base: usize, par: usize) -> Result<(), DetourError> {
        // SAFETY: d'après le contrat ; aucune de ces entrées ne désigne quoi que ce soit par sa place.
        unsafe { detour(base + self.ou, self.entree, &[], par, &self.avant) }
    }

    /// Où elle est dans le jeu.
    #[cfg(test)]
    pub(crate) fn ou(&self) -> usize {
        self.ou
    }

    /// La fonction telle qu'elle était.
    ///
    /// # Safety
    /// `F` est son type, et elle est posée.
    pub(crate) unsafe fn avant<F: Copy>(&self) -> F {
        // SAFETY: d'après le contrat.
        unsafe { du_jeu(self.avant.load(Acquire)) }
    }
}

/// `push rsi; sub rsp, 0x20`.
const PETITE: &[u8] = &[0x56, 0x48, 0x83, 0xEC, 0x20];

static POSER_NIVEAU: Detournee = Detournee::neuve(0x350_9850, PETITE);
static RESERVE: Detournee = Detournee::neuve(0x502_FD30, PETITE);
static RESERVE_NEUVE: Detournee = Detournee::neuve(0x25_31E0, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20]);
static OUBLIER_RESERVE: Detournee = Detournee::neuve(0x510_4C50, PETITE);
/// `vxorps xmm0, xmm0, xmm0; vmovups [rcx + 0x1a8], ymm0`.
static VIDER_CASES: Detournee = Detournee::neuve(0x1_3E60, &[0xC5, 0xF8, 0x57, 0xC0, 0xC5, 0xFC, 0x11, 0x81, 0xA8, 0x01, 0x00, 0x00]);
static BOUCLE: Detournee = Detournee::neuve(0x221_C1F0, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55]);
static REVEILLER: Detournee = Detournee::neuve(0x4DA_4200, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28]);
static FERMER: Detournee = Detournee::neuve(0x221_C3F0, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20]);
static CREER: Detournee = Detournee::neuve(0x582_CAB0, &[0x89, 0xC8, 0x49, 0x89, 0xD0]);

/// Où sont celles d'ici.
#[cfg(test)]
pub(crate) fn accroches() -> [usize; 9] {
    [&POSER_NIVEAU, &RESERVE, &RESERVE_NEUVE, &OUBLIER_RESERVE, &VIDER_CASES, &BOUCLE, &REVEILLER, &FERMER, &CREER].map(|a| a.ou())
}

/// Où est le jeu en mémoire.
static BASE: AtomicUsize = AtomicUsize::new(0);

/// La fonction du jeu à `adresse`.
///
/// # Safety
/// `F` est son type.
unsafe fn du_jeu<F: Copy>(adresse: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    // SAFETY: d'après le contrat, à la taille près, vérifiée.
    unsafe { std::mem::transmute_copy(&adresse) }
}

/// La case de l'ouvrier `numero` dans la table des points de vue ; rien pour un fil qui n'en est pas un.
///
/// # Safety
/// `table` est cette table, et `numero` ce que le jeu dit de ce fil.
unsafe fn case<'a>(table: usize, numero: i32) -> Option<&'a AtomicU32> {
    // SAFETY: d'après le contrat.
    (numero != -1).then(|| unsafe { AtomicU32::from_ptr((table as *mut u32).offset(numero as isize)) })
}

/// Celle de ce fil.
fn la_mienne<'a>() -> Option<&'a AtomicU32> {
    let base = BASE.load(Relaxed);
    // SAFETY: les endroits du jeu d'origine, dont l'empreinte a été vérifiée avant de poser quoi que ce soit.
    unsafe { case(base + ou::NIVEAUX, du_jeu::<extern "system" fn() -> i32>(base + ou::NUMERO)()) }
}

/// À la place de `+0x52e3b40` : le point de vue que cet ouvrier force, 3 s'il n'en force aucun.
extern "system" fn lire_niveau() -> u32 {
    renforts::niveau().unwrap_or_else(|| la_mienne().map_or(3, |n| n.load(Relaxed)))
}

/// À la place de `+0xc48bd0` : cet ouvrier n'en force plus.
extern "system" fn liberer_niveau() {
    if !renforts::poser_niveau(3)
        && let Some(n) = la_mienne()
    {
        n.store(3, Relaxed);
    }
}

/// Devant `+0x3509850` : cet ouvrier force `n`.
extern "system" fn poser_niveau(n: u32) {
    if !renforts::poser_niveau(n) {
        // SAFETY: la fonction du jeu, avec son argument.
        unsafe { POSER_NIVEAU.avant::<extern "system" fn(u32)>()(n) }
    }
}

/// Devant `+0x502fd30` : la réserve de cet ouvrier pour `objet`, 0 s'il n'en a pas.
extern "system" fn reserve(objet: usize) -> usize {
    // SAFETY: la fonction du jeu, avec son argument.
    renforts::reserve(objet).unwrap_or_else(|| unsafe { RESERVE.avant::<extern "system" fn(usize) -> usize>()(objet) })
}

/// Devant `+0x2531e0` : lui en fait une.
extern "system" fn reserve_neuve(objet: usize) -> usize {
    // SAFETY: l'objet que le jeu calcule ; puis sa fonction, avec son argument.
    unsafe {
        match renforts::reserve_neuve(objet) {
            Some(r) => r,
            None => RESERVE_NEUVE.avant::<extern "system" fn(usize) -> usize>()(objet),
        }
    }
}

/// Devant `+0x5104c50` : il a fini sa part.
extern "system" fn oublier_reserve(objet: usize) {
    if !renforts::oublier_reserve(objet) {
        // SAFETY: la fonction du jeu, avec son argument.
        unsafe { OUBLIER_RESERVE.avant::<extern "system" fn(usize)>()(objet) }
    }
}

/// Devant `+0x13e60` : les huit cases d'`objet` se vident, ses réserves réunies et rendues.
extern "system" fn vider_cases(objet: usize) {
    renforts::cases_videes(objet);
    // SAFETY: la fonction du jeu, avec son argument.
    unsafe { VIDER_CASES.avant::<extern "system" fn(usize)>()(objet) }
}

/// Devant `+0x221c1f0` : toute la vie d'un ouvrier.
extern "system" fn boucle(fiche: usize) -> u64 {
    // SAFETY: la fiche que le jeu donne à son ouvrier ; puis sa boucle.
    unsafe {
        renforts::ouvrier_commence(fiche);
        BOUCLE.avant::<extern "system" fn(usize) -> u64>()(fiche)
    }
}

/// Devant `+0x4da4200` : du travail vient d'entrer dans la file de `groupe`, qui pèse `somme`.
extern "system" fn reveiller(groupe: usize, somme: u32) -> u64 {
    // SAFETY: la fonction du jeu, avec ses arguments.
    let r = unsafe { REVEILLER.avant::<extern "system" fn(usize, u32) -> u64>()(groupe, somme) };
    renforts::reveil(groupe, somme);
    r
}

/// Devant `+0x221c3f0` : ferme `groupe` et rend sa mémoire.
extern "system" fn fermer(groupe: usize) -> u64 {
    renforts::groupe_ferme(groupe);
    // SAFETY: la fonction du jeu, avec son argument.
    unsafe { FERMER.avant::<extern "system" fn(usize) -> u64>()(groupe) }
}

/// Devant `+0x582cab0` : fabrique le groupe `identifiant`.
extern "system" fn creer(identifiant: u32, descripteur: usize) -> u64 {
    // SAFETY: la fonction du jeu, avec ses arguments.
    let r = unsafe { CREER.avant::<extern "system" fn(u32, usize) -> u64>()(identifiant, descripteur) };
    if identifiant == 0 {
        renforts::fabriquer();
    }
    r
}

/// Pose tout, si ce réglage est prévu et que c'est bien ce jeu-là. À appeler avant que le jeu tourne.
pub fn install(blake3_hex: &str, base: usize) {
    if !prevu(Essai::Renforts) {
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(crate::subrender::RETAIL_1_0_2_1_BLAKE3) {
        tracing::warn!("renforts (HNH) : les ouvriers de cette version du jeu ne sont pas connus ; il garde les siens seuls");
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: le jeu d'origine, d'après son empreinte, en mémoire à `base`, et aucun de ses fils ne tourne encore.
    match unsafe { poser(base) } {
        Ok(()) => tracing::info!("renforts (HNH) : onze accroches posées ; les renforts naîtront avec le groupe 0 du jeu"),
        Err(e) => tracing::warn!("renforts (HNH) : le jeu garde ses ouvriers seuls : {e}"),
    }
}

/// # Safety
/// Comme [`detour`] : `base` est le jeu d'origine, et aucun de ses fils ne tourne encore.
unsafe fn poser(base: usize) -> Result<(), DetourError> {
    // SAFETY: d'après le contrat ; chaque remplaçante a le type de la fonction dont elle prend la place.
    unsafe {
        replace(base + LIRE_NIVEAU.0, &LIRE_NIVEAU.1, lire_niveau as *const () as usize)?;
        replace(base + LIBERER_NIVEAU.0, &LIBERER_NIVEAU.1, liberer_niveau as *const () as usize)?;
        POSER_NIVEAU.poser(base, poser_niveau as *const () as usize)?;
        RESERVE.poser(base, reserve as *const () as usize)?;
        RESERVE_NEUVE.poser(base, reserve_neuve as *const () as usize)?;
        OUBLIER_RESERVE.poser(base, oublier_reserve as *const () as usize)?;
        VIDER_CASES.poser(base, vider_cases as *const () as usize)?;
        BOUCLE.poser(base, boucle as *const () as usize)?;
        REVEILLER.poser(base, reveiller as *const () as usize)?;
        FERMER.poser(base, fermer as *const () as usize)?;
        renforts::programme(renforts::Jeu {
            groupe: base + ou::GROUPES,
            fabriquer: du_jeu(base + ou::FABRIQUER),
            eveiller: du_jeu(base + ou::EVEILLER),
            allouer: du_jeu(base + ou::ALLOUER),
            preparer: du_jeu(base + ou::PREPARER),
            budget: base + ou::BUDGET,
        });
        CREER.poser(base, creer as *const () as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La case d'un ouvrier est celle de son numéro ; un autre fil n'en a pas.
    #[test]
    fn la_case_est_celle_du_numero() {
        let table: [AtomicU32; 8] = std::array::from_fn(|i| AtomicU32::new(10 + i as u32));
        let ici = table.as_ptr() as usize;
        for n in 0..8 {
            // SAFETY: une table de huit, et un numéro de 0 à 7.
            assert_eq!(unsafe { case(ici, n) }.map(|c| c.load(Relaxed)), Some(10 + n as u32));
        }
        // SAFETY: rien n'est lu.
        assert!(unsafe { case(ici, -1) }.is_none());
    }

    /// Une fonction gardée sous la forme d'une adresse se rappelle telle quelle.
    #[test]
    fn une_adresse_redevient_sa_fonction() {
        extern "system" fn double(n: u32, plus: usize) -> usize {
            2 * n as usize + plus
        }
        let adresse = double as *const () as usize;
        // SAFETY: son type.
        assert_eq!(unsafe { du_jeu::<extern "system" fn(u32, usize) -> usize>(adresse) }(20, 2), 42);
    }

    /// Une fonction comme celles du jeu, dont les premiers octets sont [`PETITE`] : le double.
    #[unsafe(naked)]
    extern "system" fn petite(n: u64) -> u64 {
        core::arch::naked_asm!("push rsi", "sub rsp, 0x20", "lea rax, [rcx + rcx]", "add rsp, 0x20", "pop rsi", "ret")
    }

    /// Détournée, la remplaçante répond, et la fonction d'avant se rappelle encore.
    #[test]
    fn un_detournement_rappelle_la_fonction_d_avant() {
        static ESSAI: Detournee = Detournee::neuve(0x40, PETITE);
        extern "system" fn plus_un(n: u64) -> u64 {
            // SAFETY: posée plus bas, de ce type.
            unsafe { ESSAI.avant::<extern "system" fn(u64) -> u64>()(n) + 1 }
        }
        let appeler: extern "system" fn(u64) -> u64 = std::hint::black_box(petite as extern "system" fn(u64) -> u64);
        assert_eq!(appeler(20), 40);
        let base = petite as *const () as usize - 0x40;
        // SAFETY: les instructions de `petite`, que cet essai est seul à appeler.
        unsafe {
            ESSAI.poser(base, plus_un as *const () as usize).expect("ces octets-là");
            assert_eq!(appeler(20), 41);
            assert!(ESSAI.poser(base, plus_un as *const () as usize).is_err(), "déjà posée : ce ne sont plus ses octets");
        }
    }
}
