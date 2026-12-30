//! HNH, 29 déc. 2026 : ce qui arrête chaque fil pendant un gel (`LARP_HNH_GELS`). Éteint par défaut : rien n'est noté, aucun
//! fil, aucune ligne.
//!
//! **Pourquoi.** Partie du 29 déc. (17h07, 143 minutes) : 179 gels de 100 ms et plus en jeu, 0,2 par minute au début, 2,6 à la
//! fin. Dans la moitié, rien n'est long chez nous : la simulation du jeu ou son fil de rendu s'arrête, et aucune ligne ne dit
//! sur quoi. Les états des fils d'une partie d'avant (28 déc., vus une fois par seconde) montrent un seul fil arrêté par
//! Windows, sur une page relue du disque ou dans le noyau, et tous les autres qui l'attendent. Ici : dès qu'une image dure
//! trop, l'état de chaque fil du programme toutes les [`TOUR`], et une ligne par gel.
//!
//! **Valeurs.** `1`, `on`, `true`, `yes` : les images de 100 ms et plus. Un nombre de 40 à 5000 : à partir de cette durée, en ms.
//!
//! **Coût.** Par image, sur le fil qui présente : une lecture de l'heure et quelques écritures. Le reste est sur un fil à part,
//! qui regarde l'heure 125 fois par seconde et ne lit les états que pendant une image déjà trop longue.
//!
//! `ChangeWait` et `ReadingWait` comptent les photos où au moins un fil signale le motif dans `stall`. Une modification
//! attend que la plage soit libre, ou une lecture attend une modification. Les deux peuvent apparaître sur une même
//! photo, même pour des plages différentes. Les relevés sont espacés de façon variable et les attentes brèves peuvent
//! leur échapper. Ces nombres ne donnent ni une durée ni la preuve que l'attente a bloqué l'image.

use std::collections::{BTreeMap, VecDeque};
use std::ffi::c_void;
use std::fmt::Write as _;
use std::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Once, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HANDLE;

use crate::hnh_chemin::nom_du_fil;
use crate::hnh_essais::{Fil, fils_du_programme};
use crate::stall::{Doing, en_cours};

const TOUR: Duration = Duration::from_millis(8);
/// La liste des fils et le compte des pages relues sont refaits à ce rythme, jamais pendant une image longue.
const REFAIRE: Duration = Duration::from_secs(10);
/// La médiane est celle des dernières images, et il en faut assez.
const DERNIERES: usize = 63;
const ASSEZ: usize = 16;
/// Les états lus au plus pendant une image : au-delà, c'est un chargement.
const PHOTOS: u32 = 200;
/// Les groupes de fils nommés au plus, arrêtés puis au travail.
const NOMMES: usize = 10;

/// L'heure du départ, et la durée en µs à partir de laquelle une image est un gel.
fn demande() -> Option<(Instant, u64)> {
    static DEPUIS: OnceLock<Option<(Instant, u64)>> = OnceLock::new();
    *DEPUIS.get_or_init(|| Some((Instant::now(), lire(std::env::var("LARP_HNH_GELS").ok().as_deref())?)))
}

fn lire(texte: Option<&str>) -> Option<u64> {
    match texte?.trim() {
        "1" | "on" | "true" | "yes" => Some(100_000),
        nombre => nombre.parse().ok().filter(|ms| (40..=5000).contains(ms)).map(|ms: u64| ms * 1000),
    }
}

/// Combien d'images présentées, l'heure de la dernière en µs, la durée des dernières, et le fil qui présente.
static IMAGE: AtomicU64 = AtomicU64::new(0);
static A: AtomicU64 = AtomicU64::new(0);
static DUREES: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
static PRESENTE: AtomicU32 = AtomicU32::new(0);

/// Une image vient d'être présentée, `us` microsecondes après la précédente. Un seul fil à la fois.
#[inline]
pub(crate) fn image(us: u32) {
    let Some((depart, seuil)) = demande() else { return };
    static FIL: Once = Once::new();
    FIL.call_once(|| {
        let _ = std::thread::Builder::new().name("larp-hnh-gels".into()).spawn(move || suivre(depart, seuil));
    });
    noter(depart, us);
}

