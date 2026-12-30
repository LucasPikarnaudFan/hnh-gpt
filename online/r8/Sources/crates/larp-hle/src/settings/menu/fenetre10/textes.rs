//! Ce que la fenêtre du F10 dit, en français et en anglais simples. Un réglage absent d'ici s'affiche quand même : le français
//! vient alors de `display_label`, `display_help` et `display_value`, l'anglais de sa ligne dans la table des réglages.

use larp_game::settings::{Page as Table, Setting};

use super::super::{display_help, display_label, display_value};

/// Une phrase dans les deux langues.
pub(super) type Mots = (&'static str, &'static str);

pub(super) fn dit((fr, en): Mots, francais: bool) -> &'static str {
    if francais { fr } else { en }
}

/// Une page : identifiant et dessin, nom, résumé, puis ses sections et les clés de chacune, dans l'ordre.
pub(super) struct Page {
    pub id: &'static str,
    pub icone: &'static str,
    pub nom: Mots,
    pub resume: Mots,
    pub sections: &'static [(Mots, &'static [&'static str])],
}

/// Les pages des réglages d'image. Une clé que la table n'a pas est laissée ; une clé absente d'ici va dans [`ailleurs`].
/// Les alertes du jeu envoient à « HDR & FX » et à « Perf Alerts » sous ces noms.
pub(super) const PAGES: &[Page] = &[
    Page {
        id: "image",
        icone: "image",
        nom: ("Image", "Picture"),
        resume: ("Netteté, couleurs, lumières et textures.", "Sharpness, colours, lights and textures."),
        sections: &[
            (("Netteté", "Sharpness"), &["upscaler", "upscaler_mode", "upscaler_sharpening", "upscaler_sharpener", "hnh_anisotropy", "texture_detail"]),
            (("Couleurs et lumières", "Colours and lights"), &["hnh_colors", "hnh_colors_strength", "hnh_lights", "hnh_ambiance", "hnh_ultra_lighting"]),
            (("Reflets et rendu neuronal", "Reflections and neural rendering"), &["ray_reconstruction", "neural_rendering", "neural_rendering_scale"]),
            (("Écran", "Display"), &["display_mode"]),
        ],
    },
    Page {
        id: "fluidite",
        icone: "fluidite",
        nom: ("Fluidité", "Smoothness"),
        resume: ("Images par seconde et temps de réponse.", "Frames per second and response time."),
        sections: &[
            (("Images par seconde", "Frames per second"), &["frame_rate", "hnh_hold_fps", "frame_generation", "frame_generator", "hnh_smoothness", "sync_interval"]),
            (("Temps de réponse", "Response time"), &["reflex", "frame_warp", "frame_warp_reach"]),
        ],
    },
    Page {
        id: "effets",
        icone: "effets",
        nom: ("HDR & FX", "HDR & FX"),
        resume: ("HDR, caméra, effets et compteur de FPS.", "HDR, camera, effects and FPS counter."),
        sections: &[
            (("Caméra", "Camera"), &["first_person", "first_person_fov"]),
            (("Effets de l'image", "Picture effects"), &["motion_blur", "motion_blur_limit", "motion_blur_scale", "depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"]),
            (("HDR et lumière de l'écran", "HDR and screen brightness"), &["hdr", "hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white", "gamma"]),
            (("Compteur et alertes", "Counter and alerts"), &["panel_scale", "perf_alerts"]),
            (("Rendu du jeu", "The game's own rendering"), &["scaling_mode", "taa"]),
        ],
    },
    Page {
        id: "monde",
        icone: "monde",
        nom: ("Ville et météo", "City and weather"),
        resume: ("Passants, voitures, distance et temps qu'il fait.", "People, cars, distance and weather."),
        sections: &[
            (("Temps qu'il fait", "Weather"), &["hnh_weather", "hnh_rain", "rain_fix"]),
            (("Ville", "City"), &["crowd_density", "traffic_density", "draw_scale"]),
        ],
    },
    Page { id: "son", icone: "son", nom: ("Son", "Sound"), resume: ("Casque ou enceintes.", "Headphones or speakers."), sections: &[(("Écoute", "Listening"), &["hnh_sound"])] },
];

/// Où va un réglage que [`PAGES`] ne nomme pas : la page de ce qu'il change d'après sa clé, sinon « Autres ».
pub(super) fn ailleurs(cle: &str) -> &'static str {
    let a = |mots: &[&str]| mots.iter().any(|m| cle.contains(m));
    if a(&["sound", "audio", "volume", "music", "_son", "son_"]) {
        "son"
    } else if a(&["weather", "rain", "meteo", "crowd", "traffic", "density"]) {
        "monde"
    } else if a(&["hdr", "effect", "blur", "vignette", "camera", "fov"]) {
        "effets"
    } else if a(&["frame", "fps", "latency", "reflex", "smooth"]) {
        "fluidite"
    } else if a(&["color", "light", "texture", "sharp", "upscal", "picture"]) {
        "image"
    } else {
        "autres"
    }
}

/// Les thèmes de la page des réglages internes du jeu, et ceux qui restent repliés.
pub(super) const THEMES: [(Mots, bool); 8] = [
    (("Ombres et lumière", "Shadows and light"), false),
    (("Rayons (ray tracing)", "Ray tracing"), false),
    (("Eau et reflets", "Water and reflections"), false),
    (("Brume, particules et traces", "Fog, particles and decals"), false),
    (("Personnages, arbres et cheveux", "People, trees and hair"), false),
    (("Textures et relief", "Textures and relief"), false),
    (("Distances", "Distances"), true),
    (("Moteur du jeu", "Game engine"), true),
];

pub(super) fn theme(cle: &str) -> usize {
    let a = |mots: &[&str]| mots.iter().any(|m| cle.contains(m));
    if cle.starts_with("rt_") || cle == "bvh_quality" {
        1
    } else if a(&["water", "reflection", "mirror", "ssro"]) {
        2
    } else if a(&["shadow", "lighting", "illumination", "transmission", "subsurface"]) && !a(&["volumetrics"]) {
        0
    } else if a(&["volumetrics", "particle", "lens_flares", "decal", "deepsurface", "timecycle", "damage"]) {
        3
    } else if a(&["tex_lod", "lod_scale", "grass_lod", "cull", "imposter", "lod_bias", "hd_count"]) {
        6
    } else if a(&["hair", "fur", "tree"]) {
        4
    } else if a(&["texture", "tex_", "mip", "pom_", "tessellation", "sharpen", "decoration"]) {
        5
    } else {
        7
    }
}

