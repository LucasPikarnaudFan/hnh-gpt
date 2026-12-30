//! HNH, 29 déc. 2026 : la chaîne d'images juste à la taille de l'écran (`LARP_HNH_ECRAN_JUSTE=1` ; coupé par défaut).
//!
//! Le jeu calcule en 2560 x 1440 sur un écran de 1920 x 1080. Une chaîne plus grande que l'écran est recomposée par Windows,
//! images générées comprises : 0,21 ms de carte pour chaque image montrée, mesuré de dehors ce jour-là. Et le DLSS génère
//! toutes ces images en 1440p pour rien.
//!
//! Ici tout se calcule comme avant (DLSS vers 2560 x 1440, couleurs, points de feu), puis l'image est réduite par nous, une
//! seule fois, et la chaîne a la taille de l'écran, que le DLSS génère ou non. Ce réglage vaut donc `LARP_HNH_FLIP=1` et
//! `LARP_HNH_FLIP_GENERATION=1` ([`crate::hnh_flip`], dont la garde sert aussi : si le kit de NVIDIA refuse, la chaîne reprend
//! la taille de l'image), avec un autre filtre que celui de `crate::planes` : plus net, sans halo, et juste en lumière
//! (`hnh_ecran/reduire.hlsl`, essayé contre dix autres sur des mires).
//!
//! [`reduire`] prend la place du dessin qui réduit dans `crate::planes`, pour ses deux appelants, jamais les deux pour une même
//! image :
//! - la liste qui donne ses entrées au DLSS-G (`crate::dlssfg`) : il reçoit cette image-là, sans interface, et la chaîne en
//!   reçoit la copie ; la profondeur et les mouvements gardent la taille du calcul ;
//! - la présentation (`Host::present`), quand le DLSS ne génère pas.
//!
//! Une passe à la taille de l'écran (la netteté) se pose donc autour de `planes::record_scaled` : elle lui donne une image à
//! elle à la place de l'écran, et lit la réduction dedans. L'interface vient après tout cela, à la taille de l'écran : son plan
//! de 3840 x 2160 y tombe juste, quatre points pour un.
//!
//! Écran aussi grand que l'image, HDR, format inconnu, objet refusé par la carte : le chemin d'avant.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::{Result, s};

use crate::host::Host;

#[cfg(test)]
pub(crate) mod essais;

const SOURCE: &str = include_str!("hnh_ecran/reduire.hlsl");

/// Une image, sa taille, et le format dans lequel elle est lue ou écrite.
type Image<'a> = (&'a ID3D12Resource, [u32; 2], DXGI_FORMAT);

/// Le réglage. Sans lui, rien d'ici ne sert.
pub(crate) fn voulu() -> bool {
    static VOULU: OnceLock<bool> = OnceLock::new();
    *VOULU.get_or_init(|| {
        let voulu = std::env::var("LARP_HNH_ECRAN_JUSTE")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"));
        if voulu {
            tracing::info!(
                "écran juste (HNH, LARP_HNH_ECRAN_JUSTE) : une image plus grande que l'écran est réduite par nous, et la chaîne \
                 d'images a la taille de l'écran, aussi quand le DLSS génère"
            );
        }
        voulu
    })
}

/// La garde de [`crate::hnh_flip`] vient de rendre à la chaîne la taille de l'image, pour le reste de la partie.
pub(crate) fn coupee(pourquoi: &str) {
    if voulu() {
        tracing::warn!("écran juste (HNH, LARP_HNH_ECRAN_JUSTE) : réglage refusé, {pourquoi} ; Windows réduit de nouveau l'image");
    }
}

/// Combien d'images entre deux lectures de la taille de l'écran : une seconde environ.
const RELIRE: u32 = 30;

const fn tour(image: u32) -> bool {
    image % RELIRE == RELIRE - 1
}

