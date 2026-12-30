//! HNH : des points de feu suivis d'un bout à l'autre de l'image (`LARP_HNH_FEU_SUIVI=1`, coupé par défaut ; il faut aussi le
//! garde-fou, `LARP_HNH_COULEUR_SAINE=1`).
//!
//! Une flamme verte à l'écran ne dit pas où son rouge s'est perdu. Avant le DLSS, le garde-fou (`super`) regarde déjà chaque
//! point ; il retient en plus, ici, huit points orange vif, un par force, et leur couleur est relue au même endroit à chaque
//! étape de la MÊME image : ce que rend le DLSS, ce que rend la netteté, l'image finie par le jeu, l'image montrée après nos
//! couleurs. La ligne du journal dit à quelle étape des points orange deviennent verts, et donne le pire avec ses cinq couleurs.
//! S'ils restent tous orange et que la flamme est verte à l'écran, elle l'était déjà avant le DLSS : la ligne « flammes sans
//! rouge » ([`super::flammes`]) nomme alors les programmes.
//!
//! Ce que cela coûte : quelques opérations par point dans un calcul déjà fait ; puis, deux fois par seconde au plus et seulement
//! si un tel point est à l'image, un calcul de huit fils derrière le DLSS, et une petite liste (huit fils, une copie de 832
//! octets) à chacune des quatre présentations qui suivent. Rien n'est écrit dans une image du jeu.

use std::any::Any;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::barriers::{ACCESS_SHADER_RESOURCE, ACCESS_UNORDERED_ACCESS, Batch, Global, SYNC_ALL, SYNC_COMPUTE_SHADING};
use crate::host::{Host, HostList, transition};
use crate::resource::HostTexture;

/// Les mots du tampon : le numéro du dernier passage du garde-fou, puis huit exemples de 24 mots. Un exemple : les numéros du
/// passage où chaque calcul l'a écrit (avant le DLSS, après, à la fin) ; au mot 4 sa place et sa couleur avant le DLSS ; au mot 8
/// sa place dans l'image finie et ce que rend le DLSS ; au mot 12 après la netteté ; au mot 16 l'image du jeu ; au mot 20 l'image
/// montrée.
const MOTS: usize = DEBUT + EXEMPLES * PAS;
const OCTETS: u64 = 4 * MOTS as u64;
const DEBUT: usize = 16;
const EXEMPLES: usize = 8;
const PAS: usize = 24;

/// Après le DLSS et la netteté : autour de chaque point retenu à CE passage, le plus lumineux des neuf voisins.
const APRES: &str = r#"
#define RS "RootConstants(num32BitConstants = 3, b0), DescriptorTable(UAV(u0), UAV(u1)), UAV(u2)"
cbuffer Ou : register(b0) { uint image; float2 echelle; };
RWTexture2D<float4> brute : register(u0);
RWTexture2D<float4> nette : register(u1);
RWByteAddressBuffer suivis : register(u2);

