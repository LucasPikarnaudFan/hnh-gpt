//! HNH : où était chaque reflet à l'image d'avant (`LARP_HNH_REFLETS_MOUVEMENT=1`, donné comme `GBuffer.SpecularMvec`).
//!
//! Avec la distance d'un reflet, Ray Reconstruction devine où il était en supposant le monde immobile. C'est faux dès que l'objet
//! reflété bouge (la voiture suivie, vue dans la route mouillée : 21 points à côté) ou que le miroir bouge (sa carrosserie). Le
//! guide public de NVIDIA laisse donner le vecteur lui-même à la place : même taille et même sens que les vecteurs ordinaires.
//!
//! Le jeu fait déjà ce calcul pour son propre compte dans `CS_TemporalResolve2` (`71883e40620a567a`, 0xf14 à 0x1054, rejoué sur 2000
//! scènes : `atelier/flou-dlss/preuve_vecteur.py`). Le mot 16 de sa table porte [distance, déplacement de l'objet touché, maintenant
//! moins avant] ; le tampon du mot 152 porte à 0x1a0 la caméra d'avant, en vecteurs lignes, pour des positions relatives à la
//! caméra de maintenant. Un reflet se voit comme un endroit placé derrière la surface : on place cet endroit tel qu'il était une
//! image plus tôt, et on regarde où la caméra d'avant le voyait.
//!
//! Deux ajouts à la formule du jeu, qui suppose le miroir immobile. La surface qui bouge : son vecteur ordinaire dit où elle était à
//! l'écran, et sa distance d'alors est celle qui la fait aller comme la caméra (suivie, doublée, d'en face), sinon celle d'une surface
//! qui passe de côté. Et sa normale d'alors, lue dans les normales de l'image d'avant (la voiture qui tourne).
//!
//! Rien touché (distance 10000, 0 : jamais écrite, ou -1 : la marque du tracé ; pour toute autre distance, la passe du jeu ne tient
//! pas compte du signe), ciel, ou calcul impossible : le vecteur de la surface. Une source manque ou n'est pas de cette image : rien
//! n'est donné, l'image se fait comme sans le réglage, et le journal dit pourquoi.
//!
//! Le mot 16 et la caméra sont ceux que [`super::hnh_copie`] a gardés au calcul du jeu : au DLSS, le jeu a déjà repris cette mémoire.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::View;
use super::convert::{self, Made};
use super::hnh_copie::{self, Lecture};
use super::hnh_guides;
use crate::barriers::{record_textures, srv_to_uav_around};
use crate::host::HostList;

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;
/// Les mots de `Constantes`, et où commencent les deux caméras du tampon du jeu : celle de maintenant, puis (0x1a0) celle d'avant.
pub(super) const MOTS: usize = 36;
const CAMERAS_DU_JEU: usize = 0x160 / 4;

const SOURCE: &str = r#"
#define RS "CBV(b0), DescriptorTable(SRV(t0, numDescriptors=5), UAV(u0)), StaticSampler(s0, filter=FILTER_MIN_MAG_LINEAR_MIP_POINT, addressU=TEXTURE_ADDRESS_CLAMP, addressV=TEXTURE_ADDRESS_CLAMP)"
cbuffer Constantes : register(b0) {
    uint2 taille;
    float2 echelle;
    float3 droite;
    float loin_a;
    float3 haut;
    float loin_b;
    float3 devant;
    float fond;
    float4 avant_x;
    float4 avant_y;
    float4 avant_w;
    float3 pas;
    float par_x;
    float3 tour;
    float par_y;
};
Texture2D<float> profondeur_in : register(t0);
Texture2D<float2> vecteurs_in : register(t1);
Texture2D<float4> normales_in : register(t2);
Texture2D<float4> touche_in : register(t3);
Texture2D<float4> normales_avant : register(t4);
RWTexture2D<float2> reflets_out : register(u0);
SamplerState lineaire : register(s0);

