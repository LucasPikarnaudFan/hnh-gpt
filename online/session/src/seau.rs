// SPDX-License-Identifier: GPL-3.0-or-later
//! Tant d'un coup, puis tant par seconde : la meme borne pour les messages, les demandes et le chat.

#[derive(Clone, Copy)]
pub(crate) struct Debit {
    pub plein: u64,
    pub par_s: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct Seau {
    /// En milliemes.
    reste: u64,
    ms: u64,
}

impl Seau {
    pub fn plein(d: Debit, ms: u64) -> Self {
        Self { reste: d.plein * 1000, ms }
    }

    pub fn prendre(&mut self, d: Debit, ms: u64) -> bool {
        let passe = ms.saturating_sub(self.ms);
        self.ms = self.ms.max(ms);
        self.reste = self.reste.saturating_add(passe.saturating_mul(d.par_s)).min(d.plein * 1000);
        if self.reste < 1000 {
            return false;
        }
        self.reste -= 1000;
        true
    }
}

#[test]
fn un_seau_se_vide_puis_se_remplit_a_son_rythme() {
    let d = Debit { plein: 3, par_s: 2 };
    let mut s = Seau::plein(d, 1000);
    assert!((0..3).all(|_| s.prendre(d, 1000)) && !s.prendre(d, 1000));
    assert!(!s.prendre(d, 1400) && s.prendre(d, 1500) && !s.prendre(d, 1500));
    assert!(!s.prendre(d, 0), "une horloge qui recule ne remplit rien");
    assert!((0..3).all(|_| s.prendre(d, u64::MAX)) && !s.prendre(d, u64::MAX));
}
