//! HNH, 24 déc. 2026 : les structures du lancer de rayons construites derrière le jeu (essai `derriere` de
//! `LARP_HNH_ESSAIS`, ou `LARP_HNH_STRUCTURES_DERRIERE=1` ; coupé par défaut).
//!
//! À chaque image, une étape du jeu demande une vingtaine de fois la construction ou la mise à jour de 16
//! structures au plus. Tout se faisait pendant son appel : attendre que notre traducteur ait rattrapé la liste,
//! trouver les copies des tampons, préparer et écrire les ordres. Dans la partie du 24 décembre, 2,7 ms par
//! image, sur un chemin que l'image attend.
//!
//! Ici l'appel ne fait que ce que lui seul peut faire : lire la demande, qui ne vit que le temps de l'appel, et
//! réserver la place ([`placed`] interroge les réserves du jeu, sous un verrou du jeu). Le reste, un [`Lot`],
//! est écrit à sa place dans la suite des appels de la liste ; le fil qui la traduit le fait en y arrivant,
//! comme il cherche déjà les tampons des dessins, avec les lots que rien n'en sépare et l'aide d'autres fils
//! ([`groupe`]). La carte construit les mêmes structures, au même endroit de la même liste.
//!
//! Restent faits pendant l'appel :
//! - une demande de taille compactée : le jeu la recopie juste après, parfois dans une autre liste (sauf avec
//!   `LARP_HNH_TAILLES_DERRIERE=1`, [`tailles`]) ;
//! - une structure du haut jamais construite, ou dont le tableau d'instances est trop court ([`tableau_pret`]) :
//!   une liste traduite avant le lot la lierait vide, ou avec un tableau qui va changer de place ;
//! - une liste dont les appels ne sont pas écrits.
//!
//! Une structure en route est inscrite ([`EN_ROUTE`]). Ce que le jeu fait ensuite à la même adresse (la
//! reconstruire, la copier, la rendre) attend d'abord qu'elle soit faite, donc trouve ce qu'il aurait trouvé.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::{
    Header, Job, MOST_GEOMETRIES, Range, ReadGeometry, Ready, Refusal, arrays, blocks, current, discard, geom_signature, header,
    needed_size, ordered_scratch_addresses, placed, read, read_geometry, size_job, standing_size,
};
use crate::hnh_chemin::{Chrono, Partie};
use crate::hnh_essais::{Essai, allume};
use groupe::Preparation;

pub(crate) mod groupe;
pub(crate) mod tailles;

/// Comment attendre un lot écrit dans une liste.
pub(crate) trait EnRoute: Send + Sync {
    /// Rend la main quand tout ce que cette liste avait déjà remis à traduire est fait, par ce fil s'il le faut.
    fn attendre(&self);
}

type Routes = BTreeMap<u64, (u64, Arc<dyn EnRoute>)>;

/// Les structures en route, par leur adresse : le numéro du lot qui les fait, et par où l'attendre.
static EN_ROUTE: Mutex<Routes> = Mutex::new(BTreeMap::new());
/// Combien [`EN_ROUTE`] en garde. Zéro presque chaque fois que le jeu touche à une structure : rien à prendre.
static COMBIEN: AtomicUsize = AtomicUsize::new(0);
static NUMEROS: AtomicU64 = AtomicU64::new(1);

fn en_route() -> MutexGuard<'static, Routes> {
    EN_ROUTE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ce qui reste à faire d'une structure une fois l'appel du jeu fini.
struct Reste {
    /// Place prise, et tableau d'instances d'une structure du haut. Ni adresses de tampons, ni mémoire de travail ;
    /// ni tailles si `mise_a_jour`.
    job: Job,
    /// Ses géométries telles que lues pendant l'appel.
    lues: Vec<ReadGeometry>,
    /// Structure du haut : où sont ses instances, dans la mémoire du jeu.
    instances: u64,
    /// Où le jeu a mis sa mémoire de travail.
    travail: u64,
    /// Elle prend la nôtre ([`tailles::dans_la_notre`]) ; celle du jeu reste son repli ([`Job::repli`]).
    la_notre: bool,
    /// Elle met à jour la structure qui était là au moment de l'appel.
    mise_a_jour: bool,
}

