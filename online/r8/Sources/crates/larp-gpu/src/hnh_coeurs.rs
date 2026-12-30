//! HNH, 29 déc. 2026 : qui va sur quels cœurs, sur un i9 à huit cœurs rapides de deux places et seize cœurs économes
//! (`LARP_HNH_COEURS`, coupé par défaut). Sur tout autre processeur, ou si le jeu n'est pas tenu aux places rapides : rien.
//!
//! `LARP_HNH_COEURS=ouvertes,petits` (ou `1`, la même chose), et `son` pour qui veut l'essayer ; un mot inconnu coupe tout.
//! Pour les alterner pendant une partie : `LARP_HNH_ESSAIS=ouvertes,divers`, avec `LARP_HNH_COEURS=petits` (l'essai `divers`,
//! qui existait, déplace alors nos petits fils avec ceux du jeu ; sans `LARP_HNH_COEURS`, il reste ce qu'il était).
//!
//! Ce que montrent les parties du 28 décembre : les fils tenus aux seize places rapides n'en remplissent que la moitié
//! (13h44) ou le tiers (15h10), et pourtant un à deux fils prêts attendent une place à tout moment, presque toujours
//! quand douze places au plus travaillent. Windows « met au repos » les places dont il croit n'avoir pas besoin, par pas
//! de 15 ms, même avec le plan « Haute performance » (il permet 0 % de cœurs rapides ouverts) : les ouvriers du jeu,
//! qui n'ont droit qu'à celles-là, s'y serrent sur huit à treize.
//!
//! - `ouvertes` : seize veilleurs, un par place rapide, au rang le plus bas qui soit. Un réveil commun toutes les
//!   [`PERIODE_US`] ; chacun dort alors sur sa place [`VEILLE_US`] (`TPAUSE`, l'état où un cœur donne tout à son autre
//!   place), puis la rend. Windows voit seize places servir ensemble un instant, et n'en ferme plus. Un fil du jeu qui
//!   arrive passe devant le veilleur ; un veilleur qui n'a pas pu passer à temps se rendort sans rien prendre.
//!   `LARP_HNH_COEURS_VEILLE=<veille en us>/<période en us>` les change.
//! - `petits` : nos trois petits fils qui suivent la carte ([`PETITS`]) sur les cœurs économes, avec ceux que le jeu a mis
//!   lui-même sous le rang normal (`divers`). Ils attendent une place rapide aussi longtemps qu'ils travaillent, et en
//!   prennent une aux ouvriers.
//! - `son` : nos fils du son ([`SON`]), et ceux du jeu comme avec `petits`. À écouter avant de le garder.
//!
//! Rien n'est changé à Windows ni à son plan d'alimentation, aucun fil du jeu n'est attaché à une place, et ni l'image ni
//! ce que la carte reçoit ne changent. Une place fixe à chaque ouvrier a été calculée : elle perd 6 à 10 ms par image
//! (`missions/rendus/coeurs.md`).

use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::SystemInformation::GetSystemCpuSetInformation;
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentProcess, GetCurrentThread, INFINITE,
    SetThreadAffinityMask, SetThreadPriority, SetThreadPriorityBoost, SetWaitableTimer, THREAD_PRIORITY_IDLE,
    TIMER_ALL_ACCESS, WaitForSingleObject, WaitOnAddress, WakeByAddressAll,
};

use crate::hnh_essais::{Essai, Fil, allume, dans_le_monde, echu, fils_du_programme, prevu};
use crate::hnh_places::garde::{dormir, possible as sait_dormir, tsc};

/// Le réveil commun des veilleurs, et le temps qu'ils tiennent leur place.
const PERIODE_US: u64 = 2_000;
const VEILLE_US: u64 = 270;
/// Un relevé des places ouvertes, pour le journal.
const RELEVE: Duration = Duration::from_millis(60);
/// Windows ferme une place en trois pas de 15 ms : un relevé trop près d'un changement dirait l'état d'avant.
const APRES_UN_CHANGEMENT: Duration = Duration::from_millis(120);

/// Nos fils qui rendent au jeu ce que la carte a fini.
const PETITS: [&str; 3] = ["larp-land", "larp-relay", "larp-late-wait"];
/// Nos fils du son, par le début de leur nom.
const SON: [&str; 3] = ["larp-apu-", "larp-dsp-", "larp XMA decoder "];

/// Ce que demande `LARP_HNH_COEURS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Demande {
    pub(crate) ouvertes: bool,
    pub(crate) petits: bool,
    pub(crate) son: bool,
}

impl Demande {
    /// Rien, ou le premier mot inconnu.
    fn lire(texte: Option<&str>) -> Result<Self, String> {
        let mut r = Self::default();
        for mot in texte.unwrap_or_default().split([',', '+']).map(str::trim) {
            match mot.to_ascii_lowercase().as_str() {
                "" | "0" | "off" | "false" | "non" => {}
                "1" | "on" | "true" | "oui" => (r.ouvertes, r.petits) = (true, true),
                "ouvertes" => r.ouvertes = true,
                "petits" => r.petits = true,
                "son" => r.son = true,
                _ => return Err(mot.to_owned()),
            }
        }
        Ok(r)
    }

