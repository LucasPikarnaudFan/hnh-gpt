//! Banc de vraie carte de « 0 fois n'importe quoi = 0 » (`LARP_HNH_ZERO_SUR`, dans `larp-shader`) : ce que coûte chaque façon
//! d'écrire la multiplication, et ce que la carte et son pilote rendent vraiment pour 0 fois l'infini. Seul, PC au repos.
//!
//! Les programmes (`multiplier.hlsl`) sont faits au moment de l'essai par `dxc.exe`, la trousse de Windows : comme ceux du
//! jeu, ils arrivent au pilote au format DXIL, avec ou sans le drapeau « fast ». Rien d'autre n'est touché (aucun profil).

use std::mem::ManuallyDrop;
use std::process::Command;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

const DXC: &str = r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe";

const FORMES: [&str; 7] = [
    "ordinaire, « fast » (moteur d'office)",
    "ordinaire, sans « fast »",
    "exacte, deux tests (LARP_HNH_ZERO_SUR)",
    "exacte, deux tests, « fast » (LARP_SHADER_OPT=32511)",
    "exacte, un test (LARP_HNH_ZERO_SUR)",
    "facteurs remis à zéro avant, deux tests",
    "facteur remis à zéro avant, un test",
];

/// Des couples (a, b, c) : le programme rend a × b, a × 1/c et (a borné entre 0 et 1) × racine inverse de c.
const COUPLES: [[f32; 3]; 8] = [
    [0.0, f32::INFINITY, 0.0],
    [0.0, f32::NAN, 0.0],
    [-0.0, f32::NEG_INFINITY, 0.0],
    [0.0, 3.0, 2.0],
    [2.0, 3.0, 4.0],
    [2.0, f32::INFINITY, 0.0],
    [f32::INFINITY, 0.0, 4.0],
    [f32::NAN, 0.0, 4.0],
];

/// La règle de la console.
fn console(a: f32, b: f32) -> f32 {
    if a == 0.0 || b == 0.0 { 0.0 } else { a * b }
}

fn fabriquer(forme: usize, verifier: bool) -> Vec<u8> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/src/hnh_zero_banc/multiplier.hlsl");
    let sortie = std::env::temp_dir().join(format!("hnh-zero-{}-{forme}-{verifier}.dxil", std::process::id()));
    let mut ordre = Command::new(DXC);
    ordre.args(["-nologo", "-T", "cs_6_0", "-E", "main", "-HV", "2018", "-D", &format!("FORME={forme}")]);
    if verifier {
        ordre.args(["-D", "VERIFIER=1"]);
    }
    let fait = ordre.arg("-Fo").arg(&sortie).arg(source).output().expect("dxc.exe, de la trousse de Windows");
    assert!(fait.status.success(), "{}", String::from_utf8_lossy(&fait.stderr));
    let code = std::fs::read(&sortie).unwrap();
    let _ = std::fs::remove_file(&sortie);
    code
}

/// Un périphérique, une liste ouverte, deux tampons lus et écrits par la carte, et les dates.
struct Banc {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    lus: ID3D12Resource,
    ecrits: ID3D12Resource,
    retour: ID3D12Resource,
    dates: ID3D12QueryHeap,
    hz: f64,
}

const OCTETS: u64 = 32 * 1024;
const DATES: u32 = 32;

