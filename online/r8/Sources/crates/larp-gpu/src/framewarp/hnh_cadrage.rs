//! HNH, 29 déc. 2026 : notre propre calcul pour tourner l'image finie vers là où la souris regarde
//! maintenant (`LARP_HNH_CADRAGE=1`, avec la ligne de F10 ; coupé par défaut).
//!
//! Le suivi de la souris et de la manette, la prévision et les verrous sont ceux de [`super`]. Seul le
//! fichier de NVIDIA (`nvngx_latewarp.dll`), qui n'est pas sur ce PC, est remplacé : même image lue (celle
//! du jeu, sans l'interface), même image rendue, mêmes états, mêmes durées de vie.
//!
//! La caméra tourne autour de l'œil, sans avancer : un point de l'image d'arrivée se lit dans l'image du jeu
//! par une projection de neuf nombres, sans la profondeur, et rien n'est découvert au milieu de l'image. Au
//! bord, ce que le jeu n'a pas dessiné est rempli en miroir, dans le même programme.
//!
//! `LARP_HNH_CADRAGE_TARD=1`, en plus : la rotation est prise quand la carte commence ce calcul, et non quand
//! la liste est écrite (une vingtaine de millisecondes plus tôt quand la carte est pleine). Le fil de la
//! souris la tient à jour dans une mémoire que la carte lit ([`Attente`]) ; un tout petit programme la fige,
//! et l'image comme le champ donné au DLSS-G lisent ce qu'il a figé : ils disent donc la même chose.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use super::{Prediction, View, WarpState, field::Field, orbit_view, radial_clamp, slow_fade, transition};

fn allume(nom: &str) -> bool {
    std::env::var(nom).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
}

/// C'est notre calcul qui sert, et non le fichier de NVIDIA.
pub(super) fn voulu() -> bool {
    static VOULU: OnceLock<bool> = OnceLock::new();
    *VOULU.get_or_init(|| allume("LARP_HNH_CADRAGE"))
}

/// La rotation est prise par la carte, au dernier moment.
pub(super) fn tard() -> bool {
    static TARD: OnceLock<bool> = OnceLock::new();
    *TARD.get_or_init(|| voulu() && allume("LARP_HNH_CADRAGE_TARD"))
}

/// Avec les images ajoutées du DLSS-G, notre calcul ne tourne rien sans `LARP_FRAME_WARP_WITH_FG=1` : ce que le kit
/// fait de deux images tournées d'un angle différent n'a pas été vu en jeu. Le chemin de NVIDIA garde sa règle.
pub(super) fn generation_d_office(a_nous: bool) -> bool {
    !a_nous
}

/// Le calcul n'a pas pu être fait sur cette carte : il ne sert plus de la partie.
static REFUSE: AtomicBool = AtomicBool::new(false);

pub(super) fn refuse() -> bool {
    REFUSE.load(Relaxed)
}

/// Où [`super::record_warp`] laisse l'image tournée : copiable, comme avant, et lisible par un programme,
/// pour que `LARP_HNH_FLIP` puisse la réduire à la taille de l'écran.
pub(super) fn repos() -> D3D12_RESOURCE_STATES {
    if voulu() {
        D3D12_RESOURCE_STATE_COPY_SOURCE | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE
    } else {
        D3D12_RESOURCE_STATE_COPY_SOURCE
    }
}

/// En sortie 3840x2160 le jeu dessine l'interface dans la scène quand il ne donne pas de plan à part : la
/// tourner ferait bouger le viseur. Le chemin de NVIDIA reste comme il était.
pub(crate) fn interface_a_part(sans_plan: bool, taille: [u32; 2]) -> bool {
    let dedans = voulu() && dans_l_image(sans_plan, taille);
    if dedans {
        super::note(WarpState::InPicture);
    }
    !dedans
}

fn dans_l_image(sans_plan: bool, taille: [u32; 2]) -> bool {
    sans_plan && taille == [3840, 2160]
}

// ---------------------------------------------------------------------------------------------------------
// De combien l'image peut tourner
// ---------------------------------------------------------------------------------------------------------

/// Le plus que l'image tourne si le joueur n'a rien choisi, en degrés, à la première personne.
pub(super) const PORTEE: f32 = 4.0;

/// Le plus que l'image tourne, en radians. À pied, un peu moins : le personnage glisse avec l'image. En
/// véhicule, la moitié. Le zoom le réduit d'autant : c'est un nombre de points à l'écran. La cadence ne le
/// réduit pas, au contraire du chemin de NVIDIA : moins il y a d'images, plus il y a de retard à rattraper.
pub(super) fn limite(portee: f64, premiere: bool, vehicule: bool, fov: f64) -> f64 {
    let part = if premiere {
        1.0
    } else if vehicule {
        0.5
    } else {
        0.85
    };
    portee.to_radians() * part * (fov / 0.95).clamp(0.3, 1.0)
}

