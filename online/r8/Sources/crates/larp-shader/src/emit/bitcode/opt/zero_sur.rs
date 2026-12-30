// HNH* : tout ce fichier est un ajout (`larp_shader::texte_sans_ajouts`).
//! `LARP_HNH_ZERO_SUR` (coupe par defaut) : la regle de la console « 0 fois
//! n'importe quoi = 0 », gardee partout ou elle peut compter.
//!
//! La console a une multiplication particuliere (`v_mul_legacy_f32` et sa
//! famille) : un facteur nul donne 0, meme si l'autre est infini ou n'est pas
//! un nombre. La carte du PC ne l'a pas : 0 fois l'infini y donne « pas un
//! nombre ». La passe `FAST_MUL_LEGACY` prend quand meme la multiplication
//! ordinaire des que [`Module::may_be_non_finite`] ne voit pas de danger ; or
//! cette fonction repond « pas de danger » pour tout ce qu'elle ne connait pas
//! (une valeur lue en memoire, un produit, une somme) et ne regarde qu'a
//! quelques pas.
//!
//! Ici la preuve change de cote. Le traducteur ecrit la forme exacte partout
//! (`select(a == 0 || b == 0, 0, a * b)`), puis chaque test de zero n'est
//! enleve que s'il est PROUVE inutile, quelles que soient les donnees lues :
//! « a == 0 » ne sert que si `a` peut valoir 0 ET si `b` peut etre infini ou
//! casse. La preuve est un intervalle par valeur, propage dans l'ordre du
//! programme, boucles comprises ; ce qu'on ne connait pas peut tout valoir.
//!
//! `1` : rien n'est suppose des donnees lues. `2` (moins cher, moins sur) :
//! une valeur lue en memoire, dans une image ou recue d'un autre etage est
//! supposee etre un vrai nombre d'au plus 2^40 ; seuls les calculs du programme
//! peuvent alors la casser.
//!
//! Le signe d'un zero n'est pas garde (-0 au lieu de +0), comme avant.

use super::{Bin, Cast, Const, Module, Op, TypeDef, V, pred, successors};

const INF: f32 = f32::INFINITY;

/// Ce que vaut un nombre a virgule quelles que soient les donnees : il est entre
/// `bas` et `haut` (infinis compris) ou, si `nan`, n'est peut-etre pas un nombre.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fait {
    bas: f32,
    haut: f32,
    nan: bool,
}

impl Fait {
    const TOUT: Self = Self { bas: -INF, haut: INF, nan: true };

    /// Une borne qui ne se calcule pas (infini moins infini) ne dit rien.
    fn de(bas: f32, haut: f32, nan: bool) -> Self {
        Self {
            bas: if bas.is_nan() { -INF } else { bas },
            haut: if haut.is_nan() { INF } else { haut },
            nan,
        }
    }

    fn constante(x: f32) -> Self {
        if x.is_nan() { Self::TOUT } else { Self::de(x, x, false) }
    }

    fn union(self, o: Self) -> Self {
        Self { bas: self.bas.min(o.bas), haut: self.haut.max(o.haut), nan: self.nan || o.nan }
    }

    fn infini(self) -> bool {
        self.bas == -INF || self.haut == INF
    }

    /// Un vrai nombre, quoi que lise le programme.
    fn fini(self) -> bool {
        !self.nan && !self.infini()
    }

    /// Les nombres plus petits que le plus petit normal comptent comme 0 : la
    /// console et la carte les y ramenent.
    fn peut_valoir_zero(self) -> bool {
        self.bas < f32::MIN_POSITIVE && self.haut > -f32::MIN_POSITIVE
    }

    /// Les fonctions approchees de la carte (racine, puissance, quotient) :
    /// une marge bien plus large que l'erreur permise.
    fn marge(self) -> Self {
        let m = |x: f32| x.abs() * 0.001;
        Self::de(self.bas - m(self.bas), self.haut + m(self.haut), self.nan)
    }

