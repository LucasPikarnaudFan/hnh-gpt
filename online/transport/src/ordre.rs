// SPDX-License-Identifier: GPL-3.0-or-later
//! L'ordre que le launcher laisse au jeu, dans le dossier de HNH Online : pris une fois, efface avant d'obeir.

use hnh_contrat::{Id, Ordre, Refus};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Le launcher y met le chemin complet de `ordre.json`. Son dossier est la racine de HNH Online.
pub const VARIABLE: &str = "HNH_ONLINE_ORDRE";
/// Sans ce fichier a la racine, personne n'ecrit ni n'efface rien.
pub const MARQUE: &str = "HNH-ONLINE.marque";
const NOM: &str = "ordre.json";
const TAILLE_MAX: u64 = 256 * 1024;

/// Secondes depuis 1970.
pub fn maintenant() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `ordre.json`, si le launcher l'a nomme.
pub fn fichier() -> Option<PathBuf> {
    std::env::var_os(VARIABLE).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// La racine de HNH Online, si `fichier` y est bien.
pub fn racine(fichier: &Path) -> Result<&Path, Refus> {
    let inconnu = || Refus::nouveau("dossier.inconnu", "Ce dossier n'est pas celui de HNH Online : rien n'y est touché.");
    let racine = fichier.parent().filter(|r| r.join(MARQUE).is_file()).ok_or_else(inconnu)?;
    if fichier.file_name().is_some_and(|n| n == NOM) { Ok(racine) } else { Err(inconnu()) }
}

pub fn prendre(fichier: &Path, maintenant: u64) -> Result<Ordre, Refus> {
    let illisible = || Refus::nouveau("ordre.faux", "L'ordre du launcher est illisible.");
    racine(fichier)?;
    // Renomme d'abord : deux jeux lances ensemble n'obeissent pas au meme ordre, et rien ne le rejoue si l'effacement echoue.
    let pris = fichier.with_file_name(format!("ordre.{}.pris", Id::tire()));
    fs::rename(fichier, &pris).map_err(|e| match e.kind() {
        ErrorKind::NotFound => Refus::nouveau("ordre.absent", "Aucune partie n'est demandée : ouvre-la depuis le launcher."),
        _ => illisible(),
    })?;
    let mut o = Vec::new();
    let lu = File::open(&pris).and_then(|f| f.take(TAILLE_MAX + 1).read_to_end(&mut o));
    let _ = fs::remove_file(&pris);
    let texte = lu.ok().and_then(|_| std::str::from_utf8(&o).ok()).ok_or_else(illisible)?;
    Ordre::lire(texte, maintenant)
}

#[cfg(test)]
mod essais {
    use super::*;
    use hnh_contrat::{Chemin, Exigences, Faire, Genre, PROTOCOLE, Regles, Version};
    use serde_json::{Value, json};

    fn ordre() -> Value {
        let exigences = Exigences { jeu: "1".into(), hnh: "1".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
        json!({
            "v": 1, "faire": "creer", "nom": "Soirée", "genre": Genre::Amis, "places": 4, "regles": Regles::default(), "campagne": null, "code": null,
            "profil": "A", "exigences": exigences, "chemin": "ce_pc", "relais": null, "accord": false, "cree_a": 1000,
        })
    }

    fn dossier() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join(MARQUE), "").unwrap();
        let f = d.path().join(NOM);
        (d, f)
    }

    #[test]
    fn lu_une_seule_fois() {
        let (d, f) = dossier();
        fs::write(&f, ordre().to_string()).unwrap();
        let o = prendre(&f, 1000).unwrap();
        assert_eq!((o.faire, o.chemin), (Faire::Creer, Chemin::CePc));
        assert_eq!(prendre(&f, 1000).unwrap_err().code, "ordre.absent");
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1, "il ne reste que la marque");
    }

    #[test]
    fn un_mauvais_ordre_est_efface_aussi() {
        let (d, f) = dossier();
        let vieux = ordre().to_string();
        let mut dehors = ordre();
        dehors["chemin"] = json!("direct");
        let cas: [(&[u8], &str); 4] =
            [(b"\xFF\xFE{", "ordre.faux"), (b"{}", "ordre.faux"), (vieux.as_bytes(), "ordre.vieux"), (&vec![b' '; 300_000], "ordre.faux")];
        for (octets, code) in cas {
            fs::write(&f, octets).unwrap();
            assert_eq!(prendre(&f, 9_999_999).unwrap_err().code, code);
            assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
        }
        // Hors de ce PC sans l'accord du joueur : non.
        fs::write(&f, dehors.to_string()).unwrap();
        assert_eq!(prendre(&f, 1000).unwrap_err().code, "ordre.accord");
    }

    #[test]
    fn rien_n_est_touche_ailleurs() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join(NOM);
        fs::write(&f, "autre chose").unwrap();
        assert_eq!(prendre(&f, 1000).unwrap_err().code, "dossier.inconnu");
        assert_eq!(fs::read(&f).unwrap(), b"autre chose");
        let (d, _) = dossier();
        let sauvegarde = d.path().join("partie.sav");
        fs::write(&sauvegarde, "x").unwrap();
        assert_eq!(prendre(&sauvegarde, 1000).unwrap_err().code, "dossier.inconnu");
        assert!(sauvegarde.exists());
    }
}
