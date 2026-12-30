use super::*;
use std::sync::{Mutex, MutexGuard};

use iced_x86::{Decoder, DecoderOptions, FlowControl, InstructionInfoFactory, OpAccess, Register};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc};

// Le banc d'un appel seul (tous les registres donnés, tous relus) et la boucle du jeu refaite avec ses lectures, deux fois :
// `avance_boucle_sans` reste telle quelle, l'avance est posée sur `avance_boucle_avec`.
std::arch::global_asm!(
    r#"
.section .text,"xr"
.p2align 4
.globl avance_essai
avance_essai:
    push rbx
    push rbp
    push rdi
    push rsi
    push r12
    push r13
    push r14
    push r15
    sub rsp, 0x28
    mov qword ptr [rsp + 0x20], rcx
    mov rax, qword ptr [rcx]
    mov rdx, qword ptr [rcx + 0x10]
    mov rbx, qword ptr [rcx + 0x18]
    mov rbp, qword ptr [rcx + 0x20]
    mov rsi, qword ptr [rcx + 0x28]
    mov rdi, qword ptr [rcx + 0x30]
    mov r8, qword ptr [rcx + 0x38]
    mov r9, qword ptr [rcx + 0x40]
    mov r10, qword ptr [rcx + 0x48]
    mov r11, qword ptr [rcx + 0x50]
    mov r12, qword ptr [rcx + 0x58]
    mov r13, qword ptr [rcx + 0x60]
    mov r14, qword ptr [rcx + 0x68]
    mov r15, qword ptr [rcx + 0x70]
    mov rcx, qword ptr [rcx + 8]
    call larp_avance_rayons
    mov qword ptr [rsp + 0x18], rcx
    mov rcx, qword ptr [rsp + 0x20]
    mov qword ptr [rcx], rax
    mov qword ptr [rcx + 0x10], rdx
    mov qword ptr [rcx + 0x18], rbx
    mov qword ptr [rcx + 0x20], rbp
    mov qword ptr [rcx + 0x28], rsi
    mov qword ptr [rcx + 0x30], rdi
    mov qword ptr [rcx + 0x38], r8
    mov qword ptr [rcx + 0x40], r9
    mov qword ptr [rcx + 0x48], r10
    mov qword ptr [rcx + 0x50], r11
    mov qword ptr [rcx + 0x58], r12
    mov qword ptr [rcx + 0x60], r13
    mov qword ptr [rcx + 0x68], r14
    mov qword ptr [rcx + 0x70], r15
    mov rax, qword ptr [rsp + 0x18]
    mov qword ptr [rcx + 8], rax
    pushfq
    pop rax
    mov qword ptr [rcx + 0x78], rax
    add rsp, 0x28
    pop r15
    pop r14
    pop r13
    pop r12
    pop rsi
    pop rdi
    pop rbp
    pop rbx
    ret
.macro AVANCE_BOUCLE nom
.p2align 4
.globl avance_boucle_\nom
avance_boucle_\nom:
    push rbx
    push rbp
    push rdi
    push rsi
    push r12
    push r13
    push r14
    push r15
    sub rsp, 0x38
    mov rsi, rcx
    mov r12d, edx
    mov dword ptr [rsp + 0x28], edx
    mov qword ptr [rsp + 0x30], 0
    mov ebp, dword ptr [rsi + 0xac]
    mov r15d, dword ptr [rsi + 0x9c]
    add r15d, ebp
    je 9f
    xor r10d, r10d
    xor r13d, r13d
.globl avance_tete_\nom
avance_tete_\nom:
    .byte 0x31, 0xC0, 0x41, 0x39, 0xED
    mov ecx, ebp
    mov edx, r13d
    setb al
    cmovb ecx, r10d
    shl eax, 4
    sub edx, ecx
    mov rdi, qword ptr [rsi + rax + 0xa0]
    lea r14, [rdx + rdx*2]
    mov rcx, qword ptr [rdi + r14*8]
    test rcx, rcx
    je 9f
    cmp dword ptr [rcx + 0x10], r12d
    jne 8f
    cmp dword ptr [rcx + 0xc0], -1
    je 8f
    movzx ebx, byte ptr [rcx + 0x138]
    mov r12, rcx
    mov r8, qword ptr [rsp + 0x30]
    imul r8, r8, 0x01000193
    add r8, r13
    xor r8, rbx
    cmp ebx, 0x1f
    ja 7f
    mov eax, 0x2212103
    bt eax, ebx
    jb 7f
    mov rax, qword ptr [r12 + 8]
    mov rax, qword ptr [rax + 0x50]
    test rax, rax
    je 7f
    mov rax, qword ptr [rax]
    mov rax, qword ptr [rax]
    test rax, rax
    je 7f
    movzx eax, byte ptr [rax + 0x31]
    imul r8, r8, 0x01000193
    add r8, rax
    mov rbx, qword ptr [r12 + 0x298]
    mov ecx, dword ptr [r12 + 0x228]
6:
    imul r8, r8, 0x01000193
    add r8, qword ptr [rbx + 0x20]
    add rbx, 0x40
    dec ecx
    jne 6b
7:
    mov qword ptr [rsp + 0x30], r8
    mov r12d, dword ptr [rsp + 0x28]
    xor r10d, r10d
8:
    inc r13d
    cmp r13d, r15d
    jne avance_tete_\nom
9:
    mov rax, qword ptr [rsp + 0x30]
    add rsp, 0x38
    pop r15
    pop r14
    pop r13
    pop r12
    pop rsi
    pop rdi
    pop rbp
    pop rbx
    ret
.endm
AVANCE_BOUCLE sans
AVANCE_BOUCLE avec
"#
);

