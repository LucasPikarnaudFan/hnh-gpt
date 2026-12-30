// SPDX-License-Identifier: GPL-3.0-or-later
//! Toutes les ecritures passent ici. Dans les essais, le courant se coupe ou le disque se remplit a l'etape voulue.
use crate::{court, faux, manifeste::nom_valide};
use hnh_contrat::Refus;
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    thread,
    time::Duration,
};

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Panne {
    #[default]
    Jamais,
    /// Apres n etapes, plus rien ne s'ecrit.
    Coupure(u32),
    Mort,
    /// Apres n etapes, une seule echoue ; la suite remarche.
    Plein(u32),
}

#[derive(Default)]
pub(crate) struct Disque {
    #[cfg(test)]
    pub panne: std::cell::Cell<Panne>,
}

impl Disque {
    #[cfg(not(test))]
    fn etape(&self) -> io::Result<()> {
        Ok(())
    }

    #[cfg(test)]
    fn etape(&self) -> io::Result<()> {
        let (suite, erreur) = match self.panne.get() {
            Panne::Jamais => return Ok(()),
            Panne::Coupure(0) | Panne::Mort => (Panne::Mort, Some(io::ErrorKind::Other)),
            Panne::Plein(0) => (Panne::Jamais, Some(io::ErrorKind::StorageFull)),
            Panne::Coupure(n) => (Panne::Coupure(n - 1), None),
            Panne::Plein(n) => (Panne::Plein(n - 1), None),
        };
        self.panne.set(suite);
        erreur.map_or(Ok(()), |e| Err(e.into()))
    }

    pub fn dossier(&self, p: &Path) -> io::Result<()> {
        self.etape()?;
        fs::create_dir_all(p)
    }

    /// Ecrit jusqu'au disque, pas seulement en memoire.
    pub fn ecrire(&self, p: &Path, octets: &[u8]) -> io::Result<()> {
        self.etape()?;
        let (debut, fin) = octets.split_at(octets.len() / 2);
        let mut f = fs::File::create(p)?;
        f.write_all(debut)?;
        self.etape()?;
        f.write_all(fin)?;
        f.sync_all()
    }

    pub fn renommer(&self, de: &Path, vers: &Path) -> io::Result<()> {
        self.etape()?;
        // Un antivirus qui lit encore le fichier neuf fait refuser le renommage un instant (acces refuse, fichier pris).
        for _ in 0..20 {
            match fs::rename(de, vers) {
                Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => thread::sleep(Duration::from_millis(50)),
                r => return r,
            }
        }
        fs::rename(de, vers)
    }

    /// Un dossier a nous, avec ce qu'il contient ; un lien s'efface sans etre suivi.
    pub fn effacer(&self, p: &Path) -> io::Result<()> {
        self.etape()?;
        fs::remove_dir_all(p)
    }
}

/// Une erreur du disque, sans le chemin : il porte souvent un nom de personne.
pub(crate) fn disque(e: io::Error) -> Refus {
    faux("disque", match e.kind() {
        io::ErrorKind::StorageFull => "Le disque est plein. Rien n'a changé.",
        io::ErrorKind::PermissionDenied => "Windows refuse l'accès à ce dossier.",
        io::ErrorKind::NotFound => "Le dossier ou le fichier est introuvable.",
        _ => "Le disque n'a pas répondu comme prévu. Rien n'a changé.",
    })
}

/// Un vrai fichier, jamais un lien, et jamais plus long que prevu.
pub(crate) fn lire(p: &Path, max: u64) -> io::Result<Vec<u8>> {
    if !fs::symlink_metadata(p)?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut v = Vec::new();
    fs::File::open(p)?.take(max + 1).read_to_end(&mut v)?;
    if v.len() as u64 > max { Err(io::ErrorKind::FileTooLarge.into()) } else { Ok(v) }
}

/// Les fichiers d'un dossier, tries : chemin relatif avec des « / », et taille. Rien n'est lu ; un lien arrete tout.
/// `stricts` : les noms viennent d'ailleurs, un seul de travers et tout est refuse.
pub(crate) fn parcourir(racine: &Path, stricts: bool, fichiers_max: usize, octets_max: u64) -> Result<Vec<(String, u64)>, Refus> {
    let (mut a_voir, mut fichiers, mut vus, mut total) = (vec![String::new()], Vec::new(), 0, 0u64);
    while let Some(ici) = a_voir.pop() {
        for e in fs::read_dir(racine.join(&ici)).map_err(disque)? {
            let e = e.map_err(disque)?;
            let nom = e.file_name().to_string_lossy().into_owned();
            let chemin = format!("{ici}{nom}");
            if stricts && !nom_valide(&nom) || chemin.matches('/').count() > 8 {
                return Err(chemin_faux(&chemin));
            }
            let sorte = e.file_type().map_err(disque)?;
            if sorte.is_dir() {
                a_voir.push(chemin + "/");
            } else if sorte.is_file() {
                let octets = e.metadata().map_err(disque)?.len();
                total = total.saturating_add(octets);
                fichiers.push((chemin, octets));
            } else {
                return Err(faux("mod.lien", format!("« {} » est un raccourci vers ailleurs : HNH ne le suit pas.", court(&chemin))));
            }
            vus += 1;
            if vus > 2 * fichiers_max || fichiers.len() > fichiers_max || total > octets_max {
                return Err(faux("mod.lourd", "Ce dossier est trop gros pour un mod."));
            }
        }
    }
    fichiers.sort();
    Ok(fichiers)
}

pub(crate) fn chemin_faux(chemin: &str) -> Refus {
    faux("mod.chemin", format!("« {} » : ce nom de fichier n'est pas permis dans un mod.", court(chemin)))
}
