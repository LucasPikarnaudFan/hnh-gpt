//! HNH, 29 déc. 2026 : le tampon de sommets du jeu et celui de ses petits blocs, lus comme ses programmes les lisent. Des
//! octets et des nombres seulement : rien ici ne touche à la mémoire du jeu ni à la carte.
//!
//! LU dans `ped_standard_head_cs:CS_BlendshapeTranslationsHSSGraphOutputExtract`, `ped_skinning_cs:CS_PedStandardSkinning_0`,
//! `bvh_skinning:CSUnpackVB` et `MS_VS_PedTransformPreSkinD`, qui disent tous la même chose : un tampon de sommets commence
//! par 24 mots, un par flux de valeurs ([`POSITIONS`], [`NORMALES`]...) ; puis, à +0x60, la boîte où sont rangées les
//! positions de 8 octets : le coin bas et l'axe court, à +0x70 les pas et l'échelle des UV. La peau, les formes de visage,
//! le dessin et les rayons prennent cette boîte là, et nulle part ailleurs.

/// Ce que tient l'en-tête, en octets.
pub(crate) const ENTETE: usize = 0x80;
const COIN: usize = 0x60;
const PAS: usize = 0x70;
/// Le plus grand nombre des deux axes de 24 bits, et de celui de 16.
pub(crate) const CRANS: [u32; 3] = [0x00ff_ffff, 0x00ff_ffff, 0xffff];
/// Les flux qu'on nomme, par leur mot de l'en-tête. LU dans 131 programmes de dessin des personnages : 99 lisent au troisième
/// la normale et la tangente (un mot de 32 bits), 116 au quatrième les premiers UV, 72 au treizième une couleur.
pub(crate) const POSITIONS: usize = 0;
pub(crate) const NORMALES: usize = 2;
pub(crate) const UV: usize = 3;
pub(crate) const COULEURS: usize = 12;
/// Au-delà, en mètres, ce ne sont pas des sommets.
const LOIN: f32 = 100_000.0;

/// Où sont rangées les valeurs d'une sorte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flux {
    pub(crate) format: u32,
    pub(crate) pas: u32,
    pub(crate) place: u32,
}

impl Flux {
    fn de(mot: u32) -> Self {
        Self { format: mot & 15, pas: mot >> 3 & 60, place: mot >> 7 & 0x01ff_fffc }
    }
}

/// Comment une position est écrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    /// 8 octets : 24, 24 et 16 bits, dans la boîte de l'en-tête.
    Boite,
    /// 12 octets : trois nombres à virgule, en mètres.
    Reels,
}

impl Format {
    /// Comme `releve.txt` et `tete.txt` l'écrivent.
    pub(crate) fn mot(self) -> &'static str {
        match self {
            Self::Boite => "x24y24z16",
            Self::Reels => "f32x3",
        }
    }
}

/// La boîte des positions de 8 octets : le coin et le pas de ses axes, dans l'ordre où ils sont rangés (les deux de 24 bits,
/// puis celui de 16), et celui de x, y ou z qui n'a que 16 bits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Boite {
    pub(crate) coin: [f32; 3],
    pub(crate) pas: [f32; 3],
    pub(crate) court: u32,
}

impl Boite {
    /// Où va chaque nombre rangé : 0 pour x, 1 pour y, 2 pour z.
    pub(crate) fn axes(&self) -> [usize; 3] {
        match self.court {
            0 => [2, 1, 0],
            1 => [2, 0, 1],
            _ => [0, 1, 2],
        }
    }

    pub(crate) fn lire(&self, mots: [u32; 2]) -> [f32; 3] {
        let crans = [mots[0] >> 8, mots[0] & 0xff | (mots[1] & 0xffff) << 8, mots[1] >> 16];
        let mut p = [0.0; 3];
        for (k, axe) in self.axes().into_iter().enumerate() {
            p[axe] = self.pas[k].mul_add(crans[k] as f32, self.coin[k]);
        }
        p
    }

