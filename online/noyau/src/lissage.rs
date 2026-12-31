// SPDX-License-Identifier: GPL-3.0-or-later
//! Entre deux etats recus : un melange. Apres le dernier : 250 ms de prolongation, puis immobile, puis rien apres 1 s.
//! On montre presque le present : ce que la route prend se devine a vitesse constante, sur une duree bornee, et chaque nouvelle corrige
//! sans a-coup. Une route trop longue, ou qui tremble, se montre en retard de ce que la prediction ne couvre pas.
//! La foule partagee arrive moins souvent que les joueurs, chacun a son rythme : elle a ses propres temps.

use std::collections::VecDeque;

use crate::monde::OUBLI_MS;
use crate::{DETRUIT, G_VEHICULE, HnhEtat, HnhMonde, HnhVehicule, VISE, W_BAGARRE, W_TIRE, W_VISE};

const GARDES: usize = 32;
const PROLONGE_MS: f64 = 250.0;
const FRAIS_MS: f64 = 1000.0;
/// Une image et un peu : le dernier etat est toujours plus vieux que cela, et aucune date ne tombe dans le futur.
const RETARD_MIN: f64 = 20.0;
const CORRECTION_MS: f64 = 145.0;
const RETARD_MAX: f64 = 300.0;
/// Au-delà de `RETARD_MAX` pour huit nouvelles de suite, ce n'est plus de la gigue : toute la liaison attend dans une file.
/// On montre alors plus tard, en mouvement, plutôt que de figer tout le monde.
const SUITE: usize = 8;
/// Huit nouvelles arrivées ensemble sont la fin d'une coupure, pas une file.
const SUITE_MS: f64 = 150.0;
/// Un écart plus grand se rattrape d'un coup : l'image reprend où elle s'était arrêtée, ou revient au présent.
const REPRISE_MS: f64 = 500.0;
/// Le retard se règle sur les attentes de ces dernières secondes, sans compter la plus longue sur dix : une nouvelle perdue ou en retard se
/// devine. La pire de toutes compte à part : elle ne doit jamais arrêter l'image.
const MEMOIRE_MS: f64 = 2000.0;
const MEMOIRE: usize = 64;
/// La pire attente s'oublie de 45 ms par seconde.
const OUBLI: f64 = 0.045;
/// Assez pour ne pas confondre l'arrondi d'une vitesse avec un mouvement.
const IMMOBILE: f32 = 0.05;

pub trait Echantillon: Copy {
    /// Le retard d'affichage : au depart, au moins, au plus.
    const RETARD: [f64; 3] = [100.0, RETARD_MIN, RETARD_MAX];
    /// Sans nouvelle depuis ce temps, on ne montre plus rien.
    const FRAIS_MS: f64 = FRAIS_MS;
    const CORRECTION_MS: f64 = CORRECTION_MS;
    /// L'ecart ordinaire entre deux nouvelles.
    const PAS_MS: f64 = 33.0;
    /// Ce que l'on devine sans hesiter apres la derniere nouvelle. Un joueur : a sept metres par seconde et en plein demi-tour, moins de
    /// vingt centimetres d'erreur.
    fn devine(&self) -> f64 {
        130.0
    }
    /// Ce que l'on devine pendant la pire attente vue : il reste cent millisecondes avant l'arret pour une pire encore.
    const DEVINE_AU_PIRE_MS: f64 = PROLONGE_MS - 100.0;
    /// Il ne bouge pas : il est redit moins souvent, et cela ne veut pas dire que la ligne est lente.
    fn immobile(&self) -> bool;
    /// Combien de temps prolonger le dernier etat, quand on montre avec ce retard.
    fn prolongation(_retard: f64) -> f64 {
        PROLONGE_MS
    }
    /// Combien de temps la nouvelle d'avant a du servir : l'age de celle-ci, plus l'ecart entre les deux.
    fn besoin(&self, avant: Option<&Self>, commun: f64) -> f64 {
        let ecart = avant.filter(|a| !a.immobile()).map_or(Self::PAS_MS, |a| f64::from(self.temps()) - f64::from(a.temps()));
        commun - f64::from(self.temps()) + ecart.min(900.0)
    }
    fn temps(&self) -> u32;
    fn dater(&mut self, temps: u32);
    fn pos(&self) -> [f32; 3];
    fn placer(&mut self, pos: [f32; 3]);
    fn melange(a: &Self, b: &Self, part: f32) -> Self;
    fn prolonge(&self, secondes: f32, fige: bool) -> Self;
    /// Pareil, en sachant d'ou il venait.
    fn prolonge_depuis(&self, _avant: Option<&Self>, secondes: f32, fige: bool) -> Self {
        self.prolonge(secondes, fige)
    }
}

