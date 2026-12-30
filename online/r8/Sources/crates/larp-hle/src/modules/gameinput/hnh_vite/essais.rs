//! Sans jeu, sans fenêtre et sans clavier : les relevés, `taps`, [`Courts`] et
//! la lecture du jeu (`current_reading`) tels quels, sous une horloge fausse.
//! Un juge qui ne voit que les relevés et les lectures dit ce que chaque
//! lecture devait montrer ; il refuse les gardes cassés exprès.

use std::collections::VecDeque;

use super::super::{A, B, GAMEPAD_KIND, Hub, S_OK, Value, c16_wake, current_reading, host, reading, reading_release};
use super::*;

/// Ce qui retient un appui bref jusqu'à sa lecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Garde {
    Rien,
    /// À pied.
    Taps,
    /// Ailleurs, avec l'interrupteur.
    Courts,
}

/// Le chemin d'une touche, du relevé à la lecture du jeu.
trait Chemin {
    /// Un relevé trouve la touche enfoncée ou non : du fil, à son heure ou réveillé, ou de la lecture elle-même.
    fn releve(&mut self, bas: bool, now: u64);
    /// Le jeu lit.
    fn lecture(&mut self) -> bool;
}

/// Le vrai. Un `Hub` par essai, pas par suite : sa mémoire n'est jamais rendue.
struct Vrai {
    hub: &'static Hub,
    garde: Garde,
}

fn hub() -> &'static Hub {
    Hub::new(Box::new(host::Host::default()))
}

impl Vrai {
    fn poser(&self, pad: PadState, now: u64) {
        let mut state = self.hub.state();
        state.courts.ici = (self.garde == Garde::Courts).then_some(0);
        state.fresh(&self.hub.devices, PadState::default(), pad, self.garde == Garde::Taps, now);
    }

    fn lire(&self) -> PadState {
        let mut out = std::ptr::null();
        assert_eq!(current_reading(&self.hub.object, GAMEPAD_KIND, std::ptr::null(), &mut out), S_OK);
        let Value::Pad(pad) = reading(out.cast()).value else { panic!("the pad's reading") };
        reading_release(out.cast());
        pad
    }
}

impl Chemin for Vrai {
    fn releve(&mut self, bas: bool, now: u64) {
        self.poser(PadState { buttons: if bas { A } else { 0 }, ..PadState::default() }, now);
    }

    fn lecture(&mut self) -> bool {
        self.lire().buttons & A != 0
    }
}

/// Le juge d'un bouton. Il ne connaît que ce que les relevés ont vu et ce que
/// les lectures ont rendu.
#[derive(Default)]
struct Juge {
    /// Un seul appui attend (`Courts`), au lieu de tous (`taps`).
    un_seul: bool,
    vu: bool,
    releves: u32,
    attendent: u32,
    dernier: bool,
    appuis: u32,
    lus: u32,
    fondus: u32,
}

impl Juge {
    fn releve(&mut self, bas: bool) {
        if bas && !self.vu {
            self.appuis += 1;
            if self.un_seul && self.attendent == 1 {
                self.fondus += 1;
            } else {
                self.attendent += 1;
            }
        }
        (self.vu, self.releves) = (bas, self.releves + 1);
    }

    fn lecture(&mut self, bas: bool) -> Result<(), &'static str> {
        let attendu = match self.attendent {
            _ if self.releves == 0 => self.dernier,
            // Rien n'attend : la touche comme elle est, tout de suite.
            0 => self.vu,
            // Un appui attend : montré, après un relâché si le jeu voyait le précédent.
            _ => !self.dernier,
        };
        if bas != attendu {
            return Err(if bas { "tenu trop longtemps, ou doublé" } else { "en retard, ou perdu" });
        }
        if bas && !self.dernier {
            self.lus += 1;
            self.attendent = self.attendent.saturating_sub(1);
        }
        (self.dernier, self.releves) = (bas, 0);
        Ok(())
    }

    /// Toutes touches relâchées depuis assez de lectures.
    fn fin(&self) -> Result<(), &'static str> {
        match () {
            _ if self.dernier => Err("tenu trop longtemps"),
            _ if self.lus + self.fondus < self.appuis => Err("perdu"),
            _ if self.lus + self.fondus > self.appuis => Err("doublé"),
            _ => Ok(()),
        }
    }
}

