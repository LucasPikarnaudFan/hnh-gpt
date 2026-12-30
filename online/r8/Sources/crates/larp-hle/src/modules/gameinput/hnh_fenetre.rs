//! HNH, 28 déc. 2026 : la souris et le clavier de la fenêtre du menu de mods (`larp_gpu::overlay::hnh_fenetre`). Sans ce
//! menu, rien ici ne change un clic ni une touche : tout commence par lire un drapeau.
//!
//! Le menu des réglages (F10) a la même fenêtre : la souris passe par ici aussi, ses touches par `crate::settings`.
//!
//! Fenêtre ouverte, la souris est à elle : ni clic, ni molette, ni mouvement ne va au jeu, et la caméra la lâche comme avec
//! F6. Du clavier, elle prend ce qui la fait marcher (flèches, Entrée, Échap, pavé numérique) ; le reste va au jeu, qu'on
//! puisse marcher ou conduire. Pendant qu'une valeur se tape ou qu'une liste est ouverte, toute touche appuyée est à elle.
//!
//! Une touche ou un bouton qu'elle a pris le reste jusqu'à ce qu'on le lâche, même fermée entre-temps ; une touche tenue
//! avant qu'elle s'ouvre reste au jeu. Il ne garde donc jamais une touche enfoncée, et n'en reçoit jamais la fin d'une.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_gpu::overlay::hnh_fenetre as fenetre;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::KeyState;

const OUVRIR: u8 = 0x73;
/// Alt de gauche et de droite : Alt+F4 ferme le jeu, ce n'est pas F4.
const ALT: [u8; 2] = [0xA4, 0xA5];
const AVANT_DE_REPETER: Duration = Duration::from_millis(380);
const REPETER: Duration = Duration::from_millis(50);
/// Le vol libre, par la place des touches sur le clavier (Z Q S D en français, W A S D en anglais), et ce que le menu
/// attend : avancer, reculer, gauche, droite, monter (Espace), descendre (Ctrl), vite (Maj).
const VOL: [(u32, u8); 7] = [(0x11, b'W'), (0x1F, b'S'), (0x1E, b'A'), (0x20, b'D'), (0x39, 0x20), (0x1D, 0x11), (0x2A, 0x10)];

/// Un bit par touche.
struct Touches([AtomicU64; 4]);

impl Touches {
    const fn new() -> Touches {
        Touches([const { AtomicU64::new(0) }; 4])
    }
    fn a(&self, v: u8) -> bool {
        self.0[usize::from(v >> 6)].load(Relaxed) >> (v & 63) & 1 != 0
    }
    fn mettre(&self, v: u8, oui: bool) {
        let (k, bit) = (usize::from(v >> 6), 1u64 << (v & 63));
        if oui { self.0[k].fetch_or(bit, Relaxed) } else { self.0[k].fetch_and(!bit, Relaxed) };
    }
}

/// Ce que le clavier fait à la fenêtre ; les essais en donnent une fausse.
trait Fenetre {
    fn visible(&self) -> bool;
    fn veut(&self, v: u8) -> bool;
    fn repete(&self, v: u8) -> bool;
    fn basculer(&mut self);
    fn touche(&mut self, v: u8, encore: u32);
    fn vol(&mut self, v: u8, tenue: bool);
}

struct Vraie(super::hnh_mods::Recevoir);

impl Fenetre for Vraie {
    fn visible(&self) -> bool {
        fenetre::visible()
    }
    fn veut(&self, v: u8) -> bool {
        fenetre::veut(v)
    }
    fn repete(&self, v: u8) -> bool {
        fenetre::repete(v)
    }
    fn basculer(&mut self) {
        fenetre::basculer();
    }
    fn touche(&mut self, v: u8, encore: u32) {
        fenetre::touche(v, encore);
    }
    fn vol(&mut self, v: u8, tenue: bool) {
        // SAFETY: la fonction du menu, jamais déchargé ; deux nombres.
        unsafe { (self.0)(u32::from(v), i32::from(tenue)) }
    }
}

struct Clavier {
    /// Les touches prises par la fenêtre et pas encore relâchées.
    prises: Touches,
    /// Celles tenues au dernier relevé, prises ou non.
    tenues: Touches,
    suite: Mutex<Suite>,
}

