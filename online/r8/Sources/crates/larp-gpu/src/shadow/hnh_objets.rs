//! HNH, 27 déc. 2026 : les copies des objets du décor rangées dans de grands blocs ouverts d'avance (essai `objets` de
//! `LARP_HNH_ESSAIS`, ou `LARP_HNH_OBJETS_RANGES=1` ; coupé par défaut, et sans objet sans `LARP_OBJECT_DIRECT=1`).
//!
//! Le jeu dessine un objet du décor pour la première fois : [`super::objdirect`] lui fait une copie dans la mémoire de la
//! carte, que le processeur écrit en place. Chaque copie était une réservation à elle, faite au système puis ouverte au
//! processeur, et cette ouverture attend que la mémoire soit là, derrière tout ce que le pilote met en place au même
//! moment (des textures surtout). Relevé le 24 déc. 2026 : cette attente se prend souvent au milieu de la passe que toutes
//! les listes attendent (`crate::draw`, `heap_buffers`), dans les images trop longues.
//!
//! Un bloc est un tas de 64 Mio de la même mémoire, avec un tampon qui le couvre en entier, ouvert une fois pour toutes.
//! Une copie est une place de ce tas : la faire ne demande plus rien au système. Un fil à part fait les blocs, avant qu'on
//! en ait besoin, et rend ceux qui restent vides. Personne ne l'attend : sans place, la copie se fait comme avant.
//!
//! **La place d'une copie revient** quand D3D12 détruit son tampon ([`Place`]). La couche ne le lâche que quand la carte a
//! fini avec lui (`crate::host::retire`), et la copie suivante n'est lue que par un envoi d'après : D3D12 n'y demande pas de
//! barrière (« the synchronization definition of ExecuteCommandLists is equivalent to an aliasing barrier »).
//!
//! **Les octets d'avant** sont encore dans une place qui a déjà servi. La première écriture couvre l'objet entier ; la fin,
//! jusqu'au multiple de 64 Kio, est remise à zéro ici ([`copie`]), comme dans une réservation neuve.
//!
//! **La carte pleine** (28 déc. 2026). Un bloc n'est fait que si la carte reste sous les quatre cinquièmes de son budget
//! (`crate::cardmem::may_place`). Une copie à part, elle, ne demande rien : elle prend la même mémoire, seule. Au-dessus,
//! refuser le bloc ne garde donc rien de libre et rend l'attente à chaque copie : une partie de trois heures et demie s'est
//! jouée avec un seul bloc, 50 081 copies « sans place » et 47,6 s à les faire au milieu de la passe ; celle d'avant avait eu
//! le temps d'en faire deux : une seule copie sans place. `LARP_HNH_OBJETS_CARTE_PLEINE=1` (coupé par défaut) laisse faire le
//! bloc tant que la carte garde [`RESTE`] sous la cible du moteur ; dans ce cas, tous les blocs ensemble n'ont jamais plus de
//! [`MARGE`] de vide ([`Blocs::serre`]).
//!
//! **Ce que les blocs gardent** : un bloc n'est fait que si, avec lui, ils tiennent dans deux fois les copies rangées et
//! 128 Mio ([`Blocs::manque`]). Si le jeu rend d'un coup beaucoup d'objets, ils peuvent en garder plus, le temps que des
//! blocs se vident.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Relaxed},
};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_GPU_UPLOAD, ID3D12Heap,
    ID3D12Resource,
};
use windows::core::{GUID, HRESULT, IUnknown, Interface};

use crate::hnh_essais::{Essai, allume, prevu};
use crate::host::host;
use crate::hostmem::Pool;

const BLOC: u64 = 64 << 20;
/// L'alignement d'un tampon dans un tas : toutes les places en sont des multiples.
const PAS: u64 = 64 << 10;
/// Une copie plus grosse garde sa réservation à elle : quatre rempliraient un bloc.
const PLUS_GROSSE: u64 = 16 << 20;
/// Avec moins de place libre que ça dans tous les blocs, le suivant se fait déjà.
const AVANCE: u64 = 32 << 20;
/// Ce que les blocs peuvent garder au-delà de deux fois les copies rangées.
const MARGE: u64 = 128 << 20;
/// Ce qu'un bloc fait au-delà des quatre cinquièmes de la carte laisse encore libre sous la cible du moteur.
const RESTE: u64 = 128 << 20;
/// Un bloc vide depuis ce temps, et dont les autres se passent, est rendu.
const VIDE: Duration = Duration::from_secs(10);
/// La carte a refusé un bloc : on ne redemande pas avant.
const REFUSE: Duration = Duration::from_secs(2);

