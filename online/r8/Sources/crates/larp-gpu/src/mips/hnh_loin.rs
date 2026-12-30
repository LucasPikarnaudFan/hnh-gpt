//! Textures fines plus loin (HNH), `LARP_HNH_TEXTURES_LOIN=1.25` ; coupe par
//! defaut.
//!
//! Le jeu choisit la finesse de chaque texture du decor par sa distance : une
//! regle faite pour une console, la meme quand sa reserve est a moitie vide. Il
//! a son propre regulateur (`apps/larp` `mips/hnh_loin.rs`) : une echelle sur
//! toutes ces distances, qu'il baisse quand la reserve deborde et qu'il
//! remonte quand elle a de la place, jamais au-dela de 1. Ce programme le
//! laisse eteint. La couche peut l'allumer avec un plafond au-dessus de 1.
//!
//! Ici : le plafond, demi-seconde par demi-seconde, d'apres ce que la carte ET
//! la reserve du jeu ont de libre ; la plus serree des deux decide. Il monte par
//! vingtiemes, lentement, et seulement quand les deux sont au large ; il
//! redescend quatre fois plus vite ; il revient a 1 (le jeu d'origine) d'un coup
//! quand l'une est serree, quand la couche allege deja des textures, quand la
//! reserve a refuse une texture, ou quand un chiffre manque.
//!
//! Sans va-et-vient : apres une baisse il attend deux fois plus longtemps avant
//! de remonter, jusqu'a deux minutes ; deux minutes sans baisse lui rendent
//! la moitie de cette attente.
//!
//! MESURE sur la partie du 30 dec. (130 minutes) : 2 311 Mio libres sur la carte
//! en mediane, 1 800 et plus 92 % du temps ; la reserve pleine a 57 % en
//! mediane, 77 au plus ; hors chargement la marge a perdu 1 011 Mio en 5
//! secondes au pire, 1 405 en deux minutes. D'ou les seuils : a la marge la plus
//! basse ou l'echelle peut rester haute (1 600), la pire chute ne deborde pas.

/// Libre sur la carte, au-dessus : le plafond peut monter.
const LARGE: u64 = 1800 << 20;
/// Au-dessous : il redescend. Entre les deux il ne bouge pas.
const JUSTE: u64 = 1600 << 20;
/// Au-dessous : le jeu d'origine tout de suite.
const SERRE: u64 = 1400 << 20;
/// La reserve du jeu, en centiemes de son budget : les memes trois seuils. Le
/// jeu allege lui-meme en approchant de 100.
const RESERVE_LARGE: u64 = 80;
const RESERVE_JUSTE: u64 = 88;
const RESERVE_SERREE: u64 = 95;
/// Les marches de l'echelle : le jeu arrondit la sienne au vingtieme du
/// dessous.
const MARCHES: u32 = 20;
/// Le plafond le plus haut : deux fois la distance, quatre fois la surface.
const PLUS_HAUT: u32 = 2 * MARCHES;
/// Tours (une demi-seconde) entre deux marches vers le haut.
const PATIENCE: u32 = 4;
/// Le plus longtemps qu'une baisse fait attendre, et ce qu'il faut de calme pour
/// en rendre la moitie : deux minutes.
const LONGTEMPS: u32 = 240;

/// Ce que l'interrupteur demande, en vingtiemes ; `None` : rien, le jeu
/// d'origine. Un nombre de 1 a 2 (« 1.3 », « 1,3 ») ou un pourcentage
/// (« 130 % »).
pub fn voulue(texte: Option<&str>) -> Option<u32> {
    let t = texte?.trim().trim_end_matches('%').trim_end().replace(',', ".");
    let x: f32 = t.parse().ok()?;
    let x = if x >= 10.0 { x / 100.0 } else { x };
    if !x.is_finite() || x <= 1.0 {
        return None;
    }
    let n = (x * MARCHES as f32).round() as u32;
    (n > MARCHES).then(|| n.min(PLUS_HAUT))
}