// ---------------------------------------------------------------------------------------------------------
// La projection
// ---------------------------------------------------------------------------------------------------------

/// D'une image à l'autre quand la caméra tourne sur place. Un point `s` (de -0,5 à 0,5 en travers de l'image,
/// y vers le bas) va en `s + (e.xy - s e.z) / (1 + e.z)`, où `e = (s.x, s.y, 1) · m`. C'est l'écart qui est
/// tenu, et non la projection : sans rotation la matrice est nulle, et l'image rendue est la même au bit.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Ecart(pub(super) [[f32; 4]; 3]);

impl Ecart {
    /// Rien si les deux vues n'ont pas le même œil et le même objectif, ou si un coin passe derrière.
    pub(super) fn entre(de: &View, vers: &View) -> Option<Self> {
        if de.to_world[3] != vers.to_world[3] || de.to_clip != vers.to_clip || de.from_clip != vers.from_clip {
            return None;
        }
        if de.to_world == vers.to_world {
            return Some(Self::default());
        }
        // Lignes et colonnes x, y et w : sur place, la profondeur ne compte pas.
        let m = de.clip_to_clip_of(vers);
        let a = [0, 1, 3].map(|i| [m[i][0], m[i][1], m[i][3]]);
        // De « -1 à 1, y vers le haut » à « -0,5 à 0,5, y vers le bas ».
        let b = [
            [a[0][0], -a[0][1], 2.0 * a[0][2]],
            [-a[1][0], a[1][1], -2.0 * a[1][2]],
            [0.5 * a[2][0], -0.5 * a[2][1], a[2][2]],
        ];
        let w = b[2][2];
        if !w.is_finite() || w <= 0.1 {
            return None;
        }
        let mut e = [[0.0f32; 4]; 3];
        for (i, ligne) in b.iter().enumerate() {
            for (j, v) in ligne.iter().enumerate() {
                e[i][j] = (v / w - f64::from(u8::from(i == j))) as f32;
            }
        }
        let e = Self(e);
        // 1 + e.z est droit en travers de l'image : ses extrêmes sont aux coins.
        let tient = |x: f64, y: f64| {
            let [u, v] = e.point([x, y]);
            e.profondeur([x, y]) > 0.1 && u.is_finite() && v.is_finite()
        };
        (tient(-0.5, -0.5) && tient(0.5, -0.5) && tient(-0.5, 0.5) && tient(0.5, 0.5)).then_some(e)
    }

    fn ligne(&self, s: [f64; 2], j: usize) -> f64 {
        let m = |i: usize| f64::from(self.0[i][j]);
        s[0] * m(0) + s[1] * m(1) + m(2)
    }

    fn profondeur(&self, s: [f64; 2]) -> f64 {
        1.0 + self.ligne(s, 2)
    }

    /// Où va un point, comme le programme le calcule.
    pub(super) fn point(&self, s: [f64; 2]) -> [f64; 2] {
        let w = self.ligne(s, 2);
        [0, 1].map(|j| s[j] + (self.ligne(s, j) - s[j] * w) / (1.0 + w))
    }
}

/// La caméra tournée sur place de tant de radians, vers la droite et vers le haut. Sans rotation, la même exactement.
pub(super) fn visee(vue: &View, [droite, haut]: [f64; 2]) -> View {
    if droite == 0.0 && haut == 0.0 { *vue } else { orbit_view(vue, droite, haut, 0.0) }
}

/// De l'image d'arrivée à celle du jeu, et retour. Le champ du DLSS-G donne les deux.
pub(super) fn ecarts(rendue: &View, visee: &View) -> Option<[Ecart; 2]> {
    Some([Ecart::entre(visee, rendue)?, Ecart::entre(rendue, visee)?])
}

// ---------------------------------------------------------------------------------------------------------
// Les programmes de la carte
// ---------------------------------------------------------------------------------------------------------

/// Les octets d'une paire d'[`Ecart`].
const PAIRE: usize = 96;
/// Une place de la mémoire que le processeur écrit : le numéro du dernier jeu entier, puis quatre jeux.
const PLACE_VENUE: u64 = 1024;
const JEUX: u32 = 4;
const PREMIER_JEU: usize = 256;
/// Une place de la mémoire de la carte.
const PLACE_FIGEE: u64 = 256;
/// Les listes qui peuvent être en route ensemble.
const PLACES: usize = 8;
/// L'image, sa sortie ; l'image encore (jamais lue), le champ.
const VUES: u32 = 4;
const LU: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const ECRIT: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

const COMMUN: &str = r#"
cbuffer Reglage : register(b0) {
    float4 m0, m1, m2;
    float2 taille, inverse;
};
#if TARD
ByteAddressBuffer fige : register(t1);
#endif

