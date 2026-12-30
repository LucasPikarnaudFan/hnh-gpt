//! Le menu des réglages (F10) dans la fenêtre : ses curseurs à crans, ses touches, et le partage avec le menu de mods.
//!
//! `HNH_F10_TEXTES=<dossier>` (`fr.txt` et `en.txt`, écrits par les essais de `larp-hle`, `settings::menu::fenetre10`) : avec
//! les vraies pages. Les images se font par `essais::les_images_a_regarder`, en lui donnant ce dossier.

use super::essais::{FR, GRAND, cliquer, dessiner, etat_de, milieu};
use super::*;

const REGLAGES: &str = "V\t2\tfr\t100\t94\t0\t1\n\
T\tRéglages\tF10\n\
C\timage\timage\tImage\tNetteté et couleurs.\n\
S\tNetteté\t0\n\
O\tnettete\tk\tud\t2\t0\t0\t0\t0\t\tnettete@=Défaut\tNetteté\tRend l’image plus nette.\n\
L\tnettete\tSans\t10 %\t20 %\t30 %\n\
O\tmode\tc\tup\t1\t0\t0\t0\t0\t\t\tMode\tActif au prochain démarrage du jeu.\n\
L\tmode\tDéfaut (qualité)\tQualité\tÉquilibré\n\
C\ttouches\ttouches\tTouches\tClavier et souris.\n\
S\tMarcher\t0\n\
O\ttouche.MoveUp\tb\tu\tZ\t0\t0\t0\t0\t\t\tAvancer\tMarcher vers l’avant.\n\
O\ttouche.Sprint\tb\tu\tMaj\t0\t0\t0\t0\t\t\tCourir\tMaintenir pour courir.\n\
D\tmode\tinfo\tEn cours : Équilibré.\n\
X\tLimite : carte graphique\n";

#[test]
fn un_curseur_a_crans() {
    let mut p = police::Polices::new();
    let mut e = etat_de(REGLAGES);
    dessiner(&mut e, &mut p, GRAND);
    let t = Instant::now();
    (e.zone, e.visee) = (Zone::Page, Some("nettete".to_owned()));
    let v = |e: &Etat| e.valeur(e.option("nettete").unwrap());
    // Un cran à la fois, et il s'arrête au bout, là où une liste recommence.
    e.touche(vk::DROITE, 0, t);
    assert_eq!((v(&e), e.ordres.pop().unwrap()), (3.0, "2\tregler\tnettete\t3".to_owned()));
    e.touche(vk::DROITE, 0, t);
    assert_eq!((v(&e), e.ordres.len()), (3.0, 0));
    e.touche(vk::GAUCHE, 0, t);
    assert_eq!(v(&e), 2.0);
    // Glissé, il part tout de suite, et s'arrête sur des crans.
    e.ordres.clear();
    dessiner(&mut e, &mut p, GRAND);
    let (_, x0, l) = e.mise.pistes.iter().find(|q| q.0 == "nettete").cloned().unwrap();
    let y = milieu(&e, &Cible::Piste("nettete".to_owned())).1;
    e.appuyer(x0, y, t);
    e.bouger(x0 + l * 0.36, y, t + Duration::from_millis(200));
    e.relacher(t + Duration::from_millis(210));
    assert_eq!(e.ordres.iter().map(|o| o.split_once('\t').unwrap().1).collect::<Vec<_>>(), ["regler\tnettete\t0", "regler\tnettete\t1"]);
    // Un clic sur sa valeur, ou Entrée, montre tous les crans.
    dessiner(&mut e, &mut p, GRAND);
    cliquer(&mut e, &Cible::Valeur("nettete".to_owned()));
    assert!(e.liste.as_ref().is_some_and(|l| l.id == "nettete") && e.saisie.is_none());
    dessiner(&mut e, &mut p, GRAND);
    cliquer(&mut e, &Cible::Choix(2));
    assert_eq!((v(&e), e.liste.is_none()), (2.0, true));
    (e.zone, e.visee, e.sous) = (Zone::Page, Some("nettete".to_owned()), 0);
    e.touche(vk::ENTREE, 0, t);
    assert!(e.liste.is_some());
    e.touche(vk::ECHAP, 0, t);
    assert!(e.liste.is_none() && e.ouverte, "Échap referme la liste, pas la fenêtre");
}

#[test]
fn les_fleches_et_la_manette_vont_droit_aux_reglages() {
    let mut e = etat_de(REGLAGES);
    let t = Instant::now();
    e.fermer(t);
    e.ouvrir_a_sa_ligne(t);
    assert_eq!((e.zone, e.visee.as_deref()), (Zone::Page, Some("nettete")));
    e.touche_des_reglages(vk::BAS, 0, t);
    assert_eq!(e.visee.as_deref(), Some("mode"));
    // Une autre page commence à son premier réglage.
    e.touche_des_reglages(vk::PAGE_APRES, 0, t);
    assert_eq!((e.page, e.zone, e.visee.as_deref()), (1, Zone::Page, Some("touche.MoveUp")));
    e.touche_des_reglages(vk::BAS, 0, t);
    // Refermée et rouverte, elle est à la même ligne.
    e.touche_des_reglages(vk::ECHAP, 0, t);
    assert!(!e.ouverte);
    e.ouvrir_a_sa_ligne(t);
    assert_eq!((e.page, e.visee.as_deref()), (1, Some("touche.Sprint")));
    // Dans une liste, Page suivante descend dans la liste.
    e.touche_des_reglages(vk::PAGE_AVANT, 0, t);
    e.touche_des_reglages(vk::BAS, 0, t);
    e.touche_des_reglages(vk::ENTREE, 0, t);
    e.touche_des_reglages(vk::PAGE_APRES, 0, t);
    assert!(e.page == 0 && e.liste.as_ref().is_some_and(|l| l.rang == 2));
}

