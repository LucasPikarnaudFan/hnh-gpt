//! HNH : la couleur donnée au DLSS, sans valeur cassée (`LARP_HNH_COULEUR_SAINE=1` ; éteint par défaut).
//!
//! Une flamme est le point le plus rouge et le plus lumineux de l'image. Que son rouge devienne « pas un nombre », et la
//! recomposition finale du jeu, qui rend `max(0, x)`, en fait un zéro : il reste le vert et le bleu, la flamme est verte. Ici la
//! couleur passe par une copie avant le DLSS : un infini y devient la plus grande valeur du format, un « pas un nombre » le plus
//! grand des canaux valides du point, un infini négatif zéro. Tout le reste est copié tel quel.
//!
//! Le calcul compte aussi ce qu'il voit : valeurs cassées par canal, canaux au plafond, points d'un vert franc par force, avec un
//! exemple de chaque sorte. La ligne du journal dit ainsi si une flamme verte l'est déjà AVANT le DLSS (son programme, sa
//! texture), ou si c'est une valeur cassée qui la rend verte après.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::barriers::{record_textures, srv_to_uav_around};
use crate::host::{HostList, transition};
use crate::hostmem::{Pool, committed};

mod carres;
pub(crate) mod flammes;
pub(crate) mod suivie;

const SOURCE: &str = r#"
#ifdef SUIVRE
#define RS "RootConstants(num32BitConstants = 3, b0), DescriptorTable(SRV(t0), UAV(u0), UAV(u1)), UAV(u2)"
cbuffer Taille : register(b0) { uint largeur; uint hauteur; uint image; };
RWByteAddressBuffer suivis : register(u2);
#else
#define RS "RootConstants(num32BitConstants = 2, b0), DescriptorTable(SRV(t0), UAV(u0), UAV(u1))"
cbuffer Taille : register(b0) { uint largeur; uint hauteur; };
#endif
Texture2D<float4> couleur : register(t0);
RWTexture2D<float4> propre : register(u0);
RWByteAddressBuffer comptes : register(u1);

void compter(uint ou, uint3 quoi) {
    uint avant;
    if (quoi.x != 0) comptes.InterlockedAdd(ou, 1, avant);
    if (quoi.y != 0) comptes.InterlockedAdd(ou + 4, 1, avant);
    if (quoi.z != 0) comptes.InterlockedAdd(ou + 8, 1, avant);
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= largeur || id.y >= hauteur) return;
#ifdef SUIVRE
    if (all(id.xy == 0)) suivis.Store(0, image);
#endif
    float4 c = couleur.Load(int3(id.xy, 0));
    // Par les bits : le compilateur retire les questions « est-ce un nombre ? » posees aux decimales.
    uint4 b = asuint(c);
    uint4 e = b & 0x7fffffffu;
    uint4 faux = e > 0x7f800000u;
    uint4 infini = e == 0x7f800000u;
    uint4 casse = faux | infini;
    float3 v = asfloat(casse.xyz != 0 ? uint3(0, 0, 0) : b.xyz);
    float3 r = v;
    float a = casse.w != 0 ? 1.0 : c.w;
    uint n;
    if (any(casse)) {
        float3 borne = (b.xyz >> 31) != 0 ? float3(0.0, 0.0, 0.0) : float3(65504.0, 65504.0, 65504.0);
        r = infini.xyz != 0 ? borne : r;
        float haut = max(max(r.x, r.y), max(r.z, 0.0));
        r = faux.xyz != 0 ? float3(haut, haut, haut) : r;
        compter(0, faux.xyz);
        compter(12, infini.xyz);
        if (casse.w != 0) comptes.InterlockedAdd(36, 1, n);
        comptes.InterlockedAdd(40, 1, n);
        comptes.Store4(128 + 16 * (n & 7), uint4(id.x | id.y << 16, b.xyz));
    } else {
        uint3 plafond = v >= 60000.0;
        if (any(plafond)) compter(24, plafond);
        if (v.y > 0.0625 && v.y > 2.0 * max(v.x, v.z)) {
            uint k = (uint)clamp((int)(b.y >> 23) - 123, 0, 15);
            comptes.InterlockedAdd(44, 1, n);
            comptes.InterlockedAdd(64 + 4 * k, 1, n);
            comptes.Store4(256 + 16 * k, uint4(id.x | id.y << 16, b.xyz));
#ifdef SUIVRE
            // Une flamme sans rouge, mais avec celui du fond derriere elle ; tres sombre, elle n'a pas non plus de bleu.
            if (v.y >= 1.0 && v.x <= 0.002 * v.y && v.z <= 0.35 * v.y) {
#else
            // Une flamme sans rouge : le bleu entre un cinq-centieme et un tiers du vert.
            if (v.x <= 0.00005 && v.z >= 0.002 * v.y && v.z <= 0.35 * v.y) {
#endif
                comptes.InterlockedAdd(48, 1, n);
                comptes.Store4(512 + 16 * (n % 3), uint4(id.x | id.y << 16, b.xyz));
            }
        }
#ifdef SUIVRE
        // Un point orange vif : une flamme, une braise, un phare. Un exemple par force, de 4 en 4 ; le dernier est au plafond.
        if (v.x >= 4.0 && v.y >= 1.0 && v.x > 1.2 * v.y && v.y > 0.08 * v.x && v.z < 0.6 * v.y) {
            uint m = 64 + 96 * (v.x >= 60000.0 ? 7 : min(((b.x >> 23) - 129) >> 1, 6));
            comptes.InterlockedAdd(52, 1, n);
            suivis.Store(m, image);
            suivis.Store4(m + 16, uint4(id.x | id.y << 16, b.xyz));
        }
#endif
    }
    propre[id.xy] = float4(r, a);
}
"#;

