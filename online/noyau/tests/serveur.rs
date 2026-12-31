// SPDX-License-Identifier: GPL-3.0-or-later
//! La partie se comporte comme un serveur : meme debit pour tous, un seul proprietaire par voiture, un budget commun, et l'hote n'est qu'un
//! joueur de plus : elle continue sans lui. Trois ou quatre noyaux, chacun a ses images par seconde, relies par un faux reseau : route, gigue,
//! pertes, file d'attente, et l'hote qui change.

use std::collections::BTreeMap;

use hnh_noyau::*;

struct Vol {
    arrive: u64,
    de: usize,
    vers: usize,
    canal: Canal,
    octets: Vec<u8>,
}

/// Une voiture dans un cercle de 80 m, qui monte et descend de quatre metres trois fois par tour, a 25 m/s.
const RAYON: f64 = 80.0;
const ALLURE: f64 = 25.0;
fn quat_puis(q: [f64; 4], p: [f64; 4]) -> [f64; 4] {
    let ([i, j, l, r], [a, b, c, w]) = (q, p);
    [w * i + a * r + b * l - c * j, w * j - a * l + b * r + c * i, w * l + a * j - b * i + c * r, w * r - a * i - b * j - c * l]
}
/// `complet` : son jeu dit toute sa rotation. Sinon il n'en dit que le lacet, comme le menu d'aujourd'hui.
fn route(i: usize, commun: f64, complet: bool) -> HnhVehicule {
    let (w, a) = (ALLURE / RAYON, commun / 1000.0 * ALLURE / RAYON + i as f64);
    let (vz, cap) = (12.0 * w * (3.0 * a).cos(), a + std::f64::consts::FRAC_PI_2);
    let pente = (vz / ALLURE).atan();
    let bascule = -36.0 * w * w * (3.0 * a).sin() / ALLURE / (1.0 + (vz / ALLURE).powi(2));
    // Le nez monte : d'abord autour de sa droite, ensuite le cap.
    let droite = [(cap - std::f64::consts::FRAC_PI_2).cos(), (cap - std::f64::consts::FRAC_PI_2).sin()];
    let c = cap - std::f64::consts::FRAC_PI_2;
    let q = quat_puis([(pente / 2.0).sin(), 0.0, 0.0, (pente / 2.0).cos()], [0.0, 0.0, (c / 2.0).sin(), (c / 2.0).cos()]);
    HnhVehicule {
        numero: numero(i),
        modele: 0xC0DE + i as u64,
        pos: [500.0 * i as f64 + RAYON * a.cos(), RAYON * a.sin(), 20.0 + 4.0 * (3.0 * a).sin()].map(|x| x as f32),
        orientation: q.map(|x| x as f32),
        vitesse: [-ALLURE * a.sin(), ALLURE * a.cos(), vz].map(|x| x as f32),
        rotation: [if complet { droite[0] * bascule } else { 0.0 }, if complet { droite[1] * bascule } else { 0.0 }, w].map(|x| x as f32),
        gaz: 0.5,
        moteur: 1000,
        caisse: 1000,
        drapeaux: 1,
        ..HnhVehicule::default()
    }
}
/// La voiture de cette place : un numero a elle, comme le menu les choisit.
fn numero(i: usize) -> u32 {
    if i == 0 { 4 } else { i as u32 }
}
fn ecart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}
/// De combien de degres ces deux orientations different.
fn degres(q: [f32; 4], p: [f32; 4]) -> f32 {
    let d = q.iter().zip(&p).map(|(a, b)| a * b).sum::<f32>().abs().min(1.0);
    2.0 * d.acos().to_degrees()
}
fn part(v: &mut [f32], p: f64) -> f32 {
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f64 * p) as usize]
}

struct Soiree {
    n: usize,
    t: u64,
    noyaux: Vec<Noyau>,
    vols: Vec<Vol>,
    dernier_sur: [[u64; 4]; 4],
    graine: u64,
    perte: u64,
    /// L'aller-retour de chaque invite jusqu'a l'hote, puis la gigue d'un trajet.
    ping: [u64; 4],
    gigue: u64,
    /// Ce que la ligne de l'hote fait attendre en plus.
    file: u64,
    /// Le temps d'une image de chaque PC, et la prochaine.
    image: [f64; 4],
    prochaine: [f64; 4],
    /// Le jeu de ce PC ne fait plus rien : ni poser, ni lire. Son reseau tourne toujours.
    fige: [bool; 4],
    recus: Vec<Vec<(u64, HnhEvenement)>>,
    /// Ce que chaque joueur conduit ; 0 : a pied. Ou il marche.
    conduit: [u32; 4],
    ou: [[f32; 3]; 4],
    /// Le jeu de l'hote : qui est assis ou. Il repond aux demandes a sa prochaine image, comme `Registre` dans le menu.
    sieges: BTreeMap<(u32, i32), u32>,
    complet: bool,
    /// Tous en file sur le meme cercle, a dix metres l'un de l'autre, au lieu de cercles a 500 m.
    ensemble: bool,
    /// La place de l'hote, ceux dont le PC tourne, et ceux qui lui sont relies.
    chef: usize,
    la: [bool; 4],
    relie: [bool; 4],
    /// L'hote a change : quand chacun l'apprend, puis quand il est relie au neuf.
    apprend: [u64; 4],
    se_relie: [u64; 4],
    /// Ce que le canal sur a porte, de qui a qui : au calme, rien. Puis les deux canaux.
    surs: [[u64; 4]; 4],
    octets: [[u64; 4]; 4],
}

