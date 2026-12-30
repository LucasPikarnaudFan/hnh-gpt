//! HNH : les structures du lancer de rayons construites derrière le jeu (`crate::rt::hnh_derriere`), sur la vraie
//! carte et sans le jeu. Un petit jeu demande à chaque image ce que le vrai demande : une réserve de structures,
//! des objets remis à jour, d'autres construits, compactés puis rendus, une structure du haut, puis des rayons dont
//! la réponse exacte se calcule d'avance.
//!
//! Chacun seul dans son programme, avec `LARP_DEFER_LISTS=1` :
//! `larp_gpu-xxxx.exe list::hnh_derriere_carte_tests::<essai> --exact --ignored --nocapture`

use std::collections::{BTreeMap, VecDeque};
use std::mem::transmute;
use std::ptr::null;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_COMPUTE_PIPELINE_STATE_DESC, D3D12_ROOT_PARAMETER_TYPE_SRV,
    D3D12_ROOT_PARAMETER_TYPE_UAV, D3D12_SHADER_BYTECODE, ID3D12PipelineState, ID3D12Resource, ID3D12RootSignature,
};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use super::hnh_etapes_tests::entree;
use super::{ALLOCATOR_IIDS, LIST_IIDS, PAGEABLE_IIDS, S_OK, This, create_allocator, new_list, with_recording};
use crate::hnh_chemin::banc as parties;
use crate::hnh_essais::{Essai, forcer};
use crate::queue::{QUEUE_TEST, Releaser, hnh_presentee, release_held};
use crate::rt::hnh_derriere::groupe::tests::{forcer_reunion, refuser, refuses, travaux_refuses, un_fil_de_plus};
use crate::rt::hnh_derriere::tailles;
use crate::rt::hnh_derriere::tests as derriere;
use crate::shadow::{hnh_instances, hnh_pris};

/// Les images que la carte peut avoir en retard sur le jeu.
const EN_VOL: usize = 3;
/// Les carreaux d'un objet, deux triangles chacun, chacun à sa hauteur (en 64es).
const CARREAUX: usize = 4;
const TRIANGLES: u32 = CARREAUX as u32 * 2;
const SOMMETS: u32 = CARREAUX as u32 * 4;
/// Les octets d'un rayon dans le tampon des réponses.
const REPONSE: usize = 16;

const PRETE_A_BOUGER: u32 = 1;
const COMPACTABLE: u32 = 2;
const RAPIDE_A_CONSTRUIRE: u32 = 8;
const MISE_A_JOUR: u32 = 32;

/// Des nombres au hasard, les mêmes à chaque fois.
struct Hasard(u32);

impl Hasard {
    fn sous(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % n
    }

    fn hauteurs(&mut self) -> [u32; CARREAUX] {
        std::array::from_fn(|_| self.sous(448))
    }
}

/// La mémoire du jeu : des octets que la couche copie, ou que la carte est seule à garder.
struct Memoire {
    de: usize,
    pris: usize,
    octets: usize,
}

impl Memoire {
    /// Une plage neuve, gardée jusqu'à la fin du programme.
    fn brute(octets: usize) -> usize {
        // SAFETY: une plage neuve.
        let de = unsafe { VirtualAlloc(null(), octets, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) } as usize;
        assert_ne!(de, 0);
        de
    }

    fn neuve(octets: usize, a_la_carte: bool) -> Self {
        let octets = octets.next_multiple_of(1 << 16);
        let de = Self::brute(octets);
        if a_la_carte {
            assert!(crate::regions::take(de, octets));
        }
        crate::shadow::register(1, de as u64, octets as u64);
        Self { de, pris: 0, octets }
    }

    fn prendre(&mut self, octets: usize) -> u64 {
        let at = self.de + self.pris;
        self.pris += octets.next_multiple_of(256);
        assert!(self.pris <= self.octets, "mémoire de l'essai trop petite");
        at as u64
    }
}

fn poser<T: Copy>(at: u64, valeurs: &[T]) {
    // SAFETY: une place de l'essai, assez grande, que la carte n'est pas en train de lire.
    unsafe { std::ptr::copy_nonoverlapping(valeurs.as_ptr(), at as *mut T, valeurs.len()) };
}

// La réserve de structures du jeu (`g_mem_bvh_arena_q`), en petit.

static HANDEE: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());
static BLOC: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Le fil du jeu, seul à pouvoir poser des questions à la réserve ; et combien l'ont fait d'un autre.
static FIL_DU_JEU: AtomicU32 = AtomicU32::new(0);
static D_UN_AUTRE_FIL: AtomicUsize = AtomicUsize::new(0);

fn du_jeu() {
    // SAFETY: le fil courant.
    if unsafe { GetCurrentThreadId() } != FIL_DU_JEU.load(Relaxed) {
        D_UN_AUTRE_FIL.fetch_add(1, Relaxed);
    }
}

extern "system" fn taille_donnee(_: u64, at: u64) -> u64 {
    du_jeu();
    HANDEE.lock().unwrap().get(&at).copied().unwrap_or(0)
}

extern "system" fn a_elle(_: u64, at: u64) -> u8 {
    du_jeu();
    let [de, len] = BLOC.each_ref().map(|v| v.load(Relaxed));
    u8::from(at >= de && at < de + len)
}

/// Les plages rendues se reprennent, la première assez grande d'abord : deux structures ont souvent la même
/// adresse à quelques images d'écart.
struct Reserve {
    libres: BTreeMap<u64, u64>,
    /// Rendues à la couche avant que la carte ait fini avec elles : l'image où elles resservent, où, combien.
    tard: VecDeque<(u64, u64, u64)>,
}

impl Reserve {
    fn neuve(octets: u64) -> Self {
        let de = crate::rt::block(octets, |_| 0);
        assert_ne!(de, 0, "pas de bloc pour les structures");
        BLOC[0].store(de, Relaxed);
        BLOC[1].store(octets, Relaxed);
        HANDEE.lock().unwrap().clear();
        static mut TABLE: [usize; 32] = [0; 32];
        static mut OBJET: [usize; 1] = [0];
        static mut GLOBALE: [usize; 1] = [0];
        // SAFETY: un seul essai par programme ; ces trois mots ne changent plus ensuite.
        unsafe {
            TABLE[0x48 / 8] = taille_donnee as *const () as usize;
            TABLE[0xC0 / 8] = a_elle as *const () as usize;
            OBJET[0] = &raw const TABLE as usize;
            GLOBALE[0] = &raw const OBJET as usize;
            crate::bvh::arena_at(&raw const GLOBALE as usize, None);
        }
        Self { libres: BTreeMap::from([(de, octets)]), tard: VecDeque::new() }
    }

    fn prendre(&mut self, octets: u64) -> u64 {
        let octets = octets.next_multiple_of(256);
        let (&at, &libre) = self.libres.iter().find(|l| *l.1 >= octets).expect("réserve de structures pleine");
        self.libres.remove(&at);
        if libre > octets {
            self.libres.insert(at + octets, libre - octets);
        }
        HANDEE.lock().unwrap().insert(at, octets);
        at
    }

    /// Comme `xmem_free_bvh` : la couche d'abord, puis la réserve. Ce que la plage gardait.
    fn oublier(at: u64) -> u64 {
        assert!(crate::bvh::structure_freed(at), "la réserve reprend sa plage");
        HANDEE.lock().unwrap().remove(&at).expect("rendue deux fois")
    }

    /// Rend ce que la carte ne lit plus : la plage ressert aussitôt.
    fn rendre(&mut self, at: u64) {
        let octets = Self::oublier(at);
        self.remettre(at, octets);
    }

    /// Rend dès maintenant ce qu'une liste pas encore envoyée emploie, pour voir si la couche le garde en vie ; la
    /// plage ne ressert qu'à partir de l'image `quand`.
    fn rendre_tot(&mut self, at: u64, quand: u64) {
        let octets = Self::oublier(at);
        self.tard.push_back((quand, at, octets));
    }

    /// Au début de l'image `n`.
    fn reprendre(&mut self, n: u64) {
        while self.tard.front().is_some_and(|t| t.0 <= n) {
            let (_, at, octets) = self.tard.pop_front().unwrap();
            self.remettre(at, octets);
        }
    }

    fn remettre(&mut self, at: u64, mut octets: u64) {
        let mut de = at;
        if let Some((&avant, &n)) = self.libres.range(..at).next_back()
            && avant + n == at
        {
            self.libres.remove(&avant);
            (de, octets) = (avant, octets + n);
        }
        if let Some(n) = self.libres.remove(&(de + octets)) {
            octets += n;
        }
        self.libres.insert(de, octets);
    }
}

/// Comment le jeu décrit la géométrie d'un objet : les quatre façons que la couche traite chacune à sa manière.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Forme {
    /// Nombres entiers sur 16 bits, sommets en trois nombres ; déplacée par une matrice qui ne vit que le temps de l'appel.
    Deplacee,
    /// Nombres entiers sur 32 bits, sommets en demi-précision.
    Demi,
    /// Triangles serrés de la console, refaits par un programme à nous.
    Serree,
    /// Sommets entiers de la console, refaits par un programme à nous.
    Entiere,
}

const FORMES: [Forme; 4] = [Forme::Deplacee, Forme::Demi, Forme::Serree, Forme::Entiere];

/// Où sont les triangles de chaque forme : les mêmes pour tous les objets.
struct Indices {
    courts: u64,
    longs: u64,
    serres: u64,
}

