//! Banc HNH (essais seulement) : une rafale de niveaux de textures sur la vraie
//! carte, sans le jeu. Le jeu demande d'un coup des centaines de niveaux plus
//! fins ; douze lecteurs les posent ; pendant ce temps le fil d'envoi prepare
//! ses envois. On mesure ce que ce fil y passe et le temps de la carte, puis on
//! relit des textures pour verifier leurs octets.
//!
//! Seul, sur un PC au repos :
//! `larp_gpu-xxxx.exe mips::hnh_rafale::banc --exact --ignored --nocapture`
//! Reglages : HNH_RAFALE_TEXTURES (300), HNH_RAFALE_TOURS (24), HNH_RAFALE_US
//! (200 : travail d'un lecteur par morceau), HNH_RAFALE_CADENCE_US (2000).
//!
//! Hors du banc : les vues du jeu refaites apres chaque niveau (aucune vue ici)
//! et les listes du jeu.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::host::hnh_rafale_envoi::{self, Envoi};

const LECTEURS: usize = 12;
const MORCEAU: usize = 48 << 10;
const CHAUFFE: usize = 4;
/// i9-14900KF : 0 a 15 les coeurs rapides, 16 a 31 les economes.
const RAPIDES: usize = 0x0000_FFFF;
const ECONOMES: usize = 0xFFFF_0000;

fn nombre(nom: &str, defaut: usize) -> usize {
    std::env::var(nom).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(defaut)
}

fn lier(masque: usize) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    // SAFETY: notre propre fil.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), masque) };
}

