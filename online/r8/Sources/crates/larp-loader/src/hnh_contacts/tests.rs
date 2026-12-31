//! La règle d'abord, sur des octets recopiés ; puis la vraie fonction du jeu, hors du jeu : ses octets sont lus dans le
//! programme (`HNH_JEU_EXE`), les fonctions qu'elle appelle sont remplacées par de petites réponses toutes faites.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};

use windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_NOACCESS, VirtualAlloc,
};

use super::*;

/// La garde est à tout le programme : un essai à la fois.
fn seul() -> MutexGuard<'static, ()> {
    static UN: Mutex<()> = Mutex::new(());
    UN.lock().unwrap_or_else(|e| e.into_inner())
}

/// De la place pour tout le programme du jeu et ses données, sans rien dedans.
struct Terrain {
    base: usize,
}

impl Terrain {
    fn neuf() -> Self {
        // SAFETY: une simple réservation d'adresses, gardée jusqu'à la fin de l'essai.
        let base = unsafe { VirtualAlloc(std::ptr::null(), 0xAC0_0000, MEM_RESERVE, PAGE_NOACCESS) } as usize;
        assert_ne!(base, 0);
        Self { base }
    }

    fn ecrire(&self, ou: usize, octets: &[u8]) {
        let debut = (self.base + ou) & !0xFFF;
        let fin = (self.base + ou + octets.len() + 0xFFF) & !0xFFF;
        // SAFETY: ces pages sont dans la réservation d'ici ; les octets y tiennent.
        unsafe {
            assert!(!VirtualAlloc(debut as *const _, fin - debut, MEM_COMMIT, PAGE_EXECUTE_READWRITE).is_null());
            std::ptr::copy_nonoverlapping(octets.as_ptr(), (self.base + ou) as *mut u8, octets.len());
        }
    }

    /// Les seuls octets que la garde vérifie.
    fn reperes() -> Self {
        let t = Self::neuf();
        t.ecrire(SORTIE, &SORTIE_CODE);
        t.ecrire(BLOC, &BLOC_CODE);
        t.ecrire(CORPS_A, &CORPS_A_CODE);
        t.ecrire(CORPS_B, &CORPS_B_CODE);
        t.ecrire(PIECE, &PIECE_CODE);
        t
    }
}

fn faute(base: usize, ou: usize, adresse: usize) -> (EXCEPTION_RECORD, CONTEXT) {
    // SAFETY: des nombres, des pointeurs et des tableaux d'octets.
    let (mut f, mut c): (EXCEPTION_RECORD, CONTEXT) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    c.Rip = (base + ou) as u64;
    f.ExceptionCode = EXCEPTION_ACCESS_VIOLATION;
    f.ExceptionAddress = c.Rip as *mut _;
    f.NumberParameters = 2;
    f.ExceptionInformation[1] = adresse;
    (f, c)
}

#[test]
fn seules_ces_quatre_lectures_sont_reprises() {
    let t = Terrain::reperes();
    let b = t.base;
    for (ou, adresse) in [(BLOC, 0x58), (CORPS_A, 0x155), (CORPS_B, 0x155)] {
        let (f, mut c) = faute(b, ou, adresse);
        assert_eq!(rattraper(b, &f, &mut c), Some(ou));
        assert_eq!(c.Rip as usize, b + SORTIE);
        // Une écriture, une autre adresse, une suite d'exception, un autre code : ce n'est pas elle.
        for change in 0..5 {
            let (mut f, mut c) = faute(b, ou, adresse);
            match change {
                0 => f.ExceptionInformation[0] = 1,
                1 => f.ExceptionInformation[1] += 8,
                2 => f.ExceptionFlags = 1,
                3 => f.ExceptionCode = 0x8000_0003_u32 as i32,
                _ => f.NumberParameters = 1,
            }
            assert_eq!(rattraper(b, &f, &mut c), None, "{ou:#x} {change}");
            assert_eq!(c.Rip as usize, b + ou);
        }
        // L'objet est là, mais illisible : ce n'est pas une paire vidée.
        let (f, mut c) = faute(b, ou, adresse);
        (c.Rdx, c.Rdi, c.Rbx) = (0x10, 0x10, 0x10);
        assert_eq!(rattraper(b, &f, &mut c), None);
        // Même lecture ailleurs dans le jeu.
        let (f, mut c) = faute(b, ou + 0x40_0000, adresse);
        assert_eq!(rattraper(b, &f, &mut c), None);
    }
}

