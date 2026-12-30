//! HNH, 29 déc. 2026 : le travail de fond du pilote de la carte, compté, et tenu sur quelques cœurs économes
//! (`LARP_HNH_FOND_PILOTE`, coupé par défaut).
//!
//! Direct3D finit après coup les programmes de la carte, dans seize fils de rang 1 (« D3D Background Thread 0 » à 15) : 4 à
//! 5 processeurs pendant 5 à 10 minutes la première fois que `vodka.exe` sert dans un dossier, après un changement des
//! réglages d'image ou du traducteur, et par bouffées dans les endroits nouveaux ; ailleurs, presque rien. Direct3D garde ce
//! travail (`%LOCALAPPDATA%\D3DSCache`, une base par chemin complet de l'exe). Pendant ces minutes, il y en a sur presque tous
//! les cœurs économes, et nos traducteurs comme les fils d'enregistrement du jeu y attendent souvent une place alors qu'ils
//! passent devant (`missions/rendus/coeurs.md`).
//!
//! - `LARP_HNH_FOND_PILOTE=4` : dans le monde, ces fils n'ont que les quatre derniers cœurs économes (28 à 31 : un groupe
//!   entier, avec sa mémoire proche à lui). Une seconde sans image du monde (un chargement, un menu), et chacun retrouve les
//!   places qu'il avait. Rien n'est perdu, tout finit plus tard : la carte garde plus longtemps les programmes vite faits.
//!   Seulement sur le processeur de [`crate::hnh_coeurs`]. De 1 à 16 : `=8` prend deux groupes entiers, qui contiennent les
//!   5 processeurs du pire moment ; il en reste huit aux traducteurs et aux enregistreurs, qui en occupent moins de six.
//! - `LARP_HNH_FOND_PILOTE=compte` : rien n'est déplacé, la ligne du journal seulement, qui dit si une mesure est froide.
//!
//! Dès qu'un fil du jeu attend un programme de la carte ([`crate::pipeline::waited_for`]), et une seconde encore après, tous
//! sont lâchés : c'est peut-être l'un d'eux qui le fait. Lâchés, ils sont là où ils seraient sans ce réglage : partout, ou sur
//! tous les cœurs économes si `pilote` est allumé. Un fil que le pilote remonte sert aussi un appel qu'on attend : il retrouve
//! toutes ses places au regard suivant.
//!
//! Avec `LARP_HNH_PILOTE_ECONOMES=1` ou l'essai `pilote`, qui tiennent sur tous les cœurs économes les fils de fond du pilote,
//! ceux-ci leur échappent ([`garde`]) : un fil n'a qu'un maître, sinon chacun prendrait les places données par l'autre pour
//! celles d'origine.
//!
//! **Pour le mesurer dans une seule partie** : avec `LARP_HNH_ESSAIS=pilote` en plus, cet essai-là alterne ces quatre cœurs
//! (allumé) et tous les cœurs économes (éteint, comme aujourd'hui). Ne comptent que les minutes où le pilote travaille.