/// La fin d'un appel du jeu, à écrire dans sa liste par le fil qui la traduit ([`groupe::Groupe`]).
pub(crate) struct Lot {
    numero: u64,
    /// Ses structures.
    adresses: Vec<u64>,
    /// L'une d'elles est du haut.
    haut: bool,
    preparation: Arc<Preparation>,
    /// Elles sont en route par lui ([`EN_ROUTE`]).
    inscrit: bool,
    /// Écrit dans la liste.
    fait: bool,
    /// Il se fait avant des barrières que le jeu avait écrites avant lui ([`tailles::reunies`]).
    devant: bool,
    /// Appelé quand un fil l'écrit, avec la liste.
    #[cfg(test)]
    temoin: Option<Box<dyn FnOnce(usize) + Send>>,
}

impl Lot {
    /// `travaux` : les mémoires de travail de tout l'appel, triées. Celle d'une structure finit où commence la suivante.
    fn neuf(restes: Vec<Reste>, travaux: Vec<u64>) -> Self {
        Self {
            numero: NUMEROS.fetch_add(1, Relaxed),
            adresses: restes.iter().map(|r| r.job.dest).collect(),
            haut: restes.iter().any(|r| r.job.top),
            preparation: Preparation::neuve(restes, travaux),
            inscrit: false,
            fait: false,
            devant: false,
            #[cfg(test)]
            temoin: None,
        }
    }

    /// Combien de structures.
    fn combien(&self) -> usize {
        self.adresses.len()
    }

    pub(crate) fn haut(&self) -> bool {
        self.haut
    }

    /// Il rejoint, ou non, des lots dont des barrières du jeu le séparent.
    pub(crate) fn passer_devant(&mut self, devant: bool) {
        self.devant = devant;
    }

    /// Ses structures sont en route, par `route`. À dire AVANT de l'écrire dans la liste : dès qu'il y est, un autre
    /// fil peut l'avoir fait.
    pub(crate) fn inscrire(&mut self, route: &Arc<dyn EnRoute>) {
        self.inscrit = true;
        let mut routes = en_route();
        // (ce que ces adresses gardaient, s'il y en avait une, ne se rend pas sous le verrou)
        let avant: Vec<_> = self.adresses.iter().filter_map(|&at| routes.insert(at, (self.numero, route.clone()))).collect();
        COMBIEN.store(routes.len(), Release);
        drop(routes);
        drop(avant);
    }
}

impl Drop for Lot {
    fn drop(&mut self) {
        if !self.fait {
            compter(JETES, 1);
        }
        if !self.inscrit {
            return;
        }
        let mut routes = en_route();
        let finies: Vec<_> = self
            .adresses
            .iter()
            .filter_map(|at| if routes.get(at).is_some_and(|r| r.0 == self.numero) { routes.remove(at) } else { None })
            .collect();
        COMBIEN.store(routes.len(), Release);
        // Un chemin garde sa liste en vie : la dernière à la rendre la ferme, et jamais sous ce verrou.
        drop(routes);
        drop(finies);
    }
}

/// Le tableau d'instances que la structure du haut `dest` a déjà, si elle est construite à son nom et qu'il peut en
/// garder `count` : toute liste qui la lie avant que le lot soit fait lie alors les mêmes adresses qu'après.
fn tableau_pret(dest: u64, count: u32) -> Option<Arc<Range>> {
    let tableau = arrays().get(&dest).filter(|r| r.len >= u64::from(count) * 4).cloned()?;
    let debout = current(dest).filter(|g| g.top && g.gpu == dest)?;
    debout.range.as_ref().is_some_and(|r| r.at == tableau.at).then_some(tableau)
}

/// Une structure de l'appel, lue sans rien changer.
struct Demande {
    dest: u64,
    entete: Header,
    travail: u64,
    tableau: Option<Arc<Range>>,
    /// Où le jeu veut sa taille compactée ([`tailles`]).
    places: Vec<u64>,
}

