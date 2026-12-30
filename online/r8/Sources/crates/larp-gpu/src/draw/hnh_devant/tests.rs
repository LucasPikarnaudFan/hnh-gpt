use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use super::super::State;
use super::*;

/// La copie d'une page : laquelle, et combien de fois elle a été refaite avant.
type Copie = (usize, u64);

const PLACES_DU_TAS: u32 = 300;
const PAGES: usize = 40;
const PAGE: u64 = 4096;
const ENTREES: usize = 200;
/// Ce que garde le journal des copies : assez peu pour qu'il déborde parfois.
const JOURNAL: usize = 40;

/// La copie de cette page ne se remet à jour que par une liste : elle n'est jamais prête d'avance.
fn par_une_liste(page: usize) -> bool {
    page % 5 == 0
}

/// Cassé exprès : ce que l'essai doit voir.
#[derive(Clone, Copy, PartialEq)]
enum Casse {
    Rien,
    /// Les places que nomme une copie changée se perdent.
    Sourd,
    /// Une place prise sur sept n'est pas regardée.
    Distrait,
    /// Une place laissée à la passe ne lui est pas dite.
    Muet,
    /// Une vue faite d'avance reste sur l'ancienne copie.
    Fige,
    /// Une vue finie est vidée tout de suite, sous les listes de l'image en route.
    Presse,
}

/// Une vue : son entrée et la génération de celle-ci.
type Vue = (usize, u64);

/// Un tas, ce que ses places montrent, sa mémoire et leurs journaux, sans carte.
struct Monde {
    fiches: Vec<Option<Vue>>,
    /// Chaque entrée : sa génération vivante, la page que lit sa vue, d'où à où.
    entrees: Vec<(u64, usize, u64, u64)>,
    copies: RefCell<Vec<Option<Arc<Copie>>>>,
    refaites: Vec<u64>,
    /// Ce que la carte lirait à chaque place : la vue dont elle est faite, et sa copie.
    montre: RefCell<Vec<Option<(Vue, Copie)>>>,
    nommees: RefCell<BTreeSet<u32>>,
    changees: RefCell<Vec<(u64, u64)>>,
    finies: Vec<u32>,
    regards: Cell<usize>,
    casse: Casse,
}

impl Monde {
    fn neuf(casse: Casse) -> Self {
        Self {
            fiches: vec![None; PLACES_DU_TAS as usize],
            entrees: (0..ENTREES).map(|e| Self::vue_neuve(0, e as u64 * 7919)).collect(),
            copies: RefCell::new(vec![None; PAGES]),
            refaites: vec![0; PAGES],
            montre: RefCell::new(vec![None; PLACES_DU_TAS as usize]),
            nommees: RefCell::default(),
            changees: RefCell::default(),
            finies: Vec::new(),
            regards: Cell::new(0),
            casse,
        }
    }

    fn vue_neuve(generation: u64, n: u64) -> (u64, usize, u64, u64) {
        let page = (n % PAGES as u64) as usize;
        let de = page as u64 * PAGE + n / 64 % 8 * 256;
        (generation, page, de, de + 256 * (1 + n / 512 % 8))
    }