[RootSignature(RS)]
[numthreads(8, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint m = 64 + 96 * id.x;
    if (suivis.Load(m) != image) return;
    uint place = suivis.Load(m + 16);
    int2 taille;
    nette.GetDimensions(taille.x, taille.y);
    int2 ici = int2((float2(place & 0xffff, place >> 16) + 0.5) * echelle);
    int2 choisi = clamp(ici, 0, taille - 1);
    float haut = -1.0;
    for (int k = 0; k < 9; k++) {
        int2 q = clamp(ici + int2(k % 3 - 1, k / 3 - 1), 0, taille - 1);
        float3 c = nette[q].rgb;
        float f = max(c.r, max(c.g, c.b));
        if (f > haut) { haut = f; choisi = q; }
    }
    suivis.Store4(m + 32, uint4(uint(choisi.x) | uint(choisi.y) << 16, asuint(brute[choisi].rgb)));
    suivis.Store3(m + 48, asuint(nette[choisi].rgb));
    suivis.Store(m + 4, image);
}
"#;

/// À la présentation : les mêmes points dans l'image du jeu et dans l'image montrée. Un point d'un autre passage que le dernier
/// fait par la carte n'est pas lu : son image n'est pas celle-ci.
const A_LA_FIN: &str = r#"
#define RS "RootConstants(num32BitConstants = 2, b0), DescriptorTable(SRV(t0, numDescriptors = 2)), UAV(u0)"
cbuffer Ou : register(b0) { float2 echelle; };
Texture2D<float4> du_jeu : register(t0);
Texture2D<float4> montree : register(t1);
RWByteAddressBuffer suivis : register(u0);

[RootSignature(RS)]
[numthreads(8, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint m = 64 + 96 * id.x;
    uint image = suivis.Load(0);
    if (image == 0 || suivis.Load(m) != image || suivis.Load(m + 4) != image) return;
    uint place = suivis.Load(m + 32);
    int3 q = int3((float2(place & 0xffff, place >> 16) + 0.5) * echelle, 0);
    suivis.Store3(m + 64, asuint(du_jeu.Load(q).rgb));
    suivis.Store3(m + 80, asuint(montree.Load(q).rgb));
    suivis.Store(m + 8, image);
}
"#;

/// Les jeux de deux vues du calcul qui suit le DLSS : un par passage que la carte n'a pas fini.
const TOURS: usize = 8;
/// Les listes de la présentation, chacune avec ses deux vues et sa copie des comptes ; et les présentations qui regardent si
/// l'image suivie est la leur : le jeu enregistre au plus deux images d'avance.
const LISTES: u64 = 4;
/// Entre deux images suivies, en secondes.
const ECART: f64 = 0.5;
/// Entre deux lignes du journal : quand quelque chose est devenu vert ou cassé, sinon.
const LIGNE_VERTE: f64 = 10.0;
const LIGNE: f64 = 60.0;

/// Ce qui, devant le programme du garde-fou, y ouvre la partie du suivi.
pub(super) const SUIVRE: &str = "#define SUIVRE\n";

pub(super) fn voulu() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_FEU_SUIVI").is_ok_and(|v| v.trim() == "1"))
}

/// Un calcul, et ses vues : `jeux` paires, chacune en table au paramètre 1.
struct Calcul {
    racine: ID3D12RootSignature,
    programme: ID3D12PipelineState,
    vues: ID3D12DescriptorHeap,
    pas: usize,
}

impl Calcul {
    fn neuf(device: &ID3D12Device, source: &str, jeux: usize) -> Result<Self, String> {
        let code = crate::host::compile(source, windows::core::s!("main"), windows::core::s!("cs_5_1"))
            .map_err(|e| format!("programme : {e}"))?;
        // SAFETY: des créations simples ; le programme porte sa signature.
        unsafe {
            let racine: ID3D12RootSignature = device.CreateRootSignature(0, &code).map_err(|e| format!("signature : {e}"))?;
            let programme = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&racine),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
                .map_err(|e| format!("calcul : {e}"))?;
            let sorte = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            let vues = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: sorte,
                    NumDescriptors: 2 * jeux as u32,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    ..Default::default()
                })
                .map_err(|e| format!("vues : {e}"))?;
            Ok(Self { racine, programme, vues, pas: device.GetDescriptorHandleIncrementSize(sorte) as usize })
        }
    }

    /// La vue `k` (0 ou 1) du jeu `ici`, pour le processeur.
    fn vue(&self, ici: usize, k: usize) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        // SAFETY: notre tas de vues.
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: unsafe { self.vues.GetCPUDescriptorHandleForHeapStart() }.ptr + (2 * ici + k) * self.pas }
    }

    /// Le calcul, une fois, avec ces constantes, le jeu de vues `ici` et le tampon des points suivis.
    fn lancer(&self, liste: &ID3D12GraphicsCommandList, constantes: &[u32], ici: usize, suivis: &ID3D12Resource) {
        // SAFETY: une liste ouverte, notre tas et nos programmes, tenus par l'appelant.
        unsafe {
            liste.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            liste.SetComputeRootSignature(&self.racine);
            liste.SetPipelineState(&self.programme);
            liste.SetComputeRoot32BitConstants(0, constantes.len() as u32, constantes.as_ptr().cast(), 0);
            let table = self.vues.GetGPUDescriptorHandleForHeapStart().ptr + (2 * ici * self.pas) as u64;
            liste.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: table });
            liste.SetComputeRootUnorderedAccessView(2, suivis.GetGPUVirtualAddress());
            liste.Dispatch(1, 1, 1);
        }
    }
}

