//! HNH, 28 déc. 2026 : les objets absents parce que leur programme de la carte n'était pas prêt.
//!
//! Le jeu décrit environ 84 000 programmes. Seuls ceux déjà dessinés dans une partie du MÊME dossier de cache sont préparés
//! au lancement (`drawn-pipelines.txt`, `quad-pipelines.txt`). Un objet du monde dessiné avec un autre est sauté le temps de
//! le fabriquer : il manque à l'image 0,1 à 0,35 s, la première fois qu'on le voit (28 déc., partie de 17:13 : 2 930 dessins
//! sautés en 112 min). Les deux profils du joueur, avec et sans mods, ont chacun leur dossier : 66 % des programmes que l'un
//! découvrait, l'autre les connaissait déjà.
//!
//! Il ne suffit pas de savoir qu'un programme a servi : pour le préparer, il faut sa description (`created-pipelines.bin`).
//! Le jeu en décrit certains EN JOUANT, juste avant de s'en servir ; ceux-là n'étaient décrits que dans le dossier de la
//! partie qui les a vus. Partie de 21:37 : gel de 167 ms à 22:19:33 sur un programme connu, mais décrit nulle part.
//!
//! `LARP_HNH_DESSINS_CONNUS=<dossier>[;<dossier>]`, des dossiers de cache donnés comme dans `LARP_CACHE_DIR` : leurs listes
//! et les descriptions qui nous manquent (`pipeline::created::add_known_elsewhere`) s'ajoutent aux nôtres au lancement.
//! Ces dossiers sont lus, jamais écrits : chaque profil ne note que ce qu'il a vraiment vu. Absent : rien.
//!
//! [`absent`] et [`ligne`] disent toujours combien de programmes ont manqué et pendant combien d'images. C'est rare, et
//! c'est ce qui permet de rapprocher un défaut vu par le joueur d'une minute du journal.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// Les deux listes d'un dossier, dans l'ordre de `crate::pipeline::keys_in`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Liste {
    /// Les programmes déjà dessinés.
    Dessines,
    /// Ceux dont la variante au masque a déjà servi.
    Variantes,
}

const DOSSIERS_MAX: usize = 4;

/// Les dossiers du réglage : des chemins entiers, une fois chacun.
fn dossiers(valeur: &str) -> Vec<PathBuf> {
    let mut vus: Vec<PathBuf> = Vec::new();
    for morceau in valeur.split(';') {
        let dossier = PathBuf::from(morceau.trim().trim_matches('"'));
        if dossier.is_absolute() && !vus.contains(&dossier) && vus.len() < DOSSIERS_MAX {
            vus.push(dossier);
        }
    }
    vus
}

/// Les dossiers `pipelines` du réglage ; aucun s'il est absent.
pub(crate) fn ailleurs() -> &'static [PathBuf] {
    static DOSSIERS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    DOSSIERS.get_or_init(|| {
        let caches = dossiers(&std::env::var("LARP_HNH_DESSINS_CONNUS").unwrap_or_default());
        caches.into_iter().map(|cache| cache.join("pipelines")).collect()
    })
}

/// Les listes de ces dossiers, réunies. Un dossier absent ou illisible ne donne rien.
fn reunies(dossiers: &[PathBuf]) -> [HashSet<String>; 2] {
    let mut tout: [HashSet<String>; 2] = Default::default();
    for dossier in dossiers {
        let lues = crate::pipeline::keys_in(dossier);
        tracing::info!(
            dossier = %dossier.display(),
            dessines = lues[Liste::Dessines as usize].len(),
            variantes = lues[Liste::Variantes as usize].len(),
            "programmes connus d'un autre dossier (HNH, dessins)"
        );
        for (tout, lues) in tout.iter_mut().zip(lues) {
            tout.extend(lues);
        }
    }
    tout
}

/// `ici`, la liste de ce dossier de cache, avec celles des dossiers du réglage. Sans réglage : `ici`, telle quelle.
pub(crate) fn avec(mut ici: HashSet<String>, liste: Liste) -> HashSet<String> {
    static LISTES: OnceLock<[HashSet<String>; 2]> = OnceLock::new();
    let autres = &LISTES.get_or_init(|| reunies(ailleurs()))[liste as usize];
    if !autres.is_empty() {
        let avant = ici.len();
        ici.extend(autres.iter().cloned());
        tracing::info!(?liste, connus_ici = avant, ajoutes = ici.len() - avant, "programmes préparés en plus (HNH, dessins)");
    }
    ici
}

/// Un programme du monde qui manque : la première et la dernière image où un dessin a été sauté faute de lui, et combien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Manque {
    de: u64,
    a: u64,
    dessins: u64,
}

impl Manque {
    fn images(&self) -> u64 {
        self.a.saturating_sub(self.de) + 1
    }
}

/// Plus redemandé depuis tant d'images : le programme est prêt, ou l'objet n'est plus à l'écran.
const FINI: u64 = 3;

static MANQUES: Mutex<Option<HashMap<Arc<str>, Manque>>> = Mutex::new(None);

/// Un dessin du monde vient d'être sauté à l'image `image` : le programme `cle` se fabrique encore.
#[cold]
pub(crate) fn absent(cle: &Arc<str>, image: u64) {
    let mut table = MANQUES.lock().unwrap_or_else(|e| e.into_inner());
    noter(table.get_or_insert_default(), cle, image);
}

