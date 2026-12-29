//! HNH, 28 déc. 2026 : les touches du menu de mods du mode solo (`apps/larp`, `hnh_mods.rs`). Sans lui, rien ici ne change
//! une touche.
//!
//! F4 l'ouvre et le ferme : VODKA prend F5 à F11, le jeu ne prend pas F4. Menu ouvert, les flèches, Entrée, Retour arrière
//! et le pavé numérique sont à lui ; tout le reste va toujours au jeu, qu'on puisse marcher ou conduire pendant ce temps.
//! C'est le menu en texte ; celui qui a une fenêtre passe par [`super::hnh_fenetre`].

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use larp_gpu::overlay::hnh_fenetre as fenetre;

use super::KeyState;

const OUVRIR: u8 = 0x73;
/// F4, puis les touches du menu ouvert : haut, bas, gauche, droite, Entrée, Retour arrière, et le pavé 8, 2, 4, 6, 5, 0, 9, 3.
const TOUCHES: [u8; 15] = [OUVRIR, 0x26, 0x28, 0x25, 0x27, 0x0D, 0x08, 0x68, 0x62, 0x64, 0x66, 0x65, 0x60, 0x69, 0x63];
/// Celles qui se répètent, tenues : les flèches et le pavé qui en tient lieu.
const REPETEES: [u8; 8] = [0x26, 0x28, 0x25, 0x27, 0x68, 0x62, 0x64, 0x66];
const AVANT_DE_REPETER: Duration = Duration::from_millis(400);
const REPETER: Duration = Duration::from_millis(70);
/// Avancer et reculer, pour le vol libre : la place des touches W et S d'un clavier américain (Z et S ici), et la lettre
/// que le menu attend.
const VOL: [(u32, u8); 2] = [(0x11, b'W'), (0x1F, b'S')];

/// `touche, appuyée` : ce que le menu donne pour les recevoir.
pub type Recevoir = unsafe extern "C" fn(u32, i32);

static RECEVOIR: OnceLock<Recevoir> = OnceLock::new();
static OUVERT: AtomicBool = AtomicBool::new(false);
/// Les touches prises par le menu et pas encore relâchées, un bit par rang dans [`TOUCHES`].
static PRISES: AtomicU32 = AtomicU32::new(0);
/// Les touches tenues au dernier relevé, prises ou non.
static TENUES: AtomicU32 = AtomicU32::new(0);
static ETAT: Mutex<Etat> = Mutex::new(Etat { vol: 0, encore: None });

struct Etat {
    /// Celles du vol libre tenues au dernier relevé.
    vol: u32,
    /// Celle qui se répète, et quand.
    encore: Option<(u8, Instant)>,
}

/// Le menu est chargé : il recevra ses touches.
pub fn brancher(recevoir: Recevoir) {
    let _ = RECEVOIR.set(recevoir);
}

/// Le menu s'ouvre ou se ferme.
pub fn ouvert(oui: bool) {
    OUVERT.store(oui, Relaxed);
}

fn rang(vk: u8) -> Option<usize> {
    TOUCHES.iter().position(|&t| t == vk)
}

/// Une touche que le jeu ne doit pas voir, lue entre deux relevés.
pub(crate) fn cachee(vk: u8) -> bool {
    if RECEVOIR.get().is_none() {
        return false;
    }
    if fenetre::branchee() { super::hnh_fenetre::cachee(vk) } else { rang(vk).is_some_and(a_lui) }
}

/// F4, les touches prises, et celles que le prochain relevé prendra : menu ouvert, pas encore tenues au dernier. Une touche
/// que l'on tenait déjà en ouvrant le menu reste au jeu, ici comme dans [`trier`].
fn a_lui(k: usize) -> bool {
    let bit = 1u32 << k;
    TOUCHES[k] == OUVRIR || PRISES.load(Relaxed) & bit != 0 || OUVERT.load(Relaxed) && TENUES.load(Relaxed) & bit == 0
}

/// Donne ses touches au menu, et rend celles qui vont au jeu.
pub(super) fn touches(keys: Vec<KeyState>) -> Vec<KeyState> {
    match RECEVOIR.get() {
        Some(&recevoir) if fenetre::branchee() => super::hnh_fenetre::touches(keys, recevoir),
        // SAFETY: la fonction du menu, jamais déchargé ; deux nombres.
        Some(&recevoir) => trier(keys, Instant::now(), |vk, appuyee| unsafe { recevoir(u32::from(vk), i32::from(appuyee)) }),
        None => keys,
    }
}

