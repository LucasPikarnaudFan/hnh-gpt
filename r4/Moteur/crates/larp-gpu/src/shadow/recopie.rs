//! HNH, 24 déc. 2026 : la recopie d'une grosse table du jeu faite par d'autres fils (essai `copie`
//! de `LARP_HNH_ESSAIS`, ou `LARP_HNH_COPIE_DEPORTEE=1` ; coupé par défaut, et sans objet sans
//! `LARP_OBJECT_DIRECT=1`).
//!
//! Quand le jeu referme une table qu'il vient de remplir, [`super::objdirect`] la recopie tout
//! entière vers la mémoire de la carte, sur le fil du jeu. Dans la partie du 24 décembre, une
//! seule de ces recopies par image prend 1,3 ms à la phase qui retient l'image (13,5 % d'elle).
//!
//! Ici ce fil ne fait que la réserver, comme avant : même verrou, même refus, même époque. Deux
//! fils à nous, sur les cœurs économes, écrivent les octets par morceaux. La carte ne voit jamais
//! une table à moitié écrite : l'envoi attend toutes les écritures de son époque
//! (`heapfeed::cut`), et finit lui-même celles que personne n'a commencées.
//!
//! Les octets sont les mêmes tant que la table ne change pas avant la fin de sa recopie. Qui va
//! écrire dans des octets du jeu, ou les rendre, finit donc d'abord les recopies qui les lisent
//! ([`finir_dans`]), en écrivant ce qui n'est pas commencé. Elles sont cherchées par adresse : la
//! table peut avoir changé d'état entre-temps, ses octets non.
//! - le jeu ouvre une fenêtre d'écriture (`crate::wcheap::locked`, avant qu'il ait l'adresse) ;
//! - la couche va y écrire, ou une liste de la carte (`crate::bufobj::layer_writes`,
//!   `crate::bufobj::destination`) ;
//! - Windows va y écrire, un fichier lu par exemple (`crate::watch::kernel_write_begins`) ;
//! - le jeu libère la table, ou la mémoire où elle est ([`super::let_go_object`],
//!   `crate::wcdemand::freeing`) ;
//! - une autre recopie de la même table commence ([`super::objdirect`]).

use std::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst},
};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

use super::Shadow;

/// Une table plus petite est écrite par le fil du jeu : la confier coûterait autant.
const MINI: usize = 256 << 10;
/// Ce qu'un fil prend à la fois (~25 us) : personne n'attend plus que ça derrière un autre.
const MORCEAU: usize = 256 << 10;
/// Les fils d'aide.
const FILS: usize = 2;
/// Tours d'attente avant de dormir : un morceau.
const TOURS: u32 = 1_000;

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Qui attend une recopie, pour le compte.
#[derive(Clone, Copy)]
enum Qui {
    /// Qui va changer la table ou la rendre : un fil du jeu, presque toujours.
    Jeu = 0,
    /// L'envoi à la carte.
    Envoi = 1,
}

/// Depuis la dernière ligne : recopies confiées et leurs octets ; morceaux écrits par les fils
/// d'aide, par le jeu, par l'envoi ; attentes du jeu et leurs ns, de l'envoi et leurs ns ; tables
/// assez grosses laissées au jeu, parce que hors de son tas.
static COMPTES: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
const CONFIEES: usize = 0;
const OCTETS: usize = 1;
const PAR_AIDE: usize = 2;
const PAR_QUI: usize = 3;
const ATTENTES: usize = 5;
const HORS: usize = 9;

