//! Les essais de la loi, sans jeu ni carte : sur un jeu inventé (des gens et des voitures en moins rendent des ms, après un
//! temps), puis sur des durées de vraies parties. Le vrai gain de la foule n'est pas mesuré : ici il est supposé, de rien
//! du tout à la moitié du tour, et la loi doit bien se tenir partout.

use super::*;

/// Une suite de hasards toujours la même.
struct Hasard(u64);

impl Hasard {
    /// De 0 à 1.
    fn un(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Autour de 0, d'un écart de 1.
    fn cloche(&mut self) -> f64 {
        (0..12).map(|_| self.un()).sum::<f64>() - 6.0
    }
}

/// Un jeu inventé. Les durées en ms, selon l'heure en secondes.
#[derive(Clone, Copy)]
struct Jeu {
    ips: u32,
    /// Le plafond d'images par seconde ; 0 : aucun.
    plafond: u32,
    duree: f64,
    /// Un tour sans personne, le travail de la carte, l'envoi.
    base: fn(f64) -> f64,
    carte: fn(f64) -> f64,
    envoi: f64,
    /// Ce que prennent tous les gens, toutes les voitures, toute la distance d'affichage.
    foule: f64,
    trafic: f64,
    dessin: f64,
    /// Le temps que met le monde à se vider ou à se remplir.
    retard: f64,
    /// Avec la génération d'images, le plafond attend dans le tour.
    generation: bool,
    /// Un tour sur tant est trois fois plus long ; 0 : jamais.
    longs: u32,
    arret: fn(f64) -> Option<Arret>,
    bornes: Bornes,
    graine: u64,
}

/// La ville : 26 ms de tour, 17 de carte.
fn ville() -> Jeu {
    Jeu {
        ips: 45,
        plafond: 0,
        duree: 600.0,
        base: |_| 12.0,
        carte: |_| 17.0,
        envoi: 12.0,
        foule: 8.0,
        trafic: 4.0,
        dessin: 2.0,
        retard: 10.0,
        generation: false,
        longs: 0,
        arret: |_| None,
        bornes: Bornes::default(),
        graine: 1,
    }
}

/// Ce que la loi a fait : ses fenêtres, et les niveaux à chaque changement, avec leur heure.
struct Partie {
    fenetres: Vec<(f64, Decision)>,
    niveaux: Vec<(f64, Niveaux)>,
}

impl Partie {
    fn neuve(loi: &Loi) -> Self {
        Self { fenetres: Vec::new(), niveaux: vec![(0.0, loi.niveaux())] }
    }

    fn noter(&mut self, t: f64, loi: &Loi, decision: Option<Decision>) {
        self.fenetres.extend(decision.map(|d| (t, d)));
        let n = loi.niveaux();
        if n != self.niveaux.last().unwrap().1 {
            self.niveaux.push((t, n));
        }
    }

    /// Combien de fois la foule est repartie dans l'autre sens après `depuis`, et de combien elle a bougé.
    fn sens(&self, depuis: f64) -> (usize, f32) {
        let foule: Vec<f32> = self.niveaux.iter().filter(|n| n.0 >= depuis).map(|n| n.1.foule).collect();
        let pas: Vec<bool> = foule.windows(2).filter(|p| p[0] != p[1]).map(|p| p[1] > p[0]).collect();
        let (bas, haut) = foule.iter().fold((f32::MAX, f32::MIN), |a, &f| (a.0.min(f), a.1.max(f)));
        (pas.windows(2).filter(|p| p[0] != p[1]).count(), (haut - bas).max(0.0))
    }

    /// L'image médiane des fenêtres après `depuis`.
    fn image(&self, depuis: f64) -> f32 {
        let mut v: Vec<f32> = self.fenetres.iter().filter(|f| f.0 >= depuis).map(|f| f.1.vue.image).collect();
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    }

    fn fin(&self) -> Niveaux {
        self.niveaux.last().unwrap().1
    }

