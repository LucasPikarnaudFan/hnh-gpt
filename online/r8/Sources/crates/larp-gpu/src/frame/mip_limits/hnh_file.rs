//! La file de textures suit la cadence, sous une garde a elle (HNH),
//! `LARP_HNH_FILE_TEXTURES=1` ; coupe par defaut.
//!
//! Le jeu prend un nombre de textures par image (128 neuves, 512 en tout), fait
//! pour 60 images par seconde : a 37, sa file se vide 1,6 fois moins vite. Le
//! multiplicateur de ce module parent rend ce qui manque. Sa garde d'origine
//! l'arretait des que le PC avait moins de 2 Gio libres, jusqu'au retour a 3 :
//! 26 % de la partie du 30 dec. (MESURE), 70 % et plus de celles du 29.
//!
//! Ce que le multiplicateur ajoute vraiment, c'est de la lecture en vol : des
//! tampons qui attendent le disque, puis la carte. C'est donc cela qui est
//! borne ici, d'une demande a l'autre :
//! - au-dela de [`EN_VOL`] octets de tampons vivants, le compte du jeu. Une image
//!   ne prend jamais plus de 64 Mio (limite du jeu, jamais multipliee) : le
//!   reglage ne peut pas ajouter plus de 320 Mio ;
//! - sous [`PLANCHER`] octets libres sur le PC, le compte du jeu, jusqu'a
//!   [`REPRISE`]. C'est le seuil critique que les fabriques de programmes ont
//!   deja (`crate::pipeline::make`) ;
//! - la pression de la carte l'arrete comme avant.
//!
//! Et le multiplicateur s'arrete a 2 (4 sans ce reglage) : une operation de
//! texture coute 10,7 us au fil d'envoi (MESURE sur 621 images longues, partie
//! du 30 dec.). Une file pleine quatre fois plus grande allongerait de 16 ms une
//! image deja longue, et la suivante en prendrait encore plus.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const EN_VOL: u64 = 256 << 20;
const PLANCHER: u64 = 1 << 30;
const REPRISE: u64 = PLANCHER + (256 << 20);
/// Le multiplicateur le plus grand, en quarts.
const PLUS: u32 = 2 * super::NATIVE;
/// Une ligne du journal par minute.
const LIGNE_S: u64 = 60;

/// La memoire du PC est sous le plancher (ou n'est pas remontee a la reprise).
static BASSE: AtomicBool = AtomicBool::new(false);

pub(super) fn demandee() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_FILE_TEXTURES").as_deref().map(str::trim) == Ok("1"))
}

/// `reste` : la memoire libre du PC ; `None` tant qu'elle n'a pas ete relevee,
/// et la garde d'origine repond alors.
fn basse(avant: bool, reste: Option<u64>, d_origine: bool) -> bool {
    reste.map_or(d_origine, |n| n < if avant { REPRISE } else { PLANCHER })
}

/// Le multiplicateur que ce reglage permet ; tel quel sans lui.
pub(super) fn borner(quarts: u32) -> u32 {
    if demandee() { quarts.min(PLUS) } else { quarts }
}

/// Une fois par image, avant le multiplicateur.
pub(super) fn image() {
    if demandee() {
        let b = basse(BASSE.load(Relaxed), crate::heaps::ram_left(), crate::heaps::low_ram());
        BASSE.store(b, Relaxed);
    }
}

/// Demandee a chaque texture : deux lectures.
pub(super) fn fermee() -> bool {
    BASSE.load(Relaxed) || crate::mips::lectures_vivantes() >= EN_VOL
}

/// Ce que la garde a fait depuis la derniere ligne.
#[derive(Default)]
struct Bilan {
    debut: Option<Instant>,
    images: u32,
    agrandies: u32,
    quarts: u64,
    basses: u32,
    en_vol: u32,
    pire: u64,
}

