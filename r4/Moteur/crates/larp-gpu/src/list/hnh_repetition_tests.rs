//! HNH : répétition générale, sur la vraie carte et sans le jeu. Toutes les mesures et tous les
//! essais ensemble, comme pendant une partie : des fils « du jeu » écrivent des listes et
//! travaillent, la couche traduit et envoie, et chaque image est annoncée comme à la présentation.
//! `repetition.py` pose les variables, puis relit chaque fichier avec son lecteur.

use std::mem::transmute;
use std::ptr::null;
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, GetCurrentThreadId, INFINITE, SetEvent, SetThreadPriority, WaitForSingleObject,
};

use super::hnh_etapes_tests::{OCTETS, entree, place};
use super::{ALLOCATOR_IIDS, LIST_IIDS, PAGEABLE_IIDS, S_OK, This, create_allocator, host_list, new_list};
use crate::cardzones::{self, hnh_etapes};
use crate::hnh_essais::{self, Rang};
use crate::hnh_places::{self, Coeur};
use crate::queue::{QUEUE_TEST, Releaser, hnh_presentee, release_held};
use crate::queues::GRAPHICS;
use crate::{hnh_chemin, hnh_longues};

const ENREGISTREURS: usize = 8;
/// Les listes d'un enregistreur dans une image, et les images que la carte peut avoir en retard.
const LISTES: usize = 3;
const EN_VOL: usize = 3;
/// La priorité demandée par chaque fil qui calcule : 13 ouvriers, le rendu, un fil divers.
const RANGS: [i32; 15] = [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, -1];
const ETAPES: [u32; 6] = [78, 9, 12, 30, 41, 90];
/// Une image sur tant est portée par un seul fil, et bien plus longue.
const LONGUE: u64 = 60;

type Valeurs = [[[AtomicU64; LISTES]; EN_VOL]; ENREGISTREURS];

fn calculer(us: u64) {
    let depart = Instant::now();
    while depart.elapsed() < Duration::from_micros(us) {
        std::hint::spin_loop();
    }
}

struct Evenement(usize);

impl Evenement {
    fn neuf() -> Self {
        // SAFETY: un événement sans nom, qui se referme seul ; il vit autant que l'essai.
        Self(unsafe { CreateEventW(null(), 0, 0, null()) } as usize)
    }

    fn attendre(&self) {
        // SAFETY: notre événement.
        hnh_chemin::attente(self.0, INFINITE, || unsafe { WaitForSingleObject(self.0 as _, INFINITE) });
    }

    fn donner(&self) {
        hnh_chemin::reveil(self.0);
        // SAFETY: notre événement.
        unsafe { SetEvent(self.0 as _) };
    }
}

