//! Ceux qui veulent la vraie carte sont chacun seul dans son programme, qui n'a qu'un tas :
//! `LARP_HEAP_DIRECT=1 larp_gpu-xxxx.exe heapfeed::direct::hnh_bandes::tests::<essai> --exact --ignored --nocapture`

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Barrier, Mutex, mpsc};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

use super::super::super::{cards_own, cut, direct_wanted, executed, fill, hooked, send, written};
use super::*;
use crate::hnh_essais::forcer;
use crate::shadow::Shadow;

const LONGTEMPS: Duration = Duration::from_secs(20);
pub(in crate::heapfeed) const MIO: usize = 1 << 20;

/// Des nombres au hasard, les mêmes à chaque fois.
pub(in crate::heapfeed) struct Hasard(pub(in crate::heapfeed) u32);

impl Hasard {
    pub(in crate::heapfeed) fn sous(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as usize % n
    }
}

/// Vrai une fois jeté, même par un essai qui rate : les fils qui tournent jusque-là s'arrêtent.
struct Fin<'a>(&'a AtomicBool);

impl Drop for Fin<'_> {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
    }
}

/// Les fils d'un essai s'arrêtent tous ensemble le temps qu'on veut, et à la fin.
#[derive(Default)]
struct Pause {
    arret: AtomicBool,
    voulue: AtomicBool,
    en_pause: AtomicUsize,
}

impl Pause {
    /// Dans un fil qui écrit, entre deux écritures : vrai quand il doit finir.
    fn fini(&self) -> bool {
        if self.voulue.load(SeqCst) {
            self.en_pause.fetch_add(1, SeqCst);
            while self.voulue.load(SeqCst) && !self.arret.load(SeqCst) {
                std::thread::yield_now();
            }
            self.en_pause.fetch_sub(1, SeqCst);
        }
        self.arret.load(SeqCst)
    }

    /// Fait `calme` pendant que les `FILS` fils sont tous arrêtés.
    fn pendant(&self, calme: impl FnOnce()) {
        self.voulue.store(true, SeqCst);
        while self.en_pause.load(SeqCst) < FILS {
            std::thread::yield_now();
        }
        calme();
        self.voulue.store(false, SeqCst);
    }
}

/// Laisse les fils écrire un moment : ce qu'il y a entre deux envois.
fn laisser_ecrire() {
    let depuis = Instant::now();
    while depuis.elapsed() < Duration::from_micros(200) {
        std::thread::yield_now();
    }
}

// Les portes.

/// Donc deux étendues qui partagent une ligne ont un bit commun.
#[test]
fn un_masque_a_un_bit_par_ligne_touchee() {
    let mut hasard = Hasard(1);
    for tour in 0..50_000 {
        let de = hasard.sous(SPAN);
        let a = de + 1 + hasard.sous(if tour % 4 == 0 { SPAN - de } else { (SPAN - de).min(3_000) });
        let attendu = (de / 64..=(a - 1) / 64).fold(0, |m, ligne| m | 1u64 << (ligne % 64));
        assert_eq!(masque(de, a), attendu, "[{de}, {a})");
    }
}

/// Une étendue passe à côté d'une autre, et attend celle qui touche une de ses lignes, même endormie.
#[test]
fn une_porte_n_arrete_que_les_memes_lignes() {
    let (porte, moi) = (Lignes(AtomicU64::new(0)), Case::vide());
    let tenue = porte.prendre(masque(0, 128), &moi);
    drop(porte.prendre(masque(128, 4_096), &moi));
    std::thread::scope(|s| {
        let (dire, entendre) = mpsc::channel();
        let (porte, moi) = (&porte, &moi);
        s.spawn(move || {
            let _prises = porte.prendre(masque(127, 200), moi);
            dire.send(()).unwrap();
        });
        assert!(entendre.recv_timeout(Duration::from_millis(30)).is_err(), "n'a pas attendu");
        // Ce qu'un autre rend ne le laisse pas passer.
        drop(porte.prendre(masque(1_000, 2_000), moi));
        assert!(entendre.recv_timeout(Duration::from_millis(5)).is_err(), "n'a pas attendu");
        drop(tenue);
        entendre.recv_timeout(LONGTEMPS).expect("jamais réveillé");
    });
    assert_eq!(porte.0.load(SeqCst), 0);
    assert_eq!(moi.comptes[ATTENDUES].load(Relaxed), 1);
    assert!(moi.comptes[ATTENDUES + 1].load(Relaxed) > 30_000_000, "le temps attendu est compté");
}

// Le protocole, sans carte.

const FILS: usize = 8;
const BANDES: usize = 8;
const MOTS: usize = BANDES * SPAN / 4;

/// Le mot que seul le fil `fil` écrit.
fn temoin(fil: usize) -> usize {
    fil * (SPAN / 4) + 9_000 + 24 * fil
}

/// Le tas du jeu, la carte et le fil d'envoi sans Direct3D : la décision est celle du moteur, le reste imite
/// `heapfeed`. En octets, sauf `jeu` et `carte`, par mots.
struct Simulation {
    marques: Marks,
    lignes: Box<[Lignes]>,
    cases: Box<[Case; CASES]>,
    coupe: AtomicU64,
    remis: AtomicU64,
    fini: AtomicU64,
    en_vigueur: AtomicBool,
    jeu: Vec<AtomicU32>,
    carte: Vec<AtomicU32>,
    /// `FEED` : ce qui est en file, où, et ses mots.
    file: Mutex<Vec<(usize, Vec<u32>)>>,
    /// Le tour d'écrire sur place de l'ancien chemin, pris sous `file`, gardé sans.
    tour: Mutex<()>,
}

