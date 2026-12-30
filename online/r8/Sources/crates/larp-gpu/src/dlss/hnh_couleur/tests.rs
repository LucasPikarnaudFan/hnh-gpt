use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::sync::{Mutex, MutexGuard, PoisonError};

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};

use super::*;
use crate::barriers::{ACCESS_COPY_SOURCE, LAYOUT_COPY_SOURCE, SYNC_COPY};

mod carres;
mod debordement;
mod dlss_vrai;
mod du_jeu;
mod suivie;

const NAN: u16 = 0x7e00;
const INFINI: u16 = 0x7c00;
const MOINS_INFINI: u16 = 0xfc00;
const UN: u16 = 0x3c00;
const PLAFOND: u16 = 0x7bff;

/// Un nombre en 16 bits, exact pour les puissances de deux et leurs sommes d'essai.
fn demi(v: f32) -> u16 {
    let b = v.to_bits();
    let e = ((b >> 23) & 0xff) as i32 - 112;
    let signe = (b >> 16) as u16 & 0x8000;
    if v == 0.0 {
        return signe;
    }
    assert!((1..31).contains(&e) && b.trailing_zeros() >= 13, "{v}");
    signe | (e as u16) << 10 | (b >> 13) as u16 & 0x3ff
}

/// Un nombre positif, d'au moins 2^-14, en 16 bits au plus près.
fn arrondi(v: f32) -> u16 {
    (((v.to_bits() + 0x1000) >> 13) - (112 << 10)) as u16
}

thread_local! {
    /// Vrai dans les essais qui demandent la vraie carte, et dans leur fil seulement.
    static VRAIE: Cell<bool> = const { Cell::new(false) };
}

/// La carte de l'essai : logicielle (ni la vraie carte, ni son pilote), sauf dans ceux qui demandent la vraie.
fn carte() -> ID3D12Device {
    // SAFETY: des créations simples.
    unsafe {
        let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let carte: IDXGIAdapter = if VRAIE.get() { usine.EnumAdapters(0).unwrap() } else { usine.EnumWarpAdapter().unwrap() };
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
        device.unwrap()
    }
}

/// Une image entière qui va vers un tampon, ou l'inverse.
fn recopier(liste: &ID3D12GraphicsCommandList, vers: &ID3D12Resource, de: &ID3D12Resource, plan: D3D12_PLACED_SUBRESOURCE_FOOTPRINT, monter: bool) {
    let tampon = |r: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        pResource: ManuallyDrop::new(Some(r.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: plan },
    };
    let image = |r: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        pResource: ManuallyDrop::new(Some(r.clone())),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let (vers, de) = if monter { (image(vers), tampon(de)) } else { (tampon(vers), image(de)) };
    // SAFETY: une liste ouverte, des ressources vivantes jusqu'à la fin de l'essai.
    unsafe { liste.CopyTextureRegion(&vers, 0, 0, 0, &de, None) };
    drop(ManuallyDrop::into_inner(vers.pResource));
    drop(ManuallyDrop::into_inner(de.pResource));
}

/// L'image du jeu : dans l'état que lisent les programmes, par les attentes anciennes, seules à la toucher ici.
fn du_jeu(device: &ID3D12Device, [largeur, hauteur]: [u32; 2]) -> ID3D12Resource {
    let mut fait: Option<ID3D12Resource> = None;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(largeur),
        Height: hauteur,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas(D3D12_HEAP_TYPE_DEFAULT), D3D12_HEAP_FLAG_NONE, &desc, LUE, None, &mut fait).unwrap() };
    fait.unwrap()
}

/// Une image quelconque dans l'état `etat` ; les programmes peuvent y écrire si c'est ce que cet état demande.
fn texture(device: &ID3D12Device, [largeur, hauteur]: [u32; 2], format: DXGI_FORMAT, etat: D3D12_RESOURCE_STATES) -> ID3D12Resource {
    let mut fait: Option<ID3D12Resource> = None;
    let ecrite = etat == D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(largeur),
        Height: hauteur,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: if ecrite { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE },
        ..Default::default()
    };
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas(D3D12_HEAP_TYPE_DEFAULT), D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

