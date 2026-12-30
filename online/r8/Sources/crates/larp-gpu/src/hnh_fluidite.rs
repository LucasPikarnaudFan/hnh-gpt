//! HNH, 29 déc. 2026 : « Fluidité : régulière » (F10, `hnh_smoothness` ; `LARP_HNH_FLUIDITE`). Coupé par défaut.
//!
//! Le DLSS place ses images entre deux vraies. Quand les vraies finissent à intervalles inégaux, le mouvement
//! semble trembler, même avec beaucoup d'images. Dans la partie du 29 déc. à 02h09 (27 246 images), le jeu
//! commence ses images régulièrement (0,27 ms de changement d'une à la suivante), mais la carte les finit
//! à 2,06 ms près, 6,45 une fois sur dix : elle attend le processeur au milieu de l'image.
//!
//! Ici, une image finie trop tôt attend son heure sur la carte : l'intervalle que six images récentes sur
//! dix tiennent d'elles-mêmes ([`PART`]). Une image en retard part tout de suite, et l'heure de la suivante
//! se compte à partir d'elle. Sur le papier, avec les durées de cette partie : 0,48 ms au lieu de 2,06, et
//! 4,29 une fois sur dix, pour 4 % d'images en moins et 2,6 ms de retard.
//!
//! Comment : juste avant `Present`, la file graphique signale que l'image `n` est finie, puis attend la porte
//! `n`. Notre fil ouvre la porte à l'heure dite, que l'image soit finie ou non : la carte n'attend que si
//! l'image est en avance, et jamais plus que cet intervalle. Si le fil s'arrête, la porte reste ouverte.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::{D3D12_FENCE_FLAG_NONE, ID3D12CommandQueue, ID3D12Device, ID3D12Fence};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST, WaitForSingleObject,
};

use crate::hnh_cadence::{Compte, attendre};

/// Les durées gardées pour choisir l'intervalle.
const SUIVIS: usize = 64;
/// Avant d'en avoir vu autant, rien n'est retenu.
const ASSEZ: usize = 24;
/// La part des images, en centièmes, qui finissent avant l'intervalle tenu : ce sont elles qui attendent.
const PART: usize = 60;
/// L'intervalle ne dépasse jamais la médiane de plus de 12 %...
const AU_PLUS: u64 = 112;
/// ... et ne change que d'un centième par image : la scène change, la cadence glisse.
const PAS: u64 = 100;
/// Une durée plus longue (un chargement, une pause) fait tout recompter.
const TROU_US: u64 = 100_000;

/// L'intervalle à tenir. Les heures sont en µs depuis un même début.
struct Cadence {
    /// Combien de temps les dernières images ont pris depuis le départ de celle d'avant, la plus vieille
    /// remplacée la première.
    durees: [u32; SUIVIS],
    /// Combien ont été vues depuis le dernier trou.
    vues: usize,
    /// L'intervalle tenu ; 0 tant qu'on n'en sait pas assez.
    tenu: u64,
    /// Quand la dernière image est partie.
    partie: Option<u64>,
}

impl Cadence {
    const fn neuve() -> Self {
        Self { durees: [0; SUIVIS], vues: 0, tenu: 0, partie: None }
    }

    /// L'heure avant laquelle la prochaine image ne part pas.
    fn heure(&self) -> Option<u64> {
        self.partie.filter(|_| self.tenu != 0).map(|partie| partie + self.tenu)
    }

    /// Une image finie à `finie` est partie à `partie`, la même heure si elle n'a pas attendu.
    fn noter(&mut self, finie: u64, partie: u64) {
        let duree = self.partie.replace(partie).map(|avant| finie.saturating_sub(avant));
        let Some(duree) = duree.filter(|&d| d <= TROU_US) else {
            (self.vues, self.tenu) = (0, 0);
            return;
        };
        self.durees[self.vues % SUIVIS] = duree as u32;
        self.vues += 1;
        if self.vues < ASSEZ {
            return;
        }
        let mut rangees = self.durees;
        let rangees = &mut rangees[..self.vues.min(SUIVIS)];
        rangees.sort_unstable();
        let a = |centiemes: usize| u64::from(rangees[rangees.len() * centiemes / 100]);
        let vise = a(PART).min(a(50) * AU_PLUS / 100).max(1);
        self.tenu = match self.tenu {
            0 => vise,
            tenu => vise.clamp(tenu - tenu / PAS, tenu + tenu / PAS),
        };
    }
}

/// F10 ou `LARP_HNH_FLUIDITE` demande une cadence régulière.
static DEMANDEE: AtomicBool = AtomicBool::new(false);
/// Pour F10 : l'intervalle tenu en µs, et combien d'images sur cent ont attendu.
static TENU_US: AtomicU32 = AtomicU32::new(0);
static RETENUES: AtomicU32 = AtomicU32::new(0);