float3 oct24(float3 gba) {
    uint3 b = (uint3)round(saturate(gba) * 255.0);
    uint p = b.x | (b.y << 8) | (b.z << 16);
    float2 e = float2((float)(p & 0xfff), (float)((p >> 12) & 0xfff)) / 2047.5 - 1.0;
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x -= n.x >= 0.0 ? t : -t;
    n.y -= n.y >= 0.0 ? t : -t;
    return normalize(n);
}

// Ce qui est vu au point p : l'endroit (axes du monde, depuis la camera de maintenant) et la normale. Faux dans le ciel.
bool endroit(uint2 p, out float3 lieu, out float3 n) {
    float3 g = normales_in[p].gba;
    float loin = loin_a / (profondeur_in[p] + loin_b);
    float2 e = float2((p.x + 0.5) / taille.x * 2.0 - 1.0, 1.0 - (p.y + 0.5) / taille.y * 2.0);
    lieu = loin * (e.x * droite + e.y * haut + devant);
    n = oct24(g);
    return any(g) && loin > 0.0 && loin < fond;
}

float3 vu_avant(float3 p) {
    return float3(dot(p, avant_x.xyz) + avant_x.w, dot(p, avant_y.xyz) + avant_y.w, dot(p, avant_w.xyz) + avant_w.w);
}

float2 ecran(float3 c) {
    return float2(0.5 + 0.5 * c.x / c.z, 0.5 - 0.5 * c.y / c.z) * taille;
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= taille.x || id.y >= taille.y) {
        return;
    }
    float2 ici = id.xy + 0.5;
    float2 surface = vecteurs_in[id.xy] * echelle;
    surface = all(isfinite(surface)) ? surface : float2(0.0, 0.0);
    float2 rendu = surface;
    uint2 grille;
    touche_in.GetDimensions(grille.x, grille.y);
    float4 touche = touche_in[min((uint2)(ici / taille * grille), grille - 1)];
    // -1 : le trace n'a rien touche. Les autres distances se lisent sans leur signe, comme dans la passe du jeu.
    float d = touche.x == -1.0 ? 0.0 : abs(touche.x);
    float3 lieu, n;
    bool la = endroit(id.xy, lieu, n);
    [branch] if (la && all(isfinite(touche)) && d > 0.0 && d < 9999.0) {
        float3 r = reflect(normalize(lieu), n);
        // Un miroir bombe rapproche l'image : la courbure est celle du jeu, d'apres les trois autres points du carre.
        float courbure = 0.0;
        bool entier = true;
        [unroll] for (uint i = 1; i < 4; i++) {
            uint2 voisin = id.xy ^ uint2(i & 1, i >> 1);
            float3 l, m;
            entier = endroit(voisin, l, m) && all(voisin < taille) && entier;
            courbure += length(n - m) / max(length(lieu - l), 0.0002) / 3.0;
        }
        float k = 1.0 / (1.0 + 2.0 * (entier ? courbure : 0.0) * d * max(dot(r, n), 0.0));
        // Ou etait la surface : fixe dans le monde si son vecteur est celui de la camera, sinon a retrouver.
        float2 la_avant = ici + surface;
        float3 fixe = vu_avant(lieu);
        float3 lieu_avant = lieu;
        float3 n_avant = n;
        [branch] if (fixe.z <= 0.0 || length(ecran(fixe) - la_avant) > 0.25 + length(surface) / 256.0) {
            float3 rayon = avant_w.xyz + (2.0 * la_avant.x / taille.x - 1.0) * par_x * avant_x.xyz + (1.0 - 2.0 * la_avant.y / taille.y) * par_y * avant_y.xyz;
            float3 but = lieu + pas;
            float3 suivi = pas + cross(tour, lieu);
            float rr = dot(rayon, rayon), rs = dot(rayon, suivi), ss = dot(suivi, suivi), rb = dot(rayon, but), sb = dot(suivi, but);
            float det = rr * ss - rs * rs;
            float part = ss < 1e-6 ? 0.0 : det > 1e-4 * rr * ss ? clamp((rr * sb - rs * rb) / det, -3.0, 3.0) : 1.0;
            float loin = (rb - part * rs) / rr;
            loin = length(but - loin * rayon - part * suivi) > 0.02 + 0.002 * dot(lieu, devant) ? fixe.z : loin;
            lieu_avant = loin * rayon - pas;
            float3 lue = normales_avant.SampleLevel(lineaire, la_avant / taille, 0).xyz;
            float longueur = length(lue);
            lue /= max(longueur, 0.5);
            // Un ecart de la taille de l'arrondi des textures n'est pas un tour : garder la meme normale annule l'arrondi.
            n_avant = longueur > 0.5 && dot(lue, n) > 0.95 && length(lue - n) > 0.0006 ? lue : n;
        }
        float3 vers = lieu + r * d - touche.yzw - lieu_avant;
        float3 image = vu_avant(lieu_avant + k * reflect(vers, n_avant));
        float2 trouve = ecran(image) - ici;
        if (image.z > 0.01 && all(isfinite(trouve)) && all(abs(trouve) < 4.0 * taille)) {
            rendu = trouve;
        }
    }
    reflets_out[id.xy] = rendu / echelle;
}
"#;

