//! Pose l'image de la fenêtre sur celle du jeu, avec sa transparence.
//!
//! L'image est un simple tampon que la carte lit pixel par pixel : pas de texture, pas de copie, rien à attendre entre les
//! deux chemins par lesquels une image part à l'écran (`Host::present`, et la génération d'images). Un tampon remplacé reste
//! en vie tant qu'une liste envoyée le lit : elle en garde une référence.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use super::places::Place;
use super::toile::Toile;

/// Elle apparaît en ce temps, sans à-coup.
const APPARAITRE: Duration = Duration::from_millis(110);

pub(super) const SOURCE: &str = r#"
ByteAddressBuffer pixels : register(t0);
cbuffer Params : register(b0) {
    int2 coin;
    uint2 taille;
    float papier;
    uint hdr;
    float opacite;
    uint vide;
};
float4 sommet(uint i : SV_VertexID) : SV_Position {
    float2 uv = float2(float(i & 1), float(i >> 1)) * 2.0;
    return float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}
float3 vers_pq(float3 nits) {
    float3 y = saturate(nits / 10000.0);
    float3 p = pow(y, 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), 78.84375);
}
// Ou lire le pixel p de la fenetre : toujours dans le tampon, que rien d'autre ne borne (la carte n'en connait que le debut).
// Elle calcule par carres de 2 x 2 : au bord, le pixel d'a cote, jete, fait quand meme ce calcul et cette lecture. Sans borne,
// une fenetre glissee sur un nombre impair faisait lire celui d'au-dessus (p.y = -1) 4 Gio plus loin, et la carte s'arrete
// quand elle n'a pas de memoire a cet endroit.
uint adresse(int2 p) {
    uint2 q = uint2(clamp(p, 0, int2(taille) - 1));
    return (q.y * taille.x + q.x) * 4u;
}
float4 pixel(float4 ou : SV_Position) : SV_Target {
    int2 p = int2(ou.xy) - coin;
    if (any(p < 0) || any(p >= int2(taille))) discard;
    uint c = pixels.Load(adresse(p));
    float4 t = float4(c & 255u, (c >> 8) & 255u, (c >> 16) & 255u, c >> 24) / 255.0;
    // Un ecran HDR10 : la meme conversion que celle de l'interface du jeu (planes.rs).
    if (hdr != 0u) {
        float3 nue = pow(saturate(t.rgb / max(t.a, 1e-4)), 2.2);
        float3 large = float3(
            0.6274039 * nue.r + 0.3292830 * nue.g + 0.0433131 * nue.b,
            0.0690973 * nue.r + 0.9195404 * nue.g + 0.0113623 * nue.b,
            0.0163914 * nue.r + 0.0880133 * nue.g + 0.8955953 * nue.b);
        t.rgb = vers_pq(large * papier) * t.a;
    }
    return t * opacite;
}
"#;

struct Image {
    tampon: ID3D12Resource,
    l: u32,
    h: u32,
    /// L'écran pour lequel elle est faite.
    ecran: [u32; 2],
    place: Place,
    depuis: Instant,
}

static IMAGE: Mutex<Option<Image>> = Mutex::new(None);
/// Les tampons déjà faits, et où les écrire : une image qui change souvent (un curseur qu'on glisse) les reprend tour à tour.
static TAMPONS: Mutex<Vec<Tampon>> = Mutex::new(Vec::new());

struct Tampon {
    tampon: ID3D12Resource,
    donnees: *mut u8,
    octets: u64,
}

// SAFETY: le pointeur est celui du tampon, tenu en mémoire tant que lui ; seul le fil qui dessine y écrit.
unsafe impl Send for Tampon {}

/// Plus personne ne le lit : ni l'image du moment, ni une liste envoyée à la carte (elle en garde une référence).
fn libre(t: &ID3D12Resource) -> bool {
    use windows::core::Interface;
    // SAFETY: une référence prise puis rendue ; le compte rendu ne sert qu'à choisir un tampon, jamais à libérer.
    unsafe {
        let brut: *mut std::ffi::c_void = t.as_raw();
        let table = &**(brut as *const *const windows::core::IUnknown_Vtbl);
        (table.AddRef)(brut);
        (table.Release)(brut) == 1
    }
}
/// La taille de la dernière image, pour situer la souris.
static TAILLE: AtomicU64 = AtomicU64::new(0);

