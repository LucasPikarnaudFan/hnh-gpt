//! Banc HNH : ce que coûte à la carte chaque modèle de Ray Reconstruction de la bibliothèque du PC, sans le jeu.
//!
//! `nvngx_dlssd.dll` 310.9.16 connaît les préréglages A à F ; le moteur demande F (`LARP_RR_PRESET`). Un réseau de neurones
//! fait le même travail quoi qu'il y ait dans l'image : du bruit suffit pour son prix. Rien n'est dit ici de sa beauté.
//!
//! Seul, PC au repos, avec `LARP_DLSS_PATH` (le dossier de `nvngx_dlssd.dll`) et sans `HNH_SANS_CARTE` :
//! `larp_gpu-….exe --ignored --exact --nocapture dlss::hnh_rr_banc::banc_des_modeles_de_ray_reconstruction`

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::*;
use crate::host::transition;

/// Les évaluations de chaque modèle : les premières réveillent la carte, les autres comptent.
const TOURS: usize = 90;
const COMPTEES: usize = 60;

struct Atelier {
    device: ID3D12Device,
    file: ID3D12CommandQueue,
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    fini: ID3D12Fence,
    envois: u64,
    heures: ID3D12QueryHeap,
    relues: ID3D12Resource,
    frequence: f64,
}

fn tampon(device: &ID3D12Device, sorte: D3D12_HEAP_TYPE, octets: u64) -> ID3D12Resource {
    let etat = if sorte == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
    let desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
    let tas = D3D12_HEAP_PROPERTIES { Type: sorte, ..Default::default() };
    let mut fait: Option<ID3D12Resource> = None;
    // SAFETY: une création simple.
    unsafe { device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, etat, None, &mut fait).unwrap() };
    fait.unwrap()
}