fn lier_fond(_: bool) {
    lier(ECONOMES);
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// La description de console d'une texture 2D carree, chaine complete, tuiles
/// de 64 Kio (celle des essais du moteur, `allocation_tests`).
fn cle(cote: u32, format: u32) -> [u32; 14] {
    let niveaux = 32 - cote.leading_zeros();
    [3, 0, 0, 0, cote, 0, cote, niveaux << 16 | 1, format, 1, 0, 0x109, 0, 0]
}

struct Texture {
    handle: u64,
    /// Le debut du niveau 0 dans l'image de console, et la fin de l'image.
    haut: u64,
    entier: u64,
}

impl Texture {
    /// Donnee par le jeu sans son niveau 0.
    fn nouvelle(i: usize) -> Self {
        // BC7, BC7, BC1, BC5 : 512 Kio de niveau 0 en moyenne.
        let (cote, format) = [(1024, 98), (512, 98), (1024, 71), (512, 83)][i % 4];
        let desc = cle(cote, format);
        let shape = crate::texevents::handle_shape(&desc, 0).expect("une forme de console");
        let layout = shape.layout();
        let (haut, entier) = (layout.mips[0].offset, layout.size);
        assert!(haut > 0 && haut < entier, "le niveau 0 est a la fin");
        let handle = hand_out(&Range {
            kind: Kind::InPlace,
            texinfo: 0x1000 + i,
            class: 0,
            desc,
            first: 1,
            size: entier,
            cpu_read: false,
            shifted: false,
            content: None,
        });
        Self { handle, haut, entier }
    }
}

struct Morceau {
    into: Destination,
    at: usize,
    len: usize,
    octet: u8,
}

struct Lecteurs {
    file: Mutex<VecDeque<Morceau>>,
    reveil: Condvar,
    fin: AtomicBool,
    restants: AtomicUsize,
    travail: Duration,
}

impl Lecteurs {
    fn tourner(&self) {
        lier(ECONOMES);
        loop {
            let m = {
                let mut file = self.file.lock().unwrap();
                loop {
                    if let Some(m) = file.pop_front() {
                        break m;
                    }
                    if self.fin.load(Ordering::Acquire) {
                        return;
                    }
                    file = self.reveil.wait(file).unwrap();
                }
            };
            let debut = Instant::now();
            // SAFETY: la memoire est tenue par `into`, et ce morceau n'est ecrit
            // que par ce lecteur.
            unsafe { std::ptr::write_bytes(m.at as *mut u8, m.octet, m.len) };
            // Le reste de la lecture et de la decompression, imite.
            while debut.elapsed() < self.travail {
                std::hint::spin_loop();
            }
            landed(m.into, true);
            self.restants.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// Ce que fait le fil du jeu : une lecture de `[de, a)`, en morceaux.
    fn demander(&self, t: &Texture, de: u64, a: u64, octet: u8) {
        let debut = read_into(t.handle, de, a - de) as usize;
        let fin = debut + (a - de) as usize;
        let mut lot = Vec::new();
        let mut at = debut;
        while at < fin {
            let len = MORCEAU.min(fin - at);
            lot.push(Morceau { into: destination(at, len), at, len, octet });
            at += len;
        }
        self.restants.fetch_add(lot.len(), Ordering::AcqRel);
        self.file.lock().unwrap().extend(lot);
        self.reveil.notify_all();
        issued(t.handle);
    }

    fn calme(&self, textures: &[Texture]) -> bool {
        self.restants.load(Ordering::Acquire) == 0 && !textures.iter().any(|t| reads_pending(t.handle))
    }
}

/// Arrete les fils meme si le banc echoue.
struct Fin<'a>(&'a Lecteurs, &'a AtomicBool);

impl Drop for Fin<'_> {
    fn drop(&mut self) {
        self.1.store(true, Ordering::Release);
        self.0.fin.store(true, Ordering::Release);
        let _file = self.0.file.lock().unwrap_or_else(|e| e.into_inner());
        self.0.reveil.notify_all();
    }
}

#[derive(Clone, Copy, Default)]
struct Mesure {
    envois: usize,
    /// Le pire `texture_send`, leur somme, le pire rendu, leur somme (ms).
    pire: f64,
    somme: f64,
    rendu_pire: f64,
    rendu: f64,
    /// De la premiere demande au dernier envoi, puis ce que la carte garde.
    duree: f64,
    carte: f64,
}

impl Mesure {
    fn noter(&mut self, (prepare, rendu): (Duration, Duration)) {
        self.envois += 1;
        self.pire = self.pire.max(ms(prepare));
        self.somme += ms(prepare);
        self.rendu_pire = self.rendu_pire.max(ms(rendu));
        self.rendu += ms(rendu);
    }

    fn valeurs(&self) -> [f64; 7] {
        [self.envois as f64, self.pire, self.somme, self.rendu_pire, self.rendu, self.duree, self.carte]
    }
}

const COLONNES: [&str; 7] =
    ["envois", "pire_ms", "somme_ms", "rendu_pire_ms", "rendu_ms", "duree_ms", "carte_ms"];

fn changer(l: &Lecteurs, textures: &[Texture], octet: Option<u8>) {
    for t in textures {
        match octet {
            Some(octet) => {
                set_levels(t.handle, 0);
                l.demander(t, t.haut, t.entier, octet);
            }
            None => {
                set_levels(t.handle, 1);
                issued(t.handle);
            }
        }
    }
}

/// La rafale pendant que le fil d'envoi continue, comme en jeu.
fn melee(e: &mut Envoi, l: &Lecteurs, textures: &[Texture], octet: Option<u8>, cadence: Duration) -> Mesure {
    let demandees = AtomicBool::new(false);
    let mut m = Mesure::default();
    let debut = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            lier(RAPIDES);
            changer(l, textures, octet);
            demandees.store(true, Ordering::Release);
        });
        loop {
            let prochain = Instant::now() + cadence;
            // Lu avant l'envoi : le dernier emporte tout.
            let dernier = demandees.load(Ordering::Acquire) && l.calme(textures);
            m.noter(e.envoyer());
            if dernier {
                break;
            }
            while Instant::now() < prochain {
                std::hint::spin_loop();
            }
        }
    });
    m.duree = ms(debut.elapsed());
    m.carte = ms(e.attendre());
    m
}

/// Tout est pose d'abord : un seul envoi, sans personne d'autre.
fn d_un_coup(e: &mut Envoi, l: &Lecteurs, textures: &[Texture], octet: Option<u8>) -> Mesure {
    let mut m = Mesure::default();
    let debut = Instant::now();
    changer(l, textures, octet);
    while !l.calme(textures) {
        std::thread::sleep(Duration::from_micros(200));
    }
    m.duree = ms(debut.elapsed());
    m.noter(e.envoyer());
    m.carte = ms(e.attendre());
    m
}

/// Relit le niveau 0 de la carte : chaque octet est celui de la rafale.
fn verifier(host: &crate::host::Host, t: &Texture, octet: u8) {
    let (premier, texture) = with_mips(|m| {
        let r = mip_record(m, t.handle).ok().expect("une texture du banc");
        let (premier, _, texture) = r.shown.clone().expect("une texture montree");
        (premier, texture)
    });
    assert_eq!(premier, 0, "le niveau 0 est montre");
    let (mut f, rangees, utiles, total) = footprint(texture.desc(), 0).expect("une empreinte");
    f.Offset = 0;
    let octets = host.read_now(texture.made().expect("texture faite"), &[(0, f)], total).expect("relue");
    for rangee in 0..rangees as usize {
        let at = rangee * f.Footprint.RowPitch as usize;
        assert!(
            octets[at..at + utiles as usize].iter().all(|&o| o == octet),
            "octets faux a la rangee {rangee}"
        );
    }
}

