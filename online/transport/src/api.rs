// SPDX-License-Identifier: GPL-3.0-or-later
//! Les memes structures que `hnh_online_api.h`, octet pour octet (tailles verifiees a la compilation).

pub use hnh_noyau::{HnhBudget, HnhEtat, HnhEvenement, HnhMonde, HnhVehicule, JOUEURS, MONDE_LIRE, MONDE_MAX, TOUS, VEHICULES, VERSION};

pub const CODE_MAX: usize = 512;

pub const COUPE: u32 = 0;
pub const OUVRE: u32 = 1;
pub const HOTE: u32 = 2;
pub const REJOINT: u32 = 3;
pub const DEDANS: u32 = 4;
pub const PERDU: u32 = 5;

const _: () = assert!(size_of::<HnhEtat>() == 72 && align_of::<HnhEtat>() == 8);
const _: () = assert!(size_of::<HnhVehicule>() == 96 && align_of::<HnhVehicule>() == 8);
const _: () = assert!(size_of::<HnhEvenement>() == 48 && align_of::<HnhEvenement>() == 8);
const _: () = assert!(size_of::<HnhMonde>() == 72 && align_of::<HnhMonde>() == 8);
const _: () = assert!(size_of::<HnhBudget>() == 8 && align_of::<HnhBudget>() == 2);
