//! HNH, 28 déc. 2026 : charge le menu de mods du mode solo. Coupé par défaut : sans `LARP_HNH_MENU_MODS=<dossier>`, rien
//! n'est cherché, rien n'est lu, rien n'est chargé.
//!
//! Le dossier contient `shvi\shvi_core.dll` (le noyau « ScriptHook VI », GPL-3.0, compilé par nous depuis ses sources),
//! `shvi\plugins\trainer.asi` (le menu) et `shvi\natives\<version>.json`. Il est hors du dossier du jeu. Le noyau reçoit
//! l'adresse du jeu une fois celui-ci en place, avant qu'il tourne ; il se coupe de lui-même, et pour de bon, dès qu'une
//! session en ligne ou un anti-triche apparaît.
//!
//! Le menu est dessiné par ce moteur, qui lui donne aussi ses touches (`larp_hle::modules::gameinput::hnh_mods`). Un noyau
//! qui sait recevoir des ordres (son entrée `hnh_order`) a une vraie fenêtre, à la souris
//! (`larp_gpu::overlay::hnh_fenetre`) ; un plus ancien garde son panneau de texte (`larp_gpu::overlay::hnh_mods`).
//!
//! Le démarrage hébergé suit `scripthook_host.rs` du mod 4PlayersCoop 1.1.0 (GPL-3.0-or-later).

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use larp_gpu::overlay::{hnh_fenetre as fenetre, hnh_mods as panneau};
use larp_hle::modules::gameinput::hnh_mods as touches;

/// La seule version du jeu que le menu connaisse : Xbox 1.0.2.1.
const VERSION: u32 = 1_794_606_036;
/// Chercher les bibliothèques d'une bibliothèque à côté d'elle, puis dans Windows, nulle part ailleurs.
const CHERCHER: u32 = 0x1100;

/// Ce que le noyau attend de qui a mis le jeu en place.
#[repr(C)]
struct Titre {
    taille: u32,
    version: u32,
    image: *mut c_void,
    octets: u64,
    chemin: *const u16,
}

/// Le rappel d'affichage (`src/core/hnh_host.h` du menu).
#[repr(C)]
struct Hote {
    taille: u32,
    version: u32,
    panneau: unsafe extern "C" fn(*const u8, u32, *mut c_void),
    a_moi: *mut c_void,
}

const _: () = assert!(size_of::<Titre>() == 32 && size_of::<Hote>() == 24);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(chemin: *const u16, fichier: *mut c_void, comment: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, nom: *const u8) -> *const c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
    #[cfg(test)]
    fn GetModuleHandleW(nom: *const u16) -> *mut c_void;
}

/// Le menu dit ce qu'il montre, depuis un fil de scripts du jeu.
unsafe extern "C" fn montrer(texte: *const u8, longueur: u32, _: *mut c_void) {
    // Rien de ce qui casse ici ne doit remonter dans le menu.
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: le menu donne un texte de cette longueur, à lui le temps de l'appel.
        let octets = if texte.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(texte, longueur as usize) } };
        let texte = String::from_utf8_lossy(octets);
        if fenetre::branchee() {
            // Un message seul (l'arme qu'on vient de choisir), fenêtre fermée : le petit panneau de texte, parti 0,8 s après
            // le dernier envoi. Fenêtre ouverte, il s'y lit déjà.
            if texte.starts_with("M\t") {
                if !fenetre::visible() {
                    panneau::montrer(&texte);
                }
                return;
            }
            return fenetre::recevoir(&texte);
        }
        touches::ouvert(texte.starts_with("T\t"));
        panneau::montrer(&texte);
    });
}

/// Le dossier du menu et son noyau, en chemins complets, s'ils sont hors du dossier du jeu.
fn trouver(dossier: &Path, jeu: &Path) -> std::io::Result<(PathBuf, PathBuf)> {
    let jeu = jeu.canonicalize()?;
    let racine = dossier.canonicalize()?;
    let noyau = racine.join("shvi").join("shvi_core.dll").canonicalize()?;
    if racine.starts_with(&jeu) || !noyau.starts_with(&racine) {
        return Err(std::io::Error::other("le menu doit être hors du dossier du jeu"));
    }
    Ok((racine, noyau))
}