const PAS: usize = 7;

/// Toutes les suites de [`PAS`] pas parmi : la touche bouge, un relevé, une
/// lecture avec son relevé frais, une lecture sans (le fil de relevé
/// travaillait, ou venait de finir). `Ok` : combien de suites ont passé.
fn toutes_les_suites(chemin: &mut dyn Chemin, un_seul: bool) -> Result<u32, String> {
    let mut now = 1_000_000;
    for suite in 0..4u32.pow(PAS as u32) {
        let mut juge = Juge { un_seul, ..Juge::default() };
        let mut bas = false;
        let mut passer = |chemin: &mut dyn Chemin, juge: &mut Juge, bas: bool, lit: Option<bool>| {
            now += 3_000;
            if lit != Some(false) {
                chemin.releve(bas, now);
                juge.releve(bas);
            }
            if lit.is_some() { juge.lecture(chemin.lecture()) } else { Ok(()) }
        };
        let mut tout = || {
            for n in 0..PAS {
                match suite >> (2 * n) & 3 {
                    0 => bas = !bas,
                    1 => passer(chemin, &mut juge, bas, None)?,
                    2 => passer(chemin, &mut juge, bas, Some(true))?,
                    _ => passer(chemin, &mut juge, bas, Some(false))?,
                }
            }
            for _ in 0..PAS + 2 {
                passer(chemin, &mut juge, false, Some(true))?;
            }
            juge.fin()
        };
        tout().map_err(|dit| format!("{dit} : suite {suite:#06x}"))?;
    }
    Ok(4u32.pow(PAS as u32))
}

#[test]
fn reveil_et_touches_fraiches_dans_tous_les_ordres_rien_de_perdu_ni_double() {
    // À pied : ce que font `HNH_GPT_INPUT_WAKE=reactif` et `LARP_HNH_TOUCHES_FRAICHES=1` ensemble, sans
    // `LARP_HNH_TOUCHES_VITE`. Un réveil n'est qu'un relevé de plus.
    let mut vrai = Vrai { hub: hub(), garde: Garde::Taps };
    assert_eq!(toutes_les_suites(&mut vrai, false), Ok(4u32.pow(PAS as u32)));
    // Ailleurs, avec `LARP_HNH_TOUCHES_VITE`.
    vrai.garde = Garde::Courts;
    assert_eq!(toutes_les_suites(&mut vrai, true), Ok(4u32.pow(PAS as u32)));
}

/// Un garde écrit simplement, juste sans `defaut`, et cassé exprès avec.
#[derive(Default)]
struct Casse {
    defaut: &'static str,
    bas: bool,
    attend: u32,
    montre: bool,
    colle: bool,
    publie: bool,
}

impl Chemin for Casse {
    fn releve(&mut self, bas: bool, _: u64) {
        if bas && !self.bas {
            self.attend += if self.defaut == "double" { 2 } else { 1 };
        }
        self.bas = bas;
        if self.defaut == "sans garde" {
            self.attend = 0;
        }
        self.publie = if self.attend > 0 { !self.montre } else { bas || std::mem::take(&mut self.colle) };
    }

    fn lecture(&mut self) -> bool {
        if self.publie && !self.montre {
            self.attend = self.attend.saturating_sub(1);
            self.colle = self.defaut == "colle";
        }
        self.montre = self.publie;
        self.publie
    }
}

#[test]
fn le_juge_refuse_un_garde_casse_expres() {
    assert!(toutes_les_suites(&mut Casse::default(), false).is_ok(), "sans défaut, il passe");
    for (defaut, dit) in [
        ("sans garde", "en retard, ou perdu"),
        ("double", "tenu trop longtemps, ou doublé"),
        ("colle", "tenu trop longtemps, ou doublé"),
    ] {
        let refus = toutes_les_suites(&mut Casse { defaut, ..Casse::default() }, false).expect_err(defaut);
        assert!(refus.starts_with(dit), "{defaut} : {refus}");
    }
    // En véhicule, sans l'interrupteur : le chemin d'avant en perd bien.
    let mut avant = Vrai { hub: hub(), garde: Garde::Rien };
    assert!(toutes_les_suites(&mut avant, true).expect_err("sans garde").starts_with("en retard, ou perdu"));
}

/// Le hasard des essais : le même à chaque fois.
struct Hasard(u64);