impl Indices {
    fn poses(m: &mut Memoire) -> Self {
        let tous: Vec<u32> = (0..CARREAUX as u32).flat_map(|q| [0, 1, 2, 2, 1, 3].map(|s| 4 * q + s)).collect();
        let courts = m.prendre(tous.len() * 2);
        poser(courts, &tous.iter().map(|&i| i as u16).collect::<Vec<_>>());
        let longs = m.prendre(tous.len() * 4);
        poser(longs, &tous);
        // Un en-tête (combien de blocs, combien de triangles), un bloc qui commence au premier nombre, un mot par
        // triangle (trois places de 7 bits), puis les nombres : ici tous les sommets, dans l'ordre.
        let serres = m.prendre(1024);
        let mut mots = vec![1u32, TRIANGLES, 0, 0, 0, 0, 0];
        mots.extend(tous.chunks(3).map(|t| t[0] | t[1] << 7 | t[2] << 14));
        mots.extend((0..SOMMETS / 2).map(|i| 2 * i | (2 * i + 1) << 16));
        poser(serres, &mots);
        Self { courts, longs, serres }
    }
}

const OCTETS_DES_SOMMETS: usize = 32 + SOMMETS as usize * 12;

fn demi(x: f32) -> u16 {
    if x == 0.0 {
        return 0;
    }
    let bits = x.to_bits();
    ((((bits >> 23) & 0xFF) - 112) << 10 | (bits >> 13) & 0x3FF) as u16
}

/// Écrit les sommets d'un objet à `at` ; leur adresse telle que le jeu la donne.
fn poser_sommets(at: u64, forme: Forme, hauteurs: &[u32; CARREAUX]) -> u64 {
    let sommets = hauteurs.iter().enumerate().flat_map(|(q, &h)| {
        let q = q as u32 * 64;
        [[q, 0, h], [q + 48, 0, h], [q, 48, h], [q + 48, 48, h]]
    });
    let vrai = |v: u32| v as f32 / 64.0;
    match forme {
        Forme::Deplacee | Forme::Serree => {
            poser(at, &sommets.map(|s| s.map(vrai)).collect::<Vec<_>>());
            at
        }
        Forme::Demi => {
            poser(at, &sommets.map(|s| { let [x, y, z] = s.map(|v| demi(vrai(v))); [x, y, z, 0] }).collect::<Vec<_>>());
            at
        }
        Forme::Entiere => {
            let pas = (1.0f32 / 64.0).to_bits();
            // (2 : les trois nombres dans l'ordre x, y, z ; 0 les donne à l'envers)
            poser(at, &[0u32, 0, 0, 2, pas, pas, pas, 0]);
            // Trois nombres de 24, 24 et 16 bits, le deuxième coupé en deux.
            poser(at + 32, &sommets.map(|[x, y, z]| [x << 8 | y & 0xFF, (y >> 8) & 0xFFFF | z << 16]).collect::<Vec<_>>());
            at + 32
        }
    }
}

/// Une structure du bas telle que les rayons doivent la voir.
#[derive(Clone)]
struct Objet {
    at: u64,
    /// Octets de travail d'une construction et d'une mise à jour.
    travail: [u64; 2],
    forme: Forme,
    /// Depuis sa dernière construction, en 64es.
    hauteurs: [u32; CARREAUX],
    drapeaux: u32,
}

/// Une construction que le jeu demande.
#[derive(Clone)]
struct Construction {
    at: u64,
    travail: u64,
    forme: Forme,
    hauteurs: [u32; CARREAUX],
    drapeaux: u32,
    /// Où le jeu veut la taille compactée ; 0 : nulle part.
    demande: u64,
}

/// L'état d'un objet qui ne bouge pas, de sa naissance à sa fin.
enum Vie {
    /// Construit à cette image ; sa taille compactée arrive dans cette place.
    Neuf(u64, u64),
    /// Compacté, là jusqu'à cette image.
    Pose(u64),
}

struct Fixe {
    objet: Objet,
    vie: Vie,
}

struct Rayons {
    racine: ID3D12RootSignature,
    programme: ID3D12PipelineState,
}

impl Rayons {
    fn neufs(host: &crate::host::Host) -> Self {
        const PROGRAMME: &[u8] = include_bytes!("hnh_derriere_carte/rayons.dxil");
        let racine = crate::host::root_signature_from_params(&host.device, &[
            crate::host::root_param_constants(0, 4),
            crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 0),
            crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0),
            crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 1),
        ])
        .unwrap();
        // SAFETY: le programme et la racine vivent pendant l'appel.
        let programme = unsafe {
            host.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&racine),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: PROGRAMME.as_ptr().cast(), BytecodeLength: PROGRAMME.len() },
                ..Default::default()
            })
        }
        .unwrap();
        Self { racine, programme }
    }
}

/// Les demandes de taille d'un appel, au plus, quand le jeu les recopie.
const PAR_APPEL: usize = 4;

/// Comme dans le vrai jeu : le tampon de passage, dont chaque appel reprend les places depuis la première, et celui où le jeu
/// recopie la taille de chaque objet fixe, qu'il relit plus tard.
#[derive(Clone, Copy)]
struct Passage {
    places: u64,
    passage: This,
    relu: u64,
    releve: This,
}

impl Passage {
    fn neuf(objets: usize) -> Self {
        let [places, relu] = [(PAR_APPEL, true), (objets, false)].map(|(n, a_la_carte)| Memoire::neuve(n * 8, a_la_carte).prendre(n * 8));
        Self { places, passage: tampon(places, PAR_APPEL * 8), relu, releve: tampon(relu, objets * 8) }
    }

    /// Les huit octets de la place `i` dans celle de l'objet qui relit à `vers`, comme le jeu l'écrit dans la liste `l`.
    fn recopier(&self, l: This, i: usize, vers: u64) {
        // SAFETY: l'entrée 15 des listes du jeu (`CopyBufferRegion`).
        let copier: extern "system" fn(This, This, u64, This, u64, u64) = unsafe { transmute(entree(l, 15)) };
        copier(l, self.releve, vers - self.relu, self.passage, i as u64 * 8, 8);
    }
}

/// Un tampon du jeu, à une adresse à lui.
fn tampon(at: u64, octets: usize) -> This {
    let description = [1u64, 0, octets as u64, 1 | 1 << 32 | 1 << 48, 1 << 32, 1 << 32, 0];
    let iid = crate::object::guid(0x696442be, 0xa72e, 0x4059, [0xbc, 0x79, 0x5b, 0x5c, 0x98, 0x04, 0x0f, 0xad]);
    let mut fait = null();
    assert_eq!(crate::resource::create_at_address(null(), at, description.as_ptr().cast(), 0, null(), &iid, &mut fait), S_OK);
    fait
}

/// Les tailles que le jeu a relues au bout de ses recopies : l'image, l'objet, les octets, et ceux de la structure entière.
static RELUES: Mutex<Vec<[u64; 4]>> = Mutex::new(Vec::new());

/// Une liste du jeu et ses entrées.
struct Liste(This);

impl Liste {
    fn neuve(allocateur: This) -> Self {
        let mut l = null();
        assert_eq!(new_list(D3D12_COMMAND_LIST_TYPE_DIRECT.0 as u32, allocateur, null(), &LIST_IIDS[0], &mut l), S_OK);
        Self(l)
    }

    fn fermer(&self) {
        // SAFETY: l'entrée 9 des listes du jeu.
        let fermer: extern "system" fn(This) -> crate::object::HRESULT = unsafe { transmute(entree(self.0, 9)) };
        assert_eq!(fermer(self.0), S_OK);
    }

    fn reprendre(&self, allocateur: This) {
        // SAFETY: l'entrée 10 des listes du jeu.
        let reprendre: extern "system" fn(This, This, This) -> crate::object::HRESULT = unsafe { transmute(entree(self.0, 10)) };
        assert_eq!(reprendre(self.0, allocateur, null()), S_OK);
    }

    /// La carte y écrit `valeur` une fois tout ce qui précède dans la liste fait.
    fn ecrire(&self, ou: &AtomicU64, valeur: u32) {
        // SAFETY: l'entrée 69 des listes du jeu.
        let ecrire: extern "system" fn(This, u64, u32, u32, u32) = unsafe { transmute(entree(self.0, 69)) };
        ecrire(self.0, ou.as_ptr() as u64, valeur, 0, 0);
    }
}

/// La barrière que le jeu écrit dans la liste `l` avant de reprendre sa mémoire de travail au début.
fn barriere(l: This) {
    // SAFETY: l'entrée 26 des listes du jeu ; une barrière sur toute écriture des shaders.
    let barriere: extern "system" fn(This, u32, *const [u64; 4]) -> u32 = unsafe { transmute(entree(l, 26)) };
    barriere(l, 1, &[2, 0, 0, 0]);
}

fn rendre(objet: This) {
    // SAFETY: l'entrée 2 de tout objet donné au jeu.
    let rendre: extern "system" fn(This) -> u32 = unsafe { transmute(entree(objet, 2)) };
    rendre(objet);
}

/// Ce que le jeu garde d'une image à l'autre pour une des images en vol.
struct Tour {
    constructions: Liste,
    rayons: Liste,
    abandonnee: Liste,
    /// Une place par construction de l'image, et une pour les instances.
    sommets: Vec<u64>,
    pris: usize,
    instances: u64,
    /// Avec [`Jeu::avec_tableaux`] : combien d'instances y tiennent, et une liste à envoyer pendant que le jeu les écrit.
    place: usize,
    vide: Liste,
    vide_partie: bool,
    /// Ce que ses rayons doivent toucher : par instance, les hauteurs de ses carreaux et la sienne ; puis la forme et
    /// l'adresse de sa structure.
    attendu: Vec<([u32; CARREAUX], u32, Forme, u64)>,
    faite: &'static AtomicU64,
}

/// Ce qu'un jeu demande à chaque image, et ses mémoires : la réserve de structures et le travail des constructions.
#[derive(Clone, Copy)]
struct Taille {
    animes: usize,
    fixes: usize,
    reserve: u64,
    travail: u64,
    /// Le jeu demande les tailles et les recopie comme le vrai ([`Passage`]) ; sinon il relit les places elles-mêmes.
    recopie: bool,
}

impl Default for Taille {
    fn default() -> Self {
        Self { animes: 0, fixes: 0, reserve: 64 << 20, travail: 4 << 20, recopie: false }
    }
}