    /// Un geste du jeu, le même pour deux mondes qui reçoivent les mêmes nombres.
    fn geste(&mut self, mut n: u64) {
        let mut tirer = |sur: usize| {
            let r = n % sur as u64;
            n /= sur as u64;
            r as usize
        };
        match tirer(16) {
            // Il écrit une vue ; la même qu'avant ne change rien.
            0..=8 => {
                let (place, entree) = (tirer(PLACES_DU_TAS as usize), tirer(ENTREES));
                let vue = (entree, self.entrees[entree].0);
                self.fiches[place] = Some(vue);
                if self.montre.borrow()[place].is_none_or(|m| m.0 != vue) {
                    self.montre.borrow_mut()[place] = None;
                    self.nommees.borrow_mut().insert(place as u32);
                }
            }
            // Il vide une place.
            9 => {
                let place = tirer(PLACES_DU_TAS as usize);
                self.fiches[place] = None;
                self.montre.borrow_mut()[place] = None;
                self.nommees.borrow_mut().insert(place as u32);
            }
            // Il rend une ressource : la vue finit sans que sa place soit écrite. L'entrée en nommera une autre.
            10..=12 => {
                let entree = tirer(ENTREES);
                let suivante = self.entrees[entree].0 + 1;
                self.entrees[entree] = Self::vue_neuve(suivante, tirer(1 << 30) as u64);
                self.finies.push(entree as u32);
            }
            // La copie d'une page n'est plus la bonne.
            _ => {
                let page = tirer(PAGES);
                self.refaites[page] += 1;
                self.copies.borrow_mut()[page] = None;
                self.changees.borrow_mut().push((page as u64 * PAGE, (page as u64 + 1) * PAGE));
            }
        }
    }

    /// Ce que `place` nomme, si c'est vivant.
    fn vue(&self, place: u32) -> Option<Vue> {
        self.fiches[place as usize].filter(|&(entree, generation)| self.entrees[entree].0 == generation)
    }

    /// La vraie passe, comme `State::heap_buffers`.
    fn passe(&self, picks: &mut Picks<Copie>) {
        let (compte, fins) = (self.compte(), self.finies.len() as u64);
        let mut places: Vec<u32> = std::mem::take(&mut *self.nommees.borrow_mut()).into_iter().collect();
        if self.casse == Casse::Muet {
            picks.devant.laissees.clear();
        }
        picks.devant.passe(1, &mut places);
        match (picks.passes, self.changees(picks.seq, compte)) {
            (1.., Some(changees)) => {
                for &entree in &self.finies[picks.ended as usize..] {
                    places.extend(picks.by_entry.range((entree, 0)..=(entree, u32::MAX)).map(|&(_, place)| place));
                }
                if !changees.is_empty() {
                    picks.slots_meeting(&joined(changees), &mut places);
                }
            }
            _ => places.extend(0..PLACES_DU_TAS),
        }
        places.sort_unstable();
        places.dedup();
        (picks.seq, picks.ended) = (compte, fins);
        picks.passes += 1;
        for place in places {
            self.voir(place, picks);
        }
        picks.devant.passee();
    }

    fn voir(&self, place: u32, picks: &mut Picks<Copie>) {
        self.regards.set(self.regards.get() + 1);
        let vue = self.vue(place);
        let lit = vue.map(|(entree, _)| {
            let (_, page, de, a) = self.entrees[entree];
            let copie = self.copies.borrow_mut()[page].get_or_insert_with(|| Arc::new((page, self.refaites[page]))).clone();
            (copie, de, a)
        });
        let mut toutes = self.montre.borrow_mut();
        let montre = &mut toutes[place as usize];
        let refaire = picks.devant.refaire(place) && self.casse != Casse::Fige;
        match (vue, &lit) {
            (Some(vue), Some((copie, ..))) if refaire || montre.is_none_or(|m| m.0 != vue) => *montre = Some((vue, **copie)),
            (None, _) => *montre = None,
            _ => {}
        }
        picks.refresh(place, Mirrored::Resolved(None), |_, _| {
            let page = lit.as_ref()?.0.0 as u64 * PAGE;
            Some(Picked { copy: lit, watch: (page, page + PAGE), entry: vue.map(|v| v.0 as u32) })
        });
    }
}

impl Tas<Copie> for Monde {
    fn compte(&self) -> u64 {
        self.changees.borrow().len() as u64
    }

    fn changees(&self, avant: u64, maintenant: u64) -> Option<Vec<(u64, u64)>> {
        let toutes = self.changees.borrow();
        (toutes.len() - avant as usize <= JOURNAL).then(|| toutes[avant as usize..maintenant as usize].to_vec())
    }

