use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;

struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Une vraie faute de l'arrêt, pour voir que l'essai la voit.
#[derive(Clone, Copy, PartialEq)]
enum Faute {
    Aucune,
    /// L'arrêt n'attend pas les listes en vol.
    SansAttendre,
    /// Les autres fils envoient encore pendant l'arrêt.
    PassageOuvert,
}

/// Une fausse carte : des tas présents ou sortis, des listes en vol qui en lisent, un jeu qui en envoie à tout moment. Elle tombe
/// si une liste lit un tas sorti.
struct Fausse {
    present: Vec<bool>,
    vol: Vec<BTreeSet<usize>>,
    fermee: bool,
    faute: Faute,
    hasard: Hasard,
    revenus: Vec<u32>,
    envois: u64,
}

impl Fausse {
    fn neuve(tas: usize, graine: u64, faute: Faute) -> Self {
        let hasard = Hasard(graine.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        Self { present: vec![true; tas], vol: Vec::new(), fermee: false, faute, hasard, revenus: vec![0; tas], envois: 0 }
    }

    /// Le jeu, sur ses autres fils : la carte finit une liste ou deux, et de nouvelles partent si le passage est ouvert.
    fn jeu(&mut self) {
        for _ in 0..self.hasard.sous(3) {
            if !self.vol.is_empty() {
                self.vol.remove(0);
            }
        }
        if self.fermee && self.faute != Faute::PassageOuvert {
            return;
        }
        for _ in 0..self.hasard.sous(4) {
            let n = self.present.len() as u64;
            let lus: BTreeSet<usize> = (0..=self.hasard.sous(6)).map(|_| self.hasard.sous(n) as usize).collect();
            assert!(lus.iter().all(|&t| self.present[t]), "carte perdue : une liste part et lit un tas sorti");
            self.vol.push(lus);
            self.envois += 1;
        }
    }
}

impl Carte for Fausse {
    type Tas = usize;

    fn arreter(&mut self) -> bool {
        self.jeu();
        if self.hasard.sous(5) == 0 {
            return false;
        }
        self.fermee = true;
        if self.faute != Faute::SansAttendre {
            self.vol.clear();
        }
        true
    }

    fn place(&mut self) -> bool {
        self.jeu();
        self.hasard.sous(10) != 0
    }

    fn patienter(&mut self, _: u32) {
        self.jeu();
    }

    fn sortir(&mut self, lot: &[usize]) -> bool {
        self.jeu();
        if self.hasard.sous(10) == 0 {
            return false;
        }
        for &t in lot {
            assert!(!self.vol.iter().any(|l| l.contains(&t)), "carte perdue : un tas sort pendant qu'une liste le lit");
            self.present[t] = false;
        }
        self.jeu();
        true
    }

    fn ramener(&mut self, lot: &[usize]) -> bool {
        self.jeu();
        if self.hasard.sous(3) == 0 {
            return false;
        }
        for &t in lot {
            self.present[t] = true;
            self.revenus[t] += 1;
        }
        self.jeu();
        true
    }

