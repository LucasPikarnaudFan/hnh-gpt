//! La fenêtre se déplace : elle suit la souris, ne quitte jamais l'écran, revient au milieu, et se retrouve.

use super::essais::{FR, GRAND, cliquer, dessiner, etat_de};
use super::places::{self, Place};
use super::*;

/// Une souris sur un écran, comme dans la vraie : elle donne sa place à l'écran, et la fenêtre la ramène à elle.
struct Main {
    e: Etat,
    ecran: [u32; 2],
    taille: [f32; 2],
    t: Instant,
}

impl Main {
    fn neuve(ecran: [u32; 2]) -> Main {
        let mut e = etat_de(FR);
        let toile = dessiner(&mut e, &mut police::Polices::new(), ecran);
        Main { e, ecran, taille: [toile.l as f32, toile.h as f32], t: Instant::now() }
    }
    fn coin(&self) -> (f32, f32) {
        carte::coin_de(self.e.place, self.ecran, self.taille)
    }
    fn attendre(&mut self, ms: u64) {
        self.t += Duration::from_millis(ms);
    }
    fn bouger(&mut self, x: f32, y: f32) {
        self.e.suivre_souris((x, y));
        if matches!(self.e.prise, Some(Prise::Barre { .. })) {
            self.e.tirer(self.ecran, self.taille);
        } else {
            let c = self.coin();
            self.e.bouger(x - c.0, y - c.1, self.t);
        }
    }
    fn appuyer(&mut self, x: f32, y: f32) {
        (self.e.souris, self.e.a_la_souris) = ((x, y), true);
        let c = self.coin();
        self.e.appuyer(x - c.0, y - c.1, self.t);
    }
    /// Un point de la barre, loin de la croix.
    fn barre(&self) -> (f32, f32) {
        let b = self.e.mise.zones.iter().find(|z| z.1 == Cible::Barre).unwrap().0;
        (self.coin().0 + b.x + b.l * 0.5, self.coin().1 + b.milieu())
    }
    /// Toute la fenêtre est à l'écran, son ombre exceptée.
    fn dedans(&self) -> bool {
        let (o, c) = (dessin::ombre(self.taille), self.coin());
        c.0 + o.0 >= -1.0
            && c.1 + o.1 >= -1.0
            && c.0 + self.taille[0] - o.0 <= self.ecran[0] as f32 + 1.0
            && c.1 + self.taille[1] - o.1 <= self.ecran[1] as f32 + 1.0
    }
}

#[test]
fn elle_suit_la_souris_par_sa_barre() {
    let mut m = Main::neuve(GRAND);
    let (depart, (x, y)) = (m.coin(), m.barre());
    m.bouger(x - 80.0, y + 300.0);
    m.bouger(x, y + 300.0);
    assert!(!m.e.se_tire());
    m.bouger(x, y);
    assert!(m.e.se_tire(), "le pointeur le dit avant même qu'on appuie");
    m.appuyer(x, y);
    m.bouger(x + 210.0, y - 95.0);
    assert!(m.e.se_tire());
    let ici = m.coin();
    assert!((ici.0 - depart.0 - 210.0).abs() <= 1.0 && (ici.1 - depart.1 + 95.0).abs() <= 1.0, "{depart:?} -> {ici:?}");
    // Lâchée, elle ne bouge plus, et sa place est à garder.
    assert!(!m.e.a_ranger);
    m.e.relacher(m.t);
    assert!(m.e.a_ranger && m.e.ordres.is_empty());
    m.bouger(x, y + 400.0);
    assert_eq!(m.coin(), ici);
    // Fermée puis rouverte, elle est là où on l'a laissée.
    m.e.fermer(m.t);
    m.e.ouvrir(m.t);
    assert_eq!(m.coin(), ici);
    assert!(!m.e.se_tire());
    // Ailleurs que sur la barre, rien ne la déplace.
    m.appuyer(ici.0 + m.taille[0] * 0.6, ici.1 + m.taille[1] * 0.5);
    m.bouger(100.0, 100.0);
    m.e.relacher(m.t);
    assert_eq!(m.coin(), ici);
}

#[test]
fn elle_ne_quitte_jamais_l_ecran() {
    for ecran in [GRAND, [1920, 1080], [1280, 720], [3440, 1440], [3840, 2160], [1080, 1920]] {
        let mut m = Main::neuve(ecran);
        for vers in [(-5000.0, -5000.0), (9000.0, 9000.0), (-5000.0, 9000.0), (9000.0, 10.0), (10.0, 9000.0)] {
            let (x, y) = m.barre();
            m.attendre(1000);
            m.appuyer(x, y);
            m.bouger(vers.0, vers.1);
            assert!(m.dedans(), "{ecran:?} vers {vers:?} : {:?}", m.coin());
            m.e.relacher(m.t);
            // On peut toujours la reprendre par sa barre.
            let (x, y) = m.barre();
            assert!((0.0..ecran[0] as f32).contains(&x) && (0.0..ecran[1] as f32).contains(&y), "{ecran:?} : {x} {y}");
            // L'image change de taille : la même place, toujours à l'écran.
            for autre in [[1280, 720], [1920, 1080], [2560, 1080], [3840, 2160], [640, 480]] {
                let toile = dessiner(&mut m.e, &mut police::Polices::new(), autre);
                let garde = std::mem::replace(&mut m.ecran, autre);
                let taille = std::mem::replace(&mut m.taille, [toile.l as f32, toile.h as f32]);
                assert!(m.dedans(), "{ecran:?} puis {autre:?} : {:?}", m.coin());
                (m.ecran, m.taille) = (garde, taille);
            }
            dessiner(&mut m.e, &mut police::Polices::new(), ecran);
        }
    }
}

