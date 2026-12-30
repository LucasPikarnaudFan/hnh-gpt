//! HNH, 29 déc. 2026 : l'essai calme (`LARP_HNH_ESSAIS=calme:a,b,c`, coupé par défaut) : plusieurs réglages mesurés à la fois
//! pendant que le joueur joue, sans qu'il le sente.
//!
//! L'alternance d'avant changeait tout toutes les 2 s : dans la partie du 29 décembre (02h09), 246 des 333 images de plus de
//! 65 ms étaient les siennes. Ici chaque réglage a sa propre suite de fenêtres éteint, allumé, de 8 à 20 s ([`FENETRES_S`]),
//! tirée au hasard au départ et écrite au journal. Deux changements ne tombent jamais ensemble ([`ECART_US`]) : une gêne n'a
//! qu'un coupable. Le temps qui compte est celui passé dans le monde. `essai/lire_essais.py` lit le fichier.
//!
//! N'y vont que des réglages qui changent sans rien coûter ([`LIBRES`]) : un atomique lu, aucun objet refait, aucun sommeil
//! déplacé. Tout autre est refusé, et le journal dit pourquoi ([`trier`]).
//!
//! Le signe d'une gêne ([`Calme::regarder`]), pour les trois images qui suivent un changement, si les huit d'avant étaient
//! calmes : deux images longues ; ou une seule, deux fois sur les trois derniers changements du même réglage dans le même
//! sens. Sans cette seconde règle, rien ne se voyait : `sommeil` faisait UNE image longue 95 fois sur 100 en s'éteignant, et
//! deux 1 fois sur 100. Le réglage coupable reste éteint pour le reste de la partie. Un second coupable, et tout l'essai
//! s'arrête : un seul peut être un hasard, le jeu a ses propres à-coups. Rejoué sur trois vraies parties où aucun de ces
//! réglages n'existait, 200 suites chacune, cinq réglages, 20 minutes : un réglage coupé pour rien dans 2 à 16 % des
//! suites, tout l'essai dans 2 % au plus.

use super::{Essai, VEULENT_LA_GENERATION, noms};

/// Ceux dont le code a été relu pour cela, ou dont les changements n'ont pas fait d'images longues dans une vraie partie
/// (`renforts`, 28 déc. 13h44). `reunies` attend encore la vraie carte : le 29 déc. à 14h58, aucun de ses essais n'y a réuni
/// deux appels. Pas dans une partie du joueur avant que l'un d'eux l'ait fait (essai 7b de la relecture). `devant` : son fil
/// s'arrête après la bouchée en cours (0,2 ms), et la passe d'après fait tout elle-même.
pub(super) const LIBRES: u32 = 1 << Essai::Renforts as u32
    | 1 << Essai::Attendue as u32
    | 1 << Essai::Remplis as u32
    | 1 << Essai::Tailles as u32
    | 1 << Essai::Reunies as u32
    | 1 << Essai::Balayage as u32
    | 1 << Essai::Devant as u32
    | 1 << Essai::Ouvertes as u32;

/// Ceux qui touchent au sommeil du jeu ou à Reflex : jamais ici. Le 29 déc. (02h09), `sommeil` a fait perdre une image
/// entière, 35 ms, à presque chaque passage d'allumé à éteint : 352 en une partie, 61 % du centième d'images le plus lent.
const SOMMEIL: u32 = VEULENT_LA_GENERATION;

/// Ce qu'on demande, trié : les groupes que l'essai calme peut prendre, et ce que le journal dit de chacun des autres. Un
/// groupe va entier d'un côté ou de l'autre.
pub(super) fn trier(demandes: Vec<u32>) -> (Vec<u32>, Vec<String>) {
    let (libres, autres): (Vec<u32>, Vec<u32>) = demandes.into_iter().partition(|g| g & !LIBRES == 0);
    let refus = autres.into_iter().map(|g| {
        let pourquoi = if g & SOMMEIL != 0 {
            "touche au sommeil du jeu ou à Reflex : une image entière perdue à presque chaque changement"
        } else {
            "ses changements se sentiraient, ou personne n'a relu ce qu'ils font"
        };
        format!("`{}` refusé, {pourquoi}", noms(g))
    });
    (libres, refus.collect())
}