impl Simulation {
    /// Tout est déjà monté une fois, à zéro.
    fn neuve() -> Self {
        let marques = Marks::new(4 * MOTS);
        marques.sent(std::iter::once((0, 4 * MOTS as u64)), 0);
        let mots = || (0..MOTS).map(|_| AtomicU32::new(0)).collect();
        Self {
            marques,
            lignes: portes(4 * MOTS),
            cases: Box::new([const { Case::vide() }; CASES]),
            coupe: AtomicU64::new(0),
            remis: AtomicU64::new(0),
            fini: AtomicU64::new(0),
            en_vigueur: AtomicBool::new(true),
            jeu: mots(),
            carte: mots(),
            file: Mutex::default(),
            tour: Mutex::default(),
        }
    }

    fn voie(&self) -> Voie<'_> {
        Voie {
            marques: &self.marques,
            lignes: &self.lignes,
            cases: &self.cases,
            coupe: &self.coupe,
            remis: &self.remis,
            en_vigueur: &self.en_vigueur,
            jeu: self.jeu.as_ptr() as usize,
            carte: self.carte.as_ptr() as usize,
        }
    }

    /// `Feed::queue`, sous son verrou.
    fn mettre_en_file(&self, file: &mut Vec<(usize, Vec<u32>)>, de: usize, a: usize) {
        self.marques.queued(de, a);
        let mut mots = vec![0u32; (a - de) / 4];
        take(self.jeu.as_ptr() as usize + de, mots.as_mut_ptr().cast(), a - de);
        file.push((de, mots));
    }

    /// `heapfeed::written` : par ce chemin, ou par l'ancien, qui décide sous `FEED` et écrit chacun son tour.
    fn annoncer(&self, mut de: usize, a: usize) {
        let voie = self.voie();
        let moi = ma_case(voie.cases);
        loop {
            if self.en_vigueur.load(Acquire) {
                let (la, arret) = voie.morceau(de, a, moi, || self.fini.load(Acquire), |de, a| {
                    let mut file = self.file.lock().unwrap();
                    if !self.en_vigueur.load(Acquire) {
                        return Arret::Change;
                    }
                    self.mettre_en_file(&mut file, de, a);
                    Arret::<()>::Fini
                });
                de = la;
                if matches!(arret, Arret::Fini) {
                    return;
                }
            }
            let mut file = self.file.lock().unwrap();
            if self.en_vigueur.load(Acquire) {
                continue;
            }
            let coupe = self.coupe.load(Relaxed);
            if coupe == self.remis.load(Acquire)
                && self.marques.check(de, a, self.fini.load(Acquire), coupe) == Verdict::InPlace
            {
                self.marques.wrote(de, a, coupe);
                let _tour = self.tour.lock().unwrap();
                drop(file);
                take(voie.jeu + de, (voie.carte + de) as *mut u8, a - de);
            } else {
                self.mettre_en_file(&mut file, de, a);
            }
            return;
        }
    }

    fn photo(&self) -> Vec<u32> {
        let mut vue = vec![0u32; MOTS];
        take(self.carte.as_ptr() as usize, vue.as_mut_ptr().cast(), 4 * MOTS);
        vue
    }

    /// `Host::submit` de l'envoi `n`, puis son passage sur la carte. `lent` : le temps d'y être surpris. `apres` : le
    /// chemin des annonces à partir de là. `vu` reçoit ce que l'envoi voit du tas au moment d'être remis.
    fn envoyer(&self, n: u64, lent: bool, apres: bool, vu: impl FnOnce(&[u32])) {
        let copies = {
            let mut file = self.file.lock().unwrap();
            let copies = std::mem::take(&mut *file);
            self.marques.sent(copies.iter().map(|(de, mots)| (*de as u64, 4 * mots.len() as u64)), n);
            copies
        };
        // La file de copie de la carte passe quand elle veut avant l'envoi : ici avant sa coupe, juste après, ou une
        // fois qu'il est remis.
        let copier = |quand: u64| {
            if n % 3 == quand {
                for (de, mots) in &copies {
                    take(mots.as_ptr() as usize, (self.carte.as_ptr() as usize + de) as *mut u8, 4 * mots.len());
                }
            }
        };
        let souffler = || (0..if lent { 200 } else { 0 }).for_each(|_| std::thread::yield_now());
        copier(0);
        let feed = self.file.lock().unwrap();
        self.coupe.fetch_max(n, Relaxed);
        drop(feed);
        self.voie().couper();
        // Une écriture encore en route se verrait à la fin de ce qu'elle écrit, là où sont les témoins.
        let temoins = || (0..FILS).map(|fil| self.carte[temoin(fil)].load(Relaxed)).collect::<Vec<_>>();
        let avant = temoins();
        drop(self.tour.lock());
        if self.en_vigueur.load(Relaxed) {
            souffler();
            assert_eq!(avant, temoins(), "envoi {n} : une écriture arrive après la fin de sa coupe");
        }
        self.voie().changer(apres, || self.file.lock().unwrap());
        copier(1);
        let avant = self.photo();
        souffler();
        assert!(avant == self.photo(), "envoi {n} : écrit entre sa coupe et sa remise");
        if n % 3 != 2 {
            vu(&avant);
        }
        self.remis.fetch_max(n, Release);
        copier(2);
        // Il lit ce qu'il est le premier à voir : rien n'y change avant qu'il ait fini.
        let siennes: Vec<usize> = (0..BANDES)
            .filter(|&b| self.marques.direct[b].load(Relaxed) == n || self.marques.copy[b].load(Relaxed) == n)
            .collect();
        let lire = || {
            let vue = self.photo();
            siennes.iter().map(|b| vue[b * SPAN / 4..(b + 1) * SPAN / 4].to_vec()).collect::<Vec<_>>()
        };
        let avant = lire();
        souffler();
        assert!(avant == lire(), "envoi {n} : écrit sous ses yeux");
        self.fini.fetch_max(n, Release);
    }

    fn compte(&self, lequel: usize) -> u64 {
        self.cases.iter().map(|c| c.comptes[lequel].load(Relaxed)).sum()
    }
}

