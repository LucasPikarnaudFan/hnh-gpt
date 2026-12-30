//! Le nouveau chemin et celui d'avant côte à côte, sans carte : la copie d'un tampon est un tableau d'octets, une montée
//! attend dans une file, et un envoi à la carte la vide dans l'ordre avant de lire ce que ses listes lisent.

use std::collections::{BTreeMap, HashSet};

use super::*;

struct Hasard(u64);

impl Hasard {
    fn tire(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn sous(&mut self, n: usize) -> usize {
        (self.tire() % n as u64) as usize
    }

    /// Une fois sur `n` ; jamais pour 0.
    fn sur(&mut self, n: usize) -> bool {
        n != 0 && self.sous(n) == 0
    }

    fn remplir(&mut self, octets: &mut [u8]) {
        for mot in octets.chunks_mut(8) {
            let v = self.tire().to_le_bytes();
            mot.copy_from_slice(&v[..mot.len()]);
        }
    }
}

/// Un tampon pris : la mémoire du jeu, et ses copies sur la carte.
struct Faux {
    debut: u64,
    jeu: Mutex<Vec<u8>>,
    /// La copie comme ce module la tient ; comme le chemin d'avant la tenait ; et la mémoire unique de la console.
    neuve: Mutex<Vec<u8>>,
    avant: Mutex<Vec<u8>>,
    console: Mutex<Vec<u8>>,
    tableau: Tableau,
    /// La copie est faite : elle l'est au premier emploi, avec ce que le jeu avait déjà refermé.
    faite: AtomicBool,
    a_monter: AtomicBool,
    /// Ses lectures notées et pas encore faites par la carte ; combien de fois le jeu l'a rouvert.
    lectures: AtomicUsize,
    ouvertures: AtomicUsize,
    /// Ce qu'il tenait à chaque fermeture, tant qu'une lecture est notée.
    fermetures: Mutex<Vec<(usize, Vec<u8>)>>,
    /// La carte y a écrit depuis qu'il est refermé.
    retouche: AtomicBool,
    envois: Arc<Envois>,
}

type Montee = (Arc<Faux>, usize, Vec<u8>);

/// Les montées en attente du prochain envoi à la carte (`OWNED_SENDS`), les nôtres et celles d'avant.
#[derive(Default)]
struct Envois {
    neuves: Mutex<Vec<Montee>>,
    avant: Mutex<Vec<Montee>>,
    /// Appelée une fois, juste après qu'une de nos montées a lu la mémoire du jeu.
    pendant: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Faux {
    fn neuf(debut: u64, instances: usize, envois: &Arc<Envois>, h: &mut Hasard) -> Arc<Faux> {
        // La mémoire que le jeu reçoit porte les restes d'un autre.
        let mut restes = vec![0u8; instances * 64];
        h.remplir(&mut restes);
        Arc::new(Faux {
            debut,
            jeu: Mutex::new(restes.clone()),
            neuve: Mutex::new(vec![0; instances * 64]),
            avant: Mutex::new(vec![0; instances * 64]),
            console: Mutex::new(restes),
            tableau: Tableau::neuf(),
            faite: AtomicBool::new(false),
            a_monter: AtomicBool::new(false),
            lectures: AtomicUsize::new(0),
            ouvertures: AtomicUsize::new(0),
            fermetures: Mutex::default(),
            retouche: AtomicBool::new(false),
            envois: envois.clone(),
        })
    }

    fn instances(&self) -> usize {
        self.jeu.lock().unwrap().len() / 64
    }

    fn entier(self: &Arc<Self>) -> Montee {
        (self.clone(), 0, self.jeu.lock().unwrap().clone())
    }
}

impl Tampon for Arc<Faux> {
    fn debut(&self) -> u64 {
        self.debut
    }

    fn octets(&self) -> u64 {
        self.jeu.lock().unwrap().len() as u64
    }

    fn tableau(&self) -> &Tableau {
        &self.tableau
    }

    fn est(&self, autre: &Self) -> bool {
        Arc::ptr_eq(self, autre)
    }

