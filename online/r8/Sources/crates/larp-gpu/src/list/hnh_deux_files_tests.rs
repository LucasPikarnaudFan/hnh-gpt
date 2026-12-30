//! HNH : l'ordre des deux files de la carte avec huit fils qui enregistrent, comme dans le jeu quand son calcul à part
//! reste allumé (`LARP_HNH_CALCUL_A_PART`).
//!
//! Seize étapes à la suite, une de dessin puis une de calcul par fil. Chacune attend le jeton de la précédente, lit ce
//! qu'elle vient d'écrire, l'écrit plus loin et donne son jeton : une étape partie trop tôt relit le tour d'avant. Le calcul
//! part tantôt sur une file de calcul du jeu, tantôt sur une seconde ; sur la carte, les deux n'en font qu'une. Les
//! tampons ne sont connus que de l'essai. Le moteur ne les suit pas : seules les attentes que le jeu écrit dans ses listes
//! les ordonnent, comme ce que ses programmes vont chercher eux-mêmes dans ses tas.
//!
//! Sur la carte logicielle de Windows, jamais la vraie : `cargo test -p larp-gpu --lib -- hnh_deux_files`.
//! Sur la vraie carte, le même essai, seul dans son programme et avec les réglages de [`EN_JEU`] :
//! `larp_gpu-xxxx.exe list::hnh_deux_files_tests::les_deux_files_s_attendent --exact --ignored --nocapture`

use std::io::Read;
use std::mem::transmute;
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_QUEUE_DESC, D3D12_COMMAND_LIST_TYPE, D3D12_CPU_PAGE_PROPERTY_WRITE_BACK, D3D12_HEAP_FLAG_NONE,
    D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_CUSTOM, D3D12_HEAP_TYPE_DEFAULT, D3D12_MEMORY_POOL_L0, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_STATE_COMMON, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::hnh_etapes_tests::entree;
use super::{ALLOCATOR_IIDS, LIST_IIDS, PAGEABLE_IIDS, S_OK, This, create_allocator, new_list, with_recording};
use crate::host::Host;
use crate::host::wait_test_support::{QueueGate, SANS_ATTENTE, adapter_name, queue_state};
use crate::object::HRESULT;
use crate::queue::{QUEUE_TEST, Releaser, release_held};
use crate::queues::{COMPUTE, GRAPHICS, async_compute, for_kind, other};

const FILS: usize = 8;
/// L'étape `k` est de dessin si `k` est pair, de calcul sinon ([`GRAPHICS`], [`COMPUTE`]) ; le fil `k / 2` l'enregistre.
const ETAPES: usize = 2 * FILS;
/// Les mots d'une case, 64 Ko.
const MOTS: usize = 1 << 14;
const OCTETS: u64 = 4 * MOTS as u64;
const TOURS: u32 = 24;
/// Ces tours-là, une file est tenue : celle de dessin pendant les quatre premiers, celle de calcul ensuite.
const TENUS: std::ops::Range<u32> = 8..16;
/// Une case que personne n'a encore écrite pendant ce tour.
const RIEN: u32 = u32::MAX;
const LIMITE: Duration = Duration::from_secs(20);

/// Ce qui décide du chemin d'un envoi dans le jeu : les réglages du joueur.
const EN_JEU: [(&str, &str); 4] =
    [("LARP_DEFER_LISTS", "1"), ("LARP_SUBMIT_AHEAD", "1"), ("LARP_OPT_RELEASE_HELD", "1"), ("LARP_THIN_THREADS", "8")];
/// Le chemin le plus court : chaque fil écrit ses listes lui-même, chaque envoi part du fil qui le demande.
const DIRECT: [(&str, &str); 4] =
    [("LARP_DEFER_LISTS", "0"), ("LARP_SUBMIT_AHEAD", "0"), ("LARP_OPT_RELEASE_HELD", "0"), ("LARP_THIN_THREADS", "8")];

/// Les jetons du jeu : 0 est à sa file de dessin, 5 à 12 aux contextes de calcul des huit fils.
static JETONS: [AtomicU64; 5 + FILS] = [const { AtomicU64::new(0) }; 5 + FILS];

/// Le jeton de l'étape `k` au tour `n` : son numéro, son compte.
fn jeton(k: usize, n: u32) -> (usize, u64) {
    let (fil, n) = (k / 2, u64::from(n));
    if k % 2 == GRAPHICS { (0, (n - 1) * FILS as u64 + fil as u64 + 1) } else { (5 + fil, n) }
}

