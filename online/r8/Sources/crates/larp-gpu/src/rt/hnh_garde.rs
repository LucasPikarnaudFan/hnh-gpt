//! HNH, 29 déc. 2026 : le garde-fou des structures du lancer de rayons.
//!
//! Nos mémoires à nous attendent la fin des envois avant de partir ([`crate::host::retire`]). Mais la place d'une
//! structure du bas est au jeu : il la rend, puis y construit autre chose, quand les valeurs que nous lui écrivons lui
//! disent que la carte a fini. Cet ordre-là n'était vérifié nulle part, et après l'arrêt de la carte du 29 décembre à
//! 02h39 (« MMU Fault »), rien ne disait si une structure avait été lue après avoir été rendue.
//!
//! `LARP_HNH_STRUCTURES_GARDE=1` le vérifie (`0` : jamais ; sans elle, le garde-fou suit `LARP_HNH_STRUCTURES_SERREES`) :
//!
//! - Quand le jeu rend une place ([`retour`]), aucune liste que la carte n'a pas finie ne doit l'écrire, ni y lancer des
//!   rayons ([`lue`]). S'il y en a une, le journal le dit, et les structures serrées se coupent pour le reste de la
//!   partie ([`coupees`]).
//! - Il compte les places reprises alors que des envois d'avant leur retour ne sont pas finis ([`reprise`]) : là, seul
//!   l'ordre du jeu protège ce que la carte lit encore.
//! - Il compte les mises à jour sur place de structures serrées ([`serree_a_jour`]) : sous Linux, le pilote NVIDIA peut y
//!   faire une faute (Xid 13).
//!
//! `LARP_HNH_SERREES_FIXES=1` (coupé par défaut) ne serre que ce que le jeu ne mettra pas à jour ([`fixes`]) : plus
//! aucune structure serrée n'est mise à jour.
//!
//! À l'arrêt de la carte, l'adresse en faute étant connue (`LARP_D3D12_DRED`), [`pres_de`] dit ce que la mémoire des
//! structures y a, ou y avait.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

use super::{BLOCKS, COPY_ACCESS, MAP, SLABS, hnh_structures, made};
use crate::host::{HostList, finished, started};

type Listes = smallvec::SmallVec<[u64; 4]>;

/// Places rendues dont le garde-fou se souvient, au plus.
const SOUVENIRS: usize = 1024;
/// Places rendues trop tôt dites au journal, au plus.
const DITES: u64 = 8;

static GARDE: Mutex<Garde> = Mutex::new(Garde::new());
/// Places rendues avant la fin d'une liste, depuis le début de la partie.
static TROP_TOT: AtomicU64 = AtomicU64::new(0);
/// Depuis la dernière ligne du journal : places reprises avant la fin des envois d'avant leur retour, et mises à jour de
/// structures serrées.
static COMPTES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static COUPEES: AtomicBool = AtomicBool::new(false);

fn allume() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| {
        let vaut = |nom: &str| std::env::var(nom).ok().map(|v| v.trim() == "1");
        vaut("LARP_HNH_STRUCTURES_GARDE")
            .or_else(|| vaut("LARP_HNH_STRUCTURES_SERREES"))
            .unwrap_or(false)
    })
}

/// Ne serrer que les structures que le jeu ne mettra pas à jour.
pub(super) fn fixes() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_SERREES_FIXES").is_ok_and(|v| v.trim() == "1"))
}

/// Une place a été rendue trop tôt : les structures serrées sont coupées jusqu'à la fin de la partie.
pub(super) fn coupees() -> bool {
    COUPEES.load(Relaxed)
}

fn etat() -> MutexGuard<'static, Garde> {
    GARDE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Une place que le jeu a rendue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rendue {
    at: u64,
    octets: u64,
    /// Le dernier envoi commencé alors : ceux d'après ne connaissent plus ce qui y était.
    envoi: u64,
    /// Le dernier envoi commencé quand une autre structure a pris la place ; 0 tant qu'elle est libre.
    reprise: u64,
}

impl Rendue {
    fn touche(&self, place: &Range<u64>) -> bool {
        self.at < place.end && place.start < self.at.saturating_add(self.octets)
    }
}

/// Aucun autre verrou n'est pris sous celui-ci.
struct Garde {
    /// Par structure du haut, les listes qui y lancent des rayons et que la carte n'a pas finies.
    lues: BTreeMap<u64, Listes>,
    /// Les dernières places rendues, la plus récente à la fin.
    rendues: VecDeque<Rendue>,
}

