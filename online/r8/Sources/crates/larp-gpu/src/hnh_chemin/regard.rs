//! HNH, 23 déc. 2026 : où les fils du jeu et les nôtres passent leur temps. Pendant une fenêtre de
//! la sonde, un fil à nous regarde toutes les demi-millisecondes à quelle adresse sont la phase
//! qui retient l'image et notre fil d'envoi, puis quelques autres fils occupés, chacun son tour
//! ([`COMBIEN`]). Des milliers de ces regards disent quelles fonctions coûtent, et où elles
//! attendent la mémoire.
//!
//! Regarder un fil, c'est l'arrêter quelques microsecondes, lire son adresse et le haut de sa
//! pile, puis le relancer. Il peut tenir n'importe quel verrou : entre l'arrêt et la reprise, ce
//! fil-ci ne réserve rien, n'écrit rien et ne demande rien d'autre à Windows.
//!
//! Un fil du jeu arrêté hors de son programme, dans Windows ou chez nous, garde aussi nos fonctions :
//! elles disent quel verrou il attend, et ce qu'il nous a demandé.
//!
//! Le fichier ne reçoit que des adresses. `LARP_HNH_CHEMIN_REGARD=0` : la sonde sans ce fil.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, GetThreadContext};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThread, GetCurrentThreadId, OpenThread, ResumeThread, SetThreadPriority,
    SuspendThread, THREAD_GET_CONTEXT, THREAD_PRIORITY_TIME_CRITICAL, THREAD_QUERY_LIMITED_INFORMATION,
    THREAD_SUSPEND_RESUME,
};

use super::{REGARD, Sonde, fil};

/// Le temps entre deux regards.
const PAS: Duration = Duration::from_micros(500);
/// Une fenêtre ne se ferme qu'à l'image suivante : pendant un long arrêt, le regard cesse de
/// lui-même après elle.
const APRES: u64 = 200_000_000;
/// Mots lus en haut de la pile (nos fonctions, fondues les unes dans les autres, en prennent
/// beaucoup plus que celles du jeu), et ceux gardés parce qu'ils peuvent être un endroit du
/// programme.
pub(crate) const MOTS_LUS: usize = 512;
const MOTS_DU_JEU: usize = 64;
const GARDES: usize = 10;
/// Pour un fil du jeu arrêté hors de son programme : les premiers endroits gardés, au plus tant,
/// sont à nous et portent cette marque ; les suivants sont au jeu.
const A_NOUS: usize = 6;
const MARQUE: u64 = 1 << 31;

/// Ce que fait un fil : rien à regarder ;
const RIEN: u32 = 0;
/// un travail des ouvriers du jeu ;
pub(super) const OCCUPE: u32 = 1;
/// la phase qui retient l'image ;
pub(super) const RETIENT: u32 = 2;
/// notre traduction des listes du jeu ;
pub(super) const TRADUIT: u32 = 3;
/// notre préparation des envois à la carte ;
pub(super) const ENVOIE: u32 = 4;
/// une autre phase du rendu, où le jeu enregistre ses listes.
pub(super) const ENREGISTRE: u32 = 5;
/// le fil qui ouvre et ferme les images du jeu, entre deux de ses phases.
pub(super) const ENTRE: u32 = 6;
const FAITS: usize = 7;
/// Combien de fils de chaque sorte sont regardés à chaque fois.
const COMBIEN: [usize; FAITS] = [0, 2, usize::MAX, 1, usize::MAX, 1, 1];

/// Un fil que la sonde a vu travailler : écrit par lui, sauf `fait` qu'il change à chaque
/// travail.
struct Poste {
    fait: AtomicU32,
    tid: AtomicU32,
    /// Son numéro dans la sonde.
    numero: AtomicU32,
}

const POSTES_MAX: usize = 64;
static POSTES: [Poste; POSTES_MAX] = [const {
    Poste {
        fait: AtomicU32::new(RIEN),
        tid: AtomicU32::new(0),
        numero: AtomicU32::new(0),
    }
}; POSTES_MAX];
static PRIS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static POSTE: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Le poste du fil courant ; aucun quand ils sont tous pris.
fn poste() -> Option<&'static Poste> {
    let k = POSTE.get().unwrap_or_else(|| {
        let k = PRIS.fetch_add(1, Relaxed);
        if let Some(p) = POSTES.get(k) {
            p.numero.store(fil(), Relaxed);
            // SAFETY: sans condition.
            p.tid.store(unsafe { GetCurrentThreadId() }, Relaxed);
        }
        POSTE.set(Some(k));
        k
    });
    POSTES.get(k)
}

