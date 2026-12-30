//! HNH build (`LARP_HNH_COMBINAISONS=1`, off by default): two keys held
//! together are the title's press of two buttons, whenever each went down.
//!
//! The title gives such a press ("Ctrl C" on screen: both stick clicks) 99 ms
//! from the first button to the second (`native_actions::hnh_accords`), and
//! past it waits for them to be let go. Two keys go down one after the other,
//! most often further apart, and the action never comes.
//!
//! So once both keys of a pair are down while the title waits for that pair,
//! the title may take them by itself. When it no longer can, its readings
//! show both buttons up until its mapping is at rest, then both down
//! together. Then the keys are the pad's again. One press for each time the
//! two keys come together, never two; nothing for one key bound to both (the
//! Focus key), which the title always gets together; nothing for a key held
//! long before the other, unless the other is let go and pressed again;
//! nothing where the title waits for no pair, and nothing for a pad in the
//! hands.

use super::{LEFT_SHOULDER, LEFT_STICK, PadState, RIGHT_SHOULDER, RIGHT_STICK};
use crate::native_actions::hnh_accords::{self, Accord};

const NOMBRE: usize = hnh_accords::PAIRES.len();
/// The buttons of each pair, in the order of [`hnh_accords::PAIRES`].
const BOUTONS: [u32; NOMBRE] = [LEFT_STICK | RIGHT_STICK, LEFT_SHOULDER | RIGHT_SHOULDER];
const NOMS: [&str; NOMBRE] = ["les deux sticks", "les deux gachettes hautes"];

/// The longest one key is down alone before the other, in microseconds, for
/// the two to be a pair. Past it the first is held for its own action.
const ECART: u64 = 2_500_000;
/// The title's readings with both down, and its updates, before the keys are
/// the pad's again, however soon they are let go.
const APPUIS: u8 = 3;
const TOURS: u32 = 3;
/// Past this and as many updates, the title has not taken the pair by itself,
/// and will not: its own time is 99 ms, and what it takes it may have read
/// three frames before.
const RATE: u64 = 120_000;
const TOURS_JUGE: u32 = 5;
/// The longest wait for every mapping to be at rest, once one is.
const REPOS: u64 = 300_000;
/// The longest any stage waits for the title: a hitch, not a load (`taps`).
const PATIENCE: u64 = 1_300_000;

/// Where one pair is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Etape {
    /// Not both keys down.
    #[default]
    Libre,
    /// Both came down after update `tour`: the title may take them by itself.
    Laisse { depuis: u64, tour: u32 },
    /// Both buttons are kept up; `lu` once a reading of the title showed it,
    /// after update `tour`. `tenus`: the polls whose readings still had one.
    Leve { depuis: u64, lu: bool, tenus: u8, tour: u32 },
    /// Both are kept down, for `lus` readings so far.
    Appuie { depuis: u64, lus: u8, tour: u32 },
    /// Done, until a key is let go.
    Fait,
}

#[derive(Default)]
pub(super) struct Combinaisons {
    etapes: [Etape; NOMBRE],
    /// The keys' buttons at the last poll.
    avant: u32,
    /// Since when one key of the pair is down without the other.
    seule: [u64; NOMBRE],
    /// The buttons down in the title's readings since the last poll.
    lus: u32,
    /// Why the keys are not to be touched now, or nothing against it.
    coupe: Option<&'static str>,
    aides: u32,
    /// The pairs held while `coupe`, said once each, and how many.
    dits: u32,
    coupes: u32,
    /// What a test's title waits for, in place of the running one's.
    #[cfg(test)]
    essai: Option<[Accord; NOMBRE]>,
}

impl Combinaisons {
    /// Before each poll: why the keys are not a pad's in the title's world just now, if so.
    pub(super) fn ici(&mut self, coupe: Option<&'static str>) {
        self.coupe = coupe;
    }

    pub(super) fn actif(&self) -> bool {
        #[cfg(test)]
        if self.essai.is_some() {
            return true;
        }
        hnh_accords::actif()
    }

    /// The keyboard's `pad` as sampled at `now` (microseconds), changed where a pair needs it.
    pub(super) fn poll(&mut self, pad: &mut PadState, now: u64) {
        if !self.actif() {
            return;
        }
        let accords = self.accords();
        if let Some(coupe) = self.coupe {
            self.etapes = Default::default();
            self.avant = 0;
            return self.dit(pad.buttons, accords, coupe);
        }
        self.dits = 0;
        self.suit(pad, accords, now);
    }

    fn accords(&self) -> [Accord; NOMBRE] {
        #[cfg(test)]
        if let Some(accords) = self.essai {
            return accords;
        }
        hnh_accords::maintenant()
    }