    /// Ce qui ne doit arriver dans aucune partie : une borne passée, un pas trop grand, deux pas trop proches, une remontée
    /// plus vive que permis. Une partie sans arrêt.
    fn verifier(&self, bornes: &Bornes) {
        let mut remontee = f64::NEG_INFINITY;
        for (t, n) in &self.niveaux {
            for (part, b) in [(n.foule, bornes.foule), (n.trafic, bornes.trafic), (n.dessin, bornes.dessin)] {
                let milliemes = (part * 1000.0).round() as i32;
                assert!((b.bas..=b.haut).contains(&milliemes), "à {t:.0} s, {milliemes} hors de {b:?}");
            }
        }
        for p in self.niveaux.windows(2) {
            let ((a, avant), (b, apres)) = (p[0], p[1]);
            assert!(b - a >= 2.0 || a == 0.0, "deux gestes à {a:.1} et {b:.1} s");
            for (x, y) in [(avant.foule, apres.foule), (avant.trafic, apres.trafic), (avant.dessin, apres.dessin)] {
                assert!((x - y).abs() <= 0.0501, "un pas de {x} à {y}, à {b:.0} s");
            }
            assert!(avant.dessin == apres.dessin || avant.foule == apres.foule, "deux leviers à la fois, à {b:.0} s");
            if apres.foule > avant.foule {
                assert!(apres.foule - avant.foule <= 0.0201 && b - remontee >= 4.9, "remontée trop vive à {b:.0} s");
                remontee = b;
            }
        }
    }
}

fn jouer(j: Jeu) -> Partie {
    let mut loi = Loi::neuve(j.bornes);
    let mut partie = Partie::neuve(&loi);
    let mut h = Hasard(0x9E37_79B9_7F4A_7C15 ^ (j.graine * 0x1_0000_0001));
    let visee = Visee::neuve(j.ips, j.plafond);
    let plafond = if j.plafond == 0 { 0.0 } else { 1000.0 / f64::from(j.plafond) };
    let (mut t, mut gens, mut voitures, mut rapport_a) = (0.0, 1.0, 1.0, 0.0);
    let mut attente = Vec::new();
    while t < j.duree {
        let n = loi.niveaux();
        let mut calcul = ((j.base)(t) + j.foule * gens + j.trafic * voitures + j.dessin * f64::from(n.dessin)) * (0.06 * h.cloche()).exp();
        if j.longs != 0 && h.un() < 1.0 / f64::from(j.longs) {
            calcul *= 3.0;
        }
        // Un à-coup de temps en temps, comme en jeu.
        if h.un() < 0.004 {
            calcul += 10.0 + 50.0 * h.un();
        }
        let carte = (j.carte)(t) * (0.03 * h.cloche()).exp();
        let image = (calcul + 0.1).max(carte + 0.4).max(plafond).max(j.envoi + 0.2);
        let tour = match j.generation {
            true if image <= plafond + 0.01 => image - 0.1,
            true if carte + 0.4 >= calcul => image - 9.0 * h.un(),
            _ => calcul.min(image),
        };
        let dt = image / 1000.0;
        t += dt;
        gens += (f64::from(n.foule) - gens) * (dt / j.retard).min(1.0);
        voitures += (f64::from(n.trafic) - voitures) * (dt / j.retard).min(1.0);
        loi.image(image as f32, tour as f32);
        attente.push((carte as f32, j.envoi as f32));
        if t >= rapport_a {
            for (carte, envoi) in attente.drain(..) {
                loi.rapport(t, carte, envoi);
            }
            rapport_a = t + 1.0;
        }
        let decision = loi.decider(t, visee, (j.arret)(t));
        partie.noter(t, &loi, decision);
    }
    partie
}

/// 26 ms de tour pour 22,2 : la foule baisse jusqu'à tenir, puis ne bouge presque plus. Pareil si elle rend deux fois plus,
/// ou si le monde met longtemps à se vider.
#[test]
fn la_ville_trop_lourde_trouve_sa_cadence_et_s_y_tient() {
    let v = ville();
    for (nom, jeu, sens) in [
        ("ville", v, 2),
        ("la foule rend deux fois plus", Jeu { base: |_| 4.0, foule: 16.0, trafic: 8.0, ..v }, 4),
        ("le monde se vide lentement", Jeu { retard: 25.0, duree: 900.0, ..v }, 4),
    ] {
        for graine in 1..=8 {
            let p = jouer(Jeu { graine, ..jeu });
            p.verifier(&v.bornes);
            let (changements, _) = p.sens(0.0);
            let image = p.image(jeu.duree - 120.0);
            assert!(image <= 1000.0 / 45.0 + TENUE_MS, "{nom}, tirage {graine} : {image} ms");
            assert!(changements <= sens, "{nom}, tirage {graine} : {changements} demi-tours");
            assert!(p.sens(jeu.duree / 2.0).1 <= 0.05, "{nom}, tirage {graine} : elle bouge encore");
            // Pas plus bas que nécessaire, et la distance d'affichage intacte.
            assert!((0.5..0.85).contains(&p.fin().foule) && p.fin().foule == p.fin().trafic && p.fin().dessin == 1.0, "{nom} : {:?}", p.fin());
        }
    }
}

/// Une cible que rien n'atteint : tout va à sa borne, doucement, la distance en dernier, et y reste. Même si rien ne rend.
#[test]
fn hors_de_portee_tout_s_arrete_aux_bornes() {
    let v = ville();
    for jeu in [
        Jeu { ips: 60, base: |_| 18.0, carte: |_| 15.0, ..v },
        Jeu { base: |_| 26.0, foule: 0.0, trafic: 0.0, dessin: 0.0, bornes: Bornes::lire("dessin:72-100").unwrap(), ..v },
        Jeu { ips: 60, base: |_| 18.0, carte: |_| 15.0, bornes: Bornes::lire("foule:80-100, trafic:60-90 %, dessin:100-100").unwrap(), ..v },
    ] {
        let p = jouer(jeu);
        p.verifier(&jeu.bornes);
        let part = |milliemes: i32| milliemes as f32 / 1000.0;
        let b = jeu.bornes;
        assert_eq!((p.fin().foule, p.fin().trafic, p.fin().dessin), (part(b.foule.bas), part(b.trafic.bas), part(b.dessin.bas)));
        assert_eq!(p.niveaux[0].1.trafic, part(b.trafic.haut));
        assert_eq!(p.sens(0.0).0, 0);
        let arrivee = p.niveaux.iter().find(|n| n.1.foule == part(b.foule.bas)).unwrap().0;
        assert!(arrivee >= f64::from(b.foule.haut - b.foule.bas) / 1000.0 * 45.0, "en bas dès {arrivee:.0} s");
        let distance = p.niveaux.iter().find(|n| n.1.dessin < 1.0);
        assert!(distance.is_none_or(|d| d.0 >= arrivee), "la distance avant la foule");
        assert!(p.niveaux.windows(2).all(|d| d[0].1.dessin == d[1].1.dessin || d[1].0 - d[0].0 >= 9.9 || d[0].1.dessin == 1.0));
    }
}

/// Quand la carte tient, avec ou sans génération d'images, vider les rues ne rendrait rien : elles restent pleines.
#[test]
fn la_carte_qui_tient_garde_les_rues_pleines() {
    for generation in [false, true] {
        let p = jouer(Jeu { ips: 60, base: |_| 4.0, carte: |_| 28.0, generation, ..ville() });
        assert_eq!(p.niveaux.len(), 1, "génération {generation}");
        assert!(p.fenetres.iter().all(|f| f.1.tient == Tient::Carte));
    }
    // Sans le sommeil du pilote, le jeu attend la carte dans son tour, qui remplit l'image.
    let mut loi = Loi::neuve(Bornes::default());
    for i in 0..2000 {
        let t = f64::from(i) * 0.028;
        loi.image(28.0, 28.0);
        loi.rapport(t, 27.3, 15.0);
        if let Some(d) = loi.decider(t, Visee::neuve(60, 0), None) {
            assert_eq!((d.tient, d.geste), (Tient::Carte, Geste::Rien));
        }
    }
}

/// Des images toutes pareilles pendant `duree` secondes, pour 45 par seconde : l'image, le tour et la carte.
fn des_images(loi: &mut Loi, depart: f64, duree: f64, [image, tour, carte]: [f32; 3]) -> f64 {
    let mut t = depart;
    while t < depart + duree {
        t += f64::from(image) / 1000.0;
        loi.image(image, tour);
        loi.rapport(t, carte, 12.0);
        loi.decider(t, Visee::neuve(45, 0), None);
    }
    t
}

/// Un peu au-dessus de la cible, ou un peu au-dessus de ce que la carte laisse : rien ne bouge.
#[test]
fn la_zone_morte_ne_bouge_rien() {
    for (image, carte, bouge) in [(22.5, 17.0, false), (22.65, 17.0, false), (22.9, 17.0, true), (23.6, 22.0, false), (24.0, 22.0, true)] {
        let mut loi = Loi::neuve(Bornes::default());
        des_images(&mut loi, 0.0, 60.0, [image, image - 0.1, carte]);
        assert_eq!(loi.niveaux() != Niveaux::PLEINS, bouge, "image {image}, carte {carte}");
    }
}

/// La carte prend le relais d'une ville trop lourde : si le jeu a largement la place, les rues se remplissent ; s'il est juste
/// derrière elle, elles attendent.
#[test]
fn la_carte_qui_prend_le_relais_rend_les_rues() {
    for (tour, reviennent) in [(20.0, true), (28.0, false)] {
        let mut loi = Loi::neuve(Bornes::default());
        let t = des_images(&mut loi, 0.0, 30.0, [26.0, 25.9, 17.0]);
        // Le temps que la fenêtre à cheval sur les deux passe.
        let t = des_images(&mut loi, t, 6.0, [30.0, tour, 28.0]);
        let bas = loi.niveaux();
        assert!(bas.foule < 0.9);
        des_images(&mut loi, t, 300.0, [30.0, tour, 28.0]);
        assert_eq!(loi.niveaux(), if reviennent { Niveaux::PLEINS } else { bas }, "un tour de {tour} ms");
    }
}

/// Le jeu dépasse la carte, et tous deux la cible : la foule ne baisse que jusqu'à la carte.
#[test]
fn la_foule_ne_descend_pas_sous_la_carte() {
    for graine in 1..=8 {
        let jeu = Jeu { ips: 60, carte: |_| 22.0, graine, ..ville() };
        let p = jouer(jeu);
        p.verifier(&jeu.bornes);
        assert!((0.65..0.95).contains(&p.fin().foule) && p.fin().dessin == 1.0, "tirage {graine} : {:?}", p.fin());
    }
}

/// De la ville au calme à 300 s : tout revient, pas trop vite, puis plus rien ne bouge. Avec la génération d'images aussi,
/// où un tour remplit toujours l'image.
#[test]
fn le_calme_rend_tout() {
    let v = Jeu { ips: 60, base: |t| if t < 300.0 { 10.0 } else { -2.0 }, carte: |_| 12.0, duree: 900.0, ..ville() };
    for jeu in [v, Jeu { plafond: 60, ..v }, Jeu { plafond: 60, generation: true, ..v }] {
        for graine in 1..=4 {
            let p = jouer(Jeu { graine, ..jeu });
            p.verifier(&jeu.bornes);
            let bas = p.niveaux.iter().rfind(|n| n.0 < 300.0).unwrap().1;
            assert_eq!((bas.foule, bas.trafic, bas.dessin), (0.5, 0.5, 0.7));
            assert_eq!(p.fin(), Niveaux::PLEINS);
            let premiere = p.niveaux.iter().find(|n| n.0 >= 300.0).unwrap().0;
            let derniere = p.niveaux.last().unwrap().0;
            assert!(premiere <= 330.0 && derniere - premiere >= 120.0 && derniere <= 600.0, "de {premiere:.0} à {derniere:.0} s");
        }
    }
}

/// Une charge qui va et vient toutes les 45 s, comme au même endroit de la ville : l'attente s'allonge, les rues ne se
/// remplissent pas et ne se vident pas à chaque fois.
#[test]
fn une_charge_qui_va_et_vient_n_entraine_pas_la_foule() {
    let v = ville();
    for jeu in [
        Jeu { base: |t| if (t / 45.0) as u32 % 2 == 1 { 18.0 } else { 6.0 }, carte: |_| 28.0, generation: true, ..v },
        Jeu { base: |t| if (t / 45.0) as u32 % 2 == 1 { 14.0 } else { 8.0 }, ..v },
    ] {
        for graine in 1..=8 {
            let p = jouer(Jeu { duree: 1800.0, graine, ..jeu });
            p.verifier(&v.bornes);
            // 40 changements de charge en 30 minutes.
            let ((tous, _), (tard, ampleur)) = (p.sens(0.0), p.sens(900.0));
            assert!(tous <= 22 && tard <= 11 && ampleur <= 0.35, "tirage {graine} : {tous} demi-tours, dont {tard}, de {ampleur}");
        }
    }
}

/// Juste au bord du plafond d'images, avec la génération : la place ne se mesure pas, les essais sont rares et petits.
#[test]
fn au_bord_du_plafond_les_essais_sont_rares() {
    for graine in 1..=8 {
        let jeu = Jeu { ips: 60, plafond: 60, base: |_| 4.2, carte: |_| 12.0, generation: true, duree: 900.0, graine, ..ville() };
        let p = jouer(jeu);
        p.verifier(&jeu.bornes);
        let ((tous, _), (tard, ampleur)) = (p.sens(0.0), p.sens(450.0));
        assert!(tous <= 16 && tard <= 8 && ampleur <= 0.12, "tirage {graine} : {tous} demi-tours, dont {tard}, de {ampleur}");
        assert!(p.image(450.0) <= 1000.0 / 60.0 + 0.6, "{} ms", p.image(450.0));
    }
}

/// Un plafond d'images plus bas que la cible n'est pas la faute de la foule, ni une cible sous le plafond quand elle tient.
#[test]
fn un_plafond_d_images_ne_vide_pas_les_rues() {
    let calme = Jeu { base: |_| 2.0, carte: |_| 10.0, generation: true, ..ville() };
    for (ips, plafond) in [(60, 30), (60, 60), (45, 60), (60, 45)] {
        let p = jouer(Jeu { ips, plafond, ..calme });
        assert_eq!(p.niveaux.len(), 1, "{ips} sous {plafond}");
        assert!(p.fenetres.iter().all(|f| f.1.tient == Tient::Cadence));
    }
    assert_eq!(Visee::neuve(60, 0), Visee { ms: 1000.0 / 60.0, plafond: false });
    assert_eq!(Visee::neuve(45, 60), Visee { ms: 1000.0 / 45.0, plafond: false });
    assert_eq!(Visee::neuve(60, 60), Visee { ms: 1000.0 / 60.0, plafond: true });
    assert_eq!(Visee::neuve(60, 30), Visee { ms: 1000.0 / 30.0, plafond: true });
}

/// L'envoi qui tient ne touche qu'à la distance d'affichage.
#[test]
fn l_envoi_ne_touche_qu_a_la_distance() {
    let jeu = Jeu { ips: 60, base: |_| 2.0, envoi: 24.0, ..ville() };
    let p = jouer(jeu);
    p.verifier(&jeu.bornes);
    assert!(p.fenetres.iter().all(|f| f.1.tient == Tient::Envoi));
    assert_eq!((p.fin().foule, p.fin().trafic, p.fin().dessin), (1.0, 1.0, 0.7));
}

/// Des tours trois fois trop longs une fois sur douze ne changent pas la médiane, mais ce n'est pas le moment de remplir les
/// rues : le 95e centile retient la remontée.
#[test]
fn des_tours_longs_retiennent_la_remontee() {
    let v = Jeu { base: |t| if t < 100.0 { 12.0 } else { 5.0 }, ..ville() };
    let (lisse, heurte) = (jouer(v), jouer(Jeu { longs: 12, ..v }));
    assert_eq!(lisse.fin().foule, 1.0);
    let au_calme = |p: &Partie| p.niveaux.iter().rfind(|n| n.0 < 105.0).unwrap().1.foule;
    assert!(heurte.fin().foule <= au_calme(&heurte) && heurte.fin().foule < 0.9, "{:?}", heurte.fin());
}

/// Menu, cinématique, chargement : tout est au joueur tant que cela dure. Un menu ou un arrêt court reprend où il en était ;
/// après un long, tout repart d'en haut, sans se souvenir des mesures d'avant.
#[test]
fn un_arret_rend_tout_au_joueur() {
    for (raison, duree, reprend) in [
        (Arret::Menu, 5.0, true),
        (Arret::Menu, 500.0, true),
        (Arret::Cinematique, 10.0, true),
        (Arret::Cinematique, 60.0, false),
        (Arret::Chargement, 10.0, true),
        (Arret::Chargement, 60.0, false),
    ] {
        let visee = Visee::neuve(45, 0);
        let mut loi = Loi::neuve(Bornes::default());
        let mut t = 0.0;
        let ville = |loi: &mut Loi, t: &mut f64, secondes: f64| {
            let fin = *t + secondes;
            while *t < fin {
                *t += 0.026;
                loi.image(26.0, 25.9);
                loi.rapport(*t, 17.0, 12.0);
                loi.decider(*t, visee, None);
            }
        };
        ville(&mut loi, &mut t, 20.0);
        let avant = loi.niveaux();
        assert!(avant.foule < 0.9 && avant.foule > 0.5, "{avant:?}");
        // Le tout premier passage rend déjà tout, et une raison plus lourde l'emporte sur la première.
        let fin = t + duree;
        assert_eq!(loi.decider(t, visee, Some(Arret::Menu)), None);
        while t < fin {
            assert_eq!(loi.niveaux(), Niveaux::PLEINS, "{raison:?}");
            t += 0.026;
            loi.image(26.0, 25.9);
            assert_eq!(loi.decider(t, visee, Some(raison)), None);
        }
        assert_eq!(loi.decider(t, visee, None), None, "une fenêtre pleine d'avant l'arrêt");
        assert_eq!(loi.niveaux().foule, if reprend { avant.foule } else { 1.0 }, "{raison:?} de {duree} s");
        // Deux fenêtres neuves avant le premier geste.
        let repris = loi.niveaux();
        ville(&mut loi, &mut t, 4.9);
        assert_eq!(loi.niveaux(), repris);
        ville(&mut loi, &mut t, 0.3);
        assert!(loi.niveaux().foule < repris.foule);
    }
}

/// Des durées folles, des trous de plusieurs secondes, une horloge qui saute, trop peu d'images : rien ne casse, et rien ne
/// bouge sur ce qui n'est pas une image.
#[test]
fn les_durees_folles_ne_comptent_pas() {
    let visee = Visee::neuve(60, 0);
    let mut loi = Loi::neuve(Bornes::default());
    let folles = [f32::NAN, f32::INFINITY, -5.0, 0.0, 1e9, 400.0, 3000.0];
    let mut t = 0.0;
    for i in 0..20_000_usize {
        t += 0.016;
        let folle = folles[i % folles.len()];
        loi.image(folle, folles[(i / 7) % folles.len()]);
        loi.image(15.0, if i % 3 == 0 { f32::NAN } else { 9.0 });
        loi.rapport(t, folle, folle);
        if let Some(d) = loi.decider(t, visee, None) {
            assert_eq!((d.tient, d.geste, d.vue.image), (Tient::Cadence, Geste::Rien, 15.0));
        }
    }
    assert_eq!(loi.niveaux(), Niveaux::PLEINS);
    // Huit images par seconde ne sont pas une mesure ; une heure sans rien non plus, ni une horloge qui recule.
    let mut loi = Loi::neuve(Bornes::default());
    for i in 0..2000 {
        loi.image(125.0, 125.0);
        loi.rapport(f64::from(i) * 0.125, 20.0, 20.0);
        assert_eq!(loi.decider(f64::from(i) * 0.125, visee, None), None);
    }
    assert_eq!(loi.decider(1e6, visee, None), None);
    assert_eq!(loi.decider(0.0, visee, None), None);
    assert_eq!(loi.niveaux(), Niveaux::PLEINS);
}

/// Sans rapport du pilote, ou avec un rapport trop vieux, on ne sait pas qui tient : rien ne baisse, ce qui est bas remonte.
#[test]
fn sans_rapport_du_pilote_rien_ne_baisse() {
    let visee = Visee::neuve(45, 0);
    let mut loi = Loi::neuve(Bornes::default());
    let mut t = 0.0;
    let mut passer = |loi: &mut Loi, secondes: f64, image: f32, rapport: bool| {
        let (fin, mut derniere) = (t + secondes, None);
        while t < fin {
            t += f64::from(image) / 1000.0;
            loi.image(image, image - 0.1);
            if rapport {
                loi.rapport(t, 17.0, 12.0);
            }
            derniere = loi.decider(t, visee, None).or(derniere);
        }
        derniere.unwrap()
    };
    let d = passer(&mut loi, 60.0, 26.0, false);
    assert_eq!((d.tient, d.vue.rapport, loi.niveaux()), (Tient::Inconnu, None, Niveaux::PLEINS));
    assert_eq!(passer(&mut loi, 20.0, 26.0, true).tient, Tient::Jeu);
    // Le pilote se tait : cinq secondes plus tard, plus rien ne descend.
    passer(&mut loi, 8.0, 26.0, false);
    let bas = loi.niveaux();
    assert!(bas.foule < 0.9);
    assert_eq!(passer(&mut loi, 60.0, 26.0, false).tient, Tient::Inconnu);
    assert_eq!(loi.niveaux(), bas);
    passer(&mut loi, 200.0, 18.0, false);
    assert_eq!(loi.niveaux(), Niveaux::PLEINS);
}

#[test]
fn les_bornes_se_lisent_ou_se_refusent() {
    let b = |bas, haut| Borne { bas, haut };
    assert_eq!(Bornes::lire(""), Ok(Bornes::default()));
    assert_eq!(Bornes::lire("foule:50-100,trafic:50-100,dessin:70-100"), Ok(Bornes::default()));
    let lues = Bornes::lire(" trafic : 30 - 80 % ,, foule:60%-60% ").unwrap();
    assert_eq!(lues, Bornes { foule: b(600, 600), trafic: b(300, 800), dessin: b(700, 1000) });
    for faux in ["foule", "foule:50", "foule:100-50", "foule:0-100", "foule:50-150", "gens:50-100", "foule:x-100", "foule:50-100,trafic:-5-9"] {
        let refus = Bornes::lire(faux).unwrap_err();
        assert!(refus.contains("attendu"), "{faux} : {refus}");
    }
}

/// Une image de vraie partie : l'image, le tour, la carte occupée et l'envoi, en ms.
fn vraie(texte: &str) -> Vec<[f64; 4]> {
    texte
        .lines()
        .map(|l| {
            let mut v = l.split(' ').map(|v| v.parse::<f64>().unwrap() / 10.0);
            std::array::from_fn(|_| v.next().unwrap())
        })
        .collect()
}

/// Les durées d'une vraie partie, en boucle ; des gens et des voitures en moins raccourcissent le tour de `gain` au plus.
/// La carte et ce que le tour ne remplit pas restent comme ils étaient.
fn rejouer(images: &[[f64; 4]], ips: u32, plafond: u32, gain: f64) -> Partie {
    let mut loi = Loi::neuve(Bornes::default());
    let mut partie = Partie::neuve(&loi);
    let visee = Visee::neuve(ips, plafond);
    let court = if plafond == 0 { 0.0 } else { 1000.0 / f64::from(plafond) };
    let (mut t, mut gens, mut rapport_a) = (0.0, 1.0, 0.0);
    let mut attente = Vec::new();
    for [image, tour, carte, envoi] in images.iter().copied().cycle() {
        if t >= 600.0 {
            break;
        }
        let n = loi.niveaux();
        let allege = tour * (1.0 - gain * (1.0 - gens));
        let trou = (image - tour).max(0.0);
        let image = if trou < 0.5 { (allege + trou).max(carte * 1.06) } else { image }.max(court);
        let dt = image / 1000.0;
        t += dt;
        gens += (f64::from(n.foule + n.trafic) / 2.0 - gens) * dt / 10.0;
        loi.image(image as f32, allege.min(image) as f32);
        attente.push((carte as f32, envoi as f32));
        if t >= rapport_a {
            for (carte, envoi) in attente.drain(..) {
                loi.rapport(t, carte, envoi);
            }
            rapport_a = t + 1.0;
        }
        let decision = loi.decider(t, visee, None);
        partie.noter(t, &loi, decision);
    }
    partie
}

/// Cinq moments de vraies parties, des 27, 28 et 29 déc. : dans tous, avec un gain de rien à la moitié du tour, aucune borne
/// passée, aucun pas trop grand, et presque pas de demi-tour. Là où la carte tient, les rues restent pleines ; là où le jeu
/// tient et où la foule rend assez, la cadence est tenue.
#[test]
fn sur_de_vraies_parties() {
    let ville_generation = vraie(include_str!("parties/ville-generation.txt"));
    let presque_60 = vraie(include_str!("parties/presque-60.txt"));
    let ville_sans = vraie(include_str!("parties/ville-sans-generation.txt"));
    let calme = vraie(include_str!("parties/calme.txt"));
    let a1 = vraie(include_str!("parties/a1-lourde.txt"));
    for gain in [0.0, 0.25, 0.5] {
        for (nom, images, ips) in [
            ("ville, génération", &ville_generation, 60),
            ("ville, génération", &ville_generation, 45),
            ("presque 60", &presque_60, 60),
            ("ville, sans génération", &ville_sans, 60),
            ("ville, sans génération", &ville_sans, 45),
            ("calme", &calme, 60),
            ("banc, réglages lourds", &a1, 60),
            ("banc, réglages lourds", &a1, 45),
        ] {
            let p = rejouer(images, ips, 60, gain);
            p.verifier(&Bornes::default());
            let ((demi_tours, _), avant, apres) = (p.sens(0.0), p.fenetres[0].1.vue.image, p.image(300.0));
            println!("{nom}, {ips}, gain {gain} : {avant:.1} puis {apres:.1} ms, {:?}, {demi_tours} demi-tours", p.fin());
            assert!(demi_tours <= 10, "{nom}, {ips}, gain {gain} : {demi_tours} demi-tours");
            match nom {
                "calme" => assert_eq!(p.niveaux.len(), 1),
                "banc, réglages lourds" => assert!(p.niveaux.iter().all(|n| n.1.foule >= 0.9 && n.1.dessin == 1.0)),
                "presque 60" if gain > 0.0 => assert!(apres <= 1000.0 / 60.0 + TENUE_MS, "{apres} ms"),
                "ville, sans génération" if gain > 0.0 && ips == 45 => assert!(apres <= 1000.0 / 45.0 + TENUE_MS, "{apres} ms"),
                _ => assert!(p.fin().foule < 0.8),
            }
        }
    }
}

/// `HNH_REGULATEUR_PARTIES=<latence.csv>;<latence.csv>` : la loi sur des parties entières, qui ne lui répondent pas. Sans cette
/// variable, rien. Ce qu'elle doit tenir partout : ses bornes et ses pas ; en dessous de 5 ms de carte, un menu.
#[test]
fn sur_des_parties_entieres() {
    let Some(parties) = std::env::var_os("HNH_REGULATEUR_PARTIES") else { return };
    for chemin in std::env::split_paths(&parties) {
        let texte = std::fs::read_to_string(&chemin).unwrap_or_else(|e| panic!("{} : {e}", chemin.display()));
        for ips in [60, 45] {
            let mut loi = Loi::neuve(Bornes::default());
            let mut partie = Partie::neuve(&loi);
            let (mut avant, mut debut, mut rapport_a, mut attente) = (None, None, 0.0, Vec::new());
            for ligne in texte.lines().skip(1) {
                let v: Vec<u64> = ligne.split(',').map_while(|v| v.parse().ok()).collect();
                let &[_, _, depart, _, tour, _, envoi, _, _, carte, ..] = v.as_slice() else { continue };
                let t = depart.saturating_sub(*debut.get_or_insert(depart)) as f64 / 1e6;
                if let Some((avant, tour)) = avant.replace((depart, tour)) {
                    loi.image(depart.saturating_sub(avant) as f32 / 1000.0, tour as f32 / 1000.0);
                }
                attente.push((carte as f32 / 1000.0, envoi as f32 / 1000.0));
                if t >= rapport_a {
                    for (carte, envoi) in attente.drain(..) {
                        loi.rapport(t, carte, envoi);
                    }
                    rapport_a = t + 1.0;
                }
                let decision = loi.decider(t, Visee::neuve(ips, 60), (carte < 5000).then_some(Arret::Menu));
                partie.noter(t, &loi, decision);
            }
            assert!(partie.niveaux.iter().all(|n| (0.5..=1.0).contains(&n.1.foule) && (0.7..=1.0).contains(&n.1.dessin)));
            let part = |qui| partie.fenetres.iter().filter(|f| f.1.tient == qui).count() * 100 / partie.fenetres.len().max(1);
            println!(
                "{} : {ips} images/s, {} fenêtres ; tiennent : jeu {} %, carte {} %, envoi {} %, cadence {} % ; {} demi-tours",
                chemin.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy(),
                partie.fenetres.len(),
                part(Tient::Jeu),
                part(Tient::Carte),
                part(Tient::Envoi),
                part(Tient::Cadence),
                partie.sens(0.0).0
            );
        }
    }
}