/// Les comptes, en mots de 32 bits : 0 à 2 « pas un nombre » (rouge, vert, bleu), 3 à 5 infinis, 6 à 8 au plafond, 9 alpha
/// cassé, 10 points touchés, 11 points d'un vert franc, 12 flammes sans rouge ; 16 à 31 les verts francs par puissance de deux
/// de leur vert, de moins de 2^-3 à 2^11 et plus ; puis des exemples (place, rouge, vert, bleu) : 8 cassés, un par force de
/// vert, et 3 flammes sans rouge. 13 : les points orange vif ([`suivie`]) ; 14, et à partir de 144 : les carrés ([`carres`]).
const MOTS: usize = 192;
const OCTETS: u64 = 4 * MOTS as u64;
const FORCES: usize = 16;
const CASSES_COMPTE: usize = 10;
const SANS_ROUGE: usize = 12;
const ORANGES: usize = 13;
const CASSES: usize = 32;
const VERTS: usize = 64;
const EXEMPLES_SANS_ROUGE: usize = 128;
/// Les copies des comptes en route vers le processeur : une par passage, relue sept passages plus tard.
const RELEVES: usize = 8;
/// Les jeux de trois vues : un par passage que la carte n'a pas fini.
const PLACES: usize = 16;
const VUES: usize = 3;

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;

fn voulu() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_COULEUR_SAINE").is_ok_and(|v| v.trim() == "1"))
}

struct Outils {
    racine: ID3D12RootSignature,
    programme: ID3D12PipelineState,
    /// Le calcul des carrés, et ce qui suit le feu : rien quand leur interrupteur est éteint.
    carres: Option<ID3D12PipelineState>,
    suivie: Option<suivie::Suivie>,
    /// Les mesures demandées qui n'ont pas pu se faire : leur réglage, et pourquoi.
    ratees: Vec<String>,
    vues: ID3D12DescriptorHeap,
    pas: usize,
    jetons: [Arc<()>; PLACES],
    place: usize,
    comptes: ID3D12Resource,
    releves: ID3D12Resource,
    lus: *const u32,
    propre: Option<([u32; 2], ID3D12Resource)>,
    passages: u64,
    /// L'image du jeu de chaque relevé, pour savoir quoi en nommer ([`flammes`]).
    images: [u64; RELEVES],
}

// SAFETY: des objets D3D12 sans fil attitré et une carte de mémoire à nous, sous le verrou d'[`OUTILS`].
unsafe impl Send for Outils {}

static OUTILS: Mutex<Option<Result<Outils, String>>> = Mutex::new(None);

/// Ce que le processeur a lu : les derniers comptes, qui ne font que monter, et ceux de la dernière ligne du journal.
struct Lus {
    mots: [u32; MOTS],
    dits: [u32; VERTS],
    passages: u64,
}

static LUS: Mutex<Lus> = Mutex::new(Lus { mots: [0; MOTS], dits: [0; VERTS], passages: 0 });

fn tas(sorte: D3D12_HEAP_TYPE) -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() }
}