impl Garde {
    const fn new() -> Self {
        Self {
            lues: BTreeMap::new(),
            rendues: VecDeque::new(),
        }
    }

    /// Vrai la première fois que `liste` lit la structure `titre`.
    fn lire(&mut self, titre: u64, liste: u64) -> bool {
        let listes = self.lues.entry(titre).or_default();
        let premiere = !listes.contains(&liste);
        if premiere {
            listes.push(liste);
        }
        premiere
    }

    /// `liste` ne lit plus rien.
    fn finir(&mut self, liste: u64) {
        self.lues.retain(|_, listes| {
            listes.retain(|l| *l != liste);
            !listes.is_empty()
        });
    }

    /// Les listes pas finies qui lisent une structure de `place`.
    fn lisent(&self, place: Range<u64>) -> Listes {
        self.lues
            .range(place)
            .flat_map(|(_, listes)| listes.iter().copied())
            .collect()
    }

    fn rendre(&mut self, at: u64, octets: u64, envoi: u64) {
        if self.rendues.len() == SOUVENIRS {
            self.rendues.pop_front();
        }
        self.rendues.push_back(Rendue {
            at,
            octets,
            envoi,
            reprise: 0,
        });
    }

    /// Une structure prend `place`, `commence` étant le dernier envoi commencé et `fini` le dernier fini. Vrai si la place
    /// a été rendue alors que volait un envoi qui n'est toujours pas fini.
    fn reprendre(&mut self, place: &Range<u64>, commence: u64, fini: u64) -> bool {
        let libre = self
            .rendues
            .iter_mut()
            .rev()
            .take_while(|r| r.envoi > fini)
            .find(|r| r.reprise == 0 && r.touche(place));
        if let Some(r) = libre {
            r.reprise = commence;
            return true;
        }
        false
    }

    /// Ce que le jeu a rendu en dernier à l'adresse `va`.
    fn rendue(&self, va: u64) -> Option<Rendue> {
        self.rendues
            .iter()
            .rev()
            .find(|r| r.touche(&(va..va.saturating_add(1))))
            .copied()
    }
}

/// Retient qu'une liste lit des structures : sa remise à zéro l'oublie, si la carte ne l'a pas finie (une liste jetée).
struct Lecture(u64);

impl Drop for Lecture {
    fn drop(&mut self) {
        etat().finir(self.0);
    }
}

/// La liste `l` lance des rayons dans la structure du haut que le jeu nomme `titre`.
pub(super) fn lue(l: &HostList, titre: u64) {
    if !allume() {
        return;
    }
    let premiere = etat().lire(titre, l.id());
    if premiere {
        l.hold(Box::new(Lecture(l.id())));
    }
}

/// La carte a fini la liste numéro `liste`.
pub(super) fn finie(liste: u64) {
    if allume() {
        etat().finir(liste);
    }
}

/// Le jeu rend les `octets` à partir de `at` à sa réserve de structures.
pub(super) fn retour(at: u64, octets: u64) {
    if !allume() {
        return;
    }
    let octets = octets.max(1);
    let place = at..at.saturating_add(octets);
    // Avec les structures serrées, le droit d'écrire finit avec sa liste : ceux qui restent sont à des listes que la
    // carte n'a pas finies. Sans elles, ils durent plus longtemps et ne disent rien.
    let ecrivent: Listes = if hnh_structures::serrees() {
        let droits = COPY_ACCESS.lock().unwrap_or_else(|e| e.into_inner());
        droits
            .range(place.clone())
            .flat_map(|(_, droit)| droit.writers.iter().copied())
            .collect()
    } else {
        Listes::new()
    };
    let (lisent, envoi) = {
        let mut garde = etat();
        let envoi = started();
        garde.rendre(at, octets, envoi);
        (garde.lisent(place), envoi)
    };
    if ecrivent.is_empty() && lisent.is_empty() {
        return;
    }
    COUPEES.store(true, Relaxed);
    if TROP_TOT.fetch_add(1, Relaxed) < DITES {
        tracing::error!(
            "{}",
            trop_tot(at, octets, &ecrivent, &lisent, envoi, finished())
        );
    }
}

fn trop_tot(
    at: u64,
    octets: u64,
    ecrivent: &[u64],
    lisent: &[u64],
    commence: u64,
    fini: u64,
) -> String {
    format!(
        "structures du lancer de rayons (HNH) : le jeu rend la place {at:#x} ({octets} octets) alors que la carte n'a pas fini les \
         listes {ecrivent:?} qui l'écrivent ni les listes {lisent:?} qui y lancent des rayons (envois commencés {commence}, finis \
         {fini}) ; les structures serrées se coupent jusqu'à la fin de la partie"
    )
}

