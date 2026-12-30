//! La place de chaque fenêtre, celle du menu de mods (F4) et celle des réglages (F10), gardée d'une partie à l'autre dans un
//! petit fichier à côté des réglages du jeu. L'effacer les remet au milieu de l'écran.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Où est le milieu de la fenêtre sur l'écran, de 0 à 1 ; `None` : au milieu de l'écran. Une part et pas des pixels : la
/// place reste la même quand l'image change de taille.
pub(super) type Place = Option<(f32, f32)>;

const NOM: &str = "hnh-fenetres.ini";
const CLES: [&str; 2] = ["f4", "f10"];

static FICHIER: OnceLock<PathBuf> = OnceLock::new();

/// Les places gardées dans ce dossier ; `None` si on les a déjà lues.
pub(super) fn ouvrir(dossier: &Path) -> Option<[Place; 2]> {
    let fichier = dossier.join(NOM);
    FICHIER.set(fichier.clone()).ok()?;
    Some(std::fs::read_to_string(&fichier).map_or([None; 2], |t| lire(&t)))
}

pub(super) fn garder(places: [Place; 2]) {
    let Some(fichier) = FICHIER.get() else { return };
    if let Err(erreur) = std::fs::write(fichier, ecrire(places)) {
        tracing::warn!(%erreur, "fenêtre du menu : sa place n'a pas pu être gardée, elle vaut pour cette partie seulement");
    }
}

/// Ce que dit le fichier ; une ligne qui n'est pas une place vaut « au milieu ».
pub(super) fn lire(texte: &str) -> [Place; 2] {
    CLES.map(|cle| {
        let (_, place) = texte.lines().filter_map(|l| l.split_once('=')).rfind(|(k, _)| k.trim().eq_ignore_ascii_case(cle))?;
        let (x, y) = place.split_once(',')?;
        let part = |v: &str| v.trim().parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v));
        Some((part(x)?, part(y)?))
    })
}

pub(super) fn ecrire(places: [Place; 2]) -> String {
    let mut t = String::from(
        "; Où sont les fenêtres des menus F4 et F10 : leur milieu sur l'écran, de 0 à 1, en largeur puis en hauteur.\r\n\
         ; Sans ligne, la fenêtre est au milieu. Deux clics sur sa barre l'y remettent aussi.\r\n",
    );
    for (cle, place) in CLES.into_iter().zip(places) {
        if let Some((x, y)) = place {
            t += &format!("{cle} = {x:.4}, {y:.4}\r\n");
        }
    }
    t
}