/// Ce que tient le fil qui enregistre le DLSS, sous le verrou de `super::OUTILS`.
pub(super) struct Suivie {
    pub(super) tampon: ID3D12Resource,
    apres: Calcul,
    jetons: [Arc<()>; TOURS],
    tour: usize,
    /// Le numéro du dernier passage du garde-fou, jamais nul une fois qu'il est passé.
    pub(super) image: u32,
    /// Une image est à suivre jusqu'au bout ; et quand la dernière l'a été.
    demandee: bool,
    dernier: Option<Instant>,
    /// La suite, à la présentation : donnée à [`PRESENTATION`] avec la première image suivie.
    pub(super) fin: Option<Fin>,
}

/// Ce que tient la présentation : ses listes, et les comptes qu'elle relit.
pub(super) struct Fin {
    tampon: ID3D12Resource,
    calcul: Calcul,
    fini: ID3D12Fence,
    /// Les listes envoyées (la valeur de `fini` derrière la dernière), et les relevés déjà lus.
    envois: u64,
    lus: u64,
    listes: Vec<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)>,
    releves: ID3D12Resource,
    mots: *const u32,
    tenus: Vec<(u64, Box<dyn Any + Send>)>,
}

// SAFETY: des objets D3D12 sans fil attitré et une carte de mémoire à nous, sous un verrou.
unsafe impl Send for Fin {}

static PRESENTATION: Mutex<Option<Fin>> = Mutex::new(None);
/// Les présentations qui regardent encore si l'image suivie est la leur.
static RESTE: AtomicU32 = AtomicU32::new(0);
/// Un relevé est en route vers le processeur.
static EN_VOL: AtomicBool = AtomicBool::new(false);
/// La taille de l'image rendue par le dernier DLSS suivi : largeur, puis hauteur, sur 16 bits chacune.
static SORTIE: AtomicU32 = AtomicU32::new(0);
/// Pour chaque passage récent, son numéro (32 bits du haut) et l'image présentée en dernier à ce moment-là.
static IMAGES: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];

/// Le format décimal dans lequel lire une image du DLSS par une vue d'écriture.
fn format_apres(device: &ID3D12Device, d: &D3D12_RESOURCE_DESC) -> Option<DXGI_FORMAT> {
    let format = super::lisible(d).filter(|_| d.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 != 0)?;
    let mut su = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: format, ..Default::default() };
    // SAFETY: une question à la carte, dans une structure de sa taille.
    let dit = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut su).cast(), size_of_val(&su) as u32) };
    (dit.is_ok() && su.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_LOAD.0 != 0).then_some(format)
}

/// Celui d'une image présentée : ses valeurs telles que l'écran les reçoit.
fn format_montre(d: &D3D12_RESOURCE_DESC) -> Option<DXGI_FORMAT> {
    let simple = d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && d.SampleDesc.Count == 1
        && d.DepthOrArraySize == 1
        && d.Flags.0 & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE.0 == 0;
    let format = match d.Format {
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_TYPELESS | DXGI_FORMAT_R10G10B10A2_UNORM => DXGI_FORMAT_R10G10B10A2_UNORM,
        _ => return None,
    };
    simple.then_some(format)
}

/// Dit une seule fois ce qui empêche de suivre.
fn refus(pourquoi: std::fmt::Arguments<'_>) {
    static DIT: AtomicBool = AtomicBool::new(false);
    if !DIT.swap(true, Relaxed) {
        tracing::warn!("feu suivi (HNH, couleur) : rien n'est suivi, {pourquoi} (dit une fois)");
    }
}

impl Suivie {
    pub(super) fn neuve(device: &ID3D12Device) -> Result<Self, String> {
        let tampon = super::tampon(device, D3D12_HEAP_TYPE_DEFAULT, OCTETS).map_err(|e| format!("points suivis : {e}"))?;
        Ok(Self {
            apres: Calcul::neuf(device, APRES, TOURS)?,
            jetons: std::array::from_fn(|_| Arc::new(())),
            tour: 0,
            image: 0,
            demandee: false,
            dernier: None,
            fin: Some(Fin::neuve(device, tampon.clone())?),
            tampon,
        })
    }

