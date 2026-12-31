//! Ce que le menu dit de lui-même, et ce que la fenêtre lui demande. Du texte dans les deux sens : une ligne par chose, des
//! champs séparés par une tabulation (`samples/trainer/hnh_fenetre.hpp`, côté menu).
//!
//! | ligne | champs |
//! |---|---|
//! | `V` | forme (2), langue, taille %, opacité %, dernier ordre fait, monde là |
//! | `C` | page : identifiant, dessin, nom, résumé |
//! | `S` | section : nom, avancée (1) ou non |
//! | `O` | option : identifiant, genre, drapeaux, valeur, min, max, pas, décimales, unité, boutons, nom, aide |
//! | `L` | choix d'une option : identifiant, puis un champ par choix |
//! | `M` | dernier résultat : numéro, ton, texte |
//! | `X` | une ligne d'état (position, vitesse) |
//! | `T` | son titre, et la touche qui l'ouvre (sans elle : « Mods », F4) |
//! | `D` | où en est l'option visée : identifiant, ton, texte |
//! | `P` | un point de couleur devant une option : identifiant, RRGGBB |
//! | `N` | le nombre à côté d'une page, au lieu de ses options allumées : identifiant, nombre |
//!
//! Tout est borné ici : un menu qui se trompe ne casse pas la fenêtre, et la fenêtre ne lui rend jamais une valeur absurde.

use std::sync::Arc;