/// `faire`, pendant que le fil courant peut être regardé ; `fait` : ce qu'il fait.
pub(super) fn occupe<R>(fait: u32, faire: impl FnOnce() -> R) -> R {
    let Some(poste) = poste() else { return faire() };
    let avant = poste.fait.swap(fait, Relaxed);
    let r = faire();
    poste.fait.store(avant, Relaxed);
    r
}

/// Le fil courant vient d'ouvrir une image : il peut aussi être regardé entre ses phases, où il la finit seul (environ
/// 2 ms par image dont aucun regard ne disait rien, 29 déc.). [`occupe`] l'y remet après chacune.
pub(super) fn entre_deux() {
    if let Some(p) = poste() {
        p.fait.store(ENTRE, Relaxed);
    }
}

/// `GetThreadContext` veut une fiche alignée sur 16 octets.
#[repr(C, align(16))]
pub(crate) struct Fiche(CONTEXT);

impl Fiche {
    pub(crate) fn vide() -> Self {
        // SAFETY: une fiche faite de zéros est valable.
        Self(unsafe { std::mem::zeroed() })
    }
}

/// Ce qu'un regard a vu : l'adresse du fil, et le haut de sa pile.
pub(crate) struct Vu {
    adresse: usize,
    lus: usize,
    pile: [usize; MOTS_LUS],
}

impl Vu {
    pub(crate) fn vide() -> Self {
        Self { adresse: 0, lus: 0, pile: [0; MOTS_LUS] }
    }

    pub(crate) fn adresse(&self) -> usize {
        self.adresse
    }

    /// Les mots lus en haut de la pile.
    pub(crate) fn pile(&self) -> &[usize] {
        &self.pile[..self.lus]
    }
}

pub(crate) struct Poignee {
    fil: HANDLE,
    /// La fiche du fil dans Windows (TEB), qui dit où est sa pile.
    teb: usize,
}

// SAFETY: la poignée d'un fil sert depuis n'importe quel fil ; un seul la tient et la ferme.
unsafe impl Send for Poignee {}

impl Drop for Poignee {
    fn drop(&mut self) {
        // SAFETY: notre poignée, ouverte par `ouvrir`, fermée une fois.
        unsafe { CloseHandle(self.fil) };
    }
}

/// `THREAD_BASIC_INFORMATION`.
#[repr(C)]
#[derive(Default)]
struct Infos {
    code: i32,
    teb: usize,
    programme: usize,
    fil: usize,
    places: usize,
    priorite: i32,
    base: i32,
}

