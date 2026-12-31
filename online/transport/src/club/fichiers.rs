// SPDX-License-Identifier: GPL-3.0-or-later
//! La passerelle entre le launcher et le jeu : quelques fichiers du dossier privé de HNH Online, que ce compte Windows est seul à ouvrir.
//! Un verrou tenu dit « je suis là » : Windows le rend tout seul si le programme s'arrête, même d'un coup. L'état s'écrit à côté puis se
//! renomme ; une demande est un petit fichier, lu une fois puis effacé.

use super::cahier::Invitation;
use hnh_contrat::JoueurId;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::io::{Read, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, SystemTime};

const TAILLE_MAX: u64 = 512 * 1024;
/// Une demande que personne n'a prise : le programme en face est parti.
const PERIMEE: Duration = Duration::from_secs(12);
/// Celle qui attend l'ouverture du jeu : il lui faut le temps de démarrer.
pub const PATIENTE: Duration = Duration::from_secs(900);
const DEMANDES_MAX: usize = 32;

/// Le dossier de HNH Online : local, entier, à notre marque, et sans un seul raccourci sur le chemin.
pub fn racine_sure(p: &Path) -> bool {
    let local = matches!(p.components().next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_)));
    let sans_detour = !p.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir));
    let vrai = |d: &Path| fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0);
    local && p.is_absolute() && sans_detour && p.ancestors().all(vrai) && p.join(crate::ordre::MARQUE).is_file()
}

pub struct Verrou(#[allow(dead_code)] File);

pub fn prendre(chemin: &Path) -> Option<Verrou> {
    let f = File::options().create(true).write(true).truncate(false).open(chemin).ok()?;
    // `occupe` le tient un instant pour regarder : ce n'est pas quelqu'un.
    for _ in 0..20 {
        match f.try_lock() {
            Ok(()) => return Some(Verrou(f)),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
            Err(TryLockError::Error(_)) => return None,
        }
    }
    None
}
pub fn occupe(chemin: &Path) -> bool {
    File::options().write(true).open(chemin).is_ok_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock)))
}