/// Tout ce que l'image paie : l'heure, et cinq écritures sans verrou.
#[inline]
fn noter(depart: Instant, us: u32) {
    let n = IMAGE.load(Relaxed) + 1;
    duree(n).store(us, Relaxed);
    A.store(depart.elapsed().as_micros() as u64, Relaxed);
    // SAFETY: sans condition.
    PRESENTE.store(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }, Relaxed);
    IMAGE.store(n, Release);
}

fn duree(n: u64) -> &'static AtomicU32 {
    &DUREES[n as usize % DUREES.len()]
}

/// Ce qu'un fil fait, vu de Windows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Etat {
    /// Il attend une page de mémoire : relue du disque, ou que Windows lui en trouve une.
    Page,
    /// Arrêté dans le noyau de Windows : le pilote de la carte, un fichier.
    Noyau,
    /// Il attend un verrou du noyau : la mémoire du programme, un dossier.
    VerrouDuNoyau,
    /// Prêt, mais aucun processeur ne le prend.
    Pret,
    Marche,
    /// Il attend un autre fil, une minuterie, ou du travail : l'ordinaire.
    Attend,
}

const ETATS: [(Etat, &str); 6] = [
    (Etat::Page, "page du disque"),
    (Etat::Noyau, "noyau"),
    (Etat::VerrouDuNoyau, "verrou du noyau"),
    (Etat::Pret, "pret sans coeur"),
    (Etat::Marche, "marche"),
    (Etat::Attend, "attend un autre"),
];

/// D'après les numéros de Windows (`KTHREAD_STATE`, `KWAIT_REASON`).
fn classe(etat: u32, raison: u32) -> Etat {
    match (etat, raison) {
        (2, _) => Etat::Marche,
        (1 | 3 | 7, _) => Etat::Pret,
        // 6 : sa propre pile revient du disque.
        (6, _) | (5, 1 | 2 | 3 | 8 | 9 | 10 | 18 | 19 | 39 | 41) => Etat::Page,
        (5, 0 | 7) => Etat::Noyau,
        (5, 27..=29 | 34..=36) => Etat::VerrouDuNoyau,
        _ => Etat::Attend,
    }
}

/// `SYSTEM_THREAD_INFORMATION`, 64 bits : les temps, l'adresse, les numéros et les rangs d'abord.
#[repr(C)]
struct EtatDuFil {
    avant: [u64; 8],
    changements: u32,
    etat: u32,
    raison: u32,
    fin: u32,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationThread(fil: HANDLE, quoi: u32, vers: *mut c_void, octets: u32, rendus: *mut u32) -> i32;
}

/// L'état du fil en ce moment, et la raison de son attente ; `None` s'il est fini ou si Windows ne le dit pas.
fn etat(fil: &Fil) -> Option<(u32, u32)> {
    const DU_FIL: u32 = 40; // ThreadSystemThreadInformation
    let mut e = EtatDuFil { avant: [0; 8], changements: 0, etat: 0, raison: 0, fin: 0 };
    let mut rendus = 0;
    // SAFETY: notre poignée, avec le droit de lecture ; une place de la taille dite.
    let lu = unsafe { NtQueryInformationThread(fil.poignee, DU_FIL, (&raw mut e).cast(), size_of::<EtatDuFil>() as u32, &mut rendus) };
    (lu >= 0 && rendus as usize == size_of::<EtatDuFil>()).then_some((e.etat, e.raison))
}

/// Un fil, et combien de fois il a été vu dans chaque état ([`ETATS`]) pendant l'image en cours.
struct Suivi {
    tid: u32,
    fil: Option<Fil>,
    nom: String,
    vu: [u32; ETATS.len()],
    /// La dernière chose qu'il a notée ([`crate::stall`]) dans une photo où il ne marchait pas.
    fait: Doing,
}

impl Suivi {
    fn neuf(tid: u32, fil: Option<Fil>, nom: String) -> Self {
        Self { tid, fil, nom, vu: [0; ETATS.len()], fait: Doing::Nothing }
    }