/// Celui qu'elle attend : l'étape d'avant, ou la dernière du tour d'avant.
fn attendu(k: usize, n: u32) -> (usize, u64) {
    if k > 0 { jeton(k - 1, n) } else { (5 + FILS - 1, u64::from(n) - 1) }
}

/// La file du jeu où part l'étape `k` : 0 pour le dessin, 1 ou 2 pour le calcul, un fil sur deux.
fn file_du_jeu(k: usize) -> usize {
    if k % 2 == GRAPHICS { 0 } else { 1 + k / 2 % 2 }
}

fn nom(file: usize) -> &'static str {
    if file == COMPUTE { "calcul" } else { "dessin" }
}

fn motif(n: u32, mot: usize) -> u32 {
    n << 16 | mot as u32
}

fn tampon(host: &Host, visible: bool) -> ID3D12Resource {
    let tas = if visible {
        D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_CUSTOM,
            CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
            MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
            ..Default::default()
        }
    } else {
        D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }
    };
    let description = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: OCTETS,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let (etat, mut fait) = (D3D12_RESOURCE_STATE_COMMON, None);
    // SAFETY: une création simple.
    unsafe { host.device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &description, etat, None, &mut fait) }.unwrap();
    fait.unwrap()
}

/// Une case que le processeur voit aussi.
struct Vue(ID3D12Resource, &'static [AtomicU32]);

impl Vue {
    fn neuve(host: &Host) -> Self {
        let (tampon, mut at) = (tampon(host, true), null_mut());
        // SAFETY: un tampon visible, gardé avec sa vue jusqu'à la fin du programme.
        let mots = unsafe {
            tampon.Map(0, None, Some(&mut at)).unwrap();
            std::slice::from_raw_parts(at.cast::<AtomicU32>(), MOTS)
        };
        Self(tampon, mots)
    }

    fn vider(&self) {
        self.1.iter().for_each(|m| m.store(RIEN, Relaxed));
    }

    fn touchee(&self) -> bool {
        self.1[0].load(Acquire) != RIEN || self.1[MOTS - 1].load(Acquire) != RIEN
    }
}

/// Une liste du jeu et son allocateur.
#[derive(Clone, Copy)]
struct Liste(This, This);

struct Essai {
    /// Écrite par le processeur, lue par l'étape 0.
    depart: Vue,
    /// `suite[k]` est écrite par l'étape `k`, lue par la suivante.
    suite: Vec<ID3D12Resource>,
    /// Ce que l'étape `k` a lu.
    lu: Vec<Vue>,
    /// Le travail de l'étape `k` derrière son jeton : la suivante ne l'attend pas.
    apres: Vec<ID3D12Resource>,
    listes: Vec<Liste>,
    /// Celles du jeu ([`file_du_jeu`]).
    files: [This; 3],
}

// SAFETY: les objets D3D12 servent de n'importe quel fil ; une liste du jeu n'est qu'au fil qui l'enregistre, puis à celui
// qui l'envoie, jamais aux deux à la fois.
unsafe impl Send for Essai {}
// SAFETY: comme ci-dessus.
unsafe impl Sync for Essai {}

impl Essai {
    fn neuf(host: &Host) -> Self {
        let listes = (0..ETAPES)
            .map(|k| {
                let genre = [0, 2][k % 2];
                let (mut allocateur, mut liste) = (null(), null());
                assert_eq!(create_allocator(null(), genre, &ALLOCATOR_IIDS[0], &mut allocateur), S_OK);
                assert_eq!(new_list(genre, allocateur, null(), &LIST_IIDS[0], &mut liste), S_OK);
                let l = Liste(liste, allocateur);
                l.fermer();
                l
            })
            .collect();
        let files = [0, 2, 2].map(|genre| {
            let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE(genre), ..Default::default() };
            let mut file = null();
            assert_eq!(crate::queue::create(null(), (&raw const desc).cast(), &PAGEABLE_IIDS[0], &mut file), S_OK);
            file
        });
        Self {
            depart: Vue::neuve(host),
            suite: (0..ETAPES).map(|_| tampon(host, false)).collect(),
            lu: (0..ETAPES).map(|_| Vue::neuve(host)).collect(),
            apres: (0..ETAPES).map(|_| tampon(host, false)).collect(),
            listes,
            files,
        }
    }

    /// L'étape `k` du tour `n`, sur le fil qui l'enregistre.
    fn enregistrer(&self, k: usize, n: u32) {
        let l = self.listes[k];
        let source = if k > 0 { &self.suite[k - 1] } else { &self.depart.0 };
        let copier = |vers: &[&ID3D12Resource]| {
            with_recording(l.0, |h, _| {
                for v in vers {
                    // SAFETY: une liste ouverte et des tampons de même taille, gardés jusqu'à la fin de l'essai.
                    unsafe { h.list.CopyBufferRegion(*v, 0, source, 0, OCTETS) };
                }
            })
            .expect("une liste de l'essai");
        };
        l.reprendre();
        l.attendre(attendu(k, n));
        if k > 2 && k % 2 == COMPUTE {
            // Aussi le calcul du fil d'avant, parti sur l'autre file de calcul du jeu.
            l.attendre(jeton(k - 2, n));
        }
        copier(&[&self.suite[k], &self.lu[k].0]);
        l.donner(jeton(k, n));
        copier(&[&self.apres[k]]);
        l.fermer();
    }

    /// Envoie les étapes du tour `n`. Chaque file du jeu garde l'ordre des siennes ; entre elles, quatre ordres : à la
    /// suite, tout le calcul d'abord (il attend alors un jeton que personne n'a encore écrit), par blocs, un mélange. Un
    /// appel envoie toutes les étapes d'un bloc qui sont à sa file : celles d'un fil sur deux partent avant les autres.
    fn envoyer(&self, n: u32) {
        let de = |genre: usize, fils: std::ops::Range<usize>| fils.map(|fil| 2 * fil + genre).collect::<Vec<_>>();
        let blocs: Vec<Vec<usize>> = match n % 4 {
            0 => (0..ETAPES).map(|k| vec![k]).collect(),
            1 => [COMPUTE, GRAPHICS].iter().flat_map(|&genre| (0..FILS).map(move |fil| vec![2 * fil + genre])).collect(),
            2 => vec![de(GRAPHICS, 0..FILS), de(COMPUTE, 0..FILS)],
            _ => vec![de(COMPUTE, 0..3), de(GRAPHICS, 0..5), de(COMPUTE, 3..FILS), de(GRAPHICS, 5..FILS)],
        };
        for bloc in blocs {
            for (f, &file) in self.files.iter().enumerate() {
                let listes: Vec<This> = bloc.iter().filter(|&&k| file_du_jeu(k) == f).map(|&k| self.listes[k].0).collect();
                if listes.is_empty() {
                    continue;
                }
                // SAFETY: l'entrée 10 des files du jeu.
                let envoyer: extern "system" fn(This, u32, *const This) = unsafe { transmute(entree(file, 10)) };
                envoyer(file, listes.len() as u32, listes.as_ptr());
            }
        }
    }

    /// Ce que chaque étape a lu : le tour `n`, partout.
    fn relire(&self, n: u32, fautes: &mut Vec<String>) {
        for (k, lu) in self.lu.iter().enumerate() {
            let Some(mot) = (0..MOTS).find(|&m| lu.1[m].load(Relaxed) != motif(n, m)) else { continue };
            let vu = lu.1[mot].load(Relaxed);
            fautes.push(format!(
                "l'étape {k} ({}, fil {}) a lu le tour {} au lieu du tour {n} (mot {mot} : {vu:#x})",
                nom(k % 2),
                k / 2,
                vu >> 16
            ));
        }
    }
}

