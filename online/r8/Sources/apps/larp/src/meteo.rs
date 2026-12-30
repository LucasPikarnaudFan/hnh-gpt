//! HNH : le temps change plus souvent (`hnh_weather`, `LARP_HNH_METEO`), et il pleut plus ou moins (`hnh_rain`,
//! `LARP_HNH_PLUIE`). Deux pourcentages : 100, comme le jeu ; 200, deux fois plus.
//!
//! Le jeu ne tire pas son temps au sort. Il suit un programme écrit d'avance : chaque saison est une liste de journées,
//! chaque journée est découpée en moments, chacun a son temps, et le début d'un moment sert de fondu depuis le temps
//! d'avant. À chaque image, il regarde la date et l'heure de son horloge, trouve le moment, et écrit trois valeurs : le
//! temps qui part, celui qui arrive, et où en est le fondu. Lu dans une partie, le 29 déc. 2026 : 379 temps sur 52 jours.
//!
//! Ici, ce programme est lu plus loin que l'horloge. Une « avance » grandit, et les trois valeurs sont récrites juste
//! après le jeu, avant que la suite de l'image les lise. Rien d'autre ne change : ni l'heure, ni la date, ni les décalages
//! que la sauvegarde garde, ni les tables. Aucun temps n'est inventé : ce sont ceux de la saison, dans leur ordre, qui
//! tiennent moins longtemps ([`Allure`]). Pour la pluie, les temps mouillés tiennent plus longtemps et les autres moins,
//! ou l'inverse : le programme entier dure autant, et le temps change aussi souvent. Un temps peut alors tenir plus
//! longtemps qu'à l'origine : l'avance diminue, et peut passer sous zéro.
//!
//! Le jeu garde la main. Un temps imposé (mission, cinématique, menu de mods) reste le sien, et rien n'est écrit tant qu'il
//! dure. Quand il le rend, il recale lui-même son programme sur ce temps : l'avance repart de zéro, donc de ce qu'on voit.
//! Dans une mission qui a choisi son temps, l'avance ne grandit plus. Et si ce que le jeu vient d'écrire n'est pas ce que
//! nous lisons dans son programme, rien n'est écrit non plus.
//!
//! Le menu de mods (F4) est chargé dans ce même programme. Il demande ces deux pourcentages par une variable de ce
//! programme, et lit ce qu'ils valent dans une autre ([`menu`]).
//!
//! À 100 % et 100 %, rien du jeu n'est lu ni écrit ici.
//!
//! L'ambiance de l'image (`hnh_ambiance`, `larp_gpu::hnh_couleurs`) suit le temps qu'on voit : un [`Lecteur`] le lui dit, après
//! tout ce qui précède. Il n'écrit rien, et ne lit rien tant qu'elle est coupée.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use larp_game::hooks::WeatherGlobals;
use larp_gpu::hnh_couleurs::{self, BRUME, COUVERT, FAMILLES, ORAGE, PLUIE, SOLEIL, Temps};
use larp_hle::native_actions::joaat;

use crate::rain::{
    FIRST_CYCLE_TYPE, INTERP, NEXT_TYPE_IDX, PREV_TYPE_IDX, TYPE_KIND, TYPE_STRIDE, WEATHER_TYPE_COUNT, WEATHER_TYPES_PTR,
    mapped, rainy_base,
};

/// 1 : le jeu adoucit ses fondus (départ et arrivée plus lents).
const ADOUCI: usize = 0x0AB4_6520;
/// Les trois valeurs du jeu se suivent : elles se lisent et s'écrivent ensemble.
const _: () = assert!(NEXT_TYPE_IDX == PREV_TYPE_IDX + 4 && INTERP == PREV_TYPE_IDX + 8);

/// Une journée, en secondes.
const JOUR: f64 = 86_400.0;
/// Au-delà, l'horloge n'a pas avancé : on l'a mise à une autre heure.
const SAUT: f64 = 300.0;
/// Le plus grand pas de l'horloge qui compte comme du temps qui passe (une image très longue).
const PAS: f64 = 30.0;
/// Combien d'images de suite le jeu peut écrire autre chose que ce qu'on lit dans son programme.
const ECARTS: u32 = 3;
/// Combien de fois on peut perdre le fil comme ça (chaque fois, le temps saute à celui du jeu) avant de ne plus essayer.
const PERTES: u32 = 5;
/// Jamais plus de fois plus vite que l'horloge du jeu.
const VITESSE: f64 = 240.0;
/// Les secondes du jeu par seconde réelle, avant de les avoir mesurées (cinq secondes réelles la minute).
const RYTHME: f64 = 12.0;
/// Combien de secondes réelles un réglage doit rester le même avant d'être dit au journal : on fait glisser un curseur.
const POSEE: f64 = 2.0;
/// Un temps imposé plus longtemps que ça hors mission (secondes réelles) est dit une fois au journal. Le même délai sépare
/// deux résumés des durées à la même allure.
const LONGTEMPS: f64 = 600.0;
/// Les lignes que le journal reçoit au plus dans une partie.
const LIGNES: u32 = 600;
/// Les images où les tables doivent être restées les mêmes avant d'être lues : le jeu a fini de les charger.
const CALME: u32 = 60;
/// Les images entre deux essais, quand elles ne se lisent pas.
const REESSAI: u32 = 1_800;
/// Le jeu n'a jamais plus de temps que ça.
const TEMPS: u32 = 512;
/// Écrit dans la durée de la transition du jeu, qu'il ne lit pas quand il n'y en a pas. Toutes ses façons de prendre ou de
/// rendre le temps la récrivent : si elle a changé, il l'a fait. Un nombre minuscule et positif.
const TEMOIN: u32 = 0x0D15_EA5E;

/// Un temps ne tient jamais moins que ça, son fondu compris, en secondes réelles…
const COURT: f64 = 45.0;
/// … dont au moins ça pour son fondu : le ciel glisse, il ne saute pas…
const DOUX: f64 = 20.0;
/// … et au plus ça, divisé par l'allure : on voit le temps installé.
const LENT: f64 = 540.0;
/// Jamais plus de fois plus lentement que l'horloge du jeu.
const LENTEUR: f64 = 20.0;
/// La pluie et l'orage ne prennent jamais plus que cette part du temps, sauf si la saison en a déjà plus.
const PLUIE_MAX: f64 = 0.75;

/// Ce que demande le joueur, en % du jeu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Allure {
    /// 200 : le temps change deux fois plus souvent. Jamais moins de 100.
    change: u16,
    /// 200 : deux fois plus de temps sous la pluie ou l'orage.
    pluie: u16,
}

impl Allure {
    /// `None` : comme le jeu ([`larp_hle::settings::hnh_weather`]).
    fn neuve((change, pluie): (u16, u16)) -> Option<Self> {
        ((change, pluie) != (100, 100)).then_some(Self { change: change.max(100), pluie })
    }

    /// Les secondes réelles visées pour un temps qui met `fondu` à arriver, puis tient `tenue`. `poids` : combien de fois
    /// plus longtemps à cause de la pluie ([`Programme::poids`]). Sans lui, jamais plus longtemps qu'à l'origine.
    fn vise(self, fondu: f64, tenue: f64, poids: f64) -> (f64, f64) {
        let naturel = fondu + tenue;
        if naturel <= 0.0 {
            return (0.0, 0.0);
        }
        let fois = f64::from(self.change) / 100.0;
        let total = (naturel * poids / fois).max(COURT.min(naturel));
        let lent = if fois > 1.0 { LENT / fois } else { fondu };
        let doux = (total * fondu / naturel).min(fondu).min(lent).max(DOUX.min(fondu)).min(total);
        let tenue = (total - doux).min(if poids > 1.0 { tenue * LENTEUR } else { tenue });
        (total - tenue, tenue)
    }
}

/// Un moment de la journée : son temps, jusqu'à `fin` (part de la journée).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    fin: f32,
    temps: u32,
}

/// Les trois valeurs du jeu : le temps qui part, celui qui arrive, et la part du fondu déjà faite.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
struct Ciel {
    avant: u32,
    apres: u32,
    fondu: f32,
}

impl Ciel {
    /// Le temps qu'on voit le plus.
    fn domine(self) -> u32 {
        if self.fondu >= 0.5 { self.apres } else { self.avant }
    }

    fn proche(self, autre: Self) -> bool {
        (self.avant, self.apres) == (autre.avant, autre.apres) && (self.fondu - autre.fondu).abs() <= 0.01
    }
}

/// Un temps qui tient, un ou plusieurs moments de suite, en secondes depuis le début du programme.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Passage {
    avant: u32,
    temps: u32,
    debut: f64,
    fin_fondu: f64,
    fin: f64,
    /// Un temps de pluie ou d'orage ([`Programme::mouiller`]).
    mouille: bool,
}

/// Le programme de la saison en cours, recopié des tables du jeu.
#[derive(Debug)]
struct Programme {
    journees: Vec<Vec<Moment>>,
    /// Pour chaque jour, sa journée. Le jeu compte les jours depuis 1970 et recommence au début quand la liste est finie.
    jours: Vec<usize>,
    /// La part d'un moment prise par son fondu.
    fondu: f32,
    adouci: bool,
    passages: Vec<Passage>,
    /// La part du temps que prennent la pluie et l'orage, à l'origine.
    pluie: f64,
}

/// L'heure en part de la journée, avec les opérations du jeu, pour tomber sur le même nombre que lui.
fn heure(h: i32, m: i32, s: i32, ms: i32) -> f32 {
    let minutes = (m as f32).mul_add(1.0 / 60.0, h as f32);
    (minutes + s as f32 * (1.0 / 3_600.0) + ms as f32 * (1.0 / 3_600_000.0)) * (1.0 / 24.0)
}

/// Les jours depuis le 1er janvier 1970 (mois de 1 à 12).
fn jours_depuis_1970(annee: i32, mois: i32, jour: i32) -> i64 {
    // L'année commence en mars : le jour en plus des années bissextiles tombe à la fin.
    let annee = i64::from(annee) - i64::from(mois <= 2);
    let dans = annee.rem_euclid(400);
    let mois = i64::from((mois + 9) % 12);
    let jours = (153 * mois + 2) / 5 + i64::from(jour) - 1;
    annee.div_euclid(400) * 146_097 + dans * 365 + dans / 4 - dans / 100 + jours - 719_468
}

/// Où le jeu lit son programme, en secondes depuis 1970, et les millièmes : son horloge (jour de la semaine, jour, mois de
/// 0 à 11, année, heure, minute, seconde, millième) et ses deux décalages (des jours, et une part de journée). `None` :
/// elle n'est pas encore à l'heure.
fn position(date: [i32; 8], jours: i32, part: f32) -> Option<(i64, i32)> {
    let [_, jour, mois, annee, h, m, s, ms] = date;
    let bonne = (1970..2600).contains(&annee)
        && (0..12).contains(&mois)
        && (1..=31).contains(&jour)
        && (0..24).contains(&h)
        && (0..60).contains(&m)
        && (0..60).contains(&s)
        && (0..1_000).contains(&ms)
        && (-1_000_000..1_000_000).contains(&jours)
        && (-1_000.0..1_000.0).contains(&part);
    bonne.then(|| {
        let jours = jours_depuis_1970(annee, mois + 1, jour) + i64::from(jours);
        let secondes = h * 3_600 + m * 60 + s + (part * 24.0 * 3_600.0) as i32;
        (jours * 86_400 + i64::from(secondes), ms)
    })
}

impl Programme {
    /// `Err` : ce n'est pas un programme que nous savons lire.
    fn neuf(journees: Vec<Vec<Moment>>, jours: Vec<usize>, fondu: f32, adouci: bool) -> Result<Self, &'static str> {
        if jours.is_empty() || jours.iter().any(|&j| journees.get(j).is_none_or(Vec::is_empty)) {
            return Err("un jour sans aucun moment");
        }
        let en_ordre = |moments: &Vec<Moment>| {
            moments.iter().all(|m| (0.0..=1.01).contains(&m.fin)) && moments.windows(2).all(|m| m[0].fin <= m[1].fin)
        };
        if !journees.iter().all(en_ordre) {
            return Err("une journée dont les heures ne se suivent pas");
        }
        if !(0.0..=1.0).contains(&fondu) {
            return Err("une part de fondu impossible");
        }
        let dernier = &journees[jours[jours.len() - 1]];
        let mut avant = dernier[dernier.len() - 1].temps;
        let mut passages: Vec<Passage> = Vec::new();
        for (n, &j) in jours.iter().enumerate() {
            let minuit = n as f64 * JOUR;
            let mut debut = minuit;
            for (i, m) in journees[j].iter().enumerate() {
                let ecrite = minuit + f64::from(m.fin.min(1.0)) * JOUR;
                // Le dernier va jusqu'à minuit, même s'il s'arrête un peu avant.
                let fin = if i + 1 == journees[j].len() { minuit + JOUR } else { ecrite };
                if fin > debut {
                    match passages.last_mut() {
                        Some(p) if (avant, p.temps) == (m.temps, m.temps) => p.fin = fin,
                        _ => {
                            let fin_fondu = debut + (ecrite - debut).max(0.0) * f64::from(fondu);
                            passages.push(Passage { avant, temps: m.temps, debut, fin_fondu, fin, mouille: false });
                        }
                    }
                    debut = fin;
                }
                avant = m.temps;
            }
        }
        // Le programme tourne en rond : le dernier temps peut continuer au début.
        let (premier, dernier) = (passages[0], passages[passages.len() - 1]);
        if passages.len() > 1 && (premier.avant, premier.temps) == (dernier.temps, dernier.temps) {
            passages.remove(0);
            passages.last_mut().expect("il en reste un").fin += premier.fin;
        }
        Ok(Self { journees, jours, fondu, adouci, passages, pluie: 0.0 })
    }

    /// Retient quels temps sont de pluie ou d'orage.
    fn mouiller(&mut self, mut mouille: impl FnMut(u32) -> bool) {
        for p in &mut self.passages {
            p.mouille = mouille(p.temps);
        }
        let [tout, pluie] = [false, true].map(|seulement| {
            self.passages.iter().filter(|p| p.mouille || !seulement).map(|p| p.fin - p.debut).sum::<f64>()
        });
        self.pluie = pluie / tout;
    }

    /// Une saison d'un seul temps n'a rien à changer.
    fn change(&self) -> bool {
        self.passages.len() > 1
    }

    /// Combien de fois plus longtemps tient un temps à cause de la part de pluie demandée : les mouillés gagnent ce que les
    /// autres perdent, et le programme entier dure autant.
    fn poids(&self, allure: Allure, mouille: bool) -> f64 {
        let avant = self.pluie;
        if allure.pluie == 100 || avant <= 0.0 || avant >= 1.0 {
            return 1.0;
        }
        let apres = (avant * f64::from(allure.pluie) / 100.0).min(PLUIE_MAX.max(avant));
        if mouille { apres / avant } else { (1.0 - apres) / (1.0 - avant) }
    }

    /// Les secondes réelles que durent le fondu d'un temps, puis sa tenue. Sans allure : à l'origine.
    fn durees(&self, p: &Passage, allure: Option<Allure>, rythme: f64) -> (f64, f64) {
        let (fondu, tenue) = ((p.fin_fondu - p.debut) / rythme, (p.fin - p.fin_fondu) / rythme);
        allure.map_or((fondu, tenue), |a| a.vise(fondu, tenue, self.poids(a, p.mouille)))
    }

    /// La part du temps sous la pluie ou l'orage, de 0 à 1.
    fn part_de_pluie(&self, allure: Option<Allure>, rythme: f64) -> f64 {
        let (mut tout, mut pluie) = (0.0, 0.0);
        for p in &self.passages {
            let (fondu, tenue) = self.durees(p, allure, rythme);
            tout += fondu + tenue;
            pluie += if p.mouille { fondu + tenue } else { 0.0 };
        }
        pluie / tout
    }

    /// Le fondu tel que le jeu le montre.
    fn courbe(&self, x: f32) -> f32 {
        if !self.adouci {
            return x;
        }
        let x = x.clamp(0.0, 1.0);
        x * x * (-2.0f32).mul_add(x, 3.0)
    }

    /// Ce que le jeu calcule à cette [`position`], avec ses opérations et ses deux défauts : le premier jour de la liste va
    /// chercher son temps d'avant au mauvais jour, et une journée qui s'arrête un peu avant minuit finit sur le temps 0.
    fn comme_le_jeu(&self, secondes: i64, ms: i32) -> Ciel {
        let n = self.jours.len() as u32;
        let jour = secondes.div_euclid(86_400) as i32 as u32 % n;
        let s = secondes.rem_euclid(86_400) as i32;
        let heure = heure(s / 3_600, s / 60 % 60, s % 60, ms);
        let moments = &self.journees[self.jours[jour as usize]];
        let Some(i) = moments.iter().position(|m| m.fin > heure) else {
            return Ciel { avant: 0, apres: 0, fondu: 0.0 };
        };
        let (avant, x) = if i > 0 {
            let debut = moments[i - 1];
            (debut.temps, (heure - debut.fin) / ((moments[i].fin - debut.fin) * self.fondu))
        } else {
            let veille = &self.journees[self.jours[(jour.wrapping_sub(1) % n) as usize]];
            (veille[veille.len() - 1].temps, heure / (self.fondu * moments[0].fin))
        };
        Ciel { avant, apres: moments[i].temps, fondu: self.courbe(x.min(1.0)) }
    }

    /// Le passage où tombe `position`, et cette position comptée depuis le début du programme.
    fn ou(&self, position: f64) -> (usize, f64) {
        let periode = self.jours.len() as f64 * JOUR;
        let mut t = position.rem_euclid(periode);
        if t < self.passages[0].debut {
            t += periode;
        }
        (self.passages.partition_point(|p| p.debut <= t).max(1) - 1, t)
    }

    /// Notre lecture du programme, sans les défauts du jeu : partout ailleurs, le même ciel que lui.
    fn ciel(&self, position: f64) -> Ciel {
        let (i, t) = self.ou(position);
        let p = &self.passages[i];
        let x = if t < p.fin_fondu { (t - p.debut) / (p.fin_fondu - p.debut) } else { 1.0 };
        Ciel { avant: p.avant, apres: p.temps, fondu: self.courbe(x as f32) }
    }

    /// Où finit le fondu de `position`, s'il n'est pas déjà fini.
    fn fin_du_fondu(&self, position: f64) -> Option<f64> {
        let (i, t) = self.ou(position);
        let fin = self.passages[i].fin_fondu;
        (t < fin).then_some(position + fin - t)
    }

    /// Ce qu'il reste avant la fin du fondu ou de la tenue de `position`, et combien de fois plus vite que l'horloge y
    /// aller. `entier` : le temps qui arrive est déjà là, il n'y a plus de fondu à voir, tout le passage est une tenue.
    fn phase(&self, position: f64, entier: bool, allure: Allure, rythme: f64) -> (f64, f64) {
        let (i, t) = self.ou(position);
        let p = &self.passages[i];
        let ((fondu, tenue), vise) = (self.durees(p, None, rythme), self.durees(p, Some(allure), rythme));
        let (reste, naturel, vise) = if entier {
            (p.fin - t, fondu + tenue, vise.0 + vise.1)
        } else if t < p.fin_fondu {
            (p.fin_fondu - t, fondu, vise.0)
        } else {
            (p.fin - t, tenue, vise.1)
        };
        (reste, if vise > 0.0 { (naturel / vise).clamp(1.0 / LENTEUR, VITESSE) } else { 1.0 })
    }

    /// Le premier temps après celui de `position` que le joueur ne prendrait pas pour le même, et dans combien de secondes
    /// réelles il commence à arriver.
    fn ensuite(&self, position: f64, allure: Allure, rythme: f64, pareil: impl Fn(u32, u32) -> bool) -> (u32, f64) {
        let (i, t) = self.ou(position);
        let p = &self.passages[i];
        let (fondu, tenue) = self.durees(p, Some(allure), rythme);
        let mut secondes = if t < p.fin_fondu {
            fondu * (p.fin_fondu - t) / (p.fin_fondu - p.debut) + tenue
        } else {
            tenue * (p.fin - t) / (p.fin - p.fin_fondu)
        };
        let mut suivant = p;
        for n in 1..=self.passages.len() {
            suivant = &self.passages[(i + n) % self.passages.len()];
            if !pareil(p.temps, suivant.temps) {
                break;
            }
            let (fondu, tenue) = self.durees(suivant, Some(allure), rythme);
            secondes += fondu + tenue;
        }
        (suivant.temps, secondes)
    }
}

