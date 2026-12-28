//! Essai n° 17, `ombres` : les deux programmes qui comptent puis rangent les carreaux des ombres du soleil, traduits et
//! réécrits à la main, passés sur une carte et comparés, au bit, à un troisième calcul fait ici.
//!
//! Rien du jeu n'est dans les sources : les programmes compilés viennent du dossier `HNH_OMBRES`
//! (`promues\`, `tables\` : les deux formes de la traduction ; `remplace\` : la réécriture ; `<empreinte>.dxil`).
//!
//! Ils demandent des vagues de 32, que la carte logicielle de Windows n'a pas (4). Pour éprouver le banc lui-même sans la
//! vraie carte, un second dossier de même forme tient deux programmes tout simples, sans vagues.

use std::mem::ManuallyDrop;
use std::path::PathBuf;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

/// Compte, par groupe de 1024 carreaux, ceux de chaque liste ; puis écrit les listes.
const PROGRAMMES: [&str; 2] = ["67353810417f6c19", "4e9b58cc637d9272"];
const FORMES: [&str; 3] = ["promues", "tables", "remplace"];
const LISTES: usize = 25;
const PAR_GROUPE: u32 = 1024;
const NEANT: u32 = 0xdead_beef;

struct Hasard(u64);

impl Hasard {
    fn tirer(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn sous(&mut self, n: u32) -> u32 {
        self.tirer() % n
    }
}

/// Ce que le jeu donne aux deux programmes.
#[derive(Clone)]
struct Monde {
    /// Les points de l'écran que le jeu dit avoir rendus.
    bord: [f32; 2],
    large: u32,
    compte: u32,
    drapeaux: u32,
    mots: Vec<u32>,
    /// Le premier groupe de l'appel, et combien il en lance.
    premier: u32,
    groupes: u32,
    /// Octets dont les vues brutes commencent avant celles du jeu.
    decalage: u32,
}

impl Monde {
    fn neuf(ecran: [u32; 2], genre: u32, h: &mut Hasard) -> Self {
        let large = ecran[0].div_ceil(16);
        let compte = large * ecran[1].div_ceil(16);
        let plage: Vec<u32> = (0..=compte / 40).map(|_| h.tirer() & 0xffff | 1).collect();
        let mots = (0..compte)
            .map(|t| {
                let x = h.tirer();
                match genre {
                    0 => 0,
                    1 => x & 0xffff | 1,
                    2 => x & 0xffff,
                    3 if x >> 20 & 15 == 0 => x & 0xffff | 1,
                    3 => 0,
                    4 => plage[(t / 40) as usize],
                    _ => x << 1 ^ x >> 3,
                }
            })
            .collect();
        Self {
            bord: ecran.map(|p| p as f32),
            large,
            compte,
            drapeaux: h.tirer() << 1 ^ h.tirer(),
            mots,
            premier: 0,
            groupes: compte.div_ceil(PAR_GROUPE),
            decalage: 0,
        }
    }

    fn vivant(&self, t: u32) -> bool {
        let (x, y) = (t % self.large, t / self.large);
        t < self.compte && self.bord[0] > (16 * x) as f32 && self.bord[1] > (16 * y) as f32
    }

    /// Le second programme ne va chercher où ranger que si le premier carreau du groupe est à l'écran. Sinon il part de ce
    /// que la mémoire du groupe contenait, sur la console aussi : ce qu'il écrit n'est dit nulle part. Vrai si aucun groupe
    /// lancé n'en est là, comme dans le jeu, dont le bord est celui de l'écran.
    fn dit(&self) -> bool {
        (self.premier..self.premier + self.groupes).all(|g| {
            let t = g * PAR_GROUPE;
            self.vivant(t) || (t..t + PAR_GROUPE).all(|t| !self.vivant(t))
        })
    }

    /// Le monde à donner au second programme : le même, ou, s'il n'y est pas dit, le même sans son bord droit coupé.
    fn du_second(&self) -> Self {
        let mut m = self.clone();
        if !m.dit() {
            m.bord[0] = (16 * m.large) as f32;
        }
        assert!(m.dit(), "un premier carreau hors de l'écran par le bas l'est avec tout son groupe");
        m
    }

