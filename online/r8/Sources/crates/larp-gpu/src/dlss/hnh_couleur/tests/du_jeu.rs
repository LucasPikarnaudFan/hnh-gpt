//! Les trois flammes de la partie du 27 décembre, rejouées sur une carte et comparées à la console.
//!
//! Rien du jeu n'est dans les sources : le dossier `HNH_FLAMMES` tient, pour chaque programme, sa traduction
//! (`<empreinte>.dxil`), ses cas (`<empreinte>.cas`, écrits par `cas.py`), et un programme de sommets à nous
//! (`sommet.dxil`). Un cas est un petit monde entier : les tampons, la couleur de chaque texture (la même partout, donc sans
//! filtrage à discuter), les entrées du point ; et ce qu'en écrit le TEXTE DE LA CONSOLE, exécuté tel quel hors de toute carte.
//!
//! Trois sortes de données, toutes inventées : ordinaires (de la taille de celles du jeu), fortes (jusqu'à 1e20), cassées
//! (infinis, « pas un nombre », négatifs). Un écart que notre traduction fait aussi hors de la carte lui est attribué ; les
//! autres sont à la carte, ou à la façon dont son pilote compile. L'avis est « BON » quand, avec les données ordinaires, la
//! carte n'en ajoute aucun et ne perd jamais le rouge.

use std::collections::HashMap;
use std::path::Path;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;

use super::debordement::{decimal, octets, range};
use super::*;

const PROGRAMMES: [&str; 3] = ["6a17862db2c70793", "9bd8ee867331df96", "ef8d349e75ba18d5"];
const DONNEES: [&str; 3] = ["ordinaires", "fortes", "cassées"];
const MARQUE: [u32; 2] = [0x464e_4e48, 2];
/// La place d'un tampon, en octets, et l'image dessinée, en points.
const TAMPON: usize = 65_536;
const IMAGE: u32 = 16;
/// Ce qui reste dans l'image quand le programme jette le point.
const VIDE: f32 = -12_288.0;
const FORMATS: [DXGI_FORMAT; 2] = [
    DXGI_FORMAT_R32G32B32A32_FLOAT,
    DXGI_FORMAT_R16G16B16A16_FLOAT,
];
/// Les vues de tampon dans un cas ; au-delà, les images : leur forme, + 16 en nombres entiers, + 32 pour une comparaison.
const BRUT: u32 = 1;
const DECIMAUX: u32 = 2;
const ENTIERS: u32 = 3;
const LIGNE: u32 = 4;
const PLAN: u32 = 5;
const COUCHES: u32 = 6;
const VOLUME: u32 = 7;
const CUBE: u32 = 8;

/// Les deux couleurs du point, à la suite : ce qu'il ajoute, ce qu'il laisse passer. Rien : le point est jeté.
type Couleurs = Option<[f32; 8]>;

struct Mots<'a>(std::slice::Iter<'a, u32>);

impl Mots<'_> {
    fn un(&mut self) -> u32 {
        *self.0.next().expect("fichier des cas coupé")
    }

    fn des<const N: usize>(&mut self) -> [u32; N] {
        std::array::from_fn(|_| self.un())
    }

    fn liste(&mut self) -> Vec<u32> {
        let combien = self.un();
        (0..combien).map(|_| self.un()).collect()
    }

    fn couleurs(&mut self) -> Couleurs {
        let jete = self.un() != 0;
        let c = self.des::<8>().map(f32::from_bits);
        (!jete).then_some(c)
    }
}

struct Cas {
    graine: u32,
    donnees: usize,
    console: Couleurs,
    /// Notre traduction, exécutée hors de toute carte.
    traduction: Couleurs,
    entrees: [u32; 48],
    appel: [u32; 16],
    tampons: Vec<Vec<u32>>,
    racines: Vec<u32>,
    /// La place dans le tas, la sorte, et le tampon ou la couleur.
    vues: Vec<[u32; 3]>,
}

struct Fiche {
    tas: u32,
    table: u32,
    base: u32,
    cote: u32,
    couches: u32,
    palette: Vec<[u32; 4]>,
    /// Les échantillonneurs de la signature, et ceux qui comparent, un bit chacun.
    echantillonneurs: u32,
    comparent: u32,
    /// Constantes (0) ou tampon (1), et le registre.
    racines: Vec<[u32; 2]>,
    /// Les vues de la table `t0…`.
    vues: u32,
    cas: Vec<Cas>,
}

