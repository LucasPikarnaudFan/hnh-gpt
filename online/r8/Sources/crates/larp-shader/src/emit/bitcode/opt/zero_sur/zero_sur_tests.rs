//! Essais de `LARP_HNH_ZERO_SUR` sur de petits programmes ecrits a la main.
use super::super::super::*;
use super::{Fait, INF};
use crate::emit::bitcode::{Attr, pred};

fn avec<T>(niveau: u32, f: impl FnOnce() -> T) -> T {
    crate::emit::TEST_ZERO_SUR.with(|c| c.set(Some(niveau)));
    let r = f();
    crate::emit::TEST_ZERO_SUR.with(|c| c.set(None));
    r
}

/// Un petit programme : des lectures, des calculs, et une sortie.
struct Essai {
    m: Module,
    b: usize,
    f32t: Ty,
}

impl Essai {
    fn neuf() -> Self {
        let mut m = Module::default();
        let b = m.new_block();
        let f32t = m.float();
        Self { m, b, f32t }
    }
    /// Une valeur recue d'un autre etage (LoadInput).
    fn lire(&mut self) -> V {
        self.appel("dx.op.loadInput.f32", 4, &[])
    }
    /// Une case d'un tableau du programme.
    fn case(&mut self) -> V {
        let p = self.m.global("tableau", self.f32t, 3);
        self.m.load(self.b, p)
    }
    fn k(&mut self, x: f32) -> V {
        self.m.f32(x.to_bits())
    }
    fn appel(&mut self, nom: &str, code: u32, args: &[V]) -> V {
        let i32t = self.m.int(32);
        let mut types = vec![i32t];
        types.extend(args.iter().map(|_| self.f32t));
        let sig = self.m.func_ty(self.f32t, types);
        let f = self.m.function(nom, sig, Some(Attr::ReadNone), false);
        let mut a = vec![self.m.i32(code)];
        a.extend_from_slice(args);
        self.m.call(self.b, f, a)
    }
    fn un(&mut self, code: u32, x: V) -> V {
        self.appel("dx.op.unary.f32", code, &[x])
    }
    fn bin(&mut self, op: Bin, a: V, b: V) -> V {
        self.m.bin(self.b, op, a, b)
    }
    /// La forme exacte de la console, comme le traducteur l'ecrit.
    fn legacy(&mut self, a: V, b: V) -> V {
        let (m, c) = (&mut self.m, self.b);
        let produit = m.bin(c, Bin::Mul, a, b);
        let zero = m.f32(0);
        let (za, zb) = (m.cmp(c, pred::OEQ, a, zero), m.cmp(c, pred::OEQ, b, zero));
        let l_un = m.bin(c, Bin::Or, za, zb);
        m.select(c, l_un, zero, produit)
    }
    /// Ce qui reste de la garde du produit `r` apres le nettoyage : (test de a, test de b).
    fn reste(&mut self, r: V, a: V, b: V) -> (bool, bool) {
        let sortie = self.m.global("sortie", self.f32t, 3);
        self.m.store(self.b, sortie, r);
        self.m.terminate(self.b, Term::Ret);
        self.m.enleve_gardes_inutiles();
        let garde = self.m.insts.iter().enumerate().rev().find_map(|(i, x)| {
            let Op::Store(p, v) = x.op else { return None };
            (p == sortie).then_some((i, v))
        });
        let V::Inst(i) = garde.expect("la sortie").1 else { return (false, false) };
        let Op::Select(test, _, _) = self.m.insts[i as usize].op else {
            assert!(matches!(self.m.insts[i as usize].op, Op::Bin(Bin::Mul, _, _)));
            return (false, false);
        };
        let mut r = (false, false);
        let mut pile = vec![test];
        while let Some(V::Inst(c)) = pile.pop() {
            match self.m.insts[c as usize].op {
                Op::Bin(Bin::Or, x, y) => pile.extend([x, y]),
                Op::Cmp(pred::OEQ, x, _) => {
                    r.0 |= x == a;
                    r.1 |= x == b;
                }
                _ => panic!("garde inattendue"),
            }
        }
        r
    }
}

#[test]
fn une_valeur_lue_peut_etre_cassee() {
    avec(1, || {
        // Deux valeurs lues : l'une peut etre nulle pendant que l'autre est cassee.
        let mut e = Essai::neuf();
        let (a, b) = (e.lire(), e.lire());
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, true));
        // Le cas des flammes : un facteur borne entre 0 et 1, l'autre lu. Un seul test suffit.
        let mut e = Essai::neuf();
        let (x, b) = (e.lire(), e.lire());
        let a = e.un(7, x);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, false));
        // L'inverse d'une valeur lue peut etre infini, et nul (inverse de l'infini).
        let mut e = Essai::neuf();
        let (a, x, un) = (e.lire(), e.lire(), e.k(1.0));
        let b = e.bin(Bin::SDiv, un, x);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, true));
        // Une difference entre voisins : le voisin n'a peut-etre rien calcule.
        let mut e = Essai::neuf();
        let (x, y) = (e.lire(), e.lire());
        let (a, borne) = (e.un(7, x), e.un(7, y));
        let b = e.un(83, borne);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, false));
    });
    // Lectures supposees saines : le produit de deux valeurs lues redevient ordinaire,
    // l'inverse d'une valeur lue garde son test.
    avec(2, || {
        let mut e = Essai::neuf();
        let (a, b) = (e.lire(), e.lire());
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (false, false));
        let mut e = Essai::neuf();
        let (a, x, un) = (e.lire(), e.lire(), e.k(1.0));
        let b = e.bin(Bin::SDiv, un, x);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, false));
    });
}