unsafe extern "C" {
    fn avance_essai(registres: *mut [u64; 16]);
    fn avance_boucle_sans(contexte: *const u8, image: u32) -> u64;
    fn avance_boucle_avec(contexte: *const u8, image: u32) -> u64;
    static avance_tete_avec: u8;
}

/// Places des registres dans la fiche d'`avance_essai` ; les indicateurs sont en dernier.
const RAX: usize = 0;
const RCX: usize = 1;
const RDX: usize = 2;
const RBP: usize = 4;
const RSI: usize = 5;
const RDI: usize = 6;
const R12: usize = 11;
const R13: usize = 12;
const R14: usize = 13;
const R15: usize = 14;
const ETAT: usize = 15;

/// Les compteurs et la coupure sont à tout le programme : un essai à la fois.
fn seul() -> MutexGuard<'static, ()> {
    static SEUL: Mutex<()> = Mutex::new(());
    let garde = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    static POSE: std::sync::Once = std::sync::Once::new();
    // SAFETY: notre boucle, que personne ne parcourt encore.
    POSE.call_once(|| unsafe { poser(&raw const avance_tete_avec as usize) }.unwrap());
    rallumer();
    garde
}

fn rallumer() {
    REFUS.store(0, Relaxed);
    // SAFETY: une case de notre programme.
    unsafe { larp_avance_coupee.store(0, Relaxed) };
}

struct Alea(u64);

impl Alea {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn sous(&mut self, k: usize) -> usize {
        ((self.n() >> 13) % k as u64) as usize
    }
}

/// Une adresse réservée où rien ne se lit.
fn interdite() -> u64 {
    static PAGE: OnceLock<u64> = OnceLock::new();
    // SAFETY: une place neuve, sans mémoire.
    *PAGE.get_or_init(|| unsafe { VirtualAlloc(std::ptr::null(), 0x10000, MEM_RESERVE, PAGE_NOACCESS) } as u64)
}

const IMAGE: u32 = 0x1234;
/// La place d'un objet, puis de ce qu'il montre : p, q, r, t, ses instances.
const OBJET: usize = 0x340;
const PLACE: usize = OBJET + 0x60 + 0x10 + 0x10 + 0x40 + 4 * 0x40;

/// Deux listes d'objets, faits au hasard ; `fautes` : une adresse sur dix ne se lit pas.
struct Monde {
    memoire: Vec<u64>,
    listes: [Vec<u64>; 2],
    contexte: Vec<u64>,
}