    /// Le garde-fou passe une fois de plus : le numéro de ce passage.
    pub(super) fn passage(&mut self) -> u32 {
        self.image = self.image.wrapping_add(1).max(1);
        let presentee = crate::queue::presented() & 0xffff_ffff;
        IMAGES[self.image as usize % IMAGES.len()].store(u64::from(self.image) << 32 | presentee, Relaxed);
        self.image
    }

    /// Ce que le garde-fou vient de relire : `combien` points orange vif dans une image. S'il y en a, la prochaine image est suivie
    /// jusqu'au bout, deux fois par seconde au plus.
    pub(super) fn vus(&mut self, combien: u32) {
        if combien != 0 && self.dernier.is_none_or(|t| t.elapsed().as_secs_f64() >= ECART) {
            self.demandee = true;
        }
    }

    /// Deux vues que la carte ne lit plus, et leur jeton, à tenir jusqu'à ce qu'elle ait fini.
    pub(super) fn tour(&mut self) -> Option<(usize, Arc<()>)> {
        let ici = (1..=TOURS).map(|k| (self.tour + k) % TOURS).find(|&k| Arc::strong_count(&self.jetons[k]) == 1)?;
        std::sync::atomic::fence(Acquire);
        self.tour = ici;
        Some((ici, self.jetons[ici].clone()))
    }

    /// Derrière le DLSS et la netteté, dans la même liste que le garde-fou : ce que sont devenus les points de ce passage.
    /// Les deux images (la même deux fois s'il n'y a pas de netteté) sont à écrire par les programmes.
    pub(super) fn enregistrer(
        &self,
        device: &ID3D12Device,
        liste: &ID3D12GraphicsCommandList,
        ici: usize,
        images: [(&ID3D12Resource, DXGI_FORMAT); 2],
        echelle: [f32; 2],
    ) -> windows::core::Result<()> {
        // Le garde-fou, le DLSS et la netteté ont fini d'écrire avant que ce calcul lise.
        let attente = Global { sync: [SYNC_ALL, SYNC_COMPUTE_SHADING], access: [ACCESS_UNORDERED_ACCESS; 2] };
        Batch::new(&[attente], &[]).record(&liste.cast()?);
        for (k, (image, format)) in images.into_iter().enumerate() {
            let vue = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            // SAFETY: une image vivante, une vue que la carte ne lit pas ([`Suivie::tour`]).
            unsafe { device.CreateUnorderedAccessView(image, None, Some(&vue), self.apres.vue(ici, k)) };
        }
        self.apres.lancer(liste, &[self.image, echelle[0].to_bits(), echelle[1].to_bits()], ici, &self.tampon);
        Ok(())
    }
}