    fn relancer(&mut self) {
        self.fermee = false;
        self.jeu();
    }
}

/// Ramène tous les tas d'une fausse carte, comme le fil : un lot à la fois, un lot manqué repasse.
fn tout_ramener(graine: u64, faute: Faute) -> Fausse {
    let mut carte = Fausse::neuve(24, graine, faute);
    let tailles = (0..24).map(|t| (t, if t < 20 { 4 * M } else { 128 * M })).collect();
    let mut lots = en_lots(tailles);
    while let Some((lot, octets)) = lots.pop_front() {
        carte.jeu();
        if !retour(&mut carte, &lot) {
            lots.push_front((lot, octets));
        }
        assert!(carte.present.iter().all(|p| *p), "un tas est resté dehors");
    }
    carte
}

#[test]
fn jamais_un_tas_ne_sort_pendant_qu_une_liste_le_lit() {
    let (mut envois, mut revenus) = (0, 0);
    for graine in 1..=2_000 {
        let carte = tout_ramener(graine, Faute::Aucune);
        envois += carte.envois;
        revenus += carte.revenus.iter().sum::<u32>();
        assert!(!carte.fermee && carte.revenus.iter().all(|n| *n <= 1));
    }
    // Des listes sont parties tout du long, et presque tous les tas ont fait l'aller et retour.
    assert!(envois > 20_000 && revenus > 40_000, "{envois} envois, {revenus} retours");
}

/// L'essai voit les deux fautes qui feraient perdre la vraie carte.
#[test]
fn l_essai_voit_un_arret_mal_fait() {
    for faute in [Faute::SansAttendre, Faute::PassageOuvert] {
        let vues = (1..=50).filter(|&g| catch_unwind(AssertUnwindSafe(|| tout_ramener(g, faute))).is_err()).count();
        assert!(vues >= 35, "{vues} sur 50");
    }
}

/// Une carte sans hasard, pour les refus : la place compte en tas, et un autre programme en prend juste après la sortie.
struct Serree {
    dehors: BTreeSet<usize>,
    place: usize,
    apres: usize,
    /// Ce que rendent nos tas vides, à chaque fois qu'on les rend.
    vides: usize,
    arretee: bool,
    sorties: u32,
    refus: Vec<Refus>,
    /// Les tas, dans l'ordre où ils reviennent.
    revenus: Vec<Vec<usize>>,
}

impl Serree {
    fn neuve(place: usize, apres: usize, vides: usize) -> Self {
        let (dehors, refus, revenus) = (BTreeSet::new(), Vec::new(), Vec::new());
        Self { dehors, place, apres, vides, arretee: false, sorties: 0, refus, revenus }
    }
}

impl Carte for Serree {
    type Tas = usize;

    fn arreter(&mut self) -> bool {
        self.arretee = true;
        true
    }

    fn place(&mut self) -> bool {
        assert!(self.arretee && self.dehors.is_empty(), "la place se lit la carte arrêtée, avant que rien ne sorte");
        self.place >= 4
    }

    fn sortir(&mut self, lot: &[usize]) -> bool {
        self.dehors.extend(lot);
        (self.sorties, self.place) = (self.sorties + 1, self.apres);
        true
    }

    fn ramener(&mut self, lot: &[usize]) -> bool {
        assert!(self.arretee);
        if lot.len() > self.place {
            return false;
        }
        self.place -= lot.len();
        assert!(lot.iter().all(|t| self.dehors.remove(t)), "un tas revient deux fois");
        self.revenus.push(lot.to_vec());
        true
    }

    fn patienter(&mut self, fois: u32) {
        let quoi = refus(fois);
        match quoi {
            Refus::Attendre => {}
            Refus::FaireDeLaPlace => self.place += self.vides,
            Refus::Fermer => panic!("le jeu se ferme"),
        }
        self.refus.push(quoi);
    }

