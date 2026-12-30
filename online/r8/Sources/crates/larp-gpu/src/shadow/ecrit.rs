//! HNH, 29 déc. 2026 : une table que le jeu referme n'est renvoyée à la carte que jusqu'où il vient d'écrire
//! (`LARP_HNH_COPIE_ECRITE=1`, coupé par défaut, et sans objet sans `LARP_OBJECT_DIRECT=1` ; `=mesure` : une tranche d'images sur
//! deux, pour comparer).
//!
//! L'étape des structures de rayons tient l'image à elle seule. À chaque image elle ouvre des tables faites pour le pire
//! cas (une de 65 536 places de 48 octets, une de 8 192 de 68…), n'en remplit que le début, et les referme : la couche recopiait
//! alors la table ENTIÈRE, 0,37 ms par image sur le fil du jeu pour les trois tables d'ici (147 images légères du 28 déc.). Le
//! reste de la table n'a pas bougé depuis la recopie d'avant : le renvoyer écrit les mêmes octets par-dessus eux-mêmes.
//!
//! Qui sait jusqu'où le jeu a écrit : son programme, lu à trois endroits de cette étape (`apps/larp/src/hooks.rs`,
//! `written_tables`), qui le dit juste avant la fermeture ([`dire`]). Une fermeture dont personne n'a rien dit envoie tout.
//! Les tableaux d'instances n'en sont pas : la carte y écrit aussi, ce sont des tampons « pris », sans copie écrite sur place.
//!
//! La carte a les mêmes octets qu'avant, parce qu'une copie n'est envoyée en partie que si l'on sait que le reste de la table y
//! est déjà ([`Entiere`]) : elle est partie entière une fois, et depuis, chaque fermeture a envoyé au moins ce qu'elle
//! disait. Une fermeture sans rien de dit, une page illisible, une place de recopie introuvable : la suivante est entière.
//! Et toutes les [`REPRISE`] fermetures en partie, une entière repart quand même : si la lecture du programme avait manqué
//! une écriture, elle ne durerait que deux ou trois secondes (le jeu a deux ou trois exemplaires de chaque table, un par image).
//!
//! Un seul cas où la carte n'a pas les octets d'avant : la mémoire du jeu ne se lit pas alors que la recopie passe par la file.
//! L'ancien chemin mettait des zéros partout, celui-ci au début seulement ; la fermeture suivante est entière.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::time::{Duration, Instant};

/// Fermetures en partie de suite avant d'en refaire une entière.
const REPRISE: u32 = 32;
/// Les octets partent par lignes entières.
const LIGNE: usize = 64;

