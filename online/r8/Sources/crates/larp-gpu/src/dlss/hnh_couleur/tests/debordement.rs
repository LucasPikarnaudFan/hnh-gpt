//! Ce que la carte écrit quand une couleur dépasse son format.
//!
//! La console arrondit vers zéro avant d'écrire une couleur sur 16 bits (`v_cvt_pkrtz_f16_f32`) : un nombre trop grand devient le
//! plus grand du format, 65504, et jamais un infini. Nos programmes traduits donnent, eux, le nombre entier à la carte. Si elle en
//! fait un infini, la particule suivante peut le multiplier par zéro, et le rouge d'une flamme n'est alors plus un nombre : la
//! flamme est verte. Le tableau tranche : sortie de pixel, écriture de calcul, puis une deuxième couche mélangée.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;

use super::*;

const VALEURS: [f32; 8] = [
    1.0,
    65504.0,
    65520.0,
    70000.0,
    1e6,
    f32::INFINITY,
    f32::NAN,
    -1.0,
];
const LARGEUR: u32 = VALEURS.len() as u32;

/// Le mélange d'une particule avec ce qui est derrière elle : `c`, sa couleur ; `t`, ce qu'elle laisse passer ; `d`, ce qui y est.
/// Le jeu donne aux siennes les deux sorties du premier (couleur, puis ce qui passe) ; les deux autres sont les voisins courants.
const MELANGES: [(&str, D3D12_BLEND, D3D12_BLEND); 3] = [
    (
        "deux sources, c + d x t",
        D3D12_BLEND_ONE,
        D3D12_BLEND_SRC1_COLOR,
    ),
    (
        "alpha, c + d x (1 - a)",
        D3D12_BLEND_ONE,
        D3D12_BLEND_INV_SRC_ALPHA,
    ),
    ("addition, c + d", D3D12_BLEND_ONE, D3D12_BLEND_ONE),
];
/// Les deuxièmes couches : une flamme à moitié opaque, une opaque, une très forte qui s'ajoute, une opaque et noire.
const COUCHES: [[f32; 2]; 4] = [[1.0, 0.5], [1.0, 0.0], [60000.0, 1.0], [0.0, 0.0]];
const LIGNES: u32 = 1 + (MELANGES.len() * COUCHES.len()) as u32;

const PROGRAMMES: &str = r#"
#define RS "RootConstants(num32BitConstants = 12, b0), DescriptorTable(UAV(u0))"
cbuffer Constantes : register(b0) { uint4 valeurs[2]; uint4 couche; };
RWTexture2D<float4> sortie : register(u0);
float4 valeur(uint x) { float f = asfloat(valeurs[x >> 2][x & 3]); return float4(f, f, f, 1.0); }

[RootSignature(RS)]
[numthreads(1, 1, 1)]
void calcul(uint3 id : SV_DispatchThreadID) { sortie[id.xy] = valeur(id.x); }

float4 sommet(uint n : SV_VertexID) : SV_Position { return float4(n == 1 ? 3.0 : -1.0, n == 2 ? 3.0 : -1.0, 0.0, 1.0); }
float4 premiere(float4 p : SV_Position) : SV_Target0 { return valeur((uint)p.x); }

struct Deux { float4 c : SV_Target0; float4 t : SV_Target1; };
Deux seconde(float4 p : SV_Position) {
    Deux d;
    d.c = asfloat(couche.xxxz);
    d.t = asfloat(couche.yyyy);
    return d;
}
float4 seconde_seule(float4 p : SV_Position) : SV_Target0 { return asfloat(couche.xxxz); }
"#;

/// Un nombre décimal sans signe de 5 bits d'exposant et `m` de mantisse.
pub(super) fn decimal(bits: u32, m: u32) -> f32 {
    let (e, reste) = (
        bits >> m & 31,
        (bits & ((1 << m) - 1)) as f32 / (1u32 << m) as f32,
    );
    match e {
        0 => reste * 2f32.powi(-14),
        31 if reste == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + reste) * 2f32.powi(e as i32 - 15),
    }
}

