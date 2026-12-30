//! Aucun réglage perdu, chaque choix à sa place, et tout écrit dans les deux langues. Sans jeu, sans carte et sans fenêtre.
//!
//! `HNH_F10_ECRIRE=<dossier>` écrit `fr.txt` et `en.txt`, que les essais de `larp_gpu::overlay::hnh_fenetre` dessinent.

use super::super::tests::menu_with_options;
use super::*;
use larp_game::settings::{Choice, Kind, Setting};

/// Le menu avec son propre fichier de réglages.
fn menu(nom: &str) -> State {
    let mut s = menu_with_options();
    s.path = std::env::temp_dir().join(format!("hnh-f10-{nom}-{}.ini", std::process::id()));
    std::fs::write(&s.path, "[picture]\n; garde\n").unwrap();
    s.file = file::File::parse("[picture]\n; garde\n");
    s.opts = crate::settings::options(&s.path, &s.file);
    s.menu.f10.francais = true;
    s
}

/// Les rangées du texte : identifiant, genre, drapeaux, valeur, nom et aide.
fn rangees(texte: &str) -> Vec<[&str; 6]> {
    let ligne = |l: &str| l.starts_with("O\t");
    texte
        .lines()
        .filter(|l| ligne(l))
        .map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            assert_eq!(c.len(), 13, "{l}");
            [c[1], c[2], c[3], c[4], c[11], c[12]]
        })
        .collect()
}

#[test]
fn f10_aucun_reglage_perdu() {
    let mut s = menu("complet");
    for francais in [true, false] {
        s.menu.f10.francais = francais;
        let texte = ecrire(&mut s);
        let rangees = rangees(&texte);
        let une_fois = |id: &str| assert_eq!(rangees.iter().filter(|r| r[0] == id).count(), 1, "{id}");
        let mut n = 0;
        for o in [PICTURE_PAGE, HDR_FX_PAGE, UNTESTED_PAGE].into_iter().flat_map(|p| on_page(&s, p)) {
            une_fois(s.opts[o].def.key);
            n += 1;
        }
        for row in control_rows() {
            match row {
                ControlRow::Bind(i) => une_fois(&format!("touche.{}", mnk::CONTROLS[i].key)),
                row => une_fois(&format!("{row:?}")),
            }
            n += 1;
        }
        assert_eq!(rangees.len(), n, "et rien d'autre");
        for [id, _, _, _, nom, aide] in rangees {
            assert!(!nom.is_empty() && nom.chars().count() <= 34, "{id} : {nom}");
            assert!(!aide.is_empty() && aide.chars().count() <= 215, "{id} : {} {aide}", aide.chars().count());
        }
    }
    std::fs::remove_file(&s.path).unwrap();
}

/// Chaque valeur que la fenêtre montre, choisie par son rang, est celle qui s'enregistre ; les autres lignes du fichier restent.
#[test]
fn f10_chaque_choix_s_enregistre() {
    let mut s = menu("choix");
    let _ = ecrire(&mut s);
    let rangs: Vec<(String, usize, Vec<usize>)> = s
        .menu
        .f10
        .rangs
        .iter()
        .filter_map(|r| if let Quoi::Reglage(o) = r.quoi { Some((r.id.clone(), o, r.index.clone())) } else { None })
        .collect();
    assert!(rangs.len() > 100);
    for (id, o, index) in rangs {
        // La génération d'images dépend de la carte : `c21` a ses propres essais.
        if matches!(s.opts[o].def.target, Target::FrameGeneration | Target::FrameGenerator) {
            continue;
        }
        for (rang, &i) in index.iter().enumerate().rev() {
            assert!(!ordre(&mut s, &format!("7\tregler\t{id}\t{rang}")));
            poser(&mut s);
            assert_eq!(s.opts[o].wanted, pick(i), "{id} {rang}");
            assert_eq!(s.menu.f10.fait, 7);
            let texte = ecrire(&mut s);
            let r = rangees(&texte).into_iter().find(|r| r[0] == id).unwrap();
            assert_eq!(r[3], rang.to_string(), "{id}");
        }
        // Et le retour au défaut, par son bouton ou par le premier choix.
        ordre(&mut s, &format!("8\tagir\t{id}@"));
        assert_eq!(s.opts[o].wanted, None, "{id}");
    }
    let fichier = std::fs::read_to_string(&s.path).unwrap();
    assert!(fichier.contains("; garde"));
    let relu = crate::settings::options(&s.path, &file::File::parse(&fichier));
    assert!(relu.iter().zip(&s.opts).all(|(a, b)| a.wanted == b.wanted));
    std::fs::remove_file(&s.path).unwrap();
}

