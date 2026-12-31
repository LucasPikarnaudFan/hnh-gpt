// SPDX-License-Identifier: GPL-3.0-or-later
//! `hnh_online.dll` : relie quatre PC, un hote et trois invites. La frontiere est `hnh_online_api.h`.
//! Rien ne s'ouvre tant que le jeu n'appelle pas `hnh_online_heberger` ou `hnh_online_rejoindre`.

pub mod adresses;
pub mod api;
pub mod arbitre;
pub mod club;
pub mod code;
pub mod copies;
pub mod heure;
pub mod identite;
pub mod modules;
pub mod ordre;
mod paquets;
mod porte;
pub mod reprise;
pub mod reseau;
pub mod seance;
pub mod statut;

use api::*;
use hnh_contrat::lire_ligne;
use hnh_noyau::Refus;
use reseau::{Partie, Reglages};
use statut::Statut;
use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

struct Salle {
    partie: Option<Arc<Partie>>,
    sortante: Option<Arc<Partie>>,
    dernier: Statut,
}
static SALLE: Mutex<Salle> = Mutex::new(Salle { partie: None, sortante: None, dernier: Statut::Coupe });

/// Aucune panique ne traverse la frontiere : `sinon` est rendu a la place.
fn garde<R>(sinon: R, f: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(sinon)
}
fn salle<R>(f: impl FnOnce(&mut Salle) -> R) -> R {
    f(&mut SALLE.lock().unwrap_or_else(PoisonError::into_inner))
}
/// La partie en cours. Chaque appel du jeu passe ici : c'est a cela qu'on voit qu'il vit.
fn partie() -> Option<Arc<Partie>> {
    let p = salle(|s| s.partie.clone())?;
    p.le_jeu_parle();
    Some(p)
}

/// Ecrit le texte, fini par un zero. Trop petit : rien n'est ecrit qu'un zero, et la longueur voulue est rendue en negatif.
unsafe fn poser_texte(t: &str, vers: *mut c_char, taille: u32) -> i32 {
    if vers.is_null() || taille == 0 {
        return -(t.len() as i32) - 1;
    }
    let tient = t.len() < taille as usize;
    let n = if tient { t.len() } else { 0 };
    // SAFETY : `vers` a `taille` octets (contrat de l'en-tete) et n + 1 <= taille.
    unsafe {
        std::ptr::copy_nonoverlapping(t.as_ptr(), vers.cast::<u8>(), n);
        *vers.add(n) = 0;
    }
    if tient { n as i32 } else { -(t.len() as i32) - 1 }
}

fn nombre_de(s: &Statut) -> i32 {
    match s {
        Statut::InternetFerme => -1,
        Statut::CodeMalEcrit => -2,
        _ => -4,
    }
}