struct Suite {
    /// La touche qui se répète, quand, et combien de fois déjà.
    encore: Option<(u8, Instant, u32)>,
    /// Celles du vol libre tenues au dernier relevé.
    vol: u32,
    /// La fenêtre se voyait au dernier relevé.
    visible: bool,
    /// Relevés avant de demander à Windows de revoir le pointeur : la caméra le reprend au relevé suivant.
    pointeur: u8,
}

static CLAVIER: Clavier = Clavier::new();

impl Clavier {
    const fn new() -> Clavier {
        Clavier {
            prises: Touches::new(),
            tenues: Touches::new(),
            suite: Mutex::new(Suite { encore: None, vol: 0, visible: false, pointeur: 0 }),
        }
    }

    /// Une touche que le jeu ne doit pas voir, lue entre deux relevés : prise, ou que le prochain relevé prendra.
    fn cachee(&self, v: u8, veut: impl Fn(u8) -> bool) -> bool {
        // Maj, Ctrl et Alt sans côté : l'une ou l'autre.
        let une = |v: u8| v == OUVRIR || self.prises.a(v) || !self.tenues.a(v) && veut(v);
        match v {
            0x10..=0x12 => {
                let gauche = 0xA0 + (v - 0x10) * 2;
                self.prises.a(gauche) || self.prises.a(gauche + 1) || !self.tenues.a(gauche) && !self.tenues.a(gauche + 1) && veut(v)
            }
            v => une(v),
        }
    }

    /// Donne ses touches à la fenêtre, et rend celles qui vont au jeu.
    fn trier(&self, mut keys: Vec<KeyState>, t: Instant, f: &mut impl Fenetre) -> Vec<KeyState> {
        let mut suite = self.suite.lock().unwrap_or_else(|e| e.into_inner());
        let tenue = |keys: &[KeyState], v: u8| keys.iter().any(|k| k.virtual_key == v);
        let alt = ALT.into_iter().any(|v| tenue(&keys, v));
        for k in &keys {
            let v = k.virtual_key;
            if self.tenues.a(v) {
                continue;
            }
            if v == OUVRIR {
                self.prises.mettre(v, true);
                if !alt {
                    f.basculer();
                }
            } else if f.visible() && f.veut(v) {
                self.prises.mettre(v, true);
                // Avec Alt, elle est pour Windows (plein écran, autre fenêtre) : ni le jeu ni le menu n'en fait rien.
                if !alt {
                    f.touche(v, 0);
                    suite.encore = f.repete(v).then_some((v, t + AVANT_DE_REPETER, 0));
                }
            }
        }
        for v in 0..=u8::MAX {
            let la = tenue(&keys, v);
            if la != self.tenues.a(v) {
                self.tenues.mettre(v, la);
            }
            if !la && self.prises.a(v) {
                self.prises.mettre(v, false);
            }
        }
        if let Some((v, quand, fois)) = suite.encore {
            if !self.prises.a(v) || !f.visible() {
                suite.encore = None;
            } else if t >= quand {
                f.touche(v, fois + 1);
                suite.encore = Some((v, t + REPETER, fois + 1));
            }
        }
        // Une touche prise reste à elle jusqu'à ce qu'on la relâche.
        keys.retain(|k| !self.prises.a(k.virtual_key));
        let mut vol = 0;
        for (k, (place, lettre)) in VOL.into_iter().enumerate() {
            let tenue = keys.iter().any(|t| t.scan_code == place);
            vol |= u32::from(tenue) << k;
            if tenue != (suite.vol >> k & 1 != 0) {
                f.vol(lettre, tenue);
            }
        }
        suite.vol = vol;
        let visible = f.visible();
        if visible != suite.visible {
            (suite.visible, suite.pointeur) = (visible, 3);
        }
        keys
    }
}

/// La fenêtre se voit : la souris est à elle.
pub(super) fn visible() -> bool {
    fenetre::visible()
}

pub(super) fn cachee(v: u8) -> bool {
    CLAVIER.cachee(v, fenetre::veut)
}

/// Une faute ici n'arrête ni la fenêtre du jeu ni son clavier : le menu se ferme, et c'est comme s'il n'était pas là.
fn proteger<T>(ou: &str, quoi: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(quoi)).inspect_err(|_| fenetre::faute(ou)).ok()
}

