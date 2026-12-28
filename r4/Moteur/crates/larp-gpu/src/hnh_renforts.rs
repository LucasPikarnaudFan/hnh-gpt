//! HNH, 28 déc. 2026 : des ouvriers en renfort pour la simulation du jeu, sur les cœurs économes. Coupé par défaut, alterné
//! pendant une partie (`LARP_HNH_ESSAIS=renforts`) ou fixe (`LARP_HNH_RENFORTS=1`).
//!
//! Le jeu calcule son monde avec huit ouvriers (son groupe 0), qui vident une même file. Dans les scènes chargées ils sont
//! tous pris 12 à 15 ms par image sans jamais la trouver vide : c'est elle qui fait la longueur de l'image. Or le jeu sait
//! prêter un groupe d'ouvriers à un autre : un ouvrier qui n'a plus rien à faire chez lui prend dans le groupe que le sien
//! aide. On lui fabrique donc un cinquième groupe, avec sa propre fonction : il n'a jamais de travail à lui, et n'aide que
//! le groupe 0. Celui-ci garde ses huit ouvriers : rien de ce que le jeu découpe d'après leur nombre ne change.
//!
//! - **Les réveiller** : le jeu réveille ses ouvriers à chaque ajout. Derrière lui ([`reveil`]), un renfort est éveillé pour
//!   [`PAR`] travaux que les siens ne peuvent pas prendre tout de suite.
//! - **Leur numéro** : les ouvriers d'un groupe sont numérotés, de 0 à 7 au plus, et ce numéro désigne leur case dans deux
//!   tables de huit. Un renfort n'a pas de numéro (−1, comme tout fil qui n'est pas un ouvrier), et ses cases sont ici : le
//!   point de vue qu'il force ([`niveau`]) et la réserve où il range sa part d'un calcul fait à plusieurs ([`reserve`]).
//!   Quand le jeu vide les cases d'un objet, celles d'ici se périment avec ([`cases_videes`]).
//! - **Éteint** : chacun finit ce qu'il tient (son travail, et la suite de travaux qu'il libère un à un, que le jeu laisse au
//!   même ouvrier), et ne prend plus rien dans la file.
//! - **Peu à peu** : deux d'abord, puis deux de plus toutes les deux minutes ([`PALIER`]). Si le jeu plante, son journal dit à
//!   combien.
//!
//! Les accroches dans le programme du jeu sont posées par `apps/larp` (`renforts.rs`), pour la seule version d'où elles
//! viennent. Sans elles, rien ici ne sert.

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};
use std::time::{Duration, Instant};

use crate::hnh_essais::{Essai, allume, prevu};

#[cfg(test)]
mod tests;

/// Les renforts : au plus, et si rien n'est demandé (`LARP_HNH_RENFORTS_N`).
const PLUS: u32 = 8;
const DEFAUT: u32 = 6;
/// Un renfort éveillé pour tant de travaux en trop, si rien n'est demandé (`LARP_HNH_RENFORTS_PAR`).
const PAR: u32 = 4;
/// Deux renforts de plus après tant de lignes du journal (une toutes les 10 s) où ils ont servi, si rien n'est demandé
/// (`LARP_HNH_RENFORTS_PALIER` ; 0 : tous dès le début).
const PALIER: u32 = 12;
/// Le numéro de tout fil qui n'est pas un ouvrier du jeu.
const SANS_NUMERO: u32 = u32::MAX;
/// Ce que rend [`niveau`] quand aucun point de vue n'est forcé.
const LIBRE: u32 = 3;

/// Un groupe d'ouvriers du jeu (64 octets) : ce qu'on en lit et y écrit.
mod groupe {
    /// Les fiches de ses ouvriers, à la suite ([`super::fiche`]).
    pub const FICHES: usize = 0;
    pub const OUVRIERS: usize = 0x14;
    /// Le groupe qui l'aide, et celui qu'il aide (0 : aucun).
    pub const AIDANT: usize = 0x28;
    pub const AIDE: usize = 0x30;
}

/// La fiche d'un ouvrier.
mod fiche {
    pub const TAILLE: usize = 0x40;
    /// La poignée de son fil.
    pub const FIL: usize = 0;
    pub const GROUPE: usize = 8;
    /// 1 : éveillé ; 0 : il dort, ou va dormir.
    pub const EVEILLE: usize = 0x10;
    pub const NUMERO: usize = 0x20;
}