    /// Les listes où va ce carreau, par ordre : la règle, refaite par une table.
    fn listes(&self, t: u32) -> Vec<usize> {
        const DES_BITS: [[usize; 4]; 3] = [[0, 4, 9, 13], [7, 8, 16, 17], [1, 6, 10, 15]];
        if !self.vivant(t) || self.mots[t as usize] & 1 == 0 {
            return Vec::new();
        }
        let bit = |v: u32, n: u32| (v >> n & 1) as usize;
        let mot = self.mots[t as usize];
        let rang = if bit(mot, 1) == 1 { 0 } else { 2 - bit(mot, 15) };
        let mut dans = vec![DES_BITS[rang][2 * bit(mot, 11) + bit(mot, 10)]];
        let mut rayons = (self.drapeaux >> 22 & 3) as usize;
        rayons = rayons.saturating_sub(bit(mot, 6) & bit(self.drapeaux, 18));
        if bit(self.drapeaux, 7) == 1 {
            rayons = (rayons + bit(mot, 4) + bit(mot, 5)).min(2);
        }
        if rayons < 3 {
            dans.push(22 + rayons);
        }
        dans
    }

    /// Ce que chaque groupe met dans chaque liste.
    fn comptes(&self) -> Vec<[u32; LISTES]> {
        let mut c = vec![[0; LISTES]; self.compte.div_ceil(PAR_GROUPE) as usize];
        for t in 0..self.compte {
            for l in self.listes(t) {
                c[(t / PAR_GROUPE) as usize][l] += 1;
            }
        }
        c
    }

    /// Où commence chaque liste dans le tampon des mots : après eux, chacune avec la place de tous les carreaux.
    fn debut(&self, liste: usize) -> u32 {
        3 * self.compte + 7 + liste as u32 * (self.compte + 3)
    }

    fn elements(&self) -> u32 {
        self.debut(LISTES) + 16
    }
}

/// Les places dans les deux tampons, en octets.
const TABLES: [usize; 3] = [256, 512, 768];
const DECALAGES: usize = 4096;
const CONSTANTES: usize = 8192;
const ECRAN: usize = 8448;
const ENTREES: usize = 16384;
const DEBUTS: usize = 0;
const COMPTES: usize = 512;
/// Un tampon des comptes : 30 groupes.
const DES_COMPTES: usize = 3072;
const PREMIERS: usize = COMPTES + DES_COMPTES;
const MOTS: usize = PREMIERS + DES_COMPTES;

impl Monde {
    /// Ce que lisent les programmes : tables, décalages, constantes, taille de l'écran.
    fn entrees(&self) -> Vec<u32> {
        let mut o = vec![0u32; ENTREES / 4];
        // La table 0 ; la table 1 du premier programme, puis celle du second : seule la vue des comptes change.
        o[TABLES[0] / 4 + 60] = 6;
        for (k, comptes) in [(1, 3), (2, 4)] {
            o[TABLES[k] / 4..][..4].copy_from_slice(&[1, 2, comptes, 5]);
        }
        o[DECALAGES / 4 + 1..][..4].fill(self.decalage);
        o[CONSTANTES / 4..][..3].copy_from_slice(&[self.drapeaux, self.compte, self.large]);
        let ecran = (ECRAN + self.decalage as usize) / 4;
        o[ecran + 17] = self.bord[0].to_bits();
        o[ecran + 18] = self.bord[1].to_bits();
        o
    }

    /// Ce qu'ils lisent et écrivent : débuts des listes, comptes (pas encore écrits), premiers rangs de chaque groupe, mots.
    fn sorties(&self) -> Vec<u32> {
        let mut o = vec![NEANT; MOTS / 4 + self.elements() as usize];
        let d = self.decalage as usize;
        for l in 0..LISTES {
            o[(DEBUTS + d) / 4 + 2 * l] = self.debut(l);
        }
        let mut rang = [0; LISTES];
        for (g, c) in self.comptes().iter().enumerate() {
            for l in 0..LISTES {
                o[(PREMIERS + d) / 4 + g * LISTES + l] = rang[l];
                rang[l] += c[l];
            }
        }
        let mots = MOTS / 4 + 2 * self.compte as usize;
        o[mots..mots + self.mots.len()].copy_from_slice(&self.mots);
        o
    }

