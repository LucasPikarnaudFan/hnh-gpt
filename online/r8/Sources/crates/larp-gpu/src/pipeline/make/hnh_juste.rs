//! HNH 1.17, 31 déc. 2026 : un PC où seule la mémoire vive est courte.
//!
//! Au chargement, un programme déjà dessiné n'est gardé prêt que s'il reste 2 Gio de mémoire vive ET de réserve de Windows
//! ([`PRELOAD_DRAWN_FLOOR_BYTES`]). Le jeu, Windows et 16 Go laissent souvent moins : un ami avait 9 494 programmes prêts sur
//! son disque, 36 dessinés ont été relus, puis le jeu lui en a redemandé 925, à deux fils : treize images tenues, 27 secondes.
//!
//! `LARP_HNH_MEMOIRE_JUSTE=1` (coupé d'office) sépare les deux mémoires. Sans réserve, une allocation est refusée : son seuil ne
//! baisse pas, il monte ([`RESERVE_SURE`]). Sans mémoire vive, Windows range des pages : plus lent, jamais refusé. Donc, tant que la
//! réserve est sûre :
//! - au chargement, les programmes déjà dessinés passent jusqu'à [`VIVE_BASSE`], et pas plus de [`EN_PLUS`] : la base n'a que deux
//!   ouvriers quand la mémoire est courte, et l'écran de chargement attend la fin de la file ([`admet`]) ;
//! - ceux que ce PC a lui-même dessinés passent avant ceux de la liste livrée ([`les_miens_d_abord`]) : si le temps ou la mémoire
//!   finit, ce sont les autres qui restent sur le disque ;
//! - à l'arrivée, [`RELIRE`] fils relisent ce qui est prêt sur le disque, au lieu d'un ou deux ([`renforts`]). Ce qui reste à
//!   fabriquer garde le compte d'origine : c'est la fabrication qui prend la mémoire, pas la relecture.

use super::*;

/// La réserve de Windows qu'il faut : la moitié de plus que la règle d'origine.
const RESERVE_SURE: u64 = 3 << 30;
/// La mémoire vive qu'il faut au chargement : la moitié de la règle d'origine.
const VIVE_BASSE: u64 = 1 << 30;
/// Ce que le chargement peut durer de plus.
const EN_PLUS: Duration = Duration::from_secs(45);
/// La mémoire vive qu'il faut à l'arrivée : quatre relectures à la fois en prennent moins de 400 Mio (chez l'hôte, 0,7 Go pour
/// huit).
const VIVE_RELIRE: u64 = 512 << 20;
const RELIRE: usize = 4;

pub(super) fn demande() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LARP_HNH_MEMOIRE_JUSTE").is_some_and(|v| v == "1"))
}

/// Un programme déjà dessiné que la règle d'origine refuse peut être gardé prêt. `mesure` : la réserve libre, puis la mémoire
/// vive libre ; `marge` : ce qu'il faut de plus pour reprendre après une pause.
pub(super) fn admet(tier: u8, mesure: Option<(u64, u64)>, marge: u64) -> bool {
    // Le temps se compte depuis le premier refus évité.
    static DEBUT: OnceLock<Instant> = OnceLock::new();
    demande() && assez(tier, mesure, marge) && DEBUT.get_or_init(Instant::now).elapsed() < EN_PLUS
}

fn assez(tier: u8, mesure: Option<(u64, u64)>, marge: u64) -> bool {
    tier == TIER_DRAWN && mesure.is_some_and(|(reserve, vive)| reserve >= RESERVE_SURE + marge && vive >= VIVE_BASSE + marge)
}

/// L'ordre de la file : les calculs, que la base prend toujours les premiers et que rien ne freine, puis ce que ce PC a dessiné,
/// puis le reste. `est` : un calcul, et déjà dessiné ici. L'ordre du jeu est gardé dans chaque part.
pub(super) fn les_miens_d_abord<T>(liste: &mut [T], est: impl Fn(&T) -> (bool, bool)) {
    liste.sort_by_cached_key(|creation| match est(creation) {
        (true, _) => 0,
        (false, true) => 1,
        (false, false) => 2,
    });
}