/// L'objet qu'un calcul fait à plusieurs remplit : ce qu'on en lit et y écrit.
mod objet {
    /// Le modèle d'une réserve : celle que partagent les fils sans la leur.
    pub const MODELE: usize = 0x168;
    /// La file des réserves à réunir : sa longueur (une puissance de deux), son début, sa fin, ses billets, ses places.
    pub const LONGUEUR: usize = 0x1C8;
    pub const DEBUT: usize = 0x1CC;
    pub const FIN: usize = 0x1D0;
    pub const BILLETS: usize = 0x1D8;
    pub const PLACES: usize = 0x1E0;
}
/// La taille d'une réserve.
const RESERVE: usize = 0x20;

/// Ce que le jeu demande pour fabriquer un groupe.
#[repr(C)]
pub struct Descripteur {
    /// Le rang de sa file la plus pressée : il en a une de plus.
    files: u32,
    ouvriers: u32,
    /// La priorité de leurs fils.
    priorite: i32,
    _vide: u32,
    /// La table de leurs places (0 : aucune).
    places: usize,
}

/// Ce qu'il faut du programme du jeu.
pub struct Jeu {
    /// Son groupe 0.
    pub groupe: usize,
    /// `groupe, identifiant, descripteur` : fabrique un groupe à cette adresse, et lance ses ouvriers.
    pub fabriquer: extern "system" fn(usize, u32, &Descripteur),
    /// `groupe, combien` : qu'au moins `combien` de ses ouvriers soient éveillés.
    pub eveiller: extern "system" fn(usize, u32),
    /// De la mémoire à lui (0 : il n'en a plus).
    pub allouer: extern "system" fn(usize) -> usize,
    /// `réserve, modèle` : prépare une réserve vide pour autant que le modèle.
    pub preparer: extern "system" fn(usize, usize),
    /// Ce que ses ouvriers ont pris, en octets, du budget où chacun prend 64 Kio en naissant ([`BUDGET`]).
    pub budget: usize,
}
/// Le plafond de ce budget : au-delà, un ouvrier naît sans rien.
const BUDGET: u32 = 0x1F_0000;

static JEU: OnceLock<Jeu> = OnceLock::new();

/// La place de notre groupe : le jeu y écrit comme dans les siens.
#[repr(C, align(64))]
struct Groupe([AtomicU64; 8]);

static NOTRE: Groupe = Groupe([const { AtomicU64::new(0) }; 8]);

impl Groupe {
    fn ici(&self) -> usize {
        self.0.as_ptr() as usize
    }
}

/// Le nôtre est fabriqué.
static FAIT: AtomicBool = AtomicBool::new(false);
/// Le jeu ferme les siens : plus jamais de renfort.
static FERME: AtomicBool = AtomicBool::new(false);

static ECONOMES: AtomicUsize = AtomicUsize::new(0);
static COMBIEN: AtomicU32 = AtomicU32::new(DEFAUT);
static POUR: AtomicU32 = AtomicU32::new(PAR);
static PALIERS: AtomicU32 = AtomicU32::new(PALIER);
/// Les renforts en service, et les lignes du journal où ils ont servi.
static EN_SERVICE: AtomicU32 = AtomicU32::new(DEFAUT);
static SERVIES: AtomicU32 = AtomicU32::new(0);

/// Combien de fois le jeu a vidé les cases d'un objet, sous un numéro tiré de son adresse. Deux objets au même numéro : une
/// réserve de plus pour l'un d'eux, réunie comme les autres.
static VIDAGES: [AtomicU32; 4096] = [const { AtomicU32::new(0) }; 4096];
/// Les réserves que le jeu avait déjà rendues quand un renfort a voulu les reprendre, depuis le début.
static PERIMEES: AtomicU64 = AtomicU64::new(0);

/// Depuis la dernière ligne du journal : les ajouts qui laissaient des travaux en trop, et ces travaux.
static APPELS: AtomicU64 = AtomicU64::new(0);
static EN_TROP: AtomicU64 = AtomicU64::new(0);
/// Le temps de calcul des renforts à la dernière ligne, par 100 ns.
static CALCUL: AtomicU64 = AtomicU64::new(0);
/// Un fil qui ajoute compte pour lui, et ne le dit qu'une fois sur tant.
const LOT: u32 = 64;

