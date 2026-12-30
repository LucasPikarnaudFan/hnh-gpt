// SPDX-License-Identifier: GPL-3.0-or-later
//! Les 30 soirees de `simu` (2, 4 et 8 joueurs, memes lignes, memes graines), cote deplacements : ce que `simu` ne joue pas. Des joueurs
//! honnetes, une ligne qui perd, retarde et melange : pas un etat refuse, pas un avertissement. Le meme joueur avec une teleportation : vu.
use hnh_contrat::JoueurId;
use hnh_garde::*;
use hnh_simu::hasard::Hasard;
use hnh_simu::reseau::Profil;
use std::collections::BTreeMap;

const DUREE: u64 = 30 * 60_000;

struct Marche<'a> {
    h: &'a mut Hasard,
    t: u64,
    v: Vu,
    dits: Vec<Vu>,
}

impl Marche<'_> {
    fn entre(&mut self, a: u64, b: u64) -> u64 {
        a + self.h.moins_de(b - a + 1)
    }
    fn vite(&mut self, a: u64, b: u64) -> f32 {
        self.entre(a * 10, b * 10) as f32 / 10.0
    }
    fn cap(&mut self) -> [f32; 2] {
        let a = self.h.moins_de(6_283) as f32 / 1000.0;
        [a.cos(), a.sin()]
    }
    /// Son jeu pose un etat toutes les 33 a 50 ms ; `dite` : il dit sa vitesse ; `muet` : rien ne part.
    fn aller(&mut self, vite: [f32; 3], ms: u64, dite: bool, muet: bool) {
        let fin = self.t + ms;
        self.v.vitesse = if dite { vite } else { [0.0; 3] };
        while self.t < fin {
            let pas = self.entre(33, 50);
            self.t += pas;
            for k in 0..3 {
                self.v.pos[k] += vite[k] * pas as f32 / 1000.0;
            }
            self.v.pos[2] = self.v.pos[2].max(0.0);
            self.v.temps_ms = self.t as u32;
            if !muet {
                self.dits.push(self.v);
            }
        }
    }
    fn saut(&mut self, max: u64) {
        let (c, d) = (self.cap(), self.vite(50, max));
        (self.v.pos[0], self.v.pos[1], self.v.pos[2]) = (self.v.pos[0] + c[0] * d, self.v.pos[1] + c[1] * d, 0.0);
        // La carte a des bords.
        for k in 0..2 {
            self.v.pos[k] = self.v.pos[k].clamp(-12_000.0, 12_000.0);
        }
    }

    /// Un morceau de soiree, au hasard.
    fn morceau(&mut self) {
        let c = self.cap();
        match self.h.moins_de(100) {
            0..30 => {
                let (v, ms) = (self.vite(0, 8), self.entre(3_000, 40_000));
                self.aller([c[0] * v, c[1] * v, 0.0], ms, true, false);
            }
            // Debout sur un bateau, un train : son jeu ne le dit pas toujours.
            30..36 => {
                let (v, ms, dite) = (self.vite(5, 40), self.entre(5_000, 60_000), self.h.chance(50));
                self.aller([c[0] * v, c[1] * v, 0.0], ms, dite, false);
            }
            // Une voiture, la sienne ou celle d'un autre ; la table des sieges suit un peu apres, ou jamais (un taxi du jeu).
            36..62 => {
                let taxi = self.h.chance(15);
                for _ in 0..self.entre(1, 6) {
                    let (v, ms) = (self.vite(5, 75), self.entre(2_000, 20_000));
                    self.aller([c[0] * v, c[1] * v, 0.0], ms, true, false);
                    self.v.assis = !taxi;
                }
                self.v.assis = false;
                // Il saute en marche.
                for v in [50.0, 30.0, 12.0, 4.0] {
                    self.aller([c[0] * v, c[1] * v, 0.0], 500, true, false);
                }
            }
            62..68 => {
                let v = self.vite(60, 145);
                self.v.assis = true;
                let ms = self.entre(10_000, 60_000);
                self.aller([c[0] * v, c[1] * v, 25.0], ms, true, false);
                self.v.assis = false;
                self.aller([c[0] * v * 0.8, c[1] * v * 0.8, -30.0], 1_500, true, false);
                while self.v.pos[2] > 300.0 {
                    self.aller([c[0] * 20.0, c[1] * 20.0, -88.0], 500, true, false);
                }
                while self.v.pos[2] > 0.0 {
                    self.aller([c[0] * 14.0, c[1] * 14.0, -6.0], 500, true, false);
                }
            }
            // Mort, puis a l'hopital.
            68..76 => {
                (self.v.drapeaux, self.v.sante) = (self.v.drapeaux & !VIVANT, 0);
                let ms = self.entre(3_000, 8_000);
                self.aller([0.0; 3], ms, true, false);
                self.saut(3_000);
                (self.v.drapeaux, self.v.sante) = (self.v.drapeaux | VIVANT, 1000);
                self.aller([0.0; 3], 25_000, true, false);
            }
            // Une mission de l'histoire : une scene ou deux, ailleurs.
            76..82 => {
                self.v.drapeaux ^= EN_MISSION;
                for _ in 0..self.entre(1, 2) {
                    let ms = self.entre(200, 4_000);
                    self.aller([0.0; 3], ms, true, false);
                    self.saut(5_000);
                }
                self.aller([0.0; 3], 30_000, true, false);
            }
            82..86 => {
                self.v.modele ^= 1;
                let ms = self.entre(0, 1_400);
                self.aller([0.0; 3], ms, true, true);
                self.saut(8_000);
                self.aller([0.0; 3], 20_000, true, false);
            }
            // Le menu Pause, ou un a-coup : plus un mot.
            86..92 => {
                let ms = if self.h.chance(50) { self.entre(2_000, 120_000) } else { self.entre(200, 1_400) };
                self.aller([0.0; 3], ms, true, true);
            }
            // La ligne coupee, en roulant, en volant ou a pied.
            _ => {
                self.v.assis = self.h.chance(70);
                let (v, ms) = (if self.v.assis { self.vite(10, 140) } else { self.vite(0, 8) }, self.entre(1_000, 12_000));
                self.aller([c[0] * v, c[1] * v, 0.0], 3_000, true, false);
                self.aller([c[0] * v, c[1] * v, 0.0], ms, true, true);
                self.aller([c[0] * v, c[1] * v, 0.0], 3_000, true, false);
                self.v.assis = false;
            }
        }
    }
}