fn trier(mut keys: Vec<KeyState>, maintenant: Instant, mut dire: impl FnMut(u8, bool)) -> Vec<KeyState> {
    let mut etat = ETAT.lock().unwrap_or_else(|e| e.into_inner());
    let mut prises = PRISES.load(Relaxed);
    let menu = OUVERT.load(Relaxed);
    let (deja, mut tenues) = (TENUES.load(Relaxed), 0);
    for (k, &vk) in TOUCHES.iter().enumerate() {
        let bit = 1u32 << k;
        let tenue = keys.iter().any(|t| t.virtual_key == vk);
        let avant = deja & bit != 0;
        tenues |= if tenue { bit } else { 0 };
        if tenue && !avant && (vk == OUVRIR || menu) {
            prises |= bit;
            dire(vk, true);
            etat.encore = REPETEES.contains(&vk).then_some((vk, maintenant + AVANT_DE_REPETER));
        } else if !tenue && prises & bit != 0 {
            prises &= !bit;
            dire(vk, false);
            if etat.encore.is_some_and(|(v, _)| v == vk) {
                etat.encore = None;
            }
        }
    }
    if let Some((vk, quand)) = etat.encore {
        if !menu {
            etat.encore = None;
        } else if maintenant >= quand {
            dire(vk, true);
            etat.encore = Some((vk, maintenant + REPETER));
        }
    }
    let mut vol = 0;
    for (k, (place, lettre)) in VOL.into_iter().enumerate() {
        let tenue = keys.iter().any(|t| t.scan_code == place);
        vol |= u32::from(tenue) << k;
        if tenue != (etat.vol >> k & 1 != 0) {
            dire(lettre, tenue);
        }
    }
    etat.vol = vol;
    TENUES.store(tenues, Relaxed);
    PRISES.store(prises, Relaxed);
    // Une touche prise reste au menu jusqu'à ce qu'on la relâche, même s'il s'est fermé entre-temps.
    keys.retain(|t| rang(t.virtual_key).is_none_or(|k| prises >> k & 1 == 0));
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un seul essai : l'état du clavier est commun.
    #[test]
    fn les_touches_du_menu_ne_vont_plus_au_jeu() {
        let touche = |virtual_key: u8| KeyState { virtual_key, ..Default::default() };
        let debut = Instant::now();
        let mut dit: Vec<(u8, bool)> = Vec::new();
        let mut relever = |ms: u64, tenues: &[u8]| {
            dit.clear();
            let reste = trier(tenues.iter().map(|&t| touche(t)).collect(), debut + Duration::from_millis(ms), |vk, a| dit.push((vk, a)));
            (reste.iter().map(|t| t.virtual_key).collect::<Vec<_>>(), dit.clone())
        };
        // Pas chargé : rien n'est caché.
        assert!(!cachee(OUVRIR) && !cachee(0x26));
        // Menu fermé : tout va au jeu, sauf F4.
        assert_eq!(relever(0, &[0x26, b'E']), (vec![0x26, b'E'], vec![]));
        assert_eq!(relever(8, &[OUVRIR, b'E']), (vec![b'E'], vec![(OUVRIR, true)]));
        assert_eq!(relever(16, &[OUVRIR]), (vec![], vec![]), "tenue, elle ne se redit pas");
        ouvert(true);
        assert_eq!(relever(24, &[]), (vec![], vec![(OUVRIR, false)]));
        // Menu ouvert : la flèche est à lui, le reste au jeu ; tenue, elle se répète.
        assert_eq!(relever(100, &[0x28, b'Z']), (vec![b'Z'], vec![(0x28, true)]));
        assert_eq!(relever(400, &[0x28]), (vec![], vec![]));
        assert_eq!(relever(500, &[0x28]), (vec![], vec![(0x28, true)]));
        assert_eq!(relever(540, &[0x28]), (vec![], vec![]));
        assert_eq!(relever(571, &[0x28]), (vec![], vec![(0x28, true)]));
        assert_eq!(relever(580, &[]), (vec![], vec![(0x28, false)]));
        assert_eq!(relever(5000, &[]), (vec![], vec![]));
        // Entrée ne se répète pas.
        assert_eq!(relever(5008, &[0x0D]), (vec![], vec![(0x0D, true)]));
        assert_eq!(relever(9000, &[0x0D]), (vec![], vec![]));
        assert_eq!(relever(9008, &[]), (vec![], vec![(0x0D, false)]));
        // Retour arrière ferme le menu : encore tenue, elle ne tombe pas dans le jeu.
        assert_eq!(relever(9100, &[0x08]), (vec![], vec![(0x08, true)]));
        ouvert(false);
        assert_eq!(relever(9108, &[0x08]), (vec![], vec![]));
        assert_eq!(relever(9116, &[]), (vec![], vec![(0x08, false)]));
        assert_eq!(relever(9124, &[0x08]), (vec![0x08], vec![]));
        // Une flèche que l'on tenait déjà en ouvrant le menu reste au jeu, au relevé comme entre deux ; relâchée puis reprise, elle est au menu.
        let (haut, bas) = (rang(0x26).unwrap(), rang(0x28).unwrap());
        assert_eq!(relever(9200, &[0x26]), (vec![0x26], vec![]));
        ouvert(true);
        assert_eq!(relever(9208, &[0x26]), (vec![0x26], vec![]));
        assert!(!a_lui(haut) && a_lui(bas) && a_lui(0));
        assert_eq!(relever(9216, &[]), (vec![], vec![]));
        assert_eq!(relever(9224, &[0x26]), (vec![], vec![(0x26, true)]));
        assert!(a_lui(haut));
        ouvert(false);
        assert_eq!(relever(9232, &[]), (vec![], vec![(0x26, false)]));
        assert!(!a_lui(haut) && !a_lui(bas) && a_lui(0));
        // Le vol libre entend la place des touches, et le jeu aussi.
        let vol = vec![KeyState { scan_code: 0x11, virtual_key: b'Z', ..Default::default() }];
        let mut entendu = Vec::new();
        assert_eq!(trier(vol, debut, |vk, a| entendu.push((vk, a))).len(), 1);
        assert_eq!(trier(Vec::new(), debut, |vk, a| entendu.push((vk, a))).len(), 0);
        assert_eq!(entendu, [(b'W', true), (b'W', false)]);
    }
}
