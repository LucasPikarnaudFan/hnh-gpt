// SPDX-License-Identifier: GPL-3.0-or-later
//! Entre deux etats recus : un melange. Apres le dernier : 250 ms de prolongation, puis immobile, puis rien apres 1 s.
//! La foule partagee arrive moins souvent que les joueurs, chacun a son rythme : elle se montre plus tard, avec ses propres temps.

use std::collections::VecDeque;

use crate::{DETRUIT, G_VEHICULE, HnhEtat, HnhMonde, HnhVehicule, VISE, W_BAGARRE, W_TIRE, W_VISE};

const GARDES: usize = 32;
const PROLONGE_MS: f64 = 250.0;
const FRAIS_MS: f64 = 1000.0;
// Deux intervalles de mouvement sur une liaison rapide. Le budget augmente en cas de gigue.
const RETARD_MIN: f64 = 72.0;
const CORRECTION_MS: f64 = 145.0;
const RETARD_MAX: f64 = 300.0;
/// Au-delà de `RETARD_MAX` pour huit nouvelles de suite, ce n'est plus de la gigue : toute la liaison attend dans une file.
/// On montre alors plus tard, en mouvement, plutôt que de figer tout le monde.
const SUITE: usize = 8;
/// Huit nouvelles arrivées ensemble sont la fin d'une coupure, pas une file.
const SUITE_MS: f64 = 150.0;
/// Un écart plus grand se rattrape d'un coup : l'image reprend où elle s'était arrêtée, ou revient au présent.
const REPRISE_MS: f64 = 500.0;

pub trait Echantillon: Copy {
    /// Le retard d'affichage : au depart, au moins, au plus.
    const RETARD: [f64; 3] = [100.0, RETARD_MIN, RETARD_MAX];
    /// Sans nouvelle depuis ce temps, on ne montre plus rien.
    const FRAIS_MS: f64 = FRAIS_MS;
    const CORRECTION_MS: f64 = CORRECTION_MS;
    /// Combien de temps prolonger le dernier etat, quand on montre avec ce retard.
    fn prolongation(_retard: f64) -> f64 {
        PROLONGE_MS
    }
    /// Le retard qu'il fallait pour que cette nouvelle arrive a temps.
    fn besoin(&self, _avant: Option<&Self>, commun: f64) -> f64 {
        commun - f64::from(self.temps())
    }
    fn temps(&self) -> u32;
    fn dater(&mut self, temps: u32);
    fn pos(&self) -> [f32; 3];
    fn placer(&mut self, pos: [f32; 3]);
    fn melange(a: &Self, b: &Self, part: f32) -> Self;
    fn prolonge(&self, secondes: f32, fige: bool) -> Self;
}

fn entre<const N: usize>(a: [f32; N], b: [f32; N], part: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
}

fn avance(pos: [f32; 3], vitesse: [f32; 3], secondes: f32) -> [f32; 3] {
    std::array::from_fn(|i| pos[i] + vitesse[i] * secondes)
}

impl Echantillon for HnhEtat {
    fn temps(&self) -> u32 {
        self.temps_ms
    }
    fn dater(&mut self, temps: u32) {
        self.temps_ms = temps;
    }
    fn pos(&self) -> [f32; 3] {
        self.pos
    }
    fn placer(&mut self, pos: [f32; 3]) { self.pos = pos; }
    fn melange(a: &Self, b: &Self, part: f32) -> Self {
        let tour = (b.cap - a.cap + 540.0).rem_euclid(360.0) - 180.0;
        let vise = if a.drapeaux & b.drapeaux & VISE != 0 { entre(a.vise, b.vise, part) } else { a.vise };
        Self {
            pos: entre(a.pos, b.pos, part),
            vitesse: entre(a.vitesse, b.vitesse, part),
            cap: (a.cap + tour * part).rem_euclid(360.0),
            vise,
            ..*a
        }
    }
    fn prolonge(&self, secondes: f32, fige: bool) -> Self {
        let vitesse = if fige { [0.0; 3] } else { self.vitesse };
        // Un instantané périmé ne doit pas entretenir une course ou un tir.
        // On conserve l'arme, la vie, la posture persistante et le siège.
        const IMPULSIONS: u32 = (1<<1)|(1<<2)|(1<<3)|(1<<5)|VISE|(1<<9)|(1<<10)|(1<<11);
        let drapeaux = if fige { self.drapeaux & !IMPULSIONS } else { self.drapeaux };
        Self { pos: avance(self.pos, self.vitesse, secondes), vitesse, drapeaux, ..*self }
    }
}