/// La taille de l'écran de la fenêtre est à relire. Le chemin d'avant ne la relit que si l'image change de taille : une
/// fenêtre passée sur un autre écran, ou un autre mode d'écran, y garde l'ancienne.
pub(crate) fn a_relire() -> bool {
    static IMAGES: AtomicU32 = AtomicU32::new(0);
    voulu() && tour(IMAGES.fetch_add(1, Relaxed))
}

/// Les texels lus par sens : tous ceux que touche un Lanczos-3 élargi de ce rapport. Rien si ce n'est pas une réduction, ou
/// si elle dépasse la moitié (les quatre texels voisins ne diraient plus ce que couvre un point de l'écran).
fn lectures(de: [u32; 2], vers: [u32; 2]) -> Option<u32> {
    if de.contains(&0) || vers.contains(&0) {
        return None;
    }
    let rapport = (f64::from(de[0]) / f64::from(vers[0])).max(f64::from(de[1]) / f64::from(vers[1]));
    (rapport > 1.0 && rapport <= 2.01).then(|| (6.0 * rapport - 1e-6).ceil() as u32)
}

/// Une image simple de cette taille, qui se voit dans ce format : un de ceux d'un écran SDR, car en HDR et en virgule les valeurs
/// ne sont pas celles que le filtre attend. Rien n'est lu ni écrit hors d'elle.
fn simple((image, taille, format): Image<'_>, sauf: D3D12_RESOURCE_FLAGS) -> bool {
    let sans_type = match format {
        DXGI_FORMAT_R8G8B8A8_UNORM => DXGI_FORMAT_R8G8B8A8_TYPELESS,
        DXGI_FORMAT_B8G8R8A8_UNORM => DXGI_FORMAT_B8G8R8A8_TYPELESS,
        DXGI_FORMAT_R10G10B10A2_UNORM => DXGI_FORMAT_R10G10B10A2_TYPELESS,
        _ => return false,
    };
    // SAFETY: une question à une ressource vivante.
    let desc = unsafe { image.GetDesc() };
    desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && (desc.Width, desc.Height) == (u64::from(taille[0]), taille[1])
        && (desc.DepthOrArraySize, desc.SampleDesc.Count) == (1, 1)
        && (desc.Format == format || desc.Format == sans_type)
        && desc.Flags & sauf == D3D12_RESOURCE_FLAG_NONE
}

/// Les réductions que la carte peut ne pas avoir finies : ce qu'une liste nomme n'est repris qu'après autant d'autres. Une
/// image montrée en fait une, et la carte n'a que quelques images de retard (`crate::planes` compte de même).
const PLACES: u64 = 64;
/// Une ligne du journal toutes les tant d'images.
const LIGNE: u64 = 1800;

/// Deux dates de la carte par place, autour du dessin, et les microsecondes d'un tic.
struct Dates {
    tas: ID3D12QueryHeap,
    lues: ID3D12Resource,
    ici: *const u64,
    tic: f64,
}

struct Passe {
    device: ID3D12Device,
    racine: ID3D12RootSignature,
    sommet: Vec<u8>,
    /// Une vue lue et une cible par place.
    vues: ID3D12DescriptorHeap,
    cibles: ID3D12DescriptorHeap,
    pas: [usize; 2],
    /// Un dessin par format et par nombre de lectures ; rien si la carte l'a refusé.
    programmes: Vec<(i32, u32, Option<ID3D12PipelineState>)>,
    /// Le texte compilé pour chaque nombre de lectures : le même pour tous les formats.
    points: Vec<(u32, Vec<u8>)>,
    dates: Option<Dates>,
    faites: u64,
    /// Depuis la dernière ligne du journal : les temps relevés, leur somme et le plus long, en microsecondes.
    temps: (u32, f64, f64),
    /// Ce que le journal a dit de la dernière image (prise ou non, tailles), et combien de fois il l'a dit.
    dit: Option<(bool, [u32; 2], [u32; 2])>,
    dites: u32,
}

// SAFETY: des objets sans fil attitré, et une mémoire à nous, lue sous le verrou de celui qui tient la passe.
unsafe impl Send for Passe {}