    /// Les réglages de [`crate::hnh_essais`] qui vont avec, un bit chacun.
    pub(crate) fn essais(self) -> u32 {
        u32::from(self.ouvertes) << Essai::Ouvertes as u32 | u32::from(self.petits || self.son) << Essai::Divers as u32
    }

    /// Un fil de ce nom va sur les cœurs économes.
    fn choisit(self, nom: &str) -> bool {
        self.petits && PETITS.contains(&nom) || self.son && SON.iter().any(|debut| nom.starts_with(debut))
    }
}

pub(crate) fn demande() -> Demande {
    static DEMANDE: OnceLock<Demande> = OnceLock::new();
    *DEMANDE.get_or_init(|| {
        Demande::lire(std::env::var("LARP_HNH_COEURS").ok().as_deref()).unwrap_or_else(|mot| {
            tracing::warn!("cœurs (HNH, LARP_HNH_COEURS) : mot inconnu « {mot} » (ouvertes, petits, son) ; rien n'est changé");
            Demande::default()
        })
    })
}

/// Une place du processeur, comme Windows la décrit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    numero: u8,
    coeur: u8,
    /// La plus haute : les cœurs rapides.
    classe: u8,
    /// Windows l'a mise au repos : un fil qui a le choix n'y va pas.
    repos: bool,
}

/// Les places de la réponse de Windows : des fiches à la suite, chacune avec sa taille devant.
fn lire_places(mut reponse: &[u8]) -> Vec<Place> {
    /// La fiche d'aujourd'hui ; une plus longue porte la même chose au début.
    const FICHE: usize = 32;
    let mut r = Vec::new();
    while let Some(taille) = reponse.first_chunk::<4>().map(|t| u32::from_le_bytes(*t) as usize) {
        let Some(fiche) = reponse.get(..taille).filter(|f| f.len() >= FICHE) else { break };
        // Le type, à 4 (0 : une place) ; son groupe, à 12 : ce programme ne connaît que le premier.
        if fiche[4..8] == [0; 4] && fiche[12..14] == [0; 2] {
            r.push(Place { numero: fiche[14], coeur: fiche[15], classe: fiche[18], repos: fiche[19] & 1 != 0 });
        }
        reponse = &reponse[taille..];
    }
    r
}

/// Les places de ce PC en ce moment (vide : Windows n'a pas répondu).
fn places() -> Vec<Place> {
    let mut reponse = [0u64; 512];
    let mut lus = 0u32;
    // SAFETY: écrit au plus la taille donnée dans une place à nous, alignée pour ses fiches, et le nombre d'octets écrits.
    let su = unsafe {
        GetSystemCpuSetInformation(reponse.as_mut_ptr().cast(), size_of_val(&reponse) as u32, &mut lus, GetCurrentProcess(), 0)
    };
    if su == 0 {
        return Vec::new();
    }
    let octets: Vec<u8> = reponse.iter().flat_map(|m| m.to_ne_bytes()).take(lus as usize).collect();
    lire_places(&octets)
}

/// Les places rapides et les places économes, si c'est le processeur pour lequel ce réglage est fait : huit cœurs rapides à
/// deux places, seize cœurs économes à une (i9 de 13e et 14e génération), et rien d'autre.
fn reconnu(places: &[Place]) -> Option<(usize, usize)> {
    let haute = places.iter().map(|p| p.classe).max()?;
    let mut par_coeur = std::collections::BTreeMap::<(bool, u8), usize>::new();
    let mut masques = [0usize; 2];
    for p in places {
        let bit = 1usize.checked_shl(p.numero.into())?;
        let rapide = p.classe == haute;
        if (masques[0] | masques[1]) & bit != 0 {
            return None;
        }
        masques[usize::from(rapide)] |= bit;
        *par_coeur.entry((rapide, p.coeur)).or_default() += 1;
    }
    let sortes = |rapide: bool, chacun: usize| {
        let siens: Vec<usize> = par_coeur.iter().filter(|(c, _)| c.0 == rapide).map(|(_, n)| *n).collect();
        siens.iter().all(|&n| n == chacun).then_some(siens.len())
    };
    let deux_classes = places.iter().filter(|p| p.classe != haute).map(|p| p.classe).all(|c| Some(c) == places.iter().map(|p| p.classe).min());
    (sortes(true, 2) == Some(8) && sortes(false, 1) == Some(16) && deux_classes).then_some((masques[1], masques[0]))
}

