//! HNH (`hnh_sound`, `LARP_HNH_SON`) : le son fini du jeu, au choix du joueur : `original`, casque ou enceintes.
//!
//! Le jeu parle lui-même à Windows : il ouvre la sortie (`IMMDevice`), y prend un client de son spatial, un flux, puis un
//! objet par voie, et toutes les 10 ms il écrit chaque voie dans le tampon de son objet. Rien de cela ne passait par
//! nous. Quand le joueur choisit un réglage, l'accroche de [`crate::spatial_fallback`] lui donne cette sortie **à travers
//! nous** ([`Passage`]) : chaque objet de Windows est entouré d'un objet à nous, qui a les mêmes fonctions et les transmet.
//!
//! - `original` : rien de ce fichier n'est sur le chemin du son. Un joueur qui y revient pendant la partie garde nos
//!   objets : tout est transmis, le jeu écrit droit dans les tampons de Windows, et nous n'y touchons pas.
//! - `enceintes` : à la fin de chaque bloc, le son est corrigé sur place ([`SurPlace`]).
//! - `casque` : le jeu ne donne que la stéréo à une sortie stéréo, donc ni l'arrière, ni le haut, ni la voie des graves. Nous
//!   lui refusons le nombre de canaux de la sortie : il prend alors sa disposition la plus complète (12 voies, 7.1.4) et la
//!   remplit dans nos tampons ; Windows reçoit les deux oreilles ([`Casque`]).
//!
//! Pour quitter `original`, passer au casque ou en sortir, le jeu doit rouvrir sa sortie. Il sait le faire seul, comme
//! quand on change de sortie dans Windows : nous levons le même signal que lui ([`Pupitre::appeler`]), ou un bloc lui
//! répond « appareil perdu » après s'être éteint en douceur. C'est un dixième de seconde de silence.
//!
//! Sur le fil du son : aucune attente, aucun fichier, aucune mémoire demandée une fois lancé. Le journal est écrit par un
//! fil à part, une fois par minute. `LARP_HNH_SON=sans` retire tout ce fichier du chemin.

mod traitement;

use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use traitement::{Casque, DROITE, Effet, GAUCHE, SurPlace, TOUTES, VOIES_MAX, place_de};

const ORIGINAL: u8 = 0;
const CASQUE: u8 = 1;
const ENCEINTES: u8 = 2;

/// Ce que le joueur demande, et ce qu'on a mesuré. Un seul dans le jeu ([`PUPITRE`]) ; chaque essai a le sien.
struct Pupitre {
    choix: AtomicU8,
    /// Augmente chaque fois que le joueur choisit le casque : une sortie ouverte avant est alors à rouvrir, une fois.
    demandes: AtomicU32,
    /// Voies que le jeu remplit dans la sortie ouverte (0 : aucune sortie), et si elles passent toutes par le casque.
    voies: AtomicU32,
    rendu: AtomicBool,
    reouvertures: AtomicU32,
    blocs: AtomicU64,
    /// Nombres à virgule positifs, par leurs bits : ils se rangent comme des entiers.
    crete: AtomicU32,
    gain: AtomicU32,
    /// Valeurs du jeu à 1 exactement ou plus : là où son dernier étage a coupé net.
    au_plafond: AtomicU64,
    temps_ns: AtomicU64,
    pire_ns: AtomicU64,
    /// Le plus petit gain du limiteur dans la dernière minute écrite au journal.
    gain_minute: AtomicU32,
    /// La sortie se rouvre parce que nous l'avons demandé, et le son y revient en montant : [`SEUL`], [`ROUVERTE`] ou
    /// [`JOUAIT`].
    rouverte: AtomicU8,
    /// La sortie ouverte ne passe pas par nous : les trois octets du jeu qui la font rouvrir ([`Pupitre::appeler`]).
    appel: AtomicPtr<u8>,
    /// Combien de fois nous les avons levés depuis le dernier choix du joueur.
    appels: AtomicU32,
    /// Sorties ouvertes pour le casque, l'une après l'autre, où Windows n'a pas pris un seul bloc.
    echecs: AtomicU32,
    /// Pourquoi le son du jeu passe tel quel malgré le choix du joueur ([`REFUS`]) ; 0 : rien à signaler.
    refus: AtomicU8,
}

/// Au moindre doute, le son d'origine : ces raisons le rendent jusqu'au prochain choix du joueur. En français, en anglais.
const REFUS: [[&str; 2]; 4] = [
    ["", ""],
    [
        "Windows a refusé cette sortie : le son du jeu passe tel quel.",
        "Windows refused this output: the game's own sound plays unchanged.",
    ],
    [
        "Le casque restait muet : le son du jeu passe tel quel.",
        "Headphones stayed silent: the game's own sound plays unchanged.",
    ],
    [
        "Calcul trop long pour ce PC : le son du jeu passe tel quel.",
        "Too slow on this PC: the game's own sound plays unchanged.",
    ],
];
/// La sortie s'ouvre de l'initiative du jeu ; de la nôtre ; de la nôtre, et le jeu jouait juste avant.
const SEUL: u8 = 0;
const ROUVERTE: u8 = 1;
const JOUAIT: u8 = 2;
const APPELS_MAX: u32 = 3;
const REFUS_OUVERTURE: u8 = 1;
const REFUS_MUET: u8 = 2;
const REFUS_LENT: u8 = 3;

const UN: u32 = 1f32.to_bits();

static PUPITRE: Pupitre = Pupitre::neuf();

impl Pupitre {
    const fn neuf() -> Pupitre {
        Pupitre {
            choix: AtomicU8::new(ORIGINAL),
            demandes: AtomicU32::new(0),
            voies: AtomicU32::new(0),
            rendu: AtomicBool::new(false),
            reouvertures: AtomicU32::new(0),
            blocs: AtomicU64::new(0),
            crete: AtomicU32::new(0),
            gain: AtomicU32::new(UN),
            au_plafond: AtomicU64::new(0),
            temps_ns: AtomicU64::new(0),
            pire_ns: AtomicU64::new(0),
            gain_minute: AtomicU32::new(UN),
            rouverte: AtomicU8::new(SEUL),
            appel: AtomicPtr::new(null_mut()),
            appels: AtomicU32::new(0),
            echecs: AtomicU32::new(0),
            refus: AtomicU8::new(0),
        }
    }

    /// Ce qui s'applique : le choix du joueur, ou le son d'origine après un refus.
    fn choix(&self) -> u8 {
        if self.refus.load(Ordering::Acquire) != 0 {
            ORIGINAL
        } else {
            self.choix.load(Ordering::Acquire)
        }
    }

    fn demander(&self, choix: u8) {
        if self.choix.swap(choix, Ordering::AcqRel) != choix {
            self.refus.store(0, Ordering::Release);
            self.echecs.store(0, Ordering::Relaxed);
            self.appels.store(0, Ordering::Relaxed);
            if choix == CASQUE {
                self.demandes.fetch_add(1, Ordering::AcqRel);
            }
            self.appeler();
        }
    }

    /// La sortie ouverte ne passe pas par nous et le joueur veut un réglage : lève l'octet que le jeu lève lui-même quand
    /// Windows change de sortie, aux mêmes conditions que lui, et il la rouvre. Trois fois au plus par choix.
    fn appeler(&self) {
        let octets = self.appel.load(Ordering::Acquire);
        if octets.is_null()
            || self.choix() == ORIGINAL
            || self.appels.load(Ordering::Relaxed) >= APPELS_MAX
        {
            return;
        }
        // SAFETY: trois octets voisins du moteur de son du jeu, qui vit autant que lui et que ses propres fils lisent et
        // écrivent ainsi.
        let [demande, en_cours, finie] =
            [0, 1, 2].map(|i| unsafe { AtomicU8::from_ptr(octets.add(i)) });
        let libre =
            en_cours.load(Ordering::Acquire) & 1 == 0 && finie.load(Ordering::Acquire) & 1 == 1;
        if libre && demande.load(Ordering::Acquire) & 1 == 0 {
            self.appels.fetch_add(1, Ordering::Relaxed);
            self.reouvertures.fetch_add(1, Ordering::Relaxed);
            self.rouverte.store(ROUVERTE, Ordering::Release);
            demande.store(1, Ordering::Release);
        }
    }

