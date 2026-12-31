// SPDX-License-Identifier: GPL-3.0-or-later
//! Quatre noyaux dans un seul essai, relies par un faux reseau : pertes, desordre, retard, hasard a graine fixe.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use hnh_noyau::*;

struct Hasard(u64);
impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn sous(&mut self, n: u64) -> u64 {
        self.suivant() % n
    }
}

struct Vol {
    arrive: u64,
    de: usize,
    vers: usize,
    canal: Canal,
    octets: Vec<u8>,
}

/// Temps simule en ms ; chaque noyau a sa propre horloge, decalee des autres.
struct Partie {
    t: u64,
    decalages: [u64; 4],
    noyaux: [Noyau; 4],
    relies: [bool; 4],
    vols: Vec<Vol>,
    dernier_sur: [[u64; 4]; 4],
    hasard: Hasard,
    perte: u64,
    retard: (u64, u64),
    octets: [u64; 4],
    paquets: [u64; 4],
    plus_long: usize,
    refus: Vec<Refus>,
    recus: [Vec<HnhEvenement>; 4],
    /// Le jeu de l'hote : (vehicule, siege) -> joueur. C'est lui qui decide, comme `Registre` dans le menu.
    sieges: BTreeMap<(u32, i32), u32>,
    refus_hote: u32,
    /// Le jeu de ce joueur ne lit et ne dit plus rien ; son noyau tourne toujours.
    pause: Option<usize>,
}

impl Partie {
    fn new(graine: u64) -> Self {
        let decalages = [5_000, 1_234_567, 77, 1_700_000_000_000];
        let t = 0;
        Self {
            t,
            decalages,
            noyaux: std::array::from_fn(|i| if i == 0 { Noyau::hote(decalages[0]) } else { Noyau::invite(decalages[i]) }),
            relies: [true, false, false, false],
            vols: Vec::new(),
            dernier_sur: [[0; 4]; 4],
            hasard: Hasard(graine),
            perte: 20,
            retard: (40, 81),
            octets: [0; 4],
            paquets: [0; 4],
            plus_long: 0,
            refus: Vec::new(),
            recus: std::array::from_fn(|_| Vec::new()),
            sieges: BTreeMap::new(),
            refus_hote: 0,
            pause: None,
        }
    }
    fn local(&self, i: usize) -> u64 {
        self.t + self.decalages[i]
    }
    /// L'heure commune vraie : celle de l'hote, qui part de 1 000.
    fn commun(&self) -> f64 {
        self.t as f64 + 1000.0
    }
    fn relier(&mut self, i: usize) {
        self.relies[i] = true;
        self.dernier_sur[0][i] = 0;
        self.dernier_sur[i][0] = 0;
        let l = self.local(0);
        self.noyaux[0].arrivee(i as u32, l);
    }
    fn couper(&mut self, i: usize) {
        self.relies[i] = false;
        self.vols.retain(|v| v.de != i && v.vers != i);
        let (l, li) = (self.local(0), self.local(i));
        self.noyaux[0].depart(i as u32, l);
        self.noyaux[i].depart(0, li);
    }
    fn tous(&mut self) {
        (1..4).for_each(|i| self.relier(i));
        self.avancer(2000);
        assert!(self.noyaux.iter().all(|n| n.presents() == 0b1111), "tout le monde est la");
    }
    fn avancer(&mut self, ms: u64) {
        self.avancer_avec(ms, |_| {});
    }
    fn avancer_avec(&mut self, ms: u64, mut jeu: impl FnMut(&mut Self)) {
        for _ in 0..ms {
            self.t += 1;
            let mut arrives: Vec<Vol> = Vec::new();
            let mut i = 0;
            while i < self.vols.len() {
                if self.vols[i].arrive <= self.t { arrives.push(self.vols.remove(i)) } else { i += 1 }
            }
            arrives.sort_by_key(|v| v.arrive);
            for v in arrives {
                let l = self.local(v.vers);
                if let Err(r) = self.noyaux[v.vers].recevoir(v.de as u32, v.canal, &v.octets, l) {
                    self.refus.push(r);
                }
            }
            jeu(self);
            if self.t.is_multiple_of(5) {
                for i in (0..4).filter(|i| self.relies[*i]).collect::<Vec<_>>() {
                    let l = self.local(i);
                    for e in self.noyaux[i].a_envoyer(l) {
                        self.poster(i, e);
                    }
                }
            }
            for i in (0..4).filter(|i| self.pause != Some(*i)).collect::<Vec<_>>() {
                while let Some(e) = self.noyaux[i].evenement() {
                    self.recus[i].push(e);
                    if i == 0 {
                        self.jeu_de_l_hote(e);
                    }
                }
            }
        }
    }
    fn poster(&mut self, de: usize, e: Envoi) {
        let vers = e.vers as usize;
        assert!(de == 0 || vers == 0, "etoile");
        assert!(e.octets.len() <= MESSAGE_MAX);
        self.octets[de] += e.octets.len() as u64;
        self.paquets[de] += 1;
        self.plus_long = self.plus_long.max(e.octets.len());
        if !self.relies[vers] {
            return;
        }
        let mut arrive = self.t + self.retard.0 + self.hasard.sous(self.retard.1);
        if e.canal == Canal::Sur {
            // Perdu : renvoye 200 ms plus tard ; toujours dans l'ordre.
            while self.hasard.sous(100) < self.perte {
                arrive += 200;
            }
            arrive = arrive.max(self.dernier_sur[de][vers]);
            self.dernier_sur[de][vers] = arrive;
        } else if self.hasard.sous(100) < self.perte {
            return;
        }
        self.vols.push(Vol { arrive, de, vers, canal: e.canal, octets: e.octets });
    }
    fn evenement(&mut self, i: usize, e: HnhEvenement) -> Result<(), Refus> {
        self.noyaux[i].poser_evenement(&e)
    }
    fn jeu_de_l_hote(&mut self, e: HnhEvenement) {
        match e.sorte {
            EV_DESCENDRE | EV_DEPART => self.sieges.retain(|_, j| *j != e.de),
            EV_MONTER => {
                assert_eq!(e.a, 0xCAFE, "le modele arrive intact");
                let m = Mot::lire(e.b).unwrap();
                assert!(!m.reponse && m.joueur == e.de);
                self.decider(e.de, e.numero, m.siege);
            }
            _ => {}
        }
    }
    fn decider(&mut self, joueur: u32, numero: u32, siege: i32) {
        let accorde = !self.sieges.contains_key(&(numero, siege));
        if accorde {
            self.sieges.retain(|_, j| *j != joueur);
            self.sieges.insert((numero, siege), joueur);
        } else if joueur == 0 {
            self.refus_hote += 1;
            return;
        }
        let b = Mot { siege, joueur, passagers: 3, reponse: true, accorde }.ecrire();
        let vers = if accorde { TOUS } else { joueur };
        self.evenement(0, HnhEvenement { sorte: EV_MONTER, vers, numero, a: 0xCAFE, b, ..HnhEvenement::default() }).unwrap();
    }
    fn demander(&mut self, i: usize, numero: u32, siege: i32) {
        if i == 0 {
            return self.decider(0, numero, siege);
        }
        self.evenement(i, demande(i as u32, numero, siege)).unwrap();
    }
    fn descendre(&mut self, i: usize) {
        let b = Mot { siege: Mot::AUCUN_SIEGE, joueur: i as u32, passagers: 0, reponse: false, accorde: false }.ecrire();
        self.evenement(i, HnhEvenement { sorte: EV_DESCENDRE, vers: TOUS, b, ..HnhEvenement::default() }).unwrap();
        self.sieges.retain(|_, j| *j != i as u32);
    }
    /// Ce que le PC `i` croit des sieges des autres : (joueur, vehicule, siege) de ceux qui sont assis.
    fn assis(&self, i: usize) -> Vec<(u32, u32, i32)> {
        let l = self.local(i);
        let vu = |j| self.noyaux[i].lire_etat(j, l).filter(|e| e.vehicule != 0).map(|e| (j, e.vehicule, e.siege));
        (0..4).filter_map(vu).collect()
    }
    fn vus(&self, i: usize, sorte: u32) -> Vec<HnhEvenement> {
        self.recus[i].iter().filter(|e| e.sorte == sorte).copied().collect()
    }
}

