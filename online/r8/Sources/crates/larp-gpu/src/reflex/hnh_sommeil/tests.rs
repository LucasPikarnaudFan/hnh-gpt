//! Les essais de `reflex::hnh_sommeil`, sans pilote ni carte : la règle, les coupés d'office, et le passage
//! de main entre deux fils.

use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;

use super::*;

const OFF: u8 = Mode::Off as u8;
const ON: u8 = Mode::On as u8;
const BOOST: u8 = Mode::Boost as u8;

/// Le temps qu'un essai laisse à l'autre fil avant de dire que rien ne vient.
const LONG: Duration = Duration::from_secs(20);

/// Les trois bits sont ceux que la partie donne à lire, et l'ordre de [`LES_TROIS`] est celui de [`SERVI`].
#[test]
fn les_bits_sont_ceux_des_essais() {
    assert_eq!((REPERES, SOMMEIL, ELAN), (1 << 18, 1 << 19, 1 << 20));
    assert_eq!(LES_TROIS.map(|e| 1u32 << e as u32), [REPERES, SOMMEIL, ELAN]);
    assert_eq!((OFF | ON | BOOST) & !MODE, 0, "les modes tiennent sous le masque");
    assert_eq!(SANS_REPERES & MODE, 0);
}

/// Sans essai qui sert, chaque mode est donné tel quel ; un mode coupé le reste toujours.
#[test]
fn la_regle() {
    for mode in [OFF, ON, BOOST] {
        assert_eq!(regle(mode, 0), mode);
        assert_eq!(regle(mode, SOMMEIL), mode, "le sommeil ne change rien au réglage du pilote");
        assert_eq!(regle(mode, !(REPERES | ELAN)), mode, "ni les autres essais");
    }
    assert_eq!([REPERES, ELAN, REPERES | SOMMEIL | ELAN].map(|s| regle(OFF, s)), [OFF; 3]);
    assert_eq!((regle(ON, REPERES), regle(BOOST, REPERES)), (ON | SANS_REPERES, BOOST | SANS_REPERES));
    assert_eq!((regle(ON, ELAN), regle(BOOST, ELAN)), (BOOST, BOOST));
    assert_eq!(regle(ON, REPERES | ELAN), BOOST | SANS_REPERES);
    // Ce que `super::give_now` relit : le mode, et les repères.
    for (servent, mode, reperes) in [(0, ON, true), (REPERES, ON, false), (ELAN, BOOST, true), (REPERES | ELAN, BOOST, false)] {
        let donne = regle(ON, servent);
        assert_eq!((donne & MODE, donne & SANS_REPERES == 0), (mode, reperes));
    }
}

/// Sans essai prévu, rien de ce module ne change quoi que ce soit : ni le réglage, ni le sommeil, ni le
/// journal, ni la ligne du menu ; et « Reflex not seen » n'y coupe rien.
#[test]
fn coupes_tout_est_comme_avant() {
    assert!(!un_prevu());
    for _ in 0..3 {
        assert_eq!(tour(), Tour { sommeil: Sommeil::Ici, attendu_us: 0 });
        assert!(a_dire(ON) && a_dire(ON | SANS_REPERES) && !donne());
    }
    assert_eq!([OFF, ON, BOOST].map(regler), [OFF, ON, BOOST]);
    assert_eq!([OFF, ON, BOOST].map(relire), [OFF, ON, BOOST]);
    statut(REFLEX_PAS_VU);
    assert_eq!(coupes() & (REPERES | SOMMEIL | ELAN), 0);
    assert_eq!((TOUR.load(Relaxed), TOURS.load(Relaxed), RELAIS.en_vol()), (0, 0, false));
}

/// Qui DLSS-G met en cause : ceux qui servent encore, à défaut ceux d'un peu avant, jamais les autres.
#[test]
fn les_suspects() {
    assert_eq!(suspects([0; 3], 5), 0, "aucun n'a jamais servi");
    assert_eq!(suspects([1_000, 0, 0], 1_000), REPERES);
    assert_eq!(suspects([1_000, 1_000, 980], 1_000), REPERES | SOMMEIL, "le troisième ne servait plus");
    assert_eq!(suspects([1_000 - PROCHES, 0, 0], 1_000), REPERES);
    assert_eq!(suspects([0, 900, 1_000 - SOUPCON], 1_000), SOMMEIL | ELAN, "aucun ne sert : ceux d'avant");
    assert_eq!(suspects([0, 1_000 - SOUPCON - 1, 5], 1_000), 0, "trop vieux");
    // Le compte des tours est lu après, d'un autre fil : un tour de moins ne trompe pas.
    assert_eq!(suspects([0, 0, 1_001], 1_000), ELAN);
}

/// Laisse partir le fil d'un essai, même si l'essai échoue.
struct Fin<'a, T>(&'a Relais<T>);

impl<T> Drop for Fin<'_, T> {
    fn drop(&mut self) {
        self.0.passage().assez = true;
        self.0.confie.notify_all();
    }
}

fn attendre_le_fil<T>(r: &Relais<T>) {
    let debut = Instant::now();
    while !r.passage().pret {
        assert!(debut.elapsed() < LONG, "le fil n'est pas venu");
        std::thread::yield_now();
    }
}

