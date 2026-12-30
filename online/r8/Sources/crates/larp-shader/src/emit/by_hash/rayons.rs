// HNH* : fichier entièrement ajouté (`LARP_HNH_RAYONS`).
//! `LARP_HNH_RAYONS` (coupé par défaut) : les rayons tracés moins chers, et mis là où ils se voient.
//!
//! `1` prend trois pièces ; une liste à virgules (`lumiere`, `tirage`, `reflets`) n'en prend que certaines, pour les essais.
//! Un seul mot inconnu et rien n'est pris.
//!
//! - `lumiere`, le gain : une ligne « ultra » allégée (quatre fois moins de sondes de lumière, un filtre des reflets de 32
//!   lectures au lieu de 64). Elle n'est pas ici : `apps/larp` la pose avant le départ du jeu (`gi_ultra.rs`, `Rayons`),
//!   sauf si le joueur a choisi la sienne (`hnh_ultra_lighting`).
//! - `tirage`, la qualité : 7168dd781ca7efb9, CS_RayPrePass_Opaque_SSR, choisit la direction de chaque rayon de reflet. Sa
//!   table de hasard a 8 tranches de 128 x 128, et le programme n'en lit que `n` = 2 (surface lisse) à 8 (à partir d'une
//!   rugosité de 0,125) : les mêmes tirages reviennent toutes les 2 à 8 images. La console s'arrête là, car son lissage ne
//!   garde que deux images. Ray Reconstruction en garde bien plus, et n'apprend rien de tirages déjà vus : le grain reste
//!   figé. Ici, les 8 tranches servent toujours, et chaque tour de 8 images les décale ensemble du pas R2 (suite d'or à
//!   deux dimensions). Un décalage commun garde l'écart entre voisins, donc le bruit bleu. Au premier tour, les nombres
//!   sont ceux du jeu au bit près.
//! - `reflets`, la qualité : 03e3e26783a5799b, CS_RayBudgeting_Cull_RayBinning, retire des rayons aux reflets : 4 niveaux,
//!   1, 2, 3 ou 4 rayons pour 4 points. En qualité « ultra », tout ce qui est vu à moins de 60 degrés de sa normale est au
//!   premier niveau : un point sur quatre, vitres et miroirs compris ; les véhicules (matière 2) à un sur deux. Et le point
//!   choisi ne bouge que toutes les 4 images : 4 images de suite avec un rayon, puis 12 sans. Ici, les surfaces lisses (bit
//!   27 du rayon : rugosité d'au plus 0,075) et les véhicules ont tous leurs rayons, et les autres gardent leur nombre de
//!   rayons, mais le point change à chaque image : quatre images les couvrent tous.
//!
//! Hors de `crate::SWITCHES` exprès : la règle d'un programme est déjà dans sa part de la clé des traductions gardées
//! (`super::rules_for`), l'allumer n'en refait que deux.

use super::Code;

/// Ce que le réglage allume.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pieces {
    pub lumiere: bool,
    pub tirage: bool,
    pub reflets: bool,
}

fn lire(valeur: Option<&str>) -> Pieces {
    let v = valeur.unwrap_or("").trim();
    if v == "1" {
        return Pieces { lumiere: true, tirage: true, reflets: true };
    }
    let mut p = Pieces::default();
    for mot in v.split(',') {
        match mot.trim() {
            "lumiere" => p.lumiere = true,
            "tirage" => p.tirage = true,
            "reflets" => p.reflets = true,
            _ => return Pieces::default(),
        }
    }
    p
}

fn valeur() -> Option<String> {
    std::env::var("LARP_HNH_RAYONS").ok()
}

pub(super) fn pieces() -> Pieces {
    static LUES: std::sync::OnceLock<Pieces> = std::sync::OnceLock::new();
    *LUES.get_or_init(|| lire(valeur().as_deref()))
}

/// La pièce `lumiere`, pour `apps/larp`.
pub fn lumiere() -> bool {
    pieces().lumiere
}

/// La ligne du journal ; `None` : réglage absent.
pub fn dit() -> Option<String> {
    dire(&valeur()?)
}

