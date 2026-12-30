// HNH* : fichier entièrement ajouté (`LARP_HNH_ZERO_PROGRAMMES`).
//! `LARP_HNH_ZERO_PROGRAMMES` (coupé par défaut) : la règle de la console « 0 fois n'importe quoi = 0 », gardée dans les
//! programmes d'une liste, et dans eux seuls.
//!
//! Sur la console, `v_mul_legacy_f32` et ses sœurs donnent 0 dès qu'un facteur est nul, même si l'autre est infini ou n'est
//! pas un nombre. Les programmes du jeu s'en servent : ils normalisent une direction nulle (1/racine(0) = infini, puis
//! 0 x infini = 0) ou divisent par une somme de poids nulle sans rien tester. Notre traduction écrit le plus souvent la
//! multiplication de la carte (passe `FAST_MUL_LEGACY`) : 0 x infini n'y est pas un nombre, et le reste du calcul est perdu.
//!
//! `LARP_HNH_ZERO_SUR=1` (`bitcode/opt/zero_sur.rs`) garde la règle partout : tout le cache est refait, et toutes les images
//! la paient. Ici c'est la même règle, niveau 1, pour les programmes où l'écart a été vu, avec des données qu'une partie
//! peut donner : la traduction d'un programme de la liste est, au bit près, celle de `LARP_HNH_ZERO_SUR=1` ; les autres
//! gardent la leur.
//!
//! `1` : la liste [`PROUVES`]. `@fichier` ou un texte : les empreintes (16 chiffres hexadécimaux) séparées par des virgules,
//! des blancs ou des fins de ligne, `#` ouvrant un commentaire ; une seule faute et rien n'est pris. Une ligne du journal dit
//! combien de programmes sont dans la liste ([`dit`]).
//!
//! Hors de `crate::SWITCHES` exprès : seule la clé de ces programmes change ([`part_de_cle`], par `super::rules_for`).
//! L'allumer ne refait qu'eux ; l'éteindre retrouve leurs anciennes traductions. Sans effet quand la règle générale est
//! allumée, ou quand la multiplication est déjà exacte partout (`FAST_MUL_LEGACY` coupée).

use std::sync::OnceLock;

/// Les programmes de pixels dont l'ancienne traduction s'écarte de la console sur des données qu'une partie peut donner, et
/// que la règle ramène à elle (équipe « stricts », 29 déc. 2026 : `missions/atelier/zero-infini/profils-stricts.txt`).
const PROUVES: &[u64] = &[
    // Surfaces des personnages : une couche de matière sans carte de détail (ses deux axes sont nuls) annule la normale.
    0x06d8_cea6_aafd_5613,
    0x1b76_b94a_7050_f184,
    0x4ad6_ea7a_75ec_2098,
    0x5ab3_a670_d8e6_5f7f,
    0x818a_9a0e_c6a5_3abb,
    0x94d2_8115_1ca5_8b4f,
    0x9ddb_461c_e8e9_ba9b,
    0xa0f0_a3c9_7bd2_074d,
    0xb36c_288f_ccc7_67b0,
    // La même couche, sur les parties transparentes d'un personnage.
    0x7364_4c6a_0b7b_5b35,
    // Éclairage du tissu satiné : une couleur au maximum donne « pas un nombre ».
    0xe719_b4c6_e4da_60b5,
    // Décor : un fondu réglé à 0.
    0x7bde_fdfd_e461_f6e3,
    // Particules (flammes, fumée, étincelles : `ptfx_PS`) : sans épaisseur, et la constante de l'effet nulle, le point sort
    // transparent au lieu de sa couleur (1/0, puis 0 x infini). Les huit derniers ont le texte console d'un programme jugé.
    0x0151_0150_f274_bf09,
    0x0226_3dc8_6a64_7657,
    0x0e23_8662_f0c5_5cff,
    0x2624_9499_883f_0c5f,
    0x4531_c00e_a680_7b55,
    0x4eb4_07bd_8e8d_0223,
    0x673d_0292_1885_3c12,
    0x6a17_862d_b2c7_0793,
    0x85ed_05c1_914e_0874,
    0x8f84_b284_82aa_eca9,
    0x9dc5_8fad_cc4b_b714,
    0xc53d_ca87_cf20_8240,
    0xc5ee_e1b9_4c10_7f61,
    0xc9e9_b04e_f78e_15d6,
    0xd2ea_1a5e_8756_1205,
    0xe359_4def_92bc_4514,
    0x0457_ec95_8272_e213,
    0x08b1_3945_0415_cc8f,
    0x6eb8_6216_ffb2_0365,
    0x88f5_32b7_fabc_8f1e,
    0x891f_290e_2469_b046,
    0xc645_26e0_8c45_0e6e,
    0xf0b6_bf19_ac39_ecaf,
    0xf140_6e86_aae1_7e7e,
];

