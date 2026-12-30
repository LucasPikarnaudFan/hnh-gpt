//! HNH (`hnh_sound`, `LARP_HNH_SON`) : le calcul, sans rien de Windows ni du jeu. Tout s'essaie avec des
//! signaux fabriqués (`essais.rs`).
//!
//! - **Enceintes** : chaque voie du jeu garde sa place. Des graves un peu plus présents, sans ce qui les
//!   brouille (sous 25 Hz et vers 280 Hz), un peu plus de clarté là où la voix se comprend.
//! - **Casque** : chaque voie du jeu devient une direction autour de la tête. Une oreille entend d'abord, l'autre
//!   un peu plus tard et dans l'ombre de la tête (Woodworth ; Brown et Duda, 1998). L'énergie des deux oreilles
//!   ensemble ne change pas, donc le timbre non plus. L'avant gauche et l'avant droit (la musique) gardent leur
//!   milieu intact : la voix et la basse n'y perdent rien.
//! - Le niveau moyen ne change pas ([`meme_niveau`]), et le [`Limiteur`] passe en dernier : aucune
//!   crête ne dépasse son plafond, sans rien écraser le reste du temps.

use std::f64::consts::PI;

/// Numéros de Windows (`AudioObjectType`), un bit par voie.
pub const GAUCHE: u32 = 0x2;
pub const DROITE: u32 = 0x4;
pub const CENTRE: u32 = 0x8;
pub const GRAVES: u32 = 0x10;
/// Les douze voies de [`PLACES`].
pub const TOUTES: u32 = 0x1FFE;
/// Plus de voies qu'aucune sortie n'en a : la taille des tableaux posés sur la pile.
pub const VOIES_MAX: usize = 20;

/// D'où vient une voie, en degrés : `azimut` 0 devant, positif à droite, 180 derrière ; `hauteur` positive en haut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub genre: u32,
    pub azimut: f64,
    pub hauteur: f64,
}

const fn place(genre: u32, azimut: f64, hauteur: f64) -> Place {
    Place {
        genre,
        azimut,
        hauteur,
    }
}

/// La disposition la plus complète que le jeu sache remplir (7.1.4), à ses places habituelles.
pub const PLACES: [Place; 12] = [
    place(GAUCHE, -30.0, 0.0),
    place(DROITE, 30.0, 0.0),
    place(CENTRE, 0.0, 0.0),
    place(GRAVES, 0.0, 0.0),
    place(0x20, -90.0, 0.0),
    place(0x40, 90.0, 0.0),
    place(0x80, -135.0, 0.0),
    place(0x100, 135.0, 0.0),
    place(0x200, -45.0, 45.0),
    place(0x400, 45.0, 45.0),
    place(0x800, -135.0, 45.0),
    place(0x1000, 135.0, 45.0),
];

pub fn place_de(genre: u32) -> Option<Place> {
    PLACES.iter().copied().find(|p| p.genre == genre)
}

impl Place {
    /// Le repère de Windows : x à droite, y en haut, z vers l'arrière.
    pub fn direction(self) -> [f32; 3] {
        let (azimut, hauteur) = (self.azimut.to_radians(), self.hauteur.to_radians());
        [
            (hauteur.cos() * azimut.sin()) as f32,
            hauteur.sin() as f32,
            (-hauteur.cos() * azimut.cos()) as f32,
        ]
    }

    /// De combien la source est sur le côté : 0 au milieu (devant, derrière, en haut), 90 face à une oreille.
    pub fn cote(self) -> f64 {
        (self.hauteur.to_radians().cos() * self.azimut.to_radians().sin())
            .abs()
            .asin()
            .to_degrees()
    }
}

/// Un filtre du second ordre (recettes de R. Bristow-Johnson), ou du premier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Filtre {
    b: [f64; 3],
    a: [f64; 2],
}

