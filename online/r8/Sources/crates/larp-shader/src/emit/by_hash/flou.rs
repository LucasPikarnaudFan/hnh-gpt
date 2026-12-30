// HNH* : fichier entièrement ajouté (`LARP_HNH_FLOU_PROPRE`).
//! `LARP_HNH_FLOU_PROPRE` (coupé par défaut) : des bords propres devant une vitre qui floute ce qui est derrière elle.
//!
//! `1` prend deux pièces ; une liste à virgules (`bord`, `repli`) n'en prend que certaines, pour les essais. Un seul mot
//! inconnu et rien n'est pris.
//!
//! - `bord`, l'escalier : 559fb027c6d5b1db, CS_AlphaTransmissionDenoise, lisse la vitre avant DLSS : à chaque point de
//!   verre, la moyenne et l'écart de ses 3 x 3 voisins, puis le résultat de l'image d'avant ramené dans cet écart. Il
//!   compte les voisins sans regarder s'ils sont du verre. Au bord d'un objet, la moyenne prend donc la couleur de l'objet,
//!   l'écart devient immense, et le point garde la couleur qu'il avait quand l'objet le couvrait : le bord reste collé aux
//!   points du rendu au lieu de suivre le décalage de la caméra, et DLSS n'a plus de quoi le lisser. Ici, un voisin ne
//!   compte que s'il est du verre, par le masque et le test du jeu. Le point lui-même compte toujours. Loin des bords du
//!   verre, et hors du verre, rien ne change au bit près. Prix : au plus 8 lectures d'un masque par point de verre.
//! - `repli`, la frange nette et ses points brillants : 164 programmes PS_AlphaTransmission suivent la lumière déviée par le
//!   verre. Quand elle tombe sur un objet de devant, ils reprennent le point tout droit, mais avec la distance du verre
//!   lui-même : le flou, qui grandit avec la distance derrière la vitre, tombe à zéro et la ville paraît nette le long de
//!   l'objet. Ici, ce repli prend la distance du ciel : le flou est celui de la vitre, comme chez ses voisins. Un mot par
//!   programme, sans prix.
//!
//! Hors de `crate::SWITCHES` exprès, comme `super::rayons` : la règle d'un programme est déjà dans sa part de la clé des
//! traductions gardées (`super::rules_for`).

use super::Code;

const NOM: &str = "LARP_HNH_FLOU_PROPRE";

/// Ce que le réglage allume.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pieces {
    bord: bool,
    repli: bool,
}

fn lire(valeur: Option<&str>) -> Pieces {
    let v = valeur.unwrap_or("").trim();
    if v == "1" {
        return Pieces { bord: true, repli: true };
    }
    let mut p = Pieces::default();
    for mot in v.split(',') {
        match mot.trim() {
            "bord" => p.bord = true,
            "repli" => p.repli = true,
            _ => return Pieces::default(),
        }
    }
    p
}

pub(super) fn pieces() -> Pieces {
    static LUES: std::sync::OnceLock<Pieces> = std::sync::OnceLock::new();
    *LUES.get_or_init(|| lire(std::env::var("LARP_HNH_FLOU_PROPRE").ok().as_deref()))
}

/// La ligne du journal ; `None` : réglage absent.
pub fn dit() -> Option<String> {
    dire(&std::env::var("LARP_HNH_FLOU_PROPRE").ok()?)
}

fn dire(v: &str) -> Option<String> {
    if matches!(v.trim(), "" | "0") {
        return None;
    }
    let p = lire(Some(v));
    if p == Pieces::default() {
        return Some(format!("{NOM}={v} : refusé (1, ou une liste de bord, repli), rien ne change"));
    }
    let mot = |oui: bool| if oui { "oui" } else { "non" };
    Some(format!("hnh flou propre v1 ({NOM}) bord={} repli={}", mot(p.bord), mot(p.repli)))
}

/// Les règles des pièces demandées pour le programme de cette clé.
pub(super) fn regles(len: usize, fnv: u64, demandees: impl Fn() -> Pieces) -> impl Iterator<Item = &'static Code> {
    let du_programme = move |r: &&Code| r.len == len && r.fnv == fnv;
    let p = if BORD.iter().chain(REPLI).any(|r| du_programme(&r)) { demandees() } else { Pieces::default() };
    let bord = BORD.iter().filter(move |_| p.bord);
    bord.chain(REPLI.iter().filter(move |_| p.repli)).filter(du_programme)
}

