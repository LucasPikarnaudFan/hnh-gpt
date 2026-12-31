// SPDX-License-Identifier: GPL-3.0-or-later
//! Le monde partage a quatre, sans le jeu ni le reseau : une foule qui suit des chemins connus d'avance, et ce que chacun en voit.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use hnh_noyau::*;

/// La taille de chaque sorte d'element, comptee ici a part du code : l'essai lit les messages comme un inconnu.
const TAILLES: [(u8, usize); 17] =
    [(1, 77), (2, 79), (3, 98), (4, 5), (5, 13), (6, 9), (7, 3), (8, 22), (9, 26), (10, 12), (16, 45), (17, 6), (18, 49), (19, 20), (20, 4), (21, 10), (23, 4)];
/// Ce qu'une 1.15 refuse.
const NEUFS: [u8; 6] = [7, 8, 9, 10, 19, 20];

/// Chaque element : sa sorte, et le reste de ses octets.
fn elements(octets: &[u8]) -> Vec<(u8, &[u8])> {
    let (mut i, mut v) = (8, Vec::new());
    while i < octets.len() {
        v.push((octets[i], &octets[i + 1..]));
        i += TAILLES.iter().find(|t| t.0 == octets[i]).expect("sorte inconnue").1;
    }
    assert!(i == octets.len() && v.len() == octets[3] as usize, "le message se lit jusqu'au bout");
    v
}

/// Ce qu'une 1.16.0 dit savoir faire : le monde partage, rien de plus.
fn vieillir(octets: &mut [u8]) {
    let mut i = 8;
    while i < octets.len() {
        if octets[i] == 18 && octets[i + 15..i + 17] == 0x4843_u16.to_le_bytes() {
            octets[i + 33] &= 1;
        }
        i += TAILLES.iter().find(|t| t.0 == octets[i]).expect("sorte inconnue").1;
    }
}

struct Vol {
    arrive: u64,
    de: usize,
    vers: usize,
    canal: Canal,
    octets: Vec<u8>,
}

struct Ville {
    t: u64,
    decalages: [u64; 4],
    noyaux: [Noyau; 4],
    relies: [bool; 4],
    vols: Vec<Vol>,
    dernier: [[u64; 4]; 4],
    graine: u64,
    perte: u64,
    /// Le trajet, puis la gigue.
    trajet: (u64, u64),
    /// Ce que la ligne de chacun fait attendre en plus a ce qu'il envoie.
    file: [u64; 4],
    /// Ce que le relais laisse passer a l'hote, en octets par ms ; 0 : tout. Le reste fait la queue, jusqu'a `libre`.
    debit: f64,
    libre: f64,
    ou: [[f64; 3]; 4],
    /// A quelle vitesse ils disent aller.
    vont: [[f32; 3]; 4],
    drapeaux: [u32; 4],
    /// Ce jeu ne pose plus rien.
    pause: [bool; 4],
    /// Tout ce PC est arrete : il ne lit ni n'envoie rien, et ce qu'on lui dit l'attend.
    fige: Option<usize>,
    /// Qui decrit une foule, et combien d'entites elle compte.
    foules: [usize; 4],
    /// Ce qui est arrive a quelques-uns, tel que le jeu de leur maitre l'a decide : la sante qui reste, ou une voiture qui n'est plus a la rue.
    santes: BTreeMap<u16, u16>,
    prises: BTreeSet<u16>,
    /// Les voitures de la rue freinent, repartent et tournent comme en vrai, au lieu de suivre un cercle.
    flanent: bool,
    /// Ce joueur a la 1.16.0 : il ne dit pas savoir montrer une grande foule.
    vieux: [bool; 4],
    /// Entre deux listes du jeu.
    pas: u64,
    /// Octets partis, tous confondus puis pour la foule seule.
    octets: [[u64; 4]; 4],
    octets_foule: [[u64; 4]; 4],
    recus: [Vec<HnhEvenement>; 4],
    /// Les entites nommees d'une place a l'autre et pas encore retirees : maitre et numero.
    nommes: [[BTreeSet<(u8, u16)>; 4]; 4],
    /// Combien de fois l'hote a redit chaque joueur, puis chaque voiture partagee, a l'invite 1.
    redits: BTreeMap<(u8, u8), u64>,
    /// Quand l'hote a dit pour la derniere fois chaque entite a l'invite 1, et le plus long silence sur une entite qu'il lui montre : une qui
    /// bouge, puis une voiture garee ou quelqu'un d'assis.
    dites: BTreeMap<u16, u64>,
    silence: [u64; 2],
}

impl Ville {
    fn nouvelle(graine: u64, joueurs: usize) -> Self {
        let decalages = [5_000, 1_234_567, 77, 1_700_000_000_000];
        let mut v = Self {
            t: 0,
            decalages,
            noyaux: std::array::from_fn(|i| if i == 0 { Noyau::hote(decalages[0]) } else { Noyau::invite(decalages[i]) }),
            relies: [true, false, false, false],
            vols: Vec::new(),
            dernier: [[0; 4]; 4],
            graine,
            perte: 3,
            trajet: (60, 10),
            file: [0; 4],
            debit: 0.0,
            libre: 0.0,
            vont: [[0.0; 3]; 4],
            ou: [[0.0, 0.0, 3.0], [12.0, 0.0, 3.0], [0.0, 12.0, 3.0], [12.0, 12.0, 3.0]],
            drapeaux: [VIVANT; 4],
            pause: [false; 4],
            fige: None,
            foules: [90; 4],
            santes: BTreeMap::new(),
            prises: BTreeSet::new(),
            flanent: false,
            vieux: [false; 4],
            pas: 125,
            octets: [[0; 4]; 4],
            octets_foule: [[0; 4]; 4],
            recus: std::array::from_fn(|_| Vec::new()),
            nommes: Default::default(),
            redits: BTreeMap::new(),
            dites: BTreeMap::new(),
            silence: [0; 2],
        };
        (1..joueurs).for_each(|i| v.relier(i));
        v
    }
    fn ici(&self, i: usize) -> u64 {
        self.t + self.decalages[i]
    }
    fn commun(&self) -> f64 {
        self.t as f64 + 1000.0
    }
    fn alea(&mut self, n: u64) -> u64 {
        self.graine = self.graine.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.graine >> 33) % n
    }
    fn relier(&mut self, i: usize) {
        self.relies[i] = true;
        (self.dernier[0][i], self.dernier[i][0]) = (0, 0);
        let l = self.ici(0);
        self.noyaux[0].arrivee(i as u32, l);
    }
    fn couper(&mut self, i: usize) {
        self.relies[i] = false;
        self.vols.retain(|v| v.de != i && v.vers != i);
        let (l, li) = (self.ici(0), self.ici(i));
        self.noyaux[0].depart(i as u32, l);
        self.noyaux[i].depart(0, li);
    }
    fn maitre(&self, chez: usize, place: usize) -> u32 {
        u32::from(self.noyaux[chez].maitres()) >> (4 * place) & 15
    }
    fn vue(&self, i: usize) -> Vec<HnhMonde> {
        self.noyaux[i].lire_monde(self.ici(i))
    }
    fn jouer(&mut self) {
        let c = self.commun();
        for i in (0..4).filter(|i| self.relies[*i] && !self.pause[*i] && self.fige != Some(*i)) {
            let l = self.ici(i);
            if self.t.is_multiple_of(33) {
                let e = HnhEtat { drapeaux: self.drapeaux[i], pos: self.ou[i].map(|x| x as f32), vitesse: self.vont[i], modele: 7, sante: 1000, ..HnhEtat::default() };
                self.noyaux[i].poser_etat(&e, l).unwrap();
            }
            // Le jeu decrit sa foule si quelqu'un en depend, d'apres ce que la bibliotheque lui dit.
            if self.t.is_multiple_of(self.pas) && (0..4).any(|p| p != i && self.maitre(i, p) == i as u32) {
                let sort = |mut e: HnhMonde| {
                    if self.flanent { e = flaner(e, self.ou[i], c); }
                    e.sante = self.santes.get(&e.numero).copied().unwrap_or(e.sante);
                    if e.sante == 0 { (e.drapeaux, e.vitesse, e.pos) = (W_MORT, [0.0; 3], [50.0, 50.0, 1.0]); }
                    (e, l)
                };
                let liste: Vec<_> = foule(i, self.ou[i], c, self.foules[i]).into_iter().filter(|e| !self.prises.contains(&e.numero)).map(sort).collect();
                self.noyaux[i].poser_monde(&liste).unwrap();
            }
        }
    }
    fn poster(&mut self, de: usize, mut e: Envoi) {
        let vers = e.vers as usize;
        if self.vieux[de] || self.vieux[vers] {
            vieillir(&mut e.octets);
        }
        self.octets[de][vers] += e.octets.len() as u64;
        for (sorte, reste) in elements(&e.octets) {
            if NEUFS.contains(&sorte) {
                self.octets_foule[de][vers] += TAILLES.iter().find(|t| t.0 == sorte).unwrap().1 as u64;
            }
            match sorte {
                2 | 3 if (de, vers) == (0, 1) => *self.redits.entry((sorte, if sorte == 2 { reste[0] & 3 } else { reste[9] })).or_default() += 1,
                19 => _ = self.nommes[de][vers].insert((reste[0] & 3, u16::from_le_bytes([reste[1], reste[2]]))),
                20 if reste[1..3] == [0, 0] => self.nommes[de][vers].retain(|n| n.0 != reste[0] & 3),
                20 => _ = self.nommes[de][vers].remove(&(reste[0] & 3, u16::from_le_bytes([reste[1], reste[2]]))),
                _ => {}
            }
            if (de, vers) == (0, 1) && (8..=10).contains(&sorte) {
                let numero = u16::from_le_bytes([reste[0], reste[1]]);
                let avant = self.dites.insert(numero, self.t);
                let s = &mut self.silence[usize::from((26..=60).contains(&numero))];
                *s = (*s).max(avant.map_or(0, |a| self.t - a));
            } else if (de, vers, sorte) == (0, 1, 20) {
                self.dites.remove(&u16::from_le_bytes([reste[1], reste[2]]));
            }
        }
        if !self.relies[vers] {
            return;
        }
        let mut depart = self.t;
        if de == 0 && self.debit > 0.0 {
            // Soixante octets d'enveloppe par message : le chiffrement, l'adresse, le relais.
            self.libre = self.libre.max(self.t as f64) + (e.octets.len() as f64 + 60.0) / self.debit;
            depart = self.libre as u64;
        }
        let mut arrive = depart + self.trajet.0 + self.alea(self.trajet.1.max(1)) + self.file[de];
        if e.canal == Canal::Sur {
            while self.alea(100) < self.perte {
                arrive += 200;
            }
            arrive = arrive.max(self.dernier[de][vers]);
            self.dernier[de][vers] = arrive;
        } else if self.alea(100) < self.perte {
            return;
        }
        self.vols.push(Vol { arrive, de, vers, canal: e.canal, octets: e.octets });
    }
    fn avancer(&mut self, ms: u64) {
        self.avancer_avec(ms, |_| {});
    }
    fn avancer_avec(&mut self, ms: u64, mut chaque: impl FnMut(&mut Self)) {
        for _ in 0..ms {
            self.t += 1;
            let t = self.t;
            let fige = self.fige;
            let (mut la, reste): (Vec<Vol>, Vec<Vol>) = std::mem::take(&mut self.vols).into_iter().partition(|v| v.arrive <= t && fige != Some(v.vers));
            self.vols = reste;
            la.sort_by_key(|v| v.arrive);
            for v in la {
                let l = self.ici(v.vers);
                self.noyaux[v.vers].recevoir(v.de as u32, v.canal, &v.octets, l).unwrap();
            }
            chaque(self);
            self.jouer();
            if t.is_multiple_of(5) {
                for i in (0..4).filter(|i| self.relies[*i] && fige != Some(*i)).collect::<Vec<_>>() {
                    let l = self.ici(i);
                    for e in self.noyaux[i].a_envoyer(l) {
                        self.poster(i, e);
                    }
                }
            }
            for i in 0..4 {
                while let Some(e) = self.noyaux[i].evenement() {
                    assert!(e.sorte != EV_MESSAGE || e.numero >> 16 != FAMILLE_CAPACITE, "le jeu ne voit jamais ce que les versions se disent");
                    self.recus[i].push(e);
                }
            }
        }
    }
    fn compter(&mut self, ms: u64) -> ([[f64; 4]; 4], [[f64; 4]; 4]) {
        (self.octets, self.octets_foule) = ([[0; 4]; 4], [[0; 4]; 4]);
        self.silence = [0; 2];
        self.avancer(ms);
        let par_s = |o: [[u64; 4]; 4]| o.map(|l| l.map(|x| x as f64 * 1000.0 / ms as f64));
        (par_s(self.octets), par_s(self.octets_foule))
    }
}