    fn voir(&mut self, quoi: Etat, fait: Doing) {
        self.vu[quoi as usize] += 1;
        if quoi != Etat::Marche && fait != Doing::Nothing {
            self.fait = fait;
        }
    }

    /// L'état où il a été vu le plus, et combien de fois.
    fn surtout(&self) -> (Etat, u32) {
        let i = (0..ETATS.len()).max_by_key(|&i| (self.vu[i], std::cmp::Reverse(i))).unwrap_or(0);
        (ETATS[i].0, self.vu[i])
    }

    /// Le nom sans son numéro : les fils d'une même équipe sont dits ensemble.
    fn equipe(&self) -> String {
        match self.nom.trim_end_matches(|c: char| c.is_ascii_digit()) {
            "" => format!("fil {}", self.tid),
            court if court.len() < self.nom.len() => format!("{court}*"),
            entier => entier.to_owned(),
        }
    }
}

/// L'image en cours.
#[derive(Default)]
struct Image {
    photos: u32,
    changement: u32,
    lecture: u32,
    prets: u32,
    prochaine: u64,
}

#[derive(Default)]
struct Gels {
    fils: Vec<Suivi>,
    durees: VecDeque<u32>,
    image: Image,
}

impl Gels {
    fn mediane(&self) -> Option<u32> {
        let mut v: Vec<u32> = self.durees.iter().copied().collect();
        v.sort_unstable();
        (v.len() >= ASSEZ).then(|| v[v.len() / 2])
    }

    /// L'image en cours dure depuis `age` µs : faut-il regarder les fils ? À partir de la moitié du seuil, si c'est déjà plus que
    /// d'habitude ; de moins en moins souvent quand elle s'éternise.
    fn a_regarder(&mut self, age: u64, seuil: u64) -> bool {
        let Some(habitude) = self.mediane() else { return false };
        let oui = self.image.photos < PHOTOS && age >= (seuil / 2).max(u64::from(habitude) * 8 / 5) && age >= self.image.prochaine;
        if oui {
            self.image.prochaine = age + age / 24;
        }
        oui
    }

    /// Une photo : l'état de chaque fil, et ce qu'il a noté qu'il faisait.
    fn photo(&mut self, etat_de: impl Fn(&Suivi) -> Option<Etat>, fait: &[(u32, Doing)]) {
        // Les motifs viennent de la couche, même si Windows ne donne aucun état ou dit seulement « Attend ».
        // Le même motif sur plusieurs fils ne compte qu'une fois pour cette photo.
        let (mut changement, mut lecture) = (false, false);
        for &(_, motif) in fait {
            changement |= motif == Doing::ChangeWait;
            lecture |= motif == Doing::ReadingWait;
        }
        self.image.changement += u32::from(changement);
        self.image.lecture += u32::from(lecture);
        let mut prets = 0;
        for f in &mut self.fils {
            let Some(e) = etat_de(f) else { continue };
            prets += u32::from(e == Etat::Pret);
            f.voir(e, fait.iter().find(|x| x.0 == f.tid).map_or(Doing::Nothing, |x| x.1));
        }
        self.image.photos += 1;
        self.image.prets = self.image.prets.max(prets);
    }

    /// Des images viennent de finir, avec ces durées. La ligne si la plus longue est un gel, puis tout est prêt pour la suivante.
    fn finies(&mut self, durees: impl Iterator<Item = u32>, seuil: u64, presente: u32) -> Option<String> {
        let habitude = self.mediane().unwrap_or(0);
        let mut pire = 0;
        for d in durees {
            pire = pire.max(d);
            self.durees.push_back(d);
        }
        while self.durees.len() > DERNIERES {
            self.durees.pop_front();
        }
        let ligne = (self.image.photos != 0 && u64::from(pire) >= seuil).then(|| self.ligne(pire, habitude, presente));
        if self.image.photos != 0 {
            self.fils.iter_mut().for_each(|f| (f.vu, f.fait) = ([0; ETATS.len()], Doing::Nothing));
        }
        self.image = Image::default();
        ligne
    }

