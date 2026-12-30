//! HNH, 29 déc. 2026 : ce qu'une liaison va lire, demandé au cache d'un seul coup (`LARP_HNH_AVANCE=1`, coupé par
//! défaut ; `=essai` compare, un paquet sur deux).
//!
//! Nos huit fils qui traduisent les listes du jeu passent 30 % de leur travail arrêtés sur une lecture en mémoire
//! (MESURÉ, 8 198 regards des parties 13h44 et 15h10 du 28 déc. 2026) : 26 ms de processeur par image. Une liaison
//! suit des petits objets éparpillés, l'un après l'autre : le pipeline, ses étages, le plan de leurs tables ; puis
//! pour chaque vue son enregistrement, son entrée, son objet. Le processeur sait aller chercher une dizaine de lignes
//! de mémoire à la fois ; ici il n'en attend souvent qu'une.
//!
//! Quatre endroits, où les adresses sont connues avant qu'on en ait besoin :
//! - le paquet commence : ses mots, qu'un fil du jeu vient d'écrire ;
//! - le jeu choisit un pipeline : toutes les lignes que ses liaisons lisent, retenues une fois pour toutes
//!   (`crate::pipeline::hnh_lignes`) ;
//! - il pose une table : ses enregistrements ;
//! - la liaison commence : les entrées des vues de ces tables, puis les vues ([`Avance::vues`]).
//!
//! Aucun octet produit ne change : ce sont des demandes au cache, et quelques lectures dont rien ne dépend d'autre
//! que le choix des lignes demandées. Éteint, il ne reste qu'un test par paquet, par table et par pipeline posé.
//!
//! Avec `=essai`, au journal toutes les 10 s : « avance (HNH) ». Les paquets tirés au sort avec et sans disent ce qu'une
//! liaison y gagne, dans la même partie et la même scène (un peu moins qu'avec `=1` : un paquet sans profite de ce que le
//! précédent a fait venir). À garder si le gain dépasse 3 %, sinon à couper.

use super::{Bits, Described, Seen, SlotTable, State, This, entries_in};
use crate::descriptor::stage::hnh_avance::{Suite, enregistrement, lire, suite};
use crate::tablefill::INDEX;
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Les tables retenues entre deux liaisons, et les vues suivies à une liaison : au-delà, rien n'est demandé, la liaison
/// lit comme avant.
const TABLES: usize = 12;
const VUES: usize = 48;
/// Les enregistrements suivis d'une table dont la disposition est nouvelle à cette place ; le plus par table connue.
const PREMIERS: u32 = 8;
const PAR_TABLE: usize = 32;

/// Ce que l'état d'une liste retient des tables posées depuis la dernière liaison.
#[derive(Default)]
pub(crate) struct Avance {
    /// Le paquet en cours s'en sert.
    marche: bool,
    n: u8,
    /// La place de chacune : du calcul ou non, et son paramètre racine.
    tables: [(bool, u32); TABLES],
}

impl Avance {
    #[inline]
    pub(super) fn marche(&self) -> bool {
        self.marche
    }

    /// Rien de posé depuis la dernière liaison.
    pub(super) fn oublier(&mut self) {
        self.n = 0;
    }

    /// Le jeu pose la table en `table`, à la place `place`. `connues` : les entrées que la liaison y lira, si la liste
    /// d'avant à cette place venait de la même disposition (vide : une liste rendue, qui n'en sait plus rien).
    #[inline]
    pub(super) fn table(&mut self, place: (bool, u32), table: u64, connues: Option<&[u32]>) {
        let demander = |k: u32| enregistrement(table.wrapping_add(u64::from(k) * 32));
        match connues {
            Some(entrees @ [_, ..]) => entrees.iter().take(PAR_TABLE).for_each(|e| demander(e & INDEX)),
            _ => (0..PREMIERS).for_each(demander),
        }
        if let Some(libre) = self.tables.get_mut(usize::from(self.n)) {
            *libre = place;
            self.n += 1;
        }
    }
}

impl Seen {
    /// Demande au cache les bits du numéro `n` qu'une liaison regarde.
    #[inline]
    fn hnh_demander(&self, n: usize, texture: bool) {
        let mot = |b: &Bits| {
            if let Some(w) = b.words.get(n / 64) {
                lire(std::ptr::from_ref(w) as usize);
            }
        };
        mot(&self.named);
        if texture {
            mot(&self.texture);
        } else {
            mot(&self.owned_read);
            mot(&self.object_read);
            mot(&self.read);
        }
    }
}

impl State {
    /// Le paquet qui commence, `mots`, s'en sert ou non ([`Paquet`]).
    pub(crate) fn hnh_avance(&mut self, marche: bool, mots: &[u64]) {
        self.avance.marche = marche;
        self.avance.n = 0;
        if marche {
            crate::descriptor::stage::hnh_avance::paquet(mots);
        }
    }

