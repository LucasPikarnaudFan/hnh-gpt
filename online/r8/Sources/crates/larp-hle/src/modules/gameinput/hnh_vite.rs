//! HNH (29 déc. 2026), `LARP_HNH_TOUCHES_VITE=1` (`on`, `true`, `oui` ;
//! éteint par défaut) : du clavier et de la souris au jeu sans tour perdu.
//!
//! Le jeu lit sa manette une fois par tour, au tout début, et en fait ses
//! actions dans la même étape (0x22347d0 : la lecture, puis 0x2232ff0). Un
//! appui attend donc la lecture suivante, un tour au plus : cela ne dépend
//! que des images par seconde. Il perd un tour de plus quand la lecture tombe
//! entre l'appui et le relevé qui le voit ; et il disparaît quand la touche
//! remonte avant la lecture, là où `taps` se repose.
//!
//! Avec l'interrupteur :
//! - les touches fraîches (`fraiches`) sont allumées, et chaque lecture
//!   demande tout le clavier de jeu : le premier appui d'une touche aussi ;
//! - une lecture qui trouve le fil de relevé au travail l'attend, [`ATTENTE`]
//!   au plus, et relève après lui ; une seconde lecture dans le même tour rend
//!   ce que la première a rendu ;
//! - un appui réveille le fil de relevé dans les menus, sur la carte et avec
//!   Alt aussi (`c16_wake`), et ce fil passe devant ceux du jeu ;
//! - en véhicule, dans les menus, sur la carte, aux exercices et sous une
//!   caméra de script, un appui ou un relâché plus court qu'un tour est gardé
//!   jusqu'à la lecture qui le montre ([`Courts`]), une seule fois et sans
//!   file d'attente ; à pied, `taps` le fait déjà et n'est pas touché ;
//! - les touches que le jeu lit sans manette (phares, lancer, épaule,
//!   plongée : `native_actions`) gardent un appui bref de même ([`court`]).
//!
//! `LARP_HNH_TOUCHES_VITE=mesure` : rien de tout cela, seulement la ligne de
//! toutes les dix secondes ([`Suivi`]), pour comparer avant et après.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError, TryLockResult};
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::menumouse::UiMode;
use super::{KeyState, PadState, mnk, now};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choix {
    Rien,
    Mesure,
    Vite,
}

fn lire(mot: &str) -> Choix {
    match mot.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "oui" => Choix::Vite,
        "mesure" => Choix::Mesure,
        _ => Choix::Rien,
    }
}

fn choix() -> Choix {
    static CHOIX: OnceLock<Choix> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let choix = lire(&std::env::var("LARP_HNH_TOUCHES_VITE").unwrap_or_default());
        match choix {
            Choix::Rien => {}
            Choix::Mesure => tracing::info!(
                "touches (HNH, LARP_HNH_TOUCHES_VITE=mesure) : rien n'est change, une ligne toutes les dix secondes"
            ),
            Choix::Vite => tracing::info!(
                "touches (HNH, LARP_HNH_TOUCHES_VITE) : allume ; clavier et souris releves a chaque lecture du jeu, \
                 reveil dans les menus aussi, appuis plus courts qu'un tour gardes partout"
            ),
        }
        choix
    })
}

pub(super) fn on() -> bool {
    choix() == Choix::Vite
}

/// La ligne est écrite : `1`, ou `mesure` seul.
fn mesure() -> bool {
    choix() != Choix::Rien
}

// ---- La lecture du jeu ----

/// Les touches d'un clavier de jeu, chiffres et lettres accentuées compris :
/// ce qu'une lecture demande à Windows, déjà pressées ou non.
pub(super) fn du_clavier(vk: u8) -> bool {
    matches!(
        vk,
        0x08 | 0x09 | 0x0D | 0x13 | 0x14 | 0x1B | 0x20..=0x28 | 0x2D | 0x2E | 0x30..=0x39 | 0x41..=0x5A
            | 0x60..=0x7B | 0xA0..=0xA5 | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2
    )
}

/// Le plus qu'une lecture attend le fil de relevé, sur le fil du jeu.
const ATTENTE: Duration = Duration::from_micros(300);