    fn nommer(&self, place: u32) {
        if self.casse != Casse::Sourd {
            self.nommees.borrow_mut().insert(place);
        }
    }

    fn prendre(&self, depuis: u32, n: usize, places: &mut Vec<u32>) -> Option<u32> {
        let mut nommees = self.nommees.borrow_mut();
        places.extend(nommees.range(depuis..).take(n));
        nommees.retain(|place| !places.contains(place));
        (places.len() >= n).then(|| places.last().unwrap() + 1)
    }

    fn regarder(&self, place: u32, picks: &mut Picks<Copie>) -> Regard {
        let montre = self.montre.borrow()[place as usize];
        match self.vue(place) {
            None if montre.is_some() && self.casse != Casse::Presse => return Regard::Finie,
            Some((entree, _)) if par_une_liste(self.entrees[entree].1) => return Regard::PasPrete,
            Some(vue) if !picks.devant.refaire(place) && montre.is_none_or(|m| m.0 != vue) => {
                picks.devant.faites.insert(place);
            }
            _ => {}
        }
        if !(self.casse == Casse::Distrait && place % 7 == 0) {
            self.voir(place, picks);
        }
        Regard::Fait
    }
}

/// Tout ce qu'une passe laisse derrière elle, sans les adresses : ce qu'elle a retenu de chaque place, les copies à rattacher,
/// et ce que la carte lit à chaque place.
type Etat = (
    BTreeMap<u32, (Option<(Copie, u64, u64)>, (u64, u64), Option<u32>)>,
    BTreeSet<(Copie, u64, u64)>,
    (u32, Vec<(u32, u32)>),
    Vec<Option<(Vue, Copie)>>,
);

fn etat(monde: &Monde, picks: &Picks<Copie>) -> Etat {
    let slots = picks.slots.iter().map(|(&place, p)| (place, (p.copy.as_ref().map(|c| (*c.0, c.1, c.2)), p.watch, p.entry))).collect();
    let flat: BTreeSet<_> = picks.flat.iter().map(|(copie, de, a)| (**copie, *de, *a)).collect();
    assert_eq!((flat.len(), picks.spans.len()), (picks.flat.len(), picks.flat.len()), "chaque copie une fois");
    (slots, flat, (picks.views, picks.by_entry.iter().copied().collect()), monde.montre.borrow().clone())
}

fn hasard(graine: &mut u64) -> u64 {
    *graine = graine.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *graine;
    z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}

/// Ce qu'une comparaison a vu.
#[derive(Debug, Default)]
struct Vu {
    /// Les images où les deux passes ne laissent pas la même chose.
    differentes: usize,
    /// Les bouchées qui ont changé sous une image en route une place qui montrait déjà quelque chose.
    dessous: usize,
    /// Les places regardées par la passe seule, par la passe préparée, et d'avance.
    regards: [usize; 3],
    /// Les bouchées refusées : le journal des copies avait débordé, ou aucune passe encore.
    refus: usize,
    laissees: usize,
}