fn ouvrir(f: impl FnOnce() -> Result<Arc<Partie>, (i32, Statut)>) -> i32 {
    salle(|s| {
        if s.sortante.as_ref().is_some_and(|p| !p.finie()) {
            return -3;
        }
        s.sortante = None;
        if s.partie.as_ref().is_some_and(|p| !matches!(p.phase(), COUPE | PERDU)) {
            return -3;
        }
        match f() {
            Ok(p) => {
                s.partie = Some(p);
                0
            }
            Err((r, e)) => {
                (s.partie, s.dernier) = (None, e);
                r
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_version() -> u32 {
    VERSION
}

/// 0 : parti ; -1 : internet pas encore ouvert ; -3 : une partie est deja ouverte ; -4 : panne.
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_heberger() -> i32 {
    garde(-4, || ouvrir(|| Partie::heberger(Reglages::lire()).map_err(|s| (nombre_de(&s), s))))
}

/// # Safety
/// `texte` a `taille` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_code(texte: *mut c_char, taille: u32) -> i32 {
    garde(0, || unsafe { poser_texte(&partie().map(|p| p.code()).unwrap_or_default(), texte, taille) })
}

/// Comme `hnh_online_heberger`, et -2 : code mal ecrit.
/// # Safety
/// `code` est un texte fini par un zero, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_rejoindre(code: *const c_char) -> i32 {
    garde(-4, || {
        let texte = if code.is_null() { String::new() } else { unsafe { CStr::from_ptr(code) }.to_string_lossy().into_owned() };
        ouvrir(|| Partie::rejoindre(&texte, Reglages::lire()).map_err(|s| (nombre_de(&s), s)))
    })
}

/// 0 : parti ; -1 : chemin pas permis ; -2 : ordre ou code faux ; -3 : une partie est deja ouverte ; -4 : panne ; -5 : identite abimee.
/// # Safety
/// `ordre_json` est un texte fini par un zero, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_ouvrir(ordre_json: *const c_char) -> i32 {
    garde(-4, || {
        // Pas de l'UTF-8 : l'ordre sera refuse comme illisible.
        let texte = if ordre_json.is_null() { None } else { Some(unsafe { CStr::from_ptr(ordre_json) }.to_string_lossy()) };
        ouvrir_avec(texte.as_deref(), modules::Permis::default())
    })
}

/// Comme `hnh_online_ouvrir`, avec une autre liste de ceux qui gardent leurs mods : pour les essais. Pas dans l'interface C.
#[doc(hidden)]
pub fn ouvrir_avec(ordre: Option<&str>, permis: modules::Permis) -> i32 {
    ouvrir(|| {
        seance::ouvrir(ordre, permis).map_err(|r| {
            let nombre = match r.code.split('.').next().unwrap_or_default() {
                "chemin" | "relais" => -1,
                _ if r.code == "ordre.accord" => -1,
                "panne" => -4,
                "identite" | "dossier" => -5,
                _ => -2,
            };
            (nombre, Statut::Refuse(r.texte))
        })
    })
}

/// 0 : partie ; -1 : pas en ligne avec une seance ; -2 : ligne illisible ; -3 : trop de demandes d'un coup ; -10 : panne.
/// # Safety
/// `ligne` est un texte fini par un zero, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_demander(ligne: *const c_char) -> i32 {
    garde(-10, || {
        let lue = if ligne.is_null() { None } else { unsafe { CStr::from_ptr(ligne) }.to_str().ok() };
        let lue = lue.map(lire_ligne);
        // Le Club vit aussi sans partie : après « Quitter », le joueur voit encore ses amis.
        if let Some(Ok((module, quoi))) = &lue
            && module == club::MODULE
        {
            return club::demander(quoi.clone());
        }
        let Some(p) = partie().filter(|p| p.a_une_seance() && !p.finie()) else { return -1 };
        match lue {
            Some(Ok((module, quoi))) => if p.demander(module, quoi) { 0 } else { -3 },
            _ => -2,
        }
    })
}

/// La longueur de la ligne suivante, 0 : aucune. Trop petit : la longueur voulue en negatif, et la ligne reste.
/// # Safety
/// `texte` a `taille` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_ligne(texte: *mut c_char, taille: u32) -> i32 {
    garde(0, || {
        let poser = |l: &str| {
            let n = unsafe { poser_texte(l, texte, taille) };
            (n >= 0, n)
        };
        partie().and_then(|p| p.ligne(poser)).or_else(|| club::ligne(poser)).unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_quitter() {
    garde((), || {
        salle(|s| {
            if let Some(p) = s.partie.take() {
                // Avant de partir : la main passee, la seance garde de quoi revenir chez celui qui l'a prise.
                p.oublier_la_reprise();
                if p.sortir_du_salon() {
                    s.sortante = Some(p);
                }
            }
            s.dernier = Statut::Coupe;
        })
    })
}

/// Le jeu se ferme pour de bon : comme `hnh_online_quitter`, puis attend que la main soit passee et le dernier mot parti, `ms_max` au plus (deux
/// secondes, quoi qu'on demande). 1 : tout est dit, ou il n'y avait pas de partie ; 0 : le temps a manque. Le moteur l'appelle, jamais le fil du jeu.
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_fermer(ms_max: u32) -> i32 {
    garde(0, || {
        let Some(p) = salle(|s| s.partie.clone().or_else(|| s.sortante.clone())) else { return 1 };
        hnh_online_quitter();
        i32::from(p.fermer_le_jeu(Duration::from_millis(u64::from(ms_max.min(2_000)))))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_phase() -> u32 {
    garde(COUPE, || partie().map_or(COUPE, |p| p.phase()))
}
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_place() -> u32 {
    garde(0, || partie().map_or(0, |p| p.place()))
}
/// La place de l'hote du moment, qui peut changer en cours de partie ; `0xFFFFFFFF` : pas en ligne.
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_place_hote() -> u32 {
    garde(u32::MAX, || partie().map_or(u32::MAX, |p| p.place_hote()))
}
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_presents() -> u32 {
    garde(0, || partie().map_or(0, |p| p.presents()))
}
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_ping_ms(place: u32) -> u32 {
    garde(0, || partie().map_or(0, |p| p.ping_ms(place)))
}

/// Diagnostic facultatif, ne change aucun paquet ni aucune structure d'état.
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_age_etat_ms(place: u32) -> u32 {
    garde(u32::MAX, || partie().map_or(u32::MAX, |p| p.age_etat_ms(place)))
}

/// Diagnostic facultatif lui aussi : ce qui ralentit nos envois. Zéro : rien.
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_freins() -> u32 {
    garde(0, || partie().map_or(0, |p| p.freins()))
}

/// # Safety
/// `etat` : un `HnhEtat` lisible, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_envoyer_etat(etat: *const HnhEtat) {
    garde((), || {
        if let (false, Some(p)) = (etat.is_null(), partie()) {
            let _ = p.poser_etat(&unsafe { etat.read_unaligned() });
        }
    })
}
/// # Safety
/// `vehicule` : un `HnhVehicule` lisible, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_envoyer_vehicule(vehicule: *const HnhVehicule) {
    garde((), || {
        if let (false, Some(p)) = (vehicule.is_null(), partie()) {
            let _ = p.poser_vehicule(&unsafe { vehicule.read_unaligned() });
        }
    })
}
/// 0 : il partira. Negatif : refuse, il ne partira pas (les nombres de `hnh_noyau::Refus`, et -10 : panne).
/// # Safety
/// `evenement` : un `HnhEvenement` lisible, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_envoyer_evenement(evenement: *const HnhEvenement) -> i32 {
    garde(-10, || {
        let Some(p) = partie() else { return Refus::PAS_EN_LIGNE.0 };
        if evenement.is_null() {
            return Refus::HORS_BORNES.0;
        }
        p.poser_evenement(&unsafe { evenement.read_unaligned() }).map_or_else(|r| r.0, |()| 0)
    })
}
/// # Safety
/// `lisse` : la place d'un `HnhEtat`, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_lire_etat(place: u32, lisse: *mut HnhEtat) -> i32 {
    garde(0, || match partie().and_then(|p| p.lire_etat(place)) {
        Some(e) if !lisse.is_null() => {
            unsafe { lisse.write_unaligned(e) };
            1
        }
        _ => 0,
    })
}
/// # Safety
/// `liste` : la place de `au_plus` `HnhVehicule`, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_lire_vehicules(liste: *mut HnhVehicule, au_plus: u32) -> i32 {
    garde(0, || {
        let Some(p) = partie().filter(|_| !liste.is_null()) else { return 0 };
        let v = p.lire_vehicules();
        let n = v.len().min(au_plus as usize);
        for (i, x) in v.into_iter().take(n).enumerate() {
            unsafe { liste.add(i).write_unaligned(x) };
        }
        n as i32
    })
}
/// Quatre bits par place ; 15 : pas encore connu.
#[unsafe(no_mangle)]
pub extern "C" fn hnh_online_maitres() -> u32 {
    let inconnus = hnh_noyau::MAITRES_INCONNUS.into();
    garde(inconnus, || partie().map_or(inconnus, |p| p.maitres()))
}
/// 0 : pris ; -1 : pas en ligne ; -2 : une valeur hors bornes, rien n'est pris.
/// # Safety
/// `liste` : `n` `HnhMonde` lisibles, ou nul si `n` vaut zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_envoyer_monde(liste: *const HnhMonde, n: u32) -> i32 {
    garde(Refus::HORS_BORNES.0, || {
        let Some(p) = partie() else { return Refus::PAS_EN_LIGNE.0 };
        // Avant de lire un seul octet : le jeu ne se trompe pas de taille.
        if n as usize > MONDE_MAX || n > 0 && liste.is_null() {
            return Refus::HORS_BORNES.0;
        }
        let lue: Vec<_> = (0..n as usize).map(|i| unsafe { liste.add(i).read_unaligned() }).collect();
        p.poser_monde(&lue).map_or_else(|r| r.0, |()| 0)
    })
}
/// # Safety
/// `liste` : la place de `au_plus` `HnhMonde`, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_lire_monde(liste: *mut HnhMonde, au_plus: u32) -> i32 {
    garde(0, || {
        let Some(p) = partie().filter(|_| !liste.is_null()) else { return 0 };
        let v = p.lire_monde();
        let n = v.len().min(au_plus as usize);
        for (i, x) in v.into_iter().take(n).enumerate() {
            unsafe { liste.add(i).write_unaligned(x) };
        }
        n as i32
    })
}

