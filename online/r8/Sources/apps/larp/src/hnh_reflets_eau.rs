//! HNH : les reflets de l'eau tracés à pleine finesse avec tous les réglages de lumière (`LARP_HNH_REFLETS_TUILES=1`).
//!
//! Le jeu les trace à demi-finesse sur « low », « medium » (la console) et « high », et entiers sur « ultra » seulement. Le
//! 29 déc. 2026, une minute et demie après être passé d'une finesse à l'autre (`water reflections: temporal resolve
//! traced=(984, 552)`), le joueur a vu dans une piscine, en tournant vite la caméra, un reflet dans un carreau de 8×8 sur
//! quatre et rien entre eux. La cause exacte n'est pas prouvée ; toutes ses parties d'avant étaient à pleine finesse.
//!
//! Les trois sortes de reflets (surfaces pleines, transparentes, eau) ont chacune leur mot dans la table des qualités, et le
//! jeu en tire séparément la taille de leurs textures (title+0x1eeaa56 à +0x1eeab67) ; la table qu'elles partagent prend la
//! plus grande des trois (+0x1eeabe2 et la suite). Seule l'eau change donc de taille ici.

use super::gi_ultra::{BUILD, SIZE, TABLE};

/// Une ligne de la table, et ses mots « à demi-finesse » : surfaces pleines, transparentes, eau.
const LIGNE: usize = SIZE / 4;
const MOTS: [usize; 3] = [0x20, 0x24, 0x28];
const EAU: usize = MOTS[2];

/// Le joueur, ou le banc, l'a demandé. Sans ce réglage, rien d'ici n'est ni lu ni écrit.
fn demande() -> bool {
    std::env::var("LARP_HNH_REFLETS_TUILES").is_ok_and(|v| v.trim() == "1")
}

/// Met l'eau à pleine finesse dans les quatre lignes (low, medium, high, ultra), et rend combien ont changé. Leurs douze mots
/// sont comparés avant qu'un seul change ; sinon la table reste entière, et l'erreur dit la place du premier mot inattendu.
/// La ligne « ultra » peut être celle du jeu ou la « très allégée » de `gi_ultra`, posée juste avant.
fn entiere(table: &mut [u8; SIZE]) -> Result<usize, usize> {
    let mot = |t: &[u8; SIZE], a: usize| u32::from_le_bytes([t[a], t[a + 1], t[a + 2], t[a + 3]]);
    for ligne in 0..4 {
        let debut = ligne * LIGNE;
        let demie = if ligne < 3 { 1 } else { mot(table, debut + MOTS[0]).min(1) };
        if let Some(a) = MOTS.map(|m| debut + m).into_iter().find(|&a| mot(table, a) != demie) {
            return Err(a);
        }
    }
    let mut changees = 0;
    for ligne in 0..4 {
        let a = ligne * LIGNE + EAU;
        changees += usize::from(mot(table, a) != 0);
        table[a..a + 4].fill(0);
    }
    Ok(changees)
}

/// Pose [`entiere`] dans le programme `blake3_hex`, chargé à `base` sur `taille` octets. Au moindre doute, rien ne change et
/// l'erreur dit pourquoi.
///
/// # Safety
/// Si `blake3_hex` est [`BUILD`], les `taille` octets à `base` sont ce programme, et il ne tourne pas encore.
pub(super) unsafe fn poser(blake3_hex: &str, base: usize, taille: usize) -> Result<usize, String> {
    let table = TABLE as usize;
    if blake3_hex != BUILD {
        return Err("cette version du jeu n'est pas connue".into());
    }
    if table + SIZE > taille {
        return Err(format!("la table des qualites ({table:#x}) depasse le programme ({taille:#x} octets)"));
    }
    // SAFETY: la table est dans le programme (comparé ci-dessus), que rien d'autre ne lit ni n'écrit encore.
    let avant = unsafe { std::ptr::read_unaligned((base + table) as *const [u8; SIZE]) };
    let mut apres = avant;
    let changees =
        entiere(&mut apres).map_err(|a| format!("la table des qualites a une autre valeur a title+{:#x}", table + a))?;
    // SAFETY: la même table ; `patch` la compare une dernière fois, et rend sa protection à la page.
    unsafe { larp_loader::patch(base + table, &avant, &apres) }.map_err(|e| e.to_string())?;
    Ok(changees)
}

