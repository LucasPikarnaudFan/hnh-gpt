//! HNH, 24 déc. 2026 : ce que les fils ont fait pendant une image trop longue (`LARP_HNH_LONGUES` :
//! un fichier .csv à créer ; sans elle, rien).
//!
//! La ligne « hitch » du journal dit ce que la couche a attendu pendant une telle image, et le plus
//! souvent n'en explique pas la moitié. Ici, un fil à nous, sur les cœurs économes, lit après
//! chaque image le temps de processeur de chaque fil du programme, les pages de mémoire que
//! Windows lui a données et ce qu'il a lu. Il en garde l'habitude ; après une image bien plus
//! longue que les autres, il écrit les fils qui ont pris le plus de plus que d'habitude. Le fil
//! qui présente ne fait que noter l'heure.
//!
//! Dans les deux tiers de ces images, aucun fil ne travaille de plus (partie du 27 déc.) : on
//! attend. Chaque fil compte donc aussi ce qu'il attend, par cause ([`crate::stall`]), et les
//! attentes les plus longues de plus que d'habitude sont écrites de même.

mod images;
mod piles;

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_NORMAL, THREAD_PRIORITY_TIME_CRITICAL,
};

use crate::hnh_chemin::{cycles_de, nom_du_fil, tsc};
use crate::hnh_essais::{Fil, fils_du_programme};
use crate::stall::{Doing, THINGS};

/// `pris` et `usuel` : des µs de processeur pour un fil, d'attente pour une attente (`usuel` : pour une
/// image) ; `images` : combien d'images ce relevé couvre, une seule d'habitude.
const ENTETE: &str = "image,mur_ms,duree_us,mediane_us,images,sorte,tid,nom,pris,usuel\n";
/// Ce qui n'est pas d'un fil, dans l'ordre de [`Releve::tout`].
const TOUT: [&str; 8] = [
    "processeur du programme (us)",
    "dont fils nes ou finis depuis peu (us)",
    "processeurs occupes du PC (us)",
    "pages de memoire donnees",
    "octets lus",
    "lectures",
    "ce releve (us)",
    "temps couvert (us)",
];
/// La médiane est celle des dernières images, et il en faut assez.
const DERNIERES: usize = 63;
const ASSEZ: usize = 32;
/// Les fils écrits pour une image longue.
const FILS_DITS: usize = 12;
/// Les attentes écrites de même, et ce qu'il leur faut de plus que d'habitude, en µs.
const ATTENTES_DITES: usize = 16;
const DE_PLUS: i64 = 500;
/// La liste des fils est refaite à ce rythme, et le fichier rendu à Windows.
const REFAIRE: Duration = Duration::from_secs(2);
/// Le plus d'images longues écrites dans une partie.
const LE_PLUS: usize = 5_000;

/// Le numéro de la dernière image présentée (0 : aucune), et l'heure des dernières, en µs.
static IMAGE: AtomicU64 = AtomicU64::new(0);
static HEURES: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];

static DEPUIS: OnceLock<Option<Instant>> = OnceLock::new();

/// Une image vient d'être présentée.
#[inline]
pub(crate) fn image(numero: u64) {
    let Some(depuis) = DEPUIS.get_or_init(demander) else { return };
    piles::je_presente();
    heure(numero).store(depuis.elapsed().as_micros() as u64, Relaxed);
    IMAGE.store(numero, Release);
}

/// Le fil courant, du jeu, laisse `larp-submit-ahead` présenter son image ([`image`] y sera appelée) : le relevé suit
/// quand même celui-ci.
#[inline]
pub(crate) fn fil_du_jeu() {
    if DEPUIS.get().copied().flatten().is_some() {
        piles::je_presente();
    }
}

fn heure(numero: u64) -> &'static AtomicU64 {
    &HEURES[numero as usize % HEURES.len()]
}