// De combien un point se deplace ; `s` et la reponse en part de l'image. `sens` : 0 vers l'image du jeu, 48 vers celle d'arrivee.
float2 ecart(float2 s, uint sens) {
#if TARD
    float4 a = asfloat(fige.Load4(sens)), b = asfloat(fige.Load4(sens + 16)), c = asfloat(fige.Load4(sens + 32));
#else
    float4 a = m0, b = m1, c = m2;
#endif
    float3 e = s.x * a.xyz + s.y * b.xyz + c.xyz;
    return (e.xy - s * e.z) / (1.0 + e.z);
}
"#;

/// L'image. Douze points autour de celui qu'on cherche, pesés pour rester nets (Catmull-Rom sans les coins),
/// et jamais plus clairs ni plus sombres que les quatre plus proches : pas de liseré. Sur un point entier, les
/// poids sont 0 et 1 : c'est une copie. Les valeurs sont celles qui sont rangées, sans passer par la lumière.
const IMAGE: &str = r#"
Texture2D<float4> image : register(t0);
RWTexture2D<float4> sortie : register(u0);

float4 poids(float t) {
    float u = t * t, v = u * t;
    return float4(u - 0.5 * (v + t), 1.0 + 1.5 * v - 2.5 * u, 0.5 * t + 2.0 * u - 1.5 * v, 0.5 * (v - u));
}

int2 miroir(int2 p) {
    int2 n = int2(taille);
    return clamp(min(max(p, -1 - p), 2 * n - 1 - p), 0, n - 1);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float2 p = float2(id.xy);
    if (any(p >= taille)) return;
    float2 g = p + taille * ecart((p + 0.5) * inverse - 0.5, 0);
    float2 b = floor(g), t = g - b;
    float4 x = poids(t.x), y = poids(t.y);
    float4 somme = 0.0, bas = 3.4e38, haut = -3.4e38;
    float total = 0.0;
    [unroll] for (int j = 0; j < 4; j++) {
        [unroll] for (int i = 0; i < 4; i++) {
            bool a = i == 1 || i == 2, c = j == 1 || j == 2;
            if (a || c) {
                float4 v = image.Load(int3(miroir(int2(b) + int2(i - 1, j - 1)), 0));
                float w = x[i] * y[j];
                somme += w * v;
                total += w;
                if (a && c) {
                    bas = min(bas, v);
                    haut = max(haut, v);
                }
            }
        }
    }
    sortie[id.xy] = clamp(somme / total, bas, haut);
}
"#;

/// Le champ du DLSS-G, comme [`super::field`] : le déplacement vers l'image du jeu, puis le retour.
const CHAMP: &str = r#"
RWTexture2D<float4> champ : register(u0);

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float2 p = float2(id.xy);
    if (any(p >= taille)) return;
    float2 s = (p + 0.5) * inverse - 0.5;
    champ[id.xy] = float4(ecart(s, 0), ecart(s, 48));
}
"#;

/// Fige le dernier jeu entier que le fil de la souris a écrit.
const FIGER: &str = r#"
ByteAddressBuffer venu : register(t1);
RWByteAddressBuffer fige : register(u1);

[numthreads(1, 1, 1)]
void main() {
    uint jeu = 256 + 96 * (venu.Load(0) & 3);
    [unroll] for (uint i = 0; i < 96; i += 16) fige.Store4(i, venu.Load4(jeu + i));
}
"#;

#[repr(C)]
struct Reglage {
    ecart: Ecart,
    taille: [f32; 2],
    inverse: [f32; 2],
}

const MOTS: u32 = (size_of::<Reglage>() / 4) as u32;

impl Reglage {
    fn neuf(ecart: Ecart, taille: [u32; 2]) -> Self {
        let taille = taille.map(|n| n as f32);
        Self { ecart, taille, inverse: taille.map(f32::recip) }
    }
}

/// Le format sous lequel une image se lit et s'écrit sans que ses valeurs changent ; rien pour les autres.
fn vue(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match format {
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_TYPELESS | DXGI_FORMAT_B8G8R8A8_UNORM => DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_TYPELESS | DXGI_FORMAT_R10G10B10A2_UNORM => DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R16G16B16A16_TYPELESS | DXGI_FORMAT_R16G16B16A16_FLOAT => DXGI_FORMAT_R16G16B16A16_FLOAT,
        _ => return None,
    })
}

