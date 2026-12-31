// SPDX-License-Identifier: GPL-3.0-or-later
//! Le registre que l'hote tient pour tous : qui decide de chaque voiture, qui a droit a quel siege quand son jeu ne repond pas, et a quel
//! rythme arrivent les nouvelles de chacun. L'hote n'y est qu'une place de plus.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::monde::distance;
use crate::sieges::{Mot, Table};
use crate::{HnhEvenement, JOUEURS, VEHICULES};

/// Qui decide d'une voiture. `epoque` avance d'un a chaque changement : une pose d'une epoque passee ne vaut plus rien, meme arrivee en retard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Proprio {
    pub place: u32,
    pub epoque: u8,
}

/// Une voiture dont personne n'a rien dit est a l'hote, epoque zero.
#[derive(Default)]
pub struct Proprietaires {
    dits: BTreeMap<u32, Proprio>,
    /// L'hote quand ce registre a commence.
    hote: u32,
    /// L'hote a change : la premiere chose que le neuf dit d'une voiture est vraie, meme si celui d'avant m'en avait dit une plus recente que lui
    /// ne connait pas. Un bit par voiture.
    relire: u32,
}

impl Proprietaires {
    /// Le registre vide d'une partie que cette place tient.
    pub fn chez(hote: u32) -> Self {
        Self { hote, ..Self::default() }
    }
    pub fn de(&self, numero: u32) -> Proprio {
        self.dits.get(&numero).copied().unwrap_or(Proprio { place: self.hote, epoque: 0 })
    }
    /// L'hote va changer : celles que personne n'avait prises restent a l'ancien, et c'est ecrit.
    pub fn fixer(&mut self) {
        for n in 1..=VEHICULES as u32 {
            let p = self.de(n);
            self.dits.insert(n, p);
        }
        self.relire = 0;
    }
    /// Un invite change d'hote : en attendant que le neuf en parle, rien ne change de main.
    pub fn relire(&mut self) {
        self.fixer();
        self.relire = u32::MAX;
    }
    /// L'hote seul. `None` : elle est deja a lui.
    pub fn donner(&mut self, numero: u32, place: u32) -> Option<Proprio> {
        let avant = self.de(numero);
        if avant.place == place || !(1..=VEHICULES as u32).contains(&numero) {
            return None;
        }
        let neuf = Proprio { place, epoque: avant.epoque.wrapping_add(1) };
        self.dits.insert(numero, neuf);
        Some(neuf)
    }
    /// Un invite apprend ce que l'hote a decide. Faux : il savait deja, ou plus neuf. Qui arrive ne sait rien de cette voiture : il prend l'epoque
    /// de l'hote telle qu'elle est. Comparee a zero, elle lui paraitrait passee des le cent vingt-huitieme changement.
    pub fn apprendre(&mut self, numero: u32, dit: Proprio) -> bool {
        if dit.place as usize >= JOUEURS || !(1..=VEHICULES as u32).contains(&numero) {
            return false;
        }
        let (su, bit) = (self.de(numero), 1 << (numero - 1));
        let neuf = if self.relire & bit != 0 || !self.dits.contains_key(&numero) { dit != su } else { dit.epoque.wrapping_sub(su.epoque).cast_signed() > 0 };
        self.relire &= !bit;
        if neuf {
            self.dits.insert(numero, dit);
        }
        neuf
    }
    pub fn toutes(&self) -> impl Iterator<Item = (u32, Proprio)> + '_ {
        self.dits.iter().map(|(n, p)| (*n, *p))
    }
}

/// Une voiture partagee, telle que l'hote la connait.
#[derive(Clone, Copy, Debug)]
pub struct Connue {
    pub modele: u64,
    pub pos: [f32; 3],
    pub detruite: bool,
}

/// Plus loin que cela, ce numero sert maintenant a une autre voiture ; plus pres que cela, c'est la meme sous un autre numero. Les deux
/// distances du menu (`kAutreM`, `kPareilM`).
const AUTRE_M: f32 = 30.0;
const PAREILLE_M: f32 = 1.5;
const SIEGES: u32 = 15;