fn demander() -> Option<Instant> {
    let chemin = std::env::var("LARP_HNH_LONGUES").ok().filter(|c| !c.trim().is_empty() && c != "0")?;
    // Jamais par-dessus un fichier existant : une mesure ne s'efface pas.
    let ouvert = std::fs::OpenOptions::new().write(true).create_new(true).open(&chemin);
    let lance = ouvert.and_then(|mut f| {
        f.write_all(ENTETE.as_bytes())?;
        let (piles, images) = (piles::demander(&chemin), images::demander(&chemin));
        std::thread::Builder::new().name("hnh-longues".into()).spawn(move || {
            if let Err(e) = suivre(std::io::BufWriter::new(f), piles, images) {
                tracing::warn!("images longues (HNH) : écriture impossible, relevé arrêté : {e}");
            }
        })
    });
    match lance {
        Ok(_) => {
            tracing::info!("images longues (HNH, LARP_HNH_LONGUES) : relevé demandé");
            Some(Instant::now())
        }
        Err(e) => {
            tracing::warn!("images longues (HNH, LARP_HNH_LONGUES) : relevé coupé : {e}");
            None
        }
    }
}

/// Un fichier de plus à côté du relevé, `<longues>-<quoi>.csv`, si `reglage` le demande ; jamais par-dessus un autre.
fn a_cote(longues: &str, quoi: &str, reglage: &str) -> Option<std::io::BufWriter<std::fs::File>> {
    if !std::env::var(reglage).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true")) {
        return None;
    }
    let chemin = std::path::Path::new(longues);
    let nom = chemin.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match std::fs::OpenOptions::new().write(true).create_new(true).open(chemin.with_file_name(format!("{nom}-{quoi}.csv"))) {
        Ok(f) => {
            tracing::info!("images longues (HNH, {reglage}) : {nom}-{quoi}.csv demandé");
            Some(std::io::BufWriter::new(f))
        }
        Err(e) => {
            tracing::warn!("images longues (HNH, {reglage}) : {nom}-{quoi}.csv coupé : {e}");
            None
        }
    }
}

fn suivre(
    mut sortie: impl Write,
    mut piles: Option<piles::Piles<impl Write>>,
    mut images: Option<images::Images<impl Write>>,
) -> std::io::Result<()> {
    let depart = (Instant::now(), tsc());
    crate::stall::measure();
    let mut suivi = Suivi::default();
    let (mut vue, mut refait, mut ecrites, mut mediane) = (0, None::<Instant>, 0, None);
    while ecrites < LE_PLUS {
        std::thread::sleep(Duration::from_millis(1));
        let n = IMAGE.load(Acquire);
        if let (Some(p), Some(depuis), true) = (&mut piles, DEPUIS.get().copied().flatten(), n == vue && n != 0) {
            p.tour(&suivi, (depuis.elapsed().as_micros() as u64).saturating_sub(heure(n).load(Relaxed)), mediane);
        }
        if n != vue {
            let par_us = (tsc() - depart.1) as f64 / depart.0.elapsed().as_micros().max(1) as f64;
            let releve = suivi.relever(par_us);
            // La première, ou bien trop tard : rien à comparer.
            if vue != 0 && (1..HEURES.len() as u64 / 2).contains(&n.wrapping_sub(vue)) {
                let durees = (vue + 1..=n).map(|i| heure(i).load(Relaxed).saturating_sub(heure(i - 1).load(Relaxed)));
                if let Some(texte) = suivi.juger(n, durees, &releve) {
                    sortie.write_all(texte.as_bytes())?;
                    ecrites += 1;
                }
            }
            // Après le relevé, qui ne doit pas attendre ces écritures.
            if let (Some(i), true) = (&mut images, vue != 0) {
                i.finie(&suivi, n, heure(n).load(Relaxed).saturating_sub(heure(vue).load(Relaxed)), n.wrapping_sub(vue), &releve)?;
            }
            if let Some(p) = &mut piles {
                if vue != 0 {
                    p.finie(vue + 1, heure(vue + 1).load(Relaxed).saturating_sub(heure(vue).load(Relaxed)), mediane)?;
                }
                mediane = suivi.mediane();
            }
            vue = n;
        }
        if refait.is_none_or(|t| t.elapsed() >= REFAIRE) {
            crate::host::background_thread(true);
            // La liste des fils : au rang de tout le monde.
            // SAFETY: le fil courant.
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL) };
            suivi.refaire();
            sortie.flush()?;
            images.as_mut().map_or(Ok(()), images::Images::rendre)?;
            // Les relevés, eux, passent devant : réveillé en retard, il rangerait le travail d'une
            // image longue avec la suivante.
            // SAFETY: le fil courant.
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
            refait = Some(Instant::now());
        }
    }
    sortie.flush()
}