impl Banc {
    fn neuf() -> Banc {
        // SAFETY: des créations simples, sur la première carte.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = usine.EnumAdapters(0).unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let mut dates: Option<ID3D12QueryHeap> = None;
            let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: DATES, ..Default::default() };
            device.CreateQueryHeap(&desc, &mut dates).unwrap();
            let carte = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
            Banc {
                lus: tampon(&device, D3D12_HEAP_TYPE_DEFAULT, carte),
                ecrits: tampon(&device, D3D12_HEAP_TYPE_DEFAULT, carte),
                retour: tampon(&device, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE),
                dates: dates.unwrap(),
                hz: file.GetTimestampFrequency().unwrap() as f64,
                fini: device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap(),
                envois: 0,
                file,
                memoire,
                liste,
                device,
            }
        }
    }

    /// Envoie la liste, attend la carte, et rouvre la liste.
    fn envoyer(&mut self) {
        self.envois += 1;
        // SAFETY: la carte a fini avant que la mémoire de la liste soit reprise.
        unsafe {
            self.liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(self.liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois).unwrap();
            self.fini.SetEventOnCompletion(self.envois, Default::default()).unwrap();
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    fn monter(&mut self, nombres: &[f32]) {
        let envoi = tampon(&self.device, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_FLAG_NONE);
        assert!(nombres.len() * 4 <= OCTETS as usize);
        let mut m = std::ptr::null_mut();
        // SAFETY: notre tampon, assez grand ; il vit jusqu'à la fin de l'envoi, attendu.
        unsafe {
            envoi.Map(0, None, Some(&mut m)).unwrap();
            std::ptr::copy_nonoverlapping(nombres.as_ptr(), m.cast(), nombres.len());
            self.liste.CopyBufferRegion(&self.lus, 0, &envoi, 0, OCTETS);
        }
        self.envoyer();
    }

    fn relire<T: Copy>(&self, combien: usize) -> Vec<T> {
        assert!(combien * size_of::<T>() <= OCTETS as usize);
        let mut m = std::ptr::null_mut();
        // SAFETY: la carte a fini d'écrire notre tampon, assez grand.
        unsafe {
            self.retour.Map(0, None, Some(&mut m)).unwrap();
            let lu = std::slice::from_raw_parts(m.cast::<T>(), combien).to_vec();
            self.retour.Unmap(0, None);
            lu
        }
    }

    fn programme(&self, code: &[u8]) -> (ID3D12RootSignature, ID3D12PipelineState) {
        // SAFETY: le programme porte sa signature ; tout vit pendant les appels.
        unsafe {
            let racine: ID3D12RootSignature = self.device.CreateRootSignature(0, code).unwrap();
            let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: ManuallyDrop::new(Some(racine.clone())),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            };
            let programme = self.device.CreateComputePipelineState(&desc).unwrap();
            ManuallyDrop::drop(&mut desc.pRootSignature);
            (racine, programme)
        }
    }

    fn poser(&self, (racine, programme): &(ID3D12RootSignature, ID3D12PipelineState), combien: u32) {
        // SAFETY: une liste ouverte, des objets vivants jusqu'à la fin de l'envoi.
        unsafe {
            self.liste.SetComputeRootSignature(racine);
            self.liste.SetPipelineState(programme);
            self.liste.SetComputeRootUnorderedAccessView(0, self.lus.GetGPUVirtualAddress());
            self.liste.SetComputeRootUnorderedAccessView(1, self.ecrits.GetGPUVirtualAddress());
            self.liste.SetComputeRoot32BitConstant(2, combien, 0);
        }
    }
}