fn dire(v: &str) -> Option<String> {
    if matches!(v.trim(), "" | "0") {
        return None;
    }
    let p = lire(Some(v));
    if p == Pieces::default() {
        return Some(format!("LARP_HNH_RAYONS={v} : refusé (1, ou une liste de lumiere, tirage, reflets), rien ne change"));
    }
    let mot = |oui: bool| if oui { "oui" } else { "non" };
    Some(format!(
        "hnh rayons v1 (LARP_HNH_RAYONS) lumiere={} tirage={} reflets={}",
        mot(p.lumiere),
        mot(p.tirage),
        mot(p.reflets)
    ))
}

/// Les règles des pièces demandées pour le programme de cette clé.
pub(super) fn regles(len: usize, fnv: u64, demandees: impl Fn() -> Pieces) -> impl Iterator<Item = &'static Code> {
    let du_programme = move |r: &&Code| r.len == len && r.fnv == fnv;
    let p = if TIRAGE.iter().chain(REFLETS).any(|r| du_programme(&r)) { demandees() } else { Pieces::default() };
    let tirage = TIRAGE.iter().filter(move |_| p.tirage);
    tirage.chain(REFLETS.iter().filter(move |_| p.reflets)).filter(du_programme)
}

const PREPARE: (usize, u64) = (12544, 0xaae9_fff3_0468_3566); // 7168dd781ca7efb9
const TRIE: (usize, u64) = (3456, 0xeb2a_d04b_8505_73f6); // 03e3e26783a5799b

const fn morceau(cle: (usize, u64), from: usize, to: usize, words: &'static [u32]) -> Code {
    Code { len: cle.0, fnv: cle.1, from, to, words, every_host: true }
}

const TIRAGE: &[Code] = &[
    // v57 = l'image (s64) au lieu de l'image modulo n : l'indice de tranche est `(v57 - essai) & 7`. s28, s30 et s31 ne
    // servent à personne d'ici à 0x1fe4, qui les récrit ; SCC n'est relu qu'après 0x1ac0, qui le récrit. Le pas a son
    // octet bas à zéro : la somme tient en 24 bits, sa conversion est exacte et reste sous 1. Trois instructions du
    // calcul voisin étaient mêlées à la division : elles restent, dans leur ordre.
    morceau(
        PREPARE,
        0x1a10,
        0x1a78,
        &[
            0x901C_8340, // s_lshr_b32 s28, s64, 3 : le tour
            0x931E_FF1C, 0xC13F_A900, // s_mul_i32 s30, s28, 2^32 / 1,3247
            0x931F_FF1C, 0x91E1_0D00, // s_mul_i32 s31, s28, 2^32 / 1,3247^2
            0x811E_FF1E, 0x0080_0000, // s_add_i32 s30, s30, un demi-pas de la table
            0x811F_FF1F, 0x0080_0000, // s_add_i32 s31, s31, un demi-pas
            0x7E72_0240, // v_mov_b32 v57, s64
            0x1054_6B34, // v_mul_f32 v42, v52, v53 (du jeu)
            0xD541_0037, 0x84AA_3D1E, // v_mad_f32 v55, v30, v30, -v42 (du jeu)
            0x103A_332D, // v_mul_f32 v29, v45, v25 (du jeu)
        ],
    ),
    // Les deux octets lus deviennent `(octet + 0,5) / 256 + décalage`, modulo 1, en entiers de 32 bits. v30 est en tours,
    // comme le veulent v_sin_f32 et v_cos_f32.
    morceau(
        PREPARE,
        0x1af0,
        0x1b44,
        &[
            0x343C_3A90, // v_lshlrev_b32 v30, 16, v29
            0x343A_3A98, // v_lshlrev_b32 v29, 24, v29
            0x363C_3CFF, 0xFF00_0000, // v_and_b32 v30, 0xff000000, v30
            0x4A3A_3A1E, // v_add_nc_u32 v29, s30, v29
            0x4A3C_3C1F, // v_add_nc_u32 v30, s31, v30
            0x7E3A_0D1D, // v_cvt_f32_u32 v29, v29
            0x7E3C_0D1E, // v_cvt_f32_u32 v30, v30
            0x103A_3AFF, 0x2F80_0000, // v_mul_f32 v29, 2^-32, v29
            0x103C_3CFF, 0x2F80_0000, // v_mul_f32 v30, 2^-32, v30
            0x103A_891D, // v_mul_f32 v29, v29, v68 (du jeu)
            0xD541_001D, 0x03CA_7D1D, // v_mad_f32 v29, v29, v62, 1.0 (du jeu)
            0xD541_802A, 0x23CA_3B1D, // v_mad_f32 v42, -v29, v29, 1.0 clamp (du jeu)
            0x063A_3B3D, // v_add_f32 v29, v61, v29 (du jeu)
        ],
    ),
    // Le départ de la marche dans l'image, tiré par point : 64 images avant de revenir, au lieu de 8.
    morceau(PREPARE, 0x1df0, 0x1df4, &[0x870C_BF40]), // s_and_b32 s12, s64, 63
];