impl Poignee {
    /// Le fil `tid`, s'il est de ce programme : un fil fini depuis a pu laisser son numéro.
    pub(crate) fn ouvrir(tid: u32) -> Option<Self> {
        // SAFETY: fermé par `Drop`, ici aussi s'il n'est pas de ce programme.
        let fil = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_LIMITED_INFORMATION, 0, tid) };
        let mut p = (!fil.is_null()).then_some(Self { fil, teb: 0 })?;
        let mut i = Infos::default();
        /// `ThreadBasicInformation`.
        const BASE: u32 = 0;
        // SAFETY: notre poignée, avec le droit de lecture ; écrit `i`, de cette taille.
        let lu = unsafe {
            crate::hnh_essais::NtQueryInformationThread(p.fil, BASE, (&raw mut i).cast(), size_of::<Infos>() as u32, std::ptr::null_mut())
        };
        // SAFETY: sans condition.
        (lu >= 0 && i.programme == unsafe { GetCurrentProcessId() } as usize).then(|| {
            p.teb = i.teb;
            p
        })
    }

    /// Arrête le fil, le lit (au plus `mots` de sa pile, d'après l'adresse où il est), le relance.
    /// Faux : il n'existe plus.
    pub(crate) fn regarder(&self, mots: impl Fn(usize) -> usize, fiche: &mut Fiche, vu: &mut Vu) -> bool {
        vu.lus = 0;
        fiche.0.ContextFlags = CONTEXT_CONTROL_AMD64;
        // SAFETY: un autre fil de ce programme, relancé dans tous les cas. Il est arrêté pendant
        // la lecture, donc vivant : sa fiche est là, et sa pile ne bouge pas. Elle n'est en
        // mémoire que jusqu'à la limite de sa fiche (+0x10, son bout à +0x08) : juste avant de
        // toucher une page neuve, il peut donner une adresse au-delà, où rien n'est lu. Rien ici
        // ne réserve ni ne prend de verrou.
        unsafe {
            if SuspendThread(self.fil) == u32::MAX {
                return false;
            }
            let lu = GetThreadContext(self.fil, &mut fiche.0) != 0;
            let sp = fiche.0.Rsp as usize;
            let (haut, limite) = if lu && self.teb != 0 {
                (((self.teb + 8) as *const usize).read_volatile(), ((self.teb + 16) as *const usize).read_volatile())
            } else {
                (0, 0)
            };
            if sp % 8 == 0 && sp >= limite && sp < haut {
                let n = ((haut - sp) / 8).min(mots(fiche.0.Rip as usize)).min(MOTS_LUS);
                for (i, mot) in vu.pile.iter_mut().take(n).enumerate() {
                    *mot = (sp as *const usize).add(i).read_volatile();
                }
                vu.lus = n;
            }
            ResumeThread(self.fil);
            vu.adresse = fiche.0.Rip as usize;
            lu
        }
    }
}

/// Les postes à regarder cette fois, [`COMBIEN`] de chaque sorte, en tournant : `depuis` dit d'où
/// partir pour chacune, et la fois d'après.
fn choisir(faits: &[u32], depuis: &mut [usize; FAITS], choix: &mut Vec<usize>) {
    choix.clear();
    for fait in [RETIENT, ENTRE, ENVOIE, OCCUPE, ENREGISTRE, TRADUIT] {
        let (debut, mut reste) = (depuis[fait as usize], COMBIEN[fait as usize]);
        for i in 0..faits.len() {
            let k = (debut + i) % faits.len();
            if faits[k] == fait && reste != 0 {
                choix.push(k);
                depuis[fait as usize] = k + 1;
                reste -= 1;
            }
        }
    }
}

/// Un programme en mémoire : son début, et le décalage où finit son code.
pub(crate) type Code = (usize, usize);

/// Notre moteur.
pub(crate) fn nous() -> Code {
    // SAFETY: le programme en cours ; son en-tête reste en mémoire, chaque champ à sa place.
    unsafe {
        let base = GetModuleHandleW(std::ptr::null()) as usize;
        let mot = |a: usize| (a as *const u32).read_unaligned() as usize;
        let options = base + mot(base + 0x3C) + 24;
        // Le début du code et sa taille.
        (base, mot(options + 20) + mot(options + 4))
    }
}

/// Où est `a` dans le code de `programme`.
pub(crate) fn endroit((base, code): Code, a: usize) -> Option<usize> {
    a.checked_sub(base).filter(|&d| base != 0 && d != 0 && d < code)
}

/// L'endroit `d` de notre code suit un appel : un retour, pas un nombre qui lui ressemble.
pub(crate) fn suit_un_appel(base: usize, d: usize) -> bool {
    let Some(avant) = d.checked_sub(7) else { return false };
    // SAFETY: notre programme : son code reste en mémoire, lisible, et `d` est dedans.
    let b = unsafe { ((base + avant) as *const [u8; 7]).read_unaligned() };
    let par = |n: usize, modes: &[u8]| b[7 - n] == 0xFF && b[8 - n] >> 3 & 7 == 2 && modes.contains(&(b[8 - n] >> 6));
    b[2] == 0xE8 || par(2, &[0, 3]) || par(3, &[0, 1]) || par(4, &[1]) || par(6, &[0, 2]) || par(7, &[0, 2])
}

