//! HNH : la tête d'un envoi qui part pendant que sa suite se traduit (`LARP_HNH_TETE_EN_AVANCE`), sur la vraie
//! carte et sans le jeu. Un groupe de petites listes, puis une longue que nos traducteurs finissent après l'appel :
//! une image sur quatre part entière, une avec sa tête en avance, une avec les morceaux de la longue
//! (`LARP_HNH_MORCEAUX`), une avec les deux. Tout doit tourner une fois, dans l'ordre de l'appel ; et on lit
//! quand la première liste et la dernière ont fini.
//!
//! ```text
//! LARP_DEFER_LISTS=1 LARP_SUBMIT_AHEAD=1 LARP_HNH_DEUX_ETAGES=envoi LARP_HNH_TETE_EN_AVANCE=1 LARP_HNH_MORCEAUX=1
//! <programme d'essais> list::hnh_tete_carte_tests --ignored --nocapture --test-threads=1
//! ```
//! `HNH_SANS_CARTE=1 HNH_CARTE_LOGICIELLE=1` : sur la carte logicielle de Windows, sans la vraie.

use std::mem::transmute;
use std::ptr::null;
use std::sync::atomic::{AtomicU64, Ordering::*};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_BARRIER_ACCESS_COMMON, D3D12_BARRIER_GROUP, D3D12_BARRIER_GROUP_0, D3D12_BARRIER_SYNC_ALL,
    D3D12_BARRIER_TYPE_GLOBAL, D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_GLOBAL_BARRIER,
    D3D12_WRITEBUFFERIMMEDIATE_PARAMETER, ID3D12GraphicsCommandList2,
};
use windows::core::Interface;

use super::hnh_etapes_tests::{entree, place};
use super::{ALLOCATOR_IIDS, LIST_IIDS, PAGEABLE_IIDS, S_OK, This, create_allocator, host_list, new_list};
use crate::host::hnh_tete;
use crate::hostmem::Pool;
use crate::queue::QUEUE_TEST;
use crate::queues::GRAPHICS;

/// Les petites listes : de quoi peser autant qu'une tête du jeu. Et les écritures de la longue.
const PETITES: usize = 80;
const LONGUE: u32 = 30_000;
const IMAGES: u32 = 320;
const OCTETS: u64 = 64 << 10;

fn milieu(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], v[v.len() * 9 / 10])
}