#[test]
fn ce_qui_est_prouve_redevient_ordinaire() {
    avec(1, || {
        // Un facteur constant ni nul ni infini.
        let mut e = Essai::neuf();
        let (a, k) = (e.lire(), e.k(255.0));
        let r = e.legacy(a, k);
        assert_eq!(e.reste(r, a, k), (false, false));
        // Deux facteurs bornes.
        let mut e = Essai::neuf();
        let (x, y) = (e.lire(), e.lire());
        let (a, b) = (e.un(7, x), e.un(7, y));
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (false, false));
        // Racine inverse d'une somme bornee par le bas : jamais infinie.
        let mut e = Essai::neuf();
        let (x, y, eps) = (e.lire(), e.lire(), e.k(1e-4));
        let a = e.un(7, x);
        let s = e.appel("dx.op.binary.f32", 35, &[y, eps]);
        let b = e.un(25, s);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (false, false));
        // La meme racine sans borne : le test du facteur borne reste.
        let mut e = Essai::neuf();
        let (x, y) = (e.lire(), e.lire());
        let a = e.un(7, x);
        let s = e.un(7, y);
        let b = e.un(25, s);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, false));
        // Un carre.
        let mut e = Essai::neuf();
        let a = e.lire();
        let r = e.legacy(a, a);
        assert_eq!(e.reste(r, a, a), (false, false));
    });
}

#[test]
fn un_produit_trop_grand_devient_infini() {
    avec(2, || {
        // Quatre valeurs d'au plus 2^40 : leur produit peut depasser le plus grand nombre.
        let mut e = Essai::neuf();
        let (a, x, y) = (e.lire(), e.lire(), e.lire());
        let p = e.bin(Bin::Mul, x, y);
        let b = e.bin(Bin::Mul, p, p);
        let r = e.legacy(a, b);
        assert_eq!(e.reste(r, a, b), (true, false));
    });
}

#[test]
fn seule_une_vraie_lecture_est_supposee_saine() {
    // Une case d'un tableau du programme peut porter un calcul casse ; la valeur d'un
    // voisin de l'image n'a peut-etre pas ete calculee.
    for niveau in [1, 2] {
        avec(niveau, || {
            let mut e = Essai::neuf();
            let (x, b) = (e.lire(), e.case());
            let a = e.un(7, x);
            let r = e.legacy(a, b);
            assert_eq!(e.reste(r, a, b), (true, false));
            let mut e = Essai::neuf();
            let (x, y) = (e.lire(), e.lire());
            let (a, y) = (e.un(7, x), e.un(7, y));
            let b = e.un(123, y);
            let r = e.legacy(a, b);
            assert_eq!(e.reste(r, a, b), (true, false));
        });
    }
}

#[test]
fn les_intervalles_tiennent_les_cas_limites() {
    let zero_un = Fait::de(0.0, 1.0, false);
    let positif = Fait::de(0.0, INF, false);
    // 0 fois l'infini : pas un nombre, sauf si le facteur nul est teste.
    assert!(zero_un.fois(positif, false, false).nan);
    assert!(!zero_un.fois(positif, true, false).nan);
    assert_eq!(zero_un.fois(positif, true, false).haut, INF);
    // « Pas un nombre » laisse passer l'autre dans min et max.
    assert_eq!(Fait::TOUT.max(zero_un), Fait::de(0.0, INF, false));
    assert_eq!(Fait::TOUT.min(zero_un), Fait::de(-INF, 1.0, false));
    assert_eq!(Fait::TOUT.max(zero_un).min(Fait::constante(1.0)), zero_un);
    // Un nombre plus petit que le plus petit normal compte comme nul.
    assert!(Fait::constante(1e-40).peut_valoir_zero());
    assert!(!Fait::constante(-2.0).peut_valoir_zero());
    // L'infini moins l'infini.
    assert!(positif.plus(positif.oppose()).nan);
    assert!(!positif.plus(positif).nan);
    // Une boucle qui grandit finit au palier, puis a l'infini.
    let g = Fait::de(0.0, 3.0, false).palier(zero_un);
    assert_eq!(g.haut, 1_048_576.0);
    assert_eq!(Fait::de(0.0, 2e6, false).palier(g).haut, INF);
}