impl Echantillon for HnhVehicule {
    fn temps(&self) -> u32 {
        self.temps_ms
    }
    fn dater(&mut self, temps: u32) {
        self.temps_ms = temps;
    }
    fn pos(&self) -> [f32; 3] {
        self.pos
    }
    fn placer(&mut self, pos: [f32; 3]) { self.pos = pos; }
    fn melange(a: &Self, b: &Self, part: f32) -> Self {
        let cote = a.orientation.iter().zip(&b.orientation).map(|(x, y)| x * y).sum::<f32>();
        let vers = if cote < 0.0 { b.orientation.map(|x| -x) } else { b.orientation };
        let q = entre(a.orientation, vers, part);
        let norme = q.iter().map(|x| x * x).sum::<f32>().sqrt();
        let commandes = entre([a.volant, a.gaz, a.frein], [b.volant, b.gaz, b.frein], part);
        Self {
            pos: entre(a.pos, b.pos, part),
            orientation: if norme > 0.01 { q.map(|x| x / norme) } else { a.orientation },
            vitesse: entre(a.vitesse, b.vitesse, part),
            rotation: entre(a.rotation, b.rotation, part),
            volant: commandes[0],
            gaz: commandes[1],
            frein: commandes[2],
            ..*a
        }
    }
    fn prolonge(&self, secondes: f32, fige: bool) -> Self {
        // La copie applique encore un décalage d'affichage (jusqu'à 145 ms).
        // À la perte de données, amortir la vitesse sur 150 ms au lieu de
        // lui retirer d'un coup tout ce décalage. Ne jamais lancer une épave.
        let detruit = self.drapeaux & DETRUIT != 0;
        let dt = if detruit { 0.0 } else { secondes };
        let gain = if detruit || fige { 0.0 } else { ((0.25 - dt) / 0.15).clamp(0.0, 1.0) };
        let [x, y, z] = self.vitesse;
        let [rx, ry, rz] = self.rotation;
        let norme = (rx * rx + ry * ry + rz * rz).sqrt();
        // La vitesse angulaire est en coordonnées monde (Tourne côté HNH).
        // Ne pas projeter une rotation de choc en une série de tonneaux.
        let k = if norme > 4.0 { 4.0 / norme } else { 1.0 };
        let orientation = if norme * dt > 1e-5 {
            let (s, w) = (norme * k * dt * 0.5).sin_cos();
            let [a, b, c] = self.rotation.map(|v| v * s / norme);
            let [i, j, l, r] = self.orientation;
            [w*i+a*r+b*l-c*j, w*j-a*l+b*r+c*i, w*l+a*j-b*i+c*r, w*r-a*i-b*j-c*l]
        } else { self.orientation };
        let angle = rz.clamp(-1.5, 1.5) * dt;
        let tourner = |a: f32| {
            let (s, c) = a.sin_cos();
            [x*c-y*s, x*s+y*c, z]
        };
        Self {
            pos: avance(self.pos, tourner(angle * 0.5), dt),
            orientation,
            vitesse: tourner(angle).map(|v| v * gain),
            rotation: self.rotation.map(|v| v * k * gain),
            volant: self.volant * gain, gaz: self.gaz * gain, frein: self.frein * gain,
            ..*self
        }
    }
}

/// Sans nouvelle depuis ce temps, une entite de la foule ne se prolonge plus : elle se fige.
const FOULE_MUETTE_MS: f64 = 1000.0;

