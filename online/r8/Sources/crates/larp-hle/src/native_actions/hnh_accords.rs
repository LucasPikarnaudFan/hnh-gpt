//! HNH build (`LARP_HNH_COMBINAISONS=1`; `on`, `true`; off by default): which
//! presses of two buttons at once the title waits for, and how far they are.
//!
//! The title takes some actions from two pad buttons that go down together:
//! both stick clicks, both bumpers (Series 1.0.2.1, read in the title while
//! it ran and in its code). Such a mapping has one step with two conditions,
//! each a press of its own source, and a time: both presses have to come
//! within 99 ms of the first. Past it the mapping gives up, and starts over
//! only once let go. Two thumbs do that without a thought; two keys pressed
//! one after the other, as the prompt "Ctrl C" asks for, do not.
//!
//! Whether a pair was taken shows on its control, not on its mapping: the
//! title sets the mapping's state "met", takes the control and puts the
//! mapping back at rest in one and the same update. The control keeps the
//! number of the update that last took it.
//!
//! [`note`] looks at those mappings in the title's own input update, under
//! its lock, and [`maintenant`] tells the keyboard's side
//! (`gameinput::hnh_combinaisons`), which gives the title both in one reading.
//! Read only: nothing of the title's is written.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{
    CLASS_STEPS, CONTROL_FLAGS_OFFSET, CONTROL_SIZE, NO_SOURCE, SOURCES_CAP, control_enabled,
    controls_header, ptr_ok,
};

/// The pairs, as the title numbers its pad sources: both stick clicks, both
/// bumpers. `gameinput::hnh_combinaisons` has their buttons in this order.
pub(crate) const PAIRES: [[u32; 2]; 2] = [[0x300a, 0x300d], [0x3008, 0x300b]];

/// A condition met by a source going down (1 is held, 5 is let go).
const APPUI: u32 = 3;
/// A mapping's state: at rest, or one button down and waiting for the other
/// (5 and 6). Any other waits for a button to be let go: 1 where another
/// action of the same button was taken, 3 where this one was. Met (7) and
/// given up (8) last no longer than the update that sets them.
const AU_REPOS: u32 = 4;
const EN_COURS: [u32; 2] = [5, 6];

/// The title's count of its input updates, a byte that wraps: one more as each starts.
const COMPTEUR: u64 = 0x0ab7_a314;
/// In a control's record: the update that last took it, while [`PRISE`] is among its flags.
const PRISE_A: u64 = 0x114;
const PRISE: u8 = 0x01;

/// Whether `LARP_HNH_COMBINAISONS` is `1` (`on`, `true`).
pub(crate) fn actif() -> bool {
    static ACTIF: OnceLock<bool> = OnceLock::new();
    *ACTIF.get_or_init(|| {
        let actif = std::env::var("LARP_HNH_COMBINAISONS")
            .is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"));
        if actif {
            tracing::info!("HNH, combinaisons : deux touches d'une combinaison sont donnees ensemble au jeu");
        }
        actif
    })
}

/// How a pair stands in the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Accord {
    /// The title waits for it: an active mapping of an enabled control.
    pub(crate) attendu: bool,
    /// Every one that waits is at rest: both buttons may go down.
    pub(crate) repos: bool,
    /// One may still be met without a button let go first.
    pub(crate) possible: bool,
    /// The title's own number for its last input update.
    compteur: u8,
    /// The title's input updates so far; it wraps.
    pub(crate) tour: u32,
    /// How many updates ago one was last taken; 255 is long ago, or never.
    pub(crate) age: u8,
}

impl Default for Accord {
    fn default() -> Self {
        Self { attendu: false, repos: false, possible: false, compteur: 0, tour: 0, age: u8::MAX }
    }
}

impl Accord {
    /// Whether one was taken after update `tour`.
    pub(crate) fn pris_depuis(self, tour: u32) -> bool {
        self.age != u8::MAX && u32::from(self.age) < self.tour.wrapping_sub(tour)
    }

