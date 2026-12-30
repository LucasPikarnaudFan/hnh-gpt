//! The pairs against a title that follows the rule read in the real one: a
//! press of each button within 99 ms, taken in the update that sees the
//! second, given up past it, at rest again once both are let go. What it did
//! shows only on its control ([`Jeu::prise`]), as in the real one.

use super::*;
use crate::modules::gameinput::hnh_vite::Courts;
use crate::modules::gameinput::taps::Taps;

const LS: u32 = LEFT_STICK;
const RS: u32 = RIGHT_STICK;
const DEUX: u32 = LS | RS;
const MS: u64 = 1000;

/// What the rule leaves open, or was seen both ways while the title ran.
#[derive(Clone, Copy, Debug, Default)]
struct Regle {
    /// Taken, a mapping waits for both to be let go (3); else it rests at once.
    attend: bool,
    /// Given up, it waits for the one still down (1); else it rests at once.
    boude: bool,
    /// Given up shows for one update (8) before that.
    huit: bool,
    /// How long it takes to rest once let go.
    pose: u64,
}

const REGLES: [Regle; 6] = [
    Regle { attend: true, boude: true, huit: false, pose: 0 },
    Regle { attend: true, boude: false, huit: false, pose: 0 },
    Regle { attend: false, boude: true, huit: true, pose: 0 },
    Regle { attend: false, boude: false, huit: false, pose: 0 },
    Regle { attend: false, boude: false, huit: true, pose: 60 * MS },
    Regle { attend: true, boude: true, huit: true, pose: 60 * MS },
];

/// The title: one mapping of one pair, updated once a frame.
struct Jeu {
    regle: Regle,
    paire: u32,
    etat: u32,
    /// The buttons gone down so far, and when the first did.
    faits: u32,
    debut: u64,
    /// The buttons of its last reading, and when one was last down.
    avant: u32,
    lache: u64,
    /// Its last update took the pair, and all that did.
    prise: bool,
    actions: u32,
    accord: Accord,
    /// The mapping is there at all, and another that never moves from this state.
    attend: bool,
    bloque: Option<u32>,
}

impl Jeu {
    fn new(paire: u32, regle: Regle) -> Self {
        Self {
            regle,
            paire,
            etat: 4,
            faits: 0,
            debut: 0,
            avant: 0,
            lache: 0,
            prise: false,
            actions: 0,
            accord: Accord::default(),
            attend: true,
            bloque: None,
        }
    }

    /// Our look, as an update starts: what the last one left.
    fn regarde(&mut self) {
        let etats: Vec<u32> = [self.etat].into_iter().chain(self.bloque).collect();
        let prise = std::mem::take(&mut self.prise);
        self.accord = hnh_accords::tour_d_essai(self.accord, if self.attend { &etats } else { &[] }, prise);
    }

    /// The update itself, with the pad it read.
    fn avance(&mut self, boutons: u32, now: u64) {
        let boutons = boutons & self.paire;
        let presses = boutons & !std::mem::replace(&mut self.avant, boutons);
        if boutons != 0 {
            self.lache = now;
        }
        let abandon = if self.regle.boude && boutons != 0 { 1 } else { 4 };
        if self.etat == 8 {
            self.etat = abandon;
        }
        if matches!(self.etat, 1 | 3) {
            if boutons != 0 || now - self.lache < self.regle.pose {
                return;
            }
            self.etat = 4;
        }
        if self.etat == 4 {
            (self.debut, self.faits) = (now, 0);
        }
        self.faits |= presses;
        self.etat = if self.faits == self.paire {
            self.actions += 1;
            self.prise = true;
            if self.regle.attend { 3 } else { 4 }
        } else if self.faits == 0 {
            4
        } else if now - self.debut < 99 * MS {
            6
        } else if self.regle.huit {
            8
        } else {
            abandon
        };
    }
}