impl Echantillon for HnhMonde {
    // Deux a dix etats par seconde : il faut attendre le suivant pour savoir ou elle va.
    const RETARD: [f64; 3] = [300.0, 150.0, 1000.0];
    const FRAIS_MS: f64 = 2500.0;
    const CORRECTION_MS: f64 = 300.0;
    fn prolongation(retard: f64) -> f64 {
        (FOULE_MUETTE_MS - retard).max(0.0)
    }
    /// Son age, plus le temps depuis la nouvelle d'avant. Immobile, elle n'est redite qu'une fois par seconde : cela ne compte pas.
    fn besoin(&self, avant: Option<&Self>, commun: f64) -> f64 {
        let age = commun - f64::from(self.temps_ms);
        let ecart = avant.filter(|a| a.vitesse != [0.0; 3]).map_or(100.0, |a| f64::from(self.temps_ms) - f64::from(a.temps_ms));
        age + ecart.min(900.0)
    }
    fn temps(&self) -> u32 {
        self.temps_ms
    }
    fn dater(&mut self, temps: u32) {
        self.temps_ms = temps;
    }
    fn pos(&self) -> [f32; 3] {
        self.pos
    }
    fn placer(&mut self, pos: [f32; 3]) {
        self.pos = pos;
    }
    fn melange(a: &Self, b: &Self, part: f32) -> Self {
        // Entre un siege et le trottoir il n'y a pas de chemin ; assis, la place est celle du vehicule.
        if a.dans != 0 || b.dans != 0 {
            return *a;
        }
        let tour = |x: f32, y: f32| x + ((y - x + 540.0).rem_euclid(360.0) - 180.0) * part;
        Self {
            pos: entre(a.pos, b.pos, part),
            vitesse: entre(a.vitesse, b.vitesse, part),
            cap: tour(a.cap, b.cap).rem_euclid(360.0),
            tangage: tour(a.tangage, b.tangage),
            roulis: tour(a.roulis, b.roulis),
            ..*a
        }
    }
    fn prolonge(&self, secondes: f32, fige: bool) -> Self {
        // Marcher, courir, viser, tirer, se battre : rien de cela ne dure sans nouvelle.
        const IMPULSIONS: u32 = (1 << 1) | (1 << 2) | (1 << 3) | W_VISE | W_TIRE | W_BAGARRE;
        let [x, y, z] = self.vitesse;
        // Qui tombe d'un trottoir ne traverse pas la rue.
        let chute = if self.genre == G_VEHICULE { secondes } else { secondes.min(0.25) };
        let [px, py, pz] = self.pos;
        Self {
            pos: [px + x * secondes, py + y * secondes, pz + z * chute],
            vitesse: if fige { [0.0; 3] } else { self.vitesse },
            drapeaux: if fige { self.drapeaux & !IMPULSIONS } else { self.drapeaux },
            ..*self
        }
    }
}

/// Les derniers etats d'une meme chose, ranges par numero d'ordre.
pub struct Tampon<T> {
    file: VecDeque<(u32, T)>,
    vu: f64,
    retard: f64,
    correction: [f32; 3],
    corrige_a: f64,
    /// Les dernières nouvelles : leur arrivée, et leur retard à cet instant.
    ages: VecDeque<(f64, f64)>,
}

impl<T: Echantillon> Tampon<T> {
    pub fn new() -> Self {
        Self { file: VecDeque::new(), vu: 0.0, retard: T::RETARD[0], correction: [0.0; 3], corrige_a: 0.0, ages: VecDeque::new() }
    }

    /// Le plus neuf, tel qu'il est arrivé.
    pub fn dernier(&self) -> Option<T> {
        self.file.back().map(|x| x.1)
    }

    /// Le juge de l'hôte ne doit pas revenir à la position d'une redite :
    /// le dernier point validé sert aussi à vérifier la voiture et les coups.
    pub fn suivant(&self, ordre: u32, temps: u32) -> bool {
        self.file.back().is_none_or(|(n, e)| ordre.wrapping_sub(*n).cast_signed() > 0 && temps > e.temps())
    }

