use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_R8G8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16_TYPELESS, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

use super::*;
use crate::barriers::{ACCESS_COPY_DEST, ACCESS_COPY_SOURCE, LAYOUT_COMMON, WHOLE, around, holds, made_in, record_textures};
use crate::hnh_essais::forcer;
use crate::host::{Host, host};
use crate::hostmem::Pool;
use crate::resource::HostTexture;
use crate::texture::Part;

// ----- Le journal -----

#[test]
fn les_lignes_du_journal() {
    let mut r = Releve::vide();
    assert_eq!(r.textes(10.0), None);
    r.demandees = 30;
    assert_eq!(r.textes(10.0).unwrap().1, None);
    let ms = Duration::from_millis;
    r.attendue((2048, 2048, 1, 12, 98), ms(6), ms(9));
    r.attendue((512, 512, 1, 10, 71), ms(1), ms(1));
    r.attendue((2048, 2048, 1, 12, 98), ms(3), ms(5));
    let (ligne, detail) = r.textes(10.0).unwrap();
    assert_eq!(ligne, "textures neuves (HNH, textures), par image : demandées 3.00 ; vues qui ont attendu la leur 0.30, 1.000 ms (la plus \
         longue 6.000 ms) ; à la fin de l'attente, la texture était demandée depuis 5.000 ms, dont 3.333 ms d'attente");
    assert_eq!(detail.unwrap(), "textures attendues (HNH) : 2048x2048x1 n12 f98 : 2 fois, 9.000 ms | 512x512x1 n10 f71 : 1 fois, 1.000 ms");
}

/// La ligne de l'essai n'existe que s'il a vu des textures, et ne change rien aux deux autres.
#[test]
fn la_ligne_de_l_essai() {
    let mut r = Releve::vide();
    r.demandees = 1;
    assert_eq!(r.rangement(10.0), None);
    let us = Duration::from_micros;
    r.essayee(Ok(1_500_000), us(20));
    r.essayee(Ok(500_000), us(60));
    for (refus, fois) in [
        (Refus::SansPlace, 1),
        (Refus::Occupee, 2),
        (Refus::TropGrosse, 3),
        (Refus::PasRemplie, 14),
        (Refus::Convertible, 5),
        (Refus::Partagee, 6),
        (Refus::DeuxPlans, 7),
        (Refus::Autre, 8),
    ] {
        (0..fois).for_each(|_| r.essayee(Err(refus), us(900)));
    }
    r.refaites = 4;
    assert_eq!(
        r.rangement(10.0).unwrap(),
        "textures rangées (HNH, textures), par image : 0.20 (0.200 Mo) en 40.0 µs chacune, la plus longue 0.060 ms ; refaites à \
         part faute de remplissage 4 ; à part comme avant 4.60 par image, dont sans place 1, réserve occupée 2, trop grosses 3, \
         pas remplies 14, convertibles 5, réserve partagée 6, à deux plans 7, autres 8"
    );
    assert!(r.textes(10.0).unwrap().0.starts_with("textures neuves (HNH, textures), par image : demandées 0.10 ;"));
}

// ----- Une texture du jeu, faite sans la carte -----

/// Des nombres au hasard, les mêmes à chaque fois.
struct Hasard(u64);

impl Hasard {
    fn mot(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 ^ self.0 >> 29
    }

    fn sous(&mut self, n: u32) -> u32 {
        ((self.mot() >> 20) % u64::from(n)) as u32
    }

    fn octets(&mut self, combien: usize) -> Vec<u8> {
        let mut v = vec![0u8; combien];
        for huit in v.chunks_mut(8) {
            let mot = self.mot().to_le_bytes();
            huit.copy_from_slice(&mot[..huit.len()]);
        }
        v
    }
}

/// La description d'une texture, en mots, comme le jeu la donne.
#[derive(Clone, Copy, Debug)]
#[repr(C, align(8))]
struct Mots([u32; 14]);

const PLATE: u32 = 3;
const VOLUME: u32 = 4;
/// Des façons du jeu de ranger ses octets : par carrés de 64 Kio, par carrés de 4 Kio, en lignes.
const CARRES: u32 = 0x109;
const PETITS_CARRES: u32 = 0x105;
const LIGNES: u32 = 1;
/// Une façon que le moteur ne sait pas lire : aucun remplissage ne peut partir.
const INCONNUE: u32 = 2;
/// La disposition où le jeu fait une texture que ses programmes lisent.
const LUE_PAR_LE_JEU: u32 = 6;

fn mots(sorte: u32, [largeur, hauteur, epaisseur]: [u32; 3], niveaux: u32, format: u32, ordre: u32) -> Mots {
    Mots([sorte, 0, 0, 0, largeur, 0, hauteur, epaisseur | niveaux << 16, format, 1, 0, ordre, 0, 0])
}

/// Les tailles de [`forme`], et celles d'entre elles qui font moins de 2 Mio dans tous les formats.
const TAILLES: u32 = 10;
const PETITES: u32 = TAILLES - 1;

/// Une forme au hasard, comme celles du jeu : plates, à tranches ou en volume, d'une des `tailles` premières tailles.
fn forme(h: &mut Hasard, tailles: u32) -> Mots {
    // BC7, BC1, BC5, puis RGBA8, R8, RG8 et RGBA16.
    const FORMATS: [u32; 7] = [98, 71, 83, 28, 61, 49, 10];
    let format = FORMATS[h.sous(7) as usize];
    let ordre = [CARRES, CARRES, PETITS_CARRES, LIGNES][h.sous(4) as usize];
    let entiere = h.sous(4) != 0;
    let (sorte, taille) = match h.sous(tailles) {
        0 => (VOLUME, [32, 64, 16]),
        1 => (PLATE, [128, 128, 6]),
        2 | 3 => (PLATE, [512, 256, 1]),
        4 => (PLATE, [300, 172, 1]),
        5 => (PLATE, [16, 8, 1]),
        PETITES => (PLATE, [1024, 1024, 1]),
        _ => (PLATE, [256, 256, 1]),
    };
    let cote = taille[0].max(taille[1]).max(if sorte == VOLUME { taille[2] } else { 1 });
    mots(sorte, taille, if entiere { 32 - cote.leading_zeros() } else { 1 }, format, ordre)
}

/// Une texture du jeu : sa mémoire, à lui, et aucune copie sur la carte tant que personne ne la demande.
struct DuJeu(This);

impl DuJeu {
    fn neuve(desc: Mots, layout: u32) -> Self {
        let tas = [1u32, 0, 0, 1, 1];
        let iid = crate::object::guid(0x696442be, 0xa72e, 0x4059, [0xbc, 0x79, 0x5b, 0x5c, 0x98, 0x04, 0x0f, 0xad]);
        let (rien, mut faite) = (std::ptr::null(), std::ptr::null());
        let desc = (&raw const desc).cast();
        crate::resource::create_committed3(rien, tas.as_ptr().cast(), 0, desc, layout, rien.cast(), rien, 0, rien.cast(), &iid, &mut faite);
        assert!(!faite.is_null());
        Self(faite)
    }

    /// Une texture que le jeu a remplie d'octets au hasard, et l'a dit.
    fn remplie(desc: Mots, layout: u32, h: &mut Hasard) -> Self {
        let elle = Self::neuve(desc, layout);
        elle.ecrire(h, 2);
        elle
    }

    /// La méthode `n` de l'objet, comme le jeu la trouve.
    fn methode(&self, n: usize) -> *const () {
        // SAFETY: l'objet vit, et sa table a 32 places.
        unsafe { (*self.0).table().add(n).read() }
    }