/// Un bloc et ses places libres : où chacune commence, et sa longueur.
struct Bloc<M> {
    memoire: M,
    libres: BTreeMap<u64, u64>,
    libre: u64,
    vide_depuis: Option<Instant>,
}

/// Tous les blocs, de `M` (la mémoire de la carte ; rien dans les essais). Un bloc rendu laisse son numéro au suivant.
struct Blocs<M> {
    blocs: Vec<Option<Bloc<M>>>,
    /// Les octets des copies rangées, et ceux des blocs.
    ranges: u64,
    gardes: u64,
    /// Une copie n'a pas trouvé de place depuis le dernier bloc : il en faut un, même si les autres ont des trous.
    a_manque: bool,
}

impl<M> Blocs<M> {
    const fn aucun() -> Self {
        Self { blocs: Vec::new(), ranges: 0, gardes: 0, a_manque: false }
    }

    /// Une place de `octets` (un multiple de [`PAS`]), dans le premier bloc qui en a une : les derniers se vident.
    fn prendre(&mut self, octets: u64) -> Option<(usize, u64)> {
        debug_assert!(octets != 0 && octets.is_multiple_of(PAS));
        for (n, bloc) in self.blocs.iter_mut().enumerate() {
            let Some(bloc) = bloc.as_mut().filter(|b| b.libre >= octets) else { continue };
            let Some((&ici, &longueur)) = bloc.libres.iter().find(|(_, l)| **l >= octets) else { continue };
            bloc.libres.remove(&ici);
            if longueur > octets {
                bloc.libres.insert(ici + octets, longueur - octets);
            }
            bloc.libre -= octets;
            bloc.vide_depuis = None;
            self.ranges += octets;
            return Some((n, ici));
        }
        self.a_manque = true;
        None
    }

    /// Rend une place, réunie à ses voisines libres.
    fn rendre(&mut self, n: usize, ici: u64, octets: u64, maintenant: Instant) {
        let Some(bloc) = self.blocs.get_mut(n).and_then(Option::as_mut) else {
            debug_assert!(false, "une place d'un bloc rendu");
            return;
        };
        let (mut debut, mut longueur) = (ici, octets);
        if let Some((&avant, &l)) = bloc.libres.range(..ici).next_back() {
            debug_assert!(avant + l <= ici, "place rendue deux fois");
            if avant + l == ici {
                bloc.libres.remove(&avant);
                (debut, longueur) = (avant, longueur + l);
            }
        }
        if let Some((&apres, &l)) = bloc.libres.range(ici..).next() {
            debug_assert!(apres >= ici + octets, "place rendue deux fois");
            if apres == ici + octets {
                bloc.libres.remove(&apres);
                longueur += l;
            }
        }
        bloc.libres.insert(debut, longueur);
        bloc.libre += octets;
        if bloc.libre == BLOC {
            bloc.vide_depuis = Some(maintenant);
            // Un bloc entier est libre : plus rien ne manque. Sans cela, la carte pleine, le fil demanderait un bloc de
            // plus sans fin et ne rendrait jamais celui-ci.
            self.a_manque = false;
        }
        self.ranges -= octets;
    }

    fn libre(&self) -> u64 {
        self.gardes - self.ranges
    }

    /// Un bloc de plus est à faire.
    fn manque(&self) -> bool {
        (self.a_manque || self.libre() < AVANCE) && self.gardes + BLOC <= 2 * self.ranges + MARGE
    }

    /// Avec un bloc de plus, la place vide de tous tient dans [`MARGE`] : la condition de plus quand la carte est pleine.
    fn serre(&self) -> bool {
        self.libre() + BLOC <= MARGE
    }

    fn ajouter(&mut self, memoire: M, maintenant: Instant) {
        let bloc = Bloc { memoire, libres: BTreeMap::from([(0, BLOC)]), libre: BLOC, vide_depuis: Some(maintenant) };
        match self.blocs.iter_mut().find(|b| b.is_none()) {
            Some(place) => *place = Some(bloc),
            None => self.blocs.push(Some(bloc)),
        }
        self.gardes += BLOC;
        self.a_manque = false;
    }