/// La foule d'un maitre a cet instant : 25 voitures qui roulent avec leur conducteur, 10 garees, puis des passants. Tout se deduit de
/// l'heure et du numero : l'essai sait toujours ou chacun est vraiment.
fn entite(maitre: usize, centre: [f64; 3], n: usize, commun: f64) -> HnhMonde {
    let s = commun / 1000.0;
    let g = |a: f64| (n as f64 * a).sin();
    let base = HnhMonde { numero: 1 + n as u16, modele: 0xABC0 + n as u64, habit: 5 + n as u32, sante: 1000, cible: SANS_CIBLE, maitre: maitre as u8, ..HnhMonde::default() };
    let tourne = |cx: f64, cy: f64, r: f64, v: f64| {
        let a = s * v / r + n as f64;
        let pos = [(centre[0] + cx + r * a.cos()) as f32, (centre[1] + cy + r * a.sin()) as f32, 1.0];
        (pos, [(-v * a.sin()) as f32, (v * a.cos()) as f32, 0.0], ((a + TAU / 4.0) * 360.0 / TAU).rem_euclid(360.0) as f32)
    };
    match n {
        0..25 => {
            let (pos, vitesse, cap) = tourne(g(1.7) * 30.0, g(2.3) * 30.0, 40.0 + n as f64 * 3.0, 6.0 + (n % 5) as f64 * 3.0);
            HnhMonde { genre: G_VEHICULE, pos, vitesse, cap, drapeaux: 1 << 12, ..base }
        }
        25..35 => HnhMonde { genre: G_VEHICULE, pos: [(centre[0] + g(3.1) * 90.0) as f32, (centre[1] + g(5.3) * 90.0) as f32, 1.0], cap: 45.0, drapeaux: 1 << 16, ..base },
        35..60 => HnhMonde { genre: G_PIETON, dans: (n - 34) as u16, siege: -1, arme: 0, ..base },
        _ => {
            let (pos, vitesse, cap) = tourne(g(1.3) * 70.0, g(4.7) * 70.0, 6.0 + (n % 7) as f64, 1.4);
            HnhMonde { genre: if n % 10 == 9 { G_ANIMAL } else { G_PIETON }, pos, vitesse, cap, drapeaux: 1 << 1, ..base }
        }
    }
}

/// La meme voiture dans une vraie rue : une sur deux s'arrete et repart, les autres changent sans cesse d'allure et de virage. Jamais plus de
/// quatre metres par seconde gagnes ou perdus en une seconde, et l'essai sait toujours ou elle est.
fn flaner(e: HnhMonde, centre: [f64; 3], commun: f64) -> HnhMonde {
    let (s, n) = (commun / 1000.0, f64::from(e.numero));
    if e.numero > 25 {
        return e;
    }
    let ([x, y], [vx, vy]) = if e.numero.is_multiple_of(2) {
        let (w1, w2) = (0.16 + 0.01 * (n % 5.0), 0.6 + 0.02 * (n % 7.0));
        let (a, b) = (s * w1 + n, s * w2 + 2.0 * n);
        ([45.0 * a.cos() + 4.0 * b.cos(), 45.0 * a.sin() + 4.0 * b.sin()], [-45.0 * w1 * a.sin() - 4.0 * w2 * b.sin(), 45.0 * w1 * a.cos() + 4.0 * w2 * b.cos()])
    } else {
        // Un carre : neuf secondes pour un cote, neuf secondes au feu.
        const W: f64 = 0.35;
        const V: f64 = 10.0;
        let tours = s * W / TAU + n * 0.37;
        let (cote, phase) = (tours.floor() as i64 % 4, tours.fract() * TAU);
        let (d, v) = if phase < TAU / 2.0 { (V / W * (1.0 - phase.cos()), V * phase.sin()) } else { (2.0 * V / W, 0.0) };
        let (l, u) = (2.0 * V / W, [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]][cote as usize]);
        let coin = [[0.0, 0.0], [l, 0.0], [l, l], [0.0, l]][cote as usize];
        ([coin[0] + u[0] * d - l / 2.0, coin[1] + u[1] * d - l / 2.0], [u[0] * v, u[1] * v])
    };
    let cap = if vx.hypot(vy) > 0.1 { (vy.atan2(vx) * 360.0 / TAU).rem_euclid(360.0) as f32 } else { e.cap };
    HnhMonde { pos: [(centre[0] + x) as f32, (centre[1] + y) as f32, 1.0], vitesse: [vx as f32, vy as f32, 0.0], cap, ..e }
}

fn foule(maitre: usize, centre: [f64; 3], commun: f64, nombre: usize) -> Vec<HnhMonde> {
    (0..nombre).map(|n| entite(maitre, centre, n, commun)).collect()
}

fn ecart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// Ce qu'un joueur voit de la foule de son maitre, compare a ce qu'elle est vraiment.
#[derive(Default)]
struct Regard {
    ecarts_voitures: Vec<f32>,
    ecarts_passants: Vec<f32>,
    lus: Vec<usize>,
    retards: Vec<f64>,
    /// Combien de fois une entite deja montree a manque a une lecture puis est revenue dans la seconde.
    clignote: usize,
    vues: BTreeMap<u16, u64>,
    absentes: BTreeMap<u16, u64>,
}

impl Regard {
    fn lire(&mut self, v: &Ville, i: usize, maitre: usize) {
        let vue = v.vue(i);
        let mut autos = BTreeSet::new();
        let ici: BTreeSet<u16> = vue.iter().map(|e| e.numero).collect();
        assert_eq!(ici.len(), vue.len(), "chacun une fois");
        for e in &vue {
            let vrai = entite(maitre, v.ou[maitre], e.numero as usize - 1, f64::from(e.temps_ms));
            assert_eq!((e.genre, e.modele, e.arme, e.habit, e.dans, e.siege, e.maitre), (vrai.genre, vrai.modele, vrai.arme, vrai.habit, vrai.dans, vrai.siege, maitre as u8));
            assert_eq!((e.sante, e.cible), (vrai.sante, vrai.cible));
            if e.genre == G_VEHICULE {
                autos.insert(e.numero);
                self.ecarts_voitures.push(ecart(e.pos, vrai.pos));
            } else if e.dans != 0 {
                assert!(autos.contains(&e.dans), "la voiture vient avant celui qui y est assis");
                let auto = vue.iter().find(|a| a.numero == e.dans).unwrap();
                assert_eq!(auto.pos, e.pos);
            } else {
                self.ecarts_passants.push(ecart(e.pos, vrai.pos));
            }
            self.retards.push(v.commun() - f64::from(e.temps_ms));
            if self.absentes.remove(&e.numero).is_some_and(|t| v.t - t < 1000) {
                self.clignote += 1;
            }
            self.vues.insert(e.numero, v.t);
        }
        for n in self.vues.keys().filter(|n| !ici.contains(n)) {
            self.absentes.entry(*n).or_insert(v.t);
        }
        self.lus.push(vue.len());
    }
    fn part(v: &[f32], p: f64) -> f32 {
        let mut v = v.to_vec();
        v.sort_by(f32::total_cmp);
        v.get(((v.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0.0)
    }
}

/// Le but : 90 entites, 60 ms de trajet, 3 % de pertes, quatre joueurs au meme endroit. Les trois invites voient la foule de l'hote.
#[test]
fn foule_de_90_vue_par_trois_invites() {
    let mut pires = [0.0_f32; 2];
    for graine in 1..=6 {
        let mut v = Ville::nouvelle(graine, 4);
        v.avancer(8000);
        assert!((0..4).all(|i| v.noyaux[i].maitres() == 0x0000), "l'hote est le maitre de tous : {:04x}", v.noyaux[1].maitres());
        let mut r: [Regard; 4] = std::array::from_fn(|_| Regard::default());
        v.avancer_avec(20_000, |v| {
            if v.t.is_multiple_of(16) {
                (1..4).for_each(|i| r[i].lire(v, i, 0));
            }
        });
        assert!(v.vue(0).is_empty(), "l'hote vit dans sa propre foule");
        for (i, r) in r.iter().enumerate().skip(1) {
            let (auto, passant) = (Regard::part(&r.ecarts_voitures, 0.99), Regard::part(&r.ecarts_passants, 0.99));
            let retard = r.retards.iter().sum::<f64>() / r.retards.len() as f64;
            if graine == 1 {
                println!(
                    "invite {i} : {} a {} entites, ecart 99 % des voitures {auto:.2} m (pire {:.2}), des passants {passant:.2} m (pire {:.2}), retard moyen {retard:.0} ms, clignote {}",
                    r.lus.iter().min().unwrap(), r.lus.iter().max().unwrap(), Regard::part(&r.ecarts_voitures, 1.0), Regard::part(&r.ecarts_passants, 1.0), r.clignote
                );
            }
            pires = [pires[0].max(auto), pires[1].max(passant)];
            assert!(*r.lus.iter().min().unwrap() == 90 && *r.lus.iter().max().unwrap() == 90, "les 90, sans arret : {:?}", (r.lus.iter().min(), r.lus.iter().max()));
            assert!(retard < 250.0 && r.clignote == 0, "{retard} {}", r.clignote);
        }
    }
    println!("six graines : 99 % des voitures a moins de {:.2} m, des passants a moins de {:.2} m", pires[0], pires[1]);
    assert!(pires[0] < 1.0 && pires[1] < 0.3, "{pires:?}");
}

/// Un message perdu, deux de suite : une voiture de la rue continue, freine ou tourne, mais d'une image a l'autre elle ne saute jamais.
/// Montree comme le fait le menu : la derniere pose lue, avancee de son age a sa vitesse.
#[test]
fn une_voiture_de_la_rue_ne_saute_pas() {
    for (trajet, perte, saut_max, pire_max) in [((30, 10), 1, 0.2, 1.5), ((60, 20), 2, 0.3, 2.0), ((100, 30), 3, 0.4, 3.0)] {
        let (mut sauts, mut ecarts, mut gel) = (Vec::new(), Vec::new(), 0);
        for graine in 1..=4 {
            let mut v = Ville::nouvelle(70 + graine, 4);
            (v.trajet, v.perte, v.flanent) = (trajet, perte, true);
            v.avancer(8000);
            let mut avant: BTreeMap<(usize, u16), ([f32; 3], [f32; 3], u64)> = BTreeMap::new();
            v.avancer_avec(60_000, |v| {
                if !v.t.is_multiple_of(16) {
                    return;
                }
                for i in 1..4 {
                    for e in v.vue(i).iter().filter(|e| e.genre == G_VEHICULE && e.numero <= 25) {
                        let vrai = flaner(entite(0, v.ou[0], e.numero as usize - 1, v.commun()), v.ou[0], v.commun());
                        let age = (v.commun() - f64::from(e.temps_ms)).clamp(0.0, 600.0) as f32 / 1000.0;
                        let vu: [f32; 3] = std::array::from_fn(|k| e.pos[k] + e.vitesse[k] * age);
                        ecarts.push(ecart(vu, vrai.pos));
                        let arrete = if let Some((la, la_vrai, depuis)) = avant.get(&(i, e.numero)) {
                            let (fait, a_faire): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| vu[k] - la[k]), std::array::from_fn(|k| vrai.pos[k] - la_vrai[k]));
                            sauts.push(ecart(fait, a_faire));
                            let fige = ecart(fait, [0.0; 3]) < 0.15 * ecart(a_faire, [0.0; 3]) && vrai.vitesse[0].hypot(vrai.vitesse[1]) > 3.0;
                            if fige { *depuis } else { v.t }
                        } else { v.t };
                        gel = gel.max(v.t - arrete);
                        avant.insert((i, e.numero), (vu, vrai.pos, arrete));
                    }
                }
            });
        }
        let part = |l: &[f32]| [0.95, 0.99, 0.999, 1.0].map(|p| Regard::part(l, p));
        let (s, e) = (part(&sauts), part(&ecarts));
        println!("voitures de la rue, trajet {trajet:?} ms, {perte} % de pertes : ecart 95 % {:.2} m, 99 % {:.2}, 999 pour mille {:.2}, pire {:.2} ; saut entre deux images 99 % {:.2} m, 999 pour mille {:.2}, pire {:.2} ; arretee a tort {gel} ms",
            e[0], e[1], e[2], e[3], s[1], s[2], s[3]);
        assert!(s[3] < saut_max && e[3] < pire_max, "{s:?} {e:?}");
    }
}

