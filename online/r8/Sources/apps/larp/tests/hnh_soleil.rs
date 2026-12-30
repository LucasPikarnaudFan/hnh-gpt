//! HNH : la mise à part des deux programmes des ombres du soleil (`build_support/hnh_soleil.rs`).

#[path = "../build_support/hnh_soleil.rs"]
mod hnh_soleil;

use std::fs;

#[test]
fn les_deux_sont_recopies_une_fois() {
    let sortie = std::env::temp_dir().join(format!("hnh-soleil-construction-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sortie);
    fs::create_dir_all(&sortie).unwrap();
    let noms = ["67353810417f6c19.compute.dxil", "4e9b58cc637d9272.compute.dxil"];
    fs::write(sortie.join(noms[0]), b"un").unwrap();
    assert!(hnh_soleil::ranger(&sortie).unwrap_err().contains(noms[1]), "il en manque un");
    fs::write(sortie.join(noms[1]), b"deux").unwrap();
    let copies = hnh_soleil::ranger(&sortie).unwrap();
    assert_eq!(copies, noms.map(|n| sortie.join(hnh_soleil::DOSSIER).join(n)));
    assert_eq!(copies.iter().map(|c| fs::read(c).unwrap()).collect::<Vec<_>>(), [b"un".to_vec(), b"deux".to_vec()]);
    // Rien à récrire : une copie en lecture seule passe ; un programme refait la remplace.
    let fige = |oui: bool| {
        for c in &copies {
            let mut p = fs::metadata(c).unwrap().permissions();
            p.set_readonly(oui);
            fs::set_permissions(c, p).unwrap();
        }
    };
    fige(true);
    assert!(hnh_soleil::ranger(&sortie).is_ok());
    fs::write(sortie.join(noms[0]), b"refait").unwrap();
    assert!(hnh_soleil::ranger(&sortie).is_err());
    fige(false);
    hnh_soleil::ranger(&sortie).unwrap();
    assert_eq!(fs::read(&copies[0]).unwrap(), b"refait");
    fs::remove_dir_all(&sortie).unwrap();
}