    /// L'enveloppe des coins d'un produit ou d'un quotient. Un coin « 0 fois
    /// l'infini » n'est pas un nombre : `nan` le dit deja, et les coins voisins
    /// encadrent tout le reste.
    fn coins(c: [f32; 4], nan: bool) -> Self {
        let (mut bas, mut haut) = (INF, -INF);
        for x in c.into_iter().filter(|x| !x.is_nan()) {
            bas = bas.min(x);
            haut = haut.max(x);
        }
        if bas > haut { Self::de(-INF, INF, nan) } else { Self::de(bas, haut, nan) }
    }

    fn oppose(self) -> Self {
        Self::de(-self.haut, -self.bas, self.nan)
    }

    fn valeur_absolue(self) -> Self {
        if self.bas >= 0.0 {
            self
        } else if self.haut <= 0.0 {
            self.oppose()
        } else {
            Self::de(0.0, self.haut.max(-self.bas), self.nan)
        }
    }

    fn plus(self, o: Self) -> Self {
        let nan = self.nan
            || o.nan
            || (self.haut == INF && o.bas == -INF)
            || (self.bas == -INF && o.haut == INF);
        Self::de(self.bas + o.bas, self.haut + o.haut, nan)
    }

    /// `a_garde` : le programme rend 0 quand ce facteur est nul.
    fn fois(self, o: Self, a_garde: bool, b_garde: bool) -> Self {
        let nan = self.nan
            || o.nan
            || (!a_garde && self.peut_valoir_zero() && o.infini())
            || (!b_garde && o.peut_valoir_zero() && self.infini());
        let (a, b) = (self, o);
        Self::coins([a.bas * b.bas, a.bas * b.haut, a.haut * b.bas, a.haut * b.haut], nan)
    }

    fn carre(self) -> Self {
        let x = self.valeur_absolue();
        Self::de(x.bas * x.bas, x.haut * x.haut, x.nan)
    }

    fn sur(self, o: Self) -> Self {
        let nan = self.nan
            || o.nan
            || (self.peut_valoir_zero() && o.peut_valoir_zero())
            || (self.infini() && o.infini());
        if o.peut_valoir_zero() {
            return Self::de(-INF, INF, nan);
        }
        let (a, b) = (self, o);
        Self::coins([a.bas / b.bas, a.bas / b.haut, a.haut / b.bas, a.haut / b.haut], nan).marge()
    }

    /// Le plus grand des deux ; « pas un nombre » laisse passer l'autre.
    fn max(self, o: Self) -> Self {
        let mut r = Self::de(self.bas.max(o.bas), self.haut.max(o.haut), self.nan && o.nan);
        if self.nan {
            r.bas = r.bas.min(o.bas);
        }
        if o.nan {
            r.bas = r.bas.min(self.bas);
        }
        r
    }

    fn min(self, o: Self) -> Self {
        self.oppose().max(o.oppose()).oppose()
    }

    /// Une boucle qui fait grandir un intervalle : on saute au palier suivant,
    /// pour finir en quelques tours.
    fn palier(self, avant: Self) -> Self {
        let monte = |x: f32| [0.0, 1.0, 1_048_576.0].into_iter().find(|p| x <= *p).unwrap_or(INF);
        Self {
            bas: if self.bas < avant.bas { -monte(-self.bas) } else { self.bas },
            haut: if self.haut > avant.haut { monte(self.haut) } else { self.haut },
            nan: self.nan,
        }
    }
}

/// Un produit garde : `select(test, 0, a * b)`, et le test de chaque facteur.
#[derive(Clone, Copy)]
struct Garde {
    produit: V,
    a: V,
    b: V,
    test_a: Option<V>,
    test_b: Option<V>,
}

