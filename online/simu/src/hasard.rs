// SPDX-License-Identifier: GPL-3.0-or-later
//! Un hasard qui se rejoue (splitmix64).

pub struct Hasard(u64);

impl Hasard {
    pub fn nouveau(graine: u64) -> Self {
        Self(graine)
    }

    pub fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// De 0 a n - 1 (n non nul).
    pub fn moins_de(&mut self, n: u64) -> u64 {
        self.suivant() % n.max(1)
    }

    pub fn chance(&mut self, pour_cent: u64) -> bool {
        self.moins_de(100) < pour_cent
    }
}