impl Fiche {
    fn lire(mots: &[u32]) -> Self {
        let mut m = Mots(mots.iter());
        assert_eq!(
            m.des::<2>(),
            MARQUE,
            "pas un fichier de cas de cette version"
        );
        let [tas, table, base, cote, couches, couleurs] = m.des();
        let palette = (0..couleurs).map(|_| m.des()).collect();
        let [echantillonneurs, comparent, racines] = m.des();
        let racines: Vec<[u32; 2]> = (0..racines).map(|_| m.des()).collect();
        let [vues, cas] = m.des();
        let cas = (0..cas)
            .map(|_| {
                let fin = m.un() as usize;
                let avant = m.0.len();
                let [graine, donnees] = m.des();
                let (console, traduction) = (m.couleurs(), m.couleurs());
                let (entrees, appel) = (m.des(), m.des());
                let tampons = m.un();
                let tampons: Vec<Vec<u32>> = (0..tampons).map(|_| m.liste()).collect();
                let liees = racines.iter().map(|_| m.un()).collect();
                let des_vues = m.un();
                let des_vues = (0..des_vues).map(|_| m.des()).collect();
                assert_eq!(avant - m.0.len(), fin, "cas {graine} mal rangé");
                assert!(tampons.iter().all(|t| 4 * t.len() <= TAMPON));
                Cas {
                    graine,
                    donnees: donnees as usize,
                    console,
                    traduction,
                    entrees,
                    appel,
                    tampons,
                    racines: liees,
                    vues: des_vues,
                }
            })
            .collect();
        assert_eq!(m.0.len(), 0, "des mots de trop au bout du fichier des cas");
        Self {
            tas,
            table,
            base,
            cote,
            couches,
            palette,
            echantillonneurs,
            comparent,
            racines,
            vues,
            cas,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Avis {
    Bon,
    /// La carte fait ce que fait notre traduction hors d'elle : la faute est dans la traduction.
    Traduction,
    Carte,
}

/// À 0,2 % près, 0,002 au-dessous de 1, une fois rangés sur 16 bits comme sur la console.
fn pareils(a: f32, b: f32) -> bool {
    let [a, b] = [a, b].map(|v| range(v, 10, true));
    a == b
        || a.is_nan() && b.is_nan()
        || (a - b).abs() <= 0.002 * a.abs().max(b.abs()).clamp(1.0, f32::MAX)
}

fn memes(a: Couleurs, b: Couleurs) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.iter().zip(b).all(|(&a, b)| pareils(a, b)),
        (a, b) => a.is_none() && b.is_none(),
    }
}

fn juger(console: Couleurs, traduction: Couleurs, lu: Couleurs) -> Avis {
    if memes(console, lu) {
        Avis::Bon
    } else if memes(traduction, lu) {
        Avis::Traduction
    } else {
        Avis::Carte
    }
}

/// Ce qui fait une flamme verte : le rouge est un nombre sur la console, et cassé ici quand le vert ne l'est pas (un rouge
/// cassé emporte aussi celui du fond) ; ou il y en a sur la console, et plus du tout ici, quand il reste du vert.
fn rouge_perdu(console: Couleurs, lu: Couleurs) -> bool {
    let (Some(c), Some(l)) = (console, lu) else {
        return false;
    };
    let casse = c[0].is_finite() && !l[0].is_finite() && l[1].is_finite();
    let eteint = c[0] > 0.002 && l[0] <= 0.0 && l[1] > 0.0;
    casse || eteint
}

#[derive(Default, Clone, Copy)]
struct Compte {
    cas: u32,
    bons: u32,
    de_la_traduction: u32,
    de_la_carte: u32,
    rouges_perdus: u32,
}

impl Compte {
    fn ajouter(&mut self, cas: &Cas, lu: Couleurs) -> Avis {
        let avis = juger(cas.console, cas.traduction, lu);
        self.cas += 1;
        *match avis {
            Avis::Bon => &mut self.bons,
            Avis::Traduction => &mut self.de_la_traduction,
            Avis::Carte => &mut self.de_la_carte,
        } += 1;
        self.rouges_perdus += u32::from(rouge_perdu(cas.console, lu));
        avis
    }

    /// La carte n'ajoute aucun écart, et le rouge ne se perd pas.
    fn bon(&self) -> bool {
        self.cas != 0 && self.de_la_carte == 0 && self.rouges_perdus == 0
    }

    fn dit(&self) -> String {
        let avis = match self {
            Self { cas: 0, .. } => "RIEN D'ESSAYÉ",
            _ if !self.bon() => "PAS BON",
            Self {
                de_la_traduction: 0,
                ..
            } => "BON",
            _ => "BON, sauf des écarts que la traduction fait déjà hors carte, sans perte de rouge",
        };
        format!(
            "{} cas, {} comme la console, {} écarts de la traduction, {} de la carte, rouge seul perdu {} fois : {avis}",
            self.cas, self.bons, self.de_la_traduction, self.de_la_carte, self.rouges_perdus,
        )
    }
}

fn dit(c: Couleurs) -> String {
    match c {
        None => "point jeté".to_owned(),
        Some(c) => c.map(|v| format!("{v:.4}")).join(" "),
    }
}

/// La carte, un programme, et de quoi lui donner un monde après l'autre.
struct Banc<'a> {
    essai: Essai,
    fiche: &'a Fiche,
    racine: ID3D12RootSignature,
    /// Par format de l'image.
    etats: [ID3D12PipelineState; 2],
    cibles: [[ID3D12Resource; 2]; 2],
    vues_cibles: ID3D12DescriptorHeap,
    vues: ID3D12DescriptorHeap,
    /// Les places du tas écrites pour le cas précédent.
    ecrites: Vec<u32>,
    montee: ID3D12Resource,
    haut: *mut u8,
    textures: HashMap<[u32; 2], ID3D12Resource>,
}