/// Une recopie confiée, que plusieurs fils se partagent par morceaux.
struct Recopie {
    /// Les octets du jeu, et la mémoire de la carte où ils vont.
    de: usize,
    vers: usize,
    octets: usize,
    /// L'époque des écritures que l'envoi attend (`heapfeed::direct_write_enter`).
    epoque: u64,
    /// Le prochain morceau à prendre, et ceux qui ne sont pas encore écrits.
    prochain: AtomicUsize,
    restent: AtomicUsize,
    /// 1 : finie. On dort dessus, et `dorment` dit si quelqu'un y dort.
    finie: AtomicU32,
    dorment: AtomicU32,
    /// Garde en vie la mémoire de la carte jusqu'au dernier octet (rien dans les essais).
    copie: Mutex<Option<Arc<Shadow>>>,
}

/// Les recopies pas encore finies. Tenu un instant, jamais pendant qu'on écrit ou qu'on attend.
static EN_COURS: Mutex<Vec<Arc<Recopie>>> = Mutex::new(Vec::new());
/// Combien : sans aucune, personne ne prend le verrou.
static COMBIEN: AtomicUsize = AtomicUsize::new(0);
static REVEIL: Condvar = Condvar::new();
/// Les fils d'aide qui tournent : sans eux, rien n'est confié.
static PRETS: AtomicUsize = AtomicUsize::new(0);

impl Recopie {
    fn morceaux(&self) -> usize {
        self.octets.div_ceil(MORCEAU)
    }

    /// Un morceau au moins n'est pris par personne.
    fn a_prendre(&self) -> bool {
        self.prochain.load(Relaxed) < self.morceaux()
    }

    /// Écrit les morceaux que personne n'a pris ; combien.
    fn aider(self: &Arc<Self>) -> u64 {
        let mut faits = 0;
        while self.a_prendre() {
            let k = self.prochain.fetch_add(1, Relaxed);
            if k >= self.morceaux() {
                break;
            }
            let debut = k * MORCEAU;
            let n = MORCEAU.min(self.octets - debut);
            // SAFETY: la mémoire de la carte où cette copie est écrite, `octets` au moins, que
            // `copie` garde en vie tant que `restent` compte ce morceau ; chaque morceau n'a qu'un
            // écrivain, et une autre recopie de la même table attend la fin de celle-ci.
            let vers = unsafe { std::slice::from_raw_parts_mut((self.vers + debut) as *mut u8, n) };
            // Des octets du jeu qu'on ne peut pas lire valent zéro, comme dans `write_object`.
            if !crate::host::read_title((self.de + debut) as *const u8, vers) {
                vers.fill(0);
            }
            // Ce fil a écrit dans la mémoire de la carte : c'est à lui de vider ses tampons.
            vider();
            faits += 1;
            if self.restent.fetch_sub(1, AcqRel) == 1 {
                self.finir();
            }
        }
        faits
    }

    /// Le dernier morceau est écrit : plus rien ne lit la table, et l'envoi peut partir.
    fn finir(self: &Arc<Self>) {
        {
            let mut en_cours = verrou(&EN_COURS);
            en_cours.retain(|r| !Arc::ptr_eq(r, self));
            COMBIEN.store(en_cours.len(), Release);
        }
        crate::heapfeed::direct_write_done(self.epoque, 1);
        self.finie.store(1, SeqCst);
        if self.dorment.load(SeqCst) != 0 {
            crate::fence::wake_address(self.finie.as_ptr().cast_const().cast());
        }
        // En dernier : rendre la copie peut prendre du temps au pilote, et plus personne n'attend.
        let copie = verrou(&self.copie).take();
        drop(copie);
    }

    /// La finit : ce que personne n'a pris ici même, puis attend ceux qui en écrivent encore.
    fn achever(self: &Arc<Self>, qui: Qui) {
        let depuis = Instant::now();
        COMPTES[PAR_QUI + qui as usize].fetch_add(self.aider(), Relaxed);
        self.attendre();
        let i = ATTENTES + 2 * qui as usize;
        COMPTES[i].fetch_add(1, Relaxed);
        COMPTES[i + 1].fetch_add(depuis.elapsed().as_nanos() as u64, Relaxed);
    }