#[test]
fn une_boucle_ne_cache_pas_un_facteur_casse() {
    // Une moyenne qui se nourrit d'elle-meme : somme = somme + lu. La garde doit rester.
    avec(1, || {
        let mut e = Essai::neuf();
        let f32t = e.f32t;
        let lu = e.lire();
        let x = e.lire();
        let borne = e.un(7, x);
        let zero = e.k(0.0);
        let corps = e.m.new_block();
        let fin = e.m.new_block();
        e.m.terminate(e.b, Term::Br(corps));
        let somme = e.m.phi(corps, f32t);
        let suite = e.m.bin(corps, Bin::Add, somme, lu);
        let encore = e.m.cmp(corps, pred::OLT, suite, borne);
        e.m.terminate(corps, Term::CondBr(encore, corps, fin));
        e.m.set_phi(somme, vec![(zero, e.b), (suite, corps)]);
        e.b = fin;
        let r = e.legacy(borne, suite);
        assert_eq!(e.reste(r, borne, suite), (true, false));
        // Un produit de facteurs entre 0 et 1 reste entre 0 et 1, boucle comprise.
        let mut e = Essai::neuf();
        let x = e.lire();
        let y = e.lire();
        let (borne, autre) = (e.un(7, x), e.un(7, y));
        let un = e.k(1.0);
        let corps = e.m.new_block();
        let fin = e.m.new_block();
        e.m.terminate(e.b, Term::Br(corps));
        let p = e.m.phi(corps, f32t);
        let suite = e.m.bin(corps, Bin::Mul, p, borne);
        let encore = e.m.cmp(corps, pred::OLT, suite, autre);
        e.m.terminate(corps, Term::CondBr(encore, corps, fin));
        e.m.set_phi(p, vec![(un, e.b), (suite, corps)]);
        e.b = fin;
        let r = e.legacy(autre, suite);
        assert_eq!(e.reste(r, autre, suite), (false, false));
    });
}

/// Le nettoyage change `-x * 0.2` en `x * -0.2` et laisse le test sur `-x`.
#[test]
fn un_test_sur_le_nombre_oppose_est_reconnu() {
    let sur_l_oppose = |k: Option<f32>| {
        avec(1, || {
            let mut e = Essai::neuf();
            let (x, moins_zero, zero) = (e.lire(), e.k(-0.0), e.k(0.0));
            let b = match k {
                Some(k) => e.k(k),
                None => e.lire(),
            };
            let oppose = e.bin(Bin::Sub, moins_zero, x);
            let test = e.m.cmp(e.b, pred::OEQ, oppose, zero);
            let produit = e.bin(Bin::Mul, x, b);
            let r = e.m.select(e.b, test, zero, produit);
            e.reste(r, oppose, b)
        })
    };
    // Un facteur constant : le test ne sert a rien. L'autre lu : il reste.
    assert_eq!(sur_l_oppose(Some(-0.2)), (false, false));
    assert_eq!(sur_l_oppose(None), (true, false));
}

/// Une garde que le nettoyage a melee a une autre condition garde son produit.
#[test]
fn une_garde_melee_a_une_autre_condition_ne_porte_pas_fast() {
    let fabrique = || {
        let mut e = Essai::neuf();
        let (a, b, autre, zero) = (e.lire(), e.lire(), e.lire(), e.k(0.0));
        let produit = e.bin(Bin::Mul, a, b);
        let (za, zb) = (e.m.cmp(e.b, pred::OEQ, a, zero), e.m.cmp(e.b, pred::OEQ, b, zero));
        let l_un = e.bin(Bin::Or, za, zb);
        let ailleurs = e.m.cmp(e.b, pred::OLT, autre, zero);
        let tout = e.bin(Bin::Or, ailleurs, l_un);
        let r = e.m.select(e.b, tout, zero, produit);
        let sortie = e.m.global("sortie", e.f32t, 3);
        e.m.store(e.b, sortie, r);
        e.m.terminate(e.b, Term::Ret);
        let i = e.m.insts.iter().position(|x| matches!(x.op, Op::Bin(Bin::Mul, _, _))).unwrap();
        e.m.strict_fp_insts()[i]
    };
    assert!(avec(1, fabrique));
    assert!(!avec(0, fabrique));
}

#[test]
fn le_produit_garde_ne_porte_pas_fast() {
    let fabrique = || {
        let mut e = Essai::neuf();
        let (x, b) = (e.lire(), e.lire());
        let a = e.un(7, x);
        let r = e.legacy(a, b);
        e.reste(r, a, b);
        let i = e.m.insts.iter().position(|x| matches!(x.op, Op::Bin(Bin::Mul, _, _))).unwrap();
        e.m.strict_fp_insts()[i]
    };
    assert!(avec(1, fabrique));
    // Le temoin : regle coupee, le meme produit le porte.
    assert!(!avec(0, fabrique));
}
