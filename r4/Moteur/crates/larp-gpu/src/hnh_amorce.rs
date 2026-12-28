//! Essai HNH (jamais dans le moteur) : les shaders du jeu deja traduits par un
//! autre de nos builds sont-ils repris par ce moteur ? Rien n'est traduit ni
//! ecrit : chaque programme de la liste du jeu est seulement cherche.
//!
//! `larp_gpu-xxxx.exe hnh_amorce::reprise --exact --ignored --nocapture`, avec
//! HNH_AMORCE=<copie d'un cache : shaders\ et pipelines\created-shaders.bin>.
use std::io::{BufReader, Read};

#[test]
#[ignore = "demande la vraie carte et la copie d'un cache (HNH_AMORCE)"]
fn reprise() {
    let dir = std::path::PathBuf::from(std::env::var_os("HNH_AMORCE").expect("HNH_AMORCE"));
    crate::shader_cache::prepare_host_for_cache().expect("carte");
    crate::shader_cache::use_shader_cache(dir.join("shaders"));
    let mut f = BufReader::new(
        std::fs::File::open(dir.join("pipelines").join("created-shaders.bin")).unwrap(),
    );
    let mut tag = [0; 8];
    f.read_exact(&mut tag).unwrap();
    assert_eq!(&tag, b"VICPSHD1");
    let (mut tous, mut base, mut simple, mut absents) = (0u32, 0u32, 0u32, 0u32);
    let mut len = [0; 4];
    while f.read_exact(&mut len).is_ok() {
        let mut c = vec![0; u32::from_le_bytes(len) as usize];
        if f.read_exact(&mut c).is_err() {
            break;
        }
        if c.is_empty() {
            continue;
        }
        tous += 1;
        if crate::shader_cache::cached_dxil(&c, false).is_some() {
            base += 1;
        } else if crate::shader_cache::cached_dxil_variant(&c, false, true).is_some() {
            simple += 1;
        } else {
            absents += 1;
        }
    }
    println!("REPRISE;{tous};{base};{simple};{absents}");
    assert!(tous > 1000, "liste trop courte : {tous}");
}