    fn envoyer(&self, de: u64, a: u64) {
        let octets = self.jeu.lock().unwrap()[de as usize..a as usize].to_vec();
        self.envois.neuves.lock().unwrap().push((self.clone(), de as usize, octets));
        let pendant = self.envois.pendant.lock().unwrap().take();
        if let Some(f) = pendant {
            f();
        }
    }
}

/// Une construction, ou une lecture par un shader, notée dans une liste du jeu.
struct Lecture {
    t: Arc<Faux>,
    de: usize,
    a: usize,
    /// Ce que la mémoire du jeu y tenait en la notant, et la carte avec le chemin d'avant ; depuis quelle ouverture ; si la
    /// carte ne l'avait pas retouché.
    attendu: Vec<u8>,
    alors: Vec<u8>,
    ouvertures: usize,
    intact: bool,
}

/// Ce qui retient un tampon refermé jusqu'à ce qu'il soit monté.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Filet {
    Envoi,
    Construction,
    Rouvert,
    Rendu,
}

struct Monde {
    file: File<Arc<Faux>>,
    envois: Arc<Envois>,
    /// Les tampons vivants (la table de `super::super`).
    table: Mutex<BTreeMap<u64, Arc<Faux>>>,
    /// Les listes que le jeu a données et que la carte n'a pas encore.
    lectures: Mutex<Vec<Lecture>>,
    /// Un envoi à la carte après l'autre.
    carte: Mutex<Hasard>,
    /// Celui qu'on enlève, pour voir que l'essai le voit.
    sans: Option<Filet>,
    /// Les montées doivent être exactement celles d'avant.
    pareil: AtomicBool,
    /// Des questions comptent moins que ce qui sera lu.
    trompe: AtomicBool,
    faites: AtomicUsize,
    monte: [AtomicU64; 2],
}

impl Monde {
    fn neuf(sans: Option<Filet>, pareil: bool) -> Self {
        Monde {
            file: File::neuve(),
            envois: Arc::default(),
            table: Mutex::default(),
            lectures: Mutex::default(),
            carte: Mutex::new(Hasard(0x1234_5678_9ABC_DEF1)),
            sans,
            pareil: AtomicBool::new(pareil),
            trompe: AtomicBool::new(false),
            faites: AtomicUsize::new(0),
            monte: [const { AtomicU64::new(0) }; 2],
        }
    }

    fn creer(&self, debut: u64, instances: usize, h: &mut Hasard) -> Arc<Faux> {
        let t = Faux::neuf(debut, instances, &self.envois, h);
        assert!(self.table.lock().unwrap().insert(debut, t.clone()).is_none());
        t
    }

    /// Le jeu rend le tampon : sa mémoire sert aussitôt à autre chose.
    fn rendre(&self, t: &Arc<Faux>, h: &mut Hasard) {
        if self.sans != Some(Filet::Rendu) {
            self.file.avant_de_rendre(t.debut);
        }
        self.table.lock().unwrap().remove(&t.debut).unwrap();
        h.remplir(&mut t.jeu.lock().unwrap());
    }

    fn ouvrir(&self, t: &Arc<Faux>) {
        t.ouvertures.fetch_add(1, Relaxed);
        if self.sans != Some(Filet::Rouvert) {
            self.file.avant_d_ecrire(t.debut, t.octets());
        }
    }

    fn ecrire(&self, t: &Arc<Faux>, de: usize, a: usize, h: &mut Hasard) {
        let mut jeu = t.jeu.lock().unwrap();
        h.remplir(&mut jeu[de * 64..a * 64]);
        t.console.lock().unwrap()[de * 64..a * 64].copy_from_slice(&jeu[de * 64..a * 64]);
    }

    /// `super::super::taken_written`.
    fn refermer(&self, mode: Mode, t: &Arc<Faux>) {
        t.retouche.store(false, Relaxed);
        {
            let mut fermetures = t.fermetures.lock().unwrap();
            if t.lectures.load(Acquire) == 0 {
                fermetures.clear();
            }
            fermetures.push((t.ouvertures.load(Relaxed), t.jeu.lock().unwrap().clone()));
        }
        if !t.faite.load(Acquire) {
            t.a_monter.store(true, Release);
            return;
        }
        self.envois.avant.lock().unwrap().push(t.entier());
        if !self.file.fermer(mode, t) {
            t.envoyer(0, t.octets());
        }
    }

    fn question(&self, mode: Mode, at: u64, n: usize) {
        self.file.question(mode, at, n as u32, || {
            self.table.lock().unwrap().get(&at).filter(|t| t.faite.load(Acquire)).cloned()
        });
    }