/// Huit fils écrivent et annoncent des endroits qui se recouvrent, pendant que des envois passent et que le chemin
/// change : chacun voit ce qui était annoncé avant lui, rien ne s'écrit sous ses yeux, et à la fin la carte a les octets
/// du jeu.
#[test]
fn chaque_envoi_voit_ce_qui_est_annonce_avant_lui() {
    const IMAGES: u64 = 400;
    let sim = Simulation::neuve();
    let annonces: [AtomicU32; FILS] = [const { AtomicU32::new(0) }; FILS];
    let pause = Pause::default();
    std::thread::scope(|s| {
        let fin = Fin(&pause.arret);
        for fil in 0..FILS {
            let (sim, annonces, pause) = (&sim, &annonces, &pause);
            s.spawn(move || {
                let mut hasard = Hasard(fil as u32 + 1);
                let mut n = 0;
                while !pause.fini() {
                    n += 1;
                    // Son témoin, et ce qui le précède : quelques mots, quelques Kio, ou plus d'une bande.
                    let mots = hasard.sous([40, 40, 40, 2_000, 2_000, 9_000, 9_000, SPAN / 2][n as usize % 8]);
                    let de = temoin(fil).saturating_sub(mots);
                    for _ in 0..8 {
                        let k = de + hasard.sous(temoin(fil) - de + 1);
                        if (0..FILS).all(|f| temoin(f) != k) {
                            sim.jeu[k].store(n << 4 | fil as u32, Relaxed);
                        }
                    }
                    sim.jeu[temoin(fil)].store(n, Relaxed);
                    sim.annoncer(4 * de, 4 * temoin(fil) + 4);
                    annonces[fil].store(n, Release);
                }
            });
        }
        let mut hasard = Hasard(99);
        let envoyer = |n: u64, lent: bool, nouveau: bool| {
            let attendus = annonces.each_ref().map(|a| a.load(Acquire));
            sim.envoyer(n, lent, nouveau, |vu| {
                for (fil, &attendu) in attendus.iter().enumerate() {
                    assert!(vu[temoin(fil)] >= attendu, "envoi {n}, fil {fil} : voit {} au lieu de {attendu}", vu[temoin(fil)]);
                }
            });
        };
        for image in 0..IMAGES {
            // Tout est calme, et part : plus rien en file ni en vol. Puis les fils écrivent, surtout sur place, et deux
            // envois passent au milieu.
            pause.pendant(|| envoyer(3 * image + 1, false, hasard.sous(4) != 0));
            for n in 2..=3 {
                laisser_ecrire();
                envoyer(3 * image + n, image % 2 == 0, hasard.sous(4) != 0);
            }
        }
        drop(fin);
    });
    sim.envoyer(3 * IMAGES + 1, false, true, |_| {});
    let differents = sim.jeu.iter().zip(&sim.carte).filter(|(j, c)| j.load(Relaxed) != c.load(Relaxed)).count();
    assert_eq!(differents, 0, "mots que la carte n'a pas");
    assert!(sim.cases.iter().all(|c| c.dedans.load(SeqCst) == 0));
    for (quoi, lequel) in
        [("sur place", SUR_PLACE), ("derrière une copie", COPIE_EN_ATTENTE), ("derrière un envoi", ENVOI_EN_VOL), ("attendues", ATTENDUES)]
    {
        println!("{quoi} : {}", sim.compte(lequel));
        assert!(sim.compte(lequel) > 1_000, "{quoi} : presque jamais, l'essai n'essaie pas tout");
    }
}

