//! Essais de `LARP_HNH_LECTURES_JOINTES` : ce que la passe reunit, ce qu'elle laisse, et les memes octets lus avant et
//! apres pour des adresses ordinaires et extremes.
use super::super::super::*;
use super::super::ALL;
use super::BORNE;
use crate::emit::by_hash::TEST_LECTURES_JOINTES;
use crate::emit::shader::Shader;

fn avec<T>(mode: u8, f: impl FnOnce() -> T) -> T {
    TEST_LECTURES_JOINTES.with(|c| c.set(Some(mode)));
    let r = f();
    TEST_LECTURES_JOINTES.with(|c| c.set(None));
    r
}

/// Comment l'adresse est bornee.
#[derive(Clone, Copy, Debug)]
enum Forme {
    Borne,
    Vue,
    Tas,
}

struct Essai {
    s: Shader,
    b: usize,
    tampon: V,
    /// L'index et le decalage de vue, donnees du programme.
    index: V,
    vue: V,
    sortie: V,
    lus: Vec<V>,
    /// Les calculs deja faits : dans un vrai programme, les doublons sont partis bien avant cette passe.
    faits: Vec<(Bin, V, u32, V)>,
}

impl Essai {
    fn neuf() -> Self {
        let mut s = Shader::new(false);
        let b = s.entry;
        let tampon = s.root_srv_handle(3);
        let (pi, pv) = (s.m.global("index", s.t.i32, 3), s.m.global("vue", s.t.i32, 3));
        let sortie = s.m.global("sortie", s.t.f32, 3);
        let (index, vue) = (s.m.load(b, pi), s.m.load(b, pv));
        Self { s, b, tampon, index, vue, sortie, lus: Vec::new(), faits: Vec::new() }
    }
    fn i(&mut self, op: Bin, a: V, k: u32) -> V {
        if let Some(fait) = self.faits.iter().find(|f| (f.0, f.1, f.2) == (op, a, k)) {
            return fait.3;
        }
        let quoi = self.s.m.i32(k);
        let v = self.s.m.bin(self.b, op, a, quoi);
        self.faits.push((op, a, k, v));
        v
    }
    fn deux(&mut self, code: u32, a: V, b: V) -> V {
        self.s.op(self.b, "binary.i32", Attr::ReadNone, self.s.t.i32, code, &[a, b])
    }
    /// `index * pas + octet`. La borne, c'est `Shader::op` qui la met a chaque lecture, comme dans un vrai programme.
    fn adresse(&mut self, pas: u32, octet: u32, forme: Forme) -> V {
        let element = self.i(Bin::Mul, self.index, pas);
        let at = if octet == 0 { element } else { self.i(Bin::Add, element, octet) };
        match forme {
            Forme::Borne => at,
            Forme::Vue | Forme::Tas => {
                let masque = if matches!(forme, Forme::Vue) { 12 } else { 0x7fff_0000 };
                let vue = self.i(Bin::And, self.vue, masque);
                let somme = self.s.m.bin(self.b, Bin::Add, at, vue);
                self.deux(39, at, somme)
            }
        }
    }
    /// Lit un mot, garde a la fin du programme.
    fn lire(&mut self, tampon: V, at: V) {
        let (rien, un, quatre) = (self.s.m.undef(self.s.t.i32), self.s.m.i8(1), self.s.m.i32(4));
        let ret = self.s.t.res_ret;
        let r = self.s.op(self.b, "rawBufferLoad.f32", Attr::ReadOnly, ret, 139, &[tampon, at, rien, un, quatre]);
        let x = self.s.m.extract(self.b, r, 0);
        self.lus.push(x);
    }
    fn fin(&mut self) {
        for x in std::mem::take(&mut self.lus) {
            self.s.m.store(self.b, self.sortie, x);
        }
        self.s.m.terminate(self.b, Term::Ret);
    }
    /// (adresse, combien de mots) de chaque lecture restante.
    fn lectures(&self) -> Vec<(V, u32)> {
        let m = &self.s.m;
        m.blocks[self.b]
            .body
            .iter()
            .filter_map(|&i| match &m.insts[i as usize].op {
                Op::Call(f, a) if m.funcs[*f as usize].name == "dx.op.rawBufferLoad.f32" => {
                    Some((a[2], m.int_k(a[4]).unwrap().1.count_ones()))
                }
                _ => None,
            })
            .collect()
    }
    /// L'octet que lit chaque valeur gardee, dans l'ordre du programme.
    fn octets(&self, index: u32, vue: u32) -> Vec<u32> {
        let m = &self.s.m;
        let mut lus = Vec::new();
        for &i in &m.blocks[self.b].body {
            let Op::Store(_, x) = m.insts[i as usize].op else {
                continue;
            };
            let V::Inst(x) = x else { panic!("une valeur lue") };
            let Op::Extract(V::Inst(r), voie) = m.insts[x as usize].op else { panic!("un mot d'une lecture") };
            let Op::Call(_, a) = &m.insts[r as usize].op else { panic!("une lecture") };
            assert!(m.int_k(a[4]).unwrap().1 >> voie & 1 == 1, "un mot demande");
            lus.push(self.vaut(a[2], index, vue) + 4 * voie);
        }
        lus
    }
    fn vaut(&self, v: V, index: u32, vue: u32) -> u32 {
        let m = &self.s.m;
        if v == self.index {
            return index;
        }
        if v == self.vue {
            return vue;
        }
        if let Some((_, k)) = m.int_k(v) {
            return k as u32;
        }
        let V::Inst(i) = v else { panic!("une valeur") };
        let f = |v| self.vaut(v, index, vue);
        match &m.insts[i as usize].op {
            &Op::Bin(Bin::Add, a, b) => f(a).wrapping_add(f(b)),
            &Op::Bin(Bin::Sub, a, b) => f(a).wrapping_sub(f(b)),
            &Op::Bin(Bin::Mul, a, b) => f(a).wrapping_mul(f(b)),
            &Op::Bin(Bin::And, a, b) => f(a) & f(b),
            &Op::Bin(Bin::Shl, a, b) => f(a) << f(b),
            Op::Call(_, a) if m.int_k(a[0]) == Some((32, 39)) => f(a[1]).max(f(a[2])),
            Op::Call(_, a) if m.int_k(a[0]) == Some((32, 40)) => f(a[1]).min(f(a[2])),
            autre => panic!("{autre:?}"),
        }
    }
}

