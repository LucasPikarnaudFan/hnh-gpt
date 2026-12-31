//! Le dessin de la fenêtre, et la carte des endroits où l'on clique : les deux naissent ensemble, ils ne peuvent pas se
//! contredire. Toutes les mesures sont celles d'un écran de 1440 lignes à 100 %, multipliées par une seule échelle.

use std::time::Instant;

use super::modele::{Genre, Rangee, Ton};
use super::police::{Polices, Style};
use super::toile::{Boite, Teinte, Toile, entre, teinte, voile};
use super::{CHERCHER, CLIGNOTER, Cible, Etat, Mise, REPLI, Zone};

// Palette de la navigation HNH Online.
const FOND: Teinte = teinte(0x06_11_29);
const COLONNE: Teinte = teinte(0x11_29_52);
const TEXTE: Teinte = teinte(0xF2_F7_FF);
const DOUX: Teinte = teinte(0xC0_D4_F1);
const FAIBLE: Teinte = teinte(0x8C_A5_C7);
const ACCENT: Teinte = teinte(0x90_C8_FF);
const COUCHANT: Teinte = teinte(0xBA_DC_FF);
const ALLUME: Teinte = teinte(0x89_D1_FD);
const CHAMP: Teinte = teinte(0x10_26_49);
const BORD: Teinte = teinte(0x44_67_99);
const RAIL: Teinte = teinte(0x25_44_74);
const REFUS: Teinte = teinte(0xFF_8E_A8);

const LARGEUR: f32 = 1400.0;
const HAUTEUR: f32 = 900.0;
/// Autour d'elle, pour son ombre.
const MARGE: f32 = 26.0;
const TITRE: f32 = 64.0;
const COTE: f32 = 336.0;
const PIED: f32 = 96.0;
const TETE: f32 = 88.0;
const RANGEE: f32 = 58.0;
const SECTION: f32 = 48.0;
const CATEGORIE: f32 = 56.0;
const BLANC: f32 = 24.0;
/// Les choix montrés d'un coup dans une liste, et la hauteur d'un choix.
const VUES: usize = 9;
const LIGNE: f32 = 42.0;

/// Les dessins de Windows, par leur nom côté menu.
fn icone(nom: &str) -> char {
    match nom {
        "joueur" => '\u{E77B}',
        "police" => '\u{EA18}',
        "armes" => '\u{E81D}',
        "vehicules" => '\u{E804}',
        "teleport" => '\u{E707}',
        "monde" => '\u{E909}',
        "argent" => '\u{E8C7}',
        "apparence" => '\u{E790}',
        "reglages" => '\u{E713}',
        "cles" => '\u{E8D7}',
        "meteo" => '\u{E753}',
        "objets" => '\u{E7B8}',
        "image" => '\u{E7F4}',
        "fluidite" => '\u{EC4A}',
        "effets" => '\u{E706}',
        "son" => '\u{E767}',
        "commandes" => '\u{E7FC}',
        "touches" => '\u{E765}',
        "souris" => '\u{E962}',
        "essais" => '\u{EA86}',
        _ => '\u{E10C}',
    }
}

include!("studio.rs");

/// L'ombre dépasse de tant autour de la fenêtre, pour une image de cette taille.
pub(super) fn ombre([l, h]: [f32; 2]) -> (f32, f32) {
    (l * MARGE / (LARGEUR + 2.0 * MARGE), h * MARGE / (HAUTEUR + 2.0 * MARGE))
}

/// L'échelle du dessin : la hauteur de l'écran, la taille choisie, et toujours assez petite pour tenir.
fn echelle(ecran: [u32; 2], taille: u32) -> f32 {
    let [l, h] = ecran.map(|v| v as f32);
    let voulue = h / 1440.0 * taille as f32 / 100.0;
    voulue.min(l * 0.96 / LARGEUR).min(h * 0.94 / HAUTEUR).max(0.35)
}

struct Dessin<'a> {
    t: Toile,
    p: &'a mut Polices,
    e: &'a Etat,
    k: f32,
    mise: Mise,
    clair: bool,
}

/// L'image de `e` pour cet écran, ce qu'on y touche, et où en sont la page et la liste une fois qu'elles ont suivi les flèches.
pub(super) fn peindre(e: &Etat, polices: &mut Polices, ecran: [u32; 2], t: Instant) -> (Toile, Mise, f32, Option<f32>) {
    let (taille, opacite) = e.modele.as_ref().map_or((100, 94), |m| (m.taille, m.opacite));
    let creation = e.atelier();
    let k = if creation {
        let [l, h] = ecran.map(|v| v as f32);
        (h / 1440.0 * taille as f32 / 100.0).clamp(h / 1680.0, h * 0.946 / 1160.0).min(l * 0.95 / 748.0).max(0.35)
    } else { echelle(ecran, taille) };
    let marge = (MARGE * k).round();
    // En mode aperçu ou ouverture manuelle, ne pas masquer le personnage
    // avec un grand panneau vide. La liste complète reste défilable.
    let (large, haut) = if creation {
        let contenu = e.page().map_or(0.0, |p| p.sections.iter().map(|s| {
            (if s.nom.is_empty() {0.0} else {SECTION}) + RANGEE * s.options.len() as f32
        }).sum::<f32>());
        (748.0, (contenu + 372.0).clamp(490.0,1160.0))
    } else { (LARGEUR, HAUTEUR) };
    let fenetre = Boite::new(marge, marge, (large * k).round(), (haut * k).round());
    let mut d = Dessin {
        t: Toile::new((fenetre.l + 2.0 * marge) as usize, (fenetre.h + 2.0 * marge) as usize),
        p: polices,
        e,
        k,
        mise: Mise { rangee: (RANGEE * k).round(), liste_vues: VUES, ..Mise::default() },
        clair: (t.duration_since(e.saisie.as_ref().map_or(t, |s| s.depuis)).as_millis() / CLIGNOTER.as_millis()).is_multiple_of(2),
    };
    let (defile, liste) = if creation {
        d.studio(fenetre, opacite as f32 / 100.0, e.vivant(t))
    } else { d.tout(fenetre, opacite as f32 / 100.0, e.vivant(t)) };
    (d.t, d.mise, defile, liste)
}

