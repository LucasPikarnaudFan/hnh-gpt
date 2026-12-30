//! HNH, 29 déc. 2026 : une netteté qui relève le détail fin sans liseré, au bon endroit (`LARP_HNH_NETTETE=1`, coupée par défaut).
//!
//! RCAS (`crate::sharpen`) passe sur la sortie du DLSS, en 2560 x 1440, AVANT que l'image soit réduite à l'écran : la réduction en
//! efface une partie. Calculé sur les photos du banc (`missions/atelier/r7-nettete`), l'écart qui reste avec l'image d'origine est 2,5
//! à 4 fois plus petit quand on relève APRÈS la réduction, pour 56 % des points. Ce module sait faire les deux :
//!
//! - [`apres_dlss`] : à la place de RCAS et de CAS, un calcul sur l'image en lumière, qui sera encore réduite ;
//! - [`a_l_ecran`] : après la réduction, un dessin sur l'image telle que l'écran la montrera. Dès qu'il sert, le premier se tait
//!   ([`faite_a_l_ecran`]) et le DLSS écrit droit dans l'image du jeu.
//!
//! La force est celle de F10 (`sharpen::strength`) aux deux endroits ; à 0, rien ne passe. Le filtre et ses réglages sont dans
//! `hnh_nettete/filtre.hlsl`. Un refus (programme, texture, format) rend la main au chemin d'avant, pour la partie.
//!
//! `LARP_HNH_NETTETE=dlss` : seulement au premier endroit, pour comparer.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::{PCSTR, s};

use crate::barriers::{ACCESS_SHADER_RESOURCE, LAYOUT_UNORDERED_ACCESS, around, record_textures};
use crate::host::{Host, HostList, invalidate_target_views, transition};

const FILTRE: &str = include_str!("hnh_nettete/filtre.hlsl");
/// Les mots de `Reglage`, et les vues d'un passage : l'image, les vecteurs, la sortie du calcul.
const MOTS: usize = 8;
const VUES: u32 = 3;
/// Une place de vues sert jusqu'à ce que sa liste ait tourné : un ou deux passages par image, la carte en a quatre au plus devant elle.
const PLACES: u32 = 64;
/// L'image réduite, avant qu'on l'affine : dix bits par couleur, pour ne pas relever l'arrondi de la chaîne d'images.
const BROUILLON: DXGI_FORMAT = DXGI_FORMAT_R10G10B10A2_UNORM;
const LUE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
/// Les formats d'une chaîne d'images ordinaire, ceux où le dessin sert.
const FORMATS: [DXGI_FORMAT; 3] = [DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM];
/// Les images après lesquelles la carte ne lit plus rien d'une ancienne taille, celles où l'écran tait l'autre endroit, et celles qui
/// peuvent encore être en route entre la sortie du DLSS et l'écran.
const FINIES: u64 = 16;
const RECENTES: u64 = 4;
const EN_ROUTE: u64 = 2;
/// Les anciennes tailles gardées à la fois : une fenêtre qu'on étire en change à chaque image, on se passe alors du filtre.
const ANCIENNES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choix {
    Coupee,
    /// À l'écran quand notre réduction passe, sinon à la sortie du DLSS.
    AuMieux,
    AuDlss,
}

fn lu(valeur: Option<&str>) -> Choix {
    match valeur.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true") => Choix::AuMieux,
        Some("dlss") => Choix::AuDlss,
        _ => Choix::Coupee,
    }
}

fn choix() -> Choix {
    static CHOIX: OnceLock<Choix> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let choix = lu(std::env::var("LARP_HNH_NETTETE").ok().as_deref());
        if choix != Choix::Coupee {
            tracing::info!(?choix, "netteté (HNH, LARP_HNH_NETTETE) : notre filtre à la place de RCAS et de CAS, à la force réglée dans F10");
        }
        choix
    })
}

/// Les vecteurs de mouvement donnés au DLSS : leur texture, que les programmes peuvent lire, sa taille utile, et leur échelle vers des
/// points de l'image rendue.
#[derive(Clone, Copy)]
pub(crate) struct Vecteurs<'a> {
    pub texture: &'a ID3D12Resource,
    pub taille: [u32; 2],
    pub echelle: [f32; 2],
}