impl Hasard {
    fn entre(&mut self, a: u64, b: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        a + self.0 % (b - a + 1)
    }

    fn sur(&mut self, mille: u64) -> bool {
        self.entre(0, 999) < mille
    }
}

/// Les réglages d'une partie jouée au banc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reglages {
    /// `HNH_GPT_INPUT_WAKE=reactif`.
    reveil: bool,
    /// `LARP_HNH_TOUCHES_FRAICHES=1`.
    frais: bool,
    /// `LARP_HNH_TOUCHES_VITE=1`.
    vite: bool,
}

const RIEN: Reglages = Reglages { reveil: false, frais: false, vite: false };
const REACTIF: Reglages = Reglages { reveil: true, ..RIEN };
const FRAICHES: Reglages = Reglages { frais: true, ..RIEN };
const LES_DEUX: Reglages = Reglages { reveil: true, frais: true, vite: false };
const VITE: Reglages = Reglages { reveil: true, frais: true, vite: true };

/// Ce que font le joueur et le jeu, en millisecondes : `n` appuis, le repos
/// entre deux, et le plus long à-coup (un tour sur cinquante ; 0 : aucun).
#[derive(Clone, Copy)]
struct Jeu {
    n: usize,
    repos: (u64, u64),
    a_coup: u64,
}

#[derive(Default)]
struct Compte {
    perdus: usize,
    doubles: usize,
    /// Rendus avec un autre du même bouton, entre les deux mêmes lectures.
    fondus: usize,
    /// Une lecture du jeu est passée entre l'appui et celle qui le montre.
    tard: usize,
    /// Tours perdus au pire.
    tours: usize,
    /// De l'appui à la lecture qui le montre (microsecondes) ; le premier est celui du premier appui.
    delais: Vec<u64>,
    /// Ce que la ligne du journal en dit.
    ligne: Option<Suivi>,
}