/// Une liste ne peut pas dépasser les 25 904 programmes du jeu, à 17 caractères chacun.
const PLUS_LONGUE: u64 = 1 << 20;

fn lire(valeur: Option<&str>) -> Vec<u64> {
    let v = valeur.unwrap_or("").trim();
    let mut l = if v == "1" {
        PROUVES.to_vec()
    } else if let Some(fichier) = v.strip_prefix('@') {
        let fichier = std::path::Path::new(fichier.trim());
        let court = std::fs::metadata(fichier).is_ok_and(|m| m.is_file() && m.len() <= PLUS_LONGUE);
        court.then(|| std::fs::read_to_string(fichier).ok()).flatten().map(|t| lire_liste(&t)).unwrap_or_default()
    } else {
        lire_liste(v)
    };
    l.sort_unstable();
    l.dedup();
    l
}

fn lire_liste(texte: &str) -> Vec<u64> {
    let une = |x: &str| {
        let bien = x.len() == 16 && x.bytes().all(|c| c.is_ascii_hexdigit());
        // (0 : aucun programme, voir `nomme`.)
        bien.then(|| u64::from_str_radix(x, 16).ok()).flatten().filter(|&h| h != 0)
    };
    texte
        .trim_start_matches('\u{feff}')
        .lines()
        .flat_map(|l| l.split('#').next().unwrap_or("").split([',', ';', ' ', '\t']))
        .filter(|x| !x.is_empty())
        .map(une)
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn valeur() -> Option<String> {
    std::env::var("LARP_HNH_ZERO_PROGRAMMES").ok()
}

fn liste() -> &'static [u64] {
    static LISTE: OnceLock<Vec<u64>> = OnceLock::new();
    LISTE.get_or_init(|| lire(valeur().as_deref()))
}

#[cfg(test)]
thread_local! {
    static TEST_LISTE: std::cell::RefCell<Option<Vec<u64>>> = const { std::cell::RefCell::new(None) };
}

/// Le programme `h` est dans la liste. Jamais 0, l'empreinte « aucun programme » de ce qui se traduit à part.
fn nomme(h: u64) -> bool {
    #[cfg(test)]
    if let Some(oui) = TEST_LISTE.with_borrow(|l| l.as_ref().map(|l| l.contains(&h))) {
        return oui && h != 0;
    }
    h != 0 && liste().binary_search(&h).is_ok()
}

/// Le niveau de la règle pour le programme que ce fil traduit : 1 s'il est dans la liste, 0 sinon et hors de toute traduction.
pub(in crate::emit) fn niveau() -> u32 {
    u32::from(nomme(super::current_hash()))
}

/// Ce que la liste ajoute à la clé du programme `h` : l'empreinte de toutes les sources du traducteur, nos ajouts compris.
/// La clé commune les en ôte (`crate::texte_de_cle`) : sans cela, une règle corrigée laisserait servir l'ancienne traduction.
/// `None` : la clé d'avant.
pub(super) fn part_de_cle(h: u64) -> Option<[u64; 4]> {
    static SOURCES: OnceLock<[u64; 4]> = OnceLock::new();
    let sert = nomme(h) && super::super::zero_sur_partout() == 0 && super::super::legacy_rapide();
    sert.then(|| {
        *SOURCES.get_or_init(|| {
            let mut b = blake3::Hasher::new();
            for source in crate::sources() {
                b.update(&(source.len() as u64).to_le_bytes());
                b.update(source.as_bytes());
            }
            let b = b.finalize();
            std::array::from_fn(|i| u64::from_le_bytes(b.as_bytes()[8 * i..8 * i + 8].try_into().expect("8 octets")))
        })
    })
}