    /// Un bloc vide depuis longtemps, si les autres ont encore la place d'avance. À lâcher sans le verrou.
    fn de_trop(&mut self, maintenant: Instant) -> Option<M> {
        if self.libre() < BLOC + AVANCE {
            return None;
        }
        let vieux = |b: &Bloc<M>| b.vide_depuis.is_some_and(|d| maintenant.saturating_duration_since(d) >= VIDE);
        let bloc = self.blocs.iter_mut().rev().find(|b| b.as_ref().is_some_and(vieux))?.take()?;
        self.gardes -= BLOC;
        Some(bloc.memoire)
    }
}

/// La mémoire d'un bloc : le tampon qui la couvre, ouvert au processeur tant qu'il vit, et son tas, lâché après lui.
struct Memoire {
    _entier: ID3D12Resource,
    tas: ID3D12Heap,
    carte: usize,
}

/// `LARP_HNH_OBJETS_CARTE_PLEINE=1` : un bloc se fait aussi au-delà des quatre cinquièmes de la carte.
fn carte_pleine() -> bool {
    static DEMANDE: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var("LARP_HNH_OBJETS_CARTE_PLEINE").as_deref() == Ok("1"));
    *DEMANDE
}

impl Memoire {
    /// `serre` : ce que [`Blocs::serre`] dit des blocs au même moment.
    fn neuve(serre: bool) -> Option<Self> {
        let host = host()?;
        if !host.card_mapped_supported() {
            return None;
        }
        if !crate::cardmem::may_place(BLOC) {
            if !(serre && carte_pleine() && crate::cardmem::may_place_under_target(BLOC, RESTE)) {
                return None;
            }
            tracing::info!("objets (HNH) : la carte a dépassé ses quatre cinquièmes, un bloc se fait quand même");
        }
        let description = D3D12_HEAP_DESC {
            SizeInBytes: BLOC,
            Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_GPU_UPLOAD, ..Default::default() },
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
        };
        let mut tas: Option<ID3D12Heap> = None;
        // SAFETY: une création simple.
        let fait = unsafe { host.device.CreateHeap(&description, &mut tas) };
        let Some(tas) = fait.as_ref().ok().and(tas) else {
            static DIT: std::sync::Once = std::sync::Once::new();
            DIT.call_once(|| tracing::warn!(erreur = ?fait.err(), "objets (HNH) : pas de bloc, chaque copie à part (dit une fois)"));
            return None;
        };
        let entier = host.uav_buffer_from(&tas, 0, BLOC)?;
        let mut carte = std::ptr::null_mut();
        // SAFETY: un tampon vivant, écrit par le processeur ; ouvert jusqu'à sa fin.
        unsafe { entier.Map(0, None, Some(&mut carte)) }.ok()?;
        if carte.is_null() {
            return None;
        }
        crate::hostmem::heap(Pool::Copies, &tas);
        crate::host::name(&tas, || "HNH objets".to_owned());
        Some(Self { _entier: entier, tas, carte: carte as usize })
    }
}

static BLOCS: Mutex<Blocs<Memoire>> = Mutex::new(Blocs::aucun());
/// Un bloc est à faire.
static REVEIL: Condvar = Condvar::new();

fn blocs() -> MutexGuard<'static, Blocs<Memoire>> {
    BLOCS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Depuis la dernière ligne : copies rangées, leurs octets, les ns pour les faire et la plus longue ; les mêmes de celles
/// faites à part ; et celles-là, l'essai allumé, faute de place, ou trop grosses.
static COMPTES: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
const RANGEES: usize = 0;
const SEULES: usize = 4;
const SANS_PLACE: usize = 8;
const GROSSES: usize = 9;

fn compter(i: usize, n: u64) {
    COMPTES[i].fetch_add(n, Relaxed);
}