pub(crate) fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64) -> windows::core::Result<ID3D12Resource> {
    let (etat, drapeaux) = if sorte == D3D12_HEAP_TYPE_READBACK {
        (D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_FLAG_NONE)
    } else {
        (D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
    };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe {
        device.CreateCommittedResource(
            &tas(sorte),
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: octets,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: drapeaux,
                ..Default::default()
            },
            etat,
            None,
            &mut fait,
        )?;
    }
    fait.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

/// L'image propre, dans la disposition que lisent les programmes. Elle naît dans une disposition, pas dans un état : seules
/// les attentes nouvelles la touchent ([`record_textures`]), et Direct3D défend de mélanger les deux hors de l'état commun.
fn image(device: &ID3D12Device, [largeur, hauteur]: [u32; 2]) -> windows::core::Result<ID3D12Resource> {
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe {
        device.cast::<ID3D12Device10>()?.CreateCommittedResource3(
            &tas(D3D12_HEAP_TYPE_DEFAULT),
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC1 {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(largeur),
                Height: hauteur,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            },
            D3D12_BARRIER_LAYOUT_SHADER_RESOURCE,
            None,
            None,
            None,
            &mut fait,
        )?;
    }
    fait.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

/// Le format décimal dans lequel lire la couleur du jeu ; rien pour une image d'une autre sorte.
fn lisible(d: &D3D12_RESOURCE_DESC) -> Option<DXGI_FORMAT> {
    if d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || d.SampleDesc.Count != 1 || d.DepthOrArraySize != 1 {
        return None;
    }
    match d.Format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS => Some(DXGI_FORMAT_R16G16B16A16_FLOAT),
        DXGI_FORMAT_R32G32B32A32_TYPELESS => Some(DXGI_FORMAT_R32G32B32A32_FLOAT),
        f @ (DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R32G32B32A32_FLOAT | DXGI_FORMAT_R11G11B10_FLOAT) => Some(f),
        _ => None,
    }
}

/// Un calcul et sa signature : celle que porte son programme, sauf si on lui en donne une.
fn calcul(
    device: &ID3D12Device,
    source: &str,
    racine: Option<&ID3D12RootSignature>,
) -> Result<(ID3D12RootSignature, ID3D12PipelineState), String> {
    let code = crate::host::compile(source, windows::core::s!("main"), windows::core::s!("cs_5_1"))
        .map_err(|e| format!("programme : {e}"))?;
    // SAFETY: des créations simples ; la signature vit pendant l'appel.
    unsafe {
        let racine: ID3D12RootSignature = match racine {
            Some(r) => r.clone(),
            None => device.CreateRootSignature(0, &code).map_err(|e| format!("signature : {e}"))?,
        };
        let fait = device
            .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&racine),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
            .map_err(|e| format!("calcul : {e}"))?;
        Ok((racine, fait))
    }
}

impl Outils {
    fn neufs(device: &ID3D12Device) -> Result<Self, String> {
        Self::avec(device, carres::voulu(), suivie::voulu())
    }

    fn avec(device: &ID3D12Device, carres: bool, suivre: bool) -> Result<Self, String> {
        Self::mesurant(device, carres.then_some(carres::SOURCE), suivre.then_some(suivie::SUIVRE))
    }

    /// Le garde-fou, puis les mesures demandées, par leur programme : celui des carrés, et ce que le suivi met devant celui du
    /// garde-fou. Une mesure qui ne se fait pas manque seule : le garde-fou est déjà là, et reste.
    fn mesurant(device: &ID3D12Device, carres: Option<&str>, suivre: Option<&str>) -> Result<Self, String> {
        let mut outils = Self::seul(device)?;
        if let Some(devant) = suivre {
            match calcul(device, &format!("{devant}{SOURCE}"), None).and_then(|c| Ok((c, suivie::Suivie::neuve(device)?))) {
                Ok(((racine, programme), suivie)) => {
                    (outils.racine, outils.programme, outils.suivie) = (racine, programme, Some(suivie));
                }
                Err(e) => outils.ratees.push(format!("LARP_HNH_FEU_SUIVI, {e}")),
            }
        }
        // Après le suivi, dont la signature remplace celle du garde-fou : les carrés passent avec elle.
        if let Some(source) = carres {
            match calcul(device, source, Some(&outils.racine)) {
                Ok((_, programme)) => outils.carres = Some(programme),
                Err(e) => outils.ratees.push(format!("LARP_HNH_CARRES, {e}")),
            }
        }
        Ok(outils)
    }