const LISSE: (usize, u64) = (2240, 0xd85e_13db_dd47_6de0); // 559fb027c6d5b1db

const fn morceau(from: usize, to: usize, words: &'static [u32]) -> Code {
    Code { len: LISSE.0, fnv: LISSE.1, from, to, words, every_host: true }
}

const COMPTEUR: u32 = 0x812E_812E; // s_add_i32 s46, s46, 1
const COLONNE: u32 = 0x4A22_002E; // v_add_nc_u32 v17, s46, v0

/// Le test d'un voisin de la ligne `vy` (colonne v17), à la place du seul test des bords de l'image : s[8:9] garde EXEC,
/// comme avant, et v18 est écrit par la lecture de couleur qui suit. s7 et s2 : dernière colonne, dernière ligne.
const fn voisin(vy: u32) -> [u32; 8] {
    [
        0xBE88_047E,             // s_mov_b64 s[8:9], exec
        0x7DAC_2207,             // v_cmpx_ge_u32 exec, s7, v17
        0x7DAC_0002 | (vy << 9), // v_cmpx_ge_u32 exec, s2, vy
        0xF000_110A,             // image_load v18, [v17, vy], s[28:35] dmask:0x1 : le masque du verre
        0x0007_1211,
        vy,
        0xBF8C_3F70, // s_waitcnt vmcnt(0)
        0x7C2A_2480, // v_cmpx_lg_f32 exec, 0, v18
    ]
}

const DESSUS: [u32; 8] = voisin(12);
const MILIEU: [u32; 8] = voisin(1);
const DESSOUS: [u32; 8] = voisin(15);

/// La boucle du jeu est écrite deux fois à la suite : colonnes de gauche et de droite, puis colonne du point. Le masque est
/// encore dans s[28:35], sauf s28 et s29 (« la ligne est dans l'image », refait à chaque voisin ici) et s30, le compteur, qui
/// passe dans s46, libre. Dans la colonne du point, la ligne du point garde le code du jeu : elle compte toujours.
const BORD: &[Code] = &[
    morceau(0x174, 0x178, &[0xBEAE_03C1]), // s_mov_b32 s46, -1
    morceau(0x194, 0x1a0, &[]),            // s[2:3] et s[28:29], les lignes hors de l'image : s2 et le masque restent
    morceau(0x1b4, 0x1bc, &[COMPTEUR, COLONNE]),
    morceau(0x1bc, 0x1e0, &DESSUS),
    morceau(0x26c, 0x28c, &MILIEU),
    morceau(0x314, 0x338, &DESSOUS),
    morceau(0x3c4, 0x3cc, &[COMPTEUR, 0xBF06_822E]), // s_cmp_eq_u32 s46, 2
    morceau(0x3d0, 0x3d4, &[COLONNE]),
    morceau(0x3d4, 0x3f8, &DESSUS),
    morceau(0x534, 0x558, &DESSOUS),
];

/// Le repli d'un verre : à `at`, le jeu y met la profondeur du rayon (`v_mov_b32 registre, v4`), lue une seule fois
/// ensuite, par le calcul du flou. Zéro est la profondeur du ciel.
const fn verre(len: usize, fnv: u64, at: usize, registre: u32) -> Code {
    let words: &'static [u32] = match registre {
        31 => &[0x7E3E_0280],
        33 => &[0x7E42_0280],
        34 => &[0x7E44_0280],
        35 => &[0x7E46_0280],
        36 => &[0x7E48_0280],
        _ => panic!("un registre sans son mot"),
    };
    Code { len, fnv, from: at, to: at + 4, words, every_host: true }
}