    /// Le jeu ouvre la texture par un verrou de `mode` (1 : lire, 2 : écrire), y écrit partout, et la referme.
    fn ecrire(&self, h: &mut Hasard, mode: u8) {
        let desc = self.desc();
        let octets = crate::resource::texture_layout(&desc).map_or(0, |t| t.size as usize);
        // Le pointeur du jeu est au début d'un verrou à lui ; ici un verrou vide.
        let mut verrou = [0usize; 8];
        // SAFETY: les vraies méthodes de l'objet, avec leurs types ; la mémoire de la texture a `octets` octets, à l'essai seul.
        unsafe {
            let ouvrir: extern "system" fn(This, u32, *const c_void, *mut *mut u8) -> i32 = std::mem::transmute(self.methode(8));
            let fermer: extern "system" fn(This, u32, *const c_void) = std::mem::transmute(self.methode(9));
            assert_eq!(ouvrir(self.0, 0, std::ptr::null(), verrou.as_mut_ptr().cast()), 0);
            std::ptr::copy_nonoverlapping(h.octets(octets).as_ptr(), verrou[0] as *mut u8, octets);
            crate::texevents::unlocking(Some(mode));
            fermer(self.0, 0, std::ptr::null());
            crate::texevents::unlocking(None);
        }
    }

    fn desc(&self) -> ResourceDesc {
        crate::resource::texture_memory(self.0).expect("sa mémoire").1
    }

    /// Ce que la carte doit avoir, rangé selon `plan` : les octets du jeu, ou des zéros si le moteur ne sait pas les lire.
    fn voulus(&self, plan: &Plan) -> Vec<u8> {
        let (memoire, desc) = crate::resource::texture_memory(self.0).expect("sa mémoire");
        let mut voulus = vec![0; plan.octets];
        if let Some(rangee) = crate::resource::texture_layout(&desc) {
            let rangee = &rangee.planes[0].layout;
            // SAFETY: la mémoire de la texture, vivante, que personne n'écrit pendant ce temps.
            let octets = unsafe { std::slice::from_raw_parts(memoire, rangee.size as usize) };
            assert!(crate::texture::detile_into(rangee, octets, voulus.as_mut_ptr(), &plan.parts));
        }
        voulus
    }
}

impl Drop for DuJeu {
    fn drop(&mut self) {
        // SAFETY: la méthode du jeu qui lâche l'objet, dont c'est la seule référence.
        unsafe {
            let lacher: extern "system" fn(This) -> u32 = std::mem::transmute(self.methode(2));
            assert_eq!(lacher(self.0), 0);
        }
    }
}

// ----- Ses octets sur une carte -----

/// Où vont les images d'une texture (tous ses niveaux, toutes ses tranches) dans un tampon.
struct Plan {
    parts: Vec<Part>,
    /// Les octets d'une rangée de chacune, sans le bourrage qui la suit.
    rangees: Vec<usize>,
    octets: usize,
}

impl Plan {
    fn de(device: &ID3D12Device, texture: &ID3D12Resource) -> Self {
        // SAFETY: une question simple.
        let desc = unsafe { texture.GetDesc() };
        let niveaux = u32::from(desc.MipLevels);
        let volume = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D;
        let images = niveaux * if volume { 1 } else { u32::from(desc.DepthOrArraySize) };
        let n = images as usize;
        let (mut places, mut rangs, mut longueurs) = (vec![Default::default(); n], vec![0; n], vec![0; n]);
        // SAFETY: trois tableaux d'autant d'images.
        unsafe {
            device.GetCopyableFootprints(
                &desc,
                0,
                images,
                0,
                Some(places.as_mut_ptr()),
                Some(rangs.as_mut_ptr()),
                Some(longueurs.as_mut_ptr()),
                None,
            );
        }
        let parts: Vec<Part> = (0..images)
            .zip(places.into_iter().zip(rangs))
            .map(|(i, (footprint, rows))| Part { mip: i % niveaux, slice: i / niveaux, footprint, rows })
            .collect();
        let fin = |p: &Part| {
            let f = p.footprint.Footprint;
            p.footprint.Offset as usize + (f.RowPitch * p.rows * f.Depth) as usize
        };
        let octets = parts.iter().map(fin).max().unwrap();
        Self { parts, rangees: longueurs.into_iter().map(|l: u64| l as usize).collect(), octets }
    }

    /// Où est chaque rangée : son début, et ses octets.
    fn chaque(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.parts.iter().zip(&self.rangees).flat_map(|(p, &octets)| {
            let f = p.footprint.Footprint;
            (0..(p.rows * f.Depth) as usize).map(move |r| (p.footprint.Offset as usize + r * f.RowPitch as usize, octets))
        })
    }

    fn utiles(&self) -> usize {
        self.chaque().map(|(_, octets)| octets).sum()
    }

    /// Combien d'octets de l'un ne sont pas ceux de l'autre.
    fn faux(&self, lus: &[u8], voulus: &[u8]) -> usize {
        self.chaque()
            .map(|(ici, octets)| (&lus[ici..ici + octets], &voulus[ici..ici + octets]))
            .filter(|(lus, voulus)| lus != voulus)
            .map(|(lus, voulus)| lus.iter().zip(voulus).filter(|(a, b)| a != b).count())
            .sum()
    }
}

/// Pas une disposition : une texture diffusée, née dans un ancien état (`D3D12_RESOURCE_STATE_COMMON`), que [`copier`] entoure
/// des anciennes attentes. Sans elles, elle resterait la destination de sa première copie sur la file graphique.
const ANCIENNE: u32 = u32::MAX;

/// Toute la `texture`, au repos dans `layout`, vers le `tampon` à partir d'`ici`, ou l'inverse (`monter`), avec les attentes que
/// la couche met autour des siennes.
fn copier(
    liste: &ID3D12GraphicsCommandList,
    (texture, layout): (&ID3D12Resource, u32),
    plan: &Plan,
    (tampon, ici): (&ID3D12Resource, usize),
    monter: bool,
) {
    let acces = if monter { ACCESS_COPY_DEST } else { ACCESS_COPY_SOURCE };
    let ancien = if monter { D3D12_RESOURCE_STATE_COPY_DEST } else { D3D12_RESOURCE_STATE_COPY_SOURCE };
    let autour =
        if layout == ANCIENNE || holds(layout, acces) { Vec::new() } else { around(texture, WHOLE, layout, acces).to_vec() };
    if layout == ANCIENNE {
        // SAFETY: une liste ouverte ; la texture vit jusqu'à la fin de l'essai.
        unsafe { liste.ResourceBarrier(&[crate::host::transition(texture, D3D12_RESOURCE_STATE_COMMON, ancien)]) };
    }
    record_textures(liste, &autour[..autour.len() / 2]);
    for (i, part) in (0u32..).zip(&plan.parts) {
        let mut place = part.footprint;
        place.Offset += ici as u64;
        // SAFETY: une liste ouverte ; l'appel ne garde pas ces références, et l'essai tient les deux jusqu'à la fin.
        unsafe {
            let image = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: i },
            };
            let octets = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(tampon),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: place },
            };
            let (vers, de) = if monter { (&image, &octets) } else { (&octets, &image) };
            liste.CopyTextureRegion(vers, 0, 0, 0, de, None);
        }
    }
    record_textures(liste, &autour[autour.len() / 2..]);
    if layout == ANCIENNE {
        // SAFETY: comme l'aller.
        unsafe { liste.ResourceBarrier(&[crate::host::transition(texture, ancien, D3D12_RESOURCE_STATE_COMMON)]) };
    }
}

// ----- La carte logicielle -----