    /// Range un etat. Faux : deja la, trop vieux, ou son heure contredit ses voisins. Le plus neuf n'est jamais remplace par un vieux.
    pub fn ajouter(&mut self, ordre: u32, e: T, commun: f64) -> bool {
        let mut i = self.file.len();
        while i > 0 {
            let ecart = ordre.wrapping_sub(self.file[i - 1].0).cast_signed();
            if ecart == 0 {
                return false;
            }
            if ecart > 0 {
                break;
            }
            i -= 1;
        }
        let trop_vieux = i == 0 && !self.file.is_empty();
        let avant = i > 0 && self.file[i - 1].1.temps() >= e.temps();
        let apres = i < self.file.len() && self.file[i].1.temps() <= e.temps();
        if trop_vieux || avant || apres {
            return false;
        }
        // Un paquet en retard peut invalider une prédiction déjà affichée. Comparer à heure
        // constante pour ne jamais amortir le mouvement normal entre deux images.
        let dernier = self.file.back().map(|x| x.1);
        let avant = if dernier.is_some_and(|d| commun - self.retard >= f64::from(d.temps()) && i == self.file.len()) {
            self.afficher(commun)
        } else { None };
        if i == self.file.len() {
            self.ages.push_back((commun, commun - f64::from(e.temps())));
            if self.ages.len() > SUITE {
                self.ages.pop_front();
            }
            self.vu = self.vu.max(e.besoin(dernier.as_ref(), commun).min(T::RETARD[2]));
        }
        self.file.insert(i, (ordre, e));
        if self.file.len() > GARDES {
            self.file.pop_front();
        }
        if let (Some(a), Some(d)) = (avant, dernier) {
            self.correction = [0.0; 3];
            if !saute(&d, &e, f64::from(e.temps() - d.temps())) {
                if let Some(b) = self.lire(commun) {
                    let delta: [f32; 3] = std::array::from_fn(|k| a.pos()[k] - b.pos()[k]);
                    let carre = delta.iter().map(|x| x * x).sum::<f32>();
                    // Les changements de zone ne doivent pas faire traverser les murs.
                    if (0.0004..=36.0).contains(&carre) {
                        self.correction = delta;
                        self.corrige_a = commun;
                    }
                }
            }
        }
        true
    }

    /// Correction uniquement sur la représentation distante, jamais sur les tests de combat.
    pub fn afficher(&self, commun: f64) -> Option<T> {
        let mut e = self.lire(commun)?;
        let part = (1.0 - (commun - self.corrige_a) / T::CORRECTION_MS).clamp(0.0, 1.0) as f32;
        if part > 0.0 {
            let p = e.pos();
            e.placer(std::array::from_fn(|k| p[k] + self.correction[k] * part * part));
        }
        Some(e)
    }

    /// Le retard de toute la liaison, si même la nouvelle la plus rapide est en retard.
    fn file_ms(&self) -> Option<f64> {
        let (court, long) = self.ages.iter().fold((f64::MAX, 0.0_f64), |m, a| (m.0.min(a.1), m.1.max(a.1)));
        let duree = self.ages.back()?.0 - self.ages.front()?.0;
        (self.ages.len() == SUITE && duree >= SUITE_MS && court > T::RETARD[2] - 40.0).then_some(long)
    }

    /// Le retard d'affichage suit la liaison : 72 ms si elle est bonne, jusqu'a 300 ms sinon, sans a-coup. Une file d'attente
    /// l'allonge autant qu'il faut, puis il revient.
    pub fn glisser(&mut self, ecoule: f64) {
        self.vu = (self.vu - ecoule * 0.045).max(0.0);
        let cible = self.file_ms().map_or((self.vu + 40.0).clamp(T::RETARD[1], T::RETARD[2]), |long| long + 40.0);
        let ecart = cible - self.retard;
        let pas = if cible.max(self.retard) > T::RETARD[2] { 0.3 } else { 0.1 };
        self.retard += if ecart.abs() > REPRISE_MS { ecart } else { ecart.clamp(-pas * ecoule, pas * ecoule) };
    }