const INSTANCES: usize = 1024;
/// Avec [`Jeu::avec_tableaux`], le plus grand tampon d'instances.
const PLACE: usize = 2 * INSTANCES;

struct Jeu {
    taille: Taille,
    hasard: Hasard,
    file: This,
    allocateur: This,
    reserve: Reserve,
    travail: u64,
    travail_octets: u64,
    /// Ce que les appels en ont pris depuis la dernière barrière du jeu.
    travail_pris: u64,
    tailles: Vec<u64>,
    passage: Option<Passage>,
    indices: Indices,
    tours: Vec<Tour>,
    /// [`Jeu::avec_tableaux`] : où sont les tampons d'instances, deux places par image en vol, et sur quatre gestes combien
    /// avec `LARP_HNH_INSTANCES_JUSTES`.
    tableaux: Option<(u64, u32)>,
    /// Quand ce réglage change (à part : ce que le jeu demande n'en dépend pas).
    choix: Hasard,
    hautes: [u64; 2],
    rayons: Rayons,
    reponses: (ID3D12Resource, usize),
    /// Mémoire que le jeu rendra, et à quelle image.
    a_rendre: VecDeque<(u64, u64)>,
    animes: Vec<Objet>,
    fixes: Vec<Fixe>,
    /// Tout ce que les rayons ont répondu, image après image.
    vu: Vec<[u32; 4]>,
    /// L'image en cours ; ce que le jeu a fait à chaque adresse ; ce que la couche avait refusé au début des
    /// dernières images. Pour comprendre un rayon faux.
    n: u64,
    histoire: BTreeMap<u64, VecDeque<String>>,
    refus: VecDeque<(u64, Vec<u64>)>,
}

static FAITES: [AtomicU64; EN_VOL] = [const { AtomicU64::new(0) }; EN_VOL];

impl Jeu {
    fn neuf(taille: Taille) -> Self {
        // SAFETY: le fil courant.
        FIL_DU_JEU.store(unsafe { GetCurrentThreadId() }, Relaxed);
        D_UN_AUTRE_FIL.store(0, Relaxed);
        FAITES.iter().for_each(|f| f.store(0, Relaxed));
        let host = crate::host::host().expect("une carte Direct3D 12");
        assert!(super::thin::on(), "LARP_DEFER_LISTS=1");
        crate::bvh::now_hooked(0);
        let genre = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let description = D3D12_COMMAND_QUEUE_DESC { Type: genre, ..Default::default() };
        let (mut file, mut allocateur) = (null(), null());
        assert_eq!(crate::queue::create(null(), (&raw const description).cast(), &PAGEABLE_IIDS[0], &mut file), S_OK);
        assert_eq!(create_allocator(null(), genre.0 as u32, &ALLOCATOR_IIDS[0], &mut allocateur), S_OK);
        // Par image : chaque objet construit une fois au plus, et de quoi remplir les listes abandonnées.
        let constructions = taille.animes * 2 + taille.fixes + 64;
        let mut donnees = Memoire::neuve(
            EN_VOL * (constructions * OCTETS_DES_SOMMETS.next_multiple_of(256) + INSTANCES * 64) + (1 << 16),
            false,
        );
        let indices = Indices::poses(&mut donnees);
        let tours = (0..EN_VOL)
            .map(|k| Tour {
                constructions: Liste::neuve(allocateur),
                rayons: Liste::neuve(allocateur),
                abandonnee: Liste::neuve(allocateur),
                sommets: (0..constructions).map(|_| donnees.prendre(OCTETS_DES_SOMMETS)).collect(),
                pris: 0,
                instances: donnees.prendre(INSTANCES * 64),
                place: INSTANCES,
                vide: Liste::neuve(allocateur),
                vide_partie: false,
                attendu: Vec::new(),
                faite: &FAITES[k],
            })
            .collect();
        let travail_octets = taille.travail;
        let mut a_la_carte = Memoire::neuve(travail_octets as usize + (1 << 16), true);
        let travail = a_la_carte.prendre(travail_octets as usize);
        let passage = taille.recopie.then(|| Passage::neuf(taille.fixes));
        let tailles = (0..taille.fixes).map(|i| passage.map_or_else(|| a_la_carte.prendre(8), |p| p.relu + 8 * i as u64)).collect();
        let reserve = Reserve::neuve(taille.reserve);
        let haute_octets = Self::prevoir(&[0, PRETE_A_BOUGER, INSTANCES as u32, 0], 0)[0];
        let hautes = [0; 2].map(|_| crate::rt::block(haute_octets, |_| 0));
        let octets = EN_VOL * INSTANCES * CARREAUX * 2 * REPONSE;
        let reponses = host.shared_buffer(crate::hostmem::Pool::RayTracing, octets as u64).unwrap();
        Self {
            taille,
            hasard: Hasard(24_12_2026),
            file,
            allocateur,
            reserve,
            travail,
            travail_octets,
            travail_pris: 0,
            tailles,
            passage,
            indices,
            tours,
            tableaux: None,
            choix: Hasard(9),
            hautes,
            rayons: Rayons::neufs(host),
            reponses: (reponses.0, reponses.1 as usize),
            a_rendre: VecDeque::new(),
            animes: Vec::new(),
            fixes: Vec::new(),
            vu: Vec::new(),
            n: 0,
            histoire: BTreeMap::new(),
            refus: VecDeque::new(),
        }
    }

    fn noter(&mut self, at: u64, quoi: String) {
        let sienne = self.histoire.entry(at).or_default();
        sienne.push_back(format!("{} {quoi}", self.n));
        if sienne.len() > 12 {
            sienne.pop_front();
        }
    }

    /// Rend `at` : tout de suite, ou dès maintenant alors que des listes l'emploient encore.
    fn rendre(&mut self, at: u64, tot: bool) {
        self.noter(at, if tot { "rendue tôt" } else { "rendue" }.to_owned());
        if tot {
            self.reserve.rendre_tot(at, self.n + EN_VOL as u64);
        } else {
            self.reserve.rendre(at);
        }
    }

    /// Ce que le jeu demande avant de réserver : la place d'une structure, et celle du travail.
    fn prevoir(entete: &[u32; 4], geometrie: u64) -> [u64; 3] {
        let entrees = [u64::from(entete[0]) | u64::from(entete[1]) << 32, u64::from(entete[2]) | u64::from(entete[3]) << 32, geometrie];
        let mut tailles = [0u64; 3];
        crate::bvh::prebuild(0, entrees.as_ptr().cast(), null(), tailles.as_mut_ptr().cast());
        assert!(tailles[0] > 0 && tailles[1] > 0);
        tailles
    }

    /// La géométrie d'un objet, comme le jeu la décrit : sept mots. `matrice` : où est la sienne, s'il en a une.
    fn decrire(&self, forme: Forme, sommets: u64, matrice: u64) -> [u64; 7] {
        let deux = |a: u32, b: u32| u64::from(a) | u64::from(b) << 32;
        let (matrice, indices, format, ib, pas) = match forme {
            Forme::Deplacee => (matrice, 57, 6, self.indices.courts, 12),
            Forme::Demi => (0, 42, 10, self.indices.longs, 8),
            Forme::Serree => (0, 53, 6, self.indices.serres, 12),
            Forme::Entiere => (0, 57, 16, self.indices.courts, 8),
        };
        [deux(0, 1), matrice, deux(indices, format), deux(TRIANGLES * 3, SOMMETS), ib, sommets, pas]
    }

    fn reserver(&mut self, forme: Forme, drapeaux: u32) -> Objet {
        // (les adresses ne comptent pas, seulement s'il y en a une)
        let geometrie = self.decrire(forme, 0x1000, 0x1000);
        let [octets, construire, mettre_a_jour] = Self::prevoir(&[1, drapeaux, 1, 0], geometrie.as_ptr() as u64);
        let at = self.reserve.prendre(octets);
        Objet { at, travail: [construire, mettre_a_jour], forme, hauteurs: [0; CARREAUX], drapeaux }
    }

    /// Demande des constructions en un seul appel, puis efface tout ce qui ne vit que le temps de l'appel. Ce que
    /// l'appel a duré.
    fn demander(&mut self, k: usize, l: This, toutes: &[Construction]) -> Duration {
        let mut matrices: Vec<[f32; 12]> = Vec::with_capacity(toutes.len());
        let mut geometries: Vec<[u64; 7]> = Vec::with_capacity(toutes.len());
        let mut demandes: Vec<[u64; 2]> = Vec::with_capacity(toutes.len());
        let mut descriptions: Vec<[u64; 10]> = Vec::with_capacity(toutes.len());
        // Comme le jeu : chaque appel prend la suite, sans barrière, tant qu'il y a de la place. Une image sur quatre
        // reprend au début à chaque appel sans rien dire : à la couche de le voir.
        let besoin: u64 = toutes.iter().map(|c| c.travail.next_multiple_of(256)).sum();
        if self.taille.fixes != 0 && self.n % 4 == 3 {
            self.travail_pris = 0;
        } else if self.travail_pris + besoin > self.travail_octets {
            barriere(l);
            self.travail_pris = 0;
        }
        let mut travail = self.travail + self.travail_pris;
        self.travail_pris += besoin;
        let abandonnee = if l == self.tours[k].abandonnee.0 { " (liste abandonnée)" } else { "" };
        for c in toutes {
            let quoi = if c.drapeaux & MISE_A_JOUR != 0 { "mise à jour" } else { "construite" };
            self.noter(c.at, format!("{quoi}{abandonnee}{}", if c.demande != 0 { ", taille demandée" } else { "" }));
            let at = self.tours[k].sommets[self.tours[k].pris];
            self.tours[k].pris += 1;
            // Une partie de la hauteur vient de la matrice, une autre à chaque fois.
            let deplacee = if c.forme == Forme::Deplacee { c.hauteurs.iter().min().unwrap() / 2 } else { 0 };
            let sommets = poser_sommets(at, c.forme, &c.hauteurs.map(|h| h - deplacee));
            matrices.push([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, deplacee as f32 / 64.0]);
            geometries.push(self.decrire(c.forme, sommets, matrices.last().unwrap().as_ptr() as u64));
            demandes.push([c.demande, 0]);
            descriptions.push([
                c.at,
                1 | u64::from(c.drapeaux) << 32,
                1,
                geometries.last().unwrap().as_ptr() as u64,
                0,
                travail,
                u64::from(c.demande != 0),
                demandes.last().unwrap().as_ptr() as u64,
                0,
                0,
            ]);
            travail += c.travail.next_multiple_of(256);
        }
        assert!(travail <= self.travail + self.travail_octets);
        let debut = Instant::now();
        crate::bvh::build(0, l as usize, toutes.len() as u32, descriptions.as_ptr().cast());
        let duree = debut.elapsed();
        matrices.iter_mut().for_each(|m| m.fill(f32::NAN));
        geometries.iter_mut().for_each(|g| g.fill(0xDDDD_DDDD_DDDD_DDDD));
        demandes.iter_mut().for_each(|d| d.fill(0xDDDD_DDDD_DDDD_DDDD));
        descriptions.iter_mut().for_each(|d| d.fill(0xDDDD_DDDD_DDDD_DDDD));
        std::hint::black_box((&matrices, &geometries, &demandes, &descriptions));
        duree
    }

