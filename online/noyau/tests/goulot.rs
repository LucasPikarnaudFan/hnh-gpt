// SPDX-License-Identifier: GPL-3.0-or-later
//! Une congestion réseau rejouée sans le jeu.
//! L'hôte conduit, un ami est passager, un autre marche. Pendant vingt-cinq secondes, ce que l'hôte envoie prend du retard :
//! soit sa ligne est trop petite pour nous, soit un autre trafic l'occupe. Les trois personnages doivent rester vivants partout.

use std::f64::consts::TAU;

use hnh_noyau::*;

const PC: usize = 3;
/// Un tour de cercle dure douze secondes : un retard d'affichage se lit dans l'angle, sans croire les dates annoncées.
const TOUR_MS: f64 = 12_000.0;
const RAYON: f64 = 13.0;

struct Vol {
    arrive: f64,
    de: usize,
    vers: usize,
    canal: Canal,
    octets: Vec<u8>,
}

/// Ce que la ligne de l'hôte fait attendre à ce qui part chez les invités.
#[derive(Clone, Copy)]
enum Ligne {
    Libre,
    /// Elle ne passe que tant d'octets par ms : la file est la nôtre.
    Debit(f64),
    /// Un autre trafic la remplit : ce retard-là ne dépend pas de nous.
    Retard(f64),
    /// Plus rien ne passe, dans les deux sens. Tout arrive d'un coup ensuite.
    Coupee,
}

#[derive(Clone, Copy, Default, Debug)]
struct Regard {
    /// La plus longue durée sans le voir bouger.
    gel: f64,
    depuis: f64,
    pos: [f32; 3],
    /// Le plus grand retard montré.
    retard: f64,
    retard_ici: f64,
    absences: u32,
}

struct Salle {
    t: u64,
    decalages: [u64; PC],
    noyaux: [Noyau; PC],
    vols: Vec<Vol>,
    ligne: Ligne,
    /// La place dont la ligne est `ligne` ; les autres sont libres.
    de_qui: usize,
    /// Sur cent paquets rapides, tant se perdent.
    perte: u64,
    /// Le trajet et sa gigue, en ms.
    trajet: (f64, u64),
    /// La box de l'hôte finit d'envoyer ce qu'elle a déjà à cet instant.
    libre: f64,
    dernier: [[f64; PC]; PC],
    graine: u64,
    octets: u64,
    messages: u64,
    regards: [[Regard; PC]; PC],
    ping_max: u32,
}