    /// Les sorties après le programme `p`, selon le troisième calcul.
    fn voulues(&self, p: usize) -> Vec<u32> {
        let mut o = self.sorties();
        let d = self.decalage as usize;
        let groupes = self.premier..(self.premier + self.groupes).min(self.compte.div_ceil(PAR_GROUPE));
        let comptes = self.comptes();
        for g in groupes {
            if p == 0 {
                // Seul le premier carreau du groupe écrit les comptes : hors de l'écran, il ne le fait pas.
                if self.vivant(g * PAR_GROUPE) {
                    o[(COMPTES + d) / 4 + g as usize * LISTES..][..LISTES].copy_from_slice(&comptes[g as usize]);
                }
                continue;
            }
            let mut rang: [u32; LISTES] = std::array::from_fn(|l| o[(PREMIERS + d) / 4 + g as usize * LISTES + l]);
            for t in g * PAR_GROUPE..((g + 1) * PAR_GROUPE).min(self.compte) {
                for l in self.listes(t) {
                    let mot = t % self.large | t / self.large << 8 | self.mots[t as usize] << 16;
                    o[MOTS / 4 + (self.debut(l) + rang[l]) as usize] = mot;
                    rang[l] += 1;
                }
            }
        }
        o
    }
}

fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: usize) -> ID3D12Resource {
    let (etat, drapeaux) = match sorte {
        D3D12_HEAP_TYPE_UPLOAD => (D3D12_RESOURCE_STATE_GENERIC_READ, D3D12_RESOURCE_FLAG_NONE),
        D3D12_HEAP_TYPE_READBACK => (D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_FLAG_NONE),
        _ => (D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS),
    };
    let desc = D3D12_RESOURCE_DESC { Flags: drapeaux, ..crate::poolheap::buffer_desc(octets as u64) };
    let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

fn passage(r: &ID3D12Resource, de: D3D12_RESOURCE_STATES, vers: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: un pointeur emprunté, que la barrière ne rend jamais.
                pResource: unsafe { std::mem::transmute_copy(r) },
                Subresource: 0,
                StateBefore: de,
                StateAfter: vers,
            }),
        },
        ..Default::default()
    }
}