    /// Comme le vrai jeu : entre deux barrières, un appel qui reprend la mémoire de travail et les places du tampon de passage
    /// depuis le début ; puis chaque place recopiée dans celle de son objet, une image sur deux dans la liste d'après, que nos
    /// fils peuvent traduire avant celle-ci.
    fn demander_et_recopier(&mut self, k: usize, l: This, lot: &[Construction], p: Passage) {
        barriere(l);
        self.travail_pris = 0;
        let siennes: Vec<_> =
            lot.iter().enumerate().map(|(i, c)| Construction { demande: p.places + 8 * i as u64, ..c.clone() }).collect();
        self.demander(k, l, &siennes);
        barriere(l);
        self.travail_pris = 0;
        // (sans `LARP_HNH_TAILLES_DERRIERE`, une recopie traduite après l'appel suivant lirait la taille d'un autre)
        let ou = if tailles::allume() && self.n % 2 == 1 { self.tours[k].rayons.0 } else { l };
        for (i, c) in lot.iter().enumerate() {
            p.recopier(ou, i, c.demande);
        }
        barriere(ou);
    }

    /// La mise à jour d'un objet qui bouge, ou de temps en temps sa construction entière au même endroit. La carte en
    /// panne de mémoire, il reste où il était.
    fn bouger(&mut self, i: usize) -> Construction {
        let (hauteurs, entiere) = if self.panne() {
            (self.animes[i].hauteurs, false)
        } else {
            (self.hasard.hauteurs(), self.hasard.sous(24) == 0)
        };
        let o = &mut self.animes[i];
        o.hauteurs = hauteurs;
        let drapeaux = o.drapeaux | if entiere { 0 } else { MISE_A_JOUR };
        Construction { at: o.at, travail: o.travail[usize::from(!entiere)].max(256), forme: o.forme, hauteurs, drapeaux, demande: 0 }
    }

    /// Les images où la carte refuse tout tampon à décoder : le jeu n'y demande que des mises à jour, qui ne bougent
    /// rien. Une structure effacée se verrait ; une laissée comme elle était, non.
    fn panne(&self) -> bool {
        self.taille.fixes != 0 && self.n % 11 == 8
    }

    fn naitre(&mut self, forme: Forme, drapeaux: u32, demande: u64) -> (Objet, Construction) {
        let mut objet = self.reserver(forme, drapeaux);
        objet.hauteurs = self.hasard.hauteurs();
        let c = Construction { at: objet.at, travail: objet.travail[0], forme, hauteurs: objet.hauteurs, drapeaux, demande };
        (objet, c)
    }

    /// Des constructions que personne ne verra : rendues aussitôt après l'appel.
    fn ephemeres(&mut self, k: usize, l: This, combien: usize) {
        let mut toutes = Vec::new();
        for i in 0..combien {
            toutes.push(self.naitre(FORMES[i % 4], PRETE_A_BOUGER, 0).1);
        }
        self.demander(k, l, &toutes);
        for c in toutes {
            self.rendre(c.at, true);
        }
    }

    /// Les instances dans des tampons que la carte possède, comme celles du vrai jeu.
    fn avec_tableaux(taille: Taille, chance: u32) -> Self {
        let mut jeu = Self::neuf(taille);
        jeu.tableaux = Some((Memoire::brute(EN_VOL * 2 * PLACE * 64) as u64, chance));
        (0..EN_VOL).for_each(|k| jeu.nouveau_tableau(k));
        jeu
    }

    /// Un tampon pour les instances de l'image en vol `k` : à une de ses deux places, d'une taille ou d'une autre, plein de
    /// ce que la mémoire portait.
    fn nouveau_tableau(&mut self, k: usize) {
        let place = 2 * k + self.hasard.sous(2) as usize;
        let combien = PLACE >> self.hasard.sous(4);
        let at = self.tableaux.unwrap().0 + (place * PLACE * 64) as u64;
        poser(at, &vec![0xDDDD_DDDDu32; combien * 16]);
        hnh_pris::creer(at, combien * 64);
        (self.tours[k].instances, self.tours[k].place) = (at, combien);
    }

    /// Le jeu ouvre le tampon des instances de l'image, en écrit à partir de la `de`-ième, le referme.
    fn remplir_le_tableau(&mut self, k: usize, de: usize, instances: &[[u32; 16]]) {
        let (at, place) = (self.tours[k].instances, self.tours[k].place);
        assert!(de + instances.len() <= place);
        self.choisir();
        hnh_pris::remplir(at, place * 64, || poser(at + de as u64 * 64, instances));
        self.choisir();
    }

    /// Le réglage pour le geste qui suit.
    fn choisir(&mut self) {
        forcer(Essai::Memoire, self.choix.sous(4) < self.tableaux.unwrap().1);
    }

    /// Des listes partent à la carte pendant que le jeu écrit la suite.
    fn envoyer_au_milieu(&mut self, k: usize) {
        static VIDES: [AtomicU64; EN_VOL] = [const { AtomicU64::new(0) }; EN_VOL];
        let tour = &mut self.tours[k];
        assert!(!std::mem::replace(&mut tour.vide_partie, true));
        tour.vide.ecrire(&VIDES[k], 1);
        tour.vide.fermer();
        self.envoyer(&[self.tours[k].vide.0]);
    }

    /// Les instances de l'image à leur place. Avec [`Self::avec_tableaux`], comme le fait le vrai jeu (`+0x75480` de son
    /// programme) : il ouvre le tampon, les y écrit, le referme, et demande la taille de la structure. Et deux fois sur
    /// trois, un des cas où `crate::shadow::hnh_instances` doit se méfier.
    fn ecrire_les_instances(&mut self, k: usize, justes: &[[u32; 16]]) {
        if self.tableaux.is_none() {
            poser(self.tours[k].instances, justes);
            return;
        }
        // Les mêmes, bien trop hautes : un rayon le voit.
        let fausses: Vec<_> = justes.iter().map(|mots| { let mut m = *mots; m[11] = 99f32.to_bits(); m }).collect();
        let (toutes, moitie) = (justes.len(), justes.len() / 2);
        let demander = |jeu: &Self, combien: usize| {
            Self::prevoir(&[0, PRETE_A_BOUGER, combien as u32, 0], jeu.tours[k].instances);
        };
        match self.hasard.sous(15) {
            // Le décor change : un autre tampon, ailleurs ou d'une autre taille ; le vieux tout juste refermé, ou non.
            i @ 0..2 => {
                if i == 0 {
                    self.remplir_le_tableau(k, 0, &fausses);
                }
                hnh_pris::rendre(self.tours[k].instances);
                self.nouveau_tableau(k);
                self.remplir_le_tableau(k, 0, justes);
                demander(self, toutes);
            }
            // Réécrit dans la même image, après la question ou avant.
            i @ 2..4 => {
                self.remplir_le_tableau(k, 0, &fausses);
                if i == 2 {
                    demander(self, toutes);
                }
                self.remplir_le_tableau(k, 0, justes);
                demander(self, toutes);
            }
            // Réécrit en partie, et la question ne compte que cette part.
            4 => {
                self.remplir_le_tableau(k, 0, &[&fausses[..moitie], &justes[moitie..]].concat());
                demander(self, toutes);
                self.remplir_le_tableau(k, 0, &justes[..moitie]);
                demander(self, moitie);
            }
            // Au milieu, après la question, et plus de question.
            5 => {
                self.remplir_le_tableau(k, 0, &[&justes[..moitie], &fausses[moitie..]].concat());
                demander(self, toutes);
                self.remplir_le_tableau(k, moitie, &justes[moitie..]);
            }
            // La question ne vient pas, compte trop peu, ou compte tout le tampon.
            6 => self.remplir_le_tableau(k, 0, justes),
            i @ 7..9 => {
                self.remplir_le_tableau(k, 0, justes);
                demander(self, if i == 7 { moitie } else { self.tours[k].place });
            }
            // La carte reçoit d'autres listes avant la question, ou après.
            i @ 9..11 => {
                self.remplir_le_tableau(k, 0, justes);
                if i == 9 {
                    self.envoyer_au_milieu(k);
                }
                demander(self, toutes);
                if i == 10 {
                    self.envoyer_au_milieu(k);
                }
            }
            _ => {
                self.remplir_le_tableau(k, 0, justes);
                demander(self, toutes);
            }
        }
        self.choisir();
    }