// Les portes de l'outil des tas (`d3d12ma/shim.cpp`), que [`crate::texheap`] ouvre pour celui du moteur ; ici, pour celui d'un essai.
unsafe extern "C" {
    fn larp_d3d12ma_create(device: *mut c_void, adapter: *mut c_void, block: u64, flags: u32, heaps: *mut *mut c_void) -> HRESULT;
    fn larp_d3d12ma_texture(
        heaps: *mut c_void,
        device: *mut c_void,
        desc: *const D3D12_RESOURCE_DESC,
        state: i32,
        grow: i32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
        how: *mut u32,
        saved: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_texture_in_layout(
        heaps: *mut c_void,
        device10: *mut c_void,
        desc: *const D3D12_RESOURCE_DESC,
        layout: u32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_bytes(heaps: *mut c_void, all: *mut u64, taken: *mut u64);
    fn larp_d3d12ma_blocks(heaps: *mut c_void, count: *mut u64, bytes: *mut u64);
    fn larp_d3d12ma_where(heaps: *mut c_void, texture: *mut c_void, heap: *mut u64, taken: *mut u64, size: *mut u64);
    fn larp_d3d12ma_sparse(heaps: *mut c_void, most: u64, sparse: *mut u64, cap: u64, count: *mut u64, free: *mut u64);
    fn larp_d3d12ma_hold_making(heaps: *mut c_void, count: i32);
}

/// La taille des tas des essais.
const BLOC: u64 = 8 << 20;

/// Une carte logicielle (ni la vraie carte, ni son pilote), sa file, et un outil des tas à elle, gardé jusqu'à la fin comme
/// celui du moteur.
struct Carte {
    device: ID3D12Device,
    device10: ID3D12Device10,
    file: ID3D12CommandQueue,
    fini: ID3D12Fence,
    envois: Cell<u64>,
    outil: *mut c_void,
}

impl Carte {
    fn logicielle(bloc: u64) -> Self {
        // SAFETY: des créations simples ; l'outil est fait pour cette carte.
        unsafe {
            let usine = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let carte: IDXGIAdapter = usine.EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&carte, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let mut outil = std::ptr::null_mut();
            // Avec les réponses gardées et la recherche étroite, comme en jeu.
            larp_d3d12ma_create(device.as_raw(), carte.as_raw(), bloc, 3, &mut outil).unwrap();
            let file = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
            Self {
                device10: device.cast().unwrap(),
                file: device.CreateCommandQueue(&file).unwrap(),
                fini: device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap(),
                envois: Cell::new(0),
                outil,
                device,
            }
        }
    }

    /// Une texture diffusée, comme le moteur les range : un tas se fait pour elle s'il n'y a pas de place.
    fn diffusee(&self, desc: &D3D12_RESOURCE_DESC) -> ID3D12Resource {
        let (mut texture, mut octets, mut comment, mut gagnes) = (std::ptr::null_mut(), 0, 0, 0);
        let (outil, device) = (self.outil, self.device.as_raw());
        // SAFETY: la carte et son outil ; ce que l'appel rend est à nous.
        unsafe {
            larp_d3d12ma_texture(outil, device, desc, D3D12_RESOURCE_STATE_COMMON.0, 1, &mut texture, &mut octets, &mut comment, &mut gagnes)
                .unwrap();
            ID3D12Resource::from_raw(texture)
        }
    }

    /// Ce que fait [`crate::texheap::texture_in_layout`].
    fn placer(&self, desc: &D3D12_RESOURCE_DESC, layout: u32) -> windows::core::Result<(ID3D12Resource, u64)> {
        let (mut texture, mut octets) = (std::ptr::null_mut(), 0);
        // SAFETY: comme `diffusee`.
        unsafe {
            larp_d3d12ma_texture_in_layout(self.outil, self.device10.as_raw(), desc, layout, &mut texture, &mut octets).ok()?;
            Ok((ID3D12Resource::from_raw(texture), octets))
        }
    }

    /// Une texture à part, comme celles que le moteur fait aujourd'hui.
    fn a_part(&self, desc: &D3D12_RESOURCE_DESC, layout: u32) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC1 {
            Dimension: desc.Dimension,
            Alignment: desc.Alignment,
            Width: desc.Width,
            Height: desc.Height,
            DepthOrArraySize: desc.DepthOrArraySize,
            MipLevels: desc.MipLevels,
            Format: desc.Format,
            SampleDesc: desc.SampleDesc,
            Layout: desc.Layout,
            Flags: desc.Flags,
            ..Default::default()
        };
        let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let (layout, mut faite) = (D3D12_BARRIER_LAYOUT(layout as i32), None);
        // SAFETY: une création simple.
        unsafe {
            self.device10
                .CreateCommittedResource3(
                    &tas,
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    layout,
                    None,
                    None::<&ID3D12ProtectedResourceSession>,
                    None,
                    &mut faite,
                )
                .unwrap();
        }
        faite.unwrap()
    }

    /// Combien de tas il y a, et les octets des places prises.
    fn tas(&self) -> (u64, u64) {
        let [mut combien, mut octets, mut tous, mut pris] = [0; 4];
        // SAFETY: l'outil vit ; les réponses vont dans nos nombres.
        unsafe {
            larp_d3d12ma_blocks(self.outil, &mut combien, &mut octets);
            larp_d3d12ma_bytes(self.outil, &mut tous, &mut pris);
        }
        (combien, pris)
    }

    /// Le tas où est `texture`.
    fn ou(&self, texture: &ID3D12Resource) -> u64 {
        let [mut tas, mut pris, mut taille] = [0; 3];
        // SAFETY: comme `tas`.
        unsafe { larp_d3d12ma_where(self.outil, texture.as_raw(), &mut tas, &mut pris, &mut taille) };
        tas
    }

    /// Les tas à moitié vides que le tassement viderait.
    fn a_vider(&self) -> Vec<u64> {
        let (mut tas, mut combien, mut libre) = (vec![0; 8], 0, 0);
        // SAFETY: comme `tas` ; la liste a huit places.
        unsafe { larp_d3d12ma_sparse(self.outil, 500, tas.as_mut_ptr(), 8, &mut combien, &mut libre) };
        tas.truncate(combien as usize);
        tas
    }

    fn tampon(&self, sorte: D3D12_HEAP_TYPE, octets: usize) -> (ID3D12Resource, *mut u8) {
        let etat = if sorte == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
        let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets as u64) };
        let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
        let (mut fait, mut vue): (Option<ID3D12Resource>, _) = (None, std::ptr::null_mut());
        // SAFETY: une création simple ; ouvert jusqu'à la fin du tampon.
        unsafe {
            self.device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap();
            let fait = fait.unwrap();
            fait.Map(0, None, Some(&mut vue)).unwrap();
            (fait, vue.cast())
        }
    }

    /// Une liste, envoyée et finie.
    fn envoyer(&self, dedans: impl FnOnce(&ID3D12GraphicsCommandList)) {
        let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
        self.envois.set(self.envois.get() + 1);
        // SAFETY: la carte a fini avant que la liste et sa mémoire s'en aillent.
        unsafe {
            let memoire: ID3D12CommandAllocator = self.device.CreateCommandAllocator(sorte).unwrap();
            let liste: ID3D12GraphicsCommandList = self.device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            dedans(&liste);
            liste.Close().unwrap();
            self.file.ExecuteCommandLists(&[Some(liste.cast().unwrap())]);
            self.file.Signal(&self.fini, self.envois.get()).unwrap();
            self.fini.SetEventOnCompletion(self.envois.get(), Default::default()).unwrap();
            assert_eq!(self.fini.GetCompletedValue(), self.envois.get());
        }
    }

    fn remplir(&self, texture: &ID3D12Resource, layout: u32, plan: &Plan, octets: &[u8]) {
        let (tampon, vue) = self.tampon(D3D12_HEAP_TYPE_UPLOAD, plan.octets);
        // SAFETY: le tampon a la place de tout le plan.
        unsafe { std::ptr::copy_nonoverlapping(octets.as_ptr(), vue, plan.octets) };
        self.envoyer(|liste| copier(liste, (texture, layout), plan, (&tampon, 0), true));
    }

    fn lire(&self, texture: &ID3D12Resource, layout: u32, plan: &Plan) -> Vec<u8> {
        let (tampon, vue) = self.tampon(D3D12_HEAP_TYPE_READBACK, plan.octets);
        self.envoyer(|liste| copier(liste, (texture, layout), plan, (&tampon, 0), false));
        // SAFETY: ce que la carte a fini d'écrire.
        unsafe { std::slice::from_raw_parts(vue, plan.octets) }.to_vec()
    }
}