/// 1 500 images du même jeu dans deux mondes : la passe seule dans l'un ; dans l'autre, des bouchées tombées n'importe où
/// entre les gestes du jeu, arrêtées au hasard.
fn comparer(mut graine: u64, casse: Casse) -> Vu {
    let (mut seul, mut devance) = (Monde::neuf(Casse::Rien), Monde::neuf(casse));
    let (mut picks_seul, mut picks_devance) = (Picks::<Copie>::default(), Picks::<Copie>::default());
    let (mut vu, mut a_lacher) = (Vu::default(), Vec::new());
    for _ in 0..1_500 {
        // De temps en temps, bien plus que ce que le journal garde.
        let gestes = if hasard(&mut graine) % 40 == 0 { 400 } else { hasard(&mut graine) % 40 };
        let bouchees = hasard(&mut graine) % 4 != 0;
        // Et parfois les copies changées n'y sont lues qu'à la fin, quand le journal a débordé.
        let tard = gestes == 400 && hasard(&mut graine) % 2 == 0;
        for geste in 0..gestes {
            let n = hasard(&mut graine);
            seul.geste(n);
            devance.geste(n);
            if bouchees && hasard(&mut graine) % 5 == 0 {
                let depuis = if hasard(&mut graine) % 3 == 0 { hasard(&mut graine) as u32 % PLACES_DU_TAS } else { 0 };
                let reste = Cell::new(hasard(&mut graine) % 12);
                let assez = || reste.replace(reste.get().saturating_sub(1)) == 0;
                let copies = hasard(&mut graine) % 3 == 0 && (!tard || geste > 300);
                let avant = (devance.montre.borrow().clone(), devance.regards.get());
                match bouchee(&mut picks_devance, &devance, (depuis, 8), copies, assez, &mut a_lacher) {
                    Some(fait) => {
                        assert!(fait.places() <= 8);
                        vu.laissees += fait.regards[Regard::Finie as usize] + fait.regards[Regard::PasPrete as usize];
                    }
                    None => vu.refus += 1,
                }
                a_lacher.clear();
                vu.regards[2] += devance.regards.get() - avant.1;
                let apres = devance.montre.borrow();
                let touchees = avant.0.iter().zip(apres.iter()).enumerate().filter(|(place, (avant, apres))| {
                    avant.is_some() && avant != apres && !picks_devance.devant.refaire(*place as u32)
                });
                vu.dessous += usize::from(touchees.count() != 0);
            }
        }
        for (monde, picks, n) in [(&seul, &mut picks_seul, 0), (&devance, &mut picks_devance, 1)] {
            let avant = monde.regards.get();
            monde.passe(picks);
            vu.regards[n] += monde.regards.get() - avant;
        }
        vu.differentes += usize::from(etat(&seul, &picks_seul) != etat(&devance, &picks_devance));
    }
    vu
}

/// Préparée d'avance ou non, la passe laisse exactement la même chose, regarde moins de places, et rien de ce que lisait déjà
/// l'image en route n'a changé sous elle.
#[test]
fn une_passe_preparee_d_avance_laisse_la_meme_chose() {
    for graine in 0..12 {
        let vu = comparer(graine, Casse::Rien);
        assert_eq!((vu.differentes, vu.dessous), (0, 0), "graine {graine} : {vu:?}");
        assert!(vu.regards[1] * 10 < vu.regards[0] * 9, "rien n'est fait d'avance : {vu:?}");
        assert!(vu.refus > 0 && vu.laissees > 0, "l'essai n'essaie pas ces cas : {vu:?}");
    }
}

/// Le même essai, le remède cassé exprès de cinq façons : il doit les voir toutes.
#[test]
fn l_essai_voit_chaque_faute() {
    for casse in [Casse::Sourd, Casse::Distrait, Casse::Muet, Casse::Fige] {
        assert!(comparer(1, casse).differentes > 0, "faute {}", casse as usize);
    }
    assert!(comparer(1, Casse::Presse).dessous > 0);
}

/// Un regard qui échoue : les places prises et pas regardées sont nommées de nouveau, celle qui a échoué comprise.
#[test]
fn un_regard_qui_echoue_ne_perd_aucune_place() {
    struct Tombe(Monde);
    impl Tas<Copie> for Tombe {
        fn compte(&self) -> u64 {
            self.0.compte()
        }
        fn changees(&self, avant: u64, maintenant: u64) -> Option<Vec<(u64, u64)>> {
            self.0.changees(avant, maintenant)
        }
        fn nommer(&self, place: u32) {
            self.0.nommer(place);
        }
        fn prendre(&self, depuis: u32, n: usize, places: &mut Vec<u32>) -> Option<u32> {
            self.0.prendre(depuis, n, places)
        }
        fn regarder(&self, place: u32, picks: &mut Picks<Copie>) -> Regard {
            if place == 5 {
                std::panic::resume_unwind(Box::new("échec voulu"));
            }
            self.0.regarder(place, picks)
        }
    }
    let tas = Tombe(Monde::neuf(Casse::Rien));
    let mut picks = Picks::<Copie>::default();
    tas.0.passe(&mut picks);
    (2..9).for_each(|place| tas.nommer(place));
    let echec = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        bouchee(&mut picks, &tas, (0, 16), true, || false, &mut Vec::new())
    }));
    assert!(echec.is_err());
    assert_eq!(tas.0.nommees.borrow().iter().copied().collect::<Vec<_>>(), [5, 6, 7, 8]);
}