/// A pied : un cercle a 7 m/s, different pour chacun.
fn marche(i: usize, commun: f64) -> ([f32; 3], [f32; 3]) {
    let (r, v) = (10.0 + i as f32, 7.0);
    let a = (commun / 1000.0) as f32 * v / r + i as f32;
    ([100.0 * i as f32 + r * a.cos(), r * a.sin(), 3.0], [-v * a.sin(), v * a.cos(), 0.0])
}

/// Au volant : un cercle de 80 m a 30 m/s (108 km/h).
fn route(i: usize, commun: f64) -> HnhVehicule {
    let (r, v) = (80.0, 30.0);
    let a = (commun / 1000.0) as f32 * v / r;
    let cap = a + TAU / 4.0;
    HnhVehicule {
        numero: 10 + i as u32,
        modele: 0xABCD + i as u64,
        pos: [500.0 * i as f32 + r * a.cos(), r * a.sin(), 1.0],
        orientation: [0.0, 0.0, (cap / 2.0).sin(), (cap / 2.0).cos()],
        vitesse: [-v * a.sin(), v * a.cos(), 0.0],
        rotation: [0.0, 0.0, v / r],
        gaz: 0.5,
        moteur: 1000,
        caisse: 900,
        drapeaux: 1,
        ..HnhVehicule::default()
    }
}

fn ecart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn demande(joueur: u32, numero: u32, siege: i32) -> HnhEvenement {
    let b = Mot { siege, joueur, passagers: 3, reponse: false, accorde: false }.ecrire();
    HnhEvenement { sorte: EV_MONTER, numero, a: 0xCAFE, b, ..HnhEvenement::default() }
}

fn joue(p: &mut Partie, au_volant: bool) {
    if !p.t.is_multiple_of(16) {
        return;
    }
    let c = p.commun();
    for i in (0..4).filter(|i| p.relies[*i] && p.pause != Some(*i)).collect::<Vec<_>>() {
        let (pos, vitesse) = marche(i, c);
        let cap = (c / 10.0) as f32 % 360.0;
        let etat = HnhEtat { drapeaux: VIVANT, pos, vitesse, cap, modele: 7 + i as u64, sante: 1000, ..HnhEtat::default() };
        let l = p.local(i);
        p.noyaux[i].poser_etat(&etat, l).unwrap();
        if au_volant {
            p.noyaux[i].poser_vehicule(&route(i, c), l).unwrap();
        }
    }
}