/// Les secondes du jeu par seconde réelle, mesurées tant que l'horloge avance.
struct Rythme {
    valeur: f64,
    /// `valeur` vient d'une mesure.
    mesure: bool,
    jeu: f64,
    reel: f64,
    arret: f64,
}

impl Default for Rythme {
    fn default() -> Self {
        Self { valeur: RYTHME, mesure: false, jeu: 0.0, reel: 0.0, arret: 0.0 }
    }
}

impl Rythme {
    fn note(&mut self, reel: f64, jeu: f64) {
        self.arret = if jeu == 0.0 { self.arret + reel } else { 0.0 };
        if !(0.0..=1.0).contains(&reel) || !(0.0..=PAS).contains(&jeu) || self.arret > 1.0 {
            (self.jeu, self.reel) = (0.0, 0.0);
            return;
        }
        self.jeu += jeu;
        self.reel += reel;
        // Seulement quand l'horloge avance : le début d'une pause ne compte pas.
        if self.reel >= 10.0 && jeu > 0.0 {
            // Le menu de mods peut l'accélérer jusqu'à 60 fois.
            self.valeur = (self.jeu / self.reel).clamp(1.0, 2_000.0);
            self.mesure = true;
            (self.jeu, self.reel) = (0.0, 0.0);
        }
    }
}

/// Ce qu'on regarde dans le jeu à une image, juste après sa mise à jour du temps.
#[derive(Clone, Copy, Debug)]
struct Regard {
    /// Secondes réelles.
    reel: f64,
    /// Secondes du jeu : où il lit son programme ([`position`]).
    naturel: f64,
    /// Ce qu'il vient d'écrire.
    jeu: Ciel,
    /// Ce que son programme donne là ([`Programme::comme_le_jeu`]).
    calcul: Ciel,
    /// Ses deux décalages : c'est avec eux qu'il recale son programme sur un temps.
    decalages: (i32, u32),
    /// Jusqu'à cette heure, il montre en entier le temps qui arrive (0 : non).
    maintien: i32,
    /// Le temps qu'on lui impose.
    impose: Option<u32>,
    /// Celui vers lequel il va en un temps donné, par-dessus le programme.
    transition: Option<u32>,
    /// Figé, remplacé, ou mené par un script : ce qu'on voit ne vient pas du programme.
    autre: bool,
    /// Dans une mission, un décor de cinématique est en place : c'est lui qui choisit le temps, et il le rendra.
    decor: bool,
    mission: bool,
    /// Il a pris ou rendu le temps depuis notre dernier passage ([`TEMOIN`]).
    repris: bool,
}

/// Le temps que voit le joueur, et depuis quand.
#[derive(Clone, Copy, Debug)]
struct Vu {
    temps: u32,
    impose: bool,
    reel: f64,
    naturel: f64,
    dit: bool,
}

/// Ce qu'une ligne du journal raconte. `reel` et `jeu` : combien de secondes le temps d'avant a tenu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Nouvelle {
    Depart { temps: u32 },
    Change { de: u32, vers: u32, reel: f64, jeu: f64 },
    Impose { de: u32, vers: u32, reel: f64, mission: bool },
    Rendu { de: u32, vers: u32, reel: f64 },
    /// Un temps imposé hors mission dure.
    Dure { temps: u32, reel: f64 },
}

/// Où nous en sommes : de combien le programme est lu en avance, et de quoi savoir quand s'effacer.
#[derive(Default)]
struct Suivi {
    /// Secondes du jeu entre son horloge et l'endroit du programme qu'on montre. Sous zéro quand la part de pluie fait
    /// tenir un temps plus longtemps qu'à l'origine.
    avance: f64,
    /// Jusqu'à cette position, le temps qui arrive est montré en entier.
    entier: Option<f64>,
    naturel: Option<f64>,
    reel: Option<f64>,
    decalages: Option<(i32, u32)>,
    maintien: i32,
    /// Le temps que le jeu montre de lui-même, tant qu'il n'a pas rendu la main.
    montre: Option<u32>,
    /// Le jeu a recalé son programme, ou changé l'heure : c'est de là qu'il faudra repartir.
    recaler: bool,
    /// La mission en cours a choisi son temps.
    choisi: bool,
    ecarts: u32,
    pertes: u32,
    ecrit: Option<Ciel>,
    rythme: Rythme,
    vu: Option<Vu>,
}

impl Suivi {
    fn entier(&self, ici: f64) -> bool {
        self.entier.is_some_and(|fin| ici < fin)
    }

    /// Une image : ce qu'il faut écrire à la place de ce que le jeu vient d'écrire (`None` : rien).
    fn pas(&mut self, p: &Programme, r: &Regard, allure: Allure) -> Option<Ciel> {
        let delta = self.naturel.replace(r.naturel).map_or(0.0, |avant| r.naturel - avant);
        let reel = self.reel.replace(r.reel).map_or(0.0, |avant| r.reel - avant);
        self.rythme.note(reel, delta);
        let decale = self.decalages.replace(r.decalages).is_some_and(|d| d != r.decalages);
        let maintenu = std::mem::replace(&mut self.maintien, r.maintien);
        let sien = r.transition.or(r.impose);
        let cale = decale || (r.maintien > 0 && r.maintien != maintenu) || (r.repris && sien.is_none());
        self.recaler |= cale || delta.abs() > SAUT;
        self.choisi = r.mission && (self.choisi || (!r.decor && (cale || sien.is_some() || r.autre)));
        self.montre = sien.or(self.montre);
        if r.impose.is_some() || r.autre {
            self.ecrit = None;
            return None;
        }
        let naturel = p.ciel(r.naturel);
        if r.transition.is_none() {
            // Si le jeu vient de rendre la main, son programme est en général calé sur le temps qu'il montrait : on repart
            // de là. Sinon (la fin d'une cinématique), on reprend où on en était.
            let le_sien = self.montre.take().is_some_and(|t| naturel.domine() == t);
            if std::mem::take(&mut self.recaler) || le_sien {
                self.avance = 0.0;
                self.entier = p.fin_du_fondu(r.naturel).filter(|_| r.maintien > 0);
            }
        }

        let pareil = [r.calcul, naturel].into_iter().any(|c| {
            r.jeu.proche(c) || ((r.maintien > 0 || maintenu > 0) && r.jeu.proche(Ciel { fondu: 1.0, ..c }))
        });
        if pareil {
            self.ecarts = 0;
        } else if self.ecrit == Some(r.jeu) {
            // Il n'a rien calculé cette fois : ce que nous avions écrit est resté.
            return None;
        } else {
            self.ecarts = self.ecarts.saturating_add(1);
            if self.ecarts > ECARTS {
                self.pertes += u32::from(self.avance != 0.0);
                (self.avance, self.entier, self.ecrit) = (0.0, None, None);
                return None;
            }
        }

        let libre = pareil && r.transition.is_none() && !self.choisi && self.pertes < PERTES && p.change();
        if libre && delta > 0.0 && delta <= PAS {
            let ici = r.naturel - delta + self.avance;
            let (reste, vitesse) = p.phase(ici, self.entier(ici), allure, self.rythme.valeur);
            // Pas plus loin que la phase, la suivante a sa propre vitesse ; mais toujours un pas, pour en sortir.
            self.avance += (delta * vitesse).min(reste).max(delta * vitesse.min(1.0)) - delta;
        }
        let ici = r.naturel + self.avance;
        let mut ciel = p.ciel(ici);
        if self.entier(ici) {
            ciel.fondu = 1.0;
        }
        self.ecrit = (self.avance != 0.0).then_some(ciel);
        self.ecrit
    }

    /// Ce qu'il y a de neuf pour le journal, une fois l'image décidée.
    fn nouvelle(&mut self, r: &Regard) -> Option<Nouvelle> {
        let sien = r.transition.or(r.impose).or(r.autre.then(|| r.jeu.domine()));
        let vers = sien.unwrap_or(self.ecrit.unwrap_or(r.jeu).apres);
        let neuf = Vu { temps: vers, impose: sien.is_some(), reel: r.reel, naturel: r.naturel, dit: false };
        let Some(avant) = &mut self.vu else {
            self.vu = Some(neuf);
            return Some(Nouvelle::Depart { temps: vers });
        };
        let reel = r.reel - avant.reel;
        if (avant.temps, avant.impose) == (neuf.temps, neuf.impose) {
            let dure = neuf.impose && !r.mission && !avant.dit && reel > LONGTEMPS;
            avant.dit |= dure;
            return dure.then_some(Nouvelle::Dure { temps: vers, reel });
        }
        let avant = std::mem::replace(avant, neuf);
        let de = avant.temps;
        Some(match (avant.impose, neuf.impose) {
            (_, true) => Nouvelle::Impose { de, vers, reel, mission: r.mission },
            (true, false) => Nouvelle::Rendu { de, vers, reel },
            (false, false) => Nouvelle::Change { de, vers, reel, jeu: (r.naturel - avant.naturel).max(0.0) },
        })
    }
}

/// Le nom interne des temps du jeu, sans la saison, et le nôtre dans les deux langues. Les noms internes ont été retrouvés par
/// leur empreinte : celle d'un nom de cette liste est exactement celle que porte le temps du jeu.
const NOMS: [(&str, &str, &str); 58] = [
    ("am_clear", "Ciel dégagé", "Clear"),
    ("am_clear_cool", "Ciel dégagé", "Clear"),
    ("am_clouds", "Nuageux", "Cloudy"),
    ("am_drizzle", "Bruine", "Drizzle"),
    ("am_fog", "Brouillard", "Fog"),
    ("am_haze", "Brume sèche", "Haze"),
    ("am_haze_cool", "Brume sèche", "Haze"),
    ("am_heavyrain", "Forte pluie", "Heavy rain"),
    ("am_heavyshowera", "Grosse averse", "Heavy shower"),
    ("am_heavyshowerb", "Grosse averse", "Heavy shower"),
    ("am_highpressure", "Grand beau temps", "Extra sunny"),
    ("am_highpressure_cool", "Grand beau temps", "Extra sunny"),
    ("am_highpressure_cooln", "Grand beau temps", "Extra sunny"),
    ("am_hurricane", "Ouragan", "Hurricane"),
    ("am_misty", "Brume", "Mist"),
    ("am_mixed", "Soleil et nuages", "Sun and clouds"),
    ("am_mixed_cool", "Soleil et nuages", "Sun and clouds"),
    ("am_mixed_heavy", "Gros nuages", "Heavy clouds"),
    ("am_overcast", "Couvert", "Overcast"),
    ("am_overcast_bright", "Couvert lumineux", "Bright overcast"),
    ("am_overcast_light", "Légèrement couvert", "Light overcast"),
    ("am_patchymist", "Nappes de brume", "Patchy mist"),
    ("am_rain", "Pluie", "Rain"),
    ("am_scattered_clouds", "Nuages épars", "Scattered clouds"),
    ("am_seafog", "Brouillard de mer", "Sea fog"),
    ("am_shower", "Averse", "Shower"),
    ("am_shower_clear", "Averse", "Shower"),
    ("am_shower_mixed", "Averse", "Shower"),
    ("am_shower_mixedh", "Averse", "Shower"),
    ("am_shower_thick", "Averse", "Shower"),
    ("am_shower_thin", "Averse", "Shower"),
    ("am_sunny", "Soleil", "Sunny"),
    ("am_thunder", "Tonnerre", "Thunder"),
    ("am_thunder_lightning", "Éclairs", "Lightning"),
    ("am_thunder_storm", "Orage", "Thunderstorm"),
    ("am_thunder_thick", "Tonnerre", "Thunder"),
    ("am_tropical_storm", "Tempête tropicale", "Tropical storm"),
    ("am_veryfoggy", "Brouillard épais", "Thick fog"),
    ("clouds", "Nuageux", "Cloudy"),
    ("drizzle", "Bruine", "Drizzle"),
    ("fog", "Brouillard", "Fog"),
    ("hail", "Grêle", "Hail"),
    ("heavyrain", "Forte pluie", "Heavy rain"),
    ("heavyshower", "Grosse averse", "Heavy shower"),
    ("highpressure", "Grand beau temps", "Extra sunny"),
    ("hurricane", "Ouragan", "Hurricane"),
    ("misty", "Brume", "Mist"),
    ("overcast", "Couvert", "Overcast"),
    ("overcastdark", "Couvert sombre", "Dark overcast"),
    ("rain", "Pluie", "Rain"),
    ("sandstorm", "Tempête de sable", "Sandstorm"),
    ("shower", "Averse", "Shower"),
    ("showers", "Averse", "Shower"),
    ("sunny", "Soleil", "Sunny"),
    ("thunder", "Tonnerre", "Thunder"),
    ("thunderlightning", "Éclairs", "Lightning"),
    ("thunderstorm", "Orage", "Thunderstorm"),
    ("tropicalstorm", "Tempête tropicale", "Tropical storm"),
];

