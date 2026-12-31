//! HNH 1.17, 31 déc. 2026 : ce que le moteur faisait quand le jeu s'est arrêté net.
//!
//! Un arrêt volontaire du pilote (0xC0000409) ne passe par aucun de nos gestionnaires : ni ligne au journal, ni copie de la
//! mémoire. Et le journal ne donne la mémoire que toutes les 900 images. `LARP_HNH_TEMOIN=<fichier>` (coupé d'office) : dix fois
//! par seconde, le fil qui surveille les gels ([`crate::stall`]) réécrit une ligne de ce fichier : l'image, la mémoire de la
//! carte et du PC, les programmes en fabrication, et ce que nos fils ont noté faire. Windows garde ce qui est écrit, même si le
//! jeu s'arrête l'instant d'après.
//!
//! Le fichier ne grandit pas : [`FINES`] lignes au dixième de seconde, puis [`LENTES`] à la seconde, de [`LARGEUR`] octets,
//! réécrites en rond. La ligne au plus grand `t` est la dernière. Des nombres et des noms d'étapes ([`Doing`]) : ni nom, ni lieu,
//! ni code. Rien n'est écrit par les fils du jeu, et rien n'attend ce fichier.

use std::fmt::Write as _;
use std::fs::File;
use std::os::windows::fs::FileExt;
use std::path::Path;

use crate::stall::{Doing, THINGS};

const LARGEUR: usize = 384;
/// Les trois dernières secondes, à dix lignes par seconde.
const FINES: u64 = 32;
/// La minute et demie d'avant, à une ligne par seconde.
const LENTES: u64 = 96;
/// Tours par seconde.
const TOURS: u64 = 10;

/// Ce que dit une ligne ; les mémoires en Mio.
struct Etat {
    t_ms: u64,
    image: u64,
    carte: u64,
    budget: u64,
    reserve: u64,
    vive: u64,
    pression: u32,
    programmes: u64,
    attendent: u64,
    fils: [u32; THINGS],
}

impl Etat {
    fn ligne(&self) -> [u8; LARGEUR] {
        let mut texte = format!(
            "t={} image={} carte_mo={} budget_mo={} reserve_mo={} vive_mo={} pression={} programmes={} attendent={} fils=",
            self.t_ms, self.image, self.carte, self.budget, self.reserve, self.vive, self.pression, self.programmes, self.attendent
        );
        for (i, &n) in self.fils.iter().enumerate() {
            let quoi = Doing::from(i as u32);
            if n != 0 && !matches!(quoi, Doing::Nothing | Doing::Idle) {
                let _ = write!(texte, "{quoi:?}:{n},");
            }
        }
        let mut ligne = [b' '; LARGEUR];
        let n = texte.len().min(LARGEUR - 1);
        ligne[..n].copy_from_slice(&texte.as_bytes()[..n]);
        ligne[LARGEUR - 1] = b'\n';
        ligne
    }
}

/// Les places de la ligne du tour `n` : toujours parmi les fines, et une fois par seconde aussi parmi les lentes.
fn places(n: u64) -> [Option<u64>; 2] {
    [Some(n % FINES), n.is_multiple_of(TOURS).then(|| FINES + n / TOURS % LENTES)]
}

pub(crate) struct Temoin {
    fichier: File,
    tours: u64,
    /// Ce que la carte tient et son budget, relus une fois par seconde.
    carte: [u64; 2],
}

impl Temoin {
    /// `None` : rien n'est demandé, ou le fichier ne s'ouvre pas.
    pub(crate) fn ouvrir() -> Option<Self> {
        let chemin = std::env::var_os("LARP_HNH_TEMOIN").filter(|v| !v.is_empty())?;
        match Self::dans(chemin.as_ref()) {
            Ok(temoin) => Some(temoin),
            Err(error) => {
                tracing::warn!(%error, "témoin d'arrêt (HNH, LARP_HNH_TEMOIN) : le fichier ne s'ouvre pas, rien n'est noté");
                None
            }
        }
    }

    fn dans(chemin: &Path) -> std::io::Result<Self> {
        let fichier = File::create(chemin)?;
        fichier.set_len((FINES + LENTES) * LARGEUR as u64)?;
        Ok(Self { fichier, tours: 0, carte: [0; 2] })
    }

    /// Un tour du fil qui surveille les gels.
    pub(crate) fn tour(&mut self, t_ms: u64, image: u64) {
        if self.tours.is_multiple_of(TOURS)
            && let Some([budget, pris, ..]) = crate::host::host().and_then(|h| h.video_memory())
        {
            self.carte = [pris >> 20, budget >> 20];
        }
        let (reserve, vive) = crate::pipeline::avail_memory_headroom().unwrap_or_default();
        let [_, _, programmes, attendent] = crate::pipeline::host_counts();
        let mut fils = [0; THINGS];
        for (_, quoi) in crate::stall::en_cours() {
            fils[quoi as usize] += 1;
        }
        self.ecrire(&Etat {
            t_ms,
            image,
            carte: self.carte[0],
            budget: self.carte[1],
            reserve: reserve >> 20,
            vive: vive >> 20,
            pression: crate::cardmem::pressure_level(),
            programmes,
            attendent,
            fils,
        });
    }