/// `LARP_HNH_REFLETS_MOUVEMENT=1` : donner à Ray Reconstruction où était chaque reflet.
pub(super) fn mouvement() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    hnh_guides::demande(&OUI, "LARP_HNH_REFLETS_MOUVEMENT")
}

/// Ce que `dlss.rs` donne à NVIDIA pour cette image : la profondeur, les vecteurs ordinaires et leur échelle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Image {
    pub profondeur: usize,
    pub vecteurs: usize,
    pub echelle: [f32; 2],
    pub plans: [f32; 2],
    pub inversee: bool,
    /// Les vecteurs ont la taille du rendu et ne portent pas le tremblement.
    pub simples: bool,
}

/// La vue que le jeu donne à son calcul, et ses deux caméras.
pub(super) type DuJeu = (View, [f32; 32]);

thread_local! {
    /// Celles du calcul que ce fil écrit, le temps que [`hnh_copie::garder`] les prenne.
    static CAMERAS: Cell<Option<DuJeu>> = const { Cell::new(None) };
}

pub(super) fn prendre_les_cameras() -> Option<DuJeu> {
    CAMERAS.take()
}

/// La vue que porte le tampon du jeu (`rr::note_view`), avec ses deux caméras.
pub(super) fn noter(vue: &View, mots: &[u32]) {
    if mouvement() && let Some(deux) = mots.get(CAMERAS_DU_JEU..CAMERAS_DU_JEU + 32) {
        let deux: [f32; 32] = std::array::from_fn(|i| f32::from_bits(deux[i]));
        static DIT: AtomicBool = AtomicBool::new(false);
        if !DIT.swap(true, Relaxed) {
            // De quoi vérifier au premier essai : la projection du jeu (tremblement, sens de la profondeur) et les deux caméras.
            let projection: Vec<f32> = mots[16..32].iter().map(|&m| f32::from_bits(m)).collect();
            tracing::info!(?projection, ?deux, "Ray Reconstruction (HNH) : les deux cameras du jeu sont lues");
        }
        CAMERAS.set(Some((*vue, deux)));
    }
}