/// Derrière le DLSS et la netteté, dans la liste du jeu. `brute` : ce que rend le DLSS ; `nette` : ce que lit la suite de l'image
/// (la même s'il n'y a pas de netteté). Interrupteur éteint : rien. Rien d'orange vif à l'image : un verrou libre, rien d'autre.
pub(in crate::dlss) fn apres(
    list: &HostList,
    state: &mut crate::draw::State,
    [brute, nette]: [*mut c_void; 2],
    rendu: [u32; 2],
    sortie: [u32; 2],
) {
    if !voulu() || !super::voulu() {
        return;
    }
    let mut outils = super::OUTILS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(suivie) = outils.as_mut().and_then(|o| o.as_mut().ok()?.suivie.as_mut()).filter(|s| s.demandee) else { return };
    suivie.demandee = false;
    suivie.dernier = Some(Instant::now());
    // SAFETY: les deux images de cet appel, vivantes : la liste les tient.
    let images = unsafe { [ID3D12Resource::from_raw_borrowed(&brute), ID3D12Resource::from_raw_borrowed(&nette)] };
    let ([Some(brute), Some(nette)], Some(host)) = (images, crate::host::host()) else { return };
    if rendu.contains(&0) || sortie.iter().any(|n| *n == 0 || *n > 0xffff) {
        return refus(format_args!("un DLSS de {rendu:?} vers {sortie:?}"));
    }
    // SAFETY: deux ressources vivantes.
    let descs = unsafe { [brute.GetDesc(), nette.GetDesc()] };
    let [Some(a), Some(b)] = descs.each_ref().map(|d| format_apres(&host.device, d)) else {
        return refus(format_args!("l'image du DLSS ne peut pas être relue, formats {:?}", descs.map(|d| d.Format.0)));
    };
    let Some((ici, jeton)) = suivie.tour() else { return };
    list.hold(Box::new(jeton));
    for chose in [&suivie.tampon, brute, nette] {
        list.keep(chose);
    }
    list.keep(&suivie.apres.vues);
    crate::cardzones::own(list, "layer: HNH fire followed");
    list.note_gpu_work();
    let echelle = [0, 1].map(|k| sortie[k] as f32 / rendu[k] as f32);
    let fait = suivie.enregistrer(&host.device, &list.list, ici, [(brute, a), (nette, b)], echelle);
    state.after_foreign(list);
    if let Err(e) = fait {
        return refus(format_args!("liste refusée : {e}"));
    }
    if let Some(fin) = suivie.fin.take() {
        *PRESENTATION.lock().unwrap_or_else(|e| e.into_inner()) = Some(fin);
    }
    SORTIE.store(sortie[0] << 16 | sortie[1], Relaxed);
    RESTE.store(LISTES as u32, Release);
}