    /// `p` rangé au plus près, ou rien s'il sort de la boîte.
    pub(crate) fn ecrire(&self, p: [f32; 3]) -> Option<[u32; 2]> {
        let mut crans = [0u32; 3];
        for (k, axe) in self.axes().into_iter().enumerate() {
            let c = ((f64::from(p[axe]) - f64::from(self.coin[k])) / f64::from(self.pas[k])).round();
            if !(0.0..=f64::from(CRANS[k])).contains(&c) {
                return None;
            }
            crans[k] = c as u32;
        }
        Some([crans[0] << 8 | crans[1] & 0xff, crans[1] >> 8 | crans[2] << 16])
    }

    /// Ses deux coins, en x, y, z.
    pub(crate) fn coins(&self) -> [[f32; 3]; 2] {
        let mut coins = [[0.0; 3]; 2];
        for (k, axe) in self.axes().into_iter().enumerate() {
            coins[0][axe] = self.coin[k];
            coins[1][axe] = self.pas[k].mul_add(CRANS[k] as f32, self.coin[k]);
        }
        coins
    }

    /// La boîte qui tient juste ces deux coins, avec une marge pour qu'aucun arrondi ne les mette dehors.
    pub(crate) fn autour([bas, haut]: [[f32; 3]; 2], court: u32) -> Self {
        let mut b = Self { court, ..Self::default() };
        for (k, axe) in b.axes().into_iter().enumerate() {
            let marge = (haut[axe] - bas[axe]) * 1e-4 + 1e-5;
            b.coin[k] = bas[axe] - marge;
            b.pas[k] = (haut[axe] + marge - b.coin[k]) / CRANS[k] as f32;
        }
        b
    }

    /// L'écrit dans l'en-tête du tampon `b`, où l'axe court et l'échelle des UV restent.
    pub(crate) fn poser(&self, b: &mut [u8]) {
        for k in 0..3 {
            for (at, x) in [(COIN + 4 * k, self.coin[k]), (PAS + 4 * k, self.pas[k])] {
                b[at..at + 4].copy_from_slice(&x.to_le_bytes());
            }
        }
    }
}

/// L'en-tête d'un tampon de sommets, vérifié : ses positions tiennent dans le tampon.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entete {
    pub(crate) flux: [Flux; 24],
    pub(crate) format: Format,
    /// Celle de l'en-tête ; ne veut rien dire pour [`Format::Reels`].
    pub(crate) boite: Boite,
}