impl Salle {
    fn nouvelle(graine: u64) -> Self {
        let decalages = [50_000, 9_876_543, 1_700_000_000_000];
        let mut s = Self {
            t: 0,
            decalages,
            noyaux: std::array::from_fn(|i| if i == 0 { Noyau::hote(decalages[0]) } else { Noyau::invite(decalages[i]) }),
            vols: Vec::new(),
            ligne: Ligne::Libre,
            de_qui: 0,
            perte: 0,
            trajet: (32.0, 12),
            libre: 0.0,
            dernier: [[0.0; PC]; PC],
            graine,
            octets: 0,
            messages: 0,
            regards: [[Regard::default(); PC]; PC],
            ping_max: 0,
        };
        for i in 1..PC {
            let l = s.ici(0);
            s.noyaux[0].arrivee(i as u32, l);
        }
        s.avancer(1500);
        for (joueur, siege) in [(0, -1), (1, 0)] {
            let b = Mot { siege, joueur, passagers: 3, reponse: true, accorde: true }.ecrire();
            s.noyaux[0].poser_evenement(&HnhEvenement { sorte: EV_MONTER, vers: TOUS, numero: 10, a: 0xCAFE, b, ..HnhEvenement::default() }).unwrap();
        }
        // Vingt secondes ordinaires : l'horloge et le lissage sont installés, comme dans une vraie partie.
        s.avancer(20_000);
        s.oublier();
        s
    }
    fn oublier(&mut self) {
        let t = self.t as f64;
        self.regards.iter_mut().flatten().for_each(|r| *r = Regard { depuis: t, pos: r.pos, ..Regard::default() });
        (self.octets, self.messages, self.ping_max) = (0, 0, 0);
    }
    fn ici(&self, i: usize) -> u64 {
        self.t + self.decalages[i]
    }
    fn vrai(&self) -> f64 {
        self.t as f64 + 1000.0
    }
    fn alea(&mut self, n: u64) -> f64 {
        self.graine = self.graine.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.graine >> 33) % n) as f64
    }
    fn chemin(i: usize, commun: f64) -> ([f32; 3], [f32; 3]) {
        let a = commun / TOUR_MS * TAU;
        let v = RAYON * TAU / (TOUR_MS / 1000.0);
        ([(60.0 * i as f64 + RAYON * a.cos()) as f32, (RAYON * a.sin()) as f32, 3.0], [(-v * a.sin()) as f32, (v * a.cos()) as f32, 0.0])
    }
    fn jouer(&mut self) {
        let c = self.vrai();
        for i in 0..PC {
            let (pos, vitesse) = Self::chemin(i, c);
            let l = self.ici(i);
            let e = HnhEtat { drapeaux: VIVANT, pos, vitesse, modele: 7 + i as u64, sante: 1000, ..HnhEtat::default() };
            self.noyaux[i].poser_etat(&e, l).unwrap();
        }
        let l = self.ici(0);
        for numero in 10..14 {
            // La 10 roule avec l'hôte, les trois autres sont garées.
            let (pos, vitesse) = if numero == 10 { Self::chemin(0, c) } else { ([5.0 * numero as f32, 90.0, 1.0], [0.0; 3]) };
            let v = HnhVehicule { numero, modele: 0xCAFE, pos, vitesse, orientation: [0.0, 0.0, 0.0, 1.0], moteur: 1000, caisse: 1000, ..HnhVehicule::default() };
            self.noyaux[0].poser_vehicule(&v, l).unwrap();
        }
    }
    fn poster(&mut self, de: usize, e: Envoi) {
        let (t, vers) = (self.t as f64, e.vers as usize);
        let poids = e.octets.len() as f64 + 60.0;
        let mut depart = t;
        if de == 0 {
            self.octets += poids as u64;
            self.messages += 1;
        }
        if de == self.de_qui {
            // La file de la box se vide à son rythme, même quand plus rien n'y entre.
            depart = match self.ligne {
                Ligne::Libre => self.libre.max(t),
                Ligne::Debit(d) => {
                    self.libre = self.libre.max(t) + poids / d;
                    self.libre
                }
                Ligne::Retard(r) => t + r,
                Ligne::Coupee => f64::MAX,
            };
        } else if matches!(self.ligne, Ligne::Coupee) {
            depart = f64::MAX;
        }
        let mut arrive = if depart == f64::MAX { f64::MAX } else { depart + self.trajet.0 + self.alea(self.trajet.1) };
        // Une file ne laisse pas doubler ce qui suit la même route.
        if e.canal == Canal::Sur || de == 0 {
            arrive = arrive.max(self.dernier[de][vers]);
            if arrive < f64::MAX {
                self.dernier[de][vers] = arrive;
            }
        }
        if e.canal == Canal::Rapide && self.perte > 0 && self.alea(100) < self.perte as f64 {
            return;
        }
        self.vols.push(Vol { arrive, de, vers, canal: e.canal, octets: e.octets });
    }
    fn regarder(&mut self) {
        let t = self.t as f64;
        let phase = |pos: [f32; 3], j: usize| (f64::from(pos[1])).atan2(f64::from(pos[0]) - 60.0 * j as f64) / TAU * TOUR_MS;
        for i in 0..PC {
            let l = self.ici(i);
            for j in (0..PC).filter(|j| *j != i) {
                let vu = self.noyaux[i].lire_etat(j as u32, l);
                let vrai = self.vrai();
                let r = &mut self.regards[i][j];
                match vu {
                    Some(e) => {
                        let bouge = (0..3).map(|k| (e.pos[k] - r.pos[k]).powi(2)).sum::<f32>().sqrt();
                        if bouge > 0.02 {
                            (r.pos, r.depuis) = (e.pos, t);
                        }
                        // Un retard négatif : une légère prédiction, pas un tour entier.
                        r.retard_ici = (vrai - phase(e.pos, j) + 500.0).rem_euclid(TOUR_MS) - 500.0;
                        r.retard = r.retard.max(r.retard_ici);
                    }
                    None => r.absences += 1,
                }
                r.gel = r.gel.max(t - r.depuis);
            }
        }
        self.ping_max = self.ping_max.max(self.noyaux[0].ping_ms(1));
    }
    fn avancer(&mut self, ms: u64) {
        self.avancer_avec(ms, |_| {});
    }
    fn avancer_avec(&mut self, ms: u64, mut ligne: impl FnMut(&mut Self)) {
        for _ in 0..ms {
            self.t += 1;
            ligne(self);
            let t = self.t as f64;
            let (mut la, reste): (Vec<Vol>, Vec<Vol>) = std::mem::take(&mut self.vols).into_iter().partition(|v| v.arrive <= t);
            self.vols = reste;
            la.sort_by(|a, b| a.arrive.total_cmp(&b.arrive));
            for v in la {
                let l = self.ici(v.vers);
                self.noyaux[v.vers].recevoir(v.de as u32, v.canal, &v.octets, l).unwrap();
            }
            if self.t.is_multiple_of(33) && self.noyaux.iter().all(|n| n.place().is_some()) {
                self.jouer();
            }
            if self.t.is_multiple_of(5) {
                for i in 0..PC {
                    let l = self.ici(i);
                    for e in self.noyaux[i].a_envoyer(l) {
                        self.poster(i, e);
                    }
                }
            }
            if self.t.is_multiple_of(16) {
                self.regarder();
            }
            for n in &mut self.noyaux {
                while n.evenement().is_some() {}
            }
        }
    }
    /// L'erreur de l'heure commune chez un invité, en ms.
    fn erreur(&self, i: usize) -> f64 {
        f64::from(self.noyaux[i].commun(self.ici(i))) - self.vrai()
    }
    fn dire(&self, quand: &str) {
        let r = |i: usize, j: usize| format!("{:.0}/{:.0}", self.regards[i][j].retard_ici, self.regards[i][j].gel);
        println!(
            "{quand:>14} : ping vu par l'hote {:4} ms ; retard/gel ms : invite1 voit hote {}, invite1 voit invite2 {}, hote voit invite1 {} ; horloge invite1 {:+.0} ms",
            self.noyaux[0].ping_ms(1), r(1, 0), r(1, 2), r(0, 1), self.erreur(1)
        );
    }
    fn pire(&self) -> Regard {
        let mut p = Regard::default();
        for (i, j) in (0..PC).flat_map(|i| (0..PC).map(move |j| (i, j))).filter(|(i, j)| i != j) {
            let r = &self.regards[i][j];
            (p.gel, p.retard, p.absences) = (p.gel.max(r.gel), p.retard.max(r.retard), p.absences.max(r.absences));
        }
        p
    }
}