    fn ecrire(&mut self, etat: &Etat) {
        let ligne = etat.ligne();
        for place in places(self.tours).into_iter().flatten() {
            // Un disque plein ou un fichier retiré : le jeu continue sans témoin.
            let _ = self.fichier.seek_write(&ligne, place * LARGEUR as u64);
        }
        self.tours += 1;
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    const FICHIER: &str = "HNH_ESSAI_TEMOIN";

    fn etat(t: u64) -> Etat {
        let mut fils = [0; THINGS];
        fils[Doing::Idle as usize] = 9;
        fils[Doing::Sending as usize] = 1;
        fils[Doing::Making as usize] = 2;
        Etat { t_ms: t * 100, image: t * 3, carte: 6_890, budget: 7_120, reserve: 40_000 - t * 20, vive: 922, pression: 2, programmes: 1, attendent: 4, fils }
    }

    /// Comme le lira le launcher : les lignes qui commencent par `t=`, dans l'ordre du temps.
    fn relire(chemin: &Path) -> Vec<(u64, String)> {
        let octets = std::fs::read(chemin).unwrap();
        assert_eq!(octets.len(), (FINES + LENTES) as usize * LARGEUR);
        let mut lignes: Vec<(u64, String)> = octets
            .chunks(LARGEUR)
            .filter(|l| l.starts_with(b"t="))
            .map(|l| {
                let texte = std::str::from_utf8(l).unwrap().trim_end().to_owned();
                (texte[2..].split(' ').next().unwrap().parse().unwrap(), texte)
            })
            .collect();
        lignes.sort();
        lignes
    }

    /// Le jeu de l'essai d'après : il écrit, puis s'arrête sans rien fermer, avec le code de l'ami. Seul, il ne fait rien.
    #[test]
    fn l_enfant_qui_s_arrete_net() {
        let Some(chemin) = std::env::var_os(FICHIER) else { return };
        let mut temoin = Temoin::dans(chemin.as_ref()).unwrap();
        for t in 1..=1_234 {
            temoin.ecrire(&etat(t));
        }
        // SAFETY: notre propre programme, arrêté sur place : ni fermeture, ni ligne vidée, comme un arrêt dans le pilote.
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
            TerminateProcess(GetCurrentProcess(), 0xC000_0409);
        }
    }

    #[test]
    fn la_derniere_ligne_survit_a_un_arret_net() {
        let chemin = std::env::temp_dir().join(format!("larp-hnh-temoin-{}.txt", std::process::id()));
        let fin = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["hnh_temoin::essais::l_enfant_qui_s_arrete_net", "--exact", "--nocapture"])
            .env(FICHIER, &chemin)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert_eq!(fin.code(), Some(0xC000_0409_u32 as i32), "l'enfant s'arrête comme le jeu de l'ami");
        let lignes = relire(&chemin);
        let _ = std::fs::remove_file(&chemin);
        let (dernier, texte) = lignes.last().unwrap();
        assert_eq!(*dernier, 123_400);
        assert_eq!(
            texte,
            "t=123400 image=3702 carte_mo=6890 budget_mo=7120 reserve_mo=15320 vive_mo=922 pression=2 programmes=1 attendent=4 \
             fils=Making:2,Sending:1,"
        );
        // Les trois dernières secondes au dixième, et la minute et demie d'avant à la seconde.
        assert!((dernier - 3_100..=*dernier).step_by(100).all(|t| lignes.iter().any(|l| l.0 == t)));
        assert!((0..=95).all(|s| lignes.iter().any(|l| l.0 == 123_100 - s * 1_000)));
    }

    /// Toutes les étapes à la fois : la ligne est coupée, jamais plus longue que sa place.
    #[test]
    fn une_ligne_tient_dans_sa_place() {
        let plein = Etat { t_ms: u64::MAX, image: u64::MAX, fils: [255; THINGS], ..etat(1) };
        let ligne = plein.ligne();
        assert_eq!((ligne[LARGEUR - 1], ligne.iter().filter(|&&o| o == b'\n').count()), (b'\n', 1));
        assert!(ligne.is_ascii());
        assert_eq!(places(0), [Some(0), Some(FINES)]);
        assert_eq!(places(7), [Some(7), None]);
        assert!((0..5_000).flat_map(places).flatten().all(|p| p < FINES + LENTES));
    }
}
