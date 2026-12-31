// SPDX-License-Identifier: GPL-3.0-or-later
//! La partie d'avant, quand le jeu s'est arrete d'un coup : de quoi la rouvrir avec le meme code. Les amis encore en jeu la retrouvent alors
//! sans rien faire, et un invite reprend sa place. Fermee par Windows pour ce compte, comme l'identite ; jamais montree ni journalisee.
//! Une fin voulue l'efface. L'heure du fichier est celle du dernier signe de vie.

use crate::identite::{effacer, fermer, ouvrir};
use crate::ordre::MARQUE;
use hnh_contrat::Ordre;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::SystemTime;

const NOM: &str = "reprise.bin";
/// Secondes apres le dernier signe de vie.
pub const VALABLE: u64 = 1_800;
const TAILLE_MAX: u64 = 512 * 1024;

/// Faux : rien n'est garde, et la partie continue sans.
pub fn garder(racine: &Path, ordre: &Ordre) -> bool {
    let Ok(mut clair) = serde_json::to_vec(ordre) else { return false };
    let scelle = fermer(&clair);
    effacer(&mut clair);
    let Some(scelle) = scelle.filter(|s| s.len() as u64 <= TAILLE_MAX && racine.join(MARQUE).is_file()) else { return false };
    let neuf = racine.join("reprise.neuf");
    let ecrire = || File::create(&neuf).and_then(|mut f| f.write_all(&scelle).and_then(|()| f.sync_all())).and_then(|()| fs::rename(&neuf, racine.join(NOM)));
    ecrire().is_ok()
}

/// Toujours en vie : l'heure du fichier suit.
pub fn vivre(racine: &Path) {
    let _ = File::options().write(true).open(racine.join(NOM)).and_then(|f| f.set_modified(SystemTime::now()));
}

pub fn oublier(racine: &Path) {
    let _ = fs::remove_file(racine.join(NOM));
}

/// La partie a reprendre, et son age en secondes. Trop vieille, abimee, d'un autre compte ou d'une autre version : rien.
pub fn lire(racine: &Path) -> Option<(Ordre, u64)> {
    let f = racine.join(NOM);
    let m = fs::metadata(&f).ok().filter(|m| m.is_file() && m.len() <= TAILLE_MAX && racine.join(MARQUE).is_file())?;
    // Une heure dans l'avenir (l'horloge du PC a recule) : elle vient de vivre.
    let age = m.modified().ok()?.elapsed().map_or(0, |d| d.as_secs());
    if age > VALABLE {
        return None;
    }
    let mut clair = ouvrir(&fs::read(&f).ok()?)?;
    let o: Option<Ordre> = serde_json::from_slice(&clair).ok();
    effacer(&mut clair);
    o.map(|o| (o, age))
}

#[cfg(test)]
mod essais {
    use super::*;
    use hnh_contrat::{Chemin, Exigences, Faire, Genre, PROTOCOLE, Regles, Version};
    use std::time::Duration;

    fn ordre() -> Ordre {
        let exigences = Exigences { jeu: "1".into(), hnh: "1".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
        Ordre {
            v: 1, faire: Faire::Creer, nom: "Soirée".into(), genre: Genre::Invitation, places: 4, regles: Regles::default(), campagne: None, code: Some("HNH1SECRET".into()),
            profil: "A".into(), exigences, chemin: Chemin::CePc, relais: None, accord: false, cree_a: 1000, reprise: false,
        }
    }

    #[test]
    fn gardee_scellee_puis_oubliee() {
        let d = tempfile::tempdir().unwrap();
        assert!(!garder(d.path(), &ordre()) && lire(d.path()).is_none(), "sans notre marque, rien ne s'ecrit");
        fs::write(d.path().join(MARQUE), "").unwrap();
        assert!(garder(d.path(), &ordre()));
        let (o, age) = lire(d.path()).unwrap();
        assert!(o == ordre() && age < 5);
        let brut = fs::read(d.path().join(NOM)).unwrap();
        assert!(!brut.windows(6).any(|w| w == b"SECRET"), "le code ne se lit pas dans le fichier");
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 2, "la marque et la reprise, rien d'autre");
        oublier(d.path());
        assert!(lire(d.path()).is_none());
        oublier(d.path());
    }

    #[test]
    fn vieille_ou_abimee_elle_ne_dit_rien() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join(MARQUE), "").unwrap();
        assert!(garder(d.path(), &ordre()));
        let f = d.path().join(NOM);
        let vieillir = |s: u64| File::options().write(true).open(&f).unwrap().set_modified(SystemTime::now() - Duration::from_secs(s)).unwrap();
        vieillir(VALABLE - 60);
        assert!(lire(d.path()).unwrap().1 >= VALABLE - 61);
        vieillir(VALABLE + 60);
        assert!(lire(d.path()).is_none());
        vivre(d.path());
        assert!(lire(d.path()).unwrap().1 < 5);
        let mut o = fs::read(&f).unwrap();
        let n = o.len() / 2;
        o[n] ^= 1;
        fs::write(&f, &o).unwrap();
        assert!(lire(d.path()).is_none());
        fs::write(&f, b"").unwrap();
        assert!(lire(d.path()).is_none());
    }
}
