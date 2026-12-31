//! HNH, 31 déc. 2026 : la manette dans la fenêtre du menu de mods (`larp_gpu::overlay::hnh_fenetre`, F4). Sans ce menu,
//! rien ici ne change un bouton.
//!
//! View (Share, Create) tenu puis croix haut l'ouvre et la ferme. Ouverte, la croix choisit, A valide, B revient, les
//! gâchettes hautes changent de page. Les sticks, les gâchettes et le reste vont au jeu, comme les lettres du clavier :
//! on peut marcher ou conduire.
//!
//! Un bouton qu'elle a pris le reste jusqu'à ce qu'on le lâche, même fermée entre-temps ; un bouton tenu avant qu'elle
//! s'ouvre reste au jeu. Il ne garde donc jamais un bouton enfoncé, et n'en reçoit jamais la fin d'un.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_gpu::overlay::hnh_fenetre as fenetre;

use super::{A, B, DOWN, LEFT, LEFT_SHOULDER, PadState, RIGHT, RIGHT_SHOULDER, UP, VIEW};

const AVANT_DE_REPETER: Duration = Duration::from_millis(400);
const REPETER: Duration = Duration::from_millis(90);
const RETOUR: u8 = 0x08;
const ECHAP: u8 = 0x1B;
/// Le bouton, et la touche de la fenêtre dont il tient lieu.
const TOUCHES: [(u32, u8); 8] =
    [(UP, 0x26), (DOWN, 0x28), (LEFT, 0x25), (RIGHT, 0x27), (A, 0x0D), (B, RETOUR), (LEFT_SHOULDER, 0x21), (RIGHT_SHOULDER, 0x22)];

/// Ce que la manette fait à la fenêtre ; les essais en donnent une fausse.
trait Fenetre {
    fn visible(&self) -> bool;
    /// Une valeur se tape, ou une liste est ouverte.
    fn saisie(&self) -> bool;
    fn repete(&self, v: u8) -> bool;
    fn basculer(&mut self);
    fn touche(&mut self, v: u8, encore: u32);
}

struct Vraie;

impl Fenetre for Vraie {
    fn visible(&self) -> bool {
        fenetre::visible()
    }
    fn saisie(&self) -> bool {
        fenetre::tout_a_elle()
    }
    fn repete(&self, v: u8) -> bool {
        fenetre::repete(v)
    }
    fn basculer(&mut self) {
        fenetre::basculer();
    }
    fn touche(&mut self, v: u8, encore: u32) {
        fenetre::touche(v, encore);
    }
}

struct Manette {
    /// Les boutons pris par la fenêtre et pas encore lâchés.
    pris: u32,
    /// Ceux tenus au dernier relevé, pris ou non.
    tenus: u32,
    /// Celui qui se répète, sa touche, quand, et combien de fois déjà.
    encore: Option<(u32, u8, Instant, u32)>,
}

static MANETTE: Mutex<Manette> = Mutex::new(Manette { pris: 0, tenus: 0, encore: None });

impl Manette {
    /// Donne ses boutons à la fenêtre, et rend au jeu tout le reste.
    fn trier(&mut self, mut pad: PadState, t: Instant, f: &mut impl Fenetre) -> PadState {
        let neufs = pad.buttons & !self.tenus;
        self.tenus = pad.buttons;
        self.pris &= pad.buttons;
        if neufs & UP != 0 && pad.buttons & VIEW != 0 {
            self.pris |= UP | VIEW;
            self.encore = None;
            f.basculer();
        } else if neufs != 0 && f.visible() {
            for (bouton, v) in TOUCHES {
                if neufs & bouton == 0 {
                    continue;
                }
                self.pris |= bouton;
                // Dans une saisie, Retour arrière efface une lettre : B en sort.
                let v = if v == RETOUR && f.saisie() { ECHAP } else { v };
                f.touche(v, 0);
                self.encore = f.repete(v).then_some((bouton, v, t + AVANT_DE_REPETER, 0));
            }
        }
        if let Some((bouton, v, quand, fois)) = self.encore {
            if self.pris & bouton == 0 || !f.visible() {
                self.encore = None;
            } else if t >= quand {
                f.touche(v, fois + 1);
                self.encore = Some((bouton, v, t + REPETER, fois + 1));
            }
        }
        pad.buttons &= !self.pris;
        pad
    }
}

/// Le relevé de la manette passe par ici, après le menu des réglages (F10). Une faute ici ferme la fenêtre et rend tout au
/// jeu : la manette, elle, marche toujours.
pub(super) fn boutons(pad: PadState) -> PadState {
    if !fenetre::branchee() {
        return pad;
    }
    std::panic::catch_unwind(|| MANETTE.lock().unwrap_or_else(|e| e.into_inner()).trier(pad, Instant::now(), &mut Vraie))
        .inspect_err(|_| fenetre::faute("manette"))
        .unwrap_or(pad)
}