/// `v` arrondi vers zéro dans un tel nombre, comme la console : trop grand, il devient le plus grand du format.
pub(super) fn range(v: f32, m: u32, signe: bool) -> f32 {
    if v.is_nan() || v == 0.0 {
        return v;
    }
    if v < 0.0 && !signe {
        return 0.0;
    }
    let haut = (2.0 - 0.5f32.powi(m as i32)) * 32768.0;
    if v.is_infinite() || v.abs() <= haut {
        f32::from_bits(v.to_bits() & !((1 << (23 - m)) - 1))
    } else {
        haut.copysign(v)
    }
}

/// Le rouge, le vert et le bleu d'un point relu, dans chaque format essayé.
fn lire(format: DXGI_FORMAT, octets: &[u8]) -> [f32; 3] {
    let mot = |k: usize| u32::from_le_bytes(octets[4 * k..4 * k + 4].try_into().unwrap());
    match format {
        DXGI_FORMAT_R16G16B16A16_FLOAT => [mot(0), mot(0) >> 16, mot(1)].map(|h| {
            let v = decimal(h & 0x7fff, 10);
            if h & 0x8000 == 0 { v } else { -v }
        }),
        DXGI_FORMAT_R11G11B10_FLOAT => [
            decimal(mot(0) & 0x7ff, 6),
            decimal(mot(0) >> 11 & 0x7ff, 6),
            decimal(mot(0) >> 22, 5),
        ],
        DXGI_FORMAT_R9G9B9E5_SHAREDEXP => {
            let e = 2f32.powi((mot(0) >> 27) as i32 - 24);
            [0, 9, 18].map(|k| (mot(0) >> k & 0x1ff) as f32 * e)
        }
        autre => panic!("format {}", autre.0),
    }
}

/// Ce que la console écrirait dans chaque canal.
fn voulu_par_la_console(format: DXGI_FORMAT, v: f32) -> [f32; 3] {
    match format {
        DXGI_FORMAT_R16G16B16A16_FLOAT => [range(v, 10, true); 3],
        DXGI_FORMAT_R11G11B10_FLOAT => [range(v, 6, false), range(v, 6, false), range(v, 5, false)],
        // Un exposant pour les trois canaux, et ni infini ni « pas un nombre ».
        _ => {
            [if v.is_nan() {
                0.0
            } else {
                v.clamp(0.0, 65408.0)
            }; 3]
        }
    }
}

/// À un cran près du format le moins fin (5 bits) : l'arrondi du mélange n'est pas le sujet, un infini l'est.
fn pareils(a: f32, b: f32) -> bool {
    a == b || a.is_nan() && b.is_nan() || (a - b).abs() <= a.abs().min(b.abs()) / 32.0
}

fn dit(v: f32) -> String {
    if v.is_nan() {
        "pas-nb".to_owned()
    } else if v.is_infinite() {
        "infini".to_owned()
    } else {
        format!("{v}")
    }
}

/// Une ligne du tableau : ce qui est relu, une étoile devant ce que la console n'aurait pas écrit. Rend le nombre d'étoiles.
fn ligne(
    nom: &str,
    format: DXGI_FORMAT,
    octets: &[u8],
    voulus: [[f32; 3]; VALEURS.len()],
) -> usize {
    let pas = octets.len() / VALEURS.len();
    let mut etoiles = 0;
    let cases: Vec<String> = octets
        .chunks(pas)
        .zip(voulus)
        .map(|(o, voulu)| {
            let lus = lire(format, o);
            let mut un = |c: usize| {
                let bon = pareils(lus[c], voulu[c]);
                etoiles += usize::from(!bon);
                format!("{}{}", if bon { "" } else { "*" }, dit(lus[c]))
            };
            let trois = [un(0), un(1), un(2)];
            if trois[0] == trois[1] && trois[1] == trois[2] {
                trois[0].clone()
            } else {
                trois.join("/")
            }
        })
        .collect();
    println!(
        "  {nom:<44} {}",
        cases.iter().map(|c| format!("{c:>20}")).collect::<String>()
    );
    etoiles
}

/// Le banc : la carte, la file et la liste de l'essai du garde-fou, et nos programmes.
struct Banc {
    essai: Essai,
    racine: ID3D12RootSignature,
    calcul: ID3D12PipelineState,
}

