//! La cadence régulière : le calcul, puis la porte sur la carte logicielle de Windows (WARP).

use super::*;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::{D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12CreateDevice};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};

/// Le réglage est le même pour tout le programme : un essai à la fois.
static SEUL: Mutex<()> = Mutex::new(());

/// Des images de ces durées, l'une après l'autre : quand chacune finit et quand elle part.
fn passer(cadence: &mut Cadence, durees: impl IntoIterator<Item = u64>) -> Vec<(u64, u64)> {
    let mut partie = cadence.partie.unwrap_or(1_000_000);
    durees
        .into_iter()
        .map(|duree| {
            let finie = partie + duree;
            partie = cadence.heure().map_or(finie, |heure| heure.max(finie));
            cadence.noter(finie, partie);
            (finie, partie)
        })
        .collect()
}

fn changements(heures: &[u64]) -> Vec<u64> {
    let ecarts: Vec<u64> = heures.windows(2).map(|h| h[1] - h[0]).collect();
    let mut changements: Vec<u64> = ecarts.windows(2).map(|e| e[0].abs_diff(e[1])).collect();
    changements.sort_unstable();
    changements
}

#[test]
fn des_images_regulieres_n_attendent_pas() {
    let mut cadence = Cadence::neuve();
    assert_eq!(cadence.heure(), None);
    assert!(passer(&mut cadence, [30_000; 300]).iter().all(|(finie, partie)| finie == partie));
    assert_eq!(cadence.tenu, 30_000);
}

/// Pas assez d'images, ou un trou : rien n'est retenu. Un chargement ne laisse aucune attente derrière lui.
#[test]
fn rien_n_est_retenu_avant_assez_d_images_ni_apres_un_trou() {
    let mut cadence = Cadence::neuve();
    let irregulieres = |n: usize| (0..n as u64).map(|i| 30_000 + i % 2 * 6_000);
    assert!(passer(&mut cadence, irregulieres(ASSEZ)).iter().all(|(finie, partie)| finie == partie));
    assert!(passer(&mut cadence, irregulieres(60)).iter().any(|(finie, partie)| finie < partie));
    passer(&mut cadence, [TROU_US + 1]);
    assert_eq!((cadence.heure(), cadence.vues), (None, 0));
    assert!(passer(&mut cadence, irregulieres(ASSEZ)).iter().all(|(finie, partie)| finie == partie));
}

/// Une image en avance attend l'intervalle ; une image en retard part tout de suite, et la suivante compte à partir d'elle.
#[test]
fn en_avance_elle_attend_en_retard_elle_part() {
    let mut cadence = Cadence::neuve();
    passer(&mut cadence, [36_000; 100]);
    let t = cadence.partie.unwrap();
    assert_eq!(passer(&mut cadence, [31_000, 50_000, 33_000]), [
        (t + 31_000, t + 36_000),
        (t + 86_000, t + 86_000),
        (t + 119_000, t + 122_000),
    ]);
}

/// Des durées réparties comme celles du jeu (médiane 35 ms, une sur dix 12 % plus longue), sans aucun lien entre voisines :
/// l'intervalle change au moins deux fois moins d'une image à la suivante, pour 5 % d'images en moins au plus.
#[test]
fn plus_regulier_pour_peu_d_images() {
    let mut hasard = 0x2545_F491_4F6C_DD1Du64;
    let mut tirer = || {
        hasard ^= hasard << 13;
        hasard ^= hasard >> 7;
        hasard ^= hasard << 17;
        hasard % 1000
    };
    let durees: Vec<u64> = (0..6_000)
        .map(|_| {
            35_000
                * match tirer() {
                    r @ 0..=99 => 888 + r / 4,
                    r @ 100..=499 => 912 + (r - 100) * 87 / 400,
                    r @ 500..=899 => 999 + (r - 500) * 118 / 400,
                    r @ 900..=979 => 1_117 + (r - 900) * 2,
                    r => 1_262 + (r - 980) * 10,
                }
                / 1000
        })
        .collect();
    let mut cadence = Cadence::neuve();
    let parties: Vec<u64> = passer(&mut cadence, durees.iter().copied()).iter().map(|p| p.1).collect();
    let seules: Vec<u64> = durees.iter().scan(0, |t, d| (*t += d, Some(*t)).1).collect();
    let (avant, apres) = (changements(&seules), changements(&parties));
    let a = |v: &[u64], centiemes: usize| v[v.len() * centiemes / 100];
    assert!(a(&apres, 50) * 2 < a(&avant, 50), "{} puis {} µs", a(&avant, 50), a(&apres, 50));
    assert!(a(&apres, 90) * 20 < a(&avant, 90) * 19, "{} puis {} µs", a(&avant, 90), a(&apres, 90));
    let naturelle: u64 = durees.iter().sum();
    let tenue = parties[parties.len() - 1] - 1_000_000;
    assert!(tenue * 1000 < naturelle * 1055, "{:.2} %", tenue as f64 / naturelle as f64 * 100.0 - 100.0);
}