/// Ce processeur est celui-là, et le jeu est tenu à ses places rapides (`economes` : les cœurs où il n'est pas).
pub(crate) fn possible(economes: usize) -> bool {
    reconnu(&places()).is_some_and(|(_, siens)| siens == economes)
}

/// Combien de places de `rapides` sont ouvertes parmi `vues` (aucune : Windows n'a pas répondu).
fn ouvertes(vues: &[Place], rapides: usize) -> Option<u32> {
    let ouverte = |p: &&Place| !p.repos && rapides.checked_shr(p.numero.into()).unwrap_or(0) & 1 != 0;
    (!vues.is_empty()).then(|| vues.iter().filter(ouverte).count() as u32)
}

/// Nos petits fils, sur les cœurs économes ou rendus à leurs places.
#[derive(Default)]
pub(crate) struct NosFils {
    fils: Vec<Fil>,
    places: bool,
    recherche: Option<Instant>,
    dits: usize,
}

impl NosFils {
    /// Aucun si `LARP_HNH_COEURS` n'en choisit pas, ou sur un autre processeur : l'essai `divers` ne touche alors que les fils
    /// du jeu, comme avant.
    pub(crate) fn demandes(economes: usize) -> Option<Self> {
        let d = demande();
        ((d.petits || d.son) && possible(economes)).then(Self::default)
    }

    /// Appelé par le fil de fond, à chaque image ou deux fois par seconde.
    pub(crate) fn passer(&mut self, veut: bool, economes: usize) {
        self.passer_avec(veut, economes, |nom| demande().choisit(nom));
        DEPLACES.store(if self.places { self.fils.len() as u32 } else { 0 }, Relaxed);
    }

    fn passer_avec(&mut self, veut: bool, economes: usize, choisit: impl Fn(&str) -> bool) {
        let cherche = veut && echu(&mut self.recherche, Duration::from_secs(10));
        if cherche {
            self.fils.retain(Fil::vit);
            for tid in fils_du_programme() {
                if self.fils.iter().all(|f| f.tid != tid)
                    && let Some(fil) = Fil::ouvrir(tid)
                    && choisit(&crate::hnh_chemin::nom_du_fil(&fil))
                {
                    self.fils.push(fil);
                }
            }
            if self.fils.len() > self.dits {
                self.dits = self.fils.len();
                tracing::info!(fils = self.dits, "cœurs (HNH, LARP_HNH_COEURS) : petits fils à nous gardés sur les cœurs économes");
            }
        }
        if cherche || veut != self.places {
            self.places = veut;
            for fil in &mut self.fils {
                fil.placer(veut.then_some(economes));
            }
        }
    }
}

/// Ce que les veilleurs et leur réveil partagent.
#[derive(Default)]
struct Veille {
    /// Un de plus à chaque réveil : les veilleurs dorment dessus.
    tour: AtomicU32,
    /// Jusqu'à quand ils tiennent leur place, au compteur du processeur.
    fin: AtomicU64,
    arret: AtomicBool,
    /// Depuis la dernière ligne : veilles tenues, et arrivées trop tard (leur place travaillait).
    tenues: AtomicU64,
    tardives: AtomicU64,
}

impl Veille {
    /// Réveille tous les veilleurs, pour `cycles`.
    fn lever(&self, cycles: u64) {
        self.fin.store(tsc() + cycles, Release);
        self.tour.fetch_add(1, Release);
        // SAFETY: une adresse à nous ; ne lit rien, réveille ceux qui y dorment.
        unsafe { WakeByAddressAll(self.tour.as_ptr().cast_const().cast()) };
    }

    /// Un veilleur, sur `place` et là seulement. Il finit avec [`Self::arret`], ou si Windows lui refuse sa place ou son
    /// rang : à un rang ordinaire, il prendrait la place d'un fil qui travaille.
    fn veiller(&self, place: usize) {
        // SAFETY: le fil courant.
        unsafe {
            let moi = GetCurrentThread();
            if SetThreadAffinityMask(moi, place) == 0 || SetThreadPriority(moi, THREAD_PRIORITY_IDLE) == 0 {
                tracing::warn!("cœurs (HNH, LARP_HNH_COEURS) : Windows refuse un veilleur à la place {place:#x}, elle n'est pas gardée");
                return;
            }
            // Windows relève un instant un fil qu'on réveille : pas ceux-ci.
            SetThreadPriorityBoost(moi, 1);
        }
        let mut vu = 0u32;
        while !self.arret.load(Acquire) {
            let tour = self.tour.load(Acquire);
            if tour == vu {
                // SAFETY: deux nombres de quatre octets, vivants pendant l'attente.
                unsafe { WaitOnAddress(self.tour.as_ptr().cast_const().cast(), (&raw const vu).cast(), 4, INFINITE) };
                continue;
            }
            vu = tour;
            let fin = self.fin.load(Acquire);
            let a_l_heure = tsc() < fin;
            while tsc() < fin && !self.arret.load(Relaxed) {
                dormir(fin);
            }
            if a_l_heure { &self.tenues } else { &self.tardives }.fetch_add(1, Relaxed);
        }
    }
}