impl Filtre {
    fn neuf(b: [f64; 3], a: [f64; 3]) -> Filtre {
        Filtre {
            b: b.map(|x| x / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
        }
    }

    pub fn passe_haut(fs: f64, f: f64, q: f64) -> Filtre {
        let (sin, cos) = (2.0 * PI * f / fs).sin_cos();
        let alpha = sin / (2.0 * q);
        let bord = (1.0 + cos) / 2.0;
        Filtre::neuf(
            [bord, -2.0 * bord, bord],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub fn passe_bas(fs: f64, f: f64, q: f64) -> Filtre {
        let (sin, cos) = (2.0 * PI * f / fs).sin_cos();
        let alpha = sin / (2.0 * q);
        let bord = (1.0 - cos) / 2.0;
        Filtre::neuf(
            [bord, 2.0 * bord, bord],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// `db` autour de `f`, rien ailleurs.
    pub fn cloche(fs: f64, f: f64, q: f64, db: f64) -> Filtre {
        let (sin, cos) = (2.0 * PI * f / fs).sin_cos();
        let alpha = sin / (2.0 * q);
        let g = 10f64.powf(db / 40.0);
        Filtre::neuf(
            [1.0 + alpha * g, -2.0 * cos, 1.0 - alpha * g],
            [1.0 + alpha / g, -2.0 * cos, 1.0 - alpha / g],
        )
    }

    /// `db` sous `f`, rien au-dessus.
    pub fn plateau_bas(fs: f64, f: f64, db: f64) -> Filtre {
        let (sin, cos) = (2.0 * PI * f / fs).sin_cos();
        let g = 10f64.powf(db / 40.0);
        let bosse = 2.0 * g.sqrt() * sin * std::f64::consts::FRAC_1_SQRT_2;
        let (plus, moins) = (g + 1.0, g - 1.0);
        Filtre::neuf(
            [
                g * (plus - moins * cos + bosse),
                2.0 * g * (moins - plus * cos),
                g * (plus - moins * cos - bosse),
            ],
            [
                plus + moins * cos + bosse,
                -2.0 * (moins + plus * cos),
                plus + moins * cos - bosse,
            ],
        )
    }

    /// `db` au-dessus de `f`, rien en dessous.
    pub fn plateau_haut(fs: f64, f: f64, db: f64) -> Filtre {
        let (sin, cos) = (2.0 * PI * f / fs).sin_cos();
        let g = 10f64.powf(db / 40.0);
        let bosse = 2.0 * g.sqrt() * sin * std::f64::consts::FRAC_1_SQRT_2;
        let (plus, moins) = (g + 1.0, g - 1.0);
        Filtre::neuf(
            [
                g * (plus + moins * cos + bosse),
                -2.0 * g * (moins + plus * cos),
                g * (plus + moins * cos - bosse),
            ],
            [
                plus - moins * cos + bosse,
                2.0 * (moins - plus * cos),
                plus - moins * cos - bosse,
            ],
        )
    }

    /// Premier ordre : le gain passe de `bas` (sous `f`) à `haut` (au-dessus).
    pub fn passage(fs: f64, f: f64, bas: f64, haut: f64) -> Filtre {
        let k = 1.0 / (PI * f / fs).tan();
        Filtre::neuf(
            [bas + haut * k, bas - haut * k, 0.0],
            [1.0 + k, 1.0 - k, 0.0],
        )
    }

    /// Le carré du gain à la fréquence `f`.
    pub fn puissance(&self, fs: f64, f: f64) -> f64 {
        let w = 2.0 * PI * f / fs;
        let carre = |c: [f64; 3]| {
            let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
            let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
            re * re + im * im
        };
        carre(self.b) / carre([1.0, self.a[0], self.a[1]])
    }
}

/// Ce qu'un filtre retient d'un bloc à l'autre.
#[derive(Debug, Clone, Copy, Default)]
pub struct Memoire([f64; 2]);

impl Memoire {
    /// Un reste infime ferait calculer très lentement le processeur (nombres dénormalisés).
    fn garder(&mut self, z: [f64; 2]) {
        self.0 = z.map(|z| {
            if z.abs() < 1e-18 || !z.is_finite() {
                0.0
            } else {
                z
            }
        });
    }

    /// Filtre `x` sur place.
    pub fn passer(&mut self, f: &Filtre, x: &mut [f32]) {
        let [mut z1, mut z2] = self.0;
        for v in x.iter_mut() {
            let e = f64::from(*v);
            let s = f.b[0] * e + z1;
            z1 = f.b[1] * e - f.a[0] * s + z2;
            z2 = f.b[2] * e - f.a[1] * s;
            *v = s as f32;
        }
        self.garder([z1, z2]);
    }

    /// Ajoute `x` filtré (premier ordre, [`Filtre::passage`]) à `sortie`.
    fn ajouter(&mut self, f: &Filtre, x: &[f32], sortie: &mut [f32]) {
        let mut z = self.0[0];
        for (v, o) in x.iter().zip(sortie) {
            let e = f64::from(*v);
            let s = f.b[0] * e + z;
            z = f.b[1] * e - f.a[0] * s;
            *o += s as f32;
        }
        self.garder([z, 0.0]);
    }
}

/// Des filtres l'un après l'autre, puis un gain.
#[derive(Debug, Clone)]
struct Chaine {
    etages: Vec<(Filtre, Memoire)>,
    gain: f32,
}

impl Chaine {
    /// Les filtres `filtres`, au niveau moyen d'avant.
    fn egale(fs: f64, filtres: &[Filtre]) -> Chaine {
        Chaine::avec_gain(filtres, meme_niveau(fs, filtres))
    }

    fn avec_gain(filtres: &[Filtre], gain: f64) -> Chaine {
        Chaine {
            etages: filtres.iter().map(|f| (*f, Memoire::default())).collect(),
            gain: gain as f32,
        }
    }

    fn passer(&mut self, x: &mut [f32]) {
        for (filtre, memoire) in &mut self.etages {
            memoire.passer(filtre, x);
        }
        if self.gain != 1.0 {
            for v in x {
                *v *= self.gain;
            }
        }
    }
}

/// Le gain qui rend, après `filtres`, le niveau moyen d'avant : celui d'un bruit rose (autant d'énergie par octave,
/// à peu près comme la musique et la rue), pesé comme l'oreille l'entend (ITU-R BS.1770).
pub fn meme_niveau(fs: f64, filtres: &[Filtre]) -> f64 {
    let oreille = [
        Filtre::plateau_haut(fs, 1_682.0, 4.0),
        Filtre::passe_haut(fs, 38.0, 0.5),
    ];
    let ensemble =
        |filtres: &[Filtre], f: f64| filtres.iter().map(|x| x.puissance(fs, f)).product::<f64>();
    let (mut avant, mut apres) = (0.0, 0.0);
    let mut f = 25.0;
    while f < fs * 0.4 {
        let poids = ensemble(&oreille, f);
        avant += poids;
        apres += poids * ensemble(filtres, f);
        f *= 2f64.powf(1.0 / 6.0);
    }
    (avant / apres).sqrt()
}

/// Une valeur que les filtres peuvent retenir sans risque : le jeu ne dépasse pas 1, une faute pourrait tout donner.
fn saine(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-16.0, 16.0)
    } else {
        0.0
    }
}

/// Ce que le limiteur regarde en avance : 64 échantillons, 1,3 ms à 48 kHz. C'est le seul retard ajouté au son.
pub const AVANCE: usize = 64;
/// Le plafond du limiteur : 1 dB sous le maximum de Windows.
pub const PLAFOND: f32 = 0.891;
/// En combien de temps le limiteur rend le niveau.
const RELACHE_S: f64 = 0.12;

/// Limiteur à avance : il baisse le son en 1,3 ms **avant** la crête, puis le rend en un dixième de seconde. Une même
/// baisse pour toutes les voies, pour que rien ne bouge de place. Sous le plafond, il ne change pas un bit.
#[derive(Debug, Clone)]
pub struct Limiteur {
    relache: f32,
    /// Le gain tenu au dernier échantillon.
    tenu: f32,
    /// Les plus petits gains voulus des derniers `AVANCE + 1` échantillons, en ordre croissant (rang, gain).
    file: [(u32, f32); AVANCE + 1],
    debut: usize,
    nombre: usize,
    rang: u32,
    /// Les derniers gains tenus, et leur somme : la pente douce de la baisse est leur moyenne.
    derniers: [f32; AVANCE + 1],
    somme: f64,
    ou: usize,
    /// Le son qui attend, par voie.
    attente: Vec<[f32; AVANCE]>,
    ou_attente: usize,
    gains: Vec<f32>,
    /// Le plus petit gain donné dans ce bloc.
    pub plus_bas: f32,
}

impl Limiteur {
    pub fn neuf(fs: f64, voies: usize) -> Limiteur {
        Limiteur {
            relache: (1.0 - (-1.0 / (fs * RELACHE_S)).exp()) as f32,
            tenu: 1.0,
            file: [(0, 1.0); AVANCE + 1],
            debut: 0,
            nombre: 0,
            rang: 0,
            derniers: [1.0; AVANCE + 1],
            somme: (AVANCE + 1) as f64,
            ou: 0,
            attente: vec![[0.0; AVANCE]; voies],
            ou_attente: 0,
            gains: Vec::new(),
            plus_bas: 1.0,
        }
    }

    /// Prépare le bloc : `cretes` est, à chaque échantillon, la plus grande valeur absolue des voies.
    pub fn mesurer(&mut self, cretes: &[f32]) {
        const LONG: usize = AVANCE + 1;
        self.gains.clear();
        self.plus_bas = 1.0;
        for &crete in cretes {
            let voulu = if crete > PLAFOND {
                PLAFOND / crete
            } else {
                1.0
            };
            while self.nombre > 0 && self.rang.wrapping_sub(self.file[self.debut].0) > AVANCE as u32
            {
                self.debut = (self.debut + 1) % LONG;
                self.nombre -= 1;
            }
            while self.nombre > 0 && self.file[(self.debut + self.nombre - 1) % LONG].1 >= voulu {
                self.nombre -= 1;
            }
            self.file[(self.debut + self.nombre) % LONG] = (self.rang, voulu);
            self.nombre += 1;
            self.rang = self.rang.wrapping_add(1);

            // Chaque gain moyenné est inférieur à ce que demande l'échantillon qui sort : aucun dépassement.
            let rendu = self.tenu + (1.0 - self.tenu) * self.relache;
            // À moins d'un centième de décibel, c'est fini : le son repasse sans changer d'un bit.
            let rendu = if rendu > 0.999 { 1.0 } else { rendu };
            self.tenu = rendu.min(self.file[self.debut].1);
            self.somme += f64::from(self.tenu) - f64::from(self.derniers[self.ou]);
            self.derniers[self.ou] = self.tenu;
            self.ou = (self.ou + 1) % LONG;
            let gain = ((self.somme / LONG as f64) as f32).min(1.0);
            self.plus_bas = self.plus_bas.min(gain);
            self.gains.push(gain);
        }
    }

    /// Fait sortir la voie `voie`, en retard d'`AVANCE` échantillons et au gain du bloc.
    pub fn appliquer(&mut self, voie: usize, x: &mut [f32]) {
        let attente = &mut self.attente[voie];
        let mut ou = self.ou_attente;
        for (v, gain) in x.iter_mut().zip(&self.gains) {
            let sort = std::mem::replace(&mut attente[ou], *v);
            ou = (ou + 1) % AVANCE;
            *v = (sort * gain).clamp(-1.0, 1.0);
        }
    }

    /// Après la dernière voie du bloc.
    pub fn avancer(&mut self) {
        self.ou_attente = (self.ou_attente + self.gains.len()) % AVANCE;
    }
}

/// Le réglage des enceintes, à toutes les voies sauf celle des graves.
fn filtres_enceintes(fs: f64) -> [Filtre; 4] {
    [
        Filtre::passe_haut(fs, 25.0, std::f64::consts::FRAC_1_SQRT_2),
        Filtre::plateau_bas(fs, 95.0, 2.5),
        Filtre::cloche(fs, 280.0, 0.9, -1.2),
        Filtre::cloche(fs, 3_000.0, 0.8, 1.6),
    ]
}

/// Un aller du son jusqu'à l'oreille d'en face : la taille de la ligne à retard (31 échantillons au plus à 48 kHz).
const LIGNE: usize = 64;
/// Rayon de la tête (8,75 cm) sur vitesse du son : 255 millionièmes de seconde.
const TETE_S: f64 = 0.0875 / 343.0;
/// La fréquence où l'ombre de la tête commence : deux fois la vitesse du son sur le rayon.
const TETE_HZ: f64 = 1.0 / (PI * TETE_S);

/// Le gain des aigus à l'oreille proche et à l'oreille lointaine, pour une source à `cote` degrés du milieu (Brown et
/// Duda). La somme de leurs carrés vaut 2, comme dans les graves : l'énergie des deux oreilles est la même partout.
pub fn ombre(cote: f64) -> (f64, f64) {
    let alpha = |angle: f64| 1.05 + 0.95 * (angle / 150.0 * PI).cos();
    let (proche, loin) = (alpha(90.0 - cote), alpha(90.0 + cote));
    let n = (2.0 / (proche * proche + loin * loin)).sqrt();
    (proche * n, loin * n)
}

/// Le chemin d'une voie jusqu'aux oreilles.
#[derive(Debug, Clone)]
enum Trajet {
    /// L'avant gauche ou droit : le milieu des deux reste intact, leur différence se rapproche dans les graves.
    Avant { gauche: bool },
    /// Pareil aux deux oreilles.
    Milieu(f32),
    /// Une oreille, puis l'autre.
    Cote {
        gauche: bool,
        proche: (Filtre, Memoire),
        loin: (Filtre, Memoire),
        retard: usize,
        ligne: Box<[f32; LIGNE]>,
        ou: usize,
    },
}

#[derive(Debug, Clone)]
struct Source {
    genre: u32,
    couleur: Chaine,
    trajet: Trajet,
}

impl Source {
    fn neuve(fs: f64, place: Place) -> Source {
        let demi = std::f64::consts::FRAC_1_SQRT_2;
        // Ce que l'oreille lit de la hauteur et du devant-derrière, en modeste (bandes de Blauert).
        let arriere = [
            Filtre::plateau_haut(fs, 4_500.0, -4.0),
            Filtre::cloche(fs, 1_000.0, 1.0, 1.2),
        ];
        let haut = [
            Filtre::cloche(fs, 7_500.0, 1.4, 3.0),
            Filtre::cloche(fs, 3_500.0, 1.0, -1.5),
        ];
        let voix = [
            Filtre::cloche(fs, 280.0, 0.9, -1.5),
            Filtre::cloche(fs, 3_000.0, 0.8, 2.0),
        ];
        let (gauche, derriere) = (place.azimut < 0.0, place.azimut.abs() > 90.0);
        let couleur = match place.genre {
            GRAVES => Chaine::avec_gain(&[Filtre::passe_bas(fs, 120.0, demi)], 1.0),
            CENTRE => Chaine::egale(fs, &voix),
            _ if place.hauteur > 0.0 && derriere => Chaine::egale(
                fs,
                &[haut[0], haut[1], Filtre::plateau_haut(fs, 4_500.0, -2.0)],
            ),
            _ if place.hauteur > 0.0 => Chaine::egale(fs, &haut),
            _ if derriere => Chaine::egale(fs, &arriere),
            _ => Chaine::avec_gain(&[], 1.0),
        };
        let trajet = match place.genre {
            GAUCHE | DROITE => Trajet::Avant { gauche },
            CENTRE => Trajet::Milieu(demi as f32),
            // Le jeu la jette quand la sortie est stéréo : elle revient, sans forcer.
            GRAVES => Trajet::Milieu(0.6),
            _ => {
                let cote = place.cote();
                let (proche, loin) = ombre(cote);
                let chemin = cote.to_radians() + cote.to_radians().sin();
                Trajet::Cote {
                    gauche,
                    proche: (
                        Filtre::passage(fs, TETE_HZ, demi, demi * proche),
                        Memoire::default(),
                    ),
                    loin: (
                        Filtre::passage(fs, TETE_HZ, demi, demi * loin),
                        Memoire::default(),
                    ),
                    retard: ((TETE_S * chemin * fs).round() as usize).min(LIGNE - 1),
                    ligne: Box::new([0.0; LIGNE]),
                    ou: 0,
                }
            }
        };
        Source {
            genre: place.genre,
            couleur,
            trajet,
        }
    }
}

/// Les voies du jeu autour de la tête, rendues aux deux oreilles.
#[derive(Debug, Clone)]
pub struct Casque {
    sources: Vec<Source>,
    /// La différence entre l'avant gauche et l'avant droit : 35 % dans les graves, entière dans les aigus. Le retard du
    /// filtre fait arriver l'autre côté environ 300 millionièmes de seconde plus tard, comme de vraies enceintes.
    avant: (Filtre, Memoire),
    fin: [Chaine; 2],
    pub limiteur: Limiteur,
    voie: Vec<f32>,
    loin: Vec<f32>,
    milieu: Vec<f32>,
    ecart: Vec<f32>,
    cretes: Vec<f32>,
    oreilles: [Vec<f32>; 2],
}

impl Casque {
    pub fn neuf(fs: f64) -> Casque {
        let fin = Chaine::egale(
            fs,
            &[
                Filtre::passe_haut(fs, 25.0, std::f64::consts::FRAC_1_SQRT_2),
                Filtre::plateau_bas(fs, 95.0, 2.0),
            ],
        );
        Casque {
            sources: PLACES.iter().map(|p| Source::neuve(fs, *p)).collect(),
            avant: (Filtre::passage(fs, 700.0, 0.35, 1.0), Memoire::default()),
            fin: [fin.clone(), fin],
            limiteur: Limiteur::neuf(fs, 2),
            voie: Vec::new(),
            loin: Vec::new(),
            milieu: Vec::new(),
            ecart: Vec::new(),
            cretes: Vec::new(),
            oreilles: [Vec::new(), Vec::new()],
        }
    }

    /// Rend `trames` échantillons à partir des voies `(numéro, volume, échantillons)`. Une voie inconnue est ignorée ;
    /// une voie plus courte se tait à la fin.
    pub fn rendre(&mut self, trames: usize, entrees: &[(u32, f32, &[f32])]) -> &mut [Vec<f32>; 2] {
        for tampon in [&mut self.milieu, &mut self.ecart]
            .into_iter()
            .chain(&mut self.oreilles)
        {
            tampon.clear();
            tampon.resize(trames, 0.0);
        }
        for &(genre, volume, x) in entrees {
            let Some(source) = self.sources.iter_mut().find(|s| s.genre == genre) else {
                continue;
            };
            self.voie.clear();
            self.voie
                .extend(x.iter().take(trames).map(|v| saine(*v) * volume));
            self.voie.resize(trames, 0.0);
            source.couleur.passer(&mut self.voie);
            match &mut source.trajet {
                Trajet::Avant { gauche } => {
                    let signe = if *gauche { 0.5 } else { -0.5 };
                    for ((v, m), e) in self.voie.iter().zip(&mut self.milieu).zip(&mut self.ecart) {
                        *m += v * 0.5;
                        *e += v * signe;
                    }
                }
                Trajet::Milieu(gain) => {
                    for (v, m) in self.voie.iter().zip(&mut self.milieu) {
                        *m += v * *gain;
                    }
                }
                Trajet::Cote {
                    gauche,
                    proche,
                    loin,
                    retard,
                    ligne,
                    ou,
                } => {
                    self.loin.clear();
                    for v in &self.voie {
                        ligne[*ou] = *v;
                        self.loin.push(ligne[(*ou + LIGNE - *retard) % LIGNE]);
                        *ou = (*ou + 1) % LIGNE;
                    }
                    let [a, b] = &mut self.oreilles;
                    let (pres, en_face) = if *gauche { (a, b) } else { (b, a) };
                    proche.1.ajouter(&proche.0, &self.voie, pres);
                    loin.1.ajouter(&loin.0, &self.loin, en_face);
                }
            }
        }
        self.avant.1.passer(&self.avant.0, &mut self.ecart);
        let [a, b] = &mut self.oreilles;
        for ((a, m), e) in a.iter_mut().zip(&self.milieu).zip(&self.ecart) {
            *a += m + e;
        }
        for ((b, m), e) in b.iter_mut().zip(&self.milieu).zip(&self.ecart) {
            *b += m - e;
        }
        for (oreille, fin) in self.oreilles.iter_mut().zip(&mut self.fin) {
            fin.passer(oreille);
        }
        self.cretes.clear();
        self.cretes.extend(
            self.oreilles[0]
                .iter()
                .zip(&self.oreilles[1])
                .map(|(a, b)| a.abs().max(b.abs())),
        );
        self.limiteur.mesurer(&self.cretes);
        for (voie, oreille) in self.oreilles.iter_mut().enumerate() {
            self.limiteur.appliquer(voie, oreille);
        }
        self.limiteur.avancer();
        &mut self.oreilles
    }
}

/// Ce qu'on fait des tampons où le jeu écrit directement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effet {
    /// Les échantillons du jeu, sans y toucher.
    Aucun,
    Enceintes,
    /// Le casque quand le jeu ne donne que la stéréo.
    Casque,
}

/// Le traitement sur place, dans les tampons de Windows, avec un fondu de 10 ms quand le choix change.
#[derive(Debug)]
pub struct SurPlace {
    fs: f64,
    /// Ce qui tourne, et sa part dans le son : 0 rien, 1 tout.
    effet: Effet,
    part: f32,
    pas: f32,
    /// Le premier bloc remplit les filtres et le retard sans s'entendre : le fondu part d'un son déjà en place.
    chauffe: bool,
    enceintes: Vec<Chaine>,
    limiteur: Limiteur,
    casque: Option<Box<Casque>>,
    sec: Vec<f32>,
    cretes: Vec<f32>,
    /// Le plus petit gain du limiteur dans ce bloc.
    pub plus_bas: f32,
}

impl SurPlace {
    pub fn neuf(fs: f64) -> SurPlace {
        SurPlace {
            fs,
            effet: Effet::Aucun,
            part: 0.0,
            pas: (1.0 / (0.010 * fs)) as f32,
            chauffe: false,
            enceintes: Vec::new(),
            limiteur: Limiteur::neuf(fs, 0),
            casque: None,
            sec: Vec::new(),
            cretes: Vec::new(),
            plus_bas: 1.0,
        }
    }

    /// Ce qui tourne en ce moment.
    pub fn effet(&self) -> Effet {
        self.effet
    }

    /// Prépare `effet` à neuf pour `voies` voies.
    fn preparer(&mut self, effet: Effet, voies: usize) {
        self.effet = effet;
        self.chauffe = true;
        self.casque = None;
        self.enceintes.clear();
        match effet {
            Effet::Aucun => {}
            Effet::Enceintes => {
                self.enceintes
                    .resize(voies, Chaine::egale(self.fs, &filtres_enceintes(self.fs)));
                self.limiteur = Limiteur::neuf(self.fs, voies);
            }
            Effet::Casque => self.casque = Some(Box::new(Casque::neuf(self.fs))),
        }
    }

    /// Traite un bloc. Rend `false` si rien n'a été touché : au réglage d'origine, toujours, dès la fin du fondu.
    pub fn passer(&mut self, voulu: Effet, voies: &mut [(u32, &mut [f32])]) -> bool {
        self.plus_bas = 1.0;
        let trames = voies.iter().map(|v| v.1.len()).max().unwrap_or(0);
        if voies.is_empty() || trames == 0 || voies.iter().any(|v| v.1.len() != trames) {
            return false;
        }
        if self.effet != voulu && self.part <= 0.0 {
            self.preparer(voulu, voies.len());
        }
        if self.effet == Effet::Enceintes && self.enceintes.len() != voies.len() {
            self.preparer(self.effet, voies.len());
        }
        if self.effet == Effet::Aucun {
            return false;
        }
        let monte = self.effet == voulu;
        let fondu = !monte || self.part < 1.0;
        self.sec.clear();
        if fondu {
            for (_, x) in voies.iter() {
                self.sec.extend_from_slice(x);
            }
        }
        if self.effet == Effet::Casque {
            self.au_casque(trames, voies);
        } else {
            self.aux_enceintes(trames, voies);
        }
        if std::mem::take(&mut self.chauffe) && self.part <= 0.0 {
            for ((_, x), sec) in voies.iter_mut().zip(self.sec.chunks_exact(trames)) {
                x.copy_from_slice(sec);
            }
            self.plus_bas = 1.0;
        } else if fondu {
            let pas = if monte { self.pas } else { -self.pas };
            for ((_, x), sec) in voies.iter_mut().zip(self.sec.chunks_exact(trames)) {
                let mut part = self.part;
                for (v, sec) in x.iter_mut().zip(sec) {
                    part = (part + pas).clamp(0.0, 1.0);
                    *v = if part <= 0.0 {
                        *sec
                    } else {
                        *sec + (*v - *sec) * part
                    };
                }
            }
            self.part = (self.part + pas * trames as f32).clamp(0.0, 1.0);
        }
        true
    }

    fn aux_enceintes(&mut self, trames: usize, voies: &mut [(u32, &mut [f32])]) {
        self.cretes.clear();
        self.cretes.resize(trames, 0.0);
        for ((genre, x), chaine) in voies.iter_mut().zip(&mut self.enceintes) {
            for v in x.iter_mut() {
                *v = saine(*v);
            }
            if *genre != GRAVES {
                chaine.passer(x);
            }
            for (crete, v) in self.cretes.iter_mut().zip(x.iter()) {
                *crete = crete.max(v.abs());
            }
        }
        self.limiteur.mesurer(&self.cretes);
        for (voie, (_, x)) in voies.iter_mut().enumerate() {
            self.limiteur.appliquer(voie, x);
        }
        self.limiteur.avancer();
        self.plus_bas = self.limiteur.plus_bas;
    }

    fn au_casque(&mut self, trames: usize, voies: &mut [(u32, &mut [f32])]) {
        let Some(casque) = &mut self.casque else {
            return;
        };
        let mut entrees: [(u32, f32, &[f32]); VOIES_MAX] = [(0, 0.0, &[]); VOIES_MAX];
        let nombre = voies.len().min(VOIES_MAX);
        for (entree, (genre, x)) in entrees.iter_mut().zip(voies.iter()) {
            *entree = (*genre, 1.0, x);
        }
        casque.rendre(trames, &entrees[..nombre]);
        self.plus_bas = casque.limiteur.plus_bas;
        for (genre, x) in voies.iter_mut() {
            match *genre {
                GAUCHE => x.copy_from_slice(&casque.oreilles[0]),
                DROITE => x.copy_from_slice(&casque.oreilles[1]),
                _ => x.fill(0.0),
            }
        }
    }
}