    fn relancer(&mut self) {
        assert!(self.dehors.is_empty(), "carte perdue : elle repart sans un tas");
        self.arretee = false;
    }
}

/// Première correction : un autre programme prend la place après le regard, avant ou après la sortie.
#[test]
fn la_place_partie_pendant_l_arret_ne_bloque_pas_le_jeu() {
    // Avant la sortie : rien ne sort, la carte repart.
    let mut carte = Serree::neuve(3, 0, 0);
    assert!(!retour(&mut carte, &[0, 1, 2, 3]));
    assert!(!carte.arretee && carte.sorties == 0 && carte.refus.is_empty());
    // Après : il reste la place de deux tas sur quatre. Ils reviennent un par un, nos tas vides font la place des autres.
    let mut carte = Serree::neuve(4, 2, 1);
    assert!(retour(&mut carte, &[0, 1, 2, 3]));
    assert!(!carte.arretee && carte.dehors.is_empty());
    assert_eq!(carte.revenus, [[0], [1], [2], [3]]);
    assert_eq!(carte.refus.len(), 110, "un dixième de seconde, puis une seconde de plus");
    assert_eq!(carte.refus.iter().filter(|r| **r == Refus::FaireDeLaPlace).count(), 2);
    // Toute la place revenue : le lot revient d'un coup, sans un refus.
    let mut carte = Serree::neuve(4, 4, 0);
    assert!(retour(&mut carte, &[0, 1, 2, 3]) && carte.refus.is_empty() && carte.revenus == [[0, 1, 2, 3]]);
}

/// Première correction, la sortie : un refus qui dure dix secondes ferme le jeu, sans que la carte soit repartie.
#[test]
fn un_refus_qui_dure_ferme_le_jeu_au_lieu_de_le_figer() {
    let mut carte = Serree::neuve(4, 1, 0);
    let fini = catch_unwind(AssertUnwindSafe(|| retour(&mut carte, &[0, 1, 2, 3])));
    assert_eq!(fini.unwrap_err().downcast_ref::<&str>(), Some(&"le jeu se ferme"));
    assert!(carte.arretee && carte.dehors.len() == 3, "la carte n'est pas repartie sans ses tas");
    assert_eq!(REFUS * (carte.refus.len() as u32 + 1), Duration::from_secs(10));
    // Nos tas vides rendus, et une ligne au journal, chaque seconde.
    assert_eq!(carte.refus.iter().filter(|r| **r == Refus::FaireDeLaPlace).count(), 10);
}

/// Deuxième correction : rien ne s'arrête pour moins de 300 Mio dehors, ni pour une mesure absente, ni une quatrième fois.
#[test]
fn on_ramene_a_partir_de_300_mio_dehors_et_trois_fois_au_plus() {
    let mut reste = Reste::neuf();
    for dehors in [None, Some(0), Some(150), Some(299)] {
        assert!(!reste.commencer(dehors, || -> Vec<(usize, u64)> { panic!("les tas ne sont pas demandés") }));
    }
    assert!(reste.retours == 0 && reste.lots.is_empty());
    for (n, dehors) in [(1, 300), (2, 1_140), (3, 1_668)] {
        assert!(reste.commencer(Some(dehors), || vec![(0, 4 * M), (1, 128 * M)]));
        assert_eq!((reste.retours, reste.lots.len()), (n, 2));
        reste.lots.clear();
    }
    assert!(!reste.commencer(Some(1_668), || panic!("un quatrième retour")));
}

/// Troisième correction : cinq arrêts manqués de suite, et l'on renonce ; un seul réussi remet le compte à zéro.
#[test]
fn cinq_arrets_manques_de_suite_font_renoncer() {
    let mut reste = Reste::neuf();
    assert!(reste.commencer(Some(500), || (0..4).map(|t| (t, 128 * M)).collect()));
    let mut arrets = 0;
    let mut essayer = |reste: &mut Reste<usize>, sorti| {
        let lot = reste.prochain(true).expect("un lot");
        arrets += 1;
        reste.passe(lot, sorti);
    };
    for _ in 0..4 {
        essayer(&mut reste, false);
    }
    assert_eq!(reste.lots.len(), 4, "un lot manqué repasse, le même");
    assert_eq!(reste.lots[0].0, [0]);
    essayer(&mut reste, true);
    for _ in 0..4 {
        essayer(&mut reste, false);
        assert_eq!(reste.lots.len(), 3);
    }
    essayer(&mut reste, false);
    assert!(reste.lots.is_empty() && reste.laisses == 3 && arrets == 10);
}

/// Quatrième correction : dix secondes sans la place, et les lots en attente rendent leurs tas.
#[test]
fn dix_secondes_sans_la_place_rendent_les_tas_en_attente() {
    let tas = std::rc::Rc::new(());
    let mut reste = Reste::neuf();
    assert!(reste.commencer(Some(500), || (0..3).map(|_| (tas.clone(), 128 * M)).collect()));
    assert_eq!(std::rc::Rc::strong_count(&tas), 4);
    assert_eq!(REGARD * SANS_PLACE, Duration::from_secs(10));
    // Une place d'un instant laisse passer un lot, sans redonner dix secondes aux autres.
    for regard in 1..SANS_PLACE {
        assert!(reste.prochain(false).is_none());
        if regard == 50 {
            let lot = reste.prochain(true).expect("un lot");
            reste.passe(lot, true);
        }
    }
    assert_eq!((reste.lots.len(), std::rc::Rc::strong_count(&tas)), (2, 3));
    assert!(reste.prochain(false).is_none());
    assert_eq!((reste.lots.len(), reste.laisses, std::rc::Rc::strong_count(&tas)), (0, 2, 1));
}

fn carte(pris: u64) -> Figures {
    Figures { budget: 15_209 * M, system: 15_209 * M, used: pris * M }
}

#[test]
fn on_ramene_cinq_secondes_apres_et_seulement_s_il_y_a_la_place() {
    let mut s = Suivi::default();
    assert_eq!(s.regard(&carte(15_209), 0, 0), Quoi::Rien);
    assert_eq!(s.regard(&carte(18_275), 100, 3), Quoi::Deborde);
    assert_eq!(s.regard(&carte(18_561), 200, 4), Quoi::Rien);
    // Un regard sous le budget ne suffit pas à le dire fini.
    assert_eq!(s.regard(&carte(13_000), 300, 5), Quoi::Rien);
    assert_eq!(s.regard(&carte(15_300), 400, 6), Quoi::Rien);
    for i in 1..FINI {
        assert_eq!(s.regard(&carte(13_000), 400 + 100 * u64::from(i), 6), Quoi::Rien);
    }
    assert_eq!(s.regard(&carte(13_000), 1_400, 40), Quoi::Fini { ms: 1_300, images: 37, pic: 18_561 * M });
    assert_eq!(s.regard(&carte(13_000), 6_300, 200), Quoi::Rien);
    assert_eq!(s.regard(&carte(14_800), 6_400, 200), Quoi::Rien, "moins de 500 Mio libres");
    assert_eq!(s.regard(&carte(14_709), 9_000, 300), Quoi::Ramener);
    assert_eq!(s.regard(&carte(14_709), 90_000, 3_000), Quoi::Rien, "une seule fois par débordement");
}

#[test]
fn un_nouveau_debordement_annule_le_retour() {
    let mut s = Suivi::default();
    s.regard(&carte(16_000), 0, 0);
    for i in 1..=u64::from(FINI) {
        s.regard(&carte(13_000), 100 * i, i);
    }
    assert!(s.fini.is_some());
    assert_eq!(s.regard(&carte(15_500), 5_900, 60), Quoi::Deborde);
    assert_eq!(s.regard(&carte(13_000), 6_100, 61), Quoi::Rien);
    // Sans budget connu, rien n'est jamais fait.
    assert_eq!(Suivi::default().regard(&Figures { budget: 0, system: 0, used: 99 * M }, 0, 0), Quoi::Rien);
    assert!(!a_la_place(&Figures { budget: 0, system: 0, used: 0 }));
}

#[test]
fn les_lots_gardent_l_ordre_et_la_borne() {
    let lots = en_lots((0..40).map(|t| (t, 4 * M)).chain([(40, 128 * M), (41, 64 * M), (42, 64 * M), (43, 256 * M)]).collect());
    assert_eq!(lots.iter().map(|(l, _)| l.len()).collect::<Vec<_>>(), [32, 8, 1, 2, 1]);
    assert_eq!(lots.iter().flat_map(|(l, _)| l.clone()).collect::<Vec<_>>(), (0..44).collect::<Vec<_>>());
    assert!(lots.iter().all(|(l, octets)| *octets <= LOT || l.len() == 1));
}

/// Ce que Windows sort en premier : les textures, puis nos tampons, puis les images du jeu, et les rayons en dernier.
#[test]
fn les_rayons_partent_en_dernier() {
    let image = |octets: u64| D3D12_RESIDENCY_PRIORITY_HIGH.0 + (octets / 10_000_000) as i32;
    let ordre = [
        D3D12_RESIDENCY_PRIORITY_NORMAL.0 as u32,
        TAMPONS.0 as u32,
        image(29_491_200) as u32,
        image(1 << 30) as u32,
        RAYONS.0 as u32,
        D3D12_RESIDENCY_PRIORITY_MAXIMUM.0 as u32,
    ];
    assert!(ordre.windows(2).all(|o| o[0] < o[1]), "{ordre:x?}");
}

#[test]
fn ce_qui_a_grossi_se_dit_du_plus_gros_au_moins() {
    let vide = Photo { pris: 11_467 * M, usages: [0; POOLS.len()], libre: 0 };
    let mut pic = Photo { pris: 18_561 * M, libre: 100 * M, ..vide };
    pic.usages[POOLS[1] as usize] = 3_100 * M;
    pic.usages[POOLS[5] as usize] = 600 * M;
    pic.usages[POOLS[0] as usize] = 31 * M;
    assert_eq!(
        pic.grossi(&vide),
        format!("hors de nos comptes +3263, {:?} +3100, {:?} +600, libre dans nos tas +100", POOLS[1], POOLS[5])
    );
}