impl Banc {
    fn neuf() -> Self {
        let essai = Essai::neuf([8, 8], &[[0; 4]; 64]);
        let code = programme(windows::core::s!("calcul"), windows::core::s!("cs_5_1"));
        // SAFETY: des créations simples ; le programme porte sa signature.
        unsafe {
            let racine: ID3D12RootSignature = essai.device.CreateRootSignature(0, &code).unwrap();
            let calcul = essai
                .device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&racine),
                    CS: octets(&code),
                    ..Default::default()
                })
                .unwrap();
            Self {
                essai,
                racine,
                calcul,
            }
        }
    }

    /// Une chaîne de dessin : la première couche (`None`), ou une deuxième, mélangée.
    fn dessin(
        &self,
        format: DXGI_FORMAT,
        melange: Option<(D3D12_BLEND, D3D12_BLEND)>,
    ) -> ID3D12PipelineState {
        let entree = match melange {
            None => windows::core::s!("premiere"),
            Some((_, D3D12_BLEND_SRC1_COLOR)) => windows::core::s!("seconde"),
            Some(_) => windows::core::s!("seconde_seule"),
        };
        let sommet = programme(windows::core::s!("sommet"), windows::core::s!("vs_5_1"));
        let pixel = programme(entree, windows::core::s!("ps_5_1"));
        let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
        formats[0] = format;
        let mut etat = D3D12_BLEND_DESC::default();
        etat.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
        if let Some((source, derriere)) = melange {
            etat.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: source,
                DestBlend: derriere,
                BlendOp: D3D12_BLEND_OP_ADD,
                SrcBlendAlpha: D3D12_BLEND_ONE,
                DestBlendAlpha: D3D12_BLEND_ZERO,
                BlendOpAlpha: D3D12_BLEND_OP_ADD,
                ..etat.RenderTarget[0]
            };
        }
        let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            // SAFETY: une signature vivante, empruntée le temps de l'appel.
            pRootSignature: unsafe { std::mem::transmute_copy(&self.racine) },
            VS: octets(&sommet),
            PS: octets(&pixel),
            BlendState: etat,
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
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };
        // SAFETY: une description entière, et ses programmes vivants.
        unsafe {
            self.essai
                .device
                .CreateGraphicsPipelineState(&desc)
                .unwrap()
        }
    }

    /// Ce que la carte accepte dans ce format : être dessiné, être mélangé, être écrit par un calcul.
    fn accepte(&self, format: DXGI_FORMAT) -> [bool; 3] {
        let mut sait = D3D12_FEATURE_DATA_FORMAT_SUPPORT {
            Format: format,
            ..Default::default()
        };
        // SAFETY: une question simple, dans notre structure.
        let demande = unsafe {
            self.essai.device.CheckFeatureSupport(
                D3D12_FEATURE_FORMAT_SUPPORT,
                (&raw mut sait).cast(),
                size_of_val(&sait) as u32,
            )
        };
        let un = |b: i32| demande.is_ok() && sait.Support1.0 & b != 0;
        let ecrit = sait.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE.0 != 0;
        [
            un(D3D12_FORMAT_SUPPORT1_RENDER_TARGET.0),
            un(D3D12_FORMAT_SUPPORT1_BLENDABLE.0),
            un(D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW.0) && ecrit,
        ]
    }

    /// Écrit une image de ce format par `ecrire`, et la relit, ligne par ligne, sans les octets de bourrage.
    fn image(
        &mut self,
        format: DXGI_FORMAT,
        hauteur: u32,
        pixel: bool,
        ecrire: impl FnOnce(&Self, &ID3D12Resource),
    ) -> Vec<Vec<u8>> {
        let (drapeaux, etat) = if pixel {
            (
                D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            )
        } else {
            (
                D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            )
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(LARGEUR),
            Height: hauteur,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Flags: drapeaux,
            ..Default::default()
        };
        // SAFETY: tout vit jusqu'à la fin de la fonction, et la carte a fini avant la lecture.
        unsafe {
            let device = self.essai.device.clone();
            let mut image: Option<ID3D12Resource> = None;
            device
                .CreateCommittedResource(
                    &tas(D3D12_HEAP_TYPE_DEFAULT),
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    etat,
                    None,
                    &mut image,
                )
                .unwrap();
            let image = image.unwrap();
            let mut plan = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            let (mut largeur, mut taille) = (0, 0);
            device.GetCopyableFootprints(
                &desc,
                0,
                1,
                0,
                Some(&mut plan),
                None,
                Some(&mut largeur),
                Some(&mut taille),
            );
            let descente = de_processeur(&device, D3D12_HEAP_TYPE_READBACK, taille);
            ecrire(self, &image);
            self.essai.liste.ResourceBarrier(&[transition(
                &image,
                etat,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            recopier(&self.essai.liste, &descente, &image, plan, false);
            self.essai.envoyer();
            let mut d = std::ptr::null_mut();
            descente.Map(0, None, Some(&mut d)).unwrap();
            let pas = plan.Footprint.RowPitch as usize;
            (0..hauteur as usize)
                .map(|y| {
                    std::slice::from_raw_parts(d.cast::<u8>().add(y * pas), largeur as usize)
                        .to_vec()
                })
                .collect()
        }
    }

    fn vues(
        &self,
        sorte: D3D12_DESCRIPTOR_HEAP_TYPE,
        drapeaux: D3D12_DESCRIPTOR_HEAP_FLAGS,
    ) -> ID3D12DescriptorHeap {
        let desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: sorte,
            NumDescriptors: 1,
            Flags: drapeaux,
            ..Default::default()
        };
        // SAFETY: une création simple.
        unsafe { self.essai.device.CreateDescriptorHeap(&desc).unwrap() }
    }

    /// Les valeurs, puis une deuxième couche dans chacune des lignes qui suivent la première.
    fn par_pixel(&mut self, format: DXGI_FORMAT, melanges: bool) -> Vec<Vec<u8>> {
        let hauteur = if melanges { LIGNES } else { 1 };
        let vues = self.vues(
            D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
        );
        let premiere = self.dessin(format, None);
        let suivantes: Vec<_> = if melanges {
            MELANGES
                .iter()
                .map(|m| self.dessin(format, Some((m.1, m.2))))
                .collect()
        } else {
            Vec::new()
        };
        // Les programmes et les vues vivent jusqu'après l'envoi, qui se fait dans `image`.
        self.image(format, hauteur, true, |banc, image| {
            let liste = &banc.essai.liste;
            let zone = |de: u32, a: u32| RECT {
                left: 0,
                top: de as i32,
                right: LARGEUR as i32,
                bottom: a as i32,
            };
            // SAFETY: une liste ouverte, des objets vivants ; les constantes ont la taille annoncée par la signature.
            unsafe {
                let cible = vues.GetCPUDescriptorHandleForHeapStart();
                banc.essai.device.CreateRenderTargetView(image, None, cible);
                liste.SetGraphicsRootSignature(&banc.racine);
                liste.SetGraphicsRoot32BitConstants(0, LARGEUR, VALEURS.as_ptr().cast(), 0);
                liste.OMSetRenderTargets(1, Some(&cible), false, None);
                liste.RSSetViewports(&[D3D12_VIEWPORT {
                    Width: LARGEUR as f32,
                    Height: hauteur as f32,
                    MaxDepth: 1.0,
                    ..Default::default()
                }]);
                liste.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                liste.RSSetScissorRects(&[zone(0, hauteur)]);
                liste.SetPipelineState(&premiere);
                liste.DrawInstanced(3, 1, 0, 0);
                let mut y = 1;
                for suivante in &suivantes {
                    liste.SetPipelineState(suivante);
                    for [c, t] in COUCHES {
                        // L'alpha de la deuxième couche : ce qu'elle ne laisse pas passer.
                        let couche = [c, t, 1.0 - t, 0.0];
                        liste.SetGraphicsRoot32BitConstants(0, 4, couche.as_ptr().cast(), LARGEUR);
                        liste.RSSetScissorRects(&[zone(y, y + 1)]);
                        liste.DrawInstanced(3, 1, 0, 0);
                        y += 1;
                    }
                }
            }
        })
    }

    fn par_calcul(&mut self, format: DXGI_FORMAT) -> Vec<Vec<u8>> {
        let vues = self.vues(
            D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
        );
        self.image(format, 1, false, |banc, image| {
            let liste = &banc.essai.liste;
            // SAFETY: une liste ouverte, des objets vivants ; les constantes ont la taille annoncée par la signature.
            unsafe {
                banc.essai.device.CreateUnorderedAccessView(
                    image,
                    None,
                    None,
                    vues.GetCPUDescriptorHandleForHeapStart(),
                );
                liste.SetDescriptorHeaps(&[Some(vues.clone())]);
                liste.SetComputeRootSignature(&banc.racine);
                liste.SetPipelineState(&banc.calcul);
                liste.SetComputeRoot32BitConstants(0, LARGEUR, VALEURS.as_ptr().cast(), 0);
                liste.SetComputeRootDescriptorTable(1, vues.GetGPUDescriptorHandleForHeapStart());
                liste.Dispatch(LARGEUR, 1, 1);
            }
        })
    }
}

fn programme(entree: windows::core::PCSTR, cible: windows::core::PCSTR) -> Vec<u8> {
    crate::host::compile(PROGRAMMES, entree, cible).unwrap()
}

pub(super) fn octets(code: &[u8]) -> D3D12_SHADER_BYTECODE {
    D3D12_SHADER_BYTECODE {
        pShaderBytecode: code.as_ptr().cast(),
        BytecodeLength: code.len(),
    }
}

/// Imprime tout le tableau. Rend, pour les formats dessinés, les lignes de la première couche telles que relues.
fn tableau() -> Vec<(DXGI_FORMAT, Vec<[f32; 3]>)> {
    let mut banc = Banc::neuf();
    let mut premieres = Vec::new();
    println!(
        "ce que la carte écrit ; * : ce que la console n'écrirait pas, à un cran près ; rouge/vert/bleu quand ils diffèrent"
    );
    println!(
        "  {:<44} {}",
        "valeur donnée",
        VALEURS
            .iter()
            .map(|v| format!("{:>20}", dit(*v)))
            .collect::<String>()
    );
    for (nom, format) in [
        ("RGBA16F", DXGI_FORMAT_R16G16B16A16_FLOAT),
        ("R11G11B10F", DXGI_FORMAT_R11G11B10_FLOAT),
        ("R9G9B9E5", DXGI_FORMAT_R9G9B9E5_SHAREDEXP),
    ] {
        let [dessine, melange, calcule] = banc.accepte(format);
        let voulus = VALEURS.map(|v| voulu_par_la_console(format, v));
        let mut etoiles = [0; 3];
        if dessine {
            let lignes = banc.par_pixel(format, melange);
            etoiles[0] = ligne(
                &format!("{nom}, sortie de pixel"),
                format,
                &lignes[0],
                voulus,
            );
            let relus: Vec<[f32; 3]> = lignes[0]
                .chunks(lignes[0].len() / VALEURS.len())
                .map(|o| lire(format, o))
                .collect();
            let couches = MELANGES.iter().flat_map(|m| COUCHES.map(|c| (m, c)));
            for (octets, ((sorte, _, derriere), [c, t])) in lignes[1..].iter().zip(couches) {
                // Calculé sur ce que la CONSOLE aurait dessous, puis rangé par sa règle.
                let passe = if *derriere == D3D12_BLEND_ONE { 1.0 } else { t };
                let dessus = voulus.map(|dessous| {
                    std::array::from_fn(|k| voulu_par_la_console(format, c + dessous[k] * passe)[k])
                });
                etoiles[2] += ligne(
                    &format!("{nom}, {sorte} : c {c}, t {t}"),
                    format,
                    octets,
                    dessus,
                );
            }
            premieres.push((format, relus));
        }
        if calcule {
            etoiles[1] = ligne(
                &format!("{nom}, écriture de calcul"),
                format,
                &banc.par_calcul(format)[0],
                voulus,
            );
        }
        if !dessine || !calcule {
            println!(
                "  {nom} : dessiné {dessine}, écrit par calcul {calcule} ; le moteur met RGBA16F à la place (`target_format`)"
            );
        }
        let [pixel, calcul, couches] = etoiles;
        println!(
            "  {nom} : {pixel} écarts en sortie de pixel, {calcul} en écriture de calcul, {couches} avec une deuxième couche"
        );
    }
    premieres
}

/// Ce que le reste suppose : les nombres ordinaires passent, et le plus grand du format aussi.
fn temoins(premieres: &[(DXGI_FORMAT, Vec<[f32; 3]>)]) {
    let (format, lus) = &premieres[0];
    assert_eq!(*format, DXGI_FORMAT_R16G16B16A16_FLOAT);
    assert_eq!(
        (lus[0], lus[1], lus[7]),
        ([1.0; 3], [65504.0; 3], [-1.0; 3])
    );
}

/// Sur la carte logicielle, pour que l'essai lui-même soit vérifié à chaque fois ; ce qu'elle fait d'un débordement ne dit rien de
/// la vraie.
#[test]
fn les_couleurs_ordinaires_passent_sans_changer() {
    temoins(&tableau());
}

/// Moins de dix secondes, un seul périphérique, ouvert sans passer par le réglage du pilote. À lancer avec `--nocapture`.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, PC au repos"]
fn ce_que_la_vraie_carte_fait_d_un_debordement() {
    VRAIE.set(true);
    let premieres = tableau();
    temoins(&premieres);
    let infini = premieres
        .iter()
        .any(|(_, lus)| lus[2..5].iter().flatten().any(|v| v.is_infinite()));
    println!(
        "{}",
        if infini {
            "la carte fait un INFINI d'une couleur trop grande, la console non : il faudra la borner à l'écriture (pas encore de réglage pour cela)"
        } else {
            "la carte borne une couleur trop grande comme la console : rien à corriger à l'écriture"
        }
    );
}

#[test]
fn les_formats_se_lisent_et_se_rangent() {
    assert_eq!(
        [
            decimal(0x3c00, 10),
            decimal(0x7bff, 10),
            decimal(0x7c00, 10),
            decimal(1, 10)
        ],
        [1.0, 65504.0, f32::INFINITY, 2f32.powi(-24)]
    );
    assert!(decimal(0x7e00, 10).is_nan());
    assert_eq!([decimal(0x7bf, 6), decimal(0x3df, 5)], [65024.0, 64512.0]);
    let console = VALEURS.map(|v| voulu_par_la_console(DXGI_FORMAT_R16G16B16A16_FLOAT, v)[0]);
    assert_eq!(
        console[..6],
        [1.0, 65504.0, 65504.0, 65504.0, 65504.0, f32::INFINITY]
    );
    assert!(console[6].is_nan() && console[7] == -1.0);
    assert_eq!(
        voulu_par_la_console(DXGI_FORMAT_R11G11B10_FLOAT, 70000.0),
        [65024.0, 65024.0, 64512.0]
    );
    assert_eq!(
        voulu_par_la_console(DXGI_FORMAT_R11G11B10_FLOAT, -1.0),
        [0.0; 3]
    );
    // Un cran d'arrondi est pardonné ; un infini, un signe ou un rouge perdu, jamais.
    assert!(pareils(59968.0, 60000.0) && pareils(f32::INFINITY, f32::INFINITY));
    for (a, b) in [
        (f32::INFINITY, 65504.0),
        (f32::NAN, 65504.0),
        (-1.0, 0.0),
        (0.0, 1.0),
    ] {
        assert!(!pareils(a, b) && !pareils(b, a), "{a} {b}");
    }
    // Un point de chaque format, relu octet par octet.
    assert_eq!(
        lire(
            DXGI_FORMAT_R16G16B16A16_FLOAT,
            &[0x00, 0x3c, 0x00, 0xbc, 0xff, 0x7b, 0x00, 0x3c]
        ),
        [1.0, -1.0, 65504.0]
    );
    assert_eq!(
        lire(
            DXGI_FORMAT_R11G11B10_FLOAT,
            &(0x3c0u32 | 0x3c0 << 11 | 0x1e0 << 22).to_le_bytes()
        ),
        [1.0; 3]
    );
    assert_eq!(
        lire(
            DXGI_FORMAT_R9G9B9E5_SHAREDEXP,
            &(256u32 | 256 << 9 | 256 << 18 | 16 << 27).to_le_bytes()
        ),
        [1.0; 3]
    );
}
