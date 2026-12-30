//! HNH : des carrés de lumière dans l'image, ou non (`LARP_HNH_CARRES=1`, coupé par défaut ; il faut aussi le garde-fou,
//! `LARP_HNH_COULEUR_SAINE=1`).
//!
//! L'éclairage du jeu travaille par carreaux de 8 points, ou de 16 sur 8 : un calcul qui se trompe laisse des carrés, ou un bord
//! d'ombre en escalier, et leurs coins tombent tous sur la grille des carreaux. Ici, une image sur 64, la carte compte dans la
//! couleur donnée au DLSS les coins nets (un quart plus clair ou plus sombre que les trois autres) posés sur cette grille ; puis
//! les mêmes à un demi-carreau d'elle, en trois places. Le décor ne connaît pas la grille : il en donne autant partout. Bien plus
//! sur la grille qu'à côté : des carrés, et la ligne du journal en donne avec leur place et leur force. Essayé sur la capture du
//! joueur du 28 décembre (`atelier\image5\coins_capture.rs`) : 61 sur la grille, 31 à côté.
//!
//! Ce que cela coûte : un calcul de deux lectures par point, une image sur 64. Rien n'est écrit dans une image du jeu.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use super::MOTS;

/// Les comptes, dans le tampon du garde-fou : au mot 14 les images regardées ; au mot 144 les coins sur la grille, puis dans ses
/// trois témoins ; au mot 160 huit exemples de la grille (place, force en puissances de deux, 1, 0).
const IMAGES: usize = 14;
const COINS: usize = 144;
const EXEMPLES: usize = 160;
/// Une image sur tant.
const CADENCE: u64 = 64;
/// Entre deux lignes du journal, en secondes : quand il y a des carrés, sinon.
const LIGNE_CARREE: f64 = 10.0;
const LIGNE: f64 = 60.0;

/// Un groupe par carreau ; quatre fils : le coin de la grille, puis ses trois témoins.
pub(super) const SOURCE: &str = r#"
cbuffer Taille : register(b0) { uint largeur; uint hauteur; };
Texture2D<float4> couleur : register(t0);
RWByteAddressBuffer comptes : register(u1);

[numthreads(4, 1, 1)]
void main(uint3 carreau : SV_GroupID, uint fil : SV_GroupIndex) {
    uint n;
    if (all(carreau.xy == 0) && fil == 0) comptes.InterlockedAdd(56, 1, n);
    int2 coin = int2(carreau.xy) * 8 + int2(fil & 1, fil >> 1) * 4;
    if (any(coin < 3) || any(coin + 3 > int2(largeur, hauteur))) return;
    // Les quatre quarts autour du coin, trois points sur trois : la clarte moyenne, et la plus grande etendue dans un quart.
    float m[4];
    float etendue = 0.0;
    int q;
    for (q = 0; q < 4; q++) {
        int2 debut = coin + int2((q & 1) != 0 ? 0 : -3, (q & 2) != 0 ? 0 : -3);
        float bas = 99.0, haut = -99.0, somme = 0.0;
        for (int k = 0; k < 9; k++) {
            float c = dot(couleur.Load(int3(debut + int2(k % 3, k / 3), 0)).rgb, float3(0.2126, 0.7152, 0.0722));
            c = log2(clamp(c, 0.0009765625, 65504.0));
            somme += c;
            bas = min(bas, c);
            haut = max(haut, c);
        }
        m[q] = somme / 9.0;
        etendue = max(etendue, haut - bas);
    }
    for (q = 0; q < 4; q++) {
        float3 autres = float3(m[(q + 1) & 3], m[(q + 2) & 3], m[(q + 3) & 3]);
        float marche = m[q] - dot(autres, 1.0 / 3.0);
        float entre = max(autres.x, max(autres.y, autres.z)) - min(autres.x, min(autres.y, autres.z));
        // D'un quart au moins, et plus forte que tout ce qui bouge autour.
        if (abs(marche) > 0.3 && entre < 0.4 * abs(marche) && etendue < 0.7 * abs(marche)) {
            comptes.InterlockedAdd(576 + 4 * fil, 1, n);
            if (fil == 0) comptes.Store4(640 + 16 * (n & 7), uint4(coin.x | coin.y << 16, asuint(marche), 1, 0));
            return;
        }
    }
}
"#;