    /// Ce que la file ajoute au retard ordinaire. Les dates données au jeu n'en tiennent pas compte : une voiture montrée en retard
    /// roule encore, elle n'est pas une pose périmée. `age_source` dit le vrai retard.
    fn file_montree(&self) -> f64 {
        (self.retard - T::RETARD[2]).max(0.0)
    }

    /// Age du dernier état source en horloge commune, avant redatation de l'affichage.
    /// Poids faibles 24 bits en ms, bit 24 au-delà du tampon, bit 25 au-delà de la prédiction.
    pub fn age_source(&self, commun: f64) -> Option<u32> {
        let age = commun - f64::from(self.file.back()?.1.temps());
        let manque = age - self.retard;
        Some((age as u32).min(0x00ff_ffff)
            | (u32::from(manque > 0.0) << 24) | (u32::from(manque > PROLONGE_MS) << 25))
    }

    pub fn lire(&self, commun: f64) -> Option<T> {
        let t = commun - self.retard;
        let dernier = self.file.back()?.1;
        let depuis = t - f64::from(dernier.temps());
        let mut vu = if depuis >= 0.0 {
            if depuis > T::FRAIS_MS {
                return None;
            }
            let prolonge = T::prolongation(self.retard);
            dernier.prolonge((depuis.min(prolonge) / 1000.0) as f32, depuis > prolonge)
        } else {
            let Some(i) = self.file.iter().rposition(|x| f64::from(x.1.temps()) <= t) else {
                // Il vient d'arriver, ou il date ses etats du futur : on montre le plus ancien, personne ne se rend invisible.
                let mut premier = self.file.front()?.1;
                premier.dater(f64::from(premier.temps()).min(commun).max(0.0) as u32);
                return Some(premier);
            };
            let (a, b) = (self.file[i].1, self.file.get(i + 1)?.1);
            let duree = f64::from(b.temps()) - f64::from(a.temps());
            if duree > T::FRAIS_MS {
                return None;
            }
            if saute(&a, &b, duree) { a } else { T::melange(&a, &b, ((t - f64::from(a.temps())) / duree) as f32) }
        };
        vu.dater((t + self.file_montree()).max(0.0) as u32);
        Some(vu)
    }

    /// Le dernier etat, immobile, aussi vieux soit-il.
    pub fn arret(&self, commun: f64) -> Option<T> {
        let mut e = self.file.back()?.1.prolonge((PROLONGE_MS / 1000.0) as f32, true);
        e.dater((commun - self.retard + self.file_montree()).max(0.0) as u32);
        Some(e)
    }
}

impl Tampon<HnhVehicule> {
    /// Ne pas rafraîchir indéfiniment la date d'une voiture dont on a
    /// conservé les sièges. Le guide cessera de tirer sur la dernière pose.
    pub fn voiture(&self, commun: f64, occupe: bool) -> Option<HnhVehicule> {
        let mut v = self.afficher(commun).or_else(|| if occupe { self.arret(commun) } else { None })?;
        let source = self.file.back()?.1.temps_ms;
        v.temps_ms = v.temps_ms.min(source.saturating_add((PROLONGE_MS + self.file_montree()) as u32));
        Some(v)
    }
}

/// Un trajet impossible : une teleportation, qu'il ne faut pas etaler.
fn saute<T: Echantillon>(a: &T, b: &T, duree_ms: f64) -> bool {
    let (p, q) = (a.pos(), b.pos());
    let carre = (0..3).map(|i| f64::from(q[i] - p[i]).powi(2)).sum::<f64>();
    carre.sqrt() > 10.0 + 0.2 * duree_ms
}

