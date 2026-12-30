//! HNH, 26 déc. 2026 : les lots qui se suivent partent ensemble, préparés par plusieurs fils ([`super`]).
//!
//! Seul, un lot coûte à nos fils 1,7 fois ce qu'il coûtait au jeu (au banc 98 µs contre 57 : ils ont les cœurs
//! économes). Le jeu en demande une vingtaine à la suite : sa liste était prête plus tard qu'avant. Deux choses le
//! rattrapent.
//!
//! - Chercher les tampons, les tailles et la mémoire de travail n'a pas besoin de la liste : le premier fil libre le
//!   fait dès que l'appel du jeu est fini ([`Preparation`]), un fil d'aide ou celui qui traduit la liste.
//! - Les lots que rien ne sépare dans la liste forment un [`Groupe`] : quand ce fil est libre, tous ceux qui sont prêts
//!   partent en un seul ordre. C'est aussi du temps de carte : elle se vide entre deux ordres, par nos barrières. Le
//!   jeu n'en demande pas : entre deux appels il n'écrit rien, et une barrière seulement quand sa mémoire de travail est
//!   pleine. Ces structures ne dépendent donc pas les unes des autres.
//!
//! Une structure du haut part seule, après les lots d'avant : elle lit où sont celles du bas une fois publiées.
//!
//! La préparation ne change rien à ce que la couche sait des structures. Un refus n'efface la sienne qu'à son tour dans
//! la liste, et jamais si le jeu abandonne cette liste.

