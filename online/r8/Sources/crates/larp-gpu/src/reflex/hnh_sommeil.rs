//! HNH, 28 déc. 2026 : trois essais sur Reflex, à alterner pendant une partie
//! ([`crate::hnh_essais`]) ; coupés par défaut.
//!
//! Avec la génération d'images de DLSS, le pilote croit la carte pleine et retient le jeu de 0,3 à
//! 12 ms avant sa simulation, sur 59 % des images (mesuré ; à simulation égale, une image dure 1,8 à
//! 2,2 ms de plus qu'avec la génération coupée).
//!
//! - `reperes` (`LARP_HNH_REFLEX_SANS_REPERES=1`) : `useMarkersToOptimize` éteint, comme NVIDIA le
//!   conseille à la plupart des jeux ; ce moteur l'allume. Les repères eux-mêmes sont donnés comme
//!   avant : DLSS-G en a besoin.
//! - `sommeil` (`LARP_HNH_SOMMEIL_DERRIERE=1`) : le sommeil du pilote est fait par un fil à nous
//!   ([`Relais`]). La simulation ne l'attend pas, mais elle attend d'abord la fin de celui d'avant :
//!   jamais plus d'un d'avance, et le pilote retient encore le jeu s'il dort plus longtemps qu'elle.
//!   Quand il se coupe, celui d'avant est le sommeil de ce tour ([`Sommeil::Fait`]) : en dormir un second
//!   faisait durer une image le double (29 déc. 2026 : 64 ms au lieu de 34, une coupure sur deux).
//! - `elan` : le mode Boost de Reflex (la carte garde sa plus haute fréquence). Fixe, c'est
//!   `LARP_HNH_REFLEX_BOOST=1`, qui existait : pour toute la partie, avec ou sans la génération.
//!
//! Ils ne valent que si Reflex passe par le kit de NVIDIA et que DLSS génère des images ([`valent`]) :
//! sinon tout est comme sans eux, et l'alternance fait une pause.
//!
//! Entre fils :
//! - ce que les essais changent ([`TOUR`]) se décide et se donne au kit au début d'un tour de jeu, sur
//!   son fil ([`tour`]), et là seulement. `slReflexSetOptions` n'est pas sûr entre fils (`sl_reflex.h`) :
//!   le sommeil d'avant est fini, et `super::GIVING` ne laisse passer qu'un fil. Un autre fil qui avait
//!   lu l'état d'avant relit le bon derrière ce verrou ([`relire`]) au lieu de le remettre ;
//! - `slReflexSleep` est sûr entre fils (même fichier), et c'est le seul appel du kit que fait notre fil,
//!   avec un jeton demandé par celui du jeu. Deux sommeils ne sont jamais en cours en même temps.
//!
//! Un seul « Reflex not seen » de DLSS-G pendant qu'un essai sert, ou juste après, le coupe pour de bon
//! ([`statut`]) ; de même si le kit refuse son réglage, ou si un sommeil ne finit pas ([`LIMITE`]).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::{ACTIVE, GIVEN, GIVING, Mode, REFUSED, give_now, wanted_now};
use crate::hnh_essais::{Essai, allume, coupes, couper, prevu};

/// Les trois essais, dans l'ordre de [`SERVI`].
const LES_TROIS: [Essai; 3] = [Essai::Reperes, Essai::Sommeil, Essai::Elan];
const REPERES: u32 = 1 << Essai::Reperes as u32;
const SOMMEIL: u32 = 1 << Essai::Sommeil as u32;
const ELAN: u32 = 1 << Essai::Elan as u32;

/// Dans ce qui est donné au pilote (`super::GIVEN`) : le mode seul, et `useMarkersToOptimize` éteint.
pub(super) const MODE: u8 = 3;
pub(super) const SANS_REPERES: u8 = 4;

/// `DLSSGStatus::eFailReflexNotDetectedAtRuntime`.
const REFLEX_PAS_VU: u32 = 2;
/// DLSS-G donne son état une ou deux images plus tard : il met en cause les essais qui servaient il y a
/// aussi peu de tours de jeu ; s'il n'y en a pas, ceux d'un peu avant.
const PROCHES: u64 = 12;
const SOUPCON: u64 = 120;
/// Au-delà, un sommeil ne finira plus. Sans l'essai, c'est le jeu lui-même qui y resterait.
pub(super) const LIMITE: Duration = Duration::from_secs(1);