/// Les structures de l'appel, ou pourquoi il se fait sur place (un des comptes).
fn demandes(count: u64, descs: u64) -> Result<Vec<Demande>, usize> {
    let mut toutes = Vec::with_capacity(count as usize);
    for d in (0..count).map(|i| descs + i * 80) {
        let Some(dest) = read::<u64>(d).filter(|&a| a != 0) else { continue };
        let places = match read::<u32>(d + 0x30) {
            Some(0) => Vec::new(),
            Some(n) if tailles::allume() => tailles::places(d, n, tailles::possedee).ok_or(TAILLE)?,
            _ => return Err(TAILLE),
        };
        let entete = header(d + 8).map_err(|_| ILLISIBLE)?;
        if entete.top {
            crate::shadow::hnh_instances::lues(entete.descs, entete.count);
        }
        let tableau = if entete.top { Some(tableau_pret(dest, entete.count).ok_or(HAUT)?) } else { None };
        toutes.push(Demande { dest, entete, travail: read::<u64>(d + 0x28).unwrap_or(0), tableau, places });
    }
    Ok(toutes)
}

/// Fait de l'appel ce qui ne peut pas attendre, et écrit le reste dans la liste. Faux : rien n'a été fait ni changé,
/// l'appel entier est à faire ici.
pub(super) fn essayer(ready: &Ready, list: usize, count: u64, descs: u64) -> bool {
    // (les relevés de diagnostic lisent la mémoire du jeu pendant l'appel)
    if cfg!(feature = "diagnostics") || !allume(Essai::Derriere) {
        return false;
    }
    let debut = Instant::now();
    let demandes = match demandes(count, descs) {
        Ok(demandes) => demandes,
        Err(pourquoi) => {
            compter(pourquoi, 1);
            return false;
        }
    };
    let travaux: Vec<u64> = (0..count).map(|i| read::<u64>(descs + i * 80 + 0x28).unwrap_or(0)).collect();
    let amd = larp_shader::emit::host_is_amd();
    let mut chrono = Chrono::neuf();
    let mut restes = Vec::with_capacity(demandes.len());
    let mut hauts = 0;
    for Demande { dest, entete, travail, tableau, places } in demandes {
        let mut job = Job::new(dest, &entete);
        let lues = match lire(&entete, ready.empty_gpu) {
            Ok(lues) => lues,
            Err(refus) => {
                refus.count();
                discard(dest);
                continue;
            }
        };
        // Des adresses de remplacement : la signature et la question au pilote ne regardent que s'il y en a une.
        job.geometries = lues.iter().map(|l| l.described.desc).collect();
        job.geom_sig = geom_signature(job.top, job.count, &job.geometries);
        job.array = tableau;
        chrono.borne(Partie::Lecture);
        let debout = standing_size(&job, amd);
        if debout.is_none() {
            size_job(ready, &mut job);
        }
        chrono.borne(Partie::Taille);
        let (besoin, quoi) = needed_size(&job, debout);
        let Some(placement) = placed(dest, besoin, job.top, quoi) else { continue };
        job.placement = placement;
        tailles::promettre(&mut job, places, besoin);
        chrono.borne(Partie::Place);
        hauts += u64::from(job.top);
        restes.push(Reste { job, lues, instances: entete.descs, travail, la_notre: false, mise_a_jour: debout.is_some() });
    }
    if restes.is_empty() {
        return true;
    }
    let demande = restes.iter().any(|r| r.job.case.is_some());
    // (une mise à jour n'a pas encore ses tailles : elle garde la mémoire du jeu)
    let neuves = || restes.iter().filter(|r| !r.mise_a_jour);
    if tailles::dans_la_notre(demande, neuves().map(|r| r.job.scratch_size(false)).sum()) {
        restes.iter_mut().filter(|r| !r.mise_a_jour).for_each(|r| r.la_notre = true);
    }
    let n = restes.len() as u64;
    let lot = Box::new(Lot::neuf(restes, ordered_scratch_addresses(&travaux).into_owned()));
    groupe::confier(&lot.preparation);
    match crate::list::thin_structures(list as crate::object::This, lot) {
        Ok(()) => {
            for (quoi, combien) in [(LOTS, 1), (STRUCTURES, n), (HAUTS, hauts), (LOTS_NS, debut.elapsed().as_nanos() as u64)] {
                compter(quoi, combien);
            }
        }
        Err(lot) => {
            compter(LISTE, 1);
            groupe::ecrire(vec![lot], list);
        }
    }
    true
}