fn table_252(fiche: &Fiche) -> Vec<u32> {
    // Du numéro d'une vue pour le jeu à sa place dans le tas : tout droit.
    (0..TAMPON as u32 / 4)
        .map(|k| (fiche.base + k).min(fiche.tas - 1))
        .collect()
}

fn racine(device: &ID3D12Device, fiche: &Fiche) -> ID3D12RootSignature {
    let vue = |sorte, registre, espace| D3D12_ROOT_PARAMETER1 {
        ParameterType: sorte,
        Anonymous: D3D12_ROOT_PARAMETER1_0 {
            Descriptor: D3D12_ROOT_DESCRIPTOR1 {
                ShaderRegister: registre,
                RegisterSpace: espace,
                Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE,
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let plage = D3D12_DESCRIPTOR_RANGE1 {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: fiche.vues.max(1),
        BaseShaderRegister: 0,
        RegisterSpace: 2,
        Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DATA_VOLATILE
            | D3D12_DESCRIPTOR_RANGE_FLAG_DESCRIPTORS_VOLATILE,
        OffsetInDescriptorsFromTableStart: 0,
    };
    // Dans l'ordre : l'appel, la table des vues, t252, les sommets, puis ce que le programme lie lui-même.
    let mut parametres = vec![
        D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 16,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &plage,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        vue(D3D12_ROOT_PARAMETER_TYPE_SRV, 252, 1),
        vue(D3D12_ROOT_PARAMETER_TYPE_CBV, 0, 7),
    ];
    parametres.extend(fiche.racines.iter().map(|&[tampon, registre]| {
        let sorte = if tampon == 0 {
            D3D12_ROOT_PARAMETER_TYPE_CBV
        } else {
            D3D12_ROOT_PARAMETER_TYPE_SRV
        };
        vue(sorte, registre, 1)
    }));
    let fixes: Vec<D3D12_STATIC_SAMPLER_DESC> = (0..fiche.echantillonneurs)
        .map(|k| D3D12_STATIC_SAMPLER_DESC {
            Filter: if fiche.comparent >> k & 1 == 0 {
                D3D12_FILTER_MIN_MAG_MIP_POINT
            } else {
                D3D12_FILTER_COMPARISON_MIN_MAG_MIP_POINT
            },
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_LESS_EQUAL,
            MaxLOD: f32::MAX,
            ShaderRegister: k,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        })
        .collect();
    let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
        Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
        Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
            Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                NumParameters: parametres.len() as u32,
                pParameters: parametres.as_ptr(),
                NumStaticSamplers: fixes.len() as u32,
                pStaticSamplers: fixes.as_ptr(),
                Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
            },
        },
    };
    // SAFETY: la description montre des tableaux vivants.
    unsafe {
        let mut blob = None;
        D3D12SerializeVersionedRootSignature(&desc, &mut blob, None).unwrap();
        let blob = blob.unwrap();
        let code = std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize());
        device.CreateRootSignature(0, code).unwrap()
    }
}

fn vues(
    device: &ID3D12Device,
    sorte: D3D12_DESCRIPTOR_HEAP_TYPE,
    combien: u32,
    drapeaux: D3D12_DESCRIPTOR_HEAP_FLAGS,
) -> ID3D12DescriptorHeap {
    let desc = D3D12_DESCRIPTOR_HEAP_DESC {
        Type: sorte,
        NumDescriptors: combien,
        Flags: drapeaux,
        ..Default::default()
    };
    // SAFETY: une création simple.
    unsafe { device.CreateDescriptorHeap(&desc).unwrap() }
}