/// Les essais qui servent pendant ce tour de jeu, un bit chacun ; 0 : tout est comme sans eux. Écrit par
/// le fil du jeu seulement, au début d'un tour.
static TOUR: AtomicU32 = AtomicU32::new(0);
/// Les tours de jeu depuis le début, et le dernier où chacun a servi (0 : jamais).
static TOURS: AtomicU64 = AtomicU64::new(0);
static SERVI: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Un sommeil a dépassé [`LIMITE`] : plus personne ne l'attend, et l'essai est coupé.
static PERDU: AtomicBool = AtomicBool::new(false);
/// Le même fil dort pour [`super::hnh_avance`] : un seul sommeil en cours, quoi qu'il arrive.
pub(super) static RELAIS: Relais<crate::streamline::FrameToken> = Relais::neuf();

/// Depuis la dernière ligne du journal : réglages donnés au kit ; sommeils faits par notre fil, leurs µs,
/// le plus long ; fois où le jeu a attendu la fin de l'un d'eux, et ses µs.
static COMPTES: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
const REGLAGES: usize = 0;
const DORMIS: usize = 1;
const DORMI_US: usize = 2;
const PLUS_LONG_US: usize = 3;
const ATTENTES: usize = 4;
const ATTENDU_US: usize = 5;

fn un_prevu() -> bool {
    LES_TROIS.into_iter().any(prevu)
}

/// Les trois essais valent : Reflex passe par le kit de NVIDIA, en Direct3D 12, et DLSS génère des images
/// (ou en est prié). De n'importe quel fil, sans verrou.
pub(crate) fn valent() -> bool {
    crate::streamline::active() && !crate::streamline::c23::requested() && crate::dlssfg::dlss_in_use()
}

/// Ce qui est demandé au pilote quand le mode voulu est `mode` et que les essais `servent`.
fn regle(mode: u8, servent: u32) -> u8 {
    if mode == Mode::Off as u8 {
        return mode;
    }
    let mode = if mode == Mode::On as u8 && servent & ELAN != 0 { Mode::Boost as u8 } else { mode };
    if servent & REPERES != 0 { mode | SANS_REPERES } else { mode }
}

/// [`regle`] pendant ce tour de jeu ; sans essai, `mode` tel quel.
pub(super) fn regler(mode: u8) -> u8 {
    regle(mode, TOUR.load(Relaxed))
}

/// Ce qu'un fil allait donner au pilote (`super::give`), relu derrière le verrou : les essais ont pu
/// changer depuis qu'il l'a lu. Sans essai prévu, tel quel.
pub(super) fn relire(voulu: u8) -> u8 {
    if un_prevu() { wanted_now() } else { voulu }
}

/// Le pilote a bien ce que les essais de ce tour demandent : pour la ligne du menu, qui ne connaît que le
/// mode.
pub(super) fn donne() -> bool {
    TOUR.load(Relaxed) != 0 && GIVEN.load(Relaxed) == wanted_now()
}

/// `donne`, accepté par le kit, est à dire au journal : toujours, sans essai prévu ; sinon une fois
/// chacun, l'alternance en changerait à chaque fenêtre.
pub(super) fn a_dire(donne: u8) -> bool {
    static DITS: AtomicU32 = AtomicU32::new(0);
    if !un_prevu() {
        return true;
    }
    let bit = 1u32 << (donne & (MODE | SANS_REPERES));
    let neuf = DITS.fetch_or(bit, Relaxed) & bit == 0;
    if neuf && donne & SANS_REPERES != 0 {
        tracing::info!("Reflex (HNH, essai `reperes`) : useMarkersToOptimize éteint ; les repères sont donnés comme avant");
    }
    neuf
}

/// Ce qu'il advient du sommeil d'un tour de jeu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Sommeil {
    /// Le fil du jeu le dort, comme sans l'essai.
    #[default]
    Ici,
    /// Il est pour notre fil ([`confier`]).
    Derriere,
    /// Il est déjà dormi : confié au tour d'avant, il vient de finir. Le pilote a donné la place de cette image ; un
    /// second sommeil attendrait celle de la suivante.
    Fait,
}

/// Ce que [`tour`] a fait au début d'un tour de jeu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Tour {
    pub(super) sommeil: Sommeil,
    /// Ce que le jeu a attendu la fin du sommeil d'avant, en µs.
    pub(super) attendu_us: u64,
}

/// Le sommeil du tour qui commence, quand les essais `servent` et qu'au tour d'avant il avait été `confie` à notre fil.
fn du_tour(servent: u32, confie: bool) -> Sommeil {
    if servent & SOMMEIL != 0 {
        Sommeil::Derriere
    } else if confie {
        Sommeil::Fait
    } else {
        Sommeil::Ici
    }
}