/// Clé, nom français (vide : celui de `display_label`), nom anglais (vide : celui de la table).
const NOMS: &[(&str, &str, &str)] = &[
    ("upscaler_sharpening", "", "Sharpness"),
    ("upscaler_sharpener", "", "DLSS sharpening filter"),
    ("hnh_colors", "", "Colours"),
    ("hnh_colors_strength", "", "Colour strength"),
    ("hnh_lights", "Lumières", "Lights"),
    ("hnh_ambiance", "", "Mood by weather"),
    ("hnh_ultra_lighting", "", "Ultra light and reflections"),
    ("hnh_anisotropy", "", "Distant textures"),
    ("hnh_weather", "Changements de temps", "Weather changes"),
    ("hnh_rain", "Pluie et orages", "Rain and storms"),
    ("rain_fix", "Correction de la pluie", "Rain fix"),
    ("hdr_peak_brightness", "Luminosité maximale", "Peak brightness"),
    ("hdr_black_level", "Niveau des noirs", "Black level"),
    ("hdr_brightness", "Luminosité générale", "Overall brightness"),
    ("hdr_paper_white", "Luminosité de l'interface", "HUD brightness"),
    ("aim_vignette", "Coins sombres en visée", "Dark corners when aiming"),
    ("vignette", "Coins sombres", "Dark corners"),
    ("dark_edges", "Bords sombres", ""),
    ("sync_interval", "Rafraîchissements par image", "Refreshes per frame"),
    ("hnh_smoothness", "Cadence des images", "Frame pacing"),
    ("hnh_hold_fps", "", "Hold the frame rate"),
    ("motion_blur_limit", "Longueur maximale du flou", "Longest blur"),
    ("motion_blur_scale", "Force du flou", "Blur strength"),
    ("panel_scale", "", "FPS counter size"),
    ("perf_alerts", "", "FPS alerts (Perf Alerts)"),
    ("desired_fps", "Cadence visée", ""),
    ("directional_shadow_quality", "Ombres du soleil", ""),
    ("global_illumination_quality", "Lumière indirecte", ""),
    ("graphics_quality_preset", "Préréglage du jeu", ""),
    ("lighting_quality", "Éclairage", ""),
    ("local_shadow_quality", "Ombres des lampes", ""),
    ("mirror_quality", "Miroirs", ""),
    ("particle_quality", "Particules", ""),
    ("reflection_quality", "Reflets", ""),
    ("subsurface_scatter_quality", "Lumière sous la peau", ""),
    ("tessellation", "Relief des surfaces", ""),
    ("texture_quality", "Textures", ""),
    ("volumetrics_quality", "Brume et rayons de soleil", ""),
    ("water_quality", "Eau", ""),
    ("async_compute_enabled", "Calcul en parallèle", ""),
    ("alpha_transmission", "Lumière à travers les feuilles", ""),
    ("bvh_quality", "Précision des rayons", ""),
    ("damage_models_enabled", "Dégâts visibles", ""),
    ("decal_quality", "Traces et salissures", ""),
    ("decoration_resolution_shift", "Textures de décoration", ""),
    ("deepsurface_quality", "Sable et boue", ""),
    ("directional_screen_space_shadow_quality", "Petites ombres du soleil", ""),
    ("fur_display_quality", "Fourrure", ""),
    ("grass_lod", "Distance de l'herbe", ""),
    ("hair_gpu_memory_budget", "Mémoire des cheveux", ""),
    ("hair_simulation_quality", "Mouvement des cheveux", ""),
    ("lod_scale", "Distance des objets", ""),
    ("tex_lod_scale_global", "Textures, toutes", ""),
    ("tex_lod_scale_mat_high", "Textures, matières fines", ""),
    ("tex_lod_scale_mat_med", "Textures, matières moyennes", ""),
    ("tex_lod_scale_mat_low", "Textures, matières simples", ""),
    ("tex_lod_scale_buildings", "Textures, immeubles", ""),
    ("tex_lod_scale_objects", "Textures, objets", ""),
    ("tex_lod_scale_hd", "Textures, modèles détaillés", ""),
    ("tex_lod_scale_orphan_hd", "Textures, modèles isolés", ""),
    ("tex_lod_scale_lod", "Textures, modèles éloignés", ""),
    ("tex_lod_scale_slod1", "Textures, lointain 1", ""),
    ("tex_lod_scale_slod2", "Textures, lointain 2", ""),
    ("tex_lod_scale_slod3", "Textures, lointain 3", ""),
    ("tex_lod_scale_slod4", "Textures, lointain 4", ""),
    ("small_cull_threshold", "Petits objets cachés", ""),
    ("max_tex_upgrades_per_frame", "Textures affinées par image", ""),
    ("texture_streaming_quality", "Chargement des textures", ""),
    ("lens_flares_screen_res_div_exponent", "Reflets d'objectif", ""),
    ("ped_max_texture_quality", "Textures des passants", ""),
    ("ped_prop_max_texture_quality", "Textures de leurs objets", ""),
    ("pom_quality", "Relief des murs et des sols", ""),
    ("rt_directional_shadows", "Ombres du soleil", ""),
    ("rt_local_shadows", "Ombres des lampes", ""),
    ("rt_lod_light_shadows", "Lampes éloignées", ""),
    ("rt_dynamic_shadows", "Objets qui bougent", ""),
    ("shadow_alpha_shadow_quality", "Ombres des feuillages", ""),
    ("shadow_alpha_tinted_shadows", "Ombres teintées", ""),
    ("shadow_grass_shadows", "Ombres de l'herbe", ""),
    ("shadow_long_shadows", "Ombres longues", ""),
    ("shadow_particle_shadows", "Ombres des particules", ""),
    ("shadow_soft_shadows", "Ombres douces", ""),
    ("sharpen_intensity", "Netteté du jeu", ""),
    ("ssro_sample_count", "Précision des reflets d'écran", ""),
    ("transfer_queues_enabled", "Copies en parallèle", ""),
    ("tree_quality", "Arbres", ""),
    ("tree_tessellation_enabled", "Relief des arbres", ""),
    ("imposter_quality", "Objets très éloignés", ""),
    ("vehicle_lod_bias", "Détail des véhicules", ""),
    ("vehicle_max_texture_quality", "Textures des véhicules", ""),
    ("vehicle_hd_count", "Véhicules très détaillés", ""),
    ("volumetrics_lighting_quality", "Lumière dans la brume", ""),
    ("volumetrics_raymarch_resolution_unclamped", "Brume en pleine taille", ""),
    ("water_lighting_quality", "Lumière sur l'eau", ""),
    ("water_reflection_res_x", "Largeur des reflets de l'eau", ""),
    ("water_reflection_res_y", "Hauteur des reflets de l'eau", ""),
    ("water_reflection_ssr", "Reflets d'écran sur l'eau", ""),
    ("water_simulation_quality", "Mouvement de l'eau", ""),
    ("water_surface_wave_sim_quality", "Vagues", ""),
    ("water_tessellation_quality", "Relief de l'eau", ""),
    ("weapon_max_texture_quality", "Textures des armes", ""),
    ("world_height_shadow_quality", "Ombres du paysage", ""),
    ("map_msaa", "Carte plus lisse", ""),
    ("vrs_enabled", "Finesse variable", ""),
    ("timecycle_quality", "Ambiance selon l'heure", ""),
    ("manual_mip_bias", "Finesse des textures", ""),
];