/// Une partie au hasard sous une horloge fausse : le fil de relevé toutes les
/// 8 ms et ses réveils ([`c16_wake::wait_after_edge`]), parfois en retard ; le
/// jeu, un tour toutes les 28 à 45 ms ; le relevé frais de chaque lecture.
fn partie(hub: &'static Hub, garde: Garde, r: Reglages, jeu: Jeu) -> Compte {
    let garde = if garde == Garde::Rien && r.vite { Garde::Courts } else { garde };
    let mut vrai = Vrai { hub, garde };
    let mut h = Hasard(0x9e37_79b9_7f4a_7c15);
    let mut compte = Compte::default();
    let mut suivi = Suivi::NEUF;
    let tenues = |bas: bool| {
        let (mot, bit) = case(b'R');
        std::array::from_fn(|n| if bas && n == mot { bit } else { 0 })
    };
    // Un fil réveillé part presque tout de suite, et une fois sur cent bien plus tard.
    let retard = |h: &mut Hasard| if h.sur(10) { h.entre(1_000, 12_000) } else { h.entre(30, 600) };

    let debut = 1_000_000u64;
    // La touche descend aux rangs pairs, remonte aux rangs impairs.
    let mut fronts = Vec::new();
    let mut t = debut + 100_000;
    for _ in 0..jeu.n {
        fronts.push(t);
        t += h.entre(25_000, 180_000);
        fronts.push(t);
        t += h.entre(jeu.repos.0 * 1_000, jeu.repos.1 * 1_000);
    }
    let fin = t + 2_000_000;
    let (mut front, mut bas) = (0, false);
    // Le fil de relevé (`c16_wake::Wake::wait`) : il attend depuis, jusqu'à, et repart à.
    let (mut depuis, mut echeance, mut prochain, mut reveille) = (debut, debut + 8_000, debut + 8_000, false);
    let (mut releve, mut connue, mut vu) = (debut, false, false);
    let mut lit = debut + 20_000;
    let mut lectures: Vec<u64> = Vec::new();
    // Les appuis qu'un relevé a vus et que le jeu n'a pas : leur rang.
    let mut attendent: VecDeque<usize> = VecDeque::new();
    let (mut dernier, mut rendus) = (false, 0);

    loop {
        let bouge = fronts.get(front).copied().unwrap_or(u64::MAX);
        let now = bouge.min(prochain).min(lit);
        if now > fin {
            break;
        }
        let vue = if now == bouge {
            bas = !bas;
            front += 1;
            if bas {
                suivi.appui(b'R', now);
            }
            if r.reveil && !reveille && now < echeance {
                let (quand, d) = (now.max(depuis), Duration::from_micros);
                let repos = c16_wake::wait_after_edge(d(quand - depuis), d(echeance - depuis));
                (prochain, reveille) = (quand + repos.as_micros() as u64 + retard(&mut h), true);
            }
            continue;
        } else if now == prochain {
            connue |= bas;
            Some(bas)
        } else {
            let occupe = now < depuis;
            let recent = now - releve < super::super::fraiches::RECENT_US;
            (r.vite || (r.frais && !occupe && !recent)).then_some(bas && (connue || r.vite))
        };
        if let Some(vue) = vue {
            if vue && !vu {
                attendent.push_back(front / 2);
            }
            (vu, releve) = (vue, now);
            vrai.releve(vue, now);
            suivi.releve(&tenues(vue), |_| false, garde != Garde::Rien, now);
        }
        if now == prochain {
            depuis = now + 100;
            if !reveille || now >= echeance {
                echeance = depuis + 8_000;
            }
            (prochain, reveille) = (echeance + retard(&mut h), false);
            continue;
        }
        suivi.lecture(now);
        let montre = vrai.lecture();
        lectures.push(now);
        if montre && !dernier {
            rendus += 1;
            // Sans garde, c'est celui que la touche fait encore ; les autres sont perdus.
            let rang = if garde == Garde::Rien { attendent.pop_back() } else { attendent.pop_front() };
            if let Some(rang) = rang {
                let appui = fronts[2 * rang];
                let passees = lectures.iter().rev().skip(1).take_while(|&&l| l >= appui).count();
                compte.tard += usize::from(passees != 0);
                compte.tours = compte.tours.max(passees);
                compte.delais.push(now - appui);
            } else {
                compte.doubles += 1;
            }
            if garde == Garde::Courts {
                compte.fondus += attendent.len();
                attendent.clear();
            }
        }
        if garde == Garde::Rien {
            attendent.clear();
        }
        dernier = montre;
        let a_coup = jeu.a_coup != 0 && h.sur(20);
        lit = now + if a_coup { h.entre(60_000, jeu.a_coup * 1_000) } else { h.entre(28_000, 45_000) };
    }
    compte.perdus = jeu.n - (rendus + compte.fondus).min(jeu.n);
    compte.ligne = Some(suivi);
    compte
}

#[test]
fn au_hasard_aucun_appui_perdu_ni_double_et_le_retard_est_borne() {
    let hub = hub();
    // Un appui et un repos ne tiennent jamais ensemble entre deux lectures : chaque appui attend seul.
    let jeu = Jeu { n: 800, repos: (110, 700), a_coup: 100 };
    println!("{} appuis de 25 a 180 ms, tours de 28 a 45 ms, a-coups de 100 ms : de l'appui a la lecture", jeu.n);
    println!("reglages   lieu      perdus doubles   tard  tours    moyen   median     pire  1er appui");
    let mut tards = Vec::new();
    for garde in [Garde::Taps, Garde::Rien] {
        for (nom, r) in
            [("rien", RIEN), ("reactif", REACTIF), ("fraiches", FRAICHES), ("les deux", LES_DEUX), ("vite", VITE)]
        {
            let c = partie(hub, garde, r, jeu);
            let mut tries = c.delais.clone();
            tries.sort_unstable();
            let ms = |us: u64| us as f64 / 1e3;
            println!(
                "{nom:<10} {:<9} {:6} {:7} {:5.1}% {:6} {:5.2} ms {:5.1} ms {:5.1} ms {:6.1} ms",
                if garde == Garde::Taps { "a pied" } else { "vehicule" },
                c.perdus,
                c.doubles,
                c.tard as f64 * 100.0 / tries.len() as f64,
                c.tours,
                ms(tries.iter().sum::<u64>()) / tries.len() as f64,
                ms(tries[tries.len() / 2]),
                ms(tries[tries.len() - 1]),
                ms(c.delais[0]),
            );
            assert_eq!((c.doubles, c.fondus), (0, 0), "{nom} {garde:?}");
            // Le chemin d'avant, en véhicule, perd les appuis plus courts qu'un tour ; à pied, jamais.
            assert_eq!(c.perdus > 0, garde == Garde::Rien && !r.vite, "{nom} {garde:?} : {} perdus", c.perdus);
            // Au pire un tour de trop ; aucun avec tout : la lecture qui suit l'appui le montre.
            assert!(c.tours <= 1, "{nom} {garde:?} : {} tours", c.tours);
            assert!(!r.vite || c.tard == 0, "{garde:?} : {} un tour trop tard", c.tard);
            tards.push(c.tard);
        }
    }
    // À pied : chaque réglage en laisse moins que le précédent, et le jeu d'avant en laisse.
    let [rien, reactif, _, les_deux, vite] = tards[..5] else { panic!("cinq réglages") };
    assert!(rien > reactif && reactif > les_deux && les_deux >= vite && vite == 0, "{tards:?}");
}

