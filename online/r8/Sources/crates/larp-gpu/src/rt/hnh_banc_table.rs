//! Banc HNH (essais seulement, processeur seul) : ce que coûte la table des structures de
//! lancer de rayons que [`live`] refait en entier après chaque changement d'une structure du
//! bas. Ce n'est PAS un gain en jeu : le nombre de structures et de tables refaites par image
//! se lit dans une partie (`LARP_HNH_CHEMIN`, `Appel::Table`).
//!
//! Seul, sur un PC au repos :
//! `larp_gpu-xxxx.exe rt::hnh_banc_table::banc --exact --ignored --nocapture`
//!
//! Comme en jeu : des noms triés, des structures nées dans le désordre, rangées à plusieurs
//! dans un tampon, chacune avec sa plage de positions et son bail ; la table d'avant est
//! rendue dans l'appel. La copie vers la mémoire de la carte (20 octets par structure) est
//! comptée si le PC a une carte. En moins : les autres fils qui touchent les mêmes compteurs.
//! Les morceaux d'un tampon réservé ([`Span`]) sont remplacés par des baux : même travail, un
//! compteur de plus chacun.

use std::time::Instant;

use super::*;

const TAMPONS: usize = 40;
const TOURS: usize = 60;
/// Plus grand que tout le cache du processeur (36 Mio) : le relire en chasse les structures.
const FROID: usize = 96 << 20;
/// Les noms du banc, loin de ceux des autres essais (la carte des structures est commune).
const BASE: u64 = 0x7C00_0000_0000;
const LISTE: u64 = 0x7C00_0001;

/// Un seul cœur rapide, toujours le même.
fn lier() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    // SAFETY: notre propre fil.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << 4) };
}

pub(super) fn appareil() -> ID3D12Device {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4,
    };
    // SAFETY: un appareil logiciel à part, sans la carte ni son pilote.
    unsafe {
        let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let logiciel: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
        let mut appareil: Option<ID3D12Device> = None;
        D3D12CreateDevice(&logiciel, D3D_FEATURE_LEVEL_11_0, &mut appareil).unwrap();
        appareil.unwrap()
    }
}

pub(super) fn tampon(appareil: &ID3D12Device) -> ID3D12Resource {
    let mut r: Option<ID3D12Resource> = None;
    // SAFETY: un petit tampon sur un appareil vivant.
    unsafe {
        appareil
            .CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                D3D12_HEAP_FLAG_NONE,
                &D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: 256,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: DXGI_FORMAT_UNKNOWN,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                },
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut r,
            )
            .unwrap();
    }
    r.unwrap()
}

/// La structure `i` : sa plage et son bail à elle, un tampon partagé.
fn structure(i: usize, tampons: &[ID3D12Resource]) -> Structure {
    let resource = tampons[i % tampons.len()].clone();
    let gpu = BASE + 0x100_0000_0000 + i as u64 * 256;
    {
        // Le bail rendu à la fin les reprend.
        let mut s = slabs();
        s.leases += 1;
        s.leased += 256;
    }
    let lease = Lease { slab: u64::MAX, at: i as u64 * 256, len: 256, resource: resource.clone(), gpu };
    let range = Range { at: i as u64 * 4096, len: 4096, triangles: 100, array: false, span: None };
    Structure {
        resource,
        gpu,
        size: 256,
        lease: Some(Arc::new(lease)),
        span: None,
        top: false,
        updatable: false,
        build_flags: 0,
        geom_sig: 0,
        holds: None,
        range: Some(Arc::new(range)),
        ranges: None,
        compactable: false,
        compacted: None,
        refitted: false,
        serree: false,
        updated: None,
    }
}

/// Les nombres de 0 à `n`, mêlés, toujours de la même façon.
fn meles(n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for i in (1..n).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
    v
}