/// Le format commun de l'image du jeu et de la sortie, si ce calcul sait lire l'une et écrire l'autre.
fn format_commun(source: &D3D12_RESOURCE_DESC, sortie: &D3D12_RESOURCE_DESC, taille: [u32; 2]) -> Option<DXGI_FORMAT> {
    let simple = |d: &D3D12_RESOURCE_DESC| {
        d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
            && (d.DepthOrArraySize, d.MipLevels, d.SampleDesc.Count) == (1, 1, 1)
            && (d.Width, d.Height) == (u64::from(taille[0]), taille[1])
    };
    let format = vue(source.Format)?;
    (simple(source)
        && simple(sortie)
        && taille[0] > 1
        && taille[1] > 1
        && !source.Flags.contains(D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE)
        && sortie.Flags.contains(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
        && vue(sortie.Format) == Some(format))
    .then_some(format)
}

fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64) -> windows::core::Result<ID3D12Resource> {
    let monte = sorte == D3D12_HEAP_TYPE_UPLOAD;
    let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: octets,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: if monte { D3D12_RESOURCE_FLAG_NONE } else { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS },
        ..Default::default()
    };
    let etat = if monte { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COMMON };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple, d'une taille fixe.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait)? };
    fait.ok_or_else(windows::core::Error::empty)
}

/// La mémoire que le fil de la souris écrit et que la carte lit, une place par liste en route.
struct Tardif {
    venue: ID3D12Resource,
    debut: *mut u8,
    figee: ID3D12Resource,
    figer: ID3D12PipelineState,
    champ: ID3D12PipelineState,
}

/// Le calcul, ses vues et ses places. Tenu par le moteur du recalage, sous son verrou.
pub(super) struct Programme {
    racine: ID3D12RootSignature,
    image: ID3D12PipelineState,
    tas: ID3D12DescriptorHeap,
    pas: u32,
    places: [Arc<()>; PLACES],
    tardif: Option<Tardif>,
}

// SAFETY: des objets de Direct3D sans fil attitré, et une mémoire à nous, écrite place par place : une place n'est
// donnée que sous le verrou du recalage, et seulement quand plus personne ne la tient.
unsafe impl Send for Programme {}
// SAFETY: comme plus haut.
unsafe impl Sync for Programme {}

static PRET: OnceLock<Programme> = OnceLock::new();

/// Fait les programmes de la carte sur un fil à part, une fois : aucune image ne les attend, et les premières
/// restent celles du jeu.
pub(super) fn preparer(device: &ID3D12Device) {
    static LANCE: AtomicBool = AtomicBool::new(false);
    if LANCE.swap(true, Relaxed) {
        return;
    }
    let device = device.clone();
    let fil = std::thread::Builder::new().name("hnh-cadrage".into()).spawn(move || {
        let debut = Instant::now();
        match Programme::neuf(&device, tard()) {
            Ok(programme) => {
                let _ = PRET.set(programme);
                tracing::info!(ms = debut.elapsed().as_millis() as u64, "caméra immédiate (HNH) : ses programmes sont prêts");
            }
            Err(erreur) => echec(&erreur),
        }
    });
    if fil.is_err() {
        echec(&windows::core::Error::empty());
    }
}

pub(super) fn pret() -> Option<&'static Programme> {
    PRET.get()
}

