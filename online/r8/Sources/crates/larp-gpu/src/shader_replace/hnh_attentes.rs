//! HNH : deux essais contre les ombres de lampes en carrés (`LARP_HNH_OMBRES_LAMPES`, coupé par défaut).
//!
//! `1`, les attentes. Quatre des programmes remplacés tracent un rayon pour un, deux, quatre ou huit points, puis décident
//! par carreau de 8 points de côté s'il est tout éclairé ou tout à l'ombre : une seule valeur pour ses 64 points, sinon une
//! place pour leur détail. Le plus petit et le plus grand résultat du carreau passent par la mémoire du groupe, écrite et
//! relue sans attendre. Sur la console les 32 points d'un groupe avancent toujours ensemble ; Direct3D 12 ne le promet pas,
//! et un point en avance verrait un carreau uni là où il ne l'est pas : un carré de lumière au bord d'une silhouette.
//!
//! Le dossier `hnh-attentes`, dans celui des remplacements, donne les mêmes programmes où tout le groupe s'attend avant
//! chaque relecture. Que cette course ait lieu sur une vraie carte n'est pas démontré : le banc est `hnh_lampes_tests`.
//!
//! `2`, les mêmes attentes et la visibilité rangée droite. Un carreau uni range sa visibilité v, un carreau détaillé la
//! racine de v point par point ; l'éclairage lit les deux de la même façon, octet / 255. À ombre égale, un carreau détaillé
//! est donc plus clair que son voisin uni ; et un point éclairé une fois puis à l'ombre s'y arrête à un dixième de la lampe,
//! bloqué par les arrondis. Le dossier `hnh-droites` donne les sept programmes qui rangent et relisent ces points, sans
//! racine ni carré, et l'ombre pleine y revient à 0 ; ils se relisent l'un l'autre, donc tous ou aucun. Les deux programmes
//! traduits qui y écrivent aussi, sans rien relire (e6ac855a4cddb16d, eb9a057a81d18c42 : `emit/by_hash/code.rs`), gardent la
//! racine : leurs demi-ombres restent trop claires. Les deux lissages y corrigent aussi un défaut du jeu que le rangement de la
//! base aggrave : un point sans passé y reçoit la somme de neuf visibilités au lieu de leur moyenne, ce qui déborde de l'octet
//! et met la lampe à fond sur tout un groupe de 16 points sur 8, au bord de ce qui bouge. Reproduit hors du jeu, sur une ombre
//! inventée ; que les carrés vus en jeu viennent de là n'est pas démontré.
//!
//! Les fichiers sont fabriqués à la construction (`apps/larp/build_support/hnh_attentes.rs`). Un fichier absent ou qui ne va
//! pas laisse le programme d'origine, et le journal le dit. Sans l'interrupteur, rien n'est lu ni changé.

use std::collections::HashMap;
use std::path::Path;

use super::{File, ReplacementHash, ReplacementKey, load_file};

/// Une version des programmes : son dossier dans celui des remplacements, et si elle n'a de sens qu'entière.
struct Version {
    dossier: &'static str,
    programmes: &'static [ReplacementKey],
    entiere: bool,
}

/// `1` : un rayon pour quatre points, pour huit, pour deux, et le nombre choisi point par point.
static ATTENTES: Version = Version {
    dossier: "hnh-attentes",
    programmes: &[
        (ReplacementHash(0x0e64_f14f_ae06_0d04), "compute"),
        (ReplacementHash(0x96cc_b14e_f981_fd85), "compute"),
        (ReplacementHash(0x002e_93a6_cc2a_a355), "compute"),
        (ReplacementHash(0xdbdb_f362_9872_7135), "compute"),
    ],
    entiere: false,
};

/// `2` : les mêmes, un rayon par point, et les deux lissages.
static DROITES: Version = Version {
    dossier: "hnh-droites",
    programmes: &[
        (ReplacementHash(0x0e64_f14f_ae06_0d04), "compute"),
        (ReplacementHash(0x96cc_b14e_f981_fd85), "compute"),
        (ReplacementHash(0x002e_93a6_cc2a_a355), "compute"),
        (ReplacementHash(0xdbdb_f362_9872_7135), "compute"),
        (ReplacementHash(0x07c9_3bfb_77fe_cebb), "compute"),
        (ReplacementHash(0xb1eb_5db3_61c1_0621), "compute"),
        (ReplacementHash(0xc078_2359_1d4c_66c0), "compute"),
    ],
    entiere: true,
};

fn demandee() -> Option<&'static Version> {
    match std::env::var("LARP_HNH_OMBRES_LAMPES").ok()?.trim() {
        "1" => Some(&ATTENTES),
        "2" => Some(&DROITES),
        _ => None,
    }
}

/// À la lecture du dossier `dir` des remplacements, une fois ses fichiers contrôlés : met la version demandée, s'il y en a
/// une, à la place des programmes d'origine.
pub(super) fn poser(dir: &Path, bundled: bool, files: &mut HashMap<ReplacementKey, File>) {
    if let Some(demandee) = demandee() {
        prendre(demandee, dir, bundled, files);
    }
}