/// Le jeu de l'hote ne repond pas : `e` demande un siege, et le reseau juge a sa place, avec les regles de `Registre::Juger`
/// (hnh_online_vehicules.hpp). Le numero et le siege accordes ; `None` : non.
pub fn juger(e: &HnhEvenement, m: Mot, table: &Table, connues: &BTreeMap<u32, Connue>, proprietaires: &Proprietaires) -> Option<(u32, i32)> {
    let places = m.passagers.min(SIEGES).cast_signed();
    if !(1..=VEHICULES as u32).contains(&e.numero) || e.a == 0 || !(-1..places).contains(&m.siege) {
        return None;
    }
    let autres = |numero: u32, siege: Option<i32>| {
        (0..JOUEURS as u32).filter(|p| *p != m.joueur).map(|p| table.de(p)).any(|a| a.0 == numero && siege.is_none_or(|s| s == a.1))
    };
    let mut numero = e.numero;
    if connues.get(&numero).is_none_or(|c| c.modele != e.a || distance(c.pos, e.pos) > AUTRE_M) {
        let pareilles = connues.iter().filter(|(_, c)| !c.detruite && c.modele == e.a).map(|(n, c)| (*n, distance(c.pos, e.pos)));
        if let Some((n, _)) = pareilles.filter(|(_, d)| *d < PAREILLE_M).min_by(|a, b| a.1.total_cmp(&b.1)) {
            numero = n;
        } else {
            // Un numero a lui, ou la voiture qu'il conduisait quand sa liaison s'est coupee : il a roule depuis.
            let retrouvee = connues.get(&numero).is_some_and(|c| c.modele == e.a) && proprietaires.de(numero).place == m.joueur;
            let sienne = numero % JOUEURS as u32 == m.joueur || retrouvee;
            return (sienne && !autres(numero, None)).then_some((numero, m.siege));
        }
    }
    if connues.get(&numero).is_some_and(|c| c.detruite) {
        return None;
    }
    if !autres(numero, Some(m.siege)) {
        return Some((numero, m.siege));
    }
    // Deux passagers visent la meme portiere : le second recoit la place libre la plus proche de celle qu'il voulait.
    if m.siege < 0 || table.de(m.joueur).0 == numero {
        return None;
    }
    let ou = |s: i32| [if (s + 1) % 2 == 1 { 0.6_f32 } else { -0.6 }, 0.4 - ((s + 1) / 2) as f32, 0.0];
    let loin = |s: &i32| distance(ou(*s), ou(m.siege));
    (0..places).filter(|s| !autres(numero, Some(*s))).min_by(|a, b| loin(a).total_cmp(&loin(b))).map(|s| (numero, s))
}

/// Les nouvelles recues d'une place depuis la derniere ligne du journal : combien, leur age en arrivant, le pire, et le plus long silence.
#[derive(Clone, Copy, Default)]
struct Cadence {
    combien: u32,
    ages: f64,
    pire: f64,
    vue: Option<u64>,
    silence: u64,
}

impl Cadence {
    fn noter(&mut self, age: f64, maintenant: u64) {
        self.combien += 1;
        self.ages += age.max(0.0);
        self.pire = self.pire.max(age);
        self.silence = self.silence.max(self.vue.map_or(0, |v| maintenant.saturating_sub(v)));
        self.vue = Some(maintenant);
    }
}

#[derive(Default)]
pub struct Cadences {
    depuis: Option<u64>,
    joueurs: [Cadence; JOUEURS],
    autos: [Cadence; JOUEURS],
}

/// Une voiture dont on n'entend plus parler depuis ce temps a perdu son conducteur : ce n'est pas un trou de la ligne, son joueur le dirait.
const AUTRE_TRAJET_MS: u64 = 5000;