/// Le relevé du clavier passe par ici quand le menu a une fenêtre.
pub(super) fn touches(keys: Vec<KeyState>, recevoir: super::hnh_mods::Recevoir) -> Vec<KeyState> {
    let toutes = keys.clone();
    proteger("clavier", || relever(keys, recevoir)).unwrap_or(toutes)
}

fn relever(keys: Vec<KeyState>, recevoir: super::hnh_mods::Recevoir) -> Vec<KeyState> {
    let avant = fenetre::visible();
    let keys = CLAVIER.trier(keys, Instant::now(), &mut Vraie(recevoir));
    if !avant && fenetre::visible() {
        au_milieu();
    }
    let mut suite = CLAVIER.suite.lock().unwrap_or_else(|e| e.into_inner());
    if suite.pointeur > 0 {
        suite.pointeur -= 1;
        if suite.pointeur == 0 {
            revoir_le_pointeur();
        }
    }
    keys
}

/// Il se montre à l'ouverture et se cache à la fermeture sans attendre que la souris bouge.
pub(crate) fn revoir_le_pointeur() {
    // SAFETY: un message à notre propre fenêtre, celle qui est devant.
    unsafe {
        if let Some(hwnd) = la_notre() {
            wm::PostMessageW(hwnd, wm::WM_SETCURSOR, hwnd as usize, wm::HTCLIENT as isize);
        }
    }
}

/// La fenêtre du jeu, si elle est devant.
fn la_notre() -> Option<*mut c_void> {
    let mut pid = 0;
    // SAFETY: de simples questions à Windows.
    let hwnd = unsafe {
        let hwnd = wm::GetForegroundWindow();
        wm::GetWindowThreadProcessId(hwnd, &mut pid);
        hwnd
    };
    (!hwnd.is_null() && pid == std::process::id()).then_some(hwnd)
}

fn client(hwnd: *mut c_void) -> Option<(f32, f32)> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: une simple question, sur une fenêtre de ce programme.
    (unsafe { wm::GetClientRect(hwnd, &mut r) } != 0 && r.right > 0 && r.bottom > 0).then_some((r.right as f32, r.bottom as f32))
}

/// À l'ouverture, le pointeur part du milieu : on sait où il est.
pub(crate) fn au_milieu() {
    let Some((hwnd, (l, h))) = la_notre().and_then(|h| Some((h, client(h)?))) else { return };
    let mut p = POINT { x: (l * 0.5) as i32, y: (h * 0.5) as i32 };
    // SAFETY: le pointeur, dans notre propre fenêtre qui est devant.
    unsafe {
        if gdi::ClientToScreen(hwnd, &mut p) != 0 {
            wm::SetCursorPos(p.x, p.y);
        }
    }
}

/// La souris est suivie hors de la fenêtre du jeu, le temps d'un glissé.
static SUIVIE: AtomicBool = AtomicBool::new(false);

/// Un clic a commencé dans la fenêtre du menu : sa fin nous revient, même fermée.
pub(super) fn attend_la_fin() -> bool {
    SUIVIE.load(Relaxed)
}

/// Un message de la fenêtre du jeu ; `Some` : il était pour le menu, le jeu ne le voit pas.
pub(super) fn message(hwnd: *mut c_void, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    proteger("souris", || lire(hwnd, message, wparam, lparam)).flatten()
}