/// Combien de programmes sont passés à cette version.
fn prendre(voulue: &Version, dir: &Path, bundled: bool, files: &mut HashMap<ReplacementKey, File>) -> usize {
    let dossier = dir.join(voulue.dossier);
    let mut faites = Vec::new();
    for &key in voulue.programmes {
        let path = dossier.join(format!("{}.{}.dxil", key.0, key.1));
        let faite = match files.get(&key) {
            Some(base) => version(base, &path, bundled),
            None => Err("le programme d'origine n'est pas dans le dossier".to_owned()),
        };
        match faite {
            Ok(faite) => faites.push((key, faite)),
            Err(why) => {
                tracing::warn!(file = %path.display(), "HNH, ombres des lampes : version refusée : {why}");
            }
        }
    }
    if voulue.entiere && faites.len() < voulue.programmes.len() {
        faites.clear();
    }
    let prises = faites.len();
    files.extend(faites);
    tracing::info!(
        dossier = %dossier.display(),
        prises,
        sur = voulue.programmes.len(),
        "HNH, ombres des lampes : programmes pris dans ce dossier (LARP_HNH_OMBRES_LAMPES)"
    );
    prises
}

/// Le programme de `path` à la place de `base`, avec les déclarations de vues et l'interface de celui-ci.
fn version(base: &File, path: &Path, bundled: bool) -> Result<File, String> {
    let (_, mut avec) = load_file(path, bundled)?;
    if avec.bytes == base.bytes {
        return Err("c'est le programme d'origine".to_owned());
    }
    let liens = |f: &File| -> Vec<(u32, u32, u32, u32, Option<u32>)> {
        f.bindings.iter().map(|b| (b.kind, b.space, b.lower, b.upper, b.resource_kind)).collect()
    };
    if liens(&avec) != liens(base) {
        return Err("il ne lit pas les mêmes ressources que le programme d'origine".to_owned());
    }
    avec.views.clone_from(&base.views);
    avec.heap = base.heap;
    avec.interface.clone_from(&base.interface);
    avec.validate_sidecars(bundled)?;
    Ok(avec)
}

#[cfg(test)]
mod tests {
    use super::super::{Binding, Interface, KIND_STRUCTURE, ROOT_CBV_SPACE, Replacements, View, read};
    use super::*;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    /// Un programme d'essai : une constante, un tampon, la structure de rayons, comme les quatre vrais.
    fn programme(key: ReplacementKey, octet: u8) -> File {
        let lien = |kind, lower, resource_kind| Binding { kind, space: ROOT_CBV_SPACE, lower, upper: lower, resource_kind };
        File {
            path: PathBuf::from(format!("{}.{}.dxil", key.0, key.1)),
            bytes: vec![octet],
            digest_set: false,
            bindings: vec![lien(4, 252, Some(11)), lien(4, 248, Some(KIND_STRUCTURE))],
            views: vec![View { k: 0, slot: 1, dword: 24, positions: false }],
            heap: true,
            cbvs: Vec::new(),
            srvs: Vec::new(),
            srv_shift_dword: None,
            tsrvs: Vec::new(),
            tsrv_shift_dword: None,
            tuavs: Vec::new(),
            interface: Some(Interface { group_base: Some(7), strides: true, samplers: Vec::new() }),
        }
    }

    /// Un dossier sans la version, ou avec des fichiers qui n'en sont pas, laisse chaque programme tel quel.
    #[test]
    fn sans_les_versions_les_programmes_dorigine_restent() {
        let dir = std::env::temp_dir().join(format!("hnh-attentes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut files: HashMap<ReplacementKey, File> = DROITES.programmes.iter().map(|&k| (k, programme(k, 1))).collect();
        let autre = (ReplacementHash(42), "compute");
        files.insert(autre, programme(autre, 2));
        let identite = |files: HashMap<ReplacementKey, File>| {
            let r = Replacements { files, shadow_od: OnceLock::new() };
            (r.identity(false), r.files)
        };
        let (avant, mut files) = identite(files);
        for voulue in [&ATTENTES, &DROITES] {
            assert_eq!(prendre(voulue, &dir, true, &mut files), 0);
            let dossier = dir.join(voulue.dossier);
            std::fs::create_dir_all(&dossier).unwrap();
            for (hash, stage) in voulue.programmes {
                std::fs::write(dossier.join(format!("{hash}.{stage}.dxil")), b"DXBC, coupe trop court").unwrap();
            }
            assert_eq!(prendre(voulue, &dir, true, &mut files), 0);
        }
        let (apres, files) = identite(files);
        assert_eq!(avant, apres);
        assert_eq!(files.len(), 8);
        assert!(DROITES.programmes.iter().all(|k| files[k].bytes == [1] && files[k].interface.is_some()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Les vrais fichiers d'un dossier de remplacements déjà construit : chaque version est prise entière, tout le reste est le
    /// même, et l'identité du manifeste change (les programmes préparés avec les unes ne servent pas aux autres).
    #[test]
    #[ignore = "HNH : demande HNH_ATTENTES, un dossier de remplacements avec ses hnh-attentes et hnh-droites"]
    fn les_versions_dun_vrai_dossier_sont_prises() {
        let dir = PathBuf::from(std::env::var_os("HNH_ATTENTES").expect("HNH_ATTENTES"));
        let sans = read(&dir, true).unwrap();
        for voulue in [&ATTENTES, &DROITES] {
            let mut avec = read(&dir, true).unwrap();
            assert_eq!(prendre(voulue, &dir, true, &mut avec.files), voulue.programmes.len());
            assert_eq!(sans.files.len(), avec.files.len());
            for (key, base) in &sans.files {
                let pris = &avec.files[key];
                assert_eq!(pris.bytes != base.bytes, voulue.programmes.contains(key), "{}", key.0);
                assert_eq!((&pris.views, pris.heap, pris.interface.is_some()), (&base.views, base.heap, base.interface.is_some()));
            }
            assert_ne!(sans.identity(false), avec.identity(false));
        }
    }
}