/// Les géométries d'une structure du bas, telles que le jeu les décrit en ce moment.
fn lire(entete: &Header, remplacante: u64) -> Result<Vec<ReadGeometry>, Refusal> {
    if entete.top {
        return Ok(Vec::new());
    }
    (0..u64::from(entete.count.min(MOST_GEOMETRIES))).map(|i| read_geometry(entete.descs + i * 56, remplacante)).collect()
}

/// Rend la main quand aucune des structures de `adresses` n'est en route.
pub(crate) fn attendre(adresses: impl IntoIterator<Item = u64>) {
    if COMBIEN.load(Acquire) == 0 {
        return;
    }
    for at in adresses {
        attendre_que_parte(at, |routes| routes.get(&at).map(|r| r.1.clone()));
    }
}

/// Le jeu rend ce qu'il a à `at` : une structure de sa réserve, `seule`, ou un bloc entier et tout ce qui y est. La
/// réserve a l'adresse de la première structure qu'elle donne : rendre celle-là n'attend pas toutes les autres.
pub(super) fn attendre_liberation(at: u64, seule: bool) {
    if COMBIEN.load(Acquire) == 0 {
        return;
    }
    let len = if seule { 1 } else { blocks().by_gpu.get(&at).map_or(1, |b| b.len.max(1)) };
    attendre_que_parte(at, |routes| routes.range(at..at.saturating_add(len)).next().map(|(_, r)| r.1.clone()));
}

fn attendre_que_parte(at: u64, route: impl Fn(&Routes) -> Option<Arc<dyn EnRoute>>) {
    let en_reste = || route(&en_route());
    let Some(mut premiere) = en_reste() else { return };
    // Ce fil récrit une table que le traducteur attend peut-être pour lire : l'attendre d'ici ne finirait pas.
    if crate::list::tables_rewriting() {
        compter(SANS_ATTENDRE, 1);
        return;
    }
    // (dite par le veilleur si plus aucune image ne vient)
    let _attend = crate::stall::doing(crate::stall::Doing::StructureWait, at);
    let debut = Instant::now();
    loop {
        premiere.attendre();
        let Some(encore) = en_reste() else { break };
        // Inscrite mais pas encore remise : son fil est entre les deux.
        std::thread::yield_now();
        premiere = encore;
    }
    let ns = debut.elapsed().as_nanos() as u64;
    compter(ATTENTES, 1);
    compter(ATTENTES_NS, ns);
    compter_le_plus_grand(ATTENTES_MAX, ns);
}

/// Un appel fait en entier sur le fil du jeu : son temps, pour le comparer à [`LOTS_NS`].
pub(super) fn sur_place(duree: Duration) {
    compter(ICI, 1);
    compter(ICI_NS, duree.as_nanos() as u64);
}

/// Depuis la dernière ligne du journal.
static COMPTES: [AtomicU64; 26] = [const { AtomicU64::new(0) }; 26];
/// Lots écrits, leurs structures, celles du haut parmi elles, et leur temps sur le fil du jeu.
const LOTS: usize = 0;
const STRUCTURES: usize = 1;
const HAUTS: usize = 2;
const LOTS_NS: usize = 3;
/// Lots écrits par les fils qui traduisent les listes, leur temps, et le plus long passage d'un seul tenant.
const FAITS: usize = 4;
const FAITS_NS: usize = 5;
const FAITS_MAX: usize = 6;
/// Appels entiers sur le fil du jeu, essai coupé ou non, et leur temps.
const ICI: usize = 7;
const ICI_NS: usize = 8;
/// Pourquoi, essai allumé.
const TAILLE: usize = 9;
const HAUT: usize = 10;
const ILLISIBLE: usize = 11;
const LISTE: usize = 12;
/// Attentes d'une structure en route, leur temps, la plus longue ; celles qu'on ne pouvait pas attendre.
const ATTENTES: usize = 13;
const ATTENTES_NS: usize = 14;
const ATTENTES_MAX: usize = 15;
const SANS_ATTENDRE: usize = 16;
/// Lots jetés avec leur liste, que le jeu n'a pas envoyée.
const JETES: usize = 17;
/// Les ordres que ces lots ont faits, et les structures du plus gros.
const ORDRES: usize = 18;
const ORDRE_MAX: usize = 19;
/// Lots préparés par les fils d'aide, leur temps, et celui qu'on a passé à les attendre.
const AIDES: usize = 20;
const AIDES_NS: usize = 21;
const ATTENDU_NS: usize = 22;
/// Tailles compactées promises pendant l'appel ([`tailles`]), et recopies du jeu qui ont trouvé la leur.
const PROMISES: usize = 23;
const RECOPIES: usize = 24;
/// Lots qui ont rejoint ceux d'avant par-dessus des barrières du jeu ([`tailles::reunies`]).
const DEVANT: usize = 25;