/// La copie d'un objet de `len` octets, dans `octets` (`len` jusqu'au multiple de 64 Kio) : un tampon de la carte, et où le
/// processeur l'écrit, à zéro après l'objet. Dans un bloc si l'essai est allumé et qu'il y a de la place ; sinon `a_part`.
pub(super) fn copie(
    octets: u64,
    len: u64,
    a_part: impl FnOnce() -> Option<(ID3D12Resource, *mut u8)>,
) -> Option<(ID3D12Resource, *mut u8)> {
    let debut = Instant::now();
    let (faite, sorte) = match rangee(octets, len) {
        Some(faite) => (Some(faite), RANGEES),
        None => (a_part(), SEULES),
    };
    if faite.is_some() {
        let ns = debut.elapsed().as_nanos() as u64;
        compter(sorte, 1);
        compter(sorte + 1, octets);
        compter(sorte + 2, ns);
        COMPTES[sorte + 3].fetch_max(ns, Relaxed);
    }
    faite
}

fn rangee(octets: u64, len: u64) -> Option<(ID3D12Resource, *mut u8)> {
    if !allume(Essai::Objets) {
        return None;
    }
    if octets == 0 || octets > PLUS_GROSSE {
        compter(GROSSES, 1);
        return None;
    }
    let (prise, manque) = {
        let mut blocs = blocs();
        let prise = blocs.prendre(octets).and_then(|(n, ici)| {
            let memoire = &blocs.blocs[n].as_ref()?.memoire;
            Some((Prise { n, ici, octets }, memoire.tas.clone(), memoire.carte))
        });
        (prise, blocs.manque())
    };
    if manque {
        REVEIL.notify_one();
    }
    let Some((prise, tas, carte)) = prise else {
        compter(SANS_PLACE, 1);
        return None;
    };
    // Sans tampon, ou s'il ne peut pas porter sa place, elle revient ici.
    let tampon = host()?.uav_buffer_from(&tas, prise.ici, octets)?;
    let map = (carte + prise.ici as usize) as *mut u8;
    prise.donner(&tampon)?;
    crate::host::note_buffer("mapped in the card's memory, in a block", &tampon, octets);
    // SAFETY: la place, `octets` octets de ce bloc ouvert, que personne d'autre n'a.
    unsafe { std::ptr::write_bytes(map.add(len as usize), 0, (octets - len) as usize) };
    #[cfg(target_arch = "x86_64")]
    // SAFETY: les écritures vers la carte partent avant tout ce qui suit.
    unsafe {
        std::arch::x86_64::_mm_sfence()
    };
    Some((tampon, map))
}

/// Une place prise ; elle revient quand on la lâche.
struct Prise {
    n: usize,
    ici: u64,
    octets: u64,
}

impl Drop for Prise {
    fn drop(&mut self) {
        blocs().rendre(self.n, self.ici, self.octets, Instant::now());
    }
}

/// {4B1F6C02-93D7-4A0E-8E55-6A1D27C9F3B4}
const CLE: GUID = GUID::from_u128(0x4b1f_6c02_93d7_4a0e_8e55_6a1d_27c9_f3b4);

impl Prise {
    /// `tampon` tient sa place jusqu'à ce que D3D12 le détruise.
    fn donner(self, tampon: &ID3D12Resource) -> Option<()> {
        let place = Box::into_raw(Box::new(Place { entrees: &ENTREES, tenue: AtomicU32::new(1), _prise: self }));
        // SAFETY: un objet COM à nous, son premier champ est sa table ; `objet` a la référence de sa création.
        let objet = unsafe { IUnknown::from_raw(place.cast()) };
        // SAFETY: un appel simple sur un tampon vivant ; D3D12 prend sa référence, et la rend en le détruisant. Refusé,
        // `objet` a la dernière et rend la place : le tampon, que personne n'a encore, est lâché par l'appelant.
        unsafe { tampon.SetPrivateDataInterface(&CLE, &objet) }.ok()
    }
}

/// Une donnée privée d'un tampon : un petit objet COM (les trois entrées d'`IUnknown`) dont la fin rend la place.
#[repr(C)]
struct Place {
    entrees: &'static Entrees,
    tenue: AtomicU32,
    _prise: Prise,
}

#[repr(C)]
struct Entrees {
    demander: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    tenir: unsafe extern "system" fn(*mut c_void) -> u32,
    lacher: unsafe extern "system" fn(*mut c_void) -> u32,
}

static ENTREES: Entrees = Entrees { demander: Place::demander, tenir: Place::tenir, lacher: Place::lacher };