#[test]
fn martelee_pendant_des_a_coups_une_touche_n_en_perd_aucun() {
    let hub = hub();
    // Jusqu'à huit appuis du même bouton entre deux lectures : à pied, tous rendus un par un ; ailleurs, avec
    // l'interrupteur, ceux du même intervalle ensemble.
    let jeu = Jeu { n: 800, repos: (40, 160), a_coup: 400 };
    for r in [RIEN, REACTIF, FRAICHES, LES_DEUX, VITE] {
        let c = partie(hub, Garde::Taps, r, jeu);
        assert_eq!((c.perdus, c.doubles, c.fondus), (0, 0, 0), "{r:?}");
    }
    let c = partie(hub, Garde::Rien, VITE, jeu);
    assert_eq!((c.perdus, c.doubles), (0, 0));
    println!("en vehicule, {} des {} appuis martelés sont rendus avec leur voisin", c.fondus, jeu.n);
    assert!(partie(hub, Garde::Rien, LES_DEUX, jeu).perdus > c.fondus);
}

#[test]
fn la_ligne_du_journal_dit_ce_qui_s_est_passe() {
    let hub = hub();
    let jeu = Jeu { n: 300, repos: (110, 700), a_coup: 100 };
    for garde in [Garde::Taps, Garde::Rien] {
        for r in [RIEN, REACTIF, LES_DEUX, VITE] {
            let c = partie(hub, garde, r, jeu);
            let ligne = c.ligne.expect("la ligne");
            assert!(ligne.delais.iter().map(|&us| u64::from(us)).eq(c.delais), "{garde:?} {r:?}");
            assert_eq!((ligne.tard as usize, ligne.perdus as usize), (c.tard, c.perdus), "{garde:?} {r:?}");
            assert!(ligne.appuis.is_empty());
        }
    }
}

#[test]
fn la_ligne_attend_dix_secondes_et_garde_les_appuis_en_route() {
    let mut s = Suivi::NEUF;
    let tenues = |vk: u8| {
        let mut bas = [0; 4];
        bas[case(vk).0] = case(vk).1;
        bas
    };
    let ms = 1_000;
    assert!(s.prendre(99_000 * ms).is_none(), "sans lecture, pas de ligne");
    s.releve(&[0; 4], |_| false, true, 1_000 * ms);
    s.lecture(1_002 * ms);
    // Vue par le relevé avant la lecture, à temps.
    s.appui(b'E', 1_010 * ms);
    s.releve(&tenues(b'E'), |_| false, true, 1_012 * ms);
    s.lecture(1_036 * ms);
    // Une lecture passe avant le relevé qui la voit : un tour trop tard.
    s.appui(b'F', 1_070 * ms);
    s.lecture(1_071 * ms);
    s.releve(&tenues(b'F'), |_| false, true, 1_072 * ms);
    s.lecture(1_106 * ms);
    // Remontée avant sa lecture, là où rien ne la garde.
    s.appui(b'G', 1_110 * ms);
    s.releve(&tenues(b'G'), |_| false, false, 1_112 * ms);
    s.releve(&[0; 4], |_| false, false, 1_120 * ms);
    // Un clic plus court qu'un relevé, et une touche que le jeu ne reçoit pas.
    s.appui(1, 1_130 * ms);
    s.appui(0x78, 1_130 * ms);
    s.releve(&[0; 4], |_| false, true, 1_132 * ms);
    s.lecture(1_140 * ms);
    // Le relevé l'a trouvée avant que la fenêtre ne l'apprenne.
    s.releve(&tenues(b'H'), |_| false, true, 1_141 * ms);
    s.appui(b'H', 1_142 * ms);
    assert_eq!(s.appuis.len(), 1, "il reste la touche que le jeu ne reçoit pas");
    s.releve(&[0; 4], |_| false, true, 2_140 * ms);
    assert!(s.appuis.is_empty(), "oubliée au bout d'une seconde");
    assert!(s.prendre(11_001 * ms).is_none());
    s.appui(b'K', 11_001 * ms);
    let ligne = s.prendre(11_002 * ms).expect("dix secondes").ligne(11_002 * ms);
    assert_eq!(
        ligne,
        "touches (HNH, LARP_HNH_TOUCHES_VITE) : 10.0 s, 5 lectures du jeu ; age des touches a la lecture 24.00 ms en \
         median, 59.00 au pire ; 3 appuis livres, de l'appui a la lecture 26.0 ms en median, 36.0 au pire ; 1 arrives \
         un tour trop tard, 1 perdus (plus courts qu'un tour)"
    );
    assert_eq!(s.appuis.len(), 1, "celui qui est en route compte pour la suivante");
    assert!(s.prendre(30_000 * ms).is_none(), "la suivante part de sa première lecture");
}