/// Une fenêtre dure de tant à tant de secondes (`LARP_HNH_ESSAIS_S=<de>-<à>` pour en changer).
const FENETRES_S: (f64, f64) = (8.0, 20.0);
/// Entre deux changements, au moins.
const ECART_US: u64 = 1_000_000;
/// Un arrêt du jeu ne compte pas pour plus de temps que cela.
const IMAGE_US: u64 = 1_000_000;
/// Les suites sont tirées pour ce temps passé dans le monde (une demi-milliseconde au départ) ; après, plus rien ne change.
const TIRE_US: u64 = 12 * 3_600 * 1_000_000;
/// Ce que le journal en écrit.
const DIT_US: u64 = 3_600 * 1_000_000;

/// La médiane de tant d'images dit ce qui est long.
const AVANT: usize = 32;
/// Images calmes juste avant un changement, sans quoi il n'accuse personne.
const CALMES: usize = 8;
/// Images regardées après un changement.
const VUES: u8 = 3;
/// Une image longue : plus de 9/5 de la médiane, et tant de microsecondes de plus.
const PLUS_US: u32 = 15_000;

fn longue(duree: u32, mediane: u32) -> bool {
    u64::from(duree) * 5 > u64::from(mediane) * 9 && duree > mediane.saturating_add(PLUS_US)
}

/// Un nombre au hasard (splitmix64).
fn hasard(graine: &mut u64) -> u64 {
    *graine = graine.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *graine;
    z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}

/// Les changements de `n` réglages, dans l'ordre : quand (microsecondes passées dans le monde), et lequel. Tous partent
/// éteints. Deux changements trop proches : le second attend, et sa fenêtre s'allonge d'autant.
fn tirer(mut graine: u64, n: usize, (de, a): (u64, u64), jusque: u64) -> Vec<(u64, u8)> {
    let mut entre = |de: u64, a: u64| de + hasard(&mut graine) % (a - de + 1);
    let mut prochains: Vec<u64> = (0..n).map(|_| entre(0, a)).collect();
    let mut suite = Vec::new();
    let mut avant = 0;
    while let Some((qui, &quand)) = prochains.iter().enumerate().min_by_key(|p| p.1) {
        let quand = quand.max(avant + ECART_US);
        if quand >= jusque {
            break;
        }
        suite.push((quand, qui as u8));
        avant = quand;
        prochains[qui] = quand + entre(de, a);
    }
    suite
}

/// Les fenêtres que dit `texte` (« 8-20 »), en microsecondes ; aucune s'il ne se lit pas.
fn fenetres(texte: &str) -> Option<(u64, u64)> {
    let (de, a) = texte.trim().split_once('-')?;
    let (de, a) = (de.trim().parse::<f64>().ok()?, a.trim().parse::<f64>().ok()?);
    (de >= 4.0 && a >= 1.5 * de && a <= 120.0).then_some(((de * 1e6) as u64, (a * 1e6) as u64))
}

/// Un signe de gêne : les réglages à couper, et pourquoi.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Gene {
    pub(super) quels: u32,
    pub(super) pourquoi: String,
}

/// Un changement dont les images suivantes sont regardées.
#[derive(Debug)]
struct Guet {
    qui: usize,
    allume: bool,
    mediane: u32,
    vues: u8,
    longues: u8,
    /// La plus longue des images vues.
    pire: u32,
}

#[derive(Debug)]
pub(super) struct Calme {
    /// Les réglages essayés, par groupe qui va ensemble.
    groupes: Vec<u32>,
    graine: u64,
    fenetres_us: (u64, u64),
    suite: Vec<(u64, u8)>,
    /// Le prochain changement de la suite.
    rang: usize,
    faits: u64,
    allumes: u32,
    /// Temps passé dans le monde, et celui du dernier changement.
    monde_us: u64,
    dernier_us: u64,
    /// Le début de l'image en cours, si elle a commencé dans le monde.
    debut: Option<u64>,
    /// Images de suite hors du monde.
    dehors: u32,
    durees: [u32; AVANT],
    comptees: usize,
    guet: Option<Guet>,
    /// Par réglage et par sens (éteint, allumé) : ses trois derniers changements, un bit chacun, 1 si une image longue a suivi.
    passe: Vec<[u8; 2]>,
    coupables: u32,
    arrete: bool,
    gene: Option<Gene>,
}