#[test]
fn positions_a_moins_de_50_cm() {
    let pires: Vec<(f32, f32)> = (42..82).chain(1000..1040).map(positions).collect();
    let max = pires.iter().fold((0.0_f32, 0.0_f32), |m, x| (m.0.max(x.0), m.1.max(x.1)));
    let rates = pires.iter().filter(|x| x.0 >= 0.5 || x.1 >= 0.5).count();
    println!("80 graines : pire a pied {:.3} m, pire au volant {:.3} m, graines hors but : {rates}", max.0, max.1);
    assert_eq!(rates, 0);
}

/// Une partie de 30 s a quatre conducteurs ; rend le pire ecart a pied et au volant.
fn positions(graine: u64) -> (f32, f32) {
    let mut p = Partie::new(graine);
    p.tous();
    for i in 0..4 {
        p.demander(i, 10 + i as u32, -1);
    }
    p.avancer_avec(3000, |p| joue(p, true));
    let (mut pire, mut pire_auto, mut lus, mut attendus, mut autos, mut retard) = (0.0_f32, 0.0_f32, 0, 0, 0, 0.0_f64);
    p.avancer_avec(30_000, |p| {
        joue(p, true);
        if !p.t.is_multiple_of(16) {
            return;
        }
        for i in 0..4 {
            let l = p.local(i);
            for j in (0..4).filter(|j| *j != i) {
                attendus += 1;
                if let Some(e) = p.noyaux[i].lire_etat(j as u32, l) {
                    lus += 1;
                    pire = pire.max(ecart(e.pos, marche(j, f64::from(e.temps_ms)).0));
                    retard = retard.max(p.commun() - f64::from(e.temps_ms));
                    assert_eq!((e.modele, e.vehicule, e.siege), (7 + j as u64, 10 + j as u32, -1));
                }
            }
            for v in p.noyaux[i].lire_vehicules(l) {
                let j = (v.numero - 10) as usize;
                assert_eq!(v.fait_foi, j as u32);
                if j != i {
                    autos += 1;
                    pire_auto = pire_auto.max(ecart(v.pos, route(j, f64::from(v.temps_ms)).pos));
                }
            }
        }
    });
    let s = 35;
    println!("graine {graine} ; a pied : pire {pire:.3} m, {lus}/{attendus} lectures ; au volant : pire {pire_auto:.3} m, {autos}/{attendus} ; retard max {retard:.0} ms");
    println!("octets/s : {:?} ; paquets/s : {:?} ; plus long {}", p.octets.map(|o| o / s), p.paquets.map(|o| o / s), p.plus_long);
    println!("pings vus par l'hote : {:?}", [1, 2, 3].map(|i| p.noyaux[0].ping_ms(i)));
    assert!(lus * 100 >= attendus * 99 && autos * 100 >= attendus * 99);
    assert!(p.refus.is_empty(), "{:?}", p.refus);
    (pire, pire_auto)
}

#[test]
fn evenements_une_fois_dans_l_ordre() {
    let mut p = Partie::new(7);
    p.tous();
    let mut n = 0;
    p.avancer_avec(20_000, |p| {
        if p.t.is_multiple_of(100) {
            n += 1;
            for i in 0..4 {
                p.evenement(i, HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, a: n, ..HnhEvenement::default() }).unwrap();
            }
        }
    });
    p.avancer(4000);
    for i in 0..4 {
        for j in (0..4).filter(|j| *j != i) {
            let vus: Vec<u64> = p.vus(i, EV_MESSAGE).iter().filter(|e| e.de == j as u32).map(|e| e.a).collect();
            assert_eq!(vus, (1..=n).collect::<Vec<_>>(), "de {j} chez {i}");
        }
        assert!(p.vus(i, EV_MESSAGE).iter().all(|e| e.de != i as u32));
    }
    assert!(p.refus.is_empty(), "{:?}", p.refus);
}

#[test]
fn un_seul_conducteur() {
    let mut p = Partie::new(99);
    p.tous();
    for tour in 0..20 {
        p.recus.iter_mut().for_each(Vec::clear);
        p.refus_hote = 0;
        (0..4).for_each(|i| p.demander(i, 20, -1));
        p.avancer_avec(1500, |p| joue(p, false));
        let c = p.sieges[&(20, -1)];
        for i in 0..4 {
            let voulu: Vec<_> = [(c, 20, -1)].into_iter().filter(|_| i as u32 != c).collect();
            assert_eq!(p.assis(i), voulu, "tour {tour}, PC {i} : le meme conducteur partout, et un seul");
        }
        let refuse = |e: &&HnhEvenement| e.sorte == EV_MONTER && Mot::lire(e.b).is_some_and(|m| m.reponse && !m.accorde);
        for i in 1..4 {
            assert_eq!(p.recus[i].iter().filter(refuse).count(), usize::from(i as u32 != c), "le refus est dit a qui l'a demande");
        }
        assert_eq!(p.refus_hote, u32::from(c != 0));
        p.descendre(c as usize);
        p.avancer_avec(1500, |p| joue(p, false));
        assert!((0..4).all(|i| p.assis(i).is_empty()));
    }
    // Quatre dans la meme voiture : quatre sieges.
    (0..4).for_each(|i| p.demander(i, 20, i as i32 - 1));
    p.avancer_avec(2000, |p| joue(p, false));
    assert_eq!(p.assis(2), [(0, 20, -1), (1, 20, 0), (3, 20, 2)]);
    // Le conducteur part : sa place est libre chez tous, un passager la prend, et les siens le suivent.
    p.couper(1);
    p.avancer_avec(1000, |p| joue(p, false));
    assert_eq!(p.assis(2), [(0, 20, -1), (3, 20, 2)]);
    p.demander(3, 20, 0);
    p.avancer_avec(1000, |p| joue(p, false));
    assert_eq!((p.assis(0), p.assis(2)), (vec![(2, 20, 1), (3, 20, 0)], vec![(0, 20, -1), (3, 20, 0)]));
    assert!(p.refus.is_empty(), "{:?}", p.refus);
}