    fn attendre(&self) {
        for _ in 0..TOURS {
            if self.finie.load(Acquire) != 0 {
                return;
            }
            std::hint::spin_loop();
        }
        // Inscrit avant de relire : ou le dernier écrivain voit l'inscription et réveille, ou
        // cette lecture voit la fin.
        self.dorment.fetch_add(1, SeqCst);
        while self.finie.load(SeqCst) == 0 {
            // SAFETY: deux nombres vivants de la même taille. Une ms au plus : un réveil perdu ne
            // coûte que ça.
            unsafe {
                crate::fence::wait_on_address(self.finie.as_ptr().cast_const().cast(), (&raw const PAS_FINIE).cast(), 4, 1)
            };
        }
        self.dorment.fetch_sub(1, SeqCst);
    }
}

static PAS_FINIE: u32 = 0;

fn vider() {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: `SFENCE` n'ordonne que les écritures de ce fil, et ne touche aucune mémoire.
    unsafe {
        std::arch::x86_64::_mm_sfence()
    };
    #[cfg(not(target_arch = "x86_64"))]
    std::sync::atomic::fence(SeqCst);
}

/// Une recopie au moins est confiée et pas finie.
pub(crate) fn en_cours() -> bool {
    COMBIEN.load(Acquire) != 0
}

/// Les octets `[debut, debut + octets)` du jeu vont changer, ou être rendus : au retour, plus aucun
/// fil d'aide n'en lit un seul. Une lecture quand rien n'est confié.
#[inline]
pub(crate) fn finir_dans(debut: usize, octets: usize) {
    if en_cours() {
        achever(|r| r.de < debut.saturating_add(octets) && debut < r.de + r.octets, Qui::Jeu);
    }
}

/// L'envoi va attendre les écritures jusqu'à `epoque` : il finit d'abord les recopies confiées
/// qui en sont. Celles d'après ne le regardent pas.
pub(crate) fn finir_jusqu_a(epoque: u64) {
    if en_cours() {
        achever(|r| r.epoque <= epoque, Qui::Envoi);
    }
}

/// Une recopie finie n'est plus dans la file quand [`Recopie::achever`] rend la main : cette boucle
/// ne la retrouve pas.
#[cold]
fn achever(lesquelles: impl Fn(&Recopie) -> bool, qui: Qui) {
    loop {
        let r = verrou(&EN_COURS).iter().find(|r| lesquelles(r)).cloned();
        let Some(r) = r else { return };
        r.achever(qui);
    }
}

/// La recopie des `octets` du jeu à `debut` est à confier.
pub(super) fn a_confier(debut: usize, octets: usize) -> bool {
    convient(debut, octets, crate::hnh_essais::allume(crate::hnh_essais::Essai::Copie))
}

/// L'essai allumé, une table assez grosse, des fils pour la recopier, et des octets qui restent
/// lisibles quoi que fasse le jeu ensuite.
fn convient(debut: usize, octets: usize, allume: bool) -> bool {
    if octets < MINI || !allume || PRETS.load(Acquire) == 0 {
        return false;
    }
    let dedans = crate::regions::in_committed_heap(debut, octets);
    if !dedans {
        COMPTES[HORS].fetch_add(1, Relaxed);
    }
    dedans
}