impl Soiree {
    fn nouvelle(graine: u64, n: usize) -> Self {
        let mut s = Self {
            n,
            t: 0,
            noyaux: (0..n).map(|i| if i == 0 { Noyau::hote(DECALE[0]) } else { Noyau::invite(DECALE[i]) }).collect(),
            vols: Vec::new(),
            dernier_sur: [[0; 4]; 4],
            graine,
            perte: 0,
            ping: [0, 45, 80, 110],
            gigue: 8,
            file: 0,
            image: [16.7, 16.7, 40.0, 11.1],
            prochaine: [0.0, 5.0, 11.0, 3.0],
            fige: [false; 4],
            recus: (0..n).map(|_| Vec::new()).collect(),
            conduit: [0; 4],
            ou: std::array::from_fn(|i| [3.0 * i as f32, 0.0, 3.0]),
            sieges: BTreeMap::new(),
            complet: true,
            ensemble: false,
            chef: 0,
            la: std::array::from_fn(|i| i < n),
            relie: [true; 4],
            apprend: [0; 4],
            se_relie: [0; 4],
            surs: [[0; 4]; 4],
            octets: [[0; 4]; 4],
        };
        (1..n).for_each(|i| s.noyaux[0].arrivee(i as u32, DECALE[0]));
        s.avancer(2000);
        assert!(s.noyaux.iter().all(|x| x.presents() == (1 << n) - 1), "tout le monde est la");
        s
    }
    fn ici(&self, i: usize) -> u64 {
        self.t + DECALE[i]
    }
    fn commun(&self) -> f64 {
        self.t as f64 + 1000.0
    }
    fn sous(&mut self, n: u64) -> u64 {
        self.graine = self.graine.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.graine >> 33) % n
    }
    fn avancer(&mut self, ms: u64) {
        self.avancer_avec(ms, |_| {});
    }
    /// `regarder` : une fois par milliseconde, apres tout le reste.
    fn avancer_avec(&mut self, ms: u64, mut regarder: impl FnMut(&mut Self)) {
        for _ in 0..ms {
            self.t += 1;
            let t = self.t;
            let (mut la, reste): (Vec<_>, Vec<_>) = std::mem::take(&mut self.vols).into_iter().partition(|v| v.arrive <= t);
            self.vols = reste;
            la.sort_by_key(|v| v.arrive);
            for v in la {
                let ici = self.ici(v.vers);
                // Un invite n'a qu'une liaison, celle de l'hote : la premiere, quelle que soit la place de l'hote.
                let de = if v.vers == self.chef { v.de as u32 } else { 0 };
                let r = self.noyaux[v.vers].recevoir(de, v.canal, &v.octets, ici);
                assert!(r.is_ok() || r == Err(Refus::PAS_RELIE), "{} vers {} : {r:?}", v.de, v.vers);
            }
            for i in (0..self.n).filter(|i| self.la[*i]).collect::<Vec<_>>() {
                self.suivre_l_hote(i);
                if self.t as f64 >= self.prochaine[i] {
                    self.prochaine[i] += self.image[i];
                    if !self.fige[i] { self.jouer(i); }
                }
            }
            if t.is_multiple_of(5) {
                for de in (0..self.n).filter(|i| self.la[*i]).collect::<Vec<_>>() {
                    let ici = self.ici(de);
                    for e in self.noyaux[de].a_envoyer(ici) { self.poster(de, e); }
                }
            }
            regarder(self);
        }
    }
    /// L'hote decrit la foule de sa rue huit fois par seconde, si quelqu'un la regarde.
    fn decrire_la_rue(&mut self) {
        if !self.t.is_multiple_of(125) || self.fige[0] { return; }
        let (ici, c) = (self.ici(0), self.commun());
        self.noyaux[0].poser_monde(&rue(c).into_iter().map(|e| (e, ici)).collect::<Vec<_>>()).unwrap();
    }
    /// Ou est la voiture de ce joueur a cette heure.
    fn sur_sa_route(&self, i: usize, commun: f64) -> HnhVehicule {
        if !self.ensemble { return route(i, commun, self.complet); }
        HnhVehicule { modele: 0xC0DE + i as u64, ..route(0, commun - i as f64 * 400.0, self.complet) }
    }
    /// Une image du jeu de ce PC.
    fn jouer(&mut self, i: usize) {
        let (ici, commun) = (self.ici(i), self.commun());
        while let Some(e) = self.noyaux[i].evenement() {
            self.recus[i].push((self.t, e));
            if i == self.chef { self.decider(e); }
        }
        let auto = (self.conduit[i] != 0).then(|| HnhVehicule { numero: self.conduit[i], ..self.sur_sa_route(i, commun) });
        let (pos, vitesse) = auto.map_or((self.ou[i], [0.0; 3]), |v| (v.pos, v.vitesse));
        let etat = HnhEtat { drapeaux: VIVANT, pos, vitesse, modele: 7 + i as u64, sante: 1000, ..HnhEtat::default() };
        self.noyaux[i].poser_etat(&etat, ici).unwrap();
        if let Some(v) = auto { self.noyaux[i].poser_vehicule(&v, ici).unwrap(); }
    }
    fn decider(&mut self, e: HnhEvenement) {
        match (e.sorte, Mot::lire(e.b)) {
            (EV_DESCENDRE | EV_DEPART, _) => self.sieges.retain(|_, j| *j != e.de),
            // Le reseau a repondu a sa place pendant qu'il etait fige : il l'apprend ici.
            (EV_MONTER, Some(m)) if m.reponse => {
                self.sieges.retain(|_, j| *j != m.joueur);
                self.sieges.insert((e.numero, m.siege), m.joueur);
            }
            (EV_MONTER, Some(m)) => self.accorder(m.joueur, e.numero, m.siege, e.a, e.pos),
            _ => {}
        }
    }
    fn accorder(&mut self, joueur: u32, numero: u32, siege: i32, a: u64, pos: [f32; 3]) {
        let accorde = self.sieges.get(&(numero, siege)).is_none_or(|j| *j == joueur);
        if accorde {
            self.sieges.retain(|_, j| *j != joueur);
            self.sieges.insert((numero, siege), joueur);
        }
        let b = Mot { siege, joueur, passagers: 3, reponse: true, accorde }.ecrire();
        self.noyaux[self.chef].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: if accorde { TOUS } else { joueur }, numero, a, pos, b, ..HnhEvenement::default() }).unwrap();
    }
    fn demander(&mut self, i: usize, numero: u32, siege: i32, pos: [f32; 3]) {
        let a = 0xC0DE + if (1..4).contains(&numero) { u64::from(numero) } else { 0 };
        if i == self.chef { return self.accorder(i as u32, numero, siege, a, pos); }
        let b = Mot { siege, joueur: i as u32, passagers: 3, reponse: false, accorde: false }.ecrire();
        self.noyaux[i].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: 0, numero, a, pos, b, ..HnhEvenement::default() }).unwrap();
    }
    fn descendre(&mut self, i: usize, numero: u32) {
        let siege = self.sieges.iter().find(|(k, j)| **j == i as u32 && k.0 == numero).map_or(-1, |(k, _)| k.1);
        let b = Mot { siege, joueur: i as u32, passagers: 3, reponse: false, accorde: false }.ecrire();
        self.noyaux[i].poser_evenement(&HnhEvenement { sorte: EV_DESCENDRE, vers: TOUS, numero, b, ..HnhEvenement::default() }).unwrap();
        self.sieges.retain(|_, j| *j != i as u32);
        self.conduit[i] = 0;
    }
    fn tous_au_volant(&mut self) {
        let c = self.commun();
        for i in 0..self.n {
            self.demander(i, numero(i), -1, self.sur_sa_route(i, c).pos);
        }
        self.avancer(400);
        (0..self.n).for_each(|i| self.conduit[i] = numero(i));
        self.avancer(4000);
    }
    /// L'hote s'en va ou meurt (`il_reste` : il a passe la main, il joue encore), et la partie continue chez `neuf`. Rien de ce qui etait en route
    /// n'arrive : c'est le pire cas. Chacun l'apprend a son heure, puis se relie.
    fn changer_d_hote(&mut self, neuf: usize, il_reste: bool) {
        self.la[self.chef] = il_reste;
        self.vols.clear();
        (self.dernier_sur, self.relie, self.chef) = ([[0; 4]; 4], [false; 4], neuf);
        let ici = self.ici(neuf);
        assert!(self.noyaux[neuf].prendre_la_suite(ici));
        self.noyaux[neuf].attendre(self.la, ici);
        for i in (0..self.n).filter(|i| *i != neuf && self.la[*i]) { (self.apprend[i], self.se_relie[i]) = (self.t + 20 + 35 * i as u64, 0); }
        (self.apprend[neuf], self.se_relie[neuf]) = (0, 0);
    }
    fn suivre_l_hote(&mut self, i: usize) {
        let (ici, chez_lui) = (self.ici(i), self.ici(self.chef));
        if self.apprend[i] == self.t {
            assert!(self.noyaux[i].suivre(self.chef as u32, ici));
            self.se_relie[i] = self.t + self.ping[i] + 40;
        } else if self.se_relie[i] == self.t {
            self.noyaux[self.chef].retrouver(i as u32, chez_lui);
            self.noyaux[i].relier(ici);
            self.relie[i] = true;
        }
    }
    /// Quelqu'un entre a une place libre : il ne sait rien.
    fn entrer(&mut self, i: usize) {
        let (ici, chez_lui) = (self.ici(i), self.ici(self.chef));
        (self.la[i], self.relie[i], self.dernier_sur[i], self.dernier_sur[self.chef][i]) = (true, true, [0; 4], 0);
        self.vols.retain(|v| v.de != i && v.vers != i);
        (self.noyaux[i], self.recus[i], self.conduit[i]) = (Noyau::invite(ici), Vec::new(), 0);
        self.noyaux[self.chef].arrivee(i as u32, chez_lui);
    }
    fn couper(&mut self, i: usize) {
        self.vols.retain(|v| v.de != i && v.vers != i);
        let (h, l) = (self.ici(self.chef), self.ici(i));
        self.noyaux[self.chef].depart(i as u32, h);
        self.noyaux[i].depart(0, l);
    }
    fn poster(&mut self, de: usize, e: Envoi) {
        let vers = if de == self.chef { e.vers as usize } else { self.chef };
        if !self.relie[if de == self.chef { vers } else { de }] {
            assert!(de != self.chef, "l'hote n'ecrit pas a qui ne lui est pas relie");
            return;
        }
        if e.canal == Canal::Sur { self.surs[de][vers] += e.octets.len() as u64; }
        self.octets[de][vers] += e.octets.len() as u64;
        let mut arrive = self.t + self.ping[de.max(vers)] / 2 + self.sous(self.gigue + 1) + if de == 0 { self.file } else { 0 };
        if e.canal == Canal::Sur {
            // Perdu : renvoye un aller-retour plus tard ; toujours dans l'ordre.
            while self.sous(100) < self.perte { arrive += self.ping[de.max(vers)] + 30; }
            arrive = arrive.max(self.dernier_sur[de][vers]);
            self.dernier_sur[de][vers] = arrive;
        } else if self.sous(100) < self.perte {
            return;
        }
        self.vols.push(Vol { arrive, de, vers, canal: e.canal, octets: e.octets });
    }
    /// Une valeur du journal de cette place ; `None` : elle n'y est pas.
    fn journal(&mut self, i: usize) -> BTreeMap<String, f64> {
        let ici = self.ici(i);
        let texte = self.noyaux[i].journal(ici);
        assert!(texte.is_empty() || texte.starts_with("hnh_serveur1170 "), "{texte}");
        texte.split_whitespace().skip(1).map(|m| m.split_once('=').unwrap()).map(|(c, v)| (c.to_string(), v.parse().unwrap())).collect()
    }
    fn auto(&self, i: usize, numero: u32) -> Option<HnhVehicule> {
        self.noyaux[i].lire_vehicules(self.ici(i)).into_iter().find(|v| v.numero == numero)
    }
}
const DECALE: [u64; 4] = [5_000, 1_234_567, 77, 1_700_000_000_000];

// ---- 1. le budget commun et la foule que chacun montre