std::thread_local! {
    /// The benches of this thread run as under `LARP_HNH_TOUCHES_VITE` ([`Banc::vite`]).
    static VITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The keyboard, sampled every 8 ms, and the title, reading at its frames.
struct Banc {
    /// Each reading of the title samples the keys at its own time, between two polls; the presses shorter than a
    /// frame are kept where the taps rest.
    vite: bool,
    courts: Courts,
    taps: Taps,
    /// The taps are kept: on foot, under the title's own camera.
    actif: bool,
    jeu: Jeu,
    place: usize,
    now: u64,
    image: u64,
    prochaine: u64,
    /// The title steps with its reading of so many frames before.
    retard: usize,
    /// Its update starts, and our look with it, a poll before it reads.
    regard_avant: bool,
    vu: bool,
    /// It reads twice a frame, and only the second counts.
    deux_lectures: bool,
    /// A pad in the hands holds these.
    manette: u32,
    /// The keys' own buttons, and each reading of the title: when, the keys', what it got.
    lectures: Vec<(u64, u32, u32)>,
}

impl Banc {
    fn new(paire: u32, image: u64, regle: Regle) -> Self {
        Self {
            vite: VITE.get(),
            courts: Courts::default(),
            taps: Taps::default(),
            actif: true,
            jeu: Jeu::new(paire, regle),
            place: BOUTONS.iter().position(|&b| b == paire).unwrap(),
            now: 1_000_000,
            image,
            prochaine: 1_000_000 + image,
            retard: 0,
            regard_avant: false,
            vu: false,
            deux_lectures: false,
            manette: 0,
            lectures: Vec::new(),
        }
    }

    fn releve(&mut self, touches: u32, now: u64) -> PadState {
        let mut accords = [Accord::default(); NOMBRE];
        accords[self.place] = self.jeu.accord;
        self.taps.combinaisons.essai = Some(accords);
        let mut pad = self.taps.poll(PadState { buttons: touches, ..PadState::default() }, self.actif, now);
        self.courts.a_l_endroit((self.vite && !self.actif).then_some(0));
        pad = self.courts.garder(pad, now);
        pad.buttons |= self.manette;
        pad
    }

    fn lu(&mut self, pad: PadState) {
        self.taps.read(pad);
        self.courts.lu(pad);
    }

    fn pas(&mut self, touches: u32) {
        let mut rendu = self.releve(touches, self.now);
        if self.regard_avant && !self.vu && self.now + 8 * MS >= self.prochaine {
            self.jeu.regarde();
            self.vu = true;
        }
        // The reading comes with the poll, or on its own time before the next one, with its own sample.
        let lit = if self.vite { self.now.max(self.prochaine) } else { self.now };
        if self.prochaine <= lit && lit < self.now + 8 * MS {
            if self.vite {
                rendu = self.releve(touches, lit);
            }
            self.lu(rendu);
            if self.deux_lectures {
                rendu = self.releve(touches, lit + 2 * MS);
                self.lu(rendu);
            }
            self.lectures.push((lit, touches, rendu.buttons));
            if !std::mem::take(&mut self.vu) {
                self.jeu.regarde();
            }
            let compte = self.lectures.len().checked_sub(1 + self.retard);
            self.jeu.avance(compte.map_or(0, |i| self.lectures[i].2), lit);
            self.prochaine = lit + self.image;
        }
        self.now += 8 * MS;
    }

    /// Holds `touches` for `ms` milliseconds.
    fn tient(&mut self, touches: u32, ms: u64) -> &mut Self {
        let fin = self.now + ms * MS;
        while self.now < fin {
            self.pas(touches);
        }
        self
    }

    fn etape(&self) -> Etape {
        self.taps.combinaisons.etapes[self.place]
    }

    fn inchange(&self) -> bool {
        self.lectures.iter().all(|&(_, touches, lu)| touches == lu)
    }

    fn dernier(&self) -> u32 {
        self.lectures.last().unwrap().2
    }
}

const IMAGES: [u64; 6] = [8 * MS, 16_667, 22 * MS, 33_333, 50 * MS, 90 * MS];

/// Every rule at every frame time, with the taps kept (on foot, under the title's own camera) and without.
fn cas() -> impl Iterator<Item = (u64, Regle, bool)> {
    IMAGES
        .into_iter()
        .flat_map(|image| REGLES.map(|regle| (image, regle)))
        .flat_map(|(image, regle)| [(image, regle, true), (image, regle, false)])
}

#[test]
fn deux_touches_font_l_action_une_seule_fois_quel_que_soit_l_ecart() {
    for (image, regle, actif) in cas() {
        for premiere in [LS, RS] {
            for ecart in [8, 16, 24, 40, 64, 80, 88, 96, 104, 120, 200, 300, 700, 2400] {
                let mut b = Banc::new(DEUX, image, regle);
                (b.actif, b.regard_avant) = (actif, premiere == RS);
                b.tient(0, 100).tient(premiere, ecart);
                let dit = format!("image {image}, {regle:?}, ecart {ecart}, taps {actif}");
                assert_eq!(b.jeu.actions, 0, "{dit}");
                let appui = b.now;
                while b.jeu.actions == 0 && b.now < appui + 2000 * MS {
                    b.pas(DEUX);
                }
                let attente = (b.now - appui) / MS;
                assert!(attente <= 140 + (regle.pose + 10 * image) / MS, "{attente} ms, {dit}");
                b.tient(DEUX, 1500);
                assert_eq!(b.jeu.actions, 1, "{dit}");
                // Held all along, the keys are the pad's again.
                assert!(b.lectures.iter().rev().take(5).all(|&(_, _, lu)| lu == DEUX));
                b.tient(0, 400);
                assert_eq!((b.dernier(), b.jeu.actions), (0, 1), "{dit}");
            }
        }
    }
}

#[test]
fn la_touche_qui_vaut_les_deux_n_est_jamais_changee() {
    for (image, regle, actif) in cas() {
        let mut b = Banc::new(DEUX, image, regle);
        b.actif = actif;
        for n in 1..=4 {
            b.tient(0, 400).tient(DEUX, 200 * n);
            assert_eq!(b.jeu.actions, n as u32);
        }
        assert!(b.inchange());
    }
}

#[test]
fn deux_touches_presque_ensemble_restent_au_jeu() {
    for (image, regle, actif) in cas().filter(|cas| cas.0 < 40 * MS) {
        for ecart in [8, 16, 24, 40] {
            let mut b = Banc::new(DEUX, image, regle);
            b.actif = actif;
            b.tient(0, 100).tient(LS, ecart).tient(DEUX, 900).tient(0, 300);
            assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}, ecart {ecart}");
            assert!(b.inchange(), "image {image}, {regle:?}, ecart {ecart}");
        }
    }
}