    fn seul(device: &ID3D12Device) -> Result<Self, String> {
        let (racine, programme) = calcul(device, SOURCE, None)?;
        // SAFETY: des créations simples.
        unsafe {
            let vues: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: (PLACES * VUES) as u32,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    ..Default::default()
                })
                .map_err(|e| format!("vues : {e}"))?;
            let pas = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let comptes = tampon(device, D3D12_HEAP_TYPE_DEFAULT, OCTETS).map_err(|e| format!("comptes : {e}"))?;
            let releves =
                tampon(device, D3D12_HEAP_TYPE_READBACK, OCTETS * RELEVES as u64).map_err(|e| format!("relevés : {e}"))?;
            let mut lus = std::ptr::null_mut();
            releves.Map(0, None, Some(&mut lus)).map_err(|e| format!("relevés fermés : {e}"))?;
            Ok(Self {
                racine,
                programme,
                carres: None,
                suivie: None,
                ratees: Vec::new(),
                vues,
                pas,
                jetons: std::array::from_fn(|_| Arc::new(())),
                place: 0,
                comptes,
                releves,
                lus: lus.cast(),
                propre: None,
                passages: 0,
                images: [0; RELEVES],
            })
        }
    }

    /// Un jeu de vues que la carte ne lit plus, et son jeton, que la liste garde jusqu'à ce qu'elle ait fini.
    fn place(&mut self) -> Option<(usize, Arc<()>)> {
        let ici = (1..=PLACES).map(|k| (self.place + k) % PLACES).find(|&k| Arc::strong_count(&self.jetons[k]) == 1)?;
        // Le jeton rendu par la liste, avant nos écritures dans les vues.
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        self.place = ici;
        Some((ici, self.jetons[ici].clone()))
    }

    /// L'image propre de cette taille, et si elle vient d'être faite ; la précédente est tenue par les listes qui la nomment.
    fn propre(&mut self, device: &ID3D12Device, taille: [u32; 2]) -> windows::core::Result<(ID3D12Resource, bool)> {
        if let Some((t, image)) = &self.propre
            && *t == taille
        {
            return Ok((image.clone(), false));
        }
        self.propre = None;
        let faite = image(device, taille)?;
        self.propre = Some((taille, faite.clone()));
        Ok((faite, true))
    }

    /// Enregistre le calcul et la copie des comptes. L'image propre est ensuite lisible par tous les programmes.
    fn enregistrer(
        &mut self,
        device: &ID3D12Device,
        liste: &ID3D12GraphicsCommandList,
        place: usize,
        [couleur, propre]: [&ID3D12Resource; 2],
        format: DXGI_FORMAT,
        rendu: [u32; 2],
    ) {
        let [ouvrir, fermer] = srv_to_uav_around(propre);
        // SAFETY: des ressources vivantes, des vues que la carte ne lit pas ([`Outils::place`]), une liste ouverte.
        unsafe {
            let debut = place * VUES * self.pas;
            let ici = |k: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: self.vues.GetCPUDescriptorHandleForHeapStart().ptr + debut + k * self.pas,
            };
            device.CreateShaderResourceView(
                couleur,
                Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() },
                    },
                }),
                ici(0),
            );
            device.CreateUnorderedAccessView(
                propre,
                None,
                Some(&D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: FORMAT,
                    ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
                }),
                ici(1),
            );
            device.CreateUnorderedAccessView(
                &self.comptes,
                None,
                Some(&D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_UAV { NumElements: MOTS as u32, Flags: D3D12_BUFFER_UAV_FLAG_RAW, ..Default::default() },
                    },
                }),
                ici(2),
            );
            record_textures(liste, &[ouvrir]);
            liste.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            liste.SetComputeRootSignature(&self.racine);
            liste.SetPipelineState(&self.programme);
            liste.SetComputeRoot32BitConstants(0, 2, rendu.as_ptr().cast(), 0);
            liste.SetComputeRootDescriptorTable(
                1,
                D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.vues.GetGPUDescriptorHandleForHeapStart().ptr + debut as u64 },
            );
            if let Some(suivie) = &mut self.suivie {
                liste.SetComputeRoot32BitConstant(0, suivie.passage(), 2);
                liste.SetComputeRootUnorderedAccessView(2, suivie.tampon.GetGPUVirtualAddress());
            }
            liste.Dispatch(rendu[0].div_ceil(8), rendu[1].div_ceil(8), 1);
            if let Some(carres) = self.carres.as_ref().filter(|_| carres::son_tour(self.passages)) {
                liste.SetPipelineState(carres);
                liste.Dispatch(rendu[0].div_ceil(8), rendu[1].div_ceil(8), 1);
            }
            record_textures(liste, &[fermer]);
            let (ecrits, copies) = (D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
            liste.ResourceBarrier(&[transition(&self.comptes, ecrits, copies)]);
            liste.CopyBufferRegion(&self.releves, OCTETS * (self.passages % RELEVES as u64), &self.comptes, 0, OCTETS);
            liste.ResourceBarrier(&[transition(&self.comptes, copies, ecrits)]);
        }
        self.images[(self.passages % RELEVES as u64) as usize] = crate::queue::presented();
        self.passages += 1;
    }

    /// La plus vieille copie des comptes, et son image : sept passages derrière celle qui vient d'être enregistrée, la carte
    /// l'a finie.
    fn relire(&self) -> Option<([u32; MOTS], u64)> {
        if self.passages < RELEVES as u64 {
            return None;
        }
        let place = (self.passages % RELEVES as u64) as usize;
        // SAFETY: notre tampon, ouvert tant qu'il vit ; des nombres, qu'une écriture en cours ne rend jamais invalides.
        let mots = std::array::from_fn(|k| unsafe { self.lus.add(place * MOTS + k).read_volatile() });
        Some((mots, self.images[place]))
    }
}