    /// Le jeu va choisir `pipeline`, dont la liste tient une référence : ses lignes, si ce n'est pas celui d'avant.
    #[inline]
    pub(crate) fn hnh_pipeline(&self, pipeline: This) {
        if self.avance.marche && self.pipeline != pipeline as usize {
            crate::pipeline::hnh_lignes::demander(pipeline);
        }
    }
}

impl Avance {
    /// Une liaison commence, avec le tas de vues `tas`, les tables du jeu `places` et les numéros déjà vus `vu` : les vues
    /// des tables posées depuis la précédente. Deux passages, pour que les entrées arrivent toutes pendant qu'on demande les
    /// dernières, et les vues de même. Rien d'autre que `self` n'est à elle : elle ne peut rien changer à la liaison.
    pub(super) fn vues(&mut self, tas: usize, places: &[Vec<SlotTable>; 2], vu: &Seen) {
        let n = usize::from(std::mem::take(&mut self.n)).min(TABLES);
        if n == 0 || tas == 0 {
            return;
        }
        let heap = crate::descriptor::heap(tas as This);
        let mut suites = [const { None::<Suite> }; VUES];
        let mut m = 0;
        for &(compute, slot) in &self.tables[..n] {
            let Some(at) = places[usize::from(compute)].get(slot as usize) else { continue };
            let Described::Transient(layout) = at.described else { continue };
            // Une table d'un autre tas (les échantillonneurs) n'est pas lue ici, ni rien au-delà de la fin du tas.
            let table = at.table;
            if heap.index(table).is_none() || !(table - heap.start).is_multiple_of(32) {
                continue;
            }
            let dans = entries_in(heap, table);
            let mut suivre = |k: u32, avant: Option<&[u64; 4]>| {
                if k < dans
                    && let Some(place) = suites.get_mut(m)
                {
                    // SAFETY: l'enregistrement `k` de la table commence avant la fin du tas de vues du jeu, à un nombre
                    // entier d'enregistrements de son début : il y tient en entier.
                    *place = unsafe { suite(table + u64::from(k) * 32, avant) };
                    m += usize::from(place.is_some());
                }
            };
            // (La liste d'avant à cette place, si elle est de la même disposition : les mêmes entrées, dans le même ordre.)
            if at.built.layout == layout && !at.built.entries.is_empty() {
                for (i, e) in at.built.entries.iter().enumerate().take(PAR_TABLE) {
                    suivre(e & INDEX, at.built.records.get(i));
                }
            } else {
                (0..PREMIERS).for_each(|k| suivre(k, None));
            }
        }
        for s in suites[..m].iter().flatten() {
            if let Some((n, texture)) = s.vue() {
                vu.hnh_demander(n, texture);
            }
        }
    }
}

/// `LARP_HNH_AVANCE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Eteint,
    Allume,
    /// Un paquet sur deux, tiré au sort, et ce qu'il coûte.
    Essai,
}

impl Mode {
    fn de(asked: Option<&str>) -> Mode {
        match asked.map(str::trim) {
            Some("1" | "on") => Mode::Allume,
            Some("essai") => Mode::Essai,
            _ => Mode::Eteint,
        }
    }

    fn du_reglage() -> Mode {
        static MODE: OnceLock<Mode> = OnceLock::new();
        *MODE.get_or_init(|| {
            let m = Mode::de(std::env::var("LARP_HNH_AVANCE").ok().as_deref());
            if m != Mode::Eteint {
                tracing::info!(mode = ?m, "avance (HNH) : ce qu'une liaison va lire est demande au cache d'un seul coup (LARP_HNH_AVANCE)");
            }
            m
        })
    }
}

/// Un paquet de commandes que l'on traduit.
pub(crate) struct Paquet {
    pub(crate) marche: bool,
    /// Le compteur du processeur à son début, si l'on compare.
    debut: Option<u64>,
}

/// Le paquet qui commence, si le réglage est là.
#[inline]
pub(crate) fn paquet() -> Option<Paquet> {
    match Mode::du_reglage() {
        Mode::Eteint => None,
        Mode::Allume => Some(Paquet { marche: true, debut: None }),
        Mode::Essai => Some(Paquet { marche: pile_ou_face(), debut: Some(tics()) }),
    }
}

#[inline]
fn tics() -> u64 {
    // SAFETY: une lecture du compteur du processeur.
    unsafe { std::arch::x86_64::_rdtsc() }
}

