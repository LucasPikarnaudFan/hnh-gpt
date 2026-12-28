//! HNH : le temps de la carte par étape, du jeu qui écrit une liste jusqu'à la somme, sur la vraie
//! carte (`tests-carte.py` pose `LARP_CARD_TIMES=1` et `LARP_DEFER_LISTS=1`).

use std::mem::transmute;
use std::ptr::null;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT,
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_STATE_COMMON, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::{ALLOCATOR_IIDS, LIST_IIDS, PAGEABLE_IIDS, S_OK, This, create_allocator, host_list, new_list};
use crate::cardzones::{self, hnh_etapes};
use crate::queue::{QUEUE_TEST, Releaser, release_held};
use crate::queues::GRAPHICS;

/// L'entrée `n` de la table d'un objet donné au jeu.
pub(super) fn entree(objet: This, n: usize) -> *const () {
    // SAFETY: l'objet vit, et l'essai nomme des entrées de sa table.
    unsafe { *(*objet).table().add(n) }
}

/// Une place de `OCTETS` dans la mémoire de la carte.
pub(super) fn place(host: &crate::host::Host) -> ID3D12Resource {
    let description = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: OCTETS,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut r = None;
    // SAFETY: une création simple.
    unsafe {
        host.device
            .CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                D3D12_HEAP_FLAG_NONE,
                &description,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut r,
            )
            .unwrap();
    }
    r.unwrap()
}

pub(super) const OCTETS: u64 = 16 << 20;

#[test]
#[ignore = "une vraie carte, avec LARP_CARD_TIMES=1 et LARP_DEFER_LISTS=1"]
fn le_temps_de_la_carte_va_a_l_etape_qui_a_ecrit_la_liste() {
    static VALEURS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("une carte Direct3D 12");
    assert!(super::thin::on() && hnh_etapes::demandees(), "LARP_DEFER_LISTS=1 et LARP_CARD_TIMES=1");
    let genre = D3D12_COMMAND_LIST_TYPE_DIRECT;
    let description = D3D12_COMMAND_QUEUE_DESC { Type: genre, ..Default::default() };
    let (mut file, mut allocateur) = (null(), null());
    assert_eq!(crate::queue::create(null(), (&raw const description).cast(), &PAGEABLE_IIDS[0], &mut file), S_OK);
    assert_eq!(create_allocator(null(), genre.0 as u32, &ALLOCATOR_IIDS[0], &mut allocateur), S_OK);
    let (de, vers) = (place(host), place(host));
    let liste = |k: usize, etape: Option<u32>| {
        let mut l = null();
        assert_eq!(new_list(genre.0 as u32, allocateur, null(), &LIST_IIDS[0], &mut l), S_OK);
        // SAFETY: les entrées 69 (une valeur écrite en mémoire) et 9 (fermer) des listes du jeu.
        let (ecrire, fermer) = unsafe {
            (
                transmute::<*const (), extern "system" fn(This, u64, u32, u32, u32)>(entree(l, 69)),
                transmute::<*const (), extern "system" fn(This) -> crate::object::HRESULT>(entree(l, 9)),
            )
        };
        // Une liste sans travail pour la carte ne lui est pas envoyée : une copie, écrite par la couche
        // au milieu de la liste du jeu, comme les structures du lancer de rayons.
        let faire = || {
            ecrire(l, VALEURS[k].as_ptr() as u64, k as u32 + 1, 0, 0);
            let h = host_list(l).expect("la liste de la couche");
            cardzones::own(h, "essai");
            h.note_gpu_work();
            // SAFETY: une liste ouverte et deux places qui vivent jusqu'à la fin de l'essai.
            unsafe { h.list.CopyBufferRegion(&vers, 0, &de, 0, OCTETS) };
        };
        match etape {
            Some(n) => hnh_etapes::etape(|| n, faire),
            None => faire(),
        }
        // Le jeu ferme la liste une fois l'étape finie.
        assert_eq!(fermer(l), S_OK);
        l
    };
    let listes = [liste(0, Some(78)), liste(1, None), liste(2, Some(9))];
    // SAFETY: l'entrée 10 des files du jeu : envoyer des listes.
    let envoyer: extern "system" fn(This, u32, *const This) = unsafe { transmute(entree(file, 10)) };
    envoyer(file, listes.len() as u32, listes.as_ptr());
    let fin = Instant::now() + Duration::from_secs(5);
    let mut vus = std::collections::BTreeMap::new();
    while !(vus.contains_key(&78) && vus.contains_key(&9) && vus.contains_key(&256)) && Instant::now() < fin {
        release_held(false, Releaser::Queue);
        std::thread::sleep(Duration::from_millis(1));
        for (etape, combien, duree) in hnh_etapes::prendre(GRAPHICS) {
            let v: &mut (u64, u64) = vus.entry(etape).or_default();
            *v = (v.0 + combien, v.1 + duree);
        }
    }
    println!("par étape, horodatages et durée : {vus:?} ; horloge {:?}", host.queue_clock(GRAPHICS).map(|c| c.1));
    // Deux chacune : le début de la liste, traduit par un fil à nous, puis la copie.
    assert_eq!((vus.get(&78).map(|v| v.0), vus.get(&9).map(|v| v.0)), (Some(2), Some(2)));
    assert!(vus.get(&256).is_some_and(|v| v.0 >= 2), "la liste écrite hors d'une étape");
    assert_eq!(vus.len(), 3);
    assert!(vus.values().all(|v| v.1 > 0), "chaque copie prend du temps à la carte");
    assert_eq!(VALEURS.each_ref().map(|v| v.load(Ordering::Acquire)), [1, 2, 3], "les listes ont tourné");
    for objet in listes.into_iter().chain([allocateur, file]) {
        // SAFETY: l'entrée 2 de tout objet : le rendre.
        let rendre: extern "system" fn(This) -> u32 = unsafe { transmute(entree(objet, 2)) };
        rendre(objet);
    }
}