fn tas(sorte: D3D12_HEAP_TYPE) -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() }
}

impl Dates {
    fn neuves(device: &ID3D12Device, hz: u64) -> Result<Dates> {
        let mut tas_dates: Option<ID3D12QueryHeap> = None;
        let mut lues: Option<ID3D12Resource> = None;
        let mut ici = std::ptr::null_mut();
        // SAFETY: des créations simples ; le tampon reste ouvert tant qu'il vit.
        unsafe {
            let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2 * PLACES as u32, ..Default::default() };
            device.CreateQueryHeap(&desc, &mut tas_dates)?;
            let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(16 * PLACES) };
            let etat = D3D12_RESOURCE_STATE_COPY_DEST;
            device.CreateCommittedResource(&tas(D3D12_HEAP_TYPE_READBACK), D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut lues)?;
            let (Some(tas), Some(lues)) = (tas_dates, lues) else { return Err(windows::core::Error::empty()) };
            lues.Map(0, None, Some(&mut ici))?;
            Ok(Dates { tas, lues, ici: ici.cast(), tic: 1e6 / hz as f64 })
        }
    }

    /// Les microsecondes de la réduction qui a eu cette place la dernière fois ; rien si elle n'a jamais servi.
    fn relire(&self, place: u64) -> Option<f64> {
        // SAFETY: notre tampon, ouvert, et une place dedans ; deux nombres, valides quoi qu'il y ait.
        let [avant, apres] = [0, 1].map(|k| unsafe { self.ici.add((2 * place + k) as usize).read_volatile() });
        (avant != 0 && apres > avant).then(|| (apres - avant) as f64 * self.tic).filter(|us| *us < 100_000.0)
    }
}