#[test]
fn depart_et_retour() {
    let mut p = Partie::new(5);
    p.tous();
    p.evenement(0, HnhEvenement { sorte: EV_HEURE, vers: TOUS, a: 1830, ..HnhEvenement::default() }).unwrap();
    p.demander(2, 12, -1);
    p.avancer_avec(3000, |p| joue(p, true));
    p.couper(2);
    p.avancer_avec(1500, |p| joue(p, false));
    for i in [0, 1, 3] {
        let l = p.local(i);
        assert_eq!(p.noyaux[i].presents(), 0b1011);
        assert!(p.noyaux[i].lire_etat(2, l).is_none());
        assert_eq!(p.vus(i, EV_DEPART).iter().filter(|e| e.de == 2).count(), 1);
        // Sa voiture reste la, immobile, et depend de l'hote.
        let v = p.noyaux[i].lire_vehicules(l).into_iter().find(|v| v.numero == 12).expect("la voiture est restee");
        assert_eq!((v.fait_foi, v.vitesse), (0, [0.0; 3]));
    }
    assert_eq!((p.noyaux[2].presents(), p.noyaux[2].place()), (0, None));
    p.noyaux[2] = Noyau::invite(p.local(2));
    p.recus[2].clear();
    p.relier(2);
    p.avancer_avec(2500, |p| joue(p, false));
    for i in 0..4 {
        let l = p.local(i);
        assert_eq!(p.noyaux[i].presents(), 0b1111);
        for j in (0..4).filter(|j| *j != i) {
            let e = p.noyaux[i].lire_etat(j as u32, l).expect("revenu");
            assert!(ecart(e.pos, marche(j, f64::from(e.temps_ms)).0) < 0.5);
        }
    }
    assert_eq!(p.vus(2, EV_HEURE).iter().map(|e| e.a).collect::<Vec<_>>(), [1830], "l'heure est redite a qui arrive");
    assert_eq!(p.vus(2, EV_ARRIVEE).iter().map(|e| e.de).collect::<Vec<_>>(), [2, 0, 1, 3], "sa propre arrivee d'abord : son jeu repart de rien");
}

#[test]
fn silence_puis_plus_rien() {
    let mut p = Partie::new(11);
    p.tous();
    p.avancer_avec(2000, |p| joue(p, false));
    let l = p.local(0);
    assert!(p.noyaux[0].lire_etat(1, l).is_some());
    p.avancer(1700);
    let l = p.local(0);
    assert!(p.noyaux[0].lire_etat(1, l).is_none(), "plus rien de frais");
}

/// Une fusillade a quatre dans des voitures en feu, 10 s, avec 20 % de pertes : personne n'est refuse, tout arrive.
#[test]
fn fusillade_a_quatre() {
    let mut p = Partie::new(17);
    p.tous();
    p.avancer_avec(500, |p| joue(p, false));
    p.recus.iter_mut().for_each(Vec::clear);
    let mut poses = [0_u64; 4];
    p.avancer_avec(10_000, |p| {
        joue(p, false);
        let t = p.t;
        for i in 0..4_u32 {
            let mut poser = |sorte, vers, force| {
                poses[i as usize] += 1;
                p.evenement(i as usize, HnhEvenement { sorte, vers, force, a: poses[i as usize] | GENRE_TIR << 32, ..HnhEvenement::default() }).unwrap();
            };
            // Un tir montre toutes les 90 ms ; une perte de vie par image et par victime, 60 images par seconde.
            if t.is_multiple_of(90) {
                poser(EV_TIR, TOUS, 0.0);
            }
            if t.is_multiple_of(17) {
                (0..4).filter(|v| *v != i).for_each(|v| poser(EV_DEGATS, v, 5.0));
            }
        }
    });
    p.avancer(4000);
    println!("evenements poses par joueur en 10 s : {poses:?}");
    for i in 0..4_u32 {
        for j in (0..4_u32).filter(|j| *j != i) {
            let recus: Vec<_> = p.recus[i as usize].iter().filter(|e| e.de == j).collect();
            let numeros: Vec<_> = recus.iter().map(|e| e.a).collect();
            assert!(numeros.is_sorted_by(|a, b| a < b), "dans l'ordre, une fois");
            let (tirs, degats) = recus.iter().fold((0, 0), |(t, d), e| if e.sorte == EV_TIR { (t + 1, d) } else { (t, d + 1) });
            assert_eq!((tirs, degats), (111, 588), "de {j} chez {i}");
        }
    }
    assert!(p.refus.is_empty(), "{:?}", p.refus);
}