/// Le verrou des relevés : le fil de relevé le tient un dixième de
/// milliseconde. `WouldBlock` : il le tient encore après [`ATTENTE`].
pub(super) fn attendre(verrou: &Mutex<()>) -> TryLockResult<MutexGuard<'_, ()>> {
    let debut = Instant::now();
    loop {
        match verrou.try_lock() {
            Err(TryLockError::WouldBlock) if debut.elapsed() < ATTENTE => {
                (0..32).for_each(|_| std::hint::spin_loop());
            }
            pris => return pris,
        }
    }
}

/// Le jeu relit sa manette dans la même mise à jour de ses entrées : il reçoit
/// ce que la première lecture lui a donné, `age` microsecondes plus tôt.
pub(super) fn meme_tour(age: u64) -> bool {
    static LU: AtomicU64 = AtomicU64::new(0);
    deja_lu(&LU, crate::native_actions::tour(), age)
}

/// `tour` 0 : le compte n'est pas là (crochet non posé), aucune lecture n'est la seconde.
fn deja_lu(lu: &AtomicU64, tour: u64, age: u64) -> bool {
    lu.swap(tour, Relaxed) == tour && tour != 0 && age < super::POLL.as_micros() as u64
}

/// Le fil de relevé, au plus un dixième de milliseconde toutes les deux, passe
/// devant les fils du jeu de son cœur.
pub(super) fn fil_de_releve() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
    if on() {
        // SAFETY: notre propre fil.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    }
}

// ---- Les appuis plus courts qu'un tour ----

/// Un appui pas encore lu est gardé ce temps au plus, comme dans `taps` :
/// plus qu'un à-coup, moins qu'un chargement.
const GARDE: u64 = 1_000_000;

/// Les quatorze boutons de la manette et ses deux gâchettes.
const BOUTONS: u32 = 0xffff;
const LT: u32 = 1 << 14;
const RT: u32 = 1 << 15;
/// Le stick gauche poussé à fond : gauche, droite, bas, haut.
const STICK: [u32; 4] = [1 << 16, 1 << 17, 1 << 18, 1 << 19];

fn enfonces(p: &PadState) -> u32 {
    let si = |vrai: bool, bit: u32| if vrai { bit } else { 0 };
    (p.buttons & 0x3fff)
        | si(p.left_trigger >= 1.0, LT)
        | si(p.right_trigger >= 1.0, RT)
        | si(p.left_x < -0.5, STICK[0])
        | si(p.left_x > 0.5, STICK[1])
        | si(p.left_y < -0.5, STICK[2])
        | si(p.left_y > 0.5, STICK[3])
}

/// Là où `taps` se repose : chaque appui du clavier et de la souris est montré
/// par la lecture du jeu qui le suit, même relevé avant, et une seule fois. Si
/// le jeu voyait encore le bouton enfoncé, cette lecture le montre relevé et la
/// suivante pressé. Un seul appui attend par bouton : les autres s'y fondent.
#[derive(Default)]
pub(super) struct Courts {
    /// Où vont le clavier et la souris à ce relevé ; `None` : rien n'est gardé.
    ici: Option<u32>,
    /// Au relevé d'avant : l'endroit, et ce qui était tenu.
    la: Option<u32>,
    avant: u32,
    /// Les appuis que le jeu n'a pas encore lus, et l'instant du plus récent.
    attend: u32,
    depuis: u64,
    /// Ce que sa dernière lecture lui a montré enfoncé.
    montre: u32,
}

impl Courts {
    /// Au relevé de `now` : les touches telles que le jeu les reçoit, et si
    /// `taps` garde ici les appuis brefs. Avant [`Self::garder`].
    pub(super) fn releve(&mut self, touches: &[KeyState], taps: bool, now: u64) {
        if !mesure() {
            return;
        }
        let mut bas = [0u64; 4];
        for t in touches {
            let (mot, bit) = case(t.virtual_key);
            bas[mot] |= bit;
        }
        let lieu = on().then(lieu).flatten();
        self.ici = lieu.filter(|_| !taps).map(|(_, numero)| numero);
        if on() {
            BREVES.noter(&bas, lieu.is_some_and(|(monde, _)| monde), now);
        }
        suivi().releve(&bas, tenue, taps || self.ici.is_some(), now);
    }

    /// Les essais des autres fichiers : l'endroit, sans demander au jeu.
    #[cfg(test)]
    pub(super) fn a_l_endroit(&mut self, ici: Option<u32>) {
        self.ici = ici;
    }