#[test]
fn le_plus_petit_pc_decide_pour_toute_la_rue() {
    let [haut, moyen, bas] = [[40, 24, 20, 8], [24, 12, 16, 4], [16, 8, 10, 2]].map(|b| HnhBudget { pietons: b[0], roulent: b[1], garees: b[2], betes: b[3] });
    let mut s = Soiree::nouvelle(1, 4);
    s.perte = 5;
    let lire = |s: &Soiree| (0..4).map(|i| s.noyaux[i].budget(s.ici(i)).unwrap()).collect::<Vec<_>>();
    s.noyaux[0].dire_budget(haut);
    s.avancer(1500);
    assert_eq!(lire(&s), [(0, haut), (2, haut), (2, haut), (2, haut)], "l'hote seul l'a dit : les autres le suivent, lui n'attend personne");
    s.noyaux[1].dire_budget(bas);
    s.noyaux[3].dire_budget(moyen);
    s.noyaux[2].dire_budget(haut);
    s.avancer(1500);
    assert_eq!(lire(&s), [(4, bas); 4]);
    // Le PC le plus faible se tait : son jeu charge. Deux secondes plus tard il ne compte plus, chez personne.
    s.fige[1] = true;
    s.avancer(1800);
    assert_eq!(lire(&s)[0], (4, bas), "un accroc ne change rien");
    s.avancer(700);
    assert!([0, 2, 3].iter().all(|i| lire(&s)[*i] == (3, moyen)), "{:?}", lire(&s));
    s.fige[1] = false;
    s.avancer(600);
    assert_eq!(lire(&s), [(4, bas); 4]);
    // Il part : pareil, tout de suite. Il revient : son budget aussi, sans que son jeu le redise.
    s.couper(1);
    s.avancer(300);
    assert!([0, 2, 3].iter().all(|i| lire2(&s, *i) == Some((3, moyen))));
    assert_eq!(s.noyaux[1].budget(s.ici(1)), None, "il n'est plus en ligne");
    let ici = s.ici(0);
    s.noyaux[0].arrivee(1, ici);
    s.dernier_sur[0][1] = 0;
    s.noyaux[1] = Noyau::invite(s.ici(1));
    s.noyaux[1].dire_budget(bas);
    s.avancer(2500);
    assert_eq!(lire(&s), [(4, bas); 4]);
    // L'un s'en va a l'autre bout de la ville : il n'est plus dans la meme rue, son budget ne regarde que lui.
    s.ou[1] = [4000.0, 0.0, 3.0];
    s.avancer(6000);
    assert_eq!(lire(&s), [(3, moyen), (0, bas), (3, moyen), (3, moyen)]);
}
fn lire2(s: &Soiree, i: usize) -> Option<(u32, HnhBudget)> {
    s.noyaux[i].budget(s.ici(i))
}

/// Un budget dit a chaque image, qui ne change pas, ne coute pas un octet de plus ; un budget qui change sans cesse, un message par seconde.
#[test]
fn le_budget_est_un_message_rare() {
    let mesurer = |change: u32| {
        let mut s = Soiree::nouvelle(3, 3);
        s.avancer(3000);
        s.surs = [[0; 4]; 4];
        s.avancer_avec(20_000, |s| {
            if change > 0 && s.t.is_multiple_of(16) {
                for i in 0..3 { s.noyaux[i].dire_budget(HnhBudget { pietons: if change == 2 { 16 + (s.t / 16 % 9) as u16 } else { 24 }, roulent: 12, garees: 16, betes: 4 }); }
            }
        });
        s.surs.iter().flatten().sum::<u64>()
    };
    let [rien, fixe, bouge] = [0, 1, 2].map(mesurer);
    println!("budget de trois PC, en 20 s : {fixe} octets en tout s'il ne change pas, {bouge} s'il change a chaque image");
    assert!(rien == 0 && (1..200).contains(&fixe) && bouge < 21 * 6 * 18 + 1, "{rien} {fixe} {bouge}");
}

#[test]
fn le_maitre_sait_ce_que_chacun_montre_de_sa_foule() {
    let mut s = Soiree::nouvelle(5, 4);
    s.perte = 5;
    s.avancer(1000);
    assert_eq!(s.noyaux[0].maitres(), 0, "tous dans la rue de l'hote");
    assert_eq!(s.noyaux[0].montre(1), None, "pas encore dit");
    s.noyaux[1].dire_montre(&[9, 3, 3, 0, 700]).unwrap();
    s.noyaux[2].dire_montre(&[]).unwrap();
    let plein: Vec<u16> = (1..=96).collect();
    s.noyaux[3].dire_montre(&plein).unwrap();
    assert_eq!(s.noyaux[3].dire_montre(&[1; 97]), Err(Refus::HORS_BORNES));
    s.avancer(800);
    assert_eq!(s.noyaux[0].montre(1), Some(&[3, 9, 700][..]), "dans l'ordre, sans double, sans zero");
    assert_eq!((s.noyaux[0].montre(2), s.noyaux[0].montre(3)), (Some(&[][..]), Some(&plein[..])));
    assert!((1..4).all(|i| (0..4).all(|p| s.noyaux[i].montre(p).is_none())), "seul le maitre le sait");
    // La meme liste a chaque image ne part pas ; une nouvelle part dans la seconde.
    s.surs = [[0; 4]; 4];
    s.avancer_avec(5000, |s| s.noyaux[3].dire_montre(&(1..=96).collect::<Vec<u16>>()).unwrap());
    assert_eq!(s.surs, [[0; 4]; 4]);
    s.noyaux[3].dire_montre(&[4]).unwrap();
    s.avancer(1300);
    assert_eq!(s.noyaux[0].montre(3), Some(&[4][..]));
    // Deux invites partent ensemble : le premier devient le maitre de l'autre, et lui seul apprend ce que l'autre montre.
    (s.ou[1], s.ou[2]) = ([3000.0, 0.0, 3.0], [3004.0, 0.0, 3.0]);
    s.avancer(6000);
    assert_eq!(s.noyaux[0].maitres(), 0x0110, "{:04x}", s.noyaux[0].maitres());
    assert_eq!((s.noyaux[0].montre(1), s.noyaux[0].montre(2)), (None, None), "ils ne regardent plus la rue de l'hote");
    assert_eq!(s.noyaux[1].montre(2), None, "ses vieux numeros ne valent rien chez un autre maitre");
    s.noyaux[2].dire_montre(&[12, 11]).unwrap();
    s.avancer(1500);
    assert_eq!(s.noyaux[1].montre(2), Some(&[11, 12][..]));
    assert_eq!(s.noyaux[0].montre(2), None);
}

// ---- 3. le meme service pour tous

/// Trois et quatre joueurs au volant, 45 a 110 ms, jusqu'a 5 % de pertes, un PC a 25 images par seconde : chacun recoit chaque joueur et chaque
/// voiture au meme rythme que les autres, a quelques centiemes pres.
#[test]
fn chacun_recoit_chacun_au_meme_rythme() {
    for n in [3, 4] {
        for perte in [0, 1, 3, 5] {
            let mut s = Soiree::nouvelle(100 + perte, n);
            s.perte = perte;
            s.tous_au_volant();
            (0..n).for_each(|i| _ = s.journal(i));
            let mut poses: BTreeMap<(usize, usize), Vec<f32>> = BTreeMap::new();
            s.avancer_avec(20_000, |s| {
                if !s.t.is_multiple_of(16) { return; }
                for i in 0..n {
                    for v in s.noyaux[i].lire_vehicules(s.ici(i)).into_iter().filter(|v| v.fait_foi as usize != i) {
                        let j = v.fait_foi as usize;
                        // Comme le menu : la pose rendue, avancee de son age.
                        let age = (s.commun() - f64::from(v.temps_ms)).clamp(0.0, 145.0) as f32 / 1000.0;
                        let la: [f32; 3] = std::array::from_fn(|k| v.pos[k] + v.vitesse[k] * age);
                        poses.entry((j, i)).or_default().push(ecart(la, route(j, s.commun(), true).pos));
                    }
                }
            });
            let lignes: Vec<_> = (0..n).map(|i| s.journal(i)).collect();
            for j in 0..n {
                let vers: Vec<usize> = (0..n).filter(|i| *i != j).collect();
                let de = |cle: &str| vers.iter().map(|i| lignes[*i][&cle.replace('#', &j.to_string())]).collect::<Vec<_>>();
                let (etats, autos, ages, pires) = (de("cadence_#"), de("cadence_auto_#"), de("age_auto_#_ms"), de("pire_age_auto_#_ms"));
                let ecarts: Vec<f32> = vers.iter().map(|i| part(poses.get_mut(&(j, *i)).unwrap(), 0.95)).collect();
                println!("{n} joueurs, {perte} % : joueur {j} vers {vers:?} : etats/s {etats:.1?}, voiture/s {autos:.1?}, age ms {ages:.0?}, pire {pires:.0?}, 95 % a {ecarts:.2?} m");
                // 25 images par seconde donnent 25 poses ; les autres, trente et plus. Ce que la ligne perd en plus sur deux trajets, pas davantage.
                let attendu = if j == 2 { 25.0 } else { 29.0 };
                for liste in [&etats, &autos] {
                    let (moins, plus) = liste.iter().fold((f64::MAX, 0.0_f64), |m, x| (m.0.min(*x), m.1.max(*x)));
                    assert!(moins >= attendu * (1.0 - 2.2 * perte as f64 / 100.0) - 0.5 && moins >= plus * (0.97 - perte as f64 / 100.0), "{n} joueurs, {perte} % : {liste:?}");
                }
                assert!(ecarts.iter().all(|e| *e < 0.45), "{ecarts:?}");
            }
        }
    }
}

