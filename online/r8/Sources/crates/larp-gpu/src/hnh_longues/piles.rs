//! HNH, 29 déc. 2026 : où en sont les fils PENDANT une image trop longue (`LARP_HNH_LONGUES_PILES=1`, coupé par
//! défaut ; il faut aussi `LARP_HNH_LONGUES`).
//!
//! Les pires gels de la partie du 29 décembre (141 à 542 ms) sont dans la simulation du jeu. Nos montres ne disent que ce
//! que NOS fils attendent, et une image ne se juge longue qu'une fois finie : on sait qui l'a tenue, pas pourquoi.
//!
//! Ici, le fil des images longues, qui se réveille déjà chaque milliseconde, regarde depuis quand l'image en cours dure.
//! Passé une fois et demie l'habitude (et 8 ms de plus), il regarde où sont la simulation, le fil qui présente, notre fil
//! d'envoi et les [`AU_TRAVAIL`] fils qui ont le plus travaillé depuis qu'elle a commencé, puis recommence toutes les 4 ms,
//! de moins en moins souvent. Quand l'image finit, ses regards vont dans `<longues>-piles.csv`.
//!
//! Regarder un fil l'arrête quelques microsecondes ([`crate::hnh_chemin::regard`]) : jamais dans une image ordinaire, où ce
//! module ne coûte qu'une soustraction par milliseconde sur un cœur économe. Le fichier ne reçoit que des adresses et des
//! noms de fils, et reste sur ce PC.

use std::fmt::Write as _;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use super::{Suivi, Suivi1};
use crate::hnh_chemin::cycles_de;
use crate::hnh_chemin::regard::{self, Code, Fiche, Poignee, Vu};

const ENTETE: &str = "image,mur_ms,duree_us,mediane_us,depuis_us,tid,nom,ou,chez_nous,dans_le_jeu\n";
/// Les fils regardés en plus des trois qui font l'image : ceux qui ont pris au moins une milliseconde de processeur.
const AU_TRAVAIL: usize = 6;
/// Les endroits gardés d'une pile, pour nous et pour le jeu.
const A_NOUS: usize = 8;
const AU_JEU: usize = 16;
/// Les regards d'une image, et les lignes d'une partie (moins de 25 Mo).
const REGARDS: usize = 48;
const LE_PLUS: usize = 120_000;

/// Le fil du jeu qui présente les images.
static PRESENTE: AtomicU32 = AtomicU32::new(0);

pub(super) fn presente() -> u32 {
    PRESENTE.load(Relaxed)
}

/// Le fil courant présente. Quand c'est le nôtre, à la place du jeu, celui du jeu s'est déjà dit ([`super::fil_du_jeu`]).
pub(super) fn je_presente() {
    if std::thread::current().name() == Some("larp-submit-ahead") {
        return;
    }
    // SAFETY: sans condition.
    let moi = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    if PRESENTE.load(Relaxed) != moi {
        PRESENTE.store(moi, Relaxed);
    }
}

/// Passé ce temps (µs), l'image en cours est trop longue.
fn trop(mediane: u64) -> u64 {
    (mediane * 3 / 2).max(mediane + 8_000)
}

/// Le temps jusqu'au regard suivant (µs), après `deja` regards : 48 couvrent plus de 700 ms.
fn attendre(deja: usize) -> u64 {
    match deja {
        0..16 => 4_000,
        16..32 => 8_000,
        _ => 32_000,
    }
}

struct Regarde {
    tid: u32,
    nom: String,
    poignee: Poignee,
}

struct Prise {
    depuis: u64,
    fil: usize,
    adresse: usize,
    nous: Vec<usize>,
    jeu: Vec<usize>,
}

pub(super) struct Piles<S: Write> {
    sortie: S,
    /// Pour l'image en cours.
    fils: Vec<Regarde>,
    prises: Vec<Prise>,
    regards: usize,
    prochain: u64,
    /// Pour la partie.
    ecrites: usize,
    fiche: Box<Fiche>,
    vu: Box<Vu>,
    modules: Vec<(usize, usize, String)>,
}

/// `<longues>-piles.csv`, si on le demande.
pub(super) fn demander(longues: &str) -> Option<Piles<std::io::BufWriter<std::fs::File>>> {
    Piles::neuves(super::a_cote(longues, "piles", "LARP_HNH_LONGUES_PILES")?).ok()
}