/// Bien plus longue que les autres : la moitié en plus, et 5 ms au moins.
fn longue(duree: u64, mediane: u64) -> bool {
    duree * 2 > mediane * 3 && duree > mediane + 5_000
}

/// Un compteur qui ne fait que monter, et ce qu'il prend d'habitude pendant une image : la moyenne
/// des images ordinaires, qui suit lentement.
#[derive(Default)]
struct Compteur {
    avant: u64,
    usuel: Option<u64>,
}

impl Compteur {
    fn depuis(&mut self, maintenant: u64) -> u64 {
        maintenant.saturating_sub(std::mem::replace(&mut self.avant, maintenant))
    }

    fn habituer(&mut self, pris: u64) {
        self.usuel = Some(self.usuel.map_or(pris, |u| (u * 15 + pris) / 16));
    }
}

struct Suivi1 {
    fil: Fil,
    nom: String,
    compteur: Compteur,
}

#[derive(Default)]
struct Suivi {
    fils: Vec<Suivi1>,
    tout: [Compteur; TOUT.len()],
    /// Pour chaque fil qui note ce qu'il attend ([`crate::stall::spent`]) : son numéro, et chaque cause.
    attentes: Vec<(u32, [Compteur; THINGS])>,
    durees: VecDeque<u64>,
    /// L'heure du dernier relevé.
    releve_a: Option<Instant>,
}

/// Ce que chacun a pris depuis le relevé d'avant.
struct Releve {
    fils: Vec<u64>,
    tout: [u64; TOUT.len()],
    attentes: Vec<[u64; THINGS]>,
}

impl Suivi {
    /// Les fils finis sont oubliés, les nouveaux pris à partir de maintenant.
    fn refaire(&mut self) {
        self.fils.retain(|f| f.fil.vit());
        for tid in fils_du_programme() {
            if self.fils.iter().all(|f| f.fil.tid != tid) {
                // Un fil fini reste dans la liste de Windows tant que quelqu'un d'autre a sa poignée.
                self.fils.extend(Fil::ouvrir(tid).filter(Fil::vit).map(|fil| {
                    // SAFETY: une poignée ouverte avec le droit de lecture.
                    let avant = unsafe { cycles_de(fil.poignee as _) };
                    Suivi1 { fil, nom: String::new(), compteur: Compteur { avant, usuel: None } }
                }));
            }
        }
        // Un fil se nomme après sa naissance.
        for f in self.fils.iter_mut().filter(|f| f.nom.is_empty()) {
            f.nom = nom_du_fil(&f.fil).replace([',', '\n', '\r'], " ");
        }
    }

    /// `par_us` : les cycles d'une µs.
    fn relever(&mut self, par_us: f64) -> Releve {
        let debut = Instant::now();
        // Au même instant que le temps couvert : la boucle sur les fils peut durer 3 ms.
        let (programme, (inactifs, places)) = (cycles_du_programme(), inactivite());
        let couvert = self.releve_a.replace(debut).map_or(0, |t| debut.duration_since(t).as_micros() as u64);
        let fils: Vec<u64> = self
            .fils
            .iter_mut()
            // SAFETY: une poignée ouverte avec le droit de lecture.
            .map(|f| (f.compteur.depuis(unsafe { cycles_de(f.fil.poignee as _) }) as f64 / par_us) as u64)
            .collect();
        let en_us = |cycles: u64| (cycles as f64 / par_us) as u64;
        let mut attentes = Vec::with_capacity(self.attentes.len() + 8);
        for (place, (tid, depuis)) in crate::stall::spent().enumerate() {
            if place == self.attentes.len() {
                self.attentes.push((tid, depuis.map(|avant| Compteur { avant, usuel: None })));
            }
            let mut causes = self.attentes[place].1.iter_mut().zip(depuis);
            attentes.push(std::array::from_fn(|_| causes.next().map_or(0, |(c, d)| en_us(c.depuis(d)))));
        }
        let mut tout = [0; TOUT.len()];
        tout[0] = en_us(self.tout[0].depuis(programme));
        tout[1] = tout[0].saturating_sub(fils.iter().sum());
        // Ce qui n'est pas inactif, sur toutes les places du PC : une place ne compte pas pour plus que le
        // temps couvert.
        tout[2] = (couvert * places).saturating_sub(en_us(self.tout[2].depuis(inactifs)));
        for (place, (c, v)) in tout[3..].iter_mut().zip(self.tout[3..].iter_mut().zip(du_programme())) {
            *place = c.depuis(v);
        }
        (tout[6], tout[7]) = (debut.elapsed().as_micros() as u64, couvert);
        Releve { fils, tout, attentes }
    }