    /// La structure du haut, dans la liste `l` : toutes les structures du bas, mêlées, chacune à sa hauteur.
    fn mettre_en_haut(&mut self, k: usize, n: u64, l: This) {
        let mut bas: Vec<(u64, [u32; CARREAUX], Forme)> =
            self.animes.iter().chain(self.fixes.iter().map(|f| &f.objet)).map(|o| (o.at, o.hauteurs, o.forme)).collect();
        for i in (1..bas.len()).rev() {
            bas.swap(i, self.hasard.sous(i as u32 + 1) as usize);
        }
        // Le nombre d'instances change : le tableau de la structure du haut doit parfois grandir.
        let combien = (bas.len() - self.hasard.sous(8) as usize).min(if n % 40 < 20 { bas.len() } else { bas.len() * 3 / 4 });
        bas.truncate(combien);
        self.tours[k].attendu.clear();
        let mut instances = Vec::with_capacity(combien);
        for (i, (at, hauteurs, forme)) in bas.into_iter().enumerate() {
            let sienne = self.hasard.sous(512);
            self.tours[k].attendu.push((hauteurs, sienne, forme, at));
            let x = (16 * (i % 16)) as f32;
            let y = (2 * (i / 16)) as f32;
            let matrice = [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, sienne as f32 / 64.0].map(f32::to_bits);
            let mut mots = [0u32; 16];
            mots[..12].copy_from_slice(&matrice);
            mots[12] = i as u32 | 0xFF << 24;
            mots[14] = at as u32;
            mots[15] = (at >> 32) as u32;
            instances.push(mots);
        }
        self.ecrire_les_instances(k, &instances);
        let tour = &self.tours[k];
        let mut description = [
            self.hautes[(n / 5) as usize % 2],
            u64::from(PRETE_A_BOUGER) << 32,
            combien as u64,
            tour.instances,
            0,
            self.travail,
            0,
            0,
            0,
            0,
        ];
        crate::bvh::build(0, l as usize, 1, description.as_ptr().cast());
        description.fill(0xDDDD_DDDD_DDDD_DDDD);
        std::hint::black_box(&description);
    }

    /// Les rayons de l'image, dans une autre liste : elle nomme la structure du haut sans attendre qu'elle soit faite.
    fn lancer(&mut self, k: usize, n: u64) {
        let tour = &self.tours[k];
        let (rayons, sorties) = (&self.rayons, &self.reponses.0);
        let combien = tour.attendu.len() as u32;
        let haute = self.hautes[(n / 5) as usize % 2];
        let sortie = (k * INSTANCES * CARREAUX * 2 * REPONSE) as u32;
        with_recording(tour.rayons.0, |h, state| {
            let (scene, tableau) = crate::rt::structure(h, Some(haute), "essai", 0).unwrap();
            let places = crate::rt::pool().unwrap();
            let constantes = [combien, (tableau - places) as u32, sortie, CARREAUX as u32];
            // SAFETY: une liste ouverte ; tout ce qu'elle nomme vit jusqu'à la fin de l'essai, la structure par `structure`.
            unsafe {
                h.list.SetComputeRootSignature(&rayons.racine);
                h.list.SetPipelineState(&rayons.programme);
                h.list.SetComputeRoot32BitConstants(0, 4, constantes.as_ptr().cast(), 0);
                h.list.SetComputeRootShaderResourceView(1, scene);
                h.list.SetComputeRootUnorderedAccessView(2, places);
                h.list.SetComputeRootUnorderedAccessView(3, sorties.GetGPUVirtualAddress());
                h.list.Dispatch((combien * CARREAUX as u32 * 2).div_ceil(64), 1, 1);
            }
            state.host_compute_lost();
        })
        .expect("la liste des rayons");
        tour.rayons.ecrire(tour.faite, n as u32 + 1);
        tour.rayons.fermer();
    }

    fn envoyer(&self, listes: &[This]) {
        // SAFETY: l'entrée 10 des files du jeu : envoyer des listes.
        let envoyer: extern "system" fn(This, u32, *const This) = unsafe { transmute(entree(self.file, 10)) };
        envoyer(self.file, listes.len() as u32, listes.as_ptr());
    }

    /// Attend l'image `n` et vérifie chacun de ses rayons.
    fn verifier(&mut self, n: u64) {
        let k = n as usize % EN_VOL;
        let limite = Instant::now() + Duration::from_secs(20);
        while self.tours[k].faite.load(Acquire) as u32 != n as u32 + 1 {
            assert!(Instant::now() < limite, "la carte n'a pas fini l'image {n}");
            release_held(false, Releaser::Queue);
            std::thread::sleep(Duration::from_micros(100));
        }
        let mut faux = Vec::new();
        for (i, (hauteurs, sienne, forme, at)) in self.tours[k].attendu.iter().enumerate() {
            for r in 0..CARREAUX * 2 {
                let place = (k * INSTANCES + i) * CARREAUX * 2 + r;
                // SAFETY: le tampon des réponses, que la carte n'écrit plus pour cette image.
                let vu = unsafe { *(self.reponses.1 as *const [u32; 4]).add(place) };
                self.vu.push(vu);
                let h = hauteurs[r / 2] as f32 / 64.0;
                let (distance, positions) = (f32::from_bits(vu[2]), f32::from_bits(vu[3]));
                let juste = vu[0] == i as u32
                    && vu[1] == r as u32
                    && (distance - (32.0 - h - *sienne as f32 / 64.0)).abs() < 1e-4
                    && positions == 3.0 * h;
                if !juste {
                    faux.push(format!(
                        "instance {i} ({at:#x}), rayon {r} : instance {}, triangle {}, distance {distance}, positions \
                         {positions} au lieu de {}, {} ({forme:?}) ; son histoire : {}",
                        vu[0] as i32,
                        vu[1] as i32,
                        32.0 - h - *sienne as f32 / 64.0,
                        3.0 * h,
                        self.histoire.get(at).map_or_else(String::new, |v| v.iter().cloned().collect::<Vec<_>>().join(" ; ")),
                    ));
                }
            }
        }
        if faux.is_empty() {
            return;
        }
        let mut refus = String::new();
        let fin = (self.n + 1, derriere::refus());
        for ((n, avant), (_, apres)) in self.refus.iter().zip(self.refus.iter().skip(1).chain([&fin])) {
            refus += &format!("\n  refus de l'image {n} : {}", derriere::refus_dits(avant, apres));
        }
        panic!("image {n}, {} rayons faux :\n  {}{refus}", faux.len(), faux.iter().take(24).cloned().collect::<Vec<_>>().join("\n  "));
    }

    /// La place de l'image `n` parmi celles en vol, une fois lue par la carte et vérifiée.
    fn commencer(&mut self, n: u64) -> usize {
        let k = n as usize % EN_VOL;
        if n >= EN_VOL as u64 {
            self.verifier(n - EN_VOL as u64);
            for l in [&self.tours[k].constructions, &self.tours[k].rayons, &self.tours[k].abandonnee] {
                l.reprendre(self.allocateur);
            }
            if std::mem::take(&mut self.tours[k].vide_partie) {
                self.tours[k].vide.reprendre(self.allocateur);
            }
        }
        self.tours[k].pris = 0;
        self.n = n;
        self.refus.push_back((n, derriere::refus()));
        if self.refus.len() > 2 * EN_VOL {
            self.refus.pop_front();
        }
        k
    }