/// Une seule bande qu'un envoi voit encore n'envoie pas les autres en file ; et une fois un envoi coupé, plus aucune ne
/// s'écrit sur place avant qu'il soit remis.
#[test]
fn seule_la_bande_prise_va_en_file() {
    let sim = Simulation::neuve();
    let en_file = || sim.file.lock().unwrap().iter().map(|(de, mots)| (*de, de + 4 * mots.len())).collect::<Vec<_>>();
    // La bande 1, écrite sur place, est vue pour la première fois par l'envoi 1, en vol.
    sim.annoncer(SPAN + 64, SPAN + 128);
    sim.coupe.store(1, SeqCst);
    sim.remis.store(1, SeqCst);
    sim.jeu.iter().for_each(|m| m.store(7, Relaxed));
    sim.annoncer(4_000, 3 * SPAN + 4_000);
    assert_eq!(en_file(), [(SPAN, 2 * SPAN)]);
    assert_eq!(sim.carte.iter().filter(|m| m.load(Relaxed) == 7).count(), 2 * SPAN / 4);
    assert_eq!((sim.compte(SUR_PLACE), sim.compte(ENVOI_EN_VOL)), (4, 1));
    // Une copie y attend maintenant ; et dans une bande que rien ne retient, l'envoi 2 est coupé, pas remis.
    sim.annoncer(SPAN + 64, SPAN + 128);
    sim.coupe.store(2, SeqCst);
    sim.annoncer(5 * SPAN, 5 * SPAN + 64);
    assert_eq!(en_file(), [(SPAN, 2 * SPAN), (SPAN + 64, SPAN + 128), (5 * SPAN, 5 * SPAN + 64)]);
    assert_eq!((sim.compte(SUR_PLACE), sim.compte(COPIE_EN_ATTENTE), sim.compte(ENVOI_EN_VOL)), (4, 1, 2));
}

/// La file veut de la mémoire, ou l'ancien chemin revient : l'annonce s'arrête au début de la bande, que plus rien ne
/// tient, et rien n'y est fait.
#[test]
fn une_annonce_s_arrete_au_debut_d_une_bande() {
    let sim = Simulation::neuve();
    let (voie, moi) = (sim.voie(), Case::vide());
    sim.marques.queued(2 * SPAN, 2 * SPAN + 1);
    let (la, arret) = voie.morceau(100, 4 * SPAN, &moi, || 0, |_, _| Arret::Veut(()));
    assert!(la == 2 * SPAN && matches!(arret, Arret::Veut(())));
    sim.en_vigueur.store(false, SeqCst);
    let (la, arret) = voie.morceau(100, SPAN, &moi, || 0, |_, _| Arret::Veut(()));
    assert!(la == 100 && matches!(arret, Arret::Change));
    assert_eq!((moi.dedans.load(SeqCst), moi.comptes[SUR_PLACE].load(Relaxed)), (0, 2));
    assert!(sim.lignes.iter().all(|l| l.0.load(SeqCst) == 0));
}

/// Une écriture a lu la dernière coupe, et rien écrit encore : la coupe d'après ne revient qu'avec ses octets arrivés, et
/// marqués comme les siens.
#[test]
fn la_coupe_attend_les_octets_d_une_ecriture_decidee() {
    let sim = Simulation::neuve();
    assert!(!sim.voie().attendre());
    sim.jeu[10].store(7, Relaxed);
    std::thread::scope(|s| {
        let sim = &sim;
        let ((decider, decidee), (continuer, suite), (dire, entendre)) = (mpsc::channel(), mpsc::channel(), mpsc::channel());
        s.spawn(move || {
            // Demandé entre la lecture de la coupe et l'écriture.
            let fini = || {
                decider.send(()).unwrap();
                suite.recv().unwrap();
                0
            };
            sim.voie().morceau(40, 44, ma_case(&sim.cases), fini, |_, _| Arret::<()>::Change).0
        });
        decidee.recv_timeout(LONGTEMPS).unwrap();
        sim.coupe.store(1, SeqCst);
        s.spawn(move || dire.send((sim.voie().attendre(), sim.carte[10].load(Relaxed))).unwrap());
        assert!(entendre.recv_timeout(Duration::from_millis(30)).is_err(), "n'a pas attendu");
        continuer.send(()).unwrap();
        assert_eq!(entendre.recv_timeout(LONGTEMPS).unwrap(), (true, 7));
    });
    assert_eq!(sim.marques.direct[0].load(Relaxed), 1);
}

/// Un fil s'inscrit pendant que l'essai est éteint, et s'arrête juste avant de regarder s'il sert : les coupes ne
/// l'attendent pas, mais l'essai ne revient pas sans lui. Il écrirait sinon sur place après la coupe qui le rallume.
#[test]
fn l_essai_qui_revient_attend_qui_s_est_inscrit_sans_lui() {
    let sim = Simulation::neuve();
    sim.en_vigueur.store(false, SeqCst);
    let inscrit = ma_case(&sim.cases).entrer();
    assert_eq!(sim.voie().couper(), None);
    std::thread::scope(|s| {
        let (sim, (dire, entendre)) = (&sim, mpsc::channel());
        s.spawn(move || {
            sim.voie().changer(true, || ());
            dire.send(()).unwrap();
        });
        assert!(entendre.recv_timeout(Duration::from_millis(30)).is_err(), "n'a pas attendu");
        assert!(!sim.en_vigueur.load(SeqCst));
        drop(inscrit);
        entendre.recv_timeout(LONGTEMPS).unwrap();
    });
    assert_eq!(sim.voie().couper(), Some(false));
    // Pour cesser, il n'attend personne : la coupe vient de le faire.
    let _inscrit = ma_case(&sim.cases).entrer();
    sim.voie().changer(false, || ());
    assert_eq!(sim.voie().couper(), None);
}

