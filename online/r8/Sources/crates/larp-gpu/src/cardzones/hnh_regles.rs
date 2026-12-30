//! HNH, 29 déc. 2026 : la fonction d'un travail de la carte (« tri des triangles », « cheveux »,
//! « ombres du soleil »…), lue dans le nom que le jeu donne lui-même à son programme. Un dessin dit
//! ce qu'il pose (« PS_DeferredTextured »). Un calcul est d'un groupe, qui dit presque toujours sa
//! fonction (« meshlet_culling:CS_BatchCullMeshlets ») ; mais son conteneur n'en porte pas le nom,
//! écrit seulement dans l'archive des programmes du jeu : [`complet`] le rend.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Un groupe du jeu par ligne, puis ses calculs, lus une fois hors du jeu dans l'archive des
/// programmes (29 déc. 2026 : 121 groupes, 1 505 noms). Un nom que des groupes de fonctions
/// différentes emploient y est avec l'empreinte qui les sépare. Un nom de plus de trois groupes (les
/// matières, les mèches) n'y est pas : il a sa règle.
const GROUPES: &str = include_str!("hnh_groupes.txt");

/// Les fonctions, dans l'ordre où elles sont essayées : la première qui va est la bonne. Un motif
/// qui commence par `^` est le début du nom, les autres sont cherchés partout.
pub(super) const REGLES: &[(&str, &[&str])] = &[
    ("matieres_vues_par_un_rayon", &["CS_RaytracingResolve"]),
    ("tri_des_matieres_des_rayons", &["^shader_binning_utils:"]),
    ("tri_des_triangles", &["^meshlet_culling:", "^meshlet_tessellation:"]),
    ("tri_des_objets", &["^InstanceCulling:", "^DistantObjects:"]),
    ("reseau_de_neurones", &["^compute_graph_ops:"]),
    ("cheveux", &["^smh_", "^hair_", "^horse_standard_hair", "^bvh_skinning_smh:", "HairStrand", "Smh", "_Hair", "CS_InterpolateStrands", "CS_SolvePer", "PerSplineConstraint", "CS_EstimateStartPosition", "CS_InitSimBuffer"]),
    ("ombres_du_soleil_par_rayons", &["^rtdirectionalshadows:"]),
    ("ombres_des_lampes_par_rayons", &["^shadowmask:"]),
    ("ombres_du_soleil_dessins", &["CascadeShadow", "VS_Cascade_", "PNTri_Cascade", "^cascadeshadows_", "^terrainshadows:"]),
    ("ombres_des_lampes_dessins", &[
        "^shadowSmartBlit:", "SpotLight", "PointLight", "CapsuleLight", "light_proxy", "ShadowProxy", "ShadowRender", "ShadowBlur", "ShadowReveal",
        "UpscaleShadowMask",
    ]),
    ("lumiere_indirecte_du_monde", &["^indirect_light_probes:", "^voxelization:", "^EntityCoarseVoxelization:", "Voxelize"]),
    ("lumiere_indirecte_d_ecran", &["^indirect_diffuse_lighting:"]),
    ("reflets_par_rayons", &["^sr_tracing:", "^sr_denoising:"]),
    ("lumieres_par_carreaux", &["^tiled_lighting:", "^deferred_lighting:", "TL_PS", "TiledLighting"]),
    ("lumieres_lointaines", &["DistantLight", "DistantQuad", "DistantWindow", "HorizonVehicleLight", "QuadLight", "AreaLight"]),
    ("peau", &["^subsurfacescatter:", "SSSResolve", "^ped_skin_processing:"]),
    ("animation_et_vetements", &["^ped_skinning_cs:", "^ped_standard_head_cs:", "^ped_morphable", "^bvh_skinning:", "^clothcompute:", "^cable:", "^instance_rotation"]),
    ("profondeur_pyramide", &["^depth_pyramid:", "DownsampleMinDepth"]),
    ("occlusion_d_ecran_et_amas_de_lampes", &["^deferred_tiled:"]),
    ("stabilisation_TAA", &["^TAA", "^TemporalAA:", "^FSRCreateMasks:", "PS_TAA", "VS_TAA", "PS_Temporal", "VS_Temporal", "VelocityFill"]),
    ("transparence_verre_et_feuilles", &["^alphaResolve:"]),
    ("effets_d_ecran", &[
        "^Bloom:", "^avgLuminanceCompute:", "^DepthOfField:", "^Autofocus:", "^lens_flares:", "^postfx", "^BilateralGrid:", "^MotionBlur:",
        "^ColorPicker:", "^Scopes:", "PS_Post", "VS_Post", "PS_LUT", "PS_Lens", "VS_Lens", "Flare", "corona", "HeatHaze", "PS_Gaussian", "PS_Glare",
        "PS_Radial", "PS_Motion", "PS_Tone", "PS_Bloom", "Luminance", "PS_Composite", "PS_LateComposite", "BloomFilter", "BrightPass", "Exposure",
        "Ghosts", "Blur", "Sharpen", "onemap", "draw_screen_space", "PS_Directional", "FreezeFrame", "ClassificationTile", "DilateMask", "frostPass",
        "Autofocus",
    ]),
    ("air_brume_ciel_nuages", &[
        "^scattering_transmittance_system:", "^sky_", "^ambient_map:", "ps_moon", "vs_moon", "ps_stars", "vs_stars", "ps_sun", "vs_sun", "ps_sky",
        "vs_sky", "Cloud", "Fog", "^vfx_noiseCompute:", "^vfx_lightningStrike:", "Lightning", "VolumeLight", "VolumeLut", "vfxVolume", "volumeTransform",
    ]),
    ("particules", &["^GpuParticle", "^vfx_vegetation:", "^ptx_", "^weatherParticle:", "^billboard_nobump:", "ptfx", "VS_Weather", "PS_Weather", "PS_Rain", "PS_snow"]),
    ("decalcomanies_et_feu", &["^vfx_proj_decal", "^firevbuffer", "PS_Decal", "VS_Decal", "VfxVBuffer", "PS_Vfx", "VS_screenTransform", "VS_Fire", "Turbulent", "PS_Proj", "VS_Proj"]),
    ("eau", &["^water", "^Water", "^OceanWaveSim:", "^ShallowWaterSim:", "^RiverSimPacket:", "Water", "Ocean", "Underwater", "Shallow", "Foam"]),
    ("vent", &["^WindNew:", "PS_wind"]),
    ("mouille_et_salete", &["^weathering:", "Weathering", "^puddleDetectCS:", "Puddle", "puddle"]),
    ("debris_et_bosses", &["^vfx_triangleClip:", "^vehicle_deform:", "Breakable"]),
    ("sol_et_traces", &["^terrain_", "^trailmapCompute:", "Trail", "Terrain", "^texturecompression:"]),
    ("miroirs", &["Mirror", "MIRROR", "mirror", "^deferred_mirror:"]),
    ("cubes_de_reflet", &["^prefilter_env_map:", "^deferred_cube:", "^gimg_renderer:", "PS_Prefilter", "VS_Prefilter", "_CUBE"]),
    ("textures_de_personnages", &["PS_Bake", "_Bake", "PS_Decoration", "VS_Decoration", "_tattoo_bake"]),
    ("masque_d_objets", &["^EntityMask:", "EntityMask", "PS_Entity", "VS_Entity"]),
    ("profondeur_d_abord", &["LinearDepth", "PS_Linear", "PositionOnly", "PS_Early", "Prepass", "PrePass", "MS_VS_Depth", "MSR_VS_Depth", "MSNC_VS_Depth"]),
    ("objets_transparents", &["_Eight", "PS_Alpha", "VS_Alpha", "TransformUnlit", "PS_Unlit"]),
    ("decor_vehicules_personnages", &[
        "PS_Deferred", "PS_TexturedDeferred", "PS_Textured", "PS_Ped", "PS_Vehicle", "PS_Prop", "PS_Tree", "PS_Octa", "PS_Imposter", "PS_imposter",
        "PS_Cable", "PS_Signs", "PS_Masked", "PS_Two", "VS_Transform", "VS_Ped", "VS_Prop", "VS_Octa", "VS_Imposter", "VS_Cable", "VS_Rope",
        "MST_DS_Transform", "Foliage", "Grass", "^grass_batch", "^deferred_to_gbuffer_fill:", "2GBuf", "GBuffer", "STUDIOSHOT", "^deferred_studio_shot:",
        "VS_Skinned", "PNTri", "ForwardPass", "LookingGlass", "FPWeapon", "CS_BatchReadback",
    ]),
    ("interface_et_carte", &[
        "^im:", "^uiMap:", "Minimap", "MiniMap", "FTex", "FVertex", "VTex", "VVertex", "VBatch", "VInstanced", "VPosition3d", "FSolid", "FText", "FSGrad",
        "FSColor", "Rage", "rage", "PS_Bink", "VS_Bink", "FOW", "GPS", "sga", "VS_Im", "PS_Im", "PS_Quad", "VS_Quad", "FBox",
        "DrawMap", "PS_Map", "Reticule", "Threat", "QrCode", "UIColor", "PS_Draw", "Overlay", "AIF", "PS_Area", "VS_Area", "ContactMarker", "DeadEye",
        "TextPS", "TextVS", "yuv2rgb", "Swatch", "FLive", "FDisplacement", "VSolid", "Glow", "ImGui", "NoStripImmutable", "PS_Zoom", "PS_Circular",
    ]),
    ("copies_du_jeu", &[
        "Blit", "blit", "PS_Copy", "PS_copy", "PS_Resolve", "PS_Clear", "PS_Downsample", "PS_Upsample", "Fullscreen", "fullscreen", "fullScreen", "^RGBA8AsR32UInt:", "^volume_atlas_utils:", "Passthrough",
        "mipMap", "TexCopy", "TiledUpscale", "downsample", "_write", "fstriangle", "PS_Remap",
    ]),
];