fn plate(cote: u32, format: DXGI_FORMAT) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: cote.into(),
        Height: cote,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    }
}

// ----- Les décisions -----

/// Ce qui se sait sans la carte : dite remplie en entier par le jeu, et rien d'autre.
#[test]
fn seule_une_texture_dite_remplie_s_y_prete() {
    let mut h = Hasard(1);
    let desc = mots(PLATE, [64, 64, 1], 7, 98, CARRES);
    let elle = DuJeu::neuve(desc, LAYOUT_COMMON);
    let prete = |t: &DuJeu| s_y_prete(t.0, &[], false);
    // Neuve, puis lue par le jeu : il n'a rien dit.
    assert_eq!(prete(&elle), Err(Refus::PasRemplie));
    elle.ecrire(&mut h, 1);
    assert_eq!(prete(&elle), Err(Refus::PasRemplie));
    elle.ecrire(&mut h, 2);
    assert_eq!(prete(&elle), Ok(()));
    assert_eq!(s_y_prete(elle.0, &[99], false), Err(Refus::Convertible));
    assert_eq!(s_y_prete(elle.0, &[], true), Err(Refus::Partagee));
    // La carte y a écrit : la mémoire du jeu ne dit plus ce qu'elle contient.
    crate::texture::host_written(elle.0);
    assert_eq!(prete(&elle), Err(Refus::PasRemplie));
    // Une autre texture n'hérite de rien ; et l'ordre des octets doit être de ceux qu'un remplissage sait lire.
    assert_eq!(prete(&DuJeu::neuve(desc, LAYOUT_COMMON)), Err(Refus::PasRemplie));
    let melee = mots(PLATE, [64, 64, 1], 1, 28, 0x11b);
    assert_eq!(prete(&DuJeu::remplie(melee, LAYOUT_COMMON, &mut h)), Err(Refus::PasRemplie));
}

/// Sans demande, tout est comme avant : même la texture la plus prête se fait à part, sans rien demander ni compter.
#[test]
fn coupe_c_est_le_chemin_d_avant() {
    assert!(!allume(Essai::Textures));
    let elle = DuJeu::remplie(mots(PLATE, [64, 64, 1], 7, 98, CARRES), LAYOUT_COMMON, &mut Hasard(2));
    assert_eq!(s_y_prete(elle.0, &[], false), Ok(()));
    assert!(rangee(elle.0, &elle.desc(), &[], LAYOUT_COMMON, 0).is_none());
    let r = releve();
    assert_eq!((r.rangees, r.octets, r.refus, r.rangement(1.0)), (0, 0, [0; REFUS], None));
    drop(r);
    let rien: Option<u32> = None;
    assert_eq!(montrer(rien, |_| -> Option<u32> { unreachable!("rien n'est rangé") }, || Some(7)), Some(7));
    assert_eq!(montrer(rien, |_| -> Option<u32> { unreachable!("rien n'est rangé") }, || None), None);
}

/// Ce que ces tas ne prennent pas, et ce qu'on n'attend pas.
#[test]
fn chaque_refus_dit_pourquoi() {
    let carte = Carte::logicielle(BLOC);
    let tenter = |desc: &D3D12_RESOURCE_DESC| tailler(&carte.device, desc, |d| carte.placer(d, LAYOUT_COMMON)).map(|(_, octets)| octets);
    let petite = plate(64, DXGI_FORMAT_BC7_UNORM);
    assert_eq!(tenter(&petite), Err(Refus::SansPlace));
    assert_eq!(carte.tas(), (0, 0), "aucun tas n'est fait pour elle");
    let _diffusee = carte.diffusee(&petite);
    assert!(tenter(&petite).is_ok());
    // Un autre fil fait un tas : l'outil garde son verrou tout ce temps, donc on n'y va pas.
    // SAFETY: l'outil de cet essai.
    unsafe { larp_d3d12ma_hold_making(carte.outil, 1) };
    assert_eq!(tenter(&petite), Err(Refus::Occupee));
    // SAFETY: comme ci-dessus.
    unsafe { larp_d3d12ma_hold_making(carte.outil, -1) };
    assert!(tenter(&petite).is_ok());
    for format in [DXGI_FORMAT_BC7_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16_TYPELESS] {
        assert_eq!(plans(&carte.device, format), 1);
    }
    // Profondeur et gabarit, sur 24 et 8 bits puis 32 et 8 : le remplissage n'en couvrirait que la moitié.
    for format in [44, 19] {
        assert_eq!(plans(&carte.device, DXGI_FORMAT(format)), 2);
        assert_eq!(tenter(&plate(64, DXGI_FORMAT(format))), Err(Refus::DeuxPlans));
    }
    // Ce que la carte écrit, et ce qu'elle lit autrement.
    let blanche = plate(64, DXGI_FORMAT_R8G8B8A8_UNORM);
    let ecrites = [D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS];
    for flags in ecrites {
        assert_eq!(tenter(&D3D12_RESOURCE_DESC { Flags: flags, ..blanche }), Err(Refus::Autre));
    }
    let quatre = DXGI_SAMPLE_DESC { Count: 4, Quality: 0 };
    assert_eq!(tenter(&D3D12_RESOURCE_DESC { SampleDesc: quatre, ..blanche }), Err(Refus::Autre));
    // Plus qu'un tas entier ; et, avec de grands tas, plus de 16 Mio (4096 x 4096 en BC7 : 16 tout juste, 21 avec ses niveaux).
    assert_eq!(tenter(&plate(4096, DXGI_FORMAT_BC7_UNORM)), Err(Refus::TropGrosse));
    let carte = Carte::logicielle(4 * BLOC);
    let tenter = |desc: &D3D12_RESOURCE_DESC| tailler(&carte.device, desc, |d| carte.placer(d, LAYOUT_COMMON)).map(|(_, octets)| octets);
    let grosse = plate(4096, DXGI_FORMAT_BC7_UNORM);
    assert_eq!(tenter(&grosse), Err(Refus::SansPlace));
    assert_eq!(tenter(&D3D12_RESOURCE_DESC { MipLevels: 13, ..grosse }), Err(Refus::TropGrosse));
    assert_eq!(carte.tas(), (0, 0));
}

// ----- Les places, sur la carte logicielle -----