#[test]
#[ignore = "une vraie carte, 30 s, avec les variables de repetition.py"]
fn repetition_generale() {
    static VALEURS: Valeurs = [const { [const { [const { AtomicU64::new(0) }; LISTES] }; EN_VOL] }; ENREGISTREURS];
    let duree = std::env::var("HNH_REPETITION_S").ok().and_then(|v| v.parse().ok()).map_or(Duration::from_secs(5), Duration::from_secs_f64);
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("une carte Direct3D 12");
    hnh_essais::demarrer(0xFFFF_0000, Some(Coeur { place: 0xC000, voisines: 0x3FFF }));
    let genre = D3D12_COMMAND_LIST_TYPE_DIRECT;
    let description = D3D12_COMMAND_QUEUE_DESC { Type: genre, ..Default::default() };
    let mut file = null();
    assert_eq!(crate::queue::create(null(), (&raw const description).cast(), &PAGEABLE_IIDS[0], &mut file), S_OK);
    // SAFETY: l'entrée 10 des files du jeu : envoyer des listes.
    let envoyer: extern "system" fn(This, u32, *const This) = unsafe { transmute(entree(file, 10)) };
    let (de, vers) = (place(host), place(host));
    let (debut, fin) = (Barrier::new(ENREGISTREURS + 1), Barrier::new(ENREGISTREURS + 1));
    let (stop, image) = (AtomicBool::new(false), AtomicU64::new(0));
    let listes: [[AtomicU64; LISTES]; ENREGISTREURS] = Default::default();
    let partir: [Evenement; RANGS.len()] = std::array::from_fn(|_| Evenement::neuf());
    let (restent, finis) = (AtomicU64::new(0), Evenement::neuf());
    let attendre_la_carte = |k: usize, n: u64| {
        let limite = Instant::now() + Duration::from_secs(20);
        for v in &VALEURS[k][n as usize % EN_VOL] {
            while v.load(Acquire) as u32 != n as u32 {
                assert!(Instant::now() < limite, "la carte n'a pas fini l'image {n}, enregistreur {k}");
                std::thread::sleep(Duration::from_micros(200));
            }
        }
    };
    let enregistrer = |k: usize| {
        let mut places = Vec::new();
        for _ in 0..EN_VOL {
            let mut allocateur = null();
            assert_eq!(create_allocator(null(), genre.0 as u32, &ALLOCATOR_IIDS[0], &mut allocateur), S_OK);
            let siennes: [This; LISTES] = std::array::from_fn(|_| {
                let mut l = null();
                assert_eq!(new_list(genre.0 as u32, allocateur, null(), &LIST_IIDS[0], &mut l), S_OK);
                l
            });
            places.push((allocateur, siennes));
        }
        loop {
            debut.wait();
            if stop.load(Relaxed) {
                break;
            }
            let n = image.load(Relaxed);
            let (allocateur, siennes) = places[n as usize % EN_VOL];
            if n > EN_VOL as u64 {
                // Le jeu ne reprend une liste qu'une fois lue par la carte.
                attendre_la_carte(k, n - EN_VOL as u64);
                // SAFETY: l'entrée 8 des allocateurs du jeu : tout reprendre.
                let reprendre: extern "system" fn(This) -> crate::object::HRESULT = unsafe { transmute(entree(allocateur, 8)) };
                assert_eq!(reprendre(allocateur), S_OK);
            }
            for (i, &l) in siennes.iter().enumerate() {
                // SAFETY: les entrées 9, 10 et 69 des listes du jeu : fermer, reprendre, écrire une valeur.
                let (fermer, reprendre, ecrire) = unsafe {
                    (
                        transmute::<*const (), extern "system" fn(This) -> crate::object::HRESULT>(entree(l, 9)),
                        transmute::<*const (), extern "system" fn(This, This, This) -> crate::object::HRESULT>(entree(l, 10)),
                        transmute::<*const (), extern "system" fn(This, u64, u32, u32, u32)>(entree(l, 69)),
                    )
                };
                if n > EN_VOL as u64 {
                    assert_eq!(reprendre(l, allocateur, null()), S_OK);
                }
                let numero = ETAPES[(k + i) % ETAPES.len()];
                let ou = VALEURS[k][n as usize % EN_VOL][i].as_ptr() as u64;
                let faire = || {
                    for _ in 0..200 {
                        ecrire(l, ou, 0, 0, 0);
                    }
                    if i == 0 {
                        let h = host_list(l).expect("la liste de la couche");
                        cardzones::own(h, "essai");
                        h.note_gpu_work();
                        // SAFETY: une liste ouverte et deux places qui vivent jusqu'à la fin de l'essai.
                        unsafe { h.list.CopyBufferRegion(&vers, 0, &de, 0, OCTETS) };
                    }
                    ecrire(l, ou, n as u32, 0, 0);
                    calculer(300);
                };
                let faire = || hnh_etapes::etape(|| numero, faire);
                let phase = || hnh_chemin::Phase { numero, rang: (k * LISTES + i) as u32, dependance: i > 0, fonction: 0x1000 + numero as usize };
                hnh_places::tache(numero == 78, || hnh_chemin::phase(phase, faire));
                assert_eq!(fermer(l), S_OK);
                listes[k][i].store(l as u64, Relaxed);
            }
            fin.wait();
        }
        for (allocateur, siennes) in places {
            for objet in siennes.into_iter().chain([allocateur]) {
                // SAFETY: l'entrée 2 de tout objet : le rendre.
                let rendre: extern "system" fn(This) -> u32 = unsafe { transmute(entree(objet, 2)) };
                rendre(objet);
            }
        }
    };
    let travailler = |k: usize| {
        let rang = RANGS[k];
        hnh_essais::rang_du_jeu(
            Rang { demande: rang, donne: rang, plafond: 2 },
            // SAFETY: le fil courant.
            || unsafe { SetThreadPriority(GetCurrentThread(), rang) },
            || unsafe { GetCurrentThreadId() },
        );
        loop {
            partir[k].attendre();
            if stop.load(Relaxed) {
                break;
            }
            let n = image.load(Relaxed);
            let travail = || hnh_chemin::Travail { fiche: 0x2000 + k * 64, fonction: 0x3000 + k, file: 1, combien: 1, suivants: [0; 4], tache: None };
            hnh_chemin::travail(travail, || calculer(if k == 13 && n % LONGUE == 0 { 60_000 } else { 2_000 }));
            if restent.fetch_sub(1, AcqRel) == 1 {
                finis.donner();
            }
        }
    };
    let depart = Instant::now();
    let mut par_etape = std::collections::BTreeMap::new();
    let mut images = 0;
    std::thread::scope(|s| {
        for k in 0..ENREGISTREURS {
            let enregistrer = &enregistrer;
            std::thread::Builder::new().name(format!("enregistreur {k}")).spawn_scoped(s, move || enregistrer(k)).unwrap();
        }
        for k in 0..RANGS.len() {
            let travailler = &travailler;
            let nom = if k == 13 { "porteur, essai".into() } else { format!("ouvrier {k}") };
            std::thread::Builder::new().name(nom).spawn_scoped(s, move || travailler(k)).unwrap();
        }
        let mut dit = Instant::now();
        while depart.elapsed() < duree {
            let commence = Instant::now();
            images += 1;
            image.store(images, Relaxed);
            restent.store(RANGS.len() as u64, Release);
            debut.wait();
            partir.iter().for_each(Evenement::donner);
            fin.wait();
            let toutes: Vec<This> = listes.iter().flatten().map(|l| l.load(Relaxed) as This).collect();
            envoyer(file, toutes.len() as u32, toutes.as_ptr());
            finis.attendre();
            // Comme à la présentation (`queue.rs`).
            release_held(true, Releaser::Present);
            hnh_presentee();
            cardzones::frame();
            hnh_chemin::image(images);
            hnh_longues::image(images);
            hnh_essais::image(images, 5_000 + images % 100, true);
            if dit.elapsed() > Duration::from_secs(4) {
                dit = Instant::now();
                for (etape, combien, duree) in hnh_etapes::prendre(GRAPHICS) {
                    let v: &mut (u64, u64) = par_etape.entry(etape).or_default();
                    *v = (v.0 + combien, v.1 + duree);
                }
                cardzones::report();
            }
            std::thread::sleep(Duration::from_millis(12).saturating_sub(commence.elapsed()));
        }
        for n in images.saturating_sub(EN_VOL as u64 - 1).max(1)..=images {
            (0..ENREGISTREURS).for_each(|k| attendre_la_carte(k, n));
        }
        stop.store(true, Relaxed);
        debut.wait();
        partir.iter().for_each(Evenement::donner);
    });
    // Le temps d'écrire la dernière fenêtre et les dernières lignes.
    std::thread::sleep(Duration::from_secs(3));
    println!("{images} images en {:.1} s ; étapes : {par_etape:?}", depart.elapsed().as_secs_f64());
    if hnh_etapes::demandees() {
        assert!(ETAPES.iter().all(|n| par_etape.get(&(*n as u16)).is_some_and(|v| v.0 > 0 && v.1 > 0)), "{par_etape:?}");
    }
    // SAFETY: l'entrée 2 de tout objet : le rendre.
    let rendre: extern "system" fn(This) -> u32 = unsafe { transmute(entree(file, 2)) };
    rendre(file);
}