/// Où est le coin d'une image de `taille` sur `ecran` : au milieu, ou là où on a mis la fenêtre. Elle ne quitte jamais
/// l'écran du moment, même devenu plus petit : seule son ombre en dépasse, donc sa barre s'attrape toujours.
pub(super) fn coin_de(place: Place, ecran: [u32; 2], taille: [f32; 2]) -> (f32, f32) {
    let (x, y) = place.unwrap_or((0.5, 0.5));
    let ombre = super::dessin::ombre(taille);
    let bord = |part: f32, ecran: u32, taille: f32, ombre: f32| {
        let ecran = ecran as f32;
        // Trop grande pour lui, c'est son coin en haut à gauche qui reste visible.
        (part * ecran - taille * 0.5).clamp(-ombre, (ecran - taille + ombre).max(-ombre)).round()
    };
    (bord(x, ecran[0], taille[0], ombre.0), bord(y, ecran[1], taille[1], ombre.1))
}

/// La place d'une image de `taille` dont le coin serait là, une fois ramenée à l'écran.
pub(super) fn place_de(coin: (f32, f32), ecran: [u32; 2], taille: [f32; 2]) -> (f32, f32) {
    let part = |(x, y): (f32, f32)| {
        let une = |coin: f32, ecran: u32, taille: f32| ((coin + taille * 0.5) / (ecran as f32).max(1.0)).clamp(0.0, 1.0);
        (une(x, ecran[0], taille[0]), une(y, ecran[1], taille[1]))
    };
    part(coin_de(Some(part(coin)), ecran, taille))
}

/// La taille de la dernière image faite, ombre comprise.
pub(super) fn taille() -> [f32; 2] {
    let t = TAILLE.load(Relaxed);
    [(t >> 32) as f32, (t & 0xFFFF_FFFF) as f32]
}

pub(super) fn coin(place: Place, ecran: [u32; 2]) -> (f32, f32) {
    coin_de(place, ecran, taille())
}

pub(super) fn deplacer(place: Place) {
    if let Some(i) = IMAGE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        i.place = place;
    }
}

/// Fermée : plus rien à poser, plus rien à garder.
pub(super) fn oublier() {
    *IMAGE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    TAMPONS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// La nouvelle image, faite pour `ecran` et sa `forme` (0 : aucune image du jeu n'est encore passée). Appelé par le fil qui dessine : le
/// programme de la carte se compile ici, jamais pendant qu'une image du jeu attend. Faux : elle ne se montrera pas.
pub(super) fn poser(toile: Toile, place: Place, ecran: [u32; 2], forme: i32) -> bool {
    TAILLE.store((toile.l as u64) << 32 | toile.h as u64, Relaxed);
    // Un essai ne touche jamais à la vraie carte. Dans ceux d'une autre caisse, `cfg!(test)` est faux ici : on attend donc
    // qu'une image du jeu soit passée par `record`. Demander l'hôte avant elle créerait la carte, et son profil de pilote.
    if cfg!(test) || forme == 0 {
        return true;
    }
    let Some(host) = crate::host::host() else { return false };
    if passe(&host.device).and_then(|p| p.programme(&host.device, DXGI_FORMAT(forme))).is_none() {
        super::IMPOSSIBLE.store(true, Relaxed);
        return false;
    }
    let octets = toile.octets();
    let taille = octets.len() as u64;
    let mut tampons = TAMPONS.lock().unwrap_or_else(|e| e.into_inner());
    // Une autre taille de fenêtre : les anciens ne servent plus.
    tampons.retain(|t| t.octets == taille);
    let k = tampons.iter().position(|t| libre(&t.tampon)).or_else(|| {
        let (tampon, donnees) = tampon_de(host, taille)?;
        // Quatre au plus : une liste qui tarde garde le sien, celui-ci ne sert alors qu'une fois.
        if tampons.len() == 4 {
            tampons.remove(0);
        }
        tampons.push(Tampon { tampon, donnees, octets: taille });
        Some(tampons.len() - 1)
    });
    // Plus de mémoire pour elle, cette fois : F4 réessaiera.
    let Some(k) = k else { return false };
    // SAFETY: le tampon, tenu en mémoire, fait cette taille ; personne ne le lit.
    unsafe { std::ptr::copy_nonoverlapping(octets.as_ptr(), tampons[k].donnees, octets.len()) };
    let tampon = tampons[k].tampon.clone();
    drop(tampons);
    let mut image = IMAGE.lock().unwrap_or_else(|e| e.into_inner());
    let depuis = image.as_ref().map_or_else(Instant::now, |i| i.depuis);
    *image = Some(Image { tampon, l: toile.l as u32, h: toile.h as u32, ecran, place, depuis });
    true
}

/// `LARP_HNH_MENU_SUR_CARTE=1` (coupé par défaut) : l'image de la fenêtre se garde dans la mémoire de la carte, où le
/// processeur l'écrit directement. Sans lui, elle est dans celle du PC, et la carte la relit à travers le bus à chaque image :
/// 2,0 ms en moyenne et 4,6 au pire tant que la fenêtre est ouverte (partie du 29 déc. 2026), contre 0,04 fermée.
fn sur_carte() -> bool {
    static SUR_CARTE: OnceLock<bool> = OnceLock::new();
    *SUR_CARTE.get_or_init(|| std::env::var("LARP_HNH_MENU_SUR_CARTE").is_ok_and(|v| v.trim() == "1"))
}

/// Un tampon de `taille` octets, que le processeur écrit et que la carte lit.
fn tampon_de(host: &crate::host::Host, taille: u64) -> Option<(ID3D12Resource, *mut u8)> {
    // (une carte que le processeur ne voit pas en entier, ou qui n'a plus de place : celle du PC, comme avant)
    let chez_elle = if sur_carte() { host.card_mapped_buffer(crate::hostmem::Pool::Upload, taille) } else { None };
    chez_elle.or_else(|| host.upload_buffer(crate::hostmem::Pool::Upload, taille))
}

/// De quoi la dessiner : une signature, et un programme par forme d'image.
pub(super) struct Passe {
    racine: ID3D12RootSignature,
    faits: Mutex<Vec<(i32, Option<ID3D12PipelineState>)>>,
}

// SAFETY: les objets de D3D12 se partagent entre fils.
unsafe impl Send for Passe {}
// SAFETY: comme au-dessus.
unsafe impl Sync for Passe {}

/// Ce que lit le programme de la carte.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Params {
    pub coin: [i32; 2],
    pub taille: [u32; 2],
    pub papier: f32,
    pub hdr: u32,
    pub opacite: f32,
    pub vide: u32,
}