fn point(a: &[f32], b: &[f32]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn croix(a: &[f32], b: &[f32]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Les colonnes x, y et w d'une caméra du jeu, tournées vers `devant`. Le tremblement ajoute à x et à y un peu de w : on l'enlève,
/// qu'il y soit ou non. `None` : ce n'est pas une caméra.
fn colonnes(m: &[f32], devant: &[f32; 3]) -> Option<[[f32; 4]; 3]> {
    let colonne = |c: usize| -> [f32; 4] { std::array::from_fn(|l| m[l * 4 + c]) };
    let w = colonne(3);
    let norme = point(&w, &w).sqrt();
    let k = if point(&w, devant) < 0.0 { -1.0 / norme } else { 1.0 / norme };
    let w = w.map(|a| a * k);
    let [x, y] = [0, 1].map(|c| -> [f32; 4] {
        let a = colonne(c).map(|a| a * k);
        let tremblement = point(&a, &w);
        std::array::from_fn(|i| a[i] - tremblement * w[i])
    });
    let (xx, yy) = (point(&x, &x), point(&y, &y));
    let droites = (norme - 1.0).abs() < 1e-2 && xx > 1e-3 && yy > 1e-3 && point(&x, &y).abs() < 1e-2 * (xx * yy).sqrt();
    (droites && m.iter().all(|a| a.is_finite())).then_some([x, y, w])
}

/// Les deux caméras, prêtes pour le programme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cameras {
    /// `rayon[0] * x + rayon[1] * y + rayon[2]` : vers le point [x, y] de l'écran (de -1 à 1), un mètre devant.
    rayon: [[f32; 3]; 3],
    /// Distance = `loin[0] / (profondeur lue + loin[1])` ; à partir de `fond`, c'est le ciel.
    loin: [f32; 2],
    fond: f32,
    avant: [[f32; 4]; 3],
    /// Un sur le carré de l'agrandissement de la caméra d'avant.
    par: [f32; 2],
    /// Ce que la caméra a avancé et tourné depuis l'image d'avant.
    pas: [f32; 3],
    tour: [f32; 3],
}

impl Cameras {
    /// `plans` : ceux que le jeu donne à l'agrandisseur avec sa profondeur (`dlss::view_to_clip`).
    pub(super) fn de(vue: &View, deux: &[f32; 32], plans: [f32; 2], inversee: bool) -> Result<Cameras, &'static str> {
        let (pres, fond) = (plans[0].min(plans[1]), plans[0].max(plans[1]));
        if !(pres > 0.0 && fond > pres && fond.is_finite()) {
            return Err("les plans de la camera manquent");
        }
        let part = pres / fond;
        let loin = if inversee { [pres, part] } else { [-pres, -1.0] }.map(|a| a / (1.0 - part));
        let axe = |i: usize, k: f32| -> [f32; 3] { std::array::from_fn(|j| vue.view_to_world[i][j] * k) };
        let (droite, haut, devant) = (axe(0, 1.0), axe(1, 1.0), axe(2, -1.0));
        let [sx, sy] = vue.scale;
        let (ici, la) = deux.split_at(16);
        // La vue doit être celle de maintenant. Le jeu range la même caméra une seconde fois, juste avant celle d'avant : quand cette
        // matrice en est bien une, un désaccord veut dire qu'on ne sait plus laquelle est la bonne.
        let meme = |c: &[f32; 4], axe: &[f32; 3], k: f32| (0..3).all(|i| (c[i] - axe[i] * k).abs() < 1e-3 * k);
        if let Some([x, y, w]) = colonnes(ici, &devant)
            && !(meme(&x, &droite, sx) && meme(&y, &haut, sy) && meme(&w, &devant, 1.0))
        {
            return Err("la vue et la camera de maintenant ne sont pas d'accord");
        }
        let Some([x, y, w]) = colonnes(la, &devant) else {
            return Err("la camera d'avant n'a pas la forme attendue");
        };
        let par = [1.0 / point(&x, &x), 1.0 / point(&y, &y)];
        let pas: [f32; 3] = std::array::from_fn(|i| x[i] * x[3] * par[0] + y[i] * y[3] * par[1] + w[i] * w[3]);
        let zooms = [sx * sx * par[0], sy * sy * par[1]];
        if !(zooms.iter().all(|z| (0.25..4.0).contains(z)) && point(&w, &devant) > 0.3 && point(&pas, &pas) < 2500.0) {
            return Err("la camera a saute");
        }
        let unite = |c: &[f32; 4], p: f32| -> [f32; 3] { std::array::from_fn(|i| c[i] * p.sqrt()) };
        let tours = [croix(&unite(&x, par[0]), &droite), croix(&unite(&y, par[1]), &haut), croix(&unite(&w, 1.0), &devant)];
        Ok(Cameras {
            rayon: [droite.map(|a| a / sx), haut.map(|a| a / sy), devant],
            loin,
            fond: (fond * 0.99).min(20000.0),
            avant: [x, y, w],
            par,
            pas,
            tour: std::array::from_fn(|i| 0.5 * (tours[0][i] + tours[1][i] + tours[2][i])),
        })
    }

    pub(super) fn mots(&self, render: [u32; 2], echelle: [f32; 2]) -> [u32; MOTS] {
        let mut mots = [0; MOTS];
        mots[..2].copy_from_slice(&render);
        mots[2..4].copy_from_slice(&echelle.map(f32::to_bits));
        let [droite, haut, devant] = self.rayon;
        let trois = |v: [f32; 3], quatrieme: f32| [v[0], v[1], v[2], quatrieme];
        let lignes = [
            trois(droite, self.loin[0]),
            trois(haut, self.loin[1]),
            trois(devant, self.fond),
            self.avant[0],
            self.avant[1],
            self.avant[2],
            trois(self.pas, self.par[0]),
            trois(self.tour, self.par[1]),
        ];
        for (place, ligne) in mots[4..].chunks_exact_mut(4).zip(lignes) {
            place.copy_from_slice(&ligne.map(f32::to_bits));
        }
        mots
    }
}