impl Fin {
    fn neuve(device: &ID3D12Device, tampon: ID3D12Resource) -> Result<Self, String> {
        let calcul = Calcul::neuf(device, A_LA_FIN, LISTES as usize)?;
        let releves = super::tampon(device, D3D12_HEAP_TYPE_READBACK, OCTETS * LISTES).map_err(|e| format!("relevés : {e}"))?;
        // SAFETY: des créations simples ; les listes naissent ouvertes et sont fermées aussitôt.
        unsafe {
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let mut mots = std::ptr::null_mut();
            releves.Map(0, None, Some(&mut mots)).map_err(|e| format!("relevés fermés : {e}"))?;
            let faire = || -> windows::core::Result<_> {
                let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte)?;
                let liste: ID3D12GraphicsCommandList = device.CreateCommandList(0, sorte, &memoire, None)?;
                liste.Close()?;
                Ok((memoire, liste))
            };
            let listes = (0..LISTES).map(|_| faire()).collect::<windows::core::Result<_>>().map_err(|e| format!("listes : {e}"))?;
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(|e| format!("repère : {e}"))?;
            Ok(Self { tampon, calcul, fini, envois: 0, lus: 0, listes, releves, mots: mots.cast(), tenus: Vec::new() })
        }
    }

    /// Les mêmes points dans les deux images, lisibles par les programmes, puis tous les comptes copiés au relevé `k`.
    pub(super) fn enregistrer(
        &self,
        device: &ID3D12Device,
        liste: &ID3D12GraphicsCommandList,
        k: usize,
        images: [(&ID3D12Resource, DXGI_FORMAT); 2],
        echelle: [f32; 2],
    ) {
        for (v, (image, format)) in images.into_iter().enumerate() {
            let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            };
            // SAFETY: une image vivante, une vue que la carte ne lit pas : sa liste est finie.
            unsafe { device.CreateShaderResourceView(image, Some(&vue), self.calcul.vue(k, v)) };
        }
        self.calcul.lancer(liste, &echelle.map(f32::to_bits), k, &self.tampon);
        let (ecrits, copies) = (D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
        // SAFETY: une liste ouverte, nos tampons.
        unsafe {
            liste.ResourceBarrier(&[transition(&self.tampon, ecrits, copies)]);
            liste.CopyBufferRegion(&self.releves, k as u64 * OCTETS, &self.tampon, 0, OCTETS);
            liste.ResourceBarrier(&[transition(&self.tampon, copies, ecrits)]);
        }
    }

    /// Le relevé `k`, que la carte a fini.
    pub(super) fn releve(&self, k: usize) -> [u32; MOTS] {
        // SAFETY: notre tampon, ouvert tant qu'il vit.
        std::array::from_fn(|n| unsafe { self.mots.add(k * MOTS + n).read_volatile() })
    }

    /// Les relevés que la carte a finis depuis la dernière fois.
    fn relire(&mut self) -> Vec<[u32; MOTS]> {
        // SAFETY: notre repère.
        let fini = unsafe { self.fini.GetCompletedValue() };
        if fini == u64::MAX {
            return Vec::new();
        }
        self.tenus.retain(|(envoi, _)| *envoi > fini);
        let neufs = (self.lus + 1..=fini).map(|envoi| self.releve((envoi % LISTES) as usize)).collect();
        self.lus = self.lus.max(fini);
        neufs
    }

    fn passer(&mut self, host: &Host, jeu: &HostTexture, montree: &HostTexture) {
        let envoi = self.envois + 1;
        if envoi > self.lus + LISTES {
            // La place est celle d'une liste que la carte n'a pas finie.
            return;
        }
        // SAFETY: deux ressources vivantes.
        let descs = unsafe { [jeu.texture.GetDesc(), montree.texture.GetDesc()] };
        let tailles = descs.each_ref().map(|d| [d.Width as u32, d.Height]);
        let ([Some(a), Some(b)], true) = (descs.each_ref().map(format_montre), tailles[0] == tailles[1]) else {
            return refus(format_args!("les images présentées {tailles:?}, formats {:?}", descs.map(|d| d.Format.0)));
        };
        let sortie = SORTIE.load(Relaxed);
        let echelle = [tailles[0][0] as f32 / (sortie >> 16) as f32, tailles[0][1] as f32 / (sortie & 0xffff) as f32];
        let k = (envoi % LISTES) as usize;
        let (memoire, liste) = &self.listes[k];
        let (mut lire, mut rendre) = crate::barriers::bracket(jeu, ACCESS_SHADER_RESOURCE);
        let deplacee = !lire.is_empty();
        if !std::ptr::eq(jeu, montree) {
            let (l, r) = crate::barriers::bracket(montree, ACCESS_SHADER_RESOURCE);
            lire.extend(l);
            rendre.extend(r);
        }
        let enregistree = (|| -> windows::core::Result<()> {
            // SAFETY: la carte a fini cette liste (`lus`) ; les deux images sont prises là où un programme peut les lire, puis
            // rendues, et tenues plus bas jusqu'à ce que la carte ait fini.
            unsafe {
                memoire.Reset()?;
                liste.Reset(memoire, None)?;
                crate::barriers::record_textures(liste, &lire);
                self.enregistrer(&host.device, liste, k, [(&jeu.texture, a), (&montree.texture, b)], echelle);
                crate::barriers::record_textures(liste, &rendre);
                liste.Close()
            }
        })();
        if let Err(e) = enregistree {
            return refus(format_args!("liste de la présentation refusée : {e}"));
        }
        // Sans repère derrière la liste, rien de ce qu'elle nomme ne pourrait être rendu.
        if let Err(e) = host.run_own_on_picture(liste, &self.fini, envoi, jeu, deplacee) {
            crate::host::fail(format_args!("feu suivi (HNH) : une liste envoyée ne peut pas être suivie ({e})"));
        }
        self.envois = envoi;
        let lue = |t: &HostTexture| crate::hnh_couleurs::Lue(Some(t.texture.clone()));
        self.tenus.push((envoi, Box::new((lue(jeu), lue(montree)))));
    }
}

/// Quand le jeu présente `jeu`, et que `montree` va l'être (la même si rien de nous n'a changé l'image). Rien en route : deux
/// lectures, rien d'autre.
pub(crate) fn present(host: &Host, jeu: &HostTexture, montree: &HostTexture) {
    let reste = RESTE.load(Acquire);
    if reste == 0 && !EN_VOL.load(Relaxed) {
        return;
    }
    let mut fin = PRESENTATION.lock().unwrap_or_else(|e| e.into_inner());
    let Some(fin) = fin.as_mut() else { return };
    for mots in fin.relire() {
        noter(&mots);
    }
    if reste != 0 {
        RESTE.fetch_sub(1, Relaxed);
        fin.passer(host, jeu, montree);
    }
    EN_VOL.store(fin.envois > fin.lus, Relaxed);
}