use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::Relaxed,
};
use std::sync::{Mutex, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::SetThreadAffinityMask;

use crate::hnh_essais::{Essai, Fil, allume, echu, fils_du_programme, masque};

/// Le début du nom que Direct3D donne à ces fils, et le fichier où ils commencent.
const NOM: &str = "D3D Background Thread";
const FICHIER: &str = "d3d12core.dll";
/// Entre deux regards sur ces fils ; combien de regards sans image du monde pour en être sorti (une seconde) ; entre deux
/// recherches parmi tous les fils du programme.
const REGARD: Duration = Duration::from_millis(100);
const SORTIE: u32 = 10;
const RECHERCHE: Duration = Duration::from_secs(5);
/// Combien de temps ils gardent toutes leurs places après une attente du jeu : elles viennent par bouffées.
const APRES_UNE_ATTENTE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Demande {
    Rien,
    Compte,
    /// Tant de cœurs économes.
    Coeurs(u32),
}

impl Demande {
    fn lire(texte: Option<&str>) -> Result<Self, String> {
        let texte = texte.unwrap_or_default().trim().to_ascii_lowercase();
        match texte.as_str() {
            "" | "0" | "off" | "false" | "non" => Ok(Self::Rien),
            "compte" => Ok(Self::Compte),
            autre => autre.parse().map(Self::Coeurs).map_err(|_| texte),
        }
    }
}

/// Les `n` dernières places de `economes`, s'il y en a autant.
fn dernieres(economes: usize, n: u32) -> Option<usize> {
    if n == 0 || n > economes.count_ones() {
        return None;
    }
    let mut reste = economes;
    for _ in 0..economes.count_ones() - n {
        reste &= reste - 1;
    }
    Some(reste)
}

/// Le nom et le fichier de départ d'un de ces fils.
fn est_de_fond(nom: &str, fichier: Option<&str>) -> bool {
    nom.starts_with(NOM) && fichier == Some(FICHIER)
}

/// Ce fil est tenu ici, pas par l'essai `pilote`.
pub(crate) fn garde(fil: &Fil) -> bool {
    TIENT.load(Relaxed) && choisi(fil)
}

fn choisi(fil: &Fil) -> bool {
    let nom = crate::hnh_chemin::nom_du_fil(fil);
    // Presque tous s'arrêtent au nom : le fichier de départ ne se demande qu'aux autres.
    nom.starts_with(NOM) && est_de_fond(&nom, fil.module().as_deref())
}

/// Un de ces fils.
struct Suivi {
    fil: Fil,
    /// Les places que nous lui avons données, et celles qu'il avait.
    places: Option<(usize, usize)>,
    /// Son temps de calcul au dernier regard.
    travail_us: u64,
}

impl Suivi {
    fn neuf(fil: Fil) -> Self {
        let mut s = Self { fil, places: None, travail_us: 0 };
        s.travail_us = s.calcul_us();
        s
    }

    fn calcul_us(&self) -> u64 {
        // SAFETY: notre poignée, ouverte avec le droit de lecture.
        let (noyau, calcul) = unsafe { crate::hnh_chemin::temps_de(self.fil.poignee) };
        noyau + calcul
    }

    fn siennes(&self) -> usize {
        // SAFETY: notre poignée, ouverte avec le droit de lecture.
        unsafe { masque(self.fil.poignee) }
    }

    /// Sur `places`. Il reviendra d'où il vient ; si un autre l'a déplacé depuis, là où cet autre l'a mis.
    fn tenir(&mut self, places: usize) {
        let siennes = self.siennes();
        // SAFETY: notre poignée, avec le droit de changer ses places ; Windows refuse celles que le programme n'a pas.
        if siennes != 0 && siennes != places && unsafe { SetThreadAffinityMask(self.fil.poignee, places) } != 0 {
            let avant = self.places.filter(|p| p.0 == siennes).map_or(siennes, |p| p.1);
            self.places = Some((places, avant));
        }
    }

    /// De retour où il était, sauf si un autre l'a déplacé depuis.
    fn rendre(&mut self) {
        if let Some((donnees, avant)) = self.places.take()
            && self.siennes() == donnees
        {
            // SAFETY: comme ci-dessus.
            unsafe { SetThreadAffinityMask(self.fil.poignee, avant) };
        }
    }
}

/// Un fil qu'on oublie retrouve d'abord ses places.
impl Drop for Suivi {
    fn drop(&mut self) {
        self.rendre();
    }
}

#[derive(Default)]
struct Fond {
    fils: Vec<Suivi>,
    recherche: Option<Instant>,
}

impl Fond {
    /// Un regard : les fils neufs, puis chacun sur `places` (aucune : où il était). Rend le temps de calcul pris depuis le
    /// dernier, en microsecondes.
    fn passer(&mut self, places: Option<usize>, choisi: impl Fn(&Fil) -> bool) -> u64 {
        if echu(&mut self.recherche, RECHERCHE) {
            let debut = Instant::now();
            self.fils.retain(|s| s.fil.vit());
            for tid in fils_du_programme() {
                if self.fils.iter().all(|s| s.fil.tid != tid)
                    && let Some(fil) = Fil::ouvrir(tid).filter(&choisi)
                {
                    self.fils.push(Suivi::neuf(fil));
                }
            }
            RECHERCHE_US.fetch_max(debut.elapsed().as_micros() as u64, Relaxed);
        }
        let mut pris = 0;
        for s in &mut self.fils {
            match places {
                Some(p) if s.fil.en_fond() => s.tenir(p),
                _ => s.rendre(),
            }
            let calcul = s.calcul_us();
            pris += calcul.saturating_sub(s.travail_us);
            s.travail_us = calcul.max(s.travail_us);
        }
        pris
    }

    fn tenus(&self) -> usize {
        self.fils.iter().filter(|s| s.places.is_some()).count()
    }
}

/// Le monde s'affiche : une de ses images au moins pendant les [`SORTIE`] derniers regards. Une image trop longue ne le
/// quitte pas.
struct Monde {
    images: u64,
    sans: u32,
}

impl Monde {
    const DEHORS: Self = Self { images: 0, sans: SORTIE };

    fn regarder(&mut self, images: u64) -> bool {
        self.sans = if images == self.images { self.sans.saturating_add(1) } else { 0 };
        self.images = images;
        self.sans < SORTIE
    }
}

/// Où les tenir en ce moment : dans le monde, sur `tenus` ; lâchés (le jeu attend un programme, ou une fenêtre éteinte de
/// l'essai), sur `sans`, comme sans ce réglage. Hors du monde, ou `tenus` absent : où ils étaient.
fn ou(tenus: Option<usize>, sans: Option<usize>, monde: bool, laches: bool) -> Option<usize> {
    tenus.filter(|_| monde).and_then(|p| if laches { sans } else { Some(p) })
}

/// Le jeu attend un programme de la carte (`attend`), ou en attendait un il y a moins d'[`APRES_UNE_ATTENTE`]. `derniere` : la
/// dernière fois qu'on l'a vu attendre.
fn attendu(derniere: &mut Option<Instant>, attend: bool, maintenant: Instant) -> bool {
    if attend {
        *derniere = Some(maintenant);
    }
    derniere.is_some_and(|d| maintenant.saturating_duration_since(d) < APRES_UNE_ATTENTE)
}

/// Le fil qui suit existe ; il donne des places ; l'essai `pilote` les alterne.
static SUIT: AtomicBool = AtomicBool::new(false);
static TIENT: AtomicBool = AtomicBool::new(false);
static ALTERNE: AtomicBool = AtomicBool::new(false);
/// Lui-même, pour [`reveiller`].
static FIL: OnceLock<Thread> = OnceLock::new();
/// Images du monde présentées depuis.
static IMAGES: AtomicU64 = AtomicU64::new(0);
/// Ces fils : combien, combien tenus ; depuis la dernière ligne, combien de fois lâchés parce que le jeu attendait un
/// programme, leur calcul, et la plus longue recherche.
static FILS: AtomicU32 = AtomicU32::new(0);
static TENUS: AtomicU32 = AtomicU32::new(0);
static ATTENTES: AtomicU32 = AtomicU32::new(0);
static CALCUL_US: AtomicU64 = AtomicU64::new(0);
static RECHERCHE_US: AtomicU64 = AtomicU64::new(0);
static DERNIERE: Mutex<Option<Instant>> = Mutex::new(None);

/// À appeler une fois, avant tout code du jeu. `economes` : les cœurs où il n'est pas placé (0 : aucun).
pub(crate) fn demarrer(economes: usize) {
    let demande = Demande::lire(std::env::var("LARP_HNH_FOND_PILOTE").ok().as_deref());
    let places = match demande {
        Ok(Demande::Rien) => return,
        Ok(Demande::Compte) => None,
        Ok(Demande::Coeurs(n)) if crate::hnh_coeurs::possible(economes) && dernieres(economes, n).is_some() => dernieres(economes, n),
        Ok(Demande::Coeurs(n)) => {
            tracing::warn!("fond du pilote (HNH, LARP_HNH_FOND_PILOTE) : sans objet ici ({n} cœurs économes demandés) ; rien n'est changé");
            return;
        }
        Err(mot) => {
            tracing::warn!("fond du pilote (HNH, LARP_HNH_FOND_PILOTE) : « {mot} » inconnu (un nombre de cœurs, ou compte) ; rien n'est changé");
            return;
        }
    };
    let fil = std::thread::Builder::new().name("hnh-fond".into()).spawn(move || {
        crate::host::background_thread(true);
        let (mut fond, mut monde) = (Fond::default(), Monde::DEHORS);
        let (mut derniere, mut attendait) = (None, false);
        loop {
            std::thread::park_timeout(REGARD);
            let dedans = monde.regarder(IMAGES.load(Relaxed));
            let (pilote, alterne) = (allume(Essai::Pilote), ALTERNE.load(Relaxed));
            let sans = (pilote || alterne).then_some(economes);
            let attend = attendu(&mut derniere, crate::pipeline::waited_for(), Instant::now());
            let places = ou(places, sans, dedans, attend || alterne && !pilote);
            CALCUL_US.fetch_add(fond.passer(places, choisi), Relaxed);
            ATTENTES.fetch_add(u32::from(attend && !attendait && dedans), Relaxed);
            attendait = attend;
            FILS.store(fond.fils.len() as u32, Relaxed);
            TENUS.store(fond.tenus() as u32, Relaxed);
        }
    });
    match fil {
        Ok(fil) => {
            let _ = FIL.set(fil.thread().clone());
            TIENT.store(places.is_some(), Relaxed);
            SUIT.store(true, Relaxed);
            let texte = places.map_or("où ils sont (compte)".to_owned(), |p| format!("{p:#x} dans le monde"));
            tracing::info!("fond du pilote (HNH, LARP_HNH_FOND_PILOTE) : les fils « {NOM} » restent sur {texte}");
        }
        Err(e) => tracing::warn!("fond du pilote (HNH, LARP_HNH_FOND_PILOTE) : fil non créé, rien n'est changé : {e}"),
    }
}

/// L'essai `pilote` alterne pendant cette partie.
pub(crate) fn alterner() {
    ALTERNE.store(true, Relaxed);
}

/// Un fil du jeu commence à attendre un programme de la carte : ces fils sont lâchés tout de suite, sans attendre le prochain
/// regard.
pub(crate) fn reveiller() {
    if TIENT.load(Relaxed)
        && let Some(fil) = FIL.get()
    {
        fil.unpark();
    }
}

/// Une image vient d'être présentée.
pub(crate) fn image(monde: bool) {
    if monde && SUIT.load(Relaxed) {
        IMAGES.fetch_add(1, Relaxed);
    }
}

/// La ligne, avec celle des images : au-dessus d'un demi-processeur, le pilote finit encore des programmes.
pub(crate) fn ligne(images: f64) {
    if !SUIT.load(Relaxed) {
        return;
    }
    let calcul_us = CALCUL_US.swap(0, Relaxed) as f64;
    let Some(depuis) = DERNIERE.lock().unwrap_or_else(|e| e.into_inner()).replace(Instant::now()) else { return };
    tracing::info!(
        "fond du pilote (HNH, LARP_HNH_FOND_PILOTE) : {:.2} processeurs, {:.1} ms par image ; {} fils, {} tenus ; {} attentes du \
         jeu, où ils sont lâchés ; recherche {} us au plus",
        calcul_us / depuis.elapsed().as_micros().max(1) as f64,
        calcul_us / 1e3 / images,
        FILS.load(Relaxed),
        TENUS.load(Relaxed),
        ATTENTES.swap(0, Relaxed),
        RECHERCHE_US.swap(0, Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_LOWEST, THREAD_PRIORITY_NORMAL,
    };

    #[test]
    fn coeurs_fond_lit_son_interrupteur() {
        for coupe in [None, Some(""), Some("0"), Some("off"), Some(" non ")] {
            assert_eq!(Demande::lire(coupe), Ok(Demande::Rien), "{coupe:?}");
        }
        assert_eq!(Demande::lire(Some("Compte")), Ok(Demande::Compte));
        assert_eq!(Demande::lire(Some(" 4 ")), Ok(Demande::Coeurs(4)));
        for faux in ["-1", "4,5", "quatre", "0xF"] {
            assert_eq!(Demande::lire(Some(faux)), Err(faux.to_ascii_lowercase()));
        }
        demarrer(0xFFFF_0000);
        assert!(!SUIT.load(Relaxed) && !TIENT.load(Relaxed), "absent : aucun fil n'est créé, et l'essai `pilote` les garde tous");
        image(true);
        assert_eq!(IMAGES.load(Relaxed), 0);
    }

    #[test]
    fn coeurs_fond_prend_les_derniers_coeurs() {
        for (economes, n, places) in [
            (0xFFFF_0000, 4, Some(0xF000_0000)),
            (0xFFFF_0000, 8, Some(0xFF00_0000)),
            (0xFFFF_0000, 1, Some(0x8000_0000)),
            (0xFFFF_0000, 16, Some(0xFFFF_0000)),
            (0xFFFF_0000, 17, None),
            (0xFFFF_0000, 0, None),
            (0b1011_0000, 2, Some(0b1010_0000)),
            (0, 1, None),
            (usize::MAX, 64, Some(usize::MAX)),
        ] {
            assert_eq!(dernieres(economes, n), places, "{economes:#x}, {n}");
        }
    }

    #[test]
    fn coeurs_fond_ne_prend_que_ceux_de_direct3d() {
        for (nom, fichier, veut) in [
            ("D3D Background Thread 0", Some("d3d12core.dll"), true),
            ("D3D Background Thread 15", Some("d3d12core.dll"), true),
            ("D3D Background Thread 0", Some("vodka.exe"), false),
            ("D3D Background Thread 0", Some("nvwgf2umx.dll"), false),
            ("D3D Background Thread 0", None, false),
            ("", Some("d3d12core.dll"), false),
            ("un autre D3D Background Thread", Some("d3d12core.dll"), false),
        ] {
            assert_eq!(est_de_fond(nom, fichier), veut, "{nom:?} {fichier:?}");
        }
        // Le bon nom, mais né dans ce programme-ci.
        let (tid, fil, finir) = fil_nomme("D3D Background Thread 3", THREAD_PRIORITY_LOWEST);
        assert!(!choisi(&Fil::ouvrir(tid).unwrap()));
        drop(finir);
        fil.join().unwrap();
    }

    #[test]
    fn coeurs_fond_suit_le_monde() {
        let mut m = Monde::DEHORS;
        assert!(!m.regarder(0) && !m.regarder(0), "au départ, dehors");
        for images in [3, 4] {
            assert!(m.regarder(images), "une image suffit");
            for k in 1..SORTIE {
                assert!(m.regarder(images), "{k} regards sans image ne le quittent pas");
            }
        }
        assert!(!m.regarder(4) && !m.regarder(4), "une seconde sans image : dehors");
        assert!(m.regarder(5));
    }

    #[test]
    fn coeurs_fond_laches_ils_sont_comme_sans_lui() {
        let (quatre, tous) = (Some(0xF000_0000), Some(0xFFFF_0000));
        for sans in [tous, None] {
            assert_eq!(ou(quatre, sans, true, false), quatre);
            assert_eq!(ou(quatre, sans, true, true), sans, "lâchés : comme sans ce réglage");
            for laches in [false, true] {
                assert_eq!(ou(quatre, sans, false, laches), None, "hors du monde");
                assert_eq!(ou(None, sans, true, laches), None, "`compte` ne déplace rien");
            }
        }
    }

    /// Dès que le jeu attend, et une seconde après la dernière attente.
    #[test]
    fn coeurs_fond_laisse_faire_quand_le_jeu_attend() {
        let depart = Instant::now();
        let mut derniere = None;
        assert!(!attendu(&mut derniere, false, depart), "aucune attente vue");
        // (à cet instant en ms, le jeu attend, ils sont lâchés) ; la seconde compte depuis la dernière attente vue.
        for (ms, attend, laches) in [
            (0, true, true),
            (10, false, true),
            (999, false, true),
            (1_000, false, false),
            (5_000, false, false),
            (6_000, true, true),
            (6_900, true, true),
            (7_800, false, true),
            (7_900, false, false),
        ] {
            assert_eq!(attendu(&mut derniere, attend, depart + Duration::from_millis(ms)), laches, "{ms} ms");
        }
        // Sans le réglage, réveiller ne fait rien.
        reveiller();
        assert!(FIL.get().is_none());
    }

    /// Un fil de ce nom et de ce rang, sur toutes ses places, qui calcule tant de millisecondes à chaque demande.
    fn fil_nomme(nom: &str, rang: i32) -> (u32, std::thread::JoinHandle<()>, mpsc::Sender<u64>) {
        let (tid, fil, demander, _) = fil_qui_repond(nom, rang);
        (tid, fil, demander)
    }

    /// Le même, et ce qu'il dit à la fin de chaque calcul.
    fn fil_qui_repond(nom: &str, rang: i32) -> (u32, std::thread::JoinHandle<()>, mpsc::Sender<u64>, mpsc::Receiver<u32>) {
        let (dire, su) = mpsc::channel();
        let (finir, attendre) = mpsc::channel::<u64>();
        let fil = std::thread::Builder::new()
            .name(nom.into())
            .spawn(move || {
                // SAFETY: le fil courant.
                let moi = unsafe {
                    SetThreadPriority(GetCurrentThread(), rang);
                    GetCurrentThreadId()
                };
                dire.send(moi).unwrap();
                let je = Fil::ouvrir(moi).unwrap();
                let calcul = || {
                    // SAFETY: une poignée ouverte avec le droit de lecture.
                    let (noyau, calcul) = unsafe { crate::hnh_chemin::temps_de(je.poignee) };
                    noyau + calcul
                };
                while let Ok(ms) = attendre.recv() {
                    let fin = calcul() + ms * 1_000;
                    while calcul() < fin {}
                    dire.send(0).unwrap();
                }
            })
            .unwrap();
        (su.recv().unwrap(), fil, finir, su)
    }

    fn places_de(tid: u32) -> usize {
        Suivi::neuf(Fil::ouvrir(tid).unwrap()).siennes()
    }

    fn deplacer(tid: u32, places: usize) {
        // SAFETY: une poignée ouverte juste avant, avec le droit de changer ses places.
        assert_ne!(unsafe { SetThreadAffinityMask(Fil::ouvrir(tid).unwrap().poignee, places) }, 0);
    }

    fn ranger(tid: u32, rang: i32) {
        // SAFETY: comme ci-dessus.
        unsafe { SetThreadPriority(Fil::ouvrir(tid).unwrap().poignee, rang) };
    }

    /// Tenus dans le monde, rendus dehors ; les autres ne bougent pas ; ce qu'un autre a déplacé revient où il l'avait mis.
    #[test]
    fn coeurs_fond_tient_et_rend() {
        let (a, fil_a, finir_a) = fil_nomme("hnh-essai-fond 0", THREAD_PRIORITY_LOWEST);
        let (b, fil_b, finir_b) = fil_nomme("hnh-essai-autre", THREAD_PRIORITY_LOWEST);
        let (c, fil_c, finir_c) = fil_nomme("hnh-essai-fond 1", THREAD_PRIORITY_NORMAL);
        let toutes = places_de(a);
        let choisi = |f: &Fil| crate::hnh_chemin::nom_du_fil(f).starts_with("hnh-essai-fond");
        let (Some(une), Some(deux)) = (dernieres(toutes, 1), dernieres(toutes, 2)) else { return };
        if deux == toutes {
            return;
        }
        let mut fond = Fond::default();
        fond.passer(None, choisi);
        assert_eq!((places_de(a), fond.fils.len(), fond.tenus()), (toutes, 2, 0), "dehors : trouvés, pas déplacés");
        fond.passer(Some(une), choisi);
        assert_eq!((places_de(a), places_de(b), places_de(c), fond.tenus()), (une, toutes, toutes, 1), "un fil au rang normal est attendu");
        fond.passer(None, choisi);
        assert_eq!((places_de(a), fond.tenus()), (toutes, 0));
        // D'une de nos places à l'autre (l'essai alterne) : il revient quand même d'où il vient.
        for places in [une, deux, une, deux] {
            fond.passer(Some(places), choisi);
            assert_eq!(places_de(a), places);
        }
        fond.passer(None, choisi);
        assert_eq!((places_de(a), fond.tenus()), (toutes, 0));
        // Un autre réglage le déplace pendant qu'on le tient : repris, puis rendu là où l'autre l'avait mis.
        fond.passer(Some(une), choisi);
        deplacer(a, deux);
        fond.passer(Some(une), choisi);
        assert_eq!(places_de(a), une);
        fond.passer(None, choisi);
        assert_eq!(places_de(a), deux);
        // Déplacé juste avant qu'on le rende : on n'y touche plus.
        fond.passer(Some(une), choisi);
        deplacer(a, toutes);
        fond.passer(None, choisi);
        assert_eq!(places_de(a), toutes);
        // Remonté par le pilote, il est lâché ; redescendu, repris.
        fond.passer(Some(une), choisi);
        ranger(a, THREAD_PRIORITY_NORMAL);
        fond.passer(Some(une), choisi);
        assert_eq!((places_de(a), fond.tenus()), (toutes, 0));
        ranger(a, THREAD_PRIORITY_LOWEST);
        ranger(c, THREAD_PRIORITY_LOWEST);
        fond.passer(Some(une), choisi);
        assert_eq!((places_de(a), places_de(c)), (une, une));
        // Un fil né plus tard est pris à la recherche suivante, pas avant ; un fil fini est oublié.
        let (d, fil_d, finir_d) = fil_nomme("hnh-essai-fond 2", THREAD_PRIORITY_LOWEST);
        drop(finir_c);
        fil_c.join().unwrap();
        fond.recherche = Some(Instant::now());
        fond.passer(Some(une), choisi);
        assert_eq!((places_de(d), fond.fils.len()), (toutes, 2));
        fond.recherche = None;
        fond.passer(Some(une), choisi);
        assert_eq!((places_de(d), fond.fils.len()), (une, 2));
        drop(fond);
        assert_eq!((places_de(a), places_de(d)), (toutes, toutes), "oubliés : rendus à leurs places");
        drop((finir_a, finir_b, finir_d));
        for f in [fil_a, fil_b, fil_d] {
            f.join().unwrap();
        }
    }

    /// Le calcul compté est celui pris entre deux regards, pas celui d'avant.
    #[test]
    fn coeurs_fond_compte_le_travail() {
        let (tid, fil, demander, fini) = fil_qui_repond("hnh-essai-compte", THREAD_PRIORITY_NORMAL);
        let travailler = |ms: u64| {
            demander.send(ms).unwrap();
            fini.recv().unwrap();
            std::thread::sleep(Duration::from_millis(20));
        };
        travailler(60);
        let mut fond = Fond::default();
        let choisi = |f: &Fil| f.tid == tid;
        assert!(fond.passer(None, choisi) < 60_000, "ce qu'il a fait avant qu'on le trouve ne compte pas");
        travailler(120);
        let pris = fond.passer(None, choisi);
        assert!(pris >= 120_000, "{pris}");
        assert_eq!(fond.passer(None, choisi), 0, "compté une fois");
        drop(demander);
        fil.join().unwrap();
    }

    /// Ce que coûtent une recherche parmi quatre cents fils de plus, et un regard sur seize.
    #[test]
    #[ignore = "une mesure, pas un contrôle"]
    fn coeurs_fond_ce_que_ca_coute() {
        let fils: Vec<_> = (0..400).map(|k| fil_nomme(&format!("hnh-essai-cout {k}"), THREAD_PRIORITY_LOWEST)).collect();
        let combien = fils_du_programme().len();
        let choisi = |f: &Fil| (0..16).any(|k| crate::hnh_chemin::nom_du_fil(f) == format!("hnh-essai-cout {k}"));
        let (mut recherches, mut regards) = (Vec::new(), Vec::new());
        for _ in 0..200 {
            let mut fond = Fond::default();
            let t = Instant::now();
            fond.passer(None, super::choisi);
            recherches.push(t.elapsed().as_nanos());
            fond.recherche = None;
            fond.passer(None, choisi);
            assert_eq!(fond.fils.len(), 16);
            let t = Instant::now();
            fond.passer(None, choisi);
            regards.push(t.elapsed().as_nanos());
        }
        for (nom, mut v) in [("recherche", recherches), ("regard", regards)] {
            v.sort_unstable();
            println!("{nom} ({combien} fils) : mediane {:.1} us, au plus {:.1} us", v[100] as f64 / 1e3, v[199] as f64 / 1e3);
        }
        let (fils, finir): (Vec<_>, Vec<_>) = fils.into_iter().map(|(_, f, d)| (f, d)).unzip();
        drop(finir);
        fils.into_iter().for_each(|f| f.join().unwrap());
    }
}