impl<'a> Banc<'a> {
    /// Rien si cette carte refuse le programme.
    fn neuf(fiche: &'a Fiche, sommet: &[u8], pixel: &[u8]) -> windows::core::Result<Self> {
        let essai = Essai::neuf([8, 8], &[[0; 4]; 64]);
        let device = essai.device.clone();
        let racine = racine(&device, fiche);
        let etat = |format| {
            let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
            formats[..2].fill(format);
            let mut melange = D3D12_BLEND_DESC::default();
            melange.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                // SAFETY: une signature vivante, empruntée le temps de l'appel.
                pRootSignature: unsafe { std::mem::transmute_copy(&racine) },
                VS: octets(sommet),
                PS: octets(pixel),
                BlendState: melange,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 2,
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                ..Default::default()
            };
            // SAFETY: une description entière, et ses programmes vivants.
            unsafe { device.CreateGraphicsPipelineState::<ID3D12PipelineState>(&desc) }
        };
        let etats = [etat(FORMATS[0])?, etat(FORMATS[1])?];
        let vues_cibles = vues(
            &device,
            D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            4,
            D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
        );
        let cibles = FORMATS.map(|format| {
            [(); 2].map(|()| {
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: u64::from(IMAGE),
                    Height: IMAGE,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                    ..Default::default()
                };
                let etat = D3D12_RESOURCE_STATE_RENDER_TARGET;
                let vide = D3D12_CLEAR_VALUE {
                    Format: format,
                    Anonymous: D3D12_CLEAR_VALUE_0 { Color: [VIDE; 4] },
                };
                let mut faite: Option<ID3D12Resource> = None;
                // SAFETY: une création simple.
                unsafe {
                    device
                        .CreateCommittedResource(
                            &tas(D3D12_HEAP_TYPE_DEFAULT),
                            D3D12_HEAP_FLAG_NONE,
                            &desc,
                            etat,
                            Some(&vide),
                            &mut faite,
                        )
                        .unwrap();
                }
                faite.unwrap()
            })
        });
        // Les tampons d'un cas, puis la table des vues et les entrées des sommets.
        let places = fiche.cas.iter().map(|c| c.tampons.len()).max().unwrap_or(0) + 2;
        let montee = de_processeur(&device, D3D12_HEAP_TYPE_UPLOAD, (places * TAMPON) as u64);
        let mut haut = std::ptr::null_mut();
        // SAFETY: un tampon du processeur, ouvert tant qu'il vit.
        unsafe { montee.Map(0, None, Some(&mut haut)).unwrap() };
        let sorte = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let mut banc = Self {
            vues: vues(
                &device,
                sorte,
                fiche.tas,
                D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            ),
            essai,
            fiche,
            racine,
            etats,
            cibles,
            vues_cibles,
            ecrites: (0..fiche.tas).collect(),
            montee,
            haut: haut.cast(),
            textures: HashMap::new(),
        };
        banc.vider();
        banc.ecrire(places - 2, &table_252(fiche));
        for (k, cible) in banc.cibles.iter().flatten().enumerate() {
            // SAFETY: une vue simple, dans son tas de quatre.
            unsafe { device.CreateRenderTargetView(cible, None, banc.vue_cible(k)) };
        }
        Ok(banc)
    }

    fn vue_cible(&self, k: usize) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        // SAFETY: deux questions simples.
        unsafe {
            let pas = self
                .essai
                .device
                .GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV)
                as usize;
            D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: self.vues_cibles.GetCPUDescriptorHandleForHeapStart().ptr + k * pas,
            }
        }
    }

    fn pas(&self) -> u32 {
        // SAFETY: une question simple.
        unsafe {
            self.essai
                .device
                .GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)
        }
    }

    /// Une vue du tas ; sans ressource, la carte y lit zéro.
    fn vue(
        &self,
        place: u32,
        ressource: Option<&ID3D12Resource>,
        desc: &D3D12_SHADER_RESOURCE_VIEW_DESC,
    ) {
        assert!(place < self.fiche.tas);
        // SAFETY: une place du tas, que la carte ne lit pas : elle a fini le cas précédent.
        unsafe {
            let debut = self.vues.GetCPUDescriptorHandleForHeapStart().ptr;
            let ici = D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: debut + (place * self.pas()) as usize,
            };
            self.essai
                .device
                .CreateShaderResourceView(ressource, Some(desc), ici);
        }
    }

    /// Les places du cas précédent ne montrent plus rien.
    fn vider(&mut self) {
        let rien = image_vue(PLAN, DXGI_FORMAT_R32G32B32A32_FLOAT);
        for place in std::mem::take(&mut self.ecrites) {
            self.vue(place, None, &rien);
        }
    }

    /// Met ces mots au début du tampon n° `k`, et des zéros après eux.
    fn ecrire(&self, k: usize, mots: &[u32]) {
        assert!(4 * mots.len() <= TAMPON);
        // SAFETY: le tampon n° `k` est dans la mémoire montée ; la carte a fini le cas précédent.
        unsafe {
            let ici = self.haut.add(k * TAMPON);
            std::ptr::copy_nonoverlapping(mots.as_ptr().cast(), ici, 4 * mots.len());
            std::ptr::write_bytes(ici.add(4 * mots.len()), 0, TAMPON - 4 * mots.len());
        }
    }

    fn adresse(&self, k: usize) -> u64 {
        // SAFETY: une question simple.
        unsafe { self.montee.GetGPUVirtualAddress() + (k * TAMPON) as u64 }
    }

    /// L'image d'une seule couleur, faite une fois ; montée dans la liste ouverte.
    fn texture(
        &mut self,
        sorte: u32,
        couleur: u32,
        montees: &mut Vec<ID3D12Resource>,
    ) -> ID3D12Resource {
        if let Some(faite) = self.textures.get(&[sorte, couleur]) {
            return faite.clone();
        }
        let (cote, couches) = (self.fiche.cote, self.fiche.couches);
        let mut mots = self.fiche.palette[couleur as usize];
        let (format, ligne) = if sorte & 32 != 0 {
            mots = [mots[0]; 4];
            (DXGI_FORMAT_R32_FLOAT, 4 * cote)
        } else {
            (
                if sorte & 16 != 0 {
                    DXGI_FORMAT_R32G32B32A32_UINT
                } else {
                    DXGI_FORMAT_R32G32B32A32_FLOAT
                },
                16 * cote,
            )
        };
        let ligne = ligne.next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        let (dimension, hauteur, profondeur) = match sorte & 15 {
            LIGNE => (D3D12_RESOURCE_DIMENSION_TEXTURE1D, 1, 1),
            PLAN => (D3D12_RESOURCE_DIMENSION_TEXTURE2D, cote, 1),
            COUCHES => (D3D12_RESOURCE_DIMENSION_TEXTURE2D, cote, couches),
            CUBE => (D3D12_RESOURCE_DIMENSION_TEXTURE2D, cote, 6),
            VOLUME => (D3D12_RESOURCE_DIMENSION_TEXTURE3D, cote, couches),
            autre => panic!("forme {autre}"),
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: dimension,
            Width: u64::from(cote),
            Height: hauteur,
            DepthOrArraySize: profondeur as u16,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };
        let volume = dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D;
        let [morceaux, epaisseur] = if volume {
            [1, profondeur]
        } else {
            [profondeur, 1]
        };
        let taille = (ligne * hauteur * epaisseur) as usize;
        let montee = de_processeur(&self.essai.device, D3D12_HEAP_TYPE_UPLOAD, taille as u64);
        let mut faite: Option<ID3D12Resource> = None;
        // SAFETY: le tampon monté fait la taille écrite ; il vit jusqu'à l'envoi, dans `montees`.
        unsafe {
            let device = &self.essai.device;
            let etat = D3D12_RESOURCE_STATE_COPY_DEST;
            device
                .CreateCommittedResource(
                    &tas(D3D12_HEAP_TYPE_DEFAULT),
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    etat,
                    None,
                    &mut faite,
                )
                .unwrap();
            let faite = faite.unwrap();
            let mut m = std::ptr::null_mut();
            montee.Map(0, None, Some(&mut m)).unwrap();
            for k in 0..taille / 16 {
                m.cast::<[u32; 4]>().add(k).write(mots);
            }
            let plan = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: format,
                    Width: cote,
                    Height: hauteur,
                    Depth: epaisseur,
                    RowPitch: ligne,
                },
            };
            for morceau in 0..morceaux {
                recopier_morceau(&self.essai.liste, [&faite, &montee], plan, morceau, true);
            }
            self.essai
                .liste
                .ResourceBarrier(&[transition(&faite, etat, LUE)]);
            montees.push(montee);
            self.textures.insert([sorte, couleur], faite.clone());
            faite
        }
    }

    /// Un cas, dessiné en nombres de 32 bits puis dans le format du jeu : les couleurs du point dans les deux.
    fn jouer(&mut self, cas: &Cas) -> [Couleurs; 2] {
        let fiche = self.fiche;
        self.vider();
        for (k, mots) in cas.tampons.iter().enumerate() {
            self.ecrire(k, mots);
        }
        let places = fiche.cas.iter().map(|c| c.tampons.len()).max().unwrap_or(0) + 2;
        self.ecrire(places - 1, &cas.entrees);
        let mut montees = Vec::new();
        for &[place, sorte, quoi] in &cas.vues {
            if matches!(sorte, BRUT | DECIMAUX | ENTIERS) {
                self.vue(place, Some(&self.montee), &tampon_vue(sorte, quoi));
            } else {
                let texture = self.texture(sorte, quoi, &mut montees);
                let format = match sorte >> 4 {
                    0 => DXGI_FORMAT_R32G32B32A32_FLOAT,
                    1 => DXGI_FORMAT_R32G32B32A32_UINT,
                    _ => DXGI_FORMAT_R32_FLOAT,
                };
                self.vue(place, Some(&texture), &image_vue(sorte & 15, format));
            }
            self.ecrites.push(place);
        }
        let [x, y] = [cas.entrees[0], cas.entrees[1]].map(|v| f32::from_bits(v) as u32);
        assert!(x < IMAGE && y < IMAGE);
        let mut descentes = Vec::new();
        for (f, format) in FORMATS.into_iter().enumerate() {
            let [couleur, reste] = [2 * f, 2 * f + 1].map(|k| self.vue_cible(k));
            let liste = &self.essai.liste;
            // SAFETY: une liste ouverte, des objets vivants ; les constantes ont la taille annoncée par la signature.
            unsafe {
                liste.SetDescriptorHeaps(&[Some(self.vues.clone())]);
                liste.SetGraphicsRootSignature(&self.racine);
                liste.SetGraphicsRoot32BitConstants(0, 16, cas.appel.as_ptr().cast(), 0);
                let debut = self.vues.GetGPUDescriptorHandleForHeapStart().ptr;
                let table = D3D12_GPU_DESCRIPTOR_HANDLE {
                    ptr: debut + u64::from(fiche.table * self.pas()),
                };
                liste.SetGraphicsRootDescriptorTable(1, table);
                liste.SetGraphicsRootShaderResourceView(2, self.adresse(places - 2));
                liste.SetGraphicsRootConstantBufferView(3, self.adresse(places - 1));
                for (k, (&[tampon, _], &liee)) in fiche.racines.iter().zip(&cas.racines).enumerate()
                {
                    let (k, ici) = (k as u32 + 4, self.adresse(liee as usize));
                    if tampon == 0 {
                        liste.SetGraphicsRootConstantBufferView(k, ici);
                    } else {
                        liste.SetGraphicsRootShaderResourceView(k, ici);
                    }
                }
                let deux = [couleur, reste];
                for vue in deux {
                    liste.ClearRenderTargetView(vue, &[VIDE; 4], None);
                }
                liste.OMSetRenderTargets(2, Some(deux.as_ptr()), false, None);
                let bords = [IMAGE as f32; 2];
                liste.RSSetViewports(&[D3D12_VIEWPORT {
                    Width: bords[0],
                    Height: bords[1],
                    MaxDepth: 1.0,
                    ..Default::default()
                }]);
                let point = [x, y].map(|v| v as i32);
                liste.RSSetScissorRects(&[RECT {
                    left: point[0],
                    top: point[1],
                    right: point[0] + 1,
                    bottom: point[1] + 1,
                }]);
                liste.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                liste.SetPipelineState(&self.etats[f]);
                liste.DrawInstanced(3, 1, 0, 0);
            }
            let ligne = (IMAGE * if f == 0 { 16 } else { 8 })
                .next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
            let plan = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: format,
                    Width: IMAGE,
                    Height: IMAGE,
                    Depth: 1,
                    RowPitch: ligne,
                },
            };
            for cible in &self.cibles[f] {
                let descente = de_processeur(
                    &self.essai.device,
                    D3D12_HEAP_TYPE_READBACK,
                    u64::from(ligne * IMAGE),
                );
                let (peinte, copiee) = (
                    D3D12_RESOURCE_STATE_RENDER_TARGET,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                );
                // SAFETY: une liste ouverte et des ressources vivantes.
                unsafe {
                    liste.ResourceBarrier(&[transition(cible, peinte, copiee)]);
                    recopier(liste, &descente, cible, plan, false);
                    liste.ResourceBarrier(&[transition(cible, copiee, peinte)]);
                }
                descentes.push((
                    descente,
                    (y * ligne) as usize + x as usize * if f == 0 { 16 } else { 8 },
                ));
            }
        }
        self.essai.envoyer();
        drop(montees);
        let lus: Vec<[f32; 4]> = descentes
            .iter()
            .enumerate()
            .map(|(k, (descente, octet))| {
                let mut d = std::ptr::null_mut();
                // SAFETY: la carte a fini d'écrire ; le point est dans l'image relue.
                unsafe {
                    descente.Map(0, None, Some(&mut d)).unwrap();
                    let ici = d.cast::<u8>().add(*octet);
                    if k < 2 {
                        ici.cast::<[f32; 4]>().read()
                    } else {
                        ici.cast::<[u16; 4]>().read().map(de_demi)
                    }
                }
            })
            .collect();
        [0, 2].map(|k| {
            let huit: [f32; 8] = std::array::from_fn(|c| lus[k + c / 4][c % 4]);
            (huit != [VIDE; 8]).then_some(huit)
        })
    }
}