/// Un temps, dit au joueur dans les deux langues, et dit au journal.
struct Nom {
    clair: String,
    anglais: String,
    exact: String,
    /// Son nom interne parle de pluie ou d'orage.
    mouille: bool,
    /// Ce qu'il est pour l'ambiance de l'image.
    parts: [f32; FAMILLES],
}

/// Ce qu'un temps a de soleil, de ciel couvert, de brume, de pluie et d'orage, d'après son nom interne : un ciel à moitié
/// couvert garde sa part de soleil. Le premier mot trouvé décide.
fn familles(interne: &str) -> [f32; FAMILLES] {
    const MOTS: [(&str, usize, f32); 22] = [
        ("thunder", ORAGE, 1.0),
        ("tropical", ORAGE, 1.0),
        ("hurricane", ORAGE, 1.0),
        ("hail", ORAGE, 1.0),
        ("shower_clear", PLUIE, 0.7),
        ("shower_thin", PLUIE, 0.7),
        ("shower_mixed", PLUIE, 0.7),
        ("drizzle", PLUIE, 0.7),
        ("rain", PLUIE, 1.0),
        ("shower", PLUIE, 1.0),
        ("haze", BRUME, 0.5),
        ("patchymist", BRUME, 0.5),
        ("mist", BRUME, 1.0),
        ("fog", BRUME, 1.0),
        ("sandstorm", BRUME, 1.0),
        ("overcast_light", COUVERT, 0.7),
        ("overcast_bright", COUVERT, 0.7),
        ("mixed_heavy", COUVERT, 0.7),
        ("mixed", COUVERT, 0.3),
        ("scattered", COUVERT, 0.3),
        ("overcast", COUVERT, 1.0),
        ("clouds", COUVERT, 1.0),
    ];
    let (_, famille, part) = MOTS.into_iter().find(|(mot, ..)| interne.contains(mot)).unwrap_or(("", SOLEIL, 1.0));
    let mut parts = [0.0; FAMILLES];
    parts[SOLEIL] = 1.0 - part;
    parts[famille] += part;
    parts
}

/// Ceux de tous les temps du jeu, dans l'ordre de sa table, d'après l'empreinte de leur nom.
fn nommer(empreintes: impl Iterator<Item = u32>) -> Vec<Nom> {
    // Certains en ont un par saison : hiver, printemps, été, automne.
    let connus: BTreeMap<u32, (String, &str, &str, &str)> = NOMS
        .into_iter()
        .flat_map(|(interne, clair, anglais)| {
            ["", "_w", "_sp", "_su", "_au"].map(|saison| (format!("{interne}{saison}"), interne, clair, anglais))
        })
        .map(|nom| (joaat(&nom.0), nom))
        .collect();
    let nom = |(n, empreinte): (usize, u32)| match connus.get(&empreinte) {
        Some((entier, interne, clair, anglais)) => Nom {
            clair: (*clair).to_owned(),
            anglais: (*anglais).to_owned(),
            exact: format!("{clair} [{entier}]"),
            mouille: ["rain", "shower", "drizzle", "thunder", "tropical", "hurricane"].iter().any(|m| interne.contains(m)),
            parts: familles(interne),
        },
        None => Nom {
            clair: format!("Temps {n}"),
            anglais: format!("Weather {n}"),
            exact: format!("Temps {n} [{empreinte:08X}]"),
            mouille: false,
            parts: [0.0; FAMILLES],
        },
    };
    empreintes.enumerate().map(nom).collect()
}

/// Une durée à lire : « 40 s », « 12 min », « 1 h 20 ».
fn duree(secondes: f64) -> String {
    let s = secondes.round() as u64;
    match s {
        0..90 => format!("{s} s"),
        90..5_400 => format!("{} min", (s + 30) / 60),
        _ => format!("{} h {:02}", s / 3_600, s / 60 % 60),
    }
}

/// Une ligne du journal.
fn raconter(nouvelle: Nouvelle, noms: &[Nom]) -> String {
    let nom = |t: u32| noms.get(t as usize).map_or("un temps inconnu", |n| &n.exact);
    match nouvelle {
        Nouvelle::Depart { temps } => format!("{} au départ", nom(temps)),
        Nouvelle::Change { de, vers, reel, jeu } => {
            format!("{} → {} ; tenu {} ({} de jeu)", nom(de), nom(vers), duree(reel), duree(jeu))
        }
        Nouvelle::Impose { de, vers, reel, mission } => {
            let qui = if mission { "par la mission" } else { "dans le menu F4 ou par le jeu" };
            format!("{} → {}, choisi {qui} ; tenu {}", nom(de), nom(vers), duree(reel))
        }
        Nouvelle::Rendu { de, vers, reel } => {
            format!("{} → {}, le jeu rend la main ; tenu {}", nom(de), nom(vers), duree(reel))
        }
        Nouvelle::Dure { temps, reel } => {
            format!(
                "temps imposé depuis {}, hors mission : {} ; il reste tant que F4 ou le jeu ne le rend pas",
                duree(reel),
                nom(temps)
            )
        }
    }
}

/// Ce que le journal dit d'une saison : combien tiennent ses temps et la place de chacun, à l'origine puis à cette allure.
/// `rythme` : la vitesse mesurée de l'horloge du jeu, dont tout le reste dépend.
fn bilan(p: &Programme, noms: &[Nom], rythme: f64, allure: Allure) -> [String; 3] {
    let colonnes = [None, Some(allure)].map(|a| {
        let total = |passage: &Passage| {
            let (fondu, tenue) = p.durees(passage, a, rythme);
            fondu + tenue
        };
        p.passages.iter().map(total).collect::<Vec<f64>>()
    });
    let totaux = colonnes.each_ref().map(|durees| durees.iter().sum::<f64>());
    let mut places: BTreeMap<&str, [f64; 2]> = BTreeMap::new();
    for (i, passage) in p.passages.iter().enumerate() {
        let nom = noms.get(passage.temps as usize).map_or("?", |n| &n.clair);
        for (c, place) in places.entry(nom).or_default().iter_mut().enumerate() {
            *place += 100.0 * colonnes[c][i] / totaux[c];
        }
    }
    let mut places: Vec<_> = places.into_iter().collect();
    places.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]));
    let places: Vec<_> = places.iter().map(|(nom, [a, b])| format!("{nom} {a:.0}/{b:.0}")).collect();
    let par_heure = totaux.map(|t| 3_600.0 * p.passages.len() as f64 / t);
    let pluie = [None, Some(allure)].map(|a| 100.0 * p.part_de_pluie(a, rythme));
    let [origine, voulu] = colonnes.map(|mut durees| {
        durees.sort_by(f64::total_cmp);
        let [court, moyen, long] = [0, durees.len() / 2, durees.len() - 1].map(|i| duree(durees[i]));
        format!("{moyen} (de {court} à {long})")
    });
    [
        format!(
            "programme de la saison : {} jours, {} temps à la suite, fondu {:.0} % ; l'horloge du jeu va {rythme:.0} fois plus \
             vite que la vraie, une de ses journées dure {}",
            p.jours.len(),
            p.passages.len(),
            100.0 * p.fondu,
            duree(JOUR / rythme)
        ),
        format!(
            "à l'origine, un temps tient {origine}, soit {:.1} changements par heure et {:.0} % de pluie et d'orage ; à \
             {} % et {} % de pluie : {voulu}, {:.1} par heure et {:.0} %",
            par_heure[0], pluie[0], allure.change, allure.pluie, par_heure[1], pluie[1]
        ),
        format!("place de chaque temps en % (origine/maintenant) : {}", places.join(", ")),
    ]
}

/// `n` valeurs du jeu à la suite, à cette adresse. `None` : elles ne se lisent pas toutes.
///
/// # Safety
/// Sur le fil du jeu qui s'en sert : il ne les rend pas pendant qu'on les lit.
unsafe fn liste<T: Copy>(adresse: usize, n: usize) -> Option<Vec<T>> {
    let fin = adresse.checked_add(n.checked_mul(size_of::<T>())?)?;
    let mut page = adresse;
    while page < fin {
        // Une page à la fois : une liste peut être à cheval sur deux morceaux de mémoire.
        let suivante = (page | 0xFFF).saturating_add(1).min(fin);
        if !mapped(page, suivante - page, false) {
            return None;
        }
        page = suivante;
    }
    // SAFETY: toute la plage vient d'être vérifiée ; sans condition d'alignement.
    Some((0..n).map(|i| unsafe { (adresse as *const T).add(i).read_unaligned() }).collect())
}

/// Où sont les tables du jeu, et quelle saison est en cours. Si l'une de ces valeurs change, le programme est relu.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tables {
    temps: usize,
    nombre: u32,
    journees: usize,
    combien: u16,
    annees: usize,
    sur: u16,
    annee: u32,
    saison: u32,
    fondu: f32,
    adouci: u8,
}

/// Les adresses, dans le programme du jeu, de ce qu'on y lit. Les essais en mettent de petites, dans leur propre mémoire.
struct Site {
    base: usize,
    jeu: WeatherGlobals,
    nombre: usize,
    temps: usize,
    sortie: usize,
    adouci: usize,
}

impl Site {
    /// `None` : une de ces adresses n'est pas dans le programme, ou pas utilisable.
    fn neuf(base: usize, taille: usize, jeu: WeatherGlobals) -> Option<Self> {
        base.checked_add(taille)?;
        let s = Self {
            base,
            jeu,
            nombre: WEATHER_TYPE_COUNT,
            temps: WEATHER_TYPES_PTR,
            sortie: PREV_TYPE_IDX,
            adouci: ADOUCI,
        };
        s.adresses().into_iter().all(|(ou, octets, aligne, ecrite)| {
            ou.checked_add(octets).is_some_and(|fin| fin <= taille)
                && (base + ou).is_multiple_of(aligne)
                && mapped(base + ou, octets, ecrite)
        })
        .then_some(s)
    }

    /// Tout ce qu'on lit : où, combien d'octets, leur alignement, et si on y écrit.
    fn adresses(&self) -> [(usize, usize, usize, bool); 24] {
        let g = &self.jeu;
        let mot = |ou| (ou, 4, 4, false);
        [
            (self.sortie, 12, 4, true),
            (g.over_dur_ms, 4, 4, true),
            (self.temps, 8, 8, false),
            (g.day_patterns_ptr, 8, 8, false),
            (g.weather_sets_ptr, 8, 8, false),
            (g.atmos_preset_mgr_ptr, 8, 8, false),
            (g.day_patterns_count, 2, 2, false),
            (g.weather_set_count, 2, 2, false),
            (g.clock, 32, 4, false),
            (self.adouci, 1, 1, false),
            (g.freeze_weather, 1, 1, false),
            (g.on_mission_flag, 1, 1, false),
            mot(self.nombre),
            mot(g.active_cycle_idx),
            mot(g.active_season_idx),
            mot(g.transition_frac),
            mot(g.day_offset),
            mot(g.time_offset),
            mot(g.hold_until_epoch_sec),
            mot(g.force_type_idx),
            mot(g.over_type_idx),
            mot(g.over_rem_ms),
            mot(g.override_type_idx),
            (g.script_trans_prev.min(g.script_trans_next), 8, 4, false),
        ]
    }

    /// Une valeur du jeu.
    ///
    /// # Safety
    /// `ou` est une des [`adresses`](Self::adresses) vérifiées, avec le bon type.
    unsafe fn lu<T: Copy>(&self, ou: usize) -> T {
        unsafe { ((self.base + ou) as *const T).read_volatile() }
    }

    /// La durée de la transition du jeu, où se met le [`TEMOIN`].
    fn duree(&self) -> &AtomicU32 {
        // SAFETY: une des adresses vérifiées, alignée, que le jeu garde toute la partie.
        unsafe { AtomicU32::from_ptr((self.base + self.jeu.over_dur_ms) as *mut u32) }
    }

    /// # Safety
    /// Sur le fil du jeu, avec des adresses vérifiées.
    unsafe fn tables(&self) -> Tables {
        let g = &self.jeu;
        unsafe {
            Tables {
                temps: self.lu(self.temps),
                nombre: self.lu(self.nombre),
                journees: self.lu(g.day_patterns_ptr),
                combien: self.lu(g.day_patterns_count),
                annees: self.lu(g.weather_sets_ptr),
                sur: self.lu(g.weather_set_count),
                annee: self.lu(g.active_cycle_idx),
                saison: self.lu(g.active_season_idx),
                fondu: self.lu(g.transition_frac),
                adouci: self.lu(self.adouci),
            }
        }
    }

    /// Recopie le programme de la saison en cours, et le nom de chaque temps.
    ///
    /// # Safety
    /// Comme [`tables`](Self::tables), dont `t` vient d'être lu.
    unsafe fn lire(&self, t: &Tables) -> Result<(Programme, Vec<Nom>), &'static str> {
        // Une année : 24 octets, dont sa liste de saisons. Une saison : 40, dont sa liste de jours. Dans les deux, où est la
        // liste, puis combien. Une journée : 80, dont les temps de ses moments et leurs heures de fin.
        let entree = |table: usize, n: usize, mots: usize| {
            let ou = table.checked_add(n * mots * 8)?;
            // SAFETY: comme cette fonction ; la liste est vérifiée avant d'être lue.
            unsafe { liste::<u64>(ou, mots) }
        };
        let combien = |mot: u64| usize::from(mot as u16);
        let (annee, saison) = (t.annee as usize, t.saison as usize);
        if !(1..=TEMPS).contains(&t.nombre) || annee >= t.sur.into() {
            return Err("des nombres impossibles");
        }
        let a = entree(t.annees, annee, 3).filter(|a| saison < combien(a[2])).ok_or("l'année")?;
        let s = entree(a[1] as usize, saison, 5).filter(|s| (1..=1_024).contains(&combien(s[2]))).ok_or("la saison")?;
        // SAFETY: comme cette fonction ; chaque liste est vérifiée avant d'être lue.
        let numeros = unsafe { liste::<u32>(s[1] as usize, combien(s[2])) }.ok_or("les jours de la saison")?;
        let mut places = BTreeMap::new();
        let mut journees = Vec::new();
        let mut jours = Vec::with_capacity(numeros.len());
        for n in numeros {
            let place = match places.get(&n) {
                Some(&place) => place,
                None => {
                    let j = Some(n as usize)
                        .filter(|&n| n < t.combien.into())
                        .and_then(|n| entree(t.journees, n, 10))
                        .filter(|j| combien(j[5]) == combien(j[7]) && (1..=64).contains(&combien(j[5])))
                        .ok_or("une journée")?;
                    // SAFETY: les mêmes.
                    let (temps, fins) = unsafe {
                        (liste::<u32>(j[4] as usize, combien(j[5])), liste::<f32>(j[6] as usize, combien(j[7])))
                    };
                    let (temps, fins) = temps.zip(fins).ok_or("les moments d'une journée")?;
                    if temps.iter().any(|&n| n >= t.nombre) {
                        return Err("un temps qui n'existe pas");
                    }
                    journees.push(temps.into_iter().zip(fins).map(|(temps, fin)| Moment { fin, temps }).collect());
                    *places.entry(n).or_insert(journees.len() - 1)
                }
            };
            jours.push(place);
        }
        // SAFETY: les mêmes ; l'empreinte du nom est le premier mot de chaque temps.
        let temps = unsafe { liste::<[u32; TYPE_STRIDE / 4]>(t.temps, t.nombre as usize) }.ok_or("les noms des temps")?;
        let noms = nommer(temps.iter().map(|t| t[0]));
        let mut programme = Programme::neuf(journees, jours, t.fondu, t.adouci == 1)?;
        let mut vus = BTreeMap::new();
        programme.mouiller(|n| {
            *vus.entry(n).or_insert_with(|| {
                let fiche = &temps[n as usize];
                // Sa sorte (pluie, averse, orage…) : l'empreinte d'un autre nom, ailleurs. Un temps de base est sa propre sorte.
                let ou = u64::from(fiche[TYPE_KIND / 4]) | u64::from(fiche[TYPE_KIND / 4 + 1]) << 32;
                let sorte = match ou {
                    0 => Some(fiche[0]).filter(|_| (n as usize) < FIRST_CYCLE_TYPE),
                    // SAFETY: les mêmes ; vérifié avant d'être lu.
                    _ => unsafe { liste::<u32>(ou as usize, 1) }.map(|s| s[0]),
                };
                noms[n as usize].mouille || sorte.is_some_and(|s| rainy_base(s).is_some())
            })
        });
        Ok((programme, noms))
    }

    /// `jeu` : ce qu'il vient d'écrire. `None` : l'horloge n'est pas encore à l'heure.
    ///
    /// # Safety
    /// Comme [`tables`](Self::tables).
    unsafe fn regarder(&self, p: &Programme, jeu: Ciel, reel: f64, repris: bool) -> Option<Regard> {
        let g = &self.jeu;
        unsafe {
            let temps = |ou| u32::try_from(self.lu::<i32>(ou)).ok();
            let (jours, part) = (self.lu::<i32>(g.day_offset), self.lu::<f32>(g.time_offset));
            let (secondes, ms) = position(self.lu(g.clock), jours, part)?;
            let script = self.lu::<i32>(g.script_trans_prev) != -1 && self.lu::<i32>(g.script_trans_next) != -1;
            Some(Regard {
                reel,
                naturel: secondes as f64 + f64::from(ms) / 1_000.0,
                jeu,
                calcul: p.comme_le_jeu(secondes, ms),
                decalages: (jours, part.to_bits()),
                maintien: self.lu(g.hold_until_epoch_sec),
                impose: temps(g.force_type_idx),
                transition: temps(g.over_type_idx),
                autre: self.lu::<u8>(g.freeze_weather) != 0 || temps(g.override_type_idx).is_some() || script,
                decor: false,
                mission: self.lu::<u8>(g.on_mission_flag) != 0,
                repris,
            })
        }
    }
}