/// Le débit normal de l'hôte vers un invité, en-têtes compris : la mesure qui manquait.
fn debit_normal(s: &mut Salle) -> f64 {
    s.oublier();
    s.avancer(10_000);
    s.octets as f64 / 10_000.0
}

#[test]
fn partie_ordinaire() {
    let mut s = Salle::nouvelle(1);
    let debit = debit_normal(&mut s);
    println!("hote vers deux invites : {:.1} ko/s au total, {:.1} ko/s et {} messages/s par invite", debit, debit / 2.0, s.messages / 20);
    s.dire("ordinaire");
    let p = s.pire();
    assert!(p.absences == 0 && p.gel <= 64.0 && p.retard < 160.0, "{p:?}");
}

/// Chacun voit les autres presque au présent : un aller-retour de 60, 120 ou 200 ms ne se voit plus, même quand des paquets se perdent.
#[test]
fn vu_presque_au_present() {
    // Entre deux invites il y a deux trajets : c'est le pire des chemins, et c'est lui qui compte ici.
    for (ping, gigue, perte, limite) in [(60, 10, 1, 60.0), (120, 20, 2, 110.0), (200, 30, 3, 200.0)] {
        let mut s = Salle::nouvelle(8);
        (s.trajet, s.perte) = ((f64::from(ping) / 2.0, gigue), perte);
        s.avancer(20_000);
        s.oublier();
        s.avancer(20_000);
        let p = s.pire();
        println!("ping {ping} ms, gigue {gigue}, {perte} % de pertes : pire retard {:.0} ms, pire gel {:.0} ms", p.retard, p.gel);
        assert!(p.absences == 0 && p.gel <= 64.0 && p.retard < limite, "ping {ping} : {p:?}");
    }
}