    /// Une image entière. `allumer` : l'essai pour chaque appel du jeu.
    fn image(&mut self, n: u64, mut allumer: impl FnMut(&mut Hasard) -> bool, choix: &mut Hasard) {
        let k = self.commencer(n);
        let l = self.tours[k].constructions.0;
        self.reserve.reprendre(n);
        while self.a_rendre.front().is_some_and(|r| r.0 <= n) {
            let (_, at) = self.a_rendre.pop_front().unwrap();
            self.rendre(at, false);
        }
        let mut regler = |choix: &mut Hasard| forcer(Essai::Derriere, allumer(choix));
        // Les listes d'avant traduites, la carte refuse le tampon des ordres réunis, ou tous.
        let refus = if self.panne() { 2 } else { u8::from(self.taille.fixes != 0 && n % 11 == 4) };
        if refus != 0 {
            for t in &self.tours {
                super::thin::for_external(t.constructions.0);
                super::thin::for_external(t.abandonnee.0);
            }
            refuser(refus);
        }
        // Les objets fixes : ceux dont la taille compactée est arrivée se compactent, les plus vieux laissent leur place.
        let mut neufs = Vec::new();
        for i in 0..if self.panne() { 0 } else { self.taille.fixes } {
            let place = self.tailles[i];
            if self.fixes.len() <= i {
                let (objet, c) = self.naitre(FORMES[i % 4], COMPACTABLE, place);
                self.fixes.push(Fixe { objet, vie: Vie::Neuf(n, place) });
                neufs.push(c);
                continue;
            }
            match self.fixes[i].vie {
                Vie::Neuf(depuis, place) if n >= depuis + EN_VOL as u64 => {
                    let limite = Instant::now() + Duration::from_secs(5);
                    let octets = loop {
                        // SAFETY: une place de l'essai, écrite en une fois.
                        let octets = unsafe { (place as *const u64).read_volatile() };
                        if octets != 0 {
                            break octets;
                        }
                        assert!(Instant::now() < limite, "image {n} : la taille compactée de l'objet {i} n'arrive pas");
                        release_held(false, Releaser::Queue);
                        std::thread::sleep(Duration::from_micros(100));
                    };
                    assert!(octets < 1 << 20, "taille compactée {octets}");
                    if self.passage.is_some() {
                        let entiere = HANDEE.lock().unwrap()[&self.fixes[i].objet.at];
                        RELUES.lock().unwrap().push([n, i as u64, octets, entiere]);
                    }
                    let (de, vers) = (self.fixes[i].objet.at, self.reserve.prendre(octets));
                    regler(choix);
                    crate::bvh::copy(0, l as usize, vers, de, 1);
                    self.noter(de, format!("compactée vers {vers:#x}"));
                    self.noter(vers, format!("compactée depuis {de:#x}, {octets} octets"));
                    self.fixes[i].objet.at = vers;
                    self.fixes[i].vie = Vie::Pose(n + 4 + u64::from(self.hasard.sous(20)));
                    if self.hasard.sous(2) == 0 {
                        self.rendre(de, true);
                    } else {
                        self.a_rendre.push_back((n + EN_VOL as u64, de));
                    }
                }
                Vie::Pose(jusqu_a) if n >= jusqu_a => {
                    let vieille = self.fixes[i].objet.at;
                    if self.hasard.sous(2) == 0 {
                        self.rendre(vieille, true);
                    } else {
                        self.a_rendre.push_back((n + EN_VOL as u64, vieille));
                    }
                    let (objet, c) = self.naitre(FORMES[self.hasard.0 as usize >> 9 & 3], COMPACTABLE, place);
                    // SAFETY: comme au-dessus.
                    unsafe { (place as *mut u64).write_volatile(0) };
                    self.fixes[i] = Fixe { objet, vie: Vie::Neuf(n, place) };
                    neufs.push(c);
                }
                _ => {}
            }
        }
        for lot in neufs.chunks(if self.passage.is_some() { PAR_APPEL } else { 16 }) {
            regler(choix);
            match self.passage {
                Some(p) => self.demander_et_recopier(k, l, lot, p),
                None => _ = self.demander(k, l, lot),
            }
        }
        // Les objets qui bougent, par 16.
        if self.animes.is_empty() {
            let mut premieres = Vec::new();
            for i in 0..self.taille.animes {
                let (objet, c) = self.naitre(FORMES[i % 4], PRETE_A_BOUGER | RAPIDE_A_CONSTRUIRE, 0);
                self.animes.push(objet);
                premieres.push(c);
            }
            for lot in premieres.chunks(16) {
                regler(choix);
                self.demander(k, l, lot);
            }
        } else {
            for de in (0..self.taille.animes).step_by(16) {
                let lot: Vec<_> = (de..(de + 16).min(self.taille.animes)).map(|i| self.bouger(i)).collect();
                regler(choix);
                self.demander(k, l, &lot);
                if !self.panne() && self.hasard.sous(8) == 0 {
                    regler(choix);
                    self.ephemeres(k, l, 1 + de % 5);
                }
            }
        }
        // Un objet bouge deux fois dans la même image : seule la dernière compte.
        let i = self.hasard.sous(self.taille.animes as u32) as usize;
        let encore = [self.bouger(i)];
        regler(choix);
        self.demander(k, l, &encore);
        regler(choix);
        self.mettre_en_haut(k, n, l);
        // Une liste que le jeu recommence sans jamais l'envoyer.
        if !self.panne() && n % 7 == 3 {
            regler(choix);
            let l = self.tours[k].abandonnee.0;
            self.ephemeres(k, l, 5);
            let o = self.animes[i].clone();
            let faux = self.hasard.hauteurs();
            let c = Construction {
                at: o.at,
                travail: o.travail[1].max(256),
                forme: o.forme,
                hauteurs: faux,
                drapeaux: o.drapeaux | MISE_A_JOUR,
                demande: 0,
            };
            self.demander(k, l, &[c]);
        }
        self.lancer(k, n);
        self.tours[k].constructions.fermer();
        self.tours[k].abandonnee.fermer();
        if refus != 0 {
            super::thin::for_external(l);
            super::thin::for_external(self.tours[k].abandonnee.0);
            refuser(0);
        }
        self.partir(n, &[l, self.tours[k].rayons.0]);
    }

    /// Les listes de l'image à la carte, une fois sur trois une par une ; puis l'image est présentée.
    fn partir(&self, n: u64, listes: &[This]) {
        if n % 3 == 0 {
            listes.iter().for_each(|l| self.envoyer(&[*l]));
        } else {
            self.envoyer(listes);
        }
        // Comme à la présentation (`queue.rs`).
        release_held(true, Releaser::Present);
        hnh_presentee();
    }

    /// Toutes ses images, vérifiées ; ce que les rayons ont répondu.
    fn jouer(mut self, images: u64, mut allumer: impl FnMut(&mut Hasard) -> bool) -> Vec<[u32; 4]> {
        // (à part : les choix de l'essai ne changent pas ce que le jeu demande)
        let mut choix = Hasard(7);
        for n in 0..images {
            self.image(n, &mut allumer, &mut choix);
        }
        self.finir(images)
    }

    /// Tout rendre, une fois les images lues : rien ne doit rester en route.
    fn finir(mut self, images: u64) -> Vec<[u32; 4]> {
        for n in images - EN_VOL as u64..images {
            self.verifier(n);
        }
        forcer(Essai::Derriere, false);
        if self.tableaux.is_some() {
            forcer(Essai::Memoire, false);
            self.tours.iter().for_each(|t| hnh_pris::rendre(t.instances));
        }
        for at in self.hautes {
            assert!(!crate::bvh::structure_freed(at), "un bloc de la couche");
        }
        let restent: Vec<u64> = HANDEE.lock().unwrap().keys().copied().collect();
        for at in restent {
            self.reserve.rendre(at);
        }
        assert!(!crate::bvh::structure_freed(BLOC[0].load(Relaxed)));
        for t in &self.tours {
            [&t.constructions, &t.rayons, &t.abandonnee, &t.vide].iter().for_each(|l| rendre(l.0));
        }
        if let Some(p) = self.passage {
            [p.passage, p.releve].into_iter().for_each(rendre);
        }
        rendre(self.allocateur);
        rendre(self.file);
        assert_eq!(D_UN_AUTRE_FIL.load(Relaxed), 0, "un fil à nous a pris le verrou de la réserve du jeu");
        // (une liste rendue peut être encore entre les mains d'un traducteur)
        let limite = Instant::now() + Duration::from_secs(5);
        while derriere::combien_en_route() != 0 && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(derriere::combien_en_route(), 0);
        self.vu
    }

    /// Une image du banc : `appels` appels de 16 mises à jour, `entre` de travail du jeu entre deux. Combien de ms le
    /// jeu y a passé, et quand toute la liste était prête, depuis le premier appel ; avec une montre (qui retarde ces
    /// deux-là), les ms de carte de l'image d'[`EN_VOL`] plus tôt.
    fn image_du_banc(&mut self, n: u64, appels: usize, entre: Duration, montre: Option<&Montre>) -> ([f64; 2], Option<f64>) {
        let k = self.commencer(n);
        let l = self.tours[k].constructions.0;
        let carte = montre.map(|m| m.lire(k)[0]);
        if let Some(m) = montre {
            m.marquer(l, k, 0);
        }
        let mut au_jeu = Duration::ZERO;
        let debut = Instant::now();
        for a in 0..appels {
            let lot: Vec<_> = (a * 16..a * 16 + 16).map(|i| self.bouger(i)).collect();
            au_jeu += self.demander(k, l, &lot);
            let depuis = Instant::now();
            while depuis.elapsed() < entre {
                std::hint::spin_loop();
            }
        }
        self.tours[k].constructions.fermer();
        super::thin::for_external(l);
        let prete = debut.elapsed();
        // Le reste de l'image, sans l'essai : les rayons vérifient aussi ce que le banc a construit.
        forcer(Essai::Derriere, false);
        parties::vers(None);
        let haut = self.tours[k].abandonnee.0;
        if let Some(m) = montre {
            m.marquer(haut, k, 1);
        }
        self.mettre_en_haut(k, n, haut);
        self.lancer(k, n);
        self.tours[k].abandonnee.fermer();
        self.partir(n, &[l, haut, self.tours[k].rayons.0]);
        ([au_jeu, prete].map(|d| d.as_secs_f64() * 1e3), carte)
    }
}

/// Les mêmes rayons touchent les mêmes triangles, à la même distance et aux mêmes positions, sans l'essai, avec, et
/// quand il change à chaque appel ; et la couche ne refuse rien.
#[test]
#[ignore = "une vraie carte, seul dans son programme, avec LARP_DEFER_LISTS=1"]
fn les_rayons_touchent_les_memes_triangles() {
    les_memes(Taille { animes: 72, fixes: 40, travail: 512 << 10, ..Default::default() });
}

/// Les mêmes rayons, et le jeu demande et recopie ses tailles comme le vrai (`CopyBufferRegion`) : celle qu'il relit est
/// celle de la carte, quel que soit le chemin. Dans l'essai du dessus il relit la place elle-même : aucune recopie, donc
/// jamais la case de `crate::rt::hnh_derriere::tailles`, ni deux appels réunis par-dessus ses barrières.
#[test]
#[ignore = "une vraie carte, seul dans son programme, avec LARP_DEFER_LISTS=1"]
fn la_taille_recopiee_est_celle_de_la_carte() {
    les_memes(Taille { animes: 72, fixes: 80, travail: 512 << 10, recopie: true, ..Default::default() });
}

