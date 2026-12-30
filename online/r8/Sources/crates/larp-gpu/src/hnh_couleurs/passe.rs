//! La passe de calcul des couleurs : ses programmes, ses vues, ses petites images, ses comptes et ses dates. Rien ici ne connaît
//! le jeu.

use std::sync::{Arc, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R32_TYPELESS, DXGI_SAMPLE_DESC,
};
use windows::core::Result;

use super::regle::{CONSTANTES, CONSTANTES_AMBIANCE, CONSTANTES_VOISINS, Constantes, MOTS};
use crate::host::transition;

const SOURCE: &str = include_str!("shader.hlsl");
const SOURCE_PETITES: &str = include_str!("halo.hlsl");

/// Les places : une par passage que la carte n'a pas fini, avec ses trois vues et son relevé.
pub(super) const PLACES: u64 = 16;
const VUES: u64 = 3;
/// Un relevé : les comptes, puis deux dates.
const COMPTES: u64 = 4 * MOTS as u64;
const RELEVE: u64 = 1024;
const _: () = assert!(COMPTES + 16 <= RELEVE);

/// Les petites images des voisins : cinq étages qui descendent (un point pour 8, 16, 32, 64 puis 128 de la scène), puis quatre
/// qui remontent. Le programme lit le dernier fait, de l'étage 0 ; ou, par temps de pluie, la dernière image, faite de lui et de ce
/// qu'un sol mouillé renvoie.
const ETAGES: usize = 5;
const PETITES: usize = 2 * ETAGES;
const MOUILLEE: usize = PETITES - 1;
/// Dans leur tas : lire puis écrire chacune ; puis, par place, les trois vues d'un passage, la petite image et le premier étage.
const VUES_PETITES: usize = 2 * PETITES;
const VUES_VOISINS: usize = VUES as usize + 2;
/// Ce que `halo.hlsl` attend : la lumière à partir de laquelle un point éclaire ses voisins ; ce qui retient les grandes
/// surfaces claires, à partir du troisième étage ; la part de l'étage du dessous, pour l'éclat et pour la clarté.
const SEUIL: f32 = 0.5;
const LIMITE: f32 = 0.5;
const PARTS: [f32; 2] = [0.55, 0.7];

type Faits<T> = std::result::Result<T, String>;

/// Des programmes faits sur un fil à part, au premier besoin : une demi-seconde de compilation n'arrête pas le jeu.
struct Plus<T> {
    faits: Arc<OnceLock<Faits<T>>>,
    demandes: bool,
}

impl<T: Send + Sync + 'static> Plus<T> {
    fn rien() -> Plus<T> {
        Plus { faits: Arc::default(), demandes: false }
    }

    fn prets(&mut self, device: &ID3D12Device, nom: &str, faire: fn(&ID3D12Device) -> Faits<T>) -> Faits<bool> {
        if !self.demandes {
            self.demandes = true;
            let (device, vers) = (device.clone(), self.faits.clone());
            let fil = std::thread::Builder::new().name(nom.to_owned());
            fil.spawn(move || drop(vers.set(faire(&device)))).map_err(|e| format!("pas de fil : {e}"))?;
        }
        self.faits.get().map_or(Ok(false), |faits| faits.as_ref().map(|_| true).map_err(Clone::clone))
    }

    fn la(&self) -> Option<&T> {
        self.faits.get()?.as_ref().ok()
    }
}

pub(super) struct Passe {
    device: ID3D12Device,
    racine: ID3D12RootSignature,
    programme: ID3D12PipelineState,
    vues: ID3D12DescriptorHeap,
    pas: usize,
    comptes: ID3D12Resource,
    releves: ID3D12Resource,
    lus: *const u8,
    /// Les dates de la carte, et les microsecondes d'un tic.
    dates: Option<(ID3D12QueryHeap, f64)>,
    voisins: Plus<Voisins>,
    ambiances: Plus<Ambiances>,
}

// SAFETY: des objets sans fil attitré, et une carte de mémoire à nous, lue sous le verrou de celui qui tient la passe.
unsafe impl Send for Passe {}