    fn ligne(&self, pire: u32, habitude: u32, presente: u32) -> String {
        let n = self.image.photos;
        // Les équipes de fils, par état : ceux que Windows arrête, puis ceux qui travaillent presque tout le temps.
        let mut equipes = BTreeMap::<(Etat, String), (u32, u32, Doing)>::new();
        for f in &self.fils {
            for (i, &(e, _)) in ETATS.iter().enumerate() {
                let assez = match e {
                    Etat::Attend => u32::MAX,
                    Etat::Marche => (n * 3).div_ceil(5).max(1),
                    _ => n.div_ceil(5).max(1),
                };
                if f.vu[i] >= assez {
                    let vu = equipes.entry((e, f.equipe())).or_insert((0, 0, Doing::Nothing));
                    *vu = (vu.0.max(f.vu[i]), vu.1 + 1, if f.fait == Doing::Nothing { vu.2 } else { f.fait });
                }
            }
        }
        let (mut arretes, mut travail): (Vec<_>, Vec<_>) = equipes.into_iter().partition(|x| x.0.0 != Etat::Marche);
        arretes.sort_by_key(|x| (std::cmp::Reverse(x.1.0), x.0.0));
        travail.sort_by_key(|x| std::cmp::Reverse(x.1.0));
        let mut t = format!("{} ms au lieu de {}, {n} photos ; arretes par Windows (photos) :", pire / 1000, habitude / 1000);
        for (quoi, liste) in [("", &arretes), (" ; au travail :", &travail)] {
            t.push_str(quoi);
            if liste.is_empty() {
                t.push_str(" aucun");
            }
            for ((e, nom), (vu, fils, fait)) in liste.iter().take(NOMMES) {
                let _ = write!(t, " {nom}");
                if *fils > 1 {
                    let _ = write!(t, " ({fils} fils)");
                }
                if *e != Etat::Marche {
                    let _ = write!(t, " {}", ETATS[*e as usize].1);
                }
                let _ = write!(t, " {vu}");
                if !matches!(fait, Doing::Nothing | Doing::Idle) {
                    let _ = write!(t, " [{fait:?}]");
                }
                t.push(',');
            }
            t.truncate(t.trim_end_matches(',').len());
        }
        t.push_str(" ; les fils de l'image :");
        for f in self.fils.iter().filter(|f| f.tid == presente || f.nom == "title-main" || f.nom == "larp-submit-ahead") {
            let (e, vu) = f.surtout();
            let nom = if f.nom.is_empty() { "celui qui presente" } else { &f.nom };
            let _ = write!(t, " {nom} {} {vu}", ETATS[e as usize].1);
            if !matches!(f.fait, Doing::Nothing | Doing::Idle) {
                let _ = write!(t, " [{:?}]", f.fait);
            }
            t.push(',');
        }
        t.truncate(t.trim_end_matches(',').len());
        let _ = write!(t, " ; prets sans coeur au plus {}", self.image.prets);
        let _ = write!(t, " ; photos avec ChangeWait={} ReadingWait={}", self.image.changement, self.image.lecture);
        t
    }

    /// Les fils finis sont oubliés, les nouveaux pris, et les noms lus : un fil se nomme après sa naissance.
    fn refaire(&mut self) {
        self.fils.retain(|f| f.fil.as_ref().is_some_and(Fil::vit));
        for tid in fils_du_programme() {
            if self.fils.iter().all(|f| f.tid != tid) {
                self.fils.extend(Fil::ouvrir(tid).filter(Fil::vit).map(|fil| Suivi::neuf(tid, Some(fil), String::new())));
            }
        }
        for f in self.fils.iter_mut().filter(|f| f.nom.is_empty()) {
            f.nom = f.fil.as_ref().map(nom_du_fil).unwrap_or_default();
        }
    }
}