impl Bilan {
    fn image(&mut self, quarts: u32, basse: bool, en_vol: u64) {
        self.images += 1;
        self.agrandies += u32::from(quarts > super::NATIVE);
        self.quarts += u64::from(quarts);
        self.basses += u32::from(basse);
        self.en_vol += u32::from(en_vol >= EN_VOL);
        self.pire = self.pire.max(en_vol);
    }

    fn texte(&self) -> String {
        let n = self.images.max(1);
        let pour = |x: u32| 100.0 * f64::from(x) / f64::from(n);
        format!(
            "file de textures (HNH) : agrandie {:.0} % des images, x{:.2} en moyenne ; arretee {:.1} % par la memoire du PC, \
             {:.1} % par les lectures en vol ({} Mio au plus)",
            pour(self.agrandies),
            self.quarts as f64 / f64::from(n) / f64::from(super::NATIVE),
            pour(self.basses),
            pour(self.en_vol),
            self.pire >> 20
        )
    }
}

/// Une fois par image, le multiplicateur choisi.
pub(super) fn compter(quarts: u32) {
    static BILAN: Mutex<Bilan> =
        Mutex::new(Bilan { debut: None, images: 0, agrandies: 0, quarts: 0, basses: 0, en_vol: 0, pire: 0 });
    if !demandee() {
        return;
    }
    let mut b = BILAN.lock().unwrap_or_else(|e| e.into_inner());
    b.image(quarts, BASSE.load(Relaxed), crate::mips::lectures_vivantes());
    if b.debut.get_or_insert_with(Instant::now).elapsed().as_secs() >= LIGNE_S {
        let texte = std::mem::take(&mut *b).texte();
        drop(b);
        tracing::info!("{texte}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GO: u64 = 1 << 30;

    #[test]
    fn la_garde_ne_ferme_qu_au_plancher_et_rouvre_plus_haut() {
        // Sa partie : 1 093 Mio au plus bas, jamais fermee ; la garde d'origine l'etait.
        assert!(!basse(false, Some(1093 << 20), true));
        assert!(!basse(false, Some(2 * GO), false));
        assert!(basse(false, Some(GO - 1), true));
        assert!(basse(true, Some(GO + (200 << 20)), true));
        assert!(!basse(true, Some(REPRISE), true));
        // Pas encore de releve : la garde d'origine.
        assert!(basse(false, None, true));
        assert!(!basse(true, None, false));
    }

    #[test]
    fn ce_que_le_reglage_ajoute_laisse_de_la_place() {
        // Une image prend 1 024 pages de 64 Kio au plus, multiplicateur ou pas.
        let ajout = EN_VOL + 1024 * (64 << 10);
        assert_eq!(ajout, 320 << 20);
        assert!(PLANCHER - ajout > 700 << 20);
        const { assert!(REPRISE > PLANCHER) };
    }

    /// A 37 images par seconde il rend ce qui manque ; une image de 100 ms n'en
    /// prend pas plus de deux fois. Sans le reglage, rien n'est touche.
    #[test]
    fn le_multiplicateur_s_arrete_a_deux() {
        const { assert!(PLUS == 8 && PLUS as f32 / 4.0 > 60.0 / 37.0) };
        if !demandee() {
            assert_eq!([4, 7, 8, 16].map(borner), [4, 7, 8, 16]);
            assert!(!super::super::wanted() || std::env::var_os("LARP_ADAPTIVE_MIP_LIMITS").is_some());
        }
    }

    #[test]
    fn la_ligne_dit_ce_qui_a_arrete() {
        let mut b = Bilan::default();
        for i in 0..10u32 {
            b.image(if i < 5 { 6 } else { 4 }, i == 9, if i == 0 { EN_VOL } else { 0 });
        }
        let t = b.texte();
        assert!(t.contains("agrandie 50 % des images, x1.25 en moyenne"), "{t}");
        assert!(t.contains("arretee 10.0 % par la memoire du PC, 10.0 % par les lectures en vol (256 Mio au plus)"), "{t}");
        assert!(Bilan::default().texte().contains("agrandie 0 %"));
    }
}