/// Met `points`, rangés par lignes, dans une image qui est dans l'état `etat` et y revient. La montée est à tenir jusqu'à ce que la
/// carte ait fini.
fn monter<T: Copy>(essai: &Essai, vers: &ID3D12Resource, etat: D3D12_RESOURCE_STATES, points: &[T]) -> ID3D12Resource {
    // SAFETY: une image vivante ; chaque ligne est écrite dans sa place de la montée.
    unsafe {
        let desc = vers.GetDesc();
        assert_eq!(points.len() as u64, desc.Width * u64::from(desc.Height));
        let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        essai.device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
        let montee = de_processeur(&essai.device, D3D12_HEAP_TYPE_UPLOAD, octets);
        let mut m = std::ptr::null_mut();
        montee.Map(0, None, Some(&mut m)).unwrap();
        for (y, l) in points.chunks(desc.Width as usize).enumerate() {
            std::ptr::copy_nonoverlapping(l.as_ptr(), m.cast::<u8>().add(y * plan.Footprint.RowPitch as usize).cast(), l.len());
        }
        essai.liste.ResourceBarrier(&[transition(vers, etat, D3D12_RESOURCE_STATE_COPY_DEST)]);
        recopier(&essai.liste, vers, &montee, plan, true);
        essai.liste.ResourceBarrier(&[transition(vers, D3D12_RESOURCE_STATE_COPY_DEST, etat)]);
        montee
    }
}