fn de_demi(h: u16) -> f32 {
    let v = decimal(u32::from(h & 0x7fff), 10);
    if h & 0x8000 == 0 { v } else { -v }
}

/// Un morceau d'une image (une couche, une face, ou tout un volume), monté d'un tampon ou descendu dans un tampon.
fn recopier_morceau(
    liste: &ID3D12GraphicsCommandList,
    [image, tampon]: [&ID3D12Resource; 2],
    plan: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    morceau: u32,
    monter: bool,
) {
    let image = D3D12_TEXTURE_COPY_LOCATION {
        pResource: ManuallyDrop::new(Some(image.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            SubresourceIndex: morceau,
        },
    };
    let tampon = D3D12_TEXTURE_COPY_LOCATION {
        pResource: ManuallyDrop::new(Some(tampon.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: plan,
        },
    };
    let (vers, de) = if monter {
        (&image, &tampon)
    } else {
        (&tampon, &image)
    };
    // SAFETY: une liste ouverte, des ressources vivantes jusqu'à la fin de l'essai.
    unsafe { liste.CopyTextureRegion(vers, 0, 0, 0, de, None) };
    drop(ManuallyDrop::into_inner(image.pResource));
    drop(ManuallyDrop::into_inner(tampon.pResource));
}

fn tampon_vue(sorte: u32, k: u32) -> D3D12_SHADER_RESOURCE_VIEW_DESC {
    let (format, octets, drapeaux) = match sorte {
        BRUT => (DXGI_FORMAT_R32_TYPELESS, 4, D3D12_BUFFER_SRV_FLAG_RAW),
        DECIMAUX => (
            DXGI_FORMAT_R32G32B32A32_FLOAT,
            16,
            D3D12_BUFFER_SRV_FLAG_NONE,
        ),
        _ => (
            DXGI_FORMAT_R32G32B32A32_UINT,
            16,
            D3D12_BUFFER_SRV_FLAG_NONE,
        ),
    };
    let elements = TAMPON as u32 / octets;
    D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV {
                FirstElement: u64::from(k * elements),
                NumElements: elements,
                StructureByteStride: 0,
                Flags: drapeaux,
            },
        },
    }
}