/// La ligne du journal ; `None` : réglage absent.
pub fn dit() -> Option<String> {
    let v = valeur()?;
    if matches!(v.trim(), "" | "0") {
        return None;
    }
    Some(match liste().len() {
        0 => format!("LARP_HNH_ZERO_PROGRAMMES={v} : liste refusée (fichier absent, ou empreinte mal écrite), rien ne change"),
        n => format!("LARP_HNH_ZERO_PROGRAMMES : 0 fois n'importe quoi = 0, comme sur la console, dans {n} programmes"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::{HostShader, TEST_ZERO_SUR, emit, lower, zero_sur};
    use super::super::{NO_RULES, enter_hash, hash, rules_for};
    use super::*;
    use crate::native::{ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource};
    use crate::{Container, io, ir, resource, structure, with_translation_setting};

    fn avec<T>(l: &[u64], f: impl FnOnce() -> T) -> T {
        TEST_LISTE.with_borrow_mut(|x| *x = Some(l.to_vec()));
        let r = f();
        TEST_LISTE.with_borrow_mut(|x| *x = None);
        r
    }

    #[test]
    fn coupe_par_defaut() {
        for v in [None, Some(""), Some("0"), Some("oui"), Some("2"), Some("11"), Some("@"), Some("@rien/du/tout")] {
            assert!(lire(v).is_empty(), "{v:?}");
        }
        assert_eq!(lire(Some(" 1 ")).len(), PROUVES.len(), "un programme deux fois dans la liste");
        for &h in PROUVES {
            let _la = enter_hash(h);
            assert_eq!((niveau(), zero_sur(), part_de_cle(h)), (0, 0, None), "{h:016x}");
        }
    }

    #[test]
    fn une_liste_est_prise_entiere_ou_pas_du_tout() {
        let deux = [0x0199_9631_eaaf_e981, 0x9ddb_461c_e8e9_ba9b];
        let ecrite = "\u{feff}# peau\r\n01999631eaafe981 # TL_PS_SKIN\r\n\r\n9ddb461ce8e9ba9b,9DDB461CE8E9BA9B;\r\n";
        assert_eq!(lire(Some(ecrite)), deux);
        assert_eq!(lire(Some("9ddb461ce8e9ba9b, 01999631eaafe981")), deux);
        for faute in ["9ddb461ce8e9ba9", "+ddb461ce8e9ba9b", "9ddb461ce8e9ba9b=1", "0000000000000000", "*"] {
            assert!(lire(Some(&format!("01999631eaafe981,{faute}"))).is_empty(), "{faute}");
        }
        let fichier = std::env::temp_dir().join(format!("hnh-zero-programmes-{}.txt", std::process::id()));
        std::fs::write(&fichier, ecrite).unwrap();
        let lue = lire(Some(&format!("@{}", fichier.display())));
        std::fs::remove_file(&fichier).unwrap();
        assert_eq!(lue, deux);
    }

    /// Le plus petit conteneur que le traducteur sait ouvrir : aucun morceau.
    fn conteneur(marque: u8) -> Vec<u8> {
        let mut c = b"DXBC".to_vec();
        c.extend([marque; 16]);
        for mot in [1u32, 32, 0] {
            c.extend(mot.to_le_bytes());
        }
        c
    }

    #[test]
    fn seule_la_cle_des_programmes_nommes_change() {
        let (a, b) = (conteneur(1), conteneur(2));
        let h = hash(&Container::parse(&a).unwrap());
        let cles = || (rules_for(&a), rules_for(&b));
        assert_eq!(cles(), (NO_RULES, NO_RULES));
        avec(&[h], || {
            assert_ne!(cles().0, NO_RULES);
            assert_eq!(cles(), (rules_for(&a), NO_RULES));
            // Hors de la traduction d'un programme nommé, rien ne change : ni le texte de la clé commune, ni les autres.
            assert_eq!(zero_sur(), 0);
            assert_eq!(crate::texte_de_cle("// HNH* : ajout\n"), None);
            for (autre, dit) in [(h, 1), (h ^ 1, 0)] {
                let _la = enter_hash(autre);
                assert_eq!(zero_sur(), dit);
                assert_eq!(crate::texte_de_cle("// HNH* : ajout\n"), None);
            }
            // La règle générale est allumée : la traduction est la sienne, sa clé aussi.
            for niveau in [1, 2] {
                let _la = enter_hash(h);
                TEST_ZERO_SUR.set(Some(niveau));
                let dit = (zero_sur(), cles());
                TEST_ZERO_SUR.set(None);
                assert_eq!(dit, (niveau, (NO_RULES, NO_RULES)));
            }
        });
        avec(&[0], || assert_eq!((niveau(), part_de_cle(0)), (0, None)));
    }

    const VIDE: Container<'static> = Container { digest: [0; 16], version: (0, 0), size: 0, parts: Vec::new(), raw: &[] };

    /// Deux constantes du jeu multipliées par `v_mul_legacy_f32` ; le produit va en mémoire.
    fn traduire() -> HostShader {
        let mots = [
            0xBE85_0380u32, // s_mov_b32 s5, 0
            0xF408_0202,    // s_load_dwordx4 s[8:11], s[4:5], 0
            125 << 25,
            0x7E02_0200, // v_mov_b32 v1, s0
            0x7E04_0201, // v_mov_b32 v2, s1
            0x0E00_0501, // v_mul_legacy_f32 v0, v1, v2
            0xE070_0000, // buffer_store_dword v0, off, s[8:11], 0
            0x8002_0000,
            0xBF81_0000, // s_endpgm
        ];
        let place = |root, sgprs, user_data, slot| RootParam {
            root,
            table_offset_dwords: 0,
            sgprs,
            base_register: 0,
            user_data,
            slot,
        };
        let n = NativeProgram {
            stage: HwStage::Cs,
            wave64: true,
            vgprs: 16,
            layout: vec![place(RootType::Constants, 4, 0, 0), place(RootType::Table, 1, 4, 1)],
            used: vec![UsedResource {
                kind: ResourceType::Uav,
                root: RootType::Table,
                table_offset_dwords: 0,
                lower_bound: 0,
                stride: 0,
                dwords: 4,
                user_data: 4,
                slot: 1,
            }],
            io: StageIo::Cs(ComputeIo { rsrc2: 5 << 1, threads: [64, 1, 1] }),
            code: mots.iter().flat_map(|m| m.to_le_bytes()).collect(),
        };
        let p = ir::build(&n.code, n.wave64, n.vgprs).expect("IR");
        let st = structure::structure(&p).expect("structure");
        let res = resource::track(&p, &n.layout, n.stage, Some(&st)).expect("resources");
        let io = io::raise(&p, &n).expect("IO");
        with_translation_setting(&lower::TEST_HOST_WAVE32, Some(true), || emit(&VIDE, &n, &p, &st, &io, &res).expect("emit"))
    }

    #[test]
    fn un_programme_nomme_a_la_traduction_de_la_regle_generale_et_les_autres_la_leur() {
        let h = hash(&VIDE);
        let avant = traduire();
        TEST_ZERO_SUR.set(Some(1));
        let regle = traduire();
        TEST_ZERO_SUR.set(None);
        assert_ne!(avant.dxil, regle.dxil, "cet essai doit faire une différence");
        assert_eq!(avec(&[h], traduire), regle);
        assert_eq!(avec(&[h ^ 1], traduire), avant);
        assert_eq!(avec(&[], traduire), avant);
    }
}