impl Liste {
    fn fermer(self) {
        // SAFETY: l'entrée 9 des listes du jeu.
        let fermer: extern "system" fn(This) -> HRESULT = unsafe { transmute(entree(self.0, 9)) };
        assert_eq!(fermer(self.0), S_OK);
    }

    fn reprendre(self) {
        // SAFETY: l'entrée 10 des listes du jeu.
        let reprendre: extern "system" fn(This, This, This) -> HRESULT = unsafe { transmute(entree(self.0, 10)) };
        assert_eq!(reprendre(self.0, self.1, null()), S_OK);
    }

    /// L'attente du jeu : « au moins ce compte », sur 64 bits.
    fn attendre(self, (numero, compte): (usize, u64)) {
        // SAFETY: l'entrée 72 des listes du jeu.
        let attendre: extern "system" fn(This, u64, u32, u64, u32) = unsafe { transmute(entree(self.0, 72)) };
        attendre(self.0, JETONS[numero].as_ptr() as u64, 7, compte, 0);
    }

    fn donner(self, (numero, compte): (usize, u64)) {
        // SAFETY: l'entrée 70 des listes du jeu.
        let donner: extern "system" fn(This, u64, u64, u32, u32) = unsafe { transmute(entree(self.0, 70)) };
        donner(self.0, JETONS[numero].as_ptr() as u64, compte, 0x800, 0);
    }
}