impl Vecteurs<'_> {
    /// (la forme sous laquelle les lire, d'un point de l'image à son vecteur, d'un vecteur à des points de l'image).
    fn vers(&self, image: [u32; 2]) -> Option<(DXGI_FORMAT, [f32; 2], [f32; 2])> {
        // SAFETY: une ressource vivante.
        let desc = unsafe { self.texture.GetDesc() };
        let forme = match desc.Format {
            DXGI_FORMAT_R16G16_TYPELESS | DXGI_FORMAT_R16G16_FLOAT => DXGI_FORMAT_R16G16_FLOAT,
            DXGI_FORMAT_R32G32_TYPELESS | DXGI_FORMAT_R32G32_FLOAT => DXGI_FORMAT_R32G32_FLOAT,
            _ => return None,
        };
        let rapport: [f32; 2] = std::array::from_fn(|i| self.taille[i] as f32 / image[i].max(1) as f32);
        let tient = desc.Width >= u64::from(self.taille[0]) && desc.Height >= self.taille[1];
        let bons = rapport.iter().chain(&self.echelle).all(|v| v.is_finite() && *v != 0.0);
        (tient && bons).then(|| (forme, rapport, [self.echelle[0] / rapport[0], self.echelle[1] / rapport[1]]))
    }
}

fn mots(taille: [u32; 2], force: f32, vers: [f32; 2], points: [f32; 2]) -> [u32; MOTS] {
    let f = f32::to_bits;
    [taille[0], taille[1], f(force), 0, f(vers[0]), f(vers[1]), f(points[0]), f(points[1])]
}

fn source(lumiere: bool, dessin: bool) -> String {
    format!("#define LUMIERE {}\n#define DESSIN {}\n{FILTRE}", u8::from(lumiere), u8::from(dessin))
}

/// Un programme de la carte et la table qu'il porte lui-même.
struct Programme {
    table: ID3D12RootSignature,
    fait: ID3D12PipelineState,
}