#[test]
#[ignore = "une vraie carte, avec les variables dites en tête du fichier"]
fn tete_sur_la_carte() {
    static VUES: [AtomicU64; PETITES + 1] = [const { AtomicU64::new(0) }; PETITES + 1];
    static ORDRE: AtomicU64 = AtomicU64::new(0);
    static BROUILLON: AtomicU64 = AtomicU64::new(0);
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("une carte Direct3D 12");
    assert!(super::thin::on() && crate::submitahead::on() && hnh_tete::allume(), "les variables de l'essai");
    let genre = D3D12_COMMAND_LIST_TYPE_DIRECT;
    let description = D3D12_COMMAND_QUEUE_DESC { Type: genre, ..Default::default() };
    let (mut file, mut allocateur) = (null(), null());
    assert_eq!(crate::queue::create(null(), (&raw const description).cast(), &PAGEABLE_IIDS[0], &mut file), S_OK);
    assert_eq!(create_allocator(null(), genre.0 as u32, &ALLOCATOR_IIDS[0], &mut allocateur), S_OK);
    let (de, vers) = (place(host), place(host));
    // Ce que la suite lit de la tête : chaque petite liste écrit son nom sur la carte, la longue les recopie.
    let noms = host.owned_title_buffer(OCTETS, None).expect("une place sur la carte");
    let relue = host.read_back_buffer(Pool::ReadBack, OCTETS).expect("de quoi relire");
    let mut vue = std::ptr::null_mut();
    // SAFETY: gardé ouvert jusqu'à la fin de l'essai.
    unsafe { relue.Map(0, None, Some(&mut vue)).unwrap() };
    let nom = |n: u32, i: usize| n << 8 | i as u32;
    let listes: Vec<This> = (0..=PETITES)
        .map(|_| {
            let mut l = null();
            assert_eq!(new_list(genre.0 as u32, allocateur, null(), &LIST_IIDS[0], &mut l), S_OK);
            l
        })
        .collect();
    // SAFETY: l'entrée 10 des files du jeu : envoyer des listes ; la 8 des allocateurs : tout reprendre.
    let (envoyer, tout_reprendre) = unsafe {
        (
            transmute::<*const (), extern "system" fn(This, u32, *const This)>(entree(file, 10)),
            transmute::<*const (), extern "system" fn(This) -> crate::object::HRESULT>(entree(allocateur, 8)),
        )
    };
    let ecrire_la_liste = |i: usize, n: u32| {
        let l = listes[i];
        // SAFETY: les entrées 9, 10 et 69 des listes du jeu : fermer, reprendre, écrire une valeur.
        let (fermer, reprendre, ecrire) = unsafe {
            (
                transmute::<*const (), extern "system" fn(This) -> crate::object::HRESULT>(entree(l, 9)),
                transmute::<*const (), extern "system" fn(This, This, This) -> crate::object::HRESULT>(entree(l, 10)),
                transmute::<*const (), extern "system" fn(This, u64, u32, u32, u32)>(entree(l, 69)),
            )
        };
        if n > 1 {
            assert_eq!(reprendre(l, allocateur, null()), S_OK);
        }
        // Une liste sans travail pour la carte ne lui est pas envoyée.
        let h = host_list(l).expect("la liste de la couche");
        h.note_gpu_work();
        let ou = i as u64 * OCTETS;
        // SAFETY: une liste ouverte et deux places qui vivent jusqu'à la fin de l'essai.
        unsafe { h.list.CopyBufferRegion(&vers, ou, &de, ou, OCTETS) };
        if i < PETITES {
            // SAFETY: de même.
            unsafe {
                let ici = D3D12_WRITEBUFFERIMMEDIATE_PARAMETER {
                    Dest: noms.GetGPUVirtualAddress() + i as u64 * 4,
                    Value: nom(n, i),
                };
                h.list.cast::<ID3D12GraphicsCommandList2>().unwrap().WriteBufferImmediate(1, &ici, None);
            }
        } else {
            let tout = D3D12_GLOBAL_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL,
                SyncAfter: D3D12_BARRIER_SYNC_ALL,
                AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
                AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
            };
            let groupe = D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_GLOBAL,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: &tout },
            };
            // SAFETY: de même.
            unsafe {
                h.list7.Barrier(&[groupe]);
                h.list.CopyBufferRegion(&relue, 0, &noms, 0, PETITES as u64 * 4);
            }
        }
        if i == PETITES {
            // (Dès son début : ses morceaux doivent rester derrière les petites.)
            ecrire(l, ORDRE.as_ptr() as u64, n << 8 | i as u32, 0, 0);
            for k in 0..LONGUE {
                ecrire(l, BROUILLON.as_ptr() as u64, n << 16 | k, 0, 0);
            }
        }
        ecrire(l, VUES[i].as_ptr() as u64, n, 0, 0);
        ecrire(l, ORDRE.as_ptr() as u64, n << 8 | i as u32, 0, 0);
        assert_eq!(fermer(l), S_OK);
    };
    // Par image, entière, avec sa tête, des morceaux, ou les deux : quand la première liste a fini, et la dernière.
    let mut temps: [[Vec<f64>; 2]; 4] = Default::default();
    let mut parties = [0; 2];
    // Ce que Direct3D y trouve à redire (`LARP_D3D12_DEBUG=1`), de même.
    let mut redire: [Vec<String>; 4] = Default::default();
    for n in 1..=IMAGES {
        let mode = n as usize % 4;
        let retenues = [hnh_tete::TOUT_RETENU, hnh_tete::TETES_SEULES, hnh_tete::MORCEAUX_SEULS, 0][mode];
        hnh_tete::RETENUES.store(retenues, Relaxed);
        if n > 1 {
            assert_eq!(tout_reprendre(allocateur), S_OK);
        }
        for i in 0..PETITES {
            ecrire_la_liste(i, n);
        }
        std::thread::sleep(Duration::from_millis(2)); // (Le temps de les traduire.)
        ecrire_la_liste(PETITES, n);
        let avant = hnh_tete::en_tout();
        let depart = Instant::now();
        envoyer(file, listes.len() as u32, listes.as_ptr());
        let (mut premiere, mut dernier, mut ecrit) = (None, 0, 0);
        while VUES[PETITES].load(Acquire) as u32 != n {
            let k = BROUILLON.load(Acquire) as u32;
            assert!(k >= ecrit, "image {n} : la longue liste repasse par une écriture déjà faite ({ecrit:#x} puis {k:#x})");
            ecrit = k;
            let vu = ORDRE.load(Acquire) as u32;
            assert!(vu >= dernier, "image {n} : une liste est passée devant une autre ({dernier:#x} puis {vu:#x})");
            dernier = vu;
            if premiere.is_none() && VUES[0].load(Acquire) as u32 == n {
                premiere = Some(depart.elapsed());
            }
            assert!(depart.elapsed() < Duration::from_secs(20), "image {n} : la carte n'a pas fini");
            std::hint::spin_loop();
        }
        let tout = depart.elapsed();
        while ORDRE.load(Acquire) as u32 != n << 8 | PETITES as u32 {
            assert!(depart.elapsed() < Duration::from_secs(20), "image {n} : la dernière liste n'est pas la dernière");
            std::hint::spin_loop();
        }
        assert!(VUES.iter().all(|v| v.load(Acquire) as u32 == n), "image {n} : une liste n'a pas tourné");
        assert_eq!(BROUILLON.load(Acquire) as u32, n << 16 | (LONGUE - 1), "image {n} : la fin de la longue liste");
        // (Le vol est rendu : ses listes peuvent être reprises.)
        crate::submitahead::drain(crate::submitahead::Drain::Present);
        let envoi = crate::host::started();
        while crate::host::finished() < envoi {
            assert!(depart.elapsed() < Duration::from_secs(20), "image {n} : la carte ne finit pas");
            std::thread::yield_now();
        }
        // SAFETY: ce que la carte a fini d'y écrire.
        let faux = (0..PETITES).filter(|&i| unsafe { vue.cast::<u32>().add(i).read_volatile() } != nom(n, i)).count();
        assert_eq!(faux, 0, "image {n} : la suite n'a pas lu ce que la tête venait d'écrire");
        let apres = hnh_tete::en_tout();
        let [tetes, morceaux] = [apres[0] - avant[0], apres[1] - avant[1]];
        assert!(mode != 0 || tetes + morceaux == 0, "image {n} : rien ne devait partir en avance");
        assert!(mode != 1 || morceaux == 0, "image {n} : des morceaux partis sans leur réglage");
        assert!(mode != 2 || tetes == 0, "image {n} : une tête partie sans son réglage");
        parties[0] += tetes;
        parties[1] += morceaux;
        redire[mode].extend(host.log_messages());
        // Les premières images chauffent ; une tête ou des morceaux qui n'ont pas eu lieu d'être ne comptent pas.
        if n > 40 && [true, tetes != 0, morceaux != 0, tetes != 0 && morceaux != 0][mode] {
            temps[mode][0].push(premiere.unwrap_or(tout).as_secs_f64() * 1e3);
            temps[mode][1].push(tout.as_secs_f64() * 1e3);
        }
    }
    hnh_tete::RETENUES.store(0, Relaxed);
    println!("{IMAGES} images ; {} têtes en avance, {} envois de morceaux", parties[0], parties[1]);
    println!("ce que Direct3D y trouve à redire : {:?} ; le premier : {:?}", redire.each_ref().map(Vec::len), redire.iter().flatten().next());
    assert!(!redire[0].is_empty() || redire.iter().all(Vec::is_empty), "Direct3D n'y trouve à redire qu'en avance");
    assert!(parties[0] > 0, "aucune tête n'est partie : l'essai n'a rien prouvé");
    assert!(parties[1] > 0 || !hnh_tete::morceaux(), "aucun morceau n'est parti : l'essai n'a rien prouvé d'eux");
    for (nom, [premiere, tout]) in ["entier", "avec sa tête en avance", "avec des morceaux", "avec les deux"].into_iter().zip(temps) {
        if tout.is_empty() {
            continue;
        }
        let combien = tout.len();
        let ((p, p9), (t, t9)) = (milieu(premiere), milieu(tout));
        println!(
            "envoi {nom:<24} : première liste finie {p:.2} ms après l'appel (neuf sur dix {p9:.2}), la dernière {t:.2} ({t9:.2}) ; {combien} images"
        );
    }
    for objet in listes.into_iter().chain([allocateur, file]) {
        // SAFETY: l'entrée 2 de tout objet : le rendre.
        let rendre: extern "system" fn(This) -> u32 = unsafe { transmute(entree(objet, 2)) };
        rendre(objet);
    }
}