const REPLI: &[Code] = include!("flou_verres.rs");

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const TOUTES: Pieces = Pieces { bord: true, repli: true };

    fn textes(mots: &[u32]) -> Vec<String> {
        let mut octets: Vec<u8> = mots.iter().flat_map(|m| m.to_le_bytes()).collect();
        octets.extend(0xBF81_0000u32.to_le_bytes()); // s_endpgm : le décodeur s'arrête là
        let lues = crate::gfx10::decode(&octets).unwrap();
        lues[..lues.len() - 1].iter().map(|i| i.text(true)).collect()
    }

    #[test]
    fn coupe_par_defaut_et_une_liste_est_prise_entiere_ou_pas_du_tout() {
        for v in [None, Some(""), Some("0"), Some("2"), Some("oui"), Some("bord,"), Some("bord,rien"), Some("Bord"), Some("1,bord")] {
            assert_eq!(lire(v), Pieces::default(), "{v:?}");
        }
        assert_eq!((lire(Some(" 1 ")), lire(Some("repli, bord"))), (TOUTES, TOUTES));
        assert_eq!(lire(Some("bord")), Pieces { bord: true, repli: false });
        assert_eq!((dire(""), dire(" 0 ")), (None, None));
        assert!(dire("rien").unwrap().contains("refusé"));
        assert_eq!(dire("repli").unwrap(), "hnh flou propre v1 (LARP_HNH_FLOU_PROPRE) bord=non repli=oui");
    }

    /// Coupées, aucune règle. Allumées, celles de leurs seuls programmes : dans leur place, sans se toucher, ni toucher une
    /// règle de la base.
    #[test]
    fn chaque_piece_ne_touche_que_ses_programmes() {
        let nb = |r: &Code, bord, repli| regles(r.len, r.fnv, || Pieces { bord, repli }).count();
        assert!(BORD.iter().all(|r| (nb(r, false, true), nb(r, true, false)) == (0, BORD.len())));
        assert!(REPLI.iter().all(|r| (nb(r, true, false), nb(r, false, true), nb(r, true, true)) == (0, 1, 1)));
        assert_eq!(REPLI.iter().map(|r| (r.len, r.fnv)).collect::<HashSet<_>>().len(), 164);
        for r in [&BORD[0]].into_iter().chain(REPLI) {
            let mut pris = vec![false; r.len];
            for r in super::super::code_rules_with(r.len, r.fnv, || true).chain(regles(r.len, r.fnv, || TOUTES)) {
                assert!(r.from.is_multiple_of(4) && r.to.is_multiple_of(4) && r.to <= r.len);
                assert!(r.from + 4 * r.words.len() <= r.to && !pris[r.from..r.to].contains(&true), "{:#x}", r.from);
                pris[r.from..r.to].fill(true);
            }
        }
        // Un autre programme ne lit même pas le réglage.
        assert_eq!(regles(LISSE.0, LISSE.1 ^ 1, || panic!("lu")).count(), 0);
    }

    #[test]
    fn les_mots_sont_les_instructions_dites() {
        for (mots, vy) in [(DESSUS, "v12"), (MILIEU, "v1"), (DESSOUS, "v15")] {
            assert_eq!(
                textes(&mots),
                [
                    "s_mov_b64 s[8:9], exec".to_owned(),
                    "v_cmpx_ge_u32 exec, s7, v17".to_owned(),
                    format!("v_cmpx_ge_u32 exec, s2, {vy}"),
                    format!("image_load v18, [v17,{vy}], s[28:35] dim:SQ_RSRC_IMG_2D unorm"),
                    "s_waitcnt vmcnt(0)".to_owned(),
                    "v_cmpx_lg_f32 exec, 0, v18".to_owned(),
                ]
            );
        }
        let autres = |i: usize| textes(BORD[i].words);
        assert_eq!(autres(0), ["s_mov_b32 s46, -1"]);
        assert_eq!(autres(2), ["s_add_i32 s46, s46, 1", "v_add_nc_u32 v17, s46, v0"]);
        assert_eq!(autres(6), ["s_add_i32 s46, s46, 1", "s_cmp_eq_u32 s46, 2"]);
        assert_eq!(autres(7), ["v_add_nc_u32 v17, s46, v0"]);
        for registre in [31, 33, 34, 35, 36] {
            assert_eq!(textes(verre(4, 0, 0, registre).words), [format!("v_mov_b32 v{registre}, 0")]);
        }
    }
}
