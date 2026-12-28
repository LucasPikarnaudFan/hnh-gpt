//! HNH, 24 déc. 2026 : ce que nos traducteurs ont à faire pendant une fenêtre de la sonde. Le
//! regard ([`super::regard`]) dit dans quelles fonctions leur temps passe ; ces comptes disent
//! combien de fois chacune travaille, et ce qui vide leurs mémoires. Avec eux, juste après la
//! fenêtre, le temps d'une lecture qui va jusqu'à la mémoire vive ([`Sauts`]).

use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::tablefill;

pub(super) const ENTETE: &str = "fenetre,images,nom,combien\n";
/// Le nom, dans le fichier, du temps d'une lecture en mémoire vive (`images` y vaut 0 : il n'est
/// pas à partager entre elles).
const LECTURE: &str = "lecture en memoire vive (ps)";
/// Pendant combien de temps cette lecture est mesurée.
const MESURE: Duration = Duration::from_millis(60);

type Compte = (&'static str, u64);

/// Les comptes du moteur en ce moment, depuis son démarrage.
fn maintenant() -> Vec<Compte> {
    let a_nous = tablefill::POUR_LA_SONDE.iter().map(|&(n, nom)| (nom, tablefill::dans_la_sonde(n)));
    let du_moteur = [
        ("copies suivies changees", crate::descriptor::stage::seq()),
        ("vues deplacees", crate::descriptor::stage::moved()),
        ("vues finies", crate::descriptor::ended_count()),
        ("verrous d objets ouverts", crate::bufobj::opened()),
    ];
    a_nous.chain(du_moteur).collect()
}

/// Les comptes d'une fenêtre : ouverte, l'image et les comptes à son début ; fermée, combien
/// d'images et combien de chaque chose. Seul le fil qui présente l'ouvre et la ferme ; elle est
/// écrite avant que la suivante puisse s'ouvrir.
#[derive(Default)]
pub(super) struct Comptes(Mutex<(u64, Vec<Compte>)>);

impl Comptes {
    pub(super) fn ouvrir(&self, image: u64) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = (image, maintenant());
    }

    pub(super) fn fermer(&self, image: u64) {
        let mut c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        c.0 = image.saturating_sub(c.0);
        for ((_, combien), (_, apres)) in c.1.iter_mut().zip(maintenant()) {
            *combien = apres.wrapping_sub(*combien);
        }
    }

    pub(super) fn ecrire(&self, fenetre: u32, sauts: &mut Sauts, sortie: &mut impl Write) -> std::io::Result<()> {
        writeln!(sortie, "{fenetre},0,{LECTURE},{}", sauts.mesurer(MESURE))?;
        let c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for (nom, combien) in &c.1 {
            writeln!(sortie, "{fenetre},{},{nom},{combien}", c.0)?;
        }
        sortie.flush()
    }
}

/// Une chaîne de sauts au hasard, une seule lecture à la fois : chaque ligne de mémoire dit où est
/// la suivante, et toutes y passent avant de revenir à la première. Elle est plus grande que la
/// mémoire cache du processeur : presque chaque saut va jusqu'à la mémoire vive. Pendant une
/// partie, un saut bien plus long que sur le PC au repos veut dire que la mémoire est encombrée.
pub(super) struct Sauts {
    suivante: Vec<u32>,
    ici: usize,
}

/// Une ligne de mémoire, en mots de 32 bits.
const LIGNE: usize = 16;
/// 64 Mio.
const LIGNES: usize = 1 << 20;
/// Sauts mesurés d'un coup.
const COUP: u32 = 1 << 10;

impl Sauts {
    pub(super) fn neufs() -> Self {
        Self::de(LIGNES)
    }

    fn de(lignes: usize) -> Self {
        // Un seul tour qui passe partout (Sattolo).
        let mut ordre: Vec<u32> = (0..lignes as u32).collect();
        let mut hasard = 0x9E37_79B9_7F4A_7C15_u64;
        for i in (1..lignes).rev() {
            hasard ^= hasard << 13;
            hasard ^= hasard >> 7;
            hasard ^= hasard << 17;
            ordre.swap(i, (hasard % i as u64) as usize);
        }
        let mut suivante = vec![0; lignes * LIGNE];
        for (ligne, &apres) in suivante.chunks_exact_mut(LIGNE).zip(&ordre) {
            ligne[0] = apres;
        }
        Self { suivante, ici: 0 }
    }

    fn sauter(&mut self) {
        self.ici = self.suivante[self.ici * LIGNE] as usize;
    }

    /// La durée médiane d'un saut, en picosecondes, mesurée pendant `duree`.
    pub(super) fn mesurer(&mut self, duree: Duration) -> u64 {
        let debut = Instant::now();
        let mut coups = Vec::with_capacity(4096);
        while debut.elapsed() < duree || coups.is_empty() {
            let t = Instant::now();
            for _ in 0..COUP {
                self.sauter();
            }
            coups.push(t.elapsed().as_nanos() as u64);
        }
        std::hint::black_box(self.ici);
        coups.sort_unstable();
        coups[coups.len() / 2] * 1000 / u64::from(COUP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La fenêtre dit ce qui s'est passé entre son ouverture et sa fermeture, et sur combien
    /// d'images.
    #[test]
    fn une_fenetre_compte_ce_qui_s_y_passe() {
        let c = Comptes::default();
        c.ouvrir(10);
        // Un fil verse ses comptes au total tous les 256 ajouts.
        for _ in 0..256 {
            tablefill::compter(tablefill::N::Draws, 2);
        }
        c.fermer(14);
        let mut texte = Vec::new();
        c.ecrire(3, &mut Sauts::de(1 << 10), &mut texte).unwrap();
        let texte = String::from_utf8(texte).unwrap();
        let lignes: Vec<Vec<&str>> = texte.lines().map(|l| l.split(',').collect()).collect();
        assert!(lignes.iter().all(|l| l.len() == ENTETE.split(',').count() && l[0] == "3"), "{texte}");
        let combien = |nom: &str| {
            let l = lignes.iter().find(|l| l[2] == nom).unwrap();
            (l[1].parse::<u64>().unwrap(), l[3].parse::<u64>().unwrap())
        };
        let (images, dessins) = combien("dessins");
        assert_eq!((images, dessins >= 512), (4, true), "{texte}");
        let (sans_images, lecture) = combien(LECTURE);
        assert_eq!((sans_images, lecture > 0), (0, true), "{texte}");
        let mut noms: Vec<_> = lignes.iter().map(|l| l[2]).collect();
        noms.sort_unstable();
        noms.dedup();
        assert_eq!(noms.len(), lignes.len(), "un nom y est deux fois : {texte}");
    }

    #[test]
    fn les_sauts_passent_partout_avant_de_revenir() {
        let mut s = Sauts::de(1 << 12);
        let mut vues = vec![false; 1 << 12];
        for _ in 0..1 << 12 {
            assert!(!std::mem::replace(&mut vues[s.ici], true));
            s.sauter();
        }
        assert_eq!(s.ici, 0);
    }

    /// Le temps d'un saut sur ce PC en ce moment, pour comparer avec une partie.
    #[test]
    #[ignore = "benchmark"]
    fn banc_lecture_en_memoire_vive() {
        let mut s = Sauts::neufs();
        for _ in 0..10 {
            println!("{} ps", s.mesurer(MESURE));
        }
    }
}