/// La foule que l'hote decrit autour de lui huit fois par seconde : vingt-cinq voitures qui roulent, soixante-quinze passants qui marchent.
fn rue(commun: f64) -> Vec<HnhMonde> {
    (0..100_u16)
        .map(|n| {
            let (r, v) = if n < 25 { (30.0 + 3.0 * f64::from(n), 9.0) } else { (4.0 + f64::from(n) * 0.5, 1.4) };
            let a = commun / 1000.0 * v / r + f64::from(n);
            HnhMonde {
                numero: 1 + n, genre: if n < 25 { G_VEHICULE } else { G_PIETON }, modele: 0xABC0 + u64::from(n), sante: 1000, cible: SANS_CIBLE,
                pos: [(r * a.cos()) as f32, (r * a.sin()) as f32, 1.0], vitesse: [(-v * a.sin()) as f32, (v * a.cos()) as f32, 0.0],
                cap: (a.to_degrees() + 90.0).rem_euclid(360.0) as f32, drapeaux: if n < 25 { 1 << 12 } else { 1 << 1 }, ..HnhMonde::default()
            }
        })
        .collect()
}

/// La ligne de l'hote prend du retard. La foule cede d'abord et bien plus : les voitures des joueurs ne descendent qu'a 25 poses par seconde.
/// Toutes du meme pas : celle d'un joueur a un kilometre n'est pas dite moins souvent que celle d'a cote. En 1.16.1 elle l'etait deux fois moins
/// (25 contre 11) des le premier frein.
#[test]
fn sous_un_frein_la_foule_cede_et_le_lointain_n_est_pas_sacrifie() {
    // `RYTHMES_MS` : 50 ms au premier cran, 120 au second. `avec` : tous dans la rue de l'hote, qui en decrit la foule.
    for (avec, file, au_moins) in [(true, 180, 24.0), (true, 500, 7.8), (false, 180, 19.0), (false, 500, 7.8)] {
        let mut s = Soiree::nouvelle(17, 4);
        // Les cercles sont a 500 m l'un de l'autre : l'invite 1 est a 500 m de l'hote et du 2, a un kilometre du 3. Avec une foule, tous en file.
        s.image = [16.7; 4];
        s.ensemble = avec;
        s.tous_au_volant();
        s.avancer_avec(if avec { 6000 } else { 0 }, |s| s.decrire_la_rue());
        let [mut avant, mut pendant] = [0_usize; 2];
        if avec { s.avancer_avec(3000, |s| { s.decrire_la_rue(); avant = avant.max(s.noyaux[3].lire_monde(s.ici(3)).len()); }); }
        s.file = file;
        s.avancer_avec(4000, |s| if avec { s.decrire_la_rue() });
        let frein = s.noyaux[0].freins() >> 2 & 3;
        (1..4).for_each(|i| _ = s.journal(i));
        s.octets = [[0; 4]; 4];
        s.avancer_avec(15_000, |s| if avec {
            s.decrire_la_rue();
            pendant = pendant.max(s.noyaux[3].lire_monde(s.ici(3)).len());
        });
        let debit = s.octets[0].map(|o| o / 15);
        let lignes: Vec<_> = (1..4).map(|i| s.journal(i)).collect();
        let mut rythmes = Vec::new();
        for i in 1..4 {
            for j in (0..4).filter(|j| *j != i) {
                rythmes.push((j, i, lignes[i - 1][&format!("cadence_auto_{j}")]));
            }
        }
        println!("file {file} ms, frein {frein}, foule {avant} puis {pendant} : voitures par seconde (de, vers) {rythmes:.1?}, octets/s de l'hote vers chacun {debit:?}");
        let (moins, plus) = rythmes.iter().fold((f64::MAX, 0.0_f64), |m, x| (m.0.min(x.2), m.1.max(x.2)));
        assert!(frein > 0 && moins >= au_moins && moins > plus * 0.8, "{rythmes:?}");
        assert!(!avec || avant >= 90 && pendant * 2 < avant, "la foule cede : {avant} puis {pendant}");
    }
}

// ---- 4. la pose complete

/// La hauteur, le tangage et la vitesse verticale arrivent avec le reste, meme quand le jeu qui la decrit ne dit que le lacet.
#[test]
fn hauteur_tangage_et_vitesse_arrivent_ensemble() {
    for complet in [true, false] {
        let mut s = Soiree::nouvelle(23, 4);
        (s.perte, s.complet) = (2, complet);
        s.tous_au_volant();
        let (mut haut, mut travers, mut monte, mut saccade) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut avant: BTreeMap<(usize, u32), [f32; 4]> = BTreeMap::new();
        s.avancer_avec(20_000, |s| {
            if !s.t.is_multiple_of(16) { return; }
            for i in 0..4 {
                for v in s.noyaux[i].lire_vehicules(s.ici(i)).into_iter().filter(|v| v.fait_foi as usize != i) {
                    let vraie = route(v.fait_foi as usize, f64::from(v.temps_ms), true);
                    haut.push((v.pos[2] - vraie.pos[2]).abs());
                    travers.push(degres(v.orientation, vraie.orientation));
                    monte.push((v.vitesse[2] - vraie.vitesse[2]).abs());
                    if let Some(q) = avant.insert((i, v.numero), v.orientation) { saccade.push(degres(q, v.orientation)); }
                }
            }
        });
        let m = |v: &mut Vec<f32>| [0.5, 0.95, 1.0].map(|p| part(v, p));
        let (h, a, z, j) = (m(&mut haut), m(&mut travers), m(&mut monte), m(&mut saccade));
        println!("rotation {} : hauteur {h:.3?} m, orientation {a:.2?} degres, vitesse verticale {z:.2?} m/s, d'une image a l'autre {j:.2?} degres", if complet { "entiere" } else { "lacet seul" });
        // La cote prend jusqu'a 10 degres et 4,7 m/s ; en une image la voiture tourne de 0,3 degre.
        assert!(h[1] < 0.05 && h[2] < 0.25 && a[1] < 0.8 && a[2] < 3.0 && z[1] < 0.35, "{h:?} {a:?} {z:?}");
        assert!(j[1] < 0.7 && j[2] < 2.0, "une saccade : {j:?}");
    }
}

// ---- 5. un proprietaire, toujours, un seul

/// Conduire, sauter en marche, s'eloigner, laisser un autre la prendre, quitter la partie : la voiture est la chez tous a chaque instant, a la
/// meme place, et l'hote n'ecoute jamais deux proprietaires.
#[test]
fn une_voiture_a_toujours_un_proprietaire_et_un_seul() {
    for graine in 0..6 {
        let mut s = Soiree::nouvelle(40 + graine, 4);
        s.perte = graine;
        let depart = route(1, s.commun(), true).pos;
        s.demander(1, 1, -1, depart);
        s.avancer(500);
        s.conduit[1] = 1;
        s.avancer(3000);
        // Chez chacun : elle est la, elle ne saute pas, et son proprietaire est celui que dit l'hote, a un trajet pres.
        let mut avant: [Option<[f32; 3]>; 4] = [None; 4];
        let mut changement = [0_u64; 4];
        let mut verifier = move |s: &mut Soiree, au_plus: f32| {
            for i in (0..4).filter(|i| s.noyaux[*i].place().is_some()).collect::<Vec<_>>() {
                let v = s.auto(i, 1).unwrap_or_else(|| panic!("graine {graine} : a {} ms, le PC {i} n'a plus de voiture", s.t));
                if let Some(p) = avant[i] {
                    assert!(ecart(p, v.pos) < au_plus, "graine {graine}, PC {i} : elle saute de {} m", ecart(p, v.pos));
                }
                avant[i] = Some(v.pos);
                let maitre = s.auto(0, 1).unwrap().fait_foi;
                changement[i] = if v.fait_foi == maitre { 0 } else { changement[i] + 1 };
                assert!(changement[i] < 700, "PC {i} : deux proprietaires pendant {} ms", changement[i]);
            }
        };
        s.avancer_avec(3000, |s| verifier(s, 0.8));
        // Il saute en marche : elle roule encore un peu, et c'est lui qui le dit.
        s.descendre(1, 1);
        let mut derniere = route(1, s.commun(), true);
        let mut fin = derniere;
        s.avancer_avec(3000, |s| {
            if s.t.is_multiple_of(17) {
                let reste = (derniere.vitesse[0].hypot(derniere.vitesse[1]) - 0.17).max(0.0) / derniere.vitesse[0].hypot(derniere.vitesse[1]).max(0.001);
                derniere.vitesse = [derniere.vitesse[0] * reste, derniere.vitesse[1] * reste, 0.0];
                (0..2).for_each(|k| derniere.pos[k] += derniere.vitesse[k] * 0.017);
                derniere.rotation = [0.0; 3];
                fin = derniere;
                let ici = s.ici(1);
                s.noyaux[1].poser_vehicule(&HnhVehicule { numero: 1, ..derniere }, ici).unwrap();
            }
            verifier(s, 1.2);
            assert_eq!(s.auto(0, 1).unwrap().fait_foi, 1, "vide, elle est encore a lui");
        });
        assert!((0..4).all(|i| ecart(s.auto(i, 1).unwrap().pos, fin.pos) < 0.05), "la meme place chez tous : {:?}", (0..4).map(|i| ecart(s.auto(i, 1).unwrap().pos, fin.pos)).collect::<Vec<_>>());
        // Il s'eloigne de quatre cents metres et son jeu l'oublie : elle ne bouge pas, chez personne.
        s.ou[1] = [fin.pos[0] + 400.0, fin.pos[1], 3.0];
        s.avancer_avec(8000, |s| verifier(s, 0.1));
        assert!((0..4).all(|i| ecart(s.auto(i, 1).unwrap().pos, fin.pos) < 0.05));
        // Un autre la prend. Tant qu'il ne le sait pas, celui d'avant la decrit encore, ailleurs : personne ne l'ecoute.
        s.demander(2, 1, -1, fin.pos);
        let mut trop_tard = 0;
        s.avancer_avec(1500, |s| {
            if s.auto(0, 1).unwrap().fait_foi == 2 && s.t.is_multiple_of(4) {
                trop_tard += u32::from(s.auto(1, 1).unwrap().fait_foi == 1);
                for (i, loin) in [(1, 90.0), (2, 0.0)] {
                    let ici = s.ici(i);
                    s.noyaux[i].poser_vehicule(&HnhVehicule { numero: 1, pos: [fin.pos[0] + loin, fin.pos[1], fin.pos[2]], vitesse: [0.0; 3], ..fin }, ici).unwrap();
                }
            }
            assert!([0, 2, 3].iter().all(|i| ecart(s.auto(*i, 1).unwrap().pos, fin.pos) < 0.05), "graine {graine} : l'ancien l'a deplacee");
        });
        assert!(trop_tard > 2, "l'essai ne vaut rien s'il n'a jamais parle trop tard");
        assert!((0..4).all(|i| s.auto(i, 1).unwrap().fait_foi == 2 && ecart(s.auto(i, 1).unwrap().pos, fin.pos) < 0.05));
        // Il quitte la partie : l'hote la garde ou elle est.
        s.couper(2);
        s.avancer_avec(4000, |s| assert!([0, 1, 3].iter().all(|i| ecart(s.auto(*i, 1).unwrap().pos, fin.pos) < 0.05)));
        assert!([0, 1, 3].iter().all(|i| s.auto(*i, 1).unwrap().fait_foi == 0));
    }
}