/// HNH : 1 demande une cadence régulière ; `None` ou 0, le plus d'images possible, comme avant. Dès l'image suivante.
pub fn ask(value: Option<f64>) {
    let demandee = value.is_some_and(|v| v >= 0.5);
    if DEMANDEE.swap(demandee, Relaxed) != demandee {
        TENU_US.store(0, Relaxed);
        let dit = if demandee { "régulière : une image finie trop tôt attend son heure" } else { "le plus d'images possible" };
        tracing::info!("fluidité (HNH) : {dit}");
    }
}

/// F10 demande une cadence régulière.
pub(crate) fn demandee() -> bool {
    DEMANDEE.load(Relaxed)
}

/// La ligne d'état de F10 (74 signes au plus).
pub fn status() -> String {
    if !demandee() {
        return String::new();
    }
    if let Some(dit) = crate::hnh_regulier::status() {
        return dit;
    }
    match TENU_US.load(Relaxed) {
        0 => "Demandée. La cadence se règle en une seconde de jeu.".to_owned(),
        us => format!("Active : une image du jeu toutes les {:.1} ms, {} % ont attendu.", f64::from(us) / 1000.0, RETENUES.load(Relaxed)),
    }
}

/// La règle qui donne son heure à chaque image : celle de F10 ([`Reguliere`]), ou celle de `crate::hnh_regulier`.
pub(crate) trait Regle {
    /// L'heure à laquelle la porte de l'image `n` s'ouvre, qu'elle soit finie ou non. Rien : tout de suite.
    fn heure(&mut self, n: u64) -> Option<u64>;
    /// Finie à `finie`, avant son `heure` : quand elle part.
    fn part(&self, _finie: u64, heure: u64) -> u64 {
        heure
    }
    /// L'image, finie à `finie`, est partie à `partie`.
    fn noter(&mut self, n: u64, finie: u64, partie: u64);
}

/// La règle de F10 : un intervalle tenu, et ce que le menu et le journal en disent.
struct Reguliere {
    cadence: Cadence,
    compte: Compte,
    retenues: u32,
}

impl Reguliere {
    const fn neuve() -> Self {
        Self { cadence: Cadence::neuve(), compte: Compte::neuf(), retenues: 0 }
    }
}

impl Regle for Reguliere {
    fn heure(&mut self, _n: u64) -> Option<u64> {
        self.cadence.heure().filter(|_| DEMANDEE.load(Relaxed))
    }

    fn noter(&mut self, n: u64, finie: u64, partie: u64) {
        self.cadence.noter(finie, partie);
        self.retenues += u32::from(partie > finie + 100);
        TENU_US.store(self.cadence.tenu as u32, Relaxed);
        if n % 100 == 0 {
            RETENUES.store(std::mem::take(&mut self.retenues), Relaxed);
        }
        if let Some(phrase) = self.compte.noter(finie, partie) {
            tracing::info!("fluidité (HNH) : intervalle tenu {:.2} ms ; {phrase}", self.cadence.tenu as f64 / 1000.0);
        }
    }
}

/// Ce que le fil qui présente et celui qui ouvre la porte se partagent.
pub(crate) struct Portier {
    /// La file graphique y écrit `n` quand l'image `n` est finie.
    finies: ID3D12Fence,
    /// Notre fil y écrit `n` quand elle peut être montrée ; la file graphique l'attend.
    porte: ID3D12Fence,
    /// La dernière image passée par ici.
    passees: Mutex<u64>,
    suivante: Condvar,
    /// Notre fil est là. Sans lui, la carte n'attend rien.
    vivant: AtomicBool,
}

/// Quand le fil s'arrête, quelle qu'en soit la cause, la porte reste ouverte.
struct Ouverte<'a>(&'a Portier);

impl Drop for Ouverte<'_> {
    fn drop(&mut self) {
        self.0.vivant.store(false, Release);
        // SAFETY : notre barrière. Aucune image n'atteindra ce numéro.
        let _ = unsafe { self.0.porte.Signal(u64::MAX - 1) };
    }
}

/// L'heure, en µs depuis un même début.
pub(crate) fn maintenant() -> u64 {
    static DEPART: OnceLock<Instant> = OnceLock::new();
    DEPART.get_or_init(Instant::now).elapsed().as_micros() as u64
}