    fn code(self) -> u64 {
        u64::from(self.attendu)
            | u64::from(self.repos) << 1
            | u64::from(self.possible) << 2
            | u64::from(u8::MAX - self.age) << 8
            | u64::from(self.compteur) << 16
            | u64::from(self.tour) << 32
    }

    fn lu(code: u64) -> Self {
        Self {
            attendu: code & 1 != 0,
            repos: code & 2 != 0,
            possible: code & 4 != 0,
            compteur: (code >> 16) as u8,
            tour: (code >> 32) as u32,
            age: u8::MAX - (code >> 8) as u8,
        }
    }

    /// After the update the title numbers `compteur`, from what it left.
    fn suivant(self, vu: Vu, compteur: u8) -> Self {
        // The same number again: no update came between the two looks.
        let nouveau = compteur != self.compteur;
        Self {
            attendu: vu.attendus != 0,
            repos: vu.attendus != 0 && vu.repos == vu.attendus,
            possible: vu.repos + vu.en_cours != 0,
            compteur,
            tour: self.tour.wrapping_add(u32::from(nouveau)),
            age: match nouveau {
                true if vu.pris != 0 => 0,
                true => self.age.saturating_add(1),
                false => self.age,
            },
        }
    }
}

/// What one update left of a pair: its mappings that wait, how many of them
/// are at rest or under way, and how many had their control taken in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Vu {
    attendus: u32,
    repos: u32,
    en_cours: u32,
    pris: u32,
}

impl Vu {
    /// Counts one mapping that waits, at `etat`, its control `prise` in this update or not.
    fn ajoute(&mut self, etat: u32, prise: bool) {
        self.attendus += 1;
        self.repos += u32::from(etat == AU_REPOS);
        self.en_cours += u32::from(EN_COURS.contains(&etat));
        self.pris += u32::from(prise);
    }
}

/// For the keyboard side's tests: the next update of a title whose mappings
/// of the pair are left at `etats`, their control `prise` in it or not.
#[cfg(test)]
pub(crate) fn tour_d_essai(avant: Accord, etats: &[u32], prise: bool) -> Accord {
    let mut vu = Vu::default();
    etats.iter().for_each(|&etat| vu.ajoute(etat, prise));
    Accord::lu(avant.suivant(vu, avant.compteur.wrapping_add(1)).code())
}

static ACCORDS: [AtomicU64; PAIRES.len()] = [const { AtomicU64::new(0) }; PAIRES.len()];

/// How the pairs stand, as of the title's last input update.
pub(crate) fn maintenant() -> [Accord; PAIRES.len()] {
    std::array::from_fn(|i| Accord::lu(ACCORDS[i].load(Ordering::Acquire)))
}

/// Looks at the pairs' mappings.
///
/// # Safety
/// `base` is the mapped image of `super::BUILD`, on the title's input-update
/// thread, with its control system's lock held.
pub(super) unsafe fn note(base: u64) {
    if !actif() {
        return;
    }
    let (count, controls) = unsafe { controls_header(base) }.unwrap_or((0, 0));
    let hdr = (base as usize + SOURCES_CAP) as *const u8;
    let groups = (unsafe { hdr.cast::<u32>().read_unaligned() } & 0x0fff_ffff) as usize;
    let table = unsafe { hdr.add(8).cast::<u64>().read_unaligned() };
    let compteur = unsafe { ((base + COMPTEUR) as *const u8).read() };
    let vus = unsafe { regarde(base, groups, table, count, controls, compteur) };
    for (accord, vu) in ACCORDS.iter().zip(vus) {
        // The only writer: a load and a store make the update.
        let avant = Accord::lu(accord.load(Ordering::Relaxed));
        accord.store(avant.suivant(vu, compteur).code(), Ordering::Release);
    }
}

unsafe fn u32_a(at: u64) -> u32 {
    unsafe { (at as *const u32).read_unaligned() }
}

unsafe fn u64_a(at: u64) -> u64 {
    unsafe { (at as *const u64).read_unaligned() }
}