/// Un joueur au client modifie : il n'utilise pas notre noyau, il ecrit ses octets lui-meme.
struct Tricheur(u32);
impl Tricheur {
    fn message(&mut self, canal: Canal, element: &[u8]) -> Vec<u8> {
        self.0 += 1;
        let c = if canal == Canal::Rapide { 1 } else { 2 };
        [&[0x4E, VERSION as u8, c, 1][..], &self.0.to_le_bytes(), element].concat()
    }
    fn evenement(&mut self, e: HnhEvenement) -> Vec<u8> {
        let mots = [e.sorte, e.de, e.vers, e.numero, e.pos[0].to_bits(), e.pos[1].to_bits(), e.pos[2].to_bits(), e.force.to_bits()];
        let octets: Vec<u8> = mots.iter().flat_map(|x| x.to_le_bytes()).chain([e.a, e.b].iter().flat_map(|x| x.to_le_bytes())).collect();
        self.message(Canal::Sur, &[&[18][..], &octets].concat())
    }
    fn etat(&mut self, sorte: u8, e: &HnhEtat) -> Vec<u8> {
        let tete = if sorte == 2 { vec![2, 3, 1] } else { vec![sorte] };
        let nombres = e.pos.iter().chain(&e.vitesse).chain([&e.cap]).chain(&e.vise).flat_map(|x| x.to_le_bytes());
        let mut o: Vec<u8> = tete.into_iter().chain((1_000_000 + self.0).to_le_bytes()).collect();
        o.extend([e.temps_ms, e.drapeaux].iter().flat_map(|x| x.to_le_bytes()).chain(nombres));
        o.extend(e.modele.to_le_bytes().into_iter().chain(e.arme.to_le_bytes()).chain(e.sante.to_le_bytes()).chain(e.armure.to_le_bytes()));
        o.extend(e.vehicule.to_le_bytes().into_iter().chain(e.siege.to_le_bytes()));
        self.message(Canal::Rapide, &o)
    }
    fn vehicule(&mut self, v: &HnhVehicule) -> Vec<u8> {
        let nombres = v.pos.iter().chain(&v.orientation).chain(&v.vitesse).chain(&v.rotation).chain([&v.volant, &v.gaz, &v.frein]);
        let mut o = vec![3];
        // Epoque zero : personne n'a encore conduit cette voiture.
        o.extend((1_000_000 + self.0).to_le_bytes().into_iter().chain([0]).chain(v.temps_ms.to_le_bytes()).chain(v.numero.to_le_bytes()).chain(v.modele.to_le_bytes()));
        o.extend(nombres.flat_map(|x| x.to_le_bytes()).chain(v.moteur.to_le_bytes()).chain(v.caisse.to_le_bytes()));
        o.extend(v.drapeaux.to_le_bytes().into_iter().chain(v.fait_foi.to_le_bytes()));
        self.message(Canal::Rapide, &o)
    }
}

/// Le joueur 1 triche : chez lui, son noyau dit non ; avec des octets ecrits a la main, c'est l'hote qui dit non. Personne ne voit rien.
#[test]
fn triche_refusee() {
    let mut p = Partie::new(3);
    p.tous();
    p.demander(2, 5, -1);
    p.avancer_avec(1500, |p| joue(p, false));
    p.recus.iter_mut().for_each(Vec::clear);
    let vide = HnhEvenement::default();
    let mot = |joueur, reponse, accorde, siege| Mot { siege, joueur, passagers: 3, reponse, accorde }.ecrire();
    let interdits = [
        (HnhEvenement { sorte: EV_MONTER, numero: 5, b: mot(1, true, true, -1), ..vide }, Refus::RESERVE, "s'accorder le volant"),
        (HnhEvenement { sorte: EV_MONTER, numero: 5, b: mot(2, false, false, 0), ..vide }, Refus::RESERVE, "deplacer un autre"),
        (HnhEvenement { sorte: EV_DESCENDRE, vers: TOUS, b: mot(2, false, false, Mot::AUCUN_SIEGE), ..vide }, Refus::RESERVE, "faire descendre un autre"),
        (HnhEvenement { sorte: EV_METEO, vers: TOUS, numero: 9, ..vide }, Refus::RESERVE, "changer le temps"),
        (HnhEvenement { sorte: EV_HEURE, vers: TOUS, numero: 9, ..vide }, Refus::RESERVE, "changer l'heure"),
        (HnhEvenement { sorte: EV_DEPART, vers: TOUS, numero: 2, ..vide }, Refus::RESERVE, "faire partir un autre"),
        (HnhEvenement { sorte: EV_ARRIVEE, vers: TOUS, numero: 1, ..vide }, Refus::RESERVE, "faire arriver quelqu'un"),
        (HnhEvenement { sorte: EV_DEGATS, vers: 1, force: 5.0, ..vide }, Refus::PERSONNE, "se parler a soi-meme"),
        (HnhEvenement { sorte: EV_DEGATS, vers: 2, force: 1001.0, ..vide }, Refus::HORS_BORNES, "frapper trop fort"),
        (HnhEvenement { sorte: EV_DEGATS, vers: 2, force: f32::NAN, ..vide }, Refus::HORS_BORNES, "frapper de rien"),
        (HnhEvenement { sorte: EV_DEGATS, vers: 2, force: -5.0, ..vide }, Refus::HORS_BORNES, "soigner"),
        (HnhEvenement { sorte: EV_TIR, vers: TOUS, pos: [0.0, f32::INFINITY, 0.0], ..vide }, Refus::HORS_BORNES, "viser l'infini"),
        (HnhEvenement { sorte: 14, vers: TOUS, ..vide }, Refus::HORS_BORNES, "une sorte inconnue"),
        (HnhEvenement { sorte: EV_TIR, vers: 7, ..vide }, Refus::HORS_BORNES, "un cinquieme joueur"),
    ];
    let mut t = Tricheur(500_000);
    for (e, voulu, quoi) in interdits {
        let r = p.evenement(1, e).unwrap_err();
        assert!(r == voulu && r.0 < 0, "{quoi} : {r:?}");
        let (l, o) = (p.local(0), t.evenement(HnhEvenement { de: 2, ..e }));
        let _ = p.noyaux[0].recevoir(1, Canal::Sur, &o, l);
    }
    p.avancer_avec(1000, |p| joue(p, false));
    let vus: Vec<_> = p.recus.iter().flatten().collect();
    assert!(vus.is_empty(), "rien ne passe : {vus:?}");
    assert_eq!((p.assis(0), p.assis(3)), (vec![(2, 5, -1)], vec![(2, 5, -1)]), "le conducteur n'a pas bouge");

    // Ce qui passe est signe de sa vraie place, pas de celle qu'il ecrit.
    let (l, o) = (p.local(0), t.evenement(HnhEvenement { sorte: EV_MESSAGE, de: 3, vers: TOUS, a: 77, ..vide }));
    p.noyaux[0].recevoir(1, Canal::Sur, &o, l).unwrap();
    p.avancer(500);
    assert_eq!(p.vus(2, EV_MESSAGE).iter().map(|e| (e.de, e.a)).collect::<Vec<_>>(), [(1, 77)]);

    // Un etat au nom d'un autre, une position infinie, trop de vie : message refuse.
    let ici = HnhEtat { temps_ms: p.commun() as u32, pos: [1.0, 2.0, 3.0], sante: 1000, ..HnhEtat::default() };
    let l = p.local(0);
    let mauvais = [(2, ici), (1, HnhEtat { pos: [f32::NAN; 3], ..ici }), (1, HnhEtat { pos: [60_000.0, 0.0, 0.0], ..ici }), (1, HnhEtat { sante: 1001, ..ici }), (1, HnhEtat { vitesse: [900.0, 0.0, 0.0], ..ici }), (1, HnhEtat { siege: 99, ..ici })];
    for (sorte, e) in mauvais {
        let o = t.etat(sorte, &e);
        assert_eq!(p.noyaux[0].recevoir(1, Canal::Rapide, &o, l).map_err(|r| r.0), Err(Refus::FAUX_MESSAGE), "{e:?}");
    }
    // La voiture d'un autre, ou de personne : ignoree. Le vehicule et le siege ecrits dans son etat : remplaces par la table.
    for numero in [5, 6] {
        let o = t.vehicule(&HnhVehicule { temps_ms: p.commun() as u32, numero, pos: [9.0; 3], ..route(1, p.commun()) });
        p.noyaux[0].recevoir(1, Canal::Rapide, &o, l).unwrap();
    }
    let o = t.etat(1, &HnhEtat { vehicule: 5, siege: -1, temps_ms: p.commun() as u32 + 1, ..ici });
    p.noyaux[0].recevoir(1, Canal::Rapide, &o, l).unwrap();
    p.avancer(400);
    let l = p.local(0);
    assert!(p.noyaux[0].lire_vehicules(l).is_empty());
    let vu = p.noyaux[0].lire_etat(1, l).unwrap();
    assert_eq!((vu.pos, vu.vehicule, vu.siege), ([1.0, 2.0, 3.0], 0, 0));
}