fn les_memes(taille: Taille) {
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let images = std::env::var("HNH_IMAGES").ok().and_then(|v| v.parse().ok()).unwrap_or(400);
    (0..3).for_each(|_| un_fil_de_plus(0xFFFF_0000));
    let mut premier: Option<Vec<[u32; 4]>> = None;
    let mut premieres: Option<Vec<[u64; 4]>> = None;
    for (nom, chance) in [("coupé", 0), ("allumé", 4), ("mêlé", 2)] {
        let (avant, entieres, depuis) = (derriere::refus(), derriere::entieres(), Instant::now());
        derriere::vider_les_comptes();
        let vu = Jeu::neuf(taille).jouer(images, |h| h.sous(4) < chance);
        let refus = derriere::refus_dits(&avant, &derriere::refus());
        println!(
            "{nom} : {images} images, {} rayons justes en {:.1} s ; refus : {refus} ; copies laissées entières : {}",
            vu.len(),
            depuis.elapsed().as_secs_f64(),
            derriere::entieres() - entieres,
        );
        println!("  {}", derriere::dire(images as f64).unwrap_or_else(|| "aucun lot".into()));
        let [reunis, seuls] = refuses();
        println!("  tampons à décoder refusés exprès : {reunis} d'ordres réunis, {seuls} autres");
        println!("  mémoires de travail à nous refusées exprès (HNH_REFUS_TRAVAIL) : {}", travaux_refuses());
        let relues = std::mem::take(&mut *RELUES.lock().unwrap());
        if taille.recopie {
            // (la réserve arrondit à 256 octets)
            let gagnent = relues.iter().filter(|r| r[2].next_multiple_of(256) < r[3]).count();
            let recopies = derriere::recopies();
            println!("  tailles relues par le jeu : {}, dont {gagnent} plus petites que la structure entière ; recopies promises : {recopies}", relues.len());
            if gagnent == 0 {
                println!("  (aucune ne se compacte : la taille de la carte ne se distingue pas de celle que l'appel promet)");
            }
            assert!(recopies > 0 || !tailles::allume(), "aucune recopie n'a trouvé sa taille pendant l'appel");
            let premieres = premieres.get_or_insert_with(|| relues.clone());
            let autres: Vec<_> = premieres.iter().zip(&relues).filter(|(a, b)| a != b).take(8).collect();
            assert!(premieres.len() == relues.len() && autres.is_empty(), "{nom} : le jeu n'a pas relu les mêmes tailles : {autres:?}");
        }
        assert!(seuls > 0 && (chance == 0 || reunis > 0), "les pannes de mémoire n'ont pas eu lieu");
        assert_eq!(refus, "aucun", "la couche a refusé une construction");
        match &premier {
            None => premier = Some(vu),
            Some(p) => {
                assert_eq!(p.len(), vu.len());
                let differents = p.iter().zip(&vu).filter(|(a, b)| a != b).count();
                assert_eq!(differents, 0, "{nom} : des rayons n'ont pas la même réponse que sans l'essai");
            }
        }
    }
}

/// Les instances dans des tampons que la carte possède, comme celles du vrai jeu (`crate::shadow::hnh_instances`) : les
/// mêmes rayons touchent les mêmes triangles quand ces tampons montent en entier, quand la part écrite monte seule, et quand
/// le réglage change à chaque geste.
#[test]
#[ignore = "une vraie carte, seul dans son programme, avec LARP_DEFER_LISTS=1"]
fn les_tableaux_d_instances_justes() {
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let images = std::env::var("HNH_IMAGES").ok().and_then(|v| v.parse().ok()).unwrap_or(400);
    let mut premier: Option<Vec<[u32; 4]>> = None;
    for (nom, chance) in [("entiers", 0), ("justes", 4), ("mêlés", 2)] {
        let (avant, depuis) = (derriere::refus(), Instant::now());
        hnh_instances::vider_les_comptes();
        let taille = Taille { animes: 72, fixes: 40, travail: 512 << 10, ..Default::default() };
        let vu = Jeu::avec_tableaux(taille, chance).jouer(images, |h| h.sous(2) == 0);
        let [c, doutes] = hnh_instances::vider_les_comptes();
        println!(
            "tableaux {nom} : {images} images, {} rayons justes en {:.1} s ; {} refermés, {} Ko de place, {} Ko écrits, {} Ko \
             montés ; doutes (envoi, construction, rouvert, rendu, reconnu) : {doutes:?}",
            vu.len(), depuis.elapsed().as_secs_f64(), c[0], c[1] >> 10, c[2] >> 10, c[3] >> 10,
        );
        assert_eq!(derriere::refus_dits(&avant, &derriere::refus()), "aucun", "la couche a refusé une construction");
        match chance {
            0 => assert!(c.iter().chain(&doutes).all(|&n| n == 0), "coupé, rien ne passe par là"),
            4 if images >= 300 => {
                assert!(doutes.iter().all(|&n| n > 0), "chaque doute a eu lieu");
                // Plus de la moitié des gestes de cet essai font douter, et montent tout.
                assert!(c[3] * 4 < c[1] * 3, "la part écrite seule");
            }
            _ => {}
        }
        match &premier {
            None => premier = Some(vu),
            Some(p) => {
                assert_eq!(p.len(), vu.len());
                let differents = p.iter().zip(&vu).filter(|(a, b)| a != b).count();
                assert_eq!(differents, 0, "{nom} : des rayons n'ont pas la même réponse qu'avec les tampons entiers");
            }
        }
    }
}

/// Ce que coûtent au jeu ses appels de 16 mises à jour, quand la liste entière est prête, et ce que la carte met à les
/// faire : sans l'essai puis avec, en alternance. Le jeu sur un cœur rapide et nos fils sur les cœurs économes, comme
/// dans une partie.
#[test]
#[ignore = "banc : une vraie carte, PC au repos, seul dans son programme, avec LARP_DEFER_LISTS=1"]
fn banc_des_appels() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const APPELS: usize = 20;
    const PAIRES: usize = 120;
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    crate::host::on_background_thread(|economes| {
        // SAFETY: le fil courant.
        unsafe { SetThreadAffinityMask(GetCurrentThread(), if economes { 0xFFFF_0000 } else { 0xFFFF_FFFF }) };
    });
    forcer(Essai::Listes, true);
    // SAFETY: comme au-dessus.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << 4) };
    let mut jeu = Jeu::neuf(Taille { animes: APPELS * 16, ..Default::default() });
    // Tout construire une première fois, et laisser les caches se remplir.
    let mut n = 0;
    while n < 12 {
        jeu.image(n, |h| h.sous(2) == 0, &mut Hasard(7));
        n += 1;
    }
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() * 9 / 10])
    };
    println!("{APPELS} appels de 16 mises à jour par image, {PAIRES} paires d'images ; en ms, médiane (9 sur 10 sous)");
    let montre = Montre::neuve(crate::host::host().unwrap(), 2);
    let mut fils = 0;
    // µs du jeu entre deux appels, un seul ordre pour les lots qui se suivent, fils d'aide (il n'en part jamais).
    let essais = [(0u64, false, 0), (0, true, 0), (0, true, 1), (0, true, 2), (0, true, 3), (100, true, 3), (400, true, 3), (0, true, 4)];
    for (entre, reunis, aides) in essais {
        while fils < aides {
            un_fil_de_plus(0xFFFF_0000);
            fils += 1;
        }
        forcer_reunion(reunis);
        // Sans, avec, avec, sans.
        let avec = |i: usize| matches!(i % 4, 1 | 2);
        // [au jeu, liste prête, carte][sans, avec]
        let mut temps: [[Vec<f64>; 2]; 3] = Default::default();
        for i in 0..2 * PAIRES + EN_VOL {
            forcer(Essai::Derriere, avec(i));
            let (_, carte) = jeu.image_du_banc(n, APPELS, Duration::from_micros(entre), Some(&montre));
            if let Some(avant) = i.checked_sub(EN_VOL) {
                temps[2][usize::from(avec(avant))].extend(carte);
            }
            n += 1;
        }
        derriere::vider_les_comptes();
        for i in 0..2 * PAIRES {
            forcer(Essai::Derriere, avec(i));
            parties::vers(Some(usize::from(avec(i))));
            let (duree, _) = jeu.image_du_banc(n, APPELS, Duration::from_micros(entre), None);
            for (t, d) in temps.iter_mut().zip(duree) {
                t[usize::from(avec(i))].push(d);
            }
            n += 1;
        }
        let comment = if reunis { "réunis" } else { "un ordre par appel" };
        println!("{entre} µs du jeu entre deux appels, {comment}, {aides} fils d'aide");
        for (quoi, [sans, avec]) in ["au jeu", "liste prête", "carte"].into_iter().zip(&mut temps) {
            let gagnees = sans.iter().zip(avec.iter()).filter(|(s, a)| a < s).count();
            let (s, a) = (milieu(sans), milieu(avec));
            println!(
                "  {quoi:>12} : {:.3} ({:.3}) -> {:.3} ({:.3}), {:+.1} %, gagne {gagnees} paires sur {PAIRES}",
                s.0, s.1, a.0, a.1, 100.0 * (a.0 / s.0 - 1.0)
            );
        }
        println!("  {}", derriere::dire(2.0 * PAIRES as f64).unwrap_or_default());
        for (l, quoi) in ["sans, un appel", "avec, un lot"].into_iter().enumerate() {
            println!("  {quoi:>14} : {}", parties::dire(l, (PAIRES * APPELS) as f64));
        }
    }
    jeu.finir(n);
}

/// Un objet du banc de la carte : une grille de carreaux, avec ses sommets et ses triangles à lui.
struct Grille {
    at: u64,
    travail: [u64; 2],
    forme: Forme,
    triangles: u32,
    sommets: u32,
    ib: u64,
    vb: u64,
}

impl Grille {
    /// `cote` x `cote` carreaux ; les objets pairs comme `Forme::Deplacee`, les autres comme `Forme::Demi`.
    fn neuve(m: &mut Memoire, i: usize, cote: u32) -> Self {
        let bord = cote + 1;
        let tous: Vec<u32> = (0..cote * cote)
            .flat_map(|c| [0, 1, bord, bord, 1, bord + 1].map(|s| c / cote * bord + c % cote + s))
            .collect();
        let sommets = (0..bord * bord).map(|s| [s % bord, s / bord, s * 7 % 16].map(|v| v as f32 / 8.0));
        let forme = if i.is_multiple_of(2) { Forme::Deplacee } else { Forme::Demi };
        let (ib, vb) = if forme == Forme::Deplacee {
            let (ib, vb) = (m.prendre(tous.len() * 2), m.prendre(sommets.len() * 12));
            poser(ib, &tous.iter().map(|&i| i as u16).collect::<Vec<_>>());
            poser(vb, &sommets.collect::<Vec<_>>());
            (ib, vb)
        } else {
            let (ib, vb) = (m.prendre(tous.len() * 4), m.prendre(sommets.len() * 8));
            poser(ib, &tous);
            poser(vb, &sommets.map(|[x, y, z]| [demi(x), demi(y), demi(z), 0]).collect::<Vec<_>>());
            (ib, vb)
        };
        Self { at: 0, travail: [0; 2], forme, triangles: 2 * cote * cote, sommets: bord * bord, ib, vb }
    }