#[test]
fn la_ligne_du_journal_se_rapporte_aux_images_de_ce_chemin() {
    let mut c = [0; COMPTES];
    assert_eq!(texte(&c, [500, 0, 0, 0, 0], 10.0), None);
    c[..ANNONCES].copy_from_slice(&[20_000, 100_000_000, 1_000, 500_000, 2_000, 30_000_000, 50, 250_000]);
    assert_eq!(
        texte(&c, [100, 300, 30, 600_000, 90_000], 40.0 / 3.0).unwrap(),
        "annonces du tas par bandes (HNH, annonces), 75 % des envois ; par image de ce chemin : écrites sur place 2000 (10.00 \
         Mo), en file derrière une copie 100 (0.05), derrière un envoi en vol 200 (3.00) ; ont attendu une autre 5.0 (0.025 \
         ms) ; envois qui ont attendu une écriture 3.00 (0.060 ms, la plus longue 0.090)"
    );
}

// Sur la vraie carte.

/// Le tas du jeu, et ce que la carte en a.
pub(in crate::heapfeed) struct Tas {
    pub(in crate::heapfeed) base: usize,
    /// Par mots : plusieurs fils y écrivent.
    pub(in crate::heapfeed) jeu: &'static [AtomicU32],
    carte: *const u32,
}

// SAFETY: une adresse que personne ne libère, lue quand plus personne n'écrit.
unsafe impl Sync for Tas {}

impl Tas {
    /// Rempli une première fois, puis alimenté par les annonces, écrites sur place.
    pub(in crate::heapfeed) fn neuf(octets: usize) -> Tas {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE};
        assert!(direct_wanted(), "avec LARP_HEAP_DIRECT=1");
        crate::host::host().expect("une carte Direct3D 12");
        let base = crate::shadow::recopie::tests::un_tas(octets, MEM_RESERVE | MEM_COMMIT);
        // SAFETY: `octets` octets validés, à zéro, jamais rendus.
        let jeu = unsafe { std::slice::from_raw_parts(base as *const AtomicU32, octets / 4) };
        for (k, mot) in jeu.iter().enumerate() {
            mot.store(k as u32 ^ 0x5a5a, Relaxed);
        }
        hooked();
        let mut copie = Shadow::fed_copy(base as u64, octets as u64).map(Arc::new).expect("sa place sur la carte");
        assert!(fill(&mut copie));
        let carte = feed().direct as *const u32;
        assert!(!carte.is_null(), "écrit sur place par le processeur");
        Tas { base, jeu, carte }
    }

    /// Le jeu écrit `valeur` dans les mots `[de, a)`, puis l'annonce.
    pub(in crate::heapfeed) fn ecrire(&self, de: usize, a: usize, valeur: u32) {
        for (k, mot) in self.jeu[de..a].iter().enumerate() {
            mot.store(valeur ^ k as u32, Relaxed);
        }
        self.annoncer(de, a);
    }

    pub(in crate::heapfeed) fn annoncer(&self, de: usize, a: usize) {
        written(self.base + de * 4, (a - de) * 4, Event::Layer);
    }

    /// Les mots que la carte n'a pas comme le jeu (relus par le bus : lent).
    pub(in crate::heapfeed) fn faux(&self) -> usize {
        self.lus().iter().zip(self.jeu).filter(|&(c, j)| *c != j.load(Relaxed)).count()
    }

    fn lus(&self) -> Vec<u32> {
        // SAFETY: la mémoire de la carte, aussi grande que le tas, où plus personne n'écrit.
        unsafe { std::slice::from_raw_parts(self.carte, self.jeu.len()) }.to_vec()
    }
}

/// Octets de la page où chaque fil a son mot, et envois en vol au plus.
const PAGE: usize = 4_096;
const VOLS: usize = 6;

/// Des envois qui recopient la première page du tas, chacun à sa place, et ce que chacun doit y voir.
struct Envois {
    du_tas: ID3D12Resource,
    octets: u64,
    ailleurs: ID3D12Resource,
    relue: ID3D12Resource,
    vue: *const [u32; PAGE / 4],
    /// Du plus vieux au plus neuf : son numéro, sa place, le moins que chaque fil y a.
    en_vol: VecDeque<(u64, usize, [u32; FILS])>,
    partis: usize,
}

impl Envois {
    fn neufs(octets: u64) -> Self {
        let host = crate::host::host().unwrap();
        let relue = host.read_back_buffer(crate::hostmem::Pool::ReadBack, (PAGE * VOLS) as u64).unwrap();
        let mut vue = std::ptr::null_mut();
        // SAFETY: gardé ouvert jusqu'à la fin de l'essai.
        unsafe { relue.Map(0, None, Some(&mut vue)).unwrap() };
        Self {
            du_tas: crate::heapfeed::card_buffer().unwrap().0,
            octets,
            ailleurs: host.uav_buffer(crate::hostmem::Pool::RayTracing, octets).unwrap(),
            relue,
            vue: vue.cast(),
            en_vol: VecDeque::new(),
            partis: 0,
        }
    }