/// Un tirage à chaque paquet, sans suite que la forme des listes pourrait suivre elle aussi.
fn pile_ou_face() -> bool {
    thread_local! {
        static G: Cell<u64> = const { Cell::new(0) };
    }
    let mut x = G.get();
    if x == 0 {
        x = tics() | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    G.set(x);
    x >> 40 & 1 != 0
}

/// Les cases de l'histogramme : seize par doublement, à partir de 256 tics par liaison.
const CASES: usize = 16 * 14;

/// Ce que les paquets ont coûté depuis la dernière ligne, sans puis avec.
struct Compte {
    paquets: AtomicU64,
    liaisons: AtomicU64,
    tics: AtomicU64,
    /// Les paquets par coût d'une liaison.
    cases: [AtomicU64; CASES],
}

static COMPTES: [Compte; 2] = [const {
    Compte {
        paquets: AtomicU64::new(0),
        liaisons: AtomicU64::new(0),
        tics: AtomicU64::new(0),
        cases: [const { AtomicU64::new(0) }; CASES],
    }
}; 2];

/// Un paquet qui dure plus que cela (environ 2 ms) a été interrompu, ou fait autre chose que lier : hors du compte.
const TROP: u64 = 6_000_000;

fn case(tics: u64) -> usize {
    let t = tics.max(256);
    let haut = 63 - t.leading_zeros() as usize;
    ((haut - 8) * 16 + (t >> (haut - 4) & 15) as usize).min(CASES - 1)
}

/// Où commence la case `k`, en tics.
fn debut_de(k: usize) -> f64 {
    (1u64 << (k / 16 + 8)) as f64 * (1.0 + (k % 16) as f64 / 16.0)
}

/// La médiane, en tics, de ce que les cases ont compté : la place du milieu dans sa case. Rien compté : 0.
fn mediane(cases: &[u64]) -> f64 {
    let moitie = cases.iter().sum::<u64>() as f64 / 2.0;
    let mut avant = 0.0;
    for (k, &n) in cases.iter().enumerate() {
        let n = n as f64;
        if n > 0.0 && avant + n >= moitie {
            let (debut, fin) = (debut_de(k), debut_de(k + 1));
            return debut + (fin - debut) * (moitie - avant) / n;
        }
        avant += n;
    }
    0.0
}

impl Paquet {
    /// Le paquet est traduit : `liaisons` dessins et calculs.
    pub(crate) fn fini(self, liaisons: u64) {
        let Some(debut) = self.debut else { return };
        let duree = tics().wrapping_sub(debut);
        if liaisons != 0 && duree < TROP {
            let c = &COMPTES[usize::from(self.marche)];
            c.paquets.fetch_add(1, Relaxed);
            c.liaisons.fetch_add(liaisons, Relaxed);
            c.tics.fetch_add(duree, Relaxed);
            c.cases[case(duree / liaisons)].fetch_add(1, Relaxed);
        }
        dire();
    }
}

/// Un côté de la comparaison : paquets, µs par liaison en moyenne et en médiane.
fn bilan(c: &Compte, par_us: f64) -> (u64, f64, f64) {
    let cases: Vec<u64> = c.cases.iter().map(|k| k.swap(0, Relaxed)).collect();
    let (n, l, t) = (c.paquets.swap(0, Relaxed), c.liaisons.swap(0, Relaxed), c.tics.swap(0, Relaxed));
    (n, t as f64 / l.max(1) as f64 / par_us, mediane(&cases) / par_us)
}

/// La ligne du journal, toutes les 10 s, par le fil qui passe.
fn dire() {
    static DEBUT: OnceLock<(Instant, u64)> = OnceLock::new();
    static DITE: AtomicU64 = AtomicU64::new(0);
    let &(debut, t0) = DEBUT.get_or_init(|| (Instant::now(), tics()));
    // (Le compteur du processeur d'abord : il ne coûte rien, et 20 milliards de tics font plus de 3 s partout.)
    let depuis = tics().wrapping_sub(t0);
    let dite = DITE.load(Relaxed);
    if depuis < dite.saturating_add(20_000_000_000) {
        return;
    }
    let s = debut.elapsed().as_secs_f64();
    let par_us = depuis as f64 / (s * 1e6);
    if depuis < dite.saturating_add((par_us * 1e7) as u64) || DITE.compare_exchange(dite, depuis, Relaxed, Relaxed).is_err() {
        return;
    }
    let [sans, avec] = COMPTES.each_ref().map(|c| bilan(c, par_us));
    let gain = |a: f64, b: f64| if a > 0.0 && b > 0.0 { format!("{:.1}", 100.0 * (1.0 - b / a)) } else { "-".into() };
    tracing::info!(
        paquets_sans = sans.0,
        paquets_avec = avec.0,
        us_par_liaison_sans = format_args!("{:.2} (mediane {:.2})", sans.1, sans.2),
        us_par_liaison_avec = format_args!("{:.2} (mediane {:.2})", avec.1, avec.2),
        gagne_pour_cent = format_args!("{} (mediane {})", gain(sans.1, avec.1), gain(sans.2, avec.2)),
        "avance (HNH)"
    );
}

#[cfg(test)]
mod essais;