/// Une suite d'elements de `pas` octets, `mots` mots chacun, lus un par un.
fn serie(pas: u32, mots: u32, forme: Forme, a_l_envers: bool) -> Essai {
    let mut e = Essai::neuf();
    for k in 0..mots {
        let k = if a_l_envers { mots - 1 - k } else { k };
        let at = e.adresse(pas, 4 * k, forme);
        e.lire(e.tampon, at);
    }
    e.fin();
    e
}

/// Des valeurs au hasard, toujours les memes, et les extremes.
fn valeurs(pas: u32) -> Vec<u32> {
    let mut v: Vec<u32> = vec![0, 1, 2, 3, 100, 65_535, 1 << 20, 1 << 27, 1 << 30, 1 << 31, u32::MAX, u32::MAX - 1];
    for bord in [BORNE as u32, 1 << 31, u32::MAX] {
        v.extend((0..40).map(|k| (bord / pas).wrapping_sub(20).wrapping_add(k)));
    }
    // L'element qui tombe juste avant 2^32 : l'inverse de `pas` quand il est impair, a une puissance de deux pres.
    let (deux, impair) = (pas.trailing_zeros(), pas >> pas.trailing_zeros());
    let inverse = (0..5).fold(impair, |x, _| x.wrapping_mul(2u32.wrapping_sub(impair.wrapping_mul(x))));
    for reste in 1..=6u32 {
        v.push((0u32.wrapping_sub(4 * reste) >> deux).wrapping_mul(inverse));
    }
    let mut x = 0x2545_f491u32;
    for _ in 0..150 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        v.push(x);
        v.push(x >> 12);
    }
    v
}

/// Une vue de `taille` octets : au dela, 0.
fn mot(octet: u32, taille: u32) -> u32 {
    if octet >= taille { 0 } else { (octet / 4).wrapping_mul(0x9e37_79b1) | 1 }
}