    /// Un envoi, par le chemin de ceux du jeu. `attendre` : la carte a fini quand il revient, lui et ceux d'avant.
    fn partir(&mut self, attendus: [u32; FILS], attendre: bool) {
        let host = crate::host::host().unwrap();
        self.relire(VOLS - 1);
        let place = self.partis % VOLS;
        self.partis += 1;
        let liste = host.new_list().unwrap();
        // SAFETY: des étendues de tampons vivants. Le tas entier va vingt fois au même endroit, que personne ne lit :
        // de quoi occuper la carte un moment.
        unsafe {
            liste.list.CopyBufferRegion(&self.relue, (place * PAGE) as u64, &self.du_tas, 0, PAGE as u64);
            for _ in 0..20 {
                liste.list.CopyBufferRegion(&self.ailleurs, 0, &self.du_tas, 0, self.octets);
            }
        }
        liste.note_gpu_work();
        liste.close();
        if attendre {
            host.execute(&[&liste]);
            liste.release();
        } else {
            host.execute_late(vec![crate::list::Detached::of_test(liste)], vec![0], crate::queues::GRAPHICS, [0; 2]);
        }
        self.en_vol.push_back((crate::host::started(), place, attendus));
    }

    /// Relit ceux que la carte a finis, et attend qu'il n'en reste que `reste` en vol.
    fn relire(&mut self, reste: usize) {
        let depuis = Instant::now();
        while let Some(&(numero, place, attendus)) = self.en_vol.front() {
            if crate::host::finished() < numero {
                if self.en_vol.len() <= reste {
                    return;
                }
                assert!(depuis.elapsed() < LONGTEMPS, "envoi {numero} : la carte ne finit pas");
                std::thread::yield_now();
                continue;
            }
            // SAFETY: sa place, où la carte a fini d'écrire.
            let lus = unsafe { self.vue.add(place).read_volatile() };
            for (fil, attendu) in attendus.into_iter().enumerate() {
                let lu = lus[temoin_de_page(fil)];
                assert!(lu >= attendu, "envoi {numero}, fil {fil} : la carte lit {lu} au lieu de {attendu}");
            }
            self.en_vol.pop_front();
        }
    }
}

/// Le mot de chaque fil dans la première page.
fn temoin_de_page(fil: usize) -> usize {
    100 * fil + 7
}

/// Huit fils écrivent et annoncent des endroits qui se recouvrent, pendant que de vrais envois recopient une page du tas
/// où chaque fil a un mot à lui, les deux essais s'allumant et s'éteignant sans cesse. Comme dans le jeu, presque aucun
/// envoi n'est attendu : plusieurs sont en vol. Chacun lit ce qui était annoncé avant lui ; à la fin la carte a les octets
/// du jeu, sauf ceux qu'elle est seule à écrire, au milieu du tas, restés comme elle les a mis.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, avec LARP_HEAP_DIRECT=1"]
fn la_carte_voit_ce_qui_est_annonce() {
    const IMAGES: usize = 150;
    /// Les mots que la carte est seule à écrire.
    const A_ELLE: Range<usize> = MIO + 5_000..MIO + 45_000;
    let tas = Tas::neuf(8 * MIO);
    let a_elle = |k: usize| !(k as u32);
    cards_own(&[(tas.base + 4 * A_ELLE.start, tas.base + 4 * A_ELLE.end)]);
    for k in A_ELLE {
        // SAFETY: un mot de la mémoire de la carte, que personne d'autre n'écrit plus.
        unsafe { tas.carte.cast_mut().add(k).write_volatile(a_elle(k)) };
    }
    let mut envois = Envois::neufs(8 * MIO as u64);
    let annonces: [AtomicU32; FILS] = [const { AtomicU32::new(0) }; FILS];
    let attendus = || annonces.each_ref().map(|a| a.load(Acquire));
    let mut hasard = Hasard(77);
    for tour in 0..6usize {
        let pause = Pause::default();
        relever();
        std::thread::scope(|s| {
            let fin = Fin(&pause.arret);
            for fil in 0..FILS {
                let (tas, annonces, pause) = (&tas, &annonces, &pause);
                s.spawn(move || {
                    let mut hasard = Hasard((tour * FILS + fil + 1) as u32);
                    let mut n = tour as u32 * 100_000_000;
                    while !pause.fini() {
                        n += 1;
                        tas.jeu[temoin_de_page(fil)].store(n, Relaxed);
                        tas.annoncer(temoin_de_page(fil), temoin_de_page(fil) + 1);
                        annonces[fil].store(n, Release);
                        // La page des témoins, annoncée par tous et écrite par personne d'autre.
                        if n % 5 == 0 {
                            tas.annoncer(0, 1 + hasard.sous(30_000));
                        }
                        let longueur = 1 + if n % 41 == 0 { hasard.sous(MIO / 8) } else { hasard.sous(900) };
                        let ou = PAGE / 4
                            + match n % 4 {
                                0 | 2 => hasard.sous(6_000),
                                1 => hasard.sous(tas.jeu.len() - PAGE / 4 - longueur),
                                // Autour de ce que la carte est seule à écrire.
                                _ => A_ELLE.start - 3_000 + hasard.sous(A_ELLE.len() + 3_000),
                            };
                        tas.ecrire(ou, ou + longueur, n << 3 | fil as u32);
                    }
                });
            }
            for _ in 0..IMAGES {
                // Sans, avec, puis en changeant ; `ordre`, qui n'a d'effet que sur l'ancien chemin, change aussi à la fin.
                let mut changer = || {
                    forcer(Essai::Annonces, tour == 1 || tour > 1 && hasard.sous(4) != 0);
                    forcer(Essai::Ordre, tour > 3 && hasard.sous(2) != 0);
                };
                // Tout part et la carte finit : plus rien en file ni en vol. Puis trois envois au milieu des écritures.
                changer();
                pause.pendant(|| envois.partir(attendus(), true));
                for _ in 0..3 {
                    laisser_ecrire();
                    changer();
                    envois.partir(attendus(), false);
                }
            }
            drop(fin);
        });
        // Ce qui est encore en file.
        envois.partir(attendus(), true);
        envois.relire(0);
        let c = relever();
        let lus = tas.lus();
        let faux = (0..lus.len()).filter(|k| !A_ELLE.contains(k) && lus[*k] != tas.jeu[*k].load(Relaxed)).count();
        let recouverts = A_ELLE.filter(|&k| lus[k] != a_elle(k)).count();
        println!(
            "tour {tour} : par ce chemin {} sur place, {} derrière une copie, {} derrière un envoi, {} en ont attendu une \
             autre ; {faux} mots faux, {recouverts} de la carte recouverts",
            c[SUR_PLACE], c[COPIE_EN_ATTENTE], c[ENVOI_EN_VOL], c[ATTENDUES]
        );
        assert_eq!((faux, recouverts), (0, 0));
        for lequel in [SUR_PLACE, COPIE_EN_ATTENTE, ENVOI_EN_VOL] {
            assert_eq!(c[lequel] > 1_000, tour > 0, "par le chemin voulu, et de toutes les façons ({lequel})");
        }
    }
}