/// Met `neuf` à la place de `vu`, sauf si un autre fil du jeu vient d'y écrire : ce qu'il impose reste.
///
/// # Safety
/// `ou` est une adresse vérifiée et alignée, qui se lit et s'écrit.
unsafe fn remplacer(ou: *mut Ciel, vu: Ciel, neuf: Ciel) -> bool {
    unsafe {
        let intact = ou.read_volatile() == vu;
        if intact {
            ou.write_volatile(neuf);
        }
        intact
    }
}

/// Tout ce qu'on garde d'une image à l'autre.
#[derive(Default)]
struct Etat {
    allure: Option<Allure>,
    /// Depuis quand (secondes réelles), et s'il reste à le dire au journal.
    depuis: f64,
    a_dire: bool,
    /// L'allure du dernier [`bilan`], la vitesse de l'horloge qu'il a prise, et quand (secondes réelles).
    bilan: Option<(Allure, f64, f64)>,
    tables: Option<Tables>,
    /// Les images depuis que les tables sont les mêmes, tant qu'elles ne sont pas lues.
    calme: u32,
    programme: Option<(Programme, Vec<Nom>)>,
    suivi: Suivi,
    regard: Option<Regard>,
    /// Ce que le jeu avait là où est le [`TEMOIN`], quand il y est.
    temoin: Option<u32>,
    /// La liste des décors du jeu, et si elle se lit.
    decors: (usize, bool),
    lignes: u32,
    /// Tous les temps du jeu ont été dits au journal : c'est la liste sûre pour le menu de mods.
    nommes: bool,
    /// Le menu de mods (F4) est là : hors mission, c'est presque toujours lui qui impose un temps.
    menu_de_mods: bool,
}

impl Etat {
    /// Pose le [`TEMOIN`], si le jeu n'est pas au milieu d'une transition.
    fn poser(&mut self, s: &Site) {
        if self.temoin.is_some() {
            return;
        }
        // SAFETY: une adresse vérifiée de quatre octets.
        let libre = || unsafe { s.lu::<i32>(s.jeu.over_type_idx) } < 0;
        let avant = s.duree().load(Relaxed);
        if libre() && s.duree().compare_exchange(avant, TEMOIN, Relaxed, Relaxed).is_ok() {
            self.temoin = Some(avant);
            if !libre() {
                self.rendre(s);
            }
        }
    }

    /// Remet ce que le jeu avait à la place du [`TEMOIN`], s'il n'y a rien écrit depuis.
    fn rendre(&mut self, s: &Site) {
        if let Some(avant) = self.temoin.take() {
            let _ = s.duree().compare_exchange(TEMOIN, avant, Relaxed, Relaxed);
        }
    }

    fn dire(&mut self, texte: &str) {
        self.lignes += 1;
        if self.lignes <= LIGNES {
            tracing::info!("météo (HNH) : {texte}");
        }
    }

    /// Une image du jeu, à cette allure. `None` : le joueur vient de revenir à celle du jeu.
    ///
    /// # Safety
    /// Sur le fil du jeu, juste après sa mise à jour du temps, avec des adresses vérifiées.
    unsafe fn image(&mut self, s: &Site, allure: Option<Allure>, reel: f64) {
        let ou = (s.base + s.sortie) as *mut Ciel;
        // SAFETY: les trois valeurs du jeu, vérifiées, alignées, et à nous jusqu'à ce qu'il les relise.
        unsafe {
            let mut jeu = ou.read_volatile();
            let mut pose = jeu;
            let avant = self.suivi.ecrit;
            if let Some(avant) = avant {
                // Tout de suite notre ciel de l'image d'avant, presque le bon : si un autre fil du jeu regarde en ce moment,
                // il n'a pas le temps de voir passer celui de l'horloge.
                if remplacer(ou, jeu, avant) {
                    pose = avant;
                } else {
                    jeu = ou.read_volatile();
                    pose = jeu;
                }
            }
            let ciel = self.decider(s, allure, jeu, reel);
            if avant.is_some() || ciel.is_some() {
                remplacer(ou, pose, ciel.unwrap_or(jeu));
            }
        }
    }

    /// Le ciel à montrer à la place de `jeu`, que le jeu vient d'écrire. `None` : le sien.
    ///
    /// # Safety
    /// Comme [`image`](Self::image).
    unsafe fn decider(&mut self, s: &Site, allure: Option<Allure>, jeu: Ciel, reel: f64) -> Option<Ciel> {
        // SAFETY: comme cette fonction.
        let tables = allure.map(|_| unsafe { s.tables() });
        if self.tables != tables {
            // Une autre saison, une autre partie, ou plus rien à faire : ce qu'on savait ne vaut plus.
            self.rendre(s);
            let Self { allure, depuis, a_dire, lignes, nommes, menu_de_mods, .. } = *self;
            *self = Self { allure, depuis, a_dire, tables, lignes, nommes, menu_de_mods, ..Self::default() };
        }
        if self.allure != allure {
            (self.allure, self.depuis, self.a_dire) = (allure, reel, true);
        }
        if self.a_dire && (allure.is_none() || reel - self.depuis >= POSEE) {
            self.a_dire = false;
            self.dire(&match allure {
                Some(a) => format!("réglage : changements {} %, pluie et orages {} %", a.change, a.pluie),
                None => "réglage : comme le jeu, rien n'est plus lu ni écrit".to_owned(),
            });
        }
        let (allure, tables) = (allure?, tables?);
        if self.programme.is_none() {
            if tables.temps == 0 || tables.journees == 0 || tables.annees == 0 {
                return None;
            }
            self.calme += 1;
            if self.calme % REESSAI != CALME {
                return None;
            }
            // SAFETY: comme cette fonction ; `tables` vient d'être lu.
            match unsafe { s.lire(&tables) } {
                Ok((programme, noms)) => {
                    if !std::mem::replace(&mut self.nommes, true) {
                        let tous: Vec<_> = noms.iter().map(|n| n.exact.as_str()).collect();
                        self.dire(&format!("les {} temps que le jeu connaît : {}", tous.len(), tous.join(", ")));
                    }
                    self.programme = Some((programme, noms));
                }
                Err(quoi) if self.calme == CALME => {
                    tracing::warn!("météo (HNH) : le programme du jeu ne se lit pas ({quoi}) ; rien n'est changé");
                }
                Err(_) => {}
            }
        }
        let (programme, noms) = self.programme.as_ref()?;

        let repris = self.temoin.is_some() && s.duree().load(Relaxed) != TEMOIN;
        if repris {
            self.temoin = None;
        }
        // SAFETY: comme cette fonction.
        let mut regard = unsafe { s.regarder(programme, jeu, reel, repris) }?;
        if regard.mission {
            // SAFETY: comme cette fonction ; la liste est vérifiée quand le jeu en change.
            unsafe {
                let ou = s.lu::<usize>(s.jeu.atmos_preset_mgr_ptr);
                if self.decors.0 != ou {
                    self.decors = (ou, ou.is_multiple_of(4) && mapped(ou, 8, false));
                }
                regard.decor = self.decors.1 && ((ou + 4) as *const u32).read_volatile() != 0;
            }
        }
        let ecarts = self.suivi.ecarts;
        let ciel = self.suivi.pas(programme, &regard, allure);
        let neuf = self.suivi.nouvelle(&regard).map(|n| raconter(n, noms));
        // Les durées dépendent de la vitesse de l'horloge : elles se disent une fois mesurée, et de nouveau si elle a vraiment
        // changé, mais pas à tout bout de champ.
        let horloge = &self.suivi.rythme;
        let dit = self.bilan.is_some_and(|(a, vitesse, quand)| {
            a == allure && (reel - quand < LONGTEMPS || (0.75..1.34).contains(&(horloge.valeur / vitesse)))
        });
        let lignes = (horloge.mesure && !self.a_dire && !dit).then(|| bilan(programme, noms, horloge.valeur, allure));
        if lignes.is_some() {
            self.bilan = Some((allure, horloge.valeur, reel));
        }
        // Une seule fois par perte : un temps imposé juste après laisse le compte tel quel, image après image.
        let perdu = ecarts <= ECARTS && self.suivi.ecarts > ECARTS;
        self.regard = Some(regard);
        if self.suivi.avance == 0.0 {
            self.rendre(s);
        } else if ciel.is_some() {
            self.poser(s);
        }
        for ligne in lignes.into_iter().flatten().chain(neuf) {
            self.dire(&ligne);
        }
        if perdu {
            self.dire("le jeu ne suit pas son programme en ce moment ; rien n'est changé");
        }
        ciel
    }

    /// La ligne d'état du menu F10, pour le rythme ou pour la pluie.
    fn phrase(&self, pluie: bool, en: bool) -> String {
        let dit = |fr: &str, anglais: &str| if en { anglais.to_owned() } else { fr.to_owned() };
        let (Some(allure), Some((p, noms)), Some(r)) = (self.allure, &self.programme, &self.regard) else {
            return if self.calme > CALME {
                dit("Le programme du jeu ne se lit pas : rien n'est changé.", "The game's programme cannot be read: nothing is changed.")
            } else {
                dit("Prêt : agit dès que la partie tourne.", "Ready: acts as soon as the game is running.")
            };
        };
        let nom = |t: u32| noms.get(t as usize).map_or("?", |n| if en { n.anglais.as_str() } else { n.clair.as_str() });
        let rythme = self.suivi.rythme.valeur;
        if let Some(temps) = r.transition.or(r.impose) {
            let temps = nom(temps);
            if r.mission {
                dit(
                    &format!("Temps de la mission : {temps}. Elle garde la main."),
                    &format!("The mission's weather: {temps}. It stays in charge."),
                )
            } else if self.menu_de_mods {
                // Presque toujours le joueur lui-même : ce temps-là reste jusqu'à ce qu'il le rende.
                dit(
                    &format!("Temps imposé : {temps}. Dans F4 : « Rendre la météo au jeu »."),
                    &format!("Forced: {temps}. In F4: \"Give the weather back to the game\"."),
                )
            } else {
                dit(
                    &format!("Temps imposé par le jeu : {temps}. Il garde la main."),
                    &format!("The game holds this weather: {temps}. It stays in charge."),
                )
            }
        } else if r.autre {
            dit("Le jeu mène lui-même le temps en ce moment.", "The game is driving the weather itself right now.")
        } else if self.suivi.ecarts > ECARTS || self.suivi.pertes >= PERTES {
            dit("Le jeu ne suit pas son programme : rien n'est changé.", "The game does not follow its programme: nothing is changed.")
        } else if !p.change() {
            dit("Cette saison n'a qu'un seul temps.", "This season has a single weather.")
        } else if self.suivi.choisi {
            dit("La mission a choisi son temps : rythme d'origine jusqu'à sa fin.", "The mission picked its weather: the game's own pace until it ends.")
        } else if pluie && p.pluie <= 0.0 {
            dit("Cette saison n'a ni pluie ni orage.", "This season has no rain and no storms.")
        } else if pluie {
            let [avant, apres] = [None, Some(allure)].map(|a| 100.0 * p.part_de_pluie(a, rythme));
            dit(
                &format!("Pluie et orages : {apres:.0} % du temps, au lieu de {avant:.0} % à l'origine."),
                &format!("Rain and storms: {apres:.0}% of the time, instead of {avant:.0}% originally."),
            )
        } else {
            let ici = r.naturel + self.suivi.avance;
            let (suivant, secondes) = p.ensuite(ici, allure, rythme, |a, b| nom(a) == nom(b));
            let (temps, suivant, quand) = (nom(p.ciel(ici).apres), nom(suivant), duree(secondes));
            dit(&format!("{temps}, puis {suivant} dans environ {quand}."), &format!("{temps}, then {suivant} in about {quand}."))
        }
    }
}

/// Le temps qu'on voit, lu pour l'ambiance de l'image. Rien n'est écrit.
#[derive(Default)]
struct Lecteur {
    /// La table des temps du jeu (où elle est, combien il y en a), et depuis combien d'images elle est la même.
    table: (usize, u32),
    calme: u32,
    /// Les [`familles`] de chaque temps ; vide tant que la table n'est pas lue.
    parts: Vec<[f32; FAMILLES]>,
}

impl Lecteur {
    /// `None` : le jeu n'a pas encore ses tables.
    ///
    /// # Safety
    /// Comme [`Etat::image`].
    unsafe fn lire(&mut self, s: &Site) -> Option<Temps> {
        let g = &s.jeu;
        // SAFETY: des adresses vérifiées, avec leur type ; la table est vérifiée avant d'être lue.
        unsafe {
            let table: (usize, u32) = (s.lu(s.temps), s.lu(s.nombre));
            if self.table != table {
                *self = Self { table, ..Self::default() };
            }
            if self.parts.is_empty() {
                self.calme += 1;
                if self.calme % REESSAI != CALME || table.0 == 0 || !(1..=TEMPS).contains(&table.1) {
                    return None;
                }
                let temps = liste::<[u32; TYPE_STRIDE / 4]>(table.0, table.1 as usize)?;
                self.parts = nommer(temps.iter().map(|t| t[0])).iter().map(|n| n.parts).collect();
            }
            let temps = |ou| u32::try_from(s.lu::<i32>(ou)).ok();
            let de = |temps: u32| self.parts.get(temps as usize).copied().unwrap_or_default();
            let vers = |a: [f32; FAMILLES], b: [f32; FAMILLES], part: f32| {
                let part = if part.is_finite() { part.clamp(0.0, 1.0) } else { 1.0 };
                std::array::from_fn(|k| a[k] + (b[k] - a[k]) * part)
            };
            // Un temps imposé, sinon les trois valeurs du jeu : une transition de mission y est déjà. Par-dessus, le temps vers
            // lequel il va en une durée donnée, comme depuis le menu de mods.
            let ciel: Ciel = s.lu(s.sortie);
            let mut parts = match temps(g.override_type_idx).or_else(|| temps(g.force_type_idx)) {
                Some(impose) => de(impose),
                None => vers(de(ciel.avant), de(ciel.apres), ciel.fondu),
            };
            if let Some(but) = temps(g.over_type_idx) {
                parts = vers(parts, de(but), 1.0 - s.lu::<f32>(g.over_rem_ms) / s.lu::<f32>(g.over_dur_ms));
            }
            let [_, jour, mois, annee, h, m, ..] = s.lu::<[i32; 8]>(g.clock);
            position([0, jour, mois, annee, h, m, 0, 0], 0, 0.0)?;
            let jour = jours_depuis_1970(annee, mois + 1, jour) - jours_depuis_1970(annee, 1, 1) + 1;
            Some(Temps { parts, minute: (60 * h + m) as u32, jour: jour as u32 })
        }
    }
}

struct Pose {
    site: Site,
    etat: Mutex<Etat>,
    lecteur: Mutex<Lecteur>,
    debut: Instant,
    /// Autre chose que l'allure du jeu était demandé à la dernière image.
    actif: AtomicBool,
}

static POSE: OnceLock<Pose> = OnceLock::new();