impl Atelier {
    fn neuf(device: ID3D12Device) -> Self {
        let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
        // SAFETY: des créations simples.
        unsafe {
            let file: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: sorte, ..Default::default() }).unwrap();
            let memoire: ID3D12CommandAllocator = device.CreateCommandAllocator(sorte).unwrap();
            let liste = device.CreateCommandList(0, sorte, &memoire, None).unwrap();
            let mut heures: Option<ID3D12QueryHeap> = None;
            device
                .CreateQueryHeap(&D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 }, &mut heures)
                .unwrap();
            let frequence = file.GetTimestampFrequency().unwrap() as f64;
            let fini = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let relues = tampon(&device, D3D12_HEAP_TYPE_READBACK, 16);
            Self { device, file, memoire, liste, fini, envois: 0, heures: heures.unwrap(), relues, frequence }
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
            self.device.GetDeviceRemovedReason().expect("la carte a lâché");
            self.memoire.Reset().unwrap();
            self.liste.Reset(&self.memoire, None).unwrap();
        }
    }

    /// Une image du rendu, remplie par `point` (les octets d'un point), prête à être lue.
    fn image(&mut self, taille: [u32; 2], format: DXGI_FORMAT, mut point: impl FnMut(u32, u32) -> Vec<u8>) -> ID3D12Resource {
        let desc = texture(taille, format, D3D12_RESOURCE_FLAG_NONE);
        let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut faite: Option<ID3D12Resource> = None;
        let (mut plan, mut octets) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0);
        // SAFETY: une création simple, puis une question.
        unsafe {
            self.device
                .CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut faite)
                .unwrap();
            self.device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut plan), None, None, Some(&mut octets));
        }
        let faite = faite.unwrap();
        let montee = tampon(&self.device, D3D12_HEAP_TYPE_UPLOAD, octets);
        let mut lignes = vec![0u8; octets as usize];
        for y in 0..taille[1] {
            let mut ici = (y * plan.Footprint.RowPitch) as usize;
            for x in 0..taille[0] {
                let p = point(x, y);
                lignes[ici..ici + p.len()].copy_from_slice(&p);
                ici += p.len();
            }
        }
        let mut vers = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(faite.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let mut de = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(montee.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: plan },
        };
        // SAFETY: un tampon à nous, de `octets` octets ; une liste ouverte, dont l'envoi est attendu avant de rien rendre.
        unsafe {
            let mut debut = std::ptr::null_mut();
            montee.Map(0, None, Some(&mut debut)).unwrap();
            std::ptr::copy_nonoverlapping(lignes.as_ptr(), debut.cast(), lignes.len());
            montee.Unmap(0, None);
            self.liste.CopyTextureRegion(&vers, 0, 0, 0, &de, None);
            self.liste.ResourceBarrier(&[transition(&faite, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
            ManuallyDrop::drop(&mut vers.pResource);
            ManuallyDrop::drop(&mut de.pResource);
        }
        self.envoyer();
        faite
    }

    /// L'image rendue par la bibliothèque.
    fn sortie(&self, taille: [u32; 2]) -> ID3D12Resource {
        let desc = texture(taille, DXGI_FORMAT_R16G16B16A16_FLOAT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut faite: Option<ID3D12Resource> = None;
        // SAFETY: une création simple.
        unsafe {
            self.device
                .CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, None, &mut faite)
                .unwrap();
        }
        faite.unwrap()
    }

    /// Les millisecondes de carte de ce que `faire` enregistre, entre deux attentes de tout le travail d'avant.
    fn mesurer(&mut self, faire: impl FnOnce(*mut c_void) -> u32) -> Result<f64, u32> {
        let tout = D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, ..Default::default() };
        // SAFETY: une liste ouverte ; les heures sont lues quand la carte a fini.
        unsafe {
            self.liste.ResourceBarrier(std::slice::from_ref(&tout));
            self.liste.EndQuery(&self.heures, D3D12_QUERY_TYPE_TIMESTAMP, 0);
            let rendu = faire(self.liste.as_raw());
            self.liste.ResourceBarrier(std::slice::from_ref(&tout));
            self.liste.EndQuery(&self.heures, D3D12_QUERY_TYPE_TIMESTAMP, 1);
            self.liste.ResolveQueryData(&self.heures, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &self.relues, 0);
            self.envoyer();
            if !succeeded(rendu) {
                return Err(rendu);
            }
            let mut debut = std::ptr::null_mut();
            self.relues.Map(0, None, Some(&mut debut)).unwrap();
            let [avant, apres] = debut.cast::<[u64; 2]>().read();
            self.relues.Unmap(0, None);
            Ok(apres.saturating_sub(avant) as f64 * 1000.0 / self.frequence)
        }
    }
}

fn texture([largeur, hauteur]: [u32; 2], format: DXGI_FORMAT, drapeaux: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(largeur),
        Height: hauteur,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: drapeaux,
        ..Default::default()
    }
}

/// Un nombre entre 0 et 8 en demi-précision, sans table : le signe et l'exposant sont choisis, le reste vient du bruit.
fn demi(bruit: &mut u32) -> [u8; 2] {
    *bruit = bruit.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    let exposant = 8 + (*bruit >> 28) % 9;
    ((exposant << 10 | *bruit >> 12 & 0x3ff) as u16).to_le_bytes()
}

#[test]
fn le_bruit_du_banc_reste_une_image_possible() {
    let mut bruit = 1;
    for _ in 0..100_000 {
        let v = u16::from_le_bytes(demi(&mut bruit));
        // Un nombre positif, normal, fini : l'exposant va de 8 à 16, soit de 2^-7 à moins de 4.
        assert!(v & 0x8000 == 0 && (8..=16).contains(&(v >> 10)), "{v:#x}");
    }
}