#[cfg(test)]
mod essais {
    use super::super::{LEFT_STICK, MENU, X};
    use super::*;

    #[derive(Default)]
    struct Fausse {
        ouverte: bool,
        saisie: bool,
        touches: Vec<(u8, u32)>,
    }

    impl Fenetre for Fausse {
        fn visible(&self) -> bool {
            self.ouverte
        }
        fn saisie(&self) -> bool {
            self.saisie
        }
        fn repete(&self, v: u8) -> bool {
            fenetre::repete(v)
        }
        fn basculer(&mut self) {
            self.ouverte = !self.ouverte;
        }
        fn touche(&mut self, v: u8, encore: u32) {
            self.touches.push((v, encore));
        }
    }

    struct Banc(Manette, Fausse, Instant);

    impl Banc {
        fn neuf(ouverte: bool) -> Banc {
            Banc(Manette { pris: 0, tenus: 0, encore: None }, Fausse { ouverte, ..Default::default() }, Instant::now())
        }
        /// Un relevé, 8 ms plus tard ; rend les boutons que le jeu voit. Les sticks passent toujours.
        fn releve(&mut self, buttons: u32) -> u32 {
            self.2 += Duration::from_millis(8);
            let pad = PadState { buttons, left_y: 0.8, right_trigger: 0.5, ..Default::default() };
            let au_jeu = self.0.trier(pad, self.2, &mut self.1);
            assert_eq!((au_jeu.left_y, au_jeu.right_trigger), (0.8, 0.5));
            au_jeu.buttons
        }
        fn vues(&mut self) -> Vec<(u8, u32)> {
            std::mem::take(&mut self.1.touches)
        }
    }

    #[test]
    fn fermee_tout_va_au_jeu() {
        let mut b = Banc::neuf(false);
        for boutons in [UP, A | B, VIEW, VIEW | MENU, LEFT_SHOULDER | RIGHT_SHOULDER, UP, 0] {
            assert_eq!(b.releve(boutons), boutons);
        }
        assert!(b.vues().is_empty() && !b.1.ouverte);
    }

    #[test]
    fn view_puis_haut_l_ouvre_et_la_ferme() {
        let mut b = Banc::neuf(false);
        assert_eq!(b.releve(VIEW), VIEW);
        assert_eq!((b.releve(VIEW | UP), b.1.ouverte), (0, true));
        // Tenus : une seule fois, et le jeu ne les voit plus jusqu'à ce qu'on les lâche.
        assert_eq!((b.releve(VIEW | UP), b.releve(VIEW), b.releve(0), b.1.ouverte), (0, 0, 0, true));
        assert_eq!((b.releve(VIEW | UP), b.1.ouverte), (0, false));
        assert_eq!((b.releve(VIEW | UP | A), b.releve(0), b.releve(UP)), (A, 0, UP));
        assert!(b.vues().is_empty());
        // Haut d'abord, puis View : le téléphone du jeu, pas nous.
        assert_eq!((b.releve(0), b.releve(UP), b.releve(UP | VIEW), b.1.ouverte), (0, UP, UP | VIEW, false));
    }

    #[test]
    fn ouverte_elle_prend_ce_qui_la_fait_marcher() {
        let mut b = Banc::neuf(true);
        for (bouton, v) in TOUCHES {
            assert_eq!(b.releve(bouton | X | LEFT_STICK), X | LEFT_STICK);
            assert_eq!(b.vues(), [(v, 0)]);
            b.releve(0);
        }
        b.1.saisie = true;
        b.releve(B);
        assert_eq!(b.vues(), [(ECHAP, 0)]);
    }

    #[test]
    fn tenue_la_croix_se_repete_et_a_ne_se_repete_pas() {
        let mut b = Banc::neuf(true);
        (0..100).for_each(|_| assert_eq!(b.releve(DOWN), 0)); // 800 ms
        let vues = b.vues();
        assert_eq!(vues[0], (0x28, 0));
        assert!((4..=6).contains(&vues.len()) && vues.windows(2).all(|v| v[1] == (0x28, v[0].1 + 1)), "{vues:?}");
        b.releve(0);
        (0..100).for_each(|_| assert_eq!(b.releve(A), 0));
        assert_eq!(b.vues(), [(0x0D, 0)]);
    }

    #[test]
    fn un_bouton_garde_son_maitre_jusqu_au_bout() {
        // Tenu avant qu'elle s'ouvre : il reste au jeu.
        let mut b = Banc::neuf(false);
        assert_eq!(b.releve(A), A);
        b.1.ouverte = true;
        assert_eq!((b.releve(A), b.releve(A | B)), (A, A));
        assert_eq!(b.vues(), [(RETOUR, 0)]);
        // Pris, puis elle se ferme : le jeu ne voit ni la suite ni la fin.
        b.1.ouverte = false;
        assert_eq!((b.releve(A | B), b.releve(B), b.releve(0), b.releve(B)), (A, 0, 0, B));
        assert!(b.vues().is_empty());
    }
}