/// Son dernier conducteur n'en dit plus rien (son jeu l'a oubliee), et le jeu de l'hote l'a sous les yeux : elle passe a l'hote en deux
/// secondes, sans jamais disparaitre ni sauter. C'est aussi ce que fait un menu qui ne connait pas encore la regle du dernier conducteur.
#[test]
fn une_voiture_vide_et_oubliee_revient_a_l_hote() {
    let mut s = Soiree::nouvelle(50, 4);
    s.perte = 3;
    s.demander(1, 1, -1, route(1, s.commun(), true).pos);
    s.avancer(500);
    s.conduit[1] = 1;
    s.avancer(3000);
    s.descendre(1, 1);
    s.avancer(100);
    let la = s.auto(0, 1).unwrap();
    let chez_l_hote = HnhVehicule { pos: [la.pos[0] + 2.0, la.pos[1], la.pos[2]], vitesse: [0.0; 3], rotation: [0.0; 3], ..la };
    let mut pris = None;
    let debut = s.t;
    s.avancer_avec(6000, |s| {
        if s.t.is_multiple_of(500) {
            let ici = s.ici(0);
            s.noyaux[0].poser_vehicule(&chez_l_hote, ici).unwrap();
        }
        let vues: Vec<_> = (0..4).map(|i| s.auto(i, 1).expect("elle est toujours la")).collect();
        if s.t < debut + 1000 { assert!(vues.iter().all(|v| v.fait_foi == 1), "pas trop tot : il a pu perdre une nouvelle"); }
        if pris.is_none() && vues.iter().all(|v| v.fait_foi == 0) { pris = Some(s.t - debut); }
    });
    println!("une voiture vide et oubliee est a l'hote chez tous apres {pris:?} ms");
    assert!(pris.is_some_and(|t| t < 2500), "{pris:?}");
    assert!((0..4).all(|i| ecart(s.auto(i, 1).unwrap().pos, chez_l_hote.pos) < 0.05), "la ou l'hote la voit");
}

/// Quarante changements de volant de suite entre deux joueurs, sur une ligne qui perd et met tout dans le desordre.
#[test]
fn une_vieille_pose_ne_deplace_personne() {
    let mut s = Soiree::nouvelle(77, 3);
    s.gigue = 90;
    s.perte = 3;
    s.demander(1, 1, -1, route(1, s.commun(), true).pos);
    s.avancer(700);
    s.conduit[1] = 1;
    s.avancer(2500);
    for k in 0..40_u32 {
        let (de, vers) = if k % 2 == 0 { (1, 2) } else { (2, 1) };
        s.descendre(de, 1);
        let la = s.auto(0, 1).unwrap().pos;
        s.demander(vers, 1, -1, la);
        let mut ailleurs = 0;
        s.avancer_avec(1200, |s| {
            if !s.t.is_multiple_of(16) { return; }
            // Chacun croit la decrire, a deux endroits differents : celui qui n'en decide plus est ignore partout.
            for (i, x) in [(1, 10.0), (2, 12.0)] {
                let ici = s.ici(i);
                let v = HnhVehicule { numero: 1, pos: [x, 0.0, 1.0], vitesse: [0.0; 3], ..route(1, 0.0, true) };
                s.noyaux[i].poser_vehicule(&v, ici).unwrap();
            }
            ailleurs += 1;
        });
        let voulu = if vers == 1 { 10.0 } else { 12.0 };
        for i in 0..3 {
            let v = s.auto(i, 1).unwrap();
            assert_eq!(v.fait_foi as usize, vers, "tour {k}, PC {i}");
            assert!((v.pos[0] - voulu).abs() < 0.05, "tour {k}, PC {i} : {} au lieu de {voulu}", v.pos[0]);
        }
        assert!(ailleurs > 20);
    }
}

// ---- 6. le jeu de l'hote se fige

/// Dix secondes de chargement chez l'hote. Les autres continuent de se voir et de rouler au meme rythme, et montent en voiture sans l'attendre.
#[test]
fn l_hote_se_fige_et_la_partie_continue() {
    for arbitre in [true, false] {
        let mut s = Soiree::nouvelle(60, 4);
        s.perte = 1;
        if !arbitre { s.noyaux[0].sans_arbitre(); }
        s.tous_au_volant();
        // Le quatrieme est a pied, pres de la voiture du deuxieme.
        s.descendre(3, 3);
        (1..4).for_each(|i| _ = s.journal(i));
        s.avancer(10_000);
        let avant: Vec<_> = (1..4).map(|i| s.journal(i)).collect();
        s.fige[0] = true;
        let debut = s.t;
        let mut assis = None;
        let mut pire = 0.0_f32;
        s.avancer_avec(10_000, |s| {
            // Il demande, et redemande quatre fois par seconde, comme le menu.
            let la = route(1, s.commun(), true).pos;
            s.ou[3] = la;
            if s.t >= debut + 1000 && assis.is_none() && s.t.is_multiple_of(250) {
                let a = 0xC0DE + 1;
                let b = Mot { siege: 0, joueur: 3, passagers: 3, reponse: false, accorde: false }.ecrire();
                s.noyaux[3].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: 0, numero: 1, a, pos: la, b, ..HnhEvenement::default() }).unwrap();
            }
            if assis.is_none() && s.noyaux[1].lire_etat(3, s.ici(1)).is_some_and(|e| (e.vehicule, e.siege) == (1, 0)) { assis = Some(s.t - debut - 1000); }
            if s.t > debut + 500 && s.t.is_multiple_of(16) {
                for i in 1..4 {
                    for v in s.noyaux[i].lire_vehicules(s.ici(i)).into_iter().filter(|v| (1..=2).contains(&v.fait_foi) && v.fait_foi as usize != i) {
                        pire = pire.max(ecart(v.pos, route(v.fait_foi as usize, f64::from(v.temps_ms), true).pos));
                    }
                }
            }
        });
        let pendant: Vec<_> = (1..4).map(|i| s.journal(i)).collect();
        let rythme = |l: &Vec<BTreeMap<String, f64>>| [(1, 2), (2, 1), (1, 3), (2, 3)].map(|(j, i)| l[i - 1][&format!("cadence_auto_{j}")]);
        println!("hote fige dix secondes, arbitre {arbitre} : voitures par seconde entre invites {:.1?} puis {:.1?}, au pire a {pire:.2} m, assis apres {assis:?} ms", rythme(&avant), rythme(&pendant));
        assert!(rythme(&avant).iter().zip(rythme(&pendant)).all(|(a, b)| b > a * 0.95), "les invites ne perdent rien");
        assert!(pire < 0.6);
        if !arbitre {
            assert_eq!(assis, None, "sans l'arbitre du reseau, personne ne monte tant que l'hote est fige");
            continue;
        }
        assert!(assis.is_some_and(|t| t < 700), "il est assis en moins d'une seconde : {assis:?}");
        // L'hote revient : son jeu apprend la reponse, ne la refait pas, et tous sont d'accord.
        s.fige[0] = false;
        s.avancer(1000);
        let dits: Vec<_> = s.recus[0].iter().filter(|(t, e)| *t > debut && e.sorte == EV_MONTER).map(|(_, e)| Mot::lire(e.b).unwrap()).collect();
        assert!(!dits.is_empty() && dits.iter().all(|m| m.reponse && m.accorde && m.joueur == 3), "{dits:?}");
        assert_eq!(s.sieges.get(&(1, 0)), Some(&3), "son registre le sait");
        assert!([0, 1, 2].iter().all(|i| s.noyaux[*i].lire_etat(3, s.ici(*i)).is_some_and(|e| (e.vehicule, e.siege) == (1, 0))));
    }
}