/// Une nouvelle partie du reseau pour cette place : le transport donne un noyau neuf a chaque nouvelle liaison.
fn revenir(v: &mut Ville, i: usize) {
    v.noyaux[i] = Noyau::invite(v.ici(i));
    v.relier(i);
}

#[test]
fn on_entre_a_150_m_on_sort_a_220_et_jamais_deux_fois_en_trois_secondes() {
    let mut v = Ville::nouvelle(3, 2);
    v.foules = [5; 4];
    v.avancer(4000);
    let aller = |v: &mut Ville, x: f64, ms: u64| {
        v.ou[1][0] = x;
        v.avancer(ms);
        assert_eq!(v.maitre(0, 1), v.maitre(1, 1), "l'invite sait ce que l'hote a decide");
        v.maitre(1, 1)
    };
    assert_eq!(v.noyaux[1].maitres(), 0xFF00, "les places vides n'ont pas de maitre");
    assert_eq!([149.0, 200.0, 219.0].map(|x| aller(&mut v, x, 4000)), [0; 3], "dedans jusqu'a 220 m");
    assert_eq!([225.0, 200.0, 151.0].map(|x| aller(&mut v, x, 4000)), [1; 3], "dehors jusqu'a 150 m");
    assert_eq!(aller(&mut v, 148.0, 1000), 0);
    // Il passe et repasse la limite deux fois par seconde.
    let (mut changements, mut avant) = (Vec::new(), 0);
    v.avancer_avec(30_000, |v| {
        v.ou[1][0] = if v.t / 250 % 2 == 0 { 100.0 } else { 230.0 };
        if v.maitre(0, 1) != avant {
            avant = v.maitre(0, 1);
            changements.push(v.t);
        }
    });
    assert!(changements.len() >= 2 && changements.windows(2).all(|c| c[1] - c[0] >= 3000), "{changements:?}");
}

/// La plus petite place d'abord, et jamais le maitre d'un maitre : a 140 m l'un de l'autre, le troisieme garde sa foule.
#[test]
fn un_maitre_est_toujours_son_propre_maitre() {
    let mut v = Ville::nouvelle(4, 4);
    v.foules = [5; 4];
    v.ou = [0.0, 140.0, 280.0, 420.0].map(|x| [x, 0.0, 3.0]);
    v.avancer(5000);
    assert_eq!((0..4).map(|p| v.maitre(3, p)).collect::<Vec<_>>(), [0, 0, 2, 2]);
    // Le deuxieme rejoint l'hote : le troisieme, qui en dependait, retrouve sa foule tout de suite.
    v.ou[2][0] = 100.0;
    v.avancer(1000);
    assert_eq!((0..4).map(|p| v.maitre(3, p)).collect::<Vec<_>>(), [0, 0, 0, 3]);
}

/// L'hote est loin : le premier invite porte la foule des deux autres, l'hote ne fait que la relayer.
#[test]
fn un_invite_maitre_passe_par_l_hote() {
    for graine in 1..=4 {
        let mut v = Ville::nouvelle(graine, 4);
        v.ou[0] = [5000.0, 0.0, 3.0];
        v.avancer(8000);
        assert_eq!((0..4).map(|p| v.maitre(2, p)).collect::<Vec<_>>(), [0, 1, 1, 1]);
        let mut r = [Regard::default(), Regard::default()];
        let commence = v.octets_foule[1][0];
        v.avancer_avec(15_000, |v| {
            if v.t.is_multiple_of(16) {
                (0..2).for_each(|i| r[i].lire(v, i + 2, 1));
            }
        });
        assert!(v.vue(0).is_empty() && v.vue(1).is_empty(), "l'hote et le maitre vivent dans leur propre foule");
        let montant = (v.octets_foule[1][0] - commence) as f64 / 15.0;
        for (i, r) in r.iter().enumerate() {
            let (auto, passant, retard) = (Regard::part(&r.ecarts_voitures, 0.99), Regard::part(&r.ecarts_passants, 0.99), r.retards.iter().sum::<f64>() / r.retards.len() as f64);
            if graine == 1 {
                println!("invite {} : {} a {} entites, voitures {auto:.2} m, passants {passant:.2} m, retard {retard:.0} ms, le maitre envoie {montant:.0} o/s", i + 2, r.lus.iter().min().unwrap(), r.lus.iter().max().unwrap());
            }
            assert!(auto < 1.0 && passant < 0.3 && retard < 700.0 && *r.lus.iter().min().unwrap() >= 40, "{auto} {passant} {retard} {:?}", r.lus.iter().min());
        }
        assert!(montant < 5250.0, "{montant}");
        // Un coup sur sa foule passe par l'hote, qui ne le voit pas.
        v.recus = std::array::from_fn(|_| Vec::new());
        assert_eq!(v.noyaux[2].poser_evenement(&message(FAMILLE_COUP, 2, 1, 60, 250.0)), Ok(()));
        assert_eq!(v.noyaux[0].poser_evenement(&message(FAMILLE_COUP, 2, 1, 60, 250.0)), Err(Refus::RESERVE), "l'hote a sa propre foule");
        v.avancer(1500);
        assert_eq!([0, 1, 3].map(|i| v.recus[i].iter().filter(|e| e.sorte == EV_MESSAGE).count()), [0, 1, 0]);
        assert_eq!(v.recus[1].iter().find(|e| e.sorte == EV_MESSAGE).map(|e| (e.de, e.a, e.force)), Some((2, 60, 250.0)));
    }
}

/// Le maitre part, entre en mission, ou son jeu ne dit plus rien : chacun retrouve sa foule. Une courte coupure ne change rien.
#[test]
fn le_maitre_perdu_se_quitte_tout_de_suite() {
    let depart = |graine| {
        let mut v = Ville::nouvelle(graine, 4);
        v.ou[0] = [5000.0, 0.0, 3.0];
        v.avancer(6000);
        assert_eq!((v.maitre(2, 2), v.maitre(3, 3)), (1, 1));
        assert!(v.vue(2).len() > 40);
        v
    };
    let mut v = depart(1);
    v.couper(1);
    v.avancer(400);
    assert_eq!((v.maitre(2, 1), v.maitre(2, 2), v.maitre(3, 3)), (15, 2, 2), "parti : le suivant devient le maitre");
    assert!(v.vue(2).is_empty());
    let mut v = depart(2);
    v.drapeaux[1] |= EN_MISSION;
    v.avancer(500);
    assert_eq!((v.maitre(2, 1), v.maitre(2, 2), v.maitre(3, 3)), (1, 2, 2), "en mission : son monde est a lui");
    v.drapeaux[1] = VIVANT;
    v.drapeaux[2] |= EN_MISSION;
    v.avancer(4000);
    assert_eq!((v.maitre(2, 1), v.maitre(2, 2), v.maitre(3, 3)), (1, 2, 1));
    let mut v = depart(3);
    v.pause[1] = true;
    v.avancer(1200);
    assert_eq!((v.maitre(2, 2), v.maitre(3, 3)), (1, 1), "une courte coupure garde le maitre");
    let figes = v.vue(2);
    assert!(figes.len() > 40 && figes.iter().filter(|e| e.dans == 0).all(|e| e.vitesse == [0.0; 3]), "sans nouvelle : fige");
    v.avancer(1500);
    assert_eq!((v.maitre(2, 2), v.maitre(3, 3)), (2, 2), "deux secondes : chacun reprend sa foule");
    assert!(v.vue(2).is_empty() && v.vue(3).len() > 40, "le troisieme regarde maintenant celle du deuxieme");
}

#[test]
fn arriver_partir_et_revenir_pendant_la_foule() {
    let mut v = Ville::nouvelle(5, 3);
    v.avancer(6000);
    v.relier(3);
    let debut = v.t;
    let mut pleine = None;
    v.avancer_avec(4000, |v| {
        if pleine.is_none() && v.vue(3).len() >= 40 {
            pleine = Some(v.t - debut);
        }
    });
    println!("arrive en pleine foule : 40 entites montrees apres {pleine:?} ms");
    assert!(pleine.is_some_and(|t| t < 2500));
    v.couper(3);
    v.avancer(2000);
    assert!((1..3).all(|i| v.vue(i).len() >= 44) && v.vue(3).is_empty());
    revenir(&mut v, 3);
    v.avancer(3000);
    assert!(v.vue(3).len() >= 44);
    // La foule se vide d'un coup : ce qui n'existe plus ne reste chez personne.
    v.foules[0] = 7;
    v.avancer(1500);
    assert!((1..4).all(|i| v.vue(i).iter().map(|e| e.numero).eq(1..=7)));
    v.foules[0] = 0;
    v.avancer(1500);
    assert!((1..4).all(|i| v.vue(i).is_empty()));
}

/// La premiere liste compte le plus : 64 entites nommees et montrees moins d'une seconde apres la liaison, a 130 ms d'aller et retour.
#[test]
fn la_foule_neuve_arrive_en_moins_d_une_seconde() {
    let mut pire = 0;
    for graine in 1..=8 {
        let mut v = Ville::nouvelle(graine, 3);
        v.avancer(6000);
        v.relier(3);
        let (debut, mut pleine) = (v.t, None);
        v.avancer_avec(3000, |v| {
            if pleine.is_none() && v.vue(3).len() >= 64 {
                pleine = Some(v.t - debut);
            }
        });
        pire = pire.max(pleine.unwrap_or(9999));
    }
    println!("foule neuve : 64 entites montrees apres {pire} ms au pire");
    assert!(pire < 1000, "{pire}");
}