/// Un curseur qu'on glisse n'écrit le fichier qu'à l'arrêt, et une variable de lancement garde le dernier mot.
#[test]
fn f10_un_curseur_n_ecrit_qu_a_l_arret() {
    let mut s = menu("glisse");
    let _ = ecrire(&mut s);
    let o = s.opts.iter().position(|o| o.def.key == "hdr_black_level").unwrap();
    let avant = std::fs::read_to_string(&s.path).unwrap();
    for rang in 0..12 {
        ordre(&mut s, &format!("{rang}\tregler\thdr_black_level\t{rang}"));
        assert_eq!(std::fs::read_to_string(&s.path).unwrap(), avant);
    }
    let texte = ecrire(&mut s);
    assert!(["hdr_black_level", "upscaler_sharpening", "crowd_density", "gamma"].iter().all(|c| texte.contains(&format!("\nO\t{c}\tk\t"))));
    // Une autre rangée : la première s'enregistre d'abord.
    ordre(&mut s, "20\tregler\tcrowd_density\t2");
    assert!(s.opts[o].wanted.is_some());
    assert_ne!(std::fs::read_to_string(&s.path).unwrap(), avant);
    poser(&mut s);
    let c = s.opts.iter().position(|o| o.def.key == "crowd_density").unwrap();
    s.opts[c].env = Some(("50%".into(), 0.5));
    let (tenu, texte) = (s.opts[c].wanted, ecrire(&mut s));
    assert_eq!(rangees(&texte).into_iter().find(|r| r[0] == "crowd_density").unwrap()[2], "", "grisée");
    ordre(&mut s, "21\tregler\tcrowd_density\t0");
    poser(&mut s);
    assert_eq!(s.opts[c].wanted, tenu);
    crate::settings::ours(s.opts[c].def.target, None);
    std::fs::remove_file(&s.path).unwrap();
}

/// Les lignes que d'autres ajoutent n'ont rien à écrire ici : leur page et leur forme se trouvent toutes seules.
#[test]
fn f10_une_ligne_neuve_apparait_toute_seule() {
    const POUR_CENT: &[Choice] = &[
        Choice { text: "50%", value: 50.0 },
        Choice { text: "100%", value: 100.0 },
        Choice { text: "150%", value: 150.0 },
        Choice { text: "200%", value: 200.0 },
        Choice { text: "300%", value: 300.0 },
    ];
    const FACONS: &[Choice] = &[Choice { text: "original", value: 0.0 }, Choice { text: "wide range", value: 1.0 }];
    let mut s = menu("neuve");
    for (key, choices) in [("hnh_sound_bass", FACONS), ("hnh_rain_test", POUR_CENT), ("hnh_bidule", FACONS)] {
        let def: &'static Setting = Box::leak(Box::new(Setting {
            key,
            page: Page::Picture,
            label: "Something new",
            about: "What it does.",
            target: Target::Field { at: 0, kind: Kind::I32 },
            choices,
            when: When::Now,
            env: None,
        }));
        s.opts.push(Opt { def, wanted: None, running: None, queued: None, title: None, env: None });
    }
    let texte = ecrire(&mut s);
    let page = |cle: &str| {
        let lignes: Vec<&str> = texte.lines().collect();
        let ici = lignes.iter().position(|l| l.starts_with(&format!("O\t{cle}\t"))).unwrap();
        let page = lignes[..ici].iter().rfind(|l| l.starts_with("C\t")).unwrap().split('\t').nth(1).unwrap();
        (page.to_owned(), lignes[ici].split('\t').nth(2).unwrap().to_owned(), lignes[ici + 1].to_owned())
    };
    assert_eq!(page("hnh_sound_bass"), ("son".into(), "c".into(), "L\thnh_sound_bass\tJeu\tOrigine\tWide range".into()));
    let (ou, genre, choix) = page("hnh_rain_test");
    assert_eq!((ou.as_str(), genre.as_str()), ("monde", "k"));
    assert_eq!(choix, "L\thnh_rain_test\tJeu\t50\u{a0}%\t100\u{a0}%\t150\u{a0}%\t200\u{a0}%\t300\u{a0}%");
    assert_eq!(page("hnh_bidule").0, "autres");
    std::fs::remove_file(&s.path).unwrap();
}

