//! Banc HNH (essais seulement) : ce que Windows fait des données d'un programme quand la carte déborde, et comment les ramener.
//!
//! **Pourquoi.** Parties des 28 et 29 déc. : après un dépassement du budget de la carte, 0,2 à 1,5 Gio de données du jeu restent
//! dans la mémoire du PC jusqu'à la fermeture, même avec 3,5 Gio libres sur la carte, et chaque image coûte au moins 5 à 7 ms de
//! plus (`super::hnh_refonte`). Avant d'écrire un remède dans le moteur, il faut savoir lequel marche. Ce banc refait le cas sans jeu :
//! 1. des tas de 128 Mio comme ceux de `crate::heaps`, jusqu'à `HNH_RETOUR_DE_TROP` Mio (3000) au-dessus du budget ;
//! 2. les derniers rendus, `HNH_RETOUR_RENDUS` Mio (4500) : la place est revenue ;
//! 3. chaque tas restant est lu par la carte, et chronométré par elle : lu trois fois plus lentement que les autres, il est
//!    resté dans la mémoire du PC ;
//! 4. les remèdes, dans l'ordre, tant qu'il en reste : attendre ; une plus haute priorité ; `Evict` et `MakeResident` aussitôt ; les
//!    mêmes, une demi-seconde entre les deux ; un tas neuf, la copie, et l'ancien rendu.
//! Les octets de chaque tas sont relus à la fin.
//!
//! Seul, PC au repos, 8 Go de mémoire libres, 1 minute :
//! `cargo test -p larp-gpu --lib -- --ignored --nocapture --exact cardmem::hnh_retour_banc::ce_que_windows_ramene`
//! `HNH_CARTE_LOGICIELLE=1` : la carte logicielle, petits tas (le banc lui-même s'essaie ainsi, il ne dit alors rien de la vraie).

use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter,
    IDXGIAdapter3, IDXGIFactory4,
};
use windows::core::Interface;

/// Ce qui distingue un tas des autres, au début et à la fin.
const MARQUE: u64 = 4096;

struct Banc {
    adaptateur: Option<IDXGIAdapter3>,
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    fini: ID3D12Fence,
    envois: u64,
    dates: ID3D12QueryHeap,
    hz: f64,
    /// Où chaque lecture écrit, sur la carte ; la plus haute priorité.
    puits: ID3D12Resource,
    montee: ID3D12Resource,
    retour: ID3D12Resource,
    tas: u64,
}

struct Tas {
    numero: u32,
    tas: ID3D12Heap,
    tampon: ID3D12Resource,
}

fn nombre(nom: &str, sinon: u64) -> u64 {
    std::env::var(nom).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(sinon)
}

fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64) -> ID3D12Resource {
    let etat = match sorte {
        D3D12_HEAP_TYPE_UPLOAD => D3D12_RESOURCE_STATE_GENERIC_READ,
        D3D12_HEAP_TYPE_READBACK => D3D12_RESOURCE_STATE_COPY_DEST,
        _ => D3D12_RESOURCE_STATE_COMMON,
    };
    let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
    let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait) }.unwrap();
    fait.unwrap()
}

fn objets<'a>(tas: impl Iterator<Item = &'a Tas>) -> Vec<Option<ID3D12Pageable>> {
    tas.map(|t| Some(t.tas.cast().unwrap())).collect()
}