#[test]
fn la_piece_n_est_gardee_que_pour_le_releve() {
    let t = Terrain::reperes();
    let b = t.base;
    let mut pile = [0usize; 16];
    for lequel in 0..2 {
        pile[RETOUR / 8] = b + RETOURS[lequel];
        let (f, mut c) = faute(b, PIECE, 0x28 + 2 * lequel);
        (c.Rsp, c.Rax, c.Rbx) = (pile.as_ptr() as u64, lequel as u64, 0x1234);
        assert_eq!(rattraper(b, &f, &mut c), Some(PIECE));
        assert_eq!((c.Rbx, c.Rip as usize), (AUCUNE_PIECE, b + PIECE + PIECE_CODE.len()));
        // Un autre appelant : 37 autres endroits du jeu se servent de cette petite fonction.
        pile[RETOUR / 8] = b + 0x2F_EC35;
        let (f, mut c) = faute(b, PIECE, 0x28 + 2 * lequel);
        (c.Rsp, c.Rax, c.Rbx) = (pile.as_ptr() as u64, lequel as u64, 0x1234);
        assert_eq!(rattraper(b, &f, &mut c), None);
        assert_eq!((c.Rbx, c.Rip as usize), (0x1234, b + PIECE));
    }
}

#[test]
fn un_autre_programme_n_est_pas_garde() {
    let _un = seul();
    let t = Terrain::reperes();
    assert!(!garder_contacts("un autre", t.base));
    assert!(!garder_contacts(JEU, 0));
    let (f, mut c) = faute(t.base, BLOC, 0x58);
    assert!(!reprendre(&f, &mut c));
    t.ecrire(BLOC, &[0x90]);
    assert!(!garder_contacts(JEU, t.base));
    t.ecrire(BLOC, &BLOC_CODE);
    assert!(garder_contacts(JEU, t.base));
    assert!(reprendre(&f, &mut c));
    assert!(!garder_contacts(JEU, 0));
}

// ---------------------------------------------------------------- la vraie fonction

/// Des octets du programme du jeu, d'après sa table de morceaux.
fn du_jeu(exe: &[u8], ou: usize, n: usize) -> &[u8] {
    let u16_ = |a: usize| u16::from_le_bytes(exe[a..a + 2].try_into().unwrap()) as usize;
    let u32_ = |a: usize| u32::from_le_bytes(exe[a..a + 4].try_into().unwrap()) as usize;
    let pe = u32_(0x3C);
    let table = pe + 24 + u16_(pe + 20);
    for i in 0..u16_(pe + 6) {
        let s = table + 40 * i;
        let (taille, debut, brut) = (u32_(s + 8), u32_(s + 12), u32_(s + 20));
        if (debut..debut + taille).contains(&ou) {
            return &exe[brut + ou - debut..][..n];
        }
    }
    panic!("{ou:#x} n'est pas dans le programme");
}

static PAIRE: AtomicUsize = AtomicUsize::new(0);
static VIDER: AtomicBool = AtomicBool::new(false);
static RELEVES: AtomicU32 = AtomicU32::new(0);

/// Ce que fait `0x51E5020` quand un corps est retiré : la paire n'a plus ses blocs.
fn vider() {
    let p = PAIRE.load(SeqCst);
    // SAFETY: la paire de l'essai, vivante ; un autre fil peut l'écrire en même temps, comme dans le jeu.
    unsafe {
        AtomicUsize::from_ptr((p + 8) as *mut usize).store(0, SeqCst);
        AtomicUsize::from_ptr((p + 16) as *mut usize).store(0, SeqCst);
    }
}
/// À la place de `0x337F160`, qui traite un bloc.
extern "system" fn traiter() {
    if VIDER.load(SeqCst) {
        vider();
    }
}
/// À la place de `0xFD6F10`, appelée avant : la paire se vide plus tôt.
extern "system" fn prevenir() -> u8 {
    if VIDER.load(SeqCst) {
        vider();
    }
    1
}
/// À la place de `0x33802C0`, la seule qui se serve de la valeur lue.
extern "system" fn relever() {
    RELEVES.fetch_add(1, SeqCst);
}

struct Banc {
    t: Terrain,
    paire: Box<[usize; 32]>,
    blocs: Box<[[u8; 0x100]; 2]>,
    corps: Box<[[u8; 0x400]; 2]>,
    _instances: Box<[usize; 8]>,
    _niveau: Box<[usize; 16]>,
    entite: Box<[u8; 0x100]>,
}

