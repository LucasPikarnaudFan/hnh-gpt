// SPDX-License-Identifier: GPL-3.0-or-later
//! Le seul dossier ou HNH Online ecrit. Il porte notre marque ; un dossier qui contient deja autre chose n'est jamais pris.
use hnh_contrat::Refus;
use std::{fs, io, path::{Path, PathBuf}};

const MARQUE: &str = "HNH-ONLINE.marque";

#[derive(Debug)]
pub struct Racine(PathBuf);

/// Une erreur du disque, sans le chemin : il porte souvent un nom de personne.
pub fn disque(e: io::Error) -> Refus {
    let texte = match e.kind() {
        io::ErrorKind::StorageFull => "Le disque est plein.",
        io::ErrorKind::PermissionDenied => "Windows refuse d'écrire dans ce dossier.",
        io::ErrorKind::NotFound => "Le dossier est introuvable.",
        _ => "Le disque n'a pas répondu comme prévu.",
    };
    Refus::nouveau("disque", texte)
}

impl Racine {
    pub fn ouvrir(p: &Path) -> Result<Self, Refus> {
        if !p.is_absolute() {
            return Err(Refus::nouveau("racine.fausse", "Il faut le chemin entier du dossier de HNH Online."));
        }
        if !p.join(MARQUE).is_file() {
            if p.exists() && fs::read_dir(p).map_err(disque)?.next().is_some() {
                return Err(Refus::nouveau("racine.etrangere", "Ce dossier contient déjà autre chose : choisis un dossier vide."));
            }
            fs::create_dir_all(p).map_err(disque)?;
            fs::write(p.join(MARQUE), "Dossier de HNH Online\n").map_err(disque)?;
        }
        Ok(Self(p.to_owned()))
    }

    pub fn chemin(&self) -> &Path {
        &self.0
    }

    pub fn sous(&self, nom: &str) -> Result<PathBuf, Refus> {
        let d = self.0.join(nom);
        fs::create_dir_all(&d).map_err(disque)?;
        Ok(d)
    }

    /// Entier ou pas du tout : a cote, vide sur le disque, puis renomme.
    pub fn poser(&self, nom: &str, octets: &[u8]) -> Result<PathBuf, Refus> {
        let (fin, neuf) = (self.0.join(nom), self.0.join(format!("{nom}.neuf")));
        let ecrire = || -> io::Result<()> {
            let mut f = fs::File::create(&neuf)?;
            io::Write::write_all(&mut f, octets)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&neuf, &fin)
        };
        ecrire().map_err(disque)?;
        Ok(fin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_dossier_deja_plein_n_est_jamais_pris() {
        let d = tempfile::tempdir().unwrap();
        let neuf = d.path().join("en ligne");
        let r = Racine::ouvrir(&neuf).unwrap();
        assert!(r.sous("social").unwrap().is_dir());
        assert_eq!(fs::read(r.poser("ordre.json", b"{}").unwrap()).unwrap(), b"{}");
        Racine::ouvrir(&neuf).expect("le sien se rouvre");
        assert_eq!(Racine::ouvrir(d.path()).unwrap_err().code, "racine.etrangere");
        assert_eq!(Racine::ouvrir(Path::new("ici")).unwrap_err().code, "racine.fausse");
    }
}