/// Une structure se construit, ou se copie, sur les `octets` à partir de `at` dans la mémoire du jeu.
pub(super) fn reprise(at: u64, octets: u64) {
    if allume() && etat().reprendre(&(at..at.saturating_add(octets)), started(), finished()) {
        COMPTES[0].fetch_add(1, Relaxed);
    }
}

/// Une structure serrée est mise à jour sur place.
pub(super) fn serree_a_jour() {
    if allume() {
        COMPTES[1].fetch_add(1, Relaxed);
    }
}

/// La fin de la ligne du journal sur les structures ; rien sans le garde-fou.
pub(super) fn suite(images: f64) -> Option<String> {
    allume().then(|| {
        let [reprises, a_jour] = COMPTES
            .each_ref()
            .map(|n| n.swap(0, Relaxed) as f64 / images);
        texte(reprises, a_jour, TROP_TOT.load(Relaxed), coupees())
    })
}

fn texte(reprises: f64, a_jour: f64, trop_tot: u64, coupees: bool) -> String {
    let coupees = if coupees {
        " (structures serrées coupées)"
    } else {
        ""
    };
    format!(
        " ; garde-fou, par image : {a_jour:.1} structures serrées mises à jour, {reprises:.2} places reprises avant la fin des \
         envois d'avant leur retour ; depuis le début : {trop_tot} rendues avant la fin d'une liste{coupees}"
    )
}

/// À l'arrêt de la carte : ce que la mémoire des structures a, ou avait, à l'adresse en faute `va`. N'attend aucun
/// verrou : le fil qui en tient un peut être celui que la carte a arrêté.
pub(crate) fn pres_de(va: u64) -> String {
    let mut dit = String::new();
    let mut tenus: Vec<&str> = Vec::new();
    match BLOCKS.try_lock() {
        Ok(blocs) => {
            if let Some((base, bloc)) = blocs
                .by_gpu
                .range(..=va)
                .next_back()
                .filter(|(base, bloc)| va - **base < bloc.width)
            {
                let _ = write!(
                    dit,
                    ", dans un bloc de {} Mio que le jeu a demandé ({base:#x})",
                    bloc.width >> 20
                );
            }
        }
        Err(_) => tenus.push("blocs"),
    }
    match SLABS.try_lock() {
        Ok(plaques) => {
            if let Some(p) = plaques
                .by_id
                .values()
                .find(|p| va >= p.gpu && va - p.gpu < p.len)
            {
                let _ = write!(
                    dit,
                    ", dans une plaque à nous de {} Mio ({:#x})",
                    p.len >> 20,
                    p.gpu
                );
            }
        }
        Err(_) => tenus.push("plaques"),
    }
    if let Some(ready) = made() {
        // SAFETY: a plain query of a live buffer.
        let octets = unsafe { ready.copies._pool.GetDesc().Width };
        if va >= ready.copies.gpu && va - ready.copies.gpu < octets {
            dit.push_str(", dans la réserve des positions et des instances");
        }
    }
    match MAP.try_read() {
        Ok(vivantes) => {
            for (titre, versions) in vivantes.iter().flatten() {
                for s in versions
                    .readers()
                    .filter(|s| va >= s.gpu && va - s.gpu < s.size)
                {
                    let _ = write!(
                        dit,
                        ", dans la structure {titre:#x} ({}{}{}, {} octets à {:#x}, écrite par la liste {})",
                        if s.top { "du haut" } else { "du bas" },
                        if s.serree { ", serrée" } else { "" },
                        if s.refitted { ", mise à jour" } else { "" },
                        s.size,
                        s.gpu,
                        s.list
                    );
                }
            }
        }
        Err(_) => tenus.push("structures"),
    }
    match GARDE.try_lock() {
        Ok(garde) => {
            if let Some(r) = garde.rendue(va) {
                let _ = write!(dit, ", {}", souvenir(r, started(), finished()));
            }
        }
        Err(_) => tenus.push("places rendues"),
    }
    let mut texte = "; structures du lancer de rayons (HNH) :".to_owned();
    texte += if dit.is_empty() {
        " rien à cette adresse"
    } else {
        dit.trim_start_matches(',')
    };
    if !tenus.is_empty() {
        let _ = write!(
            texte,
            " (pas lu, un autre fil les tenait : {})",
            tenus.join(", ")
        );
    }
    texte
}