    fn octets(cote: u32) -> usize {
        let bord = cote as usize + 1;
        6 * 4 * (cote * cote) as usize + 12 * bord * bord + 512
    }

    fn decrire(&self, matrice: u64) -> [u64; 7] {
        let deux = |a: u32, b: u32| u64::from(a) | u64::from(b) << 32;
        let (matrice, indices, format, pas) = if self.forme == Forme::Deplacee { (matrice, 57, 6, 12) } else { (0, 42, 10, 8) };
        [deux(0, 1), matrice, deux(indices, format), deux(self.triangles * 3, self.sommets), self.ib, self.vb, pas]
    }
}

/// Des heures de la carte, par image en vol.
struct Montre {
    tas: windows::Win32::Graphics::Direct3D12::ID3D12QueryHeap,
    retour: ID3D12Resource,
    at: *const u64,
    par_image: usize,
    hz: f64,
}

impl Montre {
    fn neuve(host: &crate::host::Host, par_image: usize) -> Self {
        use windows::Win32::Graphics::Direct3D12::*;
        let combien = par_image * EN_VOL;
        let (mut tas, mut retour, mut at) = (None, None, std::ptr::null_mut());
        let description = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: combien as u64 * 8,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        // SAFETY: deux objets simples ; un tampon de relecture peut rester ouvert.
        unsafe {
            let demande = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: combien as u32, NodeMask: 0 };
            host.device.CreateQueryHeap(&demande, &mut tas).unwrap();
            host.device
                .CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() },
                    D3D12_HEAP_FLAG_NONE,
                    &description,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    None,
                    &mut retour,
                )
                .unwrap();
            let retour: &ID3D12Resource = retour.as_ref().unwrap();
            retour.Map(0, None, Some(&mut at)).unwrap();
        }
        let hz = host.queue_clock(crate::queues::GRAPHICS).unwrap().1 as f64;
        Self { tas: tas.unwrap(), retour: retour.unwrap(), at: at.cast(), par_image, hz }
    }

    /// L'heure `i` de l'image en vol `k`, quand la carte arrive ici dans la liste `l` ; à la dernière, les range toutes.
    fn marquer(&self, l: This, k: usize, i: usize) {
        use windows::Win32::Graphics::Direct3D12::D3D12_QUERY_TYPE_TIMESTAMP as HEURE;
        let premiere = k * self.par_image;
        with_recording(l, |h, _| {
            h.flush_pending_barriers();
            // SAFETY: une liste ouverte, un tas et un tampon qui vivent jusqu'à la fin de l'essai.
            unsafe {
                h.list.EndQuery(&self.tas, HEURE, (premiere + i) as u32);
                if i + 1 == self.par_image {
                    h.list.ResolveQueryData(&self.tas, HEURE, premiere as u32, self.par_image as u32, &self.retour, premiere as u64 * 8);
                }
            }
        })
        .expect("la liste du banc");
    }

    /// Les durées, en ms, entre les heures 0 et 1, 2 et 3... de l'image `k`, que la carte a finie.
    fn lire(&self, k: usize) -> Vec<f64> {
        // SAFETY: les heures de cette image, écrites.
        let heures = unsafe { std::slice::from_raw_parts(self.at.add(k * self.par_image), self.par_image) };
        heures.chunks_exact(2).map(|h| (h[1] - h[0]) as f64 * 1e3 / self.hz).collect()
    }
}

impl Jeu {
    /// Demande les grilles en un seul appel, chacune avec sa mémoire de travail.
    fn demander_grilles(&self, l: This, grilles: &[Grille], drapeaux: u32) {
        let matrice = [1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.5];
        let geometries: Vec<_> = grilles.iter().map(|g| g.decrire(matrice.as_ptr() as u64)).collect();
        let mut travail = self.travail;
        let mut descriptions: Vec<[u64; 10]> = Vec::with_capacity(grilles.len());
        for (g, geometrie) in grilles.iter().zip(&geometries) {
            descriptions.push([g.at, 1 | u64::from(drapeaux) << 32, 1, geometrie.as_ptr() as u64, 0, travail, 0, 0, 0, 0]);
            travail += g.travail[usize::from(drapeaux & MISE_A_JOUR != 0)].max(256).next_multiple_of(256);
        }
        assert!(travail <= self.travail + self.travail_octets, "{} octets de travail", travail - self.travail);
        crate::bvh::build(0, l as usize, descriptions.len() as u32, descriptions.as_ptr().cast());
        std::hint::black_box((&matrice, &geometries));
    }
}

/// Ce que la carte met à remettre à jour les structures d'une image : en vingt ordres de 16, comme le jeu les demande
/// (chacun ses barrières, tous la même mémoire de travail), en ordres plus gros, ou en un seul.
#[test]
#[ignore = "banc : une vraie carte, PC au repos, seul dans son programme, avec LARP_DEFER_LISTS=1"]
fn banc_de_la_carte() {
    const OBJETS: usize = 320;
    const PAR_ORDRE: [usize; 3] = [16, 64, OBJETS];
    const IMAGES: usize = 80;
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    forcer(Essai::Derriere, false);
    let drapeaux = PRETE_A_BOUGER | RAPIDE_A_CONSTRUIRE;
    let mut jeu = Jeu::neuf(Taille { reserve: 640 << 20, travail: 256 << 20, ..Default::default() });
    let montre = Montre::neuve(crate::host::host().unwrap(), 4 * PAR_ORDRE.len());
    let avant = derriere::refus();
    let mut n = 0;
    // Le fil des demandes sur un cœur économe, comme celui qui traduit une liste en jeu.
    // SAFETY: le fil courant.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
        SetThreadAffinityMask(GetCurrentThread(), 0xFFFF_0000)
    };
    println!("{OBJETS} mises à jour par image ; ms de carte, médiane (une sur dix au-dessus) ; et ms d'un cœur économe pour les demander");
    for (nom, cotes) in [("72", [6, 6]), ("288", [12, 12]), ("1 152", [24, 24]), ("3 200", [40, 40]), ("72 à 3 200", [6, 40])] {
        let mut hasard = Hasard(7);
        let cotes: Vec<u32> = (0..OBJETS).map(|_| cotes[0] + hasard.sous(cotes[1] - cotes[0] + 1)).collect();
        let mut memoire = Memoire::neuve(cotes.iter().map(|&c| Grille::octets(c)).sum::<usize>() + (1 << 16), false);
        let mut grilles: Vec<Grille> = cotes.iter().enumerate().map(|(i, &c)| Grille::neuve(&mut memoire, i, c)).collect();
        for g in &mut grilles {
            let geometrie = g.decrire(0x1000);
            let [octets, construire, mettre_a_jour] = Jeu::prevoir(&[1, drapeaux, 1, 0], geometrie.as_ptr() as u64);
            (g.at, g.travail) = (jeu.reserve.prendre(octets), [construire, mettre_a_jour]);
        }
        // Une image pour les construire, puis celles qu'on mesure : chaque façon deux fois, dans un sens puis dans l'autre.
        let ordre = |i: usize| (0..2 * PAR_ORDRE.len()).map(move |r| {
            let r = if i.is_multiple_of(2) { r } else { 2 * PAR_ORDRE.len() - 1 - r };
            r.min(2 * PAR_ORDRE.len() - 1 - r)
        });
        let mut temps: [Vec<f64>; PAR_ORDRE.len()] = Default::default();
        let mut coeur: [Vec<f64>; PAR_ORDRE.len()] = Default::default();
        for i in 0..IMAGES + 1 {
            let k = jeu.commencer(n);
            if i > EN_VOL {
                ordre(i - EN_VOL).zip(montre.lire(k)).for_each(|(q, ms)| temps[q].push(ms));
            }
            let l = jeu.tours[k].constructions.0;
            if i == 0 {
                grilles.chunks(16).for_each(|lot| jeu.demander_grilles(l, lot, drapeaux));
            } else {
                for (r, q) in ordre(i).enumerate() {
                    montre.marquer(l, k, 2 * r);
                    parties::vers(Some(q));
                    let debut = Instant::now();
                    grilles.chunks(PAR_ORDRE[q]).for_each(|lot| jeu.demander_grilles(l, lot, drapeaux | MISE_A_JOUR));
                    super::thin::for_external(l);
                    coeur[q].push(debut.elapsed().as_secs_f64() * 1e3);
                    parties::vers(None);
                    montre.marquer(l, k, 2 * r + 1);
                }
            }
            jeu.tours[k].constructions.ecrire(jeu.tours[k].faite, n as u32 + 1);
            jeu.tours[k].constructions.fermer();
            for liste in [&jeu.tours[k].rayons, &jeu.tours[k].abandonnee] {
                liste.fermer();
            }
            jeu.partir(n, &[l]);
            n += 1;
        }
        for m in n - EN_VOL as u64..n {
            jeu.verifier(m);
        }
        grilles.iter().for_each(|g| jeu.reserve.rendre(g.at));
        let triangles: u32 = grilles.iter().map(|g| g.triangles).sum();
        let dits: Vec<String> = PAR_ORDRE
            .iter()
            .zip(temps.iter_mut().zip(&mut coeur))
            .map(|(q, (t, c))| {
                t.sort_by(f64::total_cmp);
                c.sort_by(f64::total_cmp);
                format!("{q} par ordre {:.3} ({:.3}), cœur {:.3}", t[t.len() / 2], t[t.len() * 9 / 10], c[c.len() / 2])
            })
            .collect();
        println!("  {nom:>10} triangles par objet, {triangles:>8} en tout : {}", dits.join(" ; "));
        for (r, q) in PAR_ORDRE.iter().enumerate() {
            // Par objet, pour comparer les trois façons.
            println!("    par objet, {q:>3} par ordre : {}", parties::dire(r, (2 * IMAGES * OBJETS) as f64));
        }
    }
    println!("refus : {}", derriere::refus_dits(&avant, &derriere::refus()));
    jeu.finir(n);
}