/// Ce que gardent les deux passages, pour la vie du programme.
struct Outils {
    vues: ID3D12DescriptorHeap,
    pas: u32,
    place: AtomicU32,
    calcul: OnceLock<Option<Programme>>,
    /// Le dessin compilé, le même pour tous les formats : son triangle, ses points.
    codes: OnceLock<windows::core::Result<[Vec<u8>; 2]>>,
    dessins: Mutex<Vec<(DXGI_FORMAT, Option<&'static Programme>)>>,
}

// SAFETY: des objets D3D12, qui se partagent entre les fils.
unsafe impl Send for Outils {}
// SAFETY: comme ci-dessus.
unsafe impl Sync for Outils {}

/// Un refus se dit une fois ; le chemin d'avant reprend.
fn refus(quoi: std::fmt::Arguments<'_>) {
    static DITS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let quoi = quoi.to_string();
    let mut dits = DITS.lock().unwrap_or_else(|e| e.into_inner());
    if !dits.contains(&quoi) {
        tracing::warn!("netteté (HNH) : {quoi} ; l'image se fait comme sans le réglage");
        dits.push(quoi);
    }
}

impl Outils {
    fn neufs(device: &ID3D12Device) -> windows::core::Result<Self> {
        let sorte = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: des créations simples.
        unsafe {
            Ok(Self {
                vues: device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: sorte,
                    NumDescriptors: PLACES * VUES,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })?,
                pas: device.GetDescriptorHandleIncrementSize(sorte),
                place: AtomicU32::new(0),
                calcul: OnceLock::new(),
                codes: OnceLock::new(),
                dessins: Mutex::default(),
            })
        }
    }

    fn calcul(&self, device: &ID3D12Device) -> Option<&Programme> {
        let faire = || -> windows::core::Result<Programme> {
            let code = crate::host::compile(&source(true, false), s!("calculer"), s!("cs_5_1"))?;
            // SAFETY: le programme compilé porte sa table ; tout vit pendant l'appel.
            unsafe {
                let table: ID3D12RootSignature = device.CreateRootSignature(0, &code)?;
                let fait = device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&table),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })?;
                Ok(Programme { table, fait })
            }
        };
        self.calcul.get_or_init(|| faire().map_err(|e| refus(format_args!("le programme du DLSS ({e})"))).ok()).as_ref()
    }

    /// Le dessin vers une cible de `format`, gardé pour la vie du programme (il y a trois formats en tout).
    fn dessin(&self, device: &ID3D12Device, format: DXGI_FORMAT) -> Option<&'static Programme> {
        let faire = || -> windows::core::Result<Programme> {
            let codes = self.codes.get_or_init(|| {
                let texte = source(false, true);
                let compiler = |entree: PCSTR, cible: PCSTR| crate::host::compile(&texte, entree, cible);
                Ok([compiler(s!("coin"), s!("vs_5_1"))?, compiler(s!("dessiner"), s!("ps_5_1"))?])
            });
            let [coin, point] = codes.as_ref().map_err(Clone::clone)?;
            let code = |b: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: b.as_ptr().cast(), BytecodeLength: b.len() };
            let mut melange = D3D12_BLEND_DESC::default();
            melange.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
            let mut cibles = [DXGI_FORMAT_UNKNOWN; 8];
            cibles[0] = format;
            // SAFETY: les programmes compilés portent la même table ; tout vit pendant l'appel.
            unsafe {
                let table: ID3D12RootSignature = device.CreateRootSignature(0, point)?;
                let fait = device.CreateGraphicsPipelineState(&D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&table),
                    VS: code(coin),
                    PS: code(point),
                    BlendState: melange,
                    SampleMask: u32::MAX,
                    RasterizerState: D3D12_RASTERIZER_DESC {
                        FillMode: D3D12_FILL_MODE_SOLID,
                        CullMode: D3D12_CULL_MODE_NONE,
                        DepthClipEnable: true.into(),
                        ..Default::default()
                    },
                    PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                    NumRenderTargets: 1,
                    RTVFormats: cibles,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    ..Default::default()
                })?;
                Ok(Programme { table, fait })
            }
        };
        let mut dessins = self.dessins.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, fait)) = dessins.iter().find(|(f, _)| *f == format) {
            return *fait;
        }
        let fait = faire().map_err(|e| refus(format_args!("le dessin vers le format {} ({e})", format.0))).ok();
        let fait = fait.map(|p| &*Box::leak(Box::new(p)));
        dessins.push((format, fait));
        fait
    }

    /// Tous les programmes d'avance : celui du DLSS, et `a_l_ecran` le dessin vers chaque format.
    fn preparer(&self, device: &ID3D12Device, a_l_ecran: bool) {
        self.calcul(device);
        for format in FORMATS.into_iter().filter(|_| a_l_ecran) {
            self.dessin(device, format);
        }
    }

    /// Les vues d'un passage, dans la place suivante ; rend son début.
    fn regarder(
        &self,
        device: &ID3D12Device,
        [image, vecteurs]: [(Option<&ID3D12Resource>, DXGI_FORMAT); 2],
        sortie: Option<(&ID3D12Resource, DXGI_FORMAT)>,
    ) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        let debut = self.place.fetch_add(1, Relaxed) % PLACES * VUES * self.pas;
        // SAFETY: des vues de ressources vivantes, ou nulles, dans une place dont les listes ont fini.
        unsafe {
            let base = self.vues.GetCPUDescriptorHandleForHeapStart().ptr + debut as usize;
            let a = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: base + (i * self.pas) as usize };
            for (i, (texture, format)) in [image, vecteurs].into_iter().enumerate() {
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
                };
                device.CreateShaderResourceView(texture, Some(&desc), a(i as u32));
                crate::shows::wrote(a(i as u32), texture, "as the HNH sharpener's view of what it reads");
            }
            if let Some((texture, format)) = sortie {
                let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
                };
                device.CreateUnorderedAccessView(texture, None::<&ID3D12Resource>, Some(&desc), a(2));
                crate::shows::wrote(a(2), Some(texture), "as the HNH sharpener's view of the upscaled picture");
            }
            D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.vues.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(debut) }
        }
    }

    /// Le calcul, de `image` (lisible) vers `sortie` (en écriture), toutes deux de `taille` et de `format`.
    #[allow(clippy::too_many_arguments)]
    fn calculer(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        programme: &Programme,
        [image, sortie]: [&ID3D12Resource; 2],
        format: DXGI_FORMAT,
        taille: [u32; 2],
        force: f32,
        vecteurs: Option<&Vecteurs<'_>>,
    ) {
        let suivis = vecteurs.and_then(|v| Some((v.texture, v.vers(taille)?)));
        let (forme, vers, points) = suivis.map_or((DXGI_FORMAT_R16G16_FLOAT, [0.0; 2], [0.0; 2]), |(_, v)| v);
        let lues = [(Some(image), format), (suivis.map(|(t, _)| t), forme)];
        let table = self.regarder(device, lues, Some((sortie, format)));
        let mots = mots(taille, force, vers, points);
        // SAFETY: une liste ouverte ; nos objets vivent autant que le programme, les images autant que la liste.
        unsafe {
            list.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            list.SetComputeRootSignature(&programme.table);
            list.SetPipelineState(&programme.fait);
            list.SetComputeRoot32BitConstants(0, MOTS as u32, mots.as_ptr().cast(), 0);
            list.SetComputeRootDescriptorTable(1, table);
            list.Dispatch(taille[0].div_ceil(8), taille[1].div_ceil(8), 1);
        }
    }

    /// Le dessin, de `image` (lisible, vue en `lue`) vers `cible`, une cible de rendu de `taille`.
    #[allow(clippy::too_many_arguments)]
    fn dessiner(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        programme: &Programme,
        (image, lue): (&ID3D12Resource, DXGI_FORMAT),
        cible: D3D12_CPU_DESCRIPTOR_HANDLE,
        taille: [u32; 2],
        force: f32,
    ) {
        let table = self.regarder(device, [(Some(image), lue), (None, DXGI_FORMAT_R16G16_FLOAT)], None);
        let mots = mots(taille, force, [0.0; 2], [0.0; 2]);
        let [large, haut] = taille;
        // SAFETY: une liste ouverte ; nos objets vivent autant que le programme, l'image et la cible autant que la liste.
        unsafe {
            list.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            list.SetGraphicsRootSignature(&programme.table);
            list.SetPipelineState(&programme.fait);
            list.SetGraphicsRoot32BitConstants(0, MOTS as u32, mots.as_ptr().cast(), 0);
            list.SetGraphicsRootDescriptorTable(1, table);
            list.OMSetRenderTargets(1, Some(&cible), false, None);
            list.RSSetViewports(&[D3D12_VIEWPORT { Width: large as f32, Height: haut as f32, MaxDepth: 1.0, ..Default::default() }]);
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: large as i32, bottom: haut as i32 }]);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.DrawInstanced(3, 1, 0, 0);
        }
    }
}