/// La scène devient plus lourde, puis plus légère : l'intervalle suit, d'un centième par image au plus.
#[test]
fn l_intervalle_glisse_avec_la_scene() {
    let mut cadence = Cadence::neuve();
    passer(&mut cadence, [25_000; 100]);
    for (duree, fin) in [(36_000, 36_000), (28_000, 28_000)] {
        let mut avant = cadence.tenu;
        for _ in 0..200 {
            passer(&mut cadence, [duree]);
            assert!(cadence.tenu.abs_diff(avant) <= avant / PAS, "{avant} puis {}", cadence.tenu);
            avant = cadence.tenu;
        }
        assert_eq!(cadence.tenu, fin);
    }
}

pub(crate) fn carte_logicielle() -> (ID3D12Device, ID3D12CommandQueue) {
    // SAFETY : des créations simples, sur la carte logicielle.
    unsafe {
        let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let carte: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        let device = device.unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let file = device.CreateCommandQueue(&desc).unwrap();
        (device, file)
    }
}

/// Sur la carte logicielle : des images de 6 et 12 ms tour à tour. Toutes passent, aucune avant que le fil ait ouvert sa
/// porte, et une fois la cadence connue elles se suivent bien plus régulièrement. Le fil parti, plus rien n'attend.
#[test]
fn la_porte_rend_les_images_regulieres() {
    let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    const IMAGES: u64 = 130;
    let (device, file) = carte_logicielle();
    let portier = Portier::neuf(&device).unwrap();
    // SAFETY : une barrière à nous, et des attentes sans événement.
    let passee: ID3D12Fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
    let attendre_la_carte = |n: u64| unsafe {
        file.Signal(&passee, n).unwrap();
        passee.SetEventOnCompletion(n, HANDLE::default()).unwrap();
    };
    // Sans fil, la carte n'attend rien.
    portier.passer(&file, true, |_| ());
    attendre_la_carte(1);
    assert_eq!(*portier.passees(), 0);
    ask(Some(1.0));
    assert!(status().starts_with("Demandée") && status().chars().count() <= 74);
    let mut heures = Vec::new();
    std::thread::scope(|s| {
        s.spawn(|| portier.servir(&mut Reguliere::neuve(), |n| n >= IMAGES));
        while !portier.vivant.load(Acquire) {
            std::thread::yield_now();
        }
        for n in 1..=IMAGES {
            std::thread::sleep(Duration::from_millis(if n % 2 == 0 { 6 } else { 12 }));
            portier.passer(&file, true, |_| ());
            attendre_la_carte(1 + n);
            // SAFETY : une lecture.
            assert!(unsafe { portier.porte.GetCompletedValue() } >= n, "l'image {n} est passée porte fermée");
            heures.push(maintenant());
        }
    });
    assert!(status().starts_with("Active") && status().chars().count() <= 74, "{}", status());
    ask(None);
    assert!(status().is_empty());
    let (avant, apres) = (changements(&heures[..ASSEZ]), changements(&heures[ASSEZ + 4..]));
    assert!(apres[apres.len() / 2] * 2 < avant[avant.len() / 2], "{} puis {} µs", avant[avant.len() / 2], apres[apres.len() / 2]);
    // Le fil est parti : la porte est ouverte pour toujours, et plus aucune image n'est arrêtée.
    assert!(!portier.vivant.load(Acquire));
    // SAFETY : comme ci-dessus.
    unsafe { file.Wait(&portier.porte, IMAGES + 1_000) }.unwrap();
    attendre_la_carte(IMAGES + 2);
    portier.passer(&file, true, |_| ());
    assert_eq!(*portier.passees(), IMAGES);
}