#[test]
fn un_appui_bref_ne_suit_ni_l_endroit_ni_la_direction_ni_le_temps() {
    let repos = PadState::default();
    let appui = PadState { buttons: B, right_trigger: 1.0, left_x: -1.0, ..repos };
    let neuf = |ici: u32| {
        let mut c = Courts { ici: Some(ici), ..Courts::default() };
        c.garder(repos, 0);
        c
    };
    // Trois à la fois, montrés par une lecture et une seule.
    let mut c = neuf(1);
    assert_eq!(c.garder(appui, 8_000), appui);
    assert_eq!(c.garder(repos, 16_000), appui);
    assert_eq!(c.garder(repos, 24_000), appui, "deux relevés avant la lecture");
    c.lu(appui);
    assert_eq!(c.garder(repos, 32_000), repos);
    // Il entre dans une voiture, ouvre un menu, perd la fenêtre : oubliés.
    for ici in [Some(2), None] {
        let mut c = neuf(1);
        c.garder(appui, 8_000);
        c.ici = ici;
        assert_eq!(c.garder(repos, 16_000), repos);
        c.ici = Some(1);
        assert_eq!(c.garder(repos, 24_000), repos);
        assert_eq!(c.garder(repos, 32_000), repos);
    }
    // Un appui qui commence au moment du changement est montré tant qu'il dure, sans plus.
    let mut c = neuf(1);
    c.ici = Some(2);
    assert_eq!(c.garder(appui, 8_000), appui);
    assert_eq!(c.garder(repos, 16_000), repos);
    // Le jeu ne lit plus depuis plus d'une seconde : un chargement.
    let mut c = neuf(1);
    c.garder(appui, 8_000);
    assert_eq!(c.garder(repos, 1_008_000), appui);
    assert_eq!(c.garder(repos, 1_008_001), repos);
    // La direction contraire tenue l'emporte ; l'autre axe ne change rien.
    let (gauche, droite) = (PadState { left_x: -1.0, ..repos }, PadState { left_x: 1.0, ..repos });
    let haut = PadState { left_y: 1.0, ..repos };
    let mut c = neuf(1);
    c.garder(gauche, 8_000);
    assert_eq!(c.garder(droite, 16_000), droite);
    assert_eq!(c.garder(repos, 24_000), droite);
    c.lu(droite);
    assert_eq!(c.garder(repos, 32_000), repos);
    c.garder(gauche, 40_000);
    assert_eq!(c.garder(haut, 48_000), PadState { left_x: -1.0, left_y: 1.0, ..repos });
    // Une pression à moitié n'est pas un appui.
    let doux = PadState { left_trigger: 0.6, ..repos };
    let mut c = neuf(1);
    assert_eq!(c.garder(doux, 8_000), doux);
    assert_eq!(c.garder(repos, 16_000), repos);
}