/// Les mêmes nombres, le ciel ramené à zéro : pour le programme, tout est alors plus loin que lui, et chaque point rend le vecteur de sa
/// surface sans se servir d'aucun reflet.
pub(super) fn sans_reflets(mut mots: [u32; MOTS]) -> [u32; MOTS] {
    const FOND: usize = 15;
    mots[FOND] = 0;
    mots
}

/// Comment lire chaque texture du jeu. `None` : pas une forme connue, on ne la lit pas (une profondeur entièrement typée ne se relit
/// pas comme une couleur).
pub(super) fn forme(format: DXGI_FORMAT, sortes: &[(i32, i32)]) -> Option<DXGI_FORMAT> {
    sortes.iter().find(|(de, _)| *de == format.0).map(|(_, vers)| DXGI_FORMAT(*vers))
}
const PROFONDEURS: [(i32, i32); 6] = [(39, 41), (41, 41), (53, 56), (56, 56), (44, 46), (19, 21)];
const VECTEURS: [(i32, i32); 4] = [(33, 34), (34, 34), (15, 16), (16, 16)];
const NORMALES: [(i32, i32); 2] = [(27, 28), (28, 28)];
pub(super) const TOUCHES: [(i32, i32); 4] = [(1, 2), (2, 2), (9, 10), (10, 10)];

/// Le jeu calcule ses reflets à la taille du rendu, ou à la moitié. Une autre taille est celle d'avant un changement de réglage.
fn a_la_taille(reflets: [u32; 2], render: [u32; 2]) -> bool {
    [render, render.map(|a| a / 2), render.map(|a| a.div_ceil(2))].contains(&reflets)
}

pub(super) fn refuse<T>(pourquoi: &'static str) -> Option<T> {
    super::hnh_entrees::compter(Some(pourquoi));
    static DITS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut dits = DITS.lock().unwrap_or_else(|e| e.into_inner());
    if !dits.contains(&pourquoi) {
        dits.push(pourquoi);
        tracing::warn!("Ray Reconstruction (HNH) : vecteurs des reflets pas donnes pour cette image, comme sans le reglage : {pourquoi}");
    }
    None
}

static PROGRAMME: super::hnh_pret::Pret<Made> = super::hnh_pret::Pret::neuf();

fn demander_programme(device: &ID3D12Device, chauffe: bool) -> Option<&'static Made> {
    PROGRAMME.obtenir(chauffe, || {
        Made::de(device, SOURCE).inspect_err(|e| tracing::warn!("Ray Reconstruction (HNH) : passe des reflets : {e}")).ok()
    })
}

fn programme(device: &ID3D12Device) -> Option<&'static Made> {
    demander_programme(device, false)
}