/// Celles du jeu prennent la place libre, sans jamais faire de tas. Une texture lâchée rend la sienne ; la suivante y trouve les
/// octets d'avant, et seul son remplissage les efface. Une texture à part, elle, arrive à zéro.
fn des_octets_d_avant(carte: &Carte) {
    let desc = plate(256, DXGI_FORMAT_R8G8B8A8_UNORM);
    let mut textures = vec![(carte.diffusee(&desc), ANCIENNE)];
    let octets = carte.tas().1;
    for layout in [LAYOUT_COMMON, made_in(LUE_PAR_LE_JEU, false)].into_iter().cycle() {
        match carte.placer(&desc, layout) {
            Ok((texture, ici)) => {
                assert_eq!(ici, octets);
                textures.push((texture, layout));
            }
            Err(e) => {
                assert_eq!(pourquoi(e.code()), Refus::SansPlace);
                break;
            }
        }
    }
    assert_eq!((textures.len() as u64, carte.tas()), (BLOC / octets, (1, BLOC)));
    let plan = Plan::de(&carte.device, &textures[0].0);
    let mut h = Hasard(3);
    let mut contenus: Vec<Vec<u8>> = textures.iter().map(|_| h.octets(plan.octets)).collect();
    textures.iter().zip(&contenus).for_each(|((t, layout), octets)| carte.remplir(t, *layout, &plan, octets));
    let faux = |(t, layout): &(ID3D12Resource, u32), voulus: &[u8]| plan.faux(&carte.lire(t, *layout, &plan), voulus);
    let tous_justes = |textures: &[(ID3D12Resource, u32)], contenus: &[Vec<u8>]| {
        textures.iter().zip(contenus).enumerate().for_each(|(n, (t, voulus))| assert_eq!(faux(t, voulus), 0, "la texture {n}"));
    };
    tous_justes(&textures, &contenus);
    // La onzième s'en va : la seule place libre est la sienne.
    let ((lachee, layout), vieux) = (textures.remove(10), contenus.remove(10));
    drop(lachee);
    assert_eq!(carte.tas(), (1, BLOC - octets));
    let neuve = (carte.placer(&desc, layout).unwrap().0, layout);
    assert_eq!(carte.tas(), (1, BLOC));
    // La contre-épreuve : sans son remplissage, elle montre l'autre.
    let neufs = h.octets(plan.octets);
    assert_eq!(faux(&neuve, &vieux), 0, "sa place garde les octets d'avant");
    assert!(faux(&neuve, &neufs) > plan.utiles() * 9 / 10);
    carte.remplir(&neuve.0, layout, &plan, &neufs);
    assert_eq!(faux(&neuve, &neufs), 0);
    tous_justes(&textures, &contenus);
    let a_part = (carte.a_part(&desc, layout), layout);
    assert_eq!(faux(&a_part, &vec![0; plan.octets]), 0, "une texture à part arrive à zéro");
    assert_eq!(carte.tas(), (1, BLOC));
    drop((textures, neuve));
    assert_eq!(carte.tas().1, 0, "toutes les places reviennent");
}

#[test]
fn une_place_garde_les_octets_d_avant() {
    des_octets_d_avant(&Carte::logicielle(BLOC));
}

/// Des textures du jeu de toutes les formes, de leur mémoire jusqu'à leur place, où d'autres ont vécu : chacune a ses octets. Et
/// une sur trois, dont le remplissage ne part pas, est refaite à part : elle est à zéro, et sa place revient aussitôt.
fn des_textures_du_jeu(carte: &Carte, combien: usize) {
    let mut h = Hasard(4);
    // De quoi avoir un tas de chaque sorte où elles vont : jusqu'à 128 Kio, 1 Mio et 4 Mio.
    let _tas = [(64, DXGI_FORMAT_BC7_UNORM), (512, DXGI_FORMAT_BC7_UNORM), (1024, DXGI_FORMAT_R8G8_UNORM)]
        .map(|(cote, format)| carte.diffusee(&plate(cote, format)));
    let tas = carte.tas().0;
    let mut vivantes: VecDeque<(ID3D12Resource, u32, Plan, Vec<u8>)> = VecDeque::new();
    let mut relus = 0;
    let mut relire = |(texture, layout, plan, voulus): (ID3D12Resource, u32, Plan, Vec<u8>)| {
        assert_eq!(plan.faux(&carte.lire(&texture, layout, &plan), &voulus), 0);
        relus += plan.utiles();
    };
    for n in 0..combien {
        let du_jeu = if n % 2 == 0 { LAYOUT_COMMON } else { LUE_PAR_LE_JEU };
        let (mots, layout) = (forme(&mut h, PETITES), made_in(du_jeu, false));
        let elle = DuJeu::remplie(mots, du_jeu, &mut h);
        assert_eq!(s_y_prete(elle.0, &[], false), Ok(()), "{mots:x?}");
        let desc = crate::resource::host_desc_of(&elle.desc());
        let (texture, octets) = tailler(&carte.device, &desc, |d| carte.placer(d, layout)).unwrap_or_else(|r| panic!("{r:?} : {mots:x?}"));
        let plan = Plan::de(&carte.device, &texture);
        let (pris, refaites) = (carte.tas().1, releve().refaites);
        if n % 3 == 2 {
            let refaite = montrer(Some(texture), |_| None, || Some(carte.a_part(&desc, layout))).unwrap();
            assert_eq!((carte.tas().1, releve().refaites), (pris - octets, refaites + 1));
            assert_eq!(plan.faux(&carte.lire(&refaite, layout, &plan), &vec![0; plan.octets]), 0, "{mots:x?}");
            continue;
        }
        let voulus = elle.voulus(&plan);
        assert!(plan.faux(&voulus, &vec![0; plan.octets]) > plan.utiles() * 9 / 10, "les octets du jeu, au hasard : {mots:x?}");
        let finir = |t: ID3D12Resource| {
            carte.remplir(&t, layout, &plan, &voulus);
            Some(t)
        };
        let montree = montrer(Some(texture), finir, || panic!("elle est rangée")).unwrap();
        assert_eq!((carte.tas().1, releve().refaites), (pris, refaites));
        vivantes.push_back((montree, layout, plan, voulus));
        // La plus vieille est relue puis lâchée ; les autres vivent à côté des neuves.
        if vivantes.len() > 6 {
            relire(vivantes.pop_front().unwrap());
        }
    }
    vivantes.into_iter().for_each(&mut relire);
    println!("{combien} textures, dont {} refaites à part ; {} Kio relus", combien / 3, relus >> 10);
    assert_eq!(carte.tas().0, tas, "aucun tas n'est fait pour elles");
}

#[test]
fn une_texture_du_jeu_a_ses_octets_ou_est_refaite() {
    des_textures_du_jeu(&Carte::logicielle(BLOC), 60);
}

/// Le tassement vide les tas creux pour les rendre ; un tas où une texture du jeu reste ne se rendrait pas : il le laisse.
#[test]
fn le_tassement_laisse_un_tas_qu_elle_tient() {
    let carte = Carte::logicielle(BLOC);
    let desc = plate(256, DXGI_FORMAT_R8G8B8A8_UNORM);
    let mut diffusees = vec![carte.diffusee(&desc)];
    while carte.tas().0 < 2 {
        diffusees.push(carte.diffusee(&desc));
    }
    // Le premier tas est plein : elle va dans l'autre, presque vide.
    let creux = carte.ou(diffusees.last().unwrap());
    let (elle, _) = carte.placer(&desc, LAYOUT_COMMON).unwrap();
    assert_eq!(carte.ou(&elle), creux);
    // De la place dans le premier : le tassement pourrait y mettre ce qui est dans l'autre.
    diffusees.drain(3..5);
    assert_eq!(carte.a_vider(), Vec::<u64>::new());
    drop(elle);
    assert_eq!(carte.a_vider(), [creux]);
}