    /// Rend le son d'origine jusqu'au prochain choix du joueur.
    fn refuser(&self, raison: u8) {
        self.refus.store(raison, Ordering::Release);
    }

    /// Windows n'a pas pris le bloc du casque. Une fois, c'est une sortie débranchée, et le jeu la rouvre ; trois sorties
    /// de suite sans un seul bloc, c'est qu'il n'en veut pas.
    fn echouer(&self) {
        if self.echecs.fetch_add(1, Ordering::Relaxed) >= 2 {
            self.refuser(REFUS_OUVERTURE);
        }
    }

    /// Ce que le jeu vient d'écrire dans une voie, en lecture seule. Rend si on y entend quelque chose.
    fn entendre(&self, x: &[f32]) -> bool {
        let (mut crete, mut au_plafond) = (0f32, 0);
        for v in x {
            let v = v.abs();
            crete = crete.max(v);
            au_plafond += u64::from(v >= 1.0);
        }
        self.crete.fetch_max(crete.to_bits(), Ordering::Relaxed);
        if au_plafond > 0 {
            self.au_plafond.fetch_add(au_plafond, Ordering::Relaxed);
        }
        crete > 0.0
    }

    fn compter(&self, temps: Duration, gain: f32) {
        let temps = temps.as_nanos() as u64;
        self.blocs.fetch_add(1, Ordering::Relaxed);
        self.temps_ns.fetch_add(temps, Ordering::Relaxed);
        self.pire_ns.fetch_max(temps, Ordering::Relaxed);
        self.gain
            .fetch_min(gain.max(0.0).to_bits(), Ordering::Relaxed);
    }

    /// La ligne du journal pour la minute passée, et la remise à zéro. `None` si aucun son n'est sorti.
    fn minute(&self) -> Option<String> {
        let blocs = self.blocs.swap(0, Ordering::Relaxed);
        let crete = f32::from_bits(self.crete.swap(0, Ordering::Relaxed));
        let au_plafond = self.au_plafond.swap(0, Ordering::Relaxed);
        let gain = self.gain.swap(UN, Ordering::Relaxed);
        self.gain_minute.store(gain, Ordering::Relaxed);
        let temps = self.temps_ns.swap(0, Ordering::Relaxed);
        let pire = self.pire_ns.swap(0, Ordering::Relaxed);
        (blocs > 0).then(|| {
            format!(
                "HNH son : {}, {} voies du jeu, {blocs} blocs ; crete du jeu {crete:.3}, {au_plafond} valeurs coupees au \
                 plafond ; limiteur {:.1} dB au plus ; {:.1} us par bloc, {:.0} au pire ; {} reouvertures ; refus {}",
                self.nom(),
                self.voies.load(Ordering::Relaxed),
                en_db(gain),
                temps as f64 / blocs as f64 / 1e3,
                pire as f64 / 1e3,
                self.reouvertures.load(Ordering::Relaxed),
                self.refus.load(Ordering::Relaxed),
            )
        })
    }

    fn nom(&self) -> &'static str {
        match self.choix() {
            CASQUE if self.rendu.load(Ordering::Relaxed) => "casque",
            CASQUE => "casque (depuis la stereo)",
            ENCEINTES => "enceintes",
            _ => "original",
        }
    }

    /// Où en est le son, pour la ligne d'état de F10.
    fn statut(&self, anglais: bool) -> String {
        let selon = |phrases: [&str; 2]| phrases[usize::from(anglais)].to_owned();
        let refus = self.refus.load(Ordering::Acquire);
        if refus != 0 {
            return selon(REFUS[usize::from(refus) % REFUS.len()]);
        }
        let voies = self.voies.load(Ordering::Relaxed);
        if self.choix() == ORIGINAL {
            return selon([
                "Le son du jeu tel quel.",
                "The game's own sound, unchanged.",
            ]);
        }
        if voies == 0 {
            return selon([
                "Le son du jeu ne passe pas encore par ce réglage.",
                "The game's sound does not go through this setting yet.",
            ]);
        }
        let limiteur = en_db(
            self.gain_minute
                .load(Ordering::Relaxed)
                .min(self.gain.load(Ordering::Relaxed)),
        );
        let limiteur = match (limiteur < -0.05, anglais) {
            (false, _) => String::new(),
            (true, true) => format!(", peaks held by {:.1} dB", -limiteur),
            (true, false) => format!(", crêtes retenues de {:.1} dB", -limiteur).replace('.', ","),
        };
        let rendu = self.rendu.load(Ordering::Relaxed);
        match (self.choix(), anglais) {
            (CASQUE, false) if rendu => {
                format!("Casque : {voies} voies du jeu autour de la tête{limiteur}.")
            }
            (CASQUE, true) if rendu => {
                format!("Headphones: {voies} game channels around your head{limiteur}.")
            }
            (CASQUE, false) if voies > 2 => {
                format!("Casque : Windows place déjà les {voies} voies du jeu.")
            }
            (CASQUE, true) if voies > 2 => {
                format!("Headphones: Windows already places the game's {voies} channels.")
            }
            (CASQUE, false) => format!("Casque : relief à partir de la stéréo du jeu{limiteur}."),
            (CASQUE, true) => format!("Headphones: depth from the game's stereo{limiteur}."),
            (_, false) => format!("Enceintes : {voies} voies{limiteur}."),
            (_, true) => format!("Speakers: {voies} channels{limiteur}."),
        }
    }
}

fn en_db(gain: u32) -> f32 {
    20.0 * f32::from_bits(gain).max(1e-6).log10()
}

/// Le choix du joueur : `hnh_sound` du fichier, `LARP_HNH_SON`, ou F10. Effet au bloc suivant (10 ms).
pub fn demander(valeur: Option<f64>) {
    PUPITRE.demander(valeur.unwrap_or(0.0).clamp(0.0, 2.0) as u8);
}

/// Le dernier choix reçu.
pub fn demande() -> u8 {
    PUPITRE.choix.load(Ordering::Acquire)
}

/// La ligne d'état de F10.
pub fn statut() -> String {
    match (coupe(), anglais()) {
        (true, true) => "Turned off at launch by LARP_HNH_SON=sans.".into(),
        (true, false) => "Coupé au lancement par LARP_HNH_SON=sans.".into(),
        (false, anglais) => PUPITRE.statut(anglais),
    }
}

/// La ligne d'état en anglais ? La même règle que la fenêtre de F10 : `LARP_HNH_LANGUE` (`fr` ou `en`), sinon la langue
/// écrite à côté du menu de mods par ce qui lance le jeu, sinon le français. Lue une fois.
fn anglais() -> bool {
    static ANGLAIS: OnceLock<bool> = OnceLock::new();
    let connue = |langue: String| match langue.trim_start_matches('\u{feff}').trim() {
        "en" | "EN" => Some(true),
        "fr" | "FR" => Some(false),
        _ => None,
    };
    let du_menu = || {
        let menu = std::env::var_os("LARP_HNH_MENU_MODS").filter(|dossier| !dossier.is_empty())?;
        std::fs::read_to_string(Path::new(&menu).join("shvi").join("hnh_langue.txt")).ok()
    };
    *ANGLAIS.get_or_init(|| {
        let demandee = std::env::var("LARP_HNH_LANGUE").ok().and_then(connue);
        demandee
            .or_else(|| du_menu().and_then(connue))
            .unwrap_or(false)
    })
}

