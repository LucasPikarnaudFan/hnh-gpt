use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc;

use super::super::tests::{du_haut, est_en_route, lot, lot_qui_dit};
use super::*;

const LONGTEMPS: Duration = Duration::from_secs(20);

static ORDRES_COMMENCES: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static ORDRE: Cell<u64> = const { Cell::new(0) };
}

pub(super) fn commencer_un_ordre() {
    ORDRE.set(ORDRES_COMMENCES.fetch_add(1, Relaxed) + 1);
}

/// Le numéro de l'ordre que ce fil écrit, pour les témoins de ses lots.
pub(crate) fn ordre() -> u64 {
    ORDRE.get()
}

/// 0 : comme en jeu ; 1 : un ordre par lot ; 2 : réunis.
static REUNION: AtomicU8 = AtomicU8::new(0);

/// Pour les bancs, seuls dans leur programme.
pub(crate) fn forcer_reunion(reunis: bool) {
    REUNION.store(1 + u8::from(reunis), Relaxed);
}

pub(super) fn reunion_forcee() -> Option<bool> {
    REUNION.load(Relaxed).checked_sub(1).map(|r| r != 0)
}

/// Ce que la carte refuse, pour l'essai qui le demande : 0, rien ; 1, le tampon d'un ordre réuni ; 2, tous.
static REFUS: AtomicU8 = AtomicU8::new(0);

pub(crate) fn refuser(quoi: u8) {
    REFUS.store(quoi, Relaxed);
}

/// Les tampons refusés : d'ordres réunis, puis les autres.
static REFUSES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(crate) fn refuse(reuni: bool) -> bool {
    let oui = REFUS.load(Relaxed) > u8::from(!reuni);
    REFUSES[usize::from(!reuni)].fetch_add(u64::from(oui), Relaxed);
    oui
}

/// [`REFUSES`], remis à zéro.
pub(crate) fn refuses() -> [u64; 2] {
    REFUSES.each_ref().map(|r| r.swap(0, Relaxed))
}

/// Pour les essais de la carte : un fil d'aide de plus, sur ces cœurs, une fois qu'il tourne.
pub(crate) fn un_fil_de_plus(economes: usize) {
    let avant = PRETS.load(Acquire);
    un_fil(avant, economes);
    let depuis = Instant::now();
    while PRETS.load(Acquire) == avant {
        assert!(depuis.elapsed() < LONGTEMPS, "fil d'aide pas créé");
        std::thread::yield_now();
    }
}

fn file(lots: Vec<Lot>) -> VecDeque<Box<Lot>> {
    lots.into_iter().map(Box::new).collect()
}

/// Un lot de `n` structures à partir de `at`, préparé ou non.
fn lot_de(at: u64, n: u64, prepare: bool) -> Lot {
    let lot = lot(&(0..n).map(|i| at + i * 256).collect::<Vec<_>>());
    if prepare {
        assert!(lot.preparation.faire());
    }
    lot
}

/// Une préparation prise par plusieurs fils à la fois se fait une fois, et ce qu'elle a trouvé se prend une fois.
#[test]
fn une_preparation_se_fait_une_fois() {
    for _ in 0..200 {
        let preparation = Preparation::neuve(Vec::new(), Vec::new());
        assert!(preparation.a_faire() && !preparation.faite());
        let faites = AtomicU64::new(0);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    if preparation.faire() {
                        faites.fetch_add(1, SeqCst);
                    } else {
                        preparation.attendre();
                    }
                    assert!(preparation.faite());
                });
            }
        });
        assert_eq!(faites.load(SeqCst), 1);
        assert!(!preparation.a_faire());
        *verrou(&preparation.etat) = Etat::Faite(Prets { refusees: vec![(7, Refusal::NoCopy)], ..Prets::default() });
        assert_eq!(preparation.prendre().refusees, [(7, Refusal::NoCopy)]);
        assert!(preparation.prendre().refusees.is_empty());
        assert!(preparation.faite(), "prise ou non, personne ne la refait");
    }
}

/// Ce qu'un fil d'aide a commencé, celui qui en a besoin attend qu'il le finisse.
#[test]
fn une_preparation_en_cours_s_attend() {
    let preparation = Preparation::neuve(Vec::new(), Vec::new());
    *verrou(&preparation.etat) = Etat::EnCours;
    preparation.ou_en.store(EN_COURS, Release);
    std::thread::scope(|s| {
        let (dire, entendre) = mpsc::channel();
        let prise = preparation.clone();
        s.spawn(move || dire.send(prise.prendre().refusees).unwrap());
        assert!(entendre.recv_timeout(Duration::from_millis(30)).is_err(), "n'a pas attendu");
        *verrou(&preparation.etat) = Etat::Faite(Prets { refusees: vec![(9, Refusal::Header)], ..Prets::default() });
        preparation.ou_en.store(FAITE, Release);
        preparation.finie.notify_all();
        assert_eq!(entendre.recv_timeout(LONGTEMPS).expect("attend sans fin"), [(9, Refusal::Header)]);
    });
}

