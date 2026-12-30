//! Ultra GI reflection ranges, adapted from aqu1nex (VODKA #533),
//! Nerr/larp-nerr f73e22b and sov87's larp-rt-ultra.
//! Each frame reset computes reciprocals of the three range lengths.
//! The unused Ultra preset ships with three zero denominators.

pub(super) const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
pub(super) const TABLE: u32 = 0x06b4_d760;
const ROW: usize = 0x100;
pub(super) const SIZE: usize = ROW * 4;
const RANGES: [usize; 3] = [0x80, 0x90, 0xa0];
const SHIPPED: [[f32; 4]; 4] = [
    [0.5, 1.0, 0.5, 0.5],
    [0.75, 1.0, 0.75, 0.75],
    [0.0, 0.25, 0.0, 0.0],
    [1.0; 4],
];

/// Validate all twelve entries before changing the prepared copy. Use the
/// console's Medium ranges without touching Ultra's resolution or ray count.
pub(super) fn repair(table: &mut [u8]) -> bool {
    if table.len() != SIZE {
        return false;
    }
    for (row, expected) in SHIPPED.iter().enumerate() {
        for range in RANGES {
            for (word, value) in expected.iter().enumerate() {
                let at = row * ROW + range + word * 4;
                if table[at..at + 4] != value.to_le_bytes() {
                    return false;
                }
            }
        }
    }
    for range in RANGES {
        let start = ROW + range;
        table.copy_within(start..start + 16, 3 * ROW + range);
    }
    true
}

/// La ligne « ultra » demande bien plus que la console, qui s'arrête à « medium ». Le joueur peut en choisir une plus légère
/// (`hnh_ultra_lighting`, `LARP_HNH_LUMIERE_ULTRA`) ; sans ce choix, rien d'ici n'est ni lu ni écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ligne {
    /// Quatre fois moins de sondes de lumière et un filtre des reflets quatre fois plus court ; les reflets restent entiers.
    Allegee,
    /// En plus : les reflets à demi-définition, les rayons et les sondes du monde de la console.
    TresAllegee,
    /// Celle de `LARP_HNH_RAYONS` : allégée, mais le filtre des reflets garde 32 lectures. À 16, les sols mouillés ont plus de
    /// grain qu'avec la ligne du jeu ; à 32, avec le tirage de ce réglage, l'écart à la vérité est celui d'aujourd'hui.
    Rayons,
}

/// La place des lectures du filtre des reflets.
const FILTRE: usize = 0x30;

/// La place de la ligne « ultra » dans le programme.
const ULTRA: usize = TABLE as usize + 3 * ROW;

const fn reel(v: f32) -> u32 {
    v.to_bits()
}

/// Les mots de la ligne qui font son coût : leur place, leur valeur d'origine, puis celles des deux lignes allégées. Les
/// valeurs de « très allégée » sont celles de la ligne « high » du jeu, sauf les deux premières.
///
/// Le jeu ne lit ces mots qu'en mettant l'image en place (les tailles de ses textures en viennent), jamais à chaque image :
/// c'est pourquoi ils ne changent qu'avant son départ.
const CHAMPS: [(usize, u32, u32, u32); 10] = [
    // Le côté, en pixels, du carreau d'une sonde de lumière de l'écran. Le jeu n'en connaît que trois : 8 et 16 prennent le
    // même chemin (`cmp carreau, 17` à title+0x35683b2), 32 est celui de la console ; ses programmes de carte ont un cas
    // écrit pour 8, un pour 16 et un pour plus (`CS_ScreenProbes_ActivateRays`, 39f0e9aeb156a61c).
    (0x00, 8, 16, 16),
    // Une seule sonde par carreau : comparé, jamais changé.
    (0x04, 1, 1, 1),
    // La longueur de leurs rayons ; au-delà, la lumière vient des sondes du monde.
    (0x0c, reel(4.0), reel(4.0), reel(2.0)),
    // Reflets à demi-définition : surfaces pleines, transparentes, eau.
    (0x20, 0, 0, 1),
    (0x24, 0, 0, 1),
    (0x28, 0, 0, 1),
    // Lectures par pixel quand on les agrandit (seulement à demi-définition).
    (0x2c, 16, 16, 2),
    // Lectures par pixel de leur filtre, que le jeu multiplie encore par quatre : 64 à l'origine, 8 sur la console.
    (0x30, 16, 4, 2),
    // La largeur de leur flou.
    (0x38, 16, 16, 4),
    // Le côté de la carte de chaque sonde du monde.
    (0xf0, 32, 32, 16),
];