impl Banc {
    fn neuf(logicielle: bool, tas: u64) -> Self {
        // SAFETY: des créations simples ; ouverts jusqu'à la fin de l'essai.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = if logicielle { usine.EnumWarpAdapter().unwrap() } else { usine.EnumAdapters(0).unwrap() };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let mut dates: Option<ID3D12QueryHeap> = None;
            let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, ..Default::default() };
            device.CreateQueryHeap(&desc, &mut dates).unwrap();
            let puits = tampon(&device, D3D12_HEAP_TYPE_DEFAULT, tas);
            if let Ok(device) = device.cast::<ID3D12Device1>() {
                let objet = [Some(puits.cast::<ID3D12Pageable>().unwrap())];
                device.SetResidencyPriority(1, objet.as_ptr(), [D3D12_RESIDENCY_PRIORITY_MAXIMUM].as_ptr()).unwrap();
            }
            Self {
                adaptateur: carte.cast().ok(),
                hz: file.GetTimestampFrequency().unwrap() as f64,
                fini: device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap(),
                envois: 0,
                dates: dates.unwrap(),
                puits,
                montee: tampon(&device, D3D12_HEAP_TYPE_UPLOAD, tas),
                retour: tampon(&device, D3D12_HEAP_TYPE_READBACK, 2 * MARQUE + 256),
                file,
                memoire,
                liste,
                device,
                tas,
            }
        }
    }

    /// Ce que Windows compte pour nous et notre budget, en Mio.
    fn prise(&self) -> [u64; 2] {
        let mut lu = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        if let Some(a) = &self.adaptateur {
            // SAFETY: une question simple.
            unsafe { a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut lu) }.unwrap();
        }
        [lu.CurrentUsage >> 20, lu.Budget >> 20]
    }

    fn envoyer(&mut self) {
        self.envois += 1;
        // SAFETY: la carte a fini avant que la mémoire de la liste soit reprise.
        unsafe {
            self.liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(self.liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois).unwrap();
            self.fini.SetEventOnCompletion(self.envois, HANDLE::default()).unwrap();
            assert_eq!(self.fini.GetCompletedValue(), self.envois, "la carte a décroché");
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    fn passer(&self, r: &ID3D12Resource, avant: D3D12_RESOURCE_STATES, apres: D3D12_RESOURCE_STATES) {
        let b = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: ManuallyDrop::new(Some(r.clone())),
                    Subresource: 0,
                    StateBefore: avant,
                    StateAfter: apres,
                }),
            },
            ..Default::default()
        };
        // SAFETY: une liste ouverte et une ressource vivante ; la référence prise est rendue après.
        unsafe {
            self.liste.ResourceBarrier(&[b.clone()]);
            let mut t = ManuallyDrop::into_inner(b.Anonymous.Transition);
            ManuallyDrop::drop(&mut t.pResource);
        }
    }

    /// La marque d'un tas : des mots qui disent son numéro et leur place.
    fn marque(numero: u32) -> Vec<u32> {
        (0..MARQUE as u32 / 4).map(|i| numero.wrapping_mul(0x9e37_79b9) ^ i).collect()
    }

    fn faire(&mut self, numero: u32) -> Option<Tas> {
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: self.tas,
            Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
        };
        let (mut tas, mut fait): (Option<ID3D12Heap>, Option<ID3D12Resource>) = (None, None);
        let forme = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(self.tas) };
        // SAFETY: des créations simples ; la montée a la taille d'un tas.
        unsafe {
            self.device.CreateHeap(&desc, &mut tas).ok()?;
            let tas = tas?;
            self.device.CreatePlacedResource(&tas, 0, &forme, D3D12_RESOURCE_STATE_COMMON, None, &mut fait).ok()?;
            let t = Tas { numero, tas, tampon: fait? };
            let mut m = std::ptr::null_mut();
            self.montee.Map(0, None, Some(&mut m)).unwrap();
            let marque = Self::marque(numero);
            for a in [0, self.tas - MARQUE] {
                std::ptr::copy_nonoverlapping(marque.as_ptr(), m.cast::<u8>().add(a as usize).cast(), marque.len());
            }
            self.montee.Unmap(0, None);
            self.liste.CopyBufferRegion(&t.tampon, 0, &self.montee, 0, self.tas);
            self.envoyer();
            Some(t)
        }
    }

    /// Le temps de la carte pour lire un tas en entier, en ms.
    fn lire(&mut self, t: &Tas) -> f64 {
        let (montre, commun, source) = (D3D12_QUERY_TYPE_TIMESTAMP, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_SOURCE);
        // SAFETY: des ressources vivantes jusqu'à la fin de l'envoi, attendue.
        unsafe {
            self.passer(&t.tampon, commun, source);
            self.liste.EndQuery(&self.dates, montre, 0);
            self.liste.CopyBufferRegion(&self.puits, 0, &t.tampon, 0, self.tas);
            self.passer(&t.tampon, source, commun);
            self.liste.EndQuery(&self.dates, montre, 1);
            self.liste.ResolveQueryData(&self.dates, montre, 0, 2, &self.retour, 2 * MARQUE);
            self.envoyer();
            let mut m = std::ptr::null_mut();
            self.retour.Map(0, None, Some(&mut m)).unwrap();
            let d = m.cast::<u8>().add(2 * MARQUE as usize).cast::<[u64; 2]>().read();
            self.retour.Unmap(0, None);
            d[1].saturating_sub(d[0]) as f64 * 1000.0 / self.hz
        }
    }

    fn juste(&mut self, t: &Tas) -> bool {
        // SAFETY: comme `lire`.
        unsafe {
            for (vers, de) in [(0, 0), (MARQUE, self.tas - MARQUE)] {
                self.liste.CopyBufferRegion(&self.retour, vers, &t.tampon, de, MARQUE);
            }
            self.envoyer();
            let mut m = std::ptr::null_mut();
            self.retour.Map(0, None, Some(&mut m)).unwrap();
            let lu = std::slice::from_raw_parts(m.cast::<u32>(), 2 * MARQUE as usize / 4).to_vec();
            self.retour.Unmap(0, None);
            lu.chunks(MARQUE as usize / 4).all(|c| c == Self::marque(t.numero))
        }
    }

    /// Lit tous les tas deux fois ; les rangs de ceux qui sont lus trois fois plus lentement que le plus rapide des dixièmes.
    fn lents(&mut self, quoi: &str, tas: &[Tas]) -> Vec<usize> {
        let mut temps = vec![f64::MAX; tas.len()];
        for _ in 0..2 {
            for (i, t) in tas.iter().enumerate() {
                temps[i] = temps[i].min(self.lire(t));
            }
        }
        let mut r = temps.clone();
        r.sort_by(f64::total_cmp);
        let (vite, milieu) = (r[r.len() / 10].max(0.001), r[r.len() / 2]);
        let lents: Vec<usize> = (0..temps.len()).filter(|&i| temps[i] > 3.0 * vite).collect();
        let [prise, budget] = self.prise();
        println!(
            "RETOUR;{quoi};{} tas lus;{} dans la memoire du PC, {} Mio;une lecture {vite:.2} ms au dixieme, {milieu:.2} au milieu, \
             {:.2} au pire;Windows compte {prise} Mio pour {budget}",
            tas.len(), lents.len(), lents.len() as u64 * self.tas >> 20, r[r.len() - 1]
        );
        lents
    }
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn ce_que_windows_ramene() {
    let logicielle = std::env::var("HNH_CARTE_LOGICIELLE").is_ok_and(|v| v.trim() == "1");
    assert!(
        logicielle || std::env::var_os("HNH_SANS_CARTE").is_none(),
        "HNH_SANS_CARTE : pas de vraie carte ici (HNH_CARTE_LOGICIELLE=1 pour la carte logicielle)"
    );
    let mut b = Banc::neuf(logicielle, if logicielle { 4 << 20 } else { 128 << 20 });
    let un = b.tas >> 20;
    let [prise, budget] = b.prise();
    let voulu = if logicielle { 24 } else { (budget.saturating_sub(prise) + nombre("HNH_RETOUR_DE_TROP", 3000)) / un };
    println!("RETOUR;depart;Windows compte {prise} Mio pour {budget};{voulu} tas de {un} Mio a faire");
    let mut tas = Vec::new();
    for i in 0..voulu as u32 {
        let Some(t) = b.faire(i) else {
            println!("RETOUR;le tas {i} est refuse");
            break;
        };
        tas.push(t);
    }
    assert!(tas.len() >= 8, "trop peu de tas pour juger");
    b.lents("la carte deborde", &tas);
    let rendus = if logicielle { 8 } else { (nombre("HNH_RETOUR_RENDUS", 4500) / un) as usize };
    tas.truncate(tas.len().saturating_sub(rendus).max(4));
    let mut lents = b.lents("la place est revenue", &tas);
    // Le jeu, lui, a attendu des minutes : quelques secondes d'images suffisent à voir si Windows y pense.
    for s in [2, 5, 10] {
        std::thread::sleep(Duration::from_secs(if logicielle { 0 } else { s }));
        lents = b.lents(&format!("attendre encore {s} s"), &tas);
    }
    let device1: ID3D12Device1 = b.device.cast().unwrap();
    for remede in ["une plus haute priorite", "Evict et MakeResident aussitot", "Evict, une demi-seconde, MakeResident", "un tas neuf"] {
        // Sur la carte logicielle, aucun n'est lent : tous passent par chaque remède, pour essayer le banc.
        let pris: Vec<usize> = if logicielle { (0..tas.len()).collect() } else { lents.clone() };
        if pris.is_empty() {
            println!("RETOUR;{remede};rien a ramener");
            continue;
        }
        let ces = objets(pris.iter().map(|&i| &tas[i]));
        let n = ces.len() as u32;
        let debut = Instant::now();
        // SAFETY: des tas à nous, que la carte ne lit plus : chaque envoi est attendu.
        unsafe {
            match remede {
                "une plus haute priorite" => {
                    let rangs = vec![D3D12_RESIDENCY_PRIORITY_HIGH; ces.len()];
                    device1.SetResidencyPriority(n, ces.as_ptr(), rangs.as_ptr()).unwrap();
                }
                "un tas neuf" => {
                    for &i in &pris {
                        let neuf = b.faire(tas[i].numero).expect("un tas neuf");
                        b.liste.CopyBufferRegion(&neuf.tampon, 0, &tas[i].tampon, 0, b.tas);
                        b.envoyer();
                        tas[i] = neuf;
                    }
                }
                _ => {
                    b.device.Evict(&ces).unwrap();
                    if remede.contains("demi") {
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    b.device.MakeResident(&ces).expect("la place est là");
                }
            }
        }
        println!("RETOUR;{remede};{n} tas en {:.1} ms", debut.elapsed().as_secs_f64() * 1000.0);
        lents = b.lents(remede, &tas);
    }
    for t in &tas {
        assert!(b.juste(t), "le tas {} a perdu ses octets", t.numero);
    }
    println!("RETOUR;octets justes dans les {} tas", tas.len());
}