fn noter(table: &mut HashMap<Arc<str>, Manque>, cle: &Arc<str>, image: u64) {
    let m = table.entry(cle.clone()).or_insert(Manque { de: image, a: image, dessins: 0 });
    // Deux fils peuvent finir deux images à la fois.
    (m.de, m.a) = (m.de.min(image), m.a.max(image));
    m.dessins += 1;
}

/// Les programmes qui ne manquent plus à l'image `image`, retirés de la table.
fn finis(table: &mut HashMap<Arc<str>, Manque>, image: u64) -> Vec<Manque> {
    let mut finis: Vec<Manque> = Vec::new();
    table.retain(|_, m| {
        let fini = image.saturating_sub(m.a) > FINI;
        if fini {
            finis.push(*m);
        }
        !fini
    });
    finis
}

/// La ligne du journal, depuis la dernière ; rien si rien n'a manqué.
pub(crate) fn ligne() {
    let mut table = MANQUES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(table_pleine) = table.as_mut().filter(|t| !t.is_empty()) else { return };
    let finis = finis(table_pleine, crate::frame::current());
    drop(table);
    if let Some(texte) = texte(finis) {
        tracing::info!("{texte}");
    }
}

fn texte(mut finis: Vec<Manque>) -> Option<String> {
    finis.sort_unstable_by_key(Manque::images);
    let longue = finis.last()?;
    let dessins: u64 = finis.iter().map(|m| m.dessins).sum();
    let (de, a) = finis.iter().fold((u64::MAX, u64::MIN), |(de, a), m| (de.min(m.de), a.max(m.a)));
    Some(format!(
        "objets absents (HNH, dessins) : {} programmes pas prêts, {dessins} dessins sautés, {} images la plupart du temps, {} au plus, des images {de} à {a}",
        finis.len(),
        finis[finis.len() / 2].images(),
        longue.images(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "fedcba9876543210fedcba9876543210";
    const C: &str = "00000000000000000000000000000000";

    #[test]
    fn les_dossiers_sont_des_chemins_entiers_une_fois_chacun() {
        assert!(dossiers("").is_empty());
        assert!(dossiers("1").is_empty());
        assert!(dossiers(" ; pipelines;..\\ailleurs").is_empty());
        let un = PathBuf::from("D:\\jeu\\pipelines");
        assert_eq!(dossiers(" D:\\jeu\\pipelines ; \"D:\\jeu\\pipelines\" "), [un.clone()]);
        assert_eq!(dossiers("D:\\jeu\\pipelines;E:\\a b"), [un, PathBuf::from("E:\\a b")]);
        assert_eq!(dossiers("C:\\1;C:\\2;C:\\3;C:\\4;C:\\5").len(), DOSSIERS_MAX);
    }

    /// Les listes s'ajoutent, ce qui n'est pas une clé est écarté, et les fichiers des autres ne changent pas.
    #[test]
    fn les_listes_d_ailleurs_s_ajoutent_sans_etre_touchees() {
        let racine = std::env::temp_dir().join(format!("larp-hnh-connus-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        let autre = racine.join("autre");
        std::fs::create_dir_all(&autre).unwrap();
        let ecrit = format!("{A}\n{B}\r\npas une cle\n{}\n{}", A.to_uppercase(), &C[..31]);
        std::fs::write(autre.join("drawn-pipelines.txt"), &ecrit).unwrap();
        std::fs::write(autre.join("quad-pipelines.txt"), B).unwrap();
        let [dessines, variantes] = reunies(&[racine.join("absent"), autre.clone()]);
        assert_eq!(dessines, HashSet::from([A.to_owned(), B.to_owned()]));
        assert_eq!(variantes, HashSet::from([B.to_owned()]));
        assert_eq!(std::fs::read_to_string(autre.join("drawn-pipelines.txt")).unwrap(), ecrit);
        assert!(!racine.join("absent").exists());
        std::fs::remove_dir_all(&racine).unwrap();
    }

    /// Sans réglage, les listes d'ici restent ce qu'elles sont.
    #[test]
    fn sans_reglage_rien_ne_change() {
        if std::env::var_os("LARP_HNH_DESSINS_CONNUS").is_some() {
            return;
        }
        let ici = HashSet::from([C.to_owned()]);
        assert_eq!(avec(ici.clone(), Liste::Dessines), ici);
        assert_eq!(avec(HashSet::new(), Liste::Variantes), HashSet::new());
    }

    #[test]
    fn un_programme_qui_manque_se_compte_en_images() {
        let mut table = HashMap::new();
        let [a, b]: [Arc<str>; 2] = [A.into(), B.into()];
        for image in [100, 100, 101, 104] {
            noter(&mut table, &a, image);
        }
        noter(&mut table, &b, 106);
        // `b` peut encore manquer à l'image suivante.
        assert_eq!(finis(&mut table, 108), [Manque { de: 100, a: 104, dessins: 4 }]);
        assert_eq!(table.len(), 1);
        assert_eq!(finis(&mut table, 110), [Manque { de: 106, a: 106, dessins: 1 }]);
        assert!(table.is_empty());
    }

    #[test]
    fn la_ligne_dit_combien_et_combien_de_temps() {
        assert_eq!(texte(Vec::new()), None);
        let m = |de, a, dessins| Manque { de, a, dessins };
        assert_eq!(
            texte(vec![m(10, 23, 40), m(12, 12, 1), m(11, 15, 9)]).as_deref(),
            Some("objets absents (HNH, dessins) : 3 programmes pas prêts, 50 dessins sautés, 5 images la plupart du temps, 14 au plus, des images 10 à 23")
        );
    }
}