fn image_vue(forme: u32, format: DXGI_FORMAT) -> D3D12_SHADER_RESOURCE_VIEW_DESC {
    let (dimension, vue) = match forme {
        LIGNE => (
            D3D12_SRV_DIMENSION_TEXTURE1D,
            D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture1D: D3D12_TEX1D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        ),
        PLAN => (
            D3D12_SRV_DIMENSION_TEXTURE2D,
            D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        ),
        COUCHES => (
            D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
            D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                    MipLevels: 1,
                    ArraySize: u32::MAX,
                    ..Default::default()
                },
            },
        ),
        VOLUME => (
            D3D12_SRV_DIMENSION_TEXTURE3D,
            D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture3D: D3D12_TEX3D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        ),
        CUBE => (
            D3D12_SRV_DIMENSION_TEXTURECUBE,
            D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                TextureCube: D3D12_TEXCUBE_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        ),
        autre => panic!("forme {autre}"),
    };
    D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: format,
        ViewDimension: dimension,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: vue,
    }
}

/// Un fichier du dossier `HNH_FLAMMES`.
fn fichier(nom: &str) -> Vec<u8> {
    let Some(dossier) = std::env::var_os("HNH_FLAMMES") else {
        panic!("RIEN D'ESSAYÉ : HNH_FLAMMES n'est pas dit (le dossier où cas.py écrit)");
    };
    std::fs::read(Path::new(&dossier).join(nom)).unwrap_or_else(|e| panic!("{nom} : {e}"))
}

