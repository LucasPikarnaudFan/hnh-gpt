// HNH* : fichier entièrement ajouté (`LARP_HNH_SORTIES`).
//! `LARP_HNH_SORTIES` (coupé par défaut) : des programmes de la console retrouvent la sortie anticipée que notre traduction
//! leur avait ôtée.
//!
//! Un calcul de la console range 64 fils dans une vague, nos cartes 32. Quand le programme fait parler les 64 fils entre
//! eux, le traducteur retient souvent sa forme sans sauts (`ir::without_skips`, `deep`) : tout s'exécute, donc les deux
//! moitiés peuvent se rejoindre, mais « ce carreau n'a rien à faire, on s'arrête » a disparu avec les sauts. La base donne
//! déjà à 104 programmes une règle qui garde les sauts ([`Rule`]) ; ceux d'ici n'en avaient pas.
//!
//! - `888af37a584acf98`, CS_GenerateShadowMasksHairOnly_SampleHairScreenSpace (ombres sur les cheveux, 8 x 8 points par
//!   vague). La console lit le genre du carreau et s'arrête à la 21e instruction s'il n'a pas de cheveux (0x78, 0x7c), puis
//!   si aucune lampe ne l'atteint (0xd0), puis hors de l'image (0x114). Sans règle, un carreau sans cheveux exécute 1 405
//!   instructions et 15 lectures d'images par point, et n'écrit rien. [`Rule::LanePairs`] : chaque fil porte deux voies de la
//!   console, les sorties sont celles de la vague entière, aucune attente ; c'est déjà la forme de sa variante en damier
//!   (47608b6c13152cd1).
//!
//! `1` : la liste [`PROUVES`]. Autre chose : une liste `empreinte:forme` à virgules, pour les essais hors du jeu et les
//! bancs (formes : `paires`, `vague`, `vague-faite`, `console`, `moities`) ; une seule faute dans la liste et rien n'est
//! pris. Si le traducteur refuse la forme demandée, il continue comme sans règle.
//!
//! Hors de `crate::SWITCHES` exprès : le réglage ne touche que ces programmes, et la règle de chacun est déjà dans sa part de
//! la clé des traductions gardées (`super::rules_for`). L'allumer n'en refait qu'une, pas tout le cache.

use super::Rule;

/// Les programmes dont l'ancienne et la nouvelle traduction écrivent les mêmes mots (équipe « sans nom », 29 déc. 2026).
const PROUVES: [(u64, Rule); 1] = [(0x888a_f37a_584a_cf98, Rule::LanePairs)];

fn lire(valeur: Option<&str>) -> Vec<(u64, Rule)> {
    let v = valeur.unwrap_or("").trim();
    if v == "1" {
        return PROUVES.to_vec();
    }
    if v.is_empty() || v.len() > 4096 {
        return Vec::new();
    }
    let une = |x: &str| {
        let (h, forme) = x.trim().split_once(':')?;
        if h.len() != 16 || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let regle = match forme {
            "paires" => Rule::LanePairs,
            "vague" => Rule::WaveWide,
            "vague-faite" => Rule::WaveWideMade,
            "console" => Rule::ConsoleBranches,
            "moities" => Rule::LocalWaves,
            _ => return None,
        };
        Some((u64::from_str_radix(h, 16).ok()?, regle))
    };
    v.split(',').map(une).collect::<Option<Vec<_>>>().unwrap_or_default()
}

fn dans(l: &[(u64, Rule)], h: u64) -> Option<Rule> {
    l.iter().find(|x| x.0 == h).map(|x| x.1)
}

/// La règle que le réglage donne au programme `h` ; `None` : celle de la base, s'il en a une.
pub(super) fn regle(h: u64) -> Option<Rule> {
    static LISTE: std::sync::OnceLock<Vec<(u64, Rule)>> = std::sync::OnceLock::new();
    dans(LISTE.get_or_init(|| lire(std::env::var("LARP_HNH_SORTIES").ok().as_deref())), h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupe_par_defaut_et_pour_ces_seuls_programmes() {
        const CHEVEUX: u64 = 0x888a_f37a_584a_cf98;
        for v in [None, Some(""), Some("0"), Some("oui"), Some("2"), Some("11"), Some("888af37a584acf98"), Some(":paires")] {
            assert!(lire(v).is_empty(), "{v:?}");
        }
        assert_eq!(lire(Some(" 1 ")), PROUVES.to_vec());
        assert_eq!(dans(&lire(Some("1")), CHEVEUX), Some(Rule::LanePairs));
        // Une règle de la base ne doit pas se retrouver cachée par la nôtre.
        for (h, _) in super::super::WHOLE {
            assert_eq!(dans(&PROUVES, *h), None, "la base a maintenant sa propre règle pour {h:016x}");
        }
        // Coupé, ces programmes n'ont que ce que la base leur donne.
        for (h, _) in PROUVES {
            assert_eq!(super::super::rule_of(h), None, "{h:016x}");
        }
    }

    #[test]
    fn une_liste_d_essai_est_prise_entiere_ou_pas_du_tout() {
        let l = lire(Some("888af37a584acf98:vague, b1eb5db361c10621:paires"));
        assert_eq!(l, [(0x888a_f37a_584a_cf98, Rule::WaveWide), (0xb1eb_5db3_61c1_0621, Rule::LanePairs)]);
        for v in ["888af37a584acf98:vague,", "888af37a584acf98:vague,b1eb:paires", "888af37a584acf98:rien", "+88af37a584acf98:vague"] {
            assert!(lire(Some(v)).is_empty(), "{v}");
        }
    }
}