/// Un jeu lent n'est pas un jeu fige : a cinq images par seconde, c'est encore lui qui juge.
#[test]
fn un_hote_lent_juge_encore_lui_meme() {
    let mut s = Soiree::nouvelle(61, 3);
    s.image[0] = 200.0;
    s.demander(1, 1, -1, [0.0; 3]);
    s.avancer(1000);
    assert!(s.recus[0].iter().any(|(_, e)| e.sorte == EV_MONTER && !Mot::lire(e.b).unwrap().reponse), "son jeu a recu la demande");
    assert!(s.noyaux[2].lire_etat(1, s.ici(2)).is_some_and(|e| e.vehicule == 1));
}

// ---- 7. une longue soiree

/// La voiture de la bande change de mains toute la soiree. Qui arrive ensuite, ou revient apres une coupure, la voit comme les autres ; et quand
/// il prend le volant, tous la voient rouler.
#[test]
fn une_voiture_qui_a_beaucoup_change_de_mains_existe_pour_qui_revient() {
    for tours in [1_u32, 127, 128, 200, 255, 256] {
        let mut s = Soiree::nouvelle(90, 4);
        s.perte = 3;
        for k in 0..tours {
            s.sieges.clear();
            s.accorder(1 + k % 2, 1, -1, 0xC0DE, s.ou[1]);
            s.avancer(20);
        }
        let conduit = 1 + (tours as usize - 1) % 2;
        s.conduit[conduit] = 1;
        s.avancer(1000);
        s.couper(3);
        s.avancer(500);
        s.noyaux[3] = Noyau::invite(s.ici(3));
        s.dernier_sur[0][3] = 0;
        let ici = s.ici(0);
        s.noyaux[0].arrivee(3, ici);
        s.avancer(2500);
        let ou = |s: &Soiree, i: usize| s.auto(i, 1).unwrap_or_else(|| panic!("apres {tours} changements, le PC {i} n'a pas la voiture"));
        assert!((0..4).all(|i| ou(&s, i).fait_foi as usize == conduit && ecart(ou(&s, i).pos, ou(&s, 0).pos) < 3.0), "{tours} changements");
        s.descendre(conduit, 1);
        s.avancer(300);
        s.demander(3, 1, -1, ou(&s, 0).pos);
        s.avancer(600);
        s.conduit[3] = 1;
        s.avancer(2500);
        let vraie = route(3, s.commun(), true).pos;
        assert!((0..4).all(|i| ou(&s, i).fait_foi == 3 && ecart(ou(&s, i).pos, vraie) < 3.0), "apres {tours} changements, il conduit et un autre ne le voit pas rouler");
    }
}

// ---- 8. l'hote s'en va, la partie reste

/// Chez ceux qui restent, a chaque milliseconde : toutes les voitures sont la, aucune ne saute, l'heure est la meme et ne recule pas.
struct Temoin {
    autos: Vec<BTreeMap<u32, [f32; 3]>>,
    heures: [f64; 4],
    /// Celui qui vient d'entrer regle encore son heure, de quelques millisecondes, jusqu'a cet instant.
    regle: [u64; 4],
    /// Qui est la, et depuis quand s'il est entre entre-temps.
    la: [bool; 4],
    entres: [u64; 4],
    /// Qui a deja vu qui ; depuis combien de temps chacun ne voit plus chacun, et le pire.
    vus: [[bool; 4]; 4],
    trous: [[u64; 4]; 4],
    pire: u64,
    /// Ce qu'une voiture peut bouger en une milliseconde. Apres un silence de plus d'un quart de seconde, celles qui roulent rattrapent.
    saut: f32,
    /// Chacun sait qui mene la rue de chacun. Pas pendant une panne : chacun retrouve alors la sienne.
    rue: bool,
    debut: u64,
}
impl Temoin {
    fn nouveau(s: &Soiree, saut: f32) -> Self {
        Self { autos: (0..s.n).map(|i| Self::autos(s, i)).collect(), heures: [0.0; 4], regle: [0; 4], la: s.la, entres: [0; 4], vus: [[false; 4]; 4], trous: [[0; 4]; 4], pire: 0, saut, rue: true, debut: s.t }
    }
    fn autos(s: &Soiree, i: usize) -> BTreeMap<u32, [f32; 3]> {
        s.noyaux[i].lire_vehicules(s.ici(i)).into_iter().map(|v| (v.numero, v.pos)).collect()
    }
    fn voir(&mut self, s: &Soiree) {
        for j in 0..s.n {
            if s.la[j] && !self.la[j] { self.entres[j] = s.t; }
        }
        self.la = s.la;
        for i in 0..s.n {
            // Pas encore en ligne, ou plus : il ne sait rien.
            if !s.la[i] || s.noyaux[i].budget(s.ici(i)).is_none() {
                (self.autos[i], self.regle[i], self.vus[i], self.trous[i]) = (BTreeMap::new(), s.t + 1000, [false; 4], [0; 4]);
                continue;
            }
            let depuis = s.t - self.debut;
            let vues = Self::autos(s, i);
            for (n, avant) in &self.autos[i] {
                let p = vues.get(n).unwrap_or_else(|| panic!("{depuis} ms : le PC {i} n'a plus la voiture {n}"));
                // La 3 est garee tout du long ; la sienne avance a chaque image de son jeu, 25 par seconde au pire.
                let permis = if *n == 3 { 0.05 } else if *n == s.conduit[i] { 1.2 } else { self.saut };
                assert!(ecart(*avant, *p) < permis, "{depuis} ms : chez le PC {i}, la voiture {n} saute de {} m", ecart(*avant, *p));
            }
            self.autos[i] = vues;
            let heure = f64::from(s.noyaux[i].commun(s.ici(i)));
            assert!((heure - s.commun()).abs() < 25.0 && (heure >= self.heures[i] || s.t < self.regle[i]), "{depuis} ms : chez le PC {i} il est {heure}, {} pour de vrai", s.commun());
            self.heures[i] = heure;
            for j in (0..s.n).filter(|j| *j != i) {
                let vu = s.noyaux[i].lire_etat(j as u32, s.ici(i)).is_some();
                // Celui qui entre a la place de l'ancien hote n'est lui qu'une fois son arrivee dite.
                let lui = self.entres[j] == 0 || s.recus[i].iter().any(|(t, e)| *t >= self.entres[j] && (e.sorte, e.de) == (EV_ARRIVEE, j as u32));
                self.vus[i][j] = s.la[j] && lui && (vu || self.vus[i][j]);
                // Sinon la rue partagee serait rendue a chacun, puis refaite.
                let rue = !self.rue || self.entres[j] != 0 || !s.la[j] || s.t < self.regle[i] || s.noyaux[i].maitres() >> (4 * j) & 15 != 15;
                assert!(rue, "{depuis} ms : le PC {i} ne sait plus qui mene la rue de {j}");
                assert!(!self.vus[i][j] || s.noyaux[i].presents() >> j & 1 == 1, "{depuis} ms : le PC {i} croit que {j} est parti");
                self.trous[i][j] = if vu || !self.vus[i][j] { 0 } else { self.trous[i][j] + 1 };
                self.pire = self.pire.max(self.trous[i][j]);
            }
        }
    }
}