impl Passe {
    /// `hz` : les tics par seconde de la file qui portera les listes (0 : sans dates).
    fn neuve(device: &ID3D12Device, hz: u64) -> Result<Passe> {
        let sommet = crate::host::compile(&format!("#define LECTURES 8\n{SOURCE}"), s!("coin"), s!("vs_5_1"))?;
        let sortes = [
            (D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE),
            (D3D12_DESCRIPTOR_HEAP_TYPE_RTV, D3D12_DESCRIPTOR_HEAP_FLAG_NONE),
        ];
        // SAFETY: des créations simples ; le programme porte sa signature.
        unsafe {
            let tas = |(sorte, drapeaux)| {
                device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: sorte,
                    NumDescriptors: PLACES as u32,
                    Flags: drapeaux,
                    ..Default::default()
                })
            };
            Ok(Passe {
                racine: device.CreateRootSignature(0, &sommet)?,
                vues: tas(sortes[0])?,
                cibles: tas(sortes[1])?,
                pas: sortes.map(|(sorte, _)| device.GetDescriptorHandleIncrementSize(sorte) as usize),
                device: device.clone(),
                sommet,
                programmes: Vec::new(),
                points: Vec::new(),
                dates: if hz != 0 { Dates::neuves(device, hz).ok() } else { None },
                faites: 0,
                temps: (0, 0.0, 0.0),
                dit: None,
                dites: 0,
            })
        }
    }

    fn programme(&mut self, format: DXGI_FORMAT, lectures: u32) -> Option<ID3D12PipelineState> {
        if let Some((.., fait)) = self.programmes.iter().find(|p| (p.0, p.1) == (format.0, lectures)) {
            return fait.clone();
        }
        let fait = self.faire(format, lectures).map_err(|e| {
            tracing::warn!(error = %e, format = format.0, lectures, "écran juste (HNH) : dessin refusé ; la réduction d'avant sert à la place");
        });
        self.programmes.push((format.0, lectures, fait.clone().ok()));
        fait.ok()
    }

    /// Tous les dessins des écrans connus.
    fn preparer(&mut self) {
        for (format, lectures) in connus() {
            self.programme(format, lectures);
        }
    }

    fn faire(&mut self, format: DXGI_FORMAT, lectures: u32) -> Result<ID3D12PipelineState> {
        if self.points.iter().all(|p| p.0 != lectures) {
            let point = crate::host::compile(&format!("#define LECTURES {lectures}\n{SOURCE}"), s!("reduire"), s!("ps_5_1"))?;
            self.points.push((lectures, point));
        }
        let point = self.points.iter().find(|p| p.0 == lectures).map_or(&[][..], |p| &p.1);
        let code = |octets: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: octets.as_ptr().cast(), BytecodeLength: octets.len() };
        let mut melange = D3D12_BLEND_DESC::default();
        melange.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
        let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
        formats[0] = format;
        // SAFETY: la description montre des données vivantes pendant l'appel.
        unsafe {
            self.device.CreateGraphicsPipelineState(&D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.racine),
                VS: code(&self.sommet),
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
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            })
        }
    }

    /// Enregistre la réduction de `image` (lisible par un dessin) dans toute `sortie` (une cible de dessin). Faux : rien n'est
    /// enregistré.
    ///
    /// # Safety
    /// Une liste ouverte ; les deux images vivent jusqu'à ce que la carte ait fini. Elle finit chaque liste avant que [`PLACES`]
    /// autres réductions soient enregistrées.
    unsafe fn poser(&mut self, liste: &ID3D12GraphicsCommandList, image: Image<'_>, sortie: Image<'_>) -> bool {
        let ((lue, de, vue), (ecrite, vers, format)) = (image, sortie);
        let possible = |_: &u32| simple(image, D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE) && simple(sortie, D3D12_RESOURCE_FLAG_NONE);
        let Some(lectures) = lectures(de, vers).filter(possible) else { return false };
        let Some(programme) = self.programme(format, lectures) else { return false };
        self.faites += 1;
        let place = self.faites % PLACES;
        if let Some(us) = self.dates.as_ref().and_then(|d| d.relire(place)) {
            let (combien, somme, long) = self.temps;
            self.temps = (combien + 1, somme + us, long.max(us));
        }
        let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: vue,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
        };
        let cible = D3D12_RENDER_TARGET_VIEW_DESC { Format: format, ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D, ..Default::default() };
        let pas = [0, 1].map(|a| (f64::from(de[a]) / f64::from(vers[a])) as f32);
        let mots = [pas[0].to_bits(), pas[1].to_bits(), de[0] - 1, de[1] - 1];
        let [largeur, hauteur] = vers;
        let k = place as usize;
        // SAFETY: celle de l'appelant ; la place est dans nos tas, et la carte n'y lit plus.
        unsafe {
            let ici = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.vues.GetCPUDescriptorHandleForHeapStart().ptr + k * self.pas[0] };
            let table = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.vues.GetGPUDescriptorHandleForHeapStart().ptr + (k * self.pas[0]) as u64 };
            let la = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cibles.GetCPUDescriptorHandleForHeapStart().ptr + k * self.pas[1] };
            self.device.CreateShaderResourceView(lue, Some(&vue), ici);
            self.device.CreateRenderTargetView(ecrite, Some(&cible), la);
            if let Some(d) = &self.dates {
                liste.EndQuery(&d.tas, D3D12_QUERY_TYPE_TIMESTAMP, 2 * place as u32);
            }
            liste.SetDescriptorHeaps(&[Some(self.vues.clone())]);
            liste.SetGraphicsRootSignature(&self.racine);
            liste.SetPipelineState(&programme);
            liste.SetGraphicsRootDescriptorTable(0, table);
            liste.SetGraphicsRoot32BitConstants(1, mots.len() as u32, mots.as_ptr().cast(), 0);
            liste.OMSetRenderTargets(1, Some(&la), false, None);
            liste.RSSetViewports(&[D3D12_VIEWPORT { Width: largeur as f32, Height: hauteur as f32, MaxDepth: 1.0, ..Default::default() }]);
            liste.RSSetScissorRects(&[RECT { left: 0, top: 0, right: largeur as i32, bottom: hauteur as i32 }]);
            liste.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY(4));
            liste.DrawInstanced(3, 1, 0, 0);
            if let Some(d) = &self.dates {
                liste.EndQuery(&d.tas, D3D12_QUERY_TYPE_TIMESTAMP, 2 * place as u32 + 1);
                liste.ResolveQueryData(&d.tas, D3D12_QUERY_TYPE_TIMESTAMP, 2 * place as u32, 2, &d.lues, 16 * place);
            }
        }
        true
    }
}