/// Ce que son jeu dit en trente minutes. `voulus` : quand la partie emmene tout le monde. `triche` : un menu qui teleporte, toutes les deux minutes.
fn joueur(h: &mut Hasard, voulus: &[u64], triche: bool) -> Vec<Vu> {
    let v = Vu { drapeaux: VIVANT, sante: 1000, modele: 6, ..Vu::default() };
    let mut m = Marche { h, t: 0, v, dits: Vec::new() };
    m.aller([0.0; 3], 3_000, true, false);
    let (mut voulus, mut prochaine) = (voulus.iter().copied().peekable(), 120_000);
    while m.t < DUREE {
        while voulus.next_if(|t| *t < m.t).is_some() {}
        if let Some(t) = voulus.next_if(|t| *t < m.t + 15_000) {
            // Il attend le depart, puis la mission l'emmene.
            let ms = t - m.t + m.entre(500, 15_000);
            m.aller([0.0; 3], ms, true, false);
            m.saut(4_000);
            m.aller([0.0; 3], 25_000, true, false);
        }
        m.morceau();
        if triche && m.t > prochaine {
            prochaine = m.t + 120_000;
            m.aller([0.0; 3], 13_000, true, false);
            m.saut(6_000);
            m.v.pos[0] += 1_500.0;
            m.aller([0.0; 3], 40_000, true, false);
        }
    }
    m.dits
}