fn souvenir(r: Rendue, commence: u64, fini: u64) -> String {
    let suite = match r.reprise {
        0 => "libre depuis".to_owned(),
        n => format!("reprise à l'envoi {n}"),
    };
    format!(
        "place rendue par le jeu à l'envoi {} ({} octets à {:#x}), {suite} (envois commencés {commence}, finis {fini})",
        r.envoi, r.octets, r.at
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAUT: u64 = 0x7A6D_1000;

    #[test]
    fn hnh_garde_une_place_se_rend_quand_la_carte_a_fini_les_listes_qui_la_lisent() {
        let mut g = Garde::new();
        assert!(g.lire(HAUT, 1));
        assert!(!g.lire(HAUT, 1), "la même liste ne compte qu'une fois");
        assert!(g.lire(HAUT, 2));
        assert!(g.lire(HAUT + 0x1000, 1));
        assert_eq!(g.lisent(HAUT..HAUT + 1).as_slice(), [1, 2]);
        g.finir(1);
        assert_eq!(g.lisent(HAUT..HAUT + 1).as_slice(), [2]);
        assert!(g.lisent(HAUT + 0x1000..HAUT + 0x2000).is_empty());
        // Un bloc entier voit ce qui y est, et rien d'à côté.
        assert_eq!(g.lisent(HAUT - 0x1000..HAUT + 0x1000).as_slice(), [2]);
        assert!(g.lisent(HAUT - 0x1000..HAUT).is_empty());
        g.finir(2);
        g.finir(2);
        assert!(g.lues.is_empty());
    }

    #[test]
    fn hnh_garde_une_place_reprise_trop_tot_se_compte_une_fois() {
        let mut g = Garde::new();
        g.rendre(HAUT, 0x400, 10);
        // Les dix envois d'avant son retour sont finis.
        assert!(!g.reprendre(&(HAUT..HAUT + 0x200), 12, 10));
        // Un seul ne l'est pas.
        assert!(!g.reprendre(&(HAUT + 0x400..HAUT + 0x500), 12, 9), "à côté");
        assert!(g.reprendre(&(HAUT + 0x300..HAUT + 0x500), 12, 9));
        assert!(!g.reprendre(&(HAUT..HAUT + 0x200), 12, 9), "déjà reprise");
        assert_eq!(
            g.rendue(HAUT + 0x3FF),
            Some(Rendue {
                at: HAUT,
                octets: 0x400,
                envoi: 10,
                reprise: 12
            })
        );
        assert_eq!(g.rendue(HAUT + 0x400), None);
        // Rendue encore : c'est ce retour-là qui compte.
        g.rendre(HAUT, 0x100, 14);
        assert_eq!(g.rendue(HAUT).unwrap().envoi, 14);
        assert!(g.reprendre(&(HAUT..HAUT + 0x100), 15, 13));
    }

    #[test]
    fn hnh_garde_les_souvenirs_ont_une_limite() {
        let mut g = Garde::new();
        for i in 0..SOUVENIRS as u64 + 3 {
            g.rendre(i * 0x100, 0x100, i);
        }
        assert_eq!(g.rendues.len(), SOUVENIRS);
        assert_eq!(
            (g.rendue(0x250), g.rendue(0x350).map(|r| r.envoi)),
            (None, Some(3))
        );
    }

    #[test]
    fn hnh_garde_dit_ce_qu_il_a_vu() {
        assert_eq!(
            texte(0.25, 41.0, 0, false),
            " ; garde-fou, par image : 41.0 structures serrées mises à jour, 0.25 places reprises avant la fin des envois d'avant leur \
             retour ; depuis le début : 0 rendues avant la fin d'une liste"
        );
        assert!(
            texte(0.0, 0.0, 2, true)
                .ends_with("2 rendues avant la fin d'une liste (structures serrées coupées)")
        );
        let dit = trop_tot(HAUT, 512, &[7], &[], 20, 18);
        assert!(
            dit.contains("0x7a6d1000 (512 octets)")
                && dit.contains("[7] qui l'écrivent")
                && dit.contains("commencés 20, finis 18")
        );
        let libre = Rendue {
            at: HAUT,
            octets: 64,
            envoi: 5,
            reprise: 0,
        };
        assert!(
            souvenir(libre, 9, 8).contains("à l'envoi 5 (64 octets à 0x7a6d1000), libre depuis")
        );
        assert!(
            souvenir(
                Rendue {
                    reprise: 6,
                    ..libre
                },
                9,
                8
            )
            .contains("reprise à l'envoi 6")
        );
    }
}