/// Un PC s'arrete deux secondes et demie, ou un joueur ouvre le menu pause : a son retour la rue commune est la tout de suite, et elle y reste.
/// Avant, l'hote le detachait, et il voyait sa rue changer deux fois en cinq secondes.
#[test]
fn un_accroc_ne_change_la_rue_de_personne() {
    for (qui, tout_le_pc, duree) in [(1, true, 2500), (0, true, 2500), (1, false, 8000), (0, false, 2500)] {
        let mut v = Ville::nouvelle(41, 3);
        v.avancer(8000);
        if tout_le_pc { v.fige = Some(qui) } else { v.pause[qui] = true }
        v.avancer(duree);
        (v.fige, v.pause) = (None, [false; 4]);
        let (retour, mut manque) = (v.t, 0);
        v.avancer_avec(8000, |v| {
            if v.t.is_multiple_of(10) && (1..3).any(|i| v.vue(i).iter().filter(|e| f64::from(e.temps_ms) > v.commun() - 1000.0).count() < 85) {
                manque = v.t - retour;
            }
        });
        println!("arret de {qui} pendant {duree} ms (tout le PC : {tout_le_pc}) : rue commune complete et stable {manque} ms apres son retour");
        assert!(manque < 2000, "{qui} {tout_le_pc} : {manque}");
    }
}

/// Des amis disperses autour du maitre, en ville : il decrit 160 entites, chacun en voit 96. Une 1.16.0 garde ses anciennes bornes, et son hote
/// n'en recoit jamais plus de 96 : au-dela, il compterait des fautes et finirait par fermer.
#[test]
fn bornes_neuves_et_bornes_d_avant() {
    for (vieux, loin) in [([false; 4], false), ([false; 4], true), ([false, true, false, false], false), ([true, false, false, false], true)] {
        let mut v = Ville::nouvelle(31, 4);
        (v.vieux, v.foules) = (vieux, [160; 4]);
        v.ou = [[0.0, 0.0, 3.0], [70.0, 0.0, 3.0], [-70.0, 0.0, 3.0], [0.0, 70.0, 3.0]];
        if loin { v.ou[0] = [5000.0, 0.0, 3.0]; }
        let maitre = usize::from(loin);
        let mut connues = [BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new()];
        let (mut lues, mut nommees) = ([0; 4], 0);
        v.avancer(8000);
        v.avancer_avec(20_000, |v| {
            if v.t.is_multiple_of(100) {
                for i in 0..4 {
                    let vue: BTreeSet<u16> = v.vue(i).iter().map(|e| e.numero).collect();
                    lues[i] = lues[i].max(vue.len());
                    connues[i].extend(vue);
                }
                // Ce que le maitre a dit a sa ligne et n'a pas repris : ses noms sont comptes la ou ils passent.
                nommees = nommees.max(v.nommes[maitre][usize::from(maitre == 0)].len());
            }
        });
        println!("vieux {vieux:?}, hote loin {loin} : lues {lues:?}, nommees par le maitre {nommees}");
        for i in (maitre + 1)..4 {
            let (au_plus, au_moins) = if vieux[i] { (48, 40) } else { (96, 80) };
            // L'hote d'avant relaie ce qu'il a recu : au plus 96 entites pour tout le monde.
            let au_moins = if vieux[0] { 40 } else { au_moins };
            assert!((au_moins..=au_plus).contains(&lues[i]), "{vieux:?} place {i} : {lues:?}");
        }
        assert!(nommees <= if loin && !vieux[0] { 160 } else { 96 }, "{vieux:?} : {nommees} noms");
        assert!(!loin || vieux[0] || nommees > 100, "deux amis disperses en demandent plus de 96 : {nommees}");
    }
}

/// L'hote a plante et revient : horloge, numeros et maitres repartent de zero. Les invites restes en jeu ne refusent rien et ne gardent rien.
#[test]
fn un_hote_revenu_repart_de_zero() {
    for graine in 1..=5 {
        let mut v = Ville::nouvelle(graine, 4);
        v.avancer(20_000);
        assert!((1..4).all(|i| v.vue(i).len() >= 44));
        (1..4).for_each(|i| v.couper(i));
        v.avancer(60_000 * graine);
        assert!((1..4).all(|i| v.vue(i).is_empty() && v.noyaux[i].maitres() == MAITRES_INCONNUS));
        // Le PC a redemarre : son horloge est plus petite qu'avant, et ses numeros designent d'autres passants.
        v.decalages[0] = 3;
        v.t -= 50_000;
        v.noyaux[0] = Noyau::hote(v.ici(0));
        v.foules[0] = 50;
        (1..4).for_each(|i| revenir(&mut v, i));
        v.recus = std::array::from_fn(|_| Vec::new());
        let mut r: [Regard; 3] = std::array::from_fn(|_| Regard::default());
        let (debut, mut pleine) = (v.t, [None; 3]);
        v.avancer_avec(8000, |v| {
            for i in 0..3 {
                // `lire` verifie que chaque numero est bien celui de la foule d'aujourd'hui.
                r[i].lire(v, i + 1, 0);
                if pleine[i].is_none() && v.vue(i + 1).len() >= 35 {
                    pleine[i] = Some(v.t - debut);
                }
            }
        });
        assert!(pleine.iter().all(|p| p.is_some_and(|t| t < 3000)), "{pleine:?}");
        assert!((1..4).all(|i| v.vue(i).iter().all(|e| e.numero <= 50)), "aucun passant d'avant");
        assert!((1..4).all(|i| v.recus[i].iter().any(|e| e.sorte == EV_ARRIVEE && e.de == i as u32)), "le jeu apprend qu'il est de retour");
    }
}

/// La ligne de l'hote prend du retard : la foule maigrit, puis se tait. Les joueurs, eux, passent toujours.
#[test]
fn la_foule_tient_dans_son_budget_a_chaque_frein() {
    for (file, frein, budget, au_moins) in [(0, 0, 14_000.0, 2500.0), (180, 1, 2500.0, 1250.0), (500, 2, 1000.0, 500.0), (1500, 3, 0.0, 0.0)] {
        let mut v = Ville::nouvelle(9, 4);
        v.perte = 0;
        v.avancer(8000);
        v.file[0] = file;
        v.avancer(8000);
        let etats = v.noyaux[1].lire_etat(0, v.ici(1)).is_some();
        let (tout, foule) = v.compter(20_000);
        let lus = v.vue(1).len();
        println!("file {file} ms, frein {} : foule {:.0} o/s par invite (au plus {budget}), {lus} entites, chacune dite toutes les {:?} ms au pire, en tout {:.0} o/s", v.noyaux[0].freins() >> 2 & 3, foule[0][1], v.silence, tout[0][1]);
        assert!(frein == 3 || v.silence[0] <= 1100 && v.silence[1] <= 2200, "qui bouge, au moins une fois par seconde ; qui est pose, toutes les deux secondes : {:?}", v.silence);
        assert_eq!(v.noyaux[0].freins(), frein * 0b0101_0100, "{:08b}", v.noyaux[0].freins());
        assert!(etats && (1..4).all(|i| foule[0][i] <= budget * 1.03 + 10.0), "{foule:?}");
        assert!(frein == 3 || (1..4).all(|i| foule[0][i] > au_moins) && lus >= 8, "{foule:?} {lus}");
        // La ligne redevient libre : la foule revient toute seule.
        v.file[0] = 0;
        v.avancer(45_000);
        assert!(v.noyaux[0].freins() == 0 && (1..4).all(|i| v.vue(i).len() == 90), "{:08b} {}", v.noyaux[0].freins(), v.vue(1).len());
    }
}

/// La ligne de l'hote prend 180 ms de retard, avec une rue pleine a montrer : c'est la rue qui maigrit. Les joueurs gardent leur rythme, et
/// les gestes arrivent tous.
#[test]
fn un_frein_prend_a_la_foule_pas_aux_joueurs() {
    let mut v = Ville::nouvelle(33, 4);
    v.perte = 0;
    // Tous marchent : un joueur pose se dit moins souvent, ce n'est pas ce qu'on mesure.
    let marcher = |v: &mut Ville| for i in 0..4 { v.ou[i][2] = 3.0 + (v.t as f64 / 400.0 + i as f64).sin() * 0.5; };
    v.avancer_avec(10_000, marcher);
    let par_s = |v: &mut Ville| {
        v.redits.clear();
        v.avancer_avec(10_000, marcher);
        [0, 2, 3].map(|p| v.redits.get(&(2, p)).copied().unwrap_or(0) as f64 / 10.0)
    };
    let libre = par_s(&mut v);
    v.file[0] = 180;
    v.avancer_avec(4000, marcher);
    assert_eq!(v.noyaux[0].freins(), 0b0101_0100);
    let freine = par_s(&mut v);
    println!("etats des joueurs par seconde vers un invite : {libre:?}, puis {freine:?} au premier frein");
    assert!((0..3).all(|k| freine[k] > libre[k] * 0.85), "{libre:?} {freine:?}");
    v.recus = std::array::from_fn(|_| Vec::new());
    v.file[0] = 500;
    v.avancer_avec(3000, |v| {
        marcher(v);
        if v.t.is_multiple_of(250) {
            let b = v.t / 250;
            v.noyaux[0].poser_evenement(&HnhEvenement { b, ..message(FAMILLE_GESTE, 1, TOUS, 0, 0.0) }).unwrap();
        }
    });
    v.avancer_avec(1500, marcher);
    assert_eq!(v.recus[1].iter().filter(|e| e.numero >> 16 == FAMILLE_GESTE).count(), 12, "aucun geste perdu ni retenu");
}