/// Des tas comme en jeu, pleins de trous : des textures diffusées de chaque sorte, deux grands tas de `bloc` octets de chacune,
/// faites par `diffusee`, dont quelques-unes restent. Chaque trou a la place de la plus grosse de sa sorte : 128 Kio, 1 Mio,
/// 4 Mio, 16 Mio.
fn des_tas(bloc: impl Fn() -> u64, diffusee: impl Fn(&D3D12_RESOURCE_DESC) -> ID3D12Resource) -> Vec<ID3D12Resource> {
    let mut toutes = Vec::new();
    // Le côté en BC7, un octet par point ; la part d'un grand tas que font ceux de sa sorte ; une sur combien reste.
    for (cote, part, reste) in [(128u32, 4, 16), (1024, 2, 4), (2048, 2, 4), (4096, 1, 4)] {
        let faire = || diffusee(&plate(cote, DXGI_FORMAT_BC7_UNORM));
        // (La première fait l'outil du moteur, qui choisit la taille des tas.)
        let mut sorte = vec![faire()];
        let combien = 2 * bloc() / part / u64::from(cote * cote);
        sorte.extend((1..combien).map(|_| faire()));
        toutes.extend(sorte.into_iter().step_by(reste));
    }
    toutes
}

/// Les essais de vraie carte tirent leurs textures au hasard : leurs tas ont un trou pour chacune.
#[test]
fn chaque_forme_a_un_trou() {
    const GRAND: u64 = 2 * BLOC;
    let carte = Carte::logicielle(GRAND);
    let _tas = des_tas(|| GRAND, |desc| carte.diffusee(desc));
    let avant = carte.tas();
    let mut h = Hasard(5);
    for _ in 0..600 {
        let mots = forme(&mut h, TAILLES);
        let desc = crate::resource::host_desc_of(&DuJeu::neuve(mots, LAYOUT_COMMON).desc());
        let placee = tailler(&carte.device, &desc, |d| carte.placer(d, LAYOUT_COMMON));
        assert!(placee.is_ok(), "{placee:?} : {mots:?}");
    }
    // Aucun tas de plus ; l'outil a pu en rendre un resté vide.
    let apres = carte.tas();
    assert!(apres.0 <= avant.0 && apres.1 == avant.1, "{avant:?} puis {apres:?}");
}

/// Quand un remplissage ne peut pas partir, le moteur le dit : c'est ce qui fait refaire la texture à part.
#[test]
fn un_remplissage_qui_ne_part_pas_se_dit() {
    let carte = Carte::logicielle(BLOC);
    let mut h = Hasard(8);
    let part = |elle: &DuJeu| {
        let texture = carte.a_part(&crate::resource::host_desc_of(&elle.desc()), LAYOUT_COMMON);
        crate::texevents::object_made(elle.0, &Arc::new(HostTexture::own(texture, 0)))
    };
    let desc = mots(PLATE, [64, 64, 1], 7, 98, CARRES);
    assert!(!part(&DuJeu::neuve(desc, LAYOUT_COMMON)), "le jeu n'a rien dit");
    let ecrite = DuJeu::remplie(desc, LAYOUT_COMMON, &mut h);
    crate::texture::host_written(ecrite.0);
    assert!(!part(&ecrite), "la carte y a écrit");
    // D'un ordre que le moteur ne sait pas lire : rien ne le dit avant.
    let mut inconnue = desc;
    inconnue.0[11] = INCONNUE;
    let inconnue = DuJeu::remplie(inconnue, LAYOUT_COMMON, &mut h);
    assert_eq!(s_y_prete(inconnue.0, &[], false), Ok(()));
    assert!(!part(&inconnue));
}

/// La vérification de Direct3D n'a rien à redire à ces places, à leurs dispositions ni à leurs attentes, sur la carte logicielle.
#[test]
#[ignore = "HNH : seul dans son programme, que la vérification de Direct3D prend en entier"]
fn direct3d_ne_trouve_rien_a_redire() {
    // SAFETY: la couche de vérification, demandée avant toute carte.
    unsafe {
        let mut couche: Option<ID3D12Debug> = None;
        D3D12GetDebugInterface(&mut couche).unwrap();
        let couche = couche.unwrap();
        couche.EnableDebugLayer();
        couche.cast::<ID3D12Debug1>().unwrap().SetEnableGPUBasedValidation(true);
    }
    let cartes = [Carte::logicielle(BLOC), Carte::logicielle(BLOC)];
    for carte in &cartes {
        let messages: ID3D12InfoQueue = carte.device.cast().unwrap();
        // SAFETY: un réglage simple ; sans lui, les messages après le millième se perdent.
        unsafe { messages.SetMessageCountLimit(u64::MAX).unwrap() };
    }
    des_octets_d_avant(&cartes[0]);
    des_textures_du_jeu(&cartes[1], 30);
    let mut graves = 0;
    for carte in &cartes {
        let messages: ID3D12InfoQueue = carte.device.cast().unwrap();
        // SAFETY: chaque message est lu dans une mémoire de sa taille.
        unsafe {
            for i in 0..messages.GetNumStoredMessages() {
                let mut octets = 0;
                messages.GetMessage(i, None, &mut octets).unwrap();
                let mut place = vec![0u64; octets.div_ceil(8)];
                let m = place.as_mut_ptr().cast::<D3D12_MESSAGE>();
                messages.GetMessage(i, Some(m), &mut octets).unwrap();
                let texte = std::slice::from_raw_parts((*m).pDescription, (*m).DescriptionByteLength.saturating_sub(1));
                if [D3D12_MESSAGE_SEVERITY_CORRUPTION, D3D12_MESSAGE_SEVERITY_ERROR].contains(&(*m).Severity) {
                    graves += 1;
                }
                if (*m).Severity != D3D12_MESSAGE_SEVERITY_INFO {
                    println!("{:?} : {}", (*m).Severity, String::from_utf8_lossy(texte));
                }
            }
            // Direct3D rend la même carte logicielle aux deux : ce qui est lu ne se relit pas.
            messages.ClearStoredMessages();
        }
    }
    assert_eq!(graves, 0);
}

// ----- La vraie carte -----

/// Ceux du moteur, percés de trous ([`des_tas`]).
fn des_tas_du_moteur(host: &Host) -> Vec<ID3D12Resource> {
    let diffusee = |desc: &D3D12_RESOURCE_DESC| crate::texheap::texture(host, desc, D3D12_RESOURCE_STATE_COMMON).expect("une texture diffusée").0;
    des_tas(crate::texheap::block, diffusee)
}

/// Un tampon où la carte écrit ce que l'essai relit, ouvert.
fn de_quoi_relire(host: &Host, octets: u64) -> (ID3D12Resource, usize) {
    let relue = host.read_back_buffer(Pool::ReadBack, octets).expect("de quoi relire");
    let mut vue = std::ptr::null_mut();
    // SAFETY: gardé ouvert jusqu'à la fin de l'essai.
    unsafe { relue.Map(0, None, Some(&mut vue)).unwrap() };
    (relue, vue as usize)
}

/// Attend que la carte ait fini `envoi`.
fn attendre(envoi: u64) {
    let depuis = Instant::now();
    while crate::host::finished() < envoi {
        assert!(depuis.elapsed() < Duration::from_secs(20), "la carte ne finit pas");
        std::thread::yield_now();
    }
}