/// `LARP_HNH_SON=sans` : le jeu parle à Windows sans nous, comme avant ce fichier.
fn coupe() -> bool {
    static COUPE: OnceLock<bool> = OnceLock::new();
    *COUPE.get_or_init(|| {
        std::env::var("LARP_HNH_SON")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "sans" | "none"))
    })
}

static JOURNAL: OnceLock<fn(&str)> = OnceLock::new();

fn noter(texte: &str) {
    if let Some(ecrire) = JOURNAL.get() {
        ecrire(texte);
    }
}

/// Une fois, quand l'accroche est posée : où écrire le journal. Un fil presque toujours endormi y écrit une ligne par
/// minute, pour que le fil du son n'attende jamais un fichier.
pub fn preparer(ecrire: fn(&str)) {
    if coupe() {
        ecrire("HNH son : coupe par LARP_HNH_SON=sans");
        return;
    }
    if JOURNAL.set(ecrire).is_ok() {
        let _ = std::thread::Builder::new()
            .name("hnh-son-journal".into())
            .stack_size(256 << 10)
            .spawn(|| {
                for seconde in 1u64.. {
                    std::thread::sleep(Duration::from_secs(1));
                    // Le jeu rouvrait déjà sa sortie au moment du choix : la demande n'a pas pu partir.
                    PUPITRE.appeler();
                    if seconde.is_multiple_of(60)
                        && let Some(ligne) = PUPITRE.minute()
                    {
                        noter(&ligne);
                    }
                }
            });
    }
}

// Ce qui suit parle à Windows par ses tables de fonctions (COM), écrites à la main : l'ordre des fonctions est celui de
// `spatialaudioclient.h`, `mmdeviceapi.h` et `audioclient.h`.

type Objet = *mut c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Guid(u32, u16, u16, [u8; 8]);

const fn guid(n: u128) -> Guid {
    Guid(
        (n >> 96) as u32,
        (n >> 80) as u16,
        (n >> 64) as u16,
        (n as u64).to_be_bytes(),
    )
}

const IID_INCONNU: Guid = guid(0x00000000_0000_0000_c000_000000000046);
const IID_APPAREIL: Guid = guid(0xd666063f_1587_4e43_81f1_b948e807363f);
const IID_CLIENT: Guid = guid(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2);
const IID_SPATIAL: Guid = guid(0xbbf8e066_aaaa_49be_9a4d_fd2a858ea27f);
const IID_FLUX_BASE: Guid = guid(0xfeaaf403_c1d8_450d_aa05_e0ccee7502a8);
const IID_FLUX: Guid = guid(0xbab5f473_b423_477b_85f5_b5a332a04153);
const IID_VOIX_BASE: Guid = guid(0xcce0b8f2_8d4d_4efb_a8cf_3d6ecf1c30e0);
const IID_VOIX: Guid = guid(0xdde28967_521b_46e5_8f00_bd6f2bc8ab1d);

const BON: i32 = 0;
const SANS_INTERFACE: i32 = 0x8000_4002_u32 as i32;
const SANS_POINTEUR: i32 = 0x8000_4003_u32 as i32;
/// `AUDCLNT_E_DEVICE_INVALIDATED` : la sortie n'est plus là. Le jeu ferme tout, attend un dixième de seconde et rouvre.
const APPAREIL_PERDU: i32 = 0x8889_0004_u32 as i32;

type Interroger = unsafe extern "system" fn(Objet, *const Guid, *mut Objet) -> i32;
type Compter = unsafe extern "system" fn(Objet) -> u32;
type Agir = unsafe extern "system" fn(Objet) -> i32;
type Ouvrir = unsafe extern "system" fn(Objet, *const Guid, u32, *const c_void, *mut Objet) -> i32;
type Proprietes = unsafe extern "system" fn(Objet, u32, *mut Objet) -> i32;
type Donner = unsafe extern "system" fn(Objet, *mut Objet) -> i32;
type DonnerNombre = unsafe extern "system" fn(Objet, *mut u32) -> i32;
type Position = unsafe extern "system" fn(Objet, u32, *mut f32, *mut f32, *mut f32) -> i32;
type PlusLongBloc = unsafe extern "system" fn(Objet, *const c_void, *mut u32) -> i32;
type Accepter = unsafe extern "system" fn(Objet, *const c_void) -> i32;
type Disponible = unsafe extern "system" fn(Objet, *const Guid, *const c_void) -> i32;
type OuvrirFlux = unsafe extern "system" fn(Objet, *const Variante, *const Guid, *mut Objet) -> i32;
type Commencer = unsafe extern "system" fn(Objet, *mut u32, *mut u32) -> i32;
type OuvrirVoix = unsafe extern "system" fn(Objet, u32, *mut Objet) -> i32;
type Tampon = unsafe extern "system" fn(Objet, *mut *mut f32, *mut u32) -> i32;
type FinDeFlux = unsafe extern "system" fn(Objet, u32) -> i32;
type Placer = unsafe extern "system" fn(Objet, f32, f32, f32) -> i32;
type Volume = unsafe extern "system" fn(Objet, f32) -> i32;

/// La fonction de rang `rang` dans la table d'un objet de Windows.
///
/// # Safety
/// `objet` est un objet COM vivant, et `F` le type de sa fonction de ce rang.
unsafe fn methode<F: Copy>(objet: Objet, rang: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    // SAFETY: un objet COM commence par l'adresse de sa table ; le reste est promis par l'appelant.
    unsafe {
        let table = *objet.cast::<*const usize>();
        std::mem::transmute_copy::<usize, F>(&*table.add(rang))
    }
}

/// # Safety
/// `objet` est nul, ou un objet COM dont l'appelant rend sa référence.
unsafe fn relacher(objet: Objet) {
    if !objet.is_null() {
        // SAFETY: rang 2, `IUnknown::Release`, sur un objet vivant.
        unsafe { methode::<Compter>(objet, 2)(objet) };
    }
}

/// Un objet à nous que le jeu prend pour celui de Windows : la table d'abord, comme tout objet COM.
#[repr(C)]
struct Mandataire<T> {
    table: *const c_void,
    references: AtomicU32,
    /// L'objet de Windows, dont nous avons une référence ; nul s'il n'y en a pas derrière.
    reel: Objet,
    corps: T,
}

trait Corps: Sized + 'static {
    /// Les interfaces que nous sommes nous-mêmes ; les autres sont demandées à l'objet de Windows.
    const INTERFACES: &'static [Guid];
    fn table() -> *const c_void;
}

#[repr(transparent)]
struct Table<const N: usize>([*const c_void; N]);
// SAFETY: des adresses de fonctions, jamais écrites.
unsafe impl<const N: usize> Sync for Table<N> {}

fn neuf<T: Corps>(reel: Objet, corps: T) -> Objet {
    Box::into_raw(Box::new(Mandataire {
        table: T::table(),
        references: AtomicU32::new(1),
        reel,
        corps,
    }))
    .cast()
}

/// # Safety
/// `this` vient de [`neuf`] avec ce `T`, et l'appelant en tient une référence.
unsafe fn moi<'a, T: Corps>(this: Objet) -> &'a Mandataire<T> {
    // SAFETY: promis par l'appelant : COM ne donne à une fonction que l'objet de sa table.
    unsafe { &*this.cast::<Mandataire<T>>() }
}