    /// `super::super::find` : la copie qui tient `[at, at + octets)`, faite au premier emploi.
    fn trouver(&self, at: u64, octets: u64) -> Option<Arc<Faux>> {
        let table = self.table.lock().unwrap();
        let t = table.range(..=at).next_back().map(|(_, t)| t).filter(|t| at + octets <= t.debut + t.octets())?.clone();
        if !t.faite.swap(true, Release) && t.a_monter.swap(false, Acquire) {
            self.envois.avant.lock().unwrap().push(t.entier());
            t.envoyer(0, t.octets());
        }
        Some(t)
    }

    fn noter(&self, t: Arc<Faux>, de: usize, a: usize) {
        let [attendu, alors] = [&t.jeu, &t.avant].map(|o| o.lock().unwrap()[de..a].to_vec());
        let (ouvertures, intact) = (t.ouvertures.load(Relaxed), !t.retouche.load(Relaxed));
        t.lectures.fetch_add(1, Release);
        self.lectures.lock().unwrap().push(Lecture { t, de, a, attendu, alors, ouvertures, intact });
    }

    /// Le jeu construit une structure sur les `n` instances à `at`.
    fn construire(&self, at: u64, n: usize) {
        let octets = n as u64 * 64;
        if self.sans != Some(Filet::Construction) {
            self.file.lues(at, octets, || self.trouver(at, octets));
        }
        let t = self.trouver(at, octets).unwrap();
        let de = (at - t.debut) as usize;
        self.noter(t, de, de + n * 64);
    }

    /// Un envoi : ce que les listes déjà données lisent est ce que le chemin d'avant leur faisait lire, et ce que le jeu avait
    /// écrit. S'il a rouvert le tableau entre la liste et l'envoi (il l'évite : la console n'y promet rien), chaque octet est
    /// celui d'alors, ou d'une des fermetures depuis. La carte retouche ensuite des instances lues (`instance_rotation_fixup`).
    fn envoyer_a_la_carte(&self) -> Result<(), String> {
        let mut h = self.carte.lock().unwrap();
        let lectures = std::mem::take(&mut *self.lectures.lock().unwrap());
        if self.sans != Some(Filet::Envoi) {
            self.file.avant_l_envoi();
        }
        let neuves = std::mem::take(&mut *self.envois.neuves.lock().unwrap());
        let avant = std::mem::take(&mut *self.envois.avant.lock().unwrap());
        if self.pareil.load(Relaxed) {
            let pareil = |(a, b): (&Montee, &Montee)| Arc::ptr_eq(&a.0, &b.0) && (a.1, &a.2) == (b.1, &b.2);
            if neuves.len() != avant.len() || !neuves.iter().zip(&avant).all(pareil) {
                return Err("pas les montées d'avant".into());
            }
        }
        for (i, toutes) in [&neuves, &avant].into_iter().enumerate() {
            for (t, de, octets) in toutes {
                let copie = if i == 0 { &t.neuve } else { &t.avant };
                copie.lock().unwrap()[*de..*de + octets.len()].copy_from_slice(octets);
                self.monte[i].fetch_add(octets.len() as u64, Relaxed);
            }
        }
        for l in &lectures {
            let (neuve, avant) = (l.t.neuve.lock().unwrap(), l.t.avant.lock().unwrap());
            let lu = &neuve[l.de..l.a];
            let ou = || format!("{:#x}, octets {} à {} sur {}", l.t.debut, l.de, l.a, neuve.len());
            let avant = &avant[l.de..l.a];
            if l.t.ouvertures.load(Relaxed) != l.ouvertures {
                let fermetures = l.t.fermetures.lock().unwrap();
                let depuis: Vec<_> = fermetures.iter().filter(|f| f.0 > l.ouvertures).map(|f| &f.1[l.de..l.a]).collect();
                let permis = |i: usize| {
                    [avant, &l.attendu, &l.alors].iter().any(|v| lu[i] == v[i]) || depuis.iter().any(|f| lu[i] == f[i])
                };
                if !(0..lu.len()).all(permis) {
                    return Err(format!("{}, rouvert depuis : ni l'octet d'alors, ni un d'une de ses fermetures", ou()));
                }
                continue;
            }
            if l.intact && lu != &l.attendu[..] {
                return Err(format!("{} : pas ce que le jeu a écrit", ou()));
            }
            // (La suite d'un tableau dont la question comptait trop peu monte à la construction : si la carte vient d'y
            // retoucher ce qu'une liste d'avant lisait, on y relit ce que le jeu a écrit.)
            let permis = |i: usize| lu[i] == avant[i] || self.trompe.load(Relaxed) && lu[i] == l.attendu[i];
            if !(0..lu.len()).all(permis) {
                return Err(format!("{} : pas ce que la carte lisait avant", ou()));
            }
        }
        for l in &lectures {
            let copies = [&l.t.neuve, &l.t.avant, &l.t.console].map(|c| c.lock().unwrap());
            let retouches: Vec<_> = (0..(l.a - l.de) / 200).map(|_| (l.de + h.sous(l.a - l.de), h.tire() as u8)).collect();
            for mut c in copies {
                retouches.iter().for_each(|&(ici, octet)| c[ici] = octet);
            }
            l.t.retouche.fetch_or(!retouches.is_empty(), Relaxed);
        }
        for l in &lectures {
            l.t.lectures.fetch_sub(1, Release);
        }
        self.faites.fetch_add(lectures.len(), Relaxed);
        Ok(())
    }

