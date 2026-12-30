//! Horodatages bruts de présentation en microsecondes, sur le fil de rapport uniquement.
//! L'export est facultatif. Ne remplace jamais le CSV historique ni une trace précédente.
use std::io::{self, Write};
use std::path::Path;
use std::sync::OnceLock;

pub(super) fn actif() -> bool {
    static ACTIF: OnceLock<bool> = OnceLock::new();
    *ACTIF.get_or_init(|| std::env::var("LARP_HNH_FIN_PRESENT").as_deref() == Ok("1"))
}

#[derive(Default)]
pub(super) struct Journal {
    fichier: Option<io::BufWriter<std::fs::File>>,
    arret: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Fin {
    numero: u64,
    debut: u64,
    fin: u64,
}

impl Fin {
    pub(super) fn lire(numero: u64, debut: u64, fin: u64, unite: u64) -> Option<Self> {
        if !matches!(unite, 1 | 1000) || debut < unite || fin < debut {
            return None;
        }
        Some(Self {
            numero,
            debut: debut / unite,
            fin: fin / unite,
        })
    }
}

impl Journal {
    pub(super) fn ajouter(&mut self, base: &Path, lot: u128, lignes: &[Fin]) -> io::Result<()> {
        if self.arret || lignes.is_empty() {
            return Ok(());
        }
        let resultat = self.ecrire(base, lot, lignes);
        if resultat.is_err() {
            self.arret = true;
            self.fichier = None;
        }
        resultat
    }

    fn ecrire(&mut self, base: &Path, lot: u128, lignes: &[Fin]) -> io::Result<()> {
        if self.fichier.is_none() {
            let mut nom = base
                .file_stem()
                .ok_or(io::ErrorKind::InvalidInput)?
                .to_os_string();
            nom.push("-present.csv");
            let f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(base.with_file_name(nom))?;
            let mut sortie = io::BufWriter::new(f);
            sortie.write_all(b"wall_ms,frame,sim_start_us,present_end_us\n")?;
            self.fichier = Some(sortie);
        }
        if let Some(sortie) = &mut self.fichier {
            for l in lignes {
                writeln!(sortie, "{lot},{},{},{}", l.numero, l.debut, l.fin)?;
            }
            sortie.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horloges() {
        for u in [1, 1000] {
            let f = Fin::lire(24, 10 * u, 90 * u, u).unwrap();
            assert_eq!((f.numero, f.debut, f.fin), (24, 10, 90));
        }
        for u in [0, 2, 10, 100] {
            assert!(Fin::lire(3, 10, 30, u).is_none());
        }
        assert!(Fin::lire(3, 0, 20, 1).is_none());
        assert!(Fin::lire(3, 20, 18, 1).is_none());
    }
    #[test]
    fn lots_et_non_ecrasement() {
        let dir = std::env::temp_dir().join(format!(
            "hnh-fin-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let base = dir.join("controle.csv");
        let trace = dir.join("controle-present.csv");
        let lignes = [Fin::lire(10, 110, 210, 1).unwrap()];
        let mut j = Journal::default();
        j.ajouter(&base, 0, &[]).unwrap();
        assert!(!trace.exists());
        j.ajouter(&base, 411, &lignes).unwrap();
        j.ajouter(&base, 412, &[Fin::lire(11, 222, 333, 1).unwrap()])
            .unwrap();
        drop(j);
        let mut autre = Journal::default();
        assert!(autre.ajouter(&base, 999, &lignes).is_err());
        assert!(autre.arret);
        assert!(!base.exists());
        assert_eq!(
            std::fs::read_to_string(&trace).unwrap(),
            "wall_ms,frame,sim_start_us,present_end_us\n411,10,110,210\n412,11,222,333\n"
        );
        std::fs::remove_file(trace).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