use std::collections::VecDeque;
use std::sync::atomic::{
    AtomicU8, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use super::super::hnh_structures::notre_travail;
use super::super::{COPIES, Job, Refusal, decoded_buffer, discard, made, record, size_job, title_scratch};
use super::{
    AIDES, AIDES_NS, ATTENDU_NS, DEVANT, FAITS, FAITS_MAX, FAITS_NS, Lot, ORDRE_MAX, ORDRES, Reste, compter,
    compter_le_plus_grand,
};
use crate::hnh_chemin::{Appel, Chrono, Partie, appel};
use crate::shadow::Shadow;

/// Structures d'un ordre au plus : qu'une liste ne garde pas son fil trop longtemps. Le jeu en demande 400 par image.
const PAR_ORDRE: usize = 512;
/// Octets décodés d'un ordre au plus ([`Job::decoded`]) : ils tiennent dans un seul tampon de nos réserves, de 32 Mio.
const DECODES_PAR_ORDRE: u64 = 16 << 20;
/// Mémoire de travail d'un ordre que la couche prend sur elle, au plus ([`super::tailles::dans_la_notre`], [`Part`]) : elle
/// aussi tient dans un seul tampon. Refusé, celles que le jeu n'a pas servies seraient perdues.
const TRAVAIL_PAR_ORDRE: u64 = 16 << 20;
/// Les fils d'aide, sans `LARP_HNH_STRUCTURES_AIDES`. Au banc un seul suffit ; en jeu, un appel leur coûte deux fois plus.
const FILS: usize = 2;
/// Ce qu'un fil d'aide guette avant de dormir : le jeu fait ses appels à la suite, un toutes les 20 à 50 µs.
const GUET: Duration = Duration::from_micros(100);
/// Tours d'attente d'une préparation avant de dormir : le temps qu'elle prend.
const TOURS: u32 = 2_000;

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ce qu'une préparation a trouvé.
#[derive(Default)]
struct Prets {
    jobs: Vec<Job>,
    /// Les structures que la couche ne peut pas construire, et pourquoi.
    refusees: Vec<(u64, Refusal)>,
    /// Les copies des tampons qu'elles lisent, à mettre à jour dans la liste ([`COPIES`]).
    copies: Vec<(Arc<Shadow>, u64, u64)>,
}

enum Etat {
    AFaire(Vec<Reste>, Vec<u64>),
    /// Par un fil, qui la finira.
    EnCours,
    Faite(Prets),
    Prise,
}

/// Ce qu'un lot demande avant d'être écrit dans sa liste. Un seul fil le fait, le premier qui la prend.
pub(super) struct Preparation {
    etat: Mutex<Etat>,
    /// Où elle en est, relu sans verrou : à faire, en cours, ou faite et peut-être déjà prise.
    ou_en: AtomicU8,
    /// Une fois faite, ce que ses structures ont à décoder ([`Job::decoded`]).
    decodes: AtomicU64,
    /// De même, ce qu'elles prennent de notre mémoire de travail ([`le_notre`]).
    travail: AtomicU64,
    finie: Condvar,
}

const A_FAIRE: u8 = 0;
const EN_COURS: u8 = 1;
const FAITE: u8 = 2;

// SAFETY: les objets de D3D12 qu'elle garde (la place d'une structure) servent depuis n'importe quel fil ; le reste n'est
// que des valeurs, et le verrou n'en laisse voir qu'à un fil à la fois.
unsafe impl Send for Preparation {}
// SAFETY: comme au-dessus.
unsafe impl Sync for Preparation {}

impl Preparation {
    /// Les `restes` d'un appel, avec toutes ses mémoires de travail, triées.
    pub(super) fn neuve(restes: Vec<Reste>, travaux: Vec<u64>) -> Arc<Self> {
        Arc::new(Self {
            etat: Mutex::new(Etat::AFaire(restes, travaux)),
            ou_en: AtomicU8::new(A_FAIRE),
            decodes: AtomicU64::new(0),
            travail: AtomicU64::new(0),
            finie: Condvar::new(),
        })
    }

    fn a_faire(&self) -> bool {
        self.ou_en.load(Acquire) == A_FAIRE
    }

    fn faite(&self) -> bool {
        self.ou_en.load(Acquire) == FAITE
    }

    /// La fait, si aucun fil ne l'a prise.
    fn faire(&self) -> bool {
        let (restes, travaux) = {
            let mut etat = verrou(&self.etat);
            match std::mem::replace(&mut *etat, Etat::EnCours) {
                Etat::AFaire(restes, travaux) => {
                    self.ou_en.store(EN_COURS, Release);
                    (restes, travaux)
                }
                autre => {
                    *etat = autre;
                    return false;
                }
            }
        };
        let prets = preparer(restes, &travaux);
        self.decodes.store(prets.jobs.iter().map(Job::decoded).sum(), Relaxed);
        self.travail.store(prets.jobs.iter().map(le_notre).sum(), Relaxed);
        let mut etat = verrou(&self.etat);
        *etat = Etat::Faite(prets);
        self.ou_en.store(FAITE, Release);
        drop(etat);
        self.finie.notify_all();
        true
    }

    /// Rend la main quand elle est faite, par le fil qui l'a prise.
    fn attendre(&self) {
        let debut = Instant::now();
        for _ in 0..TOURS {
            if self.faite() {
                break;
            }
            std::hint::spin_loop();
        }
        let mut etat = verrou(&self.etat);
        while matches!(*etat, Etat::EnCours) {
            etat = self.finie.wait(etat).unwrap_or_else(|e| e.into_inner());
        }
        drop(etat);
        compter(ATTENDU_NS, debut.elapsed().as_nanos() as u64);
    }

    /// Ce qu'elle a trouvé, une fois ; la fait d'abord s'il le faut.
    fn prendre(&self) -> Prets {
        if !self.faire() && !self.faite() {
            self.attendre();
        }
        match std::mem::replace(&mut *verrou(&self.etat), Etat::Prise) {
            Etat::Faite(prets) => prets,
            _ => Prets::default(),
        }
    }
}

/// Ce que `job` prendra de notre mémoire de travail ([`super::super::record`]) : rien s'il a celle du jeu. Une mise à jour
/// peut devenir une construction entière en route : le plus grand des deux.
fn le_notre(job: &Job) -> u64 {
    if job.scratch.is_some() {
        return 0;
    }
    job.scratch_size(false).max(job.scratch_size(true)).next_multiple_of(256)
}

/// Ce qu'un ordre prend de notre mémoire de travail pendant qu'il s'écrit. [`ensemble`] compte d'avance ce que ses lots en
/// demandent ([`le_notre`]), mais pas une mise à jour dont la structure a disparu depuis l'appel : elle devient une
/// construction entière, trop grande pour la mémoire que le jeu lui a donnée. Elle prend alors ce qui reste de
/// [`TRAVAIL_PAR_ORDRE`]. S'il ne reste rien, elle est refusée, comme sans la nôtre ; au prochain appel elle n'a plus de
/// structure à mettre à jour, et `ensemble` la compte.
pub(in crate::rt) struct Part(u64);

impl Part {
    pub(in crate::rt) fn neuve(jobs: &[Job]) -> Self {
        Self(jobs.iter().map(le_notre).sum())
    }

    /// Une mise à jour devenue construction entière demande `octets` : vrai si elle les a.
    pub(in crate::rt) fn prendre(&mut self, octets: u64) -> bool {
        let avec = self.0 + octets.next_multiple_of(256);
        let oui = avec <= TRAVAIL_PAR_ORDRE && notre_travail();
        if oui {
            self.0 = avec;
        }
        oui
    }
}

/// Ce que [`super::super::built_now`] fait de chaque structure après l'avoir lue, dans le même ordre, sauf la place, déjà
/// prise.
fn preparer(restes: Vec<Reste>, travaux: &[u64]) -> Prets {
    let mut prets = Prets { jobs: Vec::with_capacity(restes.len()), ..Prets::default() };
    let Some(ready) = made() else { return prets };
    let mut chrono = Chrono::neuf();
    for Reste { mut job, lues, instances, travail, la_notre, mise_a_jour } in restes {
        let trouve = if job.top { job.set_instances(instances) } else { job.set_geometries(lues.into_iter().map(Ok)) };
        chrono.borne(Partie::Lecture);
        if let Err(refus) = trouve {
            prets.refusees.push((job.dest, refus));
            continue;
        }
        if mise_a_jour {
            size_job(ready, &mut job);
            chrono.borne(Partie::Taille);
        }
        let besoin = job.scratch_size(mise_a_jour);
        let du_jeu = title_scratch(travail, travaux, besoin);
        // (sans celle du jeu, [`record`] prend la nôtre)
        if la_notre {
            job.repli = du_jeu;
        } else {
            job.scratch = du_jeu;
            if job.scratch.is_none() && !notre_travail() {
                continue;
            }
        }
        prets.jobs.push(job);
        chrono.borne(Partie::Place);
    }
    prets.copies = COPIES.with(|c| std::mem::take(&mut *c.borrow_mut()));
    prets
}

/// Écrit ces lots en un seul ordre dans la liste `list` (la nôtre).
///
/// Il décode tout dans un seul tampon. Si la carte n'a plus de mémoire pour lui, chaque lot repart seul avec le sien,
/// comme quand le jeu les demande : un refus ne coûte pas plus de structures qu'avant.
pub(super) fn ecrire(mut lots: Vec<Box<Lot>>, list: usize) {
    #[cfg(test)]
    tests::commencer_un_ordre();
    let mut tous = Vec::with_capacity(lots.len());
    let devant = lots.iter().filter(|l| l.devant).count() as u64;
    if devant != 0 {
        // Des barrières du jeu viennent après eux dans la liste : tout ce que la carte a fait avant est fini et visible ici.
        compter(DEVANT, devant);
        let _ = crate::list::with_recording(list as crate::object::This, |l, _| {
            crate::barriers::sync_wait(l);
            l.flush_pending_barriers();
        });
    }
    for lot in &mut lots {
        #[cfg(test)]
        if let Some(temoin) = lot.temoin.take() {
            temoin(list);
        }
        let mut prets = lot.preparation.prendre();
        for (dest, refus) in prets.refusees.drain(..) {
            refus.count();
            discard(dest);
        }
        tous.push(prets);
        lot.fait = true;
    }
    let decodes: u64 = tous.iter().flat_map(|p| &p.jobs).map(Job::decoded).sum();
    let mut tampon = None;
    if tous.len() > 1 && decodes > 0 {
        #[cfg(test)]
        let refuse = tests::refuse(true);
        #[cfg(not(test))]
        let refuse = false;
        tampon = if refuse { None } else { decoded_buffer(decodes) };
        if tampon.is_none() {
            for mut prets in tous {
                COPIES.with(|c| c.borrow_mut().append(&mut prets.copies));
                record(list, prets.jobs, false, None);
            }
            return;
        }
    }
    let mut jobs = Vec::with_capacity(tous.iter().map(|p| p.jobs.len()).sum());
    for mut prets in tous {
        COPIES.with(|c| c.borrow_mut().append(&mut prets.copies));
        jobs.append(&mut prets.jobs);
    }
    record(list, jobs, false, tampon);
    // Les lots finissent ici : leurs structures ne sont plus en route qu'une fois écrites.
}

/// Des lots que rien ne sépare dans leur liste. Le jeu peut en ajouter tant que le fil qui les fait en trouve.
pub(crate) struct Groupe(Mutex<Dedans>);

struct Dedans {
    lots: VecDeque<Box<Lot>>,
    /// Plus aucun lot n'entre : ceux d'après sont ailleurs dans la liste.
    ferme: bool,
}

/// Ce que fait ensuite le fil qui traduit la liste.
enum Suite {
    Ordre(Vec<Box<Lot>>),
    /// Personne ne l'a prise.
    Preparer(Arc<Preparation>),
    /// Un fil d'aide finit la première.
    Attendre(Arc<Preparation>),
    Fini,
}

impl Groupe {
    pub(crate) fn neuf(lot: Box<Lot>) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Dedans { lots: VecDeque::from([lot]), ferme: false })))
    }

    /// Met le lot avec les autres ; le rend si le fil qui les fait est déjà passé à la suite de la liste.
    pub(crate) fn ajouter(&self, lot: Box<Lot>) -> Result<(), Box<Lot>> {
        let mut dedans = verrou(&self.0);
        if dedans.ferme {
            return Err(lot);
        }
        dedans.lots.push_back(lot);
        Ok(())
    }

    /// Fait ses lots dans leur ordre, sur le fil qui traduit la liste `list` (la nôtre), et ceux qui arrivent pendant ce
    /// temps. `laissee` : le jeu a abandonné la liste, plus rien n'est à faire.
    pub(crate) fn derriere(&self, list: usize, laissee: impl Fn() -> bool) {
        let debut = Instant::now();
        while !laissee() {
            match self.suite() {
                Suite::Ordre(lots) => {
                    let structures = lots.iter().map(|l| l.combien()).sum::<usize>() as u64;
                    compter(FAITS, lots.len() as u64);
                    compter(ORDRES, 1);
                    compter_le_plus_grand(ORDRE_MAX, structures);
                    appel(Appel::Derriere, |()| structures, || ecrire(lots, list));
                }
                Suite::Preparer(preparation) => {
                    // (faux : un autre fil vient de la prendre)
                    preparation.faire();
                }
                Suite::Attendre(preparation) => preparation.attendre(),
                Suite::Fini => break,
            }
        }
        self.jeter();
        let ns = debut.elapsed().as_nanos() as u64;
        compter(FAITS_NS, ns);
        compter_le_plus_grand(FAITS_MAX, ns);
    }

    /// D'abord ce que personne ne prépare, pour que l'ordre d'après soit le plus gros possible ; puis tout ce qui est prêt.
    fn suite(&self) -> Suite {
        let mut dedans = verrou(&self.0);
        if let Some(lot) = dedans.lots.iter().find(|l| l.preparation.a_faire()) {
            return Suite::Preparer(lot.preparation.clone());
        }
        match dedans.lots.front() {
            None => {
                dedans.ferme = true;
                Suite::Fini
            }
            Some(premier) if !premier.preparation.faite() => Suite::Attendre(premier.preparation.clone()),
            Some(_) => {
                let n = ensemble(&dedans.lots);
                Suite::Ordre(dedans.lots.drain(..n).collect())
            }
        }
    }

    /// Plus rien n'entre, et ce qui reste ne se fera pas.
    pub(crate) fn jeter(&self) {
        let restent = {
            let mut dedans = verrou(&self.0);
            dedans.ferme = true;
            std::mem::take(&mut dedans.lots)
        };
        drop(restent);
    }
}