fn arrete(vitesse: &[f32; 3]) -> bool {
    vitesse.iter().all(|v| v.abs() < IMMOBILE)
}

fn entre<const N: usize>(a: [f32; N], b: [f32; N], part: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
}

fn avance(pos: [f32; 3], vitesse: [f32; 3], secondes: f32) -> [f32; 3] {
    std::array::from_fn(|i| pos[i] + vitesse[i] * secondes)
}

/// Marcher, courir, sauter, viser, tirer, frapper, recharger, tomber : rien de cela ne dure sans nouvelle.
pub const IMPULSIONS: u32 = (1 << 1) | (1 << 2) | (1 << 3) | (1 << 5) | VISE | (1 << 9) | (1 << 10) | (1 << 11);

impl Echantillon for HnhEtat {
    fn immobile(&self) -> bool {
        arrete(&self.vitesse)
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
        let drapeaux = if fige { self.drapeaux & !IMPULSIONS } else { self.drapeaux };
        Self { pos: avance(self.pos, self.vitesse, secondes), vitesse, drapeaux, ..*self }
    }
}

impl Echantillon for HnhVehicule {
    /// Au-dela, `prolonge` ralentit deja la voiture.
    fn devine(&self) -> f64 {
        100.0
    }
    fn immobile(&self) -> bool {
        arrete(&self.vitesse) && arrete(&self.rotation)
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

/// Sans nouvelle depuis ce temps, une entite de la foule ralentit, puis s'arrete au second : jamais net, le jeu avance lui-meme les voitures
/// d'apres leur vitesse. Celle qui bouge est redite au moins toutes les sept cents millisecondes ; il faut en perdre deux de suite.
const FOULE_RALENTIT_S: f32 = 1.3;
const FOULE_ARRETEE_S: f32 = 1.8;
/// Tirer ou se battre ne dure pas si longtemps sans nouvelle.
const FOULE_BAGARRE_S: f32 = 1.0;
/// Celui qui la decrit redit aussitot celle qu'on devinerait mal (`monde.rs`, `surprise`) : un plus long silence dit que tout va comme prevu,
/// pas que la ligne est lente.
const FOULE_SILENCE_MS: f64 = 200.0;

/// Marcher, courir, viser, tirer, se battre : rien de cela ne dure sans nouvelle.
pub const W_IMPULSIONS: u32 = (1 << 1) | (1 << 2) | (1 << 3) | W_VISE | W_TIRE | W_BAGARRE;
/// Au-dela, ce n'est plus un virage : la voiture derape ou son cap a saute. En degres par seconde.
const VIRAGE_MAX: f32 = 60.0;
/// On ne suit pas un virage plus longtemps que cela sans nouvelle.
const VIRAGE_S: f32 = 0.6;

/// Le maitre lui-meme ne donne plus signe de vie, lui qui parle trente fois par seconde : son jeu s'est arrete, et sa rue avec. Le temps de sa foule
/// ralentit apres la premiere duree et s'arrete a la seconde.
const MAITRE_MUET_MS: [f64; 2] = [500.0, 900.0];
/// Le temps a retrancher a celui de la foule apres ce silence du maitre, et l'allure qui reste a son temps.
pub fn rue_arretee(silence: f64) -> (f64, f32) {
    let [ralentit, arrete] = MAITRE_MUET_MS;
    let freine = (silence.min(arrete) - ralentit).max(0.0);
    let ecoule = silence.min(ralentit) + freine - freine * freine / (2.0 * (arrete - ralentit));
    ((silence - ecoule).max(0.0), (1.0 - freine / (arrete - ralentit)) as f32)
}

/// Ce qu'elle parcourt en tant de secondes sans nouvelle, en secondes a sa vitesse d'alors, et la part de cette vitesse qui lui reste.
fn elan(secondes: f32) -> (f32, f32) {
    let freine = (secondes.min(FOULE_ARRETEE_S) - FOULE_RALENTIT_S).max(0.0);
    let duree = FOULE_ARRETEE_S - FOULE_RALENTIT_S;
    (secondes.min(FOULE_RALENTIT_S) + freine - freine * freine / (2.0 * duree), 1.0 - freine / duree)
}

impl HnhMonde {
    /// A quelle vitesse cette voiture tourne, d'apres ses deux derniers etats, en degres par seconde. Zero : tout droit, ou on ne sait pas.
    fn virage(&self, avant: Option<&Self>) -> f32 {
        let Some(a) = avant.filter(|a| self.genre == G_VEHICULE && a.genre == G_VEHICULE) else { return 0.0 };
        let secondes = (f64::from(self.temps_ms) - f64::from(a.temps_ms)) as f32 / 1000.0;
        let roule = |e: &Self| e.vitesse[0].hypot(e.vitesse[1]) > 1.5;
        if !(0.04..=1.2).contains(&secondes) || !roule(a) || !roule(self) {
            return 0.0;
        }
        let tour = ((self.cap - a.cap + 540.0).rem_euclid(360.0) - 180.0) / secondes;
        if tour.abs() > VIRAGE_MAX { 0.0 } else { tour }
    }
}

impl Echantillon for HnhMonde {
    // Deux a dix etats par seconde, et le jeu de son maitre l'a lue un peu avant de l'envoyer.
    const RETARD: [f64; 3] = [150.0, 40.0, 1000.0];
    /// Qui ne bouge pas n'est redit que toutes les deux secondes, et une nouvelle peut se perdre.
    const FRAIS_MS: f64 = OUBLI_MS as f64;
    const CORRECTION_MS: f64 = 300.0;
    const PAS_MS: f64 = 125.0;
    const DEVINE_AU_PIRE_MS: f64 = 900.0;
    /// Un passant qui s'arrete net n'est montre qu'a quarante centimetres de trop ; une voiture garde son elan et son virage.
    fn devine(&self) -> f64 {
        if self.genre == G_VEHICULE { 400.0 } else { 300.0 }
    }
    fn immobile(&self) -> bool {
        arrete(&self.vitesse)
    }
    fn prolongation(_retard: f64) -> f64 {
        f64::from(FOULE_ARRETEE_S) * 1000.0
    }
    fn besoin(&self, avant: Option<&Self>, commun: f64) -> f64 {
        let ecart = avant.filter(|a| !a.immobile()).map_or(Self::PAS_MS, |a| f64::from(self.temps_ms) - f64::from(a.temps_ms));
        commun - f64::from(self.temps_ms) + ecart.min(FOULE_SILENCE_MS)
    }
    /// Une voiture continue son virage au lieu de sortir de la route.
    fn prolonge_depuis(&self, avant: Option<&Self>, secondes: f32, fige: bool) -> Self {
        let mut e = self.prolonge(secondes, fige);
        let angle = self.virage(avant) * secondes.min(VIRAGE_S);
        let secondes = elan(secondes).0;
        if angle != 0.0 {
            let [x, y, _] = self.vitesse;
            // La corde d'un arc fait la moitie de son angle avec la direction de depart.
            let (s, c) = (angle / 2.0).to_radians().sin_cos();
            (e.pos[0], e.pos[1]) = (self.pos[0] + (x * c - y * s) * secondes, self.pos[1] + (x * s + y * c) * secondes);
            let (s, c) = angle.to_radians().sin_cos();
            let [x, y, _] = e.vitesse;
            (e.vitesse[0], e.vitesse[1]) = (x * c - y * s, x * s + y * c);
            e.cap = (self.cap + angle).rem_euclid(360.0);
        }
        e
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
        let [x, y, z] = self.vitesse;
        let (chemin, reste) = if fige { (elan(secondes).0, 0.0) } else { elan(secondes) };
        // Qui tombe d'un trottoir ne traverse pas la rue.
        let chute = if self.genre == G_VEHICULE { chemin } else { chemin.min(0.25) };
        let [px, py, pz] = self.pos;
        let finies = if fige { W_IMPULSIONS } else if secondes > FOULE_BAGARRE_S { W_VISE | W_TIRE | W_BAGARRE } else { 0 };
        Self {
            pos: [px + x * chemin, py + y * chemin, pz + z * chute],
            vitesse: self.vitesse.map(|v| v * reste),
            drapeaux: self.drapeaux & !finies,
            ..*self
        }
    }
}

/// Les derniers etats d'une meme chose, ranges par numero d'ordre.
pub struct Tampon<T> {
    file: VecDeque<(u32, T)>,
    /// Combien de temps une nouvelle doit servir avant que la suivante arrive : neuf fois sur dix, puis au pire.
    besoin: f64,
    pire: f64,
    /// Ce que l'on peut deviner de ce temps, et ce qu'on en devine d'habitude avec le retard du moment.
    devine: f64,
    prevu: f64,
    retard: f64,
    correction: [f32; 3],
    corrige_a: f64,
    /// Les dernières nouvelles : leur arrivée, leur retard à cet instant, et combien de temps la précédente a servi.
    ages: VecDeque<(f64, f64, f64)>,
}

impl<T: Echantillon> Tampon<T> {
    pub fn new() -> Self {
        Self { file: VecDeque::new(), besoin: 0.0, pire: 0.0, devine: 0.0, prevu: 0.0, retard: T::RETARD[0], correction: [0.0; 3], corrige_a: 0.0, ages: VecDeque::new() }
    }

    /// Le plus neuf, tel qu'il est arrivé.
    pub fn dernier(&self) -> Option<T> {
        self.file.back().map(|x| x.1)
    }
    /// Quand il est arrivé, en heure commune.
    pub fn arrivee(&self) -> Option<f64> {
        self.ages.back().map(|a| a.0)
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
            self.ages.push_back((commun, commun - f64::from(e.temps()), e.besoin(dernier.as_ref(), commun)));
            while self.ages.len() > MEMOIRE || self.ages.len() > SUITE && self.ages[0].0 + MEMOIRE_MS < commun {
                self.ages.pop_front();
            }
            let mut attentes: Vec<f64> = self.ages.iter().map(|a| a.2).collect();
            attentes.sort_unstable_by(f64::total_cmp);
            self.devine = e.devine();
            let au_plus = T::RETARD[2] + self.devine;
            self.besoin = attentes[attentes.len() * 9 / 10].min(au_plus);
            self.pire = self.ages.back().map_or(0.0, |a| a.2).min(au_plus).max(self.pire);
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
        self.lire(commun).map(|e| self.corriger(e, commun))
    }

    fn corriger(&self, mut e: T, commun: f64) -> T {
        let part = (1.0 - (commun - self.corrige_a) / T::CORRECTION_MS).clamp(0.0, 1.0) as f32;
        if part > 0.0 {
            let p = e.pos();
            e.placer(std::array::from_fn(|k| p[k] + self.correction[k] * part * part));
        }
        e
    }

    /// Le retard de toute la liaison, si même la nouvelle la plus rapide est en retard.
    fn file_ms(&self) -> Option<f64> {
        let suite = self.ages.len().checked_sub(SUITE)?;
        let (court, long) = self.ages.range(suite..).fold((f64::MAX, 0.0_f64), |m, a| (m.0.min(a.1), m.1.max(a.1)));
        let duree = self.ages.back()?.0 - self.ages[suite].0;
        (duree >= SUITE_MS && court > T::RETARD[2] - 40.0).then_some(long)
    }

    /// Le retard d'affichage est ce que la prediction ne couvre pas : 20 ms sur une bonne liaison, jusqu'a 300 ms sinon, sans a-coup. Une
    /// file d'attente l'allonge autant qu'il faut, puis il revient.
    pub fn glisser(&mut self, ecoule: f64) {
        self.pire = (self.pire - ecoule * OUBLI).max(0.0);
        self.besoin = (self.besoin - ecoule * OUBLI).max(0.0);
        let cible = match self.file_ms() {
            Some(long) => (long + T::PAS_MS - self.devine).max(T::RETARD[1]),
            None => (self.besoin - self.devine).max(self.pire - T::DEVINE_AU_PIRE_MS).clamp(T::RETARD[1], T::RETARD[2]),
        };
        let ecart = cible - self.retard;
        // La ligne vient de s'allonger d'un coup : reculer vite, avant que l'image ne se fige. Et revenir vite d'une coupure.
        let pas = if cible.max(self.retard) > T::RETARD[2] || ecart > 100.0 { 0.3 } else if ecart < -100.0 { 0.2 } else { 0.1 };
        self.retard += if ecart.abs() > REPRISE_MS { ecart } else { ecart.clamp(-pas * ecoule, pas * ecoule) };
        self.prevu = (self.besoin - self.retard).clamp(0.0, self.devine);
    }

    /// Rien de neuf depuis trop longtemps : plutot que d'arreter net ce qu'on devine, le temps montre ralentit, et l'image prend du retard.
    pub fn attendre(&mut self, commun: f64, ecoule: f64) {
        let Some((_, dernier)) = self.file.back() else { return };
        let depuis = commun - self.retard - f64::from(dernier.temps());
        if depuis <= PROLONGE_MS {
            let part = ((depuis - T::DEVINE_AU_PIRE_MS) / (PROLONGE_MS - T::DEVINE_AU_PIRE_MS)).max(0.0);
            self.retard = (self.retard + ecoule * part).min(T::RETARD[2].max(self.retard));
        }
    }

    /// Ce que la file ajoute au retard ordinaire. Les dates données au jeu n'en tiennent pas compte : une voiture montrée en retard
    /// roule encore, elle n'est pas une pose périmée. `age_source` dit le vrai retard.
    fn file_montree(&self) -> f64 {
        (self.retard - T::RETARD[2]).max(0.0)
    }

    /// Age du dernier état source en horloge commune, avant redatation de l'affichage.
    /// Poids faibles 24 bits en ms, bit 24 au-delà du tampon et de ce qu'on devine d'habitude, bit 25 au-delà de la prédiction.
    pub fn age_source(&self, commun: f64) -> Option<u32> {
        let age = commun - f64::from(self.file.back()?.1.temps());
        let manque = age - self.retard;
        Some((age as u32).min(0x00ff_ffff)
            | (u32::from(manque > self.prevu) << 24) | (u32::from(manque > PROLONGE_MS) << 25))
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
            let avant = self.file.len().checked_sub(2).map(|i| self.file[i].1);
            dernier.prolonge_depuis(avant.as_ref(), (depuis.min(prolonge) / 1000.0) as f32, depuis > prolonge)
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

/// Une voiture posee n'est redite que de temps en temps : sa derniere pose reste vraie tout ce temps.
const POSEE_MS: f64 = 3000.0;

impl Tampon<HnhVehicule> {
    /// Ne pas rafraîchir indéfiniment la date d'une voiture dont on a
    /// conservé les sièges. Le guide cessera de tirer sur la dernière pose.
    pub fn voiture(&self, commun: f64, occupe: bool) -> Option<HnhVehicule> {
        let (dernier, t) = (self.file.back()?.1, commun - self.retard);
        let depuis = t - f64::from(dernier.temps_ms);
        if dernier.immobile() && dernier.drapeaux & DETRUIT == 0 && (0.0..POSEE_MS).contains(&depuis) {
            let v = self.corriger(dernier, commun);
            return Some(HnhVehicule { temps_ms: (t + self.file_montree()).max(0.0) as u32, ..v });
        }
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
