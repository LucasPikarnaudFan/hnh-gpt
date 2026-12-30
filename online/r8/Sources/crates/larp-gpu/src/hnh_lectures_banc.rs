//! Banc des lectures du traducteur : ce que coûte chaque façon de lire la même donnée (`LARP_HNH_LECTURES_JOINTES`, dans
//! `larp-shader`), et ce qu'elle rend.
//!
//! Deux essais, faits à la main. `memes_mots` compare les façons mot par mot, adresses extrêmes comprises : sur la carte
//! logicielle de Windows avec `LARP_WARP=1`, sinon sur la vraie. `banc_des_lectures` donne le prix de chacune sur la
//! vraie carte : seul, PC au repos, moins de 30 secondes.
//!
//! Les programmes (`lire.hlsl`) sont faits au moment de l'essai par `dxc.exe`, la trousse de Windows : comme ceux du jeu,
//! ils arrivent au pilote au format DXIL.

use std::mem::ManuallyDrop;
use std::process::Command;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

const DXC: &str = r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe";

/// (la façon, sa famille : on ne compare que dans une famille, à sa première).
const FORMES: [(&str, u32); 7] = [
    ("élément de 12 octets, un mot à la fois, trois bornes (aujourd'hui)", 0),
    ("élément de 12 octets, une seule lecture (LARP_HNH_LECTURES_JOINTES)", 0),
    ("élément de 12 octets, un mot à la fois, sans borne", 0),
    ("huit rangées de constantes lues en brut (aujourd'hui)", 1),
    ("huit rangées de constantes dans un tampon de constantes", 1),
    ("quatre tampons par la table t252 et le tas (aujourd'hui)", 2),
    ("quatre tampons posés directement", 2),
];

const DONNEES: u64 = 16 << 20;
const PETIT: u64 = 64 << 10;
const DATES: u32 = 64;
/// La borne des lectures du traducteur.
const BORNE: u32 = 0x7fff_ffc0;

fn fabriquer(forme: usize, verifier: bool) -> Vec<u8> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/src/hnh_lectures_banc/lire.hlsl");
    let sortie = std::env::temp_dir().join(format!("hnh-lectures-{}-{forme}-{verifier}.dxil", std::process::id()));
    let mut ordre = Command::new(DXC);
    ordre.args(["-nologo", "-T", "cs_6_6", "-E", "main", "-HV", "2018", "-D", &format!("FORME={forme}")]);
    if verifier {
        ordre.args(["-D", "VERIFIER=1"]);
    }
    let fait = ordre.arg("-Fo").arg(&sortie).arg(source).output().expect("dxc.exe, de la trousse de Windows");
    assert!(fait.status.success(), "{}", String::from_utf8_lossy(&fait.stderr));
    let code = std::fs::read(&sortie).unwrap();
    let _ = std::fs::remove_file(&sortie);
    code
}

type Programme = (ID3D12RootSignature, ID3D12PipelineState);

struct Banc {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    /// Lues par une vue bornée ; à la racine : constantes, index à vérifier ; la table.
    donnees: ID3D12Resource,
    brutes: ID3D12Resource,
    table: ID3D12Resource,
    ecrits: ID3D12Resource,
    retour: ID3D12Resource,
    tas: ID3D12DescriptorHeap,
    dates: ID3D12QueryHeap,
    hz: f64,
}