impl Place {
    unsafe extern "system" fn demander(this: *mut c_void, iid: *const GUID, vers: *mut *mut c_void) -> HRESULT {
        if vers.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        // SAFETY: les pointeurs de l'appelant ; `this` est une `Place` vivante.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Self::tenir(this);
                *vers = this;
                return windows::Win32::Foundation::S_OK;
            }
            *vers = std::ptr::null_mut();
        }
        windows::Win32::Foundation::E_NOINTERFACE
    }

    unsafe extern "system" fn tenir(this: *mut c_void) -> u32 {
        // SAFETY: une `Place` vivante.
        unsafe { &*this.cast::<Self>() }.tenue.fetch_add(1, Relaxed) + 1
    }

    unsafe extern "system" fn lacher(this: *mut c_void) -> u32 {
        // SAFETY: une `Place` vivante.
        let reste = unsafe { &*this.cast::<Self>() }.tenue.fetch_sub(1, AcqRel) - 1;
        if reste == 0 {
            // SAFETY: la dernière référence ; faite par `Box::into_raw` dans [`Prise::donner`].
            drop(unsafe { Box::from_raw(this.cast::<Self>()) });
        }
        reste
    }
}

/// Le fil qui fait les blocs, sur les cœurs économes : sans lui, les copies se font comme avant.
pub(crate) fn demarrer(economes: usize) {
    let fil = std::thread::Builder::new().name("hnh-objets".into()).spawn(move || {
        crate::host::disable_thread_power_throttling();
        if economes != 0 {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
            // SAFETY: le fil courant ; des cœurs de ce programme.
            unsafe { SetThreadAffinityMask(GetCurrentThread(), economes) };
        }
        loop {
            travailler();
        }
    });
    if let Err(e) = fil {
        tracing::warn!("objets (HNH) : fil non créé, chaque copie à part : {e}");
    }
}

/// Un bloc fait, un bloc rendu, ou un moment d'attente. Le premier ne se fait qu'à la première copie : la carte est prête.
fn travailler() {
    let mut etat = blocs();
    if etat.a_manque || etat.gardes != 0 {
        if etat.manque() {
            let serre = etat.serre();
            drop(etat);
            let Some(memoire) = Memoire::neuve(serre) else {
                std::thread::sleep(REFUSE);
                return;
            };
            blocs().ajouter(memoire, Instant::now());
            return;
        }
        if let Some(vieux) = etat.de_trop(Instant::now()) {
            drop(etat);
            drop(vieux);
            return;
        }
    }
    drop(REVEIL.wait_timeout(etat, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()));
}

/// La ligne du journal, par image, depuis la dernière ; `vivantes` : les copies d'objets et leurs octets, rangées ou non. Les
/// octets rangés peuvent les dépasser : une place compte par pas de 64 Kio, et jusqu'à ce que la carte ait fini de la lire.
pub(super) fn ligne(images: f64, vivantes: [u64; 2]) {
    if !prevu(Essai::Objets) {
        return;
    }
    let c: [u64; 10] = std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed));
    let (ranges, gardes) = {
        let blocs = blocs();
        (blocs.ranges, blocs.gardes)
    };
    if let Some(texte) = texte(&c, vivantes, ranges, gardes, images) {
        tracing::info!("{texte}");
    }
}

/// Rien si aucune copie n'a été faite.
fn texte(c: &[u64; 10], vivantes: [u64; 2], ranges: u64, gardes: u64, images: f64) -> Option<String> {
    if c[RANGEES] + c[SEULES] == 0 {
        return None;
    }
    let sorte = |i: usize| {
        let us = if c[i] == 0 { 0.0 } else { c[i + 2] as f64 / 1e3 / c[i] as f64 };
        format!("{:.2} ({:.3} Mo) en {us:.1} µs chacune, la plus longue {:.3} ms", c[i] as f64 / images, c[i + 1] as f64 / 1e6 / images, c[i + 3] as f64 / 1e6)
    };
    Some(format!(
        "copies d'objets du décor faites (HNH, objets), par image : rangées {} ; à part {}, dont essai allumé : sans place \
         {}, trop grosses {} ; en tout : {} copies vivantes de {:.0} Mo, dont rangées {:.0} Mo dans {} blocs de 64 Mio",
        sorte(RANGEES),
        sorte(SEULES),
        c[SANS_PLACE],
        c[GROSSES],
        vivantes[0],
        vivantes[1] as f64 / 1e6,
        ranges as f64 / 1e6,
        gardes / BLOC,
    ))
}

#[cfg(test)]
mod tests;
