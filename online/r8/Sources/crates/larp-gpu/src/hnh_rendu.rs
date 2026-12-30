//! HNH, 29 déc. 2026 : combien durent, image par image, l'étape 78 et tout le travail du fil de rendu du jeu
//! (`LARP_HNH_RENDU_CSV=<fichier neuf>`, coupé par défaut).
//!
//! Tant que la simulation ferme l'image, un réglage qui raccourcit le rendu ne se lit pas dans la durée de l'image : `copie` a
//! été jugé à +0,02 ms par image, alors qu'il vide environ 1,4 ms d'une étape de 10. Ici, une ligne par image du rendu :
//! l'heure, la durée de l'étape 78 (les structures de rayons, seule à tenir la fin), celle du rendu entier (du début de l'étape
//! 62 à la fin de l'étape 64), et les réglages alternés qui étaient allumés à son début ([`crate::hnh_essais`]). Rien
//! d'autre ne change : deux lectures d'horloge par étape suivie, sur les fils du jeu.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const ENTETE: &str = "mur_ms,etape78_us,rendu_us,allumes\n";
/// La première et la dernière étape d'une image, sur le fil qui l'ouvre et la ferme ; celle des rayons, sur un autre.
const DEBUT: u32 = 62;
const FIN: u32 = 64;
const RAYONS: u32 = 78;

/// L'image en cours.
#[derive(Default)]
struct Image {
    debut: Option<Instant>,
    allumes: u32,
    rayons_us: u64,
}

struct Releve<S> {
    image: Image,
    sortie: Option<S>,
}

impl<S: Write> Releve<S> {
    fn neuf(mut sortie: S) -> Self {
        let bon = sortie.write_all(ENTETE.as_bytes()).is_ok();
        Self { image: Image::default(), sortie: bon.then_some(sortie) }
    }

    fn commencer(&mut self, t: Instant, allumes: u32) {
        self.image = Image { debut: Some(t), allumes, rayons_us: 0 };
    }

    /// Une image a pu commencer avant le relevé, ou finir sans l'étape 78 (un menu) : sa colonne vaut 0.
    fn finir(&mut self, t: Instant, mur_ms: u128) {
        let Image { debut, allumes, rayons_us } = std::mem::take(&mut self.image);
        if let (Some(debut), Some(s)) = (debut, &mut self.sortie)
            && writeln!(s, "{mur_ms},{rayons_us},{},{allumes}", t.duration_since(debut).as_micros()).is_err()
        {
            self.sortie = None;
        }
    }
}

type Fichier = Mutex<Releve<BufWriter<File>>>;

fn releve() -> Option<&'static Fichier> {
    static RELEVE: OnceLock<Option<Fichier>> = OnceLock::new();
    RELEVE
        .get_or_init(|| {
            let chemin = std::env::var_os("LARP_HNH_RENDU_CSV").filter(|c| !c.is_empty())?;
            // Jamais par-dessus un fichier existant : une mesure ne s'efface pas.
            match File::options().write(true).create_new(true).open(&chemin) {
                Ok(f) => {
                    tracing::info!("durées du rendu (HNH, LARP_HNH_RENDU_CSV) : une ligne par image");
                    // De quoi ne perdre que quelques secondes si la partie finit mal.
                    Some(Mutex::new(Releve::neuf(BufWriter::with_capacity(4096, f))))
                }
                Err(e) => {
                    tracing::warn!("durées du rendu (HNH, LARP_HNH_RENDU_CSV) : fichier non créé : {e}");
                    None
                }
            }
        })
        .as_ref()
}

/// Le relevé est demandé et son fichier est là.
pub fn demandees() -> bool {
    releve().is_some()
}

/// `faire`, une étape du rendu du jeu ; `numero` n'est lu que pour un relevé.
#[inline]
pub fn etape<R>(numero: impl FnOnce() -> u32, faire: impl FnOnce() -> R) -> R {
    let Some(releve) = releve() else { return faire() };
    let tenir = || releve.lock().unwrap_or_else(|e| e.into_inner());
    match numero() {
        DEBUT => {
            tenir().commencer(Instant::now(), crate::hnh_essais::allumes());
            faire()
        }
        RAYONS => {
            let t = Instant::now();
            let r = faire();
            tenir().image.rayons_us = t.elapsed().as_micros() as u64;
            r
        }
        FIN => {
            let r = faire();
            let mur_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
            tenir().finir(Instant::now(), mur_ms);
            r
        }
        _ => faire(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn une_ligne_par_image_finie() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut r = Releve::neuf(Vec::new());
        // Prise en route : l'image a commencé avant le relevé.
        r.image.rayons_us = 7;
        r.finir(ms(1), 10);
        r.commencer(ms(2), 0b101);
        r.image.rayons_us = 9000;
        r.finir(ms(16), 20);
        // Un menu : pas de rayons, et rien ne reste de l'image d'avant.
        r.commencer(ms(20), 0);
        r.finir(ms(23), 30);
        r.finir(ms(24), 31);
        let texte = String::from_utf8(r.sortie.unwrap()).unwrap();
        assert_eq!(texte, format!("{ENTETE}20,9000,14000,5\n30,0,3000,0\n"));
        assert!(texte.lines().all(|l| l.split(',').count() == ENTETE.split(',').count()));
    }

    #[test]
    fn un_disque_plein_arrete_le_releve() {
        struct Plein(usize);
        impl Write for Plein {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                if self.0 == 0 {
                    return Err(std::io::ErrorKind::StorageFull.into());
                }
                self.0 -= 1;
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let t = Instant::now();
        let mut r = Releve::neuf(Plein(1));
        r.commencer(t, 0);
        r.finir(t, 1);
        assert!(r.sortie.is_none());
        r.commencer(t, 0);
        r.finir(t, 2);
        assert!(Releve::neuf(Plein(0)).sortie.is_none());
    }

    #[test]
    fn sans_demande_rien_n_est_lu() {
        assert!(!demandees());
        assert_eq!(etape(|| panic!("le numéro est lu"), || 5), 5);
    }
}