#[test]
fn un_relache_plus_court_qu_un_tour_se_voit_sauf_sur_le_stick() {
    let repos = PadState::default();
    let plein = PadState { buttons: B, left_trigger: 1.0, left_x: 1.0, ..repos };
    let mut c = Courts { ici: Some(0), ..Courts::default() };
    c.garder(repos, 0);
    assert_eq!(c.garder(plein, 8_000), plein);
    c.lu(plein);
    // Relâché puis repressé avant la lecture suivante : une lecture relevée, puis pressé tant qu'il dure.
    c.garder(repos, 16_000);
    let leve = PadState { left_x: 1.0, ..repos };
    assert_eq!(c.garder(plein, 24_000), leve);
    c.lu(leve);
    assert_eq!(c.garder(plein, 60_000), plein);
    c.lu(plein);
    assert_eq!(c.garder(plein, 90_000), plein);
    c.lu(plein);
    // Une manette tient le même bouton : le jeu ne le voit jamais relevé, l'appui s'y fond.
    c.garder(repos, 100_000);
    assert_eq!(c.garder(plein, 108_000), leve);
    c.lu(plein);
    assert_eq!(c.garder(plein, 116_000), plein);
    assert_eq!(c.garder(repos, 124_000), repos);
}

#[test]
fn une_touche_du_jeu_pressee_entre_deux_questions_est_dite_une_fois() {
    let b = Breves {
        tenues: [const { AtomicU64::new(0) }; 4],
        a: [const { AtomicU64::new(0) }; 256],
        ailleurs: AtomicU64::new(0),
    };
    let bas = |vk: u8| {
        let mut mots = [0; 4];
        mots[case(vk).0] = case(vk).1;
        mots
    };
    let ms = 1_000;
    b.noter(&bas(b'H'), true, 10 * ms);
    b.noter(&[0; 4], true, 20 * ms);
    assert!(b.donner(b'H', 33 * ms));
    assert!(!b.donner(b'H', 66 * ms), "une seule fois");
    // Tenue : un seul appui, et celles d'à côté n'y sont pour rien.
    b.noter(&bas(b'G'), true, 70 * ms);
    b.noter(&bas(b'G'), true, 78 * ms);
    assert!(!b.donner(b'H', 99 * ms) && !b.donner(b'X', 99 * ms) && b.donner(b'G', 99 * ms));
    b.noter(&bas(b'G'), true, 110 * ms);
    assert!(!b.donner(b'G', 132 * ms));
    // Ctrl sans côté : l'une ou l'autre.
    for cote in [0xA2, 0xA3] {
        b.noter(&[0; 4], true, 140 * ms);
        b.noter(&bas(cote), true, 150 * ms);
        assert!(b.donner(0x11, 165 * ms) && !b.donner(0x11, 170 * ms));
    }
    // Pressée dans un menu, ou il y a trop longtemps : elle n'est pas pour le monde.
    b.noter(&[0; 4], true, 180 * ms);
    b.noter(&bas(b'X'), false, 190 * ms);
    b.noter(&bas(b'X'), true, 200 * ms);
    assert!(!b.donner(b'X', 210 * ms));
    b.noter(&[0; 4], true, 220 * ms);
    b.noter(&bas(b'X'), true, 230 * ms);
    assert!(!b.donner(b'X', 1_230 * ms + 1));
}

#[test]
fn la_seconde_lecture_d_un_tour_rend_la_premiere() {
    let lu = AtomicU64::new(0);
    assert!(!deja_lu(&lu, 0, 0) && !deja_lu(&lu, 0, 0), "sans compte de tours, chaque lecture relève");
    assert!(!deja_lu(&lu, 7, 5_000), "la première du tour");
    assert!(deja_lu(&lu, 7, 40), "la seconde");
    assert!(!deja_lu(&lu, 7, 8_000), "le jeu n'avance plus : le relevé est vieux");
    assert!(!deja_lu(&lu, 8, 40), "le tour suivant relève, même tout près du fil de relevé");
}

#[test]
fn une_lecture_attend_le_releve_en_cours_mais_pas_longtemps() {
    let verrou = Mutex::new(());
    assert!(attendre(&verrou).is_ok());
    let tenu = verrou.lock().unwrap();
    std::thread::scope(|s| {
        let refus = s.spawn(|| matches!(attendre(&verrou), Err(TryLockError::WouldBlock)));
        assert!(refus.join().unwrap(), "tenu tout ce temps : la lecture passe sans lui");
    });
    drop(tenu);
    std::thread::scope(|s| {
        // Rendu pendant l'attente, au moins une fois sur mille même quand la machine est pleine.
        let pris = (0..1_000).any(|_| {
            let tenu = verrou.lock().unwrap();
            let lecture = s.spawn(|| attendre(&verrou).is_ok());
            drop(tenu);
            lecture.join().unwrap()
        });
        assert!(pris);
    });
}