impl Monde {
    fn neuf(alea: &mut Alea, objets: [usize; 2], fautes: bool) -> Self {
        let mut m = Self {
            memoire: vec![0; (objets[0] + objets[1] + 1) * PLACE / 8],
            listes: objets.map(|n| vec![0; n * 3]),
            contexte: vec![0; 0x400 / 8],
        };
        let debut = m.memoire.as_ptr() as u64;
        let mut rang = 0;
        for l in 0..2 {
            for e in 0..objets[l] {
                let o = rang * PLACE;
                rang += 1;
                let [p, q, r, t, i] = [OBJET, OBJET + 0x60, OBJET + 0x70, OBJET + 0x80, OBJET + 0xC0].map(|d| o + d);
                let mut vers = |a: usize| if fautes && alea.sous(10) == 0 { interdite() + 0x100 } else { debut + a as u64 };
                let (ap, aq, ar, at, ai) = (vers(p), vers(q), vers(r), vers(t), vers(i));
                m.listes[l][e * 3] = vers(o);
                m.mot32(o + 0x10, if alea.sous(6) == 0 { IMAGE - 1 } else { IMAGE });
                m.mot32(o + 0xC0, if alea.sous(9) == 0 { u32::MAX } else { alea.n() as u32 >> 1 });
                // Tous les genres du jeu, et d'autres au-delà de ce que la garde connaît.
                let genres = if alea.sous(4) == 0 { 256 } else { 32 };
                m.memoire[(o + 0x138) / 8] = alea.sous(genres) as u64;
                m.memoire[(o + 8) / 8] = ap;
                m.memoire[(p + 0x50) / 8] = if alea.sous(12) == 0 { 0 } else { aq };
                m.memoire[q / 8] = ar;
                m.memoire[r / 8] = if alea.sous(12) == 0 { 0 } else { at };
                m.memoire[(t + 0x30) / 8] = alea.n();
                m.memoire[(o + 0x298) / 8] = ai;
                m.memoire[(o + 0x110) / 8] = [0, debut, alea.n()][alea.sous(3)];
                let n = 1 + alea.sous(4);
                m.mot32(o + 0x228, n as u32);
                for k in 0..n {
                    m.memoire[(i + k * 0x40 + 0x20) / 8] = alea.n();
                }
            }
        }
        m.contexte[0xA0 / 8] = m.listes[0].as_ptr() as u64;
        m.contexte[0xB0 / 8] = m.listes[1].as_ptr() as u64;
        m.contexte[0x98 / 8] = (objets[0] as u64) << 32;
        m.contexte[0xA8 / 8] = (objets[1] as u64) << 32;
        m
    }
    fn mot32(&mut self, a: usize, v: u32) {
        let m = &mut self.memoire[a / 8];
        *m = if a % 8 == 0 { *m & !0xFFFF_FFFF | u64::from(v) } else { *m & 0xFFFF_FFFF | u64::from(v) << 32 };
    }
    fn total(&self) -> usize {
        (self.listes[0].len() + self.listes[1].len()) / 3
    }
    fn octets(&self) -> (Vec<u64>, [Vec<u64>; 2], Vec<u64>) {
        (self.memoire.clone(), self.listes.clone(), self.contexte.clone())
    }
    /// Un appel à chaque indice, tous les registres pris au hasard sauf ceux que tient la boucle.
    fn chaque_indice(&self, alea: &mut Alea) {
        for k in 0..self.total() {
            let mut avant: [u64; 16] = std::array::from_fn(|_| alea.n());
            avant[RSI] = self.contexte.as_ptr() as u64;
            let haut = alea.n() << 32;
            avant[RBP] = haut | (self.listes[1].len() / 3) as u64;
            avant[R12] = haut | u64::from(IMAGE);
            avant[R13] = k as u64;
            avant[R15] = haut | self.total() as u64;
            let mut apres = avant;
            // SAFETY: les registres sont ceux de la boucle à l'indice `k` d'un monde vivant.
            unsafe { avance_essai(&mut apres) };
            for (i, (a, b)) in avant.iter().zip(&apres).enumerate() {
                assert!(a == b || matches!(i, RAX | RCX | RDX | RDI | R14 | ETAT), "le registre {i} a changé à l'indice {k}");
            }
            assert_eq!(apres[RAX], 0, "xor eax, eax");
            // Ce que laisse `cmp r13d, ebp` : retenue, zéro, signe, débordement.
            let (x, y) = (k as u32, (self.listes[1].len() / 3) as u32);
            let d = x.wrapping_sub(y);
            let voulu = u64::from(x < y) | u64::from(d == 0) << 6 | u64::from(d >> 31) << 7 | u64::from((x as i32).overflowing_sub(y as i32).1) << 11;
            assert_eq!(apres[ETAT] & 0x8C1, voulu, "les indicateurs à l'indice {k}");
        }
    }
}