impl Calme {
    pub(super) fn neuf(groupes: &[u32], graine: u64, demandees: Option<&str>) -> Self {
        let voulues = demandees.map(fenetres);
        if let Some(None) = voulues {
            tracing::info!("essais (HNH, calme) : LARP_HNH_ESSAIS_S se dit ici « 8-20 » (4 s au moins) ; de 8 à 20 s");
        }
        let fenetres_us = voulues.flatten().unwrap_or(((FENETRES_S.0 * 1e6) as u64, (FENETRES_S.1 * 1e6) as u64));
        Self {
            groupes: groupes.to_vec(),
            graine,
            fenetres_us,
            suite: tirer(graine, groupes.len(), fenetres_us, TIRE_US),
            rang: 0,
            faits: 0,
            allumes: 0,
            monde_us: 0,
            dernier_us: 0,
            debut: None,
            dehors: 0,
            durees: [0; AVANT],
            comptees: 0,
            guet: None,
            passe: vec![[0; 2]; groupes.len()],
            coupables: 0,
            arrete: false,
            gene: None,
        }
    }

    /// Ce que dure une fenêtre en moyenne, en secondes.
    pub(super) fn moyenne_s(&self) -> f64 {
        (self.fenetres_us.0 + self.fenetres_us.1) as f64 / 2e6
    }

    /// Au journal, une fois, au départ : tout le tirage, de quoi refaire la suite sans le fichier.
    pub(super) fn dire(&self) {
        tracing::info!(
            graine = format!("{:#x}", self.graine),
            fenetres_s = format!("{:.0}-{:.0}", self.fenetres_us.0 as f64 / 1e6, self.fenetres_us.1 as f64 / 1e6),
            "essais (HNH, calme) : {} réglages, chacun sa suite au hasard ; tous partent éteints, le temps est celui passé dans le monde",
            self.groupes.len()
        );
        for (qui, &g) in self.groupes.iter().enumerate() {
            tracing::info!("essais (HNH, calme) : `{}` change à (s) :{}", noms(g), self.quand(qui, DIT_US));
        }
    }

    /// Les instants où le réglage `qui` change, en secondes, jusqu'à `jusque`.
    fn quand(&self, qui: usize, jusque: u64) -> String {
        use std::fmt::Write;
        let siens = self.suite.iter().take_while(|c| c.0 < jusque).filter(|c| usize::from(c.1) == qui);
        siens.fold(String::new(), |mut texte, c| {
            let _ = write!(texte, " {:.1}", c.0 as f64 / 1e6);
            texte
        })
    }

    /// Changements faits.
    pub(super) fn faits(&self) -> u64 {
        self.faits
    }

    /// Ce qu'il faut couper, une fois.
    pub(super) fn gene(&mut self) -> Option<Gene> {
        self.gene.take()
    }

    /// Une image hors du monde commence : l'essai attend. Rend ce qui était allumé.
    pub(super) fn dehors(&mut self) -> u32 {
        self.debut = None;
        self.guet = None;
        self.dehors += 1;
        // (le jeu qui rattrape un retard ne présente qu'une image légère : le monde est le même après)
        if self.dehors > 1 {
            self.comptees = 0;
        }
        self.allumes
    }

    /// Une image du monde commence à `t` : les réglages à allumer pour elle.
    pub(super) fn image(&mut self, t: u64, coupes: u32) -> u32 {
        self.dehors = 0;
        if let Some(debut) = self.debut.replace(t) {
            let duree = u32::try_from(t.saturating_sub(debut)).unwrap_or(u32::MAX);
            self.monde_us += u64::from(duree).min(IMAGE_US);
            self.regarder(duree);
            self.durees[self.comptees % AVANT] = duree;
            self.comptees += 1;
        }
        if self.arrete {
            return 0;
        }
        if let Some(&(quand, qui)) = self.suite.get(self.rang)
            && quand.max(self.dernier_us + ECART_US) <= self.monde_us
        {
            self.rang += 1;
            let siens = self.groupes[usize::from(qui)];
            if siens & (coupes | self.coupables) == 0 {
                self.allumes ^= siens;
                self.dernier_us = self.monde_us;
                self.faits += 1;
                let allume = self.allumes & siens != 0;
                self.guet = self.calme_avant().map(|mediane| Guet { qui: qui.into(), allume, mediane, vues: 0, longues: 0, pire: 0 });
            }
        }
        self.allumes & !(coupes | self.coupables)
    }