/// Une annonce refusée entre la coupe d'un envoi et sa remise attend `FEED` ; l'ancien chemin revient avant qu'elle
/// l'ait : c'est par lui qu'elle passe, et rien n'est mis en file sans qu'il le sache.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, avec LARP_HEAP_DIRECT=1"]
fn l_annonce_qui_attend_la_file_suit_le_chemin_qui_change() {
    let tas = Tas::neuf(MIO);
    let envoi = crate::host::started() + 10;
    forcer(Essai::Annonces, true);
    cut(envoi);
    executed(envoi);
    assert!(en_vigueur());
    relever();
    // Le premier remplissage est à voir par l'envoi 1, que la carte ne finira pas ici : vu, comme en jeu depuis longtemps.
    MARKS.get().unwrap().direct[0].store(0, Relaxed);
    cut(envoi + 1);
    std::thread::scope(|s| {
        let file = feed();
        let annonce = s.spawn(|| tas.ecrire(100, 200, 5));
        while TAS.get().unwrap().lignes[0].0.load(SeqCst) == 0 {
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(5));
        assert!(!annonce.is_finished());
        EN_VIGUEUR.store(false, SeqCst);
        executed(envoi + 1);
        drop(file);
    });
    let feed = feed();
    assert!(feed.pending_small.is_empty() && feed.queued.is_empty());
    drop(feed);
    assert_eq!(relever(), [0; COMPTES]);
    assert_eq!(tas.faux(), 0, "écrite sur place par l'ancien");
}