/// Ce qu'un passage fini laisse : les comptes depuis le début, et son temps de carte.
pub(super) struct Releve {
    pub(super) comptes: [u32; MOTS],
    pub(super) microsecondes: Option<f64>,
}

fn ressource(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, desc: &D3D12_RESOURCE_DESC) -> Result<ID3D12Resource> {
    let etat = if sorte == D3D12_HEAP_TYPE_READBACK { D3D12_RESOURCE_STATE_COPY_DEST } else { D3D12_RESOURCE_STATE_COMMON };
    let mut faite: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas(sorte), D3D12_HEAP_FLAG_NONE, desc, etat, None, &mut faite)? };
    faite.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

pub(super) fn tas(sorte: D3D12_HEAP_TYPE) -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() }
}

fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64, drapeaux: D3D12_RESOURCE_FLAGS) -> Result<ID3D12Resource> {
    ressource(
        device,
        sorte,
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
    )
}

/// L'image corrigée, à l'état commun entre deux listes.
pub(super) fn image(device: &ID3D12Device, [largeur, hauteur]: [u32; 2], format: DXGI_FORMAT) -> Result<ID3D12Resource> {
    ressource(
        device,
        D3D12_HEAP_TYPE_DEFAULT,
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(largeur),
            Height: hauteur,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        },
    )
}

/// Pose la vue qui lit une image entière.
///
/// # Safety
/// `ici` est une place d'un tas vivant, que la carte ne lit pas.
unsafe fn vue_lue(device: &ID3D12Device, image: &ID3D12Resource, format: DXGI_FORMAT, ici: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
    };
    // SAFETY: celle de l'appelant.
    unsafe { device.CreateShaderResourceView(image, Some(&desc), ici) };
}

/// Et celle qui l'écrit.
///
/// # Safety
/// La même.
unsafe fn vue_ecrite(device: &ID3D12Device, image: &ID3D12Resource, format: DXGI_FORMAT, ici: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
    };
    // SAFETY: celle de l'appelant.
    unsafe { device.CreateUnorderedAccessView(image, None, Some(&desc), ici) };
}

fn programme(device: &ID3D12Device, code: &[u8], racine: &ID3D12RootSignature) -> Result<ID3D12PipelineState> {
    // SAFETY: une création simple ; le code et la signature vivent pendant l'appel.
    unsafe {
        device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(racine),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        })
    }
}

/// Compile un des programmes de `shader.hlsl` : `quoi`, les lignes qui le choisissent.
fn compiler(quoi: &str) -> Faits<Vec<u8>> {
    crate::host::compile(&format!("{quoi}{SOURCE}"), windows::core::s!("main"), windows::core::s!("cs_5_1"))
        .map_err(|e| format!("programme refusé : {e}"))
}

/// Et un de ceux de `halo.hlsl`.
fn petite(entree: windows::core::PCSTR) -> Faits<Vec<u8>> {
    crate::host::compile(SOURCE_PETITES, entree, windows::core::s!("cs_5_1"))
        .map_err(|e| format!("programme des voisins refusé : {e}"))
}

/// Les deux programmes de l'ambiance du temps, dans le même ordre que ceux des voisins, et celui du sol mouillé.
struct Ambiances {
    racine: ID3D12RootSignature,
    programmes: [ID3D12PipelineState; 2],
    racine_petites: ID3D12RootSignature,
    mouiller: ID3D12PipelineState,
}

impl Ambiances {
    fn neuves(device: &ID3D12Device) -> Faits<Ambiances> {
        let lampes = compiler("#define VOISINS 1\n#define AMBIANCE 1\n")?;
        let realiste = compiler("#define VOISINS 1\n#define REALISTE 1\n#define AMBIANCE 1\n")?;
        let mouiller = petite(windows::core::s!("mouiller"))?;
        let faites = || -> Result<Ambiances> {
            // SAFETY: des créations simples ; les deux premiers programmes portent la même signature.
            let racine: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, &lampes)? };
            // SAFETY: la même.
            let racine_petites: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, &mouiller)? };
            Ok(Ambiances {
                programmes: [programme(device, &lampes, &racine)?, programme(device, &realiste, &racine)?],
                racine,
                mouiller: programme(device, &mouiller, &racine_petites)?,
                racine_petites,
            })
        };
        faites().map_err(|e| format!("objets de l'ambiance refusés : {e}"))
    }
}