fn lire(hwnd: *mut c_void, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    let lacher_la_suite = || {
        if SUIVIE.swap(false, Relaxed) {
            // SAFETY: sur le fil de la fenêtre, qui l'a prise.
            unsafe { ReleaseCapture() };
        }
    };
    if !fenetre::visible() {
        // Fermée, ou cachée par F10 pendant un glissé : sa fin compte quand même, rien ne reste collé à la souris.
        match message {
            wm::WM_LBUTTONUP | wm::WM_KILLFOCUS if SUIVIE.load(Relaxed) => {
                fenetre::lacher();
                lacher_la_suite();
            }
            wm::WM_CAPTURECHANGED if SUIVIE.swap(false, Relaxed) => fenetre::lacher(),
            _ => {}
        }
        return None;
    }
    let ici = || {
        let (l, h) = client(hwnd)?;
        let (x, y) = ((lparam & 0xffff) as u16 as i16, (lparam >> 16 & 0xffff) as u16 as i16);
        Some((f32::from(x) / l, f32::from(y) / h))
    };
    match message {
        wm::WM_SETCURSOR if (lparam & 0xffff) as u32 == wm::HTCLIENT => {
            montrer_le_pointeur();
            return Some(1);
        }
        wm::WM_MOUSEMOVE => {
            if let Some((x, y)) = ici() {
                let avant = fenetre::se_tire();
                fenetre::souris(fenetre::Souris::Bouge(x, y));
                // Windows a déjà choisi le pointeur de ce mouvement : arrivé sur la barre, ou parti d'elle, il change ici.
                if fenetre::se_tire() != avant {
                    montrer_le_pointeur();
                }
            }
        }
        // Deux clics rapprochés sont deux clics.
        wm::WM_LBUTTONDOWN | wm::WM_LBUTTONDBLCLK => {
            super::mnk::avaler(1);
            SUIVIE.store(true, Relaxed);
            // SAFETY: sur le fil de la fenêtre.
            unsafe { SetCapture(hwnd) };
            if let Some((x, y)) = ici() {
                fenetre::souris(fenetre::Souris::Appuie(x, y));
            }
        }
        wm::WM_LBUTTONUP => {
            if let Some((x, y)) = ici() {
                fenetre::souris(fenetre::Souris::Relache(x, y));
            }
            lacher_la_suite();
        }
        wm::WM_MOUSEWHEEL => fenetre::souris(fenetre::Souris::Molette(f32::from((wparam >> 16) as u16 as i16) / 120.0)),
        wm::WM_RBUTTONDOWN | wm::WM_RBUTTONDBLCLK => super::mnk::avaler(2),
        wm::WM_MBUTTONDOWN | wm::WM_MBUTTONDBLCLK => super::mnk::avaler(4),
        wm::WM_XBUTTONDOWN | wm::WM_XBUTTONDBLCLK => {
            super::mnk::avaler(if (wparam >> 16) as u16 == 2 { 6 } else { 5 });
            return Some(1);
        }
        wm::WM_XBUTTONUP => return Some(1),
        wm::WM_RBUTTONUP | wm::WM_MBUTTONUP | wm::WM_MOUSEHWHEEL => {}
        wm::WM_KILLFOCUS => {
            fenetre::lacher();
            lacher_la_suite();
            return None;
        }
        wm::WM_CAPTURECHANGED => {
            if SUIVIE.swap(false, Relaxed) {
                fenetre::lacher();
            }
            return None;
        }
        _ => return None,
    }
    Some(0)
}

/// Sur la barre, les quatre flèches de Windows : la fenêtre se tire. Ailleurs, le pointeur du menu.
fn montrer_le_pointeur() {
    // SAFETY: sur le fil de la fenêtre ; un pointeur à nous, ou un de Windows, partagé.
    unsafe {
        let quatre = if fenetre::se_tire() { wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_SIZEALL) } else { std::ptr::null_mut() };
        wm::SetCursor(if quatre.is_null() { pointeur() } else { quatre });
    }
}

/// Le pointeur du menu, fait une fois ; la flèche de Windows s'il ne peut pas l'être.
fn pointeur() -> wm::HCURSOR {
    static FAIT: AtomicIsize = AtomicIsize::new(0);
    let deja = FAIT.load(Relaxed);
    if deja != 0 {
        return deja as wm::HCURSOR;
    }
    // SAFETY: une question à Windows.
    let cote = unsafe { wm::GetSystemMetrics(wm::SM_CXCURSOR) }.clamp(24, 128);
    let fait = faire_pointeur(cote).unwrap_or_else(|| {
        // SAFETY: une flèche de Windows, partagée.
        unsafe { wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW) }
    });
    FAIT.store(fait as isize, Relaxed);
    fait
}