/// Whether the title took `commande` in the update it numbers `compteur`.
unsafe fn prise(controls: u64, count: usize, commande: u16, compteur: u8) -> bool {
    if controls == 0 || usize::from(commande) >= count {
        return false;
    }
    let fiche = controls + (usize::from(commande) * CONTROL_SIZE) as u64;
    let octet = |ou: u64| unsafe { ((fiche + ou) as *const u8).read() };
    octet(CONTROL_FLAGS_OFFSET) & PRISE != 0 && octet(PRISE_A) == compteur
}

/// The pairs' mappings, from the records of each pair's first source, after the update numbered `compteur`.
unsafe fn regarde(
    base: u64,
    groups: usize,
    table: u64,
    count: usize,
    controls: u64,
    compteur: u8,
) -> [Vu; PAIRES.len()] {
    let mut vus = [Vu::default(); PAIRES.len()];
    if groups == 0 || groups >= 4096 || !ptr_ok(table) {
        return vus;
    }
    for group in 0..groups {
        let bloc = table + (group * 0x790) as u64;
        for j in 0..16u64 {
            if unsafe { ((bloc + j) as *const u8).read() } >= 0x80 {
                continue;
            }
            let fiche = bloc + 0x10 + j * 0x78;
            let source = unsafe { u32_a(fiche) };
            let Some(i) = PAIRES.iter().position(|paire| paire[0] == source) else {
                continue;
            };
            for (nombre, liste) in [(0x0c, 0x10), (0x1c, 0x20)] {
                let nombre = unsafe { u32_a(fiche + nombre) } as usize;
                let liste = unsafe { u64_a(fiche + liste) };
                if nombre == 0 || nombre > 256 || !ptr_ok(liste) {
                    continue;
                }
                for k in 0..nombre {
                    let lien = unsafe { u64_a(liste + (k * 8) as u64) };
                    if !ptr_ok(lien) {
                        continue;
                    }
                    let commande = unsafe { u32_a(lien + 0x18) } as u16;
                    let pris = unsafe { prise(controls, count, commande, compteur) };
                    let attend = unsafe { ((lien + 0x41) as *const u8).read() } == 1
                        && unsafe { control_enabled(controls, count, commande) };
                    if !(pris || attend) || !unsafe { ensemble(base, lien, PAIRES[i]) } {
                        continue;
                    }
                    if attend {
                        vus[i].ajoute(unsafe { u32_a(lien + 0x1c) }, pris);
                    } else {
                        // Taken, and no longer waited for since: still what the two keys did.
                        vus[i].pris += 1;
                    }
                }
            }
        }
    }
    vus
}

