use super::*;
use crate::descriptor::test_view_heap;
use crate::draw::{Built, Root};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect,
};

struct Tirage(u64);
impl Tirage {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn moins_de(&mut self, n: u64) -> u64 {
        self.suivant() % n
    }
}

/// Une page à nous entre deux pages interdites : lire un octet de trop, avant ou après, arrête l'essai.
struct Page(usize);
impl Page {
    fn neuve() -> Page {
        // SAFETY: trois pages neuves, les deux du bord interdites.
        unsafe {
            let p = VirtualAlloc(std::ptr::null(), 3 * 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            assert!(!p.is_null());
            let mut avant = 0;
            assert_ne!(VirtualProtect(p, 4096, PAGE_NOACCESS, &mut avant), 0);
            assert_ne!(VirtualProtect(p.byte_add(2 * 4096), 4096, PAGE_NOACCESS, &mut avant), 0);
            Page(p as usize)
        }
    }
    fn debut(&self) -> usize {
        self.0 + 4096
    }
    fn mots(&mut self) -> &mut [u64] {
        // SAFETY: la page du milieu, à nous seuls.
        unsafe { std::slice::from_raw_parts_mut(self.debut() as *mut u64, 512) }
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: réservée par `neuve`.
        unsafe { VirtualFree(self.0 as *mut _, 0, MEM_RELEASE) };
    }
}

#[test]
fn seul_ce_que_le_reglage_dit_l_allume() {
    for (demande, mode) in [
        (None, Mode::Eteint),
        (Some(""), Mode::Eteint),
        (Some("0"), Mode::Eteint),
        (Some("oui"), Mode::Eteint),
        (Some("1"), Mode::Allume),
        (Some(" 1 "), Mode::Allume),
        (Some("essai"), Mode::Essai),
    ] {
        assert_eq!(Mode::de(demande), mode, "{demande:?}");
    }
}

/// Le tas de vues de 32 places finit pile sur une page interdite, puis commence juste après une autre : des tables
/// partout, qui dépassent, ou d'un autre tas, des entrées connues qui dépassent aussi, des places que l'état n'a pas.
#[test]
fn rien_n_est_lu_hors_du_tas_de_vues() {
    let mut page = Page::neuve();
    let mut t = Tirage(0xA7A7);
    for m in page.mots() {
        *m = t.suivant();
    }
    let vu = Seen::default();
    let mut places: [Vec<SlotTable>; 2] = Default::default();
    places.iter_mut().for_each(|p| p.resize_with(5, SlotTable::default));
    let mut retenues = 0;
    for debut in [page.debut(), page.debut() + 4096 - 32 * 32] {
        let mut tas = test_view_heap();
        tas.start = debut as u64;
        let ici = &raw const *tas as usize;
        for _ in 0..20_000 {
            let mut a = Avance::default();
            let posees = t.moins_de(2 * TABLES as u64) as usize;
            for _ in 0..posees {
                let table = match t.moins_de(8) {
                    0 => t.suivant(),
                    1 => tas.start.wrapping_sub(32),
                    2 => tas.start + 32 * 32,
                    3 => tas.start + t.moins_de(32 * 32), // de travers
                    _ => tas.start + 32 * t.moins_de(32),
                };
                let place = (t.moins_de(2) == 1, t.moins_de(7) as u32);
                let layout = 0x1000 + t.moins_de(3) * 64;
                let mut connues = None;
                if let Some(at) = places[usize::from(place.0)].get_mut(place.1 as usize) {
                    at.table = table;
                    at.described = match t.moins_de(8) {
                        0 => Described::None,
                        1 => Described::Persistent(3),
                        _ => Described::Transient(layout),
                    };
                    if t.moins_de(2) == 0 {
                        at.built.layout = 0x1000 + t.moins_de(3) * 64;
                        at.built.entries = (0..t.moins_de(40)).map(|_| (t.suivant() as u32) >> t.moins_de(32)).collect();
                        at.built.records = (0..t.moins_de(40)).map(|_| [t.suivant(); 4]).collect();
                    }
                    connues = (at.built.layout == layout).then(|| at.built.entries.clone());
                }
                a.table(place, table, connues.as_deref());
            }
            assert_eq!(usize::from(a.n), posees.min(TABLES));
            retenues += usize::from(a.n);
            let avant = page.mots().to_vec();
            a.vues(ici, &places, &vu);
            assert_eq!(a.n, 0, "chaque table n'est suivie qu'une fois");
            assert_eq!(page.mots(), avant);
        }
    }
    assert!(retenues > 200_000, "{retenues}");
    // Sans tas lié, rien.
    let mut a = Avance::default();
    a.table((false, 0), page.debut() as u64, None);
    a.vues(0, &places, &vu);
    assert_eq!(a.n, 0);
}

/// Les mêmes commandes du jeu sur deux états, l'un qui demande d'avance et l'autre non : ce que la liaison lira est le
/// même, mot pour mot.
#[test]
fn l_etat_de_la_liste_est_le_meme_avec_ou_sans() {
    let page = Page::neuve();
    let mut tas = test_view_heap();
    tas.start = page.debut() as u64 + 4096 - 32 * 32;
    let ici = &raw const *tas as usize;
    let mut t = Tirage(0xCAFE);
    let mut etats = [State::default(), State::default()];
    for tour in 0..30_000u32 {
        let compute = t.moins_de(2) == 0;
        let slot = t.moins_de(6) as u32;
        let (quoi, a, b) = (t.moins_de(10), t.suivant(), t.suivant());
        for (k, s) in etats.iter_mut().enumerate() {
            if tour % 64 == 0 {
                s.hnh_avance(k == 1, &[a; 384][..b as usize % 385]);
            }
            match quoi {
                0 => s.set_pipeline(std::ptr::null()),
                1 => s.set_view(compute, slot, a, b & 0xFFFF),
                2 => s.set_constants(compute, slot, &[a as u32, b as u32], (a >> 40) as u32 % 4),
                3 if tour % 1000 < 3 => s.reset(std::ptr::null()),
                4 => {
                    // Une liaison a construit la liste de cette table : la prochaine en connaît les entrées.
                    if let Some(at) = s.table_slots[usize::from(compute)].get_mut(slot as usize) {
                        at.built.made = true;
                        at.built.count = b as u32 % 50;
                        at.built.entries = (0..at.built.count).collect();
                        at.built.records = vec![[a; 4]; at.built.count as usize];
                        if let Described::Transient(l) = at.described {
                            at.built.layout = l;
                        }
                    }
                }
                5 => {
                    let State { avance, table_slots, seen, .. } = s;
                    if avance.marche() {
                        avance.vues(ici, table_slots, seen);
                    }
                }
                // (Un quart des tables dans le tas de vues, les autres après sa fin.)
                _ => s.set_table_noted(compute, slot, tas.start + a % 128 * 32, (b % 3 != 0).then_some(0x1000 + b % 5 * 64)),
            }
        }
        let lue = |s: &State| {
            let racines = |r: &[Root]| r.iter().map(|r| format!("{r:?}")).collect::<Vec<_>>();
            let listes = |b: &Built| (b.prior, b.made, b.layout, b.count, b.entries.clone(), b.records.clone());
            let tables = s.table_slots.iter().map(|c| c.iter().map(|t| (t.table, t.described, t.used, listes(&t.built))).collect::<Vec<_>>());
            (s.pipeline, racines(&s.graphics), racines(&s.compute), tables.collect::<Vec<_>>())
        };
        if tour % 16 == 0 {
            assert_eq!(lue(&etats[0]), lue(&etats[1]), "tour {tour}");
        }
    }
    assert!(etats[1].avance.marche() && !etats[0].avance.marche());
}

#[test]
fn les_cases_du_cout_se_suivent() {
    assert_eq!(case(0), 0);
    assert_eq!(case(256), 0);
    assert_eq!(case(272), 1);
    assert_eq!(case(512), 16);
    assert_eq!(case(u64::MAX), CASES - 1);
    let mut avant = 0;
    for t in 256..200_000u64 {
        let k = case(t);
        assert!(k == avant || k == avant + 1, "{t}");
        assert!(debut_de(k) <= t as f64 && (t as f64) < debut_de(k + 1), "{t} : {}", debut_de(k));
        avant = k;
    }
    // Un tirage sur deux, à peu près.
    let faces = (0..100_000).filter(|_| pile_ou_face()).count();
    assert!((48_000..52_000).contains(&faces), "{faces}");
}

/// Un gain de 3 %, celui qui décide, se lit dans la médiane.
#[test]
fn la_mediane_voit_un_gain_de_trois_pour_cent() {
    let mut t = Tirage(4242);
    let mut cotes = [[0u64; CASES]; 2];
    for _ in 0..40_000 {
        // (Une forme de jeu : le gros autour de 26 000 tics, une queue longue.)
        let (a, b) = (t.moins_de(9_000), t.moins_de(100));
        let cout = 21_000 + a + if b < 10 { 40_000 + b * 3_000 } else { 0 };
        cotes[0][case(cout)] += 1;
        cotes[1][case(cout * 97 / 100)] += 1;
    }
    let [sans, avec] = cotes.each_ref().map(|c| mediane(c));
    let gain = 100.0 * (1.0 - avec / sans);
    assert!((2.5..3.5).contains(&gain), "{sans} {avec} : {gain}");
    assert_eq!(mediane(&[0; CASES]), 0.0);
}

#[test]
fn le_bilan_dit_le_cout_d_une_liaison() {
    let c = Compte {
        paquets: AtomicU64::new(0),
        liaisons: AtomicU64::new(0),
        tics: AtomicU64::new(0),
        cases: [const { AtomicU64::new(0) }; CASES],
    };
    for k in 0..100u64 {
        let (liaisons, par_liaison) = (13, 9_000 + 60 * k);
        c.paquets.fetch_add(1, Relaxed);
        c.liaisons.fetch_add(liaisons, Relaxed);
        c.tics.fetch_add(liaisons * par_liaison, Relaxed);
        c.cases[case(par_liaison)].fetch_add(1, Relaxed);
    }
    let (n, moyenne, mediane) = bilan(&c, 3_000.0);
    assert_eq!(n, 100);
    assert!((moyenne - 3.99).abs() < 0.01, "{moyenne}");
    assert!((mediane - 3.99).abs() < 0.1, "{mediane}");
    assert_eq!(bilan(&c, 3_000.0).0, 0, "le compte repart de zero");
}