/// Un relais ne laisse passer a l'hote que tant d'octets par seconde ; quatre joueurs courent dans une rue pleine, que rien ne laisse deviner.
/// C'est la rue qui maigrit : les joueurs restent presque au present, et cent soixante entites ne leur coutent pas plus que quarante-huit.
#[test]
fn un_relais_etroit_ne_prend_qu_a_la_foule() {
    const VITE: f64 = 5.0;
    let mesurer = |ko: f64, foule: usize| {
        let mut v = Ville::nouvelle(41, 4);
        (v.perte, v.foules) = (1, [foule; 4]);
        let chemin = |i: usize, c: f64| {
            let a = c / 1000.0 * VITE / 8.0 + i as f64;
            ([20.0 * i as f64 + 8.0 * a.cos(), 8.0 * a.sin(), 3.0], [(-VITE * a.sin()) as f32, (VITE * a.cos()) as f32, 0.0])
        };
        // La foule suit l'hote dans son cercle sans le dire : la pire a deviner.
        let courir = |v: &mut Ville| {
            let c = v.commun();
            (v.ou, v.vont) = (std::array::from_fn(|i| chemin(i, c).0), std::array::from_fn(|i| chemin(i, c).1));
        };
        v.avancer_avec(10_000, courir);
        v.debit = ko;
        v.avancer_avec(60_000, courir);
        (v.octets, v.octets_foule) = ([[0; 4]; 4], [[0; 4]; 4]);
        let (mut derriere, mut rue, mut freins) = (Vec::new(), Vec::new(), [0; 4]);
        v.avancer_avec(60_000, |v| {
            courir(v);
            if v.t.is_multiple_of(16) {
                freins[(v.noyaux[0].freins() >> 2 & 3) as usize] += 1;
                for i in 1..4 {
                    for j in (0..4).filter(|j| *j != i) {
                        let e = v.noyaux[i].lire_etat(j as u32, v.ici(i)).unwrap();
                        derriere.push(ecart(e.pos, chemin(j, v.commun()).0.map(|x| x as f32)));
                    }
                    rue.push(v.vue(i).len() as f32);
                }
            }
        });
        let ko_s = |o: [[u64; 4]; 4]| o[0].iter().sum::<u64>() as f64 / 60_000.0;
        let ecarts = [0.5, 0.95, 1.0].map(|p| Regard::part(&derriere, p));
        println!("relais a {ko} ko/s, foule de {foule} : joueurs a {:.2} m de leur vraie place (95 % {:.2}, pire {:.2}), rue {:.0} entites (au moins {:.0}), l'hote envoie {:.1} ko/s dont foule {:.1}, freins {freins:?}",
            ecarts[0], ecarts[1], ecarts[2], Regard::part(&rue, 0.5), Regard::part(&rue, 0.0), ko_s(v.octets), ko_s(v.octets_foule));
        (ecarts, Regard::part(&rue, 0.5), freins[0] as f32 / freins.iter().sum::<i32>() as f32)
    };
    // Le relais ; la moitie du temps puis les 95 % : a quelle distance de leur vraie place ; la rue montree ; la part du temps sans frein.
    for (ko, ecarts, rue, libre) in [
        (0.0, [0.4, 0.5], 90.0, 1.0),
        (90.0, [0.4, 0.6], 90.0, 1.0),
        (60.0, [0.5, 0.7], 90.0, 0.9),
        (45.0, [0.6, 1.2], 20.0, 0.0),
        (30.0, [0.9, 2.5], 15.0, 0.0),
        (20.0, [1.0, 6.0], 0.0, 0.0),
    ] {
        let (petite, grande) = (mesurer(ko, 48), mesurer(ko, MONDE_MAX));
        assert!(grande.0[0] < ecarts[0] && grande.0[1] < ecarts[1] && grande.1 >= rue && grande.2 >= libre, "{ko} ko/s : {grande:?}");
        assert!(grande.0[0] < petite.0[0] + 0.1, "{ko} ko/s, une grande rue ne coute rien aux joueurs : {petite:?} {grande:?}");
    }
}

/// Dix voitures partagees garees : dites une ou deux fois par seconde, jamais vieilles ni bougees chez les autres, meme a 10 % de pertes.
#[test]
fn ce_qui_est_gare_se_dit_moins_et_ne_vieillit_pas() {
    let mut v = Ville::nouvelle(34, 3);
    (v.perte, v.foules) = (10, [0; 4]);
    let garer = |v: &mut Ville| {
        if v.t.is_multiple_of(33) {
            let l = v.ici(0);
            for numero in 1..=10 {
                let g = HnhVehicule { numero, modele: 9, pos: [5.0 * numero as f32, 20.0, 1.0], orientation: [0.0, 0.0, 0.0, 1.0], moteur: 1000, caisse: 1000, ..HnhVehicule::default() };
                v.noyaux[0].poser_vehicule(&g, l).unwrap();
            }
        }
    };
    v.avancer_avec(8000, garer);
    v.redits.clear();
    let mut pire = 0_i64;
    v.avancer_avec(20_000, |v| {
        garer(v);
        if v.t.is_multiple_of(50) {
            for i in 1..3 {
                let autos = v.noyaux[i].lire_vehicules(v.ici(i));
                assert_eq!(autos.len(), 10);
                for a in &autos {
                    assert_eq!((a.pos, a.vitesse), ([5.0 * a.numero as f32, 20.0, 1.0], [0.0; 3]));
                    pire = pire.max(v.commun() as i64 - i64::from(a.temps_ms));
                }
            }
        }
    });
    let par_s: Vec<f64> = (1..=10).map(|n| v.redits.get(&(3, n)).copied().unwrap_or(0) as f64 / 20.0).collect();
    println!("voiture garee : {:.1} fois par seconde, age lu {pire} ms au pire", par_s.iter().sum::<f64>() / 10.0);
    assert!(par_s.iter().all(|f| (1.0..=3.0).contains(f)) && pire < 400, "{par_s:?} {pire}");
}

/// Une aile froissee, un pneu creve : qui arrive apres le voit aussi, une fois. Reparee, il n'y a plus rien a redire.
#[test]
fn les_pieces_cassees_se_redisent_a_qui_arrive() {
    let mut v = Ville::nouvelle(35, 2);
    v.foules = [0; 4];
    let garer = |v: &mut Ville, caisse: u16| {
        if v.t.is_multiple_of(33) {
            let l = v.ici(0);
            let g = HnhVehicule { numero: 3, modele: 9, orientation: [0.0, 0.0, 0.0, 1.0], moteur: 1000, caisse, ..HnhVehicule::default() };
            v.noyaux[0].poser_vehicule(&g, l).unwrap();
        }
    };
    v.avancer_avec(4000, |v| garer(v, 600));
    // Comme le menu l'ecrit : un choc dit les trois santes et sa suite ; un pneu, une vitre ou une porte, son numero, son etat et un masque.
    let choc = |caisse: u64, suite: u64| caisse | 900 << 16 | 1000 << 32 | suite << 48;
    let casse = |genre, b| HnhEvenement { b, ..message(FAMILLE_DEGAT, genre, TOUS, 3, 1.0) };
    let mut dits: Vec<_> = (0..40).map(|k| casse(1, choc(999 - k, k))).collect();
    dits.extend([casse(3, 1 | 1 << 8 | 0b0110 << 16), casse(2, 1 << 8), casse(4, 1 | 1 << 8), casse(2, 2 << 8), casse(4, 1), casse(3, 1 | 1 << 8), casse(5, 32)]);
    for e in &dits {
        v.noyaux[0].poser_evenement(e).unwrap();
    }
    v.avancer_avec(1000, |v| garer(v, 600));
    v.recus[2].clear();
    v.relier(2);
    v.avancer_avec(3000, |v| garer(v, 600));
    let casses = |v: &Ville, i: usize| v.recus[i].iter().filter(|e| e.numero >> 16 == FAMILLE_DEGAT).map(|e| (e.numero & 0xFFFF, e.b)).collect::<Vec<_>>();
    // Le masque nommait aussi la vitre 2, que rien n'a redite.
    let etat = vec![(1, choc(960, 39)), (3, 1 | 1 << 8 | 0b0110 << 16), (2, 2 << 8), (4, 1), (3, 1 | 1 << 8), (5, 32)];
    assert_eq!(casses(&v, 2), etat, "de chaque piece, la derniere nouvelle");
    // Reparee : il ne reste que ses feux.
    v.noyaux[0].poser_evenement(&casse(1, choc(1000, 40) & !(0xFFFF << 16) | 1000 << 16)).unwrap();
    v.avancer_avec(1000, |v| garer(v, 600));
    v.relier(3);
    v.avancer_avec(3000, |v| garer(v, 600));
    assert_eq!(casses(&v, 3), [(5, 32)]);
}

/// Deux PC s'en prennent a la meme chose dans la meme seconde : tuer le meme passant, prendre la meme voiture de la rue, prendre le meme volant
/// et la deplacer. A 10 % de pertes et 200 ms d'aller et retour, les quatre PC finissent d'accord.
#[test]
fn deux_pc_la_meme_seconde_finissent_d_accord() {
    let (mut voleurs, mut conducteurs) = ([0; 4], [0; 4]);
    for graine in 1..=40 {
        let mut v = Ville::nouvelle(100 + graine, 4);
        (v.perte, v.trajet) = (10, (80, 40));
        let garee = |v: &mut Ville, i: usize, x: f32| {
            let l = v.ici(i);
            let g = HnhVehicule { numero: 4, modele: 9, pos: [x, 30.0, 1.0], orientation: [0.0, 0.0, 0.0, 1.0], moteur: 1000, caisse: 1000, ..HnhVehicule::default() };
            v.noyaux[i].poser_vehicule(&g, l).unwrap();
        };
        v.avancer_avec(7000, |v| if v.t.is_multiple_of(33) { garee(v, 0, 0.0) });
        v.recus = std::array::from_fn(|_| Vec::new());
        let quand = [v.t + v.alea(1000), v.t + v.alea(1000)];
        let (mort, volee, mut assis, mut traites) = (71_u16, 5_u16, None, 0);
        v.avancer_avec(6000, |v| {
            for i in 1..=2 {
                if v.t == quand[i - 1].max(1) {
                    v.noyaux[i].poser_evenement(&message(FAMILLE_COUP, 2, 0, u64::from(mort), 600.0)).unwrap();
                    v.noyaux[i].poser_evenement(&message(FAMILLE_COUP, 3, 0, u64::from(volee), 0.0)).unwrap();
                    v.noyaux[i].poser_evenement(&message(FAMILLE_PRISE, 1, TOUS, u64::from(volee), 0.0)).unwrap();
                    let b = Mot { siege: -1, joueur: i as u32, passagers: 3, reponse: false, accorde: false }.ecrire();
                    v.noyaux[i].poser_evenement(&HnhEvenement { sorte: EV_MONTER, numero: 4, a: 9, b, ..HnhEvenement::default() }).unwrap();
                }
                // Chacun croit la conduire et la pousse de son cote, sans jamais s'arreter.
                if v.t.is_multiple_of(33) { garee(v, i, 100.0 * i as f32) }
            }
            // Le jeu de l'hote decide : la sante, la voiture qui quitte la rue, et un seul conducteur, le premier arrive.
            for e in v.recus[0].split_off(traites) {
                if e.sorte == EV_MESSAGE && e.numero >> 16 == FAMILLE_COUP {
                    let reste = v.santes.get(&(e.a as u16)).copied().unwrap_or(1000);
                    if e.numero & 0xFFFF == 3 { _ = v.prises.insert(e.a as u16) } else { _ = v.santes.insert(e.a as u16, reste.saturating_sub(e.force as u16)) }
                } else if e.sorte == EV_MONTER {
                    let accorde = assis.is_none();
                    assis = assis.or(Some(e.de));
                    let b = Mot { siege: -1, joueur: e.de, passagers: 3, reponse: true, accorde }.ecrire();
                    v.noyaux[0].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: if accorde { TOUS } else { e.de }, numero: 4, a: 9, b, ..HnhEvenement::default() }).unwrap();
                }
                v.recus[0].push(e);
            }
            traites = v.recus[0].len();
        });
        // Tue : chacun le voit mort, au meme endroit.
        for i in 1..4 {
            let vue = v.vue(i);
            let m = vue.iter().find(|e| e.numero == mort).unwrap_or_else(|| panic!("{graine} : {i} ne le voit plus"));
            assert_eq!((m.sante, m.drapeaux & W_MORT, m.pos), (0, W_MORT, [50.0, 50.0, 1.0]), "{graine} {i}");
            assert!(vue.iter().all(|e| e.numero != volee), "{graine} : la voiture prise roule encore chez {i}");
        }
        // Volee : la derniere annonce recue d'un autre l'emporte sur ce qu'on croyait ; tous nomment le meme voleur.
        let voleur = |i: usize| v.recus[i].iter().filter(|e| e.numero >> 16 == FAMILLE_PRISE).map(|e| e.de).next_back().unwrap_or(i as u32);
        let vols = [0, 1, 2, 3].map(voleur);
        assert!(vols.iter().all(|x| *x == vols[3]) && (1..=2).contains(&vols[3]), "graine {graine} : chacun son voleur {vols:?}");
        // Conduite : un seul conducteur, et la voiture est ou il l'a mise.
        let conducteur = assis.expect("quelqu'un conduit");
        for i in (0..4).filter(|i| *i != conducteur as usize) {
            let autos = v.noyaux[i].lire_vehicules(v.ici(i));
            let a = autos.iter().find(|a| a.numero == 4).expect("la voiture est la");
            assert_eq!((a.pos, a.fait_foi), ([100.0 * conducteur as f32, 30.0, 1.0], conducteur), "graine {graine}, chez {i}");
        }
        voleurs[vols[3] as usize] += 1;
        conducteurs[conducteur as usize] += 1;
    }
    println!("quarante conflits : voleurs {voleurs:?}, conducteurs {conducteurs:?}, tous d'accord");
    assert!((1..3).all(|i| voleurs[i] >= 5 && conducteurs[i] >= 5), "les deux gagnent tour a tour");
}

