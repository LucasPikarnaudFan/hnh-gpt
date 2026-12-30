//! HNH : la fabrication des versions des ombres de lampes (`LARP_HNH_OMBRES_LAMPES`), sur les vraies sources, sans les
//! compiler.

#[path = "../build_support/hnh_attentes.rs"]
mod hnh_attentes;

use std::path::Path;

#[test]
fn les_versions_se_fabriquent_a_partir_des_sources() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    let dir = std::env::temp_dir().join(format!("hnh-fabrique-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let refaites = hnh_attentes::a_refaire(&sources, &dir.join("travail"), &dir.join("sortie"), None).unwrap();
    let compte = |dossier: &str, mot: &str| -> usize {
        refaites
            .iter()
            .filter(|(source, _)| source.parent().unwrap().ends_with(dossier))
            .map(|(source, _)| std::fs::read_to_string(source).unwrap().matches(mot).count())
            .sum()
    };
    assert_eq!(hnh_attentes::DOSSIERS, ["hnh-attentes", "hnh-droites"]);
    assert_eq!(refaites.len(), 11);
    // Les deux lissages : la moyenne des neuf visibilités, et la valeur bornée, une fois chacun.
    for (mot, combien) in [("// HNH, moyenne", 2), (", 63u) << 2u)", 2)] {
        assert_eq!((compte("hnh-attentes", mot), compte("hnh-droites", mot)), (0, combien), "{mot}");
    }
    // Dossier, programmes, attentes, points rangés, points relus. Les règles du rangement sont en tête de chaque programme
    // droit : une mention de plus par programme et par règle.
    for (dossier, programmes, attentes, ranges, relus) in [("hnh-attentes", 4, 16, 0, 0), ("hnh-droites", 7, 16, 17, 35)] {
        let regles = if ranges > 0 { programmes } else { 0 };
        assert_eq!(hnh_attentes::faites(&dir, dossier).len(), programmes, "{dossier}");
        assert_eq!(compte(dossier, "AllMemoryBarrierWithGroupSync(); // HNH"), attentes, "{dossier}");
        // Le vote entre les 32 voies : deux programmes, deux fois chacun, posé une fois et relu une fois.
        assert_eq!(compte(dossier, "bool hnh_tous_"), 4, "{dossier}");
        assert_eq!(compte(dossier, "&& hnh_tous_"), 4, "{dossier}");
        assert_eq!(compte(dossier, "&& (((countbits(WaveActiveBallot("), 0, "{dossier}");
        assert_eq!(compte(dossier, "hnh_range("), ranges + regles, "{dossier}");
        assert_eq!(compte(dossier, "hnh_ages("), ranges + relus + regles, "{dossier}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