/// Clé, aide française (vide : celle de `display_help`), aide anglaise (vide : celle de la table).
const AIDES: &[(&str, &str, &str)] = &[
    ("upscaler", "Ce qui agrandit l'image du jeu : DLSS, FSR ou XeSS. Sans eux, le jeu utilise le sien (TAAU).", "What enlarges the game's picture: DLSS, FSR or XeSS. Without them the game uses its own (TAAU)."),
    ("upscaler_mode", "Natif : la plus belle image. Qualité, Équilibré, Performance : plus de FPS, un peu moins de détails.", "Native: the best picture. Quality, Balanced, Performance: more FPS, a little less detail."),
    ("upscaler_sharpening", "Contours plus ou moins marqués, par pas de 5 %. Sans effet avec le mode du jeu.", "How crisp the edges are, in steps of 5%. No effect with the game's own upscaler."),
    ("upscaler_sharpener", "RCAS : propre, sans halo. CAS : plus de contraste dans les détails. À comparer à netteté égale.", "RCAS: clean, no halo. CAS: more contrast in fine detail. Compare them at the same sharpness."),
    ("ray_reconstruction", "Remplace le DLSS ordinaire par un autre, qui agrandit l'image et nettoie aussi le grain des reflets et des ombres. Un peu plus lourd. Les filtres du jeu restent allumés. Demande DLSS.", "Replaces the usual DLSS with one that enlarges the picture and also cleans the grain in reflections and shadows. A little heavier. The game's own filters stay on. Needs DLSS."),
    ("neural_rendering", "Rendu neuronal DLSS 5. Demande DLSS, FSR ou XeSS et ses modules. Très lourd.", "DLSS 5 neural rendering. Needs DLSS, FSR or XeSS and its modules. Very heavy."),
    ("neural_rendering_scale", "Taille de travail du rendu neuronal. Plus petite : plus de FPS, moins de détails fins.", "Working size of neural rendering. Smaller: more FPS, less fine detail."),
    ("texture_detail", "Moins de détail dans les textures, pour une carte dont la mémoire se remplit (voir F9).", "Less texture detail, for a card whose memory fills up (see F9)."),
    ("display_mode", "Sans bordure : tout l'écran. En fenêtre : une fenêtre qui se déplace. Alt + Entrée change aussi.", "Borderless: the whole screen. Windowed: a window you can move. Alt + Enter switches too."),
    ("hnh_colors", "", "Colours of the scene; the interface stays the same. Original: the game's own picture."),
    ("hnh_colors_strength", "", "From 0% (the game's colours) to 100% (the whole style). No effect while Colours is Original."),
    ("hnh_lights", "", "Lamps, headlights and neon signs glow around themselves, above all at night."),
    ("hnh_ambiance", "", "Sun, golden hour, night, overcast, mist, rain and storm each get their own light, fading along with the game's weather. Original: no change."),
    ("hnh_ultra_lighting", "Compte seulement si « Lumière indirecte » est sur Ultra. Allégée : lumière un peu plus douce, reflets aussi fins. Très allégée : reflets moins fins, comme sur la console.", "Only counts while “Global illumination quality” is Ultra. Lighter: slightly softer bounced light, reflections just as fine. Lightest: coarser reflections, as on the console."),
    ("global_illumination_quality", "La lumière qui rebondit sur les murs et les sols, et la finesse des reflets. Ultra est de loin le plus lourd : « Lumière et reflets ultra », page Image, l'allège.", "Light bouncing off walls and floors, and how fine the reflections are. Ultra is by far the heaviest: “Ultra light and reflections”, on the Picture page, makes it lighter."),
    ("reflection_quality", "Le reflet du décor autour de toi. Moyen, Haut et Ultra donnent la même image ; Bas, un reflet un peu plus flou. La finesse des autres reflets suit « Lumière indirecte ».", "The scenery reflected around you. Medium, High and Ultra give the same picture; Low, a slightly blurrier one. The other reflections follow “Global illumination quality”."),
    ("hnh_anisotropy", "", "Roads and walls sharper far away and at an angle. 16x everywhere: road markings, posters and signs too."),
    ("hnh_weather", "", "How often the weather changes. The clock, the missions and the saves stay the same."),
    ("frame_rate", "Le nombre d'images par seconde que le jeu vise. 60 pour la plus grande fluidité.", "The frames per second the game aims for. 60 is the smoothest."),
    ("frame_generation", "Ajoute des images entre celles du jeu. Demande DLSS, FSR ou XeSS. F9 montre les FPS réels à côté.", "Adds pictures between the game's own. Needs DLSS, FSR or XeSS. F9 shows the real FPS beside them."),
    ("frame_generator", "Ce qui fabrique ces images : DLSS (RTX 40 et 50), FSR (toutes les cartes, ×2) ou XeSS (au redémarrage).", "What makes these pictures: DLSS (RTX 40 and 50), FSR (any card, 2x) or XeSS (after a restart)."),
    ("hnh_smoothness", "Régulière : une image prête trop tôt attend son tour, pour un mouvement plus régulier. Environ 4 % d'images en moins. Tourne la caméra pour comparer.", "Regular: a frame that is ready too early waits its turn, for steadier motion. About 4% fewer frames. Turn the camera to compare."),
    ("hnh_hold_fps", "En ville, quand le calcul du jeu est trop long pour cette cadence : un peu moins de passants et de voitures, jusqu'à la moitié, puis ils reviennent. Tes choix ne changent pas.", "In the city, when the game's own work is too long for this rate: slightly fewer people and cars, down to half, then they come back. Your choices do not change."),
    ("reflex", "Réduit le temps entre ta touche et l'image. Boost garde en plus la carte à pleine vitesse. NVIDIA.", "Shortens the time from your press to the picture. Boost also keeps the card at full speed. NVIDIA."),
    ("frame_warp", "Recale l'image sur ta visée au dernier moment. Demande une RTX et DLSS. Peut baver sur les bords.", "Shifts the picture to your aim at the last moment. Needs an RTX card and DLSS. Edges may smear."),
    ("frame_warp_reach", "De combien de degrés une image peut être recalée. Au-delà de 1,9, les bords bavent davantage.", "How many degrees a picture may be shifted. Above 1.9 the edges smear more."),
    ("sync_interval", "Compte seulement quand la limite de FPS est à 0. 1 convient presque toujours.", "Only counts while the frame-rate cap is 0. 1 is almost always right."),
    ("vignette", "Coupé : les coins de l'image restent clairs. Peut coûter un peu de temps à la carte.", "Off: the corners of the picture stay bright. May cost the card a little time."),
    ("aim_vignette", "Coupé : les coins restent clairs en visant et à grande vitesse.", "Off: the corners stay bright when aiming and at high speed."),
    ("dark_edges", "Coupé : les bords de l'écran restent clairs. À rallumer si des carrés apparaissent.", "Off: the edges of the screen stay bright. Turn it back on if square blocks show."),
    ("heat_haze", "Coupé : l'air chaud ne déforme plus l'image. Le ciel ne change pas.", "Off: hot air no longer distorts the picture. The sky stays the same."),
    ("depth_of_field", "Coupé : tout reste net, de près comme de loin.", "Off: everything stays in focus, near and far."),
    ("scaling_mode", "Taille de l'image de base du jeu. Sans effet quand DLSS, FSR ou XeSS est choisi.", "Size of the game's base picture. No effect while DLSS, FSR or XeSS is chosen."),
    ("taa", "Lissage des bords par le jeu. 0 le coupe, 1 est son réglage normal.", "The game's own edge smoothing. 0 turns it off, 1 is its normal setting."),
    ("draw_scale", "Jusqu'où l'herbe et les objets se voient. Plus bas : plus de FPS, moins de petits objets au loin.", "How far grass and objects show. Lower: more FPS, fewer small objects far away."),
    ("crowd_density", "Le nombre de passants. Plus bas : plus de FPS en ville.", "How many people are around. Lower: more FPS in the city."),
    ("traffic_density", "Le nombre de voitures, sur la route et garées. Plus bas : plus de FPS en ville.", "How many cars, driving and parked. Lower: more FPS in the city."),
    ("first_person", "La vue depuis les yeux du personnage, à pied et en voiture. F7 la change aussi.", "The view through the character's eyes, on foot and driving. F7 switches it too."),
    ("first_person_fov", "La largeur de ce que tu vois à la première personne. Le zoom marche toujours.", "How wide you see in first person. Zoom still works."),
    ("perf_alerts", "Auto : prévient seulement quand la mémoire ou les effets ralentissent le jeu. Toujours : dit ce qui limite.", "Auto: only warns when memory or shaders slow the game down. Always: says what limits it."),
    ("panel_scale", "La taille du compteur de F9. Les plus grandes sont réduites pour tenir à l'écran.", "Size of the F9 counter. The largest are reduced to fit the screen."),
];