/// Au départ du jeu : la réparation si elle est demandée, et ce qu'elle est devenue dans le journal.
///
/// # Safety
/// Comme [`poser`].
pub(super) unsafe fn installer(blake3_hex: &str, base: usize, taille: usize) {
    if !demande() {
        return;
    }
    // SAFETY: la promesse de l'appelant.
    match unsafe { poser(blake3_hex, base, taille) } {
        Ok(n) => tracing::info!("hnh reflets eau v1 (LARP_HNH_REFLETS_TUILES) pose : eau a pleine finesse, {n} lignes sur 4 changees"),
        Err(e) => tracing::warn!("hnh reflets eau v1 (LARP_HNH_REFLETS_TUILES) refuse : {e}. La table du jeu reste entiere."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les douze mots du jeu, lus dans son programme : low, medium, high à demi-finesse, ultra entière.
    const JEU: [(usize, u32); 12] = [
        (0x020, 1),
        (0x024, 1),
        (0x028, 1),
        (0x120, 1),
        (0x124, 1),
        (0x128, 1),
        (0x220, 1),
        (0x224, 1),
        (0x228, 1),
        (0x320, 0),
        (0x324, 0),
        (0x328, 0),
    ];

    /// La table du jeu, ou avec la ligne « ultra » très allégée ; du bruit partout ailleurs.
    fn table(bruit: &mut u64, ultra_demie: bool) -> [u8; SIZE] {
        let mut t = [0; SIZE];
        for octet in &mut t {
            *bruit = bruit.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *octet = (*bruit >> 56) as u8;
        }
        for (a, v) in JEU {
            let v = if a >= 0x300 { u32::from(ultra_demie) } else { v };
            t[a..a + 4].copy_from_slice(&v.to_le_bytes());
        }
        t
    }

    /// Les quatre mots de l'eau passent à zéro ; pas un autre octet ne bouge, ni ceux des autres reflets.
    #[test]
    fn hnh_seule_l_eau_change_de_finesse() {
        let mut bruit = 20261229;
        for tour in 0..2000 {
            let ultra_demie = tour % 2 == 1;
            let origine = table(&mut bruit, ultra_demie);
            let mut t = origine;
            assert_eq!(entiere(&mut t), Ok(if ultra_demie { 4 } else { 3 }));
            for a in 0..SIZE {
                let eau = [0x028, 0x128, 0x228, 0x328].iter().any(|&e| (e..e + 4).contains(&a));
                assert_eq!(t[a], if eau { 0 } else { origine[a] }, "{a:#x}");
            }
            // Une seconde fois : la table n'est plus celle du jeu, rien ne bouge.
            let posee = t;
            assert_eq!(entiere(&mut t), Err(0x028));
            assert_eq!(t, posee);
        }
    }

    /// Un seul bit de travers dans un seul des douze mots : la table reste entière, et l'erreur est dans la bonne ligne.
    #[test]
    fn hnh_une_table_inattendue_reste_entiere() {
        let mut bruit = 7;
        for ultra_demie in [false, true] {
            for (a, _) in JEU {
                for bit in 0..32 {
                    let mut t = table(&mut bruit, ultra_demie);
                    t[a + bit / 8] ^= 1 << (bit % 8);
                    let avant = t;
                    let ou = entiere(&mut t).unwrap_err();
                    assert_eq!(ou / LIGNE, a / LIGNE, "{a:#x} bit {bit} : {ou:#x}");
                    assert!(ou == a || a == 0x320, "{a:#x} bit {bit} : {ou:#x}");
                    assert_eq!(t, avant);
                }
            }
        }
    }

    /// Dans la mémoire d'un programme : la table posée, ses voisines intactes, et rien de lu quand la version ou la taille
    /// n'est pas la bonne (l'adresse est alors fausse exprès).
    #[test]
    fn hnh_la_table_se_pose_dans_le_programme_ou_pas_du_tout() {
        assert_eq!((TABLE, SIZE, LIGNE), (0x06b4_d760, 0x400, 0x100));
        let (place, taille) = (TABLE as usize, TABLE as usize + SIZE);
        for ultra_demie in [false, true] {
            let mut bruit = 99;
            let origine = table(&mut bruit, ultra_demie);
            let mut memoire = vec![0x5a_u8; 3 * SIZE];
            memoire[SIZE..2 * SIZE].copy_from_slice(&origine);
            let depart = memoire.clone();
            let base = (memoire.as_mut_ptr() as usize + SIZE).wrapping_sub(place);
            // SAFETY: refusé avant toute lecture ; puis `base + place` est la table du milieu de `memoire`, à nous seuls.
            unsafe {
                assert!(poser("0000", 0, taille).unwrap_err().contains("version"));
                assert!(poser(BUILD, 0, taille - 1).unwrap_err().contains("depasse"));
                assert!(poser(BUILD, 0, 0).unwrap_err().contains("depasse"));
                assert_eq!(memoire, depart);
                assert_eq!(poser(BUILD, base, taille), Ok(if ultra_demie { 4 } else { 3 }));
            }
            let mut attendue = origine;
            entiere(&mut attendue).unwrap();
            assert_ne!(attendue, origine);
            assert_eq!(memoire[SIZE..2 * SIZE], attendue);
            assert_eq!((&memoire[..SIZE], &memoire[2 * SIZE..]), (&depart[..SIZE], &depart[2 * SIZE..]));
            let posee = memoire.clone();
            // SAFETY: comme ci-dessus.
            let encore = unsafe { poser(BUILD, base, taille) }.unwrap_err();
            assert!(encore.contains("0x6b4d788"), "{encore}");
            assert_eq!(memoire, posee);
        }
    }

    /// Après chacune des lignes « ultra » allégées du menu, posées juste avant, la table est encore reconnue : l'eau est
    /// entière, et les deux autres reflets gardent le choix du joueur.
    #[test]
    fn hnh_se_pose_apres_les_lignes_ultra_allegees() {
        use super::super::gi_ultra::{self, Ligne};
        for (choix, demie) in [(Ligne::Allegee, 0_u32), (Ligne::TresAllegee, 1)] {
            let mut t = table(&mut 5, false);
            for (a, v) in [(0x00, 8), (0x04, 1), (0x0c, 0x4080_0000), (0x2c, 16), (0x30, 16), (0x38, 16), (0xf0, 32_u32)] {
                t[0x300 + a..0x304 + a].copy_from_slice(&v.to_le_bytes());
            }
            let mut memoire = t.to_vec();
            let taille = TABLE as usize + SIZE;
            let base = (memoire.as_mut_ptr() as usize).wrapping_sub(TABLE as usize);
            // SAFETY: `base + TABLE` est `memoire`, à nous seuls.
            unsafe {
                assert_eq!(gi_ultra::poser(choix, BUILD, base, taille), Ok(()));
                assert_eq!(poser(BUILD, base, taille), Ok(if demie == 1 { 4 } else { 3 }));
            }
            let lu = |a: usize| u32::from_le_bytes(memoire[a..a + 4].try_into().unwrap());
            assert_eq!([lu(0x320), lu(0x324), lu(0x328)], [demie, demie, 0], "{choix:?}");
            assert_eq!([lu(0x220), lu(0x224), lu(0x228)], [1, 1, 0], "{choix:?}");
        }
    }
}