/// Le jeu confie un sommeil et continue ; le suivant ne part qu'après la fin de celui-là.
#[test]
fn un_sommeil_a_la_fois_et_le_jeu_continue() {
    let r = Relais::<u32>::neuf();
    let (laisser, permis) = mpsc::channel::<()>();
    let permis = Mutex::new(permis);
    let (dit, commences) = mpsc::channel::<u32>();
    let finis = AtomicUsize::new(0);
    std::thread::scope(|s| {
        let _fin = Fin(&r);
        // Le fil ne garde que des emprunts ; l'émetteur des permis part avec l'essai, ce qui le libère.
        let laisser = laisser;
        s.spawn(|| {
            r.servir(|n| {
                let _ = dit.send(n);
                let _ = permis.lock().unwrap().recv();
                finis.fetch_add(1, Relaxed);
            });
        });
        attendre_le_fil(&r);
        for n in 0..5 {
            assert!(!r.en_vol() && r.attendre(Duration::ZERO));
            assert!(r.confier(n));
            // Il dort, et ce fil-ci est encore là : la simulation n'attend pas.
            assert_eq!(commences.recv_timeout(LONG), Ok(n));
            assert_eq!((r.en_vol(), finis.load(Relaxed)), (true, n as usize));
            assert!(!r.confier(100 + n), "pas un deuxième sommeil pendant le premier");
            assert!(!r.attendre(Duration::from_millis(5)), "la limite rend la main");
            laisser.send(()).unwrap();
            assert!(r.attendre(LONG));
            assert_eq!(finis.load(Relaxed), n as usize + 1);
        }
        assert!(commences.try_recv().is_err(), "les refusés n'ont jamais été dormis");
    });
}

/// Des milliers de tours à la suite : chaque sommeil confié est dormi une fois, dans l'ordre, et jamais deux
/// ensemble.
#[test]
fn aucun_sommeil_perdu_ni_double() {
    const TOURS_D_ESSAI: u32 = 20_000;
    let r = Relais::<u32>::neuf();
    let (ensemble, dormis) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        let _fin = Fin(&r);
        s.spawn(|| {
            r.servir(|n| {
                assert_eq!(ensemble.fetch_add(1, Relaxed), 0);
                dormis.lock().unwrap().push(n);
                if n.is_multiple_of(64) {
                    std::thread::yield_now();
                }
                ensemble.fetch_sub(1, Relaxed);
            });
        });
        attendre_le_fil(&r);
        for n in 0..TOURS_D_ESSAI {
            assert!(r.attendre(LONG), "le sommeil {n} n'a pas fini");
            assert!(r.confier(n));
        }
        assert!(r.attendre(LONG));
    });
    assert!(dormis.into_inner().unwrap().into_iter().eq(0..TOURS_D_ESSAI));
}

/// Sans fil, rien n'est confié : le sommeil se fait alors sur le fil du jeu, comme sans l'essai.
#[test]
fn sans_fil_rien_n_est_confie() {
    let r = Relais::<u32>::neuf();
    assert!(!r.confier(1) && !r.en_vol());
    assert!(r.attendre(Duration::ZERO));
    assert_eq!(du_tour(0, r.reprendre()), Sommeil::Ici, "le tour d'après dort le sien");
}

/// Le pilote donne une place toutes les 35 ms, et un sommeil finit à la suivante. Le jeu calcule 20 ms par image, et
/// l'essai s'allume et se coupe sans cesse : jamais une image n'attend deux places. Avec le vrai relais, et l'heure
/// comptée à la main. Sans [`Sommeil::Fait`], chaque coupure donnait une image de 70 ms.
#[test]
fn couper_le_sommeil_ne_fait_pas_dormir_deux_fois() {
    const PLACE: u64 = 35;
    const CALCUL: u64 = 20;
    // La dernière place donnée. Un sommeil demandé à `t` finit à la suivante, ou tout de suite si elle est passée.
    let place = Mutex::new(0u64);
    let dormis = AtomicUsize::new(0);
    let dormir = |t: u64| {
        dormis.fetch_add(1, Relaxed);
        let mut place = place.lock().unwrap();
        *place = t.max(*place + PLACE);
        *place
    };
    let r = Relais::<u64>::neuf();
    let reveil = AtomicU64::new(0);
    let (mut departs, mut faits) = (Vec::new(), 0);
    std::thread::scope(|s| {
        let _fin = Fin(&r);
        s.spawn(|| r.servir(|t| reveil.store(dormir(t), Relaxed)));
        attendre_le_fil(&r);
        let mut t = 0;
        for n in 0..400u32 {
            // Allumé et coupé par fenêtres de 1 à 8 images.
            let servent = if n / (1 + n / 50) % 2 == 1 { SOMMEIL } else { 0 };
            assert!(r.attendre(LONG));
            let confie = r.reprendre();
            if confie {
                t = t.max(reveil.load(Relaxed));
            }
            match du_tour(servent, confie) {
                Sommeil::Ici => t = dormir(t),
                Sommeil::Derriere => assert!(r.confier(t)),
                Sommeil::Fait => faits += 1,
            }
            departs.push(t);
            t += CALCUL;
        }
        assert!(r.attendre(LONG));
    });
    let ecarts: Vec<u64> = departs.windows(2).map(|d| d[1] - d[0]).collect();
    assert!(ecarts.iter().all(|&e| e <= PLACE), "une image a attendu deux places : {ecarts:?}");
    assert!(faits > 20, "l'essai s'est bien coupé souvent : {faits}");
    assert_eq!(dormis.load(Relaxed), departs.len() - faits, "un sommeil par tour, sauf quand celui d'avant a servi");
}
