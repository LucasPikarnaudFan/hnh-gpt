//! Le jeu rend une image pendant que notre liste la lit. Carte logicielle de Windows : ni la vraie carte, ni son pilote.

use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

use crate::resource::HostTexture;

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

fn image(device: &ID3D12Device) -> ID3D12Resource {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: 64,
        Height: 64,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut faite: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut faite).unwrap() };
    faite.unwrap()
}

/// Combien la tiennent en vie, celle qui compte comprise.
fn tenue_par(image: &ID3D12Resource) -> u32 {
    // SAFETY: une référence prise puis rendue ; le compte rendu ne sert qu'à l'essai.
    unsafe {
        let brut = image.as_raw();
        let table = &**(brut as *const *const windows::core::IUnknown_Vtbl);
        (table.AddRef)(brut);
        (table.Release)(brut)
    }
}

/// Avec l'ancienne règle (`shown.rest().is_some()`), rien ne tenait une image du jeu, ni ses plans.
#[test]
fn l_image_du_jeu_vit_jusqu_a_la_fin_de_notre_liste() {
    // SAFETY: des créations simples, sur la carte logicielle.
    let device = unsafe {
        let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let logicielle: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&logicielle, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        device.unwrap()
    };
    let (scene, plan) = (image(&device), image(&device));
    let du_jeu = |image: &ID3D12Resource| HostTexture::new(image.clone(), crate::barriers::LAYOUT_COMMON);
    let (jeu, dessus) = (du_jeu(&scene), du_jeu(&plan));
    assert!(jeu.rest().is_none() && dessus.rest().is_none(), "une image du jeu, pas une à nous");

    let gardees = super::tenues(&jeu, &[(&dessus, FORMAT)]);
    // Le jeu les rend, notre liste tourne encore.
    drop((jeu, dessus));
    assert_eq!([tenue_par(&scene), tenue_par(&plan)], [2, 2], "notre liste doit les tenir");

    // Elle a fini : plus personne ne les tient, une fois passé le fil qui libère.
    drop(gardees);
    let fin = Instant::now() + Duration::from_secs(10);
    while [tenue_par(&scene), tenue_par(&plan)] != [1, 1] && Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!([tenue_par(&scene), tenue_par(&plan)], [1, 1], "rien ne doit rester tenu après");
}