impl Programme {
    pub(super) fn neuf(device: &ID3D12Device, tard: bool) -> windows::core::Result<Self> {
        let plage = |sorte, a| D3D12_DESCRIPTOR_RANGE {
            RangeType: sorte,
            NumDescriptors: 1,
            OffsetInDescriptorsFromTableStart: a,
            ..Default::default()
        };
        let plages = [plage(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 0), plage(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1)];
        let table = D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: plages.len() as u32,
                    pDescriptorRanges: plages.as_ptr(),
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        };
        let racine = crate::host::root_signature_from_params(
            device,
            &[
                crate::host::root_param_constants(0, MOTS),
                table,
                crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 1),
                crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 1),
            ],
        )?;
        let programme = |texte: &str| -> windows::core::Result<ID3D12PipelineState> {
            let texte = format!("#define TARD {}\n{texte}", u8::from(tard));
            let code = crate::host::compile(&texte, s!("main"), s!("cs_5_1"))?;
            // SAFETY: la description n'emprunte la racine et le code que le temps de l'appel.
            unsafe {
                device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&racine),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
            }
        };
        let image = programme(&format!("{COMMUN}{IMAGE}"))?;
        let tardif = if tard {
            let venue = tampon(device, D3D12_HEAP_TYPE_UPLOAD, PLACE_VENUE * PLACES as u64)?;
            let mut debut = std::ptr::null_mut();
            // SAFETY: notre mémoire, écrite seulement, tenue ouverte tant qu'elle vit.
            unsafe { venue.Map(0, Some(&D3D12_RANGE::default()), Some(&mut debut))? };
            Some(Tardif {
                debut: debut.cast(),
                venue,
                figee: tampon(device, D3D12_HEAP_TYPE_DEFAULT, PLACE_FIGEE * PLACES as u64)?,
                figer: programme(FIGER)?,
                champ: programme(&format!("{COMMUN}{CHAMP}"))?,
            })
        } else {
            None
        };
        // SAFETY: une création simple.
        let (tas, pas) = unsafe {
            let sorte = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            let tas = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: sorte,
                NumDescriptors: PLACES as u32 * VUES,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            (tas, device.GetDescriptorHandleIncrementSize(sorte))
        };
        Ok(Self { racine, image, tas, pas, places: std::array::from_fn(|_| Arc::new(())), tardif })
    }

    /// Écrit le calcul dans `list` : `source` est lisible par un programme de calcul, `sortie` lui est
    /// ouverte en écriture. Rien, et rien d'écrit, si aucune place n'est libre ou si l'image n'est pas une
    /// de celles qu'il sait lire. Le [`Passage`] est à tenir jusqu'à ce que la carte ait fini la liste.
    pub(super) fn enregistrer(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        source: &ID3D12Resource,
        sortie: &ID3D12Resource,
        taille: [u32; 2],
        ecarts: &[Ecart; 2],
    ) -> Option<Passage> {
        // SAFETY: de simples questions à des images vivantes.
        let (lue, ecrite) = unsafe { (source.GetDesc(), sortie.GetDesc()) };
        let Some(format) = format_commun(&lue, &ecrite, taille) else {
            static DIT: std::sync::Once = std::sync::Once::new();
            DIT.call_once(|| {
                tracing::warn!(
                    lue = ?(lue.Format, lue.Width, lue.Height, lue.MipLevels),
                    ecrite = ?(ecrite.Format, ecrite.Width, ecrite.Height),
                    ?taille,
                    "caméra immédiate (HNH) : ce calcul ne sait pas lire cette image, elle reste comme avant"
                );
            });
            return None;
        };
        let place = self.places.iter().position(|p| Arc::strong_count(p) == 1)?;
        let mut passage = Passage {
            _place: self.places[place].clone(),
            racine: self.racine.clone(),
            _image: self.image.clone(),
            tas: self.tas.clone(),
            fige: None,
        };
        let a = |i: u32| u64::from((place as u32 * VUES + i) * self.pas);
        // SAFETY: la place n'est à aucune liste en route ; les vues sont dans le tas, les adresses dans nos
        // mémoires ; les images sont dans les états dits plus haut, et le restent.
        unsafe {
            let cpu = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: self.tas.GetCPUDescriptorHandleForHeapStart().ptr + a(i) as usize,
            };
            let gpu = |i: u32| D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.tas.GetGPUDescriptorHandleForHeapStart().ptr + a(i) };
            let lue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            };
            let ecrite = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            device.CreateShaderResourceView(source, Some(&lue), cpu(0));
            device.CreateUnorderedAccessView(sortie, None, Some(&ecrite), cpu(1));
            list.SetDescriptorHeaps(&[Some(self.tas.clone())]);
            list.SetComputeRootSignature(&self.racine);
            if let Some(t) = &self.tardif {
                let boite = Boite {
                    place: t.debut.add(place * PLACE_VENUE as usize),
                    jeu: 0,
                    _venue: t.venue.clone(),
                    tenue: self.places[place].clone(),
                };
                // Un premier jeu entier : la carte en a toujours un à lire.
                boite.ecrire(ecarts);
                let figee = t.figee.GetGPUVirtualAddress() + place as u64 * PLACE_FIGEE;
                list.SetPipelineState(&t.figer);
                list.SetComputeRootShaderResourceView(2, t.venue.GetGPUVirtualAddress() + place as u64 * PLACE_VENUE);
                list.SetComputeRootUnorderedAccessView(3, figee);
                list.Dispatch(1, 1, 1);
                // Un tampon revient de lui-même à l'état commun après la liste.
                list.ResourceBarrier(&[transition(&t.figee, ECRIT, LU)]);
                list.SetComputeRootShaderResourceView(2, figee);
                device.CreateShaderResourceView(source, Some(&lue), cpu(2));
                passage.fige = Some(Fige {
                    boite: Some(boite),
                    adresse: figee,
                    champ: t.champ.clone(),
                    _figee: t.figee.clone(),
                    vue_cpu: cpu(3),
                    vue_gpu: gpu(2),
                });
            }
            let reglage = Reglage::neuf(ecarts[0], taille);
            list.SetPipelineState(&self.image);
            list.SetComputeRoot32BitConstants(0, MOTS, (&raw const reglage).cast(), 0);
            list.SetComputeRootDescriptorTable(1, gpu(0));
            list.Dispatch(taille[0].div_ceil(8), taille[1].div_ceil(8), 1);
        }
        Some(passage)
    }
}