/// Les plus proches sont d'une mission, et aucun jeu ne les montre : ceux de la rue passent quand meme.
#[test]
fn ce_qui_est_d_une_mission_passe_en_dernier() {
    let mut v = Ville::nouvelle(2, 2);
    v.foules = [0; 4];
    v.avancer_avec(8000, |v| {
        if v.t.is_multiple_of(125) {
            let (c, l) = (v.commun(), v.ici(0));
            let un = |n: usize| {
                let drapeaux = if n < 40 { W_MISSION } else { 0 };
                (HnhMonde { drapeaux, pos: [n as f32, 5.0, 1.0], vitesse: [0.0; 3], ..entite(0, [0.0; 3], 60 + n, c) }, l)
            };
            v.noyaux[0].poser_monde(&(0..80).map(un).collect::<Vec<_>>()).unwrap();
        }
    });
    let vue = v.vue(1);
    assert_eq!(vue.iter().filter(|e| e.drapeaux & W_MISSION == 0).count(), 40, "{}", vue.len());
}

fn message(famille: u32, sorte: u32, vers: u32, a: u64, force: f32) -> HnhEvenement {
    HnhEvenement { sorte: EV_MESSAGE, vers, numero: famille << 16 | sorte, a, force, ..HnhEvenement::default() }
}

#[test]
fn coups_au_maitre_seulement_et_actions_de_l_hote_seulement() {
    let mut v = Ville::nouvelle(6, 4);
    v.perte = 0;
    v.foules = [10; 4];
    v.ou[3] = [3000.0, 0.0, 3.0];
    v.avancer(5000);
    assert_eq!((0..4).map(|p| v.maitre(1, p)).collect::<Vec<_>>(), [0, 0, 0, 3]);
    v.recus = std::array::from_fn(|_| Vec::new());
    let coup = |vers, genre, cible, force| message(FAMILLE_COUP, genre, vers, cible, force);
    assert_eq!(v.noyaux[1].poser_evenement(&coup(0, 1, 5, 40.0)), Ok(()));
    for (qui, e, dit) in [
        (1, coup(2, 1, 5, 40.0), Refus::RESERVE),
        (1, coup(3, 1, 5, 40.0), Refus::RESERVE),
        (1, coup(TOUS, 1, 5, 40.0), Refus::RESERVE),
        (3, coup(0, 1, 5, 40.0), Refus::RESERVE),
        (3, coup(3, 1, 5, 40.0), Refus::PERSONNE),
        (0, coup(0, 1, 5, 40.0), Refus::PERSONNE),
        (0, coup(1, 1, 5, 40.0), Refus::RESERVE),
        (1, coup(0, 0, 5, 40.0), Refus::HORS_BORNES),
        (1, coup(0, 4, 5, 40.0), Refus::HORS_BORNES),
        (1, coup(0, 1, 0, 40.0), Refus::HORS_BORNES),
        (1, coup(0, 1, 0x10000, 40.0), Refus::HORS_BORNES),
        (1, coup(0, 1, 5, f32::NAN), Refus::HORS_BORNES),
        (1, coup(0, 1, 5, -1.0), Refus::HORS_BORNES),
        (1, message(FAMILLE_HOTE, 1, 2, 0, 0.0), Refus::RESERVE),
        (2, message(FAMILLE_HOTE, 1, TOUS, 0, 0.0), Refus::RESERVE),
        (0, message(FAMILLE_CAPACITE, 1, 1, 1, 0.0), Refus::RESERVE),
        (1, message(FAMILLE_CAPACITE, 1, 0, 1, 0.0), Refus::RESERVE),
    ] {
        assert_eq!(v.noyaux[qui].poser_evenement(&e), Err(dit), "{qui} {e:?}");
    }
    assert_eq!(v.noyaux[0].poser_evenement(&message(FAMILLE_HOTE, 1, 2, 77, 0.0)), Ok(()));
    v.avancer(500);
    let vus = |v: &Ville, i: usize| v.recus[i].iter().filter(|e| e.sorte == EV_MESSAGE).map(|e| (e.de, e.numero >> 16, e.a)).collect::<Vec<_>>();
    assert_eq!([0, 1, 2, 3].map(|i| vus(&v, i)), [vec![(1, FAMILLE_COUP, 5)], vec![], vec![(0, FAMILLE_HOTE, 77)], vec![]]);
    // Une rafale passe, un flot non, une bombe non plus.
    let passes = (0..200).filter(|_| v.noyaux[1].poser_evenement(&coup(0, 1, 5, 40.0)).is_ok()).count();
    assert!((38..=60).contains(&passes), "{passes}");
    v.avancer(3000);
    let passes = (0..30).filter(|_| v.noyaux[2].poser_evenement(&coup(0, 3, 5, 1000.0)).is_ok()).count();
    assert_eq!(passes, 10, "dix coups de toute une sante, puis cinq par seconde");
    assert_eq!(v.noyaux[2].poser_evenement(&coup(0, 3, 5, 1000.0)), Err(Refus::TROP_DE_DEGATS));
    // Ce que l'invite s'est permis, l'hote le permet aussi : rien de juste ne se perd en route.
    v.recus = std::array::from_fn(|_| Vec::new());
    v.avancer(500);
    assert_eq!(v.recus[0].iter().filter(|e| e.de == 2 && e.numero >> 16 == FAMILLE_COUP).count(), 10);
}

/// Quatre joueurs, le dernier tout seul : 0 mene 1 et 2. Rien n'a encore ete dit.
fn groupe(graine: u64, perte: u64) -> Ville {
    let mut v = Ville::nouvelle(graine, 4);
    (v.perte, v.foules) = (perte, [10; 4]);
    v.ou[3] = [3000.0, 0.0, 3.0];
    v.avancer(5000);
    assert_eq!((0..4).map(|p| v.maitre(1, p)).collect::<Vec<_>>(), [0, 0, 0, 3]);
    v.recus = std::array::from_fn(|_| Vec::new());
    v
}

/// Ce que chaque jeu a recu de cette sorte : de qui, `numero`, `a`.
fn vus(v: &Ville, sorte: u32) -> [Vec<(u32, u32, u64)>; 4] {
    std::array::from_fn(|i| v.recus[i].iter().filter(|e| e.sorte == sorte).map(|e| (e.de, e.numero, e.a)).collect())
}

/// HB : un passant du maitre blesse un joueur. Le maitre de ce joueur peut seul le dire, et a lui seul.
#[test]
fn un_passant_ne_blesse_que_par_le_maitre_du_joueur() {
    let mut v = groupe(21, 3);
    let blessure = |vers, genre, a, force| message(FAMILLE_BLESSURE, genre, vers, a, force);
    for (qui, e, dit) in [
        (0, blessure(3, 1, 5, 40.0), Refus::RESERVE),
        (0, blessure(TOUS, 1, 5, 40.0), Refus::RESERVE),
        (1, blessure(2, 1, 5, 40.0), Refus::RESERVE),
        (1, blessure(0, 1, 5, 40.0), Refus::RESERVE),
        (3, blessure(1, 1, 5, 40.0), Refus::RESERVE),
        (0, blessure(1, 0, 5, 40.0), Refus::HORS_BORNES),
        (0, blessure(1, 4, 5, 40.0), Refus::HORS_BORNES),
        (0, blessure(1, 1, 0, 40.0), Refus::HORS_BORNES),
        (0, blessure(1, 1, 7 << 32, 40.0), Refus::HORS_BORNES),
        (0, blessure(1, 1, 0x1_0000, 40.0), Refus::HORS_BORNES),
        (0, blessure(1, 1, 5, -1.0), Refus::HORS_BORNES),
        (0, blessure(1, 1, 5, 1000.5), Refus::HORS_BORNES),
        (0, blessure(1, 1, 5, f32::NAN), Refus::HORS_BORNES),
        (0, blessure(1, 1, 5, f32::INFINITY), Refus::HORS_BORNES),
    ] {
        assert_eq!(v.noyaux[qui].poser_evenement(&e), Err(dit), "{qui} {e:?}");
    }
    let arme = 0xDEAD_BEEF_u64 << 32;
    assert_eq!(v.noyaux[0].poser_evenement(&blessure(1, 2, arme | 65_535, 1000.0)), Ok(()));
    v.avancer(1500);
    assert_eq!(vus(&v, EV_MESSAGE), [vec![], vec![(0, FAMILLE_BLESSURE << 16 | 2, arme | 65_535)], vec![], vec![]]);
    // Une fusillade passe, un flot non ; et chaque blessure permise arrive.
    v.recus = std::array::from_fn(|_| Vec::new());
    let passes = (0..300).filter(|k| v.noyaux[0].poser_evenement(&blessure(2, 1, 1 + k, 60.0)).is_ok()).count();
    assert!((38..=60).contains(&passes), "{passes}");
    v.avancer(3000);
    assert_eq!(vus(&v, EV_MESSAGE)[2].len(), passes);
    let tuer = (0..20).filter(|_| v.noyaux[0].poser_evenement(&blessure(2, 1, 5, 1000.0)).is_ok()).count();
    assert_eq!(tuer, 4, "quatre vies d'un coup, puis deux par seconde");
}

/// Un invite modifie ecrit lui-meme les familles neuves : l'hote les jette une a une, et la partie continue.
#[test]
fn familles_fausses_jetees_sans_fermer() {
    let mut v = groupe(26, 0);
    let dit = |famille, genre, vers, a, force| evenement_brut(&HnhEvenement { de: 0, ..message(famille, genre, vers, a, force) });
    let etoiles = |vers, numero, a| evenement_brut(&HnhEvenement { sorte: EV_RECHERCHE, vers, numero, a, ..HnhEvenement::default() });
    let faux = [
        dit(FAMILLE_BLESSURE, 1, 2, 5, 40.0),
        dit(FAMILLE_BLESSURE, 1, TOUS, 5, 40.0),
        dit(FAMILLE_BLESSURE, 9, 2, 0, 40.0),
        dit(FAMILLE_DEGAT, 1, TOUS, 3, 0.5),
        dit(FAMILLE_DEGAT, 1, TOUS, DEGAT_FOULE | 5, 0.5),
        dit(FAMILLE_DEGAT, 1, TOUS, DEGAT_FOULE | 1 << 32 | 5, 0.5),
        dit(FAMILLE_DEGAT, 1, TOUS, u64::MAX, 900.0),
        dit(FAMILLE_GESTE, 0, TOUS, 0, 0.0),
        dit(FAMILLE_GESTE, 1, TOUS, 5, 0.0),
        etoiles(TOUS, 5, 1),
        etoiles(2, 5, 1),
        etoiles(2, 5, 0),
        etoiles(0, 9, 0),
        dit(FAMILLE_GESTE, 1, TOUS, 0, 0.0),
    ];
    let l = v.ici(0);
    assert_eq!(v.noyaux[0].recevoir(1, Canal::Sur, &brut(Canal::Sur, 500_000, &faux), l), Ok(()));
    v.avancer(1000);
    let geste = vec![(1, FAMILLE_GESTE << 16 | 1, 0)];
    assert_eq!(vus(&v, EV_MESSAGE), [geste.clone(), vec![], geste.clone(), geste], "seul le vrai geste passe, sous son vrai nom");
    assert!(vus(&v, EV_RECHERCHE).iter().all(Vec::is_empty) && v.noyaux.iter().all(|n| n.presents() == 15));
}