fn fiche(programme: &str) -> Fiche {
    let mots: Vec<u32> = fichier(&format!("{programme}.cas"))
        .chunks_exact(4)
        .map(|o| u32::from_le_bytes([o[0], o[1], o[2], o[3]]))
        .collect();
    Fiche::lire(&mots)
}

/// Rejoue tous les cas des trois programmes et dit l'avis : faux si la carte refuse un programme, ou si elle s'écarte ou perd le
/// rouge avec une donnée ordinaire.
fn rejouer() -> bool {
    let sommet = fichier("sommet.dxil");
    let (mut total, mut refuses) = ([Compte::default(); 3], 0);
    for h in PROGRAMMES {
        let fiche = fiche(h);
        let mut banc = match Banc::neuf(&fiche, &sommet, &fichier(&format!("{h}.dxil"))) {
            Ok(banc) => banc,
            Err(e) => {
                println!("{h} : cette carte refuse le programme : {e}");
                refuses += 1;
                continue;
            }
        };
        let (mut comptes, mut ranges, mut dites) =
            ([Compte::default(); 3], [Compte::default(); 3], [0; 3]);
        for cas in &fiche.cas {
            let [entier, range] = banc.jouer(cas);
            let avis = comptes[cas.donnees].ajouter(cas, entier);
            total[cas.donnees].ajouter(cas, entier);
            ranges[cas.donnees].ajouter(cas, range);
            dites[cas.donnees] += u32::from(avis != Avis::Bon);
            if avis != Avis::Bon && dites[cas.donnees] <= 3 {
                println!(
                    "  {h}, cas {} ({}), {avis:?} :",
                    cas.graine, DONNEES[cas.donnees]
                );
                for (qui, c) in [
                    ("console", cas.console),
                    ("carte", entier),
                    ("traduction hors carte", cas.traduction),
                ] {
                    println!("    {qui:<22} {}", dit(c));
                }
            }
        }
        for (k, donnees) in DONNEES.iter().enumerate() {
            println!("{h}, données {donnees} : {}", comptes[k].dit());
            println!(
                "{h}, données {donnees}, rangées en RGBA16F : {}",
                ranges[k].dit()
            );
        }
    }
    for (compte, donnees) in total.iter().zip(DONNEES) {
        println!("ENSEMBLE, données {donnees} : {}", compte.dit());
    }
    let [ordinaires, fortes, cassees] = total;
    let bon = refuses == 0 && ordinaires.bon();
    println!(
        "AVIS : {}",
        match (refuses, ordinaires.rouges_perdus, bon) {
            (1.., ..) => "PAS JUGÉ EN ENTIER, la carte refuse un programme",
            (_, 1.., _) =>
                "PAS BON, la carte perd le rouge de ces flammes avec des données ordinaires : elles sont vertes",
            (_, _, false) =>
                "PAS BON, la carte s'écarte de la console avec des données ordinaires, sans perdre le rouge",
            _ =>
                "BON, la carte rend ces trois flammes comme la console avec des données ordinaires",
        }
    );
    let perdus = fortes.rouges_perdus + cassees.rouges_perdus;
    println!(
        "POUR SAVOIR : avec des données extrêmes, le rouge seul se perd {perdus} fois sur {}, et la carte ajoute {} écarts",
        fortes.cas + cassees.cas,
        fortes.de_la_carte + cassees.de_la_carte,
    );
    bon
}

/// Le banc lui-même, sur la carte logicielle : ce qu'elle rend ne dit rien du pilote de la vraie.
#[test]
#[ignore = "HNH : demande HNH_FLAMMES, le dossier des programmes et de leurs cas"]
fn les_flammes_du_jeu_sur_la_carte_logicielle() {
    assert!(rejouer(), "voir l'avis au-dessus");
}

/// Direct3D ne trouve rien à redire à ces dessins, sur la carte logicielle : à passer avant la vraie.
#[test]
#[ignore = "HNH : seul dans son programme, que la vérification de Direct3D prend en entier ; demande HNH_FLAMMES"]
fn direct3d_ne_trouve_rien_a_redire_aux_flammes_du_jeu() {
    verifier(false);
    let sommet = fichier("sommet.dxil");
    for h in PROGRAMMES {
        let fiche = fiche(h);
        let mut banc = Banc::neuf(&fiche, &sommet, &fichier(&format!("{h}.dxil"))).unwrap();
        for cas in fiche.cas.iter().step_by(6) {
            banc.jouer(cas);
        }
        let dits = reproches(&banc.essai.device);
        assert!(
            dits.is_empty(),
            "{h}, {} messages :\n{}",
            dits.len(),
            dits.join("\n")
        );
        println!("{h} : aucun message");
    }
}