#[test]
fn un_jeu_en_retard_de_plusieurs_images_prend_la_paire_une_fois() {
    // A title that takes what it read some frames before: not taken yet is not given up.
    for (image, regle, actif) in cas() {
        for (retard, ecart) in [(1, 40), (2, 8), (2, 40), (3, 24), (4, 40)] {
            if retard == 4 && image > 10 * MS {
                continue;
            }
            let mut b = Banc::new(DEUX, image, regle);
            (b.actif, b.retard) = (actif, retard);
            b.tient(0, 200).tient(LS, ecart).tient(DEUX, 900).tient(0, 300);
            assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}, {retard} frames late");
            assert!(b.inchange());
        }
    }
}

#[test]
fn une_frappe_pas_encore_lue_n_est_pas_une_manette() {
    // The second key goes down as the title gives up: shown once with the first one up, then both up.
    for (image, regle, _) in cas().filter(|cas| cas.0 > 30 * MS && cas.2) {
        for ecart in (88..240).step_by(8) {
            let mut b = Banc::new(DEUX, image, regle);
            b.regard_avant = true;
            b.tient(0, 200).tient(LS, ecart).tient(DEUX, 1500).tient(0, 400);
            assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}, ecart {ecart}");
        }
    }
}

#[test]
fn la_seconde_touche_tapee_deux_fois_fait_deux_actions() {
    for (image, regle, _) in cas().filter(|cas| cas.0 > 16 * MS && cas.0 < 60 * MS && cas.2) {
        let mut b = Banc::new(DEUX, image, regle);
        b.tient(0, 100).tient(LS, 400);
        for n in 1..=5 {
            b.tient(DEUX, 120).tient(LS, 600);
            assert_eq!(b.jeu.actions, n, "image {image}, {regle:?}");
        }
        assert_eq!(b.dernier(), LS, "Ctrl alone is Ctrl again");
    }
}