/// Ce qu'une liste lit encore, et de quoi donner au DLSS-G le même déplacement.
pub(crate) struct Passage {
    _place: Arc<()>,
    racine: ID3D12RootSignature,
    _image: ID3D12PipelineState,
    tas: ID3D12DescriptorHeap,
    fige: Option<Fige>,
}

struct Fige {
    boite: Option<Boite>,
    adresse: u64,
    champ: ID3D12PipelineState,
    _figee: ID3D12Resource,
    vue_cpu: D3D12_CPU_DESCRIPTOR_HANDLE,
    vue_gpu: D3D12_GPU_DESCRIPTOR_HANDLE,
}

// SAFETY: des objets de Direct3D et des adresses à nous ; la mémoire écrite l'est par qui tient la boîte.
unsafe impl Send for Passage {}

impl Passage {
    /// Le champ du DLSS-G, lu dans ce que la carte a figé pour l'image. Rien si la rotation n'est pas prise par
    /// la carte : le champ d'origine ([`Field::record`]) dit alors la même.
    pub(super) fn champ(&self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList, champ: &Field) -> bool {
        let Some(fige) = &self.fige else { return false };
        let reglage = Reglage::neuf(Ecart::default(), champ.size);
        // SAFETY: la place est à cette liste ; le champ est à son état de repos et y revient.
        unsafe {
            device.CreateUnorderedAccessView(&champ.texture, None, None, fige.vue_cpu);
            list.ResourceBarrier(&[transition(&champ.texture, super::field::REST, ECRIT)]);
            list.SetDescriptorHeaps(&[Some(self.tas.clone())]);
            list.SetComputeRootSignature(&self.racine);
            list.SetPipelineState(&fige.champ);
            list.SetComputeRoot32BitConstants(0, MOTS, (&raw const reglage).cast(), 0);
            list.SetComputeRootDescriptorTable(1, fige.vue_gpu);
            list.SetComputeRootShaderResourceView(2, fige.adresse);
            list.Dispatch(champ.size[0].div_ceil(8), champ.size[1].div_ceil(8), 1);
            list.ResourceBarrier(&[transition(&champ.texture, ECRIT, super::field::REST)]);
        }
        true
    }
}

// ---------------------------------------------------------------------------------------------------------
// La rotation prise au dernier moment
// ---------------------------------------------------------------------------------------------------------

/// La place où le processeur écrit ses jeux de matrices pour une liste.
struct Boite {
    place: *mut u8,
    jeu: u32,
    _venue: ID3D12Resource,
    /// Tant qu'on y écrit, la place n'est donnée à aucune autre liste.
    tenue: Arc<()>,
}

// SAFETY: la mémoire est tenue par `_venue`, et n'est écrite que par qui a la boîte.
unsafe impl Send for Boite {}

impl Boite {
    /// Le jeu d'abord, son numéro ensuite : la carte ne lit jamais un jeu à moitié écrit. Elle met moins d'un
    /// centième de milliseconde à le lire, et il en faut trois autres avant que celui-là soit repris.
    fn ecrire(&self, ecarts: &[Ecart; 2]) {
        const { assert!(size_of::<[Ecart; 2]>() == PAIRE && PREMIER_JEU + JEUX as usize * PAIRE <= PLACE_VENUE as usize) };
        let jeu = self.jeu % JEUX;
        // SAFETY: dans notre place, ouverte en écriture ; le numéro est aligné.
        unsafe {
            let ici = self.place.add(PREMIER_JEU + jeu as usize * PAIRE);
            std::ptr::copy_nonoverlapping(ecarts.as_ptr().cast::<u8>(), ici, PAIRE);
            std::arch::x86_64::_mm_sfence();
            self.place.cast::<u32>().write_volatile(jeu);
            std::arch::x86_64::_mm_sfence();
        }
    }
}

/// Une image est partie, et la carte n'a pas encore lu sa rotation : chaque mouvement de la souris la remet à
/// jour ([`super::record_mouse_counts`]).
pub(super) struct Attente {
    vue: View,
    /// Ce qui a été décidé quand la liste a été écrite.
    ecrite: Prediction,
    debut: u64,
    dernier: u64,
    /// Le dernier angle écrit, en degrés (pour le journal).
    angle: f64,
    boite: Boite,
}

/// Deux écritures pour une image ne sont jamais plus proches que ça, en nanosecondes : une souris à 8 000
/// envois par seconde ne coûte pas plus qu'une à 4 000.
const ENTRE_DEUX: u64 = 250_000;
/// Après ça, l'image est partie.
const TROP_TARD: u64 = 150_000_000;

impl Attente {
    pub(super) fn neuve(vue: &View, p: &Prediction, now: u64, passage: &mut Passage) -> Option<Self> {
        Some(Self {
            vue: *vue,
            ecrite: *p,
            debut: now,
            dernier: 0,
            angle: p.turn[0].hypot(p.turn[1]).to_degrees(),
            boite: passage.fige.as_mut()?.boite.take()?,
        })
    }