/// Ce que l'avance peut écrire, lu dans ses propres octets : cinq registres et ses deux compteurs, rien d'autre.
#[test]
fn l_avance_n_ecrit_que_ses_cinq_registres() {
    let debut = larp_avance_rayons as *const () as u64;
    let (de, a) = (&raw const larp_avance_rayons_de as u64, &raw const larp_avance_rayons_a as u64);
    assert!(debut < de && de < a);
    let fin = a + TETE.len() as u64 + 1;
    // SAFETY: notre code, de son début à son `ret`.
    let octets = unsafe { std::slice::from_raw_parts(debut as *const u8, (fin - debut) as usize) };
    assert_eq!(&octets[(a - debut) as usize..], [&TETE[..], &[0xC3]].concat(), "elle finit par les octets du jeu, puis `ret`");
    // SAFETY: les adresses de deux cases de notre programme.
    let compteurs = [&raw const larp_avance_tours as u64, &raw const larp_avance_objets as u64];
    let permis = [Register::RAX, Register::RCX, Register::RDX, Register::RDI, Register::R14];
    let ecrit = |acces| matches!(acces, OpAccess::Write | OpAccess::CondWrite | OpAccess::ReadWrite | OpAccess::ReadCondWrite);
    let mut fiches = InstructionInfoFactory::new();
    let mut vues = 0;
    for i in &mut Decoder::with_ip(64, octets, debut, DecoderOptions::NONE) {
        assert!(!i.is_invalid());
        vues += 1;
        if i.ip() == fin - 1 {
            assert_eq!(i.flow_control(), FlowControl::Return);
            break;
        }
        match i.flow_control() {
            FlowControl::Next => {}
            FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch => {
                assert!((debut..=a).contains(&i.near_branch_target()), "un saut sort à {:#x}", i.ip() - debut);
            }
            autre => panic!("{autre:?} à {:#x}", i.ip() - debut),
        }
        let fiche = fiches.info(&i);
        for r in fiche.used_registers() {
            assert!(!ecrit(r.access()) || permis.contains(&r.register().full_register()), "{:?} à {:#x}", r.register(), i.ip() - debut);
        }
        for m in fiche.used_memory() {
            let a_nous = i.is_ip_rel_memory_operand() && compteurs.contains(&i.ip_rel_memory_address());
            assert!(!ecrit(m.access()) || (a_nous && i.ip() < de), "une écriture en mémoire à {:#x}", i.ip() - debut);
        }
    }
    assert!(vues > 80, "{vues}");
}

#[test]
fn a_chaque_indice_les_registres_et_la_memoire_restent() {
    let _seul = seul();
    let mut alea = Alea(0x9E37_79B9_7F4A_7C15);
    for tour in 0..400 {
        let m = Monde::neuf(&mut alea, [tour % 23, tour * 7 % 19], false);
        let avant = m.octets();
        m.chaque_indice(&mut alea);
        assert!(m.octets() == avant, "la mémoire a changé");
    }
    assert_eq!(REFUS.load(Relaxed), 0);
}

/// Mémoire pleine ou objet parti : une adresse sur dix ne se lit plus, à chaque étage. Le fil repart, et l'avance se coupe seule.
#[test]
fn une_adresse_qui_ne_se_lit_plus_ne_change_rien() {
    let _seul = seul();
    let mut alea = Alea(0xD1B5_4A32_D192_ED03);
    let mut refus = 0;
    for tour in 0..200 {
        let m = Monde::neuf(&mut alea, [5 + tour % 17, tour % 13], true);
        let avant = m.octets();
        m.chaque_indice(&mut alea);
        assert!(m.octets() == avant, "la mémoire a changé");
        refus += REFUS.load(Relaxed);
        if tour % 2 == 0 {
            rallumer();
        }
    }
    assert!(refus > 1000, "les refus n'ont pas été essayés : {refus}");
    for _ in 0..8 {
        Monde::neuf(&mut alea, [40, 40], true).chaque_indice(&mut alea);
    }
    // SAFETY: une case de notre programme.
    assert_eq!(unsafe { larp_avance_coupee.load(Relaxed) }, 1, "trop de refus : elle se coupe");
    let n = REFUS.load(Relaxed);
    Monde::neuf(&mut alea, [40, 40], true).chaque_indice(&mut alea);
    assert_eq!(REFUS.load(Relaxed), n, "coupée, elle ne lit plus rien");
}