impl Ligne {
    /// Le choix du réglage : `None` à 0, la ligne du jeu.
    pub(super) fn du_choix(choix: u8) -> Option<Self> {
        match choix {
            1 => Some(Self::Allegee),
            2 => Some(Self::TresAllegee),
            _ => None,
        }
    }

    /// Ce que le journal en dit.
    pub(super) fn dite(self) -> &'static str {
        match self {
            Self::Allegee => "ligne=allegee carreau=16 filtre_reflets=16 reflets=entiers rayons=4 sondes_monde=32",
            Self::TresAllegee => "ligne=tres_allegee carreau=16 filtre_reflets=8 reflets=demi rayons=2 sondes_monde=16",
            Self::Rayons => "ligne=rayons carreau=16 filtre_reflets=32 reflets=entiers rayons=4 sondes_monde=32",
        }
    }
}

/// Écrit `choix` dans la ligne « ultra ». Tous ses mots sont comparés avant qu'un seul change ; sinon elle reste entière, et
/// l'erreur dit la place du premier mot qui n'est pas celui attendu.
fn alleger(ligne: &mut [u8; ROW], choix: Ligne) -> Result<(), usize> {
    for (a, origine, ..) in CHAMPS {
        if ligne[a..a + 4] != origine.to_le_bytes() {
            return Err(a);
        }
    }
    for (a, _, allegee, tres) in CHAMPS {
        let mot = match choix {
            Ligne::Rayons if a == FILTRE => 8,
            Ligne::Allegee | Ligne::Rayons => allegee,
            Ligne::TresAllegee => tres,
        };
        ligne[a..a + 4].copy_from_slice(&mot.to_le_bytes());
    }
    Ok(())
}