unsafe extern "system" fn interroger<T: Corps>(
    this: Objet,
    iid: *const Guid,
    sortie: *mut Objet,
) -> i32 {
    if iid.is_null() || sortie.is_null() {
        return SANS_POINTEUR;
    }
    // SAFETY: appelée par COM sur notre objet ; `iid` et `sortie` sont valides.
    unsafe {
        let p = moi::<T>(this);
        let iid_lu = iid.read_unaligned();
        if iid_lu == IID_INCONNU || T::INTERFACES.contains(&iid_lu) {
            p.references.fetch_add(1, Ordering::Relaxed);
            sortie.write(this);
            return BON;
        }
        if p.reel.is_null() {
            sortie.write(null_mut());
            return SANS_INTERFACE;
        }
        methode::<Interroger>(p.reel, 0)(p.reel, iid, sortie)
    }
}

unsafe extern "system" fn prendre<T: Corps>(this: Objet) -> u32 {
    // SAFETY: appelée par COM sur notre objet.
    unsafe { moi::<T>(this) }
        .references
        .fetch_add(1, Ordering::Relaxed)
        + 1
}

unsafe extern "system" fn lacher<T: Corps>(this: Objet) -> u32 {
    // SAFETY: appelée par COM sur notre objet ; à la dernière référence, plus personne ne le lit.
    unsafe {
        let reste = moi::<T>(this).references.fetch_sub(1, Ordering::AcqRel) - 1;
        if reste == 0 {
            let boite = Box::from_raw(this.cast::<Mandataire<T>>());
            let reel = boite.reel;
            drop(boite);
            relacher(reel);
        }
        reste
    }
}

/// La sortie à donner au jeu pour qu'il l'ouvre à travers nous, le temps de cette ouverture.
pub struct Passage {
    vrai: Objet,
    notre: Objet,
    pupitre: &'static Pupitre,
}

impl Passage {
    /// Entoure `appareil` si le joueur a choisi un réglage ; sinon, ou avec `LARP_HNH_SON=sans`, il est donné tel quel.
    ///
    /// # Safety
    /// `appareil` est nul ou un `IMMDevice` vivant plus longtemps que ce passage.
    pub unsafe fn neuf(appareil: *mut c_void) -> Passage {
        // SAFETY: promis par l'appelant.
        unsafe { Passage::avec(appareil, &PUPITRE, !coupe()) }
    }

    /// # Safety
    /// Comme [`Passage::neuf`].
    unsafe fn avec(vrai: Objet, pupitre: &'static Pupitre, permis: bool) -> Passage {
        // Une sortie rouverte à notre demande passe par nous même pour le son d'origine, qui y remonte en douceur ; après
        // un refus, jamais.
        let voulu = pupitre.choix() != ORIGINAL || pupitre.rouverte.load(Ordering::Acquire) != SEUL;
        let refuse = pupitre.refus.load(Ordering::Acquire) != 0;
        if vrai.is_null() || !permis || !voulu || refuse {
            return Passage {
                vrai,
                notre: null_mut(),
                pupitre,
            };
        }
        // SAFETY: rang 1, `IUnknown::AddRef` : la référence que notre objet rendra.
        unsafe { methode::<Compter>(vrai, 1)(vrai) };
        let ouverture = Ouverture {
            pupitre,
            casque: pupitre.choix() == CASQUE,
            demande: pupitre.demandes.load(Ordering::Acquire),
        };
        Passage {
            vrai,
            notre: neuf(vrai, Appareil(ouverture)),
            pupitre,
        }
    }

    /// L'appareil à donner au jeu.
    pub fn appareil(&self) -> *mut c_void {
        if self.notre.is_null() {
            self.vrai
        } else {
            self.notre
        }
    }

    /// Si le jeu reçoit notre objet, et non celui de Windows.
    pub fn entoure(&self) -> bool {
        !self.notre.is_null()
    }

    /// Le jeu n'a pu ouvrir cette sortie que sans nous : le son d'origine, jusqu'au prochain choix du joueur.
    pub fn retirer(&mut self) {
        // SAFETY: la référence prise à la création.
        unsafe { relacher(std::mem::replace(&mut self.notre, null_mut())) };
        self.pupitre.refuser(REFUS_OUVERTURE);
        noter("HNH son : sortie ouverte sans nous seulement, le son du jeu passe tel quel");
    }

    /// Le jeu a ouvert sa sortie. `octets` : ceux qui la lui font rouvrir ([`Pupitre::appeler`]) si elle est sans nous,
    /// ou nul s'il ne faut pas la rouvrir.
    pub fn ouverte(&self, octets: *mut u8) {
        let octets = if self.entoure() || coupe() {
            null_mut()
        } else {
            self.pupitre.rouverte.store(SEUL, Ordering::Release);
            octets
        };
        self.pupitre.appel.store(octets, Ordering::Release);
    }
}

impl Drop for Passage {
    fn drop(&mut self) {
        // SAFETY: la référence prise à la création.
        unsafe { relacher(self.notre) };
    }
}

/// Le choix du joueur au moment où le jeu ouvre sa sortie.
#[derive(Clone, Copy)]
struct Ouverture {
    pupitre: &'static Pupitre,
    casque: bool,
    demande: u32,
}

/// `IMMDevice`.
struct Appareil(Ouverture);

static TABLE_APPAREIL: Table<7> = Table([
    interroger::<Appareil> as *const c_void,
    prendre::<Appareil> as *const c_void,
    lacher::<Appareil> as *const c_void,
    appareil_ouvrir as *const c_void,
    appareil_proprietes as *const c_void,
    appareil_nom as *const c_void,
    appareil_etat as *const c_void,
]);

impl Corps for Appareil {
    const INTERFACES: &'static [Guid] = &[IID_APPAREIL];
    fn table() -> *const c_void {
        (&raw const TABLE_APPAREIL).cast()
    }
}

unsafe extern "system" fn appareil_ouvrir(
    this: Objet,
    iid: *const Guid,
    contexte: u32,
    parametres: *const c_void,
    sortie: *mut Objet,
) -> i32 {
    // SAFETY: le jeu appelle `IMMDevice::Activate` ; ses arguments passent tels quels.
    unsafe {
        let p = moi::<Appareil>(this);
        let ouverture = p.corps.0;
        let voulu = if iid.is_null() {
            IID_INCONNU
        } else {
            iid.read_unaligned()
        };
        if ouverture.casque && voulu == IID_CLIENT && !sortie.is_null() {
            // Le jeu n'en demande que le nombre de canaux de la sortie. Sans réponse, il prend toutes ses voies.
            sortie.write(null_mut());
            return SANS_INTERFACE;
        }
        let hr = methode::<Ouvrir>(p.reel, 3)(p.reel, iid, contexte, parametres, sortie);
        if hr >= 0 && voulu == IID_SPATIAL && !sortie.is_null() && !(*sortie).is_null() {
            sortie.write(neuf(*sortie, Spatial(ouverture)));
        }
        hr
    }
}

unsafe extern "system" fn appareil_proprietes(this: Objet, acces: u32, sortie: *mut Objet) -> i32 {
    // SAFETY: `IMMDevice::OpenPropertyStore`, tel quel.
    unsafe {
        let reel = moi::<Appareil>(this).reel;
        methode::<Proprietes>(reel, 4)(reel, acces, sortie)
    }
}

unsafe extern "system" fn appareil_nom(this: Objet, sortie: *mut Objet) -> i32 {
    // SAFETY: `IMMDevice::GetId`, tel quel.
    unsafe {
        let reel = moi::<Appareil>(this).reel;
        methode::<Donner>(reel, 5)(reel, sortie)
    }
}

unsafe extern "system" fn appareil_etat(this: Objet, sortie: *mut u32) -> i32 {
    // SAFETY: `IMMDevice::GetState`, tel quel.
    unsafe {
        let reel = moi::<Appareil>(this).reel;
        methode::<DonnerNombre>(reel, 6)(reel, sortie)
    }
}

/// `ISpatialAudioClient`.
struct Spatial(Ouverture);