/// Des degats : pas de l'autre bout de la carte, pas plus qu'un joueur ne peut en infliger, pas sans dire ou l'on est.
#[test]
fn degats_bornes() {
    let mut p = Partie::new(4);
    p.tous();
    let degats = |vers, genre: u64, force| HnhEvenement { sorte: EV_DEGATS, vers, force, a: genre << 32 | 1, ..HnhEvenement::default() };
    p.evenement(1, degats(2, GENRE_TIR, 100.0)).unwrap();
    p.avancer(1000);
    assert!(p.vus(2, EV_DEGATS).is_empty(), "invisible, il ne blesse personne");
    // Les joueurs sont a 100 m l'un de l'autre : une balle porte, un coup de poing non.
    p.avancer_avec(1500, |p| joue(p, false));
    p.evenement(1, degats(2, GENRE_COUP, 100.0)).unwrap();
    p.avancer_avec(500, |p| joue(p, false));
    assert!(p.vus(2, EV_DEGATS).is_empty());
    p.evenement(1, degats(2, GENRE_TIR, 100.0)).unwrap();
    p.avancer_avec(500, |p| joue(p, false));
    assert_eq!(p.vus(2, EV_DEGATS).iter().map(|e| (e.de, e.force)).collect::<Vec<_>>(), [(1, 100.0)]);
    for _ in 0..50 {
        p.evenement(1, degats(2, GENRE_TIR, 1000.0)).unwrap();
    }
    p.avancer_avec(3000, |p| joue(p, false));
    let total: f32 = p.vus(2, EV_DEGATS).iter().map(|e| e.force).sum();
    println!("degats demandes 50000, passes {}", total - 100.0);
    assert!((1000.0..=2500.0).contains(&total));
    assert!(p.vus(3, EV_DEGATS).is_empty() && p.vus(0, EV_DEGATS).is_empty(), "adresses a un seul");
    // A plus de 600 m : meme une balle ne porte plus. L'hote le sait tout de suite.
    let l = p.local(0);
    p.noyaux[0].poser_etat(&HnhEtat { pos: [5000.0, 0.0, 0.0], sante: 1000, ..HnhEtat::default() }, l).unwrap();
    assert_eq!(p.evenement(0, degats(2, GENRE_TIR, 100.0)), Err(Refus::TROP_LOIN));
}