/// Les lignes `frame_warp` et `frame_warp_reach` quand c'est notre calcul qui tourne l'image (`LARP_HNH_CADRAGE`,
/// `larp_gpu::framewarp`) : il n'a besoin ni d'une RTX, ni du fichier de NVIDIA.
pub(in crate::settings) const CAMERA: &[(&str, &str, &str)] = &[
    ("frame_warp", "Caméra immédiate (essai)", "Instant camera (trial)"),
    ("frame_warp_reach", "Caméra immédiate : angle", "Instant camera: angle"),
];
pub(in crate::settings) const CAMERA_AIDE: &[(&str, &str, &str)] = &[
    ("frame_warp", "La vue suit ta souris plus vite : l'image finie est tournée au dernier moment. Marcher, tirer et les touches ne changent pas.", "The view follows your mouse sooner: the finished picture is turned at the last moment. Moving, shooting and keys stay the same."),
    ("frame_warp_reach", "De combien de degrés l'image peut tourner. Plus : la vue suit mieux les gestes vifs. Moins : bords plus propres, personnage plus stable.", "How many degrees the picture may turn. More: the view keeps up with fast moves. Less: cleaner edges, a steadier character."),
];

fn cherche(table: &[(&str, &'static str, &'static str)], cle: &str, francais: bool) -> Option<&'static str> {
    let &(_, fr, en) = table.iter().find(|l| l.0 == cle)?;
    Some(if francais { fr } else { en }).filter(|t| !t.is_empty())
}

pub(super) fn nom(def: &Setting, francais: bool) -> String {
    if larp_gpu::framewarp::a_nous() && let Some(nom) = cherche(CAMERA, def.key, francais) {
        return nom.to_owned();
    }
    let ecrit = || if francais { display_label(def.label) } else { def.label };
    cherche(NOMS, def.key, francais).unwrap_or_else(ecrit).to_owned()
}

pub(super) fn aide(def: &Setting, francais: bool) -> String {
    if larp_gpu::framewarp::a_nous() && let Some(aide) = cherche(CAMERA_AIDE, def.key, francais) {
        return aide.to_owned();
    }
    if let Some(a) = cherche(AIDES, def.key, francais) {
        return a.to_owned();
    }
    if !francais {
        return def.about.to_owned();
    }
    // Les réglages internes du jeu n'ont qu'une phrase anglaise, et personne n'a encore jugé leur effet ici.
    match display_help(def.label, def.about) {
        about if about == def.about && def.page == Table::Untested && about.contains("no reader") => {
            "Réglage interne du jeu, sans effet connu dans cette version.".to_owned()
        }
        about if about == def.about && def.page == Table::Untested => {
            "Réglage interne du jeu, pas encore vérifié sur ce PC. « Jeu » lui rend son propre choix.".to_owned()
        }
        about => about.to_owned(),
    }
}