thread_local! {
    /// 0 : ce fil n'est pas un renfort ; sinon son rang, plus 1.
    static RANG: Cell<u32> = const { Cell::new(0) };
    /// Le point de vue que ce renfort force.
    static NIVEAU: Cell<u32> = const { Cell::new(LIBRE) };
    /// Les réserves de ce renfort. Une seule d'ordinaire.
    static RESERVES: RefCell<Vec<Reserve>> = const { RefCell::new(Vec::new()) };
    static COMPTE: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

/// Une réserve gardée par un renfort : pour quel objet, où, et combien de fois ses cases avaient alors été vidées.
struct Reserve {
    objet: usize,
    ici: usize,
    vidages: u32,
}

impl Reserve {
    fn vaut(&self) -> bool {
        vidages(self.objet).load(Acquire) == self.vidages
    }
}

fn vidages(objet: usize) -> &'static AtomicU32 {
    &VIDAGES[((objet as u64 >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 52) as usize]
}

/// Un mot de 64 bits du jeu, lu et écrit en une seule instruction, comme lui.
///
/// # Safety
/// `ici` est l'adresse, alignée, d'un mot qui vit autant que ce qu'on en fait.
unsafe fn mot<'a>(ici: usize) -> &'a AtomicU64 {
    // SAFETY: d'après le contrat.
    unsafe { AtomicU64::from_ptr(ici as *mut u64) }
}

/// Un mot de 32 bits, de même.
///
/// # Safety
/// Comme [`mot`].
unsafe fn demi<'a>(ici: usize) -> &'a AtomicU32 {
    // SAFETY: d'après le contrat.
    unsafe { AtomicU32::from_ptr(ici as *mut u32) }
}

/// À appeler une fois, avant tout code du jeu, quand ce réglage est prévu.
pub(crate) fn demarrer(economes: usize) {
    let lu = |nom: &str, defaut: u32, moins: u32, plus: u32| {
        std::env::var(nom).ok().and_then(|v| v.trim().parse::<u32>().ok()).map_or(defaut, |n| n.clamp(moins, plus))
    };
    ECONOMES.store(economes, Relaxed);
    // La moitié de ces cœurs au plus : nos fils et ceux du pilote y sont aussi.
    let renforts = lu("LARP_HNH_RENFORTS_N", DEFAUT, 1, PLUS).min((economes.count_ones() / 2).max(1));
    COMBIEN.store(renforts, Relaxed);
    POUR.store(lu("LARP_HNH_RENFORTS_PAR", PAR, 1, 1024), Relaxed);
    let palier = lu("LARP_HNH_RENFORTS_PALIER", PALIER, 0, 1024);
    PALIERS.store(palier, Relaxed);
    EN_SERVICE.store(en_service(0, palier, renforts), Relaxed);
}

/// Combien de renforts servent après `servies` lignes du journal.
fn en_service(servies: u32, palier: u32, renforts: u32) -> u32 {
    servies.checked_div(palier).map_or(renforts, |n| (2 + 2 * n.min(PLUS)).min(renforts))
}

/// Le programme du jeu, une fois posées les accroches dont un renfort a besoin.
pub fn programme(jeu: Jeu) {
    let _ = JEU.set(jeu);
}

/// Le jeu vient de fabriquer son groupe 0 : le nôtre, de la même façon, sur le même fil.
pub fn fabriquer() {
    if !prevu(Essai::Renforts) {
        return;
    }
    if let Some(jeu) = JEU.get() {
        fabriquer_avec(jeu);
    }
}

fn fabriquer_avec(jeu: &Jeu) {
    if FAIT.load(Acquire) {
        return;
    }
    let ouvriers = COMBIEN.load(Relaxed);
    // La priorité de ses ouvriers ; une seule file, toujours vide.
    (jeu.fabriquer)(NOTRE.ici(), 0, &Descripteur { files: 0, ouvriers, priorite: 2, _vide: 0, places: 0 });
    FAIT.store(true, Release);
    tracing::info!(
        renforts = ouvriers,
        en_service = EN_SERVICE.load(Relaxed),
        un_pour = POUR.load(Relaxed),
        "renforts pour les ouvriers du jeu (HNH, renforts) : fabriqués, sur les cœurs économes"
    );
}

/// Un ouvrier du jeu commence sa boucle, sur son fil. Un renfort y perd son numéro avant qu'elle le lise, prend son nom et
/// passe sur les cœurs économes.
///
/// # Safety
/// `ici` est la fiche de l'ouvrier, que sa boucle lit juste après.
pub unsafe fn ouvrier_commence(ici: usize) {
    // SAFETY: d'après le contrat.
    let rang = unsafe {
        if mot(ici + fiche::GROUPE).load(Relaxed) != NOTRE.ici() as u64 {
            return;
        }
        demi(ici + fiche::NUMERO).swap(SANS_NUMERO, Relaxed)
    };
    RANG.set(rang + 1);
    placer(rang);
}

fn placer(rang: u32) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask, SetThreadDescription};
    let nom: Vec<u16> = format!("hnh-renfort-{rang}\0").encode_utf16().collect();
    crate::host::disable_thread_power_throttling();
    // SAFETY: le fil courant ; un nom fini par un zéro ; des cœurs de ce programme.
    unsafe {
        SetThreadDescription(GetCurrentThread(), nom.as_ptr());
        let economes = ECONOMES.load(Relaxed);
        if economes != 0 {
            SetThreadAffinityMask(GetCurrentThread(), economes);
        }
    }
}