/// Avant la première passe, ou quand une passe a échoué la liste en main, on ne prend rien.
#[test]
fn seule_une_passe_part_du_debut() {
    let mut monde = Monde::neuf(Casse::Rien);
    let mut graine = 3;
    (0..200).for_each(|_| monde.geste(hasard(&mut graine)));
    let nommees = monde.nommees.borrow().len();
    let mut picks = Picks::<Copie>::default();
    let essayer = |picks: &mut Picks<Copie>| bouchee(picks, &monde, (0, 8), true, || false, &mut Vec::new());
    assert_eq!(essayer(&mut picks), None);
    assert_eq!(monde.nommees.borrow().len(), nommees);
    monde.passe(&mut picks);
    assert_eq!(essayer(&mut picks), Some(Bouchee::default()));
    monde.nommer(3);
    let perdue = std::mem::take(&mut picks.flat);
    assert!(!perdue.is_empty());
    assert_eq!(essayer(&mut picks), None);
    assert!(monde.nommees.borrow().contains(&3));
}

/// La ligne du journal : rien sans passe, un seul côté sans alternance.
#[test]
fn la_ligne_de_la_minute() {
    assert_eq!(texte([[0; 4]; 2], [5; AVANCE.len()]), None);
    let allume = [2_000, 1_800_000_000, 4_000_000, 60_000];
    let avance = [3_000_000_000, 250_000, 12, 600_000, 90_000, 600_000, 20_000, 4_000, 1];
    let seul = texte([[0; 4], allume], avance).unwrap();
    assert!(
        seul.contains(
            "allumé 2000 passes de 0.90 ms (la plus longue 4.00), 30 places chacune ; d'avance 300 places par passe en 1.50 ms \
             d'un cœur économe, laissées à la passe 10 dont la vue a fini et 2 dont la copie n'est pas prête, refusées 1 ; verrou \
             tenu 0.25 ms au plus"
        ),
        "{seul}"
    );
    assert!(seul.ends_with("12 passes l'ont attendu (0.60 ms en tout, 0.09 au plus)"), "{seul}");
    let deux = texte([[1_000, 2_500_000_000, 9_000_000, 320_000], allume], avance).unwrap();
    assert!(deux.ends_with(" ; éteint 1000 passes de 2.50 ms (la plus longue 9.00), 320 places chacune"), "{deux}");
    let eteint = texte([[1_000, 2_500_000_000, 9_000_000, 320_000], [0; 4]], [0; AVANCE.len()]).unwrap();
    assert!(eteint.contains("en une minute : éteint 1000 passes"), "{eteint}");
}

#[test]
fn le_reglage_se_lit() {
    for oui in ["1", " on ", "true", "yes"] {
        assert!(demande(Some(oui)));
    }
    for non in [None, Some(""), Some("0"), Some("non")] {
        assert!(!demande(non));
    }
}

/// Un tas, ses fiches et ses listes, pour un seul fil.
struct Banc {
    tas: Box<Heap>,
    etat: Box<State>,
}

/// Ce qu'une place montre à la carte (sa ressource, 0 : aucune), si elle est faite, la copie que la passe tient à jour pour elle.
type Place = (usize, bool, Option<(usize, u64, u64)>);