#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc() {
    let host = crate::host::offline_host().expect("une carte D3D12");
    hnh_rafale_envoi::fils_de_fond(lier_fond);
    let combien = nombre("HNH_RAFALE_TEXTURES", 300);
    let tours = nombre("HNH_RAFALE_TOURS", 24);
    let cadence = Duration::from_micros(nombre("HNH_RAFALE_CADENCE_US", 2000) as u64);
    let lecteurs = Lecteurs {
        file: Mutex::new(VecDeque::new()),
        reveil: Condvar::new(),
        fin: AtomicBool::new(false),
        restants: AtomicUsize::new(0),
        travail: Duration::from_micros(nombre("HNH_RAFALE_US", 200) as u64),
    };
    let arret = AtomicBool::new(false);
    let mut mesures: Vec<(&str, Mesure)> = Vec::new();
    println!("RAFALE;phase;tour;{}", COLONNES.join(";"));
    std::thread::scope(|s| {
        let _fin = Fin(&lecteurs, &arret);
        for _ in 0..LECTEURS {
            s.spawn(|| lecteurs.tourner());
        }
        // Les images du jeu, a 60 par seconde : l'entretien des textures n'est
        // fait qu'une fois par image.
        s.spawn(|| {
            let mut jeton = 0u64;
            while !arret.load(Ordering::Acquire) {
                crate::frame::wait(std::ptr::null(), 0, 1000, std::ptr::null(), 0, &mut jeton);
            }
        });
        lier(RAPIDES);
        let mut e = Envoi::nouveau(host);
        let textures: Vec<Texture> = (0..combien).map(Texture::nouvelle).collect();
        for t in &textures {
            lecteurs.demander(t, 0, t.haut, 0x11);
        }
        while !lecteurs.calme(&textures) {
            std::thread::sleep(Duration::from_millis(1));
        }
        e.envoyer();
        e.attendre();
        for tour in 0..CHAUFFE + tours {
            let octet = (tour * 2 + 0x21) as u8;
            for (phase, monter, melees) in [
                ("montee en jeu", true, true),
                ("descente en jeu", false, true),
                ("montee d un coup", true, false),
                ("descente d un coup", false, false),
            ] {
                let octet = monter.then_some(octet + u8::from(!melees));
                let m = if melees {
                    melee(&mut e, &lecteurs, &textures, octet, cadence)
                } else {
                    d_un_coup(&mut e, &lecteurs, &textures, octet)
                };
                if let Some(octet) = octet {
                    for t in textures.iter().skip(tour % 7).step_by(37) {
                        verifier(host, t, octet);
                    }
                }
                if tour >= CHAUFFE {
                    let v: Vec<String> = m.valeurs().iter().map(|v| format!("{v:.3}")).collect();
                    println!("RAFALE;{phase};{};{}", tour - CHAUFFE, v.join(";"));
                    mesures.push((phase, m));
                }
            }
        }
        for t in &textures {
            release(t.handle);
        }
        e.envoyer();
        e.attendre();
    });
    println!("RESUME;phase;mesure;mediane;p90;max");
    for phase in ["montee en jeu", "descente en jeu", "montee d un coup", "descente d un coup"] {
        for (i, nom) in COLONNES.iter().enumerate() {
            let mut v: Vec<f64> =
                mesures.iter().filter(|(p, _)| *p == phase).map(|(_, m)| m.valeurs()[i]).collect();
            v.sort_by(f64::total_cmp);
            let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
            println!("RESUME;{phase};{nom};{:.3};{:.3};{:.3}", q(0.5), q(0.9), q(1.0));
        }
    }
}

/// Une texture carrée de `cote`, donnée par le jeu à partir du niveau `premier`.
fn donnee(i: usize, cote: u32, premier: u32) -> Texture {
    let format = [98, 98, 71, 83][i % 4];
    let desc = cle(cote, format);
    let shape = crate::texevents::handle_shape(&desc, 0).expect("une forme de console");
    let (haut, entier) = (shape.layout().mips[0].offset, shape.layout().size);
    assert!(haut > 0 && haut < entier, "HNH_MAINS_COTE trop petit : le niveau 0 est dans le meme bloc que les autres");
    let range = Range { kind: Kind::InPlace, texinfo: 0x9000 + i, class: 0, desc, first: premier, size: entier, cpu_read: false, shifted: false, content: None };
    Texture { handle: hand_out(&range), haut, entier }
}