/// Les deux listes finissent au bord de la mémoire : rien n'est lu après leur dernière case.
#[test]
fn rien_n_est_lu_apres_la_fin_des_listes() {
    let _seul = seul();
    let mut alea = Alea(0x2545_F491_4F6C_DD1D);
    for tour in 0..80 {
        let mut m = Monde::neuf(&mut alea, [1 + tour % 20, 1 + tour * 3 % 20], false);
        for l in 0..2 {
            let n = m.listes[l].len();
            // SAFETY: deux pages neuves dont seule la première a de la mémoire ; la liste est écrite à sa fin.
            m.contexte[[0xA0, 0xB0][l] / 8] = unsafe {
                let page = VirtualAlloc(std::ptr::null(), 0x2000, MEM_RESERVE, PAGE_NOACCESS);
                assert!(!VirtualAlloc(page, 0x1000, MEM_COMMIT, PAGE_READWRITE).is_null());
                let debut = page.cast::<u64>().add(0x200 - n);
                debut.copy_from_nonoverlapping(m.listes[l].as_ptr(), n);
                debut as u64
            };
        }
        m.chaque_indice(&mut alea);
        // SAFETY: un monde vivant.
        unsafe { assert_eq!(avance_boucle_sans(m.contexte.as_ptr().cast(), IMAGE), avance_boucle_avec(m.contexte.as_ptr().cast(), IMAGE)) };
    }
    assert_eq!(REFUS.load(Relaxed), 0);
}

/// La boucle entière, avec et sans : même somme de tout ce qu'elle lit, dans le même ordre.
#[test]
fn la_boucle_lit_la_meme_chose_avec_et_sans() {
    let _seul = seul();
    let mut alea = Alea(0xA076_1D64_78BD_642F);
    for tour in 0..600 {
        let n = [tour % 40, tour * 11 % 37];
        let mut m = Monde::neuf(&mut alea, n, false);
        // Abandon : une case vide arrête la boucle, et ce qui la suit peut être n'importe quoi.
        if tour % 3 == 0 && n[1] > 12 {
            let fin = alea.sous(n[1]);
            m.listes[1][fin * 3] = 0;
            for e in fin + 1..n[1] {
                m.listes[1][e * 3] = [interdite(), 0x7, 0, u64::MAX - 0x20][alea.sous(4)];
            }
        }
        let c = m.contexte.as_ptr().cast();
        // SAFETY: un monde vivant ; la boucle s'arrête à la case vide.
        let [sans, avec] = unsafe { [avance_boucle_sans(c, IMAGE), avance_boucle_avec(c, IMAGE)] };
        assert_eq!(sans, avec, "tour {tour}, {n:?} objets");
        rallumer();
    }
}