/// Ce que `vu` met dans sa ligne : l'adresse, puis les mots de la pile qui sont dans le code du
/// programme de ce fil, du plus proche au plus lointain (0 : aucun de plus). Un fil du jeu arrêté
/// hors de son programme garde d'abord les nôtres, marqués. Un mot peut être un reste d'un appel
/// fini : les nôtres suivent un appel, la lecture vérifie ceux du jeu.
fn ligne(sonde: &Sonde, t: u64, fait: u32, jeu: Code, nous: Code, vu: &Vu) -> [u64; super::MOTS - 1] {
    let mut r = [0u64; GARDES];
    let pile = &vu.pile[..vu.lus];
    let notres = pile.iter().filter_map(|&m| endroit(nous, m)).filter(|&d| suit_un_appel(nous.0, d));
    if matches!(fait, TRADUIT | ENVOIE) {
        for (place, d) in r.iter_mut().zip(notres) {
            *place = d as u64;
        }
    } else {
        let mut n = 0;
        if endroit(jeu, vu.adresse).is_none() {
            for (place, d) in r[..A_NOUS].iter_mut().zip(notres) {
                *place = MARQUE | d as u64;
                n += 1;
            }
        }
        for (place, d) in r[n..].iter_mut().zip(pile.iter().filter_map(|&m| endroit(jeu, m))) {
            *place = d as u64;
        }
    }
    let deux = |i: usize| r[i] | r[i + 1] << 32;
    [t, t, sonde.fonction(vu.adresse), vu.adresse as u64, deux(0), deux(2), deux(4), deux(6), deux(8), u64::from(fait), 0, 0]
}