impl Banc {
    fn neuf(places: u32) -> Self {
        let tas = descriptor::hnh_tas_avec_carte(places);
        let mut etat = Box::<State>::default();
        etat.set_heaps(&[std::ptr::from_ref(tas.as_ref()).cast()]);
        Self { tas, etat }
    }

    /// La passe d'une image neuve, dans `liste`. Sa durée en ms.
    fn passe(&mut self, liste: &crate::host::HostList) -> f64 {
        static IMAGE: AtomicU64 = AtomicU64::new(5_000);
        crate::frame::begun_for_test(IMAGE.fetch_add(1, Relaxed));
        let depuis = Instant::now();
        assert!(self.etat.heap_buffers(liste).is_some());
        let duree = depuis.elapsed().as_secs_f64() * 1e3;
        liste.close();
        liste.reset();
        duree
    }

    fn montre(&self) -> Vec<Place> {
        use windows::core::Interface;
        let hote = self.tas.host().unwrap();
        let gardes = HEAP_PICKS.lock().unwrap_or_else(|e| e.into_inner());
        let picks = &gardes.as_ref().unwrap()[&(std::ptr::from_ref(hote) as usize)];
        (0..PLACES_DU_BANC)
            .map(|place| {
                let (ressource, faite) = hote.hnh_montre(place);
                let lit = picks.slots.get(&place).and_then(|p| p.copy.as_ref()).map(|c| (c.0.buffer.as_raw() as usize, c.1, c.2));
                (ressource, faite, lit)
            })
            .collect()
    }

    /// Le fil fait tout ce qu'il peut faire maintenant. Sa durée en ms.
    fn devancer(&self) -> f64 {
        *FORCE.lock().unwrap() = Some(true);
        let hote = std::ptr::from_ref(self.tas.host().unwrap()) as usize;
        for (&cle, picks) in HEAP_PICKS.lock().unwrap().iter_mut().flat_map(|tables| tables.iter_mut()) {
            if cle != hote {
                // L'autre tas : la passe seule, qui notera de nouveau son adresse.
                picks.devant.jeu = 0;
            }
            // Les copies changées ne se lisent que de temps en temps : maintenant.
            picks.devant.copies = None;
        }
        let depuis = Instant::now();
        assert_eq!(tour(), PAS);
        depuis.elapsed().as_secs_f64() * 1e3
    }
}

const PLACES_DU_BANC: u32 = 8_192;
const OBJETS: usize = 4_096;
const OCTETS: usize = 4_096;

/// Un seul programme d'essai, un seul journal des copies.
static SEUL: Mutex<()> = Mutex::new(());