/// La couleur du jeu sans valeur cassée, prête à être lue par le DLSS ; rien si l'interrupteur est éteint ou si le calcul ne
/// peut pas se faire : le DLSS lit alors celle du jeu, comme avant.
pub(super) fn nettoyer(
    list: &HostList,
    state: &mut crate::draw::State,
    couleur: &ID3D12Resource,
    rendu: [u32; 2],
) -> Option<ID3D12Resource> {
    if !voulu() {
        return None;
    }
    static DIT: AtomicBool = AtomicBool::new(false);
    let refus = |pourquoi: std::fmt::Arguments<'_>| {
        if !DIT.swap(true, Relaxed) {
            tracing::warn!("couleur avant le DLSS (HNH) : pas nettoyée, {pourquoi} (dit une fois)");
        }
        None
    };
    let host = crate::host::host()?;
    // SAFETY: une ressource vivante.
    let d = unsafe { couleur.GetDesc() };
    let taille = [d.Width as u32, d.Height];
    let Some(format) = lisible(&d).filter(|_| rendu[0] <= taille[0] && rendu[1] <= taille[1] && rendu[0] != 0 && rendu[1] != 0) else {
        return refus(format_args!("image {taille:?} de format {}, rendu {rendu:?}", d.Format.0));
    };
    let mut outils = OUTILS.lock().unwrap_or_else(|e| e.into_inner());
    let outils = outils.get_or_insert_with(|| {
        let faits = Outils::neufs(&host.device);
        match &faits {
            Ok(o) => {
                committed(Pool::Diagnostics, &tas(D3D12_HEAP_TYPE_DEFAULT), &o.comptes);
                committed(Pool::Diagnostics, &tas(D3D12_HEAP_TYPE_READBACK), &o.releves);
                tracing::info!(format = d.Format.0, ?taille, ?rendu, "couleur avant le DLSS (HNH) : garde-fou en place");
                for r in &o.ratees {
                    tracing::warn!("couleur avant le DLSS (HNH) : mesure ratée, absente de toute la partie : {r} ; le garde-fou reste");
                }
            }
            Err(e) => tracing::warn!("couleur avant le DLSS (HNH) : pas de garde-fou, {e}"),
        }
        faits
    });
    let outils = outils.as_mut().ok()?;
    let propre = match outils.propre(&host.device, taille) {
        Ok((propre, neuve)) => {
            if neuve {
                committed(Pool::Sharpen, &tas(D3D12_HEAP_TYPE_DEFAULT), &propre);
                crate::host::name(&propre, || "HNH couleur propre".to_owned());
            }
            propre
        }
        Err(e) => return refus(format_args!("image propre : {e}")),
    };
    let Some((place, jeton)) = outils.place() else {
        return refus(format_args!("{PLACES} jeux de vues déjà pris"));
    };
    list.hold(Box::new(jeton));
    list.keep(&propre);
    list.keep(&outils.vues);
    list.keep(&outils.comptes);
    list.keep(&outils.releves);
    if let Some(suivie) = &outils.suivie {
        list.keep(&suivie.tampon);
    }
    crate::cardzones::own(list, "layer: HNH clean colour");
    list.note_gpu_work();
    flammes::preparer(crate::queue::presented());
    outils.enregistrer(&host.device, &list.list, place, [couleur, &propre], format, rendu);
    state.after_foreign(list);
    if let Some((mots, image)) = outils.relire() {
        let mut lus = LUS.lock().unwrap_or_else(|e| e.into_inner());
        // Un relevé que la carte n'a pas encore récrit donne un compte plus petit que le dernier : rien de neuf.
        let neufs = |k: usize| u32::try_from(mots[k].wrapping_sub(lus.mots[k]).cast_signed()).unwrap_or(0);
        let [sans_rouge, casses] = [neufs(SANS_ROUGE), neufs(CASSES_COMPTE)];
        let oranges = neufs(ORANGES);
        lus.mots = mots;
        lus.passages += 1;
        drop(lus);
        flammes::image_lue(image, sans_rouge, casses, &mots);
        if let Some(suivie) = &mut outils.suivie {
            suivie.vus(oranges);
        }
        if outils.carres.is_some() {
            carres::lus(&mots);
        }
    }
    Some(propre)
}