/// Attend que `vrai` le soit, dix secondes au plus.
fn attendre_que(quoi: &str, vrai: impl Fn() -> bool) {
    let depuis = Instant::now();
    while !vrai() {
        assert!(depuis.elapsed() < Duration::from_secs(10), "{quoi}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Une texture du jeu qui vit quelques images, et ce que la carte doit y lire.
struct Vivante {
    du_jeu: DuJeu,
    layout: u32,
    plan: Arc<Plan>,
    voulus: Arc<Vec<u8>>,
    fin: u64,
}

/// Ce que des images ont donné.
#[derive(Debug, Default)]
struct Bilan {
    textures: u64,
    rangees: u64,
    relues: u64,
    octets_relus: u64,
    faux: u64,
}

/// Des images, trois en vol, où des textures du jeu naissent, sont lues par la carte et meurent, par le vrai chemin : la copie
/// faite à la première demande, le remplissage de la couche devant les listes, la place rendue quand la carte a fini. Avec
/// `voler`, le remplissage n'arrive jamais. Une sur seize est d'un ordre que le moteur ne sait pas lire : des zéros.
fn des_images(host: &Host, images: u64, voler: bool) -> Bilan {
    const EN_VOL: u64 = 3;
    const RELUE: usize = 24 << 20;
    let (relue, vue) = de_quoi_relire(host, RELUE as u64 * EN_VOL);
    let mut h = Hasard(5);
    let mut bilan = Bilan::default();
    let mut en_vol: VecDeque<(u64, Vec<(usize, Arc<Plan>, Arc<Vec<u8>>)>)> = VecDeque::new();
    let mut vivantes: Vec<Vivante> = Vec::new();
    let debut = Instant::now();
    let relire = |bilan: &mut Bilan, (envoi, lues): (u64, Vec<(usize, Arc<Plan>, Arc<Vec<u8>>)>)| {
        attendre(envoi);
        for (ici, plan, voulus) in lues {
            // SAFETY: ce que la carte a fini d'y écrire.
            let lus = unsafe { std::slice::from_raw_parts((vue + ici) as *const u8, plan.octets) };
            bilan.relues += 1;
            bilan.octets_relus += plan.utiles() as u64;
            bilan.faux += plan.faux(lus, &voulus) as u64;
        }
    };
    for image in 0..images {
        // (Le programme d'essai n'est pas optimisé : le nombre d'images dépend du PC, pas ce qui est vérifié.)
        if debut.elapsed() > Duration::from_secs(40) {
            println!("quarante secondes : {image} images");
            break;
        }
        if en_vol.len() as u64 == EN_VOL {
            relire(&mut bilan, en_vol.pop_front().unwrap());
        }
        for _ in 0..8 {
            let mut mots = forme(&mut h, TAILLES);
            if bilan.textures % 16 == 15 {
                mots.0[11] = INCONNUE;
            }
            let layout_du_jeu = if h.sous(2) == 0 { LAYOUT_COMMON } else { LUE_PAR_LE_JEU };
            let du_jeu = DuJeu::remplie(mots, layout_du_jeu, &mut h);
            let copie = crate::resource::host_copy(du_jeu.0).expect("sa copie sur la carte");
            // Une vue d'elle s'écrit tout de suite.
            super::super::settle(&copie.texture);
            bilan.textures += 1;
            bilan.rangees += u64::from(crate::texheap::heap_of(&copie.texture).is_some());
            let plan = Arc::new(Plan::de(&host.device, &copie.texture));
            let voulus = Arc::new(du_jeu.voulus(&plan));
            let fin = image + u64::from(h.sous(6));
            vivantes.push(Vivante { du_jeu, layout: made_in(layout_du_jeu, false), plan, voulus, fin });
        }
        if voler {
            drop(crate::texevents::take_objects());
        }
        let liste = host.new_list().unwrap();
        let depart = (image % EN_VOL) as usize * RELUE;
        let (mut ici, mut lues) = (depart, Vec::new());
        // Toutes celles qui vivent, les neuves d'abord.
        for v in vivantes.iter().rev() {
            if ici + v.plan.octets > depart + RELUE {
                break;
            }
            let copie = crate::resource::host_copy(v.du_jeu.0).unwrap();
            copier(&liste.list, (&copie.texture, v.layout), &v.plan, (&relue, ici), false);
            lues.push((ici, v.plan.clone(), v.voulus.clone()));
            ici = (ici + v.plan.octets).next_multiple_of(512);
        }
        liste.note_gpu_work();
        liste.close();
        host.execute_late(vec![crate::list::Detached::of_test(liste)], vec![0], crate::queues::GRAPHICS, [0; 2]);
        en_vol.push_back((crate::host::started(), lues));
        // Le jeu lâche celles dont c'est la fin tout de suite, pendant que la carte les lit.
        vivantes.retain(|v| v.fin > image);
    }
    while let Some(vol) = en_vol.pop_front() {
        relire(&mut bilan, vol);
    }
    bilan
}

/// Des textures du jeu de toutes les formes, trois images en vol, dans des places qui ont déjà servi : la carte y lit toujours
/// les octets du jeu, sans qu'un tas soit fait ni qu'une vue attende. Puis les mêmes, à part : les mêmes octets.
#[test]
#[ignore = "une vraie carte, seul dans son programme"]
fn la_carte_lit_les_octets_du_jeu() {
    let host = host().expect("une carte");
    let _tas = des_tas_du_moteur(host);
    let combien = || crate::texheap::blocks().unwrap()[0];
    let attentes = || super::super::async_counts()[2];
    let [tas, pris] = crate::texheap::bytes().unwrap();
    let (avant, attendu) = (combien(), attentes());
    forcer(Essai::Textures, true);
    let bilan = des_images(host, 300, false);
    let r = std::mem::replace(&mut *releve(), Releve::vide());
    println!("rangées : {bilan:?} ; {}", r.rangement(1.0).unwrap());
    println!("{} Mio posés dans {} Mio libres de {avant} tas", r.octets >> 20, (tas - pris) >> 20);
    assert_eq!(bilan.faux, 0);
    assert!(r.octets > tas - pris, "plus d'octets que de place libre : des places ont forcément resservi");
    // Seul le manque de place en laisse à part, et c'est rare ; celles dont le remplissage ne peut pas partir sont refaites.
    let sans_place = r.refus[Refus::SansPlace as usize];
    assert_eq!(r.refus.iter().sum::<u64>(), sans_place);
    assert_eq!((r.rangees + sans_place, r.rangees - r.refaites), (bilan.textures, bilan.rangees));
    assert!(sans_place <= bilan.textures / 10 && (1..=bilan.textures / 16).contains(&r.refaites));
    assert!(combien() <= avant, "un tas est fait pour elles");
    // Seules celles qui sont à part ont pu attendre.
    println!("vues qui ont attendu : {}", attentes() - attendu);
    assert!(attentes() - attendu <= r.refaites + sans_place);
    attendre_que("des places ne reviennent pas", || crate::texheap::bytes().unwrap()[1] == pris);
    forcer(Essai::Textures, false);
    let a_part = des_images(host, 40, false);
    println!("à part : {a_part:?} ; vues qui ont attendu depuis le début : {}", attentes() - attendu);
    assert_eq!((a_part.rangees, a_part.faux), (0, 0));
    assert_eq!(releve().rangement(1.0), None);
}

/// La contre-épreuve : si leur remplissage n'arrive pas, la carte lit autre chose que les octets du jeu, et l'essai le voit.
#[test]
#[ignore = "une vraie carte, seul dans son programme"]
fn sans_le_remplissage_la_carte_lit_les_octets_d_avant() {
    let host = host().expect("une carte");
    let _tas = des_tas_du_moteur(host);
    forcer(Essai::Textures, true);
    // D'abord de vraies textures, pour que les places aient des octets.
    assert_eq!(des_images(host, 20, false).faux, 0);
    let bilan = des_images(host, 20, true);
    forcer(Essai::Textures, false);
    println!("remplissages volés : {bilan:?}");
    assert!(bilan.rangees > 0 && bilan.faux > bilan.octets_relus / 2);
}

/// Le jeu lâche une texture que la carte, retenue, n'a pas encore lue : sa place reste prise, les suivantes vont ailleurs, et la
/// carte lit les bons octets. Puis la place revient.
#[test]
#[ignore = "une vraie carte, seul dans son programme"]
fn une_place_ne_ressert_pas_avant_que_la_carte_ait_fini() {
    let host = host().expect("une carte");
    let _tas = des_tas_du_moteur(host);
    forcer(Essai::Textures, true);
    let mut h = Hasard(6);
    let pris = || crate::texheap::bytes().unwrap()[1];
    let avant = pris();
    let mut neuve = || {
        let elle = DuJeu::remplie(mots(PLATE, [512, 512, 1], 1, 98, CARRES), LAYOUT_COMMON, &mut h);
        let copie = crate::resource::host_copy(elle.0).unwrap();
        assert!(crate::texheap::heap_of(&copie.texture).is_some());
        (elle, copie)
    };
    let (elle, copie) = neuve();
    let une = pris() - avant;
    let plan = Plan::de(&host.device, &copie.texture);
    let voulus = elle.voulus(&plan);
    let (relue, vue) = de_quoi_relire(host, plan.octets as u64);
    let liste = host.new_list().unwrap();
    copier(&liste.list, (&copie.texture, LAYOUT_COMMON), &plan, (&relue, 0), false);
    liste.note_gpu_work();
    liste.close();
    let porte = crate::host::wait_test_support::QueueGate::new(host, crate::queues::GRAPHICS, Duration::from_secs(10));
    host.execute_late(vec![crate::list::Detached::of_test(liste)], vec![0], crate::queues::GRAPHICS, [0; 2]);
    let envoi = crate::host::started();
    drop((copie, elle));
    let suivantes: Vec<_> = (0..16).map(|_| neuve()).collect();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(pris(), avant + 17 * une, "la place d'une texture que la carte n'a pas lue est rendue");
    assert!(porte.is_closed() && crate::host::finished() < envoi, "la carte n'est plus retenue");
    drop(porte);
    attendre(envoi);
    // SAFETY: ce que la carte a fini d'y écrire.
    let lus = unsafe { std::slice::from_raw_parts(vue as *const u8, plan.octets) };
    assert_eq!(plan.faux(lus, &voulus), 0);
    attendre_que("sa place ne revient pas", || pris() == avant + 16 * une);
    drop((crate::texevents::take_objects(), suivantes));
    attendre_que("des places ne reviennent pas", || pris() == avant);
    forcer(Essai::Textures, false);
}

/// Arrête le fil qui fait arriver des textures, même si une vérification du banc rate.
struct Fini<'a>(&'a AtomicBool);

impl Drop for Fini<'_> {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
    }
}