#[test]
fn une_touche_tenue_longtemps_garde_son_action() {
    for (image, regle, actif) in cas() {
        let mut b = Banc::new(DEUX, image, regle);
        b.actif = actif;
        b.tient(0, 100).tient(LS, 2600).tient(DEUX, 900);
        assert!(b.inchange() && b.jeu.actions == 0, "image {image}, {regle:?}");
        // The other key pressed again soon after is a second try.
        b.tient(LS, 300).tient(DEUX, 1200);
        assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}");
        b.tient(0, 300);
        assert_eq!(b.dernier(), 0);
    }
}

#[test]
fn un_appui_tres_bref_compte_quand_meme() {
    for (image, regle, actif) in cas().filter(|cas| cas.0 > 16 * MS) {
        for apres in [LS, 0] {
            let mut b = Banc::new(DEUX, image, regle);
            b.actif = actif;
            b.tient(0, 100).tient(LS, 300).tient(DEUX, 16).tient(apres, 1200);
            assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}, {apres:#x} after, taps {actif}");
            assert_eq!(b.dernier(), apres);
        }
    }
}

#[test]
fn ailleurs_rien_ne_change() {
    for (image, regle, actif) in cas() {
        let mut b = Banc::new(DEUX, image, regle);
        (b.actif, b.jeu.attend) = (actif, false);
        for touches in [0, LS, DEUX, RS, DEUX, LS, 0, RS, DEUX, 0] {
            b.tient(touches, 250);
        }
        assert!(b.inchange());
        // One key alone, or another pair, is nobody's business either.
        let mut b = Banc::new(DEUX, image, regle);
        b.actif = actif;
        for touches in [0, LS, 0, RS, 0, LEFT_SHOULDER, LEFT_SHOULDER | RIGHT_SHOULDER, 0, LS | LEFT_SHOULDER, 0] {
            b.tient(touches, 250);
        }
        assert!(b.inchange() && b.jeu.actions == 0);
    }
}

#[test]
fn les_gachettes_hautes_marchent_pareil_et_le_reste_du_pad_passe() {
    let deux = LEFT_SHOULDER | RIGHT_SHOULDER;
    for regle in REGLES {
        let mut b = Banc::new(deux, 33_333, regle);
        b.tient(0x4, 100).tient(LEFT_SHOULDER | 0x4, 300).tient(deux | 0x4, 900).tient(0x4, 200);
        assert_eq!(b.jeu.actions, 1);
        assert!(b.lectures.iter().skip(1).all(|&(_, touches, lu)| touches & !deux == lu & !deux));
    }
}

#[test]
fn le_jeu_qui_cesse_d_attendre_rend_les_touches() {
    let mut b = Banc::new(DEUX, 33_333, REGLES[0]);
    b.tient(0, 100).tient(LS, 300).tient(DEUX, 40);
    assert!(matches!(b.etape(), Etape::Leve { .. }));
    b.jeu.attend = false;
    b.tient(DEUX, 200);
    assert_eq!((b.etape(), b.dernier()), (Etape::Fait, DEUX));
    // It asks again while they are held: they have to be pressed again.
    b.jeu.attend = true;
    let avant = b.jeu.actions;
    b.tient(DEUX, 500);
    assert_eq!(b.etape(), Etape::Fait);
    b.tient(LS, 200).tient(DEUX, 900);
    assert_eq!(b.jeu.actions, avant + 1);
}

#[test]
fn un_jeu_arrete_ne_garde_pas_les_touches() {
    // No update and no reading any more, as while a place loads.
    for regle in REGLES {
        let mut b = Banc::new(DEUX, 33_333, regle);
        b.tient(0, 100).tient(LS, 300).tient(DEUX, 24);
        b.prochaine = u64::MAX;
        b.tient(DEUX, 2500);
        assert_eq!(b.etape(), Etape::Fait);
        // The window losing the keyboard forgets it all.
        b.taps.combinaisons.ici(Some("ailleurs"));
        assert_eq!(b.releve(0, b.now), PadState::default());
        assert_eq!(b.etape(), Etape::Libre);
    }
}