/// Combien de renforts éveiller quand la file du groupe pèse `somme` et que `siens` ouvriers du jeu la servent.
fn combien(somme: u32, siens: u32, pour: u32, renforts: u32) -> u32 {
    // Comme le jeu : un ouvrier pour seize, le reste arrondi au-dessus. Il pose un travail avant de l'ajouter à la somme : un
    // ouvrier très prompt la rend négative un instant.
    let travaux = ((somme as i32).max(0) as u32 + 15) >> 4;
    (travaux.saturating_sub(siens) / pour).min(renforts)
}

/// Le jeu vient d'ajouter du travail à `groupe` et de réveiller les siens : `somme` est ce que pèse sa file.
#[inline]
pub fn reveil(groupe: usize, somme: u32) {
    if let Some(jeu) = JEU.get()
        && groupe == jeu.groupe
        && FAIT.load(Acquire)
    {
        reveiller(jeu, somme);
    }
}

fn reveiller(jeu: &Jeu, somme: u32) {
    let nous = NOTRE.ici();
    let veut = allume(Essai::Renforts) && !FERME.load(Acquire);
    // Prêtés, ou plus : la boucle d'un renfort relit ce mot chaque fois qu'elle cherche du travail.
    let aide = if veut { jeu.groupe as u64 } else { 0 };
    // SAFETY: notre groupe, et celui du jeu, jamais rendu.
    let (lien, siens) = unsafe {
        let siens = demi(jeu.groupe + groupe::OUVRIERS).load(Relaxed);
        // Le jeu lui prête parfois son propre groupe 1 : il a déjà réveillé ceux-là.
        let prete = mot(jeu.groupe + groupe::AIDANT).load(Relaxed) as usize;
        (mot(nous + groupe::AIDE), siens + if prete != 0 { demi(prete + groupe::OUVRIERS).load(Relaxed) } else { 0 })
    };
    if lien.load(Relaxed) != aide {
        lien.store(aide, Release);
    }
    if !veut {
        return;
    }
    let n = combien(somme, siens, POUR.load(Relaxed), EN_SERVICE.load(Relaxed));
    if n != 0 {
        (jeu.eveiller)(nous, n);
        compter((somme >> 4).saturating_sub(siens));
    }
}

fn compter(en_trop: u32) {
    let (appels, somme) = COMPTE.get();
    let (appels, somme) = (appels + 1, somme.wrapping_add(en_trop));
    if appels < LOT {
        COMPTE.set((appels, somme));
        return;
    }
    COMPTE.set((0, 0));
    APPELS.fetch_add(u64::from(appels), Relaxed);
    EN_TROP.fetch_add(u64::from(somme), Relaxed);
}