#[test]
fn les_messages_disent_la_touche_et_son_cote() {
    let scan = |s: isize, droite: bool| s << 16 | isize::from(droite) << 24;
    for (message, wparam, lparam, dit) in [
        (wm::WM_KEYDOWN, 0x52, 0, Some((0x52, true))),
        (wm::WM_KEYDOWN, 0x52, 1 << 30, None),
        (wm::WM_KEYUP, 0x52, 3 << 30, Some((0x52, false))),
        (wm::WM_KEYDOWN, 0x10, scan(0x2A, false), Some((0xA0, true))),
        (wm::WM_KEYDOWN, 0x10, scan(0x36, false), Some((0xA1, true))),
        (wm::WM_KEYDOWN, 0x11, scan(0x1D, false), Some((0xA2, true))),
        (wm::WM_KEYDOWN, 0x11, scan(0x1D, true), Some((0xA3, true))),
        (wm::WM_SYSKEYDOWN, 0x12, scan(0x38, false), Some((0xA4, true))),
        (wm::WM_SYSKEYUP, 0x12, scan(0x38, true) | 1 << 30, Some((0xA5, false))),
        (wm::WM_LBUTTONDOWN, 0, 0, Some((1, true))),
        (wm::WM_RBUTTONUP, 0, 0, Some((2, false))),
        (wm::WM_XBUTTONDOWN, 2 << 16, 0, Some((6, true))),
        (wm::WM_MOUSEWHEEL, 120 << 16, 0, Some((0, false))),
        (wm::WM_MOUSEMOVE, 0, 0, None),
        (wm::WM_CHAR, 0x52, 0, None),
    ] {
        assert_eq!(bouge(message, wparam, lparam), dit, "{message:#x} {wparam:#x} {lparam:#x}");
    }
}

#[test]
fn eteint_par_defaut_et_les_touches_d_un_clavier_francais_sont_demandees() {
    for (mot, choix) in [
        ("", Choix::Rien),
        ("0", Choix::Rien),
        ("non", Choix::Rien),
        ("1", Choix::Vite),
        (" On ", Choix::Vite),
        ("oui", Choix::Vite),
        ("mesure", Choix::Mesure),
    ] {
        assert_eq!(lire(mot), choix, "{mot:?}");
    }
    if std::env::var_os("LARP_HNH_TOUCHES_VITE").is_none() {
        assert!(!on() && !mesure());
        // Rien n'est relevé en plus, rien n'est gardé, rien n'est dit.
        let mut c = Courts::default();
        c.releve(&[KeyState { virtual_key: b'H', ..KeyState::default() }], false, 8_000);
        let appui = PadState { buttons: B, ..PadState::default() };
        assert_eq!((c.ici, c.garder(appui, 8_000)), (None, appui));
        assert_eq!(c.garder(PadState::default(), 16_000), PadState::default());
        assert!(!court(b'H'));
    }
    // ZQSD, les chiffres du haut, ² ù * $ ^ < et la virgule, Échap, Entrée, les flèches, F1 à F12, Maj, Ctrl, Alt.
    let touches = b"ZQSDAEWX0123456789".iter().copied().chain([
        0xDE, 0xC0, 0xDC, 0xBA, 0xDD, 0xE2, 0xBC, 0xDB, 0xDF, 0x1B, 0x0D, 0x25, 0x26, 0x27, 0x28, 0x70, 0x7B, 0xA0, 0xA1,
        0xA2, 0xA3, 0xA4, 0xA5, 0x09, 0x14, 0x20, 0x08, 0x2E, 0x60, 0x6F,
    ]);
    assert!(touches.into_iter().all(du_clavier));
    let demandees = (0..=0xFF).filter(|&vk| du_clavier(vk)).count();
    println!("{demandees} touches demandees par lecture");
    assert!(demandees <= 100 && !du_clavier(1) && !du_clavier(0x10) && !du_clavier(0xFF));
}