pub(crate) fn mot(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn reels(b: &[u8], at: usize) -> Option<[f32; 3]> {
    Some([f32::from_bits(mot(b, at)?), f32::from_bits(mot(b, at + 4)?), f32::from_bits(mot(b, at + 8)?)])
}

impl Entete {
    /// Lit le début `b` d'un tampon de `taille` octets, ou dit pourquoi ce n'en est pas un.
    pub(crate) fn lire(b: &[u8], taille: usize) -> Result<Self, &'static str> {
        if b.len() < ENTETE || taille < ENTETE {
            return Err("trop court pour un tampon de sommets");
        }
        let flux = std::array::from_fn(|i| Flux::de(mot(b, 4 * i).unwrap_or(0)));
        let Flux { pas, place, .. } = flux[POSITIONS];
        let format = match pas {
            8 => Format::Boite,
            12 => Format::Reels,
            _ => return Err("ses positions n'ont ni 8 ni 12 octets"),
        };
        if (place as usize) < ENTETE || place as usize + pas as usize > taille {
            return Err("ses positions sont hors du tampon");
        }
        let (Some(coin), Some(court), Some(pas)) = (reels(b, COIN), mot(b, COIN + 12), reels(b, PAS)) else {
            return Err("trop court pour un tampon de sommets");
        };
        let boite = Boite { coin, pas, court };
        if format == Format::Boite {
            let sain = |x: f32| x.is_finite() && x.abs() <= LOIN;
            if court > 2 || !coin.iter().all(|&c| sain(c)) || !pas.iter().zip(CRANS).all(|(&p, n)| p > 0.0 && sain(p * n as f32)) {
                return Err("sa boîte n'en est pas une");
            }
        }
        Ok(Self { flux, format, boite })
    }

    /// Combien de sommets tiennent entre les positions et ce qui les suit.
    pub(crate) fn tient(&self, taille: usize) -> usize {
        let Flux { pas, place, .. } = self.flux[POSITIONS];
        let apres = self.flux.iter().filter(|f| f.pas != 0 && f.place > place).map(|f| f.place as usize).min();
        apres.unwrap_or(taille).min(taille).saturating_sub(place as usize) / pas as usize
    }

    /// La position du sommet `i`, en mètres dans l'espace du modèle au repos.
    pub(crate) fn position(&self, b: &[u8], i: usize) -> Option<[f32; 3]> {
        let Flux { pas, place, .. } = self.flux[POSITIONS];
        let at = (pas as usize).checked_mul(i)?.checked_add(place as usize)?;
        match self.format {
            Format::Boite => Some(self.boite.lire([mot(b, at)?, mot(b, at + 4)?])),
            Format::Reels => reels(b, at),
        }
    }

    /// Les bornes vraies des `nombre` premiers sommets.
    pub(crate) fn bornes(&self, b: &[u8], nombre: usize) -> Option<[[f32; 3]; 2]> {
        let mut bornes = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for i in 0..nombre {
            for (k, x) in self.position(b, i)?.into_iter().enumerate() {
                bornes[0][k] = bornes[0][k].min(x);
                bornes[1][k] = bornes[1][k].max(x);
            }
        }
        (nombre > 0 && bornes.iter().flatten().all(|x| x.is_finite())).then_some(bornes)
    }
}

/// Un tampon de petits blocs, vérifié en entier : chaque table tient dedans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Blocs {
    pub(crate) blocs: usize,
    pub(crate) triangles: usize,
    /// Le plus grand numéro de sommet, plus un.
    pub(crate) sommets: usize,
    /// Ce qu'il occupe.
    pub(crate) octets: usize,
}

impl Blocs {
    pub(crate) fn lire(b: &[u8]) -> Result<Self, &'static str> {
        const COURT: &str = "ses tables sortent du tampon";
        let (nb, np) = (mot(b, 0).ok_or(COURT)? as usize & 0x1ffff, mot(b, 4).ok_or(COURT)? as usize);
        let faces = 12 + 16 * nb;
        let noms = np.checked_mul(4).and_then(|n| n.checked_add(faces)).filter(|&n| nb != 0 && n <= b.len()).ok_or(COURT)?;
        let mut tout = Self { blocs: nb, triangles: 0, sommets: 0, octets: noms };
        for bloc in 0..nb {
            let (w0, w1) = (mot(b, 12 + 16 * bloc).ok_or(COURT)? as usize, mot(b, 16 + 16 * bloc).ok_or(COURT)? as usize);
            let (nv, nt) = ((w0 & 127) + 1, (w0 >> 7 & 127) + 1);
            let (dv, dt) = (w0 << 2 & 0x10000 | w1 & 0xffff, w0 << 1 & 0x10000 | w1 >> 16);
            let fin = noms + 2 * (dv + nv);
            if dt + nt > np {
                return Err("un bloc prend des triangles hors de la table");
            }
            let liste = b.get(noms + 2 * dv..fin).ok_or(COURT)?;
            let plus = liste.chunks_exact(2).map(|v| usize::from(u16::from_le_bytes([v[0], v[1]]))).max().unwrap_or(0);
            for k in 0..nt {
                let t = mot(b, faces + 4 * (dt + k)).ok_or(COURT)? as usize;
                if [t & 127, t >> 7 & 127, t >> 14 & 127].iter().any(|&v| v >= nv) {
                    return Err("un triangle nomme un sommet hors de son bloc");
                }
            }
            tout.triangles += nt;
            tout.sommets = tout.sommets.max(plus + 1);
            tout.octets = tout.octets.max(fin);
        }
        Ok(tout)
    }
}