/// Seul, sur la carte logicielle (`HNH_SANS_CARTE=1 HNH_CARTE_LOGICIELLE=1`) :
/// `larp_gpu-xxxx.exe draw::hnh_devant::tests::les_memes_vues_et_le_temps_de_la_passe --exact --ignored --nocapture`
///
/// Deux tas de 8 192 places sur la même mémoire de 4 096 objets, écrits pareil à chaque image ; la passe seule dans l'un,
/// préparée d'avance dans l'autre. Des objets arrivent, d'autres sont remplacés entre l'avance et la passe. À chaque image les
/// deux tas montrent les mêmes copies, et l'avance n'a rien changé de ce que ses places montraient déjà. Et ce que dure chaque
/// passe ; l'avance vient la première, et fait les copies neuves : la passe seule n'a pas à les faire.
#[test]
#[ignore = "HNH : seul, sur la carte logicielle ou la vraie"]
fn les_memes_vues_et_le_temps_de_la_passe() {
    let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("un appareil Direct3D 12");
    let memoire: &'static mut [u8] = Box::leak(vec![0u8; (OBJETS + 1) * OCTETS].into_boxed_slice());
    let debut = (memoire.as_ptr() as usize).next_multiple_of(4_096);
    let objet = |k: usize| {
        let objet = crate::bufobj::Object::new(debut + k * OCTETS, OCTETS, 0, 0, crate::bufobj::Heap::Coherent, false, false);
        // Celui dont il prend la mémoire s'en va, comme dans le jeu.
        crate::bufobj::created(&objet).iter().for_each(crate::shadow::let_go_object);
        crate::shadow::register_object(objet);
    };
    // Une moitié d'avance ; l'autre arrive en route, comme le décor.
    (0..OBJETS / 2).for_each(objet);
    let mut bancs = [Banc::neuf(PLACES_DU_BANC), Banc::neuf(PLACES_DU_BANC)];
    let listes: Vec<_> = (0..2).map(|_| host.new_list().unwrap()).collect();
    let (mut graine, mut arrives) = (7, OBJETS / 2);
    // Une première passe de chacun : elle repart toujours du début.
    for (banc, liste) in bancs.iter_mut().zip(&listes) {
        *FORCE.lock().unwrap() = Some(false);
        banc.passe(liste);
    }
    println!("ms, médiane (neuf sur dix sous) ; places écrites par image | passe seule | passe préparée d'avance | l'avance");
    let mut vieilles = 0;
    for ecrites in [300usize, 1_000, 2_500] {
        let mut temps: [Vec<f64>; 3] = Default::default();
        for tour in 0..60 {
            if tour % 2 == 0 && arrives < OBJETS {
                (arrives..(arrives + 20).min(OBJETS)).for_each(objet);
                arrives = (arrives + 20).min(OBJETS);
            }
            for _ in 0..ecrites {
                let (place, k) = (hasard(&mut graine) as u32 % PLACES_DU_BANC, hasard(&mut graine) as usize % arrives);
                let (premier, nombre) = (hasard(&mut graine) as u32 % 128, hasard(&mut graine) as u32 % 9 * 14);
                for banc in &bancs {
                    let tampon = ((debut + k * OCTETS) as u64, OCTETS as u32);
                    descriptor::hnh_ecrire_tampon(&banc.tas, place, tampon, premier, nombre, 16);
                }
            }
            let avant = bancs[1].montre();
            temps[2].push(bancs[1].devancer());
            let apres = bancs[1].montre();
            for (place, (avant, apres)) in avant.iter().zip(&apres).enumerate() {
                assert!(!avant.1 || avant.0 == apres.0, "place {place} : ce qu'elle montrait a changé avant la passe");
            }
            let faites = avant.iter().zip(&apres).filter(|(avant, apres)| !avant.1 && apres.1).count();
            assert!(faites > ecrites / 3, "l'avance ne fait rien : {faites} vues sur {ecrites}");
            (0..10).for_each(|_| objet(hasard(&mut graine) as usize % arrives));
            for n in [tour % 2, 1 - tour % 2] {
                *FORCE.lock().unwrap() = Some(n == 1);
                temps[n].push(bancs[n].passe(&listes[n]));
            }
            let [seule, devancee] = bancs.each_ref().map(Banc::montre);
            assert!(seule.iter().filter(|m| m.2.is_some()).count() > ecrites / 2, "aucune vue : l'essai n'essaie rien");
            for (place, (a, b)) in seule.iter().zip(&devancee).enumerate() {
                assert_eq!(a, b, "place {place}, image {tour}");
            }
            vieilles = seule.iter().filter(|m| m.1 && m.2.is_some_and(|copie| copie.0 != m.0)).count();
        }
        let [seule, devancee, avance] = temps.map(|mut t| {
            t.sort_by(f64::total_cmp);
            format!("{:.2} ({:.2})", t[t.len() / 2], t[t.len() * 9 / 10])
        });
        println!("{ecrites:>5} | {seule} | {devancee} | {avance} | places faites qui montrent une copie remplacée : {vieilles}");
    }
    *FORCE.lock().unwrap() = None;
}