/// Confie aux fils d'aide la recopie des `octets` du jeu à `de` vers `vers`, comptée dans `epoque`,
/// que la fin de la recopie rend (`direct_write_done`). L'appelant tient le verrou de la copie
/// (`objdirect::Direct::lock`) et a attendu la recopie d'avant : une seule à la fois par table.
///
/// # Safety
/// `vers` est la mémoire de la carte où le processeur écrit `copie`, longue d'au moins `octets`,
/// et que `copie` garde en vie.
pub(super) unsafe fn confier(de: usize, octets: usize, copie: Option<Arc<Shadow>>, vers: usize, epoque: u64) {
    let r = Arc::new(Recopie {
        de,
        vers,
        octets,
        epoque,
        prochain: AtomicUsize::new(0),
        restent: AtomicUsize::new(octets.div_ceil(MORCEAU)),
        finie: AtomicU32::new(0),
        dorment: AtomicU32::new(0),
        copie: Mutex::new(copie),
    });
    COMPTES[CONFIEES].fetch_add(1, Relaxed);
    COMPTES[OCTETS].fetch_add(octets as u64, Relaxed);
    {
        let mut en_cours = verrou(&EN_COURS);
        en_cours.push(r);
        COMBIEN.store(en_cours.len(), Release);
    }
    // Un seul fil suffit pour quelques morceaux.
    if octets > 4 * MORCEAU { REVEIL.notify_all() } else { REVEIL.notify_one() }
}

/// Un fil d'aide : écrit ce que personne n'a pris, tant que `continuer`.
fn travailler(continuer: impl Fn() -> bool) {
    let mut en_cours = verrou(&EN_COURS);
    while continuer() {
        match en_cours.iter().find(|r| r.a_prendre()).cloned() {
            Some(r) => {
                drop(en_cours);
                COMPTES[PAR_AIDE].fetch_add(r.aider(), Relaxed);
                drop(r);
                en_cours = verrou(&EN_COURS);
            }
            None => en_cours = REVEIL.wait(en_cours).unwrap_or_else(|e| e.into_inner()),
        }
    }
}

/// À appeler une fois, quand l'essai `copie` est prévu. `economes` : les cœurs où le jeu n'est pas
/// placé (0 : les fils d'aide vont partout).
pub(crate) fn demarrer(economes: usize) {
    if !crate::bufobj::direct_wanted() {
        tracing::warn!("essais (HNH) : `copie` est sans objet sans LARP_OBJECT_DIRECT=1");
        return;
    }
    for k in 0..FILS {
        let fil = std::thread::Builder::new().name(format!("hnh-copie-{k}")).spawn(move || {
            placer(economes);
            PRETS.fetch_add(1, Release);
            travailler(|| true);
        });
        if let Err(e) = fil {
            tracing::warn!("essais (HNH) : fil de recopie non créé : {e}");
        }
    }
}

/// Sur les cœurs économes, devant tout le monde : ils ne travaillent qu'une ms par image, et
/// l'envoi peut les attendre.
pub(crate) fn placer(economes: usize) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadAffinityMask, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    };
    crate::host::disable_thread_power_throttling();
    // SAFETY: le fil courant ; des cœurs de ce programme.
    unsafe {
        if economes != 0 {
            SetThreadAffinityMask(GetCurrentThread(), economes);
        }
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    }
}

/// La ligne du journal, par image, depuis la dernière ; rien si aucune recopie n'a été confiée.
pub(super) fn ligne(images: f64) {
    let c: [u64; 10] = std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed));
    if c[CONFIEES] == 0 && c[HORS] == 0 {
        return;
    }
    let par = |n: u64| n as f64 / images;
    tracing::info!(
        "tables du jeu recopiées par d'autres fils (HNH, copie), par image : {:.1} ({:.2} Mo) ; morceaux écrits par \
         eux {:.1}, par le jeu {:.2}, par l'envoi {:.2} ; attendues par le jeu {:.2} fois ({:.3} ms), par l'envoi {:.2} \
         fois ({:.3} ms) ; grosses laissées au jeu, hors de son tas : {:.2}",
        par(c[CONFIEES]),
        par(c[OCTETS]) / 1e6,
        par(c[PAR_AIDE]),
        par(c[PAR_QUI]),
        par(c[PAR_QUI + 1]),
        par(c[ATTENTES]),
        par(c[ATTENTES + 1]) / 1e6,
        par(c[ATTENTES + 2]),
        par(c[ATTENTES + 3]) / 1e6,
        par(c[HORS]),
    );
}

#[cfg(test)]
pub(crate) mod tests;