static TABLE_SPATIAL: Table<11> = Table([
    interroger::<Spatial> as *const c_void,
    prendre::<Spatial> as *const c_void,
    lacher::<Spatial> as *const c_void,
    spatial_position as *const c_void,
    spatial_masque as *const c_void,
    spatial_mobiles as *const c_void,
    spatial_formats as *const c_void,
    spatial_plus_long_bloc as *const c_void,
    spatial_accepter as *const c_void,
    spatial_disponible as *const c_void,
    spatial_ouvrir_flux as *const c_void,
]);

impl Corps for Spatial {
    const INTERFACES: &'static [Guid] = &[IID_SPATIAL];
    fn table() -> *const c_void {
        (&raw const TABLE_SPATIAL).cast()
    }
}

unsafe extern "system" fn spatial_position(
    this: Objet,
    genre: u32,
    x: *mut f32,
    y: *mut f32,
    z: *mut f32,
) -> i32 {
    // SAFETY: `ISpatialAudioClient::GetStaticObjectPosition` ; les trois pointeurs sont vérifiés avant d'y écrire.
    unsafe {
        let p = moi::<Spatial>(this);
        if p.corps.0.casque
            && let Some(place) = place_de(genre)
            && ![x, y, z].iter().any(|o| o.is_null())
        {
            let [a, b, c] = place.direction();
            x.write(a);
            y.write(b);
            z.write(c);
            return BON;
        }
        methode::<Position>(p.reel, 3)(p.reel, genre, x, y, z)
    }
}

unsafe extern "system" fn spatial_masque(this: Objet, masque: *mut u32) -> i32 {
    // SAFETY: `ISpatialAudioClient::GetNativeStaticObjectTypeMask`.
    unsafe {
        let p = moi::<Spatial>(this);
        let hr = methode::<DonnerNombre>(p.reel, 4)(p.reel, masque);
        if hr >= 0 && p.corps.0.casque && !masque.is_null() {
            masque.write(TOUTES);
        }
        hr
    }
}

unsafe extern "system" fn spatial_mobiles(this: Objet, nombre: *mut u32) -> i32 {
    // SAFETY: `ISpatialAudioClient::GetMaxDynamicObjectCount`, tel quel.
    unsafe {
        let reel = moi::<Spatial>(this).reel;
        methode::<DonnerNombre>(reel, 5)(reel, nombre)
    }
}

unsafe extern "system" fn spatial_formats(this: Objet, sortie: *mut Objet) -> i32 {
    // SAFETY: `ISpatialAudioClient::GetSupportedAudioObjectFormatEnumerator`, tel quel.
    unsafe {
        let reel = moi::<Spatial>(this).reel;
        methode::<Donner>(reel, 6)(reel, sortie)
    }
}

unsafe extern "system" fn spatial_plus_long_bloc(
    this: Objet,
    format: *const c_void,
    trames: *mut u32,
) -> i32 {
    // SAFETY: `ISpatialAudioClient::GetMaxFrameCount`, tel quel.
    unsafe {
        let reel = moi::<Spatial>(this).reel;
        methode::<PlusLongBloc>(reel, 7)(reel, format, trames)
    }
}

unsafe extern "system" fn spatial_accepter(this: Objet, format: *const c_void) -> i32 {
    // SAFETY: `ISpatialAudioClient::IsAudioObjectFormatSupported`, tel quel.
    unsafe {
        let reel = moi::<Spatial>(this).reel;
        methode::<Accepter>(reel, 8)(reel, format)
    }
}

unsafe extern "system" fn spatial_disponible(
    this: Objet,
    iid: *const Guid,
    info: *const c_void,
) -> i32 {
    // SAFETY: `ISpatialAudioClient::IsSpatialAudioStreamAvailable`, tel quel.
    unsafe {
        let reel = moi::<Spatial>(this).reel;
        methode::<Disponible>(reel, 9)(reel, iid, info)
    }
}

/// `PROPVARIANT` quand elle porte des octets (`VT_BLOB`).
#[repr(C)]
#[derive(Clone, Copy)]
struct Variante {
    genre: u16,
    reserve: [u16; 3],
    taille: u32,
    octets: *const u8,
}
const VT_BLOB: u16 = 0x41;

/// `SpatialAudioObjectRenderStreamActivationParams`, sans espace entre ses champs.
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
struct Demande {
    format: *const u8,
    masque: u32,
    mobiles_min: u32,
    mobiles_max: u32,
    categorie: u32,
    evenement: Objet,
    notification: Objet,
}
const _: () = assert!(size_of::<Variante>() == 24 && size_of::<Demande>() == 0x28);

/// La demande du jeu et la fréquence de son format, si c'est le cas que nous savons traiter : des voies fixes, en
/// nombres à virgule de 32 bits, une voie par objet.
///
/// # Safety
/// `variante` est nulle ou une `PROPVARIANT` valide, avec ses octets.
unsafe fn lire_demande(variante: *const Variante) -> Option<(Demande, f64)> {
    // SAFETY: promis par l'appelant ; rien n'est lu au-delà des tailles annoncées.
    unsafe {
        let variante = variante.as_ref()?;
        if variante.genre != VT_BLOB
            || variante.taille as usize != size_of::<Demande>()
            || variante.octets.is_null()
        {
            return None;
        }
        let demande = variante.octets.cast::<Demande>().read_unaligned();
        let format = demande.format;
        if format.is_null() || demande.mobiles_max != 0 {
            return None;
        }
        // WAVEFORMATEX : genre, voies, fréquence, ..., bits à l'octet 14, taille de la suite à l'octet 16.
        let mot = |a: usize| format.add(a).cast::<u16>().read_unaligned();
        let virgule = match mot(0) {
            3 => true,
            0xFFFE => mot(16) >= 22 && format.add(24).cast::<u32>().read_unaligned() == 3,
            _ => false,
        };
        let frequence = format.add(4).cast::<u32>().read_unaligned();
        (virgule && mot(2) == 1 && mot(14) == 32 && (32_000..=96_000).contains(&frequence))
            .then_some((demande, f64::from(frequence)))
    }
}

unsafe extern "system" fn spatial_ouvrir_flux(
    this: Objet,
    parametres: *const Variante,
    iid: *const Guid,
    sortie: *mut Objet,
) -> i32 {
    // SAFETY: `ISpatialAudioClient::ActivateSpatialAudioStream` ; les paramètres du jeu, ou leur copie où seules les
    // voies changent, vivante pendant l'appel.
    unsafe {
        let p = moi::<Spatial>(this);
        let ouvrir = methode::<OuvrirFlux>(p.reel, 10);
        let notre = !iid.is_null() && iid.read_unaligned() == IID_FLUX && !sortie.is_null();
        let Some((demande, fs)) = lire_demande(parametres).filter(|_| notre) else {
            noter("HNH son : le jeu demande un flux inconnu, donne tel quel");
            return ouvrir(p.reel, parametres, iid, sortie);
        };
        let ouverture = p.corps.0;
        let masque = demande.masque;
        let stereo = GAUCHE | DROITE;
        // Une sortie qui accepte des objets mobiles a le son spatial de Windows (Sonic, Atmos) : le jeu la remplit tel quel,
        // sans un second relief par-dessus. Le masque natif ne le dit pas : le vrai Windows répond 0xffffe (toutes les voies,
        // hauteur comprise) sur toutes les sorties, même sans son spatial.
        let mut mobiles = 0;
        let hr = methode::<DonnerNombre>(p.reel, 5)(p.reel, &mut mobiles);
        let relief_windows = hr >= 0 && mobiles > 0;
        let rendu = ouverture.casque
            && !relief_windows
            && masque & stereo == stereo
            && masque & !stereo & TOUTES != 0;
        let hr = if rendu {
            let demande = Demande {
                masque: stereo,
                ..demande
            };
            let variante = Variante {
                octets: (&raw const demande).cast(),
                ..*parametres
            };
            ouvrir(p.reel, &variante, iid, sortie)
        } else {
            ouvrir(p.reel, parametres, iid, sortie)
        };
        // Le jeu n'accepte que zéro.
        if hr != BON || (*sortie).is_null() {
            return hr;
        }
        let voies = masque.count_ones();
        let pupitre = ouverture.pupitre;
        pupitre.rendu.store(rendu, Ordering::Relaxed);
        noter(&format!(
            "HNH son : sortie ouverte, {}, {voies} voies du jeu (masque {masque:#x}), {fs} Hz",
            pupitre.nom()
        ));
        let partage = Partage {
            ouverture,
            voies,
            rendu,
            relief_windows,
            eteint: AtomicBool::new(false),
            refus: AtomicU32::new(0),
            etat: Mutex::new(Etat::neuf(fs, rendu)),
        };
        let rouverte = pupitre.rouverte.swap(SEUL, Ordering::AcqRel);
        if rouverte != SEUL {
            partage.etat().montee = 0.0;
        }
        partage.etat().patience = Some(PATIENCE[usize::from(rouverte) % PATIENCE.len()]);
        sortie.write(neuf(*sortie, Flux(Arc::new(partage))));
        hr
    }
}