impl Banc {
    fn neuf() -> Banc {
        let logicielle = std::env::var("LARP_WARP").is_ok_and(|v| v == "1");
        assert!(
            logicielle || std::env::var_os("HNH_SANS_CARTE").is_none(),
            "HNH_SANS_CARTE : pas de vraie carte ici (LARP_WARP=1 pour la carte logicielle)"
        );
        // SAFETY: des créations simples.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter =
                if logicielle { usine.EnumWarpAdapter().unwrap() } else { usine.EnumAdapters(0).unwrap() };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let mut dates: Option<ID3D12QueryHeap> = None;
            let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: DATES, ..Default::default() };
            device.CreateQueryHeap(&desc, &mut dates).unwrap();
            let donnees = tampon(&device, D3D12_HEAP_TYPE_DEFAULT, DONNEES, D3D12_RESOURCE_FLAG_NONE);
            // Quatre vues brutes des mêmes données : posées par une table, et lues par leur place dans le tas.
            let tas: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 4,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .unwrap();
            let pas = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            for n in 0..4 {
                let vue = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_SRV {
                            FirstElement: 0,
                            NumElements: (DONNEES / 4) as u32,
                            StructureByteStride: 0,
                            Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                        },
                    },
                };
                let place = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: tas.GetCPUDescriptorHandleForHeapStart().ptr + n * pas };
                device.CreateShaderResourceView(&donnees, Some(&vue), place);
            }
            Banc {
                donnees,
                brutes: tampon(&device, D3D12_HEAP_TYPE_DEFAULT, PETIT, D3D12_RESOURCE_FLAG_NONE),
                table: tampon(&device, D3D12_HEAP_TYPE_DEFAULT, PETIT, D3D12_RESOURCE_FLAG_NONE),
                ecrits: tampon(&device, D3D12_HEAP_TYPE_DEFAULT, PETIT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS),
                retour: tampon(&device, D3D12_HEAP_TYPE_READBACK, PETIT, D3D12_RESOURCE_FLAG_NONE),
                tas,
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
            self.device.GetDeviceRemovedReason().unwrap();
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    fn monter(&mut self, vers: &ID3D12Resource, mots: &[u32]) {
        let octets = size_of_val(mots) as u64;
        let envoi = tampon(&self.device, D3D12_HEAP_TYPE_UPLOAD, octets, D3D12_RESOURCE_FLAG_NONE);
        let mut m = std::ptr::null_mut();
        // SAFETY: notre tampon, de cette taille ; il vit jusqu'à la fin de l'envoi, attendu. Un tampon du tas par
        // défaut redevient COMMON à la fin de chaque envoi : la copie, puis la lecture, le promeuvent seules.
        unsafe {
            envoi.Map(0, None, Some(&mut m)).unwrap();
            std::ptr::copy_nonoverlapping(mots.as_ptr(), m.cast(), mots.len());
            self.liste.CopyBufferRegion(vers, 0, &envoi, 0, octets);
        }
        self.envoyer();
    }

    fn relire<T: Copy>(&self, combien: usize) -> Vec<T> {
        assert!(combien * size_of::<T>() <= PETIT as usize);
        let mut m = std::ptr::null_mut();
        // SAFETY: la carte a fini d'écrire notre tampon, assez grand.
        unsafe {
            self.retour.Map(0, None, Some(&mut m)).unwrap();
            let lu = std::slice::from_raw_parts(m.cast::<T>(), combien).to_vec();
            self.retour.Unmap(0, None);
            lu
        }
    }

    fn programme(&self, code: &[u8]) -> Programme {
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

    /// `reglage` : tours, masque de l'index, décalages de vue, pas entre deux voies.
    fn poser(&self, (racine, programme): &Programme, reglage: [u32; 4]) {
        // SAFETY: une liste ouverte, des objets vivants jusqu'à la fin de l'envoi.
        unsafe {
            self.liste.SetDescriptorHeaps(&[Some(self.tas.clone())]);
            self.liste.SetComputeRootSignature(racine);
            self.liste.SetPipelineState(programme);
            self.liste.SetComputeRootConstantBufferView(0, self.brutes.GetGPUVirtualAddress());
            self.liste.SetComputeRootShaderResourceView(1, self.brutes.GetGPUVirtualAddress());
            self.liste.SetComputeRootShaderResourceView(2, self.table.GetGPUVirtualAddress());
            self.liste.SetComputeRootDescriptorTable(3, self.tas.GetGPUDescriptorHandleForHeapStart());
            self.liste.SetComputeRootUnorderedAccessView(4, self.ecrits.GetGPUVirtualAddress());
            self.liste.SetComputeRoot32BitConstants(5, 4, reglage.as_ptr().cast(), 0);
        }
    }
}

fn tampon(device: &ID3D12Device, tas: D3D12_HEAP_TYPE, octets: u64, drapeaux: D3D12_RESOURCE_FLAGS) -> ID3D12Resource {
    let etat = match tas {
        D3D12_HEAP_TYPE_UPLOAD => D3D12_RESOURCE_STATE_GENERIC_READ,
        D3D12_HEAP_TYPE_READBACK => D3D12_RESOURCE_STATE_COPY_DEST,
        _ => D3D12_RESOURCE_STATE_COMMON,
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: octets,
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

/// Les mots des données : des nombres ordinaires, tous différents d'un voisin à l'autre.
fn donnees() -> Vec<u32> {
    (0..DONNEES as u32 / 4).map(|n| (1.0 + (n.wrapping_mul(0x9e37_79b1) >> 12) as f32 * 1e-3).to_bits()).collect()
}

#[test]
#[ignore = "banc HNH : a la main, LARP_WARP=1 pour la carte logicielle"]
fn memes_mots() {
    let mut banc = Banc::neuf();
    let mots = donnees();
    let vers = banc.donnees.clone();
    banc.monter(&vers, &mots);
    // Des index ordinaires, les bords de la vue, de la borne et de 2^32, des débordements de 32 bits, du hasard.
    let mut index: Vec<u32> = (0..64).collect();
    for bord in [DONNEES as u32, BORNE, 1 << 31, u32::MAX] {
        index.extend((0..64).map(|k| (bord / 12).wrapping_sub(32).wrapping_add(k)));
    }
    // 12 i = 2^32 - 4 r, à un multiple de 2^32 près : l'élément est à cheval sur 2^32 pour r = 1 et 2.
    let a_cheval = |r: u32| (0u32.wrapping_sub(4 * r) >> 2).wrapping_mul(0xaaaa_aaab);
    index.extend((1..=6).map(a_cheval));
    let mut x = 0x2545_f491u32;
    while index.len() < 4096 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        index.push(if index.len() % 2 == 0 { x } else { x >> 12 });
    }
    let vers = banc.brutes.clone();
    banc.monter(&vers, &index);
    // Le décalage de vue du traducteur : deux bits en mots, dans le haut du mot.
    for decal in [0u32, 1 << 30, 2 << 30, 3 << 30] {
        let s = decal >> 28 & 12;
        let attendu = |a: u32| {
            let octet = a.min(BORNE - s) + s;
            mots.get(octet as usize / 4).copied().unwrap_or(0)
        };
        let rendus: Vec<Vec<[u32; 4]>> = (0..3)
            .map(|forme| {
                let programme = banc.programme(&fabriquer(forme, true));
                banc.poser(&programme, [0, 0, decal, 0]);
                // SAFETY: une liste ouverte, des tampons à nous.
                unsafe {
                    banc.liste.Dispatch(index.len() as u32, 1, 1);
                    let vers_la_copie = crate::host::transition(
                        &banc.ecrits,
                        D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                        D3D12_RESOURCE_STATE_COPY_SOURCE,
                    );
                    banc.liste.ResourceBarrier(&[vers_la_copie]);
                    banc.liste.CopyBufferRegion(&banc.retour, 0, &banc.ecrits, 0, PETIT);
                }
                banc.envoyer();
                banc.relire::<[u32; 4]>(index.len())
            })
            .collect();
        let mut a_cheval = 0;
        for (n, &i) in index.iter().enumerate() {
            let a = i.wrapping_mul(12);
            let mot_par_mot = [attendu(a), attendu(a.wrapping_add(4)), attendu(a.wrapping_add(8)), 1];
            assert_eq!(rendus[0][n], mot_par_mot, "aujourd'hui, index {i:#x}, décalage {s}");
            if a.checked_add(8).is_none() {
                a_cheval += 1;
                assert_eq!(rendus[1][n], [0, 0, 0, 1], "à cheval sur 2^32, index {i:#x}, décalage {s}");
            } else {
                assert_eq!(rendus[1][n], mot_par_mot, "une seule lecture, index {i:#x}, décalage {s}");
            }
        }
        assert!(a_cheval >= 2);
        println!("décalage {s} : {} éléments, les mêmes mots ; {a_cheval} à cheval sur 2^32 rendent 0", index.len() - a_cheval);
    }
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc_des_lectures() {
    let mut banc = Banc::neuf();
    let vers = banc.donnees.clone();
    banc.monter(&vers, &donnees());
    let vers = banc.brutes.clone();
    banc.monter(&vers, &donnees()[..PETIT as usize / 4]);
    // La table : quatre descripteurs hors du tas du jeu, aux places que lit le programme.
    let mut table = vec![0u32; PETIT as usize / 4];
    for (n, octet) in [20, 40, 64, 88].into_iter().enumerate() {
        table[octet / 4] = n as u32;
    }
    let vers = banc.table.clone();
    banc.monter(&vers, &table);

    // (la façon, ce qu'on lui demande, groupes, tours, index gardés, pas entre deux voies)
    let mut cas = Vec::new();
    for forme in 0..FORMES.len() {
        if forme < 3 {
            cas.push((forme, "voies voisines, 12 Kio", 8192, 256, 1023, 1));
            cas.push((forme, "voies voisines, 12 Mio", 8192, 256, (1 << 20) - 1, 1));
            cas.push((forme, "voies éparpillées, 12 Mio", 2048, 64, (1 << 20) - 1, 977));
        } else {
            cas.push((forme, "une fois par voie", 65535, 1, 255, 1));
        }
    }
    let programmes: Vec<_> = (0..FORMES.len()).map(|forme| banc.programme(&fabriquer(forme, false))).collect();
    let mut durees = vec![Vec::new(); cas.len()];
    const PASSAGES: u32 = 6;
    for tour in 0..7 {
        for (&(forme, _, groupes, tours, masque, pas), durees) in cas.iter().zip(&mut durees) {
            banc.poser(&programmes[forme], [tours, masque, 0, pas]);
            // SAFETY: une liste ouverte, des tampons et des dates à nous.
            unsafe {
                for n in 0..PASSAGES {
                    banc.liste.EndQuery(&banc.dates, D3D12_QUERY_TYPE_TIMESTAMP, 2 * n);
                    banc.liste.Dispatch(groupes, 1, 1);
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
    let quart = |v: &[f64], q: usize| v[v.len() * q / 4];
    for v in &mut durees {
        v.sort_by(f64::total_cmp);
    }
    for (n, &(forme, quoi, groupes, tours, ..)) in cas.iter().enumerate() {
        let (nom, famille) = FORMES[forme];
        let premiere = cas.iter().position(|c| FORMES[c.0].1 == famille && c.1 == quoi).unwrap();
        let (ms, reference) = (quart(&durees[n], 2), quart(&durees[premiere], 2));
        let fois = f64::from(groupes) * 64.0 * f64::from(tours);
        println!(
            "forme {forme}, {nom}, {quoi} : {ms:.3} ms (moitié du milieu {:.3} à {:.3}) pour {:.1} millions de fois, soit {:.4} ms par million ; {:+.0} % contre la forme {}",
            quart(&durees[n], 1),
            quart(&durees[n], 3),
            fois / 1e6,
            ms / (fois / 1e6),
            (ms / reference - 1.0) * 100.0,
            cas[premiere].0,
        );
    }
}
