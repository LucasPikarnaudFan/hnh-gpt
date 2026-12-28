//! HNH, 28 déc. 2026 : ce que la carte lit à vide parce que la couche n'a rien à lui donner. Une texture que le jeu désigne et
//! que la couche n'a pas : l'objet montre du gris. Un tampon dont la vue ne peut pas se faire : l'objet est déformé ou absent.
//!
//! Compté toujours, par cause : c'est rare, et le joueur voit parfois des « bugs de textures » dont rien ne disait s'ils
//! viennent d'ici. Les premières de chaque cause sont écrites en détail. Avec elles, les objets qui montrent encore l'ancienne
//! texture d'un autre après une seconde (`crate::texevents::hold`).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::descriptor::View;
use crate::texevents::Miss;

/// Les causes : les textures d'abord, puis les tampons (`crate::descriptor::host::buffer_null`, dans son ordre).
const CAUSES: [&str; 13] = [
    "texture inconnue à son adresse",
    "texture d'une autre description",
    "texture sans mémoire",
    "texture à venir",
    "texture refusée ou sans copie",
    "tampon sans copie ou sans adresse",
    "tampon hors de sa grille",
    "tampon hors de sa grille, au début du tas",
    "tampon d'un format sans type",
    "tampon sans élément",
    "tampon au-delà de sa copie",
    "tampon refusé par la carte",
    "tampon non inscriptible",
];
const TAMPONS: usize = 5;
/// De chaque cause, les premières écrites en détail.
const DETAILS: u64 = 8;

/// Depuis la dernière ligne du journal ; et depuis le début.
static VUES: [AtomicU64; CAUSES.len()] = [const { AtomicU64::new(0) }; CAUSES.len()];
static TOUTES: [AtomicU64; CAUSES.len()] = [const { AtomicU64::new(0) }; CAUSES.len()];

/// Vrai pour les premières de cette cause.
fn compter(cause: usize) -> bool {
    VUES[cause].fetch_add(1, Relaxed);
    TOUTES[cause].fetch_add(1, Relaxed) < DETAILS
}

/// Un dessin va lire `view`, une texture que la couche n'a pas ; `manque`, ce qu'en dit le registre (rien : la carte l'a
/// refusée, ou l'objet du jeu n'a pas de copie).
#[cold]
pub(crate) fn texture(view: &View, manque: Option<Miss>) {
    let cause = match manque {
        Some(Miss::NoEntry) => 0,
        Some(Miss::Other) => 1,
        Some(Miss::NoMemory) => 2,
        Some(Miss::Creation) => 3,
        None => 4,
    };
    if compter(cause) {
        tracing::info!("lu à vide (HNH, vides) : {} : {}", CAUSES[cause], forme(view));
    }
}

/// Une vue de tampon laissée vide ; `pourquoi`, de `buffer_null`.
#[cold]
pub(crate) fn tampon(pourquoi: u8) {
    use crate::descriptor::host::buffer_null as w;
    compter(match pourquoi {
        w::NO_COPY => TAMPONS,
        w::OFF_ELEMENT => TAMPONS + 1,
        w::OFF_ELEMENT_NO_ALIAS => TAMPONS + 2,
        w::TYPELESS => TAMPONS + 3,
        w::NO_ELEMENTS => TAMPONS + 4,
        w::PAST_END => TAMPONS + 5,
        w::RAW_REFUSED | w::REFUSED => TAMPONS + 6,
        _ => TAMPONS + 7,
    });
}

/// La texture d'une vue, en deux mots : sa taille, ses niveaux, son format.
fn forme(view: &View) -> String {
    let View::Placed(ecrite, r, desc) = view else { return "un objet du jeu".into() };
    format!(
        "{}x{}x{}, {} niveaux, format {}, vue au format {} à partir du niveau {}{}",
        r[4],
        r[6],
        r[7] & 0xFFFF,
        r[7] >> 16,
        r[8],
        desc[0],
        desc[4],
        if *ecrite { ", à écrire" } else { "" },
    )
}

/// La ligne du journal, depuis la dernière.
pub(crate) fn ligne() {
    if let Some(texte) = texte(&VUES.each_ref().map(|c| c.swap(0, Relaxed))) {
        tracing::info!("{texte}");
    }
    let (combien, images) = crate::texevents::held_long(60);
    if combien != 0 {
        tracing::info!("anciennes textures encore montrées (HNH, vides) : {combien} depuis plus de 60 images, jusqu'à {images}");
    }
}

fn texte(vues: &[u64; CAUSES.len()]) -> Option<String> {
    let dites: Vec<String> = CAUSES.iter().zip(vues).filter(|(_, n)| **n != 0).map(|(c, n)| format!("{c} {n}")).collect();
    (!dites.is_empty()).then(|| format!("lus à vide depuis la dernière ligne (HNH, vides) : {}", dites.join(" ; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_ligne_ne_dit_que_ce_qui_manque() {
        let mut vues = [0; CAUSES.len()];
        assert_eq!(texte(&vues), None);
        (vues[0], vues[TAMPONS + 1]) = (3, 12);
        assert_eq!(
            texte(&vues).as_deref(),
            Some("lus à vide depuis la dernière ligne (HNH, vides) : texture inconnue à son adresse 3 ; tampon hors de sa grille 12")
        );
    }

    /// Une texture se lit dans sa description, telle que le jeu l'a faite (`D3D12_RESOURCE_DESC`).
    #[test]
    fn la_forme_est_celle_de_la_description() {
        let mut r = [0; 14];
        (r[0], r[4], r[6], r[7], r[8]) = (3, 1024, 512, 1 | 11 << 16, 98);
        let mut desc = [0; 16];
        (desc[0], desc[4]) = (99, 2);
        assert_eq!(forme(&View::Placed(false, r, desc)), "1024x512x1, 11 niveaux, format 98, vue au format 99 à partir du niveau 2");
        assert_eq!(forme(&View::Placed(true, r, desc)).split(", ").last(), Some("à écrire"));
    }

    #[test]
    fn chaque_cause_de_tampon_a_sa_case() {
        use crate::descriptor::host::buffer_null as w;
        for (pourquoi, case) in [(w::NO_COPY, 0), (w::OFF_ELEMENT, 1), (w::OFF_ELEMENT_NO_ALIAS, 2), (w::PAST_END, 5), (w::NOT_WRITABLE, 7)] {
            let avant = TOUTES[TAMPONS + case].load(Relaxed);
            tampon(pourquoi);
            assert!(TOUTES[TAMPONS + case].load(Relaxed) > avant);
        }
    }
}