fn large(chemin: &Path) -> Vec<u16> {
    chemin.as_os_str().encode_wide().chain([0]).collect()
}

/// La langue du menu, écrite à côté de lui par ce qui lance le jeu ; français sans elle.
fn en_anglais(racine: &Path) -> bool {
    std::fs::read_to_string(racine.join("shvi").join("hnh_langue.txt")).is_ok_and(|l| l.trim_start_matches('\u{feff}').trim() == "en")
}

/// À appeler une fois le jeu en place, juste avant qu'il tourne.
pub(crate) fn start(jeu: &Path, base: usize, octets: u64, version: u32) {
    let Some(dossier) = std::env::var_os("LARP_HNH_MENU_MODS").filter(|d| !d.is_empty()) else { return };
    match charger(Path::new(&dossier), jeu, base, octets, version) {
        Ok(()) => tracing::info!("menu de mods (HNH) : chargé ; F4 l'ouvre une fois dans le monde (son journal : shvi\\shvi.log)"),
        Err(e) => tracing::warn!("menu de mods (HNH) : pas chargé : {e} ; le jeu continue sans lui"),
    }
}

fn charger(dossier: &Path, jeu: &Path, base: usize, octets: u64, version: u32) -> Result<(), String> {
    if version != VERSION {
        return Err(format!("pas la bonne version du jeu ({version})"));
    }
    let (racine, noyau) = trouver(dossier, jeu).map_err(|e| e.to_string())?;
    // SAFETY: un chemin complet, terminé par zéro.
    let module = unsafe { LoadLibraryExW(large(&noyau).as_ptr(), std::ptr::null_mut(), CHERCHER) };
    if module.is_null() {
        return Err(format!("Windows a refusé le noyau : {}", std::io::Error::last_os_error()));
    }
    // SAFETY: un module vivant ; des noms terminés par zéro.
    let entrees = [c"hnh_host", c"hnh_key", c"victory_on_title_mapped"].map(|nom| unsafe { GetProcAddress(module, nom.as_ptr().cast()) });
    if entrees.iter().any(|e| e.is_null()) {
        // SAFETY: rien n'en a été appelé.
        unsafe { FreeLibrary(module) };
        return Err("ce noyau n'est pas celui compilé pour ce moteur".to_owned());
    }
    // SAFETY: comme au-dessus.
    let ordonner = unsafe { GetProcAddress(module, c"hnh_order".as_ptr().cast()) };
    let hote = |version| Hote { taille: size_of::<Hote>() as u32, version, panneau: montrer, a_moi: std::ptr::null_mut() };
    // Le noyau trouve son dossier d'après le chemin du jeu : on lui en donne un à côté de `shvi`, gardé pour toujours.
    let chemin: &'static [u16] = Box::leak(large(&racine.join("game_scarlett_master.exe")).into_boxed_slice());
    let titre =
        Titre { taille: size_of::<Titre>() as u32, version: 1, image: base as *mut c_void, octets, chemin: chemin.as_ptr() };
    // SAFETY: les formes de `hnh_host.h` et de `host_info.h` ; le jeu reste en place et le noyau n'est jamais déchargé.
    let code = unsafe {
        let hnh_host: unsafe extern "C" fn(*const Hote) -> i32 = std::mem::transmute(entrees[0]);
        let demarrer: unsafe extern "C" fn(*const Titre) -> i32 = std::mem::transmute(entrees[2]);
        // La forme 2 est celle de la fenêtre ; un noyau qui la refuse reçoit la 1, celle du panneau de texte.
        let code = if !ordonner.is_null() && hnh_host(&hote(2)) == 0 {
            fenetre::brancher(std::mem::transmute::<*const c_void, fenetre::Ordonner>(ordonner), en_anglais(&racine));
            0
        } else {
            hnh_host(&hote(1))
        };
        match code {
            0 => demarrer(&titre),
            code => code,
        }
    };
    if code != 0 {
        return Err(format!("le noyau a refusé (code {code})"));
    }
    // SAFETY: la forme de `hnh_key`.
    touches::brancher(unsafe { std::mem::transmute::<*const c_void, touches::Recevoir>(entrees[1]) });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_menu_reste_hors_du_dossier_du_jeu() {
        let ici = std::env::temp_dir().join(format!("hnh-mods-{}", std::process::id()));
        let (jeu, menu) = (ici.join("jeu"), ici.join("menu"));
        for d in [jeu.join("mods").join("shvi"), menu.join("shvi")] {
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("shvi_core.dll"), b"pas une bibliotheque").unwrap();
        }
        assert!(trouver(&menu, &jeu).is_ok_and(|(r, n)| n.starts_with(&r) && n.ends_with("shvi/shvi_core.dll")));
        assert!(trouver(&jeu.join("mods"), &jeu).is_err());
        assert!(trouver(&ici.join("absent"), &jeu).is_err());
        assert!(!en_anglais(&menu), "pas de langue : français");
        for (texte, anglais) in [("en", true), ("\u{feff}en\r\n", true), ("fr", false), ("english", false)] {
            std::fs::write(menu.join("shvi").join("hnh_langue.txt"), texte).unwrap();
            assert_eq!(en_anglais(&menu), anglais, "{texte:?}");
        }
        // Une autre version du jeu : rien n'est même cherché. Un fichier qui n'est pas une bibliothèque : une phrase, pas un arrêt.
        assert!(charger(&menu, &jeu, 0x1000, 0x1000, VERSION + 1).is_err_and(|e| e.contains("version")));
        assert!(charger(&menu, &jeu, 0x1000, 0x1000, VERSION).is_err_and(|e| e.contains("Windows a refusé")));
        std::fs::remove_dir_all(&ici).unwrap();
    }

    /// Le vrai noyau, si on donne son dossier (`HNH_MENU=<dossier du menu compilé>`) : il se charge, donne ses entrées, et ne
    /// fait rien d'une touche ou d'un ordre avant l'heure. La carte graphique n'est pas touchée, et l'essai le vérifie.
    #[test]
    fn le_vrai_noyau_a_ses_entrees() {
        let Some(dossier) = std::env::var_os("HNH_MENU").map(PathBuf::from) else { return };
        let jeu = std::env::temp_dir();
        let (_, noyau) = trouver(&dossier, &jeu).unwrap();
        // SAFETY: un chemin complet, terminé par zéro ; des noms terminés par zéro.
        unsafe {
            let module = LoadLibraryExW(large(&noyau).as_ptr(), std::ptr::null_mut(), CHERCHER);
            assert!(!module.is_null(), "{}", std::io::Error::last_os_error());
            for nom in [c"hnh_host", c"hnh_key", c"hnh_order", c"victory_on_title_mapped"] {
                assert!(!GetProcAddress(module, nom.as_ptr().cast()).is_null(), "{nom:?}");
            }
            let touche: touches::Recevoir = std::mem::transmute(GetProcAddress(module, c"hnh_key".as_ptr().cast()));
            touche(0x73, 1); // Avant le démarrage : sans effet, sans faute.
            let ordre: fenetre::Ordonner = std::mem::transmute(GetProcAddress(module, c"hnh_order".as_ptr().cast()));
            ordre(b"1\touvre".as_ptr(), 7);
            ordre(std::ptr::null(), 7);
            // Les deux formes d'accueil : la première reçue gagne, la même se redit.
            let accueil: unsafe extern "C" fn(*const Hote) -> i32 = std::mem::transmute(GetProcAddress(module, c"hnh_host".as_ptr().cast()));
            let hote = |version| Hote { taille: 24, version, panneau: montrer, a_moi: std::ptr::null_mut() };
            assert_ne!(accueil(&hote(3)), 0);
            assert_eq!(accueil(&hote(2)), 0);
            for dll in ["D3D12Core.dll", "nvwgf2umx.dll"] {
                assert!(GetModuleHandleW(large(Path::new(dll)).as_ptr()).is_null(), "{dll} est chargé");
            }
        }
        println!("noyau essayé : {}", noyau.display());
    }
}