    fn mediane(&self) -> Option<u64> {
        let mut v: Vec<u64> = self.durees.iter().copied().collect();
        v.sort_unstable();
        (v.len() >= ASSEZ).then(|| v[v.len() / 2])
    }

    /// Des images viennent de finir, la dernière `numero`, chacune avec sa durée en µs. Ordinaire,
    /// elle fait l'habitude ; longue, ses lignes sont rendues.
    fn juger(&mut self, numero: u64, durees: impl Iterator<Item = u64>, r: &Releve) -> Option<String> {
        let mediane = self.mediane();
        let (mut images, mut pire) = (0, 0);
        for d in durees {
            (images, pire) = (images + 1, pire.max(d));
            self.durees.push_back(d);
        }
        while self.durees.len() > DERNIERES {
            self.durees.pop_front();
        }
        let Some(mediane) = mediane.filter(|&m| longue(pire, m)) else {
            if images == 1 {
                self.fils.iter_mut().zip(&r.fils).for_each(|(f, &pris)| f.compteur.habituer(pris));
                self.tout.iter_mut().zip(r.tout).for_each(|(c, pris)| c.habituer(pris));
                let attentes = self.attentes.iter_mut().zip(&r.attentes);
                attentes.flat_map(|(a, pris)| a.1.iter_mut().zip(pris)).for_each(|(c, &pris)| c.habituer(pris));
            }
            return None;
        };
        let mur = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let tete = format!("{numero},{mur},{pire},{mediane},{images}");
        let de_plus = |pris: u64, c: &Compteur| pris as i64 - (c.usuel.unwrap_or(0) * images) as i64;
        let mut ordre: Vec<(&Suivi1, u64)> = self.fils.iter().zip(r.fils.iter().copied()).filter(|(_, pris)| *pris >= 200).collect();
        ordre.sort_by_key(|(f, pris)| std::cmp::Reverse(de_plus(*pris, &f.compteur)));
        let mut texte = String::new();
        for (f, pris) in ordre.into_iter().take(FILS_DITS) {
            let _ = writeln!(texte, "{tete},fil,{},{},{pris},{}", f.fil.tid, f.nom, f.compteur.usuel.unwrap_or(0));
        }
        let attentes = self.attentes.iter().zip(&r.attentes);
        let mut attendu: Vec<(i64, u32, usize, u64, u64)> = attentes
            .flat_map(|(a, pris)| (0..THINGS).map(move |i| (de_plus(pris[i], &a.1[i]), a.0, i, pris[i], a.1[i].usuel.unwrap_or(0))))
            .filter(|x| x.0 >= DE_PLUS)
            .collect();
        attendu.sort_unstable_by_key(|x| std::cmp::Reverse(*x));
        for (_, tid, cause, pris, usuel) in attendu.into_iter().take(ATTENTES_DITES) {
            let nom = self.fils.iter().find(|f| f.fil.tid == tid).map_or("", |f| &f.nom);
            let _ = writeln!(texte, "{tete},attente,{tid},{:?} {nom},{pris},{usuel}", Doing::from(cause as u32));
        }
        for ((nom, c), pris) in TOUT.iter().zip(&self.tout).zip(r.tout) {
            let _ = writeln!(texte, "{tete},tout,0,{nom},{pris},{}", c.usuel.unwrap_or(0));
        }
        Some(texte)
    }
}

/// Les cycles que ce programme a pris depuis le début, fils finis compris.
fn cycles_du_programme() -> u64 {
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut cycles = 0;
    // SAFETY: une lecture de ce programme dans une place de sa taille ; un refus laisse zéro.
    unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut cycles) };
    cycles
}