/// La ligne du journal, par image, depuis la dernière.
pub(crate) fn ligne(images: f64) {
    if !voulu() {
        return;
    }
    let mut lus = LUS.lock().unwrap_or_else(|e| e.into_inner());
    if lus.passages == 0 {
        return;
    }
    let texte = texte(&lus.mots, &lus.dits, lus.passages, images);
    lus.dits = std::array::from_fn(|k| lus.mots[k]);
    lus.passages = 0;
    drop(lus);
    // Avec le suivi du feu, une « flamme sans rouge » a une autre règle : son compte ne se compare pas à celui d'une partie sans lui.
    let suivi = matches!(&*OUTILS.lock().unwrap_or_else(|e| e.into_inner()), Some(Ok(o)) if o.suivie.is_some());
    tracing::info!("{texte}{}", if suivi && texte.contains("sans rouge") { " (règle du feu suivi)" } else { "" });
}

/// Un point relevé : sa place, puis son rouge, son vert et son bleu.
fn exemple(mots: &[u32; MOTS], k: usize) -> String {
    let [r, v, b] = [1, 2, 3].map(|c| f32::from_bits(mots[k + c]));
    format!("({}, {}) {r:.4} {v:.4} {b:.4}", mots[k] & 0xffff, mots[k] >> 16)
}

fn texte(mots: &[u32; MOTS], dits: &[u32; VERTS], passages: u64, images: f64) -> String {
    let n = |k: usize| f64::from(mots[k].wrapping_sub(dits[k])) / images;
    let trois = |k: usize| format!("R {:.2} V {:.2} B {:.2}", n(k), n(k + 1), n(k + 2));
    let exemple = |k: usize| exemple(mots, k);
    let casses: Vec<String> = (0..8)
        .filter(|&k| k < mots[10] as usize && mots[10] != dits[10])
        .map(|k| exemple(CASSES + 4 * k))
        .collect();
    let verts: Vec<String> = (0..FORCES)
        .filter(|&k| mots[16 + k] != dits[16 + k])
        .map(|k| format!("2^{} : {:.1}, ex. {}", k as i32 - 4, n(16 + k), exemple(VERTS + 4 * k)))
        .collect();
    let liste = |v: Vec<String>| if v.is_empty() { "aucun".to_owned() } else { v.join(" ; ") };
    let sans_rouge = if n(SANS_ROUGE) > 0.0 { format!(" ; flammes sans rouge {:.2}", n(SANS_ROUGE)) } else { String::new() };
    format!(
        "couleur avant le DLSS (HNH, couleur), par image : {:.2} passages ; points cassés {:.2} (pas un nombre {} ; infinis {} ; \
         alpha {:.2}) ; canaux au plafond {} ; points d'un vert franc {:.1} ; cassés, exemples : {} ; verts, par force : {}{sans_rouge}",
        passages as f64 / images,
        n(10),
        trois(0),
        trois(3),
        n(9),
        trois(6),
        n(11),
        liste(casses),
        liste(verts),
    )
}

#[cfg(test)]
mod tests;