/// Attend que la carte ait tout fini du tour `n`.
fn finir(host: &Host, n: u32) {
    let limite = Instant::now() + LIMITE;
    let (n, fils) = (u64::from(n), FILS as u64);
    let voulus: [u64; 5 + FILS] = std::array::from_fn(|i| if i == 0 { n * fils } else if i < 5 { 0 } else { n });
    loop {
        release_held(false, Releaser::Queue);
        let etats = [GRAPHICS, COMPUTE].map(|q| queue_state(host, q));
        let comptes = JETONS.each_ref().map(|j| j.load(Acquire));
        if comptes == voulus && etats.iter().all(|e| e.completed >= e.signalled) {
            return;
        }
        assert!(Instant::now() < limite, "le tour {n} ne finit pas : jetons {comptes:?}, files {etats:?}");
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Le corps de l'essai, sur la carte de l'hôte.
#[test]
#[ignore = "seul dans son programme : `l_ordre_des_deux_files` le lance sur la carte logicielle, le chef sur la vraie"]
fn les_deux_files_s_attendent() {
    let _seul = QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let logicielle = std::env::var_os("HNH_CARTE_LOGICIELLE").is_some_and(|v| v == "1");
    let Some(host) = crate::host::host() else {
        assert!(!logicielle, "la carte logicielle de ce Windows ne suffit pas au moteur");
        println!("no host GPU : rien à essayer");
        return;
    };
    assert!(async_compute() && for_kind(2) == COMPUTE, "le calcul du jeu doit avoir sa file");
    // Une attente retirée exprès au moteur, sur la file nommée : l'essai doit alors échouer.
    let sans = std::env::var("HNH_ESSAI_SANS_ATTENTE").ok().filter(|v| !v.is_empty());
    let sans = sans.map(|v| [GRAPHICS, COMPUTE].into_iter().find(|&f| nom(f) == v).expect("dessin ou calcul"));

    let essai = Arc::new(Essai::neuf(host));
    let depart = Arc::new(Barrier::new(FILS));
    let (faits, fait): (Sender<usize>, Receiver<usize>) = channel();
    let fils: Vec<Sender<u32>> = (0..FILS)
        .map(|fil| {
            let (ordre, tours) = channel::<u32>();
            let (essai, depart, faits) = (essai.clone(), depart.clone(), faits.clone());
            std::thread::spawn(move || {
                for n in tours {
                    depart.wait();
                    essai.enregistrer(2 * fil + GRAPHICS, n);
                    essai.enregistrer(2 * fil + COMPUTE, n);
                    faits.send(fil).unwrap();
                }
            });
            ordre
        })
        .collect();

    let mut tenus = 0;
    for n in 1..=TOURS {
        essai.depart.1.iter().enumerate().for_each(|(m, mot)| mot.store(motif(n, m), Release));
        essai.lu.iter().for_each(Vue::vider);
        fils.iter().for_each(|f| f.send(n).unwrap());
        for _ in 0..FILS {
            fait.recv_timeout(LIMITE).expect("un fil n'a pas fini d'enregistrer");
        }
        let mut fautes = Vec::new();
        let tenue = TENUS.contains(&n).then(|| if n < TENUS.start + 4 { GRAPHICS } else { COMPUTE });
        if let Some(tenue) = tenue {
            // Rien de ce que cette file doit encore faire ne sera fait tant que la porte est fermée.
            let porte = QueueGate::new(host, tenue, LIMITE);
            let retiree = sans.filter(|&f| f == other(tenue));
            if let Some(f) = retiree {
                SANS_ATTENTE[f].store(true, Relaxed);
            }
            essai.envoyer(n);
            // La première étape de la file tenue est la `tenue`-ième : celles d'avant passent, elle et les suivantes non.
            let debut = Instant::now();
            let trop_tot = || (tenue..ETAPES).filter(|&k| essai.lu[k].touchee()).collect::<Vec<_>>();
            let attente = if retiree.is_some() { LIMITE / 2 } else { Duration::from_millis(300) };
            let mut libres = false;
            while debut.elapsed() < LIMITE / 2 {
                release_held(false, Releaser::Queue);
                libres = (0..tenue).all(|k| essai.lu[k].touchee());
                if !trop_tot().is_empty() || (libres && debut.elapsed() >= attente) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let apres = debut.elapsed().as_millis();
            std::thread::sleep(Duration::from_millis(10));
            for k in trop_tot() {
                fautes.push(format!(
                    "l'étape {k} ({}, fil {}) a tourné pendant que la file de {} était tenue ({apres} ms après l'envoi)",
                    nom(k % 2),
                    k / 2,
                    nom(tenue)
                ));
            }
            if !libres {
                fautes.push(format!("l'autre file s'est arrêtée avec celle de {}", nom(tenue)));
            }
            assert!(porte.is_closed(), "la porte s'est ouverte seule : le moteur a attendu la carte pendant l'envoi");
            drop(porte);
            tenus += 1;
        } else {
            essai.envoyer(n);
        }
        finir(host, n);
        SANS_ATTENTE.iter().for_each(|s| s.store(false, Relaxed));
        essai.relire(n, &mut fautes);
        assert!(fautes.is_empty(), "tour {n}, envois {} :\n  {}", n % 4, fautes.join("\n  "));
    }
    println!(
        "{} : {} ; {TOURS} tours de {ETAPES} étapes, {FILS} fils, une file de dessin et deux de calcul, un jeton entre deux \
         étapes ; {tenus} tours avec une file de la carte tenue, l'autre a attendu chaque fois ; les {} Ko lus par chaque \
         étape sont ceux que la précédente venait d'écrire",
        if logicielle { "carte logicielle" } else { "vraie carte" },
        adapter_name(host),
        OCTETS / 1024,
    );
}

/// [`les_deux_files_s_attendent`] dans un programme à lui, sur la carte logicielle : s'il est passé, et ce qu'il a dit.
fn sur_la_carte_logicielle(reglages: &[(&str, &str)], sans: &str) -> (bool, String) {
    fn lire(mut d: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut lu = Vec::new();
            let _ = d.read_to_end(&mut lu);
            String::from_utf8_lossy(&lu).into_owned()
        })
    }
    let essai = "list::hnh_deux_files_tests::les_deux_files_s_attendent";
    let mut enfant = Command::new(std::env::current_exe().unwrap())
        .args([essai, "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env("HNH_CARTE_LOGICIELLE", "1")
        .env("HNH_ESSAI_SANS_ATTENTE", sans)
        .envs(reglages.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sorties = [lire(enfant.stdout.take().unwrap()), lire(enfant.stderr.take().unwrap())];
    let limite = Instant::now() + Duration::from_secs(120);
    let code = loop {
        match enfant.try_wait().unwrap() {
            Some(code) => break Some(code),
            None if Instant::now() > limite => {
                enfant.kill().unwrap();
                enfant.wait().unwrap();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let texte = sorties.map(|s| s.join().unwrap()).concat();
    let texte = format!("{texte}\n(réglages {reglages:?}, attente retirée : {sans:?}, {code:?})");
    (code.is_some_and(|c| c.success()) && texte.contains("1 passed;"), texte)
}

/// Le calcul lit ce que le dessin vient d'écrire et l'inverse, à huit fils, par le chemin du jeu et par le plus court.
#[test]
fn l_ordre_des_deux_files() {
    for reglages in [EN_JEU, DIRECT] {
        let (passe, texte) = sur_la_carte_logicielle(&reglages, "");
        assert!(passe && texte.contains("carte logicielle : "), "{texte}");
        texte.lines().filter(|l| l.contains("carte logicielle : ")).for_each(|l| println!("{l}"));
    }
}

/// Une seule attente du moteur retirée, d'un côté ou de l'autre : l'essai ci-dessus le voit, et dit la donnée relue.
#[test]
fn une_attente_retiree_se_voit() {
    for (sans, tenue) in [("calcul", "dessin"), ("dessin", "calcul")] {
        let (passe, texte) = sur_la_carte_logicielle(&EN_JEU, sans);
        let dit = format!("a tourné pendant que la file de {tenue} était tenue");
        assert!(!passe && texte.contains(&dit) && texte.contains(" au lieu du tour "), "{texte}");
        texte.lines().filter(|l| l.contains("l'étape ")).take(3).for_each(|l| println!("sans l'attente du {sans} :{l}"));
    }
}