fn outils(device: &ID3D12Device) -> Option<&'static Outils> {
    static OUTILS: OnceLock<Option<Outils>> = OnceLock::new();
    OUTILS.get_or_init(|| Outils::neufs(device).map_err(|e| refus(format_args!("ses vues ({e})"))).ok()).as_ref()
}

/// Au départ du jeu (`crate::host::require_gameplay_device`) : les programmes d'ici et ceux de [`crate::hnh_ecran`], faits par un fil à
/// part. La première image les attendrait sinon, 50 à 200 ms sur le fil qui la présente. Ce qui manque encore se fait comme avant, à la
/// première image qui le demande.
pub(crate) fn preparer() {
    let ici = choix();
    let reflets = crate::rr::hnh_mouvement::chauffe_demandee();
    if ici == Choix::Coupee && !crate::hnh_ecran::voulu() && !reflets {
        return;
    }
    let faire = move || {
        let Some(host) = crate::host::host() else { return };
        let debut = Instant::now();
        if ici != Choix::Coupee && let Some(outils) = outils(&host.device) {
            outils.preparer(&host.device, ici == Choix::AuMieux);
        }
        crate::hnh_ecran::preparer(host);
        tracing::info!(ms = debut.elapsed().as_millis() as u64, "image (HNH) : programmes de la netteté et de la réduction prêts");
        if reflets {
            crate::rr::hnh_mouvement::prechauffer(&host.device);
        }
    };
    if let Err(e) = std::thread::Builder::new().name("hnh-image".into()).spawn(faire) {
        refus(format_args!("le fil qui prépare ses programmes ({e})"));
    }
}

/// Où le dernier passage s'est fait, pour F10 : 0 nulle part, 1 à la sortie du DLSS, 2 à l'écran.
static OU: AtomicU32 = AtomicU32::new(0);