impl Module {
    fn garde_de(&self, i: u32) -> Option<Garde> {
        let Op::Select(test, zero, produit) = self.insts[i as usize].op else {
            return None;
        };
        if self.f32_value(zero).map(f32::to_bits) != Some(0) {
            return None;
        }
        let &Op::Bin(Bin::Mul, a, b) = self.op_of(produit)? else {
            return None;
        };
        let facteur = |c: V| -> Option<V> {
            let &Op::Cmp(pred::OEQ, x, y) = self.op_of(c)? else {
                return None;
            };
            let nul = |v: V| self.f32_value(v) == Some(0.0);
            (nul(y).then_some(x)).or(nul(x).then_some(y))
        };
        let mut g = Garde { produit, a, b, test_a: None, test_b: None };
        let (nu_a, nu_b) = (self.sans_signe(a), self.sans_signe(b));
        let mut note = |c: V| -> Option<()> {
            let x = self.sans_signe(facteur(c)?);
            if x == nu_a {
                g.test_a = Some(c);
            } else if x == nu_b {
                g.test_b = Some(c);
            } else {
                return None;
            }
            Some(())
        };
        match self.op_of(test)? {
            &Op::Bin(Bin::Or, c1, c2) => {
                note(c1)?;
                note(c2)?;
            }
            _ => note(test)?,
        }
        Some(g)
    }

    /// `x`, quand `v` est `-x` ou `|x|` : ils sont nuls ensemble. (Le nettoyage
    /// change `-x * 0.2` en `x * -0.2`, mais laisse le test sur `-x`.)
    fn sans_signe(&self, mut v: V) -> V {
        loop {
            v = match self.op_of(v) {
                Some(&Op::Bin(Bin::Sub, zero, x)) if self.f32_value(zero) == Some(0.0) => x,
                _ => match self.unary_arg(v, "dx.op.unary.f32", 6) {
                    Some(x) => x,
                    None => return v,
                },
            };
        }
    }

    /// Le produit d'une garde ne porte pas le drapeau `fast` : ce drapeau
    /// permet au pilote de supposer que rien n'est infini ni casse, donc de
    /// juger la garde inutile et de l'enlever. Vu large : une garde que le
    /// nettoyage a melee a une autre condition compte aussi.
    pub(in crate::emit::bitcode) fn produits_gardes_stricts(&self, strict: &mut [bool]) {
        let nul = |v: V| self.f32_value(v) == Some(0.0);
        for bloc in &self.blocks {
            for &i in &bloc.body {
                let Op::Select(test, x, y) = self.insts[i as usize].op else { continue };
                let produit = if nul(x) {
                    y
                } else if nul(y) {
                    x
                } else {
                    continue;
                };
                if let V::Inst(p) = produit
                    && matches!(self.insts[p as usize].op, Op::Bin(Bin::Mul, _, _))
                    && self.teste_un_zero(test, 6)
                {
                    strict[p as usize] = true;
                }
            }
        }
    }

    /// Une condition faite, en partie au moins, d'un test de zero.
    fn teste_un_zero(&self, test: V, pas: u32) -> bool {
        match self.op_of(test) {
            Some(&Op::Cmp(pred::OEQ | pred::UNE, x, y)) => {
                self.f32_value(x) == Some(0.0) || self.f32_value(y) == Some(0.0)
            }
            Some(&Op::Bin(Bin::Or | Bin::And | Bin::Xor, x, y)) if pas > 0 => {
                self.teste_un_zero(x, pas - 1) || self.teste_un_zero(y, pas - 1)
            }
            _ => false,
        }
    }