const MOTS: u32 = (size_of::<Params>() / 4) as u32;

impl Passe {
    pub(super) fn new(device: &ID3D12Device) -> windows::core::Result<Passe> {
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV,
                Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: 0, RegisterSpace: 0 } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: MOTS },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
        ];
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
            ..Default::default()
        };
        // SAFETY: la description montre des paramètres vivants ; les octets du résultat servent avant d'être rendus.
        unsafe {
            let mut blob = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let octets = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            Ok(Passe { racine: device.CreateRootSignature(0, octets)?, faits: Mutex::default() })
        }
    }

    /// Il est déjà fait, et personne n'est en train d'en faire un : la présentation n'attend jamais.
    pub(super) fn pret(&self, format: DXGI_FORMAT) -> bool {
        self.faits.try_lock().is_ok_and(|faits| faits.iter().any(|f| f.0 == format.0 && f.1.is_some()))
    }

    fn programme(&self, device: &ID3D12Device, format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
        let mut faits = self.faits.lock().unwrap_or_else(|e| {
            self.faits.clear_poison();
            e.into_inner()
        });
        if let Some((_, p)) = faits.iter().find(|f| f.0 == format.0) {
            return p.clone();
        }
        let p = self.faire(device, format, SOURCE, s!("pixel")).inspect_err(|e| tracing::warn!(error = %e, format = format.0, "menu de mods : pas de programme pour poser la fenêtre")).ok();
        faits.push((format.0, p.clone()));
        p
    }

    /// Pour un essai : le programme `entree` de `source` à la place du vrai, pour cette forme d'image.
    #[cfg(test)]
    pub(super) fn remplacer(&self, device: &ID3D12Device, format: DXGI_FORMAT, source: &str, entree: windows::core::PCSTR) {
        let p = self.faire(device, format, source, entree).unwrap();
        *self.faits.lock().unwrap() = vec![(format.0, Some(p))];
    }

    fn faire(&self, device: &ID3D12Device, format: DXGI_FORMAT, source: &str, entree: windows::core::PCSTR) -> windows::core::Result<ID3D12PipelineState> {
        let sommet = crate::host::compile(source, s!("sommet"), s!("vs_5_1"))?;
        let pixel = crate::host::compile(source, entree, s!("ps_5_1"))?;
        let code = |octets: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: octets.as_ptr().cast(), BytecodeLength: octets.len() };
        let mut melange = D3D12_BLEND_DESC::default();
        // Les couleurs sont déjà multipliées par leur transparence.
        melange.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
        formats[0] = format;
        // SAFETY: la description montre des choses vivantes pendant l'appel ; la signature n'est qu'empruntée.
        unsafe {
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.racine),
                VS: code(&sommet),
                PS: code(&pixel),
                BlendState: melange,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC { FillMode: D3D12_FILL_MODE_SOLID, CullMode: D3D12_CULL_MODE_NONE, DepthClipEnable: true.into(), ..Default::default() },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            device.CreateGraphicsPipelineState(&desc)
        }
    }

    /// Dessine le tampon `pixels` dans `cible` (`ecran` pixels, prête à être dessinée). Faux si rien n'a pu l'être.
    pub(super) fn dessiner(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        cible: D3D12_CPU_DESCRIPTOR_HANDLE,
        format: DXGI_FORMAT,
        ecran: [u32; 2],
        pixels: u64,
        params: Params,
    ) -> bool {
        // La part de l'image qui est sur l'écran ; hors de lui, il n'y a rien à dessiner.
        let [x, y] = params.coin;
        let zone = RECT {
            left: x.clamp(0, ecran[0] as i32),
            top: y.clamp(0, ecran[1] as i32),
            right: (x + params.taille[0] as i32).clamp(0, ecran[0] as i32),
            bottom: (y + params.taille[1] as i32).clamp(0, ecran[1] as i32),
        };
        if zone.left >= zone.right || zone.top >= zone.bottom {
            return false;
        }
        let Some(programme) = self.programme(device, format) else { return false };
        // SAFETY: une liste ouverte, des objets vivants ; les constantes ont la taille annoncée par la signature.
        unsafe {
            list.SetGraphicsRootSignature(&self.racine);
            list.SetPipelineState(&programme);
            list.SetGraphicsRootShaderResourceView(0, pixels);
            list.SetGraphicsRoot32BitConstants(1, MOTS, (&raw const params).cast(), 0);
            list.OMSetRenderTargets(1, Some(&cible), false, None);
            list.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: ecran[0] as f32, Height: ecran[1] as f32, MinDepth: 0.0, MaxDepth: 1.0 }]);
            list.RSSetScissorRects(&[zone]);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY(4));
            list.DrawInstanced(3, 1, 0, 0);
        }
        true
    }
}

