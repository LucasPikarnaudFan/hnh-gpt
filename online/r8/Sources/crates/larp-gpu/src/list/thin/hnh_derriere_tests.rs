//! HNH : les lots de structures (`crate::rt::hnh_derriere`) dans la suite des appels d'une liste.

use super::super::hnh_etapes_tests::entree;
use super::super::*;
use super::upload_tests::closed_list;
use super::{BARRIER, EnRoute, Front, Plain, Rewriting, TAILLE, Taille, UPLOAD, Upload, commands, held, structures};
use crate::rt::hnh_derriere::groupe::{Groupe, tests::ordre};
use crate::rt::hnh_derriere::tailles::tests::{avec, oublier, promise, reunir};
use crate::rt::hnh_derriere::tests::{du_haut, est_en_route, lot, lot_qui_dit, sans_attendre};
use crate::rt::hnh_derriere::{EnRoute as _, attendre};
use std::sync::atomic::{AtomicU64, Ordering::Acquire, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};

type Recording = Arc<super::Recording>;

/// Une liste du jeu dont les appels s'écrivent, fermée.
fn fermee() -> Box<List> {
    let mut liste = closed_list();
    liste.object = Object::new(&NEWER_THIN_FUNCTIONS);
    liste
}

/// Une autre, ouverte, que seul l'essai traduit.
fn ouverte() -> (Box<List>, Recording) {
    let mut liste = fermee();
    let front = liste.thin.get_mut().unwrap();
    front.begin(0, std::ptr::null());
    let recording = front.recording.clone().unwrap();
    held(&recording.inner).scheduled = true;
    (liste, recording)
}

fn nom(liste: &List) -> This {
    std::ptr::from_ref(liste).cast()
}

/// Écrit un bloc de mémoire dans la liste : un repère entre deux lots.
fn repere(front: &mut Front) {
    let bloc = Box::new(Upload { block: vec![0; 64], place: 0, size: 64, _lifetime: None });
    front.put(UPLOAD, &[Box::into_raw(bloc) as u64]);
}

/// Combien de `tailles` traduites la liste de la couche tient : toutes, jusqu'à ce que la carte ait fini (sans carte, aucune).
fn tenues(recording: &Recording, tailles: usize) -> usize {
    recording_host(recording.back()).map_or(0, |_| tailles)
}

/// La carte a fini la liste de la couche : elle se ferme et se rouvre, comme entre deux images, et ne tient plus rien.
fn finie(recording: &Recording) {
    // (d'un allocateur, seule sa présence est regardée)
    let allocateur: This = std::ptr::NonNull::<u64>::dangling().as_ptr().cast_const().cast();
    super::super::close(recording.back());
    super::super::reset(recording.back(), allocateur, std::ptr::null());
}

/// Chaque lot se fait là où le jeu l'a demandé, dans la liste de la couche, et n'est plus en route après.
#[test]
fn un_lot_se_fait_a_sa_place_dans_la_liste() {
    let [a, b] = [0x7D11_0000_1000u64, 0x7D11_0000_2000];
    let (mut liste, recording) = ouverte();
    let vus = Arc::new(Mutex::new(Vec::new()));
    let dire = |at: u64| {
        let vus = vus.clone();
        // (combien de repères la liste a déjà)
        lot_qui_dit(&[at], move |list| {
            // SAFETY: la liste de la couche, que ce fil est seul à toucher.
            let avant = unsafe { super::super::recording(list as This) }.uploads.len();
            vus.lock().unwrap().push((at, list, avant, est_en_route(at)));
        })
    };
    let this = nom(&liste);
    assert!(structures(this, Box::new(dire(a))).is_ok());
    assert!(liste.thin.get_mut().unwrap().words.is_empty(), "remis tout de suite");
    repere(liste.thin.get_mut().unwrap());
    repere(liste.thin.get_mut().unwrap());
    assert!(structures(this, Box::new(dire(b))).is_ok());
    repere(liste.thin.get_mut().unwrap());
    liste.thin.get_mut().unwrap().hand_over();
    assert!(est_en_route(a) && est_en_route(b));
    assert!(recording.run(false).is_none());
    let dedans = recording.back() as usize;
    assert_ne!(dedans, 0);
    assert_eq!(*vus.lock().unwrap(), [(a, dedans, 0, true), (b, dedans, 2, true)]);
    assert!(!est_en_route(a) && !est_en_route(b));
}