#[test]
fn les_memes_mots_avant_et_apres_sauf_autour_de_2_puissance_32() {
    let mut autour = 0;
    for pas in [4, 12, 20, 28, 36, 44, 52, 68, 132] {
        for mots in 2..=4 {
            for (forme, vues) in [
                (Forme::Borne, &[0u32][..]),
                (Forme::Vue, &[0, 4, 8, 12][..]),
                (Forme::Tas, &[0, 0x10_0000, 0x7fff_0000, u32::MAX][..]),
            ] {
                for a_l_envers in [false, true] {
                    let avant = serie(pas, mots, forme, a_l_envers);
                    let mut apres = serie(pas, mots, forme, a_l_envers);
                    assert!(apres.s.m.joindre_les_lectures(false), "{pas} {mots} {forme:?} {a_l_envers}");
                    let l = apres.lectures();
                    assert_eq!((l.len(), l[0].1), (1, mots), "{pas} {mots} {forme:?} {a_l_envers}");
                    for index in valeurs(pas) {
                        for &vue in vues {
                            let (a, b) = (avant.octets(index, vue), apres.octets(index, vue));
                            let debut = index.wrapping_mul(pas);
                            let passe = debut.checked_add(4 * (mots - 1)).is_none();
                            for taille in [48, 1 << 20, 0x7fff_ffc0] {
                                let (x, y): (Vec<_>, Vec<_>) = (
                                    a.iter().map(|&o| mot(o, taille)).collect(),
                                    b.iter().map(|&o| mot(o, taille)).collect(),
                                );
                                if passe {
                                    autour += 1;
                                    assert!(y.iter().all(|&v| v == 0), "{pas} {index:#x}");
                                } else {
                                    assert_eq!(x, y, "{pas} {mots} {forme:?} {index:#x} {vue:#x} {taille:#x}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // Le cas de bord a bien ete visite.
    assert!(autour > 1000, "{autour}");
}

#[test]
fn ne_reunit_ni_par_dessus_un_trou_ni_au_dela_de_quatre_mots_ni_entre_deux_tampons() {
    // Un trou d'un mot : deux lectures.
    let mut e = Essai::neuf();
    for octet in [0, 8] {
        let at = e.adresse(12, octet, Forme::Borne);
        e.lire(e.tampon, at);
    }
    e.fin();
    e.s.m.joindre_les_lectures(false);
    assert_eq!(e.lectures().len(), 2);
    // Six mots : quatre et deux.
    let mut e = serie(24 + 4, 6, Forme::Vue, false);
    e.s.m.joindre_les_lectures(false);
    assert_eq!(e.lectures().iter().map(|l| l.1).collect::<Vec<_>>(), [4, 2]);
    // Deux tampons.
    let mut e = Essai::neuf();
    let autre = e.s.root_srv_handle(5);
    for (tampon, octet) in [(e.tampon, 0), (autre, 4)] {
        let at = e.adresse(12, octet, Forme::Borne);
        e.lire(tampon, at);
    }
    e.fin();
    assert!(!e.s.m.joindre_les_lectures(false));
    assert_eq!(e.lectures().len(), 2);
    // Deux decalages de vue : la meme adresse, mais pas les memes octets.
    let mut e = Essai::neuf();
    for (octet, forme) in [(0, Forme::Vue), (4, Forme::Tas), (8, Forme::Borne)] {
        let at = e.adresse(12, octet, forme);
        e.lire(e.tampon, at);
    }
    e.fin();
    let avant = e.octets(7, 0x10_0008);
    e.s.m.joindre_les_lectures(false);
    assert_eq!(e.lectures().len(), 3);
    assert_eq!(avant, e.octets(7, 0x10_0008));
}

#[test]
fn une_ecriture_entre_deux_lectures_les_garde_separees() {
    let mut e = Essai::neuf();
    let at = e.adresse(12, 0, Forme::Borne);
    e.lire(e.tampon, at);
    let quatre = e.s.m.i32(4);
    e.s.op(e.b, "barrier", Attr::NoDuplicate, e.s.t.void, 80, &[quatre]);
    let at = e.adresse(12, 4, Forme::Borne);
    e.lire(e.tampon, at);
    e.fin();
    e.s.m.joindre_les_lectures(false);
    assert_eq!(e.lectures().len(), 2);
}

#[test]
fn coupe_la_traduction_est_celle_d_avant_et_allumee_une_lecture_remplace_trois() {
    let compte = |mode| {
        avec(mode, || {
            let mut e = serie(12, 3, Forme::Vue, false);
            e.s.m.optimise(ALL);
            e.lectures().iter().map(|l| l.1).collect::<Vec<_>>()
        })
    };
    assert_eq!(compte(0), [1, 1, 1]);
    // Le mode 1 ne touche que les programmes de la liste : ici, aucun.
    assert_eq!(compte(1), [1, 1, 1]);
    assert_eq!(compte(2), [3]);
}