/// La vue que le jeu écrit pour `t` à partir du niveau `premier`, dans la place `place`.
fn vue(i: usize, cote: u32, t: &Texture, premier: u32, place: u64) {
    let format = [98, 98, 71, 83][i % 4];
    let niveaux = 32 - cote.leading_zeros();
    let (bas, haut) = (t.handle as u32, (t.handle >> 32) as u32);
    let desc = [format, 4, 0x1688, 0, premier, niveaux - premier, 0, 0, 0, 0, bas, haut, 0, 0, 0, 0];
    crate::descriptor::create_placed_srv(std::ptr::null(), &cle(cote, format), &desc, place);
}

/// Chaque octet des niveaux 0 et 1 de la carte.
fn octets_justes(host: &crate::host::Host, t: &Texture, premier: u32, attendus: &[u8]) -> usize {
    let texture = with_mips(|m| {
        let r = mip_record(m, t.handle).ok().expect("une texture du banc");
        let (montre, _, texture) = r.shown.clone().expect("une texture montree");
        assert_eq!(montre, premier, "le premier niveau montre");
        texture
    });
    for (sous, &octet) in attendus.iter().enumerate() {
        let (mut f, rangees, utiles, total) = footprint(texture.desc(), sous as u32).expect("une empreinte");
        f.Offset = 0;
        let octets = host.read_now(texture.made().expect("texture faite"), &[(sous as u32, f)], total).expect("relue");
        for rangee in 0..rangees as usize {
            let at = rangee * f.Footprint.RowPitch as usize;
            assert!(octets[at..at + utiles as usize].iter().all(|&o| o == octet), "niveau {sous}, rangee {rangee} : pas {octet:#x}");
        }
    }
    use windows::core::Interface;
    texture.made().expect("texture faite").as_raw() as usize
}

fn mediane(v: &[f64]) -> [f64; 3] {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    [0.5, 0.0, 1.0].map(|p| v[((v.len() - 1) as f64 * p).round() as usize])
}