const REFLETS: &[Code] = &[
    // Le plancher des véhicules passe d'un rayon sur deux à tous, et les surfaces lisses (s[2:3], le bit 27 du rayon) ont
    // les leurs. Les deux attentes de la console n'existent pas ici : leur place porte la dernière instruction.
    morceau(
        TRIE,
        0x7e4,
        0x80c,
        &[
            0xF40C_0602, 0xFA00_0700, // s_load_dwordx8 s[24:31], s[4:5], 0x700 (du jeu)
            0x7E1C_0283, // v_mov_b32 v14, 3
            0xF000_1208, 0x0006_0D08, // image_load v13, v[8:9], s[24:31] (du jeu)
            0x361A_1A87, // v_and_b32 v13, 7, v13 (du jeu)
            0x7D84_1A82, // v_cmp_eq_u32 vcc, 2, v13 (du jeu)
            0x0218_1D0C, // v_cndmask_b32 v12, v12, v14, vcc (du jeu)
            0xD501_000C, 0x0009_070C, // v_cndmask_b32 v12, v12, 3, s[2:3]
        ],
    ),
    // Le damier, au pas de l'image f : a = f + (f >> 2), b = (f >> 1) + (f >> 3), puis la place du point dans son carré de
    // 2 x 2, `p` = 2 ((y + b) & 1) + ((x + a) & 1), et le bit `4 niveau + p` de 0xe91 dit s'il a son rayon (niveau 0 :
    // p = 0 ; niveau 1 : 0 et 3 ; niveau 2 : 1, 2 et 3, comme dans le jeu). En demi-finesse, le jeu vise à tour de rôle
    // les quatre points de l'image pleine, au pas (f & 1, (f >> 1) & 1) : f >> 2 et f >> 3 font que chaque place les vise
    // tous les quatre en 16 images. s[8:9], v8 et v9 ne sont plus lus ensuite ; EXEC n'est pas touché.
    morceau(
        TRIE,
        0x9a8,
        0xa04,
        &[
            0xF420_01D4, 0xFA00_0180, // s_buffer_load_dword s7, s[40:43], 0x180 : l'image (du jeu)
            0x9008_8207, // s_lshr_b32 s8, s7, 2
            0x8108_0708, // s_add_i32 s8, s8, s7
            0x9009_8107, // s_lshr_b32 s9, s7, 1
            0x9007_8307, // s_lshr_b32 s7, s7, 3
            0x8107_0907, // s_add_i32 s7, s7, s9
            0x4A10_0408, // v_add_nc_u32 v8, s8, v2
            0x4A12_0607, // v_add_nc_u32 v9, s7, v3
            0x3610_1081, // v_and_b32 v8, 1, v8
            0x3612_1281, // v_and_b32 v9, 1, v9
            0xD746_0008, 0x0421_0309, // v_lshl_add_u32 v8, v9, 1, v8
            0xD746_0008, 0x0421_050C, // v_lshl_add_u32 v8, v12, 2, v8
            0xD548_0014, 0x0206_10FF, 0x0000_0E91, // v_bfe_u32 v20, 0xe91, v8, 1
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    const TOUTES: Pieces = Pieces { lumiere: true, tirage: true, reflets: true };

    fn textes(mots: &[u32]) -> Vec<String> {
        let mut octets: Vec<u8> = mots.iter().flat_map(|m| m.to_le_bytes()).collect();
        octets.extend(0xBF81_0000u32.to_le_bytes()); // s_endpgm : le décodeur s'arrête là
        let lues = crate::gfx10::decode(&octets).unwrap();
        lues[..lues.len() - 1].iter().map(|i| i.text(true)).collect()
    }

    /// Un fil qui exécute les instructions relues par le décodeur. `image` est lue dans les constantes, `matiere` dans une
    /// image ; un masque vaut 0 ou 1.
    #[derive(Default)]
    struct Fil {
        r: HashMap<String, u32>,
        image: u32,
        matiere: u32,
    }

    impl Fil {
        fn avec(regs: &[(&str, u32)]) -> Self {
            Self { r: regs.iter().map(|&(n, v)| (n.to_owned(), v)).collect(), ..Self::default() }
        }

        fn lit(&self, x: &str) -> u32 {
            match x.strip_prefix("lit(0x") {
                Some(h) => u32::from_str_radix(h.trim_end_matches(')'), 16).unwrap(),
                None => x.parse().unwrap_or_else(|_| *self.r.get(x).unwrap_or_else(|| panic!("{x} n'est pas écrit"))),
            }
        }

        fn execute(&mut self, instructions: &[String]) {
            for t in instructions {
                let (nom, ops) = t.split_once(' ').unwrap();
                let ops: Vec<&str> = ops.split(", ").collect();
                let v = |i: usize| self.lit(ops[i]);
                let r = match nom {
                    "s_nop" | "s_load_dwordx8" => continue,
                    "s_buffer_load_dword" => self.image,
                    "image_load" => self.matiere,
                    "v_mov_b32" => v(1),
                    "s_lshr_b32" => v(1) >> v(2),
                    "v_lshlrev_b32" => v(2) << v(1),
                    "s_mul_i32" => v(1).wrapping_mul(v(2)),
                    "s_add_i32" | "v_add_nc_u32" => v(1).wrapping_add(v(2)),
                    "s_and_b32" | "v_and_b32" => v(1) & v(2),
                    "v_lshl_add_u32" => (v(1) << v(2)).wrapping_add(v(3)),
                    "v_bfe_u32" => (v(1) >> (v(2) & 31)) & ((1 << v(3)) - 1),
                    "v_cvt_f32_u32" => (v(1) as f32).to_bits(),
                    "v_mul_f32" => (f32::from_bits(v(1)) * f32::from_bits(v(2))).to_bits(),
                    "v_cmp_eq_u32" => u32::from(v(1) == v(2)),
                    "v_cndmask_b32" => if v(3) == 1 { v(2) } else { v(1) },
                    _ => panic!("instruction {t}"),
                };
                self.r.insert(ops[0].to_owned(), r);
            }
        }
    }

    #[test]
    fn coupe_par_defaut_et_une_liste_est_prise_entiere_ou_pas_du_tout() {
        let rien = [None, Some(""), Some("0"), Some("2"), Some("oui"), Some("11"), Some("tirage,"), Some("tirage,rien"), Some("Tirage"), Some("1,tirage")];
        for v in rien {
            assert_eq!(lire(v), Pieces::default(), "{v:?}");
        }
        assert_eq!(lire(Some(" 1 ")), TOUTES);
        assert_eq!(lire(Some("reflets, tirage,lumiere")), TOUTES);
        assert_eq!(lire(Some("tirage")), Pieces { tirage: true, ..Pieces::default() });
        assert_eq!((dire(""), dire(" 0 ")), (None, None));
        assert!(dire("rien").unwrap().contains("refusé"));
        assert_eq!(dire("reflets").unwrap(), "hnh rayons v1 (LARP_HNH_RAYONS) lumiere=non tirage=non reflets=oui");
    }

    /// Coupées, aucune règle. Allumées, celles de leur seul programme : dans leur place, sans se toucher, et la base n'en a
    /// aucune pour ces deux programmes.
    #[test]
    fn chaque_piece_ne_touche_que_son_programme() {
        for (cle, piece, combien) in [
            (PREPARE, Pieces { tirage: true, ..Pieces::default() }, 3),
            (TRIE, Pieces { reflets: true, ..Pieces::default() }, 2),
        ] {
            let nb = |len, fnv, p: Pieces| regles(len, fnv, move || p).count();
            assert_eq!(nb(cle.0, cle.1, Pieces::default()), 0);
            assert_eq!(nb(cle.0, cle.1, Pieces { lumiere: true, ..Pieces::default() }), 0);
            assert_eq!((nb(cle.0, cle.1, piece), nb(cle.0, cle.1, TOUTES)), (combien, combien));
            assert_eq!((nb(cle.0 + 4, cle.1, TOUTES), nb(cle.0, cle.1 ^ 1, TOUTES)), (0, 0));
            assert_eq!(super::super::code_rules_with(cle.0, cle.1, || true).count(), 0, "la base");
            let mut pris = vec![false; cle.0];
            for r in regles(cle.0, cle.1, || TOUTES) {
                assert!(r.from.is_multiple_of(4) && r.to.is_multiple_of(4) && r.to <= cle.0);
                assert!(r.from + 4 * r.words.len() <= r.to, "{:#x}", r.from);
                assert!(!pris[r.from..r.to].contains(&true));
                pris[r.from..r.to].fill(true);
            }
        }
        // Un autre programme ne lit même pas le réglage.
        assert_eq!(regles(8512, 0x425f_4f8e_ab8c_7578, || panic!("lu")).count(), 0);
    }

    #[test]
    fn les_mots_sont_les_instructions_dites() {
        let attendu: [&[&str]; 5] = [
            &[
                "s_lshr_b32 s28, s64, 3",
                "s_mul_i32 s30, s28, lit(0xc13fa900)",
                "s_mul_i32 s31, s28, lit(0x91e10d00)",
                "s_add_i32 s30, s30, lit(0x00800000)",
                "s_add_i32 s31, s31, lit(0x00800000)",
                "v_mov_b32 v57, s64",
                "v_mul_f32 v42, v52, v53",
                "v_mad_f32 v55, v30, v30, -v42",
                "v_mul_f32 v29, v45, v25",
            ],
            &[
                "v_lshlrev_b32 v30, 16, v29",
                "v_lshlrev_b32 v29, 24, v29",
                "v_and_b32 v30, lit(0xff000000), v30",
                "v_add_nc_u32 v29, s30, v29",
                "v_add_nc_u32 v30, s31, v30",
                "v_cvt_f32_u32 v29, v29",
                "v_cvt_f32_u32 v30, v30",
                "v_mul_f32 v29, lit(0x2f800000), v29",
                "v_mul_f32 v30, lit(0x2f800000), v30",
                "v_mul_f32 v29, v29, v68",
                "v_mad_f32 v29, v29, v62, 1.0",
                "v_mad_f32 v42, -v29, v29, 1.0 clamp",
                "v_add_f32 v29, v61, v29",
            ],
            &["s_and_b32 s12, s64, 63"],
            &[
                "s_load_dwordx8 s[24:31], s[4:5], 0x000700",
                "v_mov_b32 v14, 3",
                "image_load v13, v[8:9], s[24:31] dmask:0x2 dim:SQ_RSRC_IMG_2D unorm",
                "v_and_b32 v13, 7, v13",
                "v_cmp_eq_u32 vcc, 2, v13",
                "v_cndmask_b32 v12, v12, v14, vcc",
                "v_cndmask_b32 v12, v12, 3, s[2:3]",
            ],
            &[
                "s_buffer_load_dword s7, s[40:43], 0x000180",
                "s_lshr_b32 s8, s7, 2",
                "s_add_i32 s8, s8, s7",
                "s_lshr_b32 s9, s7, 1",
                "s_lshr_b32 s7, s7, 3",
                "s_add_i32 s7, s7, s9",
                "v_add_nc_u32 v8, s8, v2",
                "v_add_nc_u32 v9, s7, v3",
                "v_and_b32 v8, 1, v8",
                "v_and_b32 v9, 1, v9",
                "v_lshl_add_u32 v8, v9, 1, v8",
                "v_lshl_add_u32 v8, v12, 2, v8",
                "v_bfe_u32 v20, lit(0x00000e91), v8, 1",
            ],
        ];
        for (r, dit) in TIRAGE.iter().chain(REFLETS).zip(attendu) {
            assert_eq!(textes(r.words), dit, "{:#x}", r.from);
        }
    }

    /// Le même texte avec un mot changé : la preuve qu'un essai regarde bien ce qu'il dit.
    fn casse(mots: &[u32], de: u32, a: u32) -> Vec<u32> {
        assert!(mots.contains(&de));
        mots.iter().map(|&m| if m == de { a } else { m }).collect()
    }

    /// Le tirage : celui du jeu au premier tour, toujours dans [0, 1[, le même décalage pour tous les points, jamais deux
    /// fois le même décalage, et des décalages bien étalés.
    fn tirage_juste(pas: &[u32], octets_lus: &[u32]) -> bool {
        let (pas, tire) = (&textes(pas)[..6], &textes(octets_lus)[..9]);
        let mut vus = HashSet::new();
        let mut etales = [Vec::new(), Vec::new()];
        for tour in (0..4096u32).chain([(1 << 24) - 1, (1 << 29) - 3]) {
            let mut fil = Fil::avec(&[("s64", tour << 3 | tour % 8)]);
            fil.execute(pas);
            if fil.r["v57"] != (tour << 3 | tour % 8) || !vus.insert((fil.r["s30"], fil.r["s31"])) {
                return false;
            }
            let mut tirer = |a: u32, b: u32| {
                fil.r.insert("v29".into(), 0x5a3c_0000 | b << 8 | a);
                fil.execute(tire);
                [f32::from_bits(fil.r["v29"]), f32::from_bits(fil.r["v30"])]
            };
            let zero = tirer(0, 0);
            for (a, b) in [(0, 0), (255, 255), (0, 255), (255, 0), (17, 203), (128, 64)] {
                let u = tirer(a, b);
                let jeu = [a, b].map(|o| (o as f32 + 0.5) / 256.0);
                if u.iter().any(|x| !(0.0..1.0).contains(x)) || (tour == 0 && u != jeu) {
                    return false;
                }
                let ecart = [0, 1].map(|i| (f64::from(u[i]) - f64::from(zero[i])).rem_euclid(1.0) * 256.0);
                if ecart != [f64::from(a), f64::from(b)] {
                    return false;
                }
            }
            if tour < 64 {
                etales[0].push(zero[0]);
                etales[1].push(zero[1]);
            }
        }
        // Étalés dans les deux dimensions ensemble (64 décalages, 64 cases), puis dans chacune.
        let cases: HashSet<_> = etales[0].iter().zip(&etales[1]).map(|(u, v)| ((u * 8.0) as u32, (v * 8.0) as u32)).collect();
        cases.len() >= 45
            && etales.iter_mut().all(|l| {
                l.sort_by(f32::total_cmp);
                l.windows(2).all(|p| p[1] - p[0] < 0.07)
            })
    }

    #[test]
    fn le_tirage_est_celui_du_jeu_puis_ne_se_repete_plus() {
        let (pas, octets_lus) = (TIRAGE[0].words, TIRAGE[1].words);
        assert!(tirage_juste(pas, octets_lus));
        for (de, a) in [
            (0x901C_8340, 0x901C_8440), // un tour de 16 images
            (0xC13F_A900, 0xC13F_A9A9), // l'octet bas : la conversion arrondit
            (0xC13F_A900, 0x8000_0000), // un pas qui revient
            (0x0080_0000, 0x0000_0000), // sans le demi-pas
            (0x7E72_0240, 0x7E72_021C), // le tour au lieu de l'image
        ] {
            assert!(!tirage_juste(&casse(pas, de, a), octets_lus), "{de:08x} -> {a:08x}");
        }
        for (de, a) in [(0x343C_3A90, 0x343C_3A98), (0xFF00_0000, 0xFFFF_0000), (0x4A3C_3C1F, 0x4A3C_3C1E), (0x7E3A_0D1D, 0x7E3A_0B1D)] {
            let casses = casse(octets_lus, de, a);
            assert!(std::panic::catch_unwind(|| tirage_juste(pas, &casses)).map_or(true, |juste| !juste), "{de:08x} -> {a:08x}");
        }
        // Le départ de la marche : 64 images différentes, et les 8 premières comme avant.
        let depart = |image| {
            let mut fil = Fil::avec(&[("s64", image)]);
            fil.execute(&textes(TIRAGE[2].words));
            fil.r["s12"]
        };
        assert_eq!((0..64).map(depart).collect::<HashSet<_>>().len(), 64);
        assert!((0..8).all(|i| depart(i) == i) && depart(64) == 0);
    }

    /// Le point (x, y), au niveau donné, a-t-il son rayon à cette image ?
    fn trace(instructions: &[String], niveau: u32, (x, y): (u32, u32), image: u32) -> bool {
        let mut fil = Fil::avec(&[("v2", x), ("v3", y), ("v12", niveau)]);
        fil.image = image;
        fil.execute(instructions);
        fil.r["v20"] == 1
    }

    /// Le damier : à chaque image, le même nombre de points que le jeu ; en quatre images, chaque point a eu ses rayons ; en
    /// seize, il a visé les quatre points de l'image pleine (demi-finesse).
    fn damier_juste(mots: &[u32]) -> bool {
        let t = textes(mots);
        let points = [(6, 10), (7, 10), (6, 11), (7, 11)];
        (0..3).all(|niveau| {
            let nb = niveau as usize + 1;
            (0..256).chain(u32::MAX - 255..=u32::MAX).all(|f| points.iter().filter(|&&p| trace(&t, niveau, p, f)).count() == nb)
                && points.iter().all(|&p| {
                    let rayons = |d: u32, n: u32| (d..d + n).filter(|&f| trace(&t, niveau, p, f)).collect::<Vec<_>>();
                    (0..256).step_by(4).all(|d| rayons(d, 4).len() == nb)
                        && (0..256).step_by(16).all(|d| rayons(d, 16).iter().map(|f| f & 3).collect::<HashSet<_>>().len() == 4)
                })
        })
    }

    #[test]
    fn le_damier_garde_le_compte_et_change_de_point_a_chaque_image() {
        let mots = REFLETS[1].words;
        assert!(damier_juste(mots));
        for (de, a) in [
            (0x0000_0E91, 0x0000_0E81), // le niveau 0 n'a plus de rayon
            (0x8108_0708, 0x8108_8008), // sans l'image : le pas lent du jeu
            (0x9009_8107, 0x9009_8207), // b avance trop lentement
            (0x9008_8207, 0x9008_8307), // la demi-finesse vise deux fois le même point
            (0x3612_1281, 0x3612_1283), // une ligne sur deux
        ] {
            assert!(!damier_juste(&casse(mots, de, a)), "{de:08x} -> {a:08x}");
        }
        // Au niveau 0, le plus long temps d'un point sans rayon : 6 images, contre 12 dans le jeu.
        let t = textes(mots);
        let attente = |p| {
            let images: Vec<u32> = (0..256).filter(|&f| trace(&t, 0, p, f)).collect();
            images.windows(2).map(|i| i[1] - i[0] - 1).max().unwrap()
        };
        assert_eq!([(6, 10), (7, 10), (6, 11), (7, 11)].map(attente), [4, 6, 4, 6]);
    }

    /// Véhicules et surfaces lisses : tous leurs rayons. Les autres : le niveau du jeu.
    fn niveaux_justes(mots: &[u32]) -> bool {
        let t = textes(mots);
        (0..4).all(|niveau| {
            (0..64).all(|matiere| {
                (0..2).all(|lisse| {
                    let mut fil = Fil::avec(&[("v12", niveau), ("s[2:3]", lisse)]);
                    fil.matiere = matiere;
                    fil.execute(&t);
                    fil.r["v12"] == if matiere % 8 == 2 || lisse == 1 { 3 } else { niveau }
                })
            })
        })
    }

    #[test]
    fn les_vehicules_et_les_surfaces_lisses_ont_tous_leurs_rayons() {
        let mots = REFLETS[0].words;
        assert!(niveaux_justes(mots));
        for (de, a) in [(0x7E1C_0283, 0x7E1C_0281), (0x361A_1A87, 0x361A_1A8F), (0x7D84_1A82, 0x7D84_1A81), (0x0009_070C, 0x0009_050C)] {
            assert!(!niveaux_justes(&casse(mots, de, a)), "{de:08x} -> {a:08x}");
        }
    }
}