/// Au plus tant de choses dans un texte ; le reste est laissé.
const PAGES: usize = 16;
const OPTIONS: usize = 1000;
const CHOIX: usize = 4000;
const LETTRES: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Genre {
    /// `texte` est son verbe.
    Bouton,
    Bascule,
    Nombre,
    Choix,
    /// Un curseur dont chaque cran est un choix, avec son nom.
    Crans,
    /// `texte` se lit, rien ne se change.
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rangee {
    pub id: String,
    pub genre: Genre,
    pub nom: String,
    pub aide: String,
    pub utilisable: bool,
    /// Une valeur s'applique pendant qu'on glisse, pas seulement à la fin.
    pub direct: bool,
    /// Sans curseur : ses bornes sont trop larges pour glisser.
    pub sans_curseur: bool,
    pub essai: bool,
    pub refusee: bool,
    /// Elle ne compte qu'au prochain démarrage du jeu.
    pub redemarrage: bool,
    /// Bascule : 0 ou 1. Choix et crans : son rang. Nombre : lui-même.
    pub valeur: f64,
    pub min: f64,
    pub max: f64,
    pub pas: f64,
    pub decimales: u8,
    pub unite: String,
    pub texte: String,
    pub choix: Arc<[String]>,
    /// Les boutons de la même rangée : identifiant et verbe.
    pub boutons: Vec<(String, String)>,
    /// Le point devant son nom : 0xRRGGBB.
    pub couleur: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Section {
    pub nom: String,
    pub avancee: bool,
    pub options: Vec<Rangee>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Page {
    pub id: String,
    pub icone: String,
    pub nom: String,
    pub resume: String,
    pub sections: Vec<Section>,
    /// Le nombre à montrer à côté de son nom ; `None` : combien d'options y sont allumées.
    pub compte: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Ton {
    #[default]
    Bien,
    Refus,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Modele {
    pub anglais: bool,
    /// En pour cent.
    pub taille: u32,
    pub opacite: u32,
    /// Le dernier ordre que le menu a exécuté.
    pub fait: u32,
    pub monde: bool,
    pub pages: Vec<Page>,
    pub message: Option<(u32, Ton, String)>,
    pub etat: String,
    /// Le nom de la fenêtre et sa touche. `None` : « Mods », F4.
    pub titre: Option<(String, String)>,
    /// Où en est une option, à lire à côté de son aide.
    pub detail: Option<(String, Ton, String)>,
}

fn nombre(texte: &str) -> f64 {
    texte.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn borne(texte: &str) -> String {
    texte.chars().filter(|c| !c.is_control()).take(LETTRES).collect()
}

impl Modele {
    /// Les réglages (F10) : une autre touche que F4. Un autre nom avec F4 ne change que le titre.
    pub(super) fn reglages(&self) -> bool {
        self.titre.as_ref().is_some_and(|t| t.1 != "F4")
    }

    /// Le modèle dit par `texte` ; `None` si ce n'en est pas un de cette forme.
    pub(super) fn lire(texte: &str) -> Option<Modele> {
        let mut lignes = texte.lines();
        let tete: Vec<&str> = lignes.next()?.split('\t').collect();
        let ["V", "2", langue, taille, opacite, fait, monde] = tete[..] else { return None };
        let mut m = Modele {
            anglais: langue == "en",
            taille: taille.parse().unwrap_or(100).clamp(70, 150),
            opacite: opacite.parse().unwrap_or(94).clamp(40, 100),
            fait: fait.parse().unwrap_or(0),
            monde: monde == "1",
            pages: Vec::new(),
            message: None,
            etat: String::new(),
            titre: None,
            detail: None,
        };
        let ton = |ton: &str| match ton {
            "non" => Ton::Refus,
            "info" => Ton::Info,
            _ => Ton::Bien,
        };
        let mut options = 0;
        for ligne in lignes {
            let c: Vec<&str> = ligne.split('\t').collect();
            match c[..] {
                ["C", id, icone, nom, resume] if m.pages.len() < PAGES => m.pages.push(Page {
                    id: borne(id),
                    icone: borne(icone),
                    nom: borne(nom),
                    resume: borne(resume),
                    sections: Vec::new(),
                    compte: None,
                }),
                ["S", nom, avancee] => {
                    if let Some(p) = m.pages.last_mut() {
                        p.sections.push(Section { nom: borne(nom), avancee: avancee == "1", options: Vec::new() });
                    }
                }
                ["O", id, genre, drapeaux, valeur, min, max, pas, decimales, unite, boutons, nom, aide] if options < OPTIONS && !id.is_empty() => {
                    let genre = match genre {
                        "b" => Genre::Bouton,
                        "t" => Genre::Bascule,
                        "n" => Genre::Nombre,
                        "c" => Genre::Choix,
                        "k" => Genre::Crans,
                        "i" => Genre::Info,
                        _ => continue,
                    };
                    let Some(page) = m.pages.last_mut() else { continue };
                    if page.sections.is_empty() {
                        page.sections.push(Section::default());
                    }
                    let (min, max) = (nombre(min), nombre(max));
                    let max = max.max(min);
                    let v = nombre(valeur);
                    let a = |d: char| drapeaux.contains(d);
                    let texte = matches!(genre, Genre::Bouton | Genre::Info).then(|| borne(valeur)).unwrap_or_default();
                    page.sections.last_mut()?.options.push(Rangee {
                        id: borne(id),
                        genre,
                        nom: borne(nom),
                        aide: borne(aide),
                        utilisable: a('u'),
                        direct: a('d'),
                        sans_curseur: a('s'),
                        essai: a('e'),
                        refusee: a('r'),
                        redemarrage: a('p'),
                        valeur: match genre {
                            Genre::Nombre => v.clamp(min, max),
                            Genre::Bascule => f64::from(u8::from(v != 0.0)),
                            Genre::Choix | Genre::Crans => v.max(0.0).trunc(),
                            _ => 0.0,
                        },
                        min,
                        max,
                        pas: nombre(pas).max(0.0),
                        decimales: decimales.parse::<u8>().unwrap_or(0).min(3),
                        unite: borne(unite),
                        texte,
                        choix: Arc::new([]),
                        boutons: boutons
                            .split('|')
                            .filter_map(|b| b.split_once('='))
                            .filter(|(id, _)| !id.is_empty())
                            .map(|(id, nom)| (borne(id), borne(nom)))
                            .take(3)
                            .collect(),
                        couleur: None,
                    });
                    options += 1;
                }
                ["L", id, ref choix @ ..] => {
                    let choix: Arc<[String]> = choix.iter().take(CHOIX).map(|c| borne(c)).collect();
                    let derniere = m.pages.iter_mut().flat_map(|p| &mut p.sections).flat_map(|s| &mut s.options).rfind(|o| o.id == id);
                    if let Some(o) = derniere.filter(|o| matches!(o.genre, Genre::Choix | Genre::Crans)) {
                        let dernier = choix.len().saturating_sub(1) as f64;
                        o.valeur = o.valeur.min(dernier);
                        if o.genre == Genre::Crans {
                            // Un cran par choix : le curseur s'arrête sur chacun.
                            (o.min, o.max, o.pas, o.decimales) = (0.0, dernier, 1.0, 0);
                        }
                        o.choix = choix;
                    }
                }
                ["P", id, couleur] => {
                    let derniere = m.pages.iter_mut().flat_map(|p| &mut p.sections).flat_map(|s| &mut s.options).rfind(|o| o.id == id);
                    if let (Some(o), Ok(c)) = (derniere, u32::from_str_radix(couleur, 16)) {
                        o.couleur = Some(c & 0xFF_FFFF);
                    }
                }
                ["N", id, compte] => {
                    if let (Some(p), Ok(n)) = (m.pages.iter_mut().rfind(|p| p.id == id), compte.parse::<u32>()) {
                        p.compte = Some(n.min(99));
                    }
                }
                ["M", numero, sorte, texte] => m.message = Some((numero.parse().unwrap_or(0), ton(sorte), borne(texte))).filter(|m| !m.2.is_empty()),
                ["X", etat] => m.etat = borne(etat),
                ["T", nom, touche] => m.titre = Some((borne(nom), borne(touche))),
                ["D", id, sorte, texte] => m.detail = Some((borne(id), ton(sorte), borne(texte))).filter(|d| !d.2.is_empty()),
                _ => {}
            }
        }
        Some(m)
    }

    pub(super) fn option(&self, id: &str) -> Option<&Rangee> {
        self.pages.iter().flat_map(|p| &p.sections).flat_map(|s| &s.options).find(|o| o.id == id)
    }
}

impl Rangee {
    /// Ses valeurs sont une liste de noms.
    pub(super) fn a_des_choix(&self) -> bool {
        matches!(self.genre, Genre::Choix | Genre::Crans) && !self.choix.is_empty()
    }

    /// `v` ramenée dans ses bornes, sur un pas si `pas` ; jamais autre chose qu'un nombre.
    pub(super) fn ramener(&self, v: f64, sur_un_pas: bool) -> f64 {
        if !v.is_finite() {
            return self.valeur;
        }
        let v = v.clamp(self.min, self.max);
        let v = if sur_un_pas && self.pas > 0.0 { (self.min + ((v - self.min) / self.pas).round() * self.pas).min(self.max) } else { v };
        let k = 10f64.powi(i32::from(self.decimales));
        ((v * k).round() / k).clamp(self.min, self.max)
    }

    /// Où est `v` entre les deux bornes, de 0 à 1.
    pub(super) fn part(&self, v: f64) -> f32 {
        let large = self.max - self.min;
        if large > 0.0 { ((v - self.min) / large).clamp(0.0, 1.0) as f32 } else { 0.0 }
    }

    /// `v` écrite pour être lue, avec son unité.
    pub(super) fn ecrire(&self, v: f64, anglais: bool) -> String {
        let n = ecrire(v, self.decimales, anglais);
        match self.unite.as_str() {
            "" => n,
            "×" => format!("× {n}"),
            "$" if anglais => n.strip_prefix('-').map_or_else(|| format!("${n}"), |p| format!("-${p}")),
            u @ ("%" | "°") if anglais || u == "°" => format!("{n}{u}"),
            u => format!("{n}\u{a0}{u}"),
        }
    }
}

/// Un nombre : « 10 000 » et « 1,5 » en français, « 10,000 » et « 1.5 » en anglais.
pub(super) fn ecrire(v: f64, decimales: u8, anglais: bool) -> String {
    let brut = format!("{:.*}", usize::from(decimales), v.abs());
    let (entier, reste) = brut.split_once('.').unwrap_or((&brut, ""));
    let mut s = String::new();
    if v < 0.0 && brut.bytes().any(|c| c.is_ascii_digit() && c != b'0') {
        s.push('-');
    }
    for (k, c) in entier.chars().enumerate() {
        if k > 0 && (entier.len() - k).is_multiple_of(3) {
            s.push(if anglais { ',' } else { '\u{a0}' });
        }
        s.push(c);
    }
    if !reste.is_empty() {
        s.push(if anglais { '.' } else { ',' });
        s.push_str(reste);
    }
    s
}

/// Ce que le joueur a tapé, s'il s'agit d'un nombre : « 1,5 » ou « 1.5 », « 250 000 », et « 250,000 » ou « 250.000 » là où une
/// virgule n'aurait pas de sens (une valeur sans décimales, un nombre écrit à l'anglaise).
pub(super) fn tape(texte: &str, decimales: u8, anglais: bool) -> Option<f64> {
    let mut propre: String = texte.chars().filter(|c| !c.is_whitespace()).collect();
    // Les deux ensemble : la dernière sépare les décimales, l'autre les milliers.
    if let (Some(v), Some(p)) = (propre.rfind(','), propre.rfind('.')) {
        propre.retain(|c| c != if v > p { '.' } else { ',' });
    }
    let parts: Vec<&str> = propre.split([',', '.']).collect();
    let milliers = parts.len() > 1
        && (1..=3).contains(&parts[0].trim_start_matches('-').len())
        && parts[1..].iter().all(|g| g.len() == 3)
        && (decimales == 0 || parts.len() > 2 || anglais && propre.contains(','));
    let propre = if milliers { propre.replace([',', '.'], "") } else { propre.replace(',', ".") };
    propre.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Les ordres rendus au menu : un numéro, un verbe, et ce qu'il faut.
pub(super) fn agir(n: u32, id: &str) -> String {
    format!("{n}\tagir\t{id}")
}
pub(super) fn regler(n: u32, id: &str, v: f64) -> String {
    format!("{n}\tregler\t{id}\t{v}")
}

#[cfg(test)]
mod essais {
    use super::*;

    const TEXTE: &str = "V\t2\tfr\t100\t94\t7\t1\n\
        C\tjoueur\tjoueur\tJoueur\tVie et mouvement\n\
        S\tVie\t0\n\
        O\tplayer.god\tt\tu\t1\t0\t1\t1\t0\t\t\tGod mode (invincible)\tRien ne peut te blesser.\n\
        O\tplayer.speed\tn\tude\t1.5\t0.2\t5\t0.1\t1\t×\t\tVitesse de course\tAide\n\
        S\tAutres\t1\n\
        O\tspawn.model\tc\tu\t9\t0\t0\t1\t0\t\tspawn.vehicle=Faire apparaître|x=Copier\tVéhicule\tAide\n\
        L\tspawn.model\tBanshee\tBuffalo\n\
        O\tplayer.heal\tb\tu\tSoigner\t0\t0\t0\t0\t\t\tSe soigner\tAide\n\
        M\t3\tnon\tLe jeu a refusé.\n\
        X\tX 1  Y 2\n";

    #[test]
    fn le_modele_se_lit() {
        let m = Modele::lire(TEXTE).unwrap();
        assert_eq!((m.anglais, m.taille, m.opacite, m.fait, m.monde), (false, 100, 94, 7, true));
        assert_eq!((m.pages.len(), m.pages[0].sections.len(), m.pages[0].sections[1].avancee), (1, 2, true));
        let dieu = m.option("player.god").unwrap();
        assert!(dieu.genre == Genre::Bascule && dieu.valeur == 1.0 && dieu.utilisable && !dieu.essai);
        let course = m.option("player.speed").unwrap();
        assert!(course.essai && course.direct && course.valeur == 1.5 && course.decimales == 1);
        assert_eq!(course.ecrire(1.5, false), "× 1,5");
        assert_eq!(course.ecrire(1.5, true), "× 1.5");
        let auto = m.option("spawn.model").unwrap();
        assert_eq!((auto.choix.len(), auto.valeur), (2, 1.0), "un rang trop grand revient au dernier");
        assert_eq!(auto.boutons[0], ("spawn.vehicle".to_owned(), "Faire apparaître".to_owned()));
        assert_eq!(m.option("player.heal").unwrap().texte, "Soigner");
        assert_eq!(m.message, Some((3, Ton::Refus, "Le jeu a refusé.".to_owned())));
        assert_eq!(m.etat, "X 1  Y 2");
    }

    #[test]
    fn un_point_et_un_compte_se_lisent() {
        let avec = |suite: &str| Modele::lire(&format!("{TEXTE}{suite}")).unwrap();
        let m = avec("P\tplayer.god\t54F4E3\nN\tjoueur\t2\n");
        assert_eq!((m.option("player.god").unwrap().couleur, m.option("player.heal").unwrap().couleur), (Some(0x54_F4_E3), None));
        assert_eq!(m.pages[0].compte, Some(2));
        // Mal écrits, ou pour personne : comme s'ils n'étaient pas là.
        let m = avec("P\tplayer.god\tbleu\nP\tpersonne\tFFFFFF\nN\tjoueur\t-1\nN\tpersonne\t3\nP\tplayer.god\nN\n");
        assert_eq!((m.option("player.god").unwrap().couleur, m.pages[0].compte), (None, None));
        // Un autre nom, toujours avec F4 : pas les réglages.
        let m = avec("T\tClub\tF4\n");
        assert!(m.titre == Some(("Club".to_owned(), "F4".to_owned())) && !m.reglages());
        assert!(avec("T\tSettings\tF10\n").reglages() && !avec("").reglages());
    }

    #[test]
    fn le_menu_des_reglages_se_lit() {
        let m = Modele::lire(
            "V\t2\ten\t100\t94\t0\t1\nT\tSettings\tF10\nC\timage\timage\tPicture\tx\nO\tnet\tk\tup\t9\t0\t0\t0\t0\t\tnet@=Default\tSharpness\tHelp\n\
             L\tnet\tOff\t10%\t20%\nD\tnet\tinfo\tNext start.\nD\tnet\tok\t\n",
        )
        .unwrap();
        assert_eq!(m.titre, Some(("Settings".to_owned(), "F10".to_owned())));
        assert_eq!(m.detail, None, "un état vide n'est pas un état");
        let r = m.option("net").unwrap();
        assert!(r.genre == Genre::Crans && r.redemarrage && r.a_des_choix());
        assert_eq!((r.valeur, r.min, r.max, r.pas), (2.0, 0.0, 2.0, 1.0), "un cran par choix, et un rang trop grand revient au dernier");
        assert_eq!((r.ramener(1.4, true), r.ramener(7.0, true)), (1.0, 2.0));
        // Sans titre, c'est le menu de mods.
        assert!(Modele::lire(TEXTE).unwrap().titre.is_none());
    }

    #[test]
    fn un_texte_casse_ne_casse_rien() {
        for texte in ["", "T\tJOUEUR", "V\t3\tfr\t1\t1\t1\t1", "V\t2\tfr", "V\t2", "\t\t\t"] {
            assert!(Modele::lire(texte).is_none(), "{texte:?}");
        }
        let m = Modele::lire(
            "V\t2\tfr\tNaN\t9999\t-5\t0\nO\tseule\tt\tu\t0\t0\t1\t1\t0\t\t\tn\ta\nS\tx\t0\nL\tx\ty\n\
             C\ta\tb\tc\td\nO\ta.b\tn\tu\tNaN\tinf\t-3\t-1\t99\t\t\tn\ta\nO\t\tn\tu\nZ\nO\ta.c\tq\tu\t0\t0\t1\t1\t0\t\t\tn\ta\n",
        )
        .unwrap();
        assert_eq!((m.taille, m.opacite, m.fait, m.pages.len()), (100, 100, 0, 1));
        let o = m.option("a.b").unwrap();
        assert!(o.min <= o.max && o.valeur.is_finite() && o.decimales == 3 && o.pas == 0.0);
        assert_eq!(m.pages[0].sections[0].options.len(), 1);
        // Un choix sans liste, une valeur à l'infini : toujours un nombre dans les bornes.
        assert!(o.ramener(f64::NAN, true).is_finite() && o.ramener(f64::INFINITY, true).is_finite());
        assert_eq!(o.part(5.0), 0.0);
    }

    #[test]
    fn les_valeurs_restent_dans_leurs_bornes() {
        let m = Modele::lire(TEXTE).unwrap();
        let r = m.option("player.speed").unwrap();
        assert_eq!(r.ramener(99.0, false), 5.0);
        assert_eq!(r.ramener(-99.0, true), 0.2);
        assert_eq!(r.ramener(1.234, false), 1.2);
        assert_eq!(r.ramener(1.27, true), 1.3);
        assert!((r.part(2.6) - 0.5).abs() < 1e-6);
        assert_eq!(ecrire(10_000.0, 0, false), "10\u{a0}000");
        assert_eq!(ecrire(-1_234_567.25, 2, true), "-1,234,567.25");
        assert_eq!(ecrire(-0.01, 1, false), "0,0", "pas de moins devant zéro");
        let d = Rangee { unite: "$".to_owned(), decimales: 0, ..r.clone() };
        assert_eq!([d.ecrire(250_000.0, true), d.ecrire(-5.0, true), d.ecrire(250_000.0, false)], ["$250,000", "-$5", "250\u{a0}000\u{a0}$"]);
        let fr = |t: &str| tape(t, 1, false);
        assert_eq!((fr("1,5"), fr("1.5"), fr(" 12 "), fr("-3"), fr("10 000"), fr("0,125")), (Some(1.5), Some(1.5), Some(12.0), Some(-3.0), Some(10_000.0), Some(0.125)));
        assert_eq!((fr("1e999"), fr("NaN"), fr("a"), fr(""), fr("-"), fr(","), fr("1,2,3")), (None, None, None, None, None, None, None));
        // De l'argent tapé comme on l'écrit, dans les deux langues.
        for t in ["250000", "250 000", "250,000", "250.000"] {
            assert_eq!((tape(t, 0, false), tape(t, 0, true)), (Some(250_000.0), Some(250_000.0)), "{t}");
        }
        assert_eq!((tape("1,234,567", 0, true), tape("1.234.567", 2, false), tape("1,234.5", 1, true), tape("1.234,5", 1, false)), (Some(1_234_567.0), Some(1_234_567.0), Some(1234.5), Some(1234.5)));
        assert_eq!((tape("1,234", 1, true), tape("1,234", 1, false), tape("1.234", 3, true), tape("2,5", 0, false)), (Some(1234.0), Some(1.234), Some(1.234), Some(2.5)));
        assert_eq!(agir(4, "player.heal"), "4\tagir\tplayer.heal");
        assert_eq!(regler(5, "player.speed", 1.5), "5\tregler\tplayer.speed\t1.5");
    }
}
