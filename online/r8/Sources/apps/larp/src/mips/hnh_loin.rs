//! Textures fines plus loin (HNH), `LARP_HNH_TEXTURES_LOIN` ; coupe par defaut.
//!
//! Allume le regulateur de distances du jeu (`larp_game::mips::Distances`) et
//! lui donne, deux fois par seconde, le plafond que la carte et la reserve du
//! jeu permettent (`larp_gpu::mips::hnh_loin`). Le plancher passe a 1 : quoi que le
//! regulateur decide, le jeu ne demande jamais moins qu'aujourd'hui.
//!
//! Quatre nombres du jeu sont ecrits, jamais son code. Avant : les octets du
//! regulateur et de la lecture de son interrupteur sont compares (rien du jeu
//! ne tourne encore), puis ses reglages d'origine sont attendus (le jeu les
//! pose en demarrant) et compares. Un ecart : une ligne, et le jeu d'origine.

use std::time::Duration;

use larp_game::hooks::Function;
use larp_game::mips::Distances;
use larp_hle::mips::hnh_loin::{Bride, place, plafond, voulue};

const NOM: &str = "LARP_HNH_TEXTURES_LOIN";
const TOUR: Duration = Duration::from_millis(500);
/// Tours d'attente des reglages d'origine : dix minutes.
const ATTENTE: u32 = 1200;
/// Tours entre deux lignes du journal : une minute.
const LIGNE: u32 = 120;

/// Ce que l'initialisation du jeu pose : plancher, plafond, marches.
const ORIGINE: (f32, f32, u32) = (0.5, 1.0, 20);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Etat {
    /// Tout est encore a zero : le jeu n'a pas pose ses reglages.
    PasEncore,
    /// Les reglages d'origine, interrupteur a 0.
    Origine,
    /// Autre chose : ne rien toucher.
    Autre,
}

/// # Safety
/// `base` porte l'image que `d` decrit.
unsafe fn etat(base: usize, d: &Distances) -> Etat {
    // SAFETY: par l'appelant ; des nombres alignes de l'image.
    let (p, h, m, on) = unsafe {
        (
            super::get::<f32>(base + d.plancher),
            super::get::<f32>(base + d.plafond),
            super::get::<u32>(base + d.marches),
            super::get::<u8>(base + d.marche),
        )
    };
    if (p, h, m, on) == (0.0, 0.0, 0, 0) {
        Etat::PasEncore
    } else if (p, h, m) == ORIGINE && on == 0 {
        Etat::Origine
    } else {
        Etat::Autre
    }
}

/// Le plafond, puis l'interrupteur : le regulateur ne tourne jamais avec un
/// plancher sous 1.
///
/// # Safety
/// `base` porte l'image que `d` decrit, ses reglages d'origine vus ([`etat`]).
unsafe fn donner(base: usize, d: &Distances, vingtiemes: u32) {
    // SAFETY: par l'appelant ; des nombres alignes, que seul le regulateur lit.
    unsafe {
        super::put::<f32>(base + d.plancher, 1.0);
        super::put::<f32>(base + d.plafond, plafond(vingtiemes));
        std::sync::atomic::fence(std::sync::atomic::Ordering::Release);
        super::put::<u8>(base + d.marche, 1);
    }
}

/// Pose le suivi si l'interrupteur le demande ; appele a l'installation, avant
/// que le jeu tourne.
pub(super) fn poser(blake3_hex: &str, base: usize) {
    let Some(n) = voulue(std::env::var(NOM).ok().as_deref()) else { return };
    let Some(d) = larp_game::mips::distances(blake3_hex) else {
        tracing::warn!("textures plus loin (HNH) : pas d'adresse pour ce programme ; le jeu d'origine");
        return;
    };
    let pareil = |f: &Function| {
        // SAFETY: l'image est posee a `base` ; ces octets sont lus.
        unsafe { std::slice::from_raw_parts((base + f.rva) as *const u8, f.entry.len()) == f.entry }
    };
    if !pareil(&d.regulateur) || !pareil(&d.lecture) {
        tracing::warn!("textures plus loin (HNH) : le regulateur du jeu n'est pas celui attendu ; le jeu d'origine");
        return;
    }
    let fil = std::thread::Builder::new().name("hnh-textures-loin".into()).spawn(move || suivre(base, d, n));
    if let Err(e) = fil {
        tracing::warn!("textures plus loin (HNH) : pas de fil ({e}) ; le jeu d'origine");
    }
}