fn de_processeur(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64) -> ID3D12Resource {
    let mut fait: Option<ID3D12Resource> = None;
    let etat = if sorte == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
    // La carte n'écrit pas par ses programmes dans un tampon du processeur.
    let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas(sorte), D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

/// Une carte, une file, une liste ouverte, et l'image à nettoyer, déjà montée.
struct Essai {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: u64,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    outils: Outils,
    couleur: ID3D12Resource,
    propre: ID3D12Resource,
    plan: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    octets: u64,
    /// En dernier : la carte n'est rendue que quand tout le reste l'est.
    _seul: MutexGuard<'static, ()>,
}

/// Un essai à la fois. Menée par plusieurs essais ensemble, la carte logicielle de Windows (`d3d10warp.dll`) tombe d'elle-même, dans ses
/// propres fils, et rend parfois les points d'un autre ; chacun seul ou à la file, jamais.
static CARTE: Mutex<()> = Mutex::new(());

const LUE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE;

impl Essai {
    fn neuf(taille: [u32; 2], points: &[[u16; 4]]) -> Self {
        Self::avec(taille, points, [false; 2])
    }

    /// `[carres, suivre]` : avec le compte des carrés, et les points de feu suivis.
    fn avec(taille: [u32; 2], points: &[[u16; 4]], [carres, suivre]: [bool; 2]) -> Self {
        let seul = CARTE.lock().unwrap_or_else(PoisonError::into_inner);
        let device = carte();
        let mut outils = Outils::avec(&device, carres, suivre).unwrap();
        let couleur = du_jeu(&device, taille);
        let (propre, neuve) = outils.propre(&device, taille).unwrap();
        assert!(neuve && !outils.propre(&device, taille).unwrap().1);
        // SAFETY: tout vit jusqu'à la fin de l'essai, et la carte a fini la montée avant qu'on en rende la mémoire.
        unsafe {
            let mut plan = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            let mut octets = 0;
            device.GetCopyableFootprints(&couleur.GetDesc(), 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
            let montee = de_processeur(&device, D3D12_HEAP_TYPE_UPLOAD, octets);
            let mut m = std::ptr::null_mut();
            montee.Map(0, None, Some(&mut m)).unwrap();
            for (y, l) in points.chunks(taille[0] as usize).enumerate() {
                let ligne = m.cast::<u8>().add(y * plan.Footprint.RowPitch as usize);
                std::ptr::copy_nonoverlapping(l.as_ptr(), ligne.cast(), l.len());
            }
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let file = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste: ID3D12GraphicsCommandList = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            liste.ResourceBarrier(&[transition(&couleur, LUE, D3D12_RESOURCE_STATE_COPY_DEST)]);
            recopier(&liste, &couleur, &montee, plan, true);
            liste.ResourceBarrier(&[transition(&couleur, D3D12_RESOURCE_STATE_COPY_DEST, LUE)]);
            let mut essai = Self { device, file, fini, envois: 0, memoire, liste, outils, couleur, propre, plan, octets, _seul: seul };
            essai.envoyer();
            essai
        }
    }

    /// Ferme la liste, l'envoie, attend que la carte ait fini, et la rouvre.
    fn envoyer(&mut self) {
        self.envois += 1;
        // SAFETY: la carte a fini avant que la mémoire de la liste soit reprise.
        unsafe {
            self.liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(self.liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois).unwrap();
            self.fini.SetEventOnCompletion(self.envois, Default::default()).unwrap();
            assert_eq!(self.fini.GetCompletedValue(), self.envois);
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    /// Un passage du garde-fou dans la liste ouverte ; le jeton rend ses vues quand la carte a fini.
    fn passage(&mut self, rendu: [u32; 2]) -> Arc<()> {
        let (place, jeton) = self.outils.place().unwrap();
        self.outils.enregistrer(&self.device, &self.liste, place, [&self.couleur, &self.propre], FORMAT, rendu);
        jeton
    }
}

/// Fait passer `points` (rangés par lignes de `taille[0]`) par le garde-fou, `fois` fois ; rend l'image propre et les comptes.
fn passer(taille: [u32; 2], rendu: [u32; 2], points: &[[u16; 4]], fois: usize) -> (Vec<[u16; 4]>, [u32; MOTS]) {
    let mut essai = Essai::neuf(taille, points);
    for _ in 0..fois {
        let jeton = essai.passage(rendu);
        essai.envoyer();
        drop(jeton);
    }
    descendre(&mut essai, taille, fois)
}

/// L'image propre et les comptes, après `fois` passages que la carte a finis.
fn descendre(essai: &mut Essai, taille: [u32; 2], fois: usize) -> (Vec<[u16; 4]>, [u32; MOTS]) {
    let (largeur, hauteur) = (taille[0] as usize, taille[1] as usize);
    let descente = de_processeur(&essai.device, D3D12_HEAP_TYPE_READBACK, essai.octets);
    // SAFETY: tout vit jusqu'à la fin de l'essai, et la carte a fini avant la lecture.
    unsafe {
        let [mut sortir, _] = srv_to_uav_around(&essai.propre);
        (sortir.sync[1], sortir.access[1], sortir.layout[1]) = (SYNC_COPY, ACCESS_COPY_SOURCE, LAYOUT_COPY_SOURCE);
        record_textures(&essai.liste, &[sortir]);
        recopier(&essai.liste, &descente, &essai.propre, essai.plan, false);
        essai.envoyer();
        let mut d = std::ptr::null_mut();
        descente.Map(0, None, Some(&mut d)).unwrap();
        let ligne = essai.plan.Footprint.RowPitch as usize;
        let image = (0..hauteur)
            .flat_map(|y| std::slice::from_raw_parts(d.cast::<u8>().add(y * ligne).cast::<[u16; 4]>(), largeur).to_vec())
            .collect();
        // Le dernier passage, que la carte a fini ici.
        let ici = (fois - 1) % RELEVES * MOTS;
        let comptes = std::array::from_fn(|k| essai.outils.lus.add(ici + k).read_volatile());
        if fois >= RELEVES {
            assert!(essai.outils.relire().is_some());
        }
        (image, comptes)
    }
}

/// Une image de nombres au hasard, tous finis, et sans vert franc.
fn fond(taille: [u32; 2]) -> Vec<[u16; 4]> {
    let mut x = 7u32;
    (0..taille[0] * taille[1])
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // Rouge, vert et bleu dans la même puissance de deux : jamais du simple au double.
            let haut = (x >> 8) as u16 % 20 << 10;
            [haut | (x >> 13) as u16 & 0x3ff, haut | (x >> 3) as u16 & 0x3ff, haut | (x >> 21) as u16 & 0x3ff, UN]
        })
        .collect()
}

#[test]
fn seules_les_valeurs_cassees_changent() {
    let taille = [67, 21];
    let mut points = fond(taille);
    let ici = |x: usize, y: usize| y * taille[0] as usize + x;
    // La flamme : son rouge n'est pas un nombre, et reste le plus fort ; puis chaque sorte de casse.
    let cas: [(usize, [u16; 4], [u16; 4]); 8] = [
        (ici(3, 2), [NAN, demi(8.0), demi(0.5), UN], [demi(8.0), demi(8.0), demi(0.5), UN]),
        (ici(66, 20), [INFINI, demi(8.0), demi(0.5), UN], [PLAFOND, demi(8.0), demi(0.5), UN]),
        (ici(0, 0), [MOINS_INFINI, demi(2.0), demi(1.0), UN], [0, demi(2.0), demi(1.0), UN]),
        (ici(8, 8), [NAN, NAN, NAN, UN], [0, 0, 0, UN]),
        (ici(9, 8), [NAN, INFINI, demi(1.0), UN], [PLAFOND, PLAFOND, demi(1.0), UN]),
        (ici(10, 8), [demi(1.0), demi(1.0), demi(1.0), NAN], [demi(1.0), demi(1.0), demi(1.0), UN]),
        (ici(11, 8), [NAN, demi(-2.0), demi(-1.0), UN], [0, demi(-2.0), demi(-1.0), UN]),
        // Des nombres, même négatifs ou très petits : intacts.
        (ici(12, 8), [demi(-3.0), 0x0001, 0x8001, demi(0.25)], [demi(-3.0), 0x0001, 0x8001, demi(0.25)]),
    ];
    for (k, avant, _) in cas {
        points[k] = avant;
    }
    let (image, comptes) = passer(taille, taille, &points, 1);
    let mut voulue = points.clone();
    for (k, _, apres) in cas {
        voulue[k] = apres;
    }
    for (k, (lu, voulu)) in image.iter().zip(&voulue).enumerate() {
        assert_eq!(lu, voulu, "point {k}, avant {:04x?}", points[k]);
    }
    assert_eq!(comptes[..3], [4, 1, 1], "pas un nombre, par canal");
    assert_eq!(comptes[3..6], [2, 1, 0], "infinis, par canal");
    assert_eq!(comptes[6..12], [0, 0, 0, 1, 7, 0]);
    assert_eq!(comptes[16..32].iter().sum::<u32>(), 0);
    // Les huit places d'exemple : sept points cassés, et une vide.
    let places: Vec<u32> = (0..7).map(|k| comptes[CASSES + 4 * k]).collect();
    assert!(places.contains(&(3 | 2 << 16)) && places.contains(&(66 | 20 << 16)), "{places:x?}");
}

#[test]
fn les_flammes_deja_vertes_sont_comptees_sans_etre_touchees() {
    let taille = [32, 16];
    let mut points = fond(taille);
    points[40] = [demi(0.25), demi(8.0), demi(1.0), UN];
    points[41] = [demi(0.25), demi(12.0), demi(1.0), UN];
    points[42] = [0, demi(4096.0), 0, UN];
    // Un vert trop pâle, une flamme normale, un ciel au plafond.
    points[43] = [demi(4.0), demi(8.0), demi(1.0), UN];
    points[44] = [demi(16.0), demi(6.0), demi(1.0), UN];
    points[45] = [PLAFOND, PLAFOND, PLAFOND, UN];
    let (image, comptes) = passer(taille, taille, &points, 1);
    assert_eq!(image, points);
    assert_eq!(comptes[..6], [0; 6]);
    assert_eq!(comptes[6..12], [1, 1, 1, 0, 0, 3]);
    assert_eq!((comptes[16 + 7], comptes[16 + 15]), (2, 1));
    let place = comptes[VERTS + 4 * 15];
    assert_eq!((place & 0xffff, place >> 16), (42 % 32, 42 / 32));
    assert_eq!(f32::from_bits(comptes[VERTS + 4 * 15 + 2]), 4096.0);
}

/// Une flamme qui a perdu son rouge est comptée à part, avec trois exemples, sans être touchée.
#[test]
fn les_flammes_sans_rouge_sont_comptees_a_part() {
    let taille = [32, 16];
    let mut points = fond(taille);
    // Un rouge nul, un négatif, et un reste sous le seuil (2^-15) ; du bleu, d'un huitième à un quarantième du vert.
    points[70] = [0, demi(8.0), demi(1.0), UN];
    points[171] = [demi(-1.0), demi(4.0), demi(0.25), UN];
    points[302] = [0x0200, demi(2560.0), demi(64.0), UN];
    // Un peu de rouge, pas de bleu, trop de bleu, trop faible : pas une flamme sans rouge.
    points[73] = [demi(0.25), demi(8.0), demi(1.0), UN];
    points[74] = [0, demi(8.0), 0, UN];
    points[75] = [0, demi(8.0), demi(3.5), UN];
    points[76] = [0, demi(0.0625), demi(0.0078125), UN];
    let (image, comptes) = passer(taille, taille, &points, 1);
    assert_eq!(image, points);
    assert_eq!((comptes[CASSES_COMPTE], comptes[11], comptes[SANS_ROUGE]), (0, 6, 3));
    let mut places: Vec<u32> = (0..3).map(|k| comptes[EXEMPLES_SANS_ROUGE + 4 * k]).map(|p| (p >> 16) * 32 + (p & 0xffff)).collect();
    places.sort_unstable();
    assert_eq!(places, [70, 171, 302]);
    // Deux passages de plus : les comptes s'ajoutent, les exemples restent trois.
    let (_, comptes) = passer(taille, taille, &points, 3);
    assert_eq!(comptes[SANS_ROUGE], 9);
}

/// Le jeu rend dans un coin d'une image plus grande : seul ce coin est lu, écrit et compté ; et les comptes s'ajoutent.
#[test]
fn seul_le_coin_rendu_compte() {
    let (taille, rendu) = ([64, 32], [41, 18]);
    let mut points = fond(taille);
    points[17 * 64 + 40] = [NAN, demi(1.0), 0, UN];
    points[17 * 64 + 41] = [NAN, demi(1.0), 0, UN];
    points[18 * 64 + 40] = [NAN, demi(1.0), 0, UN];
    let (image, comptes) = passer(taille, rendu, &points, RELEVES + 2);
    for y in 0..32 {
        for x in 0..64 {
            let k = y * 64 + x;
            let voulu = match (x < 41 && y < 18, (x, y) == (40, 17)) {
                (true, true) => [demi(1.0), demi(1.0), 0, UN],
                (true, false) => points[k],
                _ => [0; 4],
            };
            assert_eq!(image[k], voulu, "({x}, {y})");
        }
    }
    let tours = RELEVES as u32 + 2;
    assert_eq!((comptes[0], comptes[10], comptes[3]), (tours, tours, 0));
}

/// Une mesure qui ne se fait pas, refusée par le compilateur ou par la carte, manque seule : le garde-fou nettoie et compte comme avant,
/// l'autre mesure marche, et celle qui manque est nommée.
#[test]
fn une_mesure_ratee_laisse_le_garde_fou() {
    let taille = [64, 32];
    let mut points = fond(taille);
    // Une flamme au rouge cassé, et une entière, que seul le suivi compte.
    points[40] = [NAN, demi(8.0), demi(0.5), UN];
    points[300] = [demi(16.0), demi(6.0), demi(1.0), UN];
    let mut voulue = points.clone();
    voulue[40][0] = demi(8.0);
    // Il lit une image que la signature du garde-fou ne donne pas : le compilateur le prend, la carte non.
    let refuse = "Texture2D<float4> autre : register(t7); RWByteAddressBuffer comptes : register(u1);
        [numthreads(1, 1, 1)] void main() { comptes.Store(0, asuint(autre.Load(0).x)); }";
    let (bons_carres, bon_suivi) = (Some(super::carres::SOURCE), Some(super::suivie::SUIVRE));
    let (feu, carres) = ("LARP_HNH_FEU_SUIVI", "LARP_HNH_CARRES");
    let cas = [
        (bons_carres, bon_suivi, vec![]),
        (Some("pas un programme"), bon_suivi, vec![carres]),
        (Some(refuse), bon_suivi, vec![carres]),
        (Some(refuse), None, vec![carres]),
        (bons_carres, Some("#error\n"), vec![feu]),
        (Some(refuse), Some("#error\n"), vec![feu, carres]),
    ];
    for (k, (source, devant, manquent)) in cas.into_iter().enumerate() {
        let mut essai = Essai::neuf(taille, &points);
        essai.outils = Outils::mesurant(&essai.device, source, devant).expect("le garde-fou est parti avec la mesure");
        essai.propre = essai.outils.propre(&essai.device, taille).unwrap().0;
        let jeton = essai.passage(taille);
        essai.envoyer();
        drop(jeton);
        let (image, comptes) = descendre(&mut essai, taille, 1);
        assert!(image == voulue, "cas {k} : l'image n'est pas nettoyée");
        assert_eq!((comptes[0], comptes[CASSES_COMPTE]), (1, 1), "cas {k}");
        // Le mot 14 : les images où les carrés ont été cherchés.
        let marchent = [devant.is_some() && !manquent.contains(&feu), source.is_some() && !manquent.contains(&carres)];
        assert_eq!([comptes[ORANGES], comptes[14]], marchent.map(u32::from), "cas {k}");
        let dites = &essai.outils.ratees;
        assert_eq!(dites.len(), manquent.len(), "cas {k} : {dites:?}");
        assert!(dites.iter().zip(&manquent).all(|(d, m)| d.starts_with(m) && d.len() > m.len() + 4), "cas {k} : {dites:?}");
    }
}

/// La règle, refaite à part et par les entiers : ce que doit devenir un point.
fn attendu([r, v, b, a]: [u16; 4]) -> [u16; 4] {
    let faux = |c: u16| c & 0x7fff > INFINI;
    let bornes = [r, v, b].map(|c| match c {
        INFINI => PLAFOND,
        MOINS_INFINI => 0,
        c => c,
    });
    let haut = bornes.iter().filter(|&&c| !faux(c) && c & 0x8000 == 0).max().copied().unwrap_or(0);
    let [r, v, b] = bornes.map(|c| if faux(c) { haut } else { c });
    [r, v, b, if a & 0x7fff >= INFINI { UN } else { a }]
}

/// Une image au hasard où un point sur trois a au moins une valeur cassée, de toutes les sortes.
fn cassee(taille: [u32; 2]) -> Vec<[u16; 4]> {
    let sortes = [NAN, 0x7dff, 0xfe01, 0xffff, INFINI, MOINS_INFINI];
    let mut x = 99u32;
    let mut hasard = move || {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (x >> 12) as usize
    };
    let mut points = fond(taille);
    for p in &mut points {
        if hasard() % 3 != 0 {
            continue;
        }
        for _ in 0..=hasard() % 4 {
            p[hasard() % 4] = sortes[hasard() % sortes.len()];
        }
    }
    points
}

fn comme_la_regle(taille: [u32; 2]) {
    let points = cassee(taille);
    let (image, comptes) = passer(taille, taille, &points, 1);
    for (k, (lu, &avant)) in image.iter().zip(&points).enumerate() {
        assert_eq!(*lu, attendu(avant), "point {k}, avant {avant:04x?}");
    }
    let combien = |c: usize, quoi: fn(u16) -> bool| points.iter().filter(|p| quoi(p[c])).count() as u32;
    for c in 0..3 {
        assert_eq!(comptes[c], combien(c, |v| v & 0x7fff > INFINI), "pas un nombre, canal {c}");
        assert_eq!(comptes[3 + c], combien(c, |v| v & 0x7fff == INFINI), "infinis, canal {c}");
    }
    let touches = points.iter().filter(|p| p.iter().any(|v| v & 0x7fff >= INFINI)).count() as u32;
    assert_eq!(comptes[6..12], [0, 0, 0, combien(3, |v| v & 0x7fff >= INFINI), touches, 0]);
}

#[test]
fn une_image_au_hasard_suit_la_regle() {
    comme_la_regle([193, 77]);
}

/// Les mêmes essais sur la vraie carte, plus une image de la taille du jeu en DLSS Qualité.
#[test]
#[ignore = "HNH : seul, sur la vraie carte"]
fn la_vraie_carte_rend_les_memes_points() {
    VRAIE.set(true);
    seules_les_valeurs_cassees_changent();
    les_flammes_deja_vertes_sont_comptees_sans_etre_touchees();
    les_flammes_sans_rouge_sont_comptees_a_part();
    seul_le_coin_rendu_compte();
    comme_la_regle([193, 77]);
    comme_la_regle([1707, 960]);
    println!("vraie carte : tous les points et tous les comptes comme la règle");
}

/// La vérification de Direct3D (barrières, états, vues, accès de la carte) n'a rien à redire, sur la carte logicielle.
#[test]
#[ignore = "HNH : seul dans son programme, que la vérification de Direct3D prend en entier"]
fn direct3d_ne_trouve_rien_a_redire() {
    verifier(true);
    let taille = [193, 77];
    let mut essai = Essai::neuf(taille, &cassee(taille));
    for _ in 0..RELEVES + 2 {
        let jetons = [essai.passage(taille), essai.passage([100, 50])];
        essai.envoyer();
        drop(jetons);
    }
    let dits = reproches(&essai.device);
    assert!(dits.is_empty(), "{} messages :\n{}", dits.len(), dits.join("\n"));
    println!("vérification de Direct3D : aucun message");
}

/// Demande la vérification de Direct3D avant toute carte, et pour tout le programme ; `accedes` : aussi chaque accès des
/// programmes de la carte, ce qui les rend très lents.
fn verifier(accedes: bool) {
    // SAFETY: la couche de vérification, demandée avant toute carte.
    unsafe {
        let mut couche: Option<ID3D12Debug> = None;
        D3D12GetDebugInterface(&mut couche).unwrap();
        let couche = couche.unwrap();
        couche.EnableDebugLayer();
        couche.cast::<ID3D12Debug1>().unwrap().SetEnableGPUBasedValidation(accedes);
    }
}

/// Ce que cette vérification a trouvé à redire depuis que la carte est ouverte.
fn reproches(device: &ID3D12Device) -> Vec<String> {
    let messages: ID3D12InfoQueue = device.cast().unwrap();
    // SAFETY: chaque message est lu dans une mémoire de sa taille.
    unsafe {
        (0..messages.GetNumStoredMessages())
            .filter_map(|i| {
                let mut octets = 0;
                messages.GetMessage(i, None, &mut octets).ok()?;
                let mut place = vec![0u64; octets.div_ceil(8)];
                let m = place.as_mut_ptr().cast::<D3D12_MESSAGE>();
                messages.GetMessage(i, Some(m), &mut octets).ok()?;
                let grave = [D3D12_MESSAGE_SEVERITY_CORRUPTION, D3D12_MESSAGE_SEVERITY_ERROR, D3D12_MESSAGE_SEVERITY_WARNING];
                let texte = std::slice::from_raw_parts((*m).pDescription, (*m).DescriptionByteLength.saturating_sub(1));
                grave.contains(&(*m).Severity).then(|| String::from_utf8_lossy(texte).into_owned())
            })
            .collect()
    }
}

/// Ce que chaque passage coûte à la carte, en microsecondes : 60 listes de 12 passages, la carte lancée depuis 30.
fn chronometrer(taille: [u32; 2], points: &[[u16; 4]], avec: [bool; 2]) -> Vec<f64> {
    const PAR_LISTE: u32 = 12;
    let mut essai = Essai::avec(taille, points, avec);
    let mut durees = Vec::new();
    // SAFETY: tout vit jusqu'à la fin de l'essai, et la carte a fini avant chaque lecture.
    unsafe {
        let mut heures: Option<ID3D12QueryHeap> = None;
        let demande = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: PAR_LISTE + 1, NodeMask: 0 };
        essai.device.CreateQueryHeap(&demande, &mut heures).unwrap();
        let heures = heures.unwrap();
        let lues = de_processeur(&essai.device, D3D12_HEAP_TYPE_READBACK, 8 * u64::from(PAR_LISTE + 1));
        let mut l = std::ptr::null_mut();
        lues.Map(0, None, Some(&mut l)).unwrap();
        let tic = 1e6 / essai.file.GetTimestampFrequency().unwrap() as f64;
        for tour in 0..60 {
            essai.liste.EndQuery(&heures, D3D12_QUERY_TYPE_TIMESTAMP, 0);
            let jetons: Vec<_> = (1..=PAR_LISTE)
                .map(|k| {
                    let jeton = essai.passage(taille);
                    essai.liste.EndQuery(&heures, D3D12_QUERY_TYPE_TIMESTAMP, k);
                    jeton
                })
                .collect();
            essai.liste.ResolveQueryData(&heures, D3D12_QUERY_TYPE_TIMESTAMP, 0, PAR_LISTE + 1, &lues, 0);
            essai.envoyer();
            drop(jetons);
            if tour >= 30 {
                let h: Vec<u64> = (0..=PAR_LISTE as usize).map(|k| l.cast::<u64>().add(k).read_volatile()).collect();
                durees.extend(h.windows(2).map(|p| p[1].saturating_sub(p[0]) as f64 * tic));
            }
        }
    }
    durees.sort_by(f64::total_cmp);
    durees
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc_du_garde_fou() {
    VRAIE.set(true);
    for taille in [[1707, 960], [2560, 1440]] {
        let n = (taille[0] * taille[1]) as usize;
        let images = [
            ("saine", fond(taille)),
            ("un point sur trois cassé", cassee(taille)),
            ("toute verte", vec![[0, demi(8.0), 0, UN]; n]),
        ];
        for (nom, points) in images {
            let us = chronometrer(taille, &points, [false; 2]);
            println!(
                "garde-fou {} x {}, image {nom} : {:.1} microsecondes de carte (médiane de {}), 9 sur 10 sous {:.1}",
                taille[0],
                taille[1],
                us[us.len() / 2],
                us.len(),
                us[us.len() * 9 / 10],
            );
        }
    }
}

#[test]
fn la_ligne_dit_ce_qui_est_nouveau() {
    let mut mots = [0; MOTS];
    (mots[0], mots[10], mots[11], mots[16 + 7]) = (250, 250, 400, 400);
    let flamme = [100 | 50 << 16, f32::NAN.to_bits(), 8f32.to_bits(), 0.5f32.to_bits()];
    mots[CASSES..CASSES + 4].copy_from_slice(&flamme);
    mots[VERTS + 28..VERTS + 32].copy_from_slice(&[7 | 9 << 16, 0, 12f32.to_bits(), 0]);
    let dite = texte(&mots, &[0; VERTS], 100, 100.0);
    assert!(dite.contains("1.00 passages ; points cassés 2.50 (pas un nombre R 2.50 V 0.00 B 0.00"), "{dite}");
    assert!(dite.contains("points d'un vert franc 4.0 ; cassés, exemples : (100, 50) NaN 8.0000 0.5000 ;"), "{dite}");
    assert!(dite.ends_with("verts, par force : 2^3 : 4.0, ex. (7, 9) 0.0000 12.0000 0.0000"), "{dite}");
    // Une flamme sans rouge s'ajoute au bout ; sans elle, la ligne est celle d'avant.
    mots[SANS_ROUGE] = 50;
    let avec = texte(&mots, &[0; VERTS], 100, 100.0);
    assert_eq!(avec, format!("{dite} ; flammes sans rouge 0.50"));
    mots[SANS_ROUGE] = 0;
    // Rien de neuf : pas d'exemple, même si l'ancien est encore dans le tampon.
    let dits: [u32; VERTS] = std::array::from_fn(|k| mots[k]);
    let dite = texte(&mots, &dits, 100, 100.0);
    assert!(dite.ends_with("points d'un vert franc 0.0 ; cassés, exemples : aucun ; verts, par force : aucun"), "{dite}");
}