/// Un nombre comme les listes en ont : « 50% », « 0.25 », « 70 deg », « 8x ». Le nombre, et ce qui le suit.
pub(super) fn nombre(texte: &str) -> Option<(&str, &str)> {
    let fin = texte.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-'))).unwrap_or(texte.len());
    let (n, unite) = texte.split_at(fin);
    n.parse::<f64>().ok().filter(|_| matches!(unite.trim(), "" | "%" | "deg" | "x" | "nits")).map(|_| (n, unite.trim()))
}

/// Une valeur de la table, écrite pour être lue.
pub(super) fn valeur(def: &Setting, texte: &str, francais: bool) -> String {
    let entre = |debut: &str| texte.strip_prefix(debut).and_then(|t| t.strip_suffix(')'));
    if let Some(v) = entre("default (") {
        return format!("{} ({})", dit(("Défaut", "Default"), francais), en_bas(&mot(def, v, francais)));
    }
    if let Some(v) = entre("title (") {
        return format!("{} ({})", dit(("Jeu", "Game"), francais), en_bas(&mot(def, v, francais)));
    }
    mot(def, texte, francais)
}

/// « Qualité » dans une parenthèse : « qualité ». Un sigle garde ses capitales.
fn en_bas(mot: &str) -> String {
    let mut c = mot.chars();
    match (c.next(), c.clone().next()) {
        (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() && !matches!(mot, "XeSS") => a.to_lowercase().chain(c).collect(),
        _ => mot.to_owned(),
    }
}

fn mot(def: &Setting, texte: &str, francais: bool) -> String {
    if let Some((n, unite)) = nombre(texte) {
        // La netteté va de 0 à 1 dans le fichier : elle se lit en pour cent, comme dans l'ancien panneau.
        let part = n.parse::<f64>().ok().filter(|_| unite.is_empty() && def.key == "upscaler_sharpening");
        let n = part.map_or_else(|| n.to_owned(), |v| format!("{:.0}", v * 100.0));
        let n = if francais { n.replace('.', ",") } else { n };
        let unite = match unite {
            "" if part.is_some() => "%",
            "" if matches!(def.key, "hdr_peak_brightness" | "hdr_paper_white") => "nits",
            "" if def.key == "first_person_fov" => "deg",
            u => u,
        };
        return match unite {
            "%" if francais => format!("{n}\u{a0}%"),
            "x" if francais => format!("×\u{a0}{n}"),
            "deg" => format!("{n}°"),
            "nits" => format!("{n}\u{a0}nits"),
            u => format!("{n}{u}"),
        };
    }
    let (fr, en) = match texte {
        "DLSS where the card has it, else FSR" => ("auto", "auto"),
        "launcher" => ("launcher", "launcher"),
        "max fps" => ("Max de FPS", "Max FPS"),
        "title" | "game" | "Game default" => ("Jeu", "Game"),
        "Game Default (TAAU)" => ("Jeu (TAAU)", "Game (TAAU)"),
        "Auto (FSR)" => ("Auto (FSR)", "Auto (FSR)"),
        "on" => ("Activé", "On"),
        "off" => ("Coupé", "Off"),
        "dlss" => ("DLSS", "DLSS"),
        "fsr" => ("FSR", "FSR"),
        "xess" => ("XeSS", "XeSS"),
        "rcas" => ("RCAS", "RCAS"),
        "cas" => ("CAS", "CAS"),
        "auto" => ("Auto", "Auto"),
        "low" => ("Bas", "Low"),
        "medium" => ("Moyen", "Medium"),
        "high" => ("Haut", "High"),
        "ultra" => ("Ultra", "Ultra"),
        "16x all" => ("16x partout", "16x everywhere"),
        "full" => ("Entière", "Full"),
        "1 level down" => ("Un cran de moins", "One level less"),
        "2 levels down" => ("Deux crans de moins", "Two levels less"),
        "borderless" => ("Sans bordure", "Borderless"),
        "windowed" => ("En fenêtre", "Windowed"),
        "boost" => ("Boost", "Boost"),
        _ => {
            // Celles des autres lignes : leur français est dans `display_value`, leur anglais dans la table.
            let t = if francais { display_value(texte.to_owned()) } else { texte.to_owned() };
            let mut c = t.chars();
            return c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect());
        }
    };
    dit((fr, en), francais).to_owned()
}