/// Juste après la mise à jour du temps par le jeu.
///
/// # Safety
/// Seulement sur le fil du jeu qui vient de la faire.
pub(crate) unsafe fn apres() {
    let Some(pose) = POSE.get() else { return };
    let allure = Allure::neuve(larp_hle::settings::hnh_weather());
    if allure.is_some() || pose.actif.load(Relaxed) {
        pose.actif.store(allure.is_some(), Relaxed);
        let mut etat = pose.etat.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: les adresses ont été vérifiées en se posant, et l'appelant promet le reste.
        unsafe { etat.image(&pose.site, allure, pose.debut.elapsed().as_secs_f64()) };
    }
    if hnh_couleurs::ambiance_demandee() {
        let mut lecteur = pose.lecteur.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: les mêmes.
        if let Some(temps) = unsafe { lecteur.lire(&pose.site) } {
            hnh_couleurs::temps(temps);
        }
    }
}

/// La ligne d'état de ces deux réglages dans le menu F10.
fn statut(pluie: bool, anglais: bool) -> String {
    let Some(pose) = POSE.get() else { return String::new() };
    if Allure::neuve(larp_hle::settings::hnh_weather()).is_none() {
        return match (pluie, anglais) {
            (false, false) => "Le temps suit le rythme d'origine du jeu.",
            (false, true) => "The weather follows the game's own pace.",
            (true, false) => "La pluie et l'orage ont la part que le jeu leur donne.",
            (true, true) => "Rain and storms have the share the game gives them.",
        }
        .into();
    }
    pose.etat.lock().unwrap_or_else(PoisonError::into_inner).phrase(pluie, anglais)
}

/// Le menu de mods (F4) et ce moteur sont dans le même programme : deux variables de ce programme leur suffisent. Un vieux
/// menu ou un vieux moteur n'en sait rien, et rien ne change.
mod menu {
    use std::time::Duration;

    use larp_game::settings::Target;
    use larp_hle::settings::{hnh_choose, hnh_weather};

    /// Ce que le menu demande : `numéro;changements;pluie`, un numéro de plus à chaque demande…
    pub(super) const DEMANDE: &str = "LARP_HNH_METEO_F4";
    /// … et ce que nous disons : le numéro de la dernière demande faite, puis ce qui vaut maintenant, d'où que ça vienne.
    pub(super) const REPONSE: &str = "LARP_HNH_METEO_ETAT";

    pub(super) type Demande = (u32, u16, u16);

    pub(super) fn lire(texte: &str) -> Option<Demande> {
        let mut mots = texte.split(';').map(str::trim);
        let lu = (mots.next()?.parse().ok()?, mots.next()?.parse().ok()?, mots.next()?.parse().ok()?);
        mots.next().is_none().then_some(lu)
    }

    /// Ce qu'on retient d'un regard au suivant.
    #[derive(Default)]
    pub(super) struct Ecoute {
        attente: Option<Demande>,
        faite: u32,
    }

    impl Ecoute {
        /// Un regard : la demande à faire. Deux fois de suite la même : le curseur est lâché.
        pub(super) fn regard(&mut self, demande: Option<Demande>) -> Option<Demande> {
            let neuve = demande.filter(|d| d.0 != self.faite);
            let posee = neuve.filter(|_| neuve == self.attente);
            self.attente = neuve;
            self.faite = posee.map_or(self.faite, |d| d.0);
            posee
        }

        pub(super) fn reponse(&self) -> String {
            let (change, pluie) = hnh_weather();
            format!("{};{change};{pluie}", self.faite)
        }
    }