/// Whether `lien` is one step that both sources of `paire` have to go down for.
unsafe fn ensemble(base: u64, lien: u64, paire: [u32; 2]) -> bool {
    let (classe, regle, sources) = unsafe { (u64_a(lien), u64_a(lien + 8), u64_a(lien + 0x10)) };
    if classe.wrapping_sub(base) != CLASS_STEPS || !ptr_ok(regle) || !ptr_ok(sources) {
        return false;
    }
    let (paliers, palier) = unsafe { (u32_a(regle + 0x14), u64_a(regle + 0x18)) };
    let (nombre, entrees) = unsafe { (u32_a(sources + 4), u64_a(sources + 8)) };
    if paliers != 1 || !ptr_ok(palier) || !(2..=32).contains(&nombre) || !ptr_ok(entrees) {
        return false;
    }
    let (conditions, condition) = unsafe { (u32_a(palier + 4), u64_a(palier + 8)) };
    if conditions != 2 || !ptr_ok(condition) {
        return false;
    }
    // Each condition: the rank of its source, and what the source has to do.
    let demande = |j: u64| -> Option<u32> {
        let rang = unsafe { u32_a(condition + j * 8) } & 0xffff;
        let quoi = unsafe { u32_a(condition + j * 8 + 4) };
        if quoi != APPUI || rang >= nombre {
            return None;
        }
        let entree = entrees + u64::from(rang) * 12;
        let (source, seconde) = unsafe { (u32_a(entree), u32_a(entree + 4)) };
        (seconde == NO_SOURCE).then_some(source)
    };
    match (demande(0), demande(1)) {
        (Some(a), Some(b)) => [a, b] == paire || [b, a] == paire,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u64 = 0x1_4000_0000;

    /// A mapping of the title in this process's memory, kept alive with it.
    struct Lien {
        octets: Box<[u64; 12]>,
        _tenus: Vec<Box<[u32]>>,
    }

    fn mots(bas: u32, haut: u32) -> u64 {
        u64::from(bas) | u64::from(haut) << 32
    }

    /// `sources`: each entry's source; `conditions`: rank and kind of each; `etat`: the mapping's state.
    fn lien(classe: u64, sources: &[u32], paliers: u32, conditions: &[(u32, u32)], commande: u32, etat: u32) -> Lien {
        let mut tenus: Vec<Box<[u32]>> = Vec::new();
        let mut garde = |mots: Vec<u32>| -> u64 {
            let bloc = mots.into_boxed_slice();
            let ou = bloc.as_ptr() as u64;
            tenus.push(bloc);
            ou
        };
        let pointeur = |ou: u64| [ou as u32, (ou >> 32) as u32];
        let entrees = garde(sources.iter().flat_map(|&s| [s, NO_SOURCE, 0]).collect());
        let [a, b] = pointeur(entrees);
        let jeu = garde(vec![sources.len() as u32, sources.len() as u32, a, b]);
        let suite = garde(conditions.iter().flat_map(|&(rang, quoi)| [rang, quoi]).collect());
        let [a, b] = pointeur(suite);
        let n = conditions.len() as u32;
        let palier = garde(vec![n, n, a, b, 0, 0, 0, 0, 0, 0, 0x0063, 0]);
        let [a, b] = pointeur(palier);
        let regle = garde(vec![0, 0, 1, 0, paliers, paliers, a, b]);
        let mut octets = Box::new([0u64; 12]);
        octets[0] = BASE + classe;
        octets[1] = regle;
        octets[2] = jeu;
        octets[3] = mots(commande, etat);
        octets[8] = 1 << 8; // active, at +0x41
        Lien { octets, _tenus: tenus }
    }

    /// One record of the source map holding `liens` under `source`.
    fn table(source: u32, liens: &[&Lien]) -> (Vec<u64>, Vec<u64>) {
        let liste: Vec<u64> = liens.iter().map(|l| l.octets.as_ptr() as u64).collect();
        let mut bloc = vec![0xffu8; 0x790];
        bloc[3] = 5; // the fourth place is taken
        let fiche = 0x10 + 3 * 0x78;
        bloc[fiche..fiche + 0x78].fill(0);
        bloc[fiche..fiche + 4].copy_from_slice(&source.to_le_bytes());
        bloc[fiche + 0x0c..fiche + 0x10].copy_from_slice(&(liste.len() as u32).to_le_bytes());
        bloc[fiche + 0x10..fiche + 0x18].copy_from_slice(&(liste.as_ptr() as u64).to_le_bytes());
        let mots = bloc.chunks_exact(8).map(|m| u64::from_le_bytes(m.try_into().unwrap())).collect();
        (mots, liste)
    }

    fn vus(source: u32, liens: &[&Lien]) -> [Vu; PAIRES.len()] {
        let (bloc, _liste) = table(source, liens);
        unsafe { regarde(BASE, 1, bloc.as_ptr() as u64, 0, 0, 0) }
    }

    const DEUX: &[(u32, u32)] = &[(0, APPUI), (1, APPUI)];

    fn vu(etats: &[u32]) -> Vu {
        let mut vu = Vu::default();
        etats.iter().for_each(|&etat| vu.ajoute(etat, false));
        vu
    }

    #[test]
    fn les_deux_sticks_sont_vus_avec_leur_etat() {
        let repos = lien(CLASS_STEPS, &[0x300a, 0x300d], 1, DEUX, 462, AU_REPOS);
        let abandon = lien(CLASS_STEPS, &[0x300d, 0x300a], 1, DEUX, 444, 1);
        let en_cours = lien(CLASS_STEPS, &[0x300a, 0x300d], 1, DEUX, 444, 6);
        assert_eq!(vus(0x300a, &[&repos])[0], vu(&[AU_REPOS]));
        assert_eq!(vus(0x300a, &[&repos, &abandon])[0], vu(&[AU_REPOS, 1]));
        assert_eq!(vus(0x300a, &[&repos, &en_cours])[0], vu(&[AU_REPOS, 6]));
        assert_eq!(vus(0x300a, &[&repos])[1], Vu::default());
        let epaules = lien(CLASS_STEPS, &[0x3008, 0x300b], 1, DEUX, 203, AU_REPOS);
        assert_eq!(vus(0x3008, &[&epaules])[1], vu(&[AU_REPOS]));
    }

    #[test]
    fn le_reste_du_jeu_n_est_pas_une_combinaison() {
        let mut eteint = lien(CLASS_STEPS, &[0x300a, 0x300d], 1, DEUX, 462, 0);
        eteint.octets[8] = 0;
        for autre in [
            eteint,
            // Held for 100 ms, a double press, RB held with the d-pad, another pair, another class.
            lien(CLASS_STEPS, &[0x300a], 2, &[(0, APPUI)], 508, AU_REPOS),
            lien(CLASS_STEPS, &[0x300a, 0x300d], 1, &[(0, 1), (1, APPUI)], 248, AU_REPOS),
            lien(CLASS_STEPS, &[0x300a, 0x300d], 2, DEUX, 1, AU_REPOS),
            lien(CLASS_STEPS, &[0x300a, 0x3002], 1, DEUX, 2, AU_REPOS),
            lien(CLASS_STEPS, &[0x300a, 0x300d], 1, &[(0, APPUI), (0, APPUI)], 3, AU_REPOS),
            lien(super::super::CLASS_PLAIN, &[0x300a, 0x300d], 1, DEUX, 4, AU_REPOS),
        ] {
            assert_eq!(vus(0x300a, &[&autre]), [Vu::default(); PAIRES.len()]);
        }
        assert_eq!(unsafe { regarde(BASE, 0, 0, 0, 0, 0) }, [Vu::default(); PAIRES.len()]);
    }

    #[test]
    fn une_commande_interdite_n_attend_rien() {
        let repos = lien(CLASS_STEPS, &[0x300a, 0x300d], 1, DEUX, 1, AU_REPOS);
        let (bloc, _liste) = table(0x300a, &[&repos]);
        let mut commandes = vec![0u64; 2 * CONTROL_SIZE / 8];
        let voir = |commandes: &[u64], compteur: u8| unsafe {
            regarde(BASE, 1, bloc.as_ptr() as u64, 2, commandes.as_ptr() as u64, compteur)
        }[0];
        assert_eq!(voir(&commandes, 0), Vu::default());
        let mut ecris = |commande: usize, ou: u64, octet: u8| {
            let ou = commande * CONTROL_SIZE + ou as usize;
            commandes[ou / 8] &= !(0xff << (ou % 8 * 8));
            commandes[ou / 8] |= u64::from(octet) << (ou % 8 * 8);
            commandes.clone()
        };
        let permise = super::super::CONTROL_ENABLED_BIT;
        assert_eq!(voir(&ecris(1, CONTROL_FLAGS_OFFSET, permise), 0), vu(&[AU_REPOS]));
        // Taken by update 201, and no other: neither the next, nor the number alone, nor another control's.
        ecris(1, PRISE_A, 201);
        assert_eq!(voir(&ecris(0, PRISE_A, 201), 201).pris, 0);
        assert_eq!(voir(&ecris(0, CONTROL_FLAGS_OFFSET, permise | PRISE), 201).pris, 0);
        let prises = ecris(1, CONTROL_FLAGS_OFFSET, permise | PRISE);
        assert_eq!([200, 201, 202].map(|compteur| voir(&prises, compteur).pris), [0, 1, 0]);
        assert_eq!(voir(&prises, 201).attendus, 1);
    }

    #[test]
    fn l_etat_publie_se_relit_et_compte_les_tours() {
        let mut accord = Accord::lu(0);
        assert_eq!(accord, Accord::default());
        accord.tour = u32::MAX - 1;
        accord.compteur = 254;
        let depart = accord.tour;
        let mut suite = |etats: &[u32], prise: bool| {
            accord = tour_d_essai(accord, etats, prise);
            accord
        };
        let a = suite(&[4, 4], false);
        assert!(a.attendu && a.repos && a.possible && !a.pris_depuis(depart));
        let a = suite(&[6, 4], false);
        assert!(a.attendu && !a.repos && a.possible && !a.pris_depuis(depart));
        // Across the wrap of both counts.
        let a = suite(&[4, 3], true);
        assert!(a.attendu && !a.repos && a.possible && a.pris_depuis(depart));
        assert!(!a.pris_depuis(a.tour), "taken in this update, not after");
        assert_eq!((a.compteur, a.tour), (1, 1));
        let a = suite(&[], false);
        assert!(!a.attendu && !a.repos && !a.possible && a.pris_depuis(depart));
        let apres = a.tour;
        // Long ago is never again "since".
        for _ in 0..70_000 {
            assert!(!suite(&[4, 4], false).pris_depuis(apres));
        }
    }

    #[test]
    fn chaque_prise_compte_et_un_regard_sans_mise_a_jour_non() {
        let mut a = tour_d_essai(Accord::default(), &[6], false);
        let depart = a.tour;
        a = tour_d_essai(a, &[3], true);
        assert!(a.pris_depuis(depart) && a.attendu && !a.possible && !a.repos);
        // Looked at again before the title's next update: the same press.
        let encore = a.suivant(vu(&[4]), a.compteur);
        assert!(encore.repos && encore.tour == a.tour && encore.age == a.age);
        assert!(!encore.pris_depuis(a.tour));
        let milieu = a.tour;
        for etat in [3, 1, 4] {
            a = tour_d_essai(a, &[etat], false);
            assert!(a.attendu && a.possible == (etat == 4) && a.repos == (etat == 4));
            assert!(!a.pris_depuis(milieu));
        }
        // Two updates in a row are two presses.
        a = tour_d_essai(a, &[4], true);
        let premier = a.tour;
        assert!(a.pris_depuis(milieu) && !a.pris_depuis(premier));
        assert!(tour_d_essai(a, &[4], true).pris_depuis(premier));
    }

    #[test]
    fn une_prise_compte_meme_si_la_commande_n_est_plus_attendue() {
        // The press changed what the title waits for: control 1, taken by update 201, is off
        // or not allowed when looked at, and control 2 waits for the same two buttons.
        let deux = lien(CLASS_STEPS, &[0x300a, 0x300d], 1, DEUX, 2, AU_REPOS);
        for (active, permise, attendus) in [(true, true, 2), (false, true, 1), (true, false, 1), (false, false, 1)] {
            for (numero, pris) in [(201, 1), (200, 0)] {
                let mut une = lien(CLASS_STEPS, &[0x300a, 0x300d], 1, DEUX, 1, 3);
                if !active {
                    une.octets[8] = 0;
                }
                let (bloc, _liste) = table(0x300a, &[&une, &deux]);
                let mut octets = vec![0u8; 3 * CONTROL_SIZE];
                octets[CONTROL_SIZE + PRISE_A as usize] = numero;
                octets[CONTROL_SIZE + CONTROL_FLAGS_OFFSET as usize] =
                    PRISE | if permise { super::super::CONTROL_ENABLED_BIT } else { 0 };
                octets[2 * CONTROL_SIZE + CONTROL_FLAGS_OFFSET as usize] = super::super::CONTROL_ENABLED_BIT;
                let mots: Vec<u64> =
                    octets.chunks_exact(8).map(|m| u64::from_le_bytes(m.try_into().unwrap())).collect();
                let vu = unsafe { regarde(BASE, 1, bloc.as_ptr() as u64, 3, mots.as_ptr() as u64, 201) }[0];
                assert_eq!((vu.attendus, vu.pris), (attendus, pris), "{active} {permise} {numero}");
            }
        }
    }
}