/// Le plafond a donner au regulateur du jeu pour `n` vingtiemes : un cheveu au
/// dessus, pour que son arrondi vers le bas rende bien `n`.
pub fn plafond(n: u32) -> f32 {
    if n <= MARCHES { 1.0 } else { n as f32 / MARCHES as f32 + 0.004 }
}

/// Ce qu'un tour regarde.
#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    /// Octets libres sur la carte pour ce processus ; `None` : elle ne dit rien.
    pub carte: Option<u64>,
    /// La pression de la couche ([`crate::cardmem::pressure_level`]).
    pub pression: u32,
    /// La reserve du jeu : octets pris, octets en tout ; `None` : elle n'est pas
    /// a la couche.
    pub reserve: Option<(u64, u64)>,
    /// Textures que la reserve a refusees depuis le debut.
    pub refus: u64,
}

impl Place {
    /// La reserve, en centiemes de son budget.
    pub fn centiemes(&self) -> Option<u64> {
        self.reserve.filter(|r| r.1 != 0).map(|(pris, budget)| pris.saturating_mul(100) / budget)
    }
}

/// Ce que la carte et la reserve ont de libre maintenant.
pub fn place() -> Place {
    let r = crate::pager::pressure_sample();
    Place {
        carte: crate::cardmem::figures().filter(|f| f.budget != 0).map(|f| f.budget.saturating_sub(f.used)),
        pression: crate::cardmem::pressure_level(),
        reserve: r.map(|(_, _, pris, budget)| (pris, budget)),
        refus: r.map_or(0, |(budget, place, ..)| budget + place),
    }
}

/// Du plus libre au plus serre : entre deux avis, le plus grand decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Avis {
    Monter,
    Rester,
    Descendre,
    Revenir,
}

fn avis(p: &Place) -> Avis {
    let carte = match p.carte {
        None => Avis::Revenir,
        Some(_) if p.pression != 0 => Avis::Revenir,
        Some(l) if l < SERRE => Avis::Revenir,
        Some(l) if l < JUSTE => Avis::Descendre,
        Some(l) if l < LARGE => Avis::Rester,
        Some(_) => Avis::Monter,
    };
    let reserve = match p.centiemes() {
        None => Avis::Revenir,
        Some(c) if c >= RESERVE_SERREE => Avis::Revenir,
        Some(c) if c >= RESERVE_JUSTE => Avis::Descendre,
        Some(c) if c >= RESERVE_LARGE => Avis::Rester,
        Some(_) => Avis::Monter,
    };
    carte.max(reserve)
}

/// Le plafond du moment.
#[derive(Debug)]
pub struct Bride {
    voulue: u32,
    maintenant: u32,
    /// Tours au large depuis la derniere marche, et ce qu'il en faut.
    calme: u32,
    patience: u32,
    /// Tours sans baisse, et si le dernier en etait une.
    tranquille: u32,
    baissait: bool,
    /// Les refus de la reserve vus au dernier tour ; `None` avant le premier.
    refus: Option<u64>,
    /// Fois ou il est redescendu, faute de place.
    pub baisses: u64,
}

impl Bride {
    pub fn new(voulue: u32) -> Self {
        Self {
            voulue: voulue.clamp(MARCHES, PLUS_HAUT),
            maintenant: MARCHES,
            calme: 0,
            patience: PATIENCE,
            tranquille: 0,
            baissait: false,
            refus: None,
            baisses: 0,
        }
    }