/// Ce que le flux et ses voix ont en commun ; vivant tant que l'un d'eux l'est.
struct Partage {
    ouverture: Ouverture,
    /// Combien de voies le jeu remplit.
    voies: u32,
    /// Toutes les voies du jeu passent par le casque : il remplit nos tampons, Windows ne reçoit que deux voies.
    rendu: bool,
    /// Windows donne déjà du relief à cette sortie.
    relief_windows: bool,
    /// Le dernier bloc a été rendu en s'éteignant : la sortie peut être rouverte sans claquement.
    eteint: AtomicBool,
    /// Combien de fois nous avons répondu « appareil perdu ». Un jeu qui ne rouvre pas sa sortie la garde.
    refus: AtomicU32,
    etat: Mutex<Etat>,
}

impl Partage {
    /// Un seul fil s'en sert, sauf quand le jeu ferme sa sortie : ce verrou n'attend pas.
    fn etat(&self) -> MutexGuard<'_, Etat> {
        self.etat.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Si le choix du joueur demande une autre disposition que celle de cette sortie. Une sortie ouverte après sa
    /// dernière demande ne l'est jamais deux fois : si le jeu n'a donné que la stéréo, le casque s'en contente.
    fn a_rouvrir(&self) -> bool {
        if self.refus.load(Ordering::Relaxed) >= REFUS_MAX {
            return false;
        }
        let Ouverture {
            pupitre, demande, ..
        } = self.ouverture;
        let casque = pupitre.choix() == CASQUE;
        if self.rendu {
            !casque
        } else {
            casque && pupitre.demandes.load(Ordering::Acquire) != demande
        }
    }
}

struct Etat {
    /// Échantillons par voie du bloc en cours ; 0 entre deux blocs.
    trames: usize,
    voix: Vec<Voie>,
    /// Les deux objets de Windows quand tout passe par le casque ; nuls avant le premier bloc.
    oreilles: [Objet; 2],
    casque: Option<Box<Casque>>,
    sur_place: SurPlace,
    /// Le retour du son après une réouverture que nous avons demandée : de 0 à 1 en 20 ms, dès que le jeu joue.
    montee: f32,
    pas: f32,
    /// Blocs muets encore admis avant de croire à une panne ; `None` dès que le jeu a joué.
    patience: Option<u32>,
    /// Blocs depuis le dernier son du jeu, et blocs trop longs à calculer (moins ceux qui vont bien).
    silence: u32,
    lents: u32,
}
// SAFETY: les objets de Windows acceptent tout fil ; les tampons ne servent que pendant un bloc, derrière le verrou.
unsafe impl Send for Etat {}

struct Voie {
    genre: u32,
    vivante: bool,
    volume: f32,
    /// Où le jeu a écrit dans ce bloc ; nul s'il n'a rien demandé.
    tampon: *mut f32,
    longueur: usize,
    /// Notre tampon, quand tout passe par le casque.
    prive: Vec<f32>,
}

impl Etat {
    fn neuf(fs: f64, rendu: bool) -> Etat {
        Etat {
            trames: 0,
            voix: Vec::with_capacity(VOIES_MAX),
            oreilles: [null_mut(); 2],
            casque: rendu.then(|| Box::new(Casque::neuf(fs))),
            sur_place: SurPlace::neuf(fs),
            montee: 1.0,
            pas: (1.0 / (0.020 * fs)) as f32,
            patience: None,
            silence: u32::MAX,
            lents: 0,
        }
    }

    fn commencer(&mut self, trames: usize, rendu: bool) {
        self.trames = trames;
        for voie in &mut self.voix {
            voie.tampon = null_mut();
            voie.longueur = 0;
            if rendu {
                // Ce que le jeu n'écrit pas reste silencieux.
                voie.prive.clear();
                voie.prive.resize(trames, 0.0);
            }
        }
    }

    /// Une place pour une voix de plus ; son rang.
    fn ajouter(&mut self, genre: u32, rendu: bool) -> usize {
        let prive = if rendu {
            vec![0.0; self.trames]
        } else {
            Vec::new()
        };
        let voie = Voie {
            genre,
            vivante: true,
            volume: 1.0,
            tampon: null_mut(),
            longueur: 0,
            prive,
        };
        match self.voix.iter().position(|v| !v.vivante) {
            Some(rang) => {
                self.voix[rang] = voie;
                rang
            }
            None => {
                self.voix.push(voie);
                self.voix.len() - 1
            }
        }
    }

    /// Le jeu a écrit dans les tampons de Windows : les corrige là, si le joueur l'a demandé. Rend le gain du limiteur.
    fn corriger(&mut self, pupitre: &Pupitre, relief_windows: bool, eteindre: bool) -> f32 {
        let mut vues: [(u32, &mut [f32]); VOIES_MAX] =
            std::array::from_fn(|_| (0, Default::default()));
        let mut nombre = 0;
        for voie in self
            .voix
            .iter()
            .filter(|v| v.vivante && !v.tampon.is_null())
            .take(VOIES_MAX)
        {
            let longueur = voie.longueur.min(self.trames);
            // SAFETY: le tampon que Windows vient de donner pour ce bloc, un par objet, à nous jusqu'à la fin du bloc.
            vues[nombre] = (voie.genre, unsafe {
                std::slice::from_raw_parts_mut(voie.tampon, longueur)
            });
            nombre += 1;
        }
        let vues = &mut vues[..nombre];
        let mut sonne = false;
        for (_, x) in vues.iter() {
            sonne |= pupitre.entendre(x);
        }
        self.silence = if sonne {
            0
        } else {
            self.silence.saturating_add(1)
        };
        let a = |genre: u32| vues.iter().any(|v| v.0 == genre);
        let effet = match pupitre.choix() {
            _ if eteindre => self.sur_place.effet(),
            CASQUE if relief_windows => Effet::Aucun,
            CASQUE if a(GAUCHE) && a(DROITE) => Effet::Casque,
            ENCEINTES => Effet::Enceintes,
            _ => Effet::Aucun,
        };
        self.sur_place.passer(effet, vues);
        if eteindre || self.montee < 1.0 {
            let depart = self.montee;
            let debut = premier_son(depart, vues.iter().map(|v| &*v.1));
            for (_, x) in vues.iter_mut() {
                self.montee = nuancer(x, depart, self.pas, debut, eteindre);
            }
        }
        self.sur_place.plus_bas
    }