/// Combien des premiers lots partent dans le même ordre, le premier étant prêt.
fn ensemble(lots: &VecDeque<Box<Lot>>) -> usize {
    let (mut structures, mut decodes, mut travail) = (0, 0, 0);
    let compatible = |lot: &&Box<Lot>| {
        if lot.haut() || !lot.preparation.faite() {
            return false;
        }
        structures += lot.combien();
        decodes += lot.preparation.decodes.load(Relaxed);
        travail += lot.preparation.travail.load(Relaxed);
        structures <= PAR_ORDRE && decodes <= DECODES_PAR_ORDRE && travail <= TRAVAIL_PAR_ORDRE
    };
    lots.iter().take_while(compatible).count().max(1)
}

/// Ce que les fils d'aide ont à prendre.
struct File {
    preparations: VecDeque<Arc<Preparation>>,
    /// Ceux qui dorment sur [`REVEIL`].
    dorment: usize,
}

static FILE: Mutex<File> = Mutex::new(File { preparations: VecDeque::new(), dorment: 0 });
static REVEIL: Condvar = Condvar::new();
/// La longueur de la file, relue sans verrou par ceux qui guettent ([`GUET`]).
static EN_ATTENTE: AtomicUsize = AtomicUsize::new(0);
static GUETTENT: AtomicUsize = AtomicUsize::new(0);
/// Les fils d'aide qui tournent : sans eux, rien n'est mis dans la file.
static PRETS: AtomicUsize = AtomicUsize::new(0);