/// Avec la vraie fenêtre : une seule est ouverte, et chacune garde ses ordres.
#[test]
fn f4_et_f10_ne_s_ouvrent_jamais_ensemble() {
    static DITS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    unsafe extern "C" fn ordonner(texte: *const u8, longueur: u32) {
        // SAFETY: le texte de `suite`, vivant pendant l'appel.
        let texte = unsafe { std::slice::from_raw_parts(texte, longueur as usize) };
        DITS.lock().unwrap().push(String::from_utf8_lossy(texte).split_once('\t').unwrap().1.to_owned());
    }
    let dits = || std::mem::take(&mut *DITS.lock().unwrap());
    // Le F10 marche aussi sans menu de mods.
    assert!(!branchee() && reglages::ouvrir(REGLAGES) && visible() && reglages::ouverts());
    assert!(reglages::fermer().iter().any(|o| o.ends_with("ferme")) && !visible() && !reglages::ouverts());
    brancher(ordonner, true);
    assert!(reglages::anglais());
    recevoir(FR);
    basculer();
    assert!(visible() && !reglages::ouverts() && veut(vk::BAS));
    assert_eq!(dits(), ["ouvre"]);
    // F10 par-dessus : F4 se ferme, et ne reçoit plus une touche ni un clic.
    assert!(reglages::ouvrir(REGLAGES));
    assert_eq!(dits(), ["ferme"]);
    assert!(visible() && reglages::ouverts() && !veut(vk::BAS));
    basculer();
    touche(vk::ENTREE, 0);
    recevoir(&FR.replace("God mode", "God  mode"));
    assert!(reglages::ouverts() && dits().is_empty());
    assert!(etat().modele.as_ref().unwrap().titre.is_some(), "l'image reste celle des réglages");
    // Ses ordres attendent qu'on vienne les prendre ; ils ne vont jamais au menu de mods.
    reglages::touche(vk::DROITE, 0);
    assert_eq!(reglages::visee().as_deref(), Some("nettete"));
    let ordres = reglages::ordres();
    assert!(ordres.len() == 1 && ordres[0].ends_with("regler\tnettete\t3") && reglages::ordres().is_empty(), "{ordres:?}");
    reglages::touche(vk::ECHAP, 0);
    assert!(!visible() && reglages::ordres()[0].ends_with("ferme") && dits().is_empty());
    // F4 se rouvre : ses pages sont les siennes.
    basculer();
    assert!(visible() && !reglages::ouverts() && etat().modele.as_ref().unwrap().titre.is_none());
    basculer();
    assert_eq!(dits(), ["ouvre", "ferme"]);
    // Une faute : la fenêtre se ferme, le dit, et ne revient pas ; l'ancien panneau prend la suite.
    assert!(reglages::ouvrir(REGLAGES));
    faute("essai");
    assert!(!visible() && reglages::ordres().last().is_some_and(|o| o == reglages::PANNE) && !reglages::ouvrir(REGLAGES));
}

/// Les vraies pages : chaque valeur possible de chaque réglage tient dans sa case, aux deux tailles d'écran.
#[test]
fn chaque_valeur_tient() {
    let textes = match std::env::var_os("HNH_F10_TEXTES").map(std::path::PathBuf::from) {
        Some(d) => ["fr", "en"].map(|l| std::fs::read_to_string(d.join(format!("{l}.txt"))).expect("les pages du F10")).to_vec(),
        None => vec![REGLAGES.to_owned()],
    };
    let mut p = police::Polices::new();
    for texte in textes {
        let mut e = etat_de(&texte);
        for ecran in [GRAND, [1920, 1080]] {
            for page in 0..e.modele.as_ref().unwrap().pages.len() {
                e.aller_page(page);
                e.deplies.insert(page);
                let options: Vec<(String, usize)> =
                    e.page().unwrap().sections.iter().flat_map(|s| &s.options).filter(|r| r.a_des_choix()).map(|r| (r.id.clone(), r.choix.len())).collect();
                for k in 0..options.iter().map(|o| o.1).max().unwrap_or(0) {
                    for (id, n) in &options {
                        e.attendre(id, k.min(n - 1) as f64, EN_MAIN, Instant::now());
                    }
                    e.defile.fill(0.0);
                    loop {
                        dessiner(&mut e, &mut p, ecran);
                        assert!(e.mise.coupes.is_empty(), "{ecran:?} page {page}, choix {k} : {:?}", e.mise.coupes);
                        if e.defile[page] >= e.mise.defile_max {
                            break;
                        }
                        e.molette(-5.0);
                    }
                }
                e.attendues.clear();
            }
        }
    }
}