/// Des fils d'aide font tout ce qu'on leur confie, endormis ou non, même ce qu'un autre a déjà pris.
#[test]
fn les_fils_d_aide_font_ce_qu_on_leur_confie() {
    let encore = AtomicU64::new(1);
    std::thread::scope(|s| {
        let fils: Vec<_> = (0..3).map(|_| s.spawn(|| aider(GUET, || encore.load(Acquire) != 0))).collect();
        while PRETS.load(Acquire) < fils.len() {
            std::thread::yield_now();
        }
        for tour in 0..60 {
            let toutes: Vec<_> = (0..20).map(|_| Preparation::neuve(Vec::new(), Vec::new())).collect();
            for (i, preparation) in toutes.iter().enumerate() {
                confier(preparation);
                if i % 7 == 3 {
                    preparation.faire();
                }
            }
            let depuis = Instant::now();
            while !toutes.iter().all(|p| p.faite()) {
                assert!(depuis.elapsed() < LONGTEMPS, "des préparations que personne ne fait");
                std::thread::yield_now();
            }
            if tour % 6 == 0 {
                // Le temps que tous dorment.
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        encore.store(0, Release);
        while !fils.iter().all(|f| f.is_finished()) {
            REVEIL.notify_all();
            std::thread::yield_now();
        }
    });
}

/// Partent ensemble les lots prêts, dans l'ordre, sans en laisser passer un devant ; une structure du haut part seule.
#[test]
fn ce_qui_part_ensemble() {
    let at = |i: u64| 0x7D20_0000_0000 + i * 0x10_0000;
    let combien = |lots: Vec<Lot>| ensemble(&file(lots));
    assert_eq!(combien(vec![lot_de(at(0), 16, true)]), 1);
    assert_eq!(combien(vec![lot_de(at(0), 16, true), lot_de(at(1), 3, true), lot_de(at(2), 16, true)]), 3);
    assert_eq!(combien(vec![lot_de(at(0), 16, true), lot_de(at(1), 16, false), lot_de(at(2), 16, true)]), 1);
    let avec_un_haut = || vec![lot_de(at(0), 16, true), du_haut(lot_de(at(1), 1, true)), lot_de(at(2), 16, true)];
    assert_eq!(combien(avec_un_haut()), 1);
    assert_eq!(combien(avec_un_haut().split_off(1)), 1, "le haut, sans celui d'après");
    // Pas plus de structures que permis, sauf un lot qui les dépasse à lui seul.
    let moitie = PAR_ORDRE as u64 / 2;
    assert_eq!(combien(vec![lot_de(at(0), moitie, true), lot_de(at(1), moitie, true), lot_de(at(2), 1, true)]), 2);
    assert_eq!(combien(vec![lot_de(at(0), 2 * moitie + 1, true), lot_de(at(1), 1, true)]), 1);
    // Ni plus d'octets à décoder.
    let qui_decode = |i: u64, octets: u64| {
        let lot = lot_de(at(i), 16, true);
        lot.preparation.decodes.store(octets, Relaxed);
        lot
    };
    let tiers = DECODES_PAR_ORDRE / 3;
    assert_eq!(combien((0..5).map(|i| qui_decode(i, tiers)).collect()), 3);
    assert_eq!(combien(vec![qui_decode(0, 2 * DECODES_PAR_ORDRE), qui_decode(1, 256)]), 1);
}

/// Les lots se font dans leur ordre, tous ceux qui sont là en un seul ordre, ceux qui arrivent pendant ce temps dans le
/// suivant ; après quoi plus rien n'entre.
#[test]
fn un_groupe_fait_ce_qui_est_la_puis_ce_qui_arrive() {
    let adresses = [0x7D21_0000_1000u64, 0x7D21_0000_2000, 0x7D21_0000_3000, 0x7D21_0000_4000];
    let vus = Arc::new(Mutex::new(Vec::new()));
    let dire = |at: u64| {
        let vus = vus.clone();
        lot_qui_dit(&[at], move |list| vus.lock().unwrap().push((at, list, ordre())))
    };
    let tardif = Box::new(dire(adresses[3]));
    let groupe = Groupe::neuf(Box::new(dire(adresses[0])));
    let lui = groupe.clone();
    let vus_aussi = vus.clone();
    let pendant = lot_qui_dit(&[adresses[1]], move |list| {
        vus_aussi.lock().unwrap().push((adresses[1], list, ordre()));
        assert!(lui.ajouter(tardif).is_ok());
    });
    assert!(groupe.ajouter(Box::new(pendant)).is_ok());
    assert!(groupe.ajouter(Box::new(dire(adresses[2]))).is_ok());
    groupe.derriere(0, || false);
    let vus = vus.lock().unwrap();
    assert_eq!(vus.iter().map(|v| v.0).collect::<Vec<_>>(), adresses);
    assert!(vus[..3].iter().all(|v| v.2 == vus[0].2), "un seul ordre pour ce qui était là");
    assert_ne!(vus[3].2, vus[0].2);
    assert!(groupe.ajouter(Box::new(lot(&[0x7D21_0000_5000]))).is_err());
}

/// Une liste abandonnée entre deux ordres : ce qui n'est pas écrit ne le sera pas.
#[test]
fn un_groupe_abandonne_jette_le_reste() {
    let abandonnee = Arc::new(AtomicU64::new(0));
    let faits = Arc::new(AtomicU64::new(0));
    let (dire, compter) = (abandonnee.clone(), faits.clone());
    let premier = du_haut(lot_qui_dit(&[0x7D22_0000_1000], move |_| {
        compter.fetch_add(1, SeqCst);
        dire.store(1, SeqCst);
    }));
    let compter = faits.clone();
    let second = lot_qui_dit(&[0x7D22_0000_2000], move |_| {
        compter.fetch_add(1, SeqCst);
    });
    let groupe = Groupe::neuf(Box::new(premier));
    assert!(groupe.ajouter(Box::new(second)).is_ok());
    groupe.derriere(0, || abandonnee.load(SeqCst) != 0);
    assert_eq!(faits.load(SeqCst), 1);
    assert!(verrou(&groupe.0).lots.is_empty() && verrou(&groupe.0).ferme);
    assert!(!est_en_route(0x7D22_0000_2000));
}