/// Inonder l'hote : le debit est borne, et les autres n'en souffrent pas.
#[test]
fn inondation() {
    let mut p = Partie::new(8);
    p.tous();
    let refuses = (0..1000).filter(|_| p.evenement(1, HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, ..HnhEvenement::default() }) == Err(Refus::TROP_SOUVENT)).count();
    assert_eq!(refuses, 600, "400 d'un coup, pas un de plus");
    p.avancer(1000);
    p.recus.iter_mut().for_each(Vec::clear);
    let mut t = Tricheur(500_000);
    let mut passes = 0;
    for _ in 0..5000 {
        let (l, o) = (p.local(0), t.evenement(HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, a: 1, ..HnhEvenement::default() }));
        passes += usize::from(p.noyaux[0].recevoir(1, Canal::Sur, &o, l).is_ok());
    }
    println!("5000 messages d'un coup, {passes} passes");
    assert!(passes <= 480);
    p.avancer(1000);
    for i in [2, 3] {
        p.evenement(i, HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, a: 2, ..HnhEvenement::default() }).unwrap();
    }
    p.avancer(2000);
    assert_eq!(p.vus(0, EV_MESSAGE).iter().filter(|e| e.a == 2).count(), 2);
    assert_eq!(p.vus(3, EV_MESSAGE).iter().filter(|e| e.a == 2).count(), 1);
}

/// Chaque demande de siege fait repondre le jeu de l'hote. En boucle, elle lui prendrait tous ses messages : plus un tir, plus un coup de lui.
#[test]
fn demandes_en_boucle() {
    let mut p = Partie::new(9);
    p.tous();
    let mut t = Tricheur(500_000);
    p.avancer_avec(5000, |p| {
        if p.t.is_multiple_of(5) {
            let (l, o) = (p.local(0), t.evenement(demande(1, 5, (p.t / 5 % 14) as i32)));
            let _ = p.noyaux[0].recevoir(1, Canal::Sur, &o, l);
        }
        if p.t.is_multiple_of(250) {
            p.demander(2, 6, (p.t / 250 % 2) as i32); // le menu, au plus vite
        }
    });
    // Un paquet sur cinq se perd et repart 200 ms plus tard : laisser arriver ce qui est encore en route avant de compter.
    p.avancer(3000);
    let de = |j| p.vus(0, EV_MONTER).iter().filter(|e| e.de == j).count();
    println!("1000 demandes en boucle : {} arrivent au jeu de l'hote ; 20 du menu : {}", de(1), de(2));
    assert!(de(1) <= 46 && de(2) >= 19);
    let tir = HnhEvenement { sorte: EV_TIR, vers: TOUS, ..HnhEvenement::default() };
    assert_eq!((0..390).filter(|_| p.evenement(0, tir).is_ok()).count(), 390, "l'hote a garde ses messages");
}

/// Le menu Pause arrete les scripts : ce jeu ne lit plus rien pendant que les autres se battent. Les vieux tirs s'en vont ; l'heure, les
/// sieges et les messages l'attendent.
#[test]
fn deux_minutes_en_pause() {
    let mut p = Partie::new(23);
    p.perte = 5;
    p.tous();
    p.demander(2, 12, -1);
    p.demander(1, 12, 0);
    p.avancer_avec(2000, |p| joue(p, true));
    let voiture = |p: &Partie, i: usize| p.noyaux[i].lire_vehicules(p.local(i)).into_iter().find(|v| v.numero == 12).expect("sa voiture est la");
    p.recus[2].clear();
    p.pause = Some(2);
    let arret = route(2, p.commun()).pos;
    p.avancer(5000);
    let garee = [0, 1, 3].map(|i| voiture(&p, i).pos);
    let debut = p.t;
    p.avancer_avec(120_000, |p| {
        joue(p, true);
        let t = p.t - debut;
        for i in [0, 1, 3] {
            if t.is_multiple_of(6) {
                p.evenement(i, HnhEvenement { sorte: EV_TIR, vers: TOUS, a: t | GENRE_TIR << 32, ..HnhEvenement::default() }).unwrap();
            }
        }
        if t.is_multiple_of(10_000) {
            p.evenement(0, HnhEvenement { sorte: EV_HEURE, vers: TOUS, a: t, ..HnhEvenement::default() }).unwrap();
            p.evenement(1, HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, a: t, ..HnhEvenement::default() }).unwrap();
            p.demander(3, 20 + (t / 10_000) as u32, -1);
        }
    });
    for (i, pos) in [0, 1, 3].into_iter().zip(garee) {
        let l = p.local(i);
        assert!(p.noyaux[i].lire_etat(2, l).is_none() && p.noyaux[i].presents() == 0b1111, "on ne le voit plus, sa place est gardee");
        let v = voiture(&p, i);
        assert!((v.fait_foi, v.vitesse, v.pos) == (2, [0.0; 3], pos) && ecart(pos, arret) < 12.0, "son passager attend dans la voiture arretee");
    }
    p.pause = None;
    p.avancer_avec(1500, |p| joue(p, true));
    println!("60 000 tirs pendant la pause ; {} evenements au retour", p.recus[2].len());
    assert!(p.recus[2].len() < 9000);
    for sorte in [EV_HEURE, EV_MESSAGE] {
        assert_eq!(p.vus(2, sorte).iter().map(|e| e.a).collect::<Vec<_>>(), (1..=12).map(|n| n * 10_000).collect::<Vec<_>>());
    }
    assert_eq!(p.vus(2, EV_MONTER).iter().map(|e| e.numero).collect::<Vec<_>>(), (21..=32).collect::<Vec<_>>());
    assert_eq!(p.assis(2), [(1, 12, 0), (3, 32, -1)]);
    for j in [0, 1, 3] {
        let v = voiture(&p, j);
        assert!(ecart(v.pos, route(2, f64::from(v.temps_ms)).pos) < 0.5, "elle repart avec lui");
        let (moi, lui) = (p.local(2), p.local(j));
        assert!(p.noyaux[2].lire_etat(j as u32, moi).is_some() && p.noyaux[j].lire_etat(2, lui).is_some(), "ils se revoient");
    }
    assert!(p.refus.is_empty(), "{:?}", p.refus);
}