/// Des tampons inventés, pour les essais d'ici et d'ailleurs.
#[cfg(test)]
pub(crate) mod faux {
    use super::*;

    pub(crate) fn flux(format: u32, pas: u32, place: usize) -> u32 {
        assert!(pas.is_multiple_of(4) && place.is_multiple_of(4));
        format | (pas / 4) << 5 | (place as u32 / 4) << 9
    }

    /// Un tampon de sommets : l'en-tête, les positions, puis 4 octets de normale et 4 d'UV par sommet.
    pub(crate) fn sommets(format: Format, boite: Boite, points: &[[f32; 3]]) -> Vec<u8> {
        let (n, pas) = (points.len(), if format == Format::Boite { 8 } else { 12 });
        let (normales, uv) = (ENTETE + pas * n, ENTETE + (pas + 4) * n);
        let mut b = vec![0u8; uv + 4 * n];
        let mut poser = |at: usize, mot: u32| b[at..at + 4].copy_from_slice(&mot.to_le_bytes());
        poser(4 * POSITIONS, flux(1, pas as u32, ENTETE));
        poser(4 * NORMALES, flux(5, 4, normales));
        poser(4 * UV, flux(9, 4, uv));
        for k in 0..3 {
            poser(COIN + 4 * k, boite.coin[k].to_bits());
            poser(PAS + 4 * k, boite.pas[k].to_bits());
        }
        poser(COIN + 12, boite.court);
        poser(PAS + 12, 2.0f32.to_bits());
        for (i, &p) in points.iter().enumerate() {
            match format {
                Format::Boite => {
                    let mots = boite.ecrire(p).expect("un point dans la boîte");
                    poser(ENTETE + 8 * i, mots[0]);
                    poser(ENTETE + 8 * i + 4, mots[1]);
                }
                Format::Reels => (0..3).for_each(|k| poser(ENTETE + 12 * i + 4 * k, p[k].to_bits())),
            }
            poser(normales + 4 * i, 0x8000_0000 | i as u32);
            poser(uv + 4 * i, 0x0101_0000 | i as u32);
        }
        b
    }

    /// Des petits blocs pour `sommets` sommets : un bloc par trois sommets, un triangle chacun.
    pub(crate) fn blocs(sommets: usize) -> Vec<u8> {
        let nb = sommets.div_ceil(3);
        let mut mots: Vec<u32> = vec![nb as u32, nb as u32, 7];
        mots.extend((0..nb as u32).flat_map(|i| [2, 3 * i | i << 16, 0xaaaa_aaaa, 0xbbbb_bbbb]));
        mots.extend(std::iter::repeat_n(1 << 7 | 2 << 14, nb));
        let mut b: Vec<u8> = mots.iter().flat_map(|m| m.to_le_bytes()).collect();
        b.extend((0..3 * nb).flat_map(|i| (i.min(sommets - 1) as u16).to_le_bytes()));
        b
    }

    /// Une suite de nombres toujours la même, entre 0 et 1.
    pub(crate) struct Hasard(pub(crate) u64);

    impl Hasard {
        pub(crate) fn un(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        pub(crate) fn dans(&mut self, [a, b]: [[f32; 3]; 2]) -> [f32; 3] {
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * self.un())
        }
    }

    /// Une boîte de la taille d'une tête, dont l'axe `court` a 16 bits.
    pub(crate) fn boite(court: u32) -> Boite {
        Boite { coin: [0.55, -0.12, -0.1], pas: [0.3 / CRANS[0] as f32, 0.25 / CRANS[1] as f32, 0.2 / CRANS[2] as f32], court }
    }
}

#[cfg(test)]
mod tests {
    use super::faux::{Hasard, blocs, boite, flux, sommets};
    use super::*;