    /// Un tour. Rend le plafond, en vingtiemes, de 20 (le jeu d'origine) au
    /// voulu.
    pub fn tour(&mut self, p: &Place) -> u32 {
        let avant = self.maintenant;
        let refus = self.refus.replace(p.refus).is_some_and(|r| p.refus != r);
        let avis = if refus { Avis::Revenir } else { avis(p) };
        match avis {
            Avis::Monter => {
                self.calme += 1;
                if self.calme >= self.patience {
                    self.calme = 0;
                    self.maintenant = (avant + 1).min(self.voulue);
                }
            }
            Avis::Rester => self.calme = 0,
            Avis::Descendre => (self.calme, self.maintenant) = (0, (avant - 1).max(MARCHES)),
            Avis::Revenir => (self.calme, self.maintenant) = (0, MARCHES),
        }
        let baisse = self.maintenant < avant;
        if baisse {
            self.baisses += 1;
            // Des marches d'affilee sont une seule baisse.
            if !self.baissait {
                self.patience = (self.patience * 2).min(LONGTEMPS);
            }
            self.tranquille = 0;
        } else {
            self.tranquille += 1;
            if self.tranquille >= LONGTEMPS {
                self.tranquille = 0;
                self.patience = (self.patience / 2).max(PATIENCE);
            }
        }
        self.baissait = baisse;
        self.maintenant
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GO: u64 = 1 << 30;

    /// Une carte a `mio` libres, la reserve a moitie.
    fn carte(mio: u64) -> Place {
        Place { carte: Some(mio << 20), pression: 0, reserve: Some((3 * GO, 6 * GO)), refus: 0 }
    }

    /// Au large partout sauf la reserve, a `c` centiemes.
    fn reserve(c: u64) -> Place {
        Place { reserve: Some((c * GO / 10, 10 * GO)), ..carte(4000) }
    }

    fn montee(voulue: u32) -> Bride {
        let mut b = Bride::new(voulue);
        for _ in 0..PATIENCE * (voulue - MARCHES) {
            b.tour(&carte(2500));
        }
        assert_eq!((b.maintenant, b.baisses), (voulue, 0));
        b
    }

    #[test]
    fn eteint_sans_demande() {
        for t in [None, Some(""), Some("0"), Some("1"), Some("1.0"), Some("100 %"), Some("non"), Some("NaN"), Some("-3"), Some("1.01")] {
            assert_eq!(voulue(t), None, "{t:?}");
        }
        assert_eq!(voulue(Some("1.3")), Some(26));
        assert_eq!(voulue(Some(" 1,3 ")), Some(26));
        assert_eq!(voulue(Some("130 %")), Some(26));
        assert_eq!(voulue(Some("1.25")), Some(25));
        assert_eq!(voulue(Some("1.5")), Some(30));
        assert_eq!(voulue(Some("7")), Some(40));
        assert_eq!(voulue(Some("inf")), None);
    }

    #[test]
    fn monte_par_marches_puis_s_arrete_au_voulu() {
        let mut b = Bride::new(23);
        let vus: Vec<u32> = (0..20).map(|_| b.tour(&carte(2048))).collect();
        assert_eq!(vus[..4], [20, 20, 20, 21]);
        assert_eq!(vus[7], 22);
        assert_eq!(vus[11..], [23; 9]);
        assert_eq!(b.baisses, 0);
    }

    #[test]
    fn ne_bouge_pas_entre_les_deux_seuils() {
        let mut b = montee(24);
        b.voulue = 30;
        // La patience repart de zero : trois tours au large ne suffisent pas.
        for entre in [carte(1700), reserve(84)] {
            for _ in 0..3 {
                assert_eq!(b.tour(&carte(2500)), 24);
                assert_eq!(b.tour(&entre), 24);
            }
        }
        assert_eq!(b.baisses, 0);
    }

    #[test]
    fn redescend_vite_et_revient_au_jeu_d_origine() {
        for juste in [carte(1500), reserve(90)] {
            let mut b = montee(30);
            assert_eq!(b.tour(&juste), 29);
            assert_eq!(b.tour(&juste), 28);
            assert_eq!(b.baisses, 2);
        }
        let mut sans = carte(9000);
        sans.carte = None;
        let mut allege = carte(9000);
        allege.pression = 1;
        let mut refus = carte(9000);
        refus.refus = 1;
        let mut fermee = carte(9000);
        fermee.reserve = None;
        for serre in [carte(1399), carte(0), reserve(95), reserve(101), sans, allege, refus, fermee] {
            let mut b = montee(30);
            assert_eq!(b.tour(&serre), 20, "{serre:?}");
            assert_eq!(b.baisses, 1);
            for _ in 0..50 {
                assert_eq!(b.tour(&carte(0)), 20);
            }
            assert_eq!(b.baisses, 1);
        }
    }

    /// Un vieux refus ne compte pas, un nouveau oui, une seule fois.
    #[test]
    fn un_refus_ne_compte_qu_une_fois() {
        let vieux = Place { refus: 7, ..carte(2500) };
        let mut b = Bride::new(22);
        for _ in 0..8 {
            b.tour(&vieux);
        }
        assert_eq!(b.maintenant, 22);
        let neuf = Place { refus: 8, ..carte(2500) };
        assert_eq!(b.tour(&neuf), 20);
        for _ in 0..PATIENCE * 2 {
            b.tour(&neuf);
        }
        assert_eq!(b.maintenant, 21);
    }

    /// Une place qui manque des que l'echelle est haute : les allers-retours
    /// s'espacent au lieu de battre.
    #[test]
    fn pas_de_va_et_vient() {
        let mut b = Bride::new(30);
        let (mut avant, mut baisses) = (20, Vec::new());
        // Une heure ; chaque marche au-dessus de 24 passe sous le seuil.
        for t in 0..7200u32 {
            let place = if b.maintenant > 24 { carte(1599) } else { carte(1801) };
            let v = b.tour(&place);
            if v < avant {
                baisses.push(t);
            }
            avant = v;
        }
        // Sans la patience neuve : une baisse toutes les cinq demi-secondes, 1 440.
        assert!(baisses.len() <= 60, "{}", baisses.len());
        let ecarts: Vec<u32> = baisses.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(ecarts[..5].is_sorted(), "{ecarts:?}");
        assert!(ecarts.iter().skip(6).all(|&e| e >= 120), "{ecarts:?}");
        // Le calme revenu, la patience aussi.
        for _ in 0..LONGTEMPS * 8 {
            b.tour(&carte(2500));
        }
        assert_eq!((b.patience, b.maintenant), (PATIENCE, 30));
    }

    /// Sa partie, au pire : la marge tombe de la plus vive des chutes mesurees
    /// depuis la plus basse ou l'echelle reste haute, sans deborder.
    #[test]
    fn la_pire_chute_mesuree_ne_deborde_pas() {
        const { assert!(JUSTE > 1405 << 20) };
        const { assert!(LARGE > JUSTE && JUSTE > SERRE) };
        const { assert!(RESERVE_LARGE < RESERVE_JUSTE && RESERVE_JUSTE < RESERVE_SERREE && RESERVE_SERREE < 100) };
    }

    /// Le calcul du jeu (0x5497323 a 0x5497365) sur dix releves au plafond :
    /// l'echelle rendue est la marche demandee, et 1 rend exactement 1.
    #[test]
    fn le_jeu_rend_la_marche_demandee() {
        for n in 20..=40u32 {
            let p = plafond(n);
            let (mut somme, mut poids, mut w) = (0.0f32, 0.0f32, 1.0f32);
            for _ in 0..10 {
                poids += w;
                somme += w * p;
                w *= 0.5;
            }
            let x = somme / poids;
            let entier = x.floor();
            let echelle = ((x - entier) * 20.0).trunc() / 20.0 + entier;
            assert!((echelle - n as f32 / 20.0).abs() < 1e-6, "{n} : {echelle}");
        }
        assert_eq!(plafond(20), 1.0);
        assert_eq!(plafond(0), 1.0);
    }
}