    /// La médiane des dernières images, si les toutes dernières étaient calmes.
    fn calme_avant(&self) -> Option<u32> {
        if self.comptees < AVANT {
            return None;
        }
        let mut triees = self.durees;
        triees.sort_unstable();
        let mediane = triees[AVANT / 2];
        let calme = (1..=CALMES).all(|k| !longue(self.durees[(self.comptees - k) % AVANT], mediane));
        calme.then_some(mediane)
    }

    /// Une image du monde vient de durer `duree` : un changement l'a-t-il allongée ?
    fn regarder(&mut self, duree: u32) {
        let Some(guet) = &mut self.guet else { return };
        guet.vues += 1;
        guet.longues += u8::from(longue(duree, guet.mediane));
        guet.pire = guet.pire.max(duree);
        if guet.longues < 2 && guet.vues < VUES {
            return;
        }
        let Some(guet) = self.guet.take() else { return };
        let passe = &mut self.passe[guet.qui][usize::from(guet.allume)];
        *passe = (*passe << 1 | u8::from(guet.longues != 0)) & 0b111;
        let signe = if guet.longues >= 2 {
            "deux images longues juste après un de ses changements"
        } else if passe.count_ones() >= 2 {
            "une image longue juste après deux de ses trois derniers changements"
        } else {
            return;
        };
        let siens = self.groupes[guet.qui];
        // Le second : ce n'est plus un hasard.
        self.arrete = self.coupables != 0;
        self.coupables |= siens;
        let (quels, suite) = if self.arrete {
            (self.groupes.iter().fold(0, |r, g| r | g), "un autre avant lui : tout l'essai s'arrête")
        } else {
            (siens, "il reste éteint, les autres continuent")
        };
        self.gene = Some(Gene {
            quels,
            pourquoi: format!(
                "essai calme, `{}` en {} après {:.0} s dans le monde : {signe} (images de {:.1} ms avant, {:.1} ms la plus longue après) ; {suite}",
                noms(siens),
                if guet.allume { "s'allumant" } else { "s'éteignant" },
                self.monde_us as f64 / 1e6,
                f64::from(guet.mediane) / 1e3,
                f64::from(guet.pire) / 1e3,
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;
    const FENETRES: (u64, u64) = (8 * S, 20 * S);

    /// Fait passer des images de `duree(numero, changement depuis)` jusqu'à `secondes` ; rend ce qui était allumé à chacune.
    fn passer(c: &mut Calme, t: &mut u64, secondes: u64, mut duree: impl FnMut(u32, u32) -> u64) -> Vec<u32> {
        let fin = *t + secondes * S;
        let (mut vus, mut avant, mut coupes) = (Vec::new(), c.allumes, 0);
        while *t < fin {
            let allumes = c.image(*t, coupes);
            if let Some(gene) = c.gene() {
                coupes |= gene.quels;
            }
            vus.push(allumes & !coupes);
            *t += duree(allumes, allumes ^ avant);
            avant = allumes;
        }
        vus
    }

    /// Chaque fenêtre dure de 8 à 20 s, à l'attente près ; jamais deux changements à moins d'une seconde ; chacun est
    /// allumé la moitié du temps, et deux réglages ne vont pas ensemble.
    #[test]
    fn calme_tire_des_fenetres_de_8_a_20_s() {
        for (graine, n) in [(1, 1), (2, 3), (3, 5), (4, 8), (5, 5), (6, 5)] {
            let suite = tirer(graine, n, FENETRES, TIRE_US);
            assert!(suite.windows(2).all(|p| p[1].0 >= p[0].0 + ECART_US), "graine {graine}");
            let siens: Vec<Vec<u64>> =
                (0..n).map(|k| suite.iter().filter(|c| usize::from(c.1) == k).map(|c| c.0).collect()).collect();
            for (k, dates) in siens.iter().enumerate() {
                assert!(dates[0] <= FENETRES.1 + n as u64 * ECART_US && dates.len() > 600, "graine {graine}, {k}");
                for p in dates.windows(2) {
                    let d = p[1] - p[0];
                    assert!((FENETRES.0..=FENETRES.1 + n as u64 * ECART_US).contains(&d), "graine {graine}, {k} : {d}");
                }
                assert!(TIRE_US - dates[dates.len() - 1] < 40 * S, "jusqu'au bout");
            }
            // L'état de chacun, seconde par seconde.
            let signe = |k: usize, t: u64| if siens[k].partition_point(|&d| d <= t) % 2 == 1 { 1 } else { -1 };
            let secondes = TIRE_US / S;
            for i in 0..n {
                let part = (0..secondes).map(|t| signe(i, t * S)).sum::<i64>().abs();
                assert!(part * 100 < secondes as i64 * 8, "graine {graine}, {i} : pas la moitié du temps ({part})");
                for j in 0..i {
                    let lien = (0..secondes).map(|t| signe(i, t * S) * signe(j, t * S)).sum::<i64>().abs();
                    assert!(lien * 100 < secondes as i64 * 12, "graine {graine}, {i} et {j} vont ensemble ({lien})");
                }
            }
        }
        assert_eq!(tirer(7, 5, FENETRES, TIRE_US), tirer(7, 5, FENETRES, TIRE_US), "la graine redonne la suite");
        assert_ne!(tirer(7, 5, FENETRES, TIRE_US), tirer(8, 5, FENETRES, TIRE_US));
    }

    #[test]
    fn calme_lit_ses_fenetres() {
        assert_eq!((fenetres("8-20"), fenetres(" 4.5 - 10 ")), (Some(FENETRES), Some((4_500_000, 10 * S))));
        for mauvais in ["2", "", "8", "3-10", "8-9", "20-8", "a-b", "10-200"] {
            assert_eq!(fenetres(mauvais), None, "{mauvais}");
        }
        assert_eq!(Calme::neuf(&[1], 1, None).fenetres_us, FENETRES);
        assert_eq!(Calme::neuf(&[1], 1, Some("2")).fenetres_us, FENETRES, "l'ancienne valeur du launcher ne compte pas");
        assert_eq!(Calme::neuf(&[1], 1, Some("5-12")).fenetres_us, (5 * S, 12 * S));
    }

    /// Un groupe à la fois, à la date tirée, comptée dans le monde seulement ; après une sortie, l'essai reprend où il en était.
    #[test]
    fn calme_suit_sa_suite_dans_le_monde() {
        let groupes = [0b11, 0b100, 0b1000];
        let mut c = Calme::neuf(&groupes, 11, None);
        let suite = c.suite.clone();
        let mut t = 5 * S;
        let vus = passer(&mut c, &mut t, 300, |_, _| 20_000);
        let mut attendu = 0;
        let mut prochain = suite.iter().peekable();
        for (k, vu) in vus.iter().enumerate() {
            if prochain.next_if(|p| p.0 <= k as u64 * 20_000).is_some() {
                attendu ^= groupes[usize::from(suite[suite.len() - prochain.len() - 1].1)];
            }
            assert_eq!(*vu, attendu, "image {k}");
        }
        assert_eq!(c.faits(), suite.iter().filter(|p| p.0 < 300 * S).count() as u64);
        // Une minute de menu : rien ne bouge, et le temps ne compte pas.
        let (monde, etat, faits) = (c.monde_us, c.allumes, c.faits());
        for k in 0..600 {
            assert_eq!(c.dehors(), etat);
            t += 100_000 + k;
        }
        assert_eq!((c.image(t, 0), c.monde_us, c.faits()), (etat, monde, faits));
        assert!(c.gene().is_none());
    }

    /// Quarante minutes, des images longues au hasard (une sur 300, comme en jeu), un réglage qui gagne 1 ms : aucune gêne.
    #[test]
    fn calme_ne_s_arrete_pas_pour_rien() {
        let mut c = Calme::neuf(&[0b1, 0b10, 0b100], 21, None);
        let (mut t, mut graine, mut longues) = (0, 3, 0);
        passer(&mut c, &mut t, 2_400, |allumes, _| {
            let h = hasard(&mut graine);
            let longue = h % 300 == 0;
            longues += u32::from(longue);
            30_000 - u64::from(allumes & 1) * 1_000 + if longue { 40_000 } else { (h >> 20) % 6_000 }
        });
        assert!(longues > 150);
        assert_eq!((c.coupables, c.arrete), (0, false));
        assert!(c.faits() > 400);
    }

    /// Deux images longues après un changement : ce réglage-là s'éteint pour de bon, les autres continuent.
    #[test]
    fn calme_coupe_celui_qui_gene() {
        let groupes = [0b1, 0b10, 0b100];
        let mut c = Calme::neuf(&groupes, 31, None);
        let mut t = 0;
        let mut depuis = u32::MAX;
        let vus = passer(&mut c, &mut t, 1_200, |_, change| {
            depuis = if change & 0b10 != 0 { 0 } else { depuis.saturating_add(1) };
            if depuis < 2 { 70_000 } else { 30_000 }
        });
        assert_eq!((c.coupables, c.arrete), (0b10, false));
        let premier = vus.iter().position(|v| v & 0b10 != 0).unwrap();
        let allume = vus.iter().filter(|v| *v & 0b10 != 0).count();
        assert!(allume <= 3 && vus[premier + 3..].iter().all(|v| v & 0b10 == 0), "allumé {allume} images");
        assert!([0b1, 0b100].iter().all(|b| vus[vus.len() / 2..].iter().any(|v| v & b != 0)), "les autres vont toujours");
    }

    /// `sommeil` du 29 décembre : une seule image longue, chaque fois qu'il s'éteint. Vu au deuxième changement dans ce sens.
    #[test]
    fn calme_voit_une_seule_image_longue_a_chaque_fois() {
        let mut c = Calme::neuf(&[0b1, 0b10], 41, None);
        let (mut t, mut eteint) = (0, 0);
        let mut suivante = false;
        passer(&mut c, &mut t, 1_200, |allumes, change| {
            // (la seconde image après le changement, comme en jeu)
            let longue = std::mem::replace(&mut suivante, change & 0b1 != 0 && allumes & 0b1 == 0);
            eteint += u32::from(suivante);
            if longue { 68_000 } else { 34_000 }
        });
        assert_eq!((c.coupables, c.arrete, eteint), (0b1, false, 2));
    }

    /// Deux coupables : plus rien n'est essayé, tout est éteint.
    #[test]
    fn calme_s_arrete_au_second_coupable() {
        let mut c = Calme::neuf(&[0b1, 0b10, 0b100], 51, None);
        let mut t = 0;
        let mut depuis = u32::MAX;
        let vus = passer(&mut c, &mut t, 1_200, |_, change| {
            depuis = if change & 0b11 != 0 { 0 } else { depuis.saturating_add(1) };
            if depuis < 2 { 70_000 } else { 30_000 }
        });
        assert!(c.arrete && c.coupables == 0b11);
        assert!(vus[vus.len() / 2..].iter().all(|v| *v == 0));
        let faits = c.faits();
        passer(&mut c, &mut t, 100, |_, _| 30_000);
        assert_eq!(c.faits(), faits);
    }

    /// Pendant un à-coup déjà commencé, un changement n'accuse personne.
    #[test]
    fn calme_n_accuse_pas_pendant_un_a_coup() {
        let mut c = Calme::neuf(&[0b1], 61, None);
        let quand = c.suite[0].0;
        let mut t = 0;
        while c.monde_us < quand - 100_000 {
            c.image(t, 0);
            t += 30_000;
        }
        for _ in 0..8 {
            c.image(t, 0);
            t += 80_000;
        }
        assert_eq!((c.faits(), c.guet.is_none(), c.gene()), (1, true, None));
    }
}