// ---- un seul monde, a la taille du plus petit PC (1.17) ----

/// # Safety
/// `mien` : un `HnhBudget` lisible, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_dire_budget(mien: *const HnhBudget) {
    garde((), || {
        if let (false, Some(p)) = (mien.is_null(), partie()) {
            p.dire_budget(unsafe { mien.read_unaligned() });
        }
    })
}
/// 2 a 4 : combien partagent ma rue, moi compris ; 0 : je suis seul ; -1 : pas en ligne.
/// # Safety
/// `commun` : la place d'un `HnhBudget`, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_budget(commun: *mut HnhBudget) -> i32 {
    garde(-1, || {
        let Some((combien, b)) = partie().and_then(|p| p.budget()) else { return -1 };
        if !commun.is_null() {
            unsafe { commun.write_unaligned(b) };
        }
        combien as i32
    })
}
/// 0 : pris ; -1 : pas en ligne ; -2 : hors bornes, rien n'est pris.
/// # Safety
/// `numeros` : `n` nombres lisibles, ou nul si `n` vaut zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_dire_montre(numeros: *const u16, n: u32) -> i32 {
    garde(Refus::HORS_BORNES.0, || {
        let Some(p) = partie() else { return Refus::PAS_EN_LIGNE.0 };
        if n as usize > MONDE_LIRE || n > 0 && numeros.is_null() {
            return Refus::HORS_BORNES.0;
        }
        let lus: Vec<u16> = (0..n as usize).map(|i| unsafe { numeros.add(i).read_unaligned() }).collect();
        p.dire_montre(&lus).map_or_else(|r| r.0, |()| 0)
    })
}
/// Combien cette place en montre, meme si `au_plus` est plus petit ; -1 : pas encore dit, ou ce n'est pas ma foule.
/// # Safety
/// `numeros` : la place de `au_plus` nombres, ou nul.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_montre(place: u32, numeros: *mut u16, au_plus: u32) -> i32 {
    garde(-1, || {
        let Some(liste) = partie().and_then(|p| p.montre(place)) else { return -1 };
        let ecrits = if numeros.is_null() { 0 } else { au_plus as usize };
        for (i, x) in liste.iter().take(ecrits).enumerate() {
            unsafe { numeros.add(i).write_unaligned(*x) };
        }
        liste.len() as i32
    })
}
/// Le service recu depuis l'appel d'avant, en une ligne ; 0 : rien a dire.
/// # Safety
/// `texte` a `taille` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_journal(texte: *mut c_char, taille: u32) -> i32 {
    garde(0, || {
        let ligne = partie().map(|p| p.journal()).unwrap_or_default();
        unsafe { poser_texte(&ligne, texte, taille) }
    })
}

/// # Safety
/// `suivant` : la place d'un `HnhEvenement`, ou nul (rien n'est alors retire de la file).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_evenement(suivant: *mut HnhEvenement) -> i32 {
    garde(0, || {
        if suivant.is_null() {
            return 0;
        }
        match partie().and_then(|p| p.evenement()) {
            Some(e) => {
                unsafe { suivant.write_unaligned(e) };
                1
            }
            None => 0,
        }
    })
}
/// # Safety
/// `texte` a `taille` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hnh_online_statut(texte: *mut c_char, taille: u32, anglais: i32) -> i32 {
    garde(0, || {
        let s = partie().map_or_else(|| salle(|s| s.dernier.clone()), |p| p.statut());
        unsafe { poser_texte(&s.texte(anglais != 0), texte, taille) }
    })
}