/// Les pages que Windows a rendues au programme depuis son début, et la mémoire vive qu'il tient, en Mio.
fn memoire() -> (u32, u64) {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: une lecture de ce programme dans une place de sa taille ; un refus laisse des zéros.
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        m.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb);
        (m.PageFaultCount, m.WorkingSetSize as u64 >> 20)
    }
}

fn suivre(depart: Instant, seuil: u64) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_NORMAL, THREAD_PRIORITY_TIME_CRITICAL};
    tracing::info!("gels (HNH, LARP_HNH_GELS) : une ligne par image de {} ms et plus, avec ce qui arrête chaque fil", seuil / 1000);
    crate::host::background_thread(true);
    // SAFETY: le fil courant. Les photos passent devant : elles durent un quart de milliseconde.
    let rang = |rang| unsafe { SetThreadPriority(GetCurrentThread(), rang) };
    let (mut g, mut vue, mut refait) = (Gels::default(), 0, None::<Instant>);
    let (mut fautes, mut relues) = (memoire().0, crate::hnh_ram_gardee::relues());
    loop {
        std::thread::sleep(TOUR);
        let n = IMAGE.load(Acquire);
        if n != vue {
            let finies = (vue + 1).max(n.saturating_sub(DUREES.len() as u64 / 2))..=n;
            if let Some(ligne) = g.finies(finies.map(|i| duree(i).load(Relaxed)), seuil, PRESENTE.load(Relaxed)) {
                let (f, vive) = memoire();
                let disque = match (crate::hnh_ram_gardee::relues(), relues) {
                    (Some(a), Some(b)) => a.wrapping_sub(b).to_string(),
                    _ => "NA".into(),
                };
                tracing::warn!(
                    "gel (HNH, LARP_HNH_GELS) : {ligne} ; depuis {:.1} s : pages relues du disque {disque}, pages rendues {} ; memoire vive du jeu {vive} Mio",
                    refait.map_or(0., |t| t.elapsed().as_secs_f64()),
                    f.wrapping_sub(fautes)
                );
            }
            vue = n;
            if refait.is_none_or(|t| t.elapsed() >= REFAIRE) {
                rang(THREAD_PRIORITY_NORMAL);
                g.refaire();
                (fautes, relues) = (memoire().0, crate::hnh_ram_gardee::relues());
                rang(THREAD_PRIORITY_TIME_CRITICAL);
                refait = Some(Instant::now());
            }
        } else if vue != 0 {
            let age = (depart.elapsed().as_micros() as u64).saturating_sub(A.load(Relaxed));
            if g.a_regarder(age, seuil) {
                let fait: Vec<(u32, Doing)> = en_cours().collect();
                g.photo(|f| f.fil.as_ref().and_then(etat).map(|(e, r)| classe(e, r)), &fait);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn l_interrupteur_est_eteint_d_office() {
        for (texte, voulu) in [
            (None, None),
            (Some(""), None),
            (Some("0"), None),
            (Some("off"), None),
            (Some("39"), None),
            (Some("5001"), None),
            (Some("1"), Some(100_000)),
            (Some(" on "), Some(100_000)),
            (Some("60"), Some(60_000)),
        ] {
            assert_eq!(lire(texte), voulu, "{texte:?}");
        }
        image(200_000);
        assert_eq!((IMAGE.load(Relaxed), A.load(Relaxed)), (0, 0), "sans demande, rien n'est noté");
        // Et ce que chaque image paie, réglage allumé : loin sous les 0,05 ms permis. Ici, car aucun autre essai n'écrit ces places.
        const FOIS: u32 = 200_000;
        let depart = Instant::now();
        for us in 0..FOIS {
            noter(depart, 30_000 + us % 7);
        }
        let ns = depart.elapsed().as_nanos() / u128::from(FOIS);
        println!("noter : {ns} ns par image");
        assert_eq!(IMAGE.load(Relaxed), u64::from(FOIS));
        assert!(ns < 5_000, "{ns} ns");
    }

    #[test]
    fn chaque_raison_de_windows_a_sa_classe() {
        for (i, (e, _)) in ETATS.iter().enumerate() {
            assert_eq!(*e as usize, i, "l'ordre des noms est celui des états");
        }
        assert_eq!([classe(2, 6), classe(1, 0), classe(3, 9), classe(7, 0)], [Etat::Marche, Etat::Pret, Etat::Pret, Etat::Pret]);
        assert_eq!([classe(5, 9), classe(5, 2), classe(5, 39), classe(6, 0)], [Etat::Page; 4]);
        assert_eq!([classe(5, 0), classe(5, 7)], [Etat::Noyau; 2]);
        assert_eq!([classe(5, 27), classe(5, 28), classe(5, 34)], [Etat::VerrouDuNoyau; 3]);
        // Un objet, un verrou du programme, une minuterie, une file : l'ordinaire.
        assert_eq!([classe(5, 6), classe(5, 37), classe(5, 4), classe(5, 15), classe(4, 0)], [Etat::Attend; 5]);
    }

    /// Des fils imaginés : la simulation, l'envoi, deux fils de textures, le ménage, un fil sans nom.
    fn gels() -> Gels {
        let noms = ["title-main", "larp-submit-ahead", "larp-mips-textures-0", "larp-mips-textures-1", "larp-reaper", ""];
        let fils = noms.iter().enumerate().map(|(i, n)| Suivi::neuf(i as u32 + 1, None, (*n).into())).collect();
        Gels { fils, ..Default::default() }
    }

    #[test]
    fn un_gel_fait_une_ligne_et_dit_qui_est_arrete() {
        let (mut g, seuil) = (gels(), 100_000);
        assert!(!g.a_regarder(500_000, seuil), "rien à comparer encore");
        for _ in 0..40 {
            assert_eq!(g.finies([33_000].into_iter(), seuil, 6), None);
            assert!(!g.a_regarder(40_000, seuil) && !g.a_regarder(52_700, seuil), "une image ordinaire n'est jamais photographiée");
        }
        // La simulation attend une page du disque ; les autres attendent, sauf un fil de textures qui travaille.
        for i in 0..10u64 {
            assert!(g.a_regarder(53_000 + i * 8_000, seuil));
            g.photo(
                |f| match f.tid {
                    1 if i >= 1 => Some(Etat::Page),
                    3 => Some(Etat::Marche),
                    6 if i == 0 => Some(Etat::Pret),
                    6 => None,
                    _ => Some(Etat::Attend),
                },
                &[(2, Doing::ListsWait), (6, Doing::Idle)],
            );
        }
        let l = g.finies([134_500].into_iter(), seuil, 6).expect("un gel");
        println!("{l}");
        assert_eq!(
            l,
            "134 ms au lieu de 33, 10 photos ; arretes par Windows (photos) : title-main page du disque 9 ; au travail : larp-mips-textures-* 10 \
             ; les fils de l'image : title-main page du disque 9, larp-submit-ahead attend un autre 10 [ListsWait], celui qui presente pret sans \
             coeur 1 ; prets sans coeur au plus 1 ; photos avec ChangeWait=0 ReadingWait=0"
        );
        // Tout est oublié pour l'image suivante, et une image longue sous le seuil ne dit rien.
        assert!(g.fils.iter().all(|f| f.vu == [0; ETATS.len()] && f.fait == Doing::Nothing) && g.image.photos == 0);
        assert!(g.a_regarder(60_000, seuil));
        g.photo(|_| Some(Etat::Noyau), &[]);
        assert_eq!(g.finies([99_999].into_iter(), seuil, 6), None);
        assert!(g.fils.iter().all(|f| f.vu == [0; ETATS.len()]));
    }

    #[test]
    fn les_attentes_de_memoire_comptent_une_fois_par_motif_et_par_photo() {
        let mut g = gels();
        g.photo(|_| Some(Etat::Attend), &[(3, Doing::ChangeWait), (4, Doing::ChangeWait), (5, Doing::ReadingWait)]);
        g.photo(|_| None, &[(3, Doing::ReadingWait), (4, Doing::ReadingWait)]);
        g.photo(|_| Some(Etat::Attend), &[(3, Doing::ListsWait)]);
        let ligne = g.finies([120_000].into_iter(), 100_000, 6).expect("un gel");
        assert!(ligne.contains("3 photos ; arretes par Windows (photos) : aucun"));
        assert!(ligne.ends_with("photos avec ChangeWait=1 ReadingWait=2"), "{ligne}");
        g.photo(|_| Some(Etat::Attend), &[]);
        let suivante = g.finies([105_000].into_iter(), 100_000, 6).expect("un autre gel");
        assert!(suivante.ends_with("photos avec ChangeWait=0 ReadingWait=0"), "{suivante}");
    }

    #[test]
    fn une_equipe_arretee_ensemble_est_dite_une_fois() {
        let (mut g, seuil) = (gels(), 100_000);
        (0..40).for_each(|_| assert_eq!(g.finies([33_000].into_iter(), seuil, 1), None));
        for _ in 0..5 {
            g.photo(|f| Some(if (3..=5).contains(&f.tid) { Etat::Noyau } else { Etat::Attend }), &[(3, Doing::Making), (4, Doing::Making)]);
        }
        let l = g.finies([120_000].into_iter(), seuil, 1).expect("un gel");
        println!("{l}");
        assert!(l.contains("(photos) : larp-mips-textures-* (2 fils) noyau 5 [Making], larp-reaper noyau 5 ; au travail : aucun ;"), "{l}");
    }

    /// Une image qui s'éternise : de moins en moins de photos, et jamais plus que la limite.
    #[test]
    fn un_chargement_ne_fait_pas_de_photos_sans_fin() {
        let mut g = gels();
        (0..40).for_each(|_| assert_eq!(g.finies([33_000].into_iter(), 100_000, 1), None));
        let mut prises = 0;
        for age in (0..60_000_000u64).step_by(8_000) {
            if g.a_regarder(age, 100_000) {
                g.photo(|_| Some(Etat::Attend), &[]);
                prises += 1;
            }
        }
        println!("{prises} photos en une minute");
        assert!((60..=PHOTOS).contains(&prises), "{prises}");
    }

    /// De vrais fils : celui qui dort attend, celui qui tourne marche (ou attend un processeur), un fil fini n'est plus lu.
    #[test]
    fn windows_dit_l_etat_de_nos_fils() {
        let stop = Arc::new(AtomicBool::new(false));
        let lancer = |nom: &str, dort: bool| {
            let encore = stop.clone();
            std::thread::Builder::new()
                .name(nom.into())
                .spawn(move || {
                    while !encore.load(Relaxed) {
                        if dort { std::thread::sleep(Duration::from_millis(20)) } else { std::hint::spin_loop() }
                    }
                })
                .unwrap()
        };
        let fils = [lancer("essai gels dort", true), lancer("essai gels tourne", false)];
        std::thread::sleep(Duration::from_millis(60));
        let mut g = Gels::default();
        g.refaire();
        let depuis = Instant::now();
        for _ in 0..30 {
            g.photo(|f| f.fil.as_ref().and_then(etat).map(|(e, r)| classe(e, r)), &[]);
            std::thread::sleep(Duration::from_millis(2));
        }
        println!("{} fils, une photo : {:.0} us, attente comprise", g.fils.len(), depuis.elapsed().as_micros() as f64 / 30. - 2000.);
        let vu = |nom: &str| g.fils.iter().find(|f| f.nom == nom).expect("le fil est dans la liste").vu;
        let (dort, tourne) = (vu("essai gels dort"), vu("essai gels tourne"));
        println!("dort {dort:?}, tourne {tourne:?}");
        assert!(dort[Etat::Attend as usize] >= 25, "{dort:?}");
        assert!(tourne[Etat::Marche as usize] + tourne[Etat::Pret as usize] >= 25, "{tourne:?}");
        stop.store(true, Relaxed);
        fils.into_iter().for_each(|f| f.join().unwrap());
        g.refaire();
        assert!(g.fils.iter().all(|f| !f.nom.starts_with("essai gels")), "un fil fini est oublié");
        assert!(crate::hnh_ram_gardee::relues().is_some() && memoire().1 > 0);
    }
}