/// Une longue route qui perd parfois un paquet n'est pas une ligne bouchée : personne n'y ralentit. Une vraie file s'y voit toujours.
#[test]
fn une_perte_sur_une_longue_route_n_est_pas_une_file() {
    for graine in 0..16 {
        let mut s = Salle::nouvelle(300 + graine);
        (s.trajet, s.perte) = ((100.0, 12), 3);
        s.avancer(20_000);
        let mut freins = [0; PC];
        s.avancer_avec(60_000, |s| (0..PC).for_each(|i| freins[i] = freins[i].max(s.noyaux[i].freins())));
        assert_eq!(freins, [0; PC], "graine {graine} : un frein sans aucune file");
        s.ligne = Ligne::Retard(600.0);
        s.avancer(3000);
        assert!(s.noyaux[0].freins() > 0, "graine {graine} : une vraie file");
    }
}

/// Redire ne coûte que sur une ligne qui perd, et y sert toujours : personne ne saccade, de la bonne fibre au mauvais wifi.
#[test]
fn les_redites_ne_partent_que_si_la_ligne_perd() {
    let mut propre = 0.0;
    for perte in [0, 1, 3, 5, 10] {
        let mut s = Salle::nouvelle(5);
        s.perte = perte;
        s.avancer(20_000);
        let debit = debit_normal(&mut s);
        let p = s.pire();
        println!("{perte:>2} % de pertes : {debit:.1} ko/s, pire gel {:.0} ms, pire retard {:.0} ms, absences {}", p.gel, p.retard, p.absences);
        assert!(p.absences == 0 && p.gel <= 64.0 && p.retard < 200.0, "{perte} % : {p:?}");
        if perte == 0 {
            propre = debit;
        } else if perte >= 5 {
            assert!(debit > propre * 1.4, "une ligne qui perd reçoit tout deux fois");
        }
    }
}