    /// Envoi, construction, rouvert, rendu, reconnu.
    fn doutes(&self) -> [u64; DOUTES] {
        self.file.doutes.each_ref().map(|n| n.load(Relaxed))
    }
}

/// Ce qui arrive au hasard, une fois sur tant (0 : jamais).
#[derive(Clone, Copy)]
struct Sorts {
    /// Un envoi à la carte passe, entre deux gestes du jeu.
    envoi: usize,
    /// La question ne vient pas ; ou elle compte autre chose que ce qui sera lu.
    muet: usize,
    menteur: usize,
    /// Le jeu réécrit le même tableau dans la même image, en entier ou en partie.
    encore: usize,
    /// Un tableau change de place ou de taille ; ou tous à la fois, au changement de décor.
    demenage: usize,
    decor: usize,
}

/// Le jeu comme il fait : une question juste, une construction, un envoi par image.
const CALME: Sorts = Sorts { envoi: 0, muet: 0, menteur: 0, encore: 0, demenage: 0, decor: 0 };
const TOUT_A_LA_FOIS: Sorts = Sorts { envoi: 5, muet: 5, menteur: 6, encore: 3, demenage: 12, decor: 20 };

/// Le réglage : toujours le même, ou un autre à tout moment, comme en alternance.
#[derive(Clone, Copy, Debug)]
enum Regle {
    Toujours(Mode),
    Alterne,
    /// Allumé, puis coupé pour de bon à cette image.
    Eteint(usize),
}

fn jouer(m: &Monde, regle: Regle, graine: u64, images: usize, s: Sorts) -> Result<(), String> {
    const STRUCTURES: usize = 6;
    m.trompe.store(s.menteur != 0, Relaxed);
    let mut h = Hasard(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let eteint = AtomicBool::new(false);
    let mode = |h: &mut Hasard| match regle {
        Regle::Toujours(mode) => mode,
        Regle::Alterne => [Mode::Coupe, Mode::Compte, Mode::Juste][h.sous(3)],
        Regle::Eteint(_) => if eteint.load(Relaxed) { Mode::Coupe } else { Mode::Juste },
    };
    // Une place par tampon, ou sa voisine : un tableau refait revient souvent à la même adresse, avec une autre taille.
    let place = |a: usize, k: usize, h: &mut Hasard| 0x1_0000_0000 + ((a * 3 + k) * 2 + h.sous(2)) as u64 * 0x10_0000;
    let taille = |h: &mut Hasard| {
        let au_plus = [4, 40, 300][h.sous(3)];
        1 + h.sous(au_plus)
    };
    let refaire = |t: Option<Arc<Faux>>, a: usize, k: usize, h: &mut Hasard| {
        if let Some(t) = t {
            m.rendre(&t, h);
        }
        m.creer(place(a, k, h), taille(h), h)
    };
    let mut anneaux: Vec<Vec<Arc<Faux>>> =
        (0..STRUCTURES).map(|a| (0..3).map(|k| refaire(None, a, k, &mut h)).collect()).collect();
    for image in 0..images {
        if matches!(regle, Regle::Eteint(n) if n == image) {
            eteint.store(true, Relaxed);
            m.pareil.store(true, Relaxed);
        }
        let decor = h.sur(s.decor);
        for a in 0..STRUCTURES {
            let k = image % 3;
            if decor || h.sur(s.demenage) {
                for (k, t) in anneaux[a].iter_mut().enumerate() {
                    *t = refaire(Some(t.clone()), a, k, &mut h);
                }
            }
            let t = &anneaux[a][k].clone();
            let passe = |h: &mut Hasard| if h.sur(s.envoi) { m.envoyer_a_la_carte() } else { Ok(()) };
            let mut n = 0;
            let mut tour = 0;
            loop {
                m.ouvrir(t);
                let plein = t.instances();
                if tour == 0 || h.sur(2) {
                    n = match h.sous(8) {
                        0 => 0,
                        1 => 1,
                        2 => plein,
                        _ => h.sous(plein + 1),
                    };
                    let moitie = h.sous(n + 1);
                    m.ecrire(t, 0, moitie, &mut h);
                    passe(&mut h)?;
                    m.ecrire(t, moitie, n, &mut h);
                } else {
                    // Une part au milieu, ou une suite.
                    let de = h.sous(plein);
                    let a = de + 1 + h.sous(plein - de);
                    m.ecrire(t, de, a, &mut h);
                    n = n.max(if de <= n { a } else { 0 });
                }
                m.refermer(mode(&mut h), t);
                passe(&mut h)?;
                let muet = h.sur(s.muet);
                if !muet {
                    let dites = if h.sur(s.menteur) { h.sous(plein + 9) } else { n };
                    m.question(mode(&mut h), t.debut, dites);
                    if h.sur(s.menteur) {
                        // Une autre structure, sur la suite du même tableau.
                        let de = h.sous(plein);
                        m.question(mode(&mut h), t.debut + de as u64 * 64, plein - de);
                    }
                    passe(&mut h)?;
                }
                let encore = h.sur(s.encore);
                if muet && h.sur(2) {
                    // Pas une structure : un shader lit le tampon, jusqu'au bout. Le jeu peut le rendre aussitôt.
                    if t.faite.load(Relaxed) {
                        m.noter(t.clone(), 0, plein * 64);
                    }
                    if h.sur(s.demenage) {
                        anneaux[a][k] = refaire(Some(t.clone()), a, k, &mut h);
                        passe(&mut h)?;
                        break;
                    }
                } else {
                    let de = if h.sur(s.menteur) { h.sous(n + 1) } else { 0 };
                    m.construire(t.debut + de as u64 * 64, n - de);
                    if h.sur(s.menteur) {
                        m.construire(t.debut, plein);
                    }
                }
                passe(&mut h)?;
                tour += 1;
                if !encore {
                    break;
                }
            }
        }
        m.envoyer_a_la_carte()?;
    }
    Ok(())
}

#[test]
fn le_reglage_se_lit() {
    for v in [None, Some(""), Some("0"), Some("off"), Some("2"), Some("oui")] {
        assert_eq!(lire(v), Mode::Coupe, "{v:?}");
    }
    for v in ["1", " on ", "true"] {
        assert_eq!(lire(Some(v)), Mode::Juste);
    }
    assert_eq!(lire(Some("compte")), Mode::Compte);
}

/// Des tableaux réécrits en cours d'image, déplacés, agrandis, refaits au changement de décor, des questions qui manquent ou
/// qui se trompent, des envois n'importe quand, le réglage qui change : la carte lit ce qu'elle lisait avant.
#[test]
fn la_carte_lit_les_memes_octets() {
    let mut doutes = [0; 5];
    let graines = std::env::var("HNH_GRAINES").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    for graine in 0..graines {
        for (quoi, s) in [
            ("calme", CALME),
            ("des envois au milieu", Sorts { envoi: 6, ..CALME }),
            ("réécrits en cours d'image", Sorts { encore: 2, ..CALME }),
            ("déplacés, d'une autre taille", Sorts { demenage: 6, decor: 9, ..CALME }),
            ("des questions qui manquent", Sorts { muet: 3, ..CALME }),
            ("des questions fausses", Sorts { menteur: 3, ..CALME }),
            ("tout à la fois", TOUT_A_LA_FOIS),
        ] {
            for regle in [Regle::Toujours(Mode::Juste), Regle::Alterne] {
                let m = Monde::neuf(None, false);
                jouer(&m, regle, graine, 60, s).unwrap_or_else(|e| panic!("graine {graine}, {quoi}, {regle:?} : {e}"));
                assert!(m.file.verrou().is_empty() && m.file.combien.load(Relaxed) == 0);
                doutes.iter_mut().zip(m.doutes()).for_each(|(d, n)| *d += n);
            }
        }
    }
    println!("{graines} graines ; doutes (envoi, construction, rouvert, rendu, reconnu) : {doutes:?}");
    assert!(doutes.iter().all(|&n| n > 10), "chaque doute a eu lieu : {doutes:?}");
}

/// Aucun des quatre filets n'est de trop, et l'essai voit celui qui manque.
#[test]
fn un_filet_enleve_se_voit() {
    for filet in [Filet::Envoi, Filet::Construction, Filet::Rouvert, Filet::Rendu] {
        let vu = (0..40).find(|&graine| {
            jouer(&Monde::neuf(Some(filet), false), Regle::Toujours(Mode::Juste), graine, 60, TOUT_A_LA_FOIS).is_err()
        });
        assert!(vu.is_some(), "sans {filet:?}, rien ne se voit");
    }
}

/// Réglage absent, ou qui ne fait que compter : les mêmes montées qu'avant, dans le même ordre, octet pour octet.
#[test]
fn coupe_ou_en_compte_rien_ne_change() {
    for mode in [Mode::Coupe, Mode::Compte] {
        for graine in 0..60 {
            let m = Monde::neuf(None, true);
            jouer(&m, Regle::Toujours(mode), graine, 60, TOUT_A_LA_FOIS).unwrap();
            assert_eq!(m.monte[0].load(Relaxed), m.monte[1].load(Relaxed));
            assert!(m.file.comptes[1].iter().all(|n| n.load(Relaxed) == 0));
            let c = m.file.comptes[0].each_ref().map(|n| n.load(Relaxed));
            assert!(if mode == Mode::Compte { c[FERMES] > 0 && c[MONTES] == c[PLACE] } else { c == [0; COMPTES] }, "{c:?}");
            assert!(!m.file.servie.load(Relaxed));
        }
    }
    // Et dès qu'on l'éteint, comme s'il n'avait jamais été allumé.
    for graine in 0..60 {
        jouer(&Monde::neuf(None, false), Regle::Eteint(30), graine, 60, TOUT_A_LA_FOIS).unwrap();
    }
}

/// Le jeu comme il fait : seules les instances écrites montent, une fois chaque tampon reconnu, et aucun doute. La copie
/// entière est alors ce que la console garderait dans sa mémoire, restes compris.
#[test]
fn seules_les_instances_montent() {
    let m = Monde::neuf(None, false);
    jouer(&m, Regle::Toujours(Mode::Juste), 7, 900, CALME).unwrap();
    let c = m.file.comptes[1].each_ref().map(|n| n.load(Relaxed));
    assert_eq!(m.doutes(), [0, 0, 0, 0, 18], "un doute par tampon neuf, aucun ensuite");
    assert_eq!(c[MONTES], c[ECRITS]);
    assert!(c[ECRITS] * 10 < c[PLACE] * 6, "{} sur {}", c[ECRITS], c[PLACE]);
    // (Le premier tour de chaque tampon et sa reconnaissance passent en entier.)
    assert!(m.monte[0].load(Relaxed) * 10 < m.monte[1].load(Relaxed) * 6);
    for t in m.table.lock().unwrap().values() {
        let (neuve, console) = (t.neuve.lock().unwrap(), t.console.lock().unwrap());
        let ecart = neuve.iter().zip(console.iter()).filter(|(a, b)| a != b).count();
        assert_eq!(ecart, 0, "{:#x}", t.debut);
    }
}

/// Au premier doute : le tampon entier, une fois, et la raison comptée.
#[test]
fn chaque_doute_monte_en_entier_et_se_compte() {
    let mut h = Hasard(99);
    let monter = |doute: usize, geste: &dyn Fn(&Monde, &Arc<Faux>, &mut Hasard)| {
        let mut h = Hasard(99);
        let m = Arc::new(Monde::neuf(None, false));
        let t = m.creer(0x5000_0000, 50, &mut h);
        // Reconnu, et rien en attente.
        m.trouver(t.debut, 64).unwrap();
        m.question(Mode::Juste, t.debut, 3);
        m.envoyer_a_la_carte().unwrap();
        assert_eq!(m.doutes(), [0, 0, 0, 0, 1]);
        m.ouvrir(&t);
        m.ecrire(&t, 0, 20, &mut h);
        let voulu = t.jeu.lock().unwrap().clone();
        m.refermer(Mode::Juste, &t);
        assert!(m.envois.neuves.lock().unwrap().is_empty(), "refermé, il attend sa question");
        if doute != usize::MAX {
            let m2 = m.clone();
            let tenu = move || assert!(m2.file.attente.try_lock().is_err(), "qui ne trouve plus le tampon doit le savoir monté");
            *m.envois.pendant.lock().unwrap() = Some(Box::new(tenu));
        }
        geste(&m, &t, &mut h);
        assert!(m.envois.pendant.lock().unwrap().is_none());
        let montees = m.envois.neuves.lock().unwrap();
        let mut attendus = [0, 0, 0, 0, 1];
        if doute == usize::MAX {
            assert_eq!(montees.iter().map(|e| (e.1, e.2.len())).collect::<Vec<_>>(), [(0, 20 * 64)]);
            assert!(montees[0].2 == voulu[..20 * 64]);
        } else {
            attendus[doute] = 1;
            assert_eq!(montees.iter().map(|e| (e.1, e.2.len())).collect::<Vec<_>>(), [(0, 50 * 64)]);
            assert!(montees[0].2 == voulu, "tel que le jeu l'a refermé");
        }
        assert_eq!(m.doutes(), attendus);
        assert!(m.file.verrou().is_empty());
    };
    // Sans doute : la question juste, puis la construction.
    monter(usize::MAX, &|m, t, _| {
        m.question(Mode::Juste, t.debut, 20);
        m.construire(t.debut, 20);
    });
    monter(0, &|m, _, _| m.file.avant_l_envoi());
    monter(1, &|m, t, _| m.construire(t.debut, 20));
    monter(1, &|m, t, _| m.construire(t.debut + 64, 19));
    monter(2, &|m, t, h| {
        m.ouvrir(t);
        m.ecrire(t, 0, 5, h);
    });
    // Rouvert en partie : un octet suffit, au début, à la fin, ou au bout d'une plage qui commence avant.
    for (de, octets) in [(0, 1), (50 * 64 - 1, 1), (-64, 65)] {
        monter(2, &|m, t, _| m.file.avant_d_ecrire(t.debut.wrapping_add_signed(de), octets));
    }
    // Juste avant et juste après, ce n'est pas lui : il attend encore.
    monter(usize::MAX, &|m, t, _| {
        m.file.avant_d_ecrire(t.debut - 64, 64);
        m.file.avant_d_ecrire(t.debut + 50 * 64, 64);
        assert_eq!(m.file.verrou().len(), 1);
        m.question(Mode::Juste, t.debut, 20);
    });
    monter(3, &|m, t, h| m.rendre(t, h));
    // Le réglage s'éteint avant la question : elle vaut encore.
    monter(usize::MAX, &|m, t, _| m.question(Mode::Coupe, t.debut, 20));
    // Une question trop courte : la suite monte à la construction, et ce que la carte a retouché reste.
    let m = Monde::neuf(None, false);
    let t = m.creer(0x5000_0000, 50, &mut h);
    m.trouver(t.debut, 64).unwrap();
    m.question(Mode::Juste, t.debut, 3);
    m.ouvrir(&t);
    m.ecrire(&t, 0, 50, &mut h);
    m.refermer(Mode::Juste, &t);
    m.question(Mode::Juste, t.debut, 12);
    m.construire(t.debut, 12);
    m.envoyer_a_la_carte().unwrap();
    m.construire(t.debut + 5 * 64, 10);
    assert_eq!(m.envois.neuves.lock().unwrap().iter().map(|e| (e.1, e.2.len())).collect::<Vec<_>>(), [(12 * 64, 38 * 64)]);
    assert_eq!(m.doutes(), [0, 1, 0, 0, 1]);
    m.envoyer_a_la_carte().unwrap();
}

/// La question ne vient plus : le tampon attend une fois pour rien, puis monte à chaque fermeture, comme avant, jusqu'à la
/// prochaine question.
#[test]
fn un_doute_fait_oublier_le_tampon() {
    let mut h = Hasard(3);
    let m = Monde::neuf(None, false);
    let t = m.creer(0x6000_0000, 40, &mut h);
    m.trouver(t.debut, 64).unwrap();
    m.question(Mode::Juste, t.debut, 1);
    let mut en_attente = Vec::new();
    for image in 0..6 {
        m.ouvrir(&t);
        m.ecrire(&t, 0, 40, &mut h);
        m.refermer(Mode::Juste, &t);
        en_attente.push(m.file.verrou().len());
        if image == 3 {
            m.question(Mode::Juste, t.debut, 40);
        }
        m.construire(t.debut, 40);
        m.envoyer_a_la_carte().unwrap();
    }
    assert_eq!(en_attente, [1, 0, 0, 0, 1, 0]);
    assert_eq!(m.doutes(), [0, 2, 0, 0, 2]);
}

/// Refermé une fois de plus pendant que la réponse à sa question monte : la seconde fermeture attend à son tour.
#[test]
fn referme_pendant_qu_il_monte_il_n_est_pas_oublie() {
    let mut h = Hasard(5);
    let m = Arc::new(Monde::neuf(None, false));
    let t = m.creer(0x7000_0000, 30, &mut h);
    m.trouver(t.debut, 64).unwrap();
    m.question(Mode::Juste, t.debut, 1);
    m.ecrire(&t, 0, 30, &mut h);
    m.refermer(Mode::Juste, &t);
    let (m2, t2) = (m.clone(), t.clone());
    *m.envois.pendant.lock().unwrap() = Some(Box::new(move || {
        m2.ecrire(&t2, 0, 30, &mut Hasard(77));
        m2.refermer(Mode::Juste, &t2);
    }));
    m.question(Mode::Juste, t.debut, 30);
    assert_eq!(m.file.verrou().len(), 1);
    m.construire(t.debut, 30);
    m.envoyer_a_la_carte().unwrap();
}

/// Huit fils du jeu, chacun ses tableaux, réécrits, déplacés, refaits, pendant que deux autres envoient à la carte sans
/// arrêt : chaque construction lit exactement ce que son fil avait écrit.
#[test]
fn huit_fils_et_deux_envois() {
    const FILS: u64 = 8;
    const IMAGES: usize = 1_500;
    /// Un fil de moins, même par une panique.
    struct Fini<'a>(&'a AtomicUsize);
    impl Drop for Fini<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Release);
        }
    }
    let m = Monde::neuf(None, false);
    let [restent, envoient] = [FILS as usize, 2].map(AtomicUsize::new);
    let notees = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                let _fini = Fini(&envoient);
                while restent.load(Acquire) != 0 {
                    m.envoyer_a_la_carte().unwrap();
                    std::thread::yield_now();
                }
            });
        }
        for f in 0..FILS {
            let (m, restent, envoient, notees) = (&m, &restent, &envoient, &notees);
            s.spawn(move || {
                let _fini = Fini(restent);
                let mut h = Hasard((f + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
                let place = |k: usize, h: &mut Hasard| (f + 1) << 32 | (k * 2 + h.sous(2)) as u64 * 0x10_0000;
                let mut anneau: Vec<_> = (0..6).map(|k| m.creer(place(k, &mut h), 1 + h.sous(120), &mut h)).collect();
                for image in 0..IMAGES {
                    for k in [image % 3, 3 + image % 3] {
                        // Le jeu ne réécrit un tableau qu'une fois la carte loin de lui.
                        while anneau[k].lectures.load(Acquire) != 0 {
                            assert_eq!(envoient.load(Acquire), 2, "un envoi à la carte a échoué");
                            std::thread::yield_now();
                        }
                        if h.sur(30) {
                            m.rendre(&anneau[k], &mut h);
                            anneau[k] = m.creer(place(k, &mut h), 1 + h.sous(120), &mut h);
                        }
                        let t = &anneau[k];
                        let mut n = 0;
                        for _ in 0..1 + usize::from(h.sur(5)) {
                            m.ouvrir(t);
                            n = 1 + h.sous(t.instances());
                            m.ecrire(t, 0, n, &mut h);
                            m.refermer(Mode::Juste, t);
                            if !h.sur(7) {
                                m.question(Mode::Juste, t.debut, if h.sur(9) { n / 2 } else { n });
                            }
                        }
                        m.construire(t.debut, n);
                        notees.fetch_add(1, Relaxed);
                    }
                }
            });
        }
    });
    m.envoyer_a_la_carte().unwrap();
    assert_eq!(m.faites.load(Relaxed), notees.load(Relaxed));
    assert_eq!(notees.load(Relaxed), FILS as usize * IMAGES * 2);
    assert!(m.file.verrou().is_empty());
    let doutes = m.doutes();
    println!("doutes (envoi, construction, rouvert, rendu, reconnu) : {doutes:?}");
    assert!(doutes[0] > 0 && doutes[1] > 0 && doutes[4] > 0, "{doutes:?}");
    // (Rien d'autre ne tient un tampon rendu.)
    let vivants: HashSet<_> = m.table.lock().unwrap().values().map(|t| Arc::as_ptr(t) as usize).collect();
    assert_eq!(vivants.len(), FILS as usize * 6);
}