/// Notre filtre à la place de RCAS et de CAS : de `image`, où le DLSS vient d'écrire, vers `sortie`, l'image du jeu, toutes deux en
/// écriture et laissées ainsi. Faux : éteint ou refusé, rien n'est enregistré, le filtre d'avant passe.
pub(crate) fn apres_dlss(
    host: &Host,
    list: &HostList,
    [image, sortie]: [&ID3D12Resource; 2],
    lumiere: bool,
    force: f32,
    vecteurs: Option<Vecteurs<'_>>,
) -> bool {
    if choix() == Choix::Coupee || !lumiere {
        return false;
    }
    let Some((outils, programme)) = outils(&host.device).and_then(|o| Some((o, o.calcul(&host.device)?))) else { return false };
    // SAFETY: une ressource vivante.
    let desc = unsafe { sortie.GetDesc() };
    crate::cardzones::own(list, "layer: HNH sharpening of DLSS's picture");
    let [lire, rendre] = around(image, crate::barriers::WHOLE, LAYOUT_UNORDERED_ACCESS, ACCESS_SHADER_RESOURCE);
    record_textures(&list.list, &[lire]);
    outils.calculer(
        &host.device,
        &list.list,
        programme,
        [image, sortie],
        desc.Format,
        [desc.Width as u32, desc.Height],
        force,
        vecteurs.as_ref(),
    );
    record_textures(&list.list, &[rendre]);
    OU.store(1, Relaxed);
    true
}

fn recente(derniere: u64, maintenant: u64, images: u64) -> bool {
    derniere != 0 && maintenant.saturating_sub(derniere) <= images
}

/// Ce que les deux endroits se disent, pour qu'une image ne soit jamais affinée deux fois : la dernière image où l'écran était prêt, et
/// la dernière affinée à la sortie du DLSS.
struct Relais {
    ecran: AtomicU64,
    sortie: AtomicU64,
}

static RELAIS: Relais = Relais { ecran: AtomicU64::new(0), sortie: AtomicU64::new(0) };

impl Relais {
    /// À la sortie du DLSS : l'écran s'en charge. Sinon, elle est affinée ici.
    fn a_la_sortie(&self, maintenant: u64) -> bool {
        let ecran = recente(self.ecran.load(Relaxed), maintenant, RECENTES);
        if !ecran {
            self.sortie.store(maintenant.max(1), Relaxed);
        }
        ecran
    }

    /// À l'écran, prêt : le dit, même s'il n'y a rien à affiner (un menu, un chargement), pour que la première image du jeu qui revient ne
    /// le soit pas aussi à la sortie du DLSS. Vrai si l'image est à affiner : elle vient du `dlss`, et aucune en route ne l'est déjà.
    fn a_l_ecran(&self, dlss: bool, maintenant: u64) -> bool {
        self.ecran.store(maintenant.max(1), Relaxed);
        dlss && !recente(self.sortie.load(Relaxed), maintenant, EN_ROUTE)
    }
}

/// L'image est affinée à la taille de l'écran : rien à faire à la sortie du DLSS, il écrit droit dans l'image du jeu. Si l'écran
/// s'arrête (changement de fenêtre, de réglage), le premier endroit reprend de lui-même après quelques images.
pub(crate) fn faite_a_l_ecran() -> bool {
    choix() != Choix::Coupee && RELAIS.a_la_sortie(crate::frame::current())
}

/// L'image réduite qui attend le filtre, et les anciennes tant que la carte peut encore les lire.
struct Brouillons {
    taille: [u32; 2],
    image: Option<ID3D12Resource>,
    vieux: Vec<(u64, ID3D12Resource)>,
}

// SAFETY: des ressources D3D12, qui se partagent entre les fils ; atteintes sous leur verrou.
unsafe impl Send for Brouillons {}

static BROUILLONS: Mutex<Brouillons> = Mutex::new(Brouillons { taille: [0; 2], image: None, vieux: Vec::new() });