    /// `pad`, ce que le clavier et la souris font à ce relevé, avec les appuis
    /// que le jeu n'a pas encore lus.
    pub(super) fn garder(&mut self, mut pad: PadState, now: u64) -> PadState {
        let bas = enfonces(&pad);
        let montes = bas & !std::mem::replace(&mut self.avant, bas);
        let la = std::mem::replace(&mut self.la, self.ici);
        if self.ici.is_none() || self.ici != la {
            // Ailleurs, la même touche fait autre chose : rien ne passe d'un endroit à l'autre.
            self.attend = 0;
            return pad;
        }
        if now.saturating_sub(self.depuis) > GARDE {
            self.attend = 0;
        }
        if montes != 0 {
            self.attend |= montes;
            self.depuis = now;
        }
        for [a, b] in [[STICK[0], STICK[1]], [STICK[2], STICK[3]]] {
            // La direction contraire est tenue : la plus récente l'emporte.
            self.attend &= !(if bas & a != 0 { b } else { 0 } | if bas & b != 0 { a } else { 0 });
        }
        let leves = self.attend & self.montre & BOUTONS;
        let rendus = self.attend & !leves & !bas;
        pad.buttons = (pad.buttons | rendus & 0x3fff) & !(leves & 0x3fff);
        let poser = |axe: &mut f32, oui: u32, valeur: f32| {
            if oui != 0 {
                *axe = valeur;
            }
        };
        poser(&mut pad.left_trigger, rendus & LT, 1.0);
        poser(&mut pad.left_trigger, leves & LT, 0.0);
        poser(&mut pad.right_trigger, rendus & RT, 1.0);
        poser(&mut pad.right_trigger, leves & RT, 0.0);
        poser(&mut pad.left_x, rendus & STICK[0], -1.0);
        poser(&mut pad.left_x, rendus & STICK[1], 1.0);
        poser(&mut pad.left_y, rendus & STICK[2], -1.0);
        poser(&mut pad.left_y, rendus & STICK[3], 1.0);
        pad
    }

    /// Le jeu a lu `pad`.
    pub(super) fn lu(&mut self, pad: PadState) {
        self.montre = enfonces(&pad);
        // Montré relevé et pourtant enfoncé : une manette le tient, l'appui s'y fond.
        self.attend &= !self.montre;
        if mesure() {
            suivi().lecture(now());
        }
    }
}

/// Où vont le clavier et la souris : dans le monde ou non, et un numéro par
/// endroit où une touche a un sens à elle. `None` : nulle part (F10, images en
/// préparation, manette en main), ou une pression à doser (perceuse).
fn lieu() -> Option<(bool, u32)> {
    use crate::native_actions::{TriggerContext, trigger_context};
    let gachettes = trigger_context();
    if mnk::menu_open()
        || larp_gpu::pipeline::holding_input()
        || super::hnh_commandes::clavier_coupe()
        || gachettes == TriggerContext::Drill
    {
        return None;
    }
    let ui = crate::mouselook::ui_mode();
    let siege = if ui == UiMode::None { crate::vehicle::seat() as u32 } else { 0 };
    let exercice = u32::from(gachettes == TriggerContext::Digital);
    Some((ui == UiMode::None, ui as u32 | siege << 2 | exercice << 5 | FOYER.load(Relaxed) << 6))
}

/// Monte quand la fenêtre perd le clavier.
static FOYER: AtomicU32 = AtomicU32::new(0);

fn case(vk: u8) -> (usize, u64) {
    (usize::from(vk >> 6), 1 << (vk & 63))
}

fn souris(vk: u8) -> bool {
    matches!(vk, 1 | 2 | 4 | 5 | 6)
}

fn tenue(vk: u8) -> bool {
    // SAFETY: une question à Windows.
    unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
}

/// Les touches descendues que le jeu, qui les demande lui-même une fois par
/// tour (`native_actions`), n'a pas encore demandées.
struct Breves {
    tenues: [AtomicU64; 4],
    a: [AtomicU64; 256],
    /// La dernière fois que le clavier n'était pas au monde du jeu.
    ailleurs: AtomicU64,
}