/// Une liste à nous coupée trois fois ([`super::morceau`]), avec du vrai travail de la carte dans chaque morceau : il
/// copie ce que le précédent vient d'écrire. Ce qui arrive au bout dit s'ils sont tous partis, dans l'ordre, chacun une
/// fois le précédent fini.
#[test]
#[ignore = "une carte, même logicielle"]
fn morceaux_avec_du_vrai_travail() {
    const MOTS: usize = OCTETS as usize / 4;
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("une carte Direct3D 12");
    let (depart, ecrit) = host.upload_buffer(Pool::Upload, OCTETS).expect("de quoi envoyer");
    let relue = host.read_back_buffer(Pool::ReadBack, OCTETS).expect("de quoi relire");
    let mut vue = std::ptr::null_mut();
    // SAFETY: gardé ouvert jusqu'à la fin de l'essai.
    unsafe { relue.Map(0, None, Some(&mut vue)).unwrap() };
    let places = [depart, place(host), place(host), place(host), relue];
    let voulu = |n: u32, i: usize| n.wrapping_mul(0x9E37_79B9) ^ i as u32;
    let liste = Box::into_raw(super::back_list_boxed(0));
    let nom: This = liste.cast_const().cast();
    // (Seulement s'il y en a un.)
    let allocateur: This = std::ptr::NonNull::<u64>::dangling().as_ptr().cast_const().cast();
    for n in 1..=200 {
        for i in 0..MOTS {
            // SAFETY: une mémoire ouverte de OCTETS, que la carte a fini de lire.
            unsafe { ecrit.cast::<u32>().add(i).write_volatile(voulu(n, i)) };
        }
        assert_eq!(super::reset(nom, allocateur, null()), S_OK);
        assert!(super::morceau(nom).is_empty(), "une liste sans rien d'écrit ne donne rien");
        for (k, deux) in places.windows(2).enumerate() {
            let h = super::recording_host(nom).expect("une liste à nous");
            h.note_gpu_work();
            // SAFETY: une liste ouverte, et des places qui vivent jusqu'à la fin de l'essai.
            unsafe { h.list.CopyBufferRegion(&deux[1], 0, &deux[0], 0, OCTETS) };
            if k + 2 < places.len() {
                let morceaux = super::morceau(nom);
                assert_eq!(morceaux.len(), 1, "image {n}, morceau {k}");
                host.execute_late(morceaux, vec![0], GRAPHICS, [0; 2]);
                assert!(super::morceau(nom).is_empty(), "image {n}, morceau {k} : déjà donné");
            }
        }
        assert_eq!(super::close(nom), S_OK);
        let (reste, ordre) = super::detach(&[nom]);
        assert_eq!((reste.len(), &ordre[..]), (1, &[0][..]));
        host.execute_late(reste, ordre, GRAPHICS, [0; 2]);
        let (envoi, depuis) = (crate::host::started(), Instant::now());
        while crate::host::finished() < envoi {
            assert!(depuis.elapsed() < Duration::from_secs(20), "image {n} : la carte ne finit pas");
            std::thread::yield_now();
        }
        // SAFETY: ce que la carte a fini d'y écrire.
        let faux = (0..MOTS).filter(|&i| unsafe { vue.cast::<u32>().add(i).read_volatile() } != voulu(n, i)).count();
        assert_eq!(faux, 0, "image {n} : des mots faux au bout des morceaux");
        assert_eq!(host.log_messages(), None, "image {n} : Direct3D y trouve à redire (LARP_D3D12_DEBUG)");
    }
    // SAFETY: faite plus haut ; la carte a tout rendu.
    unsafe { drop(Box::from_raw(liste)) };
}