    /// Enleve les tests de zero prouves inutiles.
    pub(super) fn enleve_gardes_inutiles(&mut self) -> bool {
        let atteints = self.reached();
        let mut gardes = Vec::new();
        for (b, bloc) in self.blocks.iter().enumerate() {
            if atteints[b] {
                gardes.extend(bloc.body.iter().filter_map(|&i| Some((i, self.garde_de(i)?))));
            }
        }
        if gardes.is_empty() {
            return false;
        }
        let faits = self.faits();
        let mut repl: Vec<Option<V>> = vec![None; self.insts.len()];
        let (mut change, mut remplace) = (false, false);
        for (i, g) in gardes {
            let lire = |v: V| self.fait_de(&faits, v).unwrap_or(Fait::TOUT);
            let (a, b) = (lire(g.a), lire(g.b));
            let utile = |x: Fait, autre: Fait| x.peut_valoir_zero() && !autre.fini();
            let (reste_a, reste_b) = if g.a == g.b {
                (None, None)
            } else {
                (g.test_a.filter(|_| utile(a, b)), g.test_b.filter(|_| utile(b, a)))
            };
            match (reste_a, reste_b) {
                (None, None) => {
                    repl[i as usize] = Some(g.produit);
                    remplace = true;
                }
                (Some(c), None) if g.test_b.is_some() => {
                    self.garde_seule(i, c);
                    change = true;
                }
                (None, Some(c)) if g.test_a.is_some() => {
                    self.garde_seule(i, c);
                    change = true;
                }
                _ => {}
            }
        }
        if remplace {
            for bloc in &mut self.blocks {
                bloc.body.retain(|&i| repl[i as usize].is_none());
            }
            self.rewrite_values(&repl);
        }
        change || remplace
    }

    fn garde_seule(&mut self, i: u32, test: V) {
        if let Op::Select(c, _, _) = &mut self.insts[i as usize].op {
            *c = test;
        }
    }

    /// Ce qu'on sait de chaque valeur, dans l'ordre du programme, jusqu'a ce que
    /// plus rien ne change (les boucles demandent plusieurs tours).
    fn faits(&self) -> Vec<Option<Fait>> {
        let mut faits: Vec<Option<Fait>> = vec![None; self.insts.len()];
        let mut tours = vec![0u8; self.insts.len()];
        let ordre = self.ordre_des_blocs();
        loop {
            let mut change = false;
            for &b in &ordre {
                let bloc = &self.blocks[b];
                for &i in bloc.phis.iter().chain(&bloc.body) {
                    let k = i as usize;
                    let Some(neuf) = self.calcule(&faits, k) else { continue };
                    let neuf = match faits[k] {
                        None => neuf,
                        Some(avant) => {
                            let u = avant.union(neuf);
                            if u == avant {
                                continue;
                            }
                            tours[k] = tours[k].saturating_add(1);
                            if tours[k] > 2 { u.palier(avant) } else { u }
                        }
                    };
                    faits[k] = Some(neuf);
                    change = true;
                }
            }
            if !change {
                return faits;
            }
        }
    }

    fn ordre_des_blocs(&self) -> Vec<usize> {
        let mut vus = vec![false; self.blocks.len()];
        let mut fin = Vec::with_capacity(self.blocks.len());
        if vus.is_empty() {
            return fin;
        }
        let mut pile = vec![(0usize, 0usize)];
        vus[0] = true;
        while let Some(haut) = pile.last_mut() {
            let (b, k) = *haut;
            haut.1 += 1;
            let suite = successors(self.blocks[b].term);
            match suite.iter().nth(k) {
                Some(&s) if !vus[s] => {
                    vus[s] = true;
                    pile.push((s, 0));
                }
                Some(_) => {}
                None => {
                    fin.push(b);
                    pile.pop();
                }
            }
        }
        fin.reverse();
        fin
    }

    /// Une valeur dont le programme ne dit rien. Lue telle quelle (memoire, image,
    /// constante, autre etage ; un masque ou un decalage compris), le niveau 2 la
    /// suppose saine.
    fn inconnu(&self, v: V) -> Fait {
        if crate::emit::zero_sur() > 1 && self.lue(v) {
            let grand = (1u64 << 40) as f32;
            Fait::de(-grand, grand, false)
        } else {
            Fait::TOUT
        }
    }