/// Banc : seul, sur la vraie carte, PC au repos, essais compilés en « release » (`compiler-essais.ps1`).
///
/// Trois états : aujourd'hui, l'essai `ordre`, l'essai `annonces`, dans tous les ordres. Le lot : cinq fils annoncent
/// 1 000 petites écritures chacun pendant qu'un sixième en écrit 2,5 Mio, comme avant la plus longue étape de l'image ;
/// un envoi en vol voit une bande sur cinq des petites, et dans les grosses de quoi en refuser un quart aujourd'hui, comme
/// dans la partie du 24 décembre. Puis les cinq sans la grosse, et un fil seul.
#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos, avec LARP_HEAP_DIRECT=1"]
fn banc() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const TOURS: usize = 180;
    const PETITS: usize = 5;
    const ANNONCES_PAR_FIL: usize = 1_000;
    const PAS: usize = 2_048;
    const TAILLES: [usize; 6] = [92, 256, 160, 1_024, 512, 2_048];
    const GROS: usize = 5 * MIO / 2;
    const ETATS: [&str; 3] = ["aujourd'hui", "ordre", "annonces"];
    const ORDRES: [[usize; 3]; 6] = [[0, 1, 2], [2, 1, 0], [1, 2, 0], [0, 2, 1], [2, 0, 1], [1, 0, 2]];
    /// Où écrivent les petits (chacun chez soi, ou voisins), combien de fils, avec la grosse ou sans.
    #[derive(Clone, Copy)]
    struct Lot {
        nom: &'static str,
        voisins: bool,
        petits: usize,
        gros: bool,
    }
    const LOTS: [Lot; 5] = [
        Lot { nom: "le lot, chacun chez soi", voisins: false, petits: PETITS, gros: true },
        Lot { nom: "le lot, en voisins", voisins: true, petits: PETITS, gros: true },
        Lot { nom: "cinq fils sans la grosse", voisins: false, petits: PETITS, gros: false },
        Lot { nom: "un fil et la grosse", voisins: false, petits: 1, gros: true },
        Lot { nom: "un fil seul", voisins: false, petits: 1, gros: false },
    ];
    let tas = Tas::neuf(32 * MIO);
    let fini = crate::host::finished();
    // Un envoi que la carte n'aura jamais fini.
    let envoi = crate::host::started() + 1_000;
    // SAFETY: le fil courant.
    let coeur = |n: usize| unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << n) };
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() * 9 / 10])
    };
    let preparer = |etat: usize| {
        forcer(Essai::Ordre, etat == 1);
        forcer(Essai::Annonces, etat == 2);
        cut(envoi);
        executed(envoi);
        assert_eq!(en_vigueur(), etat == 2);
        let marques = MARKS.get().unwrap();
        for (b, (copie, direct)) in marques.copy.iter().zip(&marques.direct).enumerate() {
            let vue = if b < GROS / SPAN { b % 8 == 3 } else { b % 5 == 1 };
            copie.store(0, Relaxed);
            direct.store(if vue { envoi } else { 0 }, Relaxed);
        }
    };
    let base = Instant::now();
    let (depart, arrivee) = (Barrier::new(PETITS + 2), Barrier::new(PETITS + 2));
    let (quel_lot, top) = (AtomicUsize::new(0), AtomicU64::new(0));
    let fins: [AtomicU64; PETITS + 1] = [const { AtomicU64::new(0) }; PETITS + 1];
    let maintenant = || base.elapsed().as_nanos() as u64;
    std::thread::scope(|s| {
        for fil in 0..=PETITS {
            let (tas, depart, arrivee, quel_lot, top, fins) = (&tas, &depart, &arrivee, &quel_lot, &top, &fins);
            s.spawn(move || {
                coeur(2 * fil + 2);
                loop {
                    depart.wait();
                    let Some(lot) = LOTS.get(quel_lot.load(SeqCst)) else { return };
                    while maintenant() < top.load(SeqCst) {
                        std::hint::spin_loop();
                    }
                    if fil == PETITS && lot.gros {
                        for k in 0..GROS / (2 * SPAN) {
                            written(tas.base + 2 * k * SPAN, 2 * SPAN, Event::WriteBack);
                        }
                    } else if fil < lot.petits {
                        for k in 0..ANNONCES_PAR_FIL {
                            let rang = if lot.voisins { k * PETITS + fil } else { fil * ANNONCES_PAR_FIL + k };
                            written(tas.base + 4 * MIO + rang * PAS, TAILLES[k % TAILLES.len()], Event::Material);
                        }
                    }
                    fins[fil].store(maintenant(), SeqCst);
                    arrivee.wait();
                }
            });
        }
        coeur(0);
        println!("en microsecondes, médiane (9 sur 10 sous)");
        for (n, lot) in LOTS.iter().enumerate() {
            quel_lot.store(n, SeqCst);
            // Par état : le dernier des petits, la grosse, ce que l'envoi d'après met à vider la file, et les petits avec
            // lui, car un état peut lui laisser du travail.
            let mut temps: [[Vec<f64>; 4]; 3] = Default::default();
            for tour in 0..TOURS {
                for etat in ORDRES[tour % ORDRES.len()] {
                    preparer(etat);
                    top.store(maintenant() + 150_000, SeqCst);
                    depart.wait();
                    arrivee.wait();
                    let depuis = |fil: usize| (fins[fil].load(SeqCst) - top.load(SeqCst)) as f64 / 1e3;
                    let vider = Instant::now();
                    send(fini, |_| {});
                    let vider = vider.elapsed().as_secs_f64() * 1e6;
                    let petits = (0..lot.petits).map(depuis).fold(0.0, f64::max);
                    temps[etat][0].push(petits);
                    temps[etat][1].push(if lot.gros { depuis(PETITS) } else { 0.0 });
                    temps[etat][2].push(vider);
                    temps[etat][3].push(petits + vider);
                }
            }
            println!("{} :", lot.nom);
            let milieux = temps.map(|t| t.map(|mut v| milieu(&mut v)));
            for (nom, [petits, grosse, vider, ensemble]) in ETATS.iter().zip(milieux) {
                let contre = |etat: usize| 100.0 * (ensemble.0 / milieux[etat][3].0 - 1.0);
                println!(
                    "  {nom:<12} petites {:>7.0} ({:>7.0}) ; grosse {:>6.0} ({:>6.0}) ; envoi {:>5.0} ({:>5.0}) ; petites + envoi \
                     {:>7.0} ({:>7.0}), {:+6.1} % / aujourd'hui, {:+6.1} % / ordre",
                    petits.0,
                    petits.1,
                    grosse.0,
                    grosse.1,
                    vider.0,
                    vider.1,
                    ensemble.0,
                    ensemble.1,
                    contre(0),
                    contre(1),
                );
            }
        }
        quel_lot.store(LOTS.len(), SeqCst);
        depart.wait();
    });
    // Tout est encore bien écrit, par chacun des trois.
    for etat in 0..ETATS.len() {
        preparer(etat);
        MARKS.get().unwrap().direct.iter().for_each(|d| d.store(0, Relaxed));
        tas.ecrire(0, tas.jeu.len(), etat as u32);
        assert_eq!(tas.faux(), 0);
    }
}