#[test]
fn un_a_coup_du_jeu_ne_perd_ni_ne_double_l_action() {
    for (_, regle, actif) in cas().filter(|cas| cas.0 == IMAGES[0]) {
        for coup in [150, 300, 500, 650, 750, 850, 900] {
            for apres in [8, 40, 64, 120, 200] {
                let mut b = Banc::new(DEUX, 33_333, regle);
                b.actif = actif;
                b.tient(0, 200).tient(LS, 400).tient(DEUX, apres);
                b.prochaine = b.now + coup * MS;
                b.tient(DEUX, 2500).tient(0, 400);
                assert_eq!(b.jeu.actions, 1, "{coup} ms, {apres} ms in, {regle:?}, taps {actif}");
                assert_eq!(b.dernier(), 0);
            }
        }
    }
}

#[test]
fn deux_lectures_par_image_n_en_perdent_aucune() {
    for (image, regle, actif) in cas() {
        for ecart in [40, 120, 300, 700] {
            let mut b = Banc::new(DEUX, image, regle);
            (b.actif, b.deux_lectures) = (actif, true);
            b.tient(0, 200).tient(LS, ecart).tient(DEUX, 1500).tient(0, 400);
            assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}, ecart {ecart}, taps {actif}");
        }
    }
}

#[test]
fn une_autre_regle_bloquee_n_arrete_pas_la_paire() {
    for (image, regle, _) in cas().filter(|cas| cas.2) {
        for bloque in [1, 3, 6] {
            let mut b = Banc::new(DEUX, image, regle);
            b.jeu.bloque = Some(bloque);
            b.tient(0, 200).tient(LS, 300).tient(DEUX, 1100).tient(0, 400);
            assert_eq!(b.jeu.actions, 1, "image {image}, {regle:?}, other at {bloque}");
            assert_eq!(b.dernier(), 0);
        }
    }
}

#[test]
fn un_bouton_tenu_sur_une_manette_rend_vite_les_touches() {
    for (image, regle, actif) in cas() {
        let mut b = Banc::new(DEUX, image, regle);
        (b.actif, b.manette) = (actif, LS);
        b.tient(0, 300).tient(LS, 300);
        let appui = b.now;
        b.tient(DEUX, 1500);
        // The pad never lets go: both keys are soon the pad's again.
        assert_eq!(b.etape(), Etape::Fait);
        let sans: Vec<u64> = b.lectures.iter().filter(|l| l.0 >= appui && l.2 & RS == 0).map(|l| l.0).collect();
        assert!(sans.len() <= 4, "{} readings without the second key, image {image}", sans.len());
        b.manette = 0;
        b.tient(0, 200);
        assert_eq!(b.dernier(), 0);
        // The pad alone is never touched.
        b.manette = DEUX;
        b.tient(0, 300);
        assert_eq!(b.dernier(), DEUX);
    }
}

#[test]
fn coupee_puis_rendue_l_aide_ne_double_rien() {
    for (image, regle, actif) in cas() {
        for quand in (0..480).step_by(24) {
            for duree in [8, 40, 300] {
                for taps in [true, false] {
                    let mut b = Banc::new(DEUX, image, regle);
                    b.actif = actif;
                    b.tient(0, 200).tient(LS, 300).tient(DEUX, quand);
                    // The wheel opens, or the script's camera takes over, and goes.
                    if taps {
                        b.actif = !actif;
                    } else {
                        b.taps.combinaisons.ici(Some("roue ouverte"));
                    }
                    b.tient(DEUX, duree);
                    b.taps.combinaisons.ici(None);
                    b.actif = actif;
                    b.tient(DEUX, 1200).tient(0, 500);
                    let dit = format!("image {image}, {regle:?}, at {quand} for {duree}, taps {taps} {actif}");
                    assert!(b.jeu.actions <= 1, "{} times, {dit}", b.jeu.actions);
                    // Only the help's own cut may lose it.
                    assert!(!taps || b.jeu.actions == 1, "lost, {dit}");
                    assert_eq!(b.dernier(), 0, "{dit}");
                }
            }
        }
    }
}

