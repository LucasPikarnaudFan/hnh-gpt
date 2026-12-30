//! HNH : les ombres de lampes par rayons (un rayon pour quatre points, un pour huit) font échanger leurs résultats aux
//! points d'un carreau par la mémoire du groupe, sans jamais les faire attendre. La console le peut : ses 32 points
//! avancent toujours ensemble. Direct3D ne le promet pas. Ici, les mêmes données passent par le programme d'origine et par
//! le même avec des attentes : ce qui diffère est une course.
//!
//! Rien du jeu n'est dans les sources : les programmes compilés viennent du dossier `HNH_LAMPES`
//! (`sans\<empreinte>.dxil`, `avec\<empreinte>.dxil`), et les données sont tirées au hasard. `faux\<empreinte>.dxil`, s'il
//! est là, est le même programme sans aucun échange, chaque point ne voyant que ses valeurs : il dit combien de carreaux
//! dépendent de l'échange, donc si ce banc saurait voir une course.
//!
//! Ils demandent des vagues de 32 et des rayons : la vraie carte seulement, seul, PC au repos.

use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_1;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

/// L'image d'essai, en points, et en carreaux de 8.
const COTE: u32 = 512;
const CARREAUX: u32 = COTE / 8;
/// Les cases du tas de vues que les programmes peuvent nommer.
const TAS: u32 = 1_000_000;
/// Où commence la seconde table, en octets.
const TABLE1: u32 = 32_768;
/// Un tampon lu.
const BRUT: u64 = 128 << 10;
/// Un tampon écrit.
const ECRIT: u64 = 64 << 10;
/// La marque d'une structure de rayons dans la liste des décalages.
const STRUCTURE: u32 = 0x80;

const PROGRAMMES: [Programme; 3] = [
    Programme { nom: "un rayon pour deux points", empreinte: "002e93a6cc2aa355", liste: 448, large: 1, haut: 1 },
    Programme { nom: "un rayon pour quatre points", empreinte: "0e64f14fae060d04", liste: 416, large: 2, haut: 1 },
    Programme { nom: "un rayon pour huit points", empreinte: "96ccb14ef981fd85", liste: 448, large: 2, haut: 2 },
];
/// Les passages de la version sans attentes, dont une course changerait le résultat d'une fois à l'autre.
const FOIS: usize = 6;
/// Au bout de tant de secondes, plus de monde neuf.
const ASSEZ: u64 = 40;

struct Programme {
    nom: &'static str,
    empreinte: &'static str,
    /// La case de la table 1 où il lit sa liste de carreaux.
    liste: u32,
    /// Les carreaux de 8 qu'un groupe couvre.
    large: u32,
    haut: u32,
}

/// Les tampons lus : la case de table, en octets.
const LUS: [u32; 18] = [
    224,
    320,
    448,
    640,
    768,
    864,
    992,
    1344,
    1440,
    5568,
    5696,
    5824,
    TABLE1 + 64,
    TABLE1 + 128,
    TABLE1 + 160,
    TABLE1 + 192,
    6400, // les deux derniers ne servent qu'aux triangles à trous
    6432,
];
const TYPES: [u32; 2] = [416, 1312];
const TEXTURES: [u32; 15] = [
    1472,
    1728,
    2336,
    3008,
    3488,
    3520,
    3968,
    4000,
    4672,
    5056,
    TABLE1 + 224,
    TABLE1 + 256,
    TABLE1 + 288,
    TABLE1 + 320,
    TABLE1 + 352,
];
const TABLEAU: u32 = 4384;
const ECRITS: [u32; 3] = [TABLE1 + 384, TABLE1 + 416, TABLE1 + 448];
/// Par carreau : la lampe, le rayon du flou, les deux cellules, l'état ; puis les deux images d'ombre.
const IMAGES: [u32; 7] =
    [TABLE1 + 480, TABLE1 + 512, TABLE1 + 544, TABLE1 + 640, TABLE1 + 672, TABLE1 + 576, TABLE1 + 608];

struct Hasard(u64);

impl Hasard {
    fn tirer(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32
    }
    fn sous(&mut self, n: u32) -> u32 {
        self.tirer() % n
    }
    /// Entre `a` et `b`.
    fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.sous(1 << 20) as f32 / (1 << 20) as f32)
    }
}

/// Des données tirées au hasard : des taches aux bords nets (des silhouettes), ou chaque point à sa guise.
struct Monde {
    graine: u64,
    taches: bool,
    toujours: bool,
    /// Par point, de quel côté de la silhouette.
    dedans: Vec<bool>,
}