/// Le nom que porte un conteneur, sans son empreinte, avec son groupe si [`GROUPES`] le connaît.
pub(super) fn complet(nom: &str) -> Cow<'_, str> {
    static GROUPE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let groupe = GROUPE.get_or_init(|| {
        let ligne = |l: &'static str| {
            let mut mots = l.split_ascii_whitespace();
            let groupe = mots.next().unwrap_or_default();
            mots.map(move |nom| (nom, groupe))
        };
        GROUPES.lines().flat_map(ligne).collect()
    });
    let seul = nu(nom);
    match groupe.get(nom).or_else(|| groupe.get(seul)) {
        Some(groupe) => Cow::Owned(format!("{groupe}:{seul}")),
        None => Cow::Borrowed(seul),
    }
}

/// La fonction d'un travail dont les programmes s'appellent `noms` ([`complet`] ; l'étage qui écrit
/// l'image en dernier) : le dernier étage qu'une règle connaît la dit. `None` : aucun.
pub(super) fn fonction<'a>(noms: impl DoubleEndedIterator<Item = &'a str>) -> Option<usize> {
    noms.rev().find_map(|nom| REGLES.iter().position(|(_, motifs)| motifs.iter().any(|m| va(nom, m))))
}

fn va(nom: &str, motif: &str) -> bool {
    match motif.strip_prefix('^') {
        Some(debut) => nom.starts_with(debut),
        None => nom.contains(motif),
    }
}