/// Les programmes qui lisent les voisins d'un point, pour l'éclat des lampes et le style Réaliste.
struct Voisins {
    racine: ID3D12RootSignature,
    /// Les trois premiers styles avec les lampes, puis le style Réaliste.
    programmes: [ID3D12PipelineState; 2],
    racine_petites: ID3D12RootSignature,
    /// `reduire`, `descendre`, `remonter`.
    petites: [ID3D12PipelineState; 3],
}

impl Voisins {
    fn neufs(device: &ID3D12Device) -> Faits<Voisins> {
        let lampes = compiler("#define VOISINS 1\n")?;
        let realiste = compiler("#define VOISINS 1\n#define REALISTE 1\n")?;
        let reduire = petite(windows::core::s!("reduire"))?;
        let descendre = petite(windows::core::s!("descendre"))?;
        let remonter = petite(windows::core::s!("remonter"))?;
        let faits = || -> Result<Voisins> {
            // SAFETY: des créations simples ; les programmes d'une même source portent la même signature.
            let racine: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, &lampes)? };
            // SAFETY: la même.
            let racine_petites: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, &reduire)? };
            Ok(Voisins {
                programmes: [programme(device, &lampes, &racine)?, programme(device, &realiste, &racine)?],
                petites: [
                    programme(device, &reduire, &racine_petites)?,
                    programme(device, &descendre, &racine_petites)?,
                    programme(device, &remonter, &racine_petites)?,
                ],
                racine,
                racine_petites,
            })
        };
        faits().map_err(|e| format!("objets des voisins refusés : {e}"))
    }
}

/// Les petites images des voisins pour une taille de scène, et les vues des passages qui les lisent. À l'état commun entre deux
/// listes. Chaque envoi en garde une main jusqu'à ce que la carte l'ait fini : rien n'est rendu avant.
pub(super) struct Petites {
    pub(super) taille: [u32; 2],
    images: Vec<(ID3D12Resource, [u32; 2])>,
    vues: ID3D12DescriptorHeap,
    pas: usize,
}