/// Ce que coûte une texture neuve au fil qui la demande, puis à celui qui écrit une vue d'elle, à part puis rangée ; PC au
/// repos, puis pendant que d'autres textures arrivent. « Faite seule » : sans son remplissage ; à part, avec le peu de travail
/// de la couche autour, que le temps d'une texture rangée ne compte pas. (Un programme d'essai n'est pas optimisé : en jeu,
/// c'est plus court des deux côtés.)
#[test]
#[ignore = "banc : une vraie carte, PC au repos, seul dans son programme"]
fn banc_des_textures_neuves() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const FOIS: usize = 200;
    let host = host().expect("une carte");
    let _tas = des_tas_du_moteur(host);
    let mut h = Hasard(7);
    // SAFETY: le fil courant, sur un cœur rapide.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << 4) };
    let dire = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        format!("{:.1} ({:.1} ; {:.1})", v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1])
    };
    let mediane = |v: &[f64]| v[v.len() / 2];
    let mut plus_longues = Vec::new();
    println!("en microsecondes : médiane (99 sur 100 sous ; la plus longue)");
    for charge in [false, true] {
        let fini = AtomicBool::new(false);
        std::thread::scope(|s| {
            let _fini = Fini(&fini);
            if charge {
                // Comme le décor qui arrive : des textures de 5 Mio, sans cesse, huit gardées.
                s.spawn(|| {
                    let mut gardees: VecDeque<ID3D12Resource> = VecDeque::new();
                    let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
                    let desc = D3D12_RESOURCE_DESC { MipLevels: 0, ..plate(2048, DXGI_FORMAT_BC7_UNORM) };
                    while !fini.load(SeqCst) {
                        let mut faite: Option<ID3D12Resource> = None;
                        // SAFETY: une création simple.
                        unsafe {
                            host.device
                                .CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut faite)
                                .unwrap();
                        }
                        gardees.extend(faite);
                        if gardees.len() > 8 {
                            gardees.pop_front();
                        }
                    }
                });
            }
            for cote in [64u32, 256, 512, 1024, 2048] {
                let sorte = mots(PLATE, [cote, cote, 1], 32 - cote.leading_zeros(), 98, CARRES);
                // Pour chaque chemin : la copie faite et remplie, faite seule, la vue qui l'attend.
                let mut temps: [[Vec<f64>; 3]; 2] = Default::default();
                let attentes = || super::super::async_counts()[2];
                let mut attendues = [0; 2];
                let mut gardees: VecDeque<DuJeu> = VecDeque::new();
                for n in 0..3 * FOIS {
                    // À part et remplie, à part et vide, rangée et remplie.
                    let (chemin, vide) = (usize::from(n % 3 == 2), n % 3 == 1);
                    forcer(Essai::Textures, chemin == 1);
                    let elle = if vide { DuJeu::neuve(sorte, LAYOUT_COMMON) } else { DuJeu::remplie(sorte, LAYOUT_COMMON, &mut h) };
                    let (avant, depuis) = (releve().rangement, Instant::now());
                    let copie = crate::resource::host_copy(elle.0).unwrap();
                    temps[chemin][usize::from(vide)].push(depuis.elapsed().as_secs_f64() * 1e6);
                    if chemin == 1 {
                        temps[1][1].push((releve().rangement - avant).as_secs_f64() * 1e6);
                    }
                    assert_eq!(crate::texheap::heap_of(&copie.texture).is_some(), chemin == 1);
                    let (avant, depuis) = (attentes(), Instant::now());
                    super::super::settle(&copie.texture);
                    temps[chemin][2].push(depuis.elapsed().as_secs_f64() * 1e6);
                    attendues[chemin] += attentes() - avant;
                    // Le remplissage ne part pas : personne ne lira celle-ci.
                    drop((copie, crate::texevents::take_objects()));
                    gardees.push_back(elle);
                    if gardees.len() > 8 {
                        gardees.pop_front();
                    }
                }
                let r = std::mem::replace(&mut *releve(), Releve::vide());
                let [[a, seule_a, vue_a], [b, seule_b, vue_b]] = &mut temps;
                println!(
                    "{} {cote:>4} x {cote:<4} : faite seule, à part {} -> rangée {} ; avec son remplissage, à part {} -> rangée {} ; sa vue \
                     attend, à part {} ({} sur {}) -> rangée {} ({})",
                    if charge { "des textures arrivent," } else { "PC au repos,          " },
                    dire(seule_a),
                    dire(seule_b),
                    dire(a),
                    dire(b),
                    dire(vue_a),
                    attendues[0],
                    2 * FOIS,
                    dire(vue_b),
                    attendues[1],
                );
                assert_eq!((attendues[1], r.rangees as usize), (0, FOIS), "une texture rangée n'attend jamais");
                for (quoi, a_part, rangee) in [("faite seule", &*seule_a, &*seule_b), ("avec son remplissage", &*a, &*b)] {
                    if mediane(rangee) > mediane(a_part) {
                        plus_longues.push(format!("{cote} {quoi}{}", if charge { " quand des textures arrivent" } else { "" }));
                    }
                }
            }
        });
    }
    forcer(Essai::Textures, false);
    println!("plus longues à faire rangées qu'à part, en médiane (la règle n'en veut aucune) : {}", plus_longues.len());
    plus_longues.iter().for_each(|celle| println!("  {celle}"));
}
