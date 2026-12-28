//! HNH, 26 déc. 2026 : dans quel ordre la carte fait une image mesurée (`LARP_CARD_TIMES`). Les rapports par
//! programme et par étape disent combien, pas quand. Or donner un travail à la file de calcul pendant que l'autre
//! dessine ne rapporte que s'il reste de quoi dessiner entre le moment où ce travail peut partir et celui où
//! quelqu'un le lit : les structures du lancer de rayons, par exemple.
//!
//! Une ligne du journal par image : les morceaux dans l'ordre où la carte les a faits, réunis tant que l'étape et le
//! genre de travail ne changent pas.

use std::collections::HashSet;
use std::fmt::Write;
use std::sync::Mutex;

/// Un morceau de liste, en battements de l'horloge de la carte.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Morceau {
    image: u64,
    file: usize,
    de: u64,
    a: u64,
    etape: u16,
    genre: char,
    envoi: u64,
}

static MORCEAUX: Mutex<Vec<Morceau>> = Mutex::new(Vec::new());
/// Les programmes qui lancent des rayons, par leur nom.
static RAYONS: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
/// Au plus, entre deux rapports : une quinzaine d'images pleines.
const PLACE: usize = 60_000;
/// Un morceau plus court ne se dit pas seul.
const COURT_US: f64 = 5.0;

/// Les programmes de ce nom lisent les structures du lancer de rayons.
pub(super) fn lance_des_rayons(nom: &'static str) {
    RAYONS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(nom);
}

/// Ce que fait un morceau, d'après son nom.
fn genre(nom: &str, rayons: Option<&HashSet<&'static str>>) -> char {
    match nom {
        _ if rayons.is_some_and(|r| r.contains(nom)) => 'r',
        // Le début d'une liste : ses barrières, et ce qu'elle attend.
        super::START => 'a',
        "layer: ray-tracing structure builds" => 'S',
        "layer: position copies for the builds" => 'P',
        _ if nom.starts_with("layer: DLSS") || nom.starts_with("layer: upscaler") => 'U',
        _ if nom.starts_with("layer") => 'L',
        _ if nom.starts_with("compute") => 'c',
        _ => 'd',
    }
}

/// Une liste de l'image mesurée `image`, envoyée par l'envoi `envoi`, est passée sur la file `file` : l'étape et le
/// nom de chaque horodatage, et leurs heures avec celle de la fin.
pub(super) fn liste<'a>(file: usize, image: u64, envoi: u64, marques: impl Iterator<Item = (u16, &'a str)>, t: &[u64]) {
    let rayons = RAYONS.lock().unwrap_or_else(|e| e.into_inner());
    let mut tous = MORCEAUX.lock().unwrap_or_else(|e| e.into_inner());
    for ((etape, nom), t) in marques.zip(t.windows(2)) {
        let (genre, de, a) = (genre(nom, rayons.as_ref()), t[0], t[1].max(t[0]));
        if let Some(m) = tous.last_mut()
            && (m.image, m.file, m.etape, m.genre, m.envoi, m.a) == (image, file, etape, genre, envoi, de)
        {
            m.a = a;
        } else if tous.len() < PLACE {
            tous.push(Morceau { image, file, de, a, etape, genre, envoi });
        }
    }
}

/// Au journal, une ligne par image mesurée depuis le dernier rapport. `hz` : l'horloge de chaque file.
pub(super) fn dire(hz: [u64; 2]) {
    let tous = std::mem::take(&mut *MORCEAUX.lock().unwrap_or_else(|e| e.into_inner()));
    for ligne in lignes(tous, hz) {
        tracing::info!("hnh frise v1 (LARP_CARD_TIMES) {ligne}");
    }
}

fn lignes(mut tous: Vec<Morceau>, hz: [u64; 2]) -> Vec<String> {
    tous.sort_by_key(|m| (m.image, m.file, m.de));
    let mut r = Vec::new();
    for d_une_image in tous.chunk_by(|a, b| a.image == b.image) {
        let debut = d_une_image.iter().map(|m| m.de).min().unwrap_or(0);
        let mut ligne = format!("image={}", d_une_image[0].image);
        for d_une_file in d_une_image.chunk_by(|a, b| a.file == b.file) {
            let file = d_une_file[0].file;
            if hz[file] == 0 {
                continue;
            }
            let us = |battements: u64| battements as f64 * 1e6 / hz[file] as f64;
            let _ = write!(ligne, " | file={file}");
            for m in reunis(d_une_file, |b| us(b) < COURT_US) {
                let _ = write!(ligne, " {:.0}+{:.0}:{}{}@{}", us(m.de - debut), us(m.a - m.de), super::hnh_etapes::nom(m.etape), m.genre, m.envoi);
            }
        }
        r.push(ligne);
    }
    r
}

/// Les morceaux d'une file dans l'ordre, ceux de même étape et de même genre réunis ; un morceau court entre dans
/// celui d'avant s'il le touche et s'il est de la même étape.
fn reunis(morceaux: &[Morceau], court: impl Fn(u64) -> bool) -> Vec<Morceau> {
    let mut r: Vec<Morceau> = Vec::new();
    for &m in morceaux {
        match r.last_mut() {
            Some(d) if d.etape == m.etape && d.envoi == m.envoi && court(m.de.saturating_sub(d.a)) && (d.genre == m.genre || court(m.a - m.de)) => {
                d.a = d.a.max(m.a);
            }
            _ => r.push(m),
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_ligne_par_image_dans_l_ordre_de_la_carte() {
        let _ = std::mem::take(&mut *MORCEAUX.lock().unwrap());
        let (graphique, calcul) = (0, 1);
        lance_des_rayons("compute k");
        // La deuxième liste arrive la première ; une microseconde fait dix battements.
        liste(graphique, 3, 8, [(78, "layer: ray-tracing structure builds"), (77, "draws: mesh a + pixel b")].into_iter(), &[20_000, 21_000, 23_000]);
        liste(graphique, 3, 7, [(77, super::super::START), (77, "draws: x"), (77, "draws: y"), (77, "compute z")].into_iter(), &[10_000, 11_000, 15_000, 19_000, 19_020]);
        liste(calcul, 3, 9, [(1, "compute k")].into_iter(), &[12_000, 13_000]);
        liste(graphique, 4, 10, [(1, "layer: DLSS upscale")].into_iter(), &[50_000, 51_000]);
        let tous = std::mem::take(&mut *MORCEAUX.lock().unwrap());
        assert_eq!(tous.iter().filter(|m| m.etape == 77 && m.envoi == 7).count(), 3, "deux dessins à la suite font un morceau");
        assert_eq!(lignes(tous, [10_000_000; 2]), [
            "image=3 | file=0 0+100:77a@7 100+802:77d@7 1000+100:78S@8 1100+200:77d@8 | file=1 200+100:1r@9",
            "image=4 | file=0 0+100:1U@10",
        ]);
    }

    /// L'horloge d'une file n'a pas été lue : rien d'inventé.
    #[test]
    fn sans_horloge_rien_de_cette_file() {
        let m = Morceau { image: 1, file: 0, de: 5, a: 10, etape: 1, genre: 'c', envoi: 2 };
        assert_eq!(lignes(vec![m, Morceau { file: 1, ..m }], [0, 1_000_000]), ["image=1 | file=1 0+5:1c@2"]);
    }
}