static BREVES: Breves = Breves {
    tenues: [const { AtomicU64::new(0) }; 4],
    a: [const { AtomicU64::new(0) }; 256],
    ailleurs: AtomicU64::new(0),
};

impl Breves {
    fn noter(&self, bas: &[u64; 4], monde: bool, now: u64) {
        if !monde {
            self.ailleurs.store(now, Relaxed);
        }
        for (mot, (&bas, avant)) in bas.iter().zip(&self.tenues).enumerate() {
            let mut montees = bas & !avant.swap(bas, Relaxed);
            while montees != 0 {
                self.a[mot * 64 + montees.trailing_zeros() as usize].store(now, Relaxed);
                montees &= montees - 1;
            }
        }
    }

    fn donner(&self, vk: u8, now: u64) -> bool {
        // Maj, Ctrl et Alt sans côté : l'une ou l'autre.
        let cotes = match vk {
            0x10 => [0xA0, 0xA1],
            0x11 => [0xA2, 0xA3],
            0x12 => [0xA4, 0xA5],
            _ => [vk, vk],
        };
        cotes.into_iter().fold(false, |oui, vk: u8| {
            let a = self.a[usize::from(vk)].swap(0, Relaxed);
            oui | (a > self.ailleurs.load(Relaxed) && now.saturating_sub(a) <= GARDE)
        })
    }
}

/// `vk` est descendue depuis la dernière question du jeu, même remontée depuis.
pub(crate) fn court(vk: u8) -> bool {
    vk != 0 && on() && BREVES.donner(vk, now())
}

// ---- Les messages de la fenêtre ----

/// Une touche ou un bouton qui bouge : sa touche virtuelle, avec son côté, et
/// si elle descend ; pas les répétitions d'une touche tenue. La molette : 0.
fn bouge(message: u32, wparam: usize, lparam: isize) -> Option<(u8, bool)> {
    let descend = matches!(message, wm::WM_KEYDOWN | wm::WM_SYSKEYDOWN);
    if !descend && !matches!(message, wm::WM_KEYUP | wm::WM_SYSKEYUP) {
        return if message == wm::WM_MOUSEWHEEL { Some((0, false)) } else { mnk::button_message(message, wparam) };
    }
    let droite = u8::from(lparam & (1 << 24) != 0);
    let vk = match wparam as u8 {
        0x10 => 0xA0 + u8::from((lparam >> 16) & 0xff == 0x36),
        0x11 => 0xA2 + droite,
        0x12 => 0xA4 + droite,
        vk => vk,
    };
    (!descend || lparam & (1 << 30) == 0).then_some((vk, descend))
}

/// Chaque message de la fenêtre, avant tout le reste (`mnk::window_message`) :
/// un appui est noté pour la ligne, et réveille le fil de relevé où qu'il aille
/// dans le jeu.
pub(super) fn message(message: u32, wparam: usize, lparam: isize) {
    if !mesure() {
        return;
    }
    if message == wm::WM_KILLFOCUS {
        FOYER.fetch_add(1, Relaxed);
        suivi().appuis.clear();
        return;
    }
    let Some((vk, descend)) = bouge(message, wparam, lparam) else { return };
    if mnk::menu_open() || larp_gpu::pipeline::holding_input() {
        return;
    }
    if descend {
        suivi().appui(vk, now());
    }
    if on() {
        super::c16_wake::wake();
    }
}

// ---- La ligne ----

const LIGNE: u64 = 10_000_000;

struct Appui {
    vk: u8,
    a: u64,
    /// Un relevé l'a vu.
    vu: bool,
    /// Les lectures du jeu avant ce relevé : autant de tours perdus.
    passees: u32,
}

/// Des appuis reçus par la fenêtre aux lectures du jeu, depuis la dernière ligne.
struct Suivi {
    appuis: Vec<Appui>,
    /// Le dernier relevé, et les touches qu'il a trouvées tenues.
    releve: u64,
    bas: [u64; 4],
    /// L'âge du relevé à chaque lecture, puis de l'appui à la lecture qui le donne (microsecondes).
    ages: Vec<u32>,
    delais: Vec<u32>,
    tard: u32,
    perdus: u32,
    debut: u64,
}

static SUIVI: Mutex<Suivi> = Mutex::new(Suivi::NEUF);