/// Pose `choix` dans le programme `blake3_hex`, chargé à `base` sur `taille` octets. Au moindre doute, rien ne change et
/// l'erreur dit pourquoi.
///
/// # Safety
/// Si `blake3_hex` est [`BUILD`], les `taille` octets à `base` sont ce programme, et il ne tourne pas encore.
pub(super) unsafe fn poser(choix: Ligne, blake3_hex: &str, base: usize, taille: usize) -> Result<(), String> {
    if blake3_hex != BUILD {
        return Err("cette version du jeu n'est pas connue".into());
    }
    if ULTRA + ROW > taille {
        return Err(format!("la table des qualites ({ULTRA:#x}) depasse le programme ({taille:#x} octets)"));
    }
    // SAFETY: la ligne est dans le programme (comparé ci-dessus), que rien d'autre ne lit ni n'écrit encore.
    let avant = unsafe { std::ptr::read_unaligned((base + ULTRA) as *const [u8; ROW]) };
    let mut apres = avant;
    alleger(&mut apres, choix).map_err(|a| format!("la table des qualites a une autre valeur a title+{:#x}", ULTRA + a))?;
    // SAFETY: la même ligne ; `patch` la compare une dernière fois, et rend sa protection à la page.
    unsafe { larp_loader::patch(base + ULTRA, &avant, &apres) }.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> [u8; SIZE] {
        let mut table = [0xa5; SIZE];
        for (row, values) in SHIPPED.iter().enumerate() {
            for range in RANGES {
                for (word, value) in values.iter().enumerate() {
                    let at = row * ROW + range + word * 4;
                    table[at..at + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        table
    }

    #[test]
    fn only_the_three_empty_ultra_ranges_change() {
        let mut table = fixture();
        let old = table;
        assert!(repair(&mut table));
        for offset in 0..SIZE {
            let expected = if (0x380..0x3b0).contains(&offset) {
                old[offset - 2 * ROW]
            } else {
                old[offset]
            };
            assert_eq!(table[offset], expected);
        }
        for range in RANGES {
            let at = 3 * ROW + range;
            let read = |i: usize| f32::from_le_bytes(table[i..i + 4].try_into().unwrap());
            assert_eq!((read(at + 4) - read(at)).recip(), 4.0);
        }
        let repaired = table;
        assert!(!repair(&mut table));
        assert_eq!(table, repaired);
    }

    #[test]
    fn unexpected_or_truncated_tables_remain_intact() {
        let mut table = fixture();
        assert!(!repair(&mut table[..SIZE - 1]));
        assert_eq!(table, fixture());
        for row in 0..4 {
            for range in RANGES {
                let mut table = fixture();
                table[row * ROW + range + 15] ^= 0x80;
                let before = table;
                assert!(!repair(&mut table));
                assert_eq!(table, before);
            }
        }
    }

    /// Les mots comparés et leur valeur dans le jeu, redits ici un à un.
    const ORIGINE: [(usize, u32); 10] = [
        (0x00, 8),
        (0x04, 1),
        (0x0c, 0x4080_0000),
        (0x20, 0),
        (0x24, 0),
        (0x28, 0),
        (0x2c, 16),
        (0x30, 16),
        (0x38, 16),
        (0xf0, 32),
    ];

    /// Une ligne « ultra » d'origine ; `bruit` remplit tout ce que [`ORIGINE`] ne nomme pas.
    fn ultra(bruit: &mut u64) -> [u8; ROW] {
        let mut ligne = [0; ROW];
        for octet in &mut ligne {
            *bruit = bruit.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *octet = (*bruit >> 56) as u8;
        }
        for (a, origine) in ORIGINE {
            ligne[a..a + 4].copy_from_slice(&origine.to_le_bytes());
        }
        ligne
    }

    fn mot(ligne: &[u8], a: usize) -> u32 {
        u32::from_le_bytes(ligne[a..a + 4].try_into().unwrap())
    }

    /// Les valeurs, redites ici une à une : la place, l'origine, allégée, très allégée.
    #[test]
    fn hnh_seuls_les_mots_nommes_changent() {
        let mut bruit = 20261229;
        for _ in 0..2000 {
            let origine = ultra(&mut bruit);
            for (choix, attendus) in [
                (Ligne::Allegee, &[(0x00, 16), (0x30, 4)][..]),
                (Ligne::Rayons, &[(0x00, 16), (0x30, 8)]),
                (
                    Ligne::TresAllegee,
                    &[(0x00, 16), (0x0c, 0x4000_0000), (0x20, 1), (0x24, 1), (0x28, 1), (0x2c, 2), (0x30, 2), (0x38, 4), (0xf0, 16)],
                ),
            ] {
                let mut ligne = origine;
                assert_eq!(alleger(&mut ligne, choix), Ok(()));
                let mut attendue = origine;
                for &(a, v) in attendus {
                    assert_ne!(mot(&origine, a), v, "{choix:?} {a:#x} : ce mot doit changer");
                    attendue[a..a + 4].copy_from_slice(&u32::to_le_bytes(v));
                }
                assert_eq!(ligne, attendue, "{choix:?}");
                // Une seconde fois : la ligne n'est plus celle d'origine, rien ne bouge.
                assert_eq!(alleger(&mut ligne, choix), Err(0x00));
                assert_eq!(ligne, attendue);
            }
        }
    }

    /// Un seul bit de travers dans un seul des mots comparés : la ligne reste entière, et l'erreur dit où.
    #[test]
    fn hnh_une_ligne_inattendue_reste_entiere() {
        let mut bruit = 7;
        for choix in [Ligne::Allegee, Ligne::TresAllegee, Ligne::Rayons] {
            for (a, _) in ORIGINE {
                for bit in 0..32 {
                    let mut ligne = ultra(&mut bruit);
                    ligne[a + bit / 8] ^= 1 << (bit % 8);
                    let avant = ligne;
                    assert_eq!(alleger(&mut ligne, choix), Err(a), "bit {bit}");
                    assert_eq!(ligne, avant);
                }
            }
        }
    }

    /// Le jeu ne sait faire que des carreaux de 8, 16 et 32 pixels, et un filtre d'au moins deux lectures. Le gain attendu
    /// vient du nombre de sondes : quatre fois moins, dans les deux tailles d'image des parties lues.
    #[test]
    fn hnh_les_valeurs_sont_de_celles_que_le_jeu_connait() {
        for (a, origine, allegee, tres) in CHAMPS {
            for v in [origine, allegee, tres] {
                assert!(a != 0x00 || matches!(v, 8 | 16 | 32), "carreau de {v}");
                assert!(!(0x20..0x2c).contains(&a) || v < 2, "{a:#x} : {v}");
                assert!(!matches!(a, 0x2c | 0x30 | 0x38 | 0xf0) || (2..=32).contains(&v), "{a:#x} : {v}");
            }
            // Jamais plus cher : la demi-définition est un « oui », tout le reste diminue.
            let cher = |v: u32| if (0x20..0x2c).contains(&a) { 1 - v } else { v };
            assert!(a == 0x00 || cher(origine) >= cher(allegee) && cher(allegee) >= cher(tres), "{a:#x}");
        }
        let sondes = |l: u32, h: u32, cote: u32| l.div_ceil(cote) * h.div_ceil(cote);
        for (l, h, avant, apres) in [(1968, 1104, 33_948, 8_487), (2560, 1440, 57_600, 14_400)] {
            assert_eq!((sondes(l, h, CHAMPS[0].1), sondes(l, h, CHAMPS[0].2)), (avant, apres));
        }
    }

    /// Dans la mémoire d'un programme : la ligne posée, ses voisines intactes, et rien de lu quand la version ou la taille
    /// n'est pas la bonne (l'adresse est alors fausse exprès).
    #[test]
    fn hnh_la_ligne_se_pose_dans_le_programme_ou_pas_du_tout() {
        assert_eq!([0, 1, 2, 3].map(Ligne::du_choix), [None, Some(Ligne::Allegee), Some(Ligne::TresAllegee), None]);
        assert_eq!(ULTRA, 0x06b4_da60);
        let taille = ULTRA + ROW;
        for choix in [Ligne::Allegee, Ligne::TresAllegee, Ligne::Rayons] {
            let mut bruit = 99;
            let origine = ultra(&mut bruit);
            let mut memoire = vec![0x5a_u8; 3 * ROW];
            memoire[ROW..2 * ROW].copy_from_slice(&origine);
            let depart = memoire.clone();
            let base = (memoire.as_mut_ptr() as usize + ROW).wrapping_sub(ULTRA);
            // SAFETY: refusé avant toute lecture ; puis `base + ULTRA` est la ligne du milieu de `memoire`, à nous seuls.
            unsafe {
                assert!(poser(choix, "0000", 0, taille).unwrap_err().contains("version"));
                assert!(poser(choix, BUILD, 0, taille - 1).unwrap_err().contains("depasse"));
                assert!(poser(choix, BUILD, 0, 0).unwrap_err().contains("depasse"));
                assert_eq!(memoire, depart);
                assert_eq!(poser(choix, BUILD, base, taille), Ok(()));
            }
            let mut attendue = origine;
            alleger(&mut attendue, choix).unwrap();
            assert_ne!(attendue, origine);
            assert_eq!(memoire[ROW..2 * ROW], attendue);
            assert_eq!((&memoire[..ROW], &memoire[2 * ROW..]), (&depart[..ROW], &depart[2 * ROW..]));
            let posee = memoire.clone();
            // SAFETY: comme ci-dessus.
            let encore = unsafe { poser(choix, BUILD, base, taille) }.unwrap_err();
            assert!(encore.contains(&format!("{ULTRA:#x}")), "{encore}");
            assert_eq!(memoire, posee);
            assert!(choix.dite().is_ascii() && choix.dite().starts_with("ligne="));
        }
    }
}