/// La racine des trois formes : données de l'appel, t252 et t253, et les vues que la forme jouée lie elle-même.
fn racine(device: &ID3D12Device) -> ID3D12RootSignature {
    let vue = |sorte, registre| D3D12_ROOT_PARAMETER1 {
        ParameterType: sorte,
        Anonymous: D3D12_ROOT_PARAMETER1_0 {
            Descriptor: D3D12_ROOT_DESCRIPTOR1 { ShaderRegister: registre, RegisterSpace: 1, Flags: D3D12_ROOT_DESCRIPTOR_FLAG_NONE },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let plage = D3D12_DESCRIPTOR_RANGE1 {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
        NumDescriptors: 3,
        BaseShaderRegister: 0,
        RegisterSpace: 2,
        Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DATA_VOLATILE
            | D3D12_DESCRIPTOR_RANGE_FLAG_DESCRIPTORS_STATIC_KEEPING_BUFFER_BOUNDS_CHECKS,
        OffsetInDescriptorsFromTableStart: 0,
    };
    let parametres = [
        D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 16 },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        vue(D3D12_ROOT_PARAMETER_TYPE_SRV, 252),
        vue(D3D12_ROOT_PARAMETER_TYPE_SRV, 253),
        vue(D3D12_ROOT_PARAMETER_TYPE_CBV, 128),
        vue(D3D12_ROOT_PARAMETER_TYPE_SRV, 128),
        D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 { NumDescriptorRanges: 1, pDescriptorRanges: &plage },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
    ];
    let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
        Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
        Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
            Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                NumParameters: parametres.len() as u32,
                pParameters: parametres.as_ptr(),
                Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
                ..Default::default()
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

struct Banc {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    racine: ID3D12RootSignature,
    /// Par programme et par forme.
    etats: Vec<[ID3D12PipelineState; 3]>,
    vues: ID3D12DescriptorHeap,
}

/// Les deux tampons d'un monde, et de quoi les monter et les relire.
struct Place {
    entrees: ID3D12Resource,
    sorties: ID3D12Resource,
    montee: ID3D12Resource,
    descente: ID3D12Resource,
    octets: usize,
}

const LUES: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(
    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0 | D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER.0,
);
const ECRITES: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

impl Banc {
    /// Rien si cette carte refuse les programmes faute de vagues de 32 (ou si leur dossier n'est pas dit).
    fn neuf(vraie: bool) -> Option<Self> {
        let Some(dossier) = std::env::var_os("HNH_OMBRES").map(PathBuf::from) else {
            println!("HNH_OMBRES n'est pas dit : rien à essayer");
            return None;
        };
        // SAFETY: des créations simples ; tout ce qu'elles lisent vit pendant l'appel.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = if vraie { usine.EnumAdapters(0).unwrap() } else { usine.EnumWarpAdapter().unwrap() };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            let device = device.unwrap();
            let mut vagues = D3D12_FEATURE_DATA_D3D12_OPTIONS1::default();
            let octets = size_of_val(&vagues) as u32;
            device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS1, (&raw mut vagues).cast(), octets).unwrap();
            println!("vagues de {} à {}", vagues.WaveLaneCountMin, vagues.WaveLaneCountMax);
            let sans_vagues = vagues.WaveLaneCountMin > 32 || vagues.WaveLaneCountMax < 32;
            let racine = racine(&device);
            let mut etats: Vec<[ID3D12PipelineState; 3]> = Vec::new();
            for h in PROGRAMMES {
                let des_formes = FORMES.map(|f| {
                    let code = std::fs::read(dossier.join(f).join(format!("{h}.dxil"))).unwrap();
                    device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                        pRootSignature: std::mem::transmute_copy(&racine),
                        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                        ..Default::default()
                    })
                });
                if sans_vagues && des_formes.iter().any(Result::is_err) {
                    println!("RIEN D'ESSAYÉ : cette carte n'a pas de vagues de 32 et refuse {h}");
                    return None;
                }
                etats.push(des_formes.map(|e: windows::core::Result<_>| e.unwrap_or_else(|e| panic!("{h} : {e}"))));
            }
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let demande = D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 1024,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            };
            Some(Self {
                file: device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap(),
                fini: device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap(),
                envois: 0,
                liste: device.CreateCommandList(0, sorte, &memoire, None).unwrap(),
                memoire,
                racine,
                etats,
                vues: device.CreateDescriptorHeap(&demande).unwrap(),
                device,
            })
        }
    }

    /// Ferme la liste, l'envoie, attend que la carte ait fini, et la rouvre.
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
    }

    /// Les tampons de ce monde et leurs vues, montés dans la liste ouverte.
    fn poser(&self, monde: &Monde) -> Place {
        let (lues, ecrites) = (monde.entrees(), monde.sorties());
        let octets = 4 * ecrites.len();
        let place = Place {
            entrees: tampon(&self.device, D3D12_HEAP_TYPE_DEFAULT, ENTREES),
            sorties: tampon(&self.device, D3D12_HEAP_TYPE_DEFAULT, octets),
            montee: tampon(&self.device, D3D12_HEAP_TYPE_UPLOAD, ENTREES + octets),
            descente: tampon(&self.device, D3D12_HEAP_TYPE_READBACK, octets),
            octets,
        };
        let brute = |octet: usize, taille: usize| (octet as u64 / 4, taille as u32 / 4);
        // SAFETY: la mémoire montée fait la taille copiée ; les vues tombent dans leurs tampons.
        unsafe {
            let mut m = std::ptr::null_mut();
            place.montee.Map(0, None, Some(&mut m)).unwrap();
            std::ptr::copy_nonoverlapping(lues.as_ptr().cast::<u8>(), m.cast(), ENTREES);
            std::ptr::copy_nonoverlapping(ecrites.as_ptr().cast::<u8>(), m.cast::<u8>().add(ENTREES), octets);
            let pas = self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let depart = self.vues.GetCPUDescriptorHandleForHeapStart();
            let ici = |n: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: depart.ptr + n * pas };
            for (n, (premier, combien)) in [(1, brute(ECRAN, 512)), (5, brute(CONSTANTES, 256))] {
                let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_SRV { FirstElement: premier, NumElements: combien, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
                    },
                };
                self.device.CreateShaderResourceView(&place.entrees, Some(&vue), ici(n));
            }
            let debuts = brute(DEBUTS, 512);
            let comptes = brute(COMPTES, DES_COMPTES);
            let premiers = brute(PREMIERS, DES_COMPTES);
            let mots = (MOTS as u64 / 4, monde.elements());
            // À leur place dans le tas, puis à la suite, comme la forme jouée les lie : u0 à u2 de chaque programme.
            let ecrites = [(2, debuts), (3, comptes), (4, premiers), (6, mots), (16, comptes), (17, mots), (18, debuts), (19, premiers), (20, mots)];
            for (n, (premier, combien)) in ecrites {
                let des_mots = premier == mots.0;
                let vue = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: if des_mots { DXGI_FORMAT_R32_FLOAT } else { DXGI_FORMAT_R32_TYPELESS },
                    ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_UAV {
                            FirstElement: premier,
                            NumElements: combien,
                            Flags: if des_mots { D3D12_BUFFER_UAV_FLAG_NONE } else { D3D12_BUFFER_UAV_FLAG_RAW },
                            ..Default::default()
                        },
                    },
                };
                self.device.CreateUnorderedAccessView(&place.sorties, None, Some(&vue), ici(n));
            }
            self.liste.CopyBufferRegion(&place.entrees, 0, &place.montee, 0, ENTREES as u64);
            self.liste.CopyBufferRegion(&place.sorties, 0, &place.montee, ENTREES as u64, octets as u64);
            self.liste.ResourceBarrier(&[
                passage(&place.entrees, D3D12_RESOURCE_STATE_COPY_DEST, LUES),
                passage(&place.sorties, D3D12_RESOURCE_STATE_COPY_DEST, ECRITES),
            ]);
        }
        place
    }

    /// Un passage du programme `p` sous la forme `f` dans la liste ouverte.
    fn lancer(&self, monde: &Monde, place: &Place, p: usize, f: usize) {
        let mut donnees = [0u32; 16];
        // Les adresses des tables 0 et 1, telles que t252 les range : une entrée par 32 octets.
        donnees[4] = (TABLES[0] as u32 / 4) << 5;
        donnees[5] = (TABLES[1 + p] as u32 / 4) << 5;
        donnees[6] = monde.premier;
        // SAFETY: tout vit jusqu'à l'attente de la carte.
        unsafe {
            let pas = u64::from(self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV));
            let lues = place.entrees.GetGPUVirtualAddress();
            self.liste.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            self.liste.SetComputeRootSignature(&self.racine);
            self.liste.SetPipelineState(&self.etats[p][f]);
            self.liste.SetComputeRoot32BitConstants(0, 16, donnees.as_ptr().cast(), 0);
            self.liste.SetComputeRootShaderResourceView(1, lues);
            self.liste.SetComputeRootShaderResourceView(2, lues + DECALAGES as u64);
            self.liste.SetComputeRootConstantBufferView(3, lues + CONSTANTES as u64);
            self.liste.SetComputeRootShaderResourceView(4, lues + ECRAN as u64 + u64::from(monde.decalage));
            let suite = self.vues.GetGPUDescriptorHandleForHeapStart().ptr + (16 + 2 * p as u64) * pas;
            self.liste.SetComputeRootDescriptorTable(5, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: suite });
            self.liste.Dispatch(monde.groupes, 1, 1);
        }
    }

    /// Toutes les sorties après un passage.
    fn passer(&mut self, monde: &Monde, p: usize, f: usize) -> Vec<u32> {
        let place = self.poser(monde);
        self.lancer(monde, &place, p, f);
        // SAFETY: la carte a fini avant la lecture, qui fait la taille copiée.
        unsafe {
            self.liste.ResourceBarrier(&[passage(&place.sorties, ECRITES, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            self.liste.CopyBufferRegion(&place.descente, 0, &place.sorties, 0, place.octets as u64);
            self.envoyer();
            let mut d = std::ptr::null_mut();
            place.descente.Map(0, None, Some(&mut d)).unwrap();
            std::slice::from_raw_parts(d.cast::<u32>(), place.octets / 4).to_vec()
        }
    }
}

/// Les mondes de l'essai : les écrans du jeu et d'autres, toutes les sortes de mots, des bords coupés, des groupes au-delà
/// du compte, un premier groupe qui n'est pas le premier.
fn mondes(combien: u32) -> Vec<(String, Monde)> {
    let mut h = Hasard(17);
    (0..combien)
        .map(|n| {
            let ecran = match n % 8 {
                0 => [1707, 960],
                1 => [2560, 1440],
                2 => [1280, 720],
                _ => [16 + h.sous(2800), 16 + h.sous(1500)],
            };
            let genre = n / 2 % 6;
            let mut m = Monde::neuf(ecran, genre, &mut h);
            if n % 5 == 3 {
                m.bord = m.bord.map(|b| b * (0.3 + h.sous(60) as f32 / 100.0));
            }
            if n % 4 == 1 {
                m.groupes += 1 + h.sous(3);
            }
            if n % 6 == 4 {
                m.premier = h.sous(m.groupes);
                m.groupes -= m.premier;
            }
            m.decalage = [0, 4, 8, 12][(n / 3 % 4) as usize];
            (format!("{} x {}, mots {genre}, bord {:?}, groupes {} + {}, vues décalées de {}", ecran[0], ecran[1], m.bord, m.premier, m.groupes, m.decalage), m)
        })
        .collect()
}

/// Le banc, une fois les `combien` mondes justes ; rien s'il n'a rien essayé.
fn comparer(vraie: bool, combien: u32) -> Option<Banc> {
    let mut banc = Banc::neuf(vraie)?;
    let (mut egaux, mut ecrits, mut coupes, mut entiers) = ([0u32; 3], 0u64, 0, 0);
    for (nom, tire) in mondes(combien) {
        let second = tire.du_second();
        coupes += u32::from(tire.bord != second.bord);
        entiers += u32::from((0..tire.compte).all(|t| second.vivant(t)));
        for (p, h) in PROGRAMMES.iter().enumerate() {
            let monde = if p == 0 { &tire } else { &second };
            let voulues = monde.voulues(p);
            ecrits += voulues.iter().zip(&monde.sorties()).filter(|(a, b)| a != b).count() as u64;
            for (f, forme) in FORMES.iter().enumerate() {
                // La forme jouée lie des vues que le moteur a déjà posées juste : pas de décalage pour elle.
                if f == 0 && monde.decalage != 0 {
                    continue;
                }
                let lues = banc.passer(monde, p, f);
                let faux: Vec<usize> = (0..lues.len()).filter(|&k| lues[k] != voulues[k]).collect();
                let montre: Vec<String> =
                    faux.iter().take(6).map(|&k| format!("mot {k} : {:08x} au lieu de {:08x}", lues[k], voulues[k])).collect();
                assert!(faux.is_empty(), "{h} {forme}, {nom} : {} mots faux, dont {montre:?}", faux.len());
                egaux[f] += 1;
            }
        }
    }
    println!(
        "égaux au bit au troisième calcul : {FORMES:?} {egaux:?} passages, {ecrits} mots écrits ; second programme : {coupes} \
         mondes au bord droit rendu, {} encore coupés",
        combien - entiers
    );
    Some(banc)
}

/// Sur la carte logicielle : avec les deux programmes simples, ou les vrais si elle sait un jour les vagues de 32.
#[test]
#[ignore = "HNH : demande HNH_OMBRES, le dossier des programmes"]
fn les_trois_formes_ecrivent_les_memes_mots() {
    drop(comparer(false, 48));
}

#[test]
#[ignore = "HNH : seul, sur la vraie carte ; demande HNH_OMBRES"]
fn les_trois_formes_ecrivent_les_memes_mots_sur_la_vraie_carte() {
    assert!(comparer(true, 96).is_some());
}

/// La vérification de Direct3D (barrières, états, vues, accès de la carte) n'a rien à redire à ce banc, sur la carte
/// logicielle, avec les deux programmes simples.
#[test]
#[ignore = "HNH : seul dans son programme, que la vérification de Direct3D prend en entier ; demande HNH_OMBRES"]
fn direct3d_ne_trouve_rien_a_redire() {
    // SAFETY: la couche de vérification, demandée avant toute carte.
    unsafe {
        let mut couche: Option<ID3D12Debug> = None;
        D3D12GetDebugInterface(&mut couche).unwrap();
        let couche = couche.unwrap();
        couche.EnableDebugLayer();
        couche.cast::<ID3D12Debug1>().unwrap().SetEnableGPUBasedValidation(true);
    }
    let banc = comparer(false, 8).expect("le dossier des programmes simples");
    let messages: ID3D12InfoQueue = banc.device.cast().unwrap();
    // SAFETY: chaque message est lu dans une mémoire de sa taille.
    let mut dits: Vec<String> = unsafe {
        (0..messages.GetNumStoredMessages())
            .filter_map(|i| {
                let mut octets = 0;
                messages.GetMessage(i, None, &mut octets).ok()?;
                let mut place = vec![0u64; octets.div_ceil(8)];
                let m = place.as_mut_ptr().cast::<D3D12_MESSAGE>();
                messages.GetMessage(i, Some(m), &mut octets).ok()?;
                let grave = [D3D12_MESSAGE_SEVERITY_CORRUPTION, D3D12_MESSAGE_SEVERITY_ERROR, D3D12_MESSAGE_SEVERITY_WARNING];
                let texte = std::slice::from_raw_parts((*m).pDescription, (*m).DescriptionByteLength.saturating_sub(1));
                grave.contains(&(*m).Severity).then(|| String::from_utf8_lossy(texte).into_owned())
            })
            .collect()
    };
    let combien = dits.len();
    dits.sort();
    dits.dedup();
    assert!(dits.is_empty(), "{combien} messages, dont {} différents :\n{}", dits.len(), dits.join("\n"));
    println!("vérification de Direct3D : aucun message");
}

/// Ce que chaque forme coûte à la carte, en microsecondes, tour à tour dans les deux sens, une fois la carte lancée.
#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos ; demande HNH_OMBRES"]
fn banc_des_trois_formes() {
    const ORDRE: [usize; 6] = [0, 2, 1, 1, 2, 0];
    let Some(mut banc) = Banc::neuf(true) else { return };
    for (ecran, genre, sorte) in [([1707, 960], 1, "au hasard"), ([1707, 960], 4, "par plages"), ([1707, 960], 0, "tous nuls"), ([2560, 1440], 1, "au hasard")] {
        let monde = Monde::neuf(ecran, genre, &mut Hasard(5));
        let place = banc.poser(&monde);
        banc.envoyer();
        let mut durees = vec![[Vec::<f64>::new(), Vec::new(), Vec::new()], [Vec::new(), Vec::new(), Vec::new()]];
        let releves = 2 * (PROGRAMMES.len() * ORDRE.len()) as u32;
        // SAFETY: tout vit jusqu'à la fin de l'essai, et la carte a fini avant chaque lecture.
        unsafe {
            let mut heures: Option<ID3D12QueryHeap> = None;
            let demande = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: releves, NodeMask: 0 };
            banc.device.CreateQueryHeap(&demande, &mut heures).unwrap();
            let heures = heures.unwrap();
            let lues = tampon(&banc.device, D3D12_HEAP_TYPE_READBACK, 8 * releves as usize);
            let mut l = std::ptr::null_mut();
            lues.Map(0, None, Some(&mut l)).unwrap();
            let tic = 1e6 / banc.file.GetTimestampFrequency().unwrap() as f64;
            let attendre = [D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, ..Default::default() }];
            for tour in 0..90 {
                banc.liste.ResourceBarrier(&[
                    passage(&place.entrees, D3D12_RESOURCE_STATE_COMMON, LUES),
                    passage(&place.sorties, D3D12_RESOURCE_STATE_COMMON, ECRITES),
                ]);
                let mut k = 0;
                for p in 0..PROGRAMMES.len() {
                    for f in ORDRE {
                        banc.liste.ResourceBarrier(&attendre);
                        banc.liste.EndQuery(&heures, D3D12_QUERY_TYPE_TIMESTAMP, k);
                        banc.lancer(&monde, &place, p, f);
                        banc.liste.ResourceBarrier(&attendre);
                        banc.liste.EndQuery(&heures, D3D12_QUERY_TYPE_TIMESTAMP, k + 1);
                        k += 2;
                    }
                }
                banc.liste.ResolveQueryData(&heures, D3D12_QUERY_TYPE_TIMESTAMP, 0, releves, &lues, 0);
                banc.envoyer();
                if tour < 30 {
                    continue;
                }
                let h: Vec<u64> = (0..releves as usize).map(|k| l.cast::<u64>().add(k).read_volatile()).collect();
                for (k, d) in h.chunks(2).enumerate() {
                    durees[k / ORDRE.len()][ORDRE[k % ORDRE.len()]].push(d[1].saturating_sub(d[0]) as f64 * tic);
                }
            }
        }
        let mut somme = [0.0; 3];
        for (p, h) in PROGRAMMES.iter().enumerate() {
            let dites: Vec<String> = FORMES
                .iter()
                .enumerate()
                .map(|(f, forme)| {
                    let d = &mut durees[p][f];
                    d.sort_by(f64::total_cmp);
                    somme[f] += d[d.len() / 2];
                    format!("{forme} {:.1} [{:.1} ; {:.1}]", d[d.len() / 2], d[d.len() / 10], d[d.len() * 9 / 10])
                })
                .collect();
            println!("{} x {}, mots {sorte}, {h} : {} microsecondes de carte (médianes de {})", ecran[0], ecran[1], dites.join(", "), durees[p][0].len());
        }
        println!("  les deux ensemble : promues {:.1}, réécrites {:.1} : {:.1} microsecondes de moins par passage", somme[0], somme[2], somme[0] - somme[2]);
    }
}