impl Monde {
    fn neuf(graine: u64, taches: bool, toujours: bool) -> Self {
        let mut h = Hasard(0x9e37_79b9_7f4a_7c15 ^ (graine << 17 | graine));
        for _ in 0..32 {
            h.tirer();
        }
        let [a, b, c, d, e, f]: [f32; 6] =
            std::array::from_fn(|n| if n % 2 == 0 { h.entre(0.05, 0.35) } else { h.entre(0.0, 6.0) });
        let dedans = (0..COTE * COTE)
            .map(|n| {
                let (x, y) = ((n % COTE) as f32, (n / COTE) as f32);
                (x * a + b).sin() + (y * c + d).sin() + ((x + y) * e * 0.5 + f).sin() > 0.0
            })
            .collect();
        Self { graine, taches, toujours, dedans }
    }

    /// Les carreaux qu'une silhouette traverse.
    fn traverses(&self) -> usize {
        (0..CARREAUX * CARREAUX)
            .filter(|n| {
                let (x, y) = (n % CARREAUX * 8, n / CARREAUX * 8);
                let ici = |t: u32| self.dedans[((y + t / 8) * COTE + x + t % 8) as usize];
                (1..64).any(|t| ici(t) != ici(0))
            })
            .count()
    }

    fn hasard(&self, quoi: u32) -> Hasard {
        let mut h = Hasard(0x2545_f491_4f6c_dd1d ^ (self.graine << 40) ^ (u64::from(quoi) << 9 | 0x5a5a_0001));
        for _ in 0..32 {
            h.tirer();
        }
        h
    }

    /// Le contenu d'un tampon lu. `cases` : où sont les vues dont ce tampon donne le numéro.
    fn brut(&self, quoi: u32, cases: &Cases) -> Vec<u32> {
        let mut h = self.hasard(quoi);
        let mots = BRUT as usize / 4;
        let mut t: Vec<u32> = (0..mots).map(|_| h.entre(-1.5, 1.5).to_bits()).collect();
        let rangee = |n: usize, mot: usize| n * 4 + mot;
        match quoi {
            // Les lampes, 512 octets chacune.
            864 => {
                for l in 0..256 {
                    let ici = l * 128;
                    for n in 0..3 {
                        t[ici + n] = h.entre(-2.0, 2.0).to_bits();
                    }
                    t[ici + 13] = h.sous(600).min(511) << 16 | h.sous(1 << 16);
                    t[ici + 21] = h.sous(64);
                    t[ici + 24] = if h.sous(2) == 0 { 0 } else { cases.scene };
                    t[ici + 27] = h.sous(4) << 21;
                }
            }
            // Ce que chaque morceau de scène dit de ses trous.
            640 => {
                for r in 0..1024 {
                    let ici = r * 29;
                    t[ici] = if h.sous(8) == 0 { 0x4_0000 } else { 0 };
                    t[ici + 1] = h.sous(128);
                    t[ici + 3] = cases.de(6400);
                    t[ici + 4] = cases.de(6432);
                    t[ici + 13] = cases.de(TABLE1 + 224);
                    t[ici + 14] = cases.de(448);
                    t[ici + 21] = 0.5f32.to_bits();
                }
            }
            768 => t[77] = 0.02f32.to_bits(),
            5696 => {
                t[rangee(5, 0)] = CARREAUX;
                t[rangee(5, 1)] = CARREAUX * CARREAUX;
                t[rangee(8, 2)] = 0;
                t[rangee(12, 1)] = 37.0f32.to_bits();
            }
            5824 => t[rangee(13, 1)] = u32::from(self.toujours),
            6400 | 6432 => t.iter_mut().for_each(|m| *m = h.tirer()),
            _ if quoi == TABLE1 + 64 => t.fill(0),
            _ if quoi == TABLE1 + 192 => {
                for (ou, v) in [(17, COTE as f32), (18, COTE as f32), (19, 1.0 / COTE as f32), (20, 1.0 / COTE as f32)] {
                    t[ou] = v.to_bits();
                }
            }
            _ => {}
        }
        t
    }

    fn texture(&self, quoi: u32) -> Vec<[f32; 4]> {
        let mut h = self.hasard(quoi);
        let des_deux: [[f32; 4]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| h.entre(0.0, 1.0)));
        let sortes: [u32; 4] = std::array::from_fn(|_| h.sous(30));
        let drapeaux = [0u32, 1, 2, 8, 32, 64, 128, 130];
        let les_deux_drapeaux = [h.sous(8), h.sous(8)];
        self.dedans
            .iter()
            .map(|&dedans| {
                let dedans = usize::from(dedans);
                let mut v: [f32; 4] = if self.taches {
                    des_deux[dedans].map(|v| (v + h.entre(-0.01, 0.01)).clamp(0.0, 1.0))
                } else {
                    std::array::from_fn(|_| h.entre(0.0, 1.0))
                };
                let laquelle = if self.taches { dedans } else { h.sous(4) as usize };
                match quoi {
                    2336 => v[3] = sortes[laquelle] as f32 / 255.0,
                    1728 => {
                        let d = if self.taches { les_deux_drapeaux[dedans] } else { h.sous(8) };
                        v[1] = f32::from_bits(drapeaux[d as usize]);
                    }
                    _ => {}
                }
                v
            })
            .collect()
    }
}