impl Soiree {
    fn restent(&self) -> Vec<usize> {
        (0..self.n).filter(|i| self.la[*i]).collect()
    }
    /// Tous d'accord : les voitures et leur proprietaire, qui est assis ou. Rend ce qu'ils savent.
    fn d_accord(&self) -> (BTreeMap<u32, u32>, [(u32, i32); 4]) {
        let mut dits = Vec::new();
        for i in self.restent() {
            let autos: BTreeMap<u32, u32> = self.noyaux[i].lire_vehicules(self.ici(i)).into_iter().map(|v| (v.numero, v.fait_foi)).collect();
            let mut assis = [(0, 0); 4];
            for j in self.restent().into_iter().filter(|j| *j != i) {
                let e = self.noyaux[i].lire_etat(j as u32, self.ici(i)).unwrap_or_else(|| panic!("le PC {i} ne voit pas {j}"));
                assis[j] = (e.vehicule, e.siege);
            }
            dits.push((i, autos, assis));
        }
        let mut tous = [(0, 0); 4];
        for (i, autos, assis) in &dits {
            assert_eq!(autos, &dits[0].1, "les PC {i} et {} ne sont pas d'accord sur les voitures", dits[0].0);
            for j in self.restent().into_iter().filter(|j| j != i) {
                if tous[j] == (0, 0) { tous[j] = assis[j]; }
                assert_eq!(tous[j], assis[j], "le PC {i} voit {j} ailleurs que les autres");
            }
        }
        (dits.remove(0).1, tous)
    }
    fn casser(&mut self, i: usize, voiture: u32, genre: u32, piece: u64) -> HnhEvenement {
        let e = HnhEvenement { sorte: EV_MESSAGE, de: i as u32, vers: TOUS, numero: FAMILLE_DEGAT << 16 | genre, a: u64::from(voiture), b: piece, ..HnhEvenement::default() };
        self.noyaux[i].poser_evenement(&e).unwrap();
        e
    }
    /// Combien de fois le jeu de ce PC a recu cela, au nom de n'importe qui.
    fn recu(&self, i: usize, e: &HnhEvenement) -> usize {
        self.recus[i].iter().filter(|(_, r)| HnhEvenement { de: e.de, ..*r } == *e).count()
    }
    /// Personne n'est parti ni arrive chez ceux qui restent, sauf eux.
    fn mouvements(&self, depuis: u64) -> Vec<(usize, u32, u32)> {
        let dits = |i: usize| self.recus[i].iter().filter(move |(t, e)| *t > depuis && matches!(e.sorte, EV_ARRIVEE | EV_DEPART)).map(move |(_, e)| (i, e.sorte, e.de));
        self.restent().into_iter().flat_map(dits).collect()
    }
}
/// Quatre joueurs. L'hote roule dans la 4, le premier dans la 1, le deuxieme dans la 2. Le troisieme a gare la 3 et s'est assis a cote du premier.
/// Il pleut, il est dix heures, et la 1 a un pneu creve.
fn une_vraie_soiree(graine: u64, perte: u64) -> (Soiree, [HnhEvenement; 3]) {
    let mut s = Soiree::nouvelle(graine, 4);
    s.perte = perte;
    let pluie = HnhEvenement { sorte: EV_METEO, vers: TOUS, numero: 0x54A69840, ..HnhEvenement::default() };
    let heure = HnhEvenement { sorte: EV_HEURE, vers: TOUS, numero: 36_000, b: 3, ..HnhEvenement::default() };
    s.noyaux[0].poser_evenement(&pluie).unwrap();
    s.noyaux[0].poser_evenement(&heure).unwrap();
    s.tous_au_volant();
    s.descendre(3, 3);
    let pneu = s.casser(1, 1, 2, 0);
    s.avancer(1000);
    let la = route(1, s.commun(), true).pos;
    s.demander(3, 1, 0, la);
    s.avancer(2000);
    let (autos, assis) = s.d_accord();
    assert_eq!(autos, BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, 0)]));
    assert_eq!(assis, [(4, -1), (1, -1), (2, -1), (1, 0)]);
    (s, [pluie, heure, pneu])
}

/// L'hote s'en va d'un coup, n'importe qui prend la suite : personne d'autre ne part, aucune voiture ne disparait ni ne saute, chacun garde son
/// siege, l'heure et ce qui est casse. L'ami qui arrive juste apres trouve tout.
#[test]
fn l_hote_s_en_va_et_rien_ne_bouge() {
    for (tour, neuf) in [1, 2, 3, 1, 2, 3].into_iter().enumerate() {
        let (mut s, monde) = une_vraie_soiree(200 + tour as u64, if tour < 3 { 0 } else { 5 });
        let rythmes = |s: &mut Soiree| {
            (1..4).for_each(|i| _ = s.journal(i));
            s.avancer(4000);
            [1, 2, 3].map(|i| s.journal(i))
        };
        let avant = rythmes(&mut s);
        let sienne = s.auto(neuf, 4).unwrap().pos;
        let debut = s.t;
        let mut temoin = Temoin::nouveau(&s, 0.3);
        s.changer_d_hote(neuf, false);
        s.avancer_avec(3000, |s| temoin.voir(s));
        let (autos, assis) = s.d_accord();
        assert_eq!(autos, BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, neuf as u32)]), "celle de l'ancien hote est au neuf, les autres n'ont pas change");
        assert_eq!(assis, [(0, 0), (1, -1), (2, -1), (1, 0)]);
        assert!(s.mouvements(debut).iter().all(|m| m.1 == EV_DEPART && m.2 == 0) && s.mouvements(debut).len() == 3, "seul l'ancien hote est parti, une fois : {:?}", s.mouvements(debut));
        let ou: Vec<_> = s.restent().iter().map(|i| s.auto(*i, 4).unwrap().pos).collect();
        assert!(ou.iter().all(|p| ecart(*p, ou[0]) < 0.05 && ecart(*p, sienne) < 12.0), "sa voiture reste ou il l'a laissee : {ou:?}, {sienne:?}");
        assert!(s.restent().iter().all(|i| monde.iter().all(|e| s.recu(*i, e) <= 1)), "ce que chacun savait n'est pas redit a son jeu");
        println!("l'hote s'en va, la place {neuf} prend la suite, {} % de pertes : au pire {} ms sans voir quelqu'un", s.perte, temoin.pire);
        assert_eq!(temoin.pire, 0, "personne ne disparait");
        // Un ami arrive a la place libre.
        s.entrer(0);
        s.avancer_avec(3000, |s| temoin.voir(s));
        assert_eq!((s.noyaux[0].place(), s.noyaux[0].chef()), (Some(0), neuf as u32));
        assert_eq!(s.d_accord(), (autos, assis));
        assert!(monde.iter().all(|e| s.recu(0, e) == 1), "l'heure, la pluie et le pneu : {:?}", monde.map(|e| s.recu(0, &e)));
        // Il prend la voiture laissee la : le nouvel hote juge comme l'ancien.
        let la = s.auto(0, 4).unwrap().pos;
        s.demander(0, 4, -1, la);
        s.avancer(600);
        let (autos, assis) = s.d_accord();
        assert_eq!((autos[&4], assis[0]), (0, (4, -1)));
        let apres = rythmes(&mut s);
        for (i, j) in (0..9).map(|k| (k / 3, k % 3 + 1)).filter(|(i, j)| i + 1 != *j) {
            let c = format!("cadence_{j}");
            assert!(apres[i][&c] > avant[i][&c] * 0.9, "{c} : le meme rythme qu'avant : {:?} puis {:?}", avant[i], apres[i]);
        }
    }
}

/// La liaison rapide se coupe pendant qu'un invite se relie au nouvel hote : il recommence, et rien ne bouge chez personne.
#[test]
fn une_poignee_de_main_refaite() {
    for encore in [20, 80, 250, 900] {
        let (mut s, monde) = une_vraie_soiree(800 + encore, 3);
        let mut temoin = Temoin::nouveau(&s, 0.3);
        let debut = s.t;
        s.changer_d_hote(3, false);
        s.avancer_avec(20 + 35 + s.ping[1] + 40 + encore, |s| temoin.voir(s));
        assert!(s.relie[1], "le premier est deja relie une fois");
        for _ in 0..2 {
            // Coupee : rien ne passe, et personne ne le sait encore.
            let coupe = s.ping[1] + 40;
            s.se_relie[1] = s.t + coupe;
            s.avancer_avec(coupe - 1, |s| {
                s.vols.retain(|v| v.de != 1 && v.vers != 1);
                temoin.voir(s);
            });
            (s.dernier_sur[1], s.dernier_sur[3][1]) = ([0; 4], 0);
            // Une demi-seconde sans nouvelle : chez lui, celles qui roulent rattrapent.
            temoin.saut = f32::MAX;
            s.avancer_avec(1 + encore, |s| temoin.voir(s));
        }
        s.avancer_avec(1000, |s| temoin.voir(s));
        temoin.saut = 0.3;
        s.avancer_avec(2000, |s| temoin.voir(s));
        let (autos, assis) = s.d_accord();
        assert_eq!((autos, assis), (BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, 3)]), [(0, 0), (1, -1), (2, -1), (1, 0)]), "{encore} ms");
        assert!(s.mouvements(debut).iter().all(|m| m.1 == EV_DEPART && m.2 == 0) && s.mouvements(debut).len() == 3, "{:?}", s.mouvements(debut));
        assert!(s.restent().iter().all(|i| monde.iter().all(|e| s.recu(*i, e) <= 1)));
        assert_eq!(temoin.pire, 0, "personne ne disparait");
    }
}

/// Le PC de l'hote s'eteint. Quatre secondes de silence, puis un autre prend la suite. Ce que chacun a fait pendant ce temps n'est pas perdu.
#[test]
fn l_hote_plante_et_rien_n_est_perdu() {
    for neuf in [1, 2, 3] {
        let (mut s, monde) = une_vraie_soiree(300 + neuf as u64, 3);
        let debut = s.t;
        s.la[0] = false;
        s.vols.clear();
        // Garees ou pas, elles restent. Celles qui roulent s'arretent, puis rattrapent.
        let mut temoin = Temoin::nouveau(&s, 0.3);
        (temoin.saut, temoin.rue) = (f32::MAX, false);
        s.avancer_avec(1500, |s| temoin.voir(s));
        // Une portiere arrachee, et le deuxieme qui descend de sa voiture, puis s'en va : l'hote n'en saura jamais rien.
        let porte = s.casser(1, 1, 3, 1);
        s.descendre(2, 2);
        let garee = HnhVehicule { vitesse: [0.0; 3], rotation: [0.0; 3], gaz: 0.0, ..route(2, s.commun(), true) };
        s.ou[2] = garee.pos;
        s.avancer_avec(1000, |s| {
            let ici = s.ici(2);
            if s.t.is_multiple_of(16) { s.noyaux[2].poser_vehicule(&garee, ici).unwrap(); }
            temoin.voir(s);
        });
        // Une fois, le silence dure plus que ce qu'une voiture garee reste sans nouvelle.
        s.avancer_avec(if neuf == 3 { 7000 } else { 1700 }, |s| temoin.voir(s));
        s.changer_d_hote(neuf, false);
        s.avancer_avec(3000, |s| temoin.voir(s));
        let (autos, assis) = s.d_accord();
        assert_eq!(autos, BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, neuf as u32)]));
        assert_eq!(assis, [(0, 0), (1, -1), (0, 0), (1, 0)], "il est descendu, tous le savent");
        assert!(s.restent().iter().all(|i| ecart(s.auto(*i, 2).unwrap().pos, garee.pos) < 0.05), "sa voiture est la ou il l'a garee, pour tous");
        assert!(s.mouvements(debut).iter().all(|m| m.1 == EV_DEPART && m.2 == 0) && s.mouvements(debut).len() == 3, "{:?}", s.mouvements(debut));
        assert!((2..4).all(|i| s.recu(i, &porte) == 1), "la portiere : {:?}", [2, 3].map(|i| s.recu(i, &porte)));
        s.entrer(0);
        s.avancer(2000);
        assert!(monde.iter().chain([&porte]).all(|e| s.recu(0, e) == 1), "celui qui arrive l'apprend aussi");
        assert_eq!(s.d_accord(), (autos, assis));
    }
}