impl Cadences {
    pub fn joueur(&mut self, place: u32, age: f64, maintenant: u64) {
        if let Some(c) = self.joueurs.get_mut(place as usize) {
            c.noter(age, maintenant);
        }
    }
    /// La voiture que cette place conduit.
    pub fn auto(&mut self, place: u32, age: f64, maintenant: u64) {
        if let Some(c) = self.autos.get_mut(place as usize) {
            c.vue = c.vue.filter(|v| maintenant.saturating_sub(*v) < AUTRE_TRAJET_MS);
            c.noter(age, maintenant);
        }
    }
    /// Ce qui est arrive depuis l'appel d'avant, puis tout repart de zero. Les noms suivent `bilan-cles.md` : une unite, rien qui nomme quelqu'un.
    pub fn ligne(&mut self, presents: u32, maintenant: u64) -> String {
        let mut texte = String::new();
        let secondes = maintenant.saturating_sub(self.depuis.unwrap_or(maintenant)) as f64 / 1000.0;
        self.depuis = Some(maintenant);
        for (nom, liste) in [("", &mut self.joueurs), ("auto_", &mut self.autos)] {
            for (p, c) in liste.iter_mut().enumerate() {
                let Cadence { combien, ages, pire, vue, silence } = *c;
                *c = Cadence { vue, ..Cadence::default() };
                // Un silence qui dure encore compte aussi ; pour une voiture, il est peut-etre juste descendu.
                let silence = if nom.is_empty() { silence.max(vue.map_or(0, |v| maintenant.saturating_sub(v))) } else { silence };
                if presents & 1 << p == 0 || secondes < 1.0 || combien == 0 && !nom.is_empty() {
                    continue;
                }
                let _ = write!(texte, " cadence_{nom}{p}={:.1}", f64::from(combien) / secondes);
                if combien > 0 {
                    let _ = write!(texte, " age_{nom}{p}_ms={:.0} pire_age_{nom}{p}_ms={pire:.0} pire_silence_{nom}{p}_ms={silence}", ages / f64::from(combien));
                }
            }
        }
        texte
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EV_MONTER, TOUS};

    fn demande(joueur: u32, numero: u32, siege: i32, pos: [f32; 3]) -> (HnhEvenement, Mot) {
        let m = Mot { siege, joueur, passagers: 3, reponse: false, accorde: false };
        (HnhEvenement { sorte: EV_MONTER, de: joueur, vers: TOUS, numero, pos, a: 77, b: m.ecrire(), ..HnhEvenement::default() }, m)
    }

    #[test]
    fn une_epoque_passee_ne_revient_jamais() {
        let (mut h, mut i) = (Proprietaires::default(), Proprietaires::default());
        assert_eq!(h.donner(5, 0), None, "elle est deja a l'hote");
        // Assez de changements pour que le compteur fasse le tour.
        for k in 0..600_u32 {
            let ancien = i.de(5);
            let dit = h.donner(5, 1 + k % 3).unwrap();
            assert!(i.apprendre(5, dit) && !i.apprendre(5, dit) && !i.apprendre(5, ancien));
            assert_eq!(i.de(5), h.de(5));
        }
        assert!(!i.apprendre(5, Proprio { place: 7, epoque: i.de(5).epoque.wrapping_add(1) }), "personne a cette place");
        assert!(!i.apprendre(33, Proprio { place: 1, epoque: 1 }) && h.donner(33, 1).is_none(), "trente-deux voitures, pas une de plus");
    }

    #[test]
    fn le_registre_change_d_hote_sans_un_instant_sans_maitre() {
        let mut ancien = Proprietaires::default();
        let (mut neuf, mut autre) = (Proprietaires::default(), Proprietaires::default());
        for (n, place) in [(5, 2), (6, 3), (7, 1), (7, 3)] {
            let dit = ancien.donner(n, place).unwrap();
            assert!(neuf.apprendre(n, dit) && autre.apprendre(n, dit));
        }
        // Le dernier mot de l'ancien n'est arrive que chez l'un des deux.
        assert!(autre.apprendre(6, ancien.donner(6, 1).unwrap()));
        neuf.fixer();
        autre.relire();
        assert_eq!((neuf.de(9).place, autre.de(9).place, autre.de(6).place), (0, 0, 1), "rien ne change de main avant que le neuf parle");
        assert!((1..=32).filter_map(|n| (neuf.de(n).place == 0).then(|| neuf.donner(n, 1).unwrap())).count() == 29);
        for (n, dit) in neuf.toutes().collect::<Vec<_>>() {
            autre.apprendre(n, dit);
        }
        assert!((1..=32).all(|n| neuf.de(n) == autre.de(n)), "le neuf dit vrai, meme de ce qu'il sait en retard");
        assert!(!autre.apprendre(6, Proprio { place: 2, epoque: neuf.de(6).epoque }), "ensuite, l'epoque compte de nouveau");
        assert_eq!(Proprietaires::chez(2).de(4), Proprio { place: 2, epoque: 0 });
    }

    #[test]
    fn qui_arrive_apprend_l_epoque_telle_qu_elle_est() {
        let mut h = Proprietaires::default();
        for k in 0..600_u32 {
            let dit = h.donner(5, 1 + k % 3).unwrap();
            let mut neuf = Proprietaires::default();
            assert!(neuf.apprendre(5, dit) && neuf.de(5) == dit && !neuf.apprendre(5, dit), "au changement {k}");
        }
        assert!(!Proprietaires::default().apprendre(5, Proprio::default()), "a l'hote, epoque zero : c'est ce que l'on croit de toute voiture inconnue");
    }