/// Le numéro de chaque vue dans le tas.
struct Cases {
    scene: u32,
    numeros: Vec<(u32, u32)>,
}

impl Cases {
    fn neuves() -> Self {
        let toutes = LUS.iter().chain(&TYPES).chain(&TEXTURES).chain([&TABLEAU]).chain(&ECRITS).chain(&IMAGES);
        Self { scene: 2, numeros: toutes.zip(16..).map(|(&quoi, n)| (quoi, n)).collect() }
    }
    fn de(&self, quoi: u32) -> u32 {
        self.numeros.iter().find(|(q, _)| *q == quoi).unwrap().1
    }
}

fn tampon(device: &ID3D12Device5, sorte: D3D12_HEAP_TYPE, octets: u64, etat: D3D12_RESOURCE_STATES) -> ID3D12Resource {
    let drapeaux =
        if sorte == D3D12_HEAP_TYPE_DEFAULT { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE };
    let desc = D3D12_RESOURCE_DESC { Flags: drapeaux, ..crate::poolheap::buffer_desc(octets) };
    let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

fn montee(device: &ID3D12Device5, octets: &[u8]) -> ID3D12Resource {
    let t = tampon(device, D3D12_HEAP_TYPE_UPLOAD, octets.len() as u64, D3D12_RESOURCE_STATE_GENERIC_READ);
    // SAFETY: la mémoire montée fait la taille copiée.
    unsafe {
        let mut m = std::ptr::null_mut();
        t.Map(0, None, Some(&mut m)).unwrap();
        std::ptr::copy_nonoverlapping(octets.as_ptr(), m.cast(), octets.len());
        t.Unmap(0, None);
    }
    t
}

fn octets_de<T: Copy>(v: &[T]) -> &[u8] {
    // SAFETY: des nombres simples, sans trou.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

fn image(device: &ID3D12Device5, format: DXGI_FORMAT, ecrite: bool) -> ID3D12Resource {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(COTE),
        Height: COTE,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: if ecrite { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE },
        ..Default::default()
    };
    let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe {
        device
            .CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut fait)
            .unwrap();
    }
    fait.unwrap()
}

/// Un pointeur emprunté, que la description ne rend jamais.
fn prete(r: &ID3D12Resource) -> ManuallyDrop<Option<ID3D12Resource>> {
    // SAFETY: la description ne vit pas plus longtemps que la ressource.
    unsafe { std::mem::transmute_copy(r) }
}

fn passage(r: &ID3D12Resource, de: D3D12_RESOURCE_STATES, vers: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: prete(r),
                Subresource: 0,
                StateBefore: de,
                StateAfter: vers,
            }),
        },
        ..Default::default()
    }
}

fn attendre_ecrits() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: ManuallyDrop::new(None) }),
        },
        ..Default::default()
    }
}

fn racine(device: &ID3D12Device5) -> ID3D12RootSignature {
    let vue = |registre| D3D12_ROOT_PARAMETER1 {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV,
        Anonymous: D3D12_ROOT_PARAMETER1_0 {
            Descriptor: D3D12_ROOT_DESCRIPTOR1 { ShaderRegister: registre, RegisterSpace: 1, Flags: D3D12_ROOT_DESCRIPTOR_FLAG_NONE },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let parametres = [
        D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 8 },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        vue(252),
        vue(253),
        vue(255),
        vue(248),
    ];
    let filtre = |registre| D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxLOD: f32::MAX,
        ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
        ShaderRegister: registre,
        ..Default::default()
    };
    let filtres = [filtre(0), filtre(1)];
    let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
        Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
        Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
            Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                NumParameters: parametres.len() as u32,
                pParameters: parametres.as_ptr(),
                NumStaticSamplers: filtres.len() as u32,
                pStaticSamplers: filtres.as_ptr(),
                Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
            },
        },
    };
    // SAFETY: la description montre des tableaux vivants.
    unsafe {
        let mut blob = None;
        D3D12SerializeVersionedRootSignature(&desc, &mut blob, None).unwrap();
        let blob = blob.unwrap();
        device.CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize())).unwrap()
    }
}

const LUES: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const ECRITES: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

struct Banc {
    device: ID3D12Device5,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList4,
    racine: ID3D12RootSignature,
    vues: ID3D12DescriptorHeap,
    pas: usize,
    /// Ce que seule la liste ouverte lit : rendu quand la carte l'a finie.
    tenus: Vec<ID3D12Resource>,
}

/// Un monde posé sur la carte.
struct Place {
    table: ID3D12Resource,
    decalages: ID3D12Resource,
    scene: ID3D12Resource,
    ecrits: ID3D12Resource,
    images: Vec<ID3D12Resource>,
    /// Les tampons écrits puis les images écrites, tels qu'avant le passage.
    depart: ID3D12Resource,
    descente: ID3D12Resource,
    /// Ce que les programmes lisent par le tas de vues ou par la scène : vivant autant que la place.
    _gardes: Vec<ID3D12Resource>,
}

