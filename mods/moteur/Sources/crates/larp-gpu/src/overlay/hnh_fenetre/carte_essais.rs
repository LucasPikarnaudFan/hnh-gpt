//! L'image de la fenêtre, posée par la carte logicielle de Windows (ni la vraie carte, ni son pilote), puis comparée pixel par
//! pixel au même mélange fait ici.

use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIFactory4};
use windows::core::Interface;

use super::carte::{Params, Passe};

const ECRAN: [u32; 2] = [320, 200];
const FENETRE: [u32; 2] = [170, 90];
/// L'image du jeu, derrière : une seule couleur, exacte dans les deux formes.
const JEU: [f32; 4] = [0.2, 0.4, 0.8, 1.0];

fn tas(sorte: D3D12_HEAP_TYPE) -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() }
}

fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64) -> ID3D12Resource {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: octets,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let etat = if sorte == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas(sorte), D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

/// Des pixels de toutes sortes : transparents, à moitié, pleins ; les couleurs déjà multipliées par la transparence.
fn pixels() -> Vec<[u8; 4]> {
    let mut n = 0x2545_f491_4f6c_dd1du64;
    let mut tirer = || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        n
    };
    (0..FENETRE[0] * FENETRE[1])
        .map(|k| {
            let v = tirer().to_le_bytes();
            let a = match k % 4 {
                0 => 0,
                1 => 255,
                _ => v[3],
            };
            [0, 1, 2].map(|c| (u32::from(v[c]) * u32::from(a) / 255) as u8).into_iter().chain([a]).collect::<Vec<_>>().try_into().unwrap()
        })
        .collect()
}

fn vers_pq(nits: f64) -> f64 {
    let p = (nits / 10000.0).clamp(0.0, 1.0).powf(0.1593017578125);
    ((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p)).powf(78.84375)
}

/// Le même mélange, fait ici.
fn attendu(source: [u8; 4], papier: f32, opacite: f32) -> [f64; 3] {
    let [r, v, b, a] = source.map(|c| f64::from(c) / 255.0);
    let mut c = [r, v, b];
    if papier > 0.0 {
        let nue = c.map(|x| (x / a.max(1e-4)).clamp(0.0, 1.0).powf(2.2));
        const LARGE: [[f64; 3]; 3] = [[0.6274039, 0.3292830, 0.0433131], [0.0690973, 0.9195404, 0.0113623], [0.0163914, 0.0880133, 0.8955953]];
        c = LARGE.map(|l| vers_pq((l[0] * nue[0] + l[1] * nue[1] + l[2] * nue[2]) * f64::from(papier)) * a);
    }
    let o = f64::from(opacite);
    [0, 1, 2].map(|k| c[k] * o + f64::from(JEU[k]) * (1.0 - a * o))
}