#[cfg(test)]
mod tests_pc {
    use super::*;
    fn marche(t: u32, x: f32, vitesse: f32) -> HnhEtat {
        HnhEtat { temps_ms: t, pos: [x, 0., 0.], vitesse: [vitesse, 0., 0.], ..Default::default() }
    }
    #[test]
    fn pas_de_saut_apres_perte_et_arret() {
        let mut t = Tampon::new();
        assert!(t.ajouter(1, marche(1000, 0., 7.), 1020.));
        let avant = t.afficher(1300.).unwrap().pos[0];
        assert!(t.ajouter(4, marche(1280, 0.2, 0.), 1300.));
        assert!((t.afficher(1300.).unwrap().pos[0] - avant).abs() < 0.001);
        assert!(t.lire(1300.).unwrap().pos[0] < 0.21);
        assert!((t.afficher(1450.).unwrap().pos[0] - 0.2).abs() < 0.001);
        assert!(t.afficher(2500.).is_none());
    }
    #[test]
    fn siege_conserve_sans_rajeunir_la_voiture() {
        let mut t = Tampon::new();
        let v = HnhVehicule { temps_ms: 1000, vitesse: [8.,0.,0.], orientation: [0.,0.,0.,1.], ..Default::default() };
        assert!(t.ajouter(1,v,1030.));
        let normale=t.voiture(1200.,true).unwrap();
        assert_eq!(normale.temps_ms,t.afficher(1200.).unwrap().temps_ms);
        let bloque=t.voiture(1850.,true).unwrap();
        assert_eq!(bloque.temps_ms,1250);
        let pause=t.voiture(4000.,true).unwrap();
        assert_eq!((pause.temps_ms,pause.vitesse),(1250,[0.;3]));
        assert!(t.voiture(4000.,false).is_none());
        assert!(t.ajouter(2,HnhVehicule{temps_ms:4100,..v},4110.));
        assert!(t.voiture(4300.,true).unwrap().temps_ms>=4100);
    }
    #[test]
    fn actions_fugaces_et_age_avant_interpolation() {
        let mut t = Tampon::new();
        assert_eq!(t.age_source(900.), None);
        let garde = 1 | (1 << 4);
        let mut e = marche(1000, 0., 4.);
        e.drapeaux = garde | VISE | (1 << 9) | (1 << 10) | (1 << 3);
        assert!(t.ajouter(1, e, 1020.));
        assert_eq!(t.age_source(1005.), Some(5));
        assert_eq!(t.age_source(1001. + t.retard), Some((1 << 24) | ((1. + t.retard) as u32)));
        assert_eq!(t.afficher(1080. + t.retard).unwrap().drapeaux, e.drapeaux);
        let arrete = t.afficher(1400. + t.retard).unwrap();
        assert_eq!(arrete.drapeaux, garde);
        assert_eq!(arrete.vitesse, [0.;3]);
        assert_eq!(t.age_source(1400. + t.retard).unwrap() >> 24, 3);
        assert!(t.afficher(2400.).is_none());
        assert_eq!(t.age_source(2400.),Some(0x0300_0000 | 1400));
        assert!(t.ajouter(2, marche(2450, 2., 3.), 2460.));
        assert_eq!(t.age_source(2460.), Some(10));
    }
    #[test]
    fn retard_se_retire_apres_un_pic() {
        let mut t = Tampon::new();
        assert!(t.ajouter(1, marche(800, 0., 0.), 1800.));
        for _ in 0..800 { t.glisser(10.); }
        assert!((t.retard - RETARD_MIN).abs() < 0.01);
    }
    #[test]
    fn trajet_impossible_et_doublons() {
        let mut t = Tampon::new();
        assert!(t.ajouter(1, marche(1000, 0., 0.), 1030.));
        assert!(t.ajouter(2, marche(1100, 150., 0.), 1200.));
        assert!(!t.ajouter(2, marche(1100, 1., 0.), 1200.));
        assert_eq!(t.afficher(1200.).unwrap().pos[0], 150.);
    }
}