/// Le résultat d'un carreau, sans rien de l'ordre dans lequel les groupes ont pris leurs cellules.
#[derive(Clone, PartialEq, Debug)]
struct Carreau {
    /// La valeur unie du carreau, ou `None` s'il a sa cellule, avec le détail de l'ombre.
    uni: Option<u32>,
    second: Option<u32>,
    lampe: u32,
    rayon: u32,
    etat: u32,
    cellule: Vec<u32>,
}

const DES_IMAGES: usize = IMAGES.len();
const PAR_IMAGE: usize = (COTE * COTE) as usize;

impl Banc {
    fn neuf() -> Self {
        // SAFETY: des créations simples ; tout ce qu'elles lisent vit pendant l'appel.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = usine.EnumAdapters(0).unwrap();
            let mut device: Option<ID3D12Device5> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_12_1, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let demande = D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: TAS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            };
            let vues: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&demande).unwrap();
            let pas = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            // Toute case que le hasard pourrait nommer montre un tampon vide.
            let depart = vues.GetCPUDescriptorHandleForHeapStart();
            let vide = vue_brute(0, 1);
            for n in 0..TAS as usize {
                let ici = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: depart.ptr + n * pas };
                device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&vide), ici);
            }
            Self {
                file: device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap(),
                fini: device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap(),
                envois: 0,
                liste: device.CreateCommandList(0, sorte, &memoire, None).unwrap(),
                racine: racine(&device),
                memoire,
                vues,
                pas,
                device,
                tenus: Vec::new(),
            }
        }
    }

    /// Rien si le dossier n'a pas cette version.
    fn programme(&self, dossier: &Path, version: &str, p: &Programme) -> Option<ID3D12PipelineState> {
        let code = std::fs::read(dossier.join(version).join(format!("{}.dxil", p.empreinte))).ok()?;
        // SAFETY: le code et la racine vivent pendant l'appel.
        let etat = unsafe {
            self.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.racine),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
        };
        Some(etat.unwrap_or_else(|e| panic!("{} ({version}) : {e}", p.empreinte)))
    }

    fn envoyer(&mut self) {
        self.envois += 1;
        // SAFETY: la carte a fini avant que la mémoire de la liste soit reprise.
        unsafe {
            self.liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(self.liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois).unwrap();
            self.fini.SetEventOnCompletion(self.envois, Default::default()).unwrap();
            assert_eq!(self.fini.GetCompletedValue(), self.envois, "carte perdue : {:?}", self.device.GetDeviceRemovedReason());
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
        self.tenus.clear();
    }

    fn ici(&self, n: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        // SAFETY: une case du tas.
        let depart = unsafe { self.vues.GetCPUDescriptorHandleForHeapStart() };
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: depart.ptr + n as usize * self.pas }
    }

    /// Construit une structure de rayons et la rend.
    fn structure(&mut self, entrees: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS) -> ID3D12Resource {
        let mut info = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO::default();
        // SAFETY: les entrées montrent des tableaux vivants et des tampons tenus.
        unsafe {
            self.device.GetRaytracingAccelerationStructurePrebuildInfo(entrees, &mut info);
            let etat = D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE;
            let faite = tampon(&self.device, D3D12_HEAP_TYPE_DEFAULT, info.ResultDataMaxSizeInBytes, etat);
            let brouillon = tampon(&self.device, D3D12_HEAP_TYPE_DEFAULT, info.ScratchDataSizeInBytes.max(256), D3D12_RESOURCE_STATE_COMMON);
            self.liste.ResourceBarrier(&[passage(&brouillon, D3D12_RESOURCE_STATE_COMMON, ECRITES)]);
            self.liste.BuildRaytracingAccelerationStructure(
                &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
                    DestAccelerationStructureData: faite.GetGPUVirtualAddress(),
                    Inputs: *entrees,
                    SourceAccelerationStructureData: 0,
                    ScratchAccelerationStructureData: brouillon.GetGPUVirtualAddress(),
                },
                None,
            );
            self.liste.ResourceBarrier(&[attendre_ecrits()]);
            self.tenus.push(brouillon);
            faite
        }
    }

    /// Des triangles au hasard autour des lampes : quatre morceaux, dont trois à trous, posés huit fois.
    fn scene(&mut self, monde: &Monde) -> (ID3D12Resource, ID3D12Resource) {
        const TRIANGLES: usize = 200;
        let mut h = monde.hasard(1);
        let mut points: Vec<[f32; 3]> = Vec::new();
        for _ in 0..4 * TRIANGLES {
            let centre: [f32; 3] = std::array::from_fn(|_| h.entre(-2.0, 2.0));
            points.extend((0..3).map(|_| centre.map(|c| c + h.entre(-0.4, 0.4))));
        }
        let points = montee(&self.device, octets_de(&points));
        // SAFETY: les descriptions montrent des tampons tenus jusqu'à la fin de la construction.
        unsafe {
            let morceaux: Vec<D3D12_RAYTRACING_GEOMETRY_DESC> = (0..4)
                .map(|g| D3D12_RAYTRACING_GEOMETRY_DESC {
                    Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
                    Flags: if g == 0 { D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE } else { D3D12_RAYTRACING_GEOMETRY_FLAG_NONE },
                    Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 {
                        Triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC {
                            VertexFormat: DXGI_FORMAT_R32G32B32_FLOAT,
                            VertexCount: 3 * TRIANGLES as u32,
                            VertexBuffer: D3D12_GPU_VIRTUAL_ADDRESS_AND_STRIDE {
                                StartAddress: points.GetGPUVirtualAddress() + (g * 3 * TRIANGLES * 12) as u64,
                                StrideInBytes: 12,
                            },
                            ..Default::default()
                        },
                    },
                })
                .collect();
            let bas = self.structure(&D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
                Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
                Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE,
                NumDescs: morceaux.len() as u32,
                DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
                Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { pGeometryDescs: morceaux.as_ptr() },
            });
            let poses: Vec<D3D12_RAYTRACING_INSTANCE_DESC> = (0..8)
                .map(|_| {
                    let mut transform = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0f32];
                    for n in [3, 7, 11] {
                        transform[n] = h.entre(-1.0, 1.0);
                    }
                    D3D12_RAYTRACING_INSTANCE_DESC {
                        Transform: transform,
                        _bitfield1: h.sous(1 << 24) | 0xff << 24,
                        _bitfield2: h.sous(1000) | h.sous(16) << 20,
                        AccelerationStructure: bas.GetGPUVirtualAddress(),
                    }
                })
                .collect();
            let descriptions = montee(&self.device, octets_de(&poses));
            let haut = self.structure(&D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
                Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL,
                Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE,
                NumDescs: poses.len() as u32,
                DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
                Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 {
                    InstanceDescs: descriptions.GetGPUVirtualAddress(),
                },
            });
            self.tenus.extend([points, descriptions]);
            (haut, bas)
        }
    }

    fn copier(&self, tampon: &ID3D12Resource, octet: u64, image: &ID3D12Resource, format: DXGI_FORMAT, monte: bool) {
        let par_point = if format == DXGI_FORMAT_R32_FLOAT { 4 } else { 16 };
        let a_plat = D3D12_TEXTURE_COPY_LOCATION {
            pResource: prete(tampon),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: octet,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: COTE, Height: COTE, Depth: 1, RowPitch: COTE * par_point },
                },
            },
        };
        let en_image = D3D12_TEXTURE_COPY_LOCATION {
            pResource: prete(image),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let (vers, de) = if monte { (&en_image, &a_plat) } else { (&a_plat, &en_image) };
        // SAFETY: les deux font la même taille.
        unsafe { self.liste.CopyTextureRegion(vers, 0, 0, 0, de, None) };
    }

    /// Le monde sur la carte, pour ce programme, et combien de groupes lancer.
    fn poser(&mut self, monde: &Monde, textures: &[Vec<[f32; 4]>], p: &Programme) -> (Place, u32) {
        let cases = Cases::neuves();
        // La table : une entrée de quatre octets pour chaque pas de 32.
        let mut table = vec![0u32; 1 << 14];
        for &(quoi, n) in &cases.numeros {
            table[quoi as usize / 32] = n;
        }
        let mut decalages = vec![0u32; 1 << 21];
        decalages[cases.scene as usize] = STRUCTURE;
        let (haut, bas) = self.scene(monde);
        let lus: Vec<u32> = LUS.iter().chain(&TYPES).flat_map(|&q| monde.brut(q, &cases)).collect();
        let lus = montee(&self.device, octets_de(&lus));
        // La liste des carreaux : chacun une seule fois, avec une lampe au hasard.
        let mut h = monde.hasard(2);
        let mut liste: Vec<u32> = (0..CARREAUX / p.haut)
            .flat_map(|y| (0..CARREAUX / p.large).map(move |x| (x * p.large, y * p.haut)))
            .map(|(x, y)| x | y << 11 | h.sous(256) << 22)
            .collect();
        let groupes = liste.len() as u32;
        liste.resize(ECRIT as usize / 4, 0);
        let mut depart: Vec<u32> = Vec::new();
        for quoi in ECRITS {
            if quoi == TABLE1 + p.liste {
                depart.extend(&liste);
            } else {
                let ou = depart.len();
                depart.resize(ou + ECRIT as usize / 4, 0);
                if quoi == TABLE1 + 384 {
                    depart[ou + 3] = 1e-5f32.to_bits();
                }
            }
        }
        for quoi in IMAGES {
            let etats = quoi == TABLE1 + 672;
            depart.extend((0..PAR_IMAGE).map(|_| if etats { h.sous(32) } else { 0 }));
        }
        let depart = montee(&self.device, octets_de(&depart));
        let mut place = Place {
            table: montee(&self.device, octets_de(&table)),
            decalages: montee(&self.device, octets_de(&decalages)),
            ecrits: tampon(&self.device, D3D12_HEAP_TYPE_DEFAULT, 3 * ECRIT, D3D12_RESOURCE_STATE_COMMON),
            images: IMAGES.iter().map(|_| image(&self.device, DXGI_FORMAT_R32_FLOAT, true)).collect(),
            descente: {
                // SAFETY: une ressource vivante.
                let octets = unsafe { depart.GetDesc() }.Width;
                tampon(&self.device, D3D12_HEAP_TYPE_READBACK, octets, D3D12_RESOURCE_STATE_COPY_DEST)
            },
            scene: haut,
            depart,
            _gardes: vec![bas, lus.clone()],
        };
        // SAFETY: toutes les vues tombent dans leurs ressources, tenues par la place ou le banc.
        unsafe {
            for (n, &quoi) in LUS.iter().enumerate() {
                let vue = vue_brute(n as u64 * BRUT / 4, BRUT as u32 / 4);
                self.device.CreateShaderResourceView(&lus, Some(&vue), self.ici(cases.de(quoi)));
            }
            for (n, &quoi) in TYPES.iter().enumerate() {
                let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_SRV {
                            FirstElement: (LUS.len() + n) as u64 * BRUT / 16,
                            NumElements: BRUT as u32 / 16,
                            ..Default::default()
                        },
                    },
                };
                self.device.CreateShaderResourceView(&lus, Some(&vue), self.ici(cases.de(quoi)));
            }
            let format = DXGI_FORMAT_R32G32B32A32_FLOAT;
            for (quoi, contenu) in TEXTURES.into_iter().chain([TABLEAU]).zip(textures) {
                let t = image(&self.device, format, false);
                let contenu = montee(&self.device, octets_de(contenu));
                self.copier(&contenu, 0, &t, format, true);
                self.liste.ResourceBarrier(&[passage(&t, D3D12_RESOURCE_STATE_COPY_DEST, LUES)]);
                let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: if quoi == TABLEAU { D3D12_SRV_DIMENSION_TEXTURE2DARRAY } else { D3D12_SRV_DIMENSION_TEXTURE2D },
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: if quoi == TABLEAU {
                        D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2DArray: D3D12_TEX2D_ARRAY_SRV { MipLevels: 1, ArraySize: 1, ..Default::default() },
                        }
                    } else {
                        D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } }
                    },
                };
                self.device.CreateShaderResourceView(&t, Some(&vue), self.ici(cases.de(quoi)));
                place._gardes.push(t);
                self.tenus.push(contenu);
            }
            for (n, &quoi) in ECRITS.iter().enumerate() {
                let vue = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_UAV {
                            FirstElement: n as u64 * ECRIT / 4,
                            NumElements: ECRIT as u32 / 4,
                            Flags: D3D12_BUFFER_UAV_FLAG_RAW,
                            ..Default::default()
                        },
                    },
                };
                let ici = self.ici(cases.de(quoi));
                self.device.CreateUnorderedAccessView(&place.ecrits, None::<&ID3D12Resource>, Some(&vue), ici);
            }
            for (image, &quoi) in place.images.iter().zip(&IMAGES) {
                self.device.CreateUnorderedAccessView(image, None::<&ID3D12Resource>, None, self.ici(cases.de(quoi)));
                self.liste.ResourceBarrier(&[passage(image, D3D12_RESOURCE_STATE_COPY_DEST, ECRITES)]);
            }
            let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_UNKNOWN,
                ViewDimension: D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    RaytracingAccelerationStructure: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_SRV {
                        Location: place.scene.GetGPUVirtualAddress(),
                    },
                },
            };
            self.device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&vue), self.ici(cases.scene));
        }
        (place, groupes)
    }

    /// Un passage depuis le départ, et ce que chaque carreau y gagne.
    fn passer(&mut self, place: &Place, etat: &ID3D12PipelineState, groupes: u32) -> Vec<Carreau> {
        let mut donnees = [0u32; 8];
        donnees[4] = 0;
        donnees[5] = TABLE1;
        let ecrits = 3 * ECRIT;
        // SAFETY: tout vit jusqu'à l'attente de la carte ; les copies font la taille des ressources.
        let mots: Vec<u32> = unsafe {
            let tous = |de: D3D12_RESOURCE_STATES, vers: D3D12_RESOURCE_STATES| -> Vec<D3D12_RESOURCE_BARRIER> {
                std::iter::once(&place.ecrits).chain(&place.images).map(|r| passage(r, de, vers)).collect()
            };
            // Le tampon, lui, revient de lui-même à l'état commun entre deux envois.
            let mut avant = tous(ECRITES, D3D12_RESOURCE_STATE_COPY_DEST);
            avant[0] = passage(&place.ecrits, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
            self.liste.ResourceBarrier(&avant);
            self.liste.CopyBufferRegion(&place.ecrits, 0, &place.depart, 0, ecrits);
            for (n, i) in place.images.iter().enumerate() {
                self.copier(&place.depart, ecrits + (n * PAR_IMAGE * 4) as u64, i, DXGI_FORMAT_R32_FLOAT, true);
            }
            self.liste.ResourceBarrier(&tous(D3D12_RESOURCE_STATE_COPY_DEST, ECRITES));
            self.liste.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            self.liste.SetComputeRootSignature(&self.racine);
            self.liste.SetPipelineState(etat);
            self.liste.SetComputeRoot32BitConstants(0, 8, donnees.as_ptr().cast(), 0);
            self.liste.SetComputeRootShaderResourceView(1, place.table.GetGPUVirtualAddress());
            self.liste.SetComputeRootShaderResourceView(2, place.decalages.GetGPUVirtualAddress());
            self.liste.SetComputeRootShaderResourceView(3, place.decalages.GetGPUVirtualAddress());
            self.liste.SetComputeRootShaderResourceView(4, place.scene.GetGPUVirtualAddress());
            self.liste.Dispatch(groupes, 1, 1);
            self.liste.ResourceBarrier(&tous(ECRITES, D3D12_RESOURCE_STATE_COPY_SOURCE));
            self.liste.CopyBufferRegion(&place.descente, 0, &place.ecrits, 0, ecrits);
            for (n, i) in place.images.iter().enumerate() {
                self.copier(&place.descente, ecrits + (n * PAR_IMAGE * 4) as u64, i, DXGI_FORMAT_R32_FLOAT, false);
            }
            self.liste.ResourceBarrier(&tous(D3D12_RESOURCE_STATE_COPY_SOURCE, ECRITES)[1..]);
            self.envoyer();
            let mut d = std::ptr::null_mut();
            place.descente.Map(0, None, Some(&mut d)).unwrap();
            let lus = std::slice::from_raw_parts(d.cast::<u32>(), ecrits as usize / 4 + DES_IMAGES * PAR_IMAGE).to_vec();
            place.descente.Unmap(0, None);
            lus
        };
        let images = &mots[ecrits as usize / 4..];
        let point = |image: usize, x: u32, y: u32| images[image * PAR_IMAGE + (y * COTE + x) as usize];
        (0..CARREAUX * CARREAUX)
            .map(|n| {
                let (x, y) = (n % CARREAUX, n / CARREAUX);
                let (premier, second) = (point(3, x, y), point(2, x, y));
                let cellule = if (256..256 + CARREAUX * CARREAUX).contains(&premier) {
                    let (cx, cy) = ((premier - 256) % CARREAUX * 8, (premier - 256) / CARREAUX * 8);
                    (0..64).map(|t| point(5, cx + t % 8, cy + t / 8)).collect()
                } else {
                    Vec::new()
                };
                Carreau {
                    uni: (premier < 256).then_some(premier),
                    second: (second < 256).then_some(second),
                    lampe: point(0, x, y),
                    rayon: point(1, x, y),
                    etat: point(4, x, y),
                    cellule,
                }
            })
            .collect()
    }
}