    /// De combien le dernier moment a changé l'angle, en degrés.
    pub(super) fn change(&self) -> f64 {
        (self.angle - self.ecrite.turn[0].hypot(self.ecrite.turn[1]).to_degrees()).abs()
    }

    /// La souris est maintenant en `souris`. Faux : il n'y a plus rien à faire de cette image.
    pub(super) fn suivre(&mut self, souris: (i64, i64), now: u64) -> bool {
        // La liste finie rend sa place : il n'en reste que deux tenues, le programme et nous.
        if now > self.debut + TROP_TARD || Arc::strong_count(&self.boite.tenue) <= 2 {
            return false;
        }
        if now.saturating_sub(self.dernier) < ENTRE_DEUX {
            return true;
        }
        self.dernier = now;
        let [x, y] = self.tour(souris, now);
        if let Some(e) = ecarts(&self.vue, &visee(&self.vue, [x, y])) {
            self.angle = x.hypot(y).to_degrees();
            self.boite.jeu = (self.boite.jeu + 1) % JEUX;
            self.boite.ecrire(&e);
        }
        true
    }

    /// La rotation pour cette souris : la même règle que [`super::PoseTracker::predict`], avec les comptes venus
    /// depuis. Sans aucun de plus, c'est celle de la liste.
    fn tour(&self, souris: (i64, i64), now: u64) -> [f64; 2] {
        let p = &self.ecrite;
        let plus = [(souris.0 - p.souris.0) as f64, (souris.1 - p.souris.1) as f64];
        let seule = [0, 1].map(|i| p.souris_seule[i] + plus[i] * p.echelle[i]);
        let duree = p.duree + now.saturating_sub(self.debut) as f64 * 1e-9;
        let part = if duree > 0.0 { slow_fade(seule[0].hypot(seule[1]) / duree) } else { 1.0 };
        let but = radial_clamp([0, 1].map(|i| p.base[i] + seule[i] * part), p.limite);
        [0, 1].map(|i| p.turn[i] + but[i] - p.but[i])
    }
}

// ---------------------------------------------------------------------------------------------------------
// Ce que le fil du jeu a pris, tour par tour
// ---------------------------------------------------------------------------------------------------------

/// La souris qu'un tour du jeu a prise pour sa caméra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Prise {
    pub(super) tour: u64,
    pub(super) mouse_ts: u64,
    pub(super) mouse_x: i64,
    pub(super) mouse_y: i64,
    pub(super) scale: [f64; 2],
}

const PRISES: usize = 8;
/// Plus vieille que ça, une prise n'est plus celle de l'image qu'on dessine.
const PRISE_VIEILLE: u64 = 250_000_000;

/// Le fil du jeu calcule déjà l'image suivante quand le fil de rendu envoie celle-ci à la mise à l'échelle : la
/// dernière souris prise peut être celle d'après, et l'image tournerait trop peu, une fois sur deux. Chaque prise
/// garde donc le numéro de son tour ([`crate::reflex`]), et l'image retrouve la sienne.
#[derive(Default)]
pub(super) struct Prises(std::collections::VecDeque<Prise>);

impl Prises {
    pub(super) fn noter(&mut self, prise: Prise) {
        if self.0.back().is_some_and(|p| p.tour == prise.tour && p.tour != 0) {
            self.0.pop_back();
        } else if self.0.len() >= PRISES {
            self.0.pop_front();
        }
        self.0.push_back(prise);
    }

    /// Des comptes jetés n'iront jamais à la caméra : les prises d'avant ne disent plus ce qui lui reste à recevoir.
    pub(super) fn oublier(&mut self) {
        self.0.clear();
    }

    /// Celle de l'image du tour `rendue` : la dernière prise à ce tour ou avant.
    pub(super) fn de(&self, rendue: u64, now: u64) -> Option<Prise> {
        let trouvee = self.0.iter().rev().find(|p| p.tour != 0 && p.tour <= rendue)?;
        (rendue != 0 && now.saturating_sub(trouvee.mouse_ts) < PRISE_VIEILLE).then_some(*trouvee)
    }
}

// ---------------------------------------------------------------------------------------------------------
// Ce qui se dit : F9, F10 et le journal
// ---------------------------------------------------------------------------------------------------------

/// Les phrases de F10 ; `larp_hle` les dit en français et en anglais, reconnues à un morceau.
pub const PHRASES: [&str; 9] = [
    "Prête : elle agit dès que tu tournes la caméra.",
    "En marche : l'image suit ta souris au dernier moment.",
    "Elle apprend ta souris : tourne la caméra quelques secondes.",
    "En pause : elle marche avec les images ajoutées du DLSS seulement.",
    "En pause avec les images ajoutées (essai : LARP_FRAME_WARP_WITH_FG=1).",
    "En pause : le kit de NVIDIA a refusé ses données.",
    "En pause : l'image est étirée à la fenêtre.",
    "Indisponible : la carte a refusé ce calcul (voir le journal).",
    "Sans effet en 3840x2160 : l'interface est dessinée dans l'image.",
];