impl<S: Write> Piles<S> {
    fn neuves(mut sortie: S) -> std::io::Result<Self> {
        sortie.write_all(ENTETE.as_bytes())?;
        Ok(Self {
            sortie,
            fils: Vec::new(),
            prises: Vec::new(),
            regards: 0,
            prochain: 0,
            ecrites: 0,
            fiche: Box::new(Fiche::vide()),
            vu: Box::new(Vu::vide()),
            modules: Vec::new(),
        })
    }

    /// L'image en cours dure depuis `depuis` µs ; `mediane` : l'habitude.
    pub(super) fn tour(&mut self, suivi: &Suivi, depuis: u64, mediane: Option<u64>) {
        let Some(mediane) = mediane else { return };
        if depuis <= trop(mediane) || depuis < self.prochain || self.regards == REGARDS || self.ecrites >= LE_PLUS {
            return;
        }
        if self.regards == 0 {
            self.fils = choisir(&suivi.fils);
        }
        self.regarder(depuis, crate::hnh_chemin::jeu(), regard::nous());
        self.prochain = depuis + attendre(self.regards);
    }

    fn regarder(&mut self, depuis: u64, jeu: Code, nous: Code) {
        self.regards += 1;
        for (k, f) in self.fils.iter().enumerate() {
            if !f.poignee.regarder(|_| regard::MOTS_LUS, &mut self.fiche, &mut self.vu) {
                continue;
            }
            // Le fil est reparti : ici on peut réserver.
            let pile = self.vu.pile();
            let chez_nous = pile.iter().filter_map(|&m| regard::endroit(nous, m)).filter(|&d| regard::suit_un_appel(nous.0, d));
            self.prises.push(Prise {
                depuis,
                fil: k,
                adresse: self.vu.adresse(),
                nous: chez_nous.take(A_NOUS).collect(),
                // La lecture vérifie ceux qui suivent un appel.
                jeu: pile.iter().filter_map(|&m| regard::endroit(jeu, m)).take(AU_JEU).collect(),
            });
        }
    }

    /// L'image `numero` a fini, après `duree` µs : ses regards sont écrits.
    pub(super) fn finie(&mut self, numero: u64, duree: u64, mediane: Option<u64>) -> std::io::Result<()> {
        (self.regards, self.prochain) = (0, 0);
        let (fils, prises) = (std::mem::take(&mut self.fils), std::mem::take(&mut self.prises));
        if prises.is_empty() {
            return Ok(());
        }
        let jeu = crate::hnh_chemin::jeu();
        let mur = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let mut texte = String::new();
        for p in prises {
            let f = &fils[p.fil];
            let ou = nommer(&mut self.modules, jeu, p.adresse);
            let _ = write!(texte, "{numero},{mur},{duree},{},{},{},{},{ou},", mediane.unwrap_or(0), p.depuis, f.tid, f.nom);
            let ligne = |v: &[usize]| v.iter().map(|d| format!("{d:x}")).collect::<Vec<_>>().join(" ");
            let _ = writeln!(texte, "{},{}", ligne(&p.nous), ligne(&p.jeu));
            self.ecrites += 1;
        }
        self.sortie.write_all(texte.as_bytes())?;
        self.sortie.flush()
    }
}

/// La simulation, le fil qui présente et notre fil d'envoi, puis ceux qui ont le plus travaillé depuis le dernier relevé.
fn choisir(fils: &[Suivi1]) -> Vec<Regarde> {
    let presente = presente();
    let fait_l_image = |f: &Suivi1| f.fil.tid == presente || matches!(f.nom.as_str(), "title-main" | "larp-submit-ahead");
    let mut au_travail: Vec<(u64, &Suivi1)> = fils
        .iter()
        .filter(|f| !fait_l_image(f) && !f.nom.starts_with("hnh-"))
        // SAFETY: une poignée ouverte avec le droit de lecture.
        .map(|f| (unsafe { cycles_de(f.fil.poignee as _) }.saturating_sub(f.compteur.avant), f))
        // Une milliseconde à 3,2 GHz.
        .filter(|(pris, _)| *pris >= 3_200_000)
        .collect();
    au_travail.sort_by_key(|(pris, _)| std::cmp::Reverse(*pris));
    let choisis = fils.iter().filter(|f| fait_l_image(f)).chain(au_travail.into_iter().take(AU_TRAVAIL).map(|(_, f)| f));
    // SAFETY: sans condition.
    let moi = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    choisis
        .filter(|f| f.fil.tid != moi)
        .filter_map(|f| {
            let nom = if f.fil.tid == presente { format!("presente {}", f.nom).trim_end().to_string() } else { f.nom.clone() };
            Some(Regarde { tid: f.fil.tid, nom, poignee: Poignee::ouvrir(f.fil.tid)? })
        })
        .collect()
}