// ---- Ce que le processeur en dit ----

/// Un point suivi : le passage du garde-fou, sa place dans l'image finie, et sa couleur à chaque étape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub(super) passage: u32,
    pub(super) place: [u32; 2],
    pub(super) couleurs: [[f32; 3]; ETAPES.len()],
}

const ETAPES: [&str; 5] = ["avant le DLSS", "DLSS", "netteté", "image du jeu", "image montrée"];
/// La première des étapes déjà mises à l'échelle de l'écran, entre 0 et 1.
const ECRAN: usize = 3;

/// Les points que les trois calculs ont vus au même passage.
pub(super) fn points(mots: &[u32; MOTS]) -> Vec<Point> {
    (0..EXEMPLES)
        .map(|k| &mots[DEBUT + k * PAS..][..PAS])
        .filter(|m| m[0] != 0 && m[0] == m[1] && m[1] == m[2])
        .map(|m| Point {
            passage: m[0],
            place: [m[8] & 0xffff, m[8] >> 16],
            couleurs: [5, 9, 12, 16, 20].map(|d| [0, 1, 2].map(|c| f32::from_bits(m[d + c]))),
        })
        .collect()
}

/// Ce qu'un point orange est devenu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Orange,
    /// Le DLSS l'a fondu dans ses voisins, comme tout point isolé : ce qui suit n'est plus lui.
    Fondu,
    /// À quelle étape le vert dépasse le rouge, et à laquelle un canal n'est plus un nombre fini et positif.
    Vert(usize),
    Casse(usize),
}

impl Point {
    fn sort(&self) -> Sort {
        let vert_avant = self.couleurs[0][1];
        for etape in 1..ETAPES.len() {
            let [r, v, b] = self.couleurs[etape];
            if [r, v, b].iter().any(|c| !c.is_finite() || *c < 0.0) {
                return Sort::Casse(etape);
            }
            let vert = if etape < ECRAN {
                // Le vert d'une flamme qui a perdu son rouge est toujours là ; la netteté, elle, ramène tout sous 5 000.
                if r.max(v) < 0.5 * vert_avant.min(1000.0) {
                    return Sort::Fondu;
                }
                v > 1.1 * r && v >= b
            } else {
                v > r + 0.04 && v > b && v > 0.1
            };
            if vert {
                return Sort::Vert(etape);
            }
        }
        Sort::Orange
    }

    /// De combien ce point est vert dans l'image montrée ; négatif s'il est resté orange, d'autant moins qu'il est fort.
    fn rang(&self) -> f32 {
        let [r, v, _] = self.couleurs[ETAPES.len() - 1];
        match self.sort() {
            Sort::Casse(_) => 3.0 + v - r,
            Sort::Vert(_) => 1.0 + v - r,
            Sort::Orange => -1.0 / (1.0 + self.couleurs[0][0]),
            Sort::Fondu => -2.0,
        }
    }
}

/// Ce qui est vu depuis la dernière ligne.
struct Bilan {
    images: u32,
    /// Celles où un programme du feu ou de la fumée est dessiné.
    avec_feu: u32,
    points: u32,
    fondus: u32,
    /// Par étape : les points qui y sont devenus verts, et ceux qui s'y sont cassés.
    verts: [u32; ETAPES.len()],
    casses: [u32; ETAPES.len()],
    /// Le point le plus vert à la fin ; sinon le plus fort.
    pire: Option<Point>,
    dite: Option<f64>,
    dernier: u32,
}

impl Bilan {
    const fn neuf() -> Self {
        let rien = [0; ETAPES.len()];
        Self { images: 0, avec_feu: 0, points: 0, fondus: 0, verts: rien, casses: rien, pire: None, dite: None, dernier: 0 }
    }