    /// Sur un fil à part, cinq fois par seconde : un choix s'écrit dans le fichier des réglages, jamais sur un fil du jeu.
    pub(super) fn ecouter() {
        let (mut ecoute, mut dite) = (Ecoute::default(), String::new());
        loop {
            if let Some((_, change, pluie)) = ecoute.regard(std::env::var(DEMANDE).ok().as_deref().and_then(lire)) {
                let vaut = hnh_weather();
                for (reglage, voulu, vaut) in [(Target::HnhWeather, change, vaut.0), (Target::HnhRain, pluie, vaut.1)] {
                    if voulu != vaut {
                        hnh_choose(reglage, voulu);
                    }
                }
            }
            let reponse = ecoute.reponse();
            if reponse != dite {
                // SAFETY: Windows range lui-même les variables d'un programme entre ses fils.
                unsafe { std::env::set_var(REPONSE, &reponse) };
                dite = reponse;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Se pose derrière l'accroche de `rain.rs` ou celle de `weather.rs`, même à l'allure du jeu : le menu F10 peut la changer en
/// pleine partie. À appeler après elles, avant que le jeu tourne.
pub(crate) fn install(blake3_hex: &str, base: usize, taille: usize) {
    let Some(jeu) = crate::rain::supported(blake3_hex) else {
        tracing::warn!("météo (HNH) : cette version du jeu n'est pas connue ; rien n'est changé");
        return;
    };
    let site = if crate::rain::hooked() { Site::neuf(base, taille, jeu.globals) } else { None };
    let Some(site) = site else {
        tracing::warn!("météo (HNH) : l'accroche du temps n'est pas en place ; rien n'est changé");
        return;
    };
    let menu_de_mods = std::env::var_os("LARP_HNH_MENU_MODS").is_some_and(|d| !d.is_empty());
    let etat = Mutex::new(Etat { menu_de_mods, ..Etat::default() });
    let pose = Pose { site, etat, lecteur: Mutex::default(), debut: Instant::now(), actif: AtomicBool::new(false) };
    if POSE.set(pose).is_ok() {
        larp_hle::settings::set_hnh_weather_hook(statut);
        let (change, pluie) = larp_hle::settings::hnh_weather();
        tracing::info!("météo (HNH) : prête ; changements {change} %, pluie et orages {pluie} %");
        // Seulement avec un menu de mods, qui est le seul à demander.
        if menu_de_mods && let Err(e) = std::thread::Builder::new().name("hnh-meteo".into()).spawn(menu::ecouter) {
            tracing::warn!("météo (HNH) : le menu de mods ne pourra pas la régler : {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOLEIL: u32 = 0;
    const NUAGES: u32 = 1;
    const AVERSE: u32 = 2;
    const PLUIE: u32 = 3;
    const ORAGE: u32 = 4;
    const BRUME: u32 = 5;
    /// La date du jeu au départ des essais : le 28 décembre 2026, à midi.
    const MIDI: f64 = 20_815.5 * JOUR;
    /// Ce que valaient les deux mots d'avant.
    const SOUVENT: Allure = Allure { change: 300, pluie: 100 };
    const TRES_SOUVENT: Allure = Allure { change: 600, pluie: 100 };

    fn journee(moments: &[(f32, u32)]) -> Vec<Moment> {
        moments.iter().map(|&(fin, temps)| Moment { fin, temps }).collect()
    }

    /// Trois jours : de longs soleils, de courtes averses, un temps qui passe minuit, un autre la fin de la liste.
    fn trois_jours() -> Vec<Vec<Moment>> {
        vec![
            journee(&[(0.30, SOLEIL), (0.40, AVERSE), (1.0, SOLEIL)]),
            journee(&[(0.45, SOLEIL), (0.55, NUAGES), (0.70, ORAGE), (1.0, NUAGES)]),
            journee(&[(0.25, BRUME), (0.80, SOLEIL), (0.90, PLUIE), (1.0, SOLEIL)]),
        ]
    }

    fn mouille(temps: u32) -> bool {
        matches!(temps, AVERSE | PLUIE | ORAGE)
    }

    fn saison() -> Programme {
        let mut p = Programme::neuf(trois_jours(), vec![0, 1, 2], 0.35, false).unwrap();
        p.mouiller(mouille);
        p
    }

    /// Ce qu'on voit : la part de chaque temps.
    fn parts(c: Ciel) -> [f32; 8] {
        let mut parts = [0.0; 8];
        parts[c.avant as usize] += 1.0 - c.fondu;
        parts[c.apres as usize] += c.fondu;
        parts
    }

    /// De combien l'image change de l'une à l'autre : 1 si c'est un tout autre temps.
    fn ecart(a: Ciel, b: Ciel) -> f32 {
        parts(a).iter().zip(parts(b)).map(|(a, b)| (a - b).abs()).sum::<f32>() / 2.0
    }

    /// Un jeu pour de faux, qui fait les choses dans le même ordre que le vrai : il avance son horloge, écrit son temps
    /// d'après son programme si personne ne l'en empêche, puis nous passons derrière.
    struct FauxJeu {
        p: Programme,
        suivi: Suivi,
        allure: Option<Allure>,
        horloge: f64,
        decalage: i32,
        /// Ce qui est écrit dans sa mémoire.
        ciel: Ciel,
        /// Ce qu'il écrit à la place de son programme.
        autre_chose: Option<Ciel>,
        /// Il ne calcule rien.
        arrete: bool,
        /// Son horloge a avancé d'une seconde entre son calcul et notre regard.
        en_retard: bool,
        regard: Regard,
        nouvelles: Vec<Nouvelle>,
        /// Le plus grand [`ecart`] d'une image à la suivante.
        saut: f32,
    }

    impl FauxJeu {
        fn neuf(allure: Option<Allure>) -> Self {
            let p = saison();
            let ciel = p.comme_le_jeu(MIDI as i64, 0);
            let regard = Regard {
                reel: 0.0,
                naturel: 0.0,
                jeu: ciel,
                calcul: ciel,
                decalages: (0, 0),
                maintien: 0,
                impose: None,
                transition: None,
                autre: false,
                decor: false,
                mission: false,
                repris: false,
            };
            let suivi = Suivi::default();
            let nouvelles = Vec::new();
            let mut jeu = Self {
                p,
                suivi,
                allure,
                horloge: MIDI,
                decalage: 0,
                ciel,
                autre_chose: None,
                arrete: false,
                en_retard: false,
                regard,
                nouvelles,
                saut: 0.0,
            };
            jeu.image(0.0);
            jeu
        }

        fn position(&self) -> i64 {
            self.horloge as i64 + i64::from(self.decalage)
        }

        fn image(&mut self, reel: f64) {
            self.regard.reel += reel;
            self.horloge += reel * RYTHME;
            let calcul = self.p.comme_le_jeu(self.position() - i64::from(self.en_retard), 0);
            let avant = self.ciel;
            let mene = self.regard.impose.is_some() || self.regard.autre || self.arrete;
            if !mene {
                let fondu = if self.regard.maintien > 0 { 1.0 } else { calcul.fondu };
                self.ciel = self.autre_chose.unwrap_or(Ciel { fondu, ..calcul });
                if i64::from(self.regard.maintien) < self.position() {
                    self.regard.maintien = 0;
                }
            }
            self.regard.naturel = self.position() as f64;
            self.regard.calcul = self.p.comme_le_jeu(self.position(), 0);
            self.regard.decalages = (self.decalage, 0);
            self.regard.jeu = self.ciel;
            if let Some(allure) = self.allure
                && let Some(ciel) = self.suivi.pas(&self.p, &self.regard, allure)
            {
                self.ciel = ciel;
            }
            self.regard.repris = false;
            self.nouvelles.extend(self.suivi.nouvelle(&self.regard));
            self.saut = self.saut.max(ecart(avant, self.ciel));
        }

        fn passer(&mut self, secondes: f64) {
            for _ in 0..(secondes / 0.1).round() as u32 {
                self.image(0.1);
            }
        }

        /// Passe jusqu'à ce que `temps` soit installé.
        fn attendre(&mut self, temps: u32) {
            let arrive = |j: &Self| j.ciel.apres == temps && j.ciel.fondu == 1.0;
            while !arrive(self) {
                self.image(0.1);
            }
        }

        fn imposer(&mut self, temps: u32) {
            self.regard.impose = Some(temps);
        }

        /// Rend le temps imposé comme le jeu : son programme est décalé à la fin du prochain moment qui a ce temps-là.
        fn rendre(&mut self) {
            let temps = self.regard.impose.take().unwrap();
            let debut = |t: i64| self.p.comme_le_jeu(t, 0).avant == temps && self.p.comme_le_jeu(t - 1, 0).avant != temps;
            let fin = (self.position()..).find(|&t| debut(t)).unwrap();
            self.decalage += (fin - self.position()) as i32;
        }

        fn changements(&self) -> Vec<(u32, u32, f64)> {
            let change = |n: &Nouvelle| match *n {
                Nouvelle::Change { de, vers, reel, .. } => Some((de, vers, reel)),
                _ => None,
            };
            self.nouvelles.iter().filter_map(change).collect()
        }
    }

    #[test]
    fn le_reglage_choisit_l_allure() {
        assert_eq!(Allure::neuve((100, 100)), None, "comme le jeu : rien à faire");
        assert_eq!([(300, 100), (600, 100)].map(Allure::neuve), [Some(SOUVENT), Some(TRES_SOUVENT)]);
        assert_eq!(Allure::neuve((100, 50)), Some(Allure { change: 100, pluie: 50 }));
    }

    #[test]
    fn les_durees_visees() {
        let table = [
            // (fondu, tenue) à l'origine, en secondes réelles ; puis à 300 % et à 600 %.
            ((540.0, 1_260.0), (180.0, 420.0), (90.0, 210.0)), // une demi-heure : dix minutes, puis cinq
            ((180.0, 540.0), (60.0, 180.0), (30.0, 90.0)),
            ((3_600.0, 18_000.0), (180.0, 7_020.0), (90.0, 3_510.0)), // six heures : deux, puis une ; le fondu reste court
            ((60.0, 60.0), (22.5, 22.5), (22.5, 22.5)),               // jamais moins de quarante-cinq secondes
            ((20.0, 40.0), (20.0, 25.0), (20.0, 25.0)),               // ni moins de vingt pour le fondu
            ((10.0, 20.0), (10.0, 20.0), (10.0, 20.0)),               // déjà plus court que ça
            ((0.0, 1_800.0), (0.0, 600.0), (0.0, 300.0)),
            ((1_800.0, 0.0), (600.0, 0.0), (300.0, 0.0)), // tout en fondu : c'est lui qui prend toute la place
            ((1_740.0, 60.0), (540.0, 60.0), (240.0, 60.0)),
            ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0)),
        ];
        for ((fondu, tenue), souvent, tres_souvent) in table {
            assert_eq!(SOUVENT.vise(fondu, tenue, 1.0), souvent, "{fondu} {tenue}");
            assert_eq!(TRES_SOUVENT.vise(fondu, tenue, 1.0), tres_souvent, "{fondu} {tenue}");
        }
        for change in (100..=1_000).step_by(50) {
            let a = Allure { change, pluie: 100 };
            for (fondu, tenue) in (0..200).flat_map(|f| (0..200).map(move |t| (f as f64 * 31.0, t as f64 * 97.0))) {
                let (f, t) = a.vise(fondu, tenue, 1.0);
                let (naturel, total) = (fondu + tenue, f + t);
                let vise = (naturel * 100.0 / f64::from(change)).max(COURT.min(naturel));
                assert!((total - vise).abs() < 1e-6, "{change} % : {fondu} {tenue} donne {total}");
                assert!(f <= fondu + 1e-9 && t <= tenue + 1e-9, "jamais plus long : {fondu} {tenue}");
                assert!(f >= DOUX.min(fondu) - 1e-9, "un fondu trop court : {fondu} {tenue}");
                // La pluie : jusqu'à dix fois plus longtemps, sans qu'une image aille plus loin que ce que le suivi accepte.
                for poids in [0.27, 0.5, 2.0, 10.0] {
                    let (f, t) = a.vise(fondu, tenue, poids);
                    assert!(f + t >= COURT.min(naturel) - 1e-9 && f >= DOUX.min(fondu) - 1e-9, "{poids} {fondu} {tenue}");
                    assert!(f <= fondu * LENTEUR + 1e-9 && t <= tenue * LENTEUR + 1e-9, "{poids} {fondu} {tenue}");
                }
            }
        }
    }

    /// La part de pluie demandée, et le même temps en tout pour le programme.
    #[test]
    fn la_part_de_la_pluie() {
        let p = saison();
        assert!((p.pluie - 35.0 / 300.0).abs() < 1e-6, "{}", p.pluie);
        for (pluie, part) in [(50, 0.058_33), (100, 0.116_67), (200, 0.233_33), (400, 0.466_67), (1_000, PLUIE_MAX)] {
            let a = Allure { change: 100, pluie };
            assert!((p.part_de_pluie(Some(a), RYTHME) - part).abs() < 1e-3, "{pluie} % : {}", p.part_de_pluie(Some(a), RYTHME));
            let total = |a| p.passages.iter().map(|passage| p.durees(passage, a, RYTHME)).map(|(f, t)| f + t).sum::<f64>();
            assert!((total(Some(a)) / total(None) - 1.0).abs() < 1e-6, "{pluie} % : ni plus, ni moins de changements");
        }
        assert_eq!([true, false].map(|m| p.poids(SOUVENT, m)), [1.0, 1.0]);
        // Une saison sèche, ou toute mouillée, reste comme elle est ; une saison déjà très humide n'est pas asséchée.
        let deluge = Allure { change: 100, pluie: 1_000 };
        for (mouille, part) in [(|_| false) as fn(u32) -> bool, |_| true].into_iter().zip([0.0, 1.0]) {
            let mut p = saison();
            p.mouiller(mouille);
            assert_eq!((p.pluie, p.poids(deluge, true), p.poids(deluge, false)), (part, 1.0, 1.0));
        }
        let mut p = saison();
        p.mouiller(|t| t != BRUME);
        assert!(p.pluie > PLUIE_MAX && p.poids(deluge, true) == 1.0);
    }

    #[test]
    fn l_horloge_du_jeu() {
        assert_eq!(position([4, 1, 0, 1970, 0, 0, 0, 0], 0, 0.0), Some((0, 0)));
        let soir = [1, 28, 11, 2026, 19, 45, 10, 250];
        let attendu = 20_815 * 86_400 + 19 * 3_600 + 45 * 60 + 10;
        assert_eq!(position(soir, 0, 0.0), Some((attendu, 250)));
        assert_eq!(position(soir, 3, 0.25), Some((attendu + 3 * 86_400 + 21_600, 250)));
        assert_eq!(position(soir, -3, -0.25), Some((attendu - 3 * 86_400 - 21_600, 250)));
        // Le 29 février compte, et 2100 n'en a pas.
        for (annee, mois, jour, attendu) in [(2024, 2, 29, 19_782), (2024, 3, 1, 19_783), (2100, 3, 1, 47_541)] {
            assert_eq!(jours_depuis_1970(annee, mois, jour), attendu);
        }
        for faux in [
            [0; 8],
            [1, 28, 12, 2026, 0, 0, 0, 0],
            [1, 0, 11, 2026, 0, 0, 0, 0],
            [1, 28, 11, 2026, 24, 0, 0, 0],
            [1, 28, 11, 2026, 0, 0, 0, 1_000],
        ] {
            assert_eq!(position(faux, 0, 0.0), None, "{faux:?}");
        }
        assert_eq!(position(soir, i32::MIN, 0.0), None);
        assert_eq!(position(soir, 0, f32::NAN), None);
    }

    /// Calculé à la main, d'après les opérations du jeu.
    #[test]
    fn le_calcul_du_jeu() {
        let journees = || vec![journee(&[(0.25, 1), (0.5, 2), (1.0, 3)]), journee(&[(0.5, 5), (0.995, 4)])];
        let p = Programme::neuf(journees(), vec![0, 1], 0.4, false).unwrap();
        let a = |jour: i64, h: i64, m: i64| p.comme_le_jeu((jour * 24 + h) * 3_600 + m * 60, 0);
        let voir = |c: Ciel| (c.avant, c.apres, (c.fondu * 1_000.0).round());
        assert_eq!(voir(a(0, 1, 12)), (4, 1, 500.0));
        assert_eq!(voir(a(0, 6, 0)), (1, 2, 0.0));
        assert_eq!(voir(a(0, 7, 12)), (1, 2, 500.0));
        assert_eq!(voir(a(0, 9, 0)), (1, 2, 1_000.0));
        assert_eq!(voir(a(2, 7, 12)), (1, 2, 500.0), "la liste recommence");
        assert_eq!(voir(a(1, 2, 24)), (3, 5, 500.0));
        assert_eq!(voir(a(1, 23, 55)), (0, 0, 0.0), "le trou avant minuit");
        // Adouci : lent au départ et à l'arrivée.
        let p = Programme::neuf(journees(), vec![0, 1], 0.4, true).unwrap();
        for (minutes, attendu) in [(36, 156.0), (72, 500.0), (108, 844.0), (200, 1_000.0)] {
            assert_eq!(voir(p.comme_le_jeu((6 * 60 + minutes) * 60, 0)), (1, 2, attendu));
        }
        // Son défaut du premier jour, avec trois jours : il va chercher le temps d'avant dans ce même jour.
        let p = Programme::neuf(journees(), vec![0, 0, 1], 0.4, false).unwrap();
        assert_eq!(p.comme_le_jeu(60, 0).avant, 3);
        assert_eq!(p.ciel(60.0).avant, 4);
    }

    #[test]
    fn notre_lecture_est_celle_du_jeu() {
        for (fondu, adouci) in [(0.35, false), (0.35, true), (1.0, false), (0.0, false)] {
            let p = Programme::neuf(trois_jours(), vec![0, 1, 2], fondu, adouci).unwrap();
            for minute in 0..6 * 24 * 60 {
                let s = MIDI as i64 + minute * 60 + 7;
                let (jeu, nous) = (p.comme_le_jeu(s, 0), p.ciel(s as f64));
                assert!(ecart(jeu, nous) < 0.002, "{minute} : {jeu:?} {nous:?}");
            }
        }
    }

    #[test]
    fn les_moments_de_suite_ne_font_qu_un_temps() {
        let p = saison();
        let temps: Vec<_> = p.passages.iter().map(|p| p.temps).collect();
        assert_eq!(temps, [AVERSE, SOLEIL, NUAGES, ORAGE, NUAGES, BRUME, SOLEIL, PLUIE, SOLEIL]);
        let jours: Vec<_> = p.passages.iter().map(|p| ((p.fin - p.debut) / JOUR * 100.0).round() as i32).collect();
        assert_eq!(jours, [10, 105, 10, 15, 30, 25, 55, 10, 40], "le soleil passe minuit, et la fin de la liste");
        for (i, passage) in p.passages.iter().enumerate() {
            let avant = p.passages[(i + 8) % 9];
            assert_eq!((passage.avant, passage.debut), (avant.temps, if i == 0 { 0.3f32 as f64 * JOUR } else { avant.fin }));
            assert!(passage.fin_fondu > passage.debut && passage.fin_fondu < passage.fin);
        }
        let seul = Programme::neuf(vec![journee(&[(0.5, SOLEIL), (1.0, SOLEIL)])], vec![0, 0], 0.35, false).unwrap();
        assert!(!seul.change() && p.change());
        assert_eq!(parts(seul.ciel(MIDI)), parts(seul.comme_le_jeu(MIDI as i64, 0)));
    }

    #[test]
    fn un_programme_impossible_est_refuse() {
        let neuf = |journees: Vec<Vec<Moment>>, jours: &[usize], fondu| {
            Programme::neuf(journees, jours.to_vec(), fondu, false).is_ok()
        };
        let bonne = || journee(&[(0.5, SOLEIL), (1.0, AVERSE)]);
        assert!(neuf(vec![bonne()], &[0], 0.35));
        assert!(!neuf(vec![bonne()], &[], 0.35));
        assert!(!neuf(vec![bonne()], &[0, 1], 0.35));
        assert!(!neuf(vec![bonne(), Vec::new()], &[0, 1], 0.35));
        assert!(!neuf(vec![journee(&[(0.5, SOLEIL), (0.4, AVERSE)])], &[0], 0.35));
        for fin in [f32::NAN, f32::INFINITY, -0.1, 24.0] {
            assert!(!neuf(vec![journee(&[(fin, SOLEIL)])], &[0], 0.35), "{fin}");
        }
        for fondu in [f32::NAN, -0.1, 1.1] {
            assert!(!neuf(vec![bonne()], &[0], fondu), "{fondu}");
        }
    }

    /// Six heures réelles, trois jours du jeu : à N %, N % des changements d'origine, les mêmes temps dans le même ordre, sans
    /// un saut, et jamais un temps de moins de quarante-cinq secondes.
    #[test]
    fn le_temps_change_plus_souvent_et_reste_doux() {
        let mut naturels = Vec::new();
        for change in [100, 150, 200, 300, 450, 600, 1_000] {
            let mut jeu = FauxJeu::neuf(Allure::neuve((change, 100)));
            jeu.passer(6.0 * 3_600.0);
            assert!(jeu.saut < 0.02, "{change} % : un saut de {}", jeu.saut);
            let changements = jeu.changements();
            let attendu = usize::from(change) * 9 / 100;
            assert!(changements.len().abs_diff(attendu) <= 2, "{change} % : {} au lieu de {attendu}", changements.len());
            let suite: Vec<_> = changements.iter().map(|c| (c.0, c.1)).collect();
            if naturels.is_empty() {
                naturels = suite;
            } else {
                assert_eq!(suite[..naturels.len()], naturels[..], "{change} % : le même ordre");
            }
            assert!(changements[1..].iter().all(|c| c.2 >= COURT - 1.0), "{change} % : {changements:?}");
        }
    }

    /// Une partie de douze heures : la pluie prend la part demandée, sans changer le nombre des changements, et le ciel ne
    /// saute pas. À 100 % des changements, l'avance passe sous zéro et y revient.
    #[test]
    fn il_pleut_plus_ou_moins_sans_un_saut() {
        for (change, pluie, part) in [(100, 50, 0.058), (100, 200, 0.233), (100, 1_000, 0.75), (300, 300, 0.35), (600, 1_000, 0.75)] {
            let mut jeu = FauxJeu::neuf(Allure::neuve((change, pluie)));
            let (mut mouillees, mut basse) = (0_u32, 0.0_f64);
            const IMAGES: u32 = 12 * 3_600 * 5;
            for _ in 0..IMAGES {
                jeu.image(0.2);
                let c = jeu.ciel;
                mouillees += u32::from(mouille(c.apres));
                basse = basse.min(jeu.suivi.avance);
            }
            let vue = f64::from(mouillees) / f64::from(IMAGES);
            assert!((vue - part).abs() < 0.04, "{change} %, {pluie} % : {vue} au lieu de {part}");
            assert!(jeu.saut < 0.02, "{change} %, {pluie} % : un saut de {}", jeu.saut);
            let attendu = usize::from(change) * 18 / 100;
            assert!(jeu.changements().len().abs_diff(attendu) <= 3, "{change} %, {pluie} % : {}", jeu.changements().len());
            assert_eq!(basse < 0.0, change == 100, "{change} %, {pluie} % : {basse}");
        }
    }

    /// Un curseur qu'on fait glisser en pleine partie : le ciel ne saute jamais.
    #[test]
    fn le_curseur_glisse_sans_un_saut() {
        let mut jeu = FauxJeu::neuf(Some(SOUVENT));
        jeu.passer(1_800.0);
        for (change, pluie) in [(1_000, 100), (100, 1_000), (100, 50), (550, 400), (150, 100), (1_000, 1_000), (300, 100)] {
            jeu.allure = Allure::neuve((change, pluie));
            jeu.passer(400.0);
            assert!(jeu.saut < 0.02, "{change} %, {pluie} % : un saut de {}", jeu.saut);
        }
    }

    #[test]
    fn une_mission_qui_choisit_son_temps_le_garde() {
        let mut jeu = FauxJeu::neuf(Some(SOUVENT));
        jeu.passer(1_800.0);
        assert!(jeu.suivi.avance > 0.0);
        jeu.regard.mission = true;
        jeu.passer(60.0);
        let avant = jeu.suivi.avance;
        jeu.passer(60.0);
        assert!(jeu.suivi.avance > avant, "une mission qui ne s'occupe pas du temps ne change rien");

        // Une transition, puis le temps imposé : rien n'est écrit.
        jeu.regard.transition = Some(ORAGE);
        let avance = jeu.suivi.avance;
        jeu.passer(45.0);
        assert_eq!(jeu.suivi.avance, avance);
        jeu.regard.transition = None;
        jeu.imposer(ORAGE);
        let ciel = jeu.ciel;
        jeu.passer(300.0);
        assert_eq!((jeu.ciel, jeu.suivi.ecrit), (ciel, None));

        // Elle le rend : on repart de l'orage, au rythme du jeu jusqu'à la fin de la mission.
        jeu.rendre();
        jeu.image(0.1);
        assert!(parts(jeu.ciel)[ORAGE as usize] > 0.98, "{:?}", jeu.ciel);
        jeu.saut = 0.0;
        jeu.passer(600.0);
        assert_eq!((jeu.suivi.avance, jeu.ciel), (0.0, jeu.regard.calcul));
        jeu.regard.mission = false;
        jeu.passer(600.0);
        assert!(jeu.suivi.avance > 0.0 && jeu.saut < 0.02);
        let sien = |n: &Nouvelle| matches!(n, Nouvelle::Impose { mission: true, vers: ORAGE, .. } | Nouvelle::Rendu { de: ORAGE, .. });
        assert_eq!(jeu.nouvelles.iter().filter(|n| sien(n)).count(), 2);
    }

    #[test]
    fn un_temps_donne_sans_l_imposer_se_voit_tout_de_suite() {
        let mut jeu = FauxJeu::neuf(Some(TRES_SOUVENT));
        jeu.passer(1_800.0);
        // Le jeu décale son programme d'un coup, sans passer par un temps imposé.
        jeu.imposer(ORAGE);
        jeu.rendre();
        jeu.image(0.1);
        assert!(parts(jeu.ciel)[ORAGE as usize] > 0.98, "{:?}", jeu.ciel);
        // Et quand son programme y était déjà, seul le témoin le dit.
        jeu.passer(600.0);
        assert!(jeu.suivi.avance > 0.0);
        jeu.regard.repris = true;
        jeu.regard.mission = true;
        jeu.image(0.0);
        assert_eq!((jeu.suivi.avance, jeu.ciel), (0.0, jeu.regard.calcul));
        jeu.passer(60.0);
        assert_eq!(jeu.suivi.avance, 0.0, "la mission l'a choisi");
    }

    #[test]
    fn une_cinematique_ne_fait_pas_perdre_le_fil() {
        let mut jeu = FauxJeu::neuf(Some(TRES_SOUVENT));
        jeu.passer(3_000.0);
        jeu.attendre(BRUME);
        // Elle impose un temps, puis l'efface sans recaler le programme.
        jeu.regard.mission = true;
        jeu.regard.decor = true;
        jeu.imposer(ORAGE);
        jeu.passer(20.0);
        jeu.regard.impose = None;
        jeu.regard.decor = false;
        jeu.image(0.1);
        assert!(parts(jeu.ciel)[BRUME as usize] > 0.98, "{:?}", jeu.ciel);
        let avance = jeu.suivi.avance;
        jeu.passer(60.0);
        assert!(jeu.suivi.avance > avance, "c'est la cinématique qui a choisi, pas la mission");

        // Mais si le jeu en est lui-même à ce temps-là, on le garde.
        let naturel = jeu.regard.calcul.domine();
        jeu.imposer(naturel);
        jeu.image(0.1);
        jeu.regard.impose = None;
        jeu.image(0.0);
        assert_eq!((jeu.suivi.avance, jeu.ciel.domine()), (0.0, naturel));
    }

    #[test]
    fn le_jeu_fige_mene_ou_mis_a_une_autre_heure() {
        let mut jeu = FauxJeu::neuf(Some(SOUVENT));
        jeu.passer(1_800.0);
        let (ciel, avance) = (jeu.ciel, jeu.suivi.avance);
        assert!(avance > 0.0);
        jeu.regard.autre = true;
        jeu.passer(60.0);
        assert_eq!((jeu.ciel, jeu.suivi.avance, jeu.suivi.ecrit), (ciel, avance, None), "figé");
        jeu.regard.autre = false;
        jeu.image(0.1);
        assert!(jeu.suivi.avance >= avance);

        // Il ne calcule rien pendant un moment (un chargement) : on n'y touche pas.
        let ciel = jeu.ciel;
        jeu.arrete = true;
        jeu.passer(5.0);
        assert_eq!(jeu.ciel, ciel);
        jeu.arrete = false;

        // Dormir, un voyage, une partie rechargée : on repart de l'heure neuve.
        for saut in [8.0 * 3_600.0, -5.0 * JOUR] {
            jeu.passer(300.0);
            assert!(jeu.suivi.avance > 0.0);
            jeu.horloge += saut;
            jeu.image(0.0);
            assert_eq!((jeu.suivi.avance, jeu.ciel), (0.0, jeu.regard.calcul));
        }
        // Un petit pas en arrière, lui, ne change rien.
        jeu.passer(300.0);
        let avance = jeu.suivi.avance;
        jeu.horloge -= 60.0;
        jeu.image(0.0);
        assert_eq!(jeu.suivi.avance, avance);
    }

    /// Après « ce temps, puis retour au programme », le jeu montre en entier le temps où il retombe jusqu'à la fin du fondu.
    #[test]
    fn le_temps_retrouve_ne_repart_pas_en_arriere() {
        let mut jeu = FauxJeu::neuf(Some(TRES_SOUVENT));
        while !(jeu.regard.calcul.apres == ORAGE && jeu.regard.calcul.fondu > 0.2) {
            jeu.image(0.1);
        }
        let fin = jeu.p.fin_du_fondu(jeu.regard.naturel).unwrap();
        jeu.regard.transition = Some(ORAGE);
        jeu.passer(5.0);
        jeu.regard.transition = None;
        jeu.regard.maintien = fin as i32;
        jeu.image(0.1);
        assert_eq!(parts(jeu.ciel)[ORAGE as usize], 1.0);
        jeu.saut = 0.0;
        while parts(jeu.ciel)[ORAGE as usize] == 1.0 {
            jeu.image(0.1);
        }
        assert_eq!(jeu.ciel.avant, ORAGE, "on ne voit plus son arrivée, seulement son départ");
        jeu.passer(120.0);
        assert!(jeu.saut < 0.02 && jeu.suivi.avance > 0.0);
    }

    #[test]
    fn si_le_jeu_ecrit_autre_chose_on_s_efface() {
        let mut jeu = FauxJeu::neuf(Some(SOUVENT));
        jeu.passer(1_800.0);
        let autre = Ciel { avant: BRUME, apres: PLUIE, fondu: 0.123 };
        jeu.autre_chose = Some(autre);
        for image in 1..=10 {
            jeu.image(0.1);
            assert_eq!(jeu.ciel == autre, image > ECARTS, "{image}");
        }
        assert_eq!(jeu.suivi.avance, 0.0);
        jeu.autre_chose = None;
        jeu.passer(60.0);
        assert!(jeu.suivi.avance > 0.0 && jeu.suivi.ecarts == 0);
        // Trop de fois, et on n'essaie plus : c'est qu'on ne sait pas lire ce programme-là.
        for perte in 2..=PERTES {
            jeu.autre_chose = Some(autre);
            jeu.passer(1.0);
            jeu.autre_chose = None;
            jeu.passer(60.0);
            assert_eq!(jeu.suivi.avance > 0.0, perte < PERTES, "{perte}");
        }

        // L'horloge qui bouge pendant qu'on regarde ne compte pas pour un écart.
        let mut jeu = FauxJeu::neuf(Some(TRES_SOUVENT));
        jeu.en_retard = true;
        let mut avance = 0.0;
        for _ in 0..6 * 3_600 * 5 {
            jeu.image(0.2);
            assert!(jeu.suivi.avance >= avance && jeu.saut < 0.02);
            avance = jeu.suivi.avance;
        }
    }

    #[test]
    fn le_rythme_se_mesure() {
        let mut r = Rythme::default();
        for _ in 0..200 {
            r.note(0.1, 3.0);
        }
        assert!((r.valeur - 30.0).abs() < 0.5, "{}", r.valeur);
        // En pause, ou après un saut, rien n'est mesuré.
        for (reel, jeu) in [(0.1, 0.0), (5.0, 60.0), (0.1, 28_800.0), (0.1, -60.0)] {
            for _ in 0..300 {
                r.note(reel, jeu);
            }
            assert!((r.valeur - 30.0).abs() < 0.5, "{reel} {jeu} : {}", r.valeur);
        }
    }

    #[test]
    fn les_noms_et_les_lignes_du_journal() {
        let noms = nommer([0x57F5_3C65, 0x8A3B_C54C, 0x7C1C_4A13, 0x4827_7893, 0x1234_5678].into_iter());
        assert_eq!(noms.iter().map(|n| n.mouille).collect::<Vec<_>>(), [false, true, true, true, false]);
        assert_eq!((noms[1].anglais.as_str(), noms[4].anglais.as_str()), ("Shower", "Weather 4"));
        // Ceux que le journal du 29 décembre 2026 appelait « Temps 22 », « 65 », « 68 » et « 70 », par l'empreinte du jeu.
        let retrouves = nommer([0x600E_B461, 0x99B2_C992, 0xA710_CC6B, 0x338D_5A98].into_iter());
        let clairs: Vec<_> = retrouves.iter().map(|n| n.clair.as_str()).collect();
        assert_eq!(clairs, ["Brume", "Grand beau temps", "Nuages épars", "Couvert lumineux"]);
        let exacts: Vec<_> = noms.iter().map(|n| n.exact.as_str()).collect();
        assert_eq!(exacts[..3], ["Soleil [am_sunny]", "Averse [am_shower_clear_au]", "Orage [thunderstorm]"]);
        assert_eq!(exacts[3..], ["Tempête tropicale [am_tropical_storm_su]", "Temps 4 [12345678]"]);
        let mut empreintes: Vec<_> = NOMS.iter().map(|n| joaat(n.0)).collect();
        empreintes.sort_unstable();
        empreintes.dedup();
        assert_eq!(empreintes.len(), NOMS.len());

        for (secondes, attendu) in [(0.4, "0 s"), (89.0, "89 s"), (100.0, "2 min"), (3_600.0, "60 min"), (7_500.0, "2 h 05")] {
            assert_eq!(duree(secondes), attendu);
        }
        assert_eq!(
            raconter(Nouvelle::Change { de: 0, vers: 1, reel: 400.0, jeu: 15_000.0 }, &noms),
            "Soleil [am_sunny] → Averse [am_shower_clear_au] ; tenu 7 min (4 h 10 de jeu)"
        );
        assert_eq!(
            raconter(Nouvelle::Impose { de: 1, vers: 2, reel: 45.0, mission: true }, &noms),
            "Averse [am_shower_clear_au] → Orage [thunderstorm], choisi par la mission ; tenu 45 s"
        );
        let f4 = raconter(Nouvelle::Impose { de: 1, vers: 2, reel: 45.0, mission: false }, &noms);
        assert!(f4.contains("choisi dans le menu F4 ou par le jeu"), "{f4}");
        assert!(raconter(Nouvelle::Rendu { de: 2, vers: 99, reel: 45.0 }, &noms).contains("un temps inconnu"));
    }

    #[test]
    fn un_temps_impose_qui_dure_est_dit_une_fois() {
        let mut jeu = FauxJeu::neuf(Some(SOUVENT));
        jeu.imposer(PLUIE);
        jeu.passer(3.0 * LONGTEMPS);
        assert_eq!(jeu.nouvelles.iter().filter(|n| matches!(n, Nouvelle::Dure { temps: PLUIE, .. })).count(), 1);
    }

    #[test]
    fn le_bilan_d_une_saison() {
        let noms = nommer([0x614A_1F91, 0x30FD_AF5C, 0x45FE_30AC, 0x54A6_9840, 0x7C1C_4A13, 0x5974_E8E5].into_iter());
        let [saison_dite, durees, places] = bilan(&saison(), &noms, RYTHME, SOUVENT);
        assert!(saison_dite.contains("3 jours, 9 temps à la suite, fondu 35 %"), "{saison_dite}");
        assert!(saison_dite.contains("va 12 fois plus vite que la vraie, une de ses journées dure 2 h 00"), "{saison_dite}");
        assert!(durees.contains("tient 30 min (de 12 min à 2 h 06), soit 1.5 changements par heure et 12 %"), "{durees}");
        assert!(durees.contains("à 300 % et 100 % de pluie : 10 min (de 4 min à 42 min), 4.5 par heure et 12 %"), "{durees}");
        assert!(places.contains("Soleil 67/67, Nuageux 13/13, Brume 8/8"), "{places}");
        // Deux fois plus de pluie, et une horloge deux fois plus rapide : un temps tient deux fois moins longtemps.
        let [_, durees, places] = bilan(&saison(), &noms, 2.0 * RYTHME, Allure { change: 100, pluie: 200 });
        assert!(durees.contains("tient 15 min (de 6 min à 63 min), soit 3.0 changements par heure et 12 %"), "{durees}");
        assert!(durees.ends_with("3.0 par heure et 23 %"), "{durees}");
        assert!(places.contains("Orage 5/10"), "{places}");
    }

    /// Les deux langues, et tout tient sur la ligne du menu F10.
    #[test]
    fn la_ligne_d_etat() {
        let jeu = FauxJeu::neuf(Some(SOUVENT));
        // Un temps de chaque nom, dans l'ordre : le plus long d'une langue tombe forcément sur un des six de la saison.
        let tous: Vec<Vec<Nom>> = NOMS.chunks(6).map(|n| nommer((0..6).map(|i| joaat(n[i % n.len()].0)))).collect();
        for noms in tous {
            let mut etat = Etat { allure: Some(Allure { change: 300, pluie: 200 }), regard: Some(jeu.regard), ..Etat::default() };
            etat.programme = Some((saison(), noms));
            let mut phrases = Vec::new();
            let mut dire = |etat: &Etat| {
                for (pluie, en) in [(false, false), (false, true), (true, false), (true, true)] {
                    phrases.push(etat.phrase(pluie, en));
                }
            };
            dire(&etat);
            for (mission, choisi) in [(false, false), (true, false), (true, true)] {
                for impose in (0..6).map(Some).chain([None]) {
                    (etat.regard.as_mut().unwrap().impose, etat.regard.as_mut().unwrap().mission) = (impose, mission);
                    etat.suivi.choisi = choisi;
                    // F4 n'est nommé que s'il est là, et que c'est à lui de rendre le temps.
                    for menu_de_mods in [false, true] {
                        etat.menu_de_mods = menu_de_mods;
                        dire(&etat);
                        let vers_f4 = menu_de_mods && !mission && impose.is_some();
                        assert_eq!([false, true].map(|en| etat.phrase(false, en).contains("F4")), [vers_f4; 2]);
                    }
                }
            }
            etat.regard.as_mut().unwrap().autre = true;
            dire(&etat);
            etat.programme = None;
            dire(&etat);
            etat.calme = CALME + 1;
            dire(&etat);
            for phrase in phrases {
                assert!(!phrase.is_empty() && phrase.chars().count() <= 74, "{} : {phrase}", phrase.chars().count());
            }
        }
        // Un même nom deux fois de suite n'est pas un changement : on dit le suivant.
        let p = saison();
        let (suivant, dans) = p.ensuite(p.passages[0].debut, SOUVENT, RYTHME, |a, b| a == b);
        let (autre, plus_tard) = p.ensuite(p.passages[0].debut, SOUVENT, RYTHME, |a, b| a == b || b == SOLEIL);
        assert_eq!((suivant, autre), (SOLEIL, NUAGES));
        assert!(plus_tard > dans + 2_000.0, "{dans} puis {plus_tard}");
    }

    /// La parole entre le menu de mods et ici.
    #[test]
    fn le_menu_de_mods_demande_et_nous_repondons() {
        assert_eq!(menu::lire("7;300;150"), Some((7, 300, 150)));
        assert_eq!(menu::lire(" 7 ; 300 ; 150 "), Some((7, 300, 150)));
        for faux in ["", "7", "7;300", "7;300;150;1", "7;300%;150", "-7;300;150", "7;99999;100", ";;"] {
            assert_eq!(menu::lire(faux), None, "{faux:?}");
        }
        // Un curseur qui glisse : une seule demande, une fois lâché, et jamais deux fois la même.
        let mut e = menu::Ecoute::default();
        let regards = [None, Some((1, 150, 100)), Some((2, 200, 100)), Some((3, 250, 100)), Some((3, 250, 100)), Some((3, 250, 100))];
        assert_eq!(regards.map(|d| e.regard(d)), [None, None, None, None, Some((3, 250, 100)), None]);
        assert!(e.reponse().starts_with("3;"), "{}", e.reponse());
        assert_eq!([Some((4, 250, 100)), Some((4, 250, 100))].map(|d| e.regard(d)), [None, Some((4, 250, 100))]);
        assert_eq!([None, Some((4, 250, 100))].map(|d| e.regard(d)), [None, None]);
    }

    /// La mémoire du jeu pour de faux : ses valeurs, et ses tables à côté.
    struct Memoire {
        image: Vec<u64>,
        site: Site,
        horloge: i64,
        p: Programme,
        /// Ses tables : les noms, les années, les saisons, les jours, les journées, puis les moments et leurs heures.
        tables: Vec<Vec<u64>>,
    }

    fn deux_mots(a: u32, b: u32) -> u64 {
        u64::from(a) | u64::from(b) << 32
    }

    impl Memoire {
        fn neuve() -> Self {
            let paires = |mots: &[u32]| -> Vec<u64> {
                mots.chunks(2).map(|m| deux_mots(m[0], m.get(1).copied().unwrap_or(0))).collect()
            };
            let ici = |t: &Vec<u64>| t.as_ptr() as u64;
            let mut noms = vec![0u64; 6 * TYPE_STRIDE / 8];
            for (n, nom) in ["sunny", "clouds", "am_shower", "rain", "thunderstorm", "misty"].into_iter().enumerate() {
                noms[n * TYPE_STRIDE / 8] = joaat(nom).into();
            }
            let mut tables = vec![noms];
            // Une journée de trop, que la saison n'utilise pas, et qui ne se lit pas.
            let mut journees = vec![0u64; 4 * 10];
            for (n, j) in trois_jours().iter().enumerate() {
                let temps = paires(&j.iter().map(|m| m.temps).collect::<Vec<_>>());
                let fins = paires(&j.iter().map(|m| m.fin.to_bits()).collect::<Vec<_>>());
                journees[n * 10 + 4..n * 10 + 8].copy_from_slice(&[ici(&temps), j.len() as u64, ici(&fins), j.len() as u64]);
                tables.extend([temps, fins]);
            }
            let jours = paires(&[0, 1, 2]);
            // La seconde saison de la seconde année.
            let mut saisons = vec![0u64; 2 * 5];
            saisons[5..8].copy_from_slice(&[0, ici(&jours), 3]);
            let mut annees = vec![0u64; 2 * 3];
            annees[3..6].copy_from_slice(&[0, ici(&saisons), 2]);
            let mut image = vec![0u64; 64];
            let jeu = WeatherGlobals {
                day_offset: 0x30,
                time_offset: 0x34,
                over_type_idx: 0x38,
                over_dur_ms: 0x3C,
                hold_until_epoch_sec: 0x40,
                force_type_idx: 0x44,
                freeze_weather: 0x48,
                on_mission_flag: 0x49,
                override_type_idx: 0x4C,
                script_trans_prev: 0x50,
                script_trans_next: 0x54,
                transition_frac: 0x58,
                over_rem_ms: 0x5C,
                day_patterns_ptr: 0x60,
                day_patterns_count: 0x68,
                weather_sets_ptr: 0x70,
                weather_set_count: 0x78,
                active_cycle_idx: 0x7C,
                active_season_idx: 0x80,
                atmos_preset_mgr_ptr: 0x88,
                clock: 0x90,
                ..connu().globals
            };
            let base = image.as_mut_ptr() as usize;
            let site = Site { base, jeu, nombre: 0x10, temps: 0x18, sortie: 0x20, adouci: 0x2C };
            let mut m = Self { image, site, horloge: MIDI as i64, p: saison(), tables: Vec::new() };
            let pointeurs = [(0x18, ici(&tables[0])), (0x60, ici(&journees)), (0x70, ici(&annees))];
            for (ou, valeur) in pointeurs {
                m.image[ou / 8] = valeur;
            }
            m.mettre(0x10, 6);
            m.mettre(0x68, 4);
            m.mettre(0x78, 2);
            m.mettre(0x7C, 1);
            m.mettre(0x80, 1);
            m.mettre(0x58, 0.35f32.to_bits());
            for ou in [0x38, 0x44, 0x4C, 0x50, 0x54] {
                m.mettre(ou, u32::MAX);
            }
            m.mettre(0x3C, 45.0f32.to_bits());
            tables.extend([journees, jours, saisons, annees]);
            m.tables = tables;
            m
        }

        fn mettre(&mut self, ou: usize, valeur: u32) {
            let mot = &mut self.image[ou / 8];
            let decale = ou % 8 * 8;
            *mot = *mot & !(0xFFFF_FFFF << decale) | u64::from(valeur) << decale;
        }

        fn mot(&self, ou: usize) -> u32 {
            (self.image[ou / 8] >> (ou % 8 * 8)) as u32
        }

        /// Une image du jeu : il avance son horloge et écrit son temps, si personne n'en impose un.
        fn le_jeu(&mut self) {
            self.horloge += 1;
            let (jour, s) = (self.horloge.div_euclid(86_400) - 20_815 + 28, self.horloge.rem_euclid(86_400) as u32);
            for (n, valeur) in [1, jour as u32, 11, 2026, s / 3_600, s / 60 % 60, s % 60, 0].into_iter().enumerate() {
                self.mettre(0x90 + n * 4, valeur);
            }
            if self.mot(0x44) == u32::MAX {
                let ciel = self.p.comme_le_jeu(self.horloge, 0);
                for (n, valeur) in [ciel.avant, ciel.apres, ciel.fondu.to_bits()].into_iter().enumerate() {
                    self.mettre(0x20 + n * 4, valeur);
                }
            }
        }

        /// La nôtre, juste après.
        fn nous(&mut self, etat: &mut Etat, allure: Option<Allure>, reel: f64) {
            // SAFETY: cette mémoire est à nous, sur ce fil, et ses tables vivent autant qu'elle.
            unsafe { etat.image(&self.site, allure, reel) };
        }

        fn ciel(&self) -> Ciel {
            Ciel { avant: self.mot(0x20), apres: self.mot(0x24), fondu: f32::from_bits(self.mot(0x28)) }
        }
    }

    fn connu() -> larp_game::hooks::Weather {
        crate::rain::supported(crate::subrender::RETAIL_1_0_2_1_BLAKE3).unwrap()
    }

    /// Les octets du jeu qui changent : ses trois valeurs, et le témoin. Rien de plus, et rien du tout sur `original`.
    #[test]
    fn rien_d_autre_n_est_ecrit_dans_le_jeu() {
        let mut m = Memoire::neuve();
        let (mut etat, tables) = (Etat { menu_de_mods: true, ..Etat::default() }, m.tables.clone());
        let mut reel = 0.0;
        let mut passer = |m: &mut Memoire, etat: &mut Etat, allure: Option<Allure>, images: u32| {
            let mut change = false;
            for _ in 0..images {
                reel += 1.0 / RYTHME;
                m.le_jeu();
                let (ciel, avant) = (m.ciel(), m.image.clone());
                m.nous(etat, allure, reel);
                change |= m.ciel() != ciel;
                let permis = |mot: usize| matches!(mot * 8, 0x20 | 0x28 | 0x38);
                assert!((0..avant.len()).all(|mot| permis(mot) || m.image[mot] == avant[mot]));
                assert_eq!((m.mot(0x2C), m.mot(0x38)), ((avant[5] >> 32) as u32, avant[7] as u32));
            }
            change
        };
        assert!(!passer(&mut m, &mut etat, None, 300), "original : rien");
        assert_eq!(m.mot(0x3C), 45.0f32.to_bits());
        assert!(etat.tables.is_none() && etat.regard.is_none(), "rien n'est même lu");
        assert!(!passer(&mut m, &mut etat, Some(SOUVENT), CALME - 1));
        assert!(etat.programme.is_none(), "les tables viennent d'arriver");
        assert_eq!(etat.phrase(false, false), "Prêt : agit dès que la partie tourne.");
        assert!(passer(&mut m, &mut etat, Some(SOUVENT), 3_000));
        assert_eq!(m.mot(0x3C), TEMOIN);
        assert!(etat.phrase(false, false).contains(", puis "), "{}", etat.phrase(false, false));

        // Le jeu prend la main : son temps et sa durée à lui y sont, et y restent dès la première image.
        assert!(etat.suivi.ecrit.is_some());
        let sien = [(0x20, ORAGE), (0x24, ORAGE), (0x28, 1.0f32.to_bits())];
        for (ou, valeur) in sien.into_iter().chain([(0x38, ORAGE), (0x3C, 30.0f32.to_bits()), (0x44, ORAGE)]) {
            m.mettre(ou, valeur);
        }
        assert!(!passer(&mut m, &mut etat, Some(SOUVENT), 100));
        assert!(sien.iter().all(|&(ou, valeur)| m.mot(ou) == valeur));
        assert_eq!((m.mot(0x3C), etat.temoin), (30.0f32.to_bits(), None));
        assert_eq!(etat.phrase(false, false), "Temps imposé : Orage. Dans F4 : « Rendre la météo au jeu ».");
        m.mettre(0x38, u32::MAX);
        m.mettre(0x44, u32::MAX);
        assert!(passer(&mut m, &mut etat, Some(TRES_SOUVENT), 3_000));
        assert_eq!((m.mot(0x3C), etat.temoin), (TEMOIN, Some(30.0f32.to_bits())));

        // Éteint en pleine partie : dès cette image, tout est au jeu, son ancienne durée comprise.
        assert!(!passer(&mut m, &mut etat, None, 1));
        assert_eq!((m.mot(0x3C), etat.temoin), (30.0f32.to_bits(), None));
        assert!(!passer(&mut m, &mut etat, None, 300));
        assert_eq!(m.tables, tables);
    }

    /// Une heure de jeu, une horloge qui change sans cesse de vitesse, et un curseur qui glisse : les durées ne se redisent pas à
    /// tout bout de champ, et un réglage de passage n'est pas dit.
    #[test]
    fn le_journal_reste_court() {
        let (mut m, mut etat, mut reel) = (Memoire::neuve(), Etat::default(), 0.0);
        let mut passer = |etat: &mut Etat, images: u32, allure: &dyn Fn(u32) -> Allure| {
            for image in 0..images {
                reel += if image / 1_000 % 2 == 0 { 1.0 / 12.0 } else { 1.0 / 36.0 };
                m.le_jeu();
                m.nous(etat, Some(allure(image)), reel);
            }
            reel
        };
        let duree = passer(&mut etat, 60_000, &|_| SOUVENT);
        assert!(duree > 3_000.0 && etat.bilan.is_some_and(|(a, _, quand)| a == SOUVENT && quand > LONGTEMPS));
        assert!((8..60).contains(&etat.lignes), "{} lignes", etat.lignes);
        // De 100 à 1000 % en moins d'une seconde et demie par cran : rien de plus que les changements de temps.
        let avant = etat.lignes;
        passer(&mut etat, 190, &|image| Allure { change: 100 + (image / 10) as u16 * 50, pluie: 100 });
        assert!(etat.lignes - avant <= 2, "{} lignes", etat.lignes - avant);
        passer(&mut etat, 100, &|_| Allure { change: 1_000, pluie: 100 });
        assert!((4..=8).contains(&(etat.lignes - avant)), "{} lignes", etat.lignes - avant);
    }

    /// Tous les noms connus ont une famille, et les plus parlants ont la bonne ; chaque temps est entier.
    #[test]
    fn chaque_temps_a_sa_famille() {
        for (interne, clair, _) in NOMS {
            let parts = familles(interne);
            assert!((parts.iter().sum::<f32>() - 1.0).abs() < 1e-6 && parts.iter().all(|p| (0.0..=1.0).contains(p)), "{interne}");
            let premiere = (0..FAMILLES).rev().find(|&k| parts[k] >= 0.5).unwrap();
            let voulue = match clair {
                "Tonnerre" | "Éclairs" | "Orage" | "Ouragan" | "Tempête tropicale" | "Grêle" => hnh_couleurs::ORAGE,
                "Bruine" | "Pluie" | "Forte pluie" | "Averse" | "Grosse averse" => hnh_couleurs::PLUIE,
                "Brume" | "Brume sèche" | "Nappes de brume" | "Tempête de sable" => hnh_couleurs::BRUME,
                "Brouillard" | "Brouillard épais" | "Brouillard de mer" => hnh_couleurs::BRUME,
                "Nuageux" | "Couvert" | "Couvert sombre" | "Couvert lumineux" => hnh_couleurs::COUVERT,
                "Légèrement couvert" | "Gros nuages" => hnh_couleurs::COUVERT,
                "Soleil" | "Ciel dégagé" | "Grand beau temps" | "Soleil et nuages" | "Nuages épars" => hnh_couleurs::SOLEIL,
                autre => panic!("{interne} : {autre} n'est d'aucune famille"),
            };
            assert_eq!(premiere, voulue, "{interne} : {parts:?}");
        }
        let noms = nommer([joaat("am_fog_w"), 0x1234_5678].into_iter());
        assert_eq!((noms[0].parts[hnh_couleurs::BRUME], noms[1].parts), (1.0, [0.0; FAMILLES]));
    }

    /// L'ambiance lit le temps qu'on voit : le programme, un temps imposé, ou celui vers lequel le jeu va. Elle n'écrit rien.
    #[test]
    fn l_ambiance_lit_le_temps_qu_on_voit() {
        let mut m = Memoire::neuve();
        let mut lecteur = Lecteur::default();
        // SAFETY: cette mémoire est à nous, et ses tables vivent autant qu'elle.
        let mut lire = |m: &Memoire| unsafe { lecteur.lire(&m.site) };
        m.le_jeu();
        for (ou, valeur) in [(0x20, SOLEIL), (0x24, SOLEIL), (0x28, 1.0f32.to_bits())] {
            m.mettre(ou, valeur);
        }
        for _ in 1..CALME {
            assert_eq!(lire(&m), None, "la table vient d'arriver");
        }
        let que = |famille: usize| std::array::from_fn(|k| if k == famille { 1.0 } else { 0.0 });
        let midi = lire(&m).unwrap();
        // 20 815 jours après 1970 : le 28 décembre 2026, 362e jour.
        assert_eq!((midi.parts, midi.minute, midi.jour), (que(hnh_couleurs::SOLEIL), 720, 362));
        for (ou, valeur) in [(0x20, SOLEIL), (0x24, PLUIE), (0x28, 0.25f32.to_bits())] {
            m.mettre(ou, valeur);
        }
        let avant = m.image.clone();
        assert_eq!(lire(&m).unwrap().parts, [0.75, 0.0, 0.0, 0.25, 0.0]);
        // Un fondu abîmé vaut un fondu fini.
        m.mettre(0x28, f32::NAN.to_bits());
        assert_eq!(lire(&m).unwrap().parts, que(hnh_couleurs::PLUIE));
        m.mettre(0x28, 0.25f32.to_bits());
        // Vers l'orage, à mi-chemin ; puis imposé ; puis un autre, plus fort encore.
        for (ou, valeur) in [(0x38, ORAGE), (0x3C, 30.0f32.to_bits()), (0x5C, 15.0f32.to_bits())] {
            m.mettre(ou, valeur);
        }
        assert_eq!(lire(&m).unwrap().parts, [0.375, 0.0, 0.0, 0.125, 0.5]);
        for (ou, valeur) in [(0x38, u32::MAX), (0x3C, 45.0f32.to_bits()), (0x5C, 0), (0x44, ORAGE)] {
            m.mettre(ou, valeur);
        }
        assert_eq!(lire(&m).unwrap().parts, que(hnh_couleurs::ORAGE));
        m.mettre(0x4C, BRUME);
        assert_eq!(lire(&m).unwrap().parts, que(hnh_couleurs::BRUME));
        m.mettre(0x44, u32::MAX);
        m.mettre(0x4C, u32::MAX);
        assert_eq!(m.image, avant, "rien n'est écrit");
        // Un temps hors de la table ne change rien à l'image, une horloge pas encore à l'heure non plus.
        m.mettre(0x44, 99);
        assert_eq!(lire(&m).unwrap().parts, [0.0; FAMILLES]);
        m.mettre(0x90 + 3 * 4, 0);
        assert_eq!(lire(&m), None);
        // Des tables qui ne se lisent pas : rien, et sans fin.
        let mut abimee = Memoire::neuve();
        abimee.mettre(0x1C, 0x7FFF_FFFF);
        assert!((0..200).all(|_| lire(&abimee).is_none()));
    }

    /// Un temps imposé juste après une perte laisse le compte des écarts tel quel : une ligne au journal, pas une par image.
    #[test]
    fn la_perte_ne_se_dit_qu_une_fois() {
        let mut m = Memoire::neuve();
        let mut etat = Etat::default();
        let mut reel = 0.0;
        let mut passer = |m: &mut Memoire, etat: &mut Etat, images: u32, autre: bool| {
            for _ in 0..images {
                reel += 1.0 / RYTHME;
                m.le_jeu();
                if autre {
                    for (ou, valeur) in [(0x20, BRUME), (0x24, PLUIE), (0x28, 0.123f32.to_bits())] {
                        m.mettre(ou, valeur);
                    }
                }
                m.nous(etat, Some(SOUVENT), reel);
            }
        };
        passer(&mut m, &mut etat, 3_000, false);
        assert_eq!(etat.suivi.ecarts, 0);
        passer(&mut m, &mut etat, ECARTS + 1, true);
        assert_eq!(etat.suivi.ecarts, ECARTS + 1);
        m.mettre(0x44, ORAGE);
        passer(&mut m, &mut etat, 2, false);
        let lignes = etat.lignes;
        passer(&mut m, &mut etat, 200, false);
        assert_eq!((etat.suivi.ecarts, etat.lignes), (ECARTS + 1, lignes));
    }

    /// Ce qu'un autre fil du jeu écrit entre notre lecture et notre écriture reste.
    #[test]
    fn un_temps_impose_entre_temps_n_est_pas_recouvert() {
        let (vu, neuf) = (Ciel { avant: 1, apres: 2, fondu: 0.5 }, Ciel { avant: 2, apres: 3, fondu: 0.25 });
        let impose = Ciel { avant: ORAGE, apres: ORAGE, fondu: 1.0 };
        let mut la = vu;
        // SAFETY: une variable à nous.
        assert!(unsafe { remplacer(&mut la, vu, neuf) } && la == neuf);
        la = impose;
        assert!(!unsafe { remplacer(&mut la, vu, neuf) } && la == impose);
    }

    #[test]
    fn des_tables_abimees_sont_refusees() {
        // SAFETY: cette mémoire est à nous, et ses tables vivent autant qu'elle.
        let lire = |m: &Memoire| unsafe { m.site.lire(&m.site.tables()).map(|(p, noms)| (p.passages, noms.len())) };
        let mut bonne = Memoire::neuve();
        assert_eq!(lire(&bonne), Ok((saison().passages, 6)));
        // Une sorte de pluie ou d'orage mouille un temps dont le nom n'en dit rien. Une adresse abîmée, rien.
        let sortes = [joaat("thunderstorm"), joaat("sunny")];
        let brume = |m: &Memoire| lire(m).unwrap().0.iter().find(|p| p.temps == BRUME).unwrap().mouille;
        for (sorte, attendu) in [(&raw const sortes[0] as u64, true), (&raw const sortes[1] as u64, false), (0x10, false)] {
            bonne.tables[0][(BRUME as usize * TYPE_STRIDE + TYPE_KIND) / 8] = sorte;
            assert_eq!(brume(&bonne), attendu, "{sorte:#x}");
        }
        for (ou, valeur) in [
            (0x10, 0),          // aucun temps
            (0x10, 5),          // une journée en a un qui n'existe pas
            (0x10, TEMPS + 1),  // beaucoup trop
            (0x68, 2),          // un jour hors de la liste des journées
            (0x7C, 2),          // une année de trop
            (0x7C, 0),          // une année vide
            (0x80, 2),          // une saison de trop
            (0x80, 0),          // une saison vide
            (0x58, 2.0f32.to_bits()),
            (0x1C, 0x7FFF_FFFF), // des adresses qui ne se lisent pas
            (0x64, 0x7FFF_FFFF),
            (0x74, 0x7FFF_FFFF),
        ] {
            let mut m = Memoire::neuve();
            m.mettre(ou, valeur);
            assert!(lire(&m).is_err(), "{ou:#x} {valeur:#x}");
            // Rien n'est écrit, et le menu le dit.
            let (mut etat, avant) = (Etat::default(), m.ciel());
            for _ in 0..200 {
                m.le_jeu();
                m.nous(&mut etat, Some(SOUVENT), 0.0);
            }
            assert_ne!(m.ciel(), avant);
            assert_eq!((m.ciel(), m.mot(0x3C)), (m.p.comme_le_jeu(m.horloge, 0), 45.0f32.to_bits()));
            assert!(etat.phrase(false, false).contains("ne se lit pas"), "{}", etat.phrase(false, false));
        }
    }

    #[test]
    fn seulement_le_programme_connu() {
        install("b99f876b", 0x1_0000, usize::MAX);
        install(crate::subrender::RETAIL_1_0_2_1_BLAKE3, 0x1_0000, 32);
        assert!(POSE.get().is_none());
        assert_eq!(statut(false, false), "");
        assert!(Site::neuf(0x1_0000, 32, connu().globals).is_none());
        assert!(Site::neuf(usize::MAX - 1, usize::MAX, connu().globals).is_none());
        // Les vraies adresses : alignées, l'une à côté de l'autre, sans se marcher dessus.
        let site = Site {
            base: 0,
            jeu: connu().globals,
            nombre: WEATHER_TYPE_COUNT,
            temps: WEATHER_TYPES_PTR,
            sortie: PREV_TYPE_IDX,
            adouci: ADOUCI,
        };
        let mut adresses = site.adresses();
        adresses.sort_unstable();
        assert!(adresses.iter().all(|&(ou, _, aligne, _)| ou.is_multiple_of(aligne)));
        assert!(adresses.windows(2).all(|a| a[0].0 + a[0].1 <= a[1].0), "{adresses:x?}");
        assert_eq!(site.jeu.script_trans_next, site.jeu.script_trans_prev + 4);
    }
}