/// La ligne de l'hôte passe un peu moins que ce que nous envoyons. En 1.15.7 la file montait de 100 ms par seconde et le jeu gelait.
#[test]
fn notre_trafic_ne_bouche_pas_la_ligne() {
    // Une ligne qui tombe d'un coup au tiers de notre débit prend une seconde de retard, au quart deux, le temps de s'en apercevoir.
    for (part, limite) in [(0.9, 900), (0.6, 900), (0.35, 1500), (0.25, 2600)] {
        let mut s = Salle::nouvelle(2);
        let debit = debit_normal(&mut s) * part;
        s.oublier();
        s.ligne = Ligne::Debit(debit);
        for k in 1..=5 {
            s.avancer(5000);
            s.dire(&format!("{:.0} % a {} s", part * 100.0, 5 * k));
        }
        let (p, ping) = (s.pire(), s.ping_max);
        println!("ligne a {:.0} % : pire gel {:.0} ms, pire retard {:.0} ms, ping max {ping} ms, absences {}", part * 100.0, p.gel, p.retard, p.absences);
        assert!(p.absences == 0 && p.gel <= 400.0 && p.retard <= f64::from(limite) && ping <= limite, "{part} : {p:?}, ping {ping}");
        assert!((1..PC).all(|i| s.erreur(i).abs() < 40.0), "l'heure commune tient");
        // La ligne revient : l'image est normale tout de suite, le plein rythme après la prudence du frein (trois crans de 30 s au plus).
        s.ligne = Ligne::Libre;
        s.avancer(5000);
        s.oublier();
        s.avancer(5000);
        let p = s.pire();
        println!("ligne a {:.0} % : 5 s apres son retour, pire gel {:.0} ms, pire retard {:.0} ms", part * 100.0, p.gel, p.retard);
        assert!(p.absences == 0 && p.gel <= 64.0 && p.retard < 200.0, "{p:?}");
        s.avancer(85_000);
        let retour = debit_normal(&mut s);
        let p = s.pire();
        println!("ligne a {:.0} % : retour a {:.0} % du debit normal, retard {:.0} ms", part * 100.0, 100.0 * retour * part / debit, p.retard);
        assert!(retour * part >= debit * 0.95 && p.absences == 0 && p.gel <= 64.0 && p.retard < 160.0, "{p:?}");
    }
}

/// Courbe de congestion imposée par un autre trafic : +2,3 s en 23 s, un palier, puis 10 s pour se vider.
fn courbe(t: f64) -> f64 {
    match t {
        t if t < 23_000.0 => t * 0.1,
        t if t < 31_000.0 => 2300.0,
        t => (2300.0 - (t - 31_000.0) * 0.23).max(0.0),
    }
}

#[test]
fn personne_ne_gele_quand_la_ligne_est_prise() {
    let mut s = Salle::nouvelle(3);
    let debut = s.t;
    for k in 1..=9 {
        s.avancer_avec(5000, |s| s.ligne = Ligne::Retard(courbe((s.t - debut) as f64)));
        s.dire(&format!("file a {} s", 5 * k));
    }
    let p = s.pire();
    println!("ligne prise : pire gel {:.0} ms, pire retard {:.0} ms, absences {}", p.gel, p.retard, p.absences);
    assert!(p.absences == 0 && p.gel <= 700.0, "chacun continue de bouger, en retard s'il le faut : {p:?}");
    assert!((1..PC).all(|i| s.erreur(i).abs() < 40.0), "l'heure commune tient");
    // L'hôte, lui, recevait tout à temps : il ne doit jamais croire les invités en retard.
    assert!((1..PC).all(|j| s.regards[0][j].retard < 200.0 && s.regards[0][j].gel <= 64.0), "{:?}", s.regards[0]);
    s.ligne = Ligne::Libre;
    s.avancer(8000);
    s.oublier();
    s.avancer(5000);
    let p = s.pire();
    assert!(p.absences == 0 && p.gel <= 64.0 && p.retard < 200.0, "retour au present : {p:?}");
}

/// Une coupure franche de trois secondes : le silence reste un silence, et rien n'en garde la trace.
#[test]
fn coupure_puis_retour_au_present() {
    let mut s = Salle::nouvelle(4);
    s.ligne = Ligne::Coupee;
    s.avancer(3000);
    assert!(s.noyaux[1].lire_etat(0, s.ici(1)).is_none(), "plus rien de frais depuis trois secondes");
    let t = s.t as f64;
    // Ce qui attendait arrive d'un coup, dans l'ordre.
    for (k, v) in s.vols.iter_mut().filter(|v| v.arrive == f64::MAX).enumerate() {
        v.arrive = t + 30.0 + k as f64 * 0.05;
    }
    s.ligne = Ligne::Libre;
    s.avancer(6000);
    s.oublier();
    s.avancer(5000);
    s.dire("apres coupure");
    let p = s.pire();
    assert!(p.absences == 0 && p.gel <= 64.0 && p.retard < 200.0, "{p:?}");
    assert!((1..PC).all(|i| s.erreur(i).abs() < 40.0), "l'heure commune tient");
}

