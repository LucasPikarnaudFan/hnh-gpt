// SPDX-License-Identifier: GPL-3.0-or-later
//! Ecrire sans jamais toucher a ce qui est deja bon : a cote, vide sur le disque, puis renomme. Lire sans croire une taille.
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::time::Duration;

/// Le nom d'une ecriture en cours. Un tel fichier n'est jamais lu.
pub const A_COTE: &str = ".tmp";

/// La taille d'un vrai fichier, jamais d'un lien.
fn taille(chemin: &Path) -> io::Result<u64> {
    let m = fs::symlink_metadata(chemin)?;
    if m.is_file() { Ok(m.len()) } else { Err(io::ErrorKind::InvalidInput.into()) }
}

/// Le fichier entier, jamais plus gros que `max`.
pub fn lire(chemin: &Path, max: u64) -> io::Result<Vec<u8>> {
    let mut o = Vec::new();
    if taille(chemin)? <= max {
        File::open(chemin)?.take(max + 1).read_to_end(&mut o)?;
        if o.len() as u64 <= max {
            return Ok(o);
        }
    }
    Err(io::ErrorKind::FileTooLarge.into())
}

/// Comme `lire`, mais un autre programme (un antivirus) peut tenir le fichier une demi-seconde. Absent ou trop gros se dit tout de suite.
pub fn relire(chemin: &Path, max: u64) -> io::Result<Vec<u8>> {
    let mut essais = 0;
    loop {
        match lire(chemin, max) {
            Err(e) if essais < 25 && !matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::FileTooLarge | io::ErrorKind::InvalidInput) => {
                essais += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            r => return r,
        }
    }
}

/// Le disque rend-il exactement ce qu'on vient d'y ecrire ?
pub fn pareil(chemin: &Path, octets: &[u8]) -> bool {
    relire(chemin, octets.len() as u64).is_ok_and(|o| o == octets)
}

/// Les deux premieres lignes, jamais plus de `max` octets, et la taille du fichier entier.
pub fn deux_lignes(chemin: &Path, max: u64) -> io::Result<(Vec<u8>, u64)> {
    let entier = taille(chemin)?;
    let (mut o, mut f) = (Vec::new(), BufReader::new(File::open(chemin)?.take(max)));
    f.read_until(b'\n', &mut o)?;
    f.read_until(b'\n', &mut o)?;
    Ok((o, entier))
}

/// Pose `nom` d'un coup : avant, l'ancien ou rien ; apres, le neuf entier. Une coupure n'y change rien.
pub fn poser(dossier: &Path, nom: &str, octets: &[u8]) -> io::Result<()> {
    let a_cote = dossier.join(format!("{nom}{A_COTE}"));
    let pose = || {
        panne::etape()?;
        let mut f = File::create(&a_cote)?;
        panne::ecrire(&mut f, octets)?;
        panne::etape()?;
        panne::vider(&f)?;
        drop(f);
        panne::etape()?;
        renommer(&a_cote, &dossier.join(nom))?;
        panne::etape()
    };
    pose().inspect_err(|_| {
        if !panne::morte() {
            let _ = fs::remove_file(&a_cote);
        }
    })
}

/// Un antivirus tient parfois un fichier neuf un instant.
fn renommer(de: &Path, vers: &Path) -> io::Result<()> {
    let mut essais = 0;
    loop {
        match fs::rename(de, vers) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && essais < 25 => {
                essais += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            r => return r,
        }
    }
}

/// Les restes d'une ecriture coupee. Seulement sous le verrou.
pub fn balayer(dossier: &Path) {
    for e in fs::read_dir(dossier).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(|n| n.ends_with(A_COTE)) && e.file_type().is_ok_and(|t| t.is_file()) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Hors des essais, ne fait rien. Dans les essais, le courant se coupe ou le disque se remplit apres tant d'octets et d'etapes.
pub mod panne {
    use std::{fs::File, io::{self, Write}};

    #[cfg(not(test))]
    pub fn etape() -> io::Result<()> { Ok(()) }
    #[cfg(not(test))]
    pub fn ecrire(f: &mut File, octets: &[u8]) -> io::Result<()> { f.write_all(octets) }
    #[cfg(not(test))]
    pub fn vider(f: &File) -> io::Result<()> { f.sync_all() }
    #[cfg(not(test))]
    pub fn morte() -> bool { false }

    #[cfg(test)]
    #[derive(Clone, Copy, PartialEq)]
    pub enum Panne {
        Aucune,
        /// Plus rien ne se fait apres : le programme est mort.
        Coupure(usize),
        /// Les octets ne passent plus, le programme continue.
        Plein(usize),
        /// Le disque dit oui et garde autre chose.
        Ment,
    }
    #[cfg(test)]
    thread_local!(static PANNE: std::cell::Cell<Panne> = const { std::cell::Cell::new(Panne::Aucune) });
    #[cfg(test)]
    pub fn regler(p: Panne) { PANNE.set(p); }
    /// Des milliers de coupures simulees n'ont pas a user le vrai disque.
    #[cfg(test)]
    pub fn vider(_: &File) -> io::Result<()> { Ok(()) }
    #[cfg(test)]
    pub fn morte() -> bool { PANNE.get() == Panne::Coupure(0) }
    #[cfg(test)]
    pub fn etape() -> io::Result<()> {
        match PANNE.get() {
            Panne::Coupure(0) => Err(io::Error::other("coupure")),
            Panne::Coupure(n) => { PANNE.set(Panne::Coupure(n - 1)); Ok(()) }
            _ => Ok(()),
        }
    }
    #[cfg(test)]
    pub fn ecrire(f: &mut File, octets: &[u8]) -> io::Result<()> {
        let passe = |n: usize| n.min(octets.len());
        match PANNE.get() {
            Panne::Aucune => f.write_all(octets),
            Panne::Ment => f.write_all(&octets.iter().map(|o| o ^ 1).collect::<Vec<_>>()),
            Panne::Coupure(n) => {
                f.write_all(&octets[..passe(n)])?;
                PANNE.set(Panne::Coupure(n - passe(n)));
                if n < octets.len() { Err(io::Error::other("coupure")) } else { Ok(()) }
            }
            Panne::Plein(n) => {
                f.write_all(&octets[..passe(n)])?;
                PANNE.set(Panne::Plein(n - passe(n)));
                if n < octets.len() { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) }
            }
        }
    }
}