/// Au début d'un tour de jeu, sur son fil : attend la fin du sommeil d'avant s'il a été confié, puis
/// décide des essais de ce tour et donne au kit ce qu'ils changent. Rien sans essai prévu.
pub(super) fn tour() -> Tour {
    if !un_prevu() {
        // `LARP_HNH_REFLEX_AVANCE` seul : le sommeil du tour d'avant dure encore si la simulation a été plus courte.
        let attendu_us = if super::hnh_avance::prevue() { finir() } else { 0 };
        return Tour { attendu_us, ..Tour::default() };
    }
    let attendu_us = finir();
    let confie = RELAIS.reprendre();
    let allumes = LES_TROIS.into_iter().filter(|&e| allume(e)).fold(0u32, |r, e| r | 1 << e as u32);
    appliquer(if valent() { allumes & !coupes() } else { 0 });
    let servent = TOUR.load(Relaxed);
    let numero = TOURS.fetch_add(1, Relaxed) + 1;
    for (e, servi) in LES_TROIS.into_iter().zip(&SERVI) {
        if servent >> e as u32 & 1 != 0 {
            servi.store(numero, Relaxed);
        }
    }
    Tour { sommeil: du_tour(servent, confie), attendu_us }
}

/// Attend la fin du sommeil confié à un tour d'avant, s'il dure encore ; rend cette attente, en µs.
fn finir() -> u64 {
    if PERDU.load(Relaxed) || !RELAIS.en_vol() {
        return 0;
    }
    let avant = Instant::now();
    let _note = crate::stall::doing(crate::stall::Doing::ReflexSleep, 0);
    if !RELAIS.attendre(LIMITE) {
        PERDU.store(true, Relaxed);
        couper(SOMMEIL, "un sommeil du pilote ne finit pas");
        super::hnh_avance::couper("un sommeil du pilote ne finit pas");
    }
    let attendu_us = avant.elapsed().as_micros() as u64;
    COMPTES[ATTENTES].fetch_add(1, Relaxed);
    COMPTES[ATTENDU_US].fetch_add(attendu_us, Relaxed);
    attendu_us
}

/// Les essais `voulus` servent à partir de maintenant ; le kit l'apprend avant que ce fil ne continue.
fn appliquer(voulus: u32) {
    if TOUR.load(Relaxed) == voulus {
        return;
    }
    let _un = GIVING.lock().unwrap_or_else(PoisonError::into_inner);
    TOUR.store(voulus, Relaxed);
    let demande = wanted_now();
    if GIVEN.load(Relaxed) == demande {
        return;
    }
    COMPTES[REGLAGES].fetch_add(1, Relaxed);
    give_now(demande);
    let siens = voulus & (REPERES | ELAN);
    if siens != 0 && demande != Mode::Off as u8 && !ACTIVE.load(Relaxed) {
        // Sans mode, plus de sommeil ni de repères : ce tour finit déjà comme sans eux.
        couper(siens, "le kit refuse ce réglage");
        TOUR.store(voulus & !siens, Relaxed);
        give_now(wanted_now());
    }
}

/// Confie le sommeil de l'image `image` à notre fil ; s'il n'est pas là, ce sommeil se fait ici, comme
/// sans l'essai. Faux : le kit l'a refusé.
pub(super) fn confier(image: u64) -> bool {
    let Some(jeton) = crate::streamline::reflex_token(image) else { return false };
    RELAIS.confier(jeton) || crate::streamline::reflex_sleep_with(jeton)
}

/// À appeler avant tout code du jeu, quand l'essai `sommeil` ou `LARP_HNH_REFLEX_AVANCE` est prévu ; une seule fois
/// compte. `economes` : les cœurs où le jeu n'est pas placé (0 : le fil va partout).
pub(crate) fn demarrer(economes: usize) {
    static DEMARRE: AtomicBool = AtomicBool::new(false);
    if DEMARRE.swap(true, Relaxed) {
        return;
    }
    let fil = std::thread::Builder::new().name("larp-reflex-sleep".into()).spawn(move || {
        crate::shadow::recopie::placer(economes);
        RELAIS.servir(|jeton| {
            let avant = Instant::now();
            if !crate::streamline::reflex_sleep_with(jeton) {
                REFUSED.fetch_add(1, Relaxed);
            }
            super::hnh_avance::fini();
            let dormi_us = avant.elapsed().as_micros() as u64;
            COMPTES[DORMIS].fetch_add(1, Relaxed);
            COMPTES[DORMI_US].fetch_add(dormi_us, Relaxed);
            COMPTES[PLUS_LONG_US].fetch_max(dormi_us, Relaxed);
        });
    });
    if let Err(e) = fil {
        tracing::warn!("essais (HNH) : fil du sommeil non créé : {e}");
        couper(SOMMEIL, "aucun fil pour dormir à la place du jeu");
        super::hnh_avance::couper("aucun fil pour dormir à la place du jeu");
    }
}