pub(super) fn phrase(etat: WarpState, avec_generation: bool) -> &'static str {
    PHRASES[match etat {
        WarpState::Ready => 0,
        WarpState::Active => 1,
        WarpState::CalibratingMouse => 2,
        WarpState::BlockedByFg if avec_generation => 3,
        WarpState::BlockedByFg => 4,
        WarpState::FieldRefused => 5,
        WarpState::Stretched => 6,
        WarpState::MissingDll | WarpState::NgxFailed => 7,
        WarpState::InPicture => 8,
    }]
}

/// Dix secondes d'images.
#[derive(Default)]
pub(super) struct Journal {
    depuis: Option<Instant>,
    /// L'angle appliqué et celui qu'il aurait fallu (degrés), l'âge de la souris de l'image (ms), et de combien le
    /// dernier moment a encore changé l'angle de l'image d'avant (degrés).
    images: Vec<[f32; 4]>,
}

/// Une ligne du journal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Releve {
    pub(super) images: usize,
    pub(super) angle_median: f32,
    pub(super) angle_max: f32,
    /// L'âge médian de la souris qu'on voyait sans ce calcul, et ce qu'il en reste à l'écriture de la liste.
    pub(super) avant: f32,
    pub(super) apres: f32,
    /// Les images que la borne a retenues, en pour cent.
    pub(super) bornees: f32,
    pub(super) dernier_moment: f32,
}

impl Journal {
    pub(super) fn noter(&mut self, image: [f64; 4], now: Instant) -> Option<Releve> {
        let depuis = *self.depuis.get_or_insert(now);
        self.images.push(image.map(|v| v as f32));
        if now.duration_since(depuis) < Duration::from_secs(10) && self.images.len() < 4_096 {
            return None;
        }
        self.depuis = Some(now);
        let images = std::mem::take(&mut self.images);
        let mediane = |f: &dyn Fn(&[f32; 4]) -> f32| {
            let mut v: Vec<f32> = images.iter().map(f).collect();
            v.sort_unstable_by(f32::total_cmp);
            v[v.len() / 2]
        };
        let reste = |i: &[f32; 4]| if i[1] > 0.02 { (1.0 - i[0] / i[1]).clamp(0.0, 1.0) } else { 0.0 };
        Some(Releve {
            images: images.len(),
            angle_median: mediane(&|i| i[0]),
            angle_max: images.iter().map(|i| i[0]).fold(0.0, f32::max),
            avant: mediane(&|i| i[2]),
            apres: mediane(&|i| i[2] * reste(i)),
            bornees: 100.0 * images.iter().filter(|i| reste(i) > 0.1).count() as f32 / images.len() as f32,
            dernier_moment: mediane(&|i| i[3]),
        })
    }
}

impl Releve {
    pub(super) fn dire(&self, carte_us: u32, echelle: [f64; 2], generation: bool) {
        tracing::info!(
            images = self.images,
            angle_median = format_args!("{:.2}", self.angle_median),
            angle_max = format_args!("{:.2}", self.angle_max),
            retenues_pct = format_args!("{:.0}", self.bornees),
            souris_ms_avant = format_args!("{:.1}", self.avant),
            souris_ms_apres = format_args!("{:.1}", self.apres),
            dernier_moment_deg = format_args!("{:.2}", self.dernier_moment),
            carte_us,
            degres_par_compte = format_args!("{:.4} {:.4}", echelle[0].to_degrees(), echelle[1].to_degrees()),
            generation,
            "caméra immédiate (HNH) : images tournées vers la souris"
        );
    }
}

/// La carte ne sait pas faire ce calcul : dit une fois, et plus rien ne sert de la partie.
pub(super) fn echec(erreur: &windows::core::Error) {
    if !REFUSE.swap(true, Relaxed) {
        tracing::warn!(%erreur, "caméra immédiate (HNH, LARP_HNH_CADRAGE) : la carte a refusé le calcul, l'image reste comme avant");
    }
}

pub(super) fn dire_au_depart() {
    static DIT: std::sync::Once = std::sync::Once::new();
    DIT.call_once(|| {
        tracing::info!(
            tard = tard(),
            portee_deg = PORTEE,
            "caméra immédiate (HNH, LARP_HNH_CADRAGE) : l'image finie est tournée vers la souris par notre calcul, sans le fichier de NVIDIA ; \
             seule la rotation de la caméra répond plus vite"
        );
    });
}

#[cfg(test)]
mod tests;