fn tampon(device: &ID3D12Device, tas: D3D12_HEAP_TYPE, drapeaux: D3D12_RESOURCE_FLAGS) -> ID3D12Resource {
    let etat = match tas {
        D3D12_HEAP_TYPE_UPLOAD => D3D12_RESOURCE_STATE_GENERIC_READ,
        D3D12_HEAP_TYPE_READBACK => D3D12_RESOURCE_STATE_COPY_DEST,
        _ => D3D12_RESOURCE_STATE_COMMON,
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: OCTETS,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: drapeaux,
        ..Default::default()
    };
    let tas = D3D12_HEAP_PROPERTIES { Type: tas, ..Default::default() };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

/// Un tampon relu par la carte après ses écritures, dans la même liste.
fn vers_la_copie(tampon: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    crate::host::transition(tampon, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc_de_zero_fois_l_infini() {
    let mut banc = Banc::neuf();

    // 1. Ce que la carte rend.
    let nombres: Vec<f32> = COUPLES.iter().flat_map(|&[a, b, c]| [a, b, c, 0.0]).collect();
    banc.monter(&nombres);
    let mut fautes = Vec::new();
    for (forme, nom) in FORMES.iter().enumerate() {
        let programme = banc.programme(&fabriquer(forme, true));
        banc.poser(&programme, 0);
        // SAFETY: une liste ouverte, des tampons à nous.
        unsafe {
            banc.liste.Dispatch(COUPLES.len() as u32, 1, 1);
            banc.liste.ResourceBarrier(&[vers_la_copie(&banc.ecrits)]);
            banc.liste.CopyBufferRegion(&banc.retour, 0, &banc.ecrits, 0, OCTETS);
        }
        banc.envoyer();
        let rendus = banc.relire::<[f32; 4]>(COUPLES.len());
        let mut perdus = Vec::new();
        // Un seul test ne garde que son facteur.
        let garde_b = !matches!(forme, 4 | 6);
        for (&[a, b, c], r) in COUPLES.iter().zip(&rendus).filter(|([a, ..], _)| garde_b || *a == 0.0) {
            let voulus = [console(a, b), console(a, 1.0 / c), console(a.clamp(0.0, 1.0).max(0.0), 1.0 / c.sqrt())];
            for (k, (voulu, rendu)) in voulus.into_iter().zip(r).enumerate() {
                let pareil = voulu.is_nan() == rendu.is_nan()
                    && (voulu.is_nan() || voulu == *rendu || (voulu - rendu).abs() <= voulu.abs() * 1e-3);
                if !pareil {
                    perdus.push(format!("({a}, {b}, {c}) produit {k} : {rendu} au lieu de {voulu}"));
                }
            }
        }
        println!("forme {forme}, {nom} : {}", if perdus.is_empty() { "comme la console".into() } else { perdus.join(" ; ") });
        // Gardée et sans « fast » : la carte doit faire comme la console. (La forme 3 dit ce que le pilote fait du drapeau.)
        if matches!(forme, 2 | 4..=6) {
            fautes.append(&mut perdus);
        }
    }

    // 2. Ce que chaque forme coûte. Des facteurs tout près de 1 : rien ne grandit, rien ne s'annule.
    let nombres: Vec<f32> = (0..OCTETS / 4).map(|n| 1.0 + ((n * 37 % 101) as f32 - 50.0) * 1e-6).collect();
    banc.monter(&nombres);
    const GROUPES: u32 = 16 * 1024;
    const TOURS: u32 = 1024;
    let programmes: Vec<_> = (0..FORMES.len()).map(|forme| banc.programme(&fabriquer(forme, false))).collect();
    let mut durees = vec![Vec::new(); FORMES.len()];
    for tour in 0..6 {
        for (programme, durees) in programmes.iter().zip(&mut durees) {
            const PASSAGES: u32 = 6;
            banc.poser(programme, TOURS);
            // SAFETY: une liste ouverte, des tampons et des dates à nous.
            unsafe {
                for n in 0..PASSAGES {
                    banc.liste.EndQuery(&banc.dates, D3D12_QUERY_TYPE_TIMESTAMP, 2 * n);
                    banc.liste.Dispatch(GROUPES, 1, 1);
                    banc.liste.ResourceBarrier(&[crate::host::uav_barrier_for(&banc.ecrits)]);
                    banc.liste.EndQuery(&banc.dates, D3D12_QUERY_TYPE_TIMESTAMP, 2 * n + 1);
                }
                banc.liste.ResolveQueryData(&banc.dates, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2 * PASSAGES, &banc.retour, 0);
            }
            banc.envoyer();
            // Le premier tour réveille la carte.
            if tour > 0 {
                let dates = banc.relire::<u64>(2 * PASSAGES as usize);
                durees.extend(dates.chunks(2).map(|d| d[1].saturating_sub(d[0]) as f64 * 1e3 / banc.hz));
            }
        }
    }
    let produits = f64::from(GROUPES) * 64.0 * f64::from(TOURS) * 8.0;
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let ms: Vec<f64> = durees.iter_mut().map(milieu).collect();
    for (forme, (nom, prix)) in FORMES.iter().zip(&ms).enumerate() {
        println!(
            "forme {forme}, {nom} : {prix:.3} ms pour {:.1} milliards de multiplications, {:+.3} ms ({:+.0} %) contre la forme 0",
            produits / 1e9,
            prix - ms[0],
            (prix / ms[0] - 1.0) * 100.0,
        );
    }
    assert!(fautes.is_empty(), "{}", fautes.join("\n"));
}