fn poser(n: usize, tampons: &[ID3D12Resource]) {
    let mut garde = map();
    let m = garde.get_or_insert_with(BTreeMap::new);
    for i in meles(n) {
        let v = m.entry(BASE + i as u64 * 0x1_0000).or_insert_with(Versions::new);
        let g = v.record_on(structure(i, tampons), false, 1);
        v.submit(&g, false).unwrap();
    }
}

fn enlever() {
    let partis = {
        let mut garde = map();
        let m = garde.as_mut().unwrap();
        let reste = m.split_off(&(BASE + 0x100_0000_0000));
        let a_nous = m.split_off(&BASE);
        m.extend(reste);
        a_nous
    };
    BOTTOMS.fetch_add(1, Ordering::Release);
    drop(partis);
}

/// La table est juste : un nom, une adresse et une plage par structure, dans l'ordre.
fn verifier(l: &Live, n: usize) {
    assert_eq!(l.entries as usize, n);
    assert_eq!(l.list, None, "aucune construction en attente : la table sert à toutes les listes");
    assert_eq!((l.ranges.len(), l.holds.leases.len()), (n, n));
    assert_eq!(l.holds.buffers.len(), TAMPONS.min(n));
    // Là où la passe des instances les lira : dans la mémoire de la carte, sinon ici.
    let (table, offsets) = match &l.gpu {
        // SAFETY: la part de cette table dans un tampon que le processeur voit, gardé par `l`.
        Some(g) => unsafe {
            (g.slab.data.add((g.table_gpu - g.slab.gpu) as usize).cast::<u64>().cast_const(),
             g.slab.data.add((g.offsets_gpu - g.slab.gpu) as usize).cast::<u32>().cast_const())
        },
        None => (l.table.as_ptr(), l.offsets.as_ptr()),
    };
    for i in [0, n / 2, n - 1] {
        // SAFETY: `n` entrées, vérifié au-dessus.
        let (nom, adresse, place) = unsafe { (*table.add(2 * i), *table.add(2 * i + 1), *offsets.add(i)) };
        assert_eq!((nom, adresse), (BASE + i as u64 * 0x1_0000, BASE + 0x100_0000_0000 + i as u64 * 256));
        assert_eq!(place, i as u32 * 4096);
    }
}

#[test]
#[ignore = "banc : seul, sur un PC au repos"]
fn banc() {
    lier();
    let appareil = appareil();
    let tampons: Vec<_> = (0..TAMPONS).map(|_| tampon(&appareil)).collect();
    let mut chasse = vec![1u64; FROID / 8];
    println!("RESUME;structures;cache;p50_us;p90_us;max_us;ns_par_structure");
    println!("copie vers la carte comptée : {}", live(LISTE).gpu.is_some());
    for n in [500, 2_000, 5_000, 10_000, 30_000] {
        poser(n, &tampons);
        BOTTOMS.fetch_add(1, Ordering::Release);
        verifier(&live(LISTE), n);
        for froid in [false, true] {
            let mut us: Vec<f64> = (0..TOURS)
                .map(|k| {
                    if froid {
                        // Une écriture par ligne de cache.
                        chasse.iter_mut().step_by(8).for_each(|x| *x = x.wrapping_add(k as u64));
                    }
                    BOTTOMS.fetch_add(1, Ordering::Release);
                    let t = Instant::now();
                    let l = live(LISTE);
                    let us = t.elapsed().as_secs_f64() * 1e6;
                    assert_eq!(l.entries as usize, n);
                    us
                })
                .collect();
            us.sort_by(f64::total_cmp);
            let q = |p: f64| us[((us.len() - 1) as f64 * p).round() as usize];
            println!(
                "RESUME;{n};{};{:.1};{:.1};{:.1};{:.1}",
                if froid { "froid" } else { "chaud" },
                q(0.5),
                q(0.9),
                q(1.0),
                q(0.5) * 1e3 / n as f64
            );
        }
        enlever();
        // Rend la dernière table du banc.
        assert_eq!(live(LISTE).entries, 0);
    }
    std::hint::black_box(&chasse);
}