fn suivre(base: usize, d: &'static Distances, n: u32) {
    let mut attente = 0;
    loop {
        std::thread::sleep(TOUR);
        // SAFETY: l'image reste posee tant que le programme vit.
        match unsafe { etat(base, d) } {
            Etat::Origine => break,
            Etat::PasEncore if attente < ATTENTE => attente += 1,
            e => {
                tracing::warn!("textures plus loin (HNH) : reglages du regulateur {e:?} ; le jeu d'origine");
                return;
            }
        }
    }
    tracing::info!(
        "textures plus loin (HNH) : distances du jeu jusqu'a {:.2} fois, tant que la carte et la reserve ont de la place",
        n as f32 / 20.0
    );
    let mut bride = Bride::new(n);
    let (mut haut, mut bas, mut pleine, mut tours) = (20, u64::MAX, 0, 0u32);
    loop {
        let p = place();
        let v = bride.tour(&p);
        // SAFETY: les reglages d'origine ont ete vus.
        unsafe { donner(base, d, v) };
        haut = haut.max(v);
        bas = bas.min(p.carte.unwrap_or(0));
        pleine = pleine.max(p.centiemes().unwrap_or(100));
        tours += 1;
        if tours == LIGNE {
            // SAFETY: un nombre aligne de l'image.
            let carre = unsafe { super::get::<f32>(base + d.carre) };
            tracing::info!(
                "textures plus loin (HNH) : distances x{:.2} dans le jeu (permis x{:.2}, au plus x{:.2} cette minute, voulu \
                 x{:.2}) ; {} Mio libres sur la carte au plus bas, reserve du jeu pleine a {} % au plus ; baisse {} fois",
                carre.max(0.0).sqrt(),
                v as f32 / 20.0,
                haut as f32 / 20.0,
                n as f32 / 20.0,
                bas >> 20,
                pleine,
                bride.baisses
            );
            (haut, bas, pleine, tours) = (20, u64::MAX, 0, 0);
        }
        std::thread::sleep(TOUR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Distances = Distances {
        blake3: "essai",
        regulateur: Function { rva: 0, entry: &[], rip_relative: &[] },
        lecture: Function { rva: 0, entry: &[], rip_relative: &[] },
        plancher: 4,
        plafond: 8,
        lissee: 12,
        carre: 16,
        marche: 20,
        marches: 24,
    };

    fn bloc(p: f32, h: f32, on: u8, m: u32) -> [u32; 8] {
        [0xAAAA_AAAA, p.to_bits(), h.to_bits(), 0xBBBB_BBBB, 0xCCCC_CCCC, u32::from(on) | 0xDDDD_DD00, m, 0xEEEE_EEEE]
    }

    #[test]
    fn ne_touche_que_les_reglages_d_origine() {
        let vu = |b: &[u32; 8]| unsafe { etat(b.as_ptr() as usize, &D) };
        assert_eq!(vu(&bloc(0.0, 0.0, 0, 0)), Etat::PasEncore);
        assert_eq!(vu(&bloc(0.5, 1.0, 0, 20)), Etat::Origine);
        for b in [bloc(0.5, 1.0, 1, 20), bloc(0.5, 1.2, 0, 20), bloc(0.4, 1.0, 0, 20), bloc(0.5, 1.0, 0, 10), bloc(0.0, 1.0, 0, 20)] {
            assert_eq!(vu(&b), Etat::Autre, "{b:x?}");
        }
    }

    #[test]
    fn ecrit_trois_nombres_et_rien_autour() {
        let mut b = bloc(0.5, 1.0, 0, 20);
        unsafe { donner(b.as_mut_ptr() as usize, &D, 26) };
        assert_eq!(b, bloc(1.0, plafond(26), 1, 20));
        unsafe { donner(b.as_mut_ptr() as usize, &D, 20) };
        assert_eq!(b, bloc(1.0, 1.0, 1, 20));
    }

    #[test]
    fn sans_interrupteur_rien_n_est_lu() {
        // Une adresse impossible : la moindre lecture ferait tomber l'essai.
        if std::env::var_os(NOM).is_none() {
            poser("essai", 0);
            poser(larp_game::mips::mips("00").map_or("00", |m| m.blake3), usize::MAX);
        }
    }
}