    /// Le jeu a rempli nos tampons : les deux oreilles vont à Windows. Rend sa réponse et le gain du limiteur.
    ///
    /// # Safety
    /// `flux` est le flux de Windows de cet état, entre son début et sa fin de bloc.
    unsafe fn rendre(&mut self, flux: Objet, pupitre: &Pupitre, eteindre: bool) -> (i32, f32) {
        let Etat {
            trames,
            voix,
            oreilles,
            casque: Some(casque),
            montee,
            pas,
            patience,
            silence,
            ..
        } = self
        else {
            return (BON, 1.0);
        };
        let mut entrees: [(u32, f32, &[f32]); VOIES_MAX] = [(0, 0.0, &[]); VOIES_MAX];
        let (mut nombre, mut sonne) = (0, false);
        for voie in voix
            .iter()
            .filter(|v| v.vivante && !v.tampon.is_null())
            .take(VOIES_MAX)
        {
            sonne |= pupitre.entendre(&voie.prive);
            entrees[nombre] = (voie.genre, voie.volume, &voie.prive);
            nombre += 1;
        }
        *silence = if sonne { 0 } else { silence.saturating_add(1) };
        match patience {
            _ if sonne => *patience = None,
            Some(0) => {
                *patience = None;
                pupitre.refuser(REFUS_MUET);
            }
            Some(reste) => *reste -= 1,
            None => {}
        }
        let rendues = casque.rendre(*trames, &entrees[..nombre]);
        let depart = *montee;
        let debut = premier_son(depart, rendues.iter().map(|x| &x[..]));
        for ((genre, objet), x) in [GAUCHE, DROITE].into_iter().zip(oreilles).zip(rendues) {
            if eteindre || depart < 1.0 {
                *montee = nuancer(x, depart, *pas, debut, eteindre);
            }
            // SAFETY: le flux et ses objets sont vivants ; Windows donne un tampon d'`octets` octets, valide jusqu'à la fin
            // du bloc, et il ne recouvre pas le nôtre.
            unsafe {
                if objet.is_null() {
                    let hr = methode::<OuvrirVoix>(flux, 10)(flux, genre, objet);
                    if hr < 0 || objet.is_null() {
                        *objet = null_mut();
                        pupitre.echouer();
                        return (APPAREIL_PERDU, 1.0);
                    }
                }
                let (mut tampon, mut octets) = (null_mut::<f32>(), 0u32);
                let hr = methode::<Tampon>(*objet, 3)(*objet, &mut tampon, &mut octets);
                if hr < 0 || tampon.is_null() {
                    pupitre.echouer();
                    return (APPAREIL_PERDU, 1.0);
                }
                let longueur = x.len().min(octets as usize / size_of::<f32>());
                std::ptr::copy_nonoverlapping(x.as_ptr(), tampon, longueur);
            }
        }
        pupitre.echecs.store(0, Ordering::Relaxed);
        (BON, casque.limiteur.plus_bas)
    }
}

/// Où commence la montée : au premier échantillon qui n'est pas nul, toutes voies ensemble ; `usize::MAX` s'il n'y en a pas.
fn premier_son<'a>(depart: f32, voies: impl Iterator<Item = &'a [f32]>) -> usize {
    if depart > 0.0 {
        return 0;
    }
    voies
        .filter_map(|x| x.iter().position(|v| *v != 0.0))
        .min()
        .unwrap_or(usize::MAX)
}

/// Autour d'une réouverture, jamais de claquement : le dernier bloc descend jusqu'au silence (`eteindre`), et le premier
/// son remonte de `depart` jusqu'à 1. Rend le niveau atteint, qui reste à 0 tant que le jeu ne joue rien.
fn nuancer(x: &mut [f32], depart: f32, pas: f32, debut: usize, eteindre: bool) -> f32 {
    let (longueur, mut part) = (x.len(), depart);
    for (i, v) in x.iter_mut().enumerate() {
        if i >= debut {
            part = (part + pas).min(1.0);
        }
        *v *= part;
        if eteindre {
            *v *= (longueur - 1 - i) as f32 / longueur as f32;
        }
    }
    part
}

/// Un bloc de 10 ms calculé en plus de 2,5 ms est trop long : s'il y en a trop, le son d'origine revient.
const TROP_LONG: Duration = Duration::from_micros(if cfg!(debug_assertions) {
    100_000
} else {
    2_500
});
const LENTS_MAX: u32 = 50;
/// Combien de blocs muets sont admis dans une sortie neuve, avant de croire à une panne et de rendre le son d'origine : trois
/// minutes quand le jeu l'ouvre seul (il charge peut-être), une minute quand c'est nous, trois secondes s'il jouait juste
/// avant.
const PATIENCE: [u32; 3] = [18_000, 6_000, 300];
/// Le jeu jouait s'il s'est tu il y a moins d'une demi-seconde.
const SILENCE_COURT: u32 = 50;
/// Trois secondes à répondre « appareil perdu » à un jeu qui ne rouvre rien.
const REFUS_MAX: u32 = 300;

/// `ISpatialAudioObjectRenderStream`.
struct Flux(Arc<Partage>);

static TABLE_FLUX: Table<11> = Table([
    interroger::<Flux> as *const c_void,
    prendre::<Flux> as *const c_void,
    lacher::<Flux> as *const c_void,
    flux_mobiles as *const c_void,
    flux_service as *const c_void,
    flux_demarrer as *const c_void,
    flux_arreter as *const c_void,
    flux_vider as *const c_void,
    flux_commencer as *const c_void,
    flux_finir as *const c_void,
    flux_ouvrir_voix as *const c_void,
]);

impl Corps for Flux {
    const INTERFACES: &'static [Guid] = &[IID_FLUX_BASE, IID_FLUX];
    fn table() -> *const c_void {
        (&raw const TABLE_FLUX).cast()
    }
}

impl Drop for Flux {
    fn drop(&mut self) {
        let oreilles = std::mem::replace(&mut self.0.etat().oreilles, [null_mut(); 2]);
        for objet in oreilles {
            // SAFETY: les références prises par `rendre`.
            unsafe { relacher(objet) };
        }
        self.0.ouverture.pupitre.voies.store(0, Ordering::Relaxed);
    }
}

unsafe extern "system" fn flux_mobiles(this: Objet, nombre: *mut u32) -> i32 {
    // SAFETY: `GetAvailableDynamicObjectCount`, tel quel.
    unsafe {
        let reel = moi::<Flux>(this).reel;
        methode::<DonnerNombre>(reel, 3)(reel, nombre)
    }
}

unsafe extern "system" fn flux_service(this: Objet, iid: *const Guid, sortie: *mut Objet) -> i32 {
    // SAFETY: `GetService`, tel quel.
    unsafe {
        let reel = moi::<Flux>(this).reel;
        methode::<Interroger>(reel, 4)(reel, iid, sortie)
    }
}

unsafe extern "system" fn flux_demarrer(this: Objet) -> i32 {
    // SAFETY: `Start`, tel quel.
    unsafe {
        let reel = moi::<Flux>(this).reel;
        methode::<Agir>(reel, 5)(reel)
    }
}

unsafe extern "system" fn flux_arreter(this: Objet) -> i32 {
    // SAFETY: `Stop`, tel quel.
    unsafe {
        let reel = moi::<Flux>(this).reel;
        methode::<Agir>(reel, 6)(reel)
    }
}

unsafe extern "system" fn flux_vider(this: Objet) -> i32 {
    // SAFETY: `Reset`, tel quel.
    unsafe {
        let reel = moi::<Flux>(this).reel;
        methode::<Agir>(reel, 7)(reel)
    }
}