#[test]
fn deux_clics_sur_la_barre_la_remettent_au_milieu() {
    let mut m = Main::neuve(GRAND);
    let milieu = m.coin();
    let (x, y) = m.barre();
    m.appuyer(x, y);
    m.bouger(x + 300.0, y + 60.0);
    m.e.relacher(m.t);
    assert_ne!(m.coin(), milieu);
    // Deux clics lents, ou à deux endroits : rien.
    let (x, y) = m.barre();
    for (dx, ms) in [(0.0, 900), (60.0, 100)] {
        m.attendre(1000);
        m.appuyer(x, y);
        m.e.relacher(m.t);
        m.attendre(ms);
        m.appuyer(x + dx, y);
        m.e.relacher(m.t);
        assert_ne!(m.coin(), milieu, "{dx} {ms}");
    }
    m.attendre(1000);
    m.e.a_ranger = false;
    m.appuyer(x, y);
    m.e.relacher(m.t);
    assert!(!m.e.a_ranger, "un clic sans bouger ne change rien");
    m.attendre(180);
    m.appuyer(x + 2.0, y);
    assert_eq!(m.coin(), milieu);
    assert!(m.e.place.is_none() && m.e.a_ranger && m.e.prise == Some(Prise::Rien));
    // Un troisième clic dans la foulée la prend simplement.
    m.e.relacher(m.t);
    m.attendre(100);
    let (x, y) = m.barre();
    m.appuyer(x, y);
    assert!(matches!(m.e.prise, Some(Prise::Barre { .. })));
    // La croix n'est pas la barre.
    m.e.relacher(m.t);
    cliquer(&mut m.e, &Cible::Fermer);
    assert!(!m.e.ouverte);
}

#[test]
fn les_places_se_gardent_dans_leur_fichier() {
    let places: [Place; 2] = [Some((0.25, 0.7312)), None];
    let texte = places::ecrire(places);
    assert_eq!(places::lire(&texte), places);
    assert_eq!(places::lire(&places::ecrire([None, Some((0.5, 0.0))])), [None, Some((0.5, 0.0))]);
    assert_eq!(places::lire(&places::ecrire([None; 2])), [None; 2]);
    // Un fichier abîmé, ou écrit à la main : au milieu, jamais une faute.
    for casse in ["", "f4", "f4=", "f4=1", "f4=a,b", "f4=NaN,0.5", "f4=inf,0.2", "f4=2,0.5", "f4=-0.1,0.5", "\u{0}\u{1}=,"] {
        assert_eq!(places::lire(casse), [None; 2], "{casse:?}");
    }
    assert_eq!(places::lire("\u{feff}; mot\r\n F4 = 0.1 , 0.2 \r\nF10=0.3,0.4\r\nf4=0.5,0.6"), [Some((0.5, 0.6)), Some((0.3, 0.4))]);
}

/// Un menu de seize pages (le plus que la fenêtre en prenne) reste dans la fenêtre : elles se serrent, l'aide du bas leur laisse la place.
#[test]
fn beaucoup_de_pages_tiennent() {
    let mut p = police::Polices::new();
    for n in [1, 9, 12, 14, 16] {
        let pages: String = (0..n).map(|k| format!("C\tp{k}\treglages\tPage {k}\tRien.\nO\tp{k}.a\tt\tu\t0\t0\t1\t1\t0\t\t\tOption\tRien.\n")).collect();
        let mut e = etat_de(&format!("V\t2\tfr\t100\t94\t0\t1\n{pages}"));
        let toile = dessiner(&mut e, &mut p, GRAND);
        let taille = [toile.l as f32, toile.h as f32];
        let bas = taille[1] - dessin::ombre(taille).1;
        let zones: Vec<toile::Boite> = e.mise.zones.iter().filter(|z| matches!(z.1, Cible::Page(_))).map(|z| z.0).collect();
        assert_eq!(zones.len(), n);
        assert!(zones.iter().all(|z| z.bas() < bas - 8.0 && z.h > 20.0), "{n} pages : {:?}", zones.last());
        assert!(zones.windows(2).all(|z| z[0].bas() <= z[1].y + 0.5), "{n} pages");
    }
}

/// Un contour qui passe sous le bas de la page n'y laisse aucun pixel, à aucune hauteur.
#[test]
fn rien_ne_se_pose_hors_de_la_limite() {
    for demi in 0..80 {
        let mut t = toile::Toile::new(60, 60);
        let avant = t.limiter(toile::Boite::new(10.0, 10.0, 40.0, 20.0));
        for h in [20.0, 21.0, 22.0, 23.0] {
            let b = toile::Boite::new(4.0 + demi as f32 * 0.5, demi as f32 * 0.5, 30.0, h);
            t.contour(b, h * 0.5, 1.0, toile::teinte(0xFFFFFF));
            t.arrondi(b, h * 0.5, toile::teinte(0xFFFFFF));
            t.rond(b.x, b.y, 6.5, toile::teinte(0xFFFFFF));
        }
        t.remettre(avant);
        let dehors = (0..60 * 60).filter(|i| !((10..50).contains(&(i % 60)) && (10..30).contains(&(i / 60))) && t.px[*i] != [0; 4]).count();
        assert_eq!(dehors, 0, "à {demi} demi-pixels");
    }
}