    fn lue(&self, mut v: V) -> bool {
        for _ in 0..5 {
            v = match self.op_of(v) {
                Some(&Op::Extract(x, _) | &Op::Cast(Cast::Bitcast, x)) => x,
                Some(&Op::Bin(Bin::And | Bin::LShr, x, y)) if self.int_value(y).is_some() => x,
                Some(Op::Call(_, args)) => {
                    // LoadInput, lectures de constantes, d'images et de tampons,
                    // AttributeAtVertex, RawBufferLoad.
                    return matches!(
                        args.first().and_then(|&c| self.int_value(c)),
                        Some(4 | 58..=66 | 68 | 73 | 74 | 137 | 139)
                    );
                }
                _ => return false,
            };
        }
        false
    }

    /// `None` : pas encore calcule. Un entier de 32 bits vaut ici le nombre a
    /// virgule qui a les memes bits.
    fn fait_de(&self, faits: &[Option<Fait>], v: V) -> Option<Fait> {
        match v {
            V::Const(i) => Some(match self.consts[i as usize] {
                (_, Const::Float(bits)) => Fait::constante(f32::from_bits(bits)),
                (t, Const::Int(x)) if self.mot(t) => Fait::constante(f32::from_bits(x as u32)),
                _ => Fait::TOUT,
            }),
            V::Inst(i) => faits[i as usize],
            _ => Some(Fait::TOUT),
        }
    }

    fn mot(&self, t: super::Ty) -> bool {
        matches!(self.types[t.0 as usize], TypeDef::Int(32))
    }

    fn calcule(&self, faits: &[Option<Fait>], k: usize) -> Option<Fait> {
        let inst = &self.insts[k];
        let f = |v: V| self.fait_de(faits, v);
        let virgule = matches!(self.types[inst.ty.0 as usize], TypeDef::Float);
        if !virgule && !self.mot(inst.ty) {
            return Some(Fait::TOUT);
        }
        Some(match &inst.op {
            Op::Phi(entrees) => {
                // Les entrees pas encore calculees (retour de boucle) viendront au tour suivant.
                entrees.iter().filter_map(|&(v, _)| f(v)).reduce(Fait::union)?
            }
            Op::Select(_, a, b) => {
                if let Some(g) = self.garde_de(k as u32) {
                    let (x, y) = (f(g.a)?, f(g.b)?);
                    let p = if g.a == g.b {
                        x.carre()
                    } else {
                        x.fois(y, g.test_a.is_some(), g.test_b.is_some())
                    };
                    return Some(p.union(Fait::constante(0.0)));
                }
                f(*a)?.union(f(*b)?)
            }
            Op::Cast(Cast::Bitcast, x) => {
                let t = self.type_of(*x);
                if self.mot(t) || matches!(self.types[t.0 as usize], TypeDef::Float) {
                    f(*x)?
                } else {
                    Fait::TOUT
                }
            }
            Op::Cast(c @ (Cast::UiToFp | Cast::SiToFp), x) if virgule => {
                let TypeDef::Int(n) = self.types[self.type_of(*x).0 as usize] else {
                    return Some(Fait::TOUT);
                };
                let grand = 2.0f32.powi(n.min(64) as i32);
                if *c == Cast::UiToFp {
                    Fait::de(0.0, grand, false)
                } else {
                    Fait::de(-grand, grand, false)
                }
            }
            Op::Bin(Bin::Add, a, b) if virgule => f(*a)?.plus(f(*b)?),
            Op::Bin(Bin::Sub, a, b) if virgule => f(*a)?.plus(f(*b)?.oppose()),
            Op::Bin(Bin::Mul, a, b) if virgule => {
                if a == b { f(*a)?.carre() } else { f(*a)?.fois(f(*b)?, false, false) }
            }
            Op::Bin(Bin::SDiv, a, b) if virgule => f(*a)?.sur(f(*b)?),
            Op::Call(_, args) => return self.calcule_appel(faits, k, args, virgule),
            Op::Extract(..) => self.inconnu(V::Inst(k as u32)),
            // Un calcul entier relu comme nombre a virgule peut donner n'importe quels bits.
            _ => Fait::TOUT,
        })
    }