unsafe extern "system" fn flux_commencer(this: Objet, mobiles: *mut u32, trames: *mut u32) -> i32 {
    // SAFETY: `BeginUpdatingAudioObjects`, tel quel, sauf quand la sortie est à rouvrir.
    unsafe {
        let p = moi::<Flux>(this);
        let partage = &p.corps.0;
        if partage.eteint.load(Ordering::Relaxed) && partage.a_rouvrir() {
            let pupitre = partage.ouverture.pupitre;
            if partage.refus.fetch_add(1, Ordering::Relaxed) == 0 {
                pupitre.reouvertures.fetch_add(1, Ordering::Relaxed);
                let jouait = partage.etat().silence < SILENCE_COURT;
                pupitre
                    .rouverte
                    .store(if jouait { JOUAIT } else { ROUVERTE }, Ordering::Release);
            }
            return APPAREIL_PERDU;
        }
        let hr = methode::<Commencer>(p.reel, 8)(p.reel, mobiles, trames);
        let lu = if hr >= 0 && !trames.is_null() {
            trames.read() as usize
        } else {
            0
        };
        partage.etat().commencer(lu, partage.rendu);
        hr
    }
}

unsafe extern "system" fn flux_finir(this: Objet) -> i32 {
    // SAFETY: `EndUpdatingAudioObjects` : notre travail d'abord, puis l'appel tel quel, toujours.
    unsafe {
        let p = moi::<Flux>(this);
        let partage = &p.corps.0;
        let pupitre = partage.ouverture.pupitre;
        let mut notre = BON;
        {
            let mut etat = partage.etat();
            if etat.trames > 0 {
                let depuis = Instant::now();
                let eteindre = partage.a_rouvrir();
                let gain = if partage.rendu {
                    let (hr, gain) = etat.rendre(p.reel, pupitre, eteindre);
                    notre = hr;
                    gain
                } else {
                    etat.corriger(pupitre, partage.relief_windows, eteindre)
                };
                partage.eteint.store(eteindre, Ordering::Relaxed);
                etat.trames = 0;
                let temps = depuis.elapsed();
                pupitre.compter(temps, gain);
                pupitre.voies.store(partage.voies, Ordering::Relaxed);
                etat.lents = if temps > TROP_LONG {
                    etat.lents + 1
                } else {
                    etat.lents.saturating_sub(1)
                };
                if etat.lents >= LENTS_MAX && pupitre.choix() != ORIGINAL {
                    etat.lents = 0;
                    pupitre.refuser(REFUS_LENT);
                }
            }
        }
        let hr = methode::<Agir>(p.reel, 9)(p.reel);
        if notre < 0 { notre } else { hr }
    }
}

unsafe extern "system" fn flux_ouvrir_voix(this: Objet, genre: u32, sortie: *mut Objet) -> i32 {
    if sortie.is_null() {
        return SANS_POINTEUR;
    }
    // SAFETY: `ActivateSpatialAudioObject` : l'objet de Windows entouré du nôtre, ou le nôtre seul.
    unsafe {
        let p = moi::<Flux>(this);
        let partage = &p.corps.0;
        let mut reel = null_mut();
        if !partage.rendu {
            let hr = methode::<OuvrirVoix>(p.reel, 10)(p.reel, genre, &mut reel);
            if hr < 0 || reel.is_null() {
                sortie.write(reel);
                return hr;
            }
        }
        let rang = partage.etat().ajouter(genre, partage.rendu);
        sortie.write(neuf(
            reel,
            Voix {
                partage: Arc::clone(partage),
                rang,
                genre,
            },
        ));
        BON
    }
}

/// `ISpatialAudioObject` : une voie du jeu.
struct Voix {
    partage: Arc<Partage>,
    rang: usize,
    genre: u32,
}

static TABLE_VOIX: Table<9> = Table([
    interroger::<Voix> as *const c_void,
    prendre::<Voix> as *const c_void,
    lacher::<Voix> as *const c_void,
    voix_tampon as *const c_void,
    voix_fin as *const c_void,
    voix_active as *const c_void,
    voix_genre as *const c_void,
    voix_placer as *const c_void,
    voix_volume as *const c_void,
]);

impl Corps for Voix {
    const INTERFACES: &'static [Guid] = &[IID_VOIX_BASE, IID_VOIX];
    fn table() -> *const c_void {
        (&raw const TABLE_VOIX).cast()
    }
}

impl Drop for Voix {
    fn drop(&mut self) {
        if let Some(voie) = self.partage.etat().voix.get_mut(self.rang) {
            voie.vivante = false;
            voie.tampon = null_mut();
        }
    }
}

unsafe extern "system" fn voix_tampon(this: Objet, tampon: *mut *mut f32, octets: *mut u32) -> i32 {
    if tampon.is_null() || octets.is_null() {
        return SANS_POINTEUR;
    }
    // SAFETY: `GetBuffer` : le tampon de Windows, dont nous retenons l'adresse pour ce bloc, ou le nôtre, qui ne change
    // de taille qu'au début du bloc suivant.
    unsafe {
        let p = moi::<Voix>(this);
        let hr = if p.reel.is_null() {
            BON
        } else {
            methode::<Tampon>(p.reel, 3)(p.reel, tampon, octets)
        };
        let mut etat = p.corps.partage.etat();
        let Some(voie) = etat.voix.get_mut(p.corps.rang) else {
            return hr;
        };
        if p.reel.is_null() {
            tampon.write(voie.prive.as_mut_ptr());
            octets.write((voie.prive.len() * size_of::<f32>()) as u32);
        }
        if hr >= 0 {
            voie.tampon = tampon.read();
            voie.longueur = octets.read() as usize / size_of::<f32>();
        }
        hr
    }
}

unsafe extern "system" fn voix_fin(this: Objet, trames: u32) -> i32 {
    // SAFETY: `SetEndOfStream`, tel quel.
    unsafe {
        let reel = moi::<Voix>(this).reel;
        if reel.is_null() {
            BON
        } else {
            methode::<FinDeFlux>(reel, 4)(reel, trames)
        }
    }
}

unsafe extern "system" fn voix_active(this: Objet, active: *mut u32) -> i32 {
    // SAFETY: `IsActive`, tel quel ; une voix à nous l'est toujours.
    unsafe {
        let reel = moi::<Voix>(this).reel;
        if !reel.is_null() {
            return methode::<DonnerNombre>(reel, 5)(reel, active);
        }
        if active.is_null() {
            return SANS_POINTEUR;
        }
        active.write(1);
        BON
    }
}

unsafe extern "system" fn voix_genre(this: Objet, genre: *mut u32) -> i32 {
    if genre.is_null() {
        return SANS_POINTEUR;
    }
    // SAFETY: `GetAudioObjectType` : c'est le jeu qui l'a dit en ouvrant la voix.
    unsafe {
        genre.write(moi::<Voix>(this).corps.genre);
        BON
    }
}

unsafe extern "system" fn voix_placer(this: Objet, x: f32, y: f32, z: f32) -> i32 {
    // SAFETY: `SetPosition`, tel quel ; une voie fixe n'en a pas.
    unsafe {
        let reel = moi::<Voix>(this).reel;
        if reel.is_null() {
            BON
        } else {
            methode::<Placer>(reel, 7)(reel, x, y, z)
        }
    }
}

unsafe extern "system" fn voix_volume(this: Objet, volume: f32) -> i32 {
    // SAFETY: `SetVolume`, tel quel, ou retenu pour le casque.
    unsafe {
        let p = moi::<Voix>(this);
        if !p.reel.is_null() {
            return methode::<Volume>(p.reel, 8)(p.reel, volume);
        }
        if let Some(voie) = p.corps.partage.etat().voix.get_mut(p.corps.rang) {
            voie.volume = if volume.is_finite() {
                volume.clamp(0.0, 1.0)
            } else {
                1.0
            };
        }
        BON
    }
}

#[cfg(test)]
mod essais;
