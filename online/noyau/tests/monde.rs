// SPDX-License-Identifier: GPL-3.0-or-later
//! Le monde partage a quatre, sans le jeu ni le reseau : une foule qui suit des chemins connus d'avance, et ce que chacun en voit.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use hnh_noyau::*;

/// La taille de chaque sorte d'element, comptee ici a part du code : l'essai lit les messages comme un inconnu.
const TAILLES: [(u8, usize); 15] =
    [(1, 77), (2, 79), (3, 97), (4, 5), (5, 13), (6, 9), (7, 3), (8, 22), (9, 26), (10, 12), (16, 43), (17, 6), (18, 49), (19, 20), (20, 4)];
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
    ou: [[f64; 3]; 4],
    drapeaux: [u32; 4],
    /// Ce jeu ne pose plus rien.
    pause: [bool; 4],
    /// Qui decrit une foule, et combien d'entites elle compte.
    foules: [usize; 4],
    /// Entre deux listes du jeu.
    pas: u64,
    /// Octets partis, tous confondus puis pour la foule seule.
    octets: [[u64; 4]; 4],
    octets_foule: [[u64; 4]; 4],
    recus: [Vec<HnhEvenement>; 4],
    /// Quand l'hote a dit pour la derniere fois chaque entite a l'invite 1, et le plus long silence sur une entite qu'il lui montre.
    dites: BTreeMap<u16, u64>,
    silence: u64,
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
            ou: [[0.0, 0.0, 3.0], [12.0, 0.0, 3.0], [0.0, 12.0, 3.0], [12.0, 12.0, 3.0]],
            drapeaux: [VIVANT; 4],
            pause: [false; 4],
            foules: [90; 4],
            pas: 125,
            octets: [[0; 4]; 4],
            octets_foule: [[0; 4]; 4],
            recus: std::array::from_fn(|_| Vec::new()),
            dites: BTreeMap::new(),
            silence: 0,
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
        for i in (0..4).filter(|i| self.relies[*i] && !self.pause[*i]) {
            let l = self.ici(i);
            if self.t.is_multiple_of(33) {
                let e = HnhEtat { drapeaux: self.drapeaux[i], pos: self.ou[i].map(|x| x as f32), modele: 7, sante: 1000, ..HnhEtat::default() };
                self.noyaux[i].poser_etat(&e, l).unwrap();
            }
            // Le jeu decrit sa foule si quelqu'un en depend, d'apres ce que la bibliotheque lui dit.
            if self.t.is_multiple_of(self.pas) && (0..4).any(|p| p != i && self.maitre(i, p) == i as u32) {
                let liste: Vec<_> = foule(i, self.ou[i], c, self.foules[i]).into_iter().map(|e| (e, l)).collect();
                self.noyaux[i].poser_monde(&liste).unwrap();
            }
        }
    }
    fn poster(&mut self, de: usize, e: Envoi) {
        let vers = e.vers as usize;
        self.octets[de][vers] += e.octets.len() as u64;
        for (sorte, reste) in elements(&e.octets) {
            if NEUFS.contains(&sorte) {
                self.octets_foule[de][vers] += TAILLES.iter().find(|t| t.0 == sorte).unwrap().1 as u64;
            }
            if (de, vers) == (0, 1) && (8..=10).contains(&sorte) {
                let avant = self.dites.insert(u16::from_le_bytes([reste[0], reste[1]]), self.t);
                self.silence = self.silence.max(avant.map_or(0, |a| self.t - a));
            } else if (de, vers, sorte) == (0, 1, 20) {
                self.dites.remove(&u16::from_le_bytes([reste[1], reste[2]]));
            }
        }
        if !self.relies[vers] {
            return;
        }
        let mut arrive = self.t + self.trajet.0 + self.alea(self.trajet.1.max(1)) + self.file[de];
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
            let (mut la, reste): (Vec<Vol>, Vec<Vol>) = std::mem::take(&mut self.vols).into_iter().partition(|v| v.arrive <= t);
            self.vols = reste;
            la.sort_by_key(|v| v.arrive);
            for v in la {
                let l = self.ici(v.vers);
                self.noyaux[v.vers].recevoir(v.de as u32, v.canal, &v.octets, l).unwrap();
            }
            chaque(self);
            self.jouer();
            if t.is_multiple_of(5) {
                for i in (0..4).filter(|i| self.relies[*i]).collect::<Vec<_>>() {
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
        self.silence = 0;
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
            assert!(*r.lus.iter().min().unwrap() >= 44 && *r.lus.iter().max().unwrap() <= 48, "48 au plus, et presque toujours : {:?}", (r.lus.iter().min(), r.lus.iter().max()));
            assert!(retard < 500.0 && r.clignote == 0, "{retard} {}", r.clignote);
        }
    }
    println!("six graines : 99 % des voitures a moins de {:.2} m, des passants a moins de {:.2} m", pires[0], pires[1]);
    assert!(pires[0] < 1.0 && pires[1] < 0.3, "{pires:?}");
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
    for (file, frein, budget) in [(0, 0, 5000.0), (180, 1, 2500.0), (500, 2, 1000.0), (1500, 3, 0.0)] {
        let mut v = Ville::nouvelle(9, 4);
        v.perte = 0;
        v.avancer(8000);
        v.file[0] = file;
        v.avancer(8000);
        let etats = v.noyaux[1].lire_etat(0, v.ici(1)).is_some();
        let (tout, foule) = v.compter(20_000);
        let lus = v.vue(1).len();
        println!("file {file} ms, frein {} : foule {:.0} o/s par invite (au plus {budget}), {lus} entites, chacune dite toutes les {} ms au pire, en tout {:.0} o/s", v.noyaux[0].freins() >> 2 & 3, foule[0][1], v.silence, tout[0][1]);
        assert!(frein == 3 || v.silence <= 1100, "tout le monde au moins une fois par seconde : {}", v.silence);
        assert_eq!(v.noyaux[0].freins(), frein * 0b0101_0100, "{:08b}", v.noyaux[0].freins());
        assert!(etats && (1..4).all(|i| foule[0][i] <= budget * 1.03 + 10.0), "{foule:?}");
        assert!(frein == 3 || (1..4).all(|i| foule[0][i] > budget * 0.5) && lus >= 8, "{foule:?} {lus}");
        // La ligne redevient libre : la foule revient toute seule.
        v.file[0] = 0;
        v.avancer(45_000);
        assert!(v.noyaux[0].freins() == 0 && (1..4).all(|i| v.vue(i).len() >= 44), "{:08b} {}", v.noyaux[0].freins(), v.vue(1).len());
    }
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

/// Un message ecrit a la main : ce que notre code n'enverrait jamais.
fn brut(canal: Canal, ordre: u32, elements: &[Vec<u8>]) -> Vec<u8> {
    let mut m = vec![0x4E, 1, if canal == Canal::Sur { 2 } else { 1 }, elements.len() as u8];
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
            m[..4].copy_from_slice(&[0x4E, 1, 1 + (k % 4 / 2) as u8, 1 + (k % 3) as u8]);
            m[8] = [7, 8, 9, 10, 19, 20][k as usize % 6];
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
    let (bonne, longue) = (foule(0, v.ou[0], c, 96), foule(0, v.ou[0], c, 97));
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