/// Les phrases que le moteur écrit dans une seule langue, reconnues à un morceau. Une phrase inconnue passe telle quelle.
const ETATS: &[(&str, &str, &str)] = &[
    ("DLSS answers", "DLSS est en marche.", "DLSS is running."),
    ("answers.", "En marche.", "Running."),
    ("Waits for the title's frame reset", "Se met en place à la prochaine image.", "Set up at the next frame."),
    ("Taken at the next start", "Pris au prochain démarrage du jeu.", "Taken at the next start of the game."),
    ("Off (DLSS filter", "Coupée.", "Off."),
    ("on DLSS's picture", "En marche sur l'image de DLSS.", "Running on DLSS's picture."),
    ("FSR's own sharpening", "FSR utilise sa propre netteté.", "FSR uses its own sharpening."),
    ("own upscaler is not sharpened", "Sans effet avec le mode du jeu.", "No effect with the game's own upscaler."),
    ("Off (DLSS Super Resolution", "Coupée : DLSS travaille seul.", "Off: DLSS works alone."),
    ("waiting for G-buffer", "Choisie : attend l'image du jeu.", "On: waiting for the game's picture."),
    ("Fell back to DLSS", "DLSS seul a repris la main.", "DLSS alone took over."),
    ("Unavailable (", "Indisponible sur ce PC.", "Not available on this PC."),
    ("Waiting for depth", "Attend l'image du jeu.", "Waiting for the game's picture."),
    ("Enable DLSS, FSR or XeSS", "Choisis d'abord DLSS, FSR ou XeSS.", "Choose DLSS, FSR or XeSS first."),
    ("Needs the layer's upscaler", "Choisis d'abord DLSS ou FSR.", "Choose DLSS or FSR first."),
    (" generates ", "En marche.", "Running."),
    ("next present", "Se met en place à la prochaine image.", "Set up at the next frame."),
    ("Given to the driver", "Se met en place à la prochaine image.", "Set up at the next frame."),
    ("Paused while XeSS", "En pause pendant que XeSS travaille.", "Paused while XeSS is working."),
    ("Not there:", "Absent sur ce PC.", "Not there on this PC."),
    ("The driver refused", "Le pilote de la carte a refusé ce mode.", "The card's driver refused this mode."),
    ("Active: HDR10", "En marche : HDR10.", "Running: HDR10."),
    ("Windows HDR is off", "Choisi, mais le HDR de Windows est coupé.", "On, but the HDR of Windows is off."),
    ("No effect while HDR10", "Sans effet tant que le HDR10 est coupé.", "No effect while HDR10 is off."),
    ("not in effect", "Sans effet pour l'instant.", "Not in effect right now."),
    ("hooks are unavailable", "Indisponible avec cette version du jeu.", "Not available with this version of the game."),
    ("now: borderless", "En ce moment : sans bordure.", "Now: borderless."),
    ("now: windowed", "En ce moment : en fenêtre.", "Now: windowed."),
    ("Active (", "En marche.", "Running."),
    ("Active at ", "En marche.", "Running."),
    // La cadence des images (`larp_gpu::hnh_fluidite`), écrite en français.
    ("La cadence se règle", "Choisie : elle se règle en une seconde de jeu.", "On: it settles within a second of play."),
    ("une image du jeu toutes les", "En marche : les images prêtes trop tôt attendent leur tour.", "Running: frames that are ready too early wait their turn."),
    // La caméra immédiate (`larp_gpu::framewarp`), écrite en français.
    ("elle agit dès que tu tournes", "Prête : elle agit dès que tu tournes la caméra.", "Ready: it acts as soon as you turn the camera."),
    ("l'image suit ta souris", "En marche : l'image suit ta souris au dernier moment.", "Running: the picture follows your mouse at the last moment."),
    ("Elle apprend ta souris", "Elle apprend ta souris : tourne la caméra quelques secondes.", "Learning your mouse: turn the camera for a few seconds."),
    ("images ajoutées du DLSS seulement", "En pause : elle marche avec les images ajoutées du DLSS seulement.", "Paused: it only works with the frames DLSS adds."),
    ("En pause avec les images ajoutées", "En pause pendant que des images sont ajoutées.", "Paused while frames are being added."),
    ("le kit de NVIDIA a refusé ses données", "En pause : le kit de NVIDIA a refusé ses données.", "Paused: NVIDIA's kit refused its data."),
    ("l'image est étirée à la fenêtre", "En pause : l'image est étirée à la fenêtre.", "Paused: the picture is stretched to the window."),
    ("la carte a refusé ce calcul", "Indisponible : la carte a refusé ce calcul.", "Not available: the card refused this work."),
    ("l'interface est dessinée dans l'image", "Sans effet en 3840x2160 : l'interface est dessinée dans l'image.", "No effect at 3840x2160: the game draws its interface into the picture."),
    // Tenir la cadence (`larp_gpu::hnh_regulateur`), écrite en français.
    ("le pilote ne dit pas le temps de la carte", "Sans effet : le pilote ne donne pas le temps de la carte.", "No effect: the driver does not report the card's time."),
    ("Elle se met en place", "Choisie : elle se met en place en quelques secondes de jeu.", "On: it settles within a few seconds of play."),
    ("passants et de voitures en ce moment", "Elle agit : un peu moins de passants et de voitures en ce moment.", "At work: slightly fewer people and cars right now."),
    ("la ville reste pleine", "La carte graphique limite les FPS : la ville reste pleine.", "The graphics card limits the FPS: the city stays full."),
    ("la ville est à ta valeur", "Rien à faire en ce moment : la ville est à ta valeur.", "Nothing to do right now: the city is at your setting."),
    // La génération d'images (`c21`), écrite sans accents.
    ("Desactive la generation avant", "Coupe d'abord la génération d'images, puis change de générateur.", "Turn frame generation off first, then change the generator."),
    ("Choisis DirectX 12", "Choisis DirectX 12 dans le launcher pour l'activer.", "Choose DirectX 12 in the launcher to turn it on."),
    ("Mode hors capacites", "Ta carte ne sait pas le faire : le choix d'avant reste.", "Your card cannot do it: the choice before stays."),
    ("Capacites en attente", "La carte n'a pas encore répondu. Réessaie dans un instant.", "The card has not answered yet. Try again in a moment."),
    ("Fournisseur indisponible", "Ce générateur n'est pas là : choisis-en un autre.", "This generator is not there: choose another one."),
    ("Arret en cours", "La génération s'arrête : réessaie dans un instant.", "Frame generation is stopping: try again in a moment."),
    ("Desactive. ", "Coupée pour l'instant.", "Off for now."),
    ("il démarre au prochain lancement", "Enregistré : elle démarre au prochain lancement du jeu.", "Saved: it starts with the next launch of the game."),
    ("il démarre au prochain", "Choisie ici, elle démarre au prochain lancement du jeu.", "Chosen here, it starts with the next launch of the game."),
    ("Valeur imposee", "Imposée pour cette partie.", "Fixed for this session."),
    ("ligne ultra du jeu est allégée", "En place : allégée, avec « Lumière indirecte » sur Ultra.", "In place: lighter, with “Global illumination quality” on Ultra."),
    ("ligne ultra du jeu est très allégée", "En place : très allégée, avec « Lumière indirecte » sur Ultra.", "In place: lightest, with “Global illumination quality” on Ultra."),
    ("ligne ultra du jeu n'est pas", "Sans effet avec cette version du jeu.", "No effect with this version of the game."),
    ("Indisponible : cette version du jeu", "Indisponible avec cette version du jeu.", "Not available with this version of the game."),
];

pub(super) fn etat(texte: &str, francais: bool) -> String {
    ETATS.iter().find(|e| texte.contains(e.0)).map_or_else(|| texte.to_owned(), |e| dit((e.1, e.2), francais).to_owned())
}