/// Un nom du jeu sans son empreinte à la fin (`_445ed429`), pour le journal.
pub(super) fn nu(nom: &str) -> &str {
    match nom.rsplit_once('_') {
        Some((tete, fin)) if fin.len() == 8 && fin.bytes().all(|b| b.is_ascii_hexdigit()) => tete,
        _ => nom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `noms` : tels que les conteneurs du jeu les portent.
    fn dite(noms: &[&str]) -> &'static str {
        let noms: Vec<Cow<str>> = noms.iter().map(|n| complet(n)).collect();
        fonction(noms.iter().map(|n| &**n)).map_or("aucune", |k| REGLES[k].0)
    }

    /// Un nom vrai de chaque sorte, tel que son conteneur le porte : jamais de groupe.
    #[test]
    fn la_fonction_se_lit_dans_le_nom_du_jeu() {
        for (noms, attendue) in [
            (&["CS_BatchCullMeshlets_445ed429"][..], "tri_des_triangles"),
            (&["CS_RaytracingResolve_ae7b7f3c"], "matieres_vues_par_un_rayon"),
            (&["CS_InterpolateStrands_94d04887"], "cheveux"),
            (&["CS_SolvePerVertConstraint_0123abcd"], "cheveux"),
            (&["CS_ZeroOperation_63bfc116"], "reseau_de_neurones"),
            (&["CS_LODLightShadowUpsample_0123abcd"], "ombres_du_soleil_par_rayons"),
            (&["CS_DepthProcessingHBO_0123abcd"], "occlusion_d_ecran_et_amas_de_lampes"),
            (&["CS_Disocclusion_6789256b"], "stabilisation_TAA"),
            (&["CS_ProjDecalResolve_Scalarized_0123abcd"], "decalcomanies_et_feu"),
            (&["CS_DefragHeap_ComputeRelocations_9e6def81"], "debris_et_bosses"),
            // Un dessin : ce que dit le dernier étage passe avant ce que dit le premier.
            (&["MS_VS_TransformD_0123abcd", "PS_DeferredTextured_0123abcd"], "decor_vehicules_personnages"),
            (&["MSNC_VS_CascadeShadows_drawskinnedTexture_0123abcd", "PS_CascadeShadows_texture_0123abcd"], "ombres_du_soleil_dessins"),
            (&["MS_VS_CascadeShadows_draw_0123abcd"], "ombres_du_soleil_dessins"),
            (&["VS_HairStrandGeometry_0123abcd", "PS_SmhCascadeShadow_0123abcd"], "cheveux"),
            (&["VS_TiledLighting_0123abcd", "TL_PS_NoDir_PBR_MATERIAL_HAIR_0123abcd"], "lumieres_par_carreaux"),
            (&["VS_TiledLighting_0123abcd", "PS_SSSResolve_0123abcd"], "peau"),
            (&["MS_VS_Transform_0123abcd", "PS_PuddleDetect_0123abcd"], "mouille_et_salete"),
            (&["MSNC_VS_TransformUnlit_0123abcd", "PS_MinimapDraw_0123abcd"], "interface_et_carte"),
            (&["VS_Blit_0123abcd", "PS_DownsampleMinDepth_0123abcd"], "profondeur_pyramide"),
            // Le dernier étage ne dit rien : celui d'avant.
            (&["MS_VS_TransformTerrainNormalTint_0123abcd", "PS_Jamais_Vu_0123abcd"], "sol_et_traces"),
            (&["CS_Jamais_Vu"], "aucune"),
            (&[], "aucune"),
        ] {
            assert_eq!(dite(noms), attendue, "{noms:?}");
        }
    }

    /// Le groupe est rendu au nom du conteneur ; un nom inconnu reste ce qu'il est, sans son empreinte.
    #[test]
    fn le_nom_retrouve_son_groupe() {
        assert_eq!(complet("CS_BatchCullMeshlets_445ed429"), "meshlet_culling:CS_BatchCullMeshlets");
        assert_eq!(complet("CS_BatchCullMeshlets"), "meshlet_culling:CS_BatchCullMeshlets");
        assert_eq!(complet("CS_RaytracingResolve_ae7b7f3c"), "CS_RaytracingResolve");
        assert_eq!(complet("PS_DeferredTextured_0123abcd"), "PS_DeferredTextured");
    }

    /// Le fichier des groupes : aucun nom deux fois, aucun signe que le journal emploie, et chaque règle qui cherche un groupe
    /// (`^groupe:`) en trouve un.
    #[test]
    fn les_groupes_se_lisent_et_les_regles_les_trouvent() {
        let mut noms: Vec<&str> = GROUPES.lines().flat_map(|l| l.split_ascii_whitespace().skip(1)).collect();
        let combien = noms.len();
        noms.sort_unstable();
        noms.dedup();
        assert_eq!((noms.len(), GROUPES.lines().count()), (combien, 121));
        assert!(GROUPES.bytes().all(|b| b.is_ascii_alphanumeric() || b"_ \n".contains(&b)));
        let groupes: Vec<&str> = GROUPES.lines().filter_map(|l| l.split_ascii_whitespace().next()).collect();
        for motif in REGLES.iter().flat_map(|(_, motifs)| motifs.iter()) {
            if let Some(groupe) = motif.strip_prefix('^').and_then(|m| m.strip_suffix(':')) {
                assert!(groupes.contains(&groupe), "{motif}");
            }
        }
    }

    /// Chaque fonction a un nom à elle, sans espace ni signe que le journal emploie, et des motifs.
    #[test]
    fn les_fonctions_se_lisent_au_journal() {
        for (k, (nom, motifs)) in REGLES.iter().enumerate() {
            assert!(!nom.is_empty() && nom.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'), "{nom}");
            assert_eq!(REGLES.iter().position(|(autre, _)| autre == nom), Some(k), "{nom} deux fois");
            assert!(!motifs.is_empty() && motifs.iter().all(|m| m.trim_start_matches('^').len() >= 2), "{nom}");
        }
    }

    #[test]
    fn le_nom_perd_son_empreinte() {
        assert_eq!(nu("meshlet_culling:CS_BatchCullMeshlets_0123abcd"), "meshlet_culling:CS_BatchCullMeshlets");
        assert_eq!(nu("PS_BakeDecorations_0011_b1e4d949"), "PS_BakeDecorations_0011");
        assert_eq!(nu("CS_DOF2TileClassificationDownsample8x8"), "CS_DOF2TileClassificationDownsample8x8");
        assert_eq!(nu("sansrien"), "sansrien");
    }
}