#[inline]
fn compter(ou: usize, n: u64) {
    COMPTES[ou].fetch_add(n, Relaxed);
}

#[inline]
fn compter_le_plus_grand(ou: usize, n: u64) {
    COMPTES[ou].fetch_max(n, Relaxed);
}

/// La ligne du journal, par image, depuis la dernière.
pub(crate) fn ligne(images: f64) {
    if let Some(texte) = texte(std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed)), images) {
        tracing::info!("{texte}");
    }
}

/// Rien si aucun lot n'est passé derrière et que rien n'a été refusé.
fn texte(c: [u64; COMPTES.len()], images: f64) -> Option<String> {
    if c.iter().enumerate().all(|(i, &n)| n == 0 || i == ICI || i == ICI_NS) {
        return None;
    }
    let par = |n: u64| n as f64 / images;
    let ms = |ns: u64| ns as f64 / 1e6;
    let us_par = |ns: u64, n: u64| ns as f64 / 1e3 / n.max(1) as f64;
    // (rien de plus dans la ligne sans `LARP_HNH_TAILLES_DERRIERE`)
    let tailles = if c[PROMISES] + c[RECOPIES] == 0 {
        String::new()
    } else {
        format!(
            " ; tailles compactées promises pendant l'appel {}, recopiées {}, appels réunis aux précédents {}",
            c[PROMISES], c[RECOPIES], c[DEVANT]
        )
    };
    Some(format!(
        "structures du lancer de rayons construites derrière le jeu (HNH, derriere), par image : {:.1} appels, {:.0} structures \
         ({:.1} du haut) ; sur le fil du jeu {:.3} ms ({:.0} µs l'appel), sur ceux de leurs listes {:.3} ms en {:.1} ordres (le \
         plus gros {} structures, le plus long passage {:.2} ms), par les fils d'aide {:.1} appels préparés en {:.3} ms, attendus \
         {:.3} ms ; \
         appels entiers sur le fil du jeu {:.1}, {:.3} ms ({:.0} µs), dont essai allumé : taille demandée {}, structure du haut \
         neuve {}, demande illisible {}, liste pas écrite {} ; attentes d'une structure en route {} ({:.3} ms en tout, la plus \
         longue {:.2}), impossibles {} ; lots jetés {}{tailles}",
        par(c[LOTS]),
        par(c[STRUCTURES]),
        par(c[HAUTS]),
        ms(c[LOTS_NS]) / images,
        us_par(c[LOTS_NS], c[LOTS]),
        ms(c[FAITS_NS]) / images,
        par(c[ORDRES]),
        c[ORDRE_MAX],
        ms(c[FAITS_MAX]),
        par(c[AIDES]),
        ms(c[AIDES_NS]) / images,
        ms(c[ATTENDU_NS]) / images,
        par(c[ICI]),
        ms(c[ICI_NS]) / images,
        us_par(c[ICI_NS], c[ICI]),
        c[TAILLE],
        c[HAUT],
        c[ILLISIBLE],
        c[LISTE],
        c[ATTENTES],
        ms(c[ATTENTES_NS]),
        ms(c[ATTENTES_MAX]),
        c[SANS_ATTENDRE],
        c[JETES],
    ))
}

#[cfg(test)]
pub(crate) mod tests;