/// Le jeu va fermer `groupe` et rendre sa mémoire : si c'est celui qu'on aide, plus aucun renfort n'y prend quoi que ce soit
/// quand cet appel revient.
pub fn groupe_ferme(groupe: usize) {
    if let Some(jeu) = JEU.get()
        && groupe == jeu.groupe
        && FAIT.load(Acquire)
        && !FERME.swap(true, AcqRel)
    {
        let fin = Instant::now() + Duration::from_secs(2);
        // SAFETY: notre groupe et ses fiches, jamais rendus.
        while !unsafe { au_repos() } && Instant::now() < fin {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Le lien coupé et tous endormis. Un réveil commencé avant la fermeture a pu le remettre : à redemander jusqu'à ce que
/// les deux soient vrais ensemble. Deux réveils donnés en même temps au même dormeur peuvent encore en laisser un au travail,
/// déjà noté endormi : il finit ce qu'il tient. À la fermeture du jeu seulement.
///
/// # Safety
/// Notre groupe est fabriqué.
unsafe fn au_repos() -> bool {
    // SAFETY: d'après le contrat.
    unsafe {
        let lien = mot(NOTRE.ici() + groupe::AIDE);
        let coupe = lien.swap(0, AcqRel) == 0;
        let fiches = mot(NOTRE.ici() + groupe::FICHES).load(Acquire) as usize;
        let dorment = (0..COMBIEN.load(Relaxed) as usize)
            .all(|k| demi(fiches + k * fiche::TAILLE + fiche::EVEILLE).load(Acquire) == 0);
        coupe && dorment && lien.load(Acquire) == 0
    }
}

/// Le point de vue que ce renfort force (3 : aucun) ; rien si ce fil n'en est pas un.
#[inline]
pub fn niveau() -> Option<u32> {
    (RANG.get() != 0).then(|| NIVEAU.get())
}

/// Ce renfort force le point de vue `n`, ou n'en force plus (3) ; faux si ce fil n'en est pas un.
#[inline]
pub fn poser_niveau(n: u32) -> bool {
    let renfort = RANG.get() != 0;
    if renfort {
        NIVEAU.set(n);
    }
    renfort
}

/// La réserve de ce renfort pour `objet` (0 : pas encore) ; rien si ce fil n'en est pas un.
#[inline]
pub fn reserve(objet: usize) -> Option<usize> {
    (RANG.get() != 0).then(|| {
        RESERVES.with_borrow_mut(|r| {
            let Some(k) = r.iter().position(|r| r.objet == objet) else { return 0 };
            if r[k].vaut() {
                return r[k].ici;
            }
            // Le jeu l'a réunie et a rendu sa mémoire, sans que ce renfort l'ait su.
            r.swap_remove(k);
            PERIMEES.fetch_add(1, Relaxed);
            0
        })
    })
}

/// Le jeu vide les huit cases d'`objet` : ses réserves viennent d'être réunies et leur mémoire rendue, ou l'objet vient de
/// naître. Celles que les renforts en gardent ne valent plus rien.
#[inline]
pub fn cases_videes(objet: usize) {
    vidages(objet).fetch_add(1, AcqRel);
}

/// Une réserve neuve pour ce renfort, mise dans la file de celles que le jeu réunira à la fin ; rien si ce fil n'en est
/// pas un.
///
/// # Safety
/// `objet` est un objet du jeu en plein calcul à plusieurs.
pub unsafe fn reserve_neuve(objet: usize) -> Option<usize> {
    if RANG.get() == 0 {
        return None;
    }
    let jeu = JEU.get()?;
    let vidages = vidages(objet).load(Acquire);
    let neuve = (jeu.allouer)(RESERVE);
    if neuve != 0 {
        // SAFETY: la mémoire qu'on vient de recevoir, de cette taille.
        unsafe { std::ptr::write_bytes(neuve as *mut u8, 0, RESERVE) };
    }
    RESERVES.with_borrow_mut(|r| {
        // Des objets qu'il n'a plus revus depuis : à oublier quand ils s'accumulent.
        let beaucoup = r.len() >= 32;
        r.retain(|r| r.objet != objet && (!beaucoup || r.vaut()));
        r.push(Reserve { objet, ici: neuve, vidages });
    });
    (jeu.preparer)(neuve, objet + objet::MODELE);
    // SAFETY: d'après le contrat.
    unsafe { mettre_en_file(objet, neuve as u64) };
    Some(neuve)
}

/// Ce renfort a fini sa part d'`objet` ; faux si ce fil n'en est pas un.
#[inline]
pub fn oublier_reserve(objet: usize) -> bool {
    let renfort = RANG.get() != 0;
    if renfort {
        RESERVES.with_borrow_mut(|r| r.retain(|r| r.objet != objet));
    }
    renfort
}

/// Met `reserve` dans la file des réserves d'`objet`, comme le jeu : pleine, elle n'y entre pas. Le jeu lui donne 128 places
/// (`+0x151b187`), pour une réserve par ouvrier : avec les nôtres, seize au plus.
///
/// # Safety
/// `objet` est un objet du jeu, sa file faite.
unsafe fn mettre_en_file(objet: usize, reserve: u64) {
    // SAFETY: d'après le contrat ; les billets et les places sont `longueur` mots chacun.
    unsafe {
        let (longueur, debut, fin) = (demi(objet + objet::LONGUEUR), demi(objet + objet::DEBUT), demi(objet + objet::FIN));
        // Le jeu ne vide cette file qu'une fois tous passés ; vidée pendant qu'on y met, la fin déjà lue peut être derrière le
        // début : ce n'est pas une file pleine (le jeu le croirait), seulement une fin à relire.
        let pleine = |ou: u32| ou.wrapping_sub(debut.load(Acquire)) as i32 >= longueur.load(Relaxed) as i32;
        let mut ou = fin.load(Acquire);
        while !pleine(ou) {
            let place = (ou & (longueur.load(Relaxed) - 1)) as usize;
            let billet = demi(mot(objet + objet::BILLETS).load(Relaxed) as usize + 4 * place);
            let vu = billet.load(Acquire);
            if vu != ou {
                // Prise par un autre depuis (billet d'après) : à la suivante. En retard d'un tour : pas encore rendue.
                std::hint::spin_loop();
                ou = fin.load(Acquire);
                continue;
            }
            match fin.compare_exchange(ou, ou.wrapping_add(1), AcqRel, Acquire) {
                Ok(_) => {
                    mot(mot(objet + objet::PLACES).load(Relaxed) as usize + 8 * place).store(reserve, Release);
                    billet.swap(ou.wrapping_add(1), AcqRel);
                    return;
                }
                Err(autre) => ou = autre,
            }
        }
    }
}

/// Le temps de calcul de tous les renforts depuis leur naissance, par 100 ns.
fn calcul() -> u64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetThreadTimes;
    let lu = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // SAFETY: nos fiches, jamais rendues ; les poignées que le jeu y garde ; quatre dates écrites.
    unsafe {
        let fiches = mot(NOTRE.ici() + groupe::FICHES).load(Acquire) as usize;
        (0..COMBIEN.load(Relaxed) as usize)
            .map(|k| {
                let fil = mot(fiches + k * fiche::TAILLE + fiche::FIL).load(Relaxed) as usize as *mut core::ffi::c_void;
                let [mut ne, mut fini, mut noyau, mut calcul] = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
                if fil.is_null() || GetThreadTimes(fil, &mut ne, &mut fini, &mut noyau, &mut calcul) == 0 { 0 } else { lu(noyau) + lu(calcul) }
            })
            .sum()
    }
}

/// La ligne du journal, par image, depuis la dernière.
pub(crate) fn ligne(images: f64) {
    if !FAIT.load(Acquire) || FERME.load(Acquire) {
        return;
    }
    let total = calcul();
    let pris = total.saturating_sub(CALCUL.swap(total, Relaxed));
    let service = EN_SERVICE.load(Relaxed);
    let Some(texte) = texte(service, APPELS.swap(0, Relaxed), EN_TROP.swap(0, Relaxed), pris, images) else { return };
    tracing::info!("{texte}");
    let servies = SERVIES.fetch_add(1, Relaxed) + 1;
    if servies == 1
        && let Some(jeu) = JEU.get()
    {
        // SAFETY: un mot du jeu, là tant que lui.
        let pris = unsafe { demi(jeu.budget) }.load(Relaxed);
        tracing::info!("renforts (HNH) : les ouvriers ont pris {} Kio de leur budget de {}", pris >> 10, BUDGET >> 10);
    }
    let ensuite = en_service(servies, PALIERS.load(Relaxed), COMBIEN.load(Relaxed));
    if ensuite != service {
        EN_SERVICE.store(ensuite, Relaxed);
        tracing::info!("renforts (HNH) : {ensuite} en service");
    }
}

fn texte(service: u32, appels: u64, en_trop: u64, pris: u64, images: f64) -> Option<String> {
    (appels != 0).then(|| {
        format!(
            "renforts pour les ouvriers du jeu (HNH, renforts), par image : {:.2} ms de calcul à eux {service} ; {:.0} ajouts qui en \
             laissaient en trop ({:.0} travaux chacun) ; réserves périmées depuis le début : {}",
            pris as f64 / 1e4 / images,
            appels as f64 / images,
            en_trop as f64 / appels as f64,
            PERIMEES.load(Relaxed),
        )
    })
}
