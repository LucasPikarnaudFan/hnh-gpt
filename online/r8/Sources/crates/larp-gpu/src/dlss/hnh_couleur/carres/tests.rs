use super::*;

/// Des comptes : `images` regardées, et les coins de la grille puis de ses témoins, en tout.
fn comptes(images: u32, coins: [u32; 4]) -> [u32; MOTS] {
    let mut mots = [0; MOTS];
    mots[IMAGES] = images;
    mots[COINS..COINS + 4].copy_from_slice(&coins);
    mots[EXEMPLES..EXEMPLES + 3].copy_from_slice(&[640 | 320 << 16, 0.5f32.to_bits(), 1]);
    mots
}

#[test]
fn le_decor_donne_autant_de_coins_partout() {
    let carres = |images, coins| Coins::depuis(&comptes(images, coins), &[0; MOTS]).carres();
    assert!(!carres(30, [300, 290, 330, 240]));
    // Un joueur immobile : les mêmes coins à chaque image, et la grille en a par hasard deux fois plus.
    assert!(!carres(30, [600, 300, 300, 300]));
    // La capture du 28 décembre ; puis un décor uni, où presque rien ne tombe sur la grille par hasard.
    assert!(carres(1, [61, 29, 29, 35]));
    assert!(carres(30, [300, 6, 0, 3]));
    assert!(!carres(30, [90, 0, 0, 0]));
    assert!(!carres(0, [0; 4]));
}

#[test]
fn la_ligne_dit_oui_ou_non_et_quand() {
    let mut suivi = Suivi(None);
    let calme = comptes(60, [60, 30, 90, 60]);
    assert_eq!(suivi.ligne(&calme, 0.0), None);
    assert_eq!(suivi.ligne(&calme, 59.0), None);
    assert_eq!(
        suivi.ligne(&calme, 60.0).unwrap(),
        "carrés de lumière (HNH, couleur) : non ; coins nets par image sur la grille des carreaux de 8 points : 1.0, contre 1.0 à côté \
         d'elle (0.5, 1.5, 1.0), sur 60 images"
    );
    // Dix images de plus, avec des carrés : dit dix secondes après, et compté depuis la ligne d'avant seulement.
    let mut avec = comptes(70, [260, 30, 90, 90]);
    assert_eq!(suivi.ligne(&avec, 69.0), None);
    let dite = suivi.ligne(&avec, 70.0).unwrap();
    assert!(dite.contains(": OUI ; coins nets par image sur la grille des carreaux de 8 points : 20.0, contre 1.0 à côté"), "{dite}");
    assert!(dite.ends_with("sur 10 images ; exemples, place dans le rendu et clarté contre les voisins : (640, 320) 1.41 fois"), "{dite}");
    // Rien de neuf : rien à dire.
    assert_eq!(suivi.ligne(&avec, 500.0), None);
    avec[IMAGES] += 1;
    assert!(suivi.ligne(&avec, 501.0).unwrap().contains(": non ;"));
}