/// Les écrans connus : du 2K sur un écran de 1080 lignes, de la 4K sur l'un ou l'autre, dans les trois formats d'un écran ordinaire.
fn connus() -> impl Iterator<Item = (DXGI_FORMAT, u32)> {
    let formats = [DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM];
    let tailles = [([2560, 1440], [1920, 1080]), ([3840, 2160], [1920, 1080]), ([3840, 2160], [2560, 1440])];
    tailles.into_iter().filter_map(|(de, vers)| lectures(de, vers)).flat_map(move |l| formats.map(|f| (f, l)))
}

/// Rien : pas encore demandée, ou refusée.
static PASSE: Mutex<Option<Option<Passe>>> = Mutex::new(None);

fn passe(host: &Host) -> Option<Passe> {
    Passe::neuve(&host.device, host.graphics_timestamp_frequency().unwrap_or(0))
        .map_err(|e| tracing::warn!(error = %e, "écran juste (HNH) : objets refusés ; la réduction d'avant sert à la place"))
        .ok()
}

/// Les dessins des écrans connus, faits par un fil à part au départ du jeu ([`crate::hnh_nettete::preparer`]), sans le verrou : une image
/// qui arrive avant la fin fait le sien, comme avant, et ceux d'ici sont lâchés sans avoir servi. Un autre écran a son dessin à sa
/// première image, comme avant.
pub(crate) fn preparer(host: &Host) {
    if voulu() && let Some(mut prete) = passe(host) {
        prete.preparer();
        PASSE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(Some(prete));
    }
}

/// Réduit `image` (lisible par un dessin) dans toute `sortie` (une cible de dessin). Faux : rien n'est enregistré, et l'appelant
/// fait comme avant ; toujours faux sans le réglage. Pose dans la liste ce que demande un dessin et ne remet rien. Sous le verrou
/// de la présentation.
pub(crate) fn reduire(host: &Host, list: &ID3D12GraphicsCommandList, image: Image<'_>, sortie: Image<'_>) -> bool {
    if !voulu() || crate::hdr::hdr_active() {
        return false;
    }
    let mut tenue = PASSE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(passe) = tenue.get_or_insert_with(|| passe(host)) else { return false };
    // SAFETY: celle de l'appelant ; une réduction par image montrée, et la carte n'a que quelques images de retard.
    let faite = unsafe { passe.poser(list, image, sortie) };
    let ((_, de, _), (_, taille, format)) = (image, sortie);
    if passe.dit != Some((faite, de, taille)) && passe.dites < 16 {
        passe.dit = Some((faite, de, taille));
        passe.dites += 1;
        tracing::info!(
            image = ?de,
            ecran = ?taille,
            format = format.0,
            lectures_par_sens = lectures(de, taille),
            "écran juste (HNH) : {}",
            if faite { "image réduite par nous, la chaîne a la taille de l'écran" } else { "image laissée à la réduction d'avant" }
        );
    }
    if faite && passe.faites % LIGNE == 0 {
        let (combien, somme, long) = std::mem::take(&mut passe.temps);
        tracing::info!(
            "écran juste (HNH) : {}x{} vers {}x{}, réduction {:.3} ms de carte par image (au plus {:.3}, {combien} relevées)",
            de[0],
            de[1],
            taille[0],
            taille[1],
            somme / f64::from(combien.max(1)) / 1000.0,
            long / 1000.0,
        );
    }
    faite
}