pub(super) fn voulu() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_CARRES").is_ok_and(|v| v.trim() == "1"))
}

/// Cette image est-elle regardée ?
pub(super) fn son_tour(passage: u64) -> bool {
    passage.is_multiple_of(CADENCE)
}

/// Les coins nets, par image : sur la grille, et dans ses trois témoins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Coins {
    pub(super) images: u32,
    pub(super) grille: f64,
    pub(super) temoins: [f64; 3],
}

impl Coins {
    pub(super) fn depuis(mots: &[u32; MOTS], avant: &[u32; MOTS]) -> Self {
        let neufs = |k: usize| mots[k].wrapping_sub(avant[k]);
        let images = neufs(IMAGES);
        let par_image = |k: usize| f64::from(neufs(COINS + k)) / f64::from(images.max(1));
        Self { images, grille: par_image(0), temoins: [1, 2, 3].map(par_image) }
    }

    fn a_cote(&self) -> f64 {
        self.temoins.iter().sum::<f64>() / 3.0
    }

    /// Des carrés : la grille dépasse ses témoins de plus de trois écarts types, en comptant toutes les images pour une seule (le
    /// joueur est peut-être immobile) et les coins du décor par paires.
    pub(super) fn carres(&self) -> bool {
        let a_cote = self.a_cote();
        self.images != 0 && self.grille > a_cote + 3.0 * (2.7 * a_cote + 2.0).sqrt()
    }
}

/// Ce que le journal a déjà dit : les comptes de la dernière ligne, et quand.
struct Suivi(Option<(Box<[u32; MOTS]>, f64)>);

impl Suivi {
    /// La ligne à écrire à `t` secondes du début, s'il en est temps.
    fn ligne(&mut self, mots: &[u32; MOTS], t: f64) -> Option<String> {
        // Les comptes partent de zéro avec la partie.
        let (avant, dite) = self.0.get_or_insert_with(|| (Box::new([0; MOTS]), t));
        if t - *dite < LIGNE_CARREE {
            return None;
        }
        let coins = Coins::depuis(mots, avant);
        let carres = coins.carres();
        if coins.images == 0 || (!carres && t - *dite < LIGNE) {
            return None;
        }
        let exemples = || -> String {
            let dits: Vec<String> = mots[EXEMPLES..][..32]
                .chunks_exact(4)
                .filter(|e| e[2] != 0)
                .map(|e| format!("({}, {}) {:.2} fois", e[0] & 0xffff, e[0] >> 16, f32::from_bits(e[1]).exp2()))
                .collect();
            format!(" ; exemples, place dans le rendu et clarté contre les voisins : {}", dits.join(", "))
        };
        let [a, b, c] = coins.temoins;
        let ligne = format!(
            "carrés de lumière (HNH, couleur) : {} ; coins nets par image sur la grille des carreaux de 8 points : {:.1}, contre {:.1} à \
             côté d'elle ({a:.1}, {b:.1}, {c:.1}), sur {} images{}",
            if carres { "OUI" } else { "non" },
            coins.grille,
            coins.a_cote(),
            coins.images,
            if carres { exemples() } else { String::new() },
        );
        **avant = *mots;
        *dite = t;
        Some(ligne)
    }
}

/// Les comptes viennent d'être relus.
pub(super) fn lus(mots: &[u32; MOTS]) {
    static DEBUT: OnceLock<Instant> = OnceLock::new();
    static SUIVI: Mutex<Suivi> = Mutex::new(Suivi(None));
    let t = DEBUT.get_or_init(Instant::now).elapsed().as_secs_f64();
    let ligne = SUIVI.lock().unwrap_or_else(|e| e.into_inner()).ligne(mots, t);
    if let Some(ligne) = ligne {
        tracing::info!("{ligne}");
    }
}

#[cfg(test)]
mod tests;