#[test]
fn la_carte_pose_la_meme_image() {
    let source = pixels();
    // SAFETY: tout ce qui est créé vit jusqu'à la fin de l'essai ; la carte a fini avant que ses mémoires soient lues ou rendues.
    unsafe {
        let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let logicielle: windows::Win32::Graphics::Dxgi::IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&logicielle, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let file: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).unwrap();
        let fini: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let passe = Passe::new(&device).unwrap();
        let montee = tampon(&device, D3D12_HEAP_TYPE_UPLOAD, source.len() as u64 * 4);
        let mut ou = std::ptr::null_mut();
        montee.Map(0, None, Some(&mut ou)).unwrap();
        std::ptr::copy_nonoverlapping(source.as_ptr().cast::<u8>(), ou.cast(), source.len() * 4);

        let mut envois = 0;
        for (format, papier) in [(DXGI_FORMAT_R8G8B8A8_UNORM, 0.0), (DXGI_FORMAT_R10G10B10A2_UNORM, 0.0), (DXGI_FORMAT_R10G10B10A2_UNORM, 203.0)] {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(ECRAN[0]),
                Height: ECRAN[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                ..Default::default()
            };
            let mut image: Option<ID3D12Resource> = None;
            device.CreateCommittedResource(&tas(D3D12_HEAP_TYPE_DEFAULT), D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut image).unwrap();
            let image = image.unwrap();
            // Le programme se fait une fois par forme ; tant qu'il manque, la présentation n'attend pas après lui.
            assert_eq!(passe.pret(format), papier > 0.0);
            let vues: ID3D12DescriptorHeap =
                device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() }).unwrap();
            let cible = vues.GetCPUDescriptorHandleForHeapStart();
            device.CreateRenderTargetView(&image, None, cible);
            let mut plan = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            let mut octets = 0;
            device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
            let relue = tampon(&device, D3D12_HEAP_TYPE_READBACK, octets);

            // Au milieu ; coupée par chaque bord ; en train d'apparaître ; hors de l'écran.
            for (coin, opacite, visible) in [([60, 40], 1.0f32, true), ([-25, -13], 1.0, true), ([240, 150], 0.5, true), ([400, 20], 1.0, false)] {
                let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
                let liste: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &memoire, None).unwrap();
                liste.ResourceBarrier(&[super::carte::passer(&image, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
                liste.ClearRenderTargetView(cible, &JEU, None);
                let params = Params { coin, taille: FENETRE, papier, hdr: (papier > 0.0).into(), opacite, vide: 0 };
                assert_eq!(passe.dessiner(&device, &liste, cible, format, ECRAN, montee.GetGPUVirtualAddress(), params), visible);
                liste.ResourceBarrier(&[super::carte::passer(&image, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                let vers = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: ManuallyDrop::new(Some(relue.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: plan },
                };
                let de = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: ManuallyDrop::new(Some(image.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                };
                liste.CopyTextureRegion(&vers, 0, 0, 0, &de, None);
                drop((ManuallyDrop::into_inner(vers.pResource), ManuallyDrop::into_inner(de.pResource)));
                liste.ResourceBarrier(&[super::carte::passer(&image, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
                liste.Close().unwrap();
                file.ExecuteCommandLists(&[Some(liste.cast().unwrap())]);
                envois += 1;
                file.Signal(&fini, envois).unwrap();
                fini.SetEventOnCompletion(envois, windows::Win32::Foundation::HANDLE::default()).unwrap();
                device.GetDeviceRemovedReason().unwrap();

                let mut lue = std::ptr::null_mut();
                relue.Map(0, None, Some(&mut lue)).unwrap();
                let lue: &[u8] = std::slice::from_raw_parts(lue.cast(), octets as usize);
                let (mut pire, mut differents) = (0.0f64, 0);
                for y in 0..ECRAN[1] as i32 {
                    for x in 0..ECRAN[0] as i32 {
                        let p = y as usize * plan.Footprint.RowPitch as usize + x as usize * 4;
                        let mot = u32::from_le_bytes(lue[p..p + 4].try_into().unwrap());
                        let vu = if format == DXGI_FORMAT_R8G8B8A8_UNORM {
                            [0, 8, 16].map(|d| f64::from(mot >> d & 0xff) / 255.0)
                        } else {
                            [0, 10, 20].map(|d| f64::from(mot >> d & 0x3ff) / 1023.0)
                        };
                        let (dx, dy) = (x - coin[0], y - coin[1]);
                        let dedans = dx >= 0 && dy >= 0 && dx < FENETRE[0] as i32 && dy < FENETRE[1] as i32;
                        let doit = if dedans { attendu(source[(dy * FENETRE[0] as i32 + dx) as usize], papier, opacite) } else { [0, 1, 2].map(|k| f64::from(JEU[k])) };
                        for k in 0..3 {
                            pire = pire.max((vu[k] - doit[k].clamp(0.0, 1.0)).abs());
                        }
                        differents += u32::from((0..3).any(|k| (vu[k] - f64::from(JEU[k])).abs() > 0.01));
                    }
                }
                relue.Unmap(0, None);
                println!("forme {}, papier {papier}, coin {coin:?} : écart au pire {pire:.5}, {differents} pixels changés", format.0);
                // Un pas et demi de 8 bits au plus : la carte logicielle arrondit aussi la transparence avant de mélanger. En
                // HDR10, la courbe est calculée en 32 bits par la carte, en 64 ici.
                assert!(pire <= 1.5 / 255.0, "écart {pire}");
                assert_eq!(differents > 0, visible);
            }
        }
        montee.Unmap(0, None);
    }
}