impl Portier {
    pub(crate) fn neuf(device: &ID3D12Device) -> windows::core::Result<Self> {
        // SAFETY : deux barrières simples sur l'appareil de la couche.
        let barriere = || unsafe { device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) };
        Ok(Self {
            finies: barriere()?,
            porte: barriere()?,
            passees: Mutex::new(0),
            suivante: Condvar::new(),
            vivant: AtomicBool::new(false),
        })
    }

    /// Son fil est là : les images passent par la porte.
    #[cfg(test)]
    pub(crate) fn pret(&self) -> bool {
        self.vivant.load(Acquire)
    }

    fn passees(&self) -> MutexGuard<'_, u64> {
        self.passees.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Le travail d'une image est parti sur `file` : ce qui suit attendra que notre fil ouvre sa porte, si `attendre`
    /// le dit. `numero` apprend le numéro de l'image avant notre fil.
    pub(crate) fn passer(&self, file: &ID3D12CommandQueue, attendre: bool, numero: impl FnOnce(u64)) {
        if !self.vivant.load(Acquire) {
            return;
        }
        let mut passees = self.passees();
        let n = *passees + 1;
        // SAFETY : nos barrières, sur une file du même appareil. L'attente est ouverte par notre fil, qui
        // apprend le numéro juste après, ou par [`Ouverte`] s'il s'arrête.
        if unsafe { file.Signal(&self.finies, n).is_ok() && (!attendre || file.Wait(&self.porte, n).is_ok()) } {
            numero(n);
            *passees = n;
            drop(passees);
            self.suivante.notify_one();
        }
    }

    /// Attend que la carte ait fini l'image `n`, jusqu'à l'heure `limite` : quand elle l'a finie, ou rien.
    fn finie(&self, n: u64, evenement: HANDLE, limite: Option<u64>) -> Option<u64> {
        // SAFETY : une lecture. Un appareil perdu donne la plus grande valeur : plus rien n'attend.
        let finie = || unsafe { self.finies.GetCompletedValue() } >= n;
        // SAFETY : notre barrière et l'événement de ce fil. Un réveil de trop ne fait que relire.
        let armee = !finie() && unsafe { self.finies.SetEventOnCompletion(n, evenement) }.is_ok();
        loop {
            let t = maintenant();
            if finie() {
                return Some(t);
            }
            let reste = match limite {
                Some(limite) if t >= limite => return None,
                Some(limite) => limite - t,
                None => 1_000_000,
            };
            if armee {
                // SAFETY : l'événement de ce fil ; la barrière le réveille, ou la durée.
                unsafe { WaitForSingleObject(evenement, reste.div_ceil(1000) as u32) };
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Notre fil : ouvre la porte de chaque image à l'heure de `regle`, l'une après l'autre. Ne revient que si `assez`
    /// le dit.
    pub(crate) fn servir(&self, regle: &mut impl Regle, assez: impl Fn(u64) -> bool) {
        // SAFETY : un événement simple à nous.
        let Ok(evenement) = (unsafe { CreateEventW(None, false, false, None) }) else { return };
        let _ouverte = Ouverte(self);
        self.vivant.store(true, Release);
        let mut n = 0;
        while !assez(n) {
            n += 1;
            let mut passees = self.passees();
            while *passees < n {
                passees = self.suivante.wait(passees).unwrap_or_else(|e| e.into_inner());
            }
            drop(passees);
            let heure = regle.heure(n);
            // Finie avant son heure : elle l'attend. Sinon la porte s'ouvre à l'heure dite, et elle part dès qu'elle est finie.
            let avance = heure.and_then(|heure| self.finie(n, evenement, Some(heure)));
            if let (Some(heure), Some(finie)) = (heure, avance) {
                attendre(Duration::from_micros(regle.part(finie, heure).saturating_sub(maintenant())));
            }
            // SAFETY : notre barrière.
            let _ = unsafe { self.porte.Signal(n) };
            let (finie, partie) = match avance {
                Some(finie) => (finie, maintenant()),
                None => {
                    let finie = self.finie(n, evenement, None).unwrap_or_else(maintenant);
                    (finie, finie)
                }
            };
            regle.noter(n, finie, partie);
        }
    }
}

/// Un portier et son fil, qui suit `regle` jusqu'à la fin de la partie. Rien s'ils ne peuvent pas être faits.
pub(crate) fn lancer(
    device: &ID3D12Device,
    fil: &str,
    nom: &'static str,
    mut regle: impl Regle + Send + 'static,
) -> Option<&'static Portier> {
    let portier: &'static Portier = match Portier::neuf(device) {
        Ok(portier) => Box::leak(Box::new(portier)),
        Err(e) => {
            tracing::warn!("{nom} (HNH) : pas de barrière, rien ne change : {e}");
            return None;
        }
    };
    let fil = std::thread::Builder::new().name(fil.into()).spawn(move || {
        // SAFETY : la poignée de ce fil pour lui-même. Il dort presque toujours.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        portier.servir(&mut regle, |_| false);
    });
    match fil {
        Ok(_) => Some(portier),
        Err(e) => {
            tracing::warn!("{nom} (HNH) : pas de fil, rien ne change : {e}");
            None
        }
    }
}

/// Juste avant de montrer une image, son travail étant parti à la carte sur `file` : si elle est finie trop tôt,
/// la carte attendra son heure. Sous le verrou de la présentation : un seul fil à la fois.
pub(crate) fn avant_de_montrer(device: &ID3D12Device, file: &ID3D12CommandQueue) {
    // `LARP_HNH_FG_REGULIER` prend la place de cette règle-ci, et F10 l'allume et l'éteint pareil : jamais deux portes
    // à la suite.
    if crate::hnh_regulier::avant_de_montrer(device, file) || !demandee() {
        return;
    }
    static PORTIER: OnceLock<Option<&'static Portier>> = OnceLock::new();
    if let Some(portier) = PORTIER.get_or_init(|| lancer(device, "hnh-fluidite", "fluidité", Reguliere::neuve())) {
        portier.passer(file, true, |_| ());
    }
}

#[cfg(test)]
pub(crate) mod tests;