    fn calcule_appel(
        &self,
        faits: &[Option<Fait>],
        k: usize,
        args: &[V],
        virgule: bool,
    ) -> Option<Fait> {
        let f = |v: V| self.fait_de(faits, v);
        let code = args.first().and_then(|&c| self.int_value(c)).unwrap_or(-1);
        let args = args.get(1..).unwrap_or(&[]);
        // Meme valeur, prise a la premiere voie active, ou memes bits. (Un voisin,
        // lui, n'a peut-etre pas fait le calcul : on n'en sait rien, ni de la
        // difference entre voisins.)
        if let (118 | 126 | 127, [x, ..]) = (code, args) {
            return f(*x);
        }
        if !virgule {
            return Some(Fait::TOUT);
        }
        let produit = |a: V, b: V| -> Option<Fait> {
            Some(if a == b { f(a)?.carre() } else { f(a)?.fois(f(b)?, false, false) })
        };
        let petit = f32::MIN_POSITIVE;
        Some(match (code, args) {
            (6, [x]) => f(*x)?.valeur_absolue(),
            (7, [x]) => {
                let x = f(*x)?;
                let bas = if x.nan { 0.0 } else { x.bas.clamp(0.0, 1.0) };
                Fait::de(bas, x.haut.clamp(0.0, 1.0), false)
            }
            (12 | 13, [x]) => {
                let x = f(*x)?;
                Fait::de(-1.0, 1.0, x.nan || x.infini()).marge()
            }
            (21, [x]) => {
                let x = f(*x)?;
                Fait::de(x.bas.exp2(), x.haut.exp2(), x.nan).marge()
            }
            (22, [x]) => {
                let x = f(*x)?;
                Fait::de(0.0, 1.0, x.nan || x.infini())
            }
            (23, [x]) => {
                let x = f(*x)?;
                let bas = if x.bas < petit { -INF } else { x.bas.log2() - 1e-5 };
                let haut = x.haut.max(petit).log2() + 1e-5;
                Fait::de(bas, haut, x.nan || x.bas < 0.0).marge()
            }
            (24, [x]) => {
                let x = f(*x)?;
                let r = |v: f32| v.max(0.0).sqrt();
                Fait::de(r(x.bas), r(x.haut), x.nan || x.bas < 0.0).marge()
            }
            (25, [x]) => {
                let x = f(*x)?;
                // (La carte donne l'infini du signe du zero.)
                if x.bas < petit {
                    Fait::de(-INF, INF, x.nan || x.bas < 0.0)
                } else {
                    Fait::de(1.0 / x.haut.sqrt(), 1.0 / x.bas.sqrt(), x.nan).marge()
                }
            }
            (26..=29, [x]) => {
                let x = f(*x)?;
                Fait::de(x.bas.floor(), x.haut.ceil(), x.nan)
            }
            (35, [a, b]) => f(*a)?.max(f(*b)?),
            (36, [a, b]) => f(*a)?.min(f(*b)?),
            (46, [a, b, c]) => produit(*a, *b)?.plus(f(*c)?),
            (54..=56, x) if x.len() == 2 * (code as usize - 52) => {
                let (a, b) = x.split_at(x.len() / 2);
                let mut s: Option<Fait> = None;
                for (&p, &q) in a.iter().zip(b) {
                    let t = produit(p, q)?;
                    s = Some(s.map_or(t, |s| s.plus(t)));
                }
                s?
            }
            // Le plus petit ou le plus grand du groupe.
            (119, [x, op, ..]) if matches!(self.int_value(*op), Some(2 | 3)) => f(*x)?,
            // Un nombre de 16 bits lu en memoire.
            (131, [x]) => self.inconnu(*x),
            _ => self.inconnu(V::Inst(k as u32)),
        })
    }
}

#[cfg(test)]
mod zero_sur_tests;