/// `LARP_HNH_TEXTURES_MAINS` contre le chemin d'avant, un tour sur deux : une rafale de premières textures, puis les mêmes
/// montées d'un niveau, chacune montrée par des places d'un vrai tas de vues. Le temps du fil d'envoi ; et, à chaque tour,
/// les octets de la carte et la texture que chaque place montre.
///
/// Aucune vraie carte : `HNH_SANS_CARTE=1 HNH_CARTE_LOGICIELLE=1`, et `LARP_GPU_DETILE=0` comme en jeu (une conversion par la carte
/// garde le chemin d'avant : l'essai s'arrête alors au premier tour à plusieurs). Réglages : HNH_MAINS_TEXTURES (600), HNH_MAINS_COTE
/// (512, le plus petit qui sépare le niveau 0 des autres pour les trois formats), HNH_MAINS_PLACES (3 par texture), HNH_MAINS_TOURS (8 de chaque). Avec `LARP_D3D12_DEBUG=1`, Direct3D contrôle aussi l'état de
/// chaque texture à chaque copie : le moindre reproche arrête l'essai. HNH_MAINS_PANNE=1 casse le chemin neuf : il doit s'arrêter.
#[test]
#[ignore = "banc HNH : une carte, la logicielle de Windows suffit"]
fn a_plusieurs() {
    let host = crate::host::offline_host().expect("une carte D3D12");
    let combien = nombre("HNH_MAINS_TEXTURES", 600);
    let cote = nombre("HNH_MAINS_COTE", 512) as u32;
    let par_texture = nombre("HNH_MAINS_PLACES", 3);
    let tours = nombre("HNH_MAINS_TOURS", 8);
    // Le chemin neuf cassé exprès : l'essai doit s'arrêter.
    crate::host::hnh_mains::PANNE.store(nombre("HNH_MAINS_PANNE", 0) != 0, Ordering::Relaxed);
    let lecteurs = Lecteurs {
        file: Mutex::new(VecDeque::new()),
        reveil: Condvar::new(),
        fin: AtomicBool::new(false),
        restants: AtomicUsize::new(0),
        travail: Duration::ZERO,
    };
    let arret = AtomicBool::new(false);
    let tas = crate::descriptor::hnh_tas_de_vues((combien * par_texture + 64) as u32);
    let host_tas = tas.host().expect("le tas de la carte");
    let place = |i: usize, k: usize| tas.handle((i * par_texture + k) as u32).expect("une place");
    let mut temps: [[Vec<f64>; 2]; 2] = Default::default();
    std::thread::scope(|s| {
        let _fin = Fin(&lecteurs, &arret);
        for _ in 0..4 {
            s.spawn(|| lecteurs.tourner());
        }
        s.spawn(|| {
            let mut jeton = 0u64;
            while !arret.load(Ordering::Acquire) {
                crate::frame::wait(std::ptr::null(), 0, 1000, std::ptr::null(), 0, &mut jeton);
            }
        });
        let mut e = Envoi::nouveau(host);
        println!("MAINS;couche de contrôle de Direct3D : {}", if e.controle() { "oui" } else { "non" });
        let calme = |textures: &[Texture]| {
            while !lecteurs.calme(textures) {
                std::thread::sleep(Duration::from_micros(200));
            }
        };
        for tour in 0..2 * (tours + 1) {
            let mains = tour % 2 == 1;
            let _ = crate::host::hnh_mains::image();
            *crate::host::hnh_mains::ESSAI.lock().unwrap() = Some(mains);
            let (bas, dessus) = ((tour * 2 + 0x21) as u8, (tour * 2 + 0x22) as u8);
            // Les premières textures, sans leur niveau 0, leurs vues écrites avant l'envoi qui les remplit.
            let textures: Vec<Texture> = (0..combien).map(|i| donnee(i, cote, 1)).collect();
            for t in &textures {
                lecteurs.demander(t, 0, t.haut, bas);
            }
            calme(&textures);
            for (i, t) in textures.iter().enumerate() {
                (0..par_texture).for_each(|k| vue(i, cote, t, 1, place(i, k)));
            }
            let (premieres, _) = e.envoyer();
            let journal = crate::host::hnh_mains::image();
            // Le chemin demandé, et pas l'autre : sinon le banc comparerait l'ancien chemin à lui-même.
            assert!(journal.ends_with(&format!("tex_mains={}", u8::from(mains))), "tour {tour} : {journal}");
            e.attendre();
            assert_eq!(host.log_messages(), None, "ce que Direct3D reproche au tour {tour}");
            for (i, t) in textures.iter().enumerate() {
                let montree = octets_justes(host, t, 1, &[bas]);
                for k in 0..par_texture {
                    let (montre, faite) = host_tas.hnh_montre((i * par_texture + k) as u32);
                    assert!(faite && montre == montree, "tour {tour}, texture {i}, place {k} : {montre:#x} et non {montree:#x}");
                }
            }
            // La relecture de l'essai prend une texture au repos sans la passer en source : ce qu'elle se fait reprocher n'est pas à l'envoi.
            let _ = host.log_messages();
            // Montées d'un niveau : une copie de ce qu'elles ont, une pose, et l'échange.
            for t in &textures {
                set_levels(t.handle, 0);
                lecteurs.demander(t, t.haut, t.entier, dessus);
            }
            calme(&textures);
            for (i, t) in textures.iter().enumerate() {
                (0..par_texture).for_each(|k| vue(i, cote, t, 0, place(i, k)));
            }
            let (montees, _) = e.envoyer();
            e.attendre();
            assert_eq!(host.log_messages(), None, "ce que Direct3D reproche au tour {tour}, montée");
            for (i, t) in textures.iter().enumerate() {
                let montree = octets_justes(host, t, 0, &[dessus, bas]);
                for k in 0..par_texture {
                    let (montre, faite) = host_tas.hnh_montre((i * par_texture + k) as u32);
                    assert!(faite && montre == montree, "tour {tour}, montée, texture {i}, place {k} : {montre:#x} et non {montree:#x}");
                }
            }
            let _ = host.log_messages();
            for t in &textures {
                release(t.handle);
            }
            e.envoyer();
            e.attendre();
            if tour >= 2 {
                temps[0][usize::from(mains)].push(ms(premieres));
                temps[1][usize::from(mains)].push(ms(montees));
            }
            println!("MAINS;{tour};{};{:.3};{:.3};{journal}", u8::from(mains), ms(premieres), ms(montees));
        }
        *crate::host::hnh_mains::ESSAI.lock().unwrap() = None;
    });
    for (quoi, t) in ["premieres textures", "montees d'un niveau"].iter().zip(&temps) {
        let [avant, apres] = t.each_ref().map(|v| mediane(v));
        println!(
            "MAINS;{combien} textures;{quoi};avant {:.2} ms [{:.2} a {:.2}];a plusieurs {:.2} ms [{:.2} a {:.2}];{:.2} fois",
            avant[0], avant[1], avant[2], apres[0], apres[1], apres[2], avant[0] / apres[0]
        );
    }
}