static PASSE: OnceLock<Option<Passe>> = OnceLock::new();

fn passe(device: &ID3D12Device) -> Option<&'static Passe> {
    PASSE
        .get_or_init(|| {
            Passe::new(device).inspect_err(|e| tracing::warn!(error = %e, "menu de mods : rien pour poser la fenêtre, elle ne se montre pas")).ok()
        })
        .as_ref()
}

pub(super) fn passer(back: &ID3D12Resource, avant: D3D12_RESOURCE_STATES, apres: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: un pointeur emprunté, que la barrière ne rend jamais.
                pResource: unsafe { std::mem::transmute_copy(back) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: avant,
                StateAfter: apres,
            }),
        },
    }
}

/// Pose la fenêtre sur `back`, qui attend une copie et la retrouve dans le même état. Rend le tampon lu, à garder jusqu'à
/// ce que la liste ait tourné.
pub(in super::super) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    format: DXGI_FORMAT,
    l: u32,
    h: u32,
) -> Option<ID3D12Resource> {
    // Une autre taille d'écran, ou une autre forme : le dessin est refait pour elle, et se montre un peu après.
    if super::noter_ecran(l, h, format.0) {
        return None;
    }
    let passe = PASSE.get()?.as_ref().filter(|p| p.pret(format))?;
    let (tampon, params) = {
        let image = IMAGE.lock().unwrap_or_else(|e| e.into_inner());
        let i = image.as_ref().filter(|i| i.ecran == [l, h])?;
        let (x, y) = coin_de(i.place, i.ecran, [i.l as f32, i.h as f32]);
        let hdr = crate::hdr::hdr_active();
        let params = Params {
            coin: [x as i32, y as i32],
            taille: [i.l, i.h],
            papier: if hdr { crate::hdr::paper_white() } else { 0.0 },
            hdr: hdr.into(),
            opacite: (i.depuis.elapsed().as_secs_f32() / APPARAITRE.as_secs_f32()).clamp(0.15, 1.0),
            vide: 0,
        };
        (i.tampon.clone(), params)
    };
    // SAFETY: une liste ouverte ; l'image de l'écran est vivante, et dans l'état que l'appelant annonce.
    let dessinee = unsafe {
        list.ResourceBarrier(&[passer(back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        let cible = host.rtv(0, Some(back), None);
        let dessinee = passe.dessiner(&host.device, list, cible, format, [l, h], tampon.GetGPUVirtualAddress(), params);
        list.ResourceBarrier(&[passer(back, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST)]);
        dessinee
    };
    dessinee.then_some(tampon)
}