/// Les fils d'une arrivée. `base` : ceux de la règle d'origine ; `prets` : combien des `manquent` sont prêts sur le disque.
pub(super) fn renforts(
    demande: bool,
    base: usize,
    au_plus: usize,
    mesure: Option<(u64, u64)>,
    prets: usize,
    manquent: usize,
) -> usize {
    let relire = demande
        && prets * 4 >= manquent * 3
        && mesure.is_some_and(|(reserve, vive)| reserve >= RESERVE_SURE && vive >= VIVE_RELIRE);
    if relire { base.max(RELIRE.min(au_plus)) } else { base }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::cell::Cell;

    const GIB: u64 = 1 << 30;
    const MIB: u64 = 1 << 20;
    const CONNUS: usize = 6_800;

    /// Le chargement d'un PC à court de mémoire : [`CONNUS`] programmes déjà dessinés, prêts sur le disque. Chacun gardé prend
    /// 118 Kio aux deux mémoires (chez l'hôte : 0,75 Go pour 6 690) et 26 ms (53 ms de fil, deux ouvriers). Rend le rang de ceux
    /// qui sont gardés prêts, ce qui reste de mémoire vive, et la durée.
    fn chargement(juste: bool, reserve: u64, vive: u64) -> (Vec<usize>, u64, Duration) {
        let checks = PreloadChecks::new();
        let reste = Cell::new((reserve, vive));
        let duree = Cell::new(Duration::ZERO);
        let gardes = (0..CONNUS)
            .filter(|_| {
                let garde = checks.allows_or(
                    TIER_DRAWN,
                    PRELOAD_DRAWN_FLOOR_BYTES,
                    || Some(reste.get()),
                    |mesure, marge| juste && assez(TIER_DRAWN, mesure, marge) && duree.get() < EN_PLUS,
                );
                if garde {
                    let (r, v) = reste.get();
                    reste.set((r - (118 << 10), v - (118 << 10)));
                    duree.set(duree.get() + Duration::from_millis(26));
                }
                garde
            })
            .collect();
        (gardes, reste.get().1, duree.get())
    }

    /// Le défaut du bilan : à peine 2 Gio de mémoire vive au début, la réserve va bien.
    #[test]
    fn le_pc_de_l_ami_garde_ce_qu_il_dessine_souvent() {
        let (reserve, vive) = (5 * GIB, 2 * GIB + MIB);
        assert_eq!(chargement(false, reserve, vive).0.len(), 32, "la 1.16.1 en relit 32, puis passe tout le reste");
        let (gardes, reste, duree) = chargement(true, reserve, vive);
        assert!(gardes.len() > 1_600, "{}", gardes.len());
        assert!(reste >= GIB);
        assert!(duree < EN_PLUS + Duration::from_secs(1), "{duree:?}");
        // Mille créations de ce PC, éparpillées dans la liste : toutes passent, au lieu d'une sur quatre.
        let mien = |creation: &usize| creation % 7 == 3;
        let mut liste: Vec<usize> = (0..CONNUS).collect();
        let miens = liste.iter().filter(|c| mien(c)).count();
        let relus = |liste: &[usize]| gardes.iter().filter(|&&rang| mien(&liste[rang])).count();
        assert!(relus(&liste) * 3 < miens);
        les_miens_d_abord(&mut liste, |c| (false, mien(c)));
        assert_eq!(relus(&liste), miens);
        assert!(liste[..miens].is_sorted() && liste[miens..].is_sorted(), "l'ordre du jeu est gardé dans chaque part");
        // Les calculs restent devant : la base les prend les premiers, et le temps ne se compte qu'après eux.
        les_miens_d_abord(&mut liste, |c| (c % 5 == 0, mien(c)));
        let calculs = liste.iter().take_while(|&&c| c % 5 == 0).count();
        assert_eq!(calculs, CONNUS / 5);
        assert!(liste[calculs..].iter().take_while(|&&c| mien(&c)).count() > 700);
    }

    const ENFANT: &str = "HNH_ESSAI_JUSTE";

    /// Le vrai chemin du chargement ([`PreloadChecks::allows`]), l'interrupteur lu dans l'environnement. Seul, il ne fait rien.
    #[test]
    fn l_enfant_qui_charge() {
        if std::env::var_os(ENFANT).is_none() {
            return;
        }
        let checks = PreloadChecks::new();
        let court = || Some((5 * GIB, 3 * GIB / 2));
        let passent = (0..CONNUS).filter(|_| checks.allows(TIER_DRAWN, PRELOAD_DRAWN_FLOOR_BYTES, court)).count();
        println!("passent={passent}");
    }

    #[test]
    fn l_interrupteur_agit_sur_le_vrai_chargement() {
        let passent = |valeur: Option<&str>| {
            let mut enfant = std::process::Command::new(std::env::current_exe().unwrap());
            enfant.args(["pipeline::make::hnh_juste::essais::l_enfant_qui_charge", "--exact", "--nocapture"]).env(ENFANT, "1");
            enfant.env_remove("LARP_HNH_MEMOIRE_JUSTE");
            if let Some(valeur) = valeur {
                enfant.env("LARP_HNH_MEMOIRE_JUSTE", valeur);
            }
            let sortie = String::from_utf8(enfant.output().unwrap().stdout).unwrap();
            let (_, reste) = sortie.split_once("passent=").expect(&sortie);
            reste.split_whitespace().next().unwrap().parse::<usize>().unwrap()
        };
        assert_eq!(passent(None), 0, "la 1.16.1");
        assert_eq!(passent(Some("0")), 0);
        assert_eq!(passent(Some("1")), CONNUS);
    }

    #[test]
    fn la_reserve_garde_un_seuil_et_la_memoire_vive_aussi() {
        // La réserve trop courte : comme avant, même avec l'interrupteur.
        assert!(chargement(true, 5 * GIB / 2, 3 * GIB / 2).0.is_empty());
        // La mémoire vive finit : tout s'arrête un peu au-dessous de 1 Gio, pas plus bas.
        let (gardes, reste, _) = chargement(true, 8 * GIB, GIB + 100 * MIB);
        assert!((800..1_000).contains(&gardes.len()), "{}", gardes.len());
        assert!(reste >= GIB - 4 * MIB, "{}", reste / MIB);
        // Au large, l'interrupteur ne change rien : tout passe par la règle d'origine.
        assert_eq!(chargement(true, 20 * GIB, 12 * GIB), chargement(false, 20 * GIB, 12 * GIB));
        assert!(!assez(TIER_DRAWN, None, 0));
        // Les programmes jamais dessinés gardent leur seuil.
        assert!(!assez(TIER_NO_DEPTH_SHADOW, Some((8 * GIB, 3 * GIB / 2)), 0));
        assert!(assez(TIER_DRAWN, Some((8 * GIB, 3 * GIB / 2)), 0));
        // Éteint, rien n'est admis en plus.
        assert!(!admet(TIER_DRAWN, Some((64 * GIB, 64 * GIB)), 0));
    }

    #[test]
    fn quatre_fils_relisent_ce_qui_est_pret() {
        let court = Some((5 * GIB, 900 * MIB));
        assert_eq!(renforts(false, 1, 12, court, 768, 768), 1, "la 1.16.1");
        assert_eq!(renforts(true, 1, 12, court, 768, 768), 4);
        // Plus d'un quart est à fabriquer, la réserve ou la mémoire vive manque : comme avant.
        assert_eq!(renforts(true, 2, 12, court, 500, 768), 2);
        assert_eq!(renforts(true, 2, 12, Some((5 * GIB / 2, 900 * MIB)), 768, 768), 2);
        assert_eq!(renforts(true, 1, 12, Some((5 * GIB, 300 * MIB)), 768, 768), 1);
        assert_eq!(renforts(true, 1, 12, None, 768, 768), 1);
        // Jamais plus que le processeur n'en porte, jamais moins que la règle d'origine.
        assert_eq!(renforts(true, 2, 3, court, 768, 768), 3);
        assert_eq!(renforts(true, 12, 12, Some((20 * GIB, 12 * GIB)), 768, 768), 12);
    }
}