/// Des lots que rien ne sépare partent en un seul ordre, sans rien remettre de plus ; un appel entre deux les sépare, et
/// une structure du haut part seule.
#[test]
fn des_lots_qui_se_suivent_partent_ensemble() {
    let at = |i: u64| 0x7D16_0000_0000u64 + i * 0x1000;
    let (mut liste, recording) = ouverte();
    let vus = Arc::new(Mutex::new(Vec::new()));
    let dire = |i: u64| {
        let vus = vus.clone();
        lot_qui_dit(&[at(i)], move |_| vus.lock().unwrap().push((i, ordre())))
    };
    let this = nom(&liste);
    let remis = || recording.handed.load(Acquire);
    for i in 0..3 {
        assert!(structures(this, Box::new(dire(i))).is_ok());
        assert_eq!(remis(), 1, "un seul mot pour les trois");
    }
    repere(liste.thin.get_mut().unwrap());
    assert!(structures(this, Box::new(dire(3))).is_ok());
    assert!(structures(this, Box::new(du_haut(dire(4)))).is_ok());
    assert!(structures(this, Box::new(dire(5))).is_ok());
    assert_eq!(remis(), 2);
    assert!((0..6).all(|i| est_en_route(at(i))));
    assert!(recording.run(false).is_none());
    assert!(!(0..6).any(|i| est_en_route(at(i))));
    let vus = vus.lock().unwrap();
    assert_eq!(vus.iter().map(|v| v.0).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    let ordres: Vec<bool> = vus.windows(2).map(|v| v[0].1 == v[1].1).collect();
    assert_eq!(ordres, [true, true, false, false, false]);
    // Le fil de la liste est passé : le suivant recommence un groupe.
    drop(vus);
    assert!(structures(this, Box::new(dire(6))).is_ok());
    assert_eq!(remis(), 3);
    liste.thin.get_mut().unwrap().begin(0, std::ptr::null());
    assert!(recording.run(false).is_none());
    assert!(!est_en_route(at(6)));
}

/// Réunis, des lots que seules des barrières et des tailles séparent partent en un seul ordre, dans le leur ; un vrai appel
/// ou une structure du haut les arrête. Coupé, une barrière suffit. Rien de ce qui est entre eux ne se perd.
#[test]
fn des_lots_que_des_barrieres_separent_partent_ensemble() {
    for reunis in [false, true] {
        reunir(reunis);
        let at = |i: u64| 0x7D1A_0000_0000u64 + u64::from(reunis) * 0x100_0000 + i * 0x1000;
        let (mut liste, recording) = ouverte();
        let vus = Arc::new(Mutex::new(Vec::new()));
        let dire = |i: u64| {
            let vus = vus.clone();
            lot_qui_dit(&[at(i)], move |_| vus.lock().unwrap().push((i, ordre())))
        };
        let garde = Arc::new(7u64);
        let this = nom(&liste);
        let entre = |liste: &mut Box<List>| {
            let front = liste.thin.get_mut().unwrap();
            front.put(BARRIER, &[0]);
            front.put(TAILLE, &[0, Box::into_raw(Box::new(Taille { a_garder: (garde.clone(), 0) })) as u64]);
            front.put(BARRIER, &[0]);
        };
        assert!(structures(this, Box::new(dire(0))).is_ok());
        entre(&mut liste);
        assert!(structures(this, Box::new(dire(1))).is_ok());
        entre(&mut liste);
        assert!(structures(this, Box::new(dire(2))).is_ok());
        repere(liste.thin.get_mut().unwrap());
        assert!(structures(this, Box::new(dire(3))).is_ok());
        entre(&mut liste);
        assert!(structures(this, Box::new(du_haut(dire(4)))).is_ok());
        assert_eq!(Arc::strong_count(&garde), 4);
        assert!(recording.run(false).is_none());
        assert_eq!(Arc::strong_count(&garde), 1 + tenues(&recording, 3));
        let vus = vus.lock().unwrap();
        assert_eq!(vus.iter().map(|v| v.0).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        let ordres: Vec<bool> = vus.windows(2).map(|v| v[0].1 == v[1].1).collect();
        assert_eq!(ordres, [reunis, reunis, false, false]);
        // SAFETY: la liste de la couche, que ce fil est seul à toucher.
        assert_eq!(unsafe { super::super::recording(recording.back()) }.uploads.len(), 1);
        assert!(!(0..5).any(|i| est_en_route(at(i))));
        finie(&recording);
        assert_eq!(Arc::strong_count(&garde), 1);
    }
}

/// Un lot que le jeu écrit pendant qu'on fait ceux d'avant part avec eux, sans rien remettre de plus.
#[test]
fn un_lot_qui_arrive_pendant_les_autres_les_rejoint() {
    let [a, b] = [0x7D17_0000_1000u64, 0x7D17_0000_2000];
    let (liste, recording) = ouverte();
    let this = nom(&liste) as usize;
    let vus = Arc::new(Mutex::new(Vec::new()));
    let (premier, second) = (vus.clone(), vus.clone());
    let second = Box::new(lot_qui_dit(&[b], move |_| second.lock().unwrap().push((b, ordre()))));
    let premier = lot_qui_dit(&[a], move |_| {
        premier.lock().unwrap().push((a, ordre()));
        assert!(structures(this as This, second).is_ok());
    });
    assert!(structures(this as This, Box::new(premier)).is_ok());
    assert!(recording.run(false).is_none());
    assert_eq!(recording.handed.load(Acquire), 1);
    let vus = vus.lock().unwrap();
    assert_eq!(vus.iter().map(|v| v.0).collect::<Vec<_>>(), [a, b]);
    assert_ne!(vus[0].1, vus[1].1);
    assert!(!est_en_route(a) && !est_en_route(b));
}

/// Un appel fait hors de la suite écrite, entre deux lots : le second ne passe pas devant.
#[test]
fn un_lot_ne_passe_pas_devant_un_appel_exterieur() {
    let [a, b] = [0x7D18_0000_1000u64, 0x7D18_0000_2000];
    let mut liste = fermee();
    liste.thin.get_mut().unwrap().begin(0, std::ptr::null());
    let this = nom(&liste);
    assert!(structures(this, Box::new(lot(&[a]))).is_ok());
    let dedans = super::for_external(this);
    assert!(!dedans.is_null() && !est_en_route(a), "les lots d'avant sont faits");
    let recording = liste.thin.get_mut().unwrap().recording.clone().unwrap();
    let remis = recording.handed.load(Acquire);
    assert!(structures(this, Box::new(lot(&[b]))).is_ok());
    assert_eq!(recording.handed.load(Acquire), remis + 1);
    attendre([b]);
    assert!(!est_en_route(b));
}

/// Une liste que le jeu recommence ou rend sans l'envoyer : ses lots ne se font pas, et personne ne les attend.
#[test]
fn un_lot_part_avec_sa_liste() {
    let [remis, garde] = [0x7D12_0000_1000u64, 0x7D12_0000_2000];
    let (mut liste, recording) = ouverte();
    let faits = Arc::new(AtomicU64::new(0));
    let compter = |at: u64| {
        let faits = faits.clone();
        lot_qui_dit(&[at], move |_| {
            faits.fetch_add(1, SeqCst);
        })
    };
    assert!(structures(nom(&liste), Box::new(compter(remis))).is_ok());
    // Un autre écrit mais pas remis : le jeu recommence sa liste avant.
    let mut pas_remis = compter(garde);
    let route: Arc<dyn crate::rt::hnh_derriere::EnRoute> = Arc::new(EnRoute(recording.clone()));
    pas_remis.inscrire(&route);
    drop(route);
    let front = liste.thin.get_mut().unwrap();
    front.put(super::STRUCTURES, &[Arc::into_raw(Groupe::neuf(Box::new(pas_remis))) as u64]);
    assert!(est_en_route(garde));
    front.begin(0, std::ptr::null());
    assert!(!est_en_route(garde), "jeté avec les appels pas remis");
    assert!(est_en_route(remis), "à celui qui traduit de le jeter");
    assert!(recording.run(false).is_none());
    assert!(!est_en_route(remis));
    assert_eq!(faits.load(SeqCst), 0);
}

/// Attendre une structure fait traduire sa liste jusqu'à elle, par ce fil si aucun autre ne l'a prise.
#[test]
fn attendre_une_structure_fait_avancer_sa_liste() {
    let [a, b] = [0x7D13_0000_1000u64, 0x7D13_0000_2000];
    let mut liste = fermee();
    liste.thin.get_mut().unwrap().begin(0, std::ptr::null());
    let (dire, entendre) = mpsc::channel();
    for at in [a, b] {
        let dire = dire.clone();
        assert!(structures(nom(&liste), Box::new(lot_qui_dit(&[at], move |_| dire.send(at).unwrap()))).is_ok());
    }
    attendre([a]);
    assert!(!est_en_route(a));
    assert_eq!(entendre.try_recv(), Ok(a));
    attendre([b]);
    assert_eq!(entendre.try_recv(), Ok(b));
}

/// Un fil attend la première structure d'une liste où le jeu écrit deux autres appels pendant ce temps : combien il en a
/// traduit de trop. `voulue` : l'envoi attend déjà cette liste.
fn de_trop(essai: u64, voulue: bool) -> u64 {
    std::thread_local!(static JE_L_ATTENDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    let [a, b, c] = [1, 2, 3].map(|i| 0x7D19_0000_0000u64 + essai * 0x1_0000 + i * 0x1000);
    let (mut liste, recording) = ouverte();
    let this = nom(&liste);
    let de_trop = Arc::new(AtomicU64::new(0));
    let compter = de_trop.clone();
    let ici = this as usize;
    let premier = lot_qui_dit(&[a], move |_| {
        for at in [b, c] {
            // SAFETY: la liste de l'essai, que ce fil est seul à toucher.
            repere(unsafe { &mut *(ici as *mut List) }.thin.get_mut().unwrap());
            let compter = compter.clone();
            let suivant = lot_qui_dit(&[at], move |_| {
                compter.fetch_add(u64::from(JE_L_ATTENDS.get()), SeqCst);
            });
            assert!(structures(ici as This, Box::new(suivant)).is_ok());
        }
    });
    assert!(structures(this, Box::new(premier)).is_ok());
    recording.required.store(voulue, SeqCst);
    JE_L_ATTENDS.set(true);
    assert!(recording.run_slice(None, Some(recording.handed.load(Acquire))).is_none());
    JE_L_ATTENDS.set(false);
    assert!(!est_en_route(a));
    attendre([b, c]);
    assert!(!est_en_route(b) && !est_en_route(c));
    liste.thin.get_mut().unwrap().hand_over();
    recording.wait(false);
    assert_eq!(recording.translated.load(Acquire), recording.handed.load(Acquire));
    de_trop.load(SeqCst)
}

/// Le fil qui attend une structure traduit la liste d'un autre jusqu'à elle, et pas ce que l'autre y ajoute pendant ce
/// temps : la suite retourne dans la file des traducteurs.
#[test]
fn attendre_une_structure_ne_traduit_pas_la_suite() {
    // (la file occupée par un autre essai, il fait un morceau de plus : on recommence)
    assert!((0..20).any(|essai| de_trop(essai, false) == 0), "le fil qui attendait a aussi traduit la suite");
}

/// Sauf si l'envoi attend déjà la liste : il ne la cherche plus dans la file, elle se fait jusqu'au bout.
#[test]
fn une_liste_que_l_envoi_attend_n_est_pas_remise() {
    assert_eq!(de_trop(20, true), 2);
}

/// Une taille écrite dans une liste se rend une fois et une seule. Traduite, la liste de la couche la tient jusqu'à ce que la
/// carte ait fini, comme celle d'une copie ordinaire ; abandonnée après l'avoir remise, ou recommencée avant, personne.
#[test]
fn une_taille_ecrite_se_rend_une_fois() {
    let [traduite, abandonnee, pas_remise] = [7u64, 8, 9].map(Arc::new);
    let combien = |garde: &Arc<u64>| Arc::strong_count(garde);
    let ecrire = |liste: &mut Box<List>, garde: &Arc<u64>| {
        let taille = Box::new(Taille { a_garder: (garde.clone(), 0) });
        liste.thin.get_mut().unwrap().put(TAILLE, &[0, Box::into_raw(taille) as u64]);
    };
    let (mut liste, recording) = ouverte();
    ecrire(&mut liste, &traduite);
    liste.thin.get_mut().unwrap().hand_over();
    assert_eq!(combien(&traduite), 2);
    assert!(recording.run(false).is_none());
    assert_eq!(combien(&traduite), 1 + tenues(&recording, 1), "la carte peut encore la lire");
    finie(&recording);
    assert_eq!(combien(&traduite), 1, "la carte a fini");
    // (une autre liste : une fois traduite, la première retourne dans la file des traducteurs)
    let (mut liste, recording) = ouverte();
    ecrire(&mut liste, &abandonnee);
    liste.thin.get_mut().unwrap().hand_over();
    ecrire(&mut liste, &pas_remise);
    assert_eq!([combien(&abandonnee), combien(&pas_remise)], [2, 2]);
    liste.thin.get_mut().unwrap().begin(0, std::ptr::null());
    assert_eq!([combien(&abandonnee), combien(&pas_remise)], [2, 1]);
    assert!(recording.run(false).is_none());
    assert_eq!(combien(&abandonnee), 1);
}

/// Un tampon du jeu sur `mots`, à une adresse à lui.
fn tampon(mots: &[u64; 4]) -> This {
    let description = [1u64, 0, 32, 1 | 1 << 32 | 1 << 48, 1 << 32, 1 << 32, 0];
    let iid = crate::object::guid(0x696442be, 0xa72e, 0x4059, [0xbc, 0x79, 0x5b, 0x5c, 0x98, 0x04, 0x0f, 0xad]);
    let (rien, mut fait) = (std::ptr::null(), std::ptr::null());
    let at = mots.as_ptr() as u64;
    assert_eq!(crate::resource::create_at_address(rien, at, description.as_ptr().cast(), 0, std::ptr::null(), &iid, &mut fait), S_OK);
    fait
}

/// La recopie que le jeu écrit (`CopyBufferRegion`) garde la taille que sa place donne pendant l'appel, même si la place ressert
/// avant qu'on la traduise. Quatre octets, une place qui ne promet rien, une place à cheval sur la fin du tampon, ou le réglage
/// coupé : une copie comme les autres.
#[test]
fn la_recopie_du_jeu_garde_la_taille_de_son_appel() {
    let (places, relu) = ([0u64; 4], [0u64; 4]);
    let (passage, releve) = (tampon(&places), tampon(&relu));
    let place = &raw const places[1] as u64;
    let (mut liste, recording) = ouverte();
    let this = nom(&liste);
    let recopier = |vers: u64, de: u64, octets: u64| super::copy_buffer_region(this, releve, vers, passage, de, octets);
    let promises = avec(true, || {
        let promises = [(0, 65536), (8, 131072)].map(|(vers, entiere)| {
            let taille = promise(place, entiere);
            recopier(vers, 8, 8);
            taille
        });
        recopier(16, 8, 4);
        recopier(16, 0, 8);
        recopier(28, 8, 8);
        promises
    });
    avec(false, || recopier(16, 8, 8));
    let front = liste.thin.get_mut().unwrap();
    let copie = Plain::COPY_BUFFER as u64;
    // (une liste commence par un mot à elle)
    let ecrits: Vec<_> = commands(&front.words).filter(|&(op, _)| op == TAILLE || op == copie).collect();
    assert_eq!(ecrits.iter().map(|e| e.0).collect::<Vec<_>>(), [TAILLE, TAILLE, copie, copie, copie, copie]);
    for (i, (&(_, mots), promise)) in ecrits.iter().zip(&promises).enumerate() {
        // SAFETY: les tailles que cette liste vient d'écrire, pas encore traduites.
        let ecrite = unsafe { &*(mots[1] as *const Taille) };
        assert_eq!((mots[0], ecrite.a_garder.1), (&raw const relu[i] as u64, promise.1));
        // SAFETY: une adresse que ce qu'on garde avec elle tient en vie.
        assert_eq!(unsafe { std::ptr::read_volatile(promise.1 as *const u64) }, [65536, 131072][i]);
    }
    oublier(place);
    let combien = || promises.each_ref().map(|t| Arc::strong_count(&t.0));
    assert_eq!(combien(), [2, 2]);
    front.hand_over();
    assert!(recording.run(false).is_none());
    assert_eq!(combien(), [1 + tenues(&recording, 1); 2]);
    finie(&recording);
    assert_eq!(combien(), [1, 1]);
    liste.thin.get_mut().unwrap().begin(0, std::ptr::null());
    for objet in [passage, releve] {
        // SAFETY: l'entrée 2 de tout objet donné au jeu.
        let rendre: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(entree(objet, 2)) };
        rendre(objet);
    }
}

/// Une liste fermée, ou dont les appels ne sont pas écrits, rend le lot : il est à faire sur place.
#[test]
fn une_liste_pas_ecrite_rend_le_lot() {
    let at = 0x7D14_0000_1000u64;
    let (fermee, la_notre) = (fermee(), super::super::back_list_boxed(0));
    for liste in [nom(&fermee), nom(&la_notre), std::ptr::null()] {
        assert!(structures(liste, Box::new(lot(&[at]))).is_err());
        assert!(!est_en_route(at));
    }
}

/// Un fil qui récrit une table que le traducteur attend de lire ne l'attend pas à son tour.
#[test]
fn un_fil_qui_recrit_une_table_n_attend_pas() {
    let at = 0x7D15_0000_1000u64;
    let (liste, recording) = ouverte();
    assert!(structures(nom(&liste), Box::new(lot(&[at]))).is_ok());
    let avant = sans_attendre();
    {
        let _recrit = Rewriting::begin();
        attendre([at]);
    }
    assert!(est_en_route(at));
    assert!(sans_attendre() > avant);
    EnRoute(recording.clone()).0.run(false);
    EnRoute(recording).attendre();
    assert!(!est_en_route(at));
}