/// La ligne : chaque etat part, puis se redit une fois dans le paquet suivant ; un paquet peut se perdre, tarder, ou en depasser un autre.
fn par_la_ligne(h: &mut Hasard, p: Profil, dits: &[Vu]) -> Vec<(u64, Vu)> {
    let mut arrivees = BTreeMap::new();
    for (n, w) in dits.windows(2).enumerate() {
        if !h.chance(p.perte_pct) {
            let quand = u64::from(w[1].temps_ms) + p.aller_retour_ms / 2 + h.moins_de(p.gigue_ms + 1);
            arrivees.insert((quand, 2 * n), w[0]);
            arrivees.insert((quand, 2 * n + 1), w[1]);
        }
    }
    arrivees.into_iter().map(|((quand, _), v)| (quand, v)).collect()
}

#[derive(Default)]
struct Bilan {
    etats: u64,
    tenus: u64,
    avis: usize,
    vus: usize,
    /// Le premier etat tenu : de quoi chercher.
    premier: Option<String>,
}

fn soiree(n: usize, aller_retour_ms: u64, perte_pct: u64, triche: bool, b: &mut Bilan) {
    let mut h = Hasard::nouveau(n as u64 * 100_000 + aller_retour_ms * 100 + perte_pct);
    let profil = Profil { aller_retour_ms, gigue_ms: aller_retour_ms / 5, perte_pct, relais_ms: 0 };
    let voulus: Vec<u64> = (1..4).map(|k| k * 400_000 + h.moins_de(60_000)).collect();
    let mut arrivees: Vec<(u64, usize, Vu)> = Vec::new();
    for j in 1..n {
        let dits = joueur(&mut h, &voulus, triche);
        arrivees.extend(par_la_ligne(&mut h, profil, &dits).into_iter().map(|(t, v)| (t, j, v)));
    }
    arrivees.sort_by_key(|(t, j, _)| (*t, *j));
    let mut g = Garde::nouvelle(|_| false);
    let mut faits = voulus.iter().peekable();
    let mut dernier = vec![0; n];
    for (ms, j, v) in arrivees {
        if let Some(t) = faits.next_if(|t| **t <= ms) {
            g.deplacement_voulu(*t);
        }
        let ici = g.etat(&JoueurId([j as u8; 32]), &v, ms);
        if v.temps_ms > dernier[j] {
            dernier[j] = v.temps_ms;
            b.etats += 1;
            if ici != v.pos {
                b.tenus += 1;
                b.premier.get_or_insert_with(|| format!("joueur {j}, {ms} ms : {v:?}, cru en {ici:?}"));
            }
        }
        let avis = g.avis();
        b.avis += avis.len();
    }
    b.vus += n - 1;
}

fn les_trente(triche: bool) -> Bilan {
    let mut b = Bilan::default();
    for n in [2, 4, 8] {
        for aller_retour_ms in [20, 50, 80, 120, 180] {
            for perte_pct in [2, 5] {
                let avant = (b.tenus, b.avis);
                soiree(n, aller_retour_ms, perte_pct, triche, &mut b);
                if !triche {
                    assert_eq!((b.tenus, b.avis), avant, "soiree a {n}, {aller_retour_ms} ms, {perte_pct} % ; {:?}", b.premier);
                }
            }
        }
    }
    b
}

#[test]
fn trente_soirees_honnetes_pas_un_ecart() {
    let b = les_trente(false);
    println!("{} joueurs, {} etats, {} tenus, {} avertissements", b.vus, b.etats, b.tenus, b.avis);
    assert!(b.vus == 110 && b.etats > 3_000_000, "{} joueurs, {} etats", b.vus, b.etats);
}

#[test]
fn les_memes_soirees_avec_un_menu_qui_teleporte() {
    let b = les_trente(true);
    println!("{} tricheurs, {} etats tenus, {} avertissements", b.vus, b.tenus, b.avis);
    assert!(b.avis >= b.vus, "{} avertissements pour {} tricheurs", b.avis, b.vus);
}