/// L'état que DLSS-G donne à chaque présentation (`crate::dlssfg`, sur le fil qui présente). Un seul
/// « Reflex not seen » coupe pour de bon les essais qui servent, ou qui servaient juste avant.
pub(crate) fn statut(etat: u32) {
    if etat & REFLEX_PAS_VU != 0 {
        super::hnh_avance::reflex_pas_vu();
    }
    if etat & REFLEX_PAS_VU == 0 || !un_prevu() {
        return;
    }
    let servi = std::array::from_fn(|i| SERVI[i].load(Relaxed));
    let quels = suspects(servi, TOURS.load(Relaxed)) & !coupes();
    if quels != 0 {
        couper(quels, "DLSS-G ne voit plus Reflex");
    }
}

/// Les essais mis en cause au tour `numero`, quand chacun a servi pour la dernière fois au tour `servi`
/// (0 : jamais) : voir [`PROCHES`].
fn suspects(servi: [u64; 3], numero: u64) -> u32 {
    let depuis = |tours: u64| {
        LES_TROIS
            .into_iter()
            .zip(servi)
            .filter(|&(_, n)| n != 0 && numero.saturating_sub(n) <= tours)
            .fold(0u32, |r, (e, _)| r | 1 << e as u32)
    };
    match depuis(PROCHES) {
        0 => depuis(SOUPCON),
        quels => quels,
    }
}

/// La ligne du journal ; rien si aucun de ces essais n'a rien changé depuis la dernière.
pub(super) fn ligne() {
    let c: [u64; 6] = std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed));
    if c == [0; 6] {
        return;
    }
    tracing::info!(
        "Reflex (HNH, essais) : {} réglages donnés au kit ; {} sommeils faits par notre fil, {:.2} ms en moyenne, le \
         plus long {:.1} ; le jeu a attendu {} fois la fin de l'un d'eux, {:.2} ms en moyenne",
        c[REGLAGES],
        c[DORMIS],
        c[DORMI_US] as f64 / 1e3 / c[DORMIS].max(1) as f64,
        c[PLUS_LONG_US] as f64 / 1e3,
        c[ATTENTES],
        c[ATTENDU_US] as f64 / 1e3 / c[ATTENTES].max(1) as f64,
    );
}

/// Le passage de main entre le fil du jeu et celui qui dort pour lui : un sommeil à la fois.
pub(super) struct Relais<T> {
    passage: Mutex<Passage<T>>,
    /// Un sommeil vient d'être confié ; il vient de finir.
    confie: Condvar,
    fini: Condvar,
}

struct Passage<T> {
    /// Le fil est là.
    pret: bool,
    /// Un sommeil est confié et n'est pas fini ; ce que le fil doit donner au kit, tant qu'il ne l'a pas pris.
    en_vol: bool,
    jeton: Option<T>,
    /// Un sommeil a été confié depuis [`Relais::reprendre`], fini ou non.
    confie: bool,
    /// Le fil doit partir (les essais du programme seulement).
    assez: bool,
}

impl<T> Relais<T> {
    const fn neuf() -> Self {
        Self {
            passage: Mutex::new(Passage { pret: false, en_vol: false, jeton: None, confie: false, assez: false }),
            confie: Condvar::new(),
            fini: Condvar::new(),
        }
    }

    fn passage(&self) -> MutexGuard<'_, Passage<T>> {
        self.passage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn en_vol(&self) -> bool {
        self.passage().en_vol
    }

    /// Confie un sommeil. Faux, et rien n'est confié : pas de fil, ou le sommeil d'avant dure encore.
    pub(super) fn confier(&self, jeton: T) -> bool {
        let mut p = self.passage();
        if !p.pret || p.en_vol {
            return false;
        }
        p.en_vol = true;
        p.jeton = Some(jeton);
        p.confie = true;
        drop(p);
        self.confie.notify_one();
        true
    }

    /// Un sommeil a été confié depuis la dernière fois qu'on l'a demandé, fini ou non.
    pub(super) fn reprendre(&self) -> bool {
        std::mem::take(&mut self.passage().confie)
    }

    /// Attend la fin du sommeil confié, `limite` au plus. Faux : il dure encore.
    pub(super) fn attendre(&self, limite: Duration) -> bool {
        let p = self.passage();
        let (p, _) = self.fini.wait_timeout_while(p, limite, |p| p.en_vol).unwrap_or_else(PoisonError::into_inner);
        !p.en_vol
    }

    /// Le fil : `dormir` une fois par sommeil confié.
    fn servir(&self, dormir: impl Fn(T)) {
        let mut p = self.passage();
        p.pret = true;
        loop {
            let jeton = p.jeton.take();
            if let Some(jeton) = jeton {
                drop(p);
                dormir(jeton);
                p = self.passage();
                p.en_vol = false;
                self.fini.notify_one();
            } else if p.assez {
                return;
            } else {
                p = self.confie.wait(p).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

#[cfg(test)]
mod tests;