impl File {
    fn prendre(&mut self) -> Option<Arc<Preparation>> {
        let prise = self.preparations.pop_front();
        EN_ATTENTE.store(self.preparations.len(), Release);
        prise
    }
}

/// Donne une préparation au premier fil d'aide libre.
pub(super) fn confier(preparation: &Arc<Preparation>) {
    if PRETS.load(Acquire) == 0 {
        return;
    }
    let reveiller = {
        let mut file = verrou(&FILE);
        file.preparations.push_back(preparation.clone());
        EN_ATTENTE.store(file.preparations.len(), Release);
        // Un réveil coûte au fil du jeu : pas s'il y a assez de fils qui guettent.
        file.dorment != 0 && file.preparations.len() > GUETTENT.load(Acquire)
    };
    if reveiller {
        REVEIL.notify_one();
    }
}

/// Un fil d'aide : fait ce que personne n'a pris, tant que `continuer`. Il guette `guet` avant de dormir.
fn aider(guet: Duration, continuer: impl Fn() -> bool) {
    PRETS.fetch_add(1, Release);
    while continuer() {
        let prise = verrou(&FILE).prendre();
        if let Some(preparation) = prise {
            let debut = Instant::now();
            if preparation.faire() {
                compter(AIDES, 1);
                compter(AIDES_NS, debut.elapsed().as_nanos() as u64);
            }
            continue;
        }
        let debut = Instant::now();
        GUETTENT.fetch_add(1, Release);
        while EN_ATTENTE.load(Acquire) == 0 && debut.elapsed() < guet {
            std::hint::spin_loop();
        }
        GUETTENT.fetch_sub(1, Release);
        let mut file = verrou(&FILE);
        while file.preparations.is_empty() && continuer() {
            file.dorment += 1;
            file = REVEIL.wait(file).unwrap_or_else(|e| e.into_inner());
            file.dorment -= 1;
        }
    }
    PRETS.fetch_sub(1, Release);
}