/// `jeu+…`, ou le fichier du programme et le décalage dedans.
fn nommer(modules: &mut Vec<(usize, usize, String)>, jeu: Code, adresse: usize) -> String {
    if let Some(d) = regard::endroit(jeu, adresse) {
        return format!("jeu+{d:x}");
    }
    let trouver = |m: &[(usize, usize, String)]| {
        m.iter().find(|(debut, taille, _)| adresse.checked_sub(*debut).is_some_and(|d| d < *taille)).map(|(debut, _, nom)| format!("{nom}+{:x}", adresse - debut))
    };
    trouver(modules).unwrap_or_else(|| {
        // Un fichier chargé depuis.
        *modules = crate::hnh_chemin::modules();
        trouver(modules).unwrap_or_else(|| format!("{adresse:x}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hnh_chemin::tsc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::time::{Duration, Instant};

    #[test]
    fn seulement_une_image_trop_longue() {
        assert_eq!(trop(22_000), 33_000);
        assert_eq!(trop(10_000), 18_000, "8 ms de plus au moins");
        let couvert: u64 = trop(22_000) + (1..REGARDS).map(attendre).sum::<u64>();
        assert!(couvert > 700_000, "{couvert}");
    }

    /// Ce qu'un regard prend au fil regardé : les trous dans le temps d'un fil qui ne fait que lire l'heure, un tour sans
    /// regards, un tour avec un regard par milliseconde.
    #[test]
    #[ignore = "banc HNH : ce qu'un regard prend au fil regardé"]
    fn combien_coute_un_regard() {
        let (stop, tid, perdu) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU64::new(0)));
        let (fin, moi, trous) = (stop.clone(), tid.clone(), perdu.clone());
        let fil = std::thread::spawn(move || {
            // SAFETY: sans condition.
            moi.store(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }, Relaxed);
            let mut avant = tsc();
            while !fin.load(Relaxed) {
                let t = tsc();
                if t - avant > 2_000 {
                    trous.fetch_add(t - avant, Relaxed);
                }
                avant = t;
            }
        });
        while tid.load(Relaxed) == 0 {
            std::thread::yield_now();
        }
        let poignee = Poignee::ouvrir(tid.load(Relaxed)).unwrap();
        let (mut fiche, mut vu) = (Box::new(Fiche::vide()), Box::new(Vu::vide()));
        let depart = (Instant::now(), tsc());
        std::thread::sleep(Duration::from_millis(50));
        let par_us = (tsc() - depart.1) as f64 / depart.0.elapsed().as_micros() as f64;
        let (mut par_regard, mut durees) = (Vec::new(), Vec::new());
        for _ in 0..9 {
            let [sans, avec] = [false, true].map(|regarde| {
                let avant = perdu.load(Relaxed);
                for _ in 0..100 {
                    std::thread::sleep(Duration::from_millis(1));
                    if regarde {
                        let debut = Instant::now();
                        assert!(poignee.regarder(|_| regard::MOTS_LUS, &mut fiche, &mut vu));
                        durees.push(debut.elapsed().as_nanos() as f64 / 1e3);
                    }
                }
                (perdu.load(Relaxed) - avant) as f64 / par_us / 100.0
            });
            par_regard.push(avec - sans);
        }
        stop.store(true, Relaxed);
        fil.join().unwrap();
        [&mut par_regard, &mut durees].into_iter().for_each(|v| v.sort_by(f64::total_cmp));
        let [m, p99] = [0.5, 0.99].map(|p| durees[(p * (durees.len() - 1) as f64) as usize]);
        println!(
            "PILES;pris au fil regardé : {:.1} us par regard [{:.1} a {:.1}] ; un regard dure {m:.1} us (99 % sous {p99:.1})",
            par_regard[4], par_regard[0], par_regard[8]
        );
    }

    #[inline(never)]
    fn endroit_connu(stop: &AtomicBool) -> u64 {
        let mut n = 0u64;
        while !stop.load(Relaxed) {
            n = std::hint::black_box(n.wrapping_add(1));
        }
        n
    }

    /// Un fil occupé dans une fonction connue et un fil qui dort : chacun est vu où il est, une image ordinaire n'écrit rien,
    /// et les colonnes sont celles de l'entête.
    #[test]
    fn une_image_longue_dit_ou_sont_les_fils() {
        let stop = Arc::new(AtomicBool::new(false));
        let (a, b) = (stop.clone(), stop.clone());
        // (29 déc., PC plein : un fil se nomme en partant. Les deux disent qu'ils sont partis avant d'être cherchés.)
        let (parti, partis) = std::sync::mpsc::channel();
        let dit = parti.clone();
        let occupe = std::thread::Builder::new()
            .name("essai-occupe".into())
            .spawn(move || {
                dit.send(()).unwrap();
                endroit_connu(&a)
            })
            .unwrap();
        let dort = std::thread::Builder::new()
            .name("title-main".into())
            .spawn(move || {
                parti.send(()).unwrap();
                while !b.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            })
            .unwrap();
        (0..2).for_each(|_| partis.recv_timeout(Duration::from_secs(20)).unwrap());
        let mut suivi = Suivi::default();
        suivi.refaire();
        // Les autres essais ont leurs fils, souvent plus gourmands : ils ne sont pas jugés ici.
        suivi.fils.retain(|f| matches!(f.nom.as_str(), "essai-occupe" | "title-main"));
        assert_eq!(suivi.fils.len(), 2, "les deux fils sont suivis");
        suivi.relever(3_200.0);
        // Deux millisecondes de processeur au fil occupé, même s'il attend longtemps sa place.
        let pris = |s: &Suivi| {
            let f = s.fils.iter().find(|f| f.nom == "essai-occupe").unwrap();
            // SAFETY: une poignée ouverte avec le droit de lecture.
            unsafe { cycles_de(f.fil.poignee as _) }.saturating_sub(f.compteur.avant)
        };
        let depuis = Instant::now();
        while pris(&suivi) < 6_400_000 && depuis.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut p = Piles::neuves(Vec::new()).unwrap();
        // Une image ordinaire, puis une longue, toutes les millisecondes.
        (0..30_000).step_by(1_000).for_each(|t| p.tour(&suivi, t, Some(22_000)));
        p.finie(7, 30_000, Some(22_000)).unwrap();
        assert_eq!(p.sortie, ENTETE.as_bytes(), "une image ordinaire n'écrit rien");
        let debut = Instant::now();
        (30_000..60_000).step_by(1_000).for_each(|t| p.tour(&suivi, t, Some(22_000)));
        let cout = debut.elapsed();
        p.finie(8, 61_000, Some(22_000)).unwrap();
        stop.store(true, Relaxed);
        occupe.join().unwrap();
        dort.join().unwrap();
        let texte = String::from_utf8(p.sortie).unwrap();
        let lignes: Vec<Vec<&str>> = texte.lines().skip(1).map(|l| l.split(',').collect()).collect();
        println!("{} lignes en {cout:?}\n{}", lignes.len(), texte.lines().take(12).collect::<Vec<_>>().join("\n"));
        assert!(lignes.iter().all(|l| l.len() == ENTETE.trim_end().split(',').count() && l[0] == "8" && l[2] == "61000" && l[3] == "22000"));
        let de = |nom: &str| lignes.iter().filter(|l| l[6] == nom).cloned().collect::<Vec<_>>();
        // De 34 à 59 ms, toutes les 4 ms.
        assert_eq!(de("title-main").len(), 7, "la simulation est toujours regardée");
        assert!(de("title-main").iter().all(|l| l[7].starts_with("ntdll.dll+")), "elle dort dans Windows");
        assert!(de("title-main").iter().all(|l| !l[8].is_empty()), "et on sait qui, chez nous, l'a fait dormir");
        let base = regard::nous().0;
        let f = endroit_connu as fn(&AtomicBool) -> u64 as usize - base;
        let occupees = de("essai-occupe");
        assert!(!occupees.is_empty(), "le fil au travail est choisi");
        // Le fil est dans la fonction, ou dans une lecture qu'elle appelle : sans optimisation, le compilateur l'y laisse.
        let ici = |d: &str| (f..f + 256).contains(&usize::from_str_radix(d, 16).unwrap());
        let dedans = occupees
            .iter()
            .filter(|l| l[7].rsplit_once('+').is_some_and(|(_, d)| ici(d)) || l[8].split_whitespace().any(ici))
            .count();
        assert!(dedans * 2 > occupees.len(), "{dedans} regards sur {} dans la fonction, à {f:x}", occupees.len());
    }
}