fn faire_pointeur(cote: i32) -> Option<wm::HCURSOR> {
    let n = cote as usize;
    let dessin = fenetre::pointeur(n);
    if dessin.len() != n * n * 4 {
        return None;
    }
    let mut info: gdi::BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader = gdi::BITMAPINFOHEADER {
        biSize: size_of::<gdi::BITMAPINFOHEADER>() as u32,
        biWidth: cote,
        // De haut en bas.
        biHeight: -cote,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: gdi::BI_RGB,
        ..info.bmiHeader
    };
    let mut octets: *mut c_void = std::ptr::null_mut();
    // SAFETY: des images à nous : celle des couleurs fait `n * n` pixels de quatre octets, et part une fois copiée.
    unsafe {
        let couleurs = gdi::CreateDIBSection(std::ptr::null_mut(), &info, gdi::DIB_RGB_COLORS, &mut octets, std::ptr::null_mut(), 0);
        if couleurs.is_null() || octets.is_null() {
            return None;
        }
        let sortie = std::slice::from_raw_parts_mut(octets.cast::<u8>(), n * n * 4);
        for (px, de) in sortie.chunks_exact_mut(4).zip(dessin.chunks_exact(4)) {
            // Windows veut bleu, vert, rouge, et des couleurs pas encore multipliées par leur transparence.
            let nue = |c: u8| if de[3] == 0 { 0 } else { (u32::from(c) * 255 / u32::from(de[3])).min(255) as u8 };
            px.copy_from_slice(&[nue(de[2]), nue(de[1]), nue(de[0]), de[3]]);
        }
        // Le masque d'autrefois : tout est transparent, la transparence des couleurs décide.
        let pas = n.div_ceil(16) * 2;
        let masque = gdi::CreateBitmap(cote, cote, 1, 1, vec![0xFFu8; pas * n].as_ptr().cast());
        // La pointe est en haut à gauche.
        let pointe = (cote / 16).max(1) as u32;
        let icone = wm::ICONINFO { fIcon: 0, xHotspot: pointe, yHotspot: pointe, hbmMask: masque, hbmColor: couleurs };
        let fait = wm::CreateIconIndirect(&icone);
        gdi::DeleteObject(couleurs);
        gdi::DeleteObject(masque);
        (!fait.is_null()).then_some(fait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une fenêtre de papier : elle veut ses touches, et toutes quand on y tape.
    #[derive(Default)]
    struct Papier {
        ouverte: bool,
        tape: bool,
        dit: Vec<(u8, u32)>,
        vol: Vec<(u8, bool)>,
    }

    impl Fenetre for Papier {
        fn visible(&self) -> bool {
            self.ouverte
        }
        fn veut(&self, v: u8) -> bool {
            self.ouverte && (self.tape || matches!(v, 0x1B | 0x25..=0x28 | 0x0D | 0x08))
        }
        fn repete(&self, v: u8) -> bool {
            matches!(v, 0x25..=0x28)
        }
        fn basculer(&mut self) {
            self.ouverte = !self.ouverte;
        }
        fn touche(&mut self, v: u8, encore: u32) {
            self.dit.push((v, encore));
            if v == 0x1B {
                (self.ouverte, self.tape) = (false, false);
            }
        }
        fn vol(&mut self, v: u8, tenue: bool) {
            self.vol.push((v, tenue));
        }
    }

    #[test]
    fn aucune_touche_ne_reste_enfoncee_dans_le_jeu() {
        let c = Clavier::new();
        let mut f = Papier::default();
        let debut = Instant::now();
        let relever = |f: &mut Papier, ms: u64, tenues: &[u8]| {
            let keys = tenues.iter().map(|&virtual_key| KeyState { virtual_key, ..Default::default() }).collect();
            c.trier(keys, debut + Duration::from_millis(ms), f).iter().map(|k| k.virtual_key).collect::<Vec<_>>()
        };
        // Fermée : tout va au jeu, sauf F4 ; avec Alt, F4 ne l'ouvre pas (c'est la fermeture du jeu).
        assert_eq!(relever(&mut f, 0, &[0x1B, b'E']), [0x1B, b'E']);
        assert_eq!(relever(&mut f, 8, &[]), [0u8; 0]);
        assert_eq!(relever(&mut f, 16, &[0xA4, OUVRIR]), [0xA4]);
        assert!(!f.ouverte);
        relever(&mut f, 24, &[]);
        // La touche tenue en l'ouvrant reste au jeu, jusqu'au bout.
        assert_eq!(relever(&mut f, 32, &[b'Z', 0x26]), [b'Z', 0x26]);
        assert_eq!(relever(&mut f, 40, &[b'Z', 0x26, OUVRIR]), [b'Z', 0x26]);
        assert!(f.ouverte && f.dit.is_empty());
        assert_eq!(relever(&mut f, 48, &[b'Z', 0x26]), [b'Z', 0x26]);
        assert_eq!(relever(&mut f, 56, &[b'Z']), [b'Z']);
        // Reprise, elle est à la fenêtre ; tenue, elle se répète ; marcher marche toujours.
        assert_eq!(relever(&mut f, 100, &[b'Z', 0x28]), [b'Z']);
        relever(&mut f, 470, &[b'Z', 0x28]);
        assert_eq!(f.dit, [(0x28, 0)]);
        relever(&mut f, 481, &[b'Z', 0x28]);
        relever(&mut f, 500, &[b'Z', 0x28]);
        relever(&mut f, 540, &[b'Z', 0x28]);
        assert_eq!(f.dit, [(0x28, 0), (0x28, 1), (0x28, 2)]);
        relever(&mut f, 548, &[]);
        relever(&mut f, 5000, &[]);
        assert_eq!(f.dit.len(), 3);
        // On tape une valeur : aucune touche ne va au jeu, même les siennes.
        f.tape = true;
        f.dit.clear();
        assert_eq!(relever(&mut f, 5008, &[b'5', b'W', 0xA0]), [0u8; 0]);
        assert_eq!(f.dit, [(b'5', 0), (b'W', 0), (0xA0, 0)]);
        assert!(c.cachee(b'W', |_| false) && c.cachee(0x10, |_| false) && !c.cachee(0x11, |_| false));
        // Échap ferme : ni elle ni les touches encore tenues ne tombent dans le jeu, jusqu'à ce qu'on les lâche.
        assert_eq!(relever(&mut f, 5016, &[b'W', 0x1B]), [0u8; 0]);
        assert!(!f.ouverte);
        assert_eq!(relever(&mut f, 5024, &[b'W', 0x1B]), [0u8; 0]);
        assert_eq!(relever(&mut f, 5032, &[b'W']), [0u8; 0]);
        assert!(c.cachee(b'W', |_| false));
        assert_eq!(relever(&mut f, 5040, &[]), [0u8; 0]);
        assert_eq!(relever(&mut f, 5048, &[b'W', 0x1B]), [b'W', 0x1B]);
        assert!(!c.cachee(b'W', |_| false) && c.cachee(OUVRIR, |_| false));
    }

    #[test]
    fn avec_alt_une_touche_est_a_windows() {
        let c = Clavier::new();
        let mut f = Papier { ouverte: true, ..Default::default() };
        let debut = Instant::now();
        let relever = |f: &mut Papier, ms: u64, tenues: &[u8]| {
            let keys = tenues.iter().map(|&virtual_key| KeyState { virtual_key, ..Default::default() }).collect();
            c.trier(keys, debut + Duration::from_millis(ms), f).iter().map(|k| k.virtual_key).collect::<Vec<_>>()
        };
        // Alt+Entrée change l'écran : ni le jeu ni l'option visée ne la reçoivent, même tenue, même Alt lâché d'abord.
        assert_eq!(relever(&mut f, 0, &[0xA4]), [0xA4]);
        assert_eq!(relever(&mut f, 8, &[0xA4, 0x0D]), [0xA4]);
        assert_eq!(relever(&mut f, 900, &[0xA4, 0x0D]), [0xA4]);
        assert_eq!(relever(&mut f, 908, &[0x0D]), [0u8; 0]);
        relever(&mut f, 916, &[]);
        assert!(f.dit.is_empty());
        // Sans Alt, elle est de nouveau à la fenêtre.
        assert_eq!(relever(&mut f, 924, &[0x0D]), [0u8; 0]);
        assert_eq!(f.dit, [(0x0D, 0)]);
        // Alt+Tab pendant qu'une valeur se tape : elle n'est pas prise à moitié écrite.
        relever(&mut f, 932, &[]);
        (f.tape, f.dit) = (true, Vec::new());
        assert_eq!(relever(&mut f, 940, &[0xA4, 0x09]), [0u8; 0]);
        assert!(f.dit.is_empty() && f.ouverte);
    }

    #[test]
    fn une_faute_ne_remonte_pas() {
        assert_eq!(proteger("essai", || 3), Some(3));
        assert_eq!(proteger("essai", || -> u32 { panic!("voulue par l'essai") }), None);
    }

    #[test]
    fn entre_deux_releves_rien_ne_passe() {
        let c = Clavier::new();
        let mut f = Papier { ouverte: true, ..Default::default() };
        let veut = |v: u8| matches!(v, 0x1B | 0x26);
        // Pas encore vue par un relevé : la fenêtre la prendra, le jeu ne la voit donc pas avant elle.
        assert!(c.cachee(0x26, veut) && c.cachee(0x1B, veut) && !c.cachee(b'E', veut));
        // Tenue depuis avant : elle est au jeu.
        f.ouverte = false;
        c.trier(vec![KeyState { virtual_key: 0x26, ..Default::default() }], Instant::now(), &mut f);
        assert!(!c.cachee(0x26, veut));
        // Maj sans côté suit celle qui est tenue.
        c.trier(vec![KeyState { virtual_key: 0xA1, ..Default::default() }], Instant::now(), &mut f);
        assert!(!c.cachee(0x10, |_| true) && c.cachee(0x11, |_| true));
    }

    #[test]
    fn le_vol_libre_suit_la_place_des_touches() {
        let c = Clavier::new();
        let mut f = Papier { ouverte: true, ..Default::default() };
        let t = Instant::now();
        // Un clavier français : Z est là où un clavier américain a W.
        let z = KeyState { scan_code: 0x11, virtual_key: b'Z', ..Default::default() };
        let espace = KeyState { scan_code: 0x39, virtual_key: 0x20, ..Default::default() };
        assert_eq!(c.trier(vec![z, espace], t, &mut f).len(), 2, "le jeu les entend aussi");
        assert_eq!(f.vol, [(b'W', true), (0x20, true)]);
        // Quand on se met à taper, celles qu'on tenait restent au vol ; les nouvelles n'y vont pas.
        f.tape = true;
        let d = KeyState { scan_code: 0x20, virtual_key: b'D', ..Default::default() };
        c.trier(vec![z, d], t, &mut f);
        assert_eq!(f.vol[2..], [(0x20, false)]);
        c.trier(Vec::new(), t, &mut f);
        assert_eq!(f.vol[3..], [(b'W', false)]);
    }

    #[test]
    fn le_pointeur_se_fait() {
        for cote in [24, 32, 48, 64] {
            let p = faire_pointeur(cote).expect("un pointeur");
            // SAFETY: fait ici, détruit ici.
            unsafe {
                let mut i: wm::ICONINFO = std::mem::zeroed();
                assert!(wm::GetIconInfo(p, &mut i) != 0 && i.fIcon == 0 && i.xHotspot <= 4 && !i.hbmColor.is_null());
                gdi::DeleteObject(i.hbmColor);
                gdi::DeleteObject(i.hbmMask);
                wm::DestroyCursor(p);
            }
        }
    }

    /// Le vrai chemin, d'un clic de Windows à l'ordre rendu au menu. La fenêtre et la souris sont communes à tout le
    /// programme : un essai à part, dans son propre programme.
    #[test]
    fn un_clic_de_windows_arrive_au_menu_et_pas_au_jeu() {
        const ENFANT: &str = "LARP_TEST_HNH_FENETRE";
        if std::env::var(ENFANT).is_err() {
            let sortie = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(ENFANT, "1")
                .env("LARP_MNK", "0")
                .output()
                .unwrap();
            let texte = String::from_utf8_lossy(&sortie.stdout);
            assert!(sortie.status.success() && texte.contains("1 passed;"), "{texte}\n{}", String::from_utf8_lossy(&sortie.stderr));
            return;
        }
        static ORDRES: Mutex<Vec<String>> = Mutex::new(Vec::new());
        unsafe extern "C" fn ordonner(texte: *const u8, n: u32) {
            // SAFETY: un texte de cette longueur, le temps de l'appel.
            let o = unsafe { std::slice::from_raw_parts(texte, n as usize) };
            ORDRES.lock().unwrap().push(String::from_utf8(o.to_vec()).unwrap());
        }
        unsafe extern "C" fn recevoir(_: u32, _: i32) {}
        let touche = |virtual_key: u8| vec![KeyState { virtual_key, ..Default::default() }];
        // Pas de fenêtre : rien n'est caché, rien n'est pris.
        assert!(!visible() && super::super::hnh_mods::touches(touche(OUVRIR)).len() == 1);
        super::super::hnh_mods::brancher(recevoir);
        fenetre::brancher(ordonner, false);
        fenetre::recevoir("V\t2\tfr\t100\t94\t0\t1\nC\ta\ta\tA\tB\nO\tplayer.god\tt\tu\t0\t0\t1\t1\t0\t\t\tGod mode\tAide\n");
        assert!(super::super::hnh_mods::touches(touche(OUVRIR)).is_empty());
        assert!(visible() && ORDRES.lock().unwrap().last().unwrap().ends_with("\touvre"));
        assert!(super::super::hnh_mods::cachee(0x1B) && !super::super::hnh_mods::cachee(b'Z'));
        super::super::hnh_mods::touches(Vec::new());
        // Une vraie fenêtre de Windows, jamais montrée : les messages y arrivent comme dans le jeu.
        let nom: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: une fenêtre à nous, sur ce fil, jamais montrée.
        let hwnd = unsafe {
            wm::CreateWindowExW(0, nom.as_ptr(), nom.as_ptr(), wm::WS_POPUP, 0, 0, 1920, 1080, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
        };
        assert!(!hwnd.is_null());
        let dire = |m: u32, w: usize, x: i32, y: i32| super::super::mnk::window_message(hwnd, m, w, (y as isize) << 16 | (x as isize & 0xffff));
        // La fenêtre se dessine dans son fil : on lui laisse le temps de dire où l'on clique.
        let debut = Instant::now();
        while ORDRES.lock().unwrap().last().unwrap().ends_with("\touvre") {
            assert!(debut.elapsed() < Duration::from_secs(20), "aucun clic n'arrive");
            std::thread::sleep(Duration::from_millis(20));
            // L'interrupteur est quelque part sur la droite de la première rangée.
            for y in (200..420).step_by(20) {
                assert_eq!(dire(wm::WM_MOUSEMOVE, 0, 1400, y), Some(0));
                assert_eq!(dire(wm::WM_LBUTTONDOWN, 0, 1400, y), Some(0));
                assert!(attend_la_fin() && !super::super::mnk::mouse_button_held(1, 2));
                assert_eq!(dire(wm::WM_LBUTTONUP, 0, 1400, y), Some(0));
                assert!(!attend_la_fin());
            }
        }
        assert!(ORDRES.lock().unwrap().iter().any(|o| o.ends_with("\tregler\tplayer.god\t1")), "{:?}", ORDRES.lock().unwrap());
        // Elle s'est dessinée sans toucher à la carte : aucun périphérique créé, donc ni pilote chargé ni profil écrit.
        for dll in ["D3D12Core.dll\0", "nvwgf2umx.dll\0"] {
            let nom: Vec<u16> = dll.encode_utf16().collect();
            // SAFETY: un nom terminé ; on demande seulement s'il est là.
            let la = unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(nom.as_ptr()) };
            assert!(la.is_null(), "{dll} est chargé : l'essai a créé un périphérique");
        }
        assert_eq!(dire(wm::WM_MOUSEWHEEL, 120 << 16, 900, 500), Some(0));
        assert_eq!(dire(wm::WM_RBUTTONDOWN, 0, 900, 500), Some(0));
        assert_eq!(dire(wm::WM_RBUTTONUP, 0, 900, 500), Some(0));
        assert_eq!(super::super::mnk::window_message(hwnd, wm::WM_SETCURSOR, 0, wm::HTCLIENT as isize), Some(1));
        // Fermée : la souris et les touches sont de nouveau au jeu.
        assert!(super::super::hnh_mods::touches(touche(0x1B)).is_empty() && !visible());
        assert!(super::super::hnh_mods::touches(touche(0x1B)).is_empty(), "tant qu'on ne l'a pas lâchée");
        super::super::hnh_mods::touches(Vec::new());
        assert_eq!(super::super::hnh_mods::touches(touche(0x1B)).len(), 1);
        assert_eq!(dire(wm::WM_MOUSEMOVE, 0, 900, 500), None);
        assert!(ORDRES.lock().unwrap().last().unwrap().ends_with("\tferme"));
        // SAFETY: la nôtre.
        unsafe { wm::DestroyWindow(hwnd) };
    }
}