/// Dater ses etats du passe ou du futur ne rend pas invisible ; et qui l'est tout de meme ne blesse personne.
#[test]
fn personne_ne_se_cache_dans_le_temps() {
    for decale in [-1500_i64, -900, -250, 0, 250] {
        let mut p = Partie::new(6);
        p.tous();
        let mut t = Tricheur(500_000);
        let (mut vus, mut lus) = (0, 0);
        p.avancer_avec(4000, |p| {
            if p.t.is_multiple_of(33) {
                let c = p.commun();
                let e = |pos| HnhEtat { temps_ms: (c as i64 + decale) as u32, pos, sante: 1000, ..HnhEtat::default() };
                let (l, o) = (p.local(0), t.etat(1, &e(marche(1, c).0)));
                p.noyaux[0].poser_etat(&e([0.0; 3]), l).unwrap();
                p.noyaux[0].recevoir(1, Canal::Rapide, &o, l).ok();
                lus += 1;
                vus += usize::from(p.noyaux[0].lire_etat(1, l).is_some_and(|e| f64::from(e.temps_ms) <= c));
                if lus == 60 {
                    p.evenement(1, HnhEvenement { sorte: EV_DEGATS, vers: 0, force: 50.0, a: GENRE_TIR << 32, ..HnhEvenement::default() }).unwrap();
                }
            }
        });
        let blesse = !p.vus(0, EV_DEGATS).is_empty();
        println!("decale de {decale} ms : vu {vus} fois sur {lus}, blesse {blesse}");
        assert!(if decale < -1000 { vus == 0 && !blesse } else { vus * 100 >= lus * 95 && blesse });
    }
}

#[test]
fn cent_mille_messages_au_hasard() {
    let mut p = Partie::new(1);
    p.tous();
    p.avancer_avec(500, |p| joue(p, true));
    // Des vrais messages, abimes, et des octets purement au hasard.
    let mut vrais = Vec::new();
    for i in 0..4 {
        for _ in 0..40 {
            p.t += 5;
            joue(&mut p, true);
            let c = p.commun();
            let l = p.local(i);
            p.noyaux[i].poser_etat(&HnhEtat { pos: marche(i, c).0, ..HnhEtat::default() }, l).unwrap();
            p.evenement(i, HnhEvenement { sorte: EV_MESSAGE, vers: TOUS, ..HnhEvenement::default() }).ok();
            vrais.extend(p.noyaux[i].a_envoyer(l));
        }
    }
    assert!(vrais.len() > 100);
    let (mut acceptes, mut refuses) = (0, 0);
    for n in 0..100_000_u64 {
        let h = &mut p.hasard;
        let mut octets;
        let mut canal = if h.sous(2) == 0 { Canal::Rapide } else { Canal::Sur };
        if n % 4 == 0 {
            octets = (0..h.sous(1300)).map(|_| h.suivant() as u8).collect::<Vec<_>>();
            if n % 8 == 0 && octets.len() > 4 {
                octets[..4].copy_from_slice(&[0x4E, VERSION as u8, if canal == Canal::Rapide { 1 } else { 2 }, h.suivant() as u8 % 12]);
            }
        } else {
            let v = &vrais[h.sous(vrais.len() as u64) as usize];
            (octets, canal) = (v.octets.clone(), v.canal);
            for _ in 0..h.sous(4) {
                let i = h.sous(octets.len() as u64) as usize;
                octets[i] = h.suivant() as u8;
            }
            if h.sous(8) == 0 {
                octets.truncate(h.sous(octets.len() as u64) as usize);
            }
        }
        let vers = h.sous(4) as usize;
        // Une liaison ouverte presque toujours : c'est le contenu qu'on eprouve, pas la seule porte d'entree.
        let de = match (vers, h.sous(50)) {
            (_, 0) => 4,
            (0, x) => 1 + x as u32 % 3,
            _ => 0,
        };
        p.t += 10;
        let l = p.local(vers);
        match p.noyaux[vers].recevoir(de, canal, &octets, l) {
            Ok(()) => acceptes += 1,
            Err(_) => refuses += 1,
        }
        if n % 16 == 0 {
            for i in 0..4 {
                let l = p.local(i);
                p.noyaux[i].a_envoyer(l);
                for j in 0..5 {
                    if let Some(e) = p.noyaux[i].lire_etat(j, l) {
                        assert!(e.pos.iter().chain(&e.vitesse).all(|x| x.is_finite()) && e.sante <= 1000);
                    }
                }
                let v = p.noyaux[i].lire_vehicules(l);
                assert!(v.len() <= VEHICULES && v.iter().all(|v| v.pos.iter().chain(&v.orientation).all(|x| x.is_finite())));
                while p.noyaux[i].evenement().is_some() {}
            }
        }
    }
    println!("acceptes {acceptes}, refuses {refuses}");
    assert!(refuses > 30_000 && acceptes > 1_000);
}