pub fn lire<T: DeserializeOwned>(chemin: &Path) -> Option<T> {
    serde_json::from_slice(&octets(chemin)?).ok()
}
pub fn octets(chemin: &Path) -> Option<Vec<u8>> {
    let mut o = Vec::new();
    File::open(chemin).ok()?.take(TAILLE_MAX + 1).read_to_end(&mut o).ok()?;
    (o.len() as u64 <= TAILLE_MAX).then_some(o)
}
pub fn poser(chemin: &Path, o: &[u8]) -> bool {
    static N: AtomicU32 = AtomicU32::new(0);
    let neuf = chemin.with_extension(format!("{}-{}.neuf", std::process::id(), N.fetch_add(1, SeqCst)));
    let fait = File::create(&neuf).and_then(|mut f| f.write_all(o)).and_then(|()| fs::rename(&neuf, chemin)).is_ok();
    if !fait {
        let _ = fs::remove_file(&neuf);
    }
    fait
}
pub fn ecrire(chemin: &Path, v: &impl Serialize) -> bool {
    serde_json::to_vec(v).is_ok_and(|o| poser(chemin, &o))
}
/// Pour savoir s'il a changé, sans le lire.
pub fn marque(chemin: &Path) -> Option<(SystemTime, u64)> {
    fs::metadata(chemin).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

#[derive(Serialize, Deserialize)]
struct Pli {
    /// Secondes où la demande vaut encore.
    vaut: u64,
    quoi: Value,
}

/// Une demande à l'autre programme. Rend son fichier : disparu, elle est prise.
pub fn envoyer(boite: &Path, quoi: Value, vaut: Option<Duration>) -> Option<PathBuf> {
    static N: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(boite).ok()?;
    let ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis();
    let f = boite.join(format!("{ms:016}-{}-{:010}.json", std::process::id(), N.fetch_add(1, SeqCst)));
    ecrire(&f, &Pli { vaut: vaut.unwrap_or(PERIMEE).as_secs(), quoi }).then_some(f)
}
/// Celles qui attendent, dans l'ordre. Les trop vieilles s'effacent sans être lues.
pub fn recevoir(boite: &Path) -> Vec<Value> {
    let Ok(dossier) = fs::read_dir(boite) else { return Vec::new() };
    let mut l: Vec<_> = dossier.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    l.sort();
    l.into_iter().take(DEMANDES_MAX).filter_map(|p| {
        let age = fs::metadata(&p).ok()?.modified().ok()?.elapsed().unwrap_or_default();
        let pli = lire::<Pli>(&p);
        fs::remove_file(&p).ok()?;
        pli.filter(|p| age.as_secs() <= p.vaut).map(|p| p.quoi)
    }).collect()
}

/// Ce que le Club retient d'un soir à l'autre. Un seul programme l'écrit : celui qui tient la ligne.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Souvenirs {
    pub cache: bool,
    pub vus: BTreeMap<JoueurId, u64>,
    pub ecartes: Vec<JoueurId>,
    pub demandes: Vec<JoueurId>,
    pub rencontres: Vec<(JoueurId, String)>,
    pub invitations: Vec<Invitation>,
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;

    #[test]
    fn un_verrou_dit_qui_est_la() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("jeu.verrou");
        assert!(!occupe(&f), "personne n'est encore venu");
        let v = prendre(&f).unwrap();
        assert!(occupe(&f) && prendre(&f).is_none(), "un seul à la fois");
        drop(v);
        assert!(!occupe(&f) && prendre(&f).is_some());
    }

    /// Lues dans l'ordre de leurs noms : la dixième d'une même milliseconde ne passe pas devant la neuvième.
    #[test]
    fn les_demandes_gardent_leur_ordre() {
        let d = tempfile::tempdir().unwrap();
        let noms: Vec<_> = (0..1_100).map(|_| envoyer(d.path(), json!({"k": "x"}), None).unwrap()).collect();
        assert_eq!(noms.windows(2).find(|n| n[0] > n[1]), None);
    }

    #[test]
    fn une_demande_se_lit_une_fois_et_vieillit() {
        let d = tempfile::tempdir().unwrap();
        let boite = d.path().join("vers-jeu");
        assert!(recevoir(&boite).is_empty());
        let a = envoyer(&boite, json!({"k": "un"}), None).unwrap();
        envoyer(&boite, json!({"k": "deux"}), None).unwrap();
        fs::write(boite.join("x.json"), "pas une demande").unwrap();
        assert_eq!(recevoir(&boite), [json!({"k": "un"}), json!({"k": "deux"})]);
        assert!(!a.exists() && recevoir(&boite).is_empty());
        let vieille = envoyer(&boite, json!({"k": "trois"}), None).unwrap();
        File::options().write(true).open(&vieille).unwrap().set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
        assert!(recevoir(&boite).is_empty() && !vieille.exists(), "trop vieille : effacée, jamais suivie");
        let attend = envoyer(&boite, json!({"k": "quatre"}), Some(PATIENTE)).unwrap();
        File::options().write(true).open(&attend).unwrap().set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
        assert_eq!(recevoir(&boite), [json!({"k": "quatre"})]);
    }

    #[test]
    fn la_racine_est_a_nous_ou_rien() {
        let d = tempfile::tempdir().unwrap();
        let vrai = fs::canonicalize(d.path()).unwrap();
        let vrai = PathBuf::from(vrai.to_str().unwrap().trim_start_matches(r"\\?\"));
        assert!(!racine_sure(&vrai), "sans la marque");
        fs::write(vrai.join(crate::ordre::MARQUE), "").unwrap();
        assert!(racine_sure(&vrai));
        for faux in [Path::new(""), Path::new("ici"), Path::new(r"\\serveur\partage"), &vrai.join("..").join(vrai.file_name().unwrap()), &vrai.join("absent")] {
            assert!(!racine_sure(faux), "{faux:?}");
        }
    }
}