fn brouillon(device: &ID3D12Device, taille: [u32; 2]) -> Option<ID3D12Resource> {
    let maintenant = crate::frame::current();
    let mut b = BROUILLONS.lock().unwrap_or_else(|e| e.into_inner());
    let gardees = b.vieux.len();
    b.vieux.retain(|(depuis, _)| maintenant.saturating_sub(*depuis) <= FINIES);
    if b.vieux.len() != gardees {
        // Leurs adresses peuvent resservir : les vues de cible qu'on en a gardées ne valent plus rien.
        invalidate_target_views();
    }
    if b.taille == taille {
        return b.image.clone();
    }
    if b.vieux.len() >= ANCIENNES {
        return None;
    }
    let ancienne = b.image.take();
    b.vieux.extend(ancienne.map(|i| (maintenant, i)));
    // Un refus se garde : on ne redemande pas la même texture à chaque image.
    b.taille = taille;
    b.image = texture_du_brouillon(device, taille).map_err(|e| refus(format_args!("l'image de {taille:?} ({e})"))).ok();
    b.image.clone()
}

fn texture_du_brouillon(device: &ID3D12Device, [large, haut]: [u32; 2]) -> windows::core::Result<ID3D12Resource> {
    let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(large),
        Height: haut,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: BROUILLON,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let mut faite: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, LUE, None, &mut faite)? };
    let faite = faite.ok_or_else(windows::core::Error::empty)?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &tas, &faite);
    Ok(faite)
}

/// Si l'écran peut affiner : le réglage, une force, et la chaîne d'images ordinaire (en HDR, ses nombres ne sont plus ceux que le filtre
/// attend).
fn sert_a_l_ecran(choix: Choix, force: f32, format: DXGI_FORMAT, hdr: bool) -> bool {
    choix == Choix::AuMieux && force > 0.0 && FORMATS.contains(&format) && !hdr
}

/// L'image du jeu réduite, puis affinée, dans `cible` (une cible de rendu de `taille` et de `format`, laissée ainsi).
///
/// `reduire(vers, format)` dessine l'image réduite dans la cible de rendu qu'on lui donne, de la même `taille`, et dit s'il l'a pu.
/// Éteint, à force 0, sans DLSS ou refusé : `reduire(cible, format)`, comme avant. La liste garde nos objets (tas de vues, table,
/// programme, cible, cadre) : qui dessine ensuite pose les siens.
pub(crate) fn a_l_ecran(
    host: &Host,
    list: &ID3D12GraphicsCommandList,
    cible: &ID3D12Resource,
    taille: [u32; 2],
    format: DXGI_FORMAT,
    reduire: impl Fn(&ID3D12Resource, DXGI_FORMAT) -> bool,
) -> bool {
    let (choix, force) = (choix(), crate::sharpen::strength());
    if !sert_a_l_ecran(choix, force, format, crate::hdr::hdr_active()) {
        return reduire(cible, format);
    }
    let device = &host.device;
    let pret = outils(device).and_then(|o| Some((o, o.dessin(device, format)?, brouillon(device, taille)?)));
    let Some((outils, programme, petite)) = pret else { return reduire(cible, format) };
    if !RELAIS.a_l_ecran(crate::sharpen::dlss_vient_de_passer(), crate::frame::current()) {
        return reduire(cible, format);
    }
    // SAFETY: une liste ouverte, une image à nous que seule cette liste touche.
    unsafe { list.ResourceBarrier(&[transition(&petite, LUE, D3D12_RESOURCE_STATE_RENDER_TARGET)]) };
    let reduite = reduire(&petite, BROUILLON);
    // SAFETY: comme ci-dessus.
    unsafe { list.ResourceBarrier(&[transition(&petite, D3D12_RESOURCE_STATE_RENDER_TARGET, LUE)]) };
    if !reduite {
        return reduire(cible, format);
    }
    outils.dessiner(device, list, programme, (&petite, BROUILLON), host.rtv(0, Some(cible), None), taille, force);
    OU.store(2, Relaxed);
    true
}

/// Pour F10 : où notre filtre passe. `None` : éteint, ou pas encore passé.
pub(crate) fn etat() -> Option<&'static str> {
    match (choix(), OU.load(Relaxed)) {
        (Choix::Coupee, _) | (_, 0) => None,
        (_, 1) => Some("HNH filter on DLSS's picture (linear HDR)."),
        _ => Some("HNH filter on the picture at the screen's size."),
    }
}

#[cfg(test)]
mod essais;