/// Une minuterie de Windows assez fine pour une ou deux millisecondes.
struct Minuterie(HANDLE);

impl Minuterie {
    fn neuve() -> Option<Self> {
        // SAFETY: sans nom ni droits particuliers ; fermée par `Drop`.
        let h = unsafe {
            CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS)
        };
        (!h.is_null()).then_some(Self(h))
    }

    fn attendre(&self, us: u64) -> bool {
        let quand = -(us as i64 * 10);
        // SAFETY: notre minuterie, et un nombre lu pendant l'appel ; l'attente est bornée.
        unsafe {
            SetWaitableTimer(self.0, &quand, 0, None, std::ptr::null(), 0) != 0 && WaitForSingleObject(self.0, 100) == 0
        }
    }
}

impl Drop for Minuterie {
    fn drop(&mut self) {
        // SAFETY: à nous, fermée une fois.
        unsafe { CloseHandle(self.0) };
    }
}

/// La veille et la période, en microsecondes : `<veille>/<période>`, bornées ; la veille au plus la moitié de la période.
fn lire_veille(texte: Option<&str>) -> (u64, u64) {
    let lue = texte.and_then(|t| t.split_once('/')).and_then(|(v, p)| Some((v.trim().parse().ok()?, p.trim().parse().ok()?)));
    lue.filter(|&(v, p): &(u64, u64)| (50..=4_000).contains(&v) && (1_000..=15_000).contains(&p) && 2 * v <= p)
        .unwrap_or((VEILLE_US, PERIODE_US))
}

/// Les cycles du compteur dans une microseconde.
fn cycles_par_us() -> f64 {
    let (depuis, debut) = (Instant::now(), tsc());
    std::thread::sleep(Duration::from_millis(20));
    (tsc() - debut) as f64 / (depuis.elapsed().as_secs_f64() * 1e6)
}

static VEILLE: OnceLock<Arc<Veille>> = OnceLock::new();
/// Nos petits fils gardés en ce moment sur les cœurs économes.
static DEPLACES: AtomicU32 = AtomicU32::new(0);
/// Places ouvertes et relevés, sans puis avec les veilleurs, depuis la dernière ligne.
static RELEVES: [[AtomicU64; 2]; 2] = [const { [const { AtomicU64::new(0) }; 2] }; 2];

/// À appeler une fois, avant tout code du jeu ([`possible`] a déjà répondu oui si l'essai est prévu).
pub(crate) fn demarrer() {
    if !prevu(Essai::Ouvertes) {
        return;
    }
    let Some((rapides, _)) = reconnu(&places()) else { return };
    if !sait_dormir() {
        tracing::warn!("cœurs (HNH, LARP_HNH_COEURS) : ce processeur n'a pas TPAUSE, aucun veilleur");
        return;
    }
    let (veille_us, periode_us) = lire_veille(std::env::var("LARP_HNH_COEURS_VEILLE").ok().as_deref());
    let veille = Arc::new(Veille::default());
    for place in (0..usize::BITS).filter(|p| rapides >> p & 1 != 0) {
        let sienne = veille.clone();
        if let Err(e) = std::thread::Builder::new().name(format!("hnh-veille-{place}")).spawn(move || sienne.veiller(1 << place)) {
            tracing::warn!("cœurs (HNH, LARP_HNH_COEURS) : veilleur {place} non créé : {e}");
        }
    }
    let sienne = veille.clone();
    let reveil = std::thread::Builder::new().name("hnh-veilles".into()).spawn(move || {
        crate::host::background_thread(true);
        let Some(minuterie) = Minuterie::neuve() else {
            tracing::warn!("cœurs (HNH, LARP_HNH_COEURS) : aucune minuterie assez fine, les veilleurs dorment");
            return;
        };
        let cycles = (cycles_par_us() * veille_us as f64) as u64;
        reveiller(&sienne, &minuterie, periode_us, cycles, || allume(Essai::Ouvertes), dans_le_monde, |avec| {
            if let Some(n) = ouvertes(&places(), rapides) {
                RELEVES[usize::from(avec)][0].fetch_add(n.into(), Relaxed);
                RELEVES[usize::from(avec)][1].fetch_add(1, Relaxed);
            }
        });
    });
    match reveil {
        Ok(_) => {
            let _ = VEILLE.set(veille);
            tracing::info!(
                places = format!("{rapides:#x}"),
                "cœurs (HNH, LARP_HNH_COEURS) : un veilleur au rang le plus bas par place rapide, {veille_us} us toutes les {periode_us} us"
            );
        }
        Err(e) => tracing::warn!("cœurs (HNH, LARP_HNH_COEURS) : les veilleurs dorment, leur réveil n'est pas créé : {e}"),
    }
}