    /// Les points d'un relevé ; `programmes` : combien de programmes du feu sont dessinés dans leur image.
    fn ajouter(&mut self, vus: &[Point], programmes: u32) {
        // Les présentations d'après relisent les mêmes points : un passage ne compte qu'une fois.
        let neufs: Vec<&Point> = vus.iter().filter(|p| p.passage.wrapping_sub(self.dernier).cast_signed() > 0).collect();
        let Some(dernier) = neufs.iter().map(|p| p.passage).max() else { return };
        self.dernier = dernier;
        self.images += 1;
        self.avec_feu += u32::from(programmes != 0);
        for p in neufs {
            self.points += 1;
            match p.sort() {
                Sort::Orange => {}
                Sort::Fondu => self.fondus += 1,
                Sort::Vert(etape) => self.verts[etape] += 1,
                Sort::Casse(etape) => self.casses[etape] += 1,
            }
            if self.pire.is_none_or(|pire| pire.rang() < p.rang()) {
                self.pire = Some(*p);
            }
        }
    }

    /// Un seul point cassé se dit vite ; des points verts, à partir de trois et d'un sur vingt : un reflet ou une enseigne passent
    /// parfois devant un point orange.
    fn presse(&self) -> bool {
        let verts: u32 = self.verts.iter().sum();
        self.casses.iter().any(|n| *n != 0) || (verts >= 3 && 20 * verts >= self.points)
    }

    /// La ligne à écrire à `t` secondes du début, s'il en est temps ; les comptes repartent alors de zéro.
    fn ligne(&mut self, t: f64) -> Option<String> {
        let pire = self.pire?;
        let presse = self.presse();
        let dite = *self.dite.get_or_insert(if presse { t - LIGNE_VERTE } else { t });
        if t - dite < if presse { LIGNE_VERTE } else { LIGNE } {
            return None;
        }
        let par_etape = |n: &[u32; ETAPES.len()]| -> String {
            let dits: Vec<String> = (1..ETAPES.len()).filter(|&e| n[e] != 0).map(|e| format!("{} ({})", n[e], ETAPES[e])).collect();
            if dits.is_empty() { "aucun".to_owned() } else { dits.join(", ") }
        };
        let couleurs: Vec<String> = (0..ETAPES.len())
            .map(|e| {
                let [r, v, b] = pire.couleurs[e];
                if e >= ECRAN { format!("{} {r:.3} {v:.3} {b:.3}", ETAPES[e]) } else { format!("{} {r:.2} {v:.2} {b:.2}", ETAPES[e]) }
            })
            .collect();
        let ligne = format!(
            "feu suivi (HNH, couleur) : {} points orange vif suivis dans {} images, dont {} avec un programme du feu ; devenus verts, et \
             à quelle étape : {} ; cassés : {} ; fondus par le DLSS : {} ; {} : ({}, {}) {}",
            self.points,
            self.images,
            self.avec_feu,
            par_etape(&self.verts),
            par_etape(&self.casses),
            self.fondus,
            match pire.sort() {
                Sort::Vert(_) | Sort::Casse(_) => "le pire",
                Sort::Orange => "le plus fort",
                Sort::Fondu => "l'un des fondus",
            },
            pire.place[0],
            pire.place[1],
            couleurs.join(" > "),
        );
        *self = Self { dite: Some(t), dernier: self.dernier, ..Self::neuf() };
        Some(ligne)
    }
}

fn noter(mots: &[u32; MOTS]) {
    static DEBUT: OnceLock<Instant> = OnceLock::new();
    static BILAN: Mutex<Bilan> = Mutex::new(Bilan::neuf());
    let vus = points(mots);
    let Some(p) = vus.first() else { return };
    let note = IMAGES[p.passage as usize % IMAGES.len()].load(Relaxed);
    let programmes = if note >> 32 == u64::from(p.passage) { super::flammes::combien(note & 0xffff_ffff) } else { 0 };
    let t = DEBUT.get_or_init(Instant::now).elapsed().as_secs_f64();
    let mut bilan = BILAN.lock().unwrap_or_else(|e| e.into_inner());
    bilan.ajouter(&vus, programmes);
    if let Some(ligne) = bilan.ligne(t) {
        tracing::info!("{ligne}");
    }
}

#[cfg(test)]
mod tests;