    /// Les mêmes nombres que le programme du jeu, écrits à la main d'après son code.
    #[test]
    fn a_position_reads_as_the_titles_programs_read_it() {
        let b = Boite { coin: [10.0, 20.0, 30.0], pas: [1.0, 2.0, 4.0], court: 0 };
        // A = 0x000102, B = 0x030405, C = 0x0607.
        let mots = [0x0001_0205, 0x0607_0304];
        let [p, q, r] = [10.0 + 258.0, 20.0 + 2.0 * 197_637.0, 30.0 + 4.0 * 1543.0];
        assert_eq!(b.lire(mots), [r, q, p]);
        assert_eq!(Boite { court: 1, ..b }.lire(mots), [q, r, p]);
        assert_eq!(Boite { court: 2, ..b }.lire(mots), [p, q, r]);
        for court in 0..3 {
            let b = Boite { court, ..b };
            assert_eq!(b.ecrire(b.lire(mots)), Some(mots), "axe {court}");
        }
    }

    #[test]
    fn positions_come_back_within_half_a_step_and_never_out_of_the_box() {
        let mut h = Hasard(1);
        for court in 0..3 {
            let b = boite(court);
            let coins = b.coins();
            for _ in 0..2000 {
                let p = h.dans(coins);
                let Some(mots) = b.ecrire(p) else { continue };
                let q = b.lire(mots);
                for (k, axe) in b.axes().into_iter().enumerate() {
                    assert!((p[axe] - q[axe]).abs() <= b.pas[k] * 0.51 + 1e-7, "axe {court} : {p:?} {q:?}");
                }
                assert_eq!(b.ecrire(q), Some(mots), "relu puis rangé : les mêmes octets");
            }
            // Les deux coins, et ce qui sort de la boîte ou n'est pas un nombre.
            assert_eq!(b.ecrire(coins[0]), Some([0, 0]));
            for k in 0..3 {
                for loin in [-0.01, 0.5, f32::NAN, f32::INFINITY] {
                    let mut p = coins[0];
                    p[k] += loin;
                    assert_eq!(b.ecrire(p), None, "axe {court}, {k}, {loin}");
                }
            }
        }
    }

    #[test]
    fn a_box_made_around_two_corners_holds_them_and_is_read_back_from_a_header() {
        let mut h = Hasard(7);
        for court in 0..3 {
            for _ in 0..500 {
                // Des boîtes de quelques microns à deux mètres, plates aussi.
                let bas = h.dans([[-2.0; 3], [2.0; 3]]);
                let taille = [1e-6, 1e-3, 0.0, 0.3, 2.0][(h.un() * 5.0) as usize];
                let haut: [f32; 3] = std::array::from_fn(|k| bas[k] + taille * h.un());
                let b = Boite::autour([bas, haut], court);
                assert!(b.ecrire(bas).is_some() && b.ecrire(haut).is_some(), "{bas:?} {haut:?} {b:?}");
                let [a, c] = b.coins();
                let juste = |k: usize| a[k] < bas[k] && haut[k] < c[k] && c[k] - a[k] < taille * 1.001 + 1e-4;
                assert!((0..3).all(juste), "{bas:?} {haut:?} {b:?}");
                let mut tampon = sommets(Format::Boite, boite(court), &[boite(court).coins()[0]]);
                let avant = tampon.clone();
                b.poser(&mut tampon);
                assert_eq!(Entete::lire(&tampon, tampon.len()).unwrap().boite, b);
                // Rien d'autre n'a changé : ni l'axe court, ni l'échelle des UV, ni les flux.
                let ailleurs = |at: &usize| !(COIN..COIN + 12).contains(at) && !(PAS..PAS + 12).contains(at);
                assert!((0..tampon.len()).filter(ailleurs).all(|at| tampon[at] == avant[at]));
            }
        }
    }