impl Banc {
    /// `tot` : la paire se vide avant la première relecture, sinon pendant le traitement de ses blocs.
    fn neuf(tot: bool) -> Self {
        let exe = std::fs::read(std::env::var("HNH_JEU_EXE").expect("HNH_JEU_EXE")).expect("le programme du jeu");
        let t = Terrain::neuf();
        for (ou, n) in [(0x11_5100, 0x39A), (0x55B_E4E0, 0x23), (0x201_6BC0, 0x1C7), (0x4F2_0EC0, 0x52)] {
            t.ecrire(ou, du_jeu(&exe, ou, n));
        }
        // L'entité d'un corps (rangée à +0x200 dans ceux d'ici), ou rien.
        t.ecrire(0x4F8_C2C0, &[0x31, 0xC0, 0x48, 0x85, 0xC9, 0x74, 7, 0x48, 0x8B, 0x81, 0, 2, 0, 0, 0xC3]);
        let (oui, non) = (&[0xB0, 1, 0xC3][..], &[0x31, 0xC0, 0xC3][..]);
        t.ecrire(0x337_F110, oui);
        t.ecrire(0x49_4860, oui);
        t.ecrire(0x4F7_B6A0, non);
        t.ecrire(0x51A_6620, non);
        t.ecrire(0x9_2640, &[0xB8, 3, 0, 0, 0, 0xC3]); // trois pièces
        t.ecrire(0x1C_0010, &[0x89, 0xD0, 0xC3]);
        let vers = |ou: usize, f: usize| {
            let mut saut = vec![0x48, 0xB8];
            saut.extend(f.to_le_bytes());
            saut.extend([0xFF, 0xE0]);
            t.ecrire(ou, &saut);
        };
        vers(0x337_F160, if tot { relever_non as *const () as usize } else { traiter as *const () as usize });
        vers(0xFD_6F10, if tot { prevenir as *const () as usize } else { oui_ as *const () as usize });
        vers(0x338_02C0, relever as *const () as usize);

        let mut entite = Box::new([0u8; 0x100]);
        entite[0x30] = 2; // une voiture
        let mut corps = Box::new([[0u8; 0x400]; 2]);
        corps[0][0x155] = 6; // le sol, sans entité
        corps[1][0x155] = 12; // une voiture
        corps[1][0x200..0x208].copy_from_slice(&(entite.as_ptr() as usize).to_le_bytes());
        let mut instances = Box::new([0usize; 8]);
        (instances[2], instances[3]) = (corps[0].as_ptr() as usize, 7);
        (instances[4], instances[5]) = (corps[1].as_ptr() as usize, 9);
        let mut niveau = Box::new([0usize; 16]);
        niveau[5] = instances.as_ptr() as usize;
        t.ecrire(0xABB_F348, &(niveau.as_ptr() as usize).to_le_bytes());
        t.ecrire(0xABB_E2E0, &[0, 0]);
        let mut blocs = Box::new([[0u8; 0x100]; 2]);
        for b in blocs.iter_mut() {
            b[0x58..0x5C].copy_from_slice(&0.25f32.to_le_bytes());
        }
        let mut banc = Self { t, paire: Box::new([0; 32]), blocs, corps, _instances: instances, _niveau: niveau, entite };
        banc.remplir();
        PAIRE.store(banc.paire.as_ptr() as usize, SeqCst);
        banc
    }

    fn remplir(&mut self) {
        self.paire[0] = (1 | 7 << 16) | (2 | 9 << 16) << 32;
        self.paire[1] = self.blocs[0].as_ptr() as usize;
        self.paire[2] = self.blocs[1].as_ptr() as usize;
    }

    fn relever(&self) {
        // SAFETY: la fonction du jeu et tout ce qu'elle appelle ou lit sont en place.
        let f: extern "system" fn(*const usize) = unsafe { std::mem::transmute(self.t.base + 0x11_5100) };
        f(self.paire.as_ptr());
    }
}

extern "system" fn relever_non() {}
extern "system" fn oui_() -> u8 {
    1
}

fn preparer() {
    static UNE: std::sync::Once = std::sync::Once::new();
    // SAFETY: le vrai gestionnaire du moteur, vivant autant que le programme.
    UNE.call_once(|| unsafe {
        AddVectoredExceptionHandler(0, Some(crate::crash::handler));
    });
    RELEVES.store(0, SeqCst);
    VIDER.store(false, SeqCst);
}