/// Un seul périphérique à la fois, un point par dessin. À lancer avec `--nocapture`.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, PC au repos ; demande HNH_FLAMMES"]
fn les_flammes_du_jeu_sont_celles_de_la_console() {
    VRAIE.set(true);
    assert!(rejouer(), "PAS BON : voir l'avis au-dessus");
}

#[test]
fn un_cas_se_lit_et_se_juge() {
    let c = |v: [f32; 8]| v.map(f32::to_bits);
    let (flamme, sans_rouge) = (
        [8.0, 3.0, 0.5, 0.0, 0.25, 0.25, 0.25, 1.0],
        [f32::NAN, 3.0, 0.5, 0.0, 0.25, 0.25, 0.25, 1.0],
    );
    let mut cas = vec![47, 2, 0];
    cas.extend(c(flamme));
    cas.push(0);
    cas.extend(c(sans_rouge));
    cas.extend(0..48);
    cas.extend(100..116);
    // Deux tampons, deux liaisons, une vue.
    cas.extend([2, 3, 7, 8, 9, 0, 1, 0, 1, 5, PLAN, 1]);
    let mut mots = MARQUE.to_vec();
    mots.extend([
        64,
        32,
        8,
        32,
        4,
        2,
        1,
        2,
        3,
        4,
        5,
        6,
        7,
        8,
        1,
        0,
        2,
        0,
        128,
        1,
        129,
        6,
        1,
        cas.len() as u32,
    ]);
    mots.extend(&cas);
    let fiche = Fiche::lire(&mots);
    assert_eq!(
        (fiche.palette[1], &fiche.racines[..], fiche.vues),
        ([5, 6, 7, 8], &[[0, 128], [1, 129]][..], 6)
    );
    let lu = &fiche.cas[0];
    assert_eq!(
        (lu.graine, lu.donnees, lu.entrees[47], lu.appel[15]),
        (47, 2, 47, 115)
    );
    assert_eq!(
        (&lu.tampons[0][..], lu.tampons[1].len()),
        (&[7, 8, 9][..], 0)
    );
    assert_eq!(
        (&lu.racines[..], &lu.vues[..]),
        (&[1, 0][..], &[[5, PLAN, 1]][..])
    );
    // La console a du rouge. La carte aussi : bon ; elle le casse comme notre traduction : à elle ; autrement : à la carte.
    let jugee = |v: [f32; 8]| juger(lu.console, lu.traduction, Some(v));
    let presque = [8.004, 3.001, 0.5, 0.0, 0.25, 0.25, 0.25, 1.0];
    let nul = [0.0, 3.0, 0.5, 0.0, 0.25, 0.25, 0.25, 1.0];
    assert_eq!((jugee(flamme), jugee(presque)), (Avis::Bon, Avis::Bon));
    assert_eq!(
        (jugee(sans_rouge), jugee(nul)),
        (Avis::Traduction, Avis::Carte)
    );
    assert_eq!(juger(lu.console, lu.traduction, None), Avis::Carte);
    assert_eq!(juger(None, None, None), Avis::Bon);
    let perdu = |v: [f32; 8]| rouge_perdu(lu.console, Some(v));
    assert!(perdu(sans_rouge) && perdu(nul) && !perdu(flamme) && !rouge_perdu(None, Some(nul)));
    // Un point noir sur la console, cassé ici : le rouge du fond s'en va aussi. Tout cassé, ou cassé des deux côtés : pas du vert.
    assert!(rouge_perdu(Some([0.0; 8]), Some(sans_rouge)));
    assert!(!perdu([f32::NAN; 8]) && !rouge_perdu(Some(sans_rouge), Some(sans_rouge)));
    let mut compte = Compte::default();
    assert!(!compte.bon() && compte.dit().ends_with("RIEN D'ESSAYÉ"));
    compte.ajouter(lu, Some(presque));
    assert!(compte.bon() && compte.dit().ends_with(" : BON"));
    compte.ajouter(lu, Some(sans_rouge));
    assert_eq!(
        compte.dit(),
        "2 cas, 1 comme la console, 1 écarts de la traduction, 0 de la carte, rouge seul perdu 1 fois : PAS BON"
    );
    // Un écart de la traduction, sans perte de rouge : connu, il ne dit rien de mal de la carte.
    let mut connu = Compte::default();
    let ailleurs = Cas {
        traduction: None,
        ..fiche.cas.into_iter().next().unwrap()
    };
    connu.ajouter(&ailleurs, None);
    assert!(
        connu.bon()
            && connu
                .dit()
                .contains(" 1 écarts de la traduction, 0 de la carte, ")
            && connu.dit().contains(" : BON, sauf ")
    );
    assert_eq!(
        [de_demi(0x3c00), de_demi(0xc000), de_demi(0x7bff)],
        [1.0, -2.0, 65504.0]
    );
}