    #[test]
    fn le_reseau_juge_comme_le_menu() {
        let ici = [10.0, 0.0, 0.0];
        let connue = |pos| Connue { modele: 77, pos, detruite: false };
        let mut table = Table::default();
        let mut p = Proprietaires::default();
        let vide = BTreeMap::new();
        let juge = |t: &Table, c: &BTreeMap<u32, Connue>, p: &Proprietaires, (e, m): (HnhEvenement, Mot)| juger(&e, m, t, c, p);
        assert_eq!(juge(&table, &vide, &p, demande(1, 5, -1, ici)), Some((5, -1)), "un numero a lui, jamais partage");
        assert_eq!(juge(&table, &vide, &p, demande(1, 6, -1, ici)), None, "le numero d'un autre");
        assert_eq!(juge(&table, &vide, &p, demande(1, 5, 3, ici)), None, "trois passagers : pas de quatrieme place");
        assert_eq!(juge(&table, &vide, &p, demande(1, 37, 0, ici)), None);
        // La meme voiture, deja partagee sous un autre numero.
        let connues = BTreeMap::from([(8, connue([10.4, 0.0, 0.0])), (12, connue([60.0, 0.0, 0.0]))]);
        assert_eq!(juge(&table, &connues, &p, demande(1, 5, 0, ici)), Some((8, 0)));
        table.asseoir(2, 8, -1);
        assert_eq!(juge(&table, &connues, &p, demande(1, 8, -1, ici)), None, "un seul au volant");
        assert_eq!(juge(&table, &connues, &p, demande(1, 8, 0, ici)), Some((8, 0)));
        table.asseoir(3, 8, 0);
        assert_eq!(juge(&table, &connues, &p, demande(1, 8, 0, ici)), Some((8, 2)), "la portiere est prise : la place derriere elle");
        table.asseoir(1, 8, 2);
        assert_eq!(juge(&table, &connues, &p, demande(1, 8, 0, ici)), None, "deja assis dedans, il ne pousse personne");
        assert_eq!(juge(&table, &connues, &p, demande(1, 8, 2, ici)), Some((8, 2)), "redemander sa place la confirme");
        // Il a roule pendant une coupure : la voiture est loin de la derniere pose connue, mais c'est la sienne.
        p.donner(12, 1);
        assert_eq!(juge(&table, &connues, &p, demande(1, 12, -1, [900.0, 0.0, 0.0])), Some((12, -1)));
        assert_eq!(juge(&table, &connues, &p, demande(2, 12, -1, [900.0, 0.0, 0.0])), None);
        let epave = BTreeMap::from([(8, Connue { detruite: true, ..connue(ici) })]);
        assert_eq!(juge(&Table::default(), &epave, &p, demande(1, 8, 0, ici)), None, "une epave");
    }

    #[test]
    fn le_journal_dit_les_dix_dernieres_secondes_et_rien_qui_nomme() {
        let mut c = Cadences::default();
        assert_eq!(c.ligne(0b10, 1000), "", "rien a comparer la premiere fois");
        for k in 0..300_u32 {
            c.joueur(1, if k == 40 { 180.0 } else { 50.0 }, 1000 + u64::from(k) * 33);
            c.auto(1, 60.0, 1000 + u64::from(k) * 33);
        }
        let texte = c.ligne(0b10, 11_000);
        assert!(texte.contains(" cadence_1=30.0 age_1_ms=50 pire_age_1_ms=180 pire_silence_1_ms=133") && texte.contains(" cadence_auto_1=30.0 age_auto_1_ms=60"), "{texte}");
        // Les mots que le bilan jette, meme au milieu d'un nom.
        for cle in texte.split_whitespace().map(|m| m.split('=').next().unwrap()) {
            for mot in ["x", "y", "z", "pos", "lieu", "coord", "code", "id", "ip", "adresse", "port", "joueur", "modele", "nom", "pid"] {
                assert!(!cle.contains(mot), "{cle} contient {mot}");
            }
        }
        assert_eq!(c.ligne(0b10, 21_000), " cadence_1=0.0", "dix secondes de silence, et plus rien d'avant");
    }
}