/// Ce qui limite les FPS, d'après la ligne du conseiller (`advisor::limiter`).
pub(super) fn limite(texte: &str, francais: bool) -> String {
    let entre = || texte.split_once('(').and_then(|(_, r)| r.split_once(')')).map_or("", |(a, _)| a);
    let chiffres = || entre().chars().filter(|c| c.is_ascii_digit()).collect::<String>();
    let (fr, en) = if texte.starts_with("measuring") {
        ("Mesure des FPS en cours…".to_owned(), "Measuring the FPS…".to_owned())
    } else if texte.starts_with("VRAM") {
        let go = entre().trim_end_matches(" GB");
        (format!("Mémoire de la carte pleine ({} Go) : baisse les textures", go.replace('.', ",")), format!("The card's memory is full ({go} GB): lower the textures"))
    } else if texte.starts_with("LOW MEMORY") {
        ("Mémoire du PC presque pleine : ferme d'autres programmes".to_owned(), "The PC's memory is nearly full: close other programs".to_owned())
    } else if texte.starts_with("Compiling") {
        ("Préparation des effets en cours".to_owned(), "Preparing the shaders".to_owned())
    } else if texte.starts_with("Capped") || texte.starts_with("FPS cap") {
        ("FPS bloqués par « Limite de FPS »".to_owned(), "FPS held by “Frame-rate cap”".to_owned())
    } else if texte.starts_with("GPU") {
        (format!("La carte graphique limite les FPS (occupée à {}\u{a0}%)", chiffres()), format!("The graphics card limits the FPS ({}% busy)", chiffres()))
    } else if texte.starts_with("CPU") {
        (format!("Le processeur limite les FPS (carte occupée à {}\u{a0}%)", chiffres()), format!("The processor limits the FPS (card {}% busy)", chiffres()))
    } else {
        (texte.to_owned(), texte.to_owned())
    };
    if francais { fr } else { en }
}

/// Les réglages de la souris et du clavier : identifiant, nom et aide en anglais. Le français est dans `control_row_view`.
const COMMANDES: &[(&str, &str, &str)] = &[
    ("AimSensitivity", "Aiming sensitivity", "How fast the mouse turns the view when aiming directly. [ and ] change it too."),
    ("StickSensitivity", "Stick sensitivity", "How fast the mouse is when it plays the right stick, the weapon wheel included."),
    ("InvertY", "Invert the vertical axis", "Mouse up looks down, and the other way round."),
    ("SprintMode", "Sprint mode", "How the sprint key works: A tapped, A held, or the left stick clicked or held."),
    ("KeyboardDriving", "Keyboard driving", "W and S to drive, Shift and Ctrl to lean, Space for the handbrake. F5 switches it too."),
    ("VehicleAutoCenter", "Camera behind the car", "Auto: the camera goes back behind the car 1.5 s after the mouse stops. F8 switches it too."),
    ("NativeActions", "PC actions", "H headlights, G quick throw, X shoulder, Ctrl dive, right click to aim in a car."),
    ("WheelWeaponSwitch", "Weapons on the wheel", "The mouse wheel changes weapon on foot and in the weapon wheel."),
    ("AutoPadLayout", "Automatic layout", "Matches the keys on foot to the controller. Off: your own keys."),
    ("PromptStyle", "Button icons", "The icons the game shows: keyboard, Xbox or PlayStation. Auto follows your keys."),
];

/// Les mêmes, en français, là où `control_row_view` parle au programmeur.
const COMMANDES_FR: &[(&str, &str, &str)] = &[
    ("AimSensitivity", "Sensibilité de visée", "La vitesse de la souris quand tu vises. Les touches [ et ] la changent aussi."),
    ("StickSensitivity", "Sensibilité du stick", "La vitesse de la souris quand elle remplace le stick droit, roue des armes comprise."),
    ("InvertY", "Inverser haut et bas", "La souris vers le haut regarde vers le bas."),
    ("SprintMode", "Façon de courir", "Comment la touche de course agit : A répété, A maintenu, ou le stick gauche cliqué ou maintenu."),
    ("KeyboardDriving", "Conduite au clavier", "Z et S pour rouler, Maj et Ctrl pour se pencher, Espace pour le frein à main. F5 la change aussi."),
    ("VehicleAutoCenter", "Caméra derrière la voiture", "Auto : elle revient derrière la voiture 1,5 s après le dernier geste de la souris. F8 la change aussi."),
    ("NativeActions", "Actions PC", "H phares, G lancer rapide, X épaule, Ctrl plonger, clic droit pour viser en voiture."),
    ("WheelWeaponSwitch", "Armes à la molette", "La molette change d'arme, à pied et dans la roue des armes."),
    ("AutoPadLayout", "Disposition automatique", "Accorde les touches à pied à la manette. Coupé : tes propres touches."),
    ("PromptStyle", "Icônes des touches", "Les icônes que le jeu montre : clavier, Xbox ou PlayStation. Auto suit tes touches."),
];

/// Nom et aide d'une ligne de la souris et du clavier ; `sinon` : ce que l'ancien panneau en dit.
pub(super) fn commande(id: &str, sinon: Mots, francais: bool) -> Mots {
    let table = if francais { COMMANDES_FR } else { COMMANDES };
    table.iter().find(|l| l.0 == id).map_or(sinon, |l| (l.1, l.2))
}

/// La valeur d'une ligne de la souris et du clavier.
pub(super) fn reponse(id: &str, texte: &str, francais: bool) -> String {
    let mots = match (id, texte) {
        ("SprintMode", "tap") => ("A répété", "A tapped"),
        ("SprintMode", "holda") => ("A maintenu", "A held"),
        ("SprintMode", "click") => ("Stick cliqué", "Stick clicked"),
        ("SprintMode", "hold") => ("Stick maintenu", "Stick held"),
        ("VehicleAutoCenter", "off") => ("Jamais", "Never"),
        ("VehicleAutoCenter", "auto (1.5s)") => ("Auto (1,5 s)", "Auto (1.5 s)"),
        ("VehicleAutoCenter", "on") => ("Tout de suite", "At once"),
        ("PromptStyle", "auto") => ("Auto", "Auto"),
        ("PromptStyle", "keys") => ("Clavier", "Keyboard"),
        ("PromptStyle", "xbox") => ("Xbox", "Xbox"),
        ("PromptStyle", "playstation") => ("PlayStation", "PlayStation"),
        _ => return if francais { texte.replace('.', ",") } else { texte.to_owned() },
    };
    dit(mots, francais).to_owned()
}

/// Les sections de la page des touches.
pub(super) const GROUPES: [Mots; 6] = [
    ("À pied", "On foot"),
    ("Armes", "Weapons"),
    ("Voitures", "Cars"),
    ("Avions et hélicoptères", "Planes and helicopters"),
    ("Téléphone, carte et menus", "Phone, map and menus"),
    ("Mini-jeux et stick droit", "Minigames and right stick"),
];