/// Un invite maitre blesse par ses passants, a travers l'hote. Il cesse de l'etre : une seconde et demie plus tard, plus rien ne passe.
#[test]
fn l_ancien_maitre_garde_un_instant_la_parole() {
    let mut v = Ville::nouvelle(22, 3);
    (v.perte, v.foules) = (0, [10; 4]);
    v.ou[0] = [5000.0, 0.0, 3.0];
    v.avancer(6000);
    assert_eq!((v.maitre(0, 1), v.maitre(0, 2)), (1, 1));
    v.recus = std::array::from_fn(|_| Vec::new());
    let dire = |v: &mut Ville, a| v.noyaux[1].poser_evenement(&message(FAMILLE_BLESSURE, 3, 2, a, 50.0));
    assert_eq!(dire(&mut v, 7), Ok(()));
    v.avancer(400);
    // L'hote revient a cote d'eux : il mene les deux. Ce que l'invite disait a cet instant etait vrai chez lui.
    v.ou[0] = [0.0, 0.0, 3.0];
    while v.maitre(0, 2) != 0 {
        v.avancer(1);
    }
    assert_eq!((v.maitre(1, 2), dire(&mut v, 8)), (1, Ok(())), "l'invite ne le sait pas encore");
    v.avancer(400);
    assert_eq!((v.maitre(1, 2), dire(&mut v, 9)), (0, Ok(())), "il vient de l'apprendre");
    v.avancer(400);
    assert_eq!(vus(&v, EV_MESSAGE)[2].iter().map(|m| m.2).collect::<Vec<_>>(), [7, 8, 9]);
    v.avancer(1500);
    assert_eq!(dire(&mut v, 10), Err(Refus::RESERVE));
    assert!(vus(&v, EV_MESSAGE)[0].is_empty() && vus(&v, EV_MESSAGE)[1].is_empty());
}

/// Les etoiles : un joueur a son maitre, le maitre a son groupe, et personne d'autre.
#[test]
fn les_etoiles_suivent_le_maitre() {
    let mut v = groupe(23, 3);
    let etoiles = |vers, numero, a| HnhEvenement { sorte: EV_RECHERCHE, vers, numero, a, b: 4, ..HnhEvenement::default() };
    for (qui, e, dit) in [
        (1, etoiles(2, 3, 0), Refus::RESERVE),
        (1, etoiles(TOUS, 3, 0), Refus::RESERVE),
        (3, etoiles(0, 3, 0), Refus::RESERVE),
        (0, etoiles(1, 3, 0), Refus::RESERVE),
        (1, etoiles(TOUS, 3, 1), Refus::RESERVE),
        (1, etoiles(0, 3, 1), Refus::RESERVE),
        (3, etoiles(TOUS, 3, 1), Refus::RESERVE),
        (0, etoiles(3, 3, 1), Refus::RESERVE),
        (1, etoiles(0, 6, 0), Refus::HORS_BORNES),
        (0, etoiles(TOUS, 6, 1), Refus::HORS_BORNES),
        (0, etoiles(TOUS, 3, 2), Refus::HORS_BORNES),
        (1, etoiles(0, 3, u64::MAX), Refus::HORS_BORNES),
    ] {
        assert_eq!(v.noyaux[qui].poser_evenement(&e), Err(dit), "{qui} {e:?}");
    }
    assert_eq!(v.noyaux[1].poser_evenement(&etoiles(0, 5, 0)), Ok(()));
    assert_eq!(v.noyaux[0].poser_evenement(&etoiles(TOUS, 0, 1)), Ok(()));
    assert_eq!(v.noyaux[0].poser_evenement(&etoiles(2, 2, 1)), Ok(()));
    v.avancer(1500);
    assert_eq!(vus(&v, EV_RECHERCHE), [vec![(1, 5, 0)], vec![(0, 0, 1)], vec![(0, 0, 1), (0, 2, 1)], vec![]]);
}

/// HG : un geste part a tous, dans l'ordre, une seule fois, et jamais plus vite qu'un joueur ne bouge.
#[test]
fn les_gestes_arrivent_tous_dans_l_ordre() {
    let mut v = groupe(24, 3);
    let geste = |geste, a, b| HnhEvenement { b, ..message(FAMILLE_GESTE, geste, TOUS, a, 300.0) };
    for e in [geste(0, 0, 1), geste(11, 0, 1), geste(2, 5, 1), geste(2, u64::MAX, 1), HnhEvenement { force: 361.0, ..geste(2, 0, 1) }] {
        assert_eq!(v.noyaux[1].poser_evenement(&e), Err(Refus::HORS_BORNES), "{e:?}");
    }
    let mut dits = Vec::new();
    v.avancer_avec(10_000, |v| {
        // Trois joueurs frappent et sautent quatre fois par seconde, en meme temps.
        if v.t.is_multiple_of(250) {
            let b = v.t / 250;
            // La cible, la variante et le detail (le numero du coup, l'arme) : le noyau ne lit que la premiere.
            let a = b % 5 | (b % 3) << 8 | (0xDEAD_0000 + b) << 32;
            (0..3).for_each(|i| v.noyaux[i].poser_evenement(&geste(1 + (b % 10) as u32, a, b)).unwrap());
            dits.push(b);
        }
    });
    v.avancer(3000);
    for i in 0..4 {
        for de in (0..3).filter(|d| *d != i) {
            let recus: Vec<_> = v.recus[i].iter().filter(|e| e.de == de as u32 && e.numero >> 16 == FAMILLE_GESTE && e.a >> 32 == 0xDEAD_0000 + e.b).map(|e| e.b).collect();
            assert_eq!(recus, dits, "{i} voit les gestes de {de}");
        }
    }
    let passes = (0..200).filter(|b| v.noyaux[2].poser_evenement(&geste(1, 0, *b)).is_ok()).count();
    assert_eq!(passes, 30, "trente d'un coup, puis quinze par seconde");
}

/// HD : une piece cassee. Le conducteur le dit de sa voiture, l'hote de celles que personne ne conduit, le maitre de celles de sa foule. Un autre
/// qui vient d'en abimer la copie le demande a celui-la seul.
#[test]
fn seul_qui_decide_d_une_voiture_la_casse() {
    let mut v = groupe(25, 3);
    let casse = |genre, a, force| message(FAMILLE_DEGAT, genre, TOUS, a, force);
    let asseoir = |v: &mut Ville, joueur, numero| {
        let b = Mot { siege: -1, joueur, passagers: 3, reponse: true, accorde: true }.ecrire();
        v.noyaux[0].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: TOUS, numero, a: 9, b, ..HnhEvenement::default() }).unwrap();
    };
    asseoir(&mut v, 1, 4);
    v.avancer(1500);
    let l = v.ici(1);
    v.noyaux[1].poser_vehicule(&HnhVehicule { numero: 4, modele: 9, orientation: [0.0, 0.0, 0.0, 1.0], ..HnhVehicule::default() }, l).unwrap();
    v.avancer(500);
    for (qui, e, dit) in [
        (0, casse(1, 4, 0.5), Refus::RESERVE),
        (2, casse(1, 4, 0.5), Refus::RESERVE),
        (1, casse(1, 5, 0.5), Refus::RESERVE),
        (1, casse(0, 4, 0.5), Refus::HORS_BORNES),
        (1, casse(6, 4, 0.5), Refus::HORS_BORNES),
        (1, casse(1, 0, 0.5), Refus::HORS_BORNES),
        (1, casse(1, 33, 0.5), Refus::HORS_BORNES),
        (1, casse(1, 4 | 1 << 32, 0.5), Refus::HORS_BORNES),
        (1, casse(1, 4, 1.5), Refus::HORS_BORNES),
        (1, casse(1, DEGAT_FOULE | 1 << 32 | 8, 0.5), Refus::RESERVE),
        (0, casse(1, DEGAT_FOULE | 1 << 32 | 8, 0.5), Refus::RESERVE),
        (0, casse(1, DEGAT_FOULE, 0.5), Refus::HORS_BORNES),
        (0, casse(1, DEGAT_FOULE | 4 << 32 | 8, 0.5), Refus::HORS_BORNES),
        (3, casse(1, DEGAT_FOULE | 3 << 32 | 8, 0.5), Refus::RESERVE),
        // Une demande a quelqu'un qui n'en decide pas.
        (2, HnhEvenement { vers: 0, ..casse(1, 4, 0.5) }, Refus::RESERVE),
        (2, HnhEvenement { vers: 1, ..casse(1, 7, 0.5) }, Refus::RESERVE),
        (3, HnhEvenement { vers: 0, ..casse(1, DEGAT_FOULE | 8, 0.5) }, Refus::RESERVE),
        (2, HnhEvenement { vers: 1, ..casse(1, DEGAT_FOULE | 1 << 32 | 8, 0.5) }, Refus::RESERVE),
        (2, HnhEvenement { vers: 1, ..casse(1, DEGAT_FOULE | 8, 0.5) }, Refus::RESERVE),
        (0, HnhEvenement { vers: 3, ..casse(1, DEGAT_FOULE | 8, 0.5) }, Refus::RESERVE),
        (2, HnhEvenement { vers: 1, ..casse(1, 4, 1.5) }, Refus::HORS_BORNES),
    ] {
        assert_eq!(v.noyaux[qui].poser_evenement(&e), Err(dit), "{qui} {e:?}");
    }
    assert_eq!(v.noyaux[1].poser_evenement(&casse(3, 4, 1.0)), Ok(()));
    assert_eq!(v.noyaux[0].poser_evenement(&casse(2, 7, 1.0)), Ok(()), "personne ne conduit la septieme");
    assert_eq!(v.noyaux[0].poser_evenement(&casse(5, DEGAT_FOULE | 8, 0.0)), Ok(()));
    v.avancer(1500);
    let d = FAMILLE_DEGAT << 16;
    let (vitre, pneu, foule) = ((1, d | 3, 4), (0, d | 2, 7), (0, d | 5, DEGAT_FOULE | 8));
    let tries = vus(&v, EV_MESSAGE).map(|mut l| {
        l.sort_unstable();
        l
    });
    assert_eq!(tries, [vec![vitre], vec![pneu, foule], vec![pneu, foule, vitre], vec![pneu, vitre]], "le quatrieme joueur a sa propre foule");
    // Les demandes : au conducteur, a l'hote pour une voiture vide, au maitre de la rue. Personne d'autre ne les voit, et rien ne s'en garde.
    v.recus = std::array::from_fn(|_| Vec::new());
    for (qui, vers, a) in [(2, 1, 4), (0, 1, 4), (3, 0, 7), (1, 0, DEGAT_FOULE | 8), (2, 0, DEGAT_FOULE | 9)] {
        assert_eq!(v.noyaux[qui].poser_evenement(&HnhEvenement { vers, ..casse(1, a, 0.5) }), Ok(()), "{qui} a {vers}");
    }
    v.avancer(1500);
    let demandes = vus(&v, EV_MESSAGE).map(|mut l| {
        l.sort_unstable();
        l
    });
    assert_eq!(demandes, [vec![(1, d | 1, DEGAT_FOULE | 8), (2, d | 1, DEGAT_FOULE | 9), (3, d | 1, 7)], vec![(0, d | 1, 4), (2, d | 1, 4)], vec![], vec![]]);
    // Un autre prend le volant : ce que l'ancien conducteur vient de casser passe encore, puis plus rien.
    asseoir(&mut v, 2, 4);
    assert_eq!(v.noyaux[1].poser_evenement(&casse(4, 4, 1.0)), Ok(()));
    v.avancer(1500);
    assert_eq!(v.recus[3].last().map(|e| (e.de, e.numero, e.a)), Some((1, d | 4, 4)));
    v.avancer(2000);
    assert_eq!([1, 2].map(|i| v.noyaux[i].poser_evenement(&casse(4, 4, 1.0))), [Err(Refus::RESERVE), Ok(())]);
}