thread_local! {
    /// Ce que le jeu vient d'écrire dans une table ouverte par ce fil : où elle commence, et combien d'octets depuis là. Zéro :
    /// rien n'est dit.
    static DIT: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// Depuis la dernière ligne du journal : fermetures envoyées en partie, leurs octets, ceux de leurs tables entières ; fermetures
/// dites et envoyées entières quand même ; ce qui était dit d'une autre table, ou de plus que la table (jamais, si le programme du
/// jeu est bien lu).
static COMPTES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reglage {
    Coupe,
    Allume,
    /// Allumé une tranche d'images sur deux.
    Mesure,
}

fn lire_reglage(texte: Option<&str>) -> Reglage {
    match texte.map(str::trim) {
        Some("1") => Reglage::Allume,
        Some("mesure") => Reglage::Mesure,
        _ => Reglage::Coupe,
    }
}

fn reglage() -> Reglage {
    static LU: OnceLock<Reglage> = OnceLock::new();
    *LU.get_or_init(|| lire_reglage(std::env::var("LARP_HNH_COPIE_ECRITE").ok().as_deref()))
}

/// Les tables partent en partie, en ce moment ([`etape`] le dit).
static ALLUMEE: AtomicBool = AtomicBool::new(false);

/// Le réglage est mis : ses points d'entrée dans le jeu sont à poser.
pub fn demandee() -> bool {
    reglage() != Reglage::Coupe
}

/// Le jeu a écrit `octets` octets à partir de `debut` dans la table qu'il y a ouverte, et rien de plus loin. Vaut pour la prochaine
/// fermeture de ce fil, et pour elle seule.
pub fn dire(debut: usize, octets: usize) {
    DIT.set((debut, octets));
}

/// Une fermeture est en cours : ce qui a été dit s'oublie à la fin.
pub(crate) struct Fermeture(());

pub(crate) fn fermeture() -> Option<Fermeture> {
    (demandee() || ALLUMEE.load(Relaxed)).then_some(Fermeture(()))
}

impl Drop for Fermeture {
    fn drop(&mut self) {
        DIT.set((0, 0));
    }
}

/// Ce qu'on sait de la copie d'une table : 0, peut-être pas tous ses octets ; sinon, tous, et une de moins que le nombre de
/// fermetures envoyées en partie depuis la dernière entière.
pub(super) struct Entiere(AtomicU32);

impl Entiere {
    pub(super) const fn new() -> Entiere {
        Entiere(AtomicU32::new(0))
    }

    /// Toute la table vient de partir ; `lue` : ses octets ont pu être lus.
    pub(super) fn refaite(&self, lue: bool) {
        self.0.store(u32::from(lue), Release);
    }

    /// Combien d'octets de la table de `len` octets à `debut` cette fermeture envoie, si ce n'est pas tous.
    pub(super) fn partie(&self, debut: usize, len: usize) -> Option<usize> {
        if !ALLUMEE.load(Relaxed) {
            return None;
        }
        let (ou, octets) = DIT.get();
        if ou == 0 {
            return None;
        }
        if ou != debut || octets > len {
            COMPTES[4].fetch_add(1, Relaxed);
            return None;
        }
        // Une ligne au moins : la recopie en file n'aime pas zéro.
        let part = octets.max(1).next_multiple_of(LIGNE);
        if part >= len {
            return None;
        }
        if !(1..=REPRISE).contains(&self.0.load(Acquire)) {
            COMPTES[3].fetch_add(1, Relaxed);
            return None;
        }
        Some(part)
    }

    /// `part` octets d'une table de `len` sont partis. Si un autre fil a entre-temps perdu une fermeture de la même table, elle
    /// reste perdue.
    pub(super) fn en_partie(&self, part: usize, len: usize) {
        let _ = self.0.fetch_update(Release, Relaxed, |n| (n != 0).then(|| n.saturating_add(1)));
        COMPTES[0].fetch_add(1, Relaxed);
        COMPTES[1].fetch_add(part as u64, Relaxed);
        COMPTES[2].fetch_add(len as u64, Relaxed);
    }

    /// La table de `len` octets part par la file des recopies (la carte lit encore sa copie), `part` octets ou tous ; `lue` : ils
    /// ont pu être lus, sinon des zéros partent.
    pub(super) fn en_file(&self, part: Option<usize>, len: usize, lue: bool) {
        match part {
            Some(part) if lue => self.en_partie(part, len),
            _ => self.refaite(lue && part.is_none()),
        }
    }
}

/// La table de `carte.len()` octets à `debut` est refermée : ses octets, lus par `lire`, vont dans `carte`, sa copie ; `part` : ce
/// qu'[`Entiere::partie`] en a dit. Combien y vont.
///
/// `lire` rend faux quand une page ne se lit pas : la table entière repart alors, zéro partout si elle ne se lit toujours pas, comme
/// avant.
pub(super) fn refermer(
    entiere: &Entiere,
    part: Option<usize>,
    debut: usize,
    carte: &mut [u8],
    lire: impl Fn(usize, &mut [u8]) -> bool,
) -> usize {
    let len = carte.len();
    if let Some(part) = part
        && lire(debut, &mut carte[..part])
    {
        entiere.en_partie(part, len);
        return part;
    }
    let lue = lire(debut, carte);
    if !lue {
        carte.fill(0);
    }
    entiere.refaite(lue);
    len
}

/// Images de suite dans le même état, avec `=mesure` : le double de `LARP_HNH_AVANCE_RAYONS=mesure`, pour que les deux se mesurent
/// dans la même partie.
const TRANCHE: u64 = 64;
/// Images entre deux lignes de mesure.
const BILAN: u64 = 4096;
/// Un vingtième de milliseconde par case, jusqu'à 40 ms.
const CASES: usize = 800;
type Durees = [AtomicU32; CASES];
/// L'étape sans, avec.
static DUREES: [Durees; 2] = [const { [const { AtomicU32::new(0) }; CASES] }; 2];

/// L'état de l'image `n`, et si sa durée compte : la première d'une tranche est à cheval.
fn etat(reglage: Reglage, n: u64) -> (bool, bool) {
    match reglage {
        Reglage::Coupe => (false, false),
        Reglage::Allume => (true, true),
        Reglage::Mesure => (n / TRANCHE % 2 == 1, !n.is_multiple_of(TRANCHE)),
    }
}

fn case(duree: Duration) -> usize {
    (duree.as_micros() / 50).min(CASES as u128 - 1) as usize
}

/// Combien de durées, et leur milieu en ms ; les cases sont vidées.
fn milieu(durees: &Durees) -> (u32, f64) {
    let v: Vec<u32> = durees.iter().map(|d| d.swap(0, Relaxed)).collect();
    let n: u32 = v.iter().sum();
    let mut reste = n / 2;
    let k = v.iter().position(|&d| d > reste || { reste -= d; false });
    (n, k.map_or(0.0, |k| (k as f64 + 0.5) * 0.05))
}

/// `faire`, l'étape 78 d'une image, sur le fil du jeu : allume ou coupe pour elle, et note combien elle dure.
pub fn etape<R>(faire: impl FnOnce() -> R) -> R {
    static IMAGES: AtomicU64 = AtomicU64::new(0);
    let n = IMAGES.fetch_add(1, Relaxed);
    let (avec, compte) = etat(reglage(), n);
    ALLUMEE.store(avec, Relaxed);
    let debut = Instant::now();
    let r = faire();
    if compte {
        DUREES[usize::from(avec)][case(debut.elapsed())].fetch_add(1, Relaxed);
    }
    if n % BILAN == BILAN - 1 {
        let [(sans, m_sans), (avec, m_avec)] = [0, 1].map(|k| milieu(&DUREES[k]));
        tracing::info!(
            "tables envoyées jusqu'où le jeu a écrit (HNH, LARP_HNH_COPIE_ECRITE) : étape 78, milieu {m_avec:.2} ms avec ({avec} \
             images), {m_sans:.2} ms sans ({sans} images)"
        );
    }
    r
}

/// La ligne du journal, par image, depuis la dernière ; rien si rien n'a été dit.
pub(super) fn ligne(images: f64) {
    let c: [u64; 5] = std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed));
    if c[0] + c[3] + c[4] == 0 {
        return;
    }
    let par = |n: u64| n as f64 / images;
    tracing::info!(
        "tables du jeu envoyées jusqu'où il a écrit (HNH, LARP_HNH_COPIE_ECRITE), par image : {:.1} ({:.3} Mo au lieu de {:.2}) ; entières \
         quand même, la première fois ou à la reprise : {:.2} ; dites d'une autre table : {:.2}",
        par(c[0]),
        par(c[1]) / 1e6,
        par(c[2]) / 1e6,
        par(c[3]),
        par(c[4]),
    );
}

#[cfg(test)]
mod tests;