/// Une fois `prepare` faite : le préréglage `modele` (4 à 6 : D à F ; 0 : celui de la bibliothèque), sinon le refus de NVIDIA.
fn creer(ngx: &Ngx, atelier: &mut Atelier, modele: u32, rendu: [u32; 2], sortie: [u32; 2]) -> Result<(Map, *mut c_void), u32> {
    let mut params = std::ptr::null_mut();
    // SAFETY: la fonction de la bibliothèque ; elle écrit l'adresse de la table.
    let fait = unsafe { (ngx.allocate)(&mut params) };
    if !succeeded(fait) || params.is_null() {
        return Err(fait);
    }
    let map = Map { params, layout: ngx.layout };
    // Les mêmes demandes que `make_feature`, avec les drapeaux de la partie du 29 déc. 2026 à 2h09 (0x4b).
    for (nom, v) in [
        (c"CreationNodeMask", 1),
        (c"VisibilityNodeMask", 1),
        (c"Width", rendu[0]),
        (c"Height", rendu[1]),
        (c"OutWidth", sortie[0]),
        (c"OutHeight", sortie[1]),
    ] {
        map.set_u32(nom, v);
    }
    for (nom, v) in [
        (c"PerfQualityValue", perf_quality(rendu[0] as f32 / sortie[0] as f32)),
        (c"DLSS.Feature.Create.Flags", DLSS_IS_HDR | DLSS_MV_LOW_RES | DLSS_DEPTH_INVERTED | DLSS_AUTO_EXPOSURE),
        (c"DLSS.Enable.Output.Subrects", 0),
        (c"FreeMemOnReleaseFeature", 1),
        (c"DLSS.Denoise.Mode", 1),
        (c"DLSS.Roughness.Mode", 1),
        (c"DLSS.Use.HW.Depth", 1),
    ] {
        map.set_i32(nom, v);
    }
    for nom in [
        c"RayReconstruction.Hint.Render.Preset.DLAA",
        c"RayReconstruction.Hint.Render.Preset.Quality",
        c"RayReconstruction.Hint.Render.Preset.Balanced",
        c"RayReconstruction.Hint.Render.Preset.Performance",
        c"RayReconstruction.Hint.Render.Preset.UltraPerformance",
        c"RayReconstruction.Hint.Render.Preset.UltraQuality",
    ] {
        map.set_u32(nom, modele);
    }
    let mut poignee = std::ptr::null_mut();
    // SAFETY: une liste ouverte, une table de la bibliothèque et l'adresse d'un pointeur ; l'envoi est attendu.
    let fait = unsafe { (ngx.create)(atelier.liste.as_raw(), NGX_FEATURE_SUPER_SAMPLING_DENOISING, params, &mut poignee) };
    atelier.envoyer();
    if succeeded(fait) && !poignee.is_null() {
        return Ok((map, poignee));
    }
    // SAFETY: la table d'au-dessus, qui ne sert plus.
    unsafe { (ngx.destroy)(params) };
    Err(fait)
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos ; demande LARP_DLSS_PATH"]
fn banc_des_modeles_de_ray_reconstruction() {
    let host = crate::host::host().expect("la vraie carte (sans HNH_SANS_CARTE)");
    println!("{}", prepare().expect("la bibliothèque de NVIDIA (LARP_DLSS_PATH)"));
    let ngx = ngx().unwrap();
    assert!(ngx.rr_available, "nvngx_dlssd.dll n'est pas dans LARP_DLSS_PATH");
    let mut atelier = Atelier::neuf(host.device.cast().unwrap());
    let _seul = lock();
    for (rendu, taille) in [([1968, 1104], [2560, 1440]), ([2560, 1440], [2560, 1440])] {
        let mut bruit = 20_261_229;
        let quatre = |bruit: &mut u32| (0..4).flat_map(|_| demi(bruit)).collect::<Vec<u8>>();
        let couleur = atelier.image(rendu, DXGI_FORMAT_R16G16B16A16_FLOAT, |_, _| quatre(&mut bruit));
        let profondeur = atelier.image(rendu, DXGI_FORMAT_R32_FLOAT, |x, y| (0.001 + 0.05 * ((x / 40 + y / 40) % 7) as f32).to_le_bytes().to_vec());
        let vitesses = atelier.image(rendu, DXGI_FORMAT_R16G16_FLOAT, |_, _| vec![0; 4]);
        let albedo = atelier.image(rendu, DXGI_FORMAT_R16G16B16A16_FLOAT, |x, _| [0x3800u16 + (x as u16 / 8 & 0xff), 0x3400, 0x3600, 0x3c00].iter().flat_map(|v| v.to_le_bytes()).collect());
        // Une normale vers la caméra, et la rugosité (0,1 à 0,9) dans le quatrième nombre.
        let normales = atelier.image(rendu, DXGI_FORMAT_R16G16B16A16_FLOAT, |x, y| [0u16, 0, 0x3c00, [0x2e66, 0x3800, 0x3b33][((x / 64 + y / 64) % 3) as usize]].iter().flat_map(|v| v.to_le_bytes()).collect());
        let mut modeles = Vec::new();
        for (nom, valeur) in [("F (le nôtre)", 6), ("E", 5), ("D", 4)] {
            match creer(ngx, &mut atelier, valeur, rendu, taille) {
                Ok((map, poignee)) => modeles.push((nom, map, poignee, atelier.sortie(taille), Vec::new())),
                Err(refus) => println!("{}x{} vers {}x{}, préréglage {nom} : refusé par NVIDIA ({refus:#x})", rendu[0], rendu[1], taille[0], taille[1]),
            }
        }
        let vue: [[f32; 4]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| f32::from(u8::from(i == j))));
        let projection = view_to_clip([0.1, 10_000.0], 0.9, rendu[0] as f32 / rendu[1] as f32, true).unwrap();
        // À tour de rôle, pour que la chaleur et les fréquences de la carte pèsent pareil sur chacun.
        for tour in 0..TOURS {
            for (nom, map, poignee, sortie, durees) in &mut modeles {
                let gigue = [halton(tour as i32 % 32 + 1, 2) - 0.5, halton(tour as i32 % 32 + 1, 3) - 0.5];
                let duree = atelier.mesurer(|liste| {
                    let nul = std::ptr::null_mut();
                    set_eval_common(
                        map, couleur.as_raw(), sortie.as_raw(), profondeur.as_raw(), vitesses.as_raw(), None, gigue,
                        [rendu[0] as f32, rendu[1] as f32], rendu, 33.0, 1.0, tour == 0,
                    );
                    for (nom, image) in [
                        (c"DLSS.Input.DiffuseAlbedo", albedo.as_raw()),
                        (c"DLSS.Input.SpecularAlbedo", albedo.as_raw()),
                        (c"GBuffer.Normals", normales.as_raw()),
                        (c"GBuffer.Roughness", nul),
                        (c"DLSSD.SpecularHitDistance", nul),
                        (c"DLSS.Input.Bias.Current.Color.Mask", nul),
                        (c"GBuffer.SpecularMvec", nul),
                    ] {
                        map.set_resource(nom, image);
                    }
                    map.set_pointer(c"WorldToViewMatrix", vue.as_ptr().cast());
                    map.set_pointer(c"ViewToClipMatrix", projection.as_ptr().cast());
                    // SAFETY: une liste ouverte, un modèle et des images vivants jusqu'à la fin de l'envoi, attendu.
                    unsafe { (ngx.evaluate)(liste, *poignee, map.params, std::ptr::null()) }
                });
                durees.push(duree.unwrap_or_else(|refus| panic!("préréglage {nom} : évaluation refusée ({refus:#x})")));
            }
        }
        for (nom, map, poignee, _, mut durees) in modeles {
            durees.drain(..TOURS - COMPTEES);
            durees.sort_by(f64::total_cmp);
            println!(
                "{}x{} vers {}x{}, préréglage {nom} : {:.3} ms de carte (médiane de {COMPTEES}), 1 sur 10 sous {:.3}, 9 sur 10 sous {:.3}",
                rendu[0], rendu[1], taille[0], taille[1], durees[COMPTEES / 2], durees[COMPTEES / 10], durees[COMPTEES * 9 / 10],
            );
            // SAFETY: la carte a fini (chaque envoi est attendu) ; rien ne s'en sert plus.
            unsafe {
                (ngx.release)(poignee);
                (ngx.destroy)(map.params);
            }
        }
    }
}
