use super::super::{ENTRY, FRAMED_MOST, PAGE, PAGES, PLACED_TABLE, TABLE, carried_entry, entry_made, entry_words};
use super::*;
use crate::descriptor::{CONSTANT, DecodedRecord, Record, record_from_words, record_words};
use std::sync::atomic::Ordering::Release;

/// Un tirage sans dépendance.
struct Tirage(u64);
impl Tirage {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[repr(align(32))]
struct Enregistrement([u32; 8]);

fn ici(e: &Enregistrement) -> u64 {
    e.0.as_ptr() as u64
}

/// Des numéros d'entrée qu'aucun autre essai n'emploie.
const MES_ENTREES: u32 = ((PAGES - 3) * PAGE) as u32;

/// L'entrée que la liaison lira pour l'enregistrement en `ici`, par son chemin à elle ([`super::super::quick`]).
fn entree_de_la_liaison(ici: u64) -> Option<&'static Entry> {
    let Some(DecodedRecord::Staged(r)) = record_from_words(record_words(ici)) else { return None };
    match r.generation >> KIND_SHIFT {
        0 => entry_made(r.i),
        PLACED | MIP if r.carried[3] == ENTRY => PLACED_TABLE.made(carried_entry(&r)?.0),
        _ => None,
    }
}

#[test]
fn un_enregistrement_mene_a_l_entree_que_la_liaison_lira() {
    for table in [&TABLE, &PLACED_TABLE] {
        table.entry(MES_ENTREES).expect("une page neuve");
    }
    let mut t = Tirage(0x5EED_2912);
    let mut trouvees = [0; 2];
    for _ in 0..200_000 {
        let r = t.suivant();
        let i = MES_ENTREES + (r as u32 % (2 * PAGE as u32)); // une page faite, une qui ne l'est pas
        let kind = (r >> 32) as u32 & 3;
        let generation = kind << KIND_SHIFT | (r >> 40) as u32;
        let vierge = Record { i, generation, carried: [0; 5] };
        let carried = match (r >> 34) & 7 {
            0..4 => entry_words(&vierge, MES_ENTREES + t.suivant() as u32 % (2 * PAGE as u32), (r >> 41) as u32),
            4 => [t.suivant() as u32, 1, 0, (r >> 36) as u32 % FRAMED_MOST as u32, 1],
            5 => [t.suivant() as u32, 1, 0, 0xFFFF_FD00, 1],
            6 => [0; 5],
            _ => std::array::from_fn(|_| t.suivant() as u32),
        };
        let tag = if r >> 60 == 0 { t.suivant() as u32 } else { VIEW_TAG };
        let [a, b, c, d, controle] = carried;
        let e = Enregistrement([tag, i, generation, a, b, c, d, controle]);
        let avant = e.0;
        // SAFETY: un enregistrement à nous.
        let suivi = unsafe { suite(ici(&e), None) };
        assert_eq!(e.0, avant, "rien n'est ecrit");
        // SAFETY: le même.
        let repris = unsafe { suite(ici(&e), Some(&record_words(ici(&e)))) };
        assert!(repris.is_none(), "un enregistrement qui n'a pas change est repris sans ses entrees");
        assert!(tag == VIEW_TAG && kind != CONSTANT || suivi.is_none(), "ni un autre mot, ni une constante n'ont d'entree");
        if let Some(b) = entree_de_la_liaison(ici(&e)) {
            match suivi.map(|s| s.0) {
                Some(Ou::Entree(a)) => assert!(std::ptr::eq(a, b), "{:x?}", e.0),
                _ => panic!("la liaison lira une entree que l'avance n'a pas suivie : {:x?}", e.0),
            }
            trouvees[usize::from(kind != 0)] += 1;
        }
    }
    assert!(trouvees.iter().all(|&n| n > 10_000), "trop peu d'entrees suivies : {trouvees:?}");
}