/// Regarde jusqu'à la fin de la fenêtre en cours.
pub(super) fn fenetre(sonde: &Sonde) {
    if !sonde.active() {
        return;
    }
    // Loin des cœurs du jeu ; devant tout le monde, sinon il ne regarderait que quand un cœur
    // est libre.
    crate::host::background_thread(true);
    // SAFETY: le fil courant.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let mut poignees: [Option<Poignee>; POSTES_MAX] = [const { None }; POSTES_MAX];
    let mut fiche = Fiche::vide();
    let mut vu = Vu::vide();
    let mut choix = Vec::with_capacity(POSTES_MAX);
    let mut depuis = [0; FAITS];
    let nous = nous();
    let limite = sonde.fin.load(Relaxed).max(sonde.ns()) + APRES;
    while sonde.active() && sonde.ns() < limite {
        let faits: [u32; POSTES_MAX] = std::array::from_fn(|k| POSTES[k].fait.load(Relaxed));
        choisir(&faits, &mut depuis, &mut choix);
        let jeu = (sonde.jeu.0.load(Relaxed), sonde.code.load(Relaxed));
        for &k in &choix {
            let p = &POSTES[k];
            // Les fonctions du jeu prennent peu de pile ; ce qu'il appelle chez nous, beaucoup.
            let mots = |adresse| if endroit(jeu, adresse).is_some() { MOTS_DU_JEU } else { MOTS_LUS };
            if poignees[k].is_none() {
                poignees[k] = Poignee::ouvrir(p.tid.load(Relaxed));
            }
            let vivant = poignees[k].as_ref().is_some_and(|h| h.regarder(mots, &mut fiche, &mut vu));
            if vivant {
                sonde.ecrire_pour(p.numero.load(Relaxed), REGARD, ligne(sonde, sonde.ns(), faits[k], jeu, nous, &vu));
            } else {
                // Fini sans avoir rendu son poste.
                p.fait.store(RIEN, Relaxed);
                poignees[k] = None;
            }
        }
        std::thread::sleep(PAS);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{active, sorte, table};
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn la_phase_d_abord_puis_les_autres_en_tournant() {
        let faits = [OCCUPE, RIEN, RETIENT, OCCUPE, OCCUPE, RIEN];
        let mut choix = Vec::new();
        let mut depuis = [0; FAITS];
        let mut vus = Vec::new();
        for _ in 0..3 {
            choisir(&faits, &mut depuis, &mut choix);
            vus.push(choix.clone());
        }
        assert_eq!(vus, [vec![2, 0, 3], vec![2, 4, 0], vec![2, 3, 4]]);
        choisir(&[RIEN; 4], &mut [3; FAITS], &mut choix);
        assert!(choix.is_empty());
        choisir(&[OCCUPE], &mut [1; FAITS], &mut choix);
        assert_eq!(choix, [0], "un seul fil n'est regardé qu'une fois");
        // Chaque sorte a son compte et son tour.
        let faits = [TRADUIT, ENVOIE, TRADUIT, ENREGISTRE, ENREGISTRE, RETIENT, RETIENT];
        let mut depuis = [0; FAITS];
        let mut vus = Vec::new();
        for _ in 0..2 {
            choisir(&faits, &mut depuis, &mut choix);
            let mut c = choix.clone();
            c.sort_unstable();
            vus.push(c);
        }
        assert_eq!(vus, [vec![0, 1, 3, 5, 6], vec![1, 2, 4, 5, 6]]);
    }

    /// Le fil qui ouvre l'image reste regardé après sa phase, et retrouve cet état après les suivantes.
    #[test]
    fn le_fil_qui_ouvre_l_image_est_regarde_entre_ses_phases() {
        std::thread::spawn(|| {
            let fait = || poste().map(|p| p.fait.load(Relaxed));
            if poste().is_none() {
                return; // les autres essais ont pris tous les postes
            }
            assert_eq!(fait(), Some(RIEN));
            occupe(ENREGISTRE, || assert_eq!(fait(), Some(ENREGISTRE)));
            assert_eq!(fait(), Some(RIEN), "un autre fil n'est regardé que dans ses phases");
            entre_deux();
            occupe(RETIENT, || occupe(ENREGISTRE, || assert_eq!(fait(), Some(ENREGISTRE))));
            assert_eq!(fait(), Some(ENTRE));
            poste().unwrap().fait.store(RIEN, Relaxed);
        })
        .join()
        .unwrap();
        let mut choix = Vec::new();
        choisir(&[OCCUPE, ENTRE, RETIENT], &mut [0; FAITS], &mut choix);
        assert_eq!(choix, [2, 1, 0]);
    }

    /// Un regard sur un de nos fils garde les endroits de notre moteur. Un fil du jeu garde ceux du
    /// jeu, et les nôtres avant eux quand il est arrêté hors de son programme.
    #[test]
    fn chaque_fil_garde_les_endroits_de_son_programme() {
        let s = active(4);
        let nous = nous();
        // Un retour chez nous, et le début d'une de nos fonctions, qui n'en est pas un.
        let ici = AtomicUsize::new(0);
        tourner(&AtomicBool::new(true), &ici);
        let (ici, debut) = (ici.into_inner(), tourner as fn(&AtomicBool, &AtomicUsize) as usize);
        for a in [ici, debut] {
            assert!(endroit(nous, a).is_some(), "une de nos fonctions est dans notre code");
        }
        assert!(suit_un_appel(nous.0, ici - nous.0) && !suit_un_appel(nous.0, 3));
        let jeu = (0x10_0000, 0x2000);
        let mut vu = Vu { adresse: debut, lus: 5, pile: [0; MOTS_LUS] };
        vu.pile[..5].copy_from_slice(&[ici, 5, 0x10_1234, 0x10_2000, 0x10_1FFF]);
        let (a, b) = (ligne(&s, 1, TRADUIT, jeu, nous, &vu), ligne(&s, 1, OCCUPE, jeu, nous, &vu));
        let notre = (ici - nous.0) as u64;
        assert_eq!((a[3], a[4], a[5], a[9]), (debut as u64, notre, 0, u64::from(TRADUIT)));
        assert_eq!((b[3], b[4], b[5], b[9]), (debut as u64, MARQUE | notre | 0x1234 << 32, 0x1FFF, u64::from(OCCUPE)));
        // Dans son programme, il ne garde que lui.
        vu.adresse = 0x10_0010;
        let b = ligne(&s, 1, RETIENT, jeu, nous, &vu);
        assert_eq!((b[4], b[5], b[9]), (0x1234 | 0x1FFF << 32, 0, u64::from(RETIENT)));
        // Beaucoup des nôtres laissent de la place à ceux du jeu.
        vu.adresse = debut;
        vu.pile[..40].fill(ici);
        vu.pile[40..45].copy_from_slice(&[0x10_0001, 0x10_0002, 0x10_0003, 0x10_0004, 0x10_0005]);
        vu.lus = 45;
        let b = ligne(&s, 1, ENREGISTRE, jeu, nous, &vu);
        let gardes: Vec<u64> = b[4..9].iter().flat_map(|m| [m & 0xFFFF_FFFF, m >> 32]).collect();
        assert_eq!(gardes, [[MARQUE | notre; A_NOUS].as_slice(), &[1, 2, 3, 4]].concat());
    }

    /// Ce qui suit un appel, et ce qui lui ressemble.
    #[test]
    fn un_retour_suit_un_appel() {
        let mut code = [0x90u8; 64];
        let base = code.as_ptr() as usize;
        let mut poser = |fin: usize, octets: &[u8]| {
            code.fill(0x90);
            code[fin - octets.len()..fin].copy_from_slice(octets);
            suit_un_appel(base, fin)
        };
        let appels: [&[u8]; 8] = [
            &[0xE8, 1, 2, 3, 4],
            &[0xFF, 0xD0],
            &[0xFF, 0x10],
            &[0xFF, 0x50, 8],
            &[0x41, 0xFF, 0xD2],
            &[0xFF, 0x54, 0x24, 8],
            &[0xFF, 0x15, 1, 2, 3, 4],
            &[0xFF, 0x94, 0x24, 1, 2, 3, 4],
        ];
        for a in appels {
            assert!(poser(32, a), "{a:x?}");
        }
        // Un saut, un calcul, rien.
        let autres: [&[u8]; 4] = [&[0xE9, 1, 2, 3, 4], &[0xFF, 0xE0], &[0xFF, 0xC0], &[0x90]];
        for a in autres {
            assert!(!poser(32, a), "{a:x?}");
        }
    }

    /// Dit d'abord où elle est.
    #[inline(never)]
    fn tourner(stop: &AtomicBool, ici: &AtomicUsize) {
        let mut moi = std::ptr::null_mut();
        // SAFETY: une place, comme demandé.
        unsafe { super::super::RtlCaptureStackBackTrace(0, 1, &mut moi, std::ptr::null_mut()) };
        ici.store(moi as usize, Relaxed);
        while !std::hint::black_box(stop).load(Relaxed) {
            std::hint::spin_loop();
        }
    }

    /// Un fil occupé est vu dans la fonction où il tourne, avec d'où elle est appelée ; un fil
    /// qui ne fait rien n'est pas regardé. Il finit normalement ensuite.
    #[test]
    fn un_fil_occupe_est_vu_ou_il_tourne() {
        let s = active(1 << 12);
        // Ce programme d'essai à la place du jeu.
        // SAFETY: le programme en cours, son en-tête en mémoire.
        let (base, taille) = unsafe {
            let base = GetModuleHandleW(std::ptr::null()) as usize;
            let pe = base + ((base + 0x3C) as *const u32).read() as usize;
            (base, ((pe + 24 + 56) as *const u32).read() as usize)
        };
        s.jeu.0.store(base, Relaxed);
        s.jeu.1.store(taille, Relaxed);
        s.code.store(taille, Relaxed);
        let stop = Arc::new((AtomicBool::new(false), AtomicUsize::new(0)));
        let (dire, su) = std::sync::mpsc::channel();
        let la = stop.clone();
        let occupee = std::thread::spawn(move || {
            dire.send(fil()).unwrap();
            occupe(RETIENT, || tourner(&la.0, &la.1));
            occupe(OCCUPE, || 7)
        });
        let numero = u64::from(su.recv().unwrap());
        std::thread::scope(|e| {
            e.spawn(|| fenetre(&s));
            // (assez long pour un PC occupé à côté)
            std::thread::sleep(Duration::from_millis(400));
            s.etat.store(super::super::COUPE, Relaxed);
        });
        stop.0.store(true, Relaxed);
        assert_eq!(occupee.join().unwrap(), 7, "le fil n'a rien senti");
        let l: Vec<_> = sorte(&table(&s), REGARD).into_iter().filter(|l| l[2] == numero).collect();
        assert!(l.len() >= 5, "{} regards en 400 ms", l.len());
        let ici = (stop.1.load(Relaxed) - base) as u64;
        // Un regard peut tomber pendant qu'elle dit où elle est, dans Windows.
        let presque = |quoi: &dyn Fn(&Vec<u64>) -> bool| l.iter().filter(|l| quoi(l)).count() * 10 >= l.len() * 8;
        assert!(presque(&|l| l[6] < taille as u64 && l[7] == l[6] + base as u64), "dans ce programme : {l:?}");
        // Sans optimisation, une partie du temps passe dans les petites fonctions qu'elle appelle.
        assert!(presque(&|l| l[6].abs_diff(ici) < 0x200 || (l[8] & 0xFFFF_FFFF).abs_diff(ici) < 0x200), "{ici:#x} : {l:?}");
        assert!(presque(&|l| l[8] & 0xFFFF_FFFF != 0), "avec d'où elle est appelée : {l:?}");
        assert!(l.iter().all(|l| l[15] == u64::from(RETIENT)));
    }

    /// Le regard cesse de lui-même après la fenêtre, même si aucune image ne la ferme.
    #[test]
    fn le_regard_cesse_apres_la_fenetre() {
        let s = active(16);
        let t = std::time::Instant::now();
        std::thread::scope(|e| e.spawn(|| fenetre(&s)).join().unwrap());
        assert!(s.active() && t.elapsed() >= Duration::from_nanos(APRES), "{:?}", t.elapsed());
    }

    /// Un fil fini n'est plus regardé, et sa pile n'est lue que là où elle est en mémoire.
    #[test]
    fn un_fil_fini_n_est_plus_lu() {
        let (dire, su) = std::sync::mpsc::channel();
        let (finir, fini) = std::sync::mpsc::channel::<()>();
        let autre = std::thread::spawn(move || {
            // SAFETY: sans condition.
            dire.send(unsafe { GetCurrentThreadId() }).unwrap();
            let _ = fini.recv();
        });
        let mut p = Poignee::ouvrir(su.recv().unwrap()).expect("un fil de ce programme");
        let teb = p.teb;
        // SAFETY: une fiche faite de zéros est valable.
        let mut fiche = Fiche(unsafe { std::mem::zeroed() });
        let mut vu = Vu { adresse: 0, lus: 0, pile: [0; MOTS_LUS] };
        // Qu'il soit endormi dans `recv` : tant qu'il y va, sa pile bouge.
        let (mut avant, mut pareils) = (0, 0);
        while pareils < 25 {
            assert!(p.regarder(|_| MOTS_DU_JEU, &mut fiche, &mut vu));
            pareils = if fiche.0.Rsp == avant { pareils + 1 } else { 0 };
            avant = fiche.0.Rsp;
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(vu.adresse != 0 && vu.lus == MOTS_DU_JEU);
        // Une fiche dont la pile finit au-dessus de lui, puis au-dessous : il n'y est pas.
        let (sp, mut autre_fiche) = (fiche.0.Rsp as usize, [0usize; 3]);
        for (haut, limite, lus) in [(sp + 64, sp, 8), (sp + 64, sp + 8, 0), (sp, sp - 4096, 0)] {
            (autre_fiche[1], autre_fiche[2]) = (haut, limite);
            p.teb = autre_fiche.as_ptr() as usize;
            assert!(p.regarder(|_| MOTS_DU_JEU, &mut fiche, &mut vu));
            assert_eq!(vu.lus, lus, "de {limite:#x} à {haut:#x}, il est à {sp:#x}");
        }
        p.teb = 0;
        assert!(p.regarder(|_| MOTS_DU_JEU, &mut fiche, &mut vu));
        assert_eq!(vu.lus, 0, "sans fiche, rien n'est lu de sa pile");
        p.teb = teb;
        drop(finir);
        autre.join().unwrap();
        assert!(!p.regarder(|_| MOTS_DU_JEU, &mut fiche, &mut vu));
    }

    /// Le numéro d'un fil d'un autre programme (ici un de Windows) ne s'ouvre pas.
    #[test]
    fn un_fil_d_un_autre_programme_n_est_pas_a_nous() {
        assert!(Poignee::ouvrir(4).is_none() && Poignee::ouvrir(0).is_none());
        // SAFETY: sans condition.
        assert!(Poignee::ouvrir(unsafe { GetCurrentThreadId() }).is_some_and(|p| p.teb != 0));
    }
}