/// Plusieurs fils dans la boucle, pendant qu'un autre refait le décor de listes qu'ils ne lisent qu'en avance.
#[test]
fn plusieurs_fils_et_un_decor_qui_change() {
    let _seul = seul();
    let fini = AtomicBool::new(false);
    let (tours, objets) = (larp_tours(), larp_objets());
    let (mut attendus, mut attendus_objets) = (0, 0);
    // Après la case vide, les adresses changent sans cesse : la boucle ne les lit jamais, l'avance oui.
    let mut alea = Alea(77);
    let decor: Vec<AtomicU64> = {
        let m = Monde::neuf(&mut alea, [0, 24], false);
        let v = m.listes[1].iter().enumerate().map(|(i, &e)| AtomicU64::new(if i == 4 * 3 { 0 } else { e })).collect();
        std::mem::forget(m);
        v
    };
    let bons: Vec<u64> = decor.iter().map(|d| d.load(Relaxed)).collect();
    let mut contexte = vec![0u64; 0x400 / 8];
    contexte[0xB0 / 8] = decor.as_ptr() as u64;
    contexte[0xA8 / 8] = 24 << 32;
    let (decor, contexte, bons, fini) = (&decor, &contexte, &bons, &fini);
    std::thread::scope(|s| {
        let change = s.spawn(move || {
            let mut alea = Alea(99);
            while !fini.load(Relaxed) {
                let e = 5 + alea.sous(19);
                decor[e * 3].store([interdite(), 0, 0x11, bons[e * 3]][alea.sous(4)], Relaxed);
            }
        });
        let fils: Vec<_> = (0..6u64)
            .map(|f| {
                s.spawn(move || {
                    let mut alea = Alea(0x51_7C_C1B7 + f);
                    let m = Monde::neuf(&mut alea, [30, 25], false);
                    let c = m.contexte.as_ptr().cast();
                    let d = contexte.as_ptr().cast();
                    // SAFETY: deux mondes vivants ; dans le second, la boucle s'arrête avant ce qui change.
                    unsafe {
                        let (a, b) = (avance_boucle_sans(c, IMAGE), avance_boucle_sans(d, IMAGE));
                        for k in 0..4000 {
                            assert_eq!(avance_boucle_avec(c, IMAGE), a);
                            assert_eq!(avance_boucle_avec(d, IMAGE), b);
                            if k % 64 == 0 {
                                rallumer();
                            }
                        }
                    }
                    (8000, 4000 * (55 + 24))
                })
            })
            .collect();
        for f in fils {
            let (t, o) = f.join().unwrap();
            attendus += t;
            attendus_objets += o;
        }
        fini.store(true, Relaxed);
        change.join().unwrap();
    });
    // Coupée (trop de refus entre deux reprises), elle ne compte pas.
    assert!((1..=attendus).contains(&(larp_tours() - tours)), "{}", larp_tours() - tours);
    assert!((1..=attendus_objets).contains(&(larp_objets() - objets)));
}

fn larp_tours() -> u64 {
    // SAFETY: un compteur de notre programme.
    unsafe { larp_avance_tours.load(Relaxed) }
}

fn larp_objets() -> u64 {
    // SAFETY: un compteur de notre programme.
    unsafe { larp_avance_objets.load(Relaxed) }
}

#[test]
fn ailleurs_que_la_boucle_connue_rien_n_est_pose() {
    let _seul = seul();
    let mut autre = [TETE[0], TETE[1], TETE[2], TETE[3], TETE[4] ^ 1, 0xC3];
    // SAFETY: des octets à nous, que personne n'exécute.
    assert!(unsafe { poser(autre.as_mut_ptr() as usize) }.is_err());
    assert_eq!(autre, [TETE[0], TETE[1], TETE[2], TETE[3], TETE[4] ^ 1, 0xC3]);
}

#[test]
fn le_reglage_se_lit() {
    assert_eq!([None, Some(""), Some("0"), Some("oui")].map(lire), [Reglage::Coupe; 4]);
    assert_eq!([Some("1"), Some(" 1 "), Some("mesure")].map(lire), [Reglage::Allume, Reglage::Allume, Reglage::Mesure]);
}

#[test]
fn la_mesure_alterne_et_laisse_la_premiere_image() {
    let etats: Vec<_> = (0..TRANCHE * 4).map(|n| etat(Reglage::Mesure, n)).collect();
    assert_eq!(etats.iter().filter(|e| e.0).count(), etats.len() / 2);
    assert_eq!(etats.iter().filter(|e| !e.1).count(), 4);
    assert!(etats.windows(2).all(|e| e[0].0 == e[1].0 || !e[1].1), "un changement d'état tombe sur une image non comptée");
    assert_eq!(etat(Reglage::Allume, 0), (true, true));
}

#[test]
fn le_milieu_des_durees() {
    let d: Durees = [const { AtomicU32::new(0) }; CASES];
    assert_eq!(milieu(&d), (0, 0.0));
    for us in [900, 1000, 1010, 9000, 90_000] {
        d[case(Duration::from_micros(us))].fetch_add(1, Relaxed);
    }
    let (n, m) = milieu(&d);
    assert_eq!(n, 5);
    assert!((m - 1.025).abs() < 1e-9, "{m}");
    assert_eq!(milieu(&d).0, 0, "les cases sont vidées");
}