#[test]
fn une_adresse_de_travers_ou_des_bits_au_hasard_ne_font_rien() {
    let mut t = Tirage(77);
    let mut place = [0u64; 9];
    for _ in 0..200_000 {
        for m in &mut place {
            *m = t.suivant();
        }
        if t.suivant() & 1 == 0 {
            place[0] = place[0] & !0xFFFF_FFFF | u64::from(VIEW_TAG);
        }
        let avant = place;
        let de_travers = place.as_ptr() as u64 + 4;
        // SAFETY: 32 octets à nous, à partir de l'une ou l'autre adresse.
        let (a, b) = unsafe { (suite(place.as_ptr() as u64, None), suite(de_travers, None)) };
        assert!(b.is_none(), "une adresse qui n'est pas alignee n'est pas lue");
        // (Une suite trouvée se suit sans faute, même si son entrée est vide.)
        if let Some(s) = a {
            let _ = s.vue();
        }
        assert_eq!(place, avant);
    }
    // Aucune adresse demandée au cache ne fait faute, ni une table qui dépasse la mémoire.
    for ou in [0, 1, 64, usize::MAX, usize::MAX - 63, 0x7FFF_FFFF_FFC0, 0x8000_0000_0000] {
        lire(ou);
    }
    for ici in [0, 31, u64::MAX - 100, u64::MAX] {
        enregistrement(ici);
    }
    for n in [0, 1, 7, 8, 9, 384] {
        paquet(&vec![0; n]);
    }
}

#[test]
fn la_vue_d_une_entree_est_la_sienne() {
    let i = MES_ENTREES + PAGE as u32 * 2 + 5;
    let e = TABLE.entry(i).expect("une page neuve");
    let s = Suite(Ou::Entree(e));
    assert!(s.vue().is_none(), "une entree vide ne mene a rien");
    // Une adresse quelconque : elle n'est que demandée au cache, jamais lue. Rendue avant de partir.
    e.view.store(0x10 as *mut Kept, Release);
    e.key.store(u64::from(7 | TEXTURE) << 32 | 12, Release);
    let vue = s.vue();
    e.key.store(0, Release);
    e.view.store(std::ptr::null_mut(), Release);
    // (Sans tas de vues de la carte, aucun numéro.)
    assert_eq!(vue, numbered(12).map(|n| (n, true)));
}

/// Les champs que la liaison lit d'une vue gardée sont sur les lignes demandées, à peu près où que l'objet commence : s'il
/// en manque beaucoup, la vue a changé de forme et [`Suite::vue`] est à revoir (une question de vitesse, pas de justesse).
#[test]
fn les_lignes_d_une_vue_sont_demandees() {
    let demandees = |ici: usize| {
        [
            offset_of!(Kept, range),
            offset_of!(Kept, view),
            offset_of!(Kept, resolved),
            offset_of!(Kept, staged) + offset_of!(Staged, index),
            offset_of!(Kept, is_texture),
        ]
        .map(|o| (ici + o) / 64)
    };
    let lus = [
        ("range", offset_of!(Kept, range)),
        ("texture", offset_of!(Kept, texture)),
        ("view", offset_of!(Kept, view)),
        ("resolved", offset_of!(Kept, resolved)),
        ("staged.index", offset_of!(Kept, staged) + offset_of!(Staged, index)),
        ("is_texture", offset_of!(Kept, is_texture)),
        ("met", offset_of!(Kept, met)),
    ];
    // (Un `Arc` commence par ses deux comptes ; l'allocateur rend des blocs alignés sur 16 au moins.)
    let mut absents = Vec::new();
    for debut in (0..64).step_by(16) {
        let ici = 0x10_0000 + debut + 16;
        absents.extend(lus.iter().filter(|(_, o)| !demandees(ici).contains(&((ici + o) / 64))).map(|l| (l.0, debut)));
    }
    println!("Kept {} octets, Framed {}, Entry {}, {lus:?} ; absents {absents:?}", size_of::<Kept>(), size_of::<Framed>(), size_of::<Entry>());
    assert!(absents.len() <= 4, "{absents:?}");
}