/// À appeler une fois, quand l'essai `derriere` est prévu. `economes` : les cœurs où le jeu n'est pas placé (0 : les fils
/// d'aide vont partout). `LARP_HNH_STRUCTURES_AIDES` : combien, 8 au plus ; 0 : la liste attend tout de son fil.
pub(crate) fn demarrer(economes: usize) {
    let demandes = std::env::var("LARP_HNH_STRUCTURES_AIDES").ok().and_then(|v| v.trim().parse().ok());
    for k in 0..demandes.unwrap_or(FILS).min(8) {
        un_fil(k, economes);
    }
}

fn un_fil(k: usize, economes: usize) {
    let fil = std::thread::Builder::new().name(format!("hnh-rayons-{k}")).spawn(move || {
        crate::shadow::recopie::placer(economes);
        // Sans cœurs à lui, il ne guette pas : ce serait sur ceux du jeu.
        let guet = if economes == 0 { Duration::ZERO } else { GUET };
        // Sans ce fil, celui qui traduit la liste attendrait sans fin ce qu'il avait pris.
        std::panic::catch_unwind(|| aider(guet, || true))
            .unwrap_or_else(|_| crate::host::fail(format_args!("a thread that prepares ray tracing structures panicked")));
    });
    if let Err(e) = fil {
        tracing::warn!("essais (HNH) : fil d'aide des structures non créé : {e}");
    }
}

/// Les lots qui se suivent partent ensemble. `LARP_HNH_STRUCTURES_REUNIES=0`, pour le diagnostic : un ordre chacun.
pub(crate) fn reunis() -> bool {
    #[cfg(test)]
    if let Some(force) = tests::reunion_forcee() {
        return force;
    }
    static REUNIS: OnceLock<bool> = OnceLock::new();
    *REUNIS.get_or_init(|| std::env::var("LARP_HNH_STRUCTURES_REUNIES").map_or(true, |v| v.trim() != "0"))
}

#[cfg(test)]
pub(crate) mod tests;