impl Dessin<'_> {
    fn u(&self, v: f32) -> f32 {
        (v * self.k).round()
    }
    /// Une épaisseur de trait : jamais moins d'un pixel.
    fn fin(&self, v: f32) -> f32 {
        (v * self.k).round().max(1.0)
    }
    fn s(&self, px: f32, gras: u16) -> Style {
        Style::new(px * self.k, gras)
    }
    fn mot(&self, fr: &'static str, en: &'static str) -> &'static str {
        if self.e.anglais { en } else { fr }
    }
    fn zone(&mut self, b: Boite, c: Cible) {
        self.mise.zones.push((b, c));
    }
    fn survole(&self, c: &Cible) -> bool {
        self.e.a_la_souris && self.e.survol.as_ref() == Some(c)
    }

    /// Un texte dont on connaît la place : à gauche, au milieu (0,5) ou à droite (1), centré en hauteur, raccourci s'il dépasse.
    fn texte(&mut self, b: Boite, s: Style, c: Teinte, cote: f32, texte: &str) -> f32 {
        let court = self.p.court(s, texte, b.l);
        #[cfg(test)]
        if court != texte {
            self.mise.coupes.push(texte.to_owned());
        }
        let l = self.p.largeur(s, &court);
        let y = self.p.ligne(s, b.milieu());
        self.p.ecrire(&mut self.t, s, b.x + ((b.l - l) * cote).max(0.0), y, c, &court)
    }

    fn dessin(&mut self, cx: f32, cy: f32, px: f32, c: Teinte, quoi: char) {
        let s = Style::icone(px * self.k);
        let mut tampon = [0u8; 4];
        let quoi = quoi.encode_utf8(&mut tampon);
        let l = self.p.largeur(s, quoi);
        let y = self.p.ligne(s, cy);
        self.p.ecrire(&mut self.t, s, cx - l * 0.5, y, c, quoi);
    }

    fn tout(&mut self, f: Boite, opacite: f32, vivant: bool) -> (f32, Option<f32>) {
        let r = self.u(16.0);
        self.t.ombre(Boite::new(f.x, f.y + self.u(4.0), f.l, f.h), r, self.u(22.0), 0.42);
        self.t.arrondi(f, r, voile(FOND, opacite));
        self.zone(f, Cible::Fond);
        self.barre(f);
        let corps = Boite::new(f.x, f.y + self.u(TITRE), f.l, f.h - self.u(TITRE));
        let trait_ = self.fin(1.0);
        self.t.plein(Boite::new(f.x, corps.y, f.l, trait_), voile(BORD, 0.8));
        let pret = self.e.modele.as_ref().is_some_and(|m| !m.pages.is_empty());
        let (mut defile, mut liste) = (0.0, None);
        if pret {
            let colonne = Boite::new(corps.x, corps.y + trait_, self.u(COTE), corps.h - trait_);
            self.colonne(colonne, r, opacite);
            let droite = Boite::new(colonne.droite(), corps.y + trait_, corps.l - colonne.l, corps.h - trait_);
            let pied = Boite::new(droite.x, droite.bas() - self.u(PIED), droite.l, self.u(PIED));
            defile = self.page(Boite::new(droite.x, droite.y, droite.l, droite.h - pied.h));
            self.pied(pied, vivant);
            liste = self.liste(f);
        } else {
            self.attente(corps);
        }
        self.t.contour(f, r, self.fin(1.0), voile(entre(BORD, ACCENT, 0.35), 0.9));
        (defile, liste)
    }

    fn barre(&mut self, f: Boite) {
        let b = Boite::new(f.x, f.y, f.l, self.u(TITRE));
        self.zone(b, Cible::Barre);
        let gros = self.s(27.0, 700);
        let y = self.p.ligne(gros, b.milieu());
        // De quoi la tirer : six points, plus vifs quand la souris est sur la barre.
        let tenue = matches!(self.e.prise, Some(super::Prise::Barre { .. }));
        let vive = tenue || self.survole(&Cible::Barre);
        if vive {
            let avant = self.t.limiter(b);
            let r = self.u(16.0);
            self.t.arrondi(Boite::new(b.x, b.y, b.l, b.h + r * 2.0), r, voile(CHAMP, 0.55));
            self.t.remettre(avant);
        }
        for k in 0..6u8 {
            let (cx, cy) = (b.x + self.u(18.0) + self.u(7.0) * f32::from(k % 2), b.milieu() + self.u(7.0) * (f32::from(k / 2) - 1.0));
            self.t.rond(cx, cy, (1.9 * self.k).max(1.0), if vive { ACCENT } else { FAIBLE });
        }
        let x = b.x + self.u(40.0);
        // Un soleil qui se couche, comme dans le launcher.
        let puce = Boite::new(x, b.milieu() - self.u(11.0), self.u(22.0), self.u(22.0));
        self.t.arrondi_degrade(puce, puce.h * 0.5, COUCHANT, ACCENT);
        let espace = self.u(10.0);
        let mut fin = puce.droite() + self.u(14.0);
        let titre = self.e.modele.as_ref().and_then(|m| m.titre.as_ref()).map_or("Mods", |t| &t.0);
        for (mot, c) in [("HNH", TEXTE), ("·", ACCENT), (titre, TEXTE)] {
            fin = self.p.ecrire(&mut self.t, gros, fin, y, c, mot) + espace;
        }
        let c = self.u(40.0);
        let croix = Boite::new(b.droite() - self.u(14.0) - c, b.milieu() - c * 0.5, c, c);
        self.zone(croix, Cible::Fermer);
        let dessus = self.survole(&Cible::Fermer);
        if dessus {
            self.t.arrondi(croix, self.u(9.0), voile(REFUS, 0.9));
        }
        let (cx, cy, d, e) = (croix.x + c * 0.5, croix.milieu(), self.u(7.0), (2.2 * self.k).max(1.2));
        let teinte_ = if dessus { FOND } else { DOUX };
        self.t.trait_((cx - d, cy - d), (cx + d, cy + d), e, teinte_);
        self.t.trait_((cx - d, cy + d), (cx + d, cy - d), e, teinte_);
        let petit = self.s(18.0, 400);
        let etat = self.e.modele.as_ref().map(|m| m.etat.clone()).unwrap_or_default();
        let place = Boite::new(fin + self.u(20.0), b.y, croix.x - self.u(20.0) - fin - self.u(20.0), b.h);
        self.texte(place, petit, FAIBLE, 1.0, &etat);
    }

    fn colonne(&mut self, b: Boite, r: f32, opacite: f32) {
        // Plus sombre que la page, et ronde en bas à gauche comme la fenêtre.
        let avant = self.t.limiter(b);
        self.t.arrondi(Boite::new(b.x, b.y - r * 2.0, b.l + r * 2.0, b.h + r * 2.0), r, voile(COLONNE, 0.75 * opacite));
        self.t.remettre(avant);
        let trait_ = self.fin(1.0);
        self.t.plein(Boite::new(b.droite() - trait_, b.y, trait_, b.h), voile(BORD, 0.6));
        let e = self.e;
        let Some(m) = &e.modele else { return };
        // Des pages nombreuses se serrent plutôt que de sortir de la fenêtre.
        let h = self.u(CATEGORIE).min((b.h - self.u(32.0)) / m.pages.len().max(1) as f32);
        let marge = self.u(14.0);
        let mut y = b.y + self.u(16.0);
        for (k, page) in m.pages.iter().enumerate() {
            let ligne = Boite::new(b.x + marge, y, b.l - 2.0 * marge - trait_, h - self.u(4.0));
            self.zone(ligne, Cible::Page(k));
            let choisie = k == e.page;
            let dessus = self.survole(&Cible::Page(k));
            let rond = self.u(11.0);
            if choisie {
                self.t.arrondi(ligne, rond, voile(entre(CHAMP, ACCENT, 0.16), 0.95));
                if e.zone == Zone::Colonne && !e.a_la_souris {
                    self.t.contour(ligne, rond, self.fin(2.0), ACCENT);
                }
                let h = ligne.h * 0.5;
                self.t.arrondi(Boite::new(ligne.x, ligne.milieu() - h * 0.5, self.u(4.0).max(2.0), h), self.u(2.0), ACCENT);
            } else if dessus {
                self.t.arrondi(ligne, rond, voile(CHAMP, 0.8));
            }
            let c = if choisie { ACCENT } else if dessus { TEXTE } else { DOUX };
            self.dessin(ligne.x + self.u(34.0), ligne.milieu(), 23.0, c, icone(&page.icone));
            // Les cases des réglages ne sont pas des mods : pas de compte à côté.
            let allumees = if m.reglages() || page.icone == "reglages" { 0 } else { page.compte.map_or_else(|| e.allumees(page), |n| n as usize) };
            let mut fin = ligne.droite() - self.u(12.0);
            if allumees > 0 {
                // Combien d'options y sont allumées.
                let petit = self.s(17.0, 600);
                let n = allumees.to_string();
                let l = (self.p.largeur(petit, &n) + self.u(16.0)).max(self.u(28.0));
                let pastille = Boite::new(fin - l, ligne.milieu() - self.u(13.0), l, self.u(26.0));
                self.t.arrondi(pastille, pastille.h * 0.5, voile(ALLUME, 0.2));
                self.texte(pastille, petit, ALLUME, 0.5, &n);
                fin = pastille.x - self.u(8.0);
            }
            let x = ligne.x + self.u(62.0);
            let style = self.s(22.0, if choisie { 600 } else { 400 });
            self.texte(Boite::new(x, ligne.y, fin - x, ligne.h), style, if choisie || dessus { TEXTE } else { DOUX }, 0.0, &page.nom);
            y += h;
        }
        // En bas, comment s'en servir : autant de lignes que les pages en laissent, « fermer » la dernière à partir.
        let touche = m.titre.as_ref().map_or("F4", |t| &t.1);
        let sortir = if e.anglais { format!("{touche} or Esc") } else { format!("{touche} ou Échap") };
        let aides: [[&str; 2]; 6] = [
            [self.mot("Manette", "Gamepad"), self.mot("View et croix haut", "View and D-pad up")],
            [self.mot("Barre du haut", "Top bar"), self.mot("déplacer", "move")],
            [self.mot("Souris", "Mouse"), self.mot("clic, glisser, molette", "click, drag, wheel")],
            [self.mot("Flèches", "Arrows"), self.mot("choisir et régler", "pick and change")],
            [self.mot("Entrée", "Enter"), self.mot("valider", "confirm")],
            [&sortir, self.mot("fermer", "close")],
        ];
        // Les réglages (F10) ont leur propre combinaison.
        let aides = &aides[usize::from(m.reglages())..];
        let (gras, petit) = (self.s(17.0, 600), self.s(17.0, 400));
        let pas = self.u(27.0);
        let bas = b.bas() - self.u(18.0);
        let tient = (((bas - y - self.u(8.0)) / pas).max(0.0) as usize).min(aides.len());
        let mut y = bas - pas * tient as f32;
        for &[touche, geste] in &aides[aides.len() - tient..] {
            let ligne = Boite::new(b.x + self.u(26.0), y, b.l - self.u(40.0), pas);
            let x = self.texte(ligne, gras, DOUX, 0.0, touche) + self.u(8.0);
            self.texte(Boite::new(x, y, ligne.droite() - x, pas), petit, FAIBLE, 0.0, geste);
            y += pas;
        }
    }

    /// La page de la catégorie choisie ; rend où elle en est de son défilement.
    fn page(&mut self, b: Boite) -> f32 {
        let e = self.e;
        let Some(page) = e.page() else { return 0.0 };
        let blanc = self.u(BLANC);
        if !e.atelier() {
        let (nom, resume) = (self.s(31.0, 600), self.s(20.0, 400));
        let x = b.x + blanc + self.u(8.0);
        self.texte(Boite::new(x, b.y + self.u(14.0), b.l - 2.0 * blanc, self.u(40.0)), nom, TEXTE, 0.0, &page.nom);
        self.texte(Boite::new(x, b.y + self.u(52.0), b.l - 2.0 * blanc, self.u(28.0)), resume, DOUX, 0.0, &page.resume);
        }
        let bandeau = if e.atelier() { 0.0 } else { self.u(TETE) };
        let vue = Boite::new(b.x, b.y + bandeau, b.l, b.h - bandeau);
        let (rangee, section) = (self.u(RANGEE), self.u(SECTION));
        // D'abord la hauteur de tout, et où est la rangée visée.
        let mut haut = 0.0;
        let mut visee = None;
        let depliee = e.depliee();
        let avancees: usize = page.sections.iter().filter(|s| s.avancee).map(|s| s.options.len()).sum();
        for passe in [false, true] {
            if passe && avancees > 0 {
                if e.visee.as_deref() == Some(REPLI) {
                    visee = Some((haut, rangee));
                }
                haut += rangee;
            }
            for s in page.sections.iter().filter(|s| s.avancee == passe && (!passe || depliee)) {
                let debut = haut;
                haut += if s.nom.is_empty() { 0.0 } else { section };
                for (k, r) in s.options.iter().enumerate() {
                    if e.visee.as_deref() == Some(&r.id) {
                        // La première emmène le titre de sa section.
                        visee = Some(if k == 0 { (debut, haut + rangee - debut) } else { (haut, rangee) });
                    }
                    haut += rangee;
                }
            }
        }
        let total = haut + self.u(14.0);
        let max = (total - vue.h).max(0.0);
        let mut defile = e.defile.get(e.page).copied().unwrap_or(0.0).clamp(0.0, max);
        if let Some((y, h)) = visee.filter(|_| e.suivre) {
            defile = defile.min(y).max(y + h + self.u(10.0) - vue.h).clamp(0.0, max);
        }
        self.mise.defile_max = max;
        let avant = self.t.limiter(vue);
        let ligne = |y: f32| Boite::new(b.x + blanc, vue.y + y - defile, b.l - 2.0 * blanc, rangee);
        let mut y = 0.0;
        for passe in [false, true] {
            if passe && avancees > 0 {
                self.repli(ligne(y), &vue, avancees, depliee);
                y += rangee;
            }
            for s in page.sections.iter().filter(|s| s.avancee == passe && (!passe || depliee)) {
                if e.atelier() {
                    let haut = rangee * s.options.len() as f32 + if s.nom.is_empty(){0.0}else{section};
                    let carte = Boite::new(b.x+self.u(16.0),vue.y+y-defile+self.u(3.0),b.l-self.u(32.0),haut-self.u(7.0));
                    if carte.commun(&vue).h > 0.0 {
                        self.t.arrondi_degrade(carte,self.u(21.0),teinte(0x15_36_70),teinte(0x0E_23_46));
                        self.t.contour(carte,self.u(21.0),self.fin(1.0),voile(BORD,0.76));
                    }
                }
                if !s.nom.is_empty() {
                    let mut l = ligne(y);
                    l.h = section;
                    self.section(l, &vue, &s.nom);
                    y += section;
                }
                for r in &s.options {
                    self.rangee(ligne(y), &vue, r);
                    y += rangee;
                }
            }
        }
        self.t.remettre(avant);
        if defile > 0.0 {
            // Ce qui est passé au-dessus s'arrête à un trait, pas dans le vide.
            let trait_ = self.fin(1.0);
            self.t.plein(Boite::new(b.x + blanc, vue.y, b.l - 2.0 * blanc, trait_), voile(BORD, 0.8));
        }
        if max > 0.0 {
            // L'ascenseur dit qu'il y a encore quelque chose en dessous.
            let rail = Boite::new(b.droite() - self.u(15.0), vue.y + self.u(4.0), self.u(7.0).max(4.0), vue.h - self.u(8.0));
            let long = (rail.h * vue.h / total).max(self.u(40.0));
            let course = rail.h - long;
            let pouce = Boite::new(rail.x, rail.y + course * defile / max, rail.l, long);
            self.mise.course = course;
            self.t.arrondi(rail, rail.l * 0.5, voile(RAIL, 0.35));
            let tenu = matches!(e.prise, Some(super::Prise::Ascenseur { .. })) || self.survole(&Cible::Ascenseur);
            self.t.arrondi(pouce, rail.l * 0.5, if tenu { ACCENT } else { voile(DOUX, 0.55) });
            let large = Boite::new(rail.x - self.u(5.0), pouce.y, rail.l + self.u(10.0), pouce.h);
            self.zone(large, Cible::Ascenseur);
        }
        defile
    }

    fn section(&mut self, b: Boite, vue: &Boite, nom: &str) {
        if b.commun(vue).h <= 0.0 {
            return;
        }
        let style = if self.e.atelier() { self.s(21.0, 700) } else { self.s(19.0, 600) };
        let texte = Boite::new(b.x + self.u(8.0), b.y + self.u(10.0), b.l - self.u(16.0), b.h - self.u(10.0));
        let fin = self.texte(texte, style, ACCENT, 0.0, nom);
        let y = texte.milieu().round();
        let trait_ = self.fin(1.0);
        self.t.plein(Boite::new(fin + self.u(14.0), y, b.droite() - fin - self.u(14.0), trait_), voile(BORD, 0.55));
    }

    fn repli(&mut self, b: Boite, vue: &Boite, combien: usize, ouvert: bool) {
        let visible = b.commun(vue);
        if visible.h <= 0.0 {
            return;
        }
        self.zone(visible, Cible::Repli);
        let vise = self.e.zone == Zone::Page && self.e.visee.as_deref() == Some(REPLI);
        let b = Boite::new(b.x, b.y + self.u(8.0), b.l, b.h - self.u(14.0));
        self.t.arrondi(b, self.u(10.0), voile(CHAMP, if vise { 0.95 } else { 0.5 }));
        if vise && !self.e.a_la_souris {
            self.t.contour(b, self.u(10.0), self.fin(2.0), ACCENT);
        }
        let c = if vise { TEXTE } else { DOUX };
        self.t.chevron(b.x + self.u(28.0), b.milieu(), self.u(14.0), if ouvert { 0 } else { 1 }, (2.2 * self.k).max(1.2), c);
        let style = self.s(20.0, 600);
        let texte = format!("{} ({combien})", self.mot("Options avancées", "Advanced options"));
        self.texte(Boite::new(b.x + self.u(52.0), b.y, b.l - self.u(70.0), b.h), style, c, 0.0, &texte);
    }

    fn rangee(&mut self, b: Boite, vue: &Boite, r: &Rangee) {
        let visible = b.commun(vue);
        if visible.h <= 0.0 {
            return;
        }
        let e = self.e;
        let vise = e.zone == Zone::Page && e.visee.as_deref() == Some(&r.id);
        self.zone(visible, Cible::Rangee(r.id.clone()));
        let case = Boite::new(b.x, b.y + self.u(2.0), b.l, b.h - self.u(4.0));
        if vise {
            self.t.arrondi(case, self.u(10.0), voile(CHAMP, 0.72));
            let h = case.h * 0.5;
            self.t.arrondi(Boite::new(case.x, case.milieu() - h * 0.5, self.u(4.0).max(2.0), h), self.u(2.0), ACCENT);
        } else {
            let trait_ = self.fin(1.0);
            self.t.plein(Boite::new(b.x + self.u(8.0), b.bas() - trait_, b.l - self.u(16.0), trait_), voile(BORD, 0.28));
        }
        // De droite à gauche : les boutons de la rangée, sa commande, puis le nom avec ce qui reste.
        let mut fin = b.droite() - self.u(16.0);
        for (k, (_, verbe)) in r.boutons.iter().enumerate().rev() {
            fin = self.bouton(fin, &case, vue, verbe, Cible::Bouton(r.id.clone(), k), r.utilisable, vise && e.sous == k + 1) - self.u(10.0);
        }
        if !r.boutons.is_empty() {
            fin -= self.u(4.0);
        }
        let vise_la = vise && e.sous == 0;
        fin = match r.genre {
            Genre::Bouton => self.bouton(fin, &case, vue, &r.texte, Cible::Commande(r.id.clone()), r.utilisable, vise_la),
            Genre::Bascule => self.interrupteur(fin, &case, vue, r, vise_la),
            Genre::Nombre | Genre::Crans => self.nombre(fin, &case, vue, r, vise_la),
            Genre::Choix => self.choix(fin, &case, vue, r, vise_la),
            Genre::Info => {
                let style = self.s(21.0, 600);
                let l = self.p.largeur(style, &r.texte).min(self.u(460.0));
                self.texte(Boite::new(fin - l, case.y, l + 1.0, case.h), style, ALLUME, 0.0, &r.texte);
                fin - l
            }
        } - self.u(16.0);
        let mut x = b.x + self.u(20.0);
        if let Some(c) = r.couleur {
            // Sa couleur sur la carte et au-dessus de sa tête, ou s'il est en jeu.
            let rayon = self.u(7.0);
            self.t.rond(x + rayon, case.milieu(), rayon, teinte(c));
            x += rayon * 2.0 + self.u(12.0);
        }
        let style = self.s(22.0, 400);
        let petit = self.s(17.0, 400);
        let marque = if r.refusee {
            Some((self.mot("refusé", "refused"), REFUS))
        } else if r.redemarrage {
            Some((self.mot("au redémarrage", "after restart"), COUCHANT))
        } else if r.essai && !e.atelier() {
            Some((self.mot("à l’essai", "trial"), COUCHANT))
        } else {
            None
        };
        let place = marque.map_or(0.0, |(m, _)| self.p.largeur(petit, m) + self.u(18.0) + self.u(12.0));
        let c = if !r.utilisable { FAIBLE } else { TEXTE };
        let x = self.texte(Boite::new(x, case.y, fin - place - x, case.h), style, c, 0.0, &r.nom);
        if let Some((m, c)) = marque {
            let l = self.p.largeur(petit, m) + self.u(18.0);
            let pastille = Boite::new(x + self.u(12.0), case.milieu() - self.u(12.0), l, self.u(25.0));
            self.t.contour(pastille, pastille.h * 0.5, self.fin(1.0), voile(c, 0.7));
            self.texte(pastille, petit, voile(c, 0.95), 0.5, m);
        }
    }

    /// Un bouton contre `fin` ; rend son bord gauche.
    #[allow(clippy::too_many_arguments)]
    fn bouton(&mut self, fin: f32, case: &Boite, vue: &Boite, verbe: &str, cible: Cible, utilisable: bool, vise: bool) -> f32 {
        let style = self.s(20.0, 600);
        let l = (self.p.largeur(style, verbe) + self.u(40.0)).max(self.u(112.0));
        let h = self.u(38.0);
        let b = Boite::new(fin - l, case.milieu() - h * 0.5, l, h);
        let dessus = utilisable && (self.survole(&cible) || vise && !self.e.a_la_souris);
        let r = if self.e.atelier() { h * 0.5 } else { self.u(9.0) };
        let principal = utilisable && self.e.atelier() && matches!(&cible,
            Cible::Commande(id) if id == "online.perso.enregistrer" || id == "online.perso.ouvrir");
        if principal && !dessus {
            self.t.arrondi_degrade(b, r, teinte(0xC4_E5_FF), teinte(0x79_B7_FF));
        } else if dessus {
            self.t.arrondi_degrade(b, r, ACCENT, entre(ACCENT, COUCHANT, 0.45));
        } else {
            self.t.arrondi(b, r, voile(CHAMP, if utilisable { 1.0 } else { 0.5 }));
            self.t.contour(b, r, self.fin(1.0), if utilisable { entre(BORD, ACCENT, 0.25) } else { voile(BORD, 0.6) });
        }
        self.texte(b, style, if dessus || principal { FOND } else if utilisable { TEXTE } else { FAIBLE }, 0.5, verbe);
        self.zone(b.commun(vue), cible);
        b.x
    }

    fn interrupteur(&mut self, fin: f32, case: &Boite, vue: &Boite, r: &Rangee, vise: bool) -> f32 {
        let allume = self.e.valeur(r) != 0.0;
        let (l, h) = (self.u(58.0), self.u(30.0));
        let b = Boite::new(fin - l, case.milieu() - h * 0.5, l, h);
        let force = if r.utilisable { 1.0 } else { 0.45 };
        let cible = Cible::Commande(r.id.clone());
        if allume {
            self.t.arrondi(b, h * 0.5, voile(ALLUME, force));
        } else {
            self.t.arrondi(b, h * 0.5, voile(RAIL, force));
            self.t.contour(b, h * 0.5, self.fin(1.0), voile(BORD, force));
        }
        if vise && !self.e.a_la_souris || self.survole(&cible) && r.utilisable {
            let m = self.fin(3.0);
            self.t.contour(Boite::new(b.x - m, b.y - m, b.l + 2.0 * m, b.h + 2.0 * m), h * 0.5 + m, self.fin(1.5), voile(ACCENT, 0.9));
        }
        let rond = h * 0.5 - self.u(4.0);
        let cx = if allume { b.droite() - h * 0.5 } else { b.x + h * 0.5 };
        let cy = b.milieu();
        self.t.rond(cx, cy, rond, if allume { FOND } else { voile(DOUX, force) });
        if allume {
            // Une coche : l'état se lit aussi sans la couleur.
            let d = rond * 0.5;
            let e = (2.4 * self.k).max(1.4);
            self.t.trait_((cx - d, cy + d * 0.1), (cx - d * 0.2, cy + d * 0.75), e, ALLUME);
            self.t.trait_((cx - d * 0.2, cy + d * 0.75), (cx + d, cy - d * 0.65), e, ALLUME);
        }
        let style = self.s(19.0, 400);
        let mot = if allume { self.mot("Activé", "On") } else { self.mot("Désactivé", "Off") };
        let place = self.u(110.0);
        let texte = Boite::new(b.x - self.u(14.0) - place, case.y, place, case.h);
        self.texte(texte, style, if allume { voile(ALLUME, force) } else { voile(FAIBLE, 1.0) }, 1.0, mot);
        // La zone prend aussi le mot : plus facile à viser.
        let large = self.p.largeur(style, mot);
        self.zone(Boite::new(texte.droite() - large, case.y, b.droite() - texte.droite() + large, case.h).commun(vue), cible);
        texte.droite() - large
    }

    fn nombre(&mut self, fin: f32, case: &Boite, vue: &Boite, r: &Rangee, vise: bool) -> f32 {
        let e = self.e;
        let v = e.valeur(r);
        let crans = r.genre == Genre::Crans;
        let (l, h) = (self.u(if crans { 174.0 } else { 150.0 }), self.u(38.0));
        let b = Boite::new(fin - l, case.milieu() - h * 0.5, l, h);
        let force = if r.utilisable { 1.0 } else { 0.5 };
        let cible = Cible::Valeur(r.id.clone());
        let rond = self.u(8.0);
        self.t.arrondi(b, rond, voile(CHAMP, force));
        let style = self.s(21.0, 600);
        let saisie = e.saisie.as_ref().filter(|s| s.id == r.id);
        if let Some(s) = saisie {
            let bord = if s.faux { REFUS } else { ACCENT };
            self.t.arrondi(b, rond, teinte(0x07_19_38));
            self.t.contour(b, rond, self.fin(2.0), bord);
            let dedans = b.dedans(self.u(6.0));
            if s.neuve && !s.texte.is_empty() {
                // Tout est choisi : le premier chiffre remplace.
                let large = self.p.largeur(style, &s.texte) + self.u(8.0);
                let fond = Boite::new(b.x + (b.l - large) * 0.5, b.y + self.u(7.0), large, b.h - self.u(14.0));
                self.t.arrondi(fond, self.u(3.0), voile(ACCENT, 0.45));
            }
            let fin = self.texte(dedans, style, TEXTE, 0.5, &s.texte);
            if self.clair && !s.neuve || s.texte.is_empty() && self.clair {
                let x = if s.texte.is_empty() { b.x + b.l * 0.5 } else { fin + self.fin(1.0) };
                self.t.plein(Boite::new(x, b.y + self.u(8.0), self.fin(2.0), b.h - self.u(16.0)), ACCENT);
            }
        } else {
            let ouverte = e.liste.as_ref().is_some_and(|l| l.id == r.id);
            let dessus = r.utilisable && (ouverte || self.survole(&cible) || vise && !e.a_la_souris);
            self.t.contour(b, rond, self.fin(if dessus { 2.0 } else { 1.0 }), if dessus { ACCENT } else { voile(BORD, force) });
            let texte = if crans { r.choix.get(v as usize).cloned().unwrap_or_default() } else { r.ecrire(v, e.anglais) };
            self.texte(b.dedans(self.u(6.0)), if crans { self.s(20.0, 600) } else { style }, if r.utilisable { TEXTE } else { FAIBLE }, 0.5, &texte);
            if ouverte {
                self.mise.zones.push((b, Cible::Liste));
            }
        }
        self.zone(b.commun(vue), cible);
        if r.sans_curseur || r.max <= r.min {
            return b.x;
        }
        let long = self.u(250.0);
        let gauche = b.x - self.u(26.0) - long;
        let ep = self.u(7.0).max(4.0);
        let rail = Boite::new(gauche, case.milieu() - ep * 0.5, long, ep);
        self.t.arrondi(rail, ep * 0.5, voile(RAIL, force));
        let part = r.part(v);
        let x = rail.x + rail.l * part;
        if part > 0.0 {
            let plein = Boite::new(rail.x, rail.y, (rail.l * part).max(ep), ep);
            self.t.arrondi_degrade(plein, ep * 0.5, voile(entre(ACCENT, COUCHANT, 0.35), force), voile(ACCENT, force));
        }
        let piste = Cible::Piste(r.id.clone());
        let tenu = matches!(&e.prise, Some(super::Prise::Curseur { id, .. }) if *id == r.id);
        let gros = if tenu || self.survole(&piste) { 12.0 } else { 10.0 };
        self.t.rond(x, case.milieu(), self.u(gros), if r.utilisable { TEXTE } else { FAIBLE });
        self.t.rond(x, case.milieu(), self.u(gros) * 0.5, voile(ACCENT, force));
        let bout = self.u(12.0);
        self.zone(Boite::new(rail.x - bout, case.y, rail.l + 2.0 * bout, case.h).commun(vue), piste);
        self.mise.pistes.push((r.id.clone(), rail.x, rail.l));
        rail.x - bout
    }

    fn choix(&mut self, fin: f32, case: &Boite, vue: &Boite, r: &Rangee, vise: bool) -> f32 {
        let e = self.e;
        let h = self.u(38.0);
        let y = case.milieu() - h * 0.5;
        let rond = if e.atelier() { h * 0.5 } else { self.u(8.0) };
        let force = if r.utilisable { 1.0 } else { 0.5 };
        let large = self.u(if r.boutons.len() > 2 { 230.0 } else { 290.0 });
        let apres = Boite::new(fin - h, y, h, h);
        let b = Boite::new(apres.x - self.u(4.0) - large, y, large, h);
        let avant = Boite::new(b.x - self.u(4.0) - h, y, h, h);
        for (fleche, cible, cote) in [(avant, Cible::Avant(r.id.clone()), 2), (apres, Cible::Apres(r.id.clone()), 1)] {
            let dessus = r.utilisable && self.survole(&cible);
            self.t.arrondi(fleche, rond, voile(if dessus { ACCENT } else if e.atelier() {teinte(0x23_48_7D)} else { CHAMP }, force));
            self.t.chevron(fleche.x + h * 0.5, fleche.milieu(), self.u(13.0), cote, (2.2 * self.k).max(1.2), if dessus { FOND } else { voile(DOUX, force) });
            self.zone(fleche.commun(vue), cible);
        }
        let cible = Cible::Commande(r.id.clone());
        let ouverte = e.liste.as_ref().is_some_and(|l| l.id == r.id);
        let dessus = r.utilisable && (ouverte || self.survole(&cible) || vise && !e.a_la_souris);
        self.t.arrondi(b, rond, voile(CHAMP, force));
        self.t.contour(b, rond, self.fin(if dessus { 2.0 } else { 1.0 }), if dessus { ACCENT } else { voile(BORD, force) });
        let vide = self.mot("(rien)", "(none)");
        let texte = r.choix.get(e.valeur(r) as usize).map_or(vide, |c| c.as_str()).to_owned();
        let style = self.s(20.0, 600);
        let place = Boite::new(b.x + self.u(14.0), b.y, b.l - self.u(48.0), b.h);
        self.texte(place, style, if r.utilisable { TEXTE } else { FAIBLE }, 0.0, &texte);
        self.t.chevron(b.droite() - self.u(20.0), b.milieu(), self.u(12.0), if ouverte { 3 } else { 0 }, (2.2 * self.k).max(1.2), voile(DOUX, force));
        self.zone(b.commun(vue), cible);
        if ouverte {
            // La liste se pose contre cette case ; sa place attend dans les zones.
            self.mise.zones.push((b, Cible::Liste));
        }
        avant.x
    }

    /// L'aide de l'option visée, et le dernier résultat.
    fn pied(&mut self, b: Boite, vivant: bool) {
        let e = self.e;
        let trait_ = self.fin(1.0);
        self.t.plein(Boite::new(b.x, b.y, b.l, trait_), voile(BORD, 0.6));
        let blanc = self.u(BLANC) + self.u(8.0);
        let reglages = e.modele.as_ref().is_some_and(|m| m.reglages());
        // Les réglages ont de plus longues explications, et de plus courts résultats.
        let resultat = self.u(if reglages { 420.0 } else { 540.0 });
        let aide = Boite::new(b.x + blanc, b.y + self.u(12.0), b.l - resultat - blanc - self.u(24.0), b.h - self.u(24.0));
        let texte = if let Some(s) = e.saisie.as_ref()
            && let Some(r) = e.option(&s.id)
        {
            let (min, max) = (r.ecrire(r.min, e.anglais), r.ecrire(r.max, e.anglais));
            if s.faux {
                if e.anglais { format!("This is not a number. From {min} to {max}.") } else { format!("Ce n’est pas un nombre. De {min} à {max}.") }
            } else if e.anglais {
                format!("Type a value from {min} to {max}, then Enter. Esc: leave it as it was.")
            } else {
                format!("Tape une valeur de {min} à {max}, puis Entrée. Échap : laisser comme avant.")
            }
        } else if matches!(e.prise, Some(super::Prise::Barre { .. })) || self.survole(&Cible::Barre) {
            self.mot("Tire cette barre pour déplacer la fenêtre. Deux clics la remettent au milieu.", "Drag this bar to move the window. Two clicks put it back in the middle.")
                .to_owned()
        } else if e.liste.is_some() {
            self.mot("Clique sur un choix, ou flèches puis Entrée. Tape des lettres pour chercher.", "Click a choice, or arrows then Enter. Type letters to search.").to_owned()
        } else {
            match e.visee.as_deref().filter(|_| e.zone == Zone::Page) {
                Some(REPLI) => self.mot("Des options plus rares, ou plus techniques.", "Rarer or more technical options.").to_owned(),
                Some(id) => e.option(id).map(|r| r.aide.clone()).unwrap_or_default(),
                None => self
                    .mot("Passe la souris sur une option : son explication s’affiche ici.", "Point at an option: what it does shows here.")
                    .to_owned(),
            }
        };
        self.lignes(aide, DOUX, &texte);
        let zone = Boite::new(b.droite() - resultat, b.y + self.u(14.0), resultat - self.u(20.0), b.h - self.u(28.0));
        self.t.plein(Boite::new(zone.x - self.u(14.0), zone.y, trait_, zone.h), voile(BORD, 0.6));
        let m = e.modele.as_ref();
        let attend = !vivant || m.is_some_and(|m| !m.monde);
        let detail = m.and_then(|m| m.detail.as_ref()).filter(|d| e.zone == Zone::Page && e.visee.as_deref() == Some(&*d.0));
        let (point, texte) = if reglages && attend {
            (COUCHANT, self.mot("Le jeu est occupé : le réglage passera juste après.", "The game is busy: the setting will follow.").to_owned())
        } else if attend {
            (COUCHANT, self.mot("En attente du jeu : les options répondront une fois dans le monde.", "Waiting for the game: options will answer once in the world.").to_owned())
        } else if let Some((phrase, _)) = &e.dit {
            (COUCHANT, phrase.clone())
        } else if let Some((ton, texte)) = m.and_then(|m| m.message.as_ref()).map(|m| (m.1, m.2.clone())).or_else(|| detail.map(|d| (d.1, d.2.clone()))) {
            (
                match ton {
                    Ton::Bien => ALLUME,
                    Ton::Refus => REFUS,
                    Ton::Info => COUCHANT,
                },
                texte,
            )
        } else if reglages {
            (RAIL, self.mot("Chaque changement est enregistré tout de suite.", "Every change is saved right away.").to_owned())
        } else {
            (RAIL, self.mot("Le résultat de tes actions s’affiche ici.", "The result of your actions shows here.").to_owned())
        };
        let fort = point != RAIL;
        self.t.rond(zone.x + self.u(6.0), zone.milieu(), self.u(5.0), point);
        self.lignes(Boite::new(zone.x + self.u(24.0), zone.y, zone.l - self.u(24.0), zone.h), if fort { TEXTE } else { FAIBLE }, &texte);
    }

    /// Deux lignes au plus, centrées en hauteur ; trois plus petites quand elles ne suffisent pas.
    fn lignes(&mut self, b: Boite, c: Teinte, texte: &str) {
        let entier = |l: &[String]| l.iter().flat_map(|l| l.chars()).filter(|c| *c != ' ').eq(texte.chars().filter(|c| *c != ' '));
        let mut s = self.s(20.0, 400);
        let mut lignes = self.p.plier(s, texte, b.l, 2);
        if !entier(&lignes) {
            s = self.s(17.0, 400);
            lignes = self.p.plier(s, texte, b.l, 3);
        }
        #[cfg(test)]
        if !entier(&lignes) {
            self.mise.coupes.push(texte.to_owned());
        }
        let pas = (f32::from(s.px) * 1.36).round();
        let mut y = b.milieu() - pas * lignes.len() as f32 * 0.5;
        for l in lignes {
            self.texte(Boite::new(b.x, y, b.l + 1.0, pas), s, c, 0.0, &l);
            y += pas;
        }
    }

    /// La liste ouverte, par-dessus tout ; rend où elle en est de son défilement.
    fn liste(&mut self, f: Boite) -> Option<f32> {
        let e = self.e;
        let l = e.liste.as_ref()?;
        let r = e.option(&l.id)?;
        // La case du choix, laissée par `choix` ; cachée par le défilement, la liste reste contre le bord.
        let ici = self.mise.zones.iter().position(|(_, c)| *c == Cible::Liste);
        let case = ici.map(|k| self.mise.zones.remove(k).0).unwrap_or(Boite::new(f.droite() - self.u(500.0), f.milieu(), self.u(290.0), self.u(38.0)));
        let gardes = e.gardes(l);
        let cherche = r.choix.len() > CHERCHER;
        let (ligne, style) = (self.u(LIGNE), self.s(20.0, 400));
        let vues = gardes.len().clamp(1, VUES);
        let tete = if cherche { self.u(46.0) } else { 0.0 };
        let bord = self.u(7.0);
        let plus_large = r.choix.iter().take(400).map(|c| self.p.largeur(style, c)).fold(0.0, f32::max) + self.u(84.0);
        // Filtrée, elle garde la même largeur : rien ne bouge sous la souris.
        let large = plus_large.clamp(case.l.max(self.u(290.0)), self.u(560.0));
        let haut = tete + vues as f32 * ligne + 2.0 * bord;
        let x = (case.droite() - large).max(f.x + self.u(10.0));
        let dessous = case.bas() + self.u(6.0);
        let y = if dessous + haut <= f.bas() - self.u(10.0) { dessous } else { (case.y - self.u(6.0) - haut).max(f.y + self.u(10.0)) };
        let b = Boite::new(x, y, large, haut).nette();
        let rond = self.u(12.0);
        self.t.ombre(b, rond, self.u(18.0), 0.5);
        self.t.arrondi(b, rond, teinte(0x10_27_50));
        self.t.contour(b, rond, self.fin(1.0), entre(BORD, ACCENT, 0.4));
        self.zone(b, Cible::Liste);
        if cherche {
            let c = Boite::new(b.x + self.u(16.0), b.y + bord, b.l - self.u(32.0), tete);
            self.dessin(c.x + self.u(9.0), c.milieu(), 18.0, DOUX, '\u{E721}');
            let place = Boite::new(c.x + self.u(30.0), c.y, c.l - self.u(30.0) - self.u(90.0), c.h);
            if l.filtre.is_empty() {
                self.texte(place, style, FAIBLE, 0.0, self.mot("Chercher…", "Search…"));
            } else {
                self.texte(place, self.s(20.0, 600), TEXTE, 0.0, &l.filtre);
            }
            let combien = gardes.len().to_string();
            self.texte(Boite::new(c.droite() - self.u(80.0), c.y, self.u(80.0), c.h), self.s(17.0, 400), FAIBLE, 1.0, &combien);
            let trait_ = self.fin(1.0);
            self.t.plein(Boite::new(b.x + self.u(10.0), c.bas(), b.l - self.u(20.0), trait_), voile(BORD, 0.7));
        }
        let dedans = Boite::new(b.x + self.fin(1.0), b.y + bord + tete, b.l - 2.0 * self.fin(1.0), vues as f32 * ligne);
        let total = gardes.len() as f32 * ligne;
        let max = (total - dedans.h).max(0.0);
        let rang = l.rang.min(gardes.len().saturating_sub(1));
        let mut defile = l.defile.clamp(0.0, max);
        if l.suivre {
            let y = rang as f32 * ligne;
            defile = if l.filtre.is_empty() && l.defile == 0.0 && rang >= VUES {
                // À l'ouverture, le choix actuel est au milieu.
                (y - dedans.h * 0.5 + ligne * 0.5).clamp(0.0, max)
            } else {
                defile.min(y).max(y + ligne - dedans.h).clamp(0.0, max)
            };
        }
        self.mise.liste_max = max;
        self.mise.liste_vues = vues;
        if gardes.is_empty() {
            self.texte(dedans, style, FAIBLE, 0.5, self.mot("Rien ne correspond", "Nothing matches"));
        }
        let actuel = e.valeur(r) as usize;
        let avant = self.t.limiter(dedans);
        let premier = (defile / ligne).floor() as usize;
        for (k, &choix) in gardes.iter().enumerate().skip(premier).take(vues + 1) {
            let c = Boite::new(dedans.x + self.u(6.0), dedans.y + k as f32 * ligne - defile, dedans.l - self.u(if max > 0.0 { 24.0 } else { 12.0 }), ligne);
            if k == rang {
                self.t.arrondi(c.dedans(self.fin(1.0)), self.u(8.0), voile(entre(CHAMP, ACCENT, 0.22), 1.0));
            }
            let la = choix == actuel;
            if la {
                let (cx, cy, d, e) = (c.x + self.u(17.0), c.milieu(), self.u(6.0), (2.2 * self.k).max(1.3));
                self.t.trait_((cx - d, cy), (cx - d * 0.2, cy + d * 0.7), e, ALLUME);
                self.t.trait_((cx - d * 0.2, cy + d * 0.7), (cx + d, cy - d * 0.7), e, ALLUME);
            }
            let style = self.s(20.0, if la { 600 } else { 400 });
            self.texte(Boite::new(c.x + self.u(36.0), c.y, c.l - self.u(44.0), c.h), style, if la { ALLUME } else { TEXTE }, 0.0, &r.choix[choix]);
            self.zone(c.commun(&dedans), Cible::Choix(choix));
        }
        self.t.remettre(avant);
        if max > 0.0 {
            let rail = Boite::new(b.droite() - self.u(14.0), dedans.y + self.u(3.0), self.u(6.0).max(4.0), dedans.h - self.u(6.0));
            let long = (rail.h * dedans.h / total).max(self.u(30.0));
            self.mise.liste_course = rail.h - long;
            let pouce = Boite::new(rail.x, rail.y + self.mise.liste_course * defile / max, rail.l, long);
            self.t.arrondi(rail, rail.l * 0.5, voile(RAIL, 0.5));
            self.t.arrondi(pouce, rail.l * 0.5, if self.survole(&Cible::AscenseurListe) { ACCENT } else { voile(DOUX, 0.6) });
            self.zone(Boite::new(rail.x - self.u(5.0), pouce.y, rail.l + self.u(10.0), pouce.h), Cible::AscenseurListe);
        }
        Some(defile)
    }

    /// Le menu n'a encore rien dit : le jeu démarre, ou charge.
    fn attente(&mut self, b: Boite) {
        let cy = b.milieu();
        let c = b.x + b.l * 0.5;
        let r = self.u(34.0);
        self.t.arrondi_degrade(Boite::new(c - r, cy - self.u(120.0), 2.0 * r, 2.0 * r), r, COUCHANT, ACCENT);
        let (gros, petit) = (self.s(28.0, 600), self.s(21.0, 400));
        self.texte(Boite::new(b.x, cy - self.u(30.0), b.l, self.u(44.0)), gros, TEXTE, 0.5, self.mot("Le menu se prépare", "The menu is getting ready"));
        let phrase = self.mot("Il sera là dès que tu seras dans le monde. F4 ou Échap pour fermer.", "It will be here as soon as you are in the world. F4 or Esc to close.");
        self.texte(Boite::new(b.x, cy + self.u(18.0), b.l, self.u(36.0)), petit, DOUX, 0.5, phrase);
    }
}