/// Un message ecrit a la main : ce que notre code n'enverrait jamais.
fn brut(canal: Canal, ordre: u32, elements: &[Vec<u8>]) -> Vec<u8> {
    let mut m = vec![0x4E, VERSION as u8, if canal == Canal::Sur { 2 } else { 1 }, elements.len() as u8];
    m.extend(ordre.to_le_bytes());
    elements.iter().for_each(|e| m.extend(e));
    m
}

fn evenement_brut(e: &HnhEvenement) -> Vec<u8> {
    let mut m = vec![18];
    [e.sorte, e.de, e.vers, e.numero].iter().for_each(|x| m.extend(x.to_le_bytes()));
    e.pos.iter().chain([&e.force]).for_each(|x| m.extend(x.to_le_bytes()));
    [e.a, e.b].iter().for_each(|x| m.extend(x.to_le_bytes()));
    m
}

fn identite_brute(maitre: u8, genre: u8, numero: u16) -> Vec<u8> {
    let mut m = vec![19, maitre | genre << 2];
    m.extend(numero.to_le_bytes());
    m.extend([7; 16]);
    m
}

fn pieton_brut(numero: u16, temps: u16, mot: u32, sante: u8) -> Vec<u8> {
    let mut m = vec![8];
    m.extend(numero.to_le_bytes());
    m.extend(temps.to_le_bytes());
    m.extend(&mot.to_le_bytes()[..3]);
    m.push(sante);
    m.extend([0; 13]);
    m
}

/// L'invite 1 est modifie : il ecrit lui-meme ses messages.
#[test]
fn messages_faux_ou_hostiles() {
    let neuf = || {
        let mut v = Ville::nouvelle(8, 4);
        (v.perte, v.foules) = (0, [10; 4]);
        v.ou[0] = [5000.0, 0.0, 3.0];
        v.avancer(5000);
        v.recus = std::array::from_fn(|_| Vec::new());
        v
    };
    const JUSTE: u32 = 7 << 17;
    let faux = Err(Refus::FAUX_MESSAGE);
    let mut v = neuf();
    let dire = |v: &mut Ville, canal, ordre, elements: &[Vec<u8>]| {
        let l = v.ici(0);
        v.noyaux[0].recevoir(1, canal, &brut(canal, ordre, elements), l).map_err(|r| r.0)
    };
    let t = v.noyaux[0].commun(v.ici(0)) as u16;
    // Un nombre hors bornes, et tout le message est refuse.
    for (canal, e) in [
        (Canal::Rapide, pieton_brut(0, t, JUSTE, 250)),
        (Canal::Rapide, pieton_brut(5, t, JUSTE, 251)),
        (Canal::Rapide, pieton_brut(5, t, 4 << 17, 250)),
        (Canal::Rapide, pieton_brut(5, t, JUSTE | 1 << 22, 250)),
        (Canal::Rapide, pieton_brut(5, t, JUSTE, 250)[..21].to_vec()),
        (Canal::Rapide, vec![10, 5, 0, 0, 0, 0, 0, 0x0E, 250, 0, 0, 0]),
        (Canal::Rapide, vec![10, 5, 0, 0, 0, 0, 0, 0x0E, 250, 5, 0, 0]),
        (Canal::Rapide, vec![10, 5, 0, 0, 0, 0, 0, 0x0E, 250, 6, 0, 17]),
        (Canal::Rapide, vec![7, 0, 0]),
        (Canal::Rapide, identite_brute(1, 1, 5)),
        (Canal::Sur, pieton_brut(5, t, JUSTE, 250)),
        (Canal::Sur, identite_brute(1, 1, 0)),
        (Canal::Sur, identite_brute(1, 0, 5)),
        (Canal::Sur, identite_brute(1, 4, 5)),
        (Canal::Sur, vec![20, 4, 5, 0]),
        (Canal::Sur, vec![11, 0, 0, 0]),
    ] {
        assert_eq!(dire(&mut v, canal, 90_000, &[e.clone()]), faux, "{canal:?} {e:?}");
    }
    // Il se dit le maitre d'une autre foule : c'est la sienne qui change. Il en annonce trop : refuse, et la liste s'arrete a 96.
    let mut ordre = 100_000;
    assert_eq!(dire(&mut v, Canal::Sur, ordre, &[identite_brute(0, 1, 500)]), Ok(()));
    let refus = (0..40).filter(|k| {
        ordre += 1;
        let lot: Vec<_> = (0..50).map(|n| identite_brute(1, 1, 1000 + k * 50 + n)).collect();
        dire(&mut v, Canal::Sur, ordre, &lot) == faux
    }).count();
    assert!(refus >= 38, "{refus}");
    // Un flot d'etats sans identite n'occupe pas la memoire et ne se montre nulle part.
    for k in 0..100 {
        let lot: Vec<_> = (0..45).map(|n| pieton_brut(20_000 + k * 45 + n, t, JUSTE, 250)).collect();
        let _ = dire(&mut v, Canal::Rapide, 200_000 + u32::from(k), &lot);
    }
    v.avancer(100);
    assert!((2..4).all(|i| v.vue(i).iter().all(|e| e.numero < 20_000 && e.maitre == 1)) && v.vue(0).is_empty());

    // Ce que l'hote ne relaie jamais, meme ecrit a la main ; et ce que l'invite jette si l'hote etait trompe.
    let mut v = neuf();
    let elements = [
        evenement_brut(&HnhEvenement { de: 0, ..message(FAMILLE_HOTE, 1, 2, 1, 0.0) }),
        evenement_brut(&message(FAMILLE_COUP, 1, 2, 5, 40.0)),
        evenement_brut(&message(FAMILLE_COUP, 1, 0, 5, 40.0)),
        evenement_brut(&message(FAMILLE_CAPACITE, 1, 2, 1, 0.0)),
        evenement_brut(&message(0x4854, 1, 2, 9, 0.0)),
    ];
    assert_eq!(dire(&mut v, Canal::Sur, 100_000, &elements), Ok(()));
    v.avancer(300);
    let l = v.ici(2);
    let relaye = evenement_brut(&HnhEvenement { de: 1, ..message(FAMILLE_HOTE, 1, 2, 1, 0.0) });
    assert_eq!(v.noyaux[2].recevoir(0, Canal::Sur, &brut(Canal::Sur, 100_000, &[relaye]), l), Ok(()));
    v.avancer(300);
    let messages: Vec<_> = (0..4).flat_map(|i| v.recus[i].iter().filter(|e| e.sorte == EV_MESSAGE).map(move |e| (i, e.numero >> 16, e.a))).collect();
    assert_eq!(messages, [(2, 0x4854, 9)], "seul le message ordinaire est passe");

    // Du bruit, puis de vrais messages abimes : jamais de panique, et la partie continue.
    let mut v = neuf();
    for k in 0..20_000_u64 {
        let taille = v.alea(60) as usize;
        let mut m: Vec<u8> = (0..taille).map(|_| v.alea(256) as u8).collect();
        if m.len() > 8 && k % 2 == 0 {
            m[..4].copy_from_slice(&[0x4E, VERSION as u8, 1 + (k % 4 / 2) as u8, 1 + (k % 3) as u8]);
            m[8] = [7, 8, 9, 10, 19, 20, 21, 22, 23][k as usize % 9];
        }
        let canal = if k % 4 / 2 == 1 { Canal::Sur } else { Canal::Rapide };
        let (l0, l2) = (v.ici(0), v.ici(2));
        let _ = v.noyaux[0].recevoir(1, canal, &m, l0);
        let _ = v.noyaux[2].recevoir(0, canal, &m, l2);
        if k % 20 == 0 {
            v.t += 1;
            (0..4).for_each(|i| _ = (v.noyaux[i].a_envoyer(v.ici(i)), v.vue(i)));
        }
    }
}

/// Un jeu qui ne partage pas son monde n'est le maitre de personne ; l'hote qui a coupe le sien porte encore celui des autres.
#[test]
fn sans_monde_partage() {
    let mut v = Ville::nouvelle(10, 4);
    v.noyaux[0].sans_monde();
    v.avancer(5000);
    assert_eq!((0..4).map(|p| v.maitre(2, p)).collect::<Vec<_>>(), [0, 1, 1, 1]);
    assert!(v.vue(2).len() >= 40 && v.vue(3).len() >= 40);
    let mut v = Ville::nouvelle(11, 1);
    v.noyaux[1].sans_monde();
    (1..4).for_each(|i| v.relier(i));
    v.avancer(5000);
    assert_eq!((0..4).map(|p| v.maitre(2, p)).collect::<Vec<_>>(), [0, 1, 0, 0]);
    assert_eq!(v.octets_foule[0][1], 0, "rien de neuf ne part vers qui ne l'a pas annonce");
    assert!(v.vue(1).is_empty() && v.vue(2).len() >= 40);
}

/// Ce que le jeu pose de travers est refuse en entier ; ce qu'il pose de juste revient tel quel.
#[test]
fn une_liste_fausse_est_refusee_en_entier() {
    let mut v = Ville::nouvelle(12, 2);
    v.foules = [0; 4];
    v.avancer(3000);
    let (l, c) = (v.ici(0), v.commun());
    let (bonne, longue) = (foule(0, v.ou[0], c, 160), foule(0, v.ou[0], c, 161));
    let poser = |v: &mut Ville, liste: &[HnhMonde]| v.noyaux[0].poser_monde(&liste.iter().map(|e| (*e, l)).collect::<Vec<_>>());
    assert_eq!(poser(&mut v, &bonne), Ok(()));
    assert_eq!(poser(&mut v, &longue), Err(Refus::HORS_BORNES));
    let gaches: [fn(&mut HnhMonde); 9] = [
        |e| e.numero = 0,
        |e| e.genre = 0,
        |e| e.genre = 4,
        |e| e.pos[1] = f32::NAN,
        |e| e.pos[2] = 60_000.0,
        |e| e.vitesse[0] = f32::INFINITY,
        |e| e.sante = 1001,
        |e| e.cible = 4,
        |e| (e.genre, e.dans, e.siege) = (G_PIETON, 900, 40),
    ];
    for (k, gache) in gaches.iter().enumerate() {
        let mut l = bonne.clone();
        gache(&mut l[70]);
        assert_eq!(poser(&mut v, &l), Err(Refus::HORS_BORNES), "{k}");
    }
    assert_eq!(Noyau::invite(0).poser_monde(&[]), Err(Refus::PAS_EN_LIGNE));
    assert_eq!(poser(&mut v, &[]), Ok(()));
}