    #[test]
    fn a_vertex_buffer_is_known_by_its_header_and_refused_otherwise() {
        let mut h = Hasard(2);
        for (format, pas) in [(Format::Boite, 8), (Format::Reels, 12)] {
            let points: Vec<_> = (0..50).map(|_| h.dans(boite(0).coins())).collect();
            let b = sommets(format, boite(0), &points);
            let e = Entete::lire(&b, b.len()).unwrap();
            assert_eq!((e.format, e.flux[0].pas, e.flux[0].place, e.tient(b.len())), (format, pas, 128, 50));
            assert_eq!((e.flux[NORMALES].format, e.flux[UV].format, e.flux[1]), (5, 9, Flux::default()));
            let bornes = e.bornes(&b, 50).unwrap();
            for (i, p) in points.iter().enumerate() {
                let q = e.position(&b, i).unwrap();
                assert!((0..3).all(|k| (p[k] - q[k]).abs() < 4e-6 && bornes[0][k] <= q[k] && q[k] <= bornes[1][k]), "{i}");
            }
            // Le dernier sommet du tampon se lit, pas celui d'après la fin.
            assert_eq!(e.position(&b, b.len()), None);
            assert_eq!(e.bornes(&b, 0), None);
        }
        let bon = sommets(Format::Boite, boite(1), &[boite(1).coins()[0]]);
        assert!(Entete::lire(&bon, bon.len()).is_ok());
        let abime = |at: usize, mot: u32| {
            let mut b = bon.clone();
            b[at..at + 4].copy_from_slice(&mot.to_le_bytes());
            Entete::lire(&b, b.len())
        };
        assert!(Entete::lire(&bon[..127], bon.len()).is_err());
        assert!(abime(0, 0).is_err() && abime(0, flux(1, 16, 128)).is_err(), "le pas des positions");
        assert!(abime(0, flux(1, 8, 124)).is_err() && abime(0, flux(1, 8, bon.len() - 4)).is_err(), "hors du tampon");
        assert!(abime(COIN + 12, 3).is_err(), "l'axe court");
        for mauvais in [f32::NAN, f32::INFINITY, 1e9] {
            assert!(abime(COIN, mauvais.to_bits()).is_err() && abime(PAS + 8, mauvais.to_bits()).is_err(), "{mauvais}");
        }
        assert!(abime(PAS, 0).is_err() && abime(PAS, (-1.0f32).to_bits()).is_err());
        // Des octets au hasard ne passent pas pour des sommets et ne font rien tomber.
        for _ in 0..500 {
            let b: Vec<u8> = (0..256).map(|_| (h.un() * 256.0) as u8).collect();
            if let Ok(e) = Entete::lire(&b, b.len()) {
                assert!(e.position(&b, 0).is_some());
            }
        }
    }

    #[test]
    fn meshlets_are_counted_and_nothing_is_read_past_their_tables() {
        for n in [3, 4, 50, 400] {
            let b = blocs(n);
            let lu = Blocs::lire(&b).unwrap();
            assert_eq!((lu.blocs, lu.triangles, lu.sommets, lu.octets), (n.div_ceil(3), n.div_ceil(3), n, b.len()));
            // Un octet de moins : la dernière table ne tient plus.
            assert!(Blocs::lire(&b[..b.len() - 1]).is_err());
        }
        let bon = blocs(6);
        let abime = |at: usize, mot: u32| {
            let mut b = bon.clone();
            b[at..at + 4].copy_from_slice(&mot.to_le_bytes());
            Blocs::lire(&b)
        };
        assert!(abime(0, 0).is_err() && abime(0, 0x1ffff).is_err() && abime(4, u32::MAX).is_err());
        assert!(abime(12, 2 | 127 << 7).is_err(), "des triangles hors de la table");
        assert!(abime(12 + 32, 3).is_err(), "un sommet hors du bloc");
        assert!(abime(16, 0xffff).is_err(), "des sommets hors de la table");
        assert!(Blocs::lire(&[]).is_err() && Blocs::lire(&[1; 11]).is_err());
        let mut h = Hasard(3);
        for _ in 0..500 {
            let b: Vec<u8> = (0..300).map(|_| (h.un() * 256.0) as u8).collect();
            let _ = Blocs::lire(&b);
        }
    }
}