fn suivi() -> MutexGuard<'static, Suivi> {
    super::lock(&SUIVI)
}

impl Suivi {
    const NEUF: Self = Self {
        appuis: Vec::new(),
        releve: 0,
        bas: [0; 4],
        ages: Vec::new(),
        delais: Vec::new(),
        tard: 0,
        perdus: 0,
        debut: 0,
    };

    fn appui(&mut self, vk: u8, now: u64) {
        let (mot, bit) = case(vk);
        // Déjà relevée avant que la fenêtre ne l'apprenne : rien à mesurer.
        let deja = self.bas[mot] & bit != 0;
        if !deja && self.appuis.len() < 32 && self.appuis.iter().all(|p| p.vk != vk) {
            self.appuis.push(Appui { vk, a: now, vu: false, passees: 0 });
        }
    }

    /// Un relevé : `bas`, les touches tenues ; `clic`, si un bouton de la souris l'est ; `garde`, si un appui bref
    /// attend ici sa lecture.
    fn releve(&mut self, bas: &[u64; 4], clic: impl Fn(u8) -> bool, garde: bool, now: u64) {
        (self.releve, self.bas) = (now, *bas);
        let mut perdus = 0;
        self.appuis.retain_mut(|p| {
            let (mot, bit) = case(p.vk);
            // Un clic remonté avant tout relevé reste noté pour le premier (`mnk::MouseButtons`).
            let tenue = if souris(p.vk) { !p.vu || clic(p.vk) } else { bas[mot] & bit != 0 };
            if tenue {
                p.vu = true;
            } else if p.vu && !garde {
                perdus += 1;
                return false;
            }
            // Jamais vu : une touche que le jeu ne reçoit pas (celles des menus de la couche).
            p.vu || now.saturating_sub(p.a) <= GARDE
        });
        self.perdus += perdus;
    }

    fn lecture(&mut self, now: u64) {
        if self.debut == 0 {
            self.debut = now;
        }
        if self.releve != 0 && self.ages.len() < 8192 {
            self.ages.push(now.saturating_sub(self.releve) as u32);
        }
        let (delais, tard) = (&mut self.delais, &mut self.tard);
        self.appuis.retain_mut(|p| {
            p.passees += u32::from(!p.vu);
            if p.vu {
                delais.push(now.saturating_sub(p.a) as u32);
                *tard += u32::from(p.passees != 0);
            }
            !p.vu
        });
    }

    /// Ce qui a été compté, une fois les dix secondes passées ; les appuis en route restent.
    fn prendre(&mut self, now: u64) -> Option<Suivi> {
        if self.debut == 0 || now.saturating_sub(self.debut) < LIGNE {
            return None;
        }
        let neuf = Suivi { appuis: std::mem::take(&mut self.appuis), releve: self.releve, bas: self.bas, ..Self::NEUF };
        Some(std::mem::replace(self, neuf))
    }

    fn ligne(mut self, now: u64) -> String {
        let ms = |us: u32| f64::from(us) / 1e3;
        let deux = |v: &mut Vec<u32>| {
            v.sort_unstable();
            (ms(v.get(v.len() / 2).copied().unwrap_or(0)), ms(v.last().copied().unwrap_or(0)))
        };
        let (lectures, livres) = (self.ages.len(), self.delais.len());
        let (age, vieux) = deux(&mut self.ages);
        let (delai, long) = deux(&mut self.delais);
        format!(
            "touches (HNH, LARP_HNH_TOUCHES_VITE) : {:.1} s, {lectures} lectures du jeu ; age des touches a la lecture \
             {age:.2} ms en median, {vieux:.2} au pire ; {livres} appuis livres, de l'appui a la lecture {delai:.1} ms \
             en median, {long:.1} au pire ; {} arrives un tour trop tard, {} perdus (plus courts qu'un tour)",
            now.saturating_sub(self.debut) as f64 / 1e6,
            self.tard,
            self.perdus,
        )
    }
}

/// La ligne, quand elle est due : sur le fil de relevé, hors de tout verrou du jeu.
pub(super) fn dire() {
    if !mesure() {
        return;
    }
    let now = now();
    let compte = suivi().prendre(now);
    if let Some(compte) = compte {
        tracing::info!("{}", compte.ligne(now));
    }
}

#[cfg(test)]
mod essais;