/// La faute du 31 décembre, avec le vrai code du jeu, puis la même avec la garde.
#[test]
#[ignore = "lit le programme du jeu : HNH_JEU_EXE"]
fn une_paire_videe_pendant_son_releve_ne_ferme_plus_le_jeu() {
    let _un = seul();
    preparer();
    for tot in [false, true] {
        let mut banc = Banc::neuf(tot);
        RELEVES.store(0, SeqCst);
        VIDER.store(false, SeqCst);
        assert!(garder_contacts(JEU, banc.t.base));
        // Une paire que personne ne touche est relevée comme avant.
        let avant = FOIS.load(Relaxed);
        banc.relever();
        assert_eq!((RELEVES.load(SeqCst), FOIS.load(Relaxed) - avant), (1, 0));
        // Vidée en route : rien à relever, et le fil revient, autant de fois qu'on veut.
        VIDER.store(true, SeqCst);
        if std::env::var_os("HNH_SANS_GARDE").is_some_and(|v| v == if tot { "tot" } else { "tard" }) {
            assert!(!garder_contacts(JEU, 0));
            banc.relever();
            unreachable!("sans la garde, le jeu se ferme ici");
        }
        for _ in 0..1000 {
            banc.remplir();
            banc.relever();
        }
        assert_eq!(RELEVES.load(SeqCst), 1);
        // Tôt : la pièce de chacun des deux corps, puis le bloc. Tard : le bloc seul.
        assert_eq!(FOIS.load(Relaxed) - avant, if tot { 3000 } else { 1000 });
        // Un des deux corps retiré avant l'appel : sa place dans la table est à un autre.
        VIDER.store(false, SeqCst);
        for rang in [0, 4] {
            banc.remplir();
            banc.paire[0] ^= 1 << (16 + 8 * rang);
            let avant = FOIS.load(Relaxed);
            banc.relever();
            assert_eq!(FOIS.load(Relaxed) - avant, 1, "corps {rang}");
        }
        assert_eq!(RELEVES.load(SeqCst), 1);
        assert!(banc.corps[1][0x155] == 12 && banc.entite[0x30] == 2);
    }
    assert!(!garder_contacts(JEU, 0));
}

/// Le même essai sans la garde, dans un autre programme : il tombe à l'instruction des deux parties.
#[test]
#[ignore = "lit le programme du jeu : HNH_JEU_EXE"]
fn sans_la_garde_le_jeu_se_ferme() {
    for quand in ["tard", "tot"] {
        let sortie = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture", "--test-threads=1"])
            .arg("hnh_contacts::tests::une_paire_videe_pendant_son_releve_ne_ferme_plus_le_jeu")
            .env("HNH_SANS_GARDE", quand)
            .output()
            .unwrap();
        let dit = String::from_utf8_lossy(&sortie.stderr);
        assert_eq!(sortie.status.code(), Some(EXCEPTION_ACCESS_VIOLATION), "{dit}");
        let faute = dit.lines().skip_while(|l| !l.starts_with("larp: first-chance")).take(3).collect::<Vec<_>>();
        println!("{quand} : {}", faute.join("\n"));
        assert!(faute[0].contains(if quand == "tard" { "(read 0x58:" } else { "(read 0x28:" }), "{dit}");
    }
}

/// Un vrai deuxième fil vide et remplit la paire pendant que le premier la relève.
#[test]
#[ignore = "lit le programme du jeu : HNH_JEU_EXE"]
fn deux_fils_sur_la_meme_paire() {
    let _un = seul();
    preparer();
    let banc = Banc::neuf(false);
    assert!(garder_contacts(JEU, banc.t.base));
    let blocs = [banc.blocs[0].as_ptr() as usize, banc.blocs[1].as_ptr() as usize];
    let avant = FOIS.load(Relaxed);
    let fini = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let p = PAIRE.load(SeqCst);
            while !fini.load(SeqCst) {
                vider();
                std::hint::spin_loop();
                // SAFETY: la paire et les blocs de l'essai.
                unsafe {
                    AtomicUsize::from_ptr((p + 16) as *mut usize).store(blocs[1], SeqCst);
                    AtomicUsize::from_ptr((p + 8) as *mut usize).store(blocs[0], SeqCst);
                }
                std::hint::spin_loop();
            }
        });
        for _ in 0..3_000_000 {
            banc.relever();
        }
        fini.store(true, SeqCst);
    });
    let rattrapees = FOIS.load(Relaxed) - avant;
    println!("3 000 000 relevés, {} menés au bout, {rattrapees} lectures rattrapées", RELEVES.load(SeqCst));
    assert!(rattrapees > 0 && RELEVES.load(SeqCst) > 0);
    assert!(!garder_contacts(JEU, 0));
}