impl Petites {
    pub(super) fn neuves(device: &ID3D12Device, taille: [u32; 2]) -> Result<Petites> {
        let mut tailles = [taille.map(|t| t.div_ceil(8)); ETAGES];
        for k in 1..ETAGES {
            tailles[k] = tailles[k - 1].map(|t| t.div_ceil(2));
        }
        let mut images = Vec::with_capacity(PETITES);
        for t in tailles.iter().chain(&tailles[..ETAGES - 1]).chain(&tailles[..1]) {
            images.push((image(device, *t, DXGI_FORMAT_R16G16B16A16_FLOAT)?, *t));
        }
        let sorte = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: des créations simples ; les vues sont posées dans le tas fait juste avant, que rien ne lit encore.
        unsafe {
            let vues: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: sorte,
                NumDescriptors: (VUES_PETITES + PLACES as usize * VUES_VOISINS) as u32,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            })?;
            let faites = Petites { taille, images, vues, pas: device.GetDescriptorHandleIncrementSize(sorte) as usize };
            let debut = faites.vues.GetCPUDescriptorHandleForHeapStart().ptr;
            for (k, (image, _)) in faites.images.iter().enumerate() {
                let ici = |k: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: debut + k * faites.pas };
                vue_lue(device, image, DXGI_FORMAT_R16G16B16A16_FLOAT, ici(2 * k));
                vue_ecrite(device, image, DXGI_FORMAT_R16G16B16A16_FLOAT, ici(2 * k + 1));
            }
            Ok(faites)
        }
    }

    pub(super) fn ressources(&self) -> impl Iterator<Item = &ID3D12Resource> {
        self.images.iter().map(|(image, _)| image)
    }

    /// 1 / la taille d'une de ces images ; celle que lit le programme est à la même taille que la première.
    pub(super) fn inverse(&self, k: usize) -> [f32; 2] {
        self.images[k].1.map(|t| 1.0 / t as f32)
    }

    /// Celles d'un passage : toutes, la dernière seulement s'il pleut.
    fn toutes(&self, mouille: bool, avant: D3D12_RESOURCE_STATES, apres: D3D12_RESOURCE_STATES) -> Vec<D3D12_RESOURCE_BARRIER> {
        self.ressources().take(MOUILLEE + usize::from(mouille)).map(|image| transition(image, avant, apres)).collect()
    }

    /// Enregistre les petites images d'une scène, laissées lisibles par le programme. `mouille` : ce qu'un sol mouillé renvoie des
    /// lampes, et de quoi le faire.
    ///
    /// # Safety
    /// Une liste ouverte, le tas de ces vues posé, la scène lisible par les programmes de calcul et sa vue à la place `scene` du
    /// tas. Tout vit jusqu'à ce que la carte ait fini.
    unsafe fn remplir(
        &self,
        liste: &ID3D12GraphicsCommandList,
        voisins: &Voisins,
        scene: usize,
        mouille: Option<(&Ambiances, f32)>,
    ) {
        let ecrit = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        // Une étape : son programme, les deux vues lues, 1 / la taille lue, l'image écrite, les quatre derniers mots.
        let etape = |programme: &ID3D12PipelineState, lues: [usize; 2], lue: [f32; 2], vers: usize, fin: [f32; 4]| {
            let (image, [largeur, hauteur]) = &self.images[vers];
            let ecrite = self.inverse(vers);
            let mots = [lue[0], lue[1], ecrite[0], ecrite[1], fin[0], fin[1], fin[2], fin[3]];
            // SAFETY: celle de l'appelant ; les vues sont dans le tas, les mots lus pendant l'appel.
            unsafe {
                let debut = self.vues.GetGPUDescriptorHandleForHeapStart().ptr;
                let vue = |k: usize| D3D12_GPU_DESCRIPTOR_HANDLE { ptr: debut + (k * self.pas) as u64 };
                liste.SetPipelineState(programme);
                liste.SetComputeRoot32BitConstants(0, mots.len() as u32, mots.as_ptr().cast(), 0);
                liste.SetComputeRootDescriptorTable(1, vue(lues[0]));
                liste.SetComputeRootDescriptorTable(2, vue(lues[1]));
                liste.SetComputeRootDescriptorTable(3, vue(2 * vers + 1));
                liste.Dispatch(largeur.div_ceil(8), hauteur.div_ceil(8), 1);
                liste.ResourceBarrier(&[transition(image, ecrit, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
            }
        };
        // SAFETY: celle de l'appelant.
        unsafe {
            liste.ResourceBarrier(&self.toutes(mouille.is_some(), D3D12_RESOURCE_STATE_COMMON, ecrit));
            liste.SetComputeRootSignature(&voisins.racine_petites);
        }
        let [reduire, descendre, remonter] = &voisins.petites;
        etape(reduire, [scene; 2], self.taille.map(|t| 1.0 / t as f32), 0, [0.0, 0.0, 0.0, SEUIL]);
        for k in 1..ETAGES {
            let limite = if k >= 2 { LIMITE } else { 0.0 };
            etape(descendre, [2 * (k - 1); 2], self.inverse(k - 1), k, [0.0, 0.0, limite, SEUIL]);
        }
        for k in (0..ETAGES - 1).rev() {
            // Sous le plus grand des étages qui remontent, le dernier qui descend.
            let dessous = if k + 2 == ETAGES { ETAGES - 1 } else { ETAGES + k + 1 };
            etape(remonter, [2 * k, 2 * dessous], self.inverse(dessous), ETAGES + k, [PARTS[0], PARTS[1], 0.0, 0.0]);
        }
        if let Some((ambiances, part)) = mouille {
            // SAFETY: celle de l'appelant.
            unsafe { liste.SetComputeRootSignature(&ambiances.racine_petites) };
            etape(&ambiances.mouiller, [2 * ETAGES; 2], self.inverse(ETAGES), MOUILLEE, [part, 0.0, 0.0, 0.0]);
        }
    }
}

impl Passe {
    /// `hz` : les tics par seconde de la file qui portera les listes (0 : sans dates).
    pub(super) fn neuve(device: &ID3D12Device, hz: u64) -> std::result::Result<Passe, String> {
        let code = compiler("")?;
        let faite = || -> Result<Passe> {
            // SAFETY: des créations simples ; le programme porte sa signature.
            unsafe {
                let racine: ID3D12RootSignature = device.CreateRootSignature(0, &code)?;
                let programme = programme(device, &code, &racine)?;
                let sorte = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
                let vues: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: sorte,
                    NumDescriptors: (PLACES * VUES) as u32,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    ..Default::default()
                })?;
                let comptes = tampon(device, D3D12_HEAP_TYPE_DEFAULT, COMPTES, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)?;
                let releves = tampon(device, D3D12_HEAP_TYPE_READBACK, RELEVE * PLACES, D3D12_RESOURCE_FLAG_NONE)?;
                let mut lus = std::ptr::null_mut();
                releves.Map(0, None, Some(&mut lus))?;
                let mut dates: Option<ID3D12QueryHeap> = None;
                if hz != 0 {
                    let desc = D3D12_QUERY_HEAP_DESC {
                        Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
                        Count: 2 * PLACES as u32,
                        ..Default::default()
                    };
                    device.CreateQueryHeap(&desc, &mut dates)?;
                }
                Ok(Passe {
                    device: device.clone(),
                    racine,
                    programme,
                    pas: device.GetDescriptorHandleIncrementSize(sorte) as usize,
                    vues,
                    comptes,
                    releves,
                    lus: lus.cast(),
                    dates: dates.map(|d| (d, 1e6 / hz as f64)),
                    voisins: Plus::rien(),
                    ambiances: Plus::rien(),
                })
            }
        };
        faite().map_err(|e| format!("objets refusés : {e}"))
    }

    /// Les programmes des voisins sont-ils prêts ? Le premier appel les fait faire.
    pub(super) fn voisins_prets(&mut self) -> Faits<bool> {
        self.voisins.prets(&self.device, "HNH lampes", Voisins::neufs)
    }

    /// De même pour ceux de l'ambiance.
    pub(super) fn ambiances_pretes(&mut self) -> Faits<bool> {
        self.ambiances.prets(&self.device, "HNH ambiance", Ambiances::neuves)
    }

    /// Enregistre un passage : la scène est lue, l'image corrigée écrite et rendue à l'état commun, les comptes et les dates
    /// copiés dans le relevé de la place. `petites` : pour les lampes, ou pour le style Réaliste (`true`), une fois leurs
    /// programmes prêts ; sans elles, le programme des trois premiers styles. Avec elles, et une ambiance dans `reglage` : les
    /// programmes de l'ambiance, s'ils sont prêts.
    ///
    /// # Safety
    /// Une liste ouverte. La scène est lisible par les programmes de calcul, `sortie` à l'état commun, et les deux vivent
    /// jusqu'à ce que la carte ait fini, comme `petites`. Aucune liste que la carte n'a pas finie n'utilise `place`.
    pub(super) unsafe fn enregistrer(
        &self,
        liste: &ID3D12GraphicsCommandList,
        place: u64,
        scene: (&ID3D12Resource, DXGI_FORMAT),
        sortie: (&ID3D12Resource, DXGI_FORMAT),
        reglage: &Constantes,
        petites: Option<(&Petites, bool)>,
    ) {
        let voisins = petites.and_then(|(p, realiste)| Some((p, self.voisins.la()?, realiste)));
        let ambiances = self.ambiances.la().filter(|_| reglage.ambiance());
        let mouille = ambiances.filter(|_| reglage.a_trainee != 0.0).map(|a| (a, reglage.a_trainee));
        let (vues, debut) = match voisins {
            Some((petites, ..)) => (&petites.vues, VUES_PETITES + place as usize * VUES_VOISINS),
            None => (&self.vues, (place * VUES) as usize),
        };
        let releve = place * RELEVE;
        let (commun, ecrit, copie) =
            (D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
        // SAFETY: celle de l'appelant ; les vues sont dans le tas choisi, à la place donnée.
        unsafe {
            let ici = |k: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: vues.GetCPUDescriptorHandleForHeapStart().ptr + (debut + k) * self.pas,
            };
            vue_lue(&self.device, scene.0, scene.1, ici(0));
            vue_ecrite(&self.device, sortie.0, sortie.1, ici(1));
            self.device.CreateUnorderedAccessView(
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
            if let Some((petites, ..)) = voisins {
                // Le dernier étage qui remonte (ou lui et le sol mouillé), puis le premier qui descend.
                let derniere = if mouille.is_some() { MOUILLEE } else { ETAGES };
                vue_lue(&self.device, &petites.images[derniere].0, DXGI_FORMAT_R16G16B16A16_FLOAT, ici(3));
                vue_lue(&self.device, &petites.images[0].0, DXGI_FORMAT_R16G16B16A16_FLOAT, ici(4));
            }
            let date = |k: u32| {
                if let Some((dates, _)) = &self.dates {
                    liste.EndQuery(dates, D3D12_QUERY_TYPE_TIMESTAMP, 2 * place as u32 + k);
                }
            };
            date(0);
            liste.ResourceBarrier(&[transition(sortie.0, commun, ecrit)]);
            liste.SetDescriptorHeaps(&[Some(vues.clone())]);
            let (racine, programme, mots) = match voisins {
                Some((petites, faits, realiste)) => {
                    petites.remplir(liste, faits, debut, mouille);
                    let lequel = usize::from(realiste);
                    match ambiances {
                        Some(faites) => (&faites.racine, &faites.programmes[lequel], CONSTANTES_AMBIANCE),
                        None => (&faits.racine, &faits.programmes[lequel], CONSTANTES_VOISINS),
                    }
                }
                None => (&self.racine, &self.programme, CONSTANTES),
            };
            liste.SetComputeRootSignature(racine);
            liste.SetPipelineState(programme);
            liste.SetComputeRoot32BitConstants(0, mots, (&raw const *reglage).cast(), 0);
            liste.SetComputeRootDescriptorTable(
                1,
                D3D12_GPU_DESCRIPTOR_HANDLE { ptr: vues.GetGPUDescriptorHandleForHeapStart().ptr + (debut * self.pas) as u64 },
            );
            liste.Dispatch(reglage.taille[0].div_ceil(8), reglage.taille[1].div_ceil(8), 1);
            liste.ResourceBarrier(&[transition(sortie.0, ecrit, commun), transition(&self.comptes, ecrit, copie)]);
            if let Some((petites, ..)) = voisins {
                liste.ResourceBarrier(&petites.toutes(mouille.is_some(), D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, commun));
            }
            date(1);
            liste.CopyBufferRegion(&self.releves, releve, &self.comptes, 0, COMPTES);
            if let Some((dates, _)) = &self.dates {
                liste.ResolveQueryData(dates, D3D12_QUERY_TYPE_TIMESTAMP, 2 * place as u32, 2, &self.releves, releve + COMPTES);
            }
            liste.ResourceBarrier(&[transition(&self.comptes, copie, ecrit)]);
        }
    }

    /// Le relevé d'un passage que la carte a fini.
    pub(super) fn relire(&self, place: u64) -> Releve {
        let ici = (place % PLACES * RELEVE) as usize;
        // SAFETY: notre tampon, ouvert tant qu'il vit ; des nombres, valides quoi qu'il y ait dedans.
        unsafe {
            let mots = self.lus.add(ici).cast::<u32>();
            let dates = self.lus.add(ici + COMPTES as usize).cast::<u64>();
            Releve {
                comptes: std::array::from_fn(|k| mots.add(k).read_volatile()),
                microsecondes: self.dates.as_ref().and_then(|(_, tic)| {
                    let [avant, apres] = [dates.read_volatile(), dates.add(1).read_volatile()];
                    apres.checked_sub(avant).map(|tics| tics as f64 * tic)
                }),
            }
        }
    }
}
