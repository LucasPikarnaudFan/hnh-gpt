// SPDX-License-Identifier: GPL-3.0-or-later
//! La cle de cette installation : la meme d'un soir a l'autre, chiffree par Windows pour ce compte. Elle ne se montre et ne s'ecrit nulle
//! part ailleurs. Un fichier abime n'est jamais remplace : les droits dans les campagnes tiennent a cette cle.

use crate::ordre::MARQUE;
use hnh_contrat::{Id, JoueurId, Refus};
use iroh::SecretKey;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};

const FICHIER: &str = "cle.bin";
const TETE: &[u8] = b"HNH-CLE-1\n";
const TAILLE_MAX: u64 = 4096;

pub fn joueur(cle: &SecretKey) -> JoueurId {
    JoueurId(*cle.public().as_bytes())
}

/// `dossier` : `<racine>\identite`. La premiere fois, une cle au hasard ; ensuite, toujours la meme.
pub fn charger_ou_creer(dossier: &Path) -> Result<(SecretKey, JoueurId), Refus> {
    let fichier = dossier.join(FICHIER);
    let cle = match charger(&fichier)? {
        Some(cle) => cle,
        None => {
            creer(dossier, &fichier)?;
            // Relue du disque : si un autre programme l'a creee au meme instant, la sienne vaut pour les deux.
            charger(&fichier)?.ok_or_else(abimee)?
        }
    };
    let qui = joueur(&cle);
    Ok((cle, qui))
}

fn abimee() -> Refus {
    Refus::nouveau(
        "identite.abimee",
        "L'identité de ce PC ne se lit plus (fichier abîmé, ou copié d'un autre PC ou d'un autre compte Windows). Rien n'a été remplacé : remets la bonne copie de cle.bin.",
    )
}

fn charger(fichier: &Path) -> Result<Option<SecretKey>, Refus> {
    let f = match File::open(fichier) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(abimee()),
    };
    let mut o = Vec::new();
    f.take(TAILLE_MAX + 1).read_to_end(&mut o).map_err(|_| abimee())?;
    let scelle = o.strip_prefix(TETE).filter(|s| !s.is_empty() && o.len() as u64 <= TAILLE_MAX).ok_or_else(abimee)?;
    let mut clair = coffre_de_windows::ouvrir(scelle).ok_or_else(abimee)?;
    let cle = <&[u8; 32]>::try_from(&clair[..]).map(SecretKey::from_bytes).map_err(|_| abimee());
    effacer(&mut clair);
    cle.map(Some)
}

fn creer(dossier: &Path, fichier: &Path) -> Result<(), Refus> {
    if !dossier.parent().is_some_and(|racine| racine.join(MARQUE).is_file()) {
        return Err(Refus::nouveau("dossier.inconnu", "Ce dossier n'est pas celui de HNH Online : rien n'y est écrit."));
    }
    let mut clair = SecretKey::generate().to_bytes();
    let scelle = coffre_de_windows::fermer(&clair);
    effacer(&mut clair);
    let scelle = scelle.ok_or_else(|| Refus::nouveau("identite.windows", "Windows n'a pas pu protéger l'identité de ce PC."))?;
    // Ecrite a cote, posee d'un coup : une coupure ne laisse jamais une moitie de cle.
    let neuf = dossier.join(format!("{}.neuf", Id::tire()));
    let pose = (|| {
        fs::create_dir_all(dossier)?;
        let mut f = OpenOptions::new().write(true).create_new(true).open(&neuf)?;
        f.write_all(&[TETE, &scelle].concat())?;
        f.sync_all()?;
        drop(f);
        poser(&neuf, fichier)
    })();
    let _ = fs::remove_file(&neuf);
    pose.map_err(|_| Refus::nouveau("identite.disque", "L'identité de ce PC n'a pas pu être enregistrée : vérifie la place libre du disque."))
}