/// Les phrases du moteur se disent dans la langue de la fenêtre, et les alertes du jeu trouvent la page qu'elles nomment.
#[test]
fn f10_parle_les_deux_langues() {
    assert_eq!(textes::limite("GPU (98% busy) - turn off Neural Rendering or lower DLSS mode", true), "La carte graphique limite les FPS (occupée à 98\u{a0}%)");
    assert_eq!(textes::limite("VRAM FULL (15.2/16 GB) - turn off NR or Texture detail", false), "The card's memory is full (15.2/16 GB): lower the textures");
    assert_eq!(textes::etat("DLSS answers.", true), "DLSS est en marche.");
    assert_eq!(textes::etat("Une phrase neuve.", false), "Une phrase neuve.");
    assert_eq!(textes::lettres("Shift, Mouse1", true), "Maj, Clic gauche");
    assert_eq!(textes::lettres("CapsLock, W", false), "Caps Lock, W");
    let mut s = menu("langues");
    let texte = ecrire(&mut s);
    assert!(texte.contains("\tHDR & FX\t") && texte.contains("(Perf Alerts)"));
    let page = |cle: &str| s.opts.iter().find(|o| o.def.key == cle).unwrap();
    for (cle, choix, fr, en) in [
        ("display_mode", None, "Défaut (sans bordure)", "Default (borderless)"),
        ("upscaler", None, "Défaut (auto)", "Default (auto)"),
        ("upscaler_sharpening", None, "Défaut (20\u{a0}%)", "Default (20%)"),
        ("upscaler_sharpening", Some(0), "Coupé", "Off"),
        ("upscaler_sharpening", Some(1), "5\u{a0}%", "5%"),
        ("upscaler", Some(0), "Jeu (TAAU)", "Game (TAAU)"),
        ("frame_warp_reach", Some(1), "1,5", "1.5"),
        ("first_person_fov", Some(0), "70°", "70°"),
        ("hdr_peak_brightness", Some(6), "1000\u{a0}nits", "1000\u{a0}nits"),
        ("frame_generation", Some(1), "×\u{a0}2", "2x"),
        ("water_quality", None, "Jeu", "Game"),
    ] {
        let o = page(cle);
        assert_eq!(textes::valeur(o.def, &o.text(choix), true), fr);
        assert_eq!(textes::valeur(o.def, &o.text(choix), false), en);
    }
    let path = s.path.clone();
    drop(s);
    std::fs::remove_file(path).unwrap();
}