#[test]
fn coupee_elle_ne_change_rien_et_le_dit_une_fois() {
    let mut b = Banc::new(DEUX, 33_333, REGLES[0]);
    b.taps.combinaisons.ici(Some("roue ouverte"));
    for n in 1..=3 {
        b.tient(LS, 300).tient(DEUX, 700).tient(0, 200);
        assert_eq!(b.taps.combinaisons.coupes, n);
    }
    assert!(b.inchange() && b.jeu.actions == 0);
    // Nothing to say of keys the title waits for no pair of.
    b.jeu.attend = false;
    b.tient(LS, 300).tient(DEUX, 700).tient(0, 200);
    assert_eq!(b.taps.combinaisons.coupes, 3);
}

#[test]
fn au_hasard_toujours_une_action_par_appui_a_deux() {
    let mut graine = 0x9e37_79b9_7f4a_7c15u64;
    let mut hasard = |max: u64| {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        graine % max
    };
    for tirage in 0..4000 {
        let regle = Regle {
            attend: hasard(2) == 0,
            boude: hasard(2) == 0,
            huit: hasard(2) == 0,
            pose: hasard(3) * 30 * MS,
        };
        let mut b = Banc::new(DEUX, 7 * MS + hasard(60) * MS, regle);
        b.retard = hasard(2) as usize;
        b.regard_avant = hasard(2) == 0;
        b.actif = hasard(3) != 0;
        b.tient(0, 100);
        for n in 1..=4u32 {
            let premiere = if hasard(2) == 0 { LS } else { RS };
            let ecart = if hasard(2) == 0 { 8 + hasard(130) } else { 8 + hasard(2300) };
            let (tenues, apres) = (16 + hasard(900), hasard(400));
            b.tient(premiere, ecart).tient(DEUX, tenues).tient(if hasard(2) == 0 { LS } else { RS }, apres);
            if hasard(4) == 0 {
                // A hitch.
                b.prochaine = b.now + hasard(350) * MS;
            }
            b.tient(0, 1300);
            assert_eq!(
                b.jeu.actions, n,
                "tirage {tirage}, ecart {ecart} ms, tenues {tenues} ms, image {}, {regle:?}, taps {}", b.image, b.actif
            );
            assert_eq!(b.dernier(), 0);
        }
    }
}

#[test]
fn avec_les_touches_vite_les_memes_essais_passent() {
    VITE.set(true);
    deux_touches_font_l_action_une_seule_fois_quel_que_soit_l_ecart();
    la_touche_qui_vaut_les_deux_n_est_jamais_changee();
    deux_touches_presque_ensemble_restent_au_jeu();
    un_jeu_en_retard_de_plusieurs_images_prend_la_paire_une_fois();
    une_frappe_pas_encore_lue_n_est_pas_une_manette();
    la_seconde_touche_tapee_deux_fois_fait_deux_actions();
    une_touche_tenue_longtemps_garde_son_action();
    un_appui_tres_bref_compte_quand_meme();
    ailleurs_rien_ne_change();
    les_gachettes_hautes_marchent_pareil_et_le_reste_du_pad_passe();
    le_jeu_qui_cesse_d_attendre_rend_les_touches();
    un_jeu_arrete_ne_garde_pas_les_touches();
    un_a_coup_du_jeu_ne_perd_ni_ne_double_l_action();
    deux_lectures_par_image_n_en_perdent_aucune();
    une_autre_regle_bloquee_n_arrete_pas_la_paire();
    un_bouton_tenu_sur_une_manette_rend_vite_les_touches();
    coupee_puis_rendue_l_aide_ne_double_rien();
    coupee_elle_ne_change_rien_et_le_dit_une_fois();
    au_hasard_toujours_une_action_par_appui_a_deux();
}
