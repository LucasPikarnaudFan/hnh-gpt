//! HNH, 23 déc. 2026 : ce qu'un envoi à la carte porte, compté pendant les courtes fenêtres de
//! la sonde (`LARP_HNH_CHEMIN`, une ligne par envoi : [`crate::hnh_chemin::envoi`]).
//!
//! À nombre de dessins égal, le fil d'envoi de R4 prend 60 à 70 % de plus que celui du moteur
//! d'avant : plus d'envois par image, et plus de travail laissé à chacun. Combien, et de quelle
//! sorte, aucune ligne du journal ne le disait.

use super::{HostList, Step};

/// Ce que l'enregistrement a laissé à faire à l'envoi.
#[derive(Default)]
struct Somme {
    /// Morceaux de la mémoire du jeu à remettre à jour sur la carte, et leurs octets.
    a_jour: u64,
    octets_a_jour: u64,
    /// Copies vers la mémoire du jeu, remplissages de notre mémoire d'envoi, et leurs octets.
    copies: u64,
    remplissages: u64,
    octets_copies: u64,
    /// Écritures des shaders à déclarer.
    ecritures: u64,
    autres: u64,
}

impl Somme {
    fn ajouter(&mut self, pas: &Step) {
        match pas {
            Step::Refresh(_, _, n, _) | Step::Exact(_, _, n, _) => {
                self.a_jour += 1;
                self.octets_a_jour += *n as u64;
            }
            Step::Copy(_, _, n, _) => {
                self.copies += 1;
                self.octets_copies += *n as u64;
            }
            Step::Fill(_, _, n, _) => {
                self.remplissages += 1;
                self.octets_copies += *n as u64;
            }
            Step::GpuWrite(..) => self.ecritures += 1,
            Step::Run(_) | Step::Host(_) | Step::HostRead(..) => self.autres += 1,
        }
    }

    /// Les cinq mots de la ligne, deux nombres de 32 bits chacun : listes et file (bit 40 : envoi
    /// en avance, bit 41 : le nôtre) ; morceaux à remettre à jour et copies ; remplissages et
    /// écritures ; le reste ; Kio à remettre à jour, Kio copiés ou remplis.
    fn mots(&self, listes: usize, file: usize, avance: bool, notre: bool) -> [u64; 5] {
        let deux = |a: u64, b: u64| a.min(u64::from(u32::MAX)) | b.min(u64::from(u32::MAX)) << 32;
        [
            listes as u64 & 0xFFFF_FFFF | (file as u64 & 0xFF) << 32 | u64::from(avance) << 40 | u64::from(notre) << 41,
            deux(self.a_jour, self.copies),
            deux(self.remplissages, self.ecritures),
            deux(self.autres, 0),
            deux(self.octets_a_jour >> 10, self.octets_copies >> 10),
        ]
    }
}

pub(super) fn compter(listes: &[&HostList], file: usize, avance: bool, notre: bool) -> [u64; 5] {
    let mut s = Somme::default();
    for liste in listes {
        liste.deferred().copies.iter().for_each(|pas| s.ajouter(pas));
    }
    s.mots(listes.len(), file, avance, notre)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::StepFrom;

    #[test]
    fn chaque_pas_va_a_sa_case() {
        let mut s = Somme::default();
        for pas in [
            Step::Copy(1, 2, 3 << 10, StepFrom::FillTable),
            Step::Fill(1, 2, 5 << 10, StepFrom::FillUpload),
            Step::Fill(1, 2, 1 << 10, StepFrom::FillTable),
            Step::Run(Box::new(|| {})),
            Step::Host(Box::new(|| {})),
            Step::HostRead(1, 2, Box::new(|| {})),
        ] {
            s.ajouter(&pas);
        }
        assert_eq!(s.mots(7, 1, true, false), [7 | 1 << 32 | 1 << 40, 1 << 32, 2, 3, 9 << 32]);
        assert_eq!(s.mots(1, 0, false, true)[0], 1 | 1 << 41);
    }
}