/// Une seule ligne se bouche : celui qui la remplit ralentit, celui d'en face continue à plein rythme. En 1.15.9 les deux ralentissaient,
/// et l'hôte voyait saccader des invités dont la ligne allait très bien.
#[test]
fn seul_ralentit_celui_dont_la_ligne_est_bouchee() {
    type Episode = (&'static str, fn(f64) -> Ligne);
    let episodes: [Episode; 5] = [
        ("montee lente", |t| Ligne::Retard(courbe(t))),
        ("bloquee 900 ms", |t| Ligne::Retard(if t < 20_000.0 { 900.0 } else { 0.0 })),
        ("bloquee 400 ms", |t| Ligne::Retard(if t < 20_000.0 { 400.0 } else { 0.0 })),
        ("a-coups", |t| Ligne::Retard(if (t / 3000.0) as u64 % 2 == 0 { 600.0 } else { 0.0 })),
        ("35 %", |t| if t < 20_000.0 { Ligne::Debit(9.0) } else { Ligne::Libre }),
    ];
    for (nom, ligne) in episodes {
        for (graine, bouche) in (0..8).flat_map(|g| [(g, 0), (g, 1)]) {
            let mut s = Salle::nouvelle(100 + graine);
            s.de_qui = bouche;
            let debut = s.t;
            // Le plus fort frein de l'hôte vers l'invité 1, puis de l'invité 1 vers l'hôte.
            let mut freins = [0; 2];
            s.avancer_avec(40_000, |s| {
                // Un invité n'envoie qu'à l'hôte : la même gêne, pour le tiers du trafic.
                s.ligne = match ligne((s.t - debut) as f64) {
                    Ligne::Debit(d) if bouche == 1 => Ligne::Debit(d / 5.0),
                    l => l,
                };
                freins = [freins[0].max(s.noyaux[0].freins() >> 2 & 3), freins[1].max(s.noyaux[1].freins())];
            });
            if graine == 0 {
                println!("{nom}, ligne de {bouche} : frein au pire, hote vers invite {}, invite vers hote {}", freins[0], freins[1]);
            }
            assert!(freins[bouche] >= 2 && freins[1 - bouche] == 0, "{nom}, ligne de {bouche}, graine {graine} : {freins:?}");
            assert!((1..PC).all(|i| s.erreur(i).abs() < 40.0), "l'heure commune tient");
        }
    }
}

/// Une file qui dure des minutes ne retient qu'un sens. En 1.15.9, soixante secondes après son début, chacun réapprenait l'heure avec elle
/// et sautait de la moitié de ce retard ; une file légère la faussait déjà au bout de seize secondes.
#[test]
fn une_file_durable_ne_deplace_pas_l_heure() {
    for (bouche, retard) in [0, 1].into_iter().flat_map(|b| [100.0, 400.0, 900.0].map(|r| (b, r))) {
        for graine in 0..4 {
            let mut s = Salle::nouvelle(200 + graine);
            s.de_qui = bouche;
            s.ligne = Ligne::Retard(retard);
            let mut pire = [0.0_f64; PC];
            s.avancer_avec(180_000, |s| (1..PC).for_each(|i| pire[i] = pire[i].max(s.erreur(i).abs())));
            // Elle se vide : personne n'a rien à rattraper.
            s.ligne = Ligne::Libre;
            s.avancer_avec(20_000, |s| (1..PC).for_each(|i| pire[i] = pire[i].max(s.erreur(i).abs())));
            if graine == 0 {
                println!("file de {retard} ms sur la ligne de {bouche} pendant trois minutes : heure fausse de {:.0} et {:.0} ms au pire", pire[1], pire[2]);
            }
            assert!(pire.iter().all(|e| *e < 30.0), "file de {retard} ms sur la ligne de {bouche}, graine {graine} : {pire:?}");
        }
    }
}