/// Clé d'une touche, sa section, son nom et son aide en français. L'anglais est dans `mnk::CONTROLS`.
const TOUCHES: &[(&str, usize, &str, &str)] = &[
    ("MoveUp", 0, "Avancer, accélérer", "Marcher tout droit, ou accélérer au volant."),
    ("MoveDown", 0, "Reculer, freiner", "Marcher en arrière, ou freiner au volant."),
    ("MoveLeft", 0, "Aller à gauche", "Marcher ou tourner à gauche."),
    ("MoveRight", 0, "Aller à droite", "Marcher ou tourner à droite."),
    ("A", 0, "Courir, valider (A)", "Courir, nager plus vite, valider dans les menus du jeu."),
    ("Sprint", 0, "Courir (touche en plus)", "Une deuxième touche pour courir, si tu en veux une."),
    ("X", 0, "Sauter, frapper (X)", "Sauter, grimper, frapper ; en voiture, changer d'arme."),
    ("B", 0, "Recharger, annuler (B)", "Recharger l'arme, ou revenir en arrière dans les menus du jeu."),
    ("LS", 0, "S'accroupir (LS)", "S'accroupir à pied."),
    ("RB", 0, "Se couvrir (RB)", "Se mettre à couvert à pied, tirer en voiture."),
    ("RS", 0, "Regarder derrière (RS)", "Regarder derrière soi."),
    ("SwitchShoulder", 0, "Changer d'épaule", "La caméra passe sur l'autre épaule pendant la visée."),
    ("Dive", 0, "Plonger", "Plonger en nageant."),
    ("RT", 1, "Tirer (RT)", "Tirer, ou accélérer à la manette."),
    ("LT", 1, "Viser (LT)", "Viser, ou freiner à la manette."),
    ("LB", 1, "Roue des armes (LB)", "Garder appuyé pour choisir une arme."),
    ("QuickThrow", 1, "Lancer, faire exploser", "Lancer une grenade en visant, ou faire exploser une bombe collante."),
    ("Focus", 1, "Capacité spéciale (LS + RS)", "Les deux sticks d'une seule touche."),
    ("Y", 2, "Monter, descendre (Y)", "Monter dans un véhicule ou en sortir."),
    ("Horn", 2, "Klaxon", "Klaxonner au volant."),
    ("Handbrake", 2, "Frein à main", "Le frein à main des voitures, avec la conduite au clavier."),
    ("Headlights", 2, "Phares", "Allumer ou éteindre les phares."),
    ("VehicleAim", 2, "Viser en voiture", "Viser depuis une voiture ou un bateau sans freiner."),
    ("AircraftYawLeft", 3, "Pivoter à gauche", "Tourner le nez de l'appareil à gauche."),
    ("AircraftYawRight", 3, "Pivoter à droite", "Tourner le nez de l'appareil à droite."),
    ("AircraftPitchForward", 3, "Piquer", "Baisser le nez de l'appareil."),
    ("AircraftPitchBack", 3, "Cabrer", "Lever le nez de l'appareil."),
    ("AircraftGear", 3, "Train d'atterrissage", "Sortir ou rentrer les roues."),
    ("Menu", 4, "Pause (Menu)", "Ouvrir le menu de pause du jeu."),
    ("View", 4, "Carte (Vue)", "Ouvrir la carte."),
    ("DpadUp", 4, "Téléphone (croix haut)", "Sortir le téléphone."),
    ("DpadDown", 4, "Navigation (croix bas)", "Garder appuyé pour la navigation rapide."),
    ("DpadLeft", 4, "Croix gauche", "La croix gauche de la manette : menu du véhicule."),
    ("DpadRight", 4, "Agir, parler (croix droite)", "Parler, ramasser, agir avec ce qui est devant toi."),
    ("RightStickMouse", 5, "Souris comme stick droit", "Garder appuyé pour les mini-jeux : crochetage, démarrage sans clé, pêche."),
    ("LookUp", 5, "Stick droit en haut", "Le stick droit au clavier, pour les mini-jeux."),
    ("LookDown", 5, "Stick droit en bas", "Le stick droit au clavier, pour les mini-jeux."),
    ("LookLeft", 5, "Stick droit à gauche", "Le stick droit au clavier, pour les mini-jeux."),
    ("LookRight", 5, "Stick droit à droite", "Le stick droit au clavier, pour les mini-jeux."),
];

/// La section d'une touche, son nom et son aide ; une touche inconnue garde son texte anglais, en dernière section.
pub(super) fn touche<'a>(cle: &str, anglais: (&'a str, &'a str), francais: bool) -> (usize, &'a str, &'a str) {
    match TOUCHES.iter().find(|t| t.0 == cle) {
        Some(t) if francais => (t.1, t.2, t.3),
        Some(t) => (t.1, anglais.0, anglais.1),
        None => (GROUPES.len() - 1, anglais.0, anglais.1),
    }
}

/// « Shift, Mouse1 » : les noms écrits sur un clavier français.
pub(super) fn lettres(liste: &str, francais: bool) -> String {
    let une = |t: &str| {
        let (fr, en) = match t {
            "Mouse1" => ("Clic gauche", "Left click"),
            "Mouse2" => ("Clic droit", "Right click"),
            "Mouse3" => ("Clic molette", "Wheel click"),
            "Mouse4" => ("Souris 4", "Mouse 4"),
            "Mouse5" => ("Souris 5", "Mouse 5"),
            "Shift" => ("Maj", "Shift"),
            "LShift" => ("Maj gauche", "Left Shift"),
            "RShift" => ("Maj droite", "Right Shift"),
            "Enter" => ("Entrée", "Enter"),
            "Space" => ("Espace", "Space"),
            "Backspace" => ("Retour", "Backspace"),
            "CapsLock" => ("Verr. Maj", "Caps Lock"),
            "Esc" | "Escape" => ("Échap", "Esc"),
            "Delete" => ("Suppr", "Delete"),
            "Up" => ("Haut", "Up"),
            "Down" => ("Bas", "Down"),
            "Left" => ("Gauche", "Left"),
            "Right" => ("Droite", "Right"),
            "PageUp" => ("Page haut", "Page Up"),
            "PageDown" => ("Page bas", "Page Down"),
            "Home" => ("Début", "Home"),
            "End" => ("Fin", "End"),
            "Insert" => ("Inser", "Insert"),
            "WheelUp" => ("Molette haut", "Wheel up"),
            "WheelDown" => ("Molette bas", "Wheel down"),
            "none" | "(unbound)" | "" => ("Aucune", "None"),
            "(off)" => ("Coupé", "Off"),
            t => return t.to_owned(),
        };
        dit((fr, en), francais).to_owned()
    };
    liste.split(", ").map(une).collect::<Vec<_>>().join(", ")
}