/// « Cadence des images » : dans la page de la fluidité, avec ses mots et son état dans les deux langues.
#[test]
fn f10_la_cadence_des_images_se_dit_dans_les_deux_langues() {
    let mut s = menu("cadence");
    for (francais, nom, choix, etats) in [
        (true, "Cadence des images", "Défaut (max de FPS)\tMax de FPS\tRégulière", ["Choisie", "En marche"]),
        (false, "Frame pacing", "Default (max FPS)\tMax FPS\tRegular", ["On", "Running"]),
    ] {
        s.menu.f10.francais = francais;
        let texte = ecrire(&mut s);
        let lignes: Vec<&str> = texte.lines().collect();
        let ici = lignes.iter().position(|l| l.starts_with("O\thnh_smoothness\t")).unwrap();
        assert_eq!(lignes[..ici].iter().rfind(|l| l.starts_with("C\t")).unwrap().split('\t').nth(1), Some("fluidite"));
        assert_eq!(lignes[ici].split('\t').nth(11), Some(nom));
        assert_eq!(lignes[ici + 1], format!("L\thnh_smoothness\t{choix}"));
        for (dit, debut) in ["Demandée. La cadence se règle en une seconde de jeu.", "Active : une image du jeu toutes les 35.9 ms, 59 % ont attendu."].iter().zip(etats) {
            assert!(textes::etat(dit, francais).starts_with(debut), "{dit}");
        }
    }
    std::fs::remove_file(&s.path).unwrap();
}

/// « Tenir la cadence » : sous la limite de FPS, avec ses mots, et chacune des phrases d'état du moteur dans les deux langues.
#[test]
fn f10_tenir_la_cadence_se_dit_dans_les_deux_langues() {
    let mut s = menu("tenir");
    for (francais, nom, choix, etats) in [
        (true, "Tenir la cadence", "Défaut (coupé)\tCoupé\t40\t45\t60", ["Sans effet : le pilote", "Choisie : elle se met en place", "Elle agit", "La carte graphique", "Rien à faire"]),
        (false, "Hold the frame rate", "Default (off)\tOff\t40\t45\t60", ["No effect: the driver", "On: it settles within a few", "At work", "The graphics card", "Nothing to do"]),
    ] {
        s.menu.f10.francais = francais;
        let texte = ecrire(&mut s);
        let lignes: Vec<&str> = texte.lines().collect();
        let ici = lignes.iter().position(|l| l.starts_with("O\thnh_hold_fps\t")).unwrap();
        assert_eq!(lignes[..ici].iter().rfind(|l| l.starts_with("C\t")).unwrap().split('\t').nth(1), Some("fluidite"));
        assert_eq!(lignes[ici].split('\t').nth(11), Some(nom));
        assert_eq!(lignes[ici + 1], format!("L\thnh_hold_fps\t{choix}"));
        for (dit, debut) in larp_gpu::hnh_regulateur::PHRASES.iter().zip(etats) {
            assert!(textes::etat(dit, francais).starts_with(debut), "{dit} : {}", textes::etat(dit, francais));
        }
    }
    std::fs::remove_file(&s.path).unwrap();
}

/// « Caméra immédiate » : les deux lignes de Frame Warp quand c'est notre calcul qui sert (`LARP_HNH_CADRAGE`), et chacune de ses
/// phrases d'état, dans les deux langues. Sans lui, les mots d'avant.
#[test]
fn f10_la_camera_immediate_se_dit_dans_les_deux_langues() {
    for (francais, etats) in [
        (true, ["Prête", "En marche", "Elle apprend ta souris", "En pause : elle marche", "En pause pendant", "En pause : le kit", "En pause : l'image", "Indisponible", "Sans effet en 3840x2160"]),
        (false, ["Ready", "Running", "Learning your mouse", "Paused: it only", "Paused while", "Paused: NVIDIA's kit", "Paused: the picture", "Not available", "No effect at 3840x2160"]),
    ] {
        for (dit, debut) in larp_gpu::framewarp::PHRASES_CADRAGE.iter().zip(etats) {
            assert!(textes::etat(dit, francais).starts_with(debut), "{dit} : {}", textes::etat(dit, francais));
        }
        // Celles du chemin de NVIDIA restent les siennes.
        for dit in ["Paused: frame generation is on and LARP_FRAME_WARP_WITH_FG=0", "NVIDIA Reflex 2 ready (warps while the camera turns)"] {
            assert_eq!(textes::etat(dit, francais), dit);
        }
    }
    for ((cle, fr, en), (aide, afr, aen)) in textes::CAMERA.iter().zip(textes::CAMERA_AIDE) {
        assert_eq!(cle, aide);
        assert!([fr, en].iter().all(|t| !t.is_empty() && t.chars().count() <= 34 && !t.contains("Warp")), "{cle}");
        assert!([afr, aen].iter().all(|t| !t.is_empty() && t.chars().count() <= 215 && !t.contains("RTX")), "{cle}");
    }
    let mut s = menu("camera");
    let texte = ecrire(&mut s);
    assert!(!larp_gpu::framewarp::a_nous() && !texte.contains("Caméra immédiate"), "coupée d'office");
    std::fs::remove_file(&s.path).unwrap();
}