/// Les cycles où les places du PC n'ont rien fait, depuis le début, et combien il y en a. `GetSystemTimes`
/// n'avance que par pas de 15,6 ms, la moitié d'une image.
fn inactivite() -> (u64, u64) {
    let mut cycles = [0u64; 64];
    let mut octets = size_of_val(&cycles) as u32;
    // SAFETY: une place de la taille dite ; Windows rend celle qu'il a remplie, et un refus rien.
    let lu = unsafe { QueryIdleProcessorCycleTime(&mut octets, cycles.as_mut_ptr()) } != 0;
    let places = if lu { (octets as usize / size_of::<u64>()).min(cycles.len()) } else { 0 };
    (cycles[..places].iter().sum(), places as u64)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryProcessCycleTime(programme: HANDLE, cycles: *mut u64) -> i32;
    fn QueryIdleProcessorCycleTime(octets: *mut u32, cycles: *mut u64) -> i32;
}

/// Depuis le début, pour ce programme : les pages de mémoire données, les octets lus et les lectures.
fn du_programme() -> [u64; 3] {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessIoCounters, IO_COUNTERS};
    // SAFETY: des lectures de ce programme dans des places de leur taille ; un refus laisse des zéros.
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        m.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb);
        let mut es: IO_COUNTERS = std::mem::zeroed();
        GetProcessIoCounters(GetCurrentProcess(), &mut es);
        [u64::from(m.PageFaultCount), es.ReadTransferCount, es.ReadOperationCount]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn sans_demande_l_image_ne_note_rien() {
        image(7);
        assert_eq!(IMAGE.load(Relaxed), 0);
    }

    #[test]
    fn une_image_longue_dit_qui_a_travaille_de_plus() {
        assert!(longue(45_001, 30_000) && !longue(45_000, 30_000));
        assert!(!longue(13_000, 8_000), "5 ms de plus au moins");
        // Deux fils, vrais pour leur poignée seulement.
        // SAFETY: sans condition.
        let moi = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
        let un = |nom: &str| Suivi1 { fil: Fil::ouvrir(moi).unwrap(), nom: nom.into(), compteur: Compteur::default() };
        let mut s = Suivi { fils: vec![un("rendu"), un("fond"), un("dort")], ..Default::default() };
        // Le premier note ce qu'il attend : 2 ms d'une cause à chaque image, et parfois une autre.
        s.attentes.push((moi, std::array::from_fn(|_| Compteur::default())));
        let (passe, creation) = (Doing::PassWait as usize, Doing::Making as usize);
        let r = |a, b, tout| {
            let mut attendu = [0; THINGS];
            (attendu[passe], attendu[creation]) = (if tout == 700 { 31_000 } else { 2_000 * a / 8_000 }, a / 20);
            Releve { fils: vec![a, b, 0], tout: [tout; TOUT.len()], attentes: vec![attendu] }
        };
        for i in 0..40 {
            assert_eq!(s.juger(i, [25_000].into_iter(), &r(8_000, 20_000, 100)), None);
        }
        // Deux images en un relevé : elles ne font pas l'habitude, qui est celle d'une image.
        assert_eq!(s.juger(41, [25_000, 26_000].into_iter(), &r(16_000, 40_000, 200)), None);
        assert_eq!(s.fils[0].compteur.usuel, Some(8_000));
        let t = s.juger(42, [60_000].into_iter(), &r(55_000, 48_000, 700)).expect("une image longue");
        let l: Vec<Vec<&str>> = t.lines().map(|l| l.split(',').collect()).collect();
        assert!(l.iter().all(|c| c.len() == ENTETE.trim_end().split(',').count() && c[0] == "42" && c[2..5] == ["60000", "25000", "1"]));
        assert_eq!(l.len(), 2 + 2 + TOUT.len(), "celui qui dort n'est pas écrit");
        assert_eq!((l[0][7], l[0][8], l[0][9]), ("rendu", "55000", "8000"));
        assert_eq!((l[1][7], l[1][8], l[1][9]), ("fond", "48000", "20000"));
        // La plus longue attente d'abord, avec le nom du fil.
        assert_eq!((l[2][5], l[2][7], l[2][8], l[2][9]), ("attente", "PassWait rendu", "31000", "2000"));
        assert_eq!((l[3][5], l[3][7], l[3][8], l[3][9]), ("attente", "Making rendu", "2750", "400"));
        assert_eq!(l[4][5..], ["tout", "0", TOUT[0], "700", "100"]);
        // L'image longue n'a pas changé l'habitude.
        assert_eq!(s.fils[0].compteur.usuel, Some(8_000));
        assert_eq!(s.juger(43, [25_000].into_iter(), &r(8_000, 20_000, 100)), None);
    }

    /// Ce qu'un fil note en attendant est compté, une fois quand la même cause est dans elle-même ;
    /// sans rien à faire, il n'attend rien.
    #[test]
    fn une_attente_est_comptee_par_cause() {
        use crate::stall::{doing, measure, spent};
        measure();
        let fil = std::thread::spawn(|| {
            // SAFETY: sans condition.
            let moi = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
            let dort = |ms| std::thread::sleep(Duration::from_millis(ms));
            {
                let _passe = doing(Doing::PassWait, 1);
                dort(20);
                let _encore = doing(Doing::PassWait, 2);
                dort(20);
                let _creation = doing(Doing::Making, 3);
                dort(20);
            }
            {
                let _rien = doing(Doing::Idle, 0);
                dort(20);
            }
            moi
        });
        let (depart, t0) = (Instant::now(), tsc());
        let moi = fil.join().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let par_ms = (tsc() - t0) as f64 / depart.elapsed().as_secs_f64() / 1e3;
        let (_, attendu) = spent().filter(|x| x.0 == moi).last().expect("ce fil a une place");
        let ms = |quoi: Doing| attendu[quoi as usize] as f64 / par_ms;
        println!("la passe {:.1} ms, une création {:.1}, rien à faire {:.1}", ms(Doing::PassWait), ms(Doing::Making), ms(Doing::Idle));
        assert!((59.0..200.0).contains(&ms(Doing::PassWait)) && (19.0..100.0).contains(&ms(Doing::Making)));
        assert_eq!(attendu.iter().filter(|&&t| t != 0).count(), 2, "{attendu:?}");
    }

    /// Un fil qui travaille sans s'arrêter est vu à chaque relevé, pas seulement quand il s'arrête.
    #[test]
    fn le_releve_suit_un_fil_au_travail() {
        let (stop, pret) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (encore, la) = (stop.clone(), pret.clone());
        let fil = std::thread::Builder::new()
            .name("essai, longues".into())
            .spawn(move || {
                la.store(true, Release);
                while !encore.load(Relaxed) {
                    std::hint::spin_loop();
                }
            })
            .unwrap();
        while !pret.load(Acquire) {
            std::thread::yield_now();
        }
        let depart = (Instant::now(), tsc());
        std::thread::sleep(Duration::from_millis(50));
        let par_us = (tsc() - depart.1) as f64 / depart.0.elapsed().as_micros() as f64;
        let mut s = Suivi::default();
        s.refaire();
        s.relever(par_us);
        let k = s.fils.iter().position(|f| f.nom == "essai  longues").expect("le fil est dans la liste, sans virgule");
        let vus: Vec<u64> = (0..5)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(40));
                s.relever(par_us).fils[k]
            })
            .collect();
        stop.store(true, Relaxed);
        fil.join().unwrap();
        println!("sur 40 ms, µs vues : {vus:?} ; {} fils", s.fils.len());
        // Un fil qui dort ferait zéro ; sur un PC chargé, celui-ci n'a parfois qu'un dixième d'un cœur.
        assert!(vus.iter().filter(|&&v| v > 1_000).count() >= 3, "{vus:?}");
        let r = s.relever(par_us);
        assert!(r.tout[0] >= r.fils[k] && r.tout[6] < 2_000_000 && r.tout[7] > 0, "{:?}", r.tout);
        // Les places du PC : aucune ne compte pour plus que le temps couvert, et un fil au travail se voit.
        let (_, places) = inactivite();
        let occupees = r.tout[2] as f64 / r.tout[7] as f64;
        println!("{occupees:.2} places occupées sur {places} pendant {} µs", r.tout[7]);
        assert!(places >= 1 && occupees <= places as f64, "{:?}", r.tout);
        s.refaire();
        assert!(s.fils.iter().all(|f| f.nom != "essai  longues"), "un fil fini est oublié");
    }
}