/// Renomme sans jamais remplacer. Deja la : quelqu'un l'a creee au meme instant, la sienne reste.
fn poser(de: &Path, vers: &Path) -> io::Result<()> {
    let large = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (de, vers) = (large(de), large(vers));
    // SAFETY : deux textes finis par un zero, qui vivent pendant l'appel.
    if unsafe { MoveFileExW(de.as_ptr(), vers.as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    if e.kind() == ErrorKind::AlreadyExists { Ok(()) } else { Err(e) }
}

/// Que la cle ne traine pas en memoire apres usage.
pub(crate) fn effacer(o: &mut [u8]) {
    for x in o {
        // SAFETY : une reference valable ; l'ecriture volatile n'est jamais retiree par le compilateur.
        unsafe { std::ptr::write_volatile(x, 0) };
    }
}

/// `CryptProtectData` : seul ce compte Windows, sur ce PC, rouvre ce qu'il a ferme. Rien ne sort du PC.
pub(crate) use coffre_de_windows::{fermer, ouvrir};
mod coffre_de_windows {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

    /// Pour ne pas confondre cette boite avec celle d'un autre programme ; ce n'est pas un secret.
    const USAGE: &[u8] = b"HNH Online : identite de ce PC";

    fn morceau(o: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: o.len() as u32, pbData: o.as_ptr().cast_mut() }
    }

    /// Copie ce que Windows a rendu, l'efface, et le lui rend.
    ///
    /// # Safety
    /// `b` vient d'un appel reussi, et n'a pas encore ete rendu.
    unsafe fn prendre(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if b.pbData.is_null() {
            return Vec::new();
        }
        // SAFETY : promis par l'appelant.
        unsafe {
            let o = std::slice::from_raw_parts_mut(b.pbData, b.cbData as usize);
            let copie = o.to_vec();
            super::effacer(o);
            LocalFree(b.pbData.cast());
            copie
        }
    }

    pub fn fermer(clair: &[u8]) -> Option<Vec<u8>> {
        let (entree, usage, mut sortie) = (morceau(clair), morceau(USAGE), CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() });
        // SAFETY : les morceaux vivent pendant l'appel, qui ne fait que les lire ; Windows remplit `sortie`.
        unsafe {
            let oui = CryptProtectData(&entree, null(), &usage, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sortie);
            (oui != 0).then(|| prendre(sortie))
        }
    }

    pub fn ouvrir(scelle: &[u8]) -> Option<Vec<u8>> {
        let (entree, usage, mut sortie) = (morceau(scelle), morceau(USAGE), CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() });
        // SAFETY : comme ci-dessus.
        unsafe {
            let oui = CryptUnprotectData(&entree, null_mut(), &usage, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sortie);
            (oui != 0).then(|| prendre(sortie))
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn racine(marque: bool) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        if marque {
            fs::write(d.path().join(MARQUE), "").unwrap();
        }
        d
    }

    #[test]
    fn la_meme_d_un_soir_a_l_autre() {
        let (a, b) = (racine(true), racine(true));
        let ici = a.path().join("identite");
        let (cle, qui) = charger_ou_creer(&ici).unwrap();
        let (encore, le_meme) = charger_ou_creer(&ici).unwrap();
        assert_eq!((cle.to_bytes(), qui), (encore.to_bytes(), le_meme));
        assert_ne!(qui, charger_ou_creer(&b.path().join("identite")).unwrap().1);
        // Sur le disque : un seul fichier, et la cle n'y est pas en clair.
        assert_eq!(fs::read_dir(&ici).unwrap().count(), 1);
        let o = fs::read(ici.join(FICHIER)).unwrap();
        assert!(!o.windows(32).any(|f| f == cle.to_bytes()) && !o.windows(32).any(|f| f == qui.0));
    }

    #[test]
    fn sans_notre_marque_rien_ne_s_ecrit() {
        let d = racine(false);
        assert_eq!(charger_ou_creer(&d.path().join("identite")).unwrap_err().code, "dossier.inconnu");
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
    }

    #[test]
    fn un_fichier_abime_est_refuse_et_garde() {
        let d = racine(true);
        let ici = d.path().join("identite");
        charger_ou_creer(&ici).unwrap();
        let (fichier, bon) = (ici.join(FICHIER), fs::read(ici.join(FICHIER)).unwrap());
        let mut tourne = bon.clone();
        *tourne.last_mut().unwrap() ^= 1;
        let trop = [&bon[..], &[0; 8192]].concat();
        let autre = [TETE, &coffre_de_windows::fermer(b"trop court").unwrap()].concat();
        for faux in [tourne, bon[..bon.len() / 2].to_vec(), Vec::new(), TETE.to_vec(), b"bonjour".to_vec(), trop, autre] {
            fs::write(&fichier, &faux).unwrap();
            assert_eq!(charger_ou_creer(&ici).unwrap_err().code, "identite.abimee");
            assert_eq!(fs::read(&fichier).unwrap(), faux, "jamais remplace");
        }
        // La bonne copie remise, il retrouve sa cle.
        fs::write(&fichier, &bon).unwrap();
        charger_ou_creer(&ici).unwrap();
    }

    #[test]
    fn deux_programmes_au_meme_instant_ont_la_meme() {
        let d = racine(true);
        let ici = d.path().join("identite");
        let tous: Vec<_> = std::thread::scope(|s| {
            let fils: Vec<_> = (0..8).map(|_| s.spawn(|| charger_ou_creer(&ici).unwrap().1)).collect();
            fils.into_iter().map(|f| f.join().unwrap()).collect()
        });
        assert!(tous.iter().all(|q| *q == tous[0]));
        assert_eq!(fs::read_dir(&ici).unwrap().count(), 1);
    }
}