pub(crate) fn chauffe_demandee() -> bool {
    super::env_flag("LARP_HNH_PREP_REFLETS") == Some(true) && mouvement() && super::asked() && crate::dlss::rr_at_start()
}

pub(crate) fn prechauffer(device: &ID3D12Device) {
    if !super::ready() {
        return;
    }
    let debut = std::time::Instant::now();
    if demander_programme(device, true).is_some() {
        tracing::info!(ms = debut.elapsed().as_millis() as u64, "HNH : programme du mouvement des reflets prêt");
    }
}

struct Cible(Option<([u32; 2], ID3D12Resource)>);
// SAFETY: une ressource D3D12 se partage entre les fils ; atteinte sous le verrou de `CIBLE`.
unsafe impl Send for Cible {}
static CIBLE: Mutex<Cible> = Mutex::new(Cible(None));

/// La texture des vecteurs, faite à la première image qui en a besoin et gardée tant que la taille ne change pas.
fn cible(device: &ID3D12Device, render: [u32; 2]) -> Option<ID3D12Resource> {
    let mut cible = CIBLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((taille, texture)) = &cible.0
        && *taille == render
    {
        return Some(texture.clone());
    }
    cible.0 = None;
    let texture = convert::create_texture(device, render, FORMAT).ok()?;
    hnh_guides::dire("la texture des vecteurs des reflets est faite", &texture);
    cible.0 = Some((render, texture.clone()));
    Some(texture)
}

pub(super) fn liberer() {
    let cible = CIBLE.lock().unwrap_or_else(|e| e.into_inner()).0.take();
    drop(cible);
}

/// Les vues du programme, dans une place que les listes en cours ne lisent pas ; rend son début.
fn vues(
    device: &ID3D12Device,
    tas: &ID3D12DescriptorHeap,
    place: usize,
    entrees: [(Option<&ID3D12Resource>, DXGI_FORMAT); 5],
    sortie: &ID3D12Resource,
) -> D3D12_GPU_DESCRIPTOR_HANDLE {
    // SAFETY: des vues de ressources vivantes (ou nulles), dans la place prise pour cette liste.
    unsafe {
        let pas = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let debut = convert::slot_offset(place, pas);
        let base = tas.GetCPUDescriptorHandleForHeapStart().ptr + debut;
        let a = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: base + i * pas };
        for (i, (texture, format)) in entrees.into_iter().enumerate() {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            };
            device.CreateShaderResourceView(texture, Some(&desc), a(i));
        }
        let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: FORMAT,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
        };
        device.CreateUnorderedAccessView(sortie, None, Some(&desc), a(5));
        D3D12_GPU_DESCRIPTOR_HANDLE { ptr: tas.GetGPUDescriptorHandleForHeapStart().ptr + debut as u64 }
    }
}

/// La passe d'une image, prête à enregistrer : plus rien n'y peut échouer.
pub(super) struct Passe {
    programme: &'static Made,
    tas: ID3D12DescriptorHeap,
    table: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub(super) sortie: ID3D12Resource,
    /// À donner à [`hnh_copie::lire`] une fois la passe enregistrée.
    pub(super) lecture: Lecture,
}

