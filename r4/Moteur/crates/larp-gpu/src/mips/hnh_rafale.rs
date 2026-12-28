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