/// Le troisième calcul lui-même, sur un cas fait à la main.
/// Un groupe dont seul le premier carreau est hors de l'écran : pas dit au second programme, qui reçoit le monde sans ce
/// bord coupé ; un bord du bas coupé reste, il ne laisse aucun groupe dans ce cas.
#[test]
fn le_second_programme_ne_recoit_que_ce_qui_est_dit() {
    let mut m = Monde::neuf([2541, 515], 1, &mut Hasard(1));
    assert!(m.dit());
    m.bord = [2210.67, 278.1];
    // (2 048 = 12 rangées de 159 et 140 carreaux ; 16 × 140 = 2 240)
    assert!(!m.vivant(2048) && m.vivant(2067) && !m.dit());
    let second = m.du_second();
    assert_eq!((second.bord, second.dit()), ([2544.0, 278.1], true));
    m.bord = [2541.0, 278.1];
    assert_eq!(m.du_second().bord, m.bord);
}

#[test]
fn les_carreaux_vont_dans_les_listes_dites() {
    let mut m = Monde::neuf([64, 32], 0, &mut Hasard(1));
    assert_eq!((m.large, m.compte, m.groupes), (4, 8, 1));
    m.drapeaux = 3 << 22 | 1 << 18;
    m.mots = vec![1, 3, 1 | 1 << 15, 1 | 1 << 11 | 1 << 6, 2, 3 | 1 << 10 | 1 << 11 | 1 << 15, 1 | 1 << 10 | 1 << 15 | 1 << 11, 0];
    let dans = |m: &Monde| (0..8).map(|t| m.listes(t)).collect::<Vec<_>>();
    // Trois rayons : la classe 25, que le jeu ne range nulle part ; un de moins avec le bit 6 du mot.
    assert_eq!(dans(&m), [vec![1], vec![0], vec![7], vec![10, 24], vec![], vec![13], vec![17], vec![]]);
    // Le bit 7 borne à deux, et ajoute les bits 4 et 5 du mot.
    m.drapeaux = 1 << 7 | 1 << 22;
    (m.mots[0], m.mots[1]) = (1 | 1 << 4 | 1 << 5, 3 | 1 << 5);
    assert_eq!(dans(&m)[..3], [vec![1, 24], vec![0, 24], vec![7, 23]]);
    // Un bord coupé après deux colonnes et une ligne.
    m.bord = [32.0, 16.0];
    assert_eq!(dans(&m).iter().filter(|l| !l.is_empty()).count(), 2);
    let comptes = m.comptes();
    assert_eq!((comptes.len(), comptes[0][24], comptes[0][23]), (1, 2, 0));
    let voulues = m.voulues(1);
    assert_eq!(voulues[MOTS / 4 + m.debut(24) as usize + 1], 1 | (3 | 1 << 5) << 16);
}