    /// Says, once each time, that the title waits for a pair whose two keys are held where nothing is done for them.
    fn dit(&mut self, boutons: u32, accords: [Accord; NOMBRE], coupe: &'static str) {
        for i in 0..NOMBRE {
            let paire = BOUTONS[i];
            if boutons & paire != paire {
                self.dits &= !paire;
            } else if accords[i].attendu && self.dits & paire == 0 {
                self.dits |= paire;
                self.coupes = self.coupes.saturating_add(1);
                if self.coupes <= 20 {
                    tracing::info!(boutons = NOMS[i], coupe, "HNH, combinaisons : attendues et tenues, sans aide ici");
                }
            }
        }
    }

    fn suit(&mut self, pad: &mut PadState, accords: [Accord; NOMBRE], now: u64) {
        let avant = std::mem::replace(&mut self.avant, pad.buttons);
        let lus = std::mem::take(&mut self.lus);
        for (i, (etape, accord)) in self.etapes.iter_mut().zip(accords).enumerate() {
            let (tenus, avant) = (pad.buttons & BOUTONS[i], avant & BOUTONS[i]);
            let ensemble = tenus == BOUTONS[i];
            if tenus != avant && !ensemble {
                self.seule[i] = now;
            }
            let passe = |depuis: u64, duree: u64| now.saturating_sub(depuis) >= duree;
            let trop = |depuis: u64| passe(depuis, PATIENCE);
            let tours = |tour: u32, nombre: u32| accord.tour.wrapping_sub(tour) >= nombre;
            if *etape == Etape::Libre && ensemble {
                *etape = if avant == 0 || passe(self.seule[i], ECART) {
                    // Both at once, one press for the title as well; or the first is held for itself.
                    Etape::Fait
                } else {
                    Etape::Laisse { depuis: now, tour: accord.tour }
                };
            }
            *etape = match *etape {
                Etape::Libre => Etape::Libre,
                Etape::Fait if !ensemble => Etape::Libre,
                Etape::Fait => Etape::Fait,
                // The place asks for no pair, or not any more.
                _ if !accord.attendu => Etape::Fait,
                Etape::Laisse { tour, .. } if accord.pris_depuis(tour) => Etape::Fait,
                Etape::Laisse { depuis, tour }
                    if !accord.possible || (tours(tour, TOURS_JUGE) && passe(depuis, RATE)) =>
                {
                    Etape::Leve { depuis: now, lu: false, tenus: 0, tour: accord.tour }
                }
                Etape::Laisse { depuis, .. } if trop(depuis) => Etape::Fait,
                // Another device holds one: the title never sees both let go.
                // Once is a press of the keys the title had not read yet (`taps`).
                Etape::Leve { lu: false, tenus: 1.., .. } if lus & BOUTONS[i] != 0 => Etape::Fait,
                Etape::Leve { depuis, .. } if trop(depuis) => Etape::Fait,
                Etape::Leve { depuis, lu: false, tenus, .. } => {
                    let tenus = tenus + u8::from(lus & BOUTONS[i] != 0);
                    Etape::Leve { depuis, lu: false, tenus, tour: accord.tour }
                }
                // Two updates on, the title's state is from after what it read.
                Etape::Leve { depuis, tour, .. }
                    if tours(tour, 2) && (accord.repos || (accord.possible && passe(depuis, REPOS))) =>
                {
                    Etape::Appuie { depuis: now, lus: 0, tour: accord.tour }
                }
                Etape::Appuie { depuis, lus, tour } if (lus >= APPUIS && tours(tour, TOURS)) || trop(depuis) => {
                    self.aides = self.aides.saturating_add(1);
                    if self.aides <= 20 || self.aides.is_multiple_of(50) {
                        tracing::info!(
                            aide = self.aides,
                            boutons = NOMS[i],
                            pris = accord.pris_depuis(tour),
                            "HNH, combinaisons : donnees ensemble au jeu"
                        );
                    }
                    Etape::Fait
                }
                attend => attend,
            };
            match *etape {
                Etape::Leve { .. } => pad.buttons &= !BOUTONS[i],
                Etape::Appuie { .. } => pad.buttons |= BOUTONS[i],
                _ => {}
            }
        }
    }

    /// The title read `buttons`.
    pub(super) fn read(&mut self, buttons: u32) {
        self.lus |= buttons;
        for (etape, paire) in self.etapes.iter_mut().zip(BOUTONS) {
            match etape {
                Etape::Leve { lu, .. } if buttons & paire == 0 => *lu = true,
                Etape::Appuie { lus, .. } if buttons & paire == paire => *lus = lus.saturating_add(1),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod essais;