/// Lève les veilleurs tant que le réglage est allumé, et relève de temps en temps les places ouvertes avec et sans eux.
fn reveiller(
    veille: &Veille,
    minuterie: &Minuterie,
    periode_us: u64,
    cycles: u64,
    veut: impl Fn() -> bool,
    monde: impl Fn() -> bool,
    mut relever: impl FnMut(bool),
) {
    let (mut releve, mut change, mut avant) = (Instant::now(), Instant::now(), false);
    while !veille.arret.load(Acquire) {
        let avec = veut();
        if avec != avant {
            (avant, change) = (avec, Instant::now());
        }
        if avec && minuterie.attendre(periode_us) {
            veille.lever(cycles);
        } else {
            std::thread::sleep(Duration::from_millis(15));
        }
        if releve.elapsed() >= RELEVE && change.elapsed() >= APRES_UN_CHANGEMENT && monde() {
            releve = Instant::now();
            relever(avec);
        }
    }
}

/// La ligne, avec celle des images.
pub(crate) fn ligne(images: f64) {
    let deplaces = DEPLACES.load(Relaxed);
    let veille = VEILLE.get();
    if veille.is_none() && deplaces == 0 {
        return;
    }
    let [sans, avec] = std::array::from_fn(|i| {
        let [places, releves] = std::array::from_fn(|j| RELEVES[i][j].swap(0, Relaxed));
        if releves == 0 { "pas relevées".to_owned() } else { format!("{:.1} ({releves} relevés)", places as f64 / releves as f64) }
    });
    let compte = |n: fn(&Veille) -> &AtomicU64| veille.map_or(0.0, |v| n(v).swap(0, Relaxed) as f64 / images);
    tracing::info!(
        "cœurs (HNH, LARP_HNH_COEURS) : places rapides ouvertes sur 16, avec les veilleurs {avec}, sans {sans} ; veilles par image \
         {:.0}, trop tard {:.0} ; petits fils à nous sur les cœurs économes {deplaces}",
        compte(|v| &v.tenues),
        compte(|v| &v.tardives),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// Un processeur : (cœurs, places par cœur, classe) à la suite.
    fn processeur(sortes: &[(u8, u8, u8)]) -> Vec<Place> {
        let mut r = Vec::new();
        for &(coeurs, chacun, classe) in sortes {
            for _ in 0..coeurs {
                let coeur = r.len() as u8;
                r.extend((0..chacun).map(|k| Place { numero: coeur + k, coeur, classe, repos: false }));
            }
        }
        r
    }

    #[test]
    fn coeurs_lit_son_interrupteur() {
        for coupe in [None, Some(""), Some("0"), Some("off"), Some(" non ")] {
            assert_eq!(Demande::lire(coupe), Ok(Demande::default()), "{coupe:?}");
        }
        let d = |ouvertes, petits, son| Ok(Demande { ouvertes, petits, son });
        assert_eq!(Demande::lire(Some("1")), d(true, true, false), "le son se demande par son nom");
        assert_eq!(Demande::lire(Some("Ouvertes")), d(true, false, false));
        assert_eq!(Demande::lire(Some("petits, son")), d(false, true, true));
        assert_eq!(Demande::lire(Some("1,son")), d(true, true, true));
        assert_eq!(Demande::lire(Some("ouvertes,tout")), Err("tout".to_owned()), "un mot inconnu coupe tout");
    }

    #[test]
    fn coeurs_allume_les_essais_de_ses_mots() {
        let bits = |t: &str| Demande::lire(Some(t)).unwrap().essais();
        let [ouvertes, divers] = [Essai::Ouvertes, Essai::Divers].map(|e| 1u32 << e as u32);
        assert_eq!((bits("0"), Demande::default().essais()), (0, 0), "absent : rien n'est allumé");
        assert_eq!((bits("ouvertes"), bits("petits"), bits("son")), (ouvertes, divers, divers));
        assert_eq!(bits("1"), ouvertes | divers);
        assert!(NosFils::demandes(0xFFFF_0000).is_none(), "sans `LARP_HNH_COEURS`, `divers` ne touche aucun des nôtres");
    }

    #[test]
    fn coeurs_choisit_ses_fils_par_leur_nom() {
        let d = |t: &str| Demande::lire(Some(t)).unwrap();
        for (quoi, nom, veut) in [
            ("petits", "larp-land", true),
            ("petits", "larp-relay", true),
            ("petits", "larp-late-wait", true),
            ("petits", "larp-land-2", false),
            ("petits", "larp-submit-ahead", false),
            ("petits", "larp-apu-0", false),
            ("petits", "", false),
            ("son", "larp-apu-0", true),
            ("son", "larp-dsp-0", true),
            ("son", "larp XMA decoder 1", true),
            ("son", "larp-land", false),
            ("petits,son", "larp-land", true),
            ("ouvertes", "larp-land", false),
            ("0", "larp-land", false),
            ("0", "larp-apu-0", false),
            ("petits,son", "title-main", false),
        ] {
            assert_eq!(d(quoi).choisit(nom), veut, "{quoi} : {nom:?}");
        }
    }

    #[test]
    fn coeurs_ne_reconnait_que_ce_processeur() {
        let i9 = processeur(&[(8, 2, 1), (16, 1, 0)]);
        assert_eq!(reconnu(&i9), Some((0xFFFF, 0xFFFF_0000)));
        // Des places au repos n'y changent rien ; l'ordre des fiches non plus.
        let mut autre = i9.clone();
        autre.iter_mut().step_by(3).for_each(|p| p.repos = true);
        autre.reverse();
        assert_eq!(reconnu(&autre), Some((0xFFFF, 0xFFFF_0000)));
        for (nom, sortes) in [
            ("rien", &[][..]),
            ("i9 de 12e génération", &[(8, 2, 1), (8, 1, 0)]),
            ("i7 de 14e génération", &[(8, 2, 1), (12, 1, 0)]),
            ("i5 de 14e génération", &[(6, 2, 1), (8, 1, 0)]),
            ("sans la seconde place", &[(8, 1, 1), (16, 1, 0)]),
            ("Core Ultra 9", &[(8, 1, 2), (16, 1, 1)]),
            ("une seule sorte", &[(16, 2, 0)]),
            ("trois sortes", &[(8, 2, 2), (8, 1, 1), (8, 1, 0)]),
            ("économes à deux places", &[(8, 2, 1), (8, 2, 0)]),
            ("un cœur rapide de plus", &[(9, 2, 1), (16, 1, 0)]),
        ] {
            assert_eq!(reconnu(&processeur(sortes)), None, "{nom}");
        }
        // Un numéro donné deux fois, ou hors du premier groupe de 64.
        let mut faux = i9.clone();
        faux[3].numero = 0;
        assert_eq!(reconnu(&faux), None);
        faux[3].numero = 64;
        assert_eq!(reconnu(&faux), None);
        // Un cœur rapide à trois places et un autre à une : toujours seize, mais pas celui-là.
        let mut faux = i9;
        faux[2].coeur = faux[0].coeur;
        assert_eq!(reconnu(&faux), None);
    }

    #[test]
    fn coeurs_compte_les_places_ouvertes() {
        let mut i9 = processeur(&[(8, 2, 1), (16, 1, 0)]);
        assert_eq!(ouvertes(&i9, 0xFFFF), Some(16));
        // Trois rapides au repos ne comptent plus ; une économe, au repos ou non, ne compte jamais.
        for place in [1, 3, 14, 20] {
            i9[place].repos = true;
        }
        assert_eq!(ouvertes(&i9, 0xFFFF), Some(13));
        assert_eq!(ouvertes(&i9, 0), Some(0));
        i9[31].numero = 200;
        assert_eq!(ouvertes(&i9, 0xFFFF), Some(13), "un numéro hors du masque ne compte pas");
        assert_eq!(ouvertes(&[], 0xFFFF), None, "Windows n'a pas répondu");
    }

    /// La fiche d'une place, comme Windows l'écrit.
    fn fiche(taille: u32, sorte: u32, groupe: u16, p: Place) -> Vec<u8> {
        let mut f = vec![0xAA; taille.clamp(8, 64) as usize];
        f[..4].copy_from_slice(&taille.to_le_bytes());
        f[4..8].copy_from_slice(&sorte.to_le_bytes());
        if f.len() >= 32 {
            f[12..14].copy_from_slice(&groupe.to_le_bytes());
            (f[14], f[15], f[18], f[19]) = (p.numero, p.coeur, p.classe, 0xF0 | u8::from(p.repos));
        }
        f
    }

    #[test]
    fn coeurs_lit_la_reponse_de_windows_sans_en_sortir() {
        let p = |numero, repos| Place { numero, coeur: numero / 2, classe: 1, repos };
        let bonnes = [fiche(32, 0, 0, p(4, true)), fiche(48, 0, 0, p(5, false))].concat();
        assert_eq!(lire_places(&bonnes), [p(4, true), p(5, false)], "une fiche plus longue se lit aussi");
        // Une autre sorte de fiche, ou un autre groupe : passée ; la suivante se lit.
        let melange = [fiche(32, 1, 0, p(1, false)), fiche(32, 0, 1, p(2, false)), fiche(32, 0, 0, p(3, false))].concat();
        assert_eq!(lire_places(&melange), [p(3, false)]);
        // Coupée, trop courte, vide ou menteuse : on s'arrête là, sans boucler ni lire plus loin.
        assert_eq!(lire_places(&bonnes[..bonnes.len() - 1]), [p(4, true)]);
        for taille in [0, 1, 31, u32::MAX] {
            let suite = [fiche(32, 0, 0, p(4, true)), fiche(taille, 0, 0, p(5, false)), fiche(32, 0, 0, p(6, false))].concat();
            assert_eq!(lire_places(&suite), [p(4, true)], "taille {taille}");
        }
        assert_eq!(lire_places(&[]), []);
        assert_eq!(lire_places(&[32, 0, 0]), []);
    }

    /// La vraie réponse de ce PC : des places toutes différentes, dont celles de ce programme.
    #[test]
    fn coeurs_lit_les_places_de_ce_pc() {
        let vues = places();
        let masque = vues.iter().filter(|p| p.numero < 64).fold(0usize, |m, p| m | 1 << p.numero);
        assert_eq!(masque.count_ones() as usize, vues.len());
        // SAFETY: le fil courant.
        let miennes = unsafe { crate::hnh_essais::masque(GetCurrentThread()) };
        assert!(miennes != 0 && miennes & !masque == 0, "{miennes:#x} dans {masque:#x}");
        assert!(ouvertes(&vues, masque).is_some_and(|n| n as usize <= vues.len()));
        assert!(!possible(0), "sans cœurs économes à part, le jeu n'est pas tenu aux rapides");
    }

    #[test]
    fn coeurs_lit_la_veille_et_la_borne() {
        for (texte, lu) in [
            (Some("500/4000"), (500, 4_000)),
            (Some(" 50 / 1000 "), (50, 1_000)),
            (Some("4000/15000"), (4_000, 15_000)),
            (None, (VEILLE_US, PERIODE_US)),
            (Some("500"), (VEILLE_US, PERIODE_US)),
            (Some("49/4000"), (VEILLE_US, PERIODE_US)),
            (Some("4001/15000"), (VEILLE_US, PERIODE_US)),
            (Some("500/999"), (VEILLE_US, PERIODE_US)),
            (Some("500/15001"), (VEILLE_US, PERIODE_US)),
            (Some("2001/4000"), (VEILLE_US, PERIODE_US)),
            (Some("-1/4000"), (VEILLE_US, PERIODE_US)),
        ] {
            assert_eq!(lire_veille(texte), lu, "{texte:?}");
        }
        assert!(2 * VEILLE_US <= PERIODE_US);
    }

    /// Un fil de ce nom, sur toutes ses places, jusqu'à ce qu'on lâche le second bout.
    fn fil_nomme(nom: &str) -> (u32, std::thread::JoinHandle<()>, mpsc::Sender<()>) {
        let (dire, su) = mpsc::channel();
        let (finir, attendre) = mpsc::channel::<()>();
        let fil = std::thread::Builder::new()
            .name(nom.into())
            .spawn(move || {
                // SAFETY: le fil courant.
                dire.send(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }).unwrap();
                let _ = attendre.recv();
            })
            .unwrap();
        (su.recv().unwrap(), fil, finir)
    }

    fn masque_de(tid: u32) -> usize {
        // SAFETY: une poignée ouverte juste avant, avec le droit de lecture.
        Fil::ouvrir(tid).map_or(0, |f| unsafe { crate::hnh_essais::masque(f.poignee) })
    }

    /// Nos fils choisis vont sur les places données et retrouvent les leurs ; les autres ne bougent pas.
    #[test]
    fn coeurs_nos_fils_vont_et_reviennent() {
        let (a, fil_a, finir_a) = fil_nomme("hnh-essai-petit");
        let (b, fil_b, finir_b) = fil_nomme("hnh-essai-autre");
        let toutes = masque_de(a);
        let economes = 1usize << (usize::BITS - 1 - toutes.leading_zeros());
        if economes == toutes {
            return;
        }
        let mut nos = NosFils::default();
        let choisit = |nom: &str| nom == "hnh-essai-petit";
        nos.passer_avec(false, economes, choisit);
        assert_eq!((masque_de(a), nos.fils.len()), (toutes, 0), "éteint : aucun fil n'est même cherché");
        nos.passer_avec(true, economes, choisit);
        assert_eq!((masque_de(a), masque_de(b), nos.fils.len()), (economes, toutes, 1));
        nos.passer_avec(true, economes, choisit);
        nos.passer_avec(false, economes, choisit);
        assert_eq!((masque_de(a), masque_de(b)), (toutes, toutes));
        nos.passer_avec(true, economes, choisit);
        assert_eq!(masque_de(a), economes);
        drop(nos);
        assert_eq!(masque_de(a), toutes, "oublié : rendu à ses places");
        drop((finir_a, finir_b));
        fil_a.join().unwrap();
        fil_b.join().unwrap();
    }

    /// Vrai dès que `fait` l'est. Une minute au plus : sur un PC plein, un fil au rang le plus bas n'a un instant que toutes
    /// les quelques secondes.
    fn attendre(fait: impl Fn() -> bool) -> bool {
        let depuis = Instant::now();
        while !fait() && depuis.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(1));
        }
        fait()
    }

    /// Un veilleur dort tant qu'on ne le lève pas, tient sa place le temps dit au rang le plus bas, et rend tout de suite
    /// une veille arrivée trop tard.
    #[test]
    fn coeurs_un_veilleur_tient_sa_place_un_instant() {
        use windows_sys::Win32::System::Threading::GetThreadPriority;
        if !sait_dormir() {
            return;
        }
        let veille = Arc::new(Veille::default());
        // SAFETY: le fil courant.
        let miennes = unsafe { crate::hnh_essais::masque(GetCurrentThread()) };
        let place = 1usize << (usize::BITS - 1 - miennes.leading_zeros());
        let sienne = veille.clone();
        let fil = std::thread::Builder::new().name("hnh-essai-veilleur".into()).spawn(move || sienne.veiller(place)).unwrap();
        let trouve = || fils_du_programme().into_iter().filter_map(Fil::ouvrir).find(|f| crate::hnh_chemin::nom_du_fil(f) == "hnh-essai-veilleur");
        // SAFETY: une poignée ouverte avec le droit de lecture.
        assert!(attendre(|| trouve().is_some_and(|f| unsafe { crate::hnh_essais::masque(f.poignee) == place && GetThreadPriority(f.poignee) == THREAD_PRIORITY_IDLE })));
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!((veille.tenues.load(Relaxed), veille.tardives.load(Relaxed)), (0, 0), "personne ne l'a levé");
        // Trop tard : la fin est déjà passée.
        veille.lever(0);
        assert!(attendre(|| veille.tardives.load(Relaxed) == 1));
        // À temps, il tient sa place, et ne la rend pas avant. Un PC plein peut la lui donner après la fin : la veille est
        // refaite, deux fois plus longue à chaque fois. Au calme, aucune ne l'est (`--show-output` dit combien).
        let seconde = (cycles_par_us() * 1e6) as u64;
        let (mut cycles, mut refaites) = (seconde, 0);
        loop {
            let (debut, tardives) = (tsc(), veille.tardives.load(Relaxed));
            veille.lever(cycles);
            assert!(attendre(|| veille.tenues.load(Relaxed) + veille.tardives.load(Relaxed) > tardives), "chaque levée est comptée");
            if veille.tenues.load(Relaxed) == 1 {
                assert!(tsc() - debut >= cycles, "à temps, il tient sa place jusqu'au bout");
                break;
            }
            (cycles, refaites) = (cycles * 2, refaites + 1);
            assert!(cycles <= 32 * seconde, "jamais à temps, même pour une demi-minute");
        }
        println!("veilles arrivées trop tard et refaites : {refaites}");
        // L'arrêt n'attend pas la fin d'une veille.
        veille.lever(1_000 * seconde);
        std::thread::sleep(Duration::from_millis(20));
        veille.arret.store(true, Release);
        veille.lever(0);
        fil.join().unwrap();
    }

    /// Le réveil : rien tant que c'est éteint, des levées quand c'est allumé, des relevés du bon côté et dans le monde.
    #[test]
    fn coeurs_le_reveil_suit_le_reglage() {
        let veille = Arc::new(Veille::default());
        let (veut, monde) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(true)));
        let comptes: Arc<[AtomicU64; 2]> = Arc::default();
        let fil = {
            let (veille, veut, monde, comptes) = (veille.clone(), veut.clone(), monde.clone(), comptes.clone());
            std::thread::spawn(move || {
                let minuterie = Minuterie::neuve().unwrap();
                reveiller(&veille, &minuterie, 1_000, 0, || veut.load(Relaxed), || monde.load(Relaxed), |avec| {
                    comptes[usize::from(avec)].fetch_add(1, Relaxed);
                });
            })
        };
        let lus = || (comptes[0].load(Relaxed), comptes[1].load(Relaxed));
        std::thread::sleep(Duration::from_millis(400));
        assert!(attendre(|| lus() != (0, 0)));
        assert_eq!((veille.tour.load(Relaxed), lus().1), (0, 0), "éteint : aucun veilleur n'est levé");
        veut.store(true, Relaxed);
        // Une par milliseconde est demandée ; un PC plein peut gâcher une fenêtre, pas dix.
        let levees = |ms| {
            let avant = veille.tour.load(Relaxed);
            std::thread::sleep(Duration::from_millis(ms));
            veille.tour.load(Relaxed) - avant
        };
        assert!((0..10).any(|_| levees(400) > 20), "au rythme demandé");
        assert!(attendre(|| lus().1 > 0));
        monde.store(false, Relaxed);
        // Un relevé déjà commencé est fini deux levées plus tard.
        let tour = veille.tour.load(Relaxed);
        assert!(attendre(|| veille.tour.load(Relaxed) > tour + 2));
        let fixe = lus();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(lus(), fixe, "hors du monde, rien n'est relevé");
        veille.arret.store(true, Release);
        fil.join().unwrap();
    }
}