/// Réunit les sources de cette image. `None` : une manque ou n'est pas celle attendue, rien n'est enregistré ni donné.
pub(super) fn preparer(
    list: &HostList,
    render: [u32; 2],
    maintenant: u64,
    normales: usize,
    image: &Image,
    held: &mut Vec<crate::resource::Held>,
) -> Option<Passe> {
    if !mouvement() {
        return None;
    }
    let Some(calcul) = hnh_copie::dernier(maintenant) else {
        return refuse("le jeu n'a pas range ses reflets a cette image");
    };
    let reflets = match calcul.gardee {
        Ok(gardee) => gardee,
        Err(pourquoi) => return refuse(pourquoi),
    };
    let Some((vue, deux)) = calcul.cameras else {
        return refuse("la camera de cette image n'est pas connue");
    };
    if !a_la_taille(reflets.taille, render) {
        return refuse("les reflets gardes n'ont pas la taille du rendu");
    }
    if !(image.simples && image.echelle.iter().all(|e| e.is_finite() && e.abs() > 1e-6)) {
        return refuse("les vecteurs ordinaires ne sont pas en points du rendu");
    }
    let cameras = match Cameras::de(&vue, &deux, image.plans, image.inversee) {
        Ok(cameras) => cameras,
        Err(pourquoi) => return refuse(pourquoi),
    };
    let mut lire = |adresse: usize, nom: &str, sortes: &[(i32, i32)]| {
        let texture = super::prepared_texture(list, adresse, nom, held, render).ok()?;
        // SAFETY: une ressource vivante.
        let format = forme(unsafe { texture.GetDesc() }.Format, sortes)?;
        Some((texture, format))
    };
    let (Some(profondeur), Some(vecteurs), Some(normales)) = (
        lire(image.profondeur, "depth", &PROFONDEURS),
        lire(image.vecteurs, "motion vectors", &VECTEURS),
        lire(normales, "normals", &NORMALES),
    ) else {
        return refuse("une texture du jeu manque, est trop petite ou d'une forme inconnue");
    };
    let device = &crate::host::host()?.device;
    let (Some(programme), Some(sortie)) = (programme(device), cible(device, render)) else {
        return refuse("la carte n'a pas fait la passe ou sa texture");
    };
    let (Ok((tas, place)), Some(nombres)) = (convert::views_slot(list, device), hnh_copie::place(list, device)) else {
        return refuse("pas de place pour les vues ou les nombres");
    };
    // Les normales de l'image d'avant : la conversion de cette image-ci n'a pas encore réécrit leur texture. Sans elles, le
    // programme lit zéro et garde la normale de maintenant.
    let avant = convert::normales_d_avant(render, maintenant);
    let entrees = [
        (Some(&profondeur.0), profondeur.1),
        (Some(&vecteurs.0), vecteurs.1),
        (Some(&normales.0), normales.1),
        (Some(&reflets.texture), reflets.format),
        (avant.as_ref(), DXGI_FORMAT_R16G16B16A16_FLOAT),
    ];
    let table = vues(device, &tas, place, entrees, &sortie);
    list.keep(&tas);
    list.keep(&sortie);
    list.keep(&reflets.texture);
    if let Some(avant) = &avant {
        list.keep(avant);
    }
    static DIT: AtomicBool = AtomicBool::new(false);
    if !DIT.swap(true, Relaxed) {
        tracing::info!(plans = ?image.plans, inversee = image.inversee, echelle = ?image.echelle, ?cameras, "Ray Reconstruction (HNH) : cameras de la passe des reflets");
    }
    hnh_guides::dire("les vecteurs des reflets sont donnes", &reflets.texture);
    let mots = cameras.mots(render, image.echelle);
    nombres.poser(&mots);
    let texture = reflets.texture.as_raw() as usize;
    let lecture = Lecture { serie: reflets.serie, texture, place: nombres, mots, render, image: *image };
    Some(Passe { programme, tas, table, sortie, lecture })
}

impl Passe {
    /// Dans la liste ouverte, juste avant la conversion des guides.
    pub(super) fn enregistrer(&self, liste: &ID3D12GraphicsCommandList) {
        let [ecrire, lire] = srv_to_uav_around(&self.sortie);
        record_textures(liste, &[ecrire]);
        let [large, haut] = self.lecture.render.map(|a| a.div_ceil(8));
        // SAFETY: une liste ouverte ; le tas, le programme, les nombres et les textures vivent jusqu'à ce qu'elle ait fini.
        unsafe {
            liste.SetDescriptorHeaps(&[Some(self.tas.clone())]);
            liste.SetComputeRootSignature(&self.programme.root);
            liste.SetPipelineState(&self.programme.pso);
            liste.SetComputeRootConstantBufferView(0, self.lecture.place.lire);
            liste.SetComputeRootDescriptorTable(1, self.table);
            liste.Dispatch(large, haut, 1);
        }
        record_textures(liste, &[lire]);
    }
}

#[cfg(test)]
mod tests;