fn vue_brute(premier: u64, combien: u32) -> D3D12_SHADER_RESOURCE_VIEW_DESC {
    D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV {
                FirstElement: premier,
                NumElements: combien,
                StructureByteStride: 0,
                Flags: D3D12_BUFFER_SRV_FLAG_RAW,
            },
        },
    }
}

/// Ce qui sépare deux passages, en carreaux : devenus unis, devenus détaillés, autre valeur, autre dessin dans la cellule.
fn ecarts(juste: &[Carreau], vu: &[Carreau]) -> [usize; 5] {
    let mut n = [0; 5];
    for (a, b) in juste.iter().zip(vu) {
        n[0] += usize::from(a.uni.is_none() && b.uni.is_some());
        n[1] += usize::from(a.uni.is_some() && b.uni.is_none());
        n[2] += usize::from(a.uni.is_some() && b.uni.is_some() && a.uni != b.uni);
        n[3] += usize::from(!a.cellule.is_empty() && !b.cellule.is_empty() && a.cellule != b.cellule);
        n[4] += usize::from((a.second, a.lampe, a.rayon, a.etat) != (b.second, b.lampe, b.rayon, b.etat));
    }
    n
}

/// Sans carte : chaque case de la table ne sert qu'une fois, et les silhouettes traversent des carreaux, pas tous.
#[test]
fn les_donnees_du_banc_tiennent() {
    let cases = Cases::neuves();
    let mut des_cases: Vec<u32> = cases.numeros.iter().map(|(quoi, _)| quoi / 32).collect();
    des_cases.sort_unstable();
    des_cases.dedup();
    assert_eq!(des_cases.len(), cases.numeros.len());
    let traverses = Monde::neuf(1, true, false).traverses();
    assert!((1..(CARREAUX * CARREAUX) as usize).contains(&traverses), "{traverses} carreaux traversés");
}