/// Le pointeur : une flèche claire bordée de rose, sa pointe en haut à gauche.
pub(super) fn pointeur(cote: usize) -> Toile {
    let mut t = Toile::new(cote, cote);
    let k = cote as f32 / 32.0;
    // Le contour d'une flèche, de la pointe à la pointe.
    let points = [(2.0, 1.5), (2.0, 22.0), (7.2, 17.4), (11.0, 25.6), (15.0, 23.8), (11.3, 15.8), (18.2, 15.4)].map(|(x, y)| (x * k, y * k));
    let dedans = |x: f32, y: f32| {
        let mut oui = false;
        let mut j = points.len() - 1;
        for i in 0..points.len() {
            let ((xi, yi), (xj, yj)) = (points[i], points[j]);
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                oui = !oui;
            }
            j = i;
        }
        oui
    };
    // Une ombre légère, le bord, puis le dedans.
    for i in 0..points.len() {
        let (a, z) = (points[i], points[(i + 1) % points.len()]);
        t.trait_((a.0 + k, a.1 + 1.4 * k), (z.0 + k, z.1 + 1.4 * k), 3.4 * k, voile(teinte(0), 0.22));
    }
    for i in 0..points.len() {
        t.trait_(points[i], points[(i + 1) % points.len()], 3.0 * k, teinte(0x0C_28_4C));
    }
    for y in 0..cote {
        for x in 0..cote {
            // Seize points par pixel : des bords lisses.
            let n = (0..16).filter(|s| dedans(x as f32 + ((s % 4) as f32 + 0.5) / 4.0, y as f32 + ((s / 4) as f32 + 0.5) / 4.0)).count();
            if n > 0 {
                t.lettre(x as i32, y as i32, 1, &[(n * 255 / 16) as u8], entre(TEXTE, ACCENT, y as f32 / cote as f32 * 0.55));
            }
        }
    }
    t
}