/// L'hote meurt pile quand il accorde un siege : l'un le sait, l'autre non. Tous finissent d'accord, et avec celui qui est assis.
#[test]
fn un_siege_accorde_a_l_instant_de_la_panne() {
    let mut issues = [0; 2];
    for quand in (0..240).step_by(8) {
        for neuf in [1, 2] {
            let (mut s, _) = une_vraie_soiree(400 + quand, 2);
            // Il passe de la voiture du premier a celle du deuxieme.
            s.descendre(3, 1);
            s.avancer(1000);
            let la = route(2, s.commun(), true).pos;
            s.ou[3] = la;
            s.demander(3, 2, 0, la);
            s.avancer(quand);
            s.la[0] = false;
            s.vols.clear();
            s.avancer(4200);
            s.changer_d_hote(neuf, false);
            s.avancer(2500);
            let (_, assis) = s.d_accord();
            assert!(assis[3] == (2, 0) || assis[3] == (0, 0), "{assis:?}");
            assert_eq!((assis[1], assis[2]), ((1, -1), (2, -1)));
            issues[usize::from(assis[3].0 == 2)] += 1;
        }
    }
    println!("une panne pendant un accord de siege : {} fois debout, {} fois assis, toujours pareil pour tous", issues[0], issues[1]);
    assert!(issues.iter().all(|n| *n > 3), "l'essai doit voir les deux cas : {issues:?}");
}

/// Le neuf repart de rien (`HNH_SUITE=0` chez lui) : les autres le comprennent, arrivent chez lui comme dans une partie neuve, et l'on y joue.
#[test]
fn un_hote_qui_repart_de_rien() {
    let (mut s, _) = une_vraie_soiree(900, 2);
    let debut = s.t;
    s.la[0] = false;
    s.vols.clear();
    s.sieges.clear();
    (s.dernier_sur, s.relie, s.chef, s.conduit) = ([[0; 4]; 4], [false; 4], 2, [0; 4]);
    (s.noyaux[2], s.recus[2]) = (Noyau::hote_a(2, s.ici(2)), Vec::new());
    for i in [1, 3] { (s.apprend[i], s.se_relie[i]) = (s.t + 20 + 35 * i as u64, 0); }
    s.avancer(3000);
    for i in 1..4 {
        assert_eq!((s.noyaux[i].place(), s.noyaux[i].chef(), s.noyaux[i].presents()), (Some(i as u32), 2, 0b1110), "le PC {i}");
        assert!(s.noyaux[i].lire_vehicules(s.ici(i)).is_empty(), "le PC {i} ne garde rien d'une autre partie");
    }
    let arrive = |i: usize| s.recus[i].iter().any(|(t, e)| *t > debut && (e.sorte, e.de) == (EV_ARRIVEE, i as u32));
    assert!(arrive(1) && arrive(3), "leur jeu sait qu'il repart de rien");
    let la = s.ou[1];
    s.demander(1, 1, -1, la);
    s.avancer(400);
    s.conduit[1] = 1;
    s.avancer(1000);
    let (autos, assis) = s.d_accord();
    assert_eq!((autos, assis), (BTreeMap::from([(1, 1)]), [(0, 0), (1, -1), (0, 0), (0, 0)]));
}

/// Deux hotes de suite s'en vont, le deuxieme avant que tous se soient relies a lui. Puis le tout premier revient, et reprend la partie.
#[test]
fn deux_hotes_de_suite() {
    for entre in [0, 60, 130, 700, 5000] {
        let (mut s, monde) = une_vraie_soiree(500 + entre, 2);
        let mut temoin = Temoin::nouveau(&s, 0.3);
        s.changer_d_hote(2, false);
        s.avancer_avec(entre, |s| temoin.voir(s));
        s.changer_d_hote(3, false);
        s.avancer_avec(3000, |s| temoin.voir(s));
        let (autos, assis) = s.d_accord();
        assert_eq!(autos, BTreeMap::from([(1, 1), (2, 3), (3, 3), (4, 3)]), "{entre} ms");
        assert_eq!(assis, [(0, 0), (1, -1), (0, 0), (1, 0)]);
        assert_eq!(temoin.pire, 0);
        s.entrer(0);
        s.entrer(2);
        s.avancer_avec(3000, |s| temoin.voir(s));
        assert!([0, 2].iter().all(|i| monde.iter().all(|e| s.recu(*i, e) == 1)));
        assert_eq!(s.d_accord(), (autos.clone(), assis));
        // Le premier hote reprend la partie. Celui qui la tenait joue encore.
        let debut = s.t;
        s.changer_d_hote(0, true);
        s.avancer_avec(3000, |s| temoin.voir(s));
        let (autos, assis) = s.d_accord();
        assert_eq!(autos, BTreeMap::from([(1, 1), (2, 0), (3, 0), (4, 0)]), "les voitures vides de l'ancien hote sont au neuf");
        assert_eq!(assis, [(0, 0), (1, -1), (0, 0), (1, 0)]);
        assert_eq!((s.mouvements(debut), temoin.pire), (vec![], 0), "personne n'est parti");
        assert!(s.restent().iter().all(|i| s.noyaux[*i].chef() == 0 && s.noyaux[*i].place() == Some(*i as u32)));
    }
}

/// Un ami frappe pendant que les autres se relient encore : il entre, et il ne derange personne.
#[test]
fn un_ami_arrive_pendant_que_l_hote_change() {
    for apres in [1, 40, 90, 160, 400] {
        let (mut s, monde) = une_vraie_soiree(600 + apres, 2);
        let mut temoin = Temoin::nouveau(&s, 0.3);
        s.changer_d_hote(2, false);
        s.avancer_avec(apres, |s| temoin.voir(s));
        s.entrer(0);
        s.avancer_avec(4000, |s| temoin.voir(s));
        let (autos, assis) = s.d_accord();
        assert_eq!(autos, BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, 2)]), "{apres} ms");
        assert_eq!(assis, [(0, 0), (1, -1), (2, -1), (1, 0)]);
        assert!(monde.iter().all(|e| s.recu(0, e) == 1));
        assert!([1, 2, 3].iter().all(|i| s.recus[*i].iter().any(|(_, e)| e.sorte == EV_ARRIVEE && e.de == 0)), "tous le voient arriver");
    }
}

/// Celui qui ne se relie jamais au nouvel hote est parti, pour tous a la fois. Sa voiture reste. S'il revient, il arrive.
#[test]
fn celui_qui_ne_suit_pas_est_parti() {
    let (mut s, _) = une_vraie_soiree(700, 1);
    let mut temoin = Temoin::nouveau(&s, 0.3);
    let debut = s.t;
    s.changer_d_hote(2, false);
    // Le premier et son passager roulaient ensemble : le PC du premier ne repond plus.
    s.apprend[1] = 0;
    s.la[1] = false;
    s.avancer_avec(9900, |s| temoin.voir(s));
    assert!(s.mouvements(debut).iter().all(|m| m.2 == 0), "pas trop tot : {:?}", s.mouvements(debut));
    s.avancer(1500);
    assert!([2, 3].iter().all(|i| s.recus[*i].iter().filter(|(t, e)| *t > debut && e.sorte == EV_DEPART && e.de == 1).count() == 1));
    let (autos, assis) = s.d_accord();
    assert_eq!(autos, BTreeMap::from([(1, 2), (2, 2), (3, 3), (4, 2)]));
    assert_eq!(assis, [(0, 0), (0, 0), (2, -1), (1, 0)], "son passager est toujours dedans");
    // Son PC se reveille : il croit suivre, l'hote l'accueille comme un arrivant.
    s.la[1] = true;
    let ici = s.ici(1);
    assert!(s.noyaux[1].suivre(2, ici));
    s.se_relie[1] = s.t + 60;
    s.conduit[1] = 0;
    s.recus[1].clear();
    s.avancer(3000);
    assert_eq!(s.d_accord(), (autos, assis));
    assert!(s.recus[1].iter().any(|(_, e)| e.sorte == EV_DEPART) && s.recus[1].iter().any(|(_, e)| e.sorte == EV_ARRIVEE && e.de == 1), "son jeu repart de rien");
}