/// « Lumière et reflets ultra » : sous les couleurs et les lumières, avec ses mots et son état dans les deux langues.
#[test]
fn f10_l_ultra_allege_se_dit_dans_les_deux_langues() {
    let mut s = menu("ultra");
    for (francais, nom, choix, etats) in [
        (true, "Lumière et reflets ultra", "Défaut (origine)\tOrigine\tAllégée\tTrès allégée", ["En place : allégée, avec « Lumière indirecte » sur Ultra.", "En place : très allégée, avec « Lumière indirecte » sur Ultra.", "Sans effet"]),
        (false, "Ultra light and reflections", "Default (original)\tOriginal\tLighter\tLightest", ["In place: lighter, with “Global illumination quality” on Ultra.", "In place: lightest, with “Global illumination quality” on Ultra.", "No effect"]),
    ] {
        s.menu.f10.francais = francais;
        let texte = ecrire(&mut s);
        let lignes: Vec<&str> = texte.lines().collect();
        let ici = lignes.iter().position(|l| l.starts_with("O\thnh_ultra_lighting\t")).unwrap();
        assert_eq!(lignes[..ici].iter().rfind(|l| l.starts_with("C\t")).unwrap().split('\t').nth(1), Some("image"));
        assert_eq!(lignes[ici].split('\t').nth(11), Some(nom));
        assert_eq!(lignes[ici + 1], format!("L\thnh_ultra_lighting\t{choix}"));
        for (dit, debut) in [
            "En place : la ligne ultra du jeu est allégée.",
            "En place : la ligne ultra du jeu est très allégée.",
            "Refusée : la ligne ultra du jeu n'est pas celle attendue.",
        ].iter().zip(etats) {
            assert!(textes::etat(dit, francais).starts_with(debut), "{dit}");
        }
    }
    std::fs::remove_file(&s.path).unwrap();
}

/// Les textes à dessiner : des valeurs comme sur le PC du joueur, une phrase, un réglage visé.
#[test]
fn f10_les_textes_a_dessiner() {
    let Some(dossier) = std::env::var_os("HNH_F10_ECRIRE").map(std::path::PathBuf::from) else { return };
    let mut s = menu("textes");
    for (cle, texte) in [
        ("upscaler", "dlss"),
        ("upscaler_mode", "native"),
        ("upscaler_sharpening", "0.35"),
        ("hnh_colors", "vivid"),
        ("hnh_colors_strength", "80%"),
        ("hnh_anisotropy", "16x"),
        ("frame_rate", "60"),
        ("reflex", "boost"),
        ("ray_reconstruction", "on"),
        ("hdr", "on"),
        ("first_person_fov", "90"),
        ("crowd_density", "85%"),
        ("panel_scale", "125%"),
        ("water_quality", "ultra"),
    ] {
        let o = s.opts.iter_mut().find(|o| o.def.key == cle).unwrap();
        o.wanted = o.def.choices.iter().position(|c| c.text == texte);
        o.running = o.wanted;
        assert!(o.wanted.is_some(), "{cle} {texte}");
    }
    s.menu.f10.visee = Some("upscaler_mode".into());
    for (langue, francais, phrase) in [("fr", true, "Netteté : 35\u{a0}%."), ("en", false, "Sharpness: 35%.")] {
        s.menu.f10.francais = francais;
        dire(&mut s, "ok", phrase.into());
        std::fs::write(dossier.join(format!("{langue}.txt")), ecrire(&mut s)).unwrap();
    }
    std::fs::remove_file(&s.path).unwrap();
}