/// Ce qu'un programme a donné, tous mondes ensemble, en carreaux.
#[derive(Default)]
struct Bilan {
    essayes: usize,
    a_details: usize,
    /// Autrement que la version avec attentes, à un passage au moins.
    differents: usize,
    /// La version avec attentes, autrement qu'elle-même.
    instables: usize,
    /// Le programme sans aucun échange, autrement que la version avec attentes : là où l'échange compte.
    dependants: usize,
}

/// Les mêmes données par les deux versions : sans course, elles rendent les mêmes carreaux.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, PC au repos ; demande HNH_LAMPES"]
fn les_ombres_de_lampes_avec_et_sans_attente() {
    let Some(dossier) = std::env::var_os("HNH_LAMPES").map(PathBuf::from) else {
        println!("HNH_LAMPES n'est pas dit : rien à essayer");
        return;
    };
    let mondes: u64 = std::env::var("HNH_LAMPES_MONDES").ok().and_then(|m| m.parse().ok()).unwrap_or(4);
    let debut = Instant::now();
    let mut banc = Banc::neuf();
    let versions = PROGRAMMES.map(|p| {
        let [sans, avec] = ["sans", "avec"].map(|v| {
            banc.programme(&dossier, v, &p).unwrap_or_else(|| panic!("il manque {v}\\{}.dxil", p.empreinte))
        });
        let faux = banc.programme(&dossier, "faux", &p);
        (p, sans, avec, faux)
    });
    println!("programmes prêts en {:.1} s", debut.elapsed().as_secs_f32());
    println!("[devenus unis, devenus à détails, autre valeur unie, autres détails, autre reste], en carreaux :");
    let mut bilans: [Bilan; PROGRAMMES.len()] = Default::default();
    let mut faits = 0;
    for graine in 1..=mondes {
        let monde = Monde::neuf(graine, graine % 2 == 1, graine % 4 >= 2);
        let textures: Vec<Vec<[f32; 4]>> = TEXTURES.into_iter().chain([TABLEAU]).map(|quoi| monde.texture(quoi)).collect();
        println!(
            "monde {graine} : {}, {} carreaux traversés, {}",
            if monde.taches { "silhouettes" } else { "chaque point au hasard" },
            if monde.taches { monde.traverses() } else { (CARREAUX * CARREAUX) as usize },
            if monde.toujours { "toujours" } else { "selon la scène" },
        );
        for ((p, sans, avec, faux), bilan) in versions.iter().zip(&mut bilans) {
            let (place, groupes) = banc.poser(&monde, &textures, p);
            banc.envoyer();
            let juste = banc.passer(&place, avec, groupes);
            let encore = banc.passer(&place, avec, groupes);
            let vus: [Vec<Carreau>; FOIS] = std::array::from_fn(|_| banc.passer(&place, sans, groupes));
            let seuls = faux.as_ref().map(|faux| banc.passer(&place, faux, groupes));
            let ailleurs = |v: &[Carreau]| juste.iter().zip(v).filter(|(a, b)| a != b).count();
            let a_details = juste.iter().filter(|c| c.uni.is_none()).count();
            let differents = (0..juste.len()).filter(|&n| vus.iter().any(|v| v[n] != juste[n])).count();
            let dependants = seuls.as_deref().map(ailleurs);
            bilan.essayes += juste.len();
            bilan.a_details += a_details;
            bilan.differents += differents;
            bilan.instables += ailleurs(&encore);
            bilan.dependants += dependants.unwrap_or(0);
            println!(
                "  {} : {a_details} à détails ; sans contre avec : {differents} en {FOIS} fois {:?} ; avec deux fois : {:?} ; sans échange : {:?}",
                p.nom,
                vus.each_ref().map(|v| ecarts(&juste, v)),
                ecarts(&juste, &encore),
                seuls.as_deref().map(|v| ecarts(&juste, v)),
            );
        }
        faits = graine;
        if debut.elapsed().as_secs() >= ASSEZ {
            break;
        }
    }
    println!("\n{faits} mondes sur {mondes} en {:.0} s", debut.elapsed().as_secs_f32());
    for ((p, _, _, faux), b) in versions.iter().zip(&bilans) {
        let dit = if b.instables > 0 {
            format!("RIEN À CONCLURE : la version avec attentes ne se répète pas ({} carreaux)", b.instables)
        } else if b.differents > 0 {
            format!(
                "DIFFÉRENCE : sans les attentes, {} carreaux sur {} changent ; l'échange compte dans {} des carreaux",
                b.differents, b.essayes, b.dependants
            )
        } else if faux.is_none() {
            format!("AUCUNE DIFFÉRENCE sur {} carreaux, dont {} à détails (pas de contrôle « faux »)", b.essayes, b.a_details)
        } else if b.dependants == 0 {
            "RIEN À CONCLURE : même sans aucun échange, rien ne change ; ces données n'éprouvent pas la course".to_owned()
        } else {
            format!("AUCUNE DIFFÉRENCE sur {} carreaux, dont {} où l'échange compte", b.essayes, b.dependants)
        };
        println!("{} ({}) : {dit}", p.nom, p.empreinte);
    }
}
