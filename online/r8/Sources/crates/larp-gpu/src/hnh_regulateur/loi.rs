//! La loi de [`super`] : elle reçoit des durées et rend des niveaux. Ni jeu, ni carte, ni horloge ici, pour s'essayer
//! seule : `rustc --edition 2024 --test crates/larp-gpu/src/hnh_regulateur/loi.rs`.
//!
//! **Qui tient l'image.** Le jeu fait ses tours à la file. Un tour qui remplit l'image (le suivant part aussitôt) dit que
//! le jeu tient ; un trou entre deux tours dit qu'il attendait la carte, l'envoi ou le plafond d'images. Dans les parties
//! du 27 au 29 déc., la part de la carte ne le dit pas (0,68 à 0,91 de l'image quand le jeu tient, 0,79 à 0,98 quand elle
//! tient), le trou si.
//!
//! **Ce qu'elle fait.** Une fenêtre toutes les [`FENETRE_S`]. La médiane décide, le 95e centile des tours retient la
//! remontée. Deux fenêtres de suite avant tout geste. Le jeu de trop : moins de gens et de voitures, 1 % par milliseconde
//! de trop, 5 % au plus, jamais sous leur borne, jamais plus bas que ce que la carte tient déjà ; au plus bas, la distance
//! d'affichage. L'envoi : la distance seule. La carte : rien, aucune prise connue ne l'allège en pleine partie. De la
//! place : tout remonte, plus lentement. Avec la génération d'images, le plafond attend dans le tour et la place ne se
//! mesure pas : la remontée est un essai. Toute remontée reprise double l'attente avant la suivante. C'est ce qui
//! l'empêche d'osciller.

use std::collections::VecDeque;

/// Une fenêtre de mesure, en secondes : aussi le temps le plus court entre deux gestes.
pub const FENETRE_S: f64 = 2.5;
/// Avec moins d'images, une fenêtre ne dit rien.
const ASSEZ: usize = 25;
/// Plus long, ce n'est pas une image : un chargement, une fenêtre qu'on déplace, le PC qui dort.
const COUPURE_MS: f32 = 250.0;
/// Le tour suivant part à moins de cela : le tour remplit l'image.
const COLLE_MS: f32 = 0.5;
/// Au-dessus de l'image visée de moins que cela, la cadence est tenue.
const TENUE_MS: f32 = 0.35;
/// La zone morte : le jeu de trop de moins que cela, rien ne bouge.
const MORTE_MS: f32 = 0.4;
/// Le tour plus court que l'image visée d'au moins cela : la place d'un pas, mesurée.
const LARGE_MS: f32 = 1.0;
/// La carte tient l'image à partir de cette part, même si le tour la remplit (sans le sommeil du pilote, il l'attend).
const CARTE_PLEINE: f32 = 0.95;
/// L'image la plus courte que la carte laisse, en parts de son travail.
const CARTE_ET_RESTE: f32 = 1.06;
/// Ce trou entre deux tours est la place d'une foule entière, même si la carte tient.
const PLACE_MS: f32 = 3.0;
/// Fenêtres de suite qui disent la même chose, avant un geste.
const DE_SUITE: u32 = 2;

/// Les niveaux se comptent en millièmes de la valeur du joueur. Baisse : tant par milliseconde de trop, d'un coup au plus.
const BAISSE_PAR_MS: f32 = 10.0;
pub const BAISSE_MAX: i32 = 50;
pub const REMONTEE: i32 = 20;
/// Entre deux pas d'une remontée.
const ENTRE_REMONTEES_S: f64 = 5.0;
/// Après une baisse, avant d'essayer de remonter ; doublée par chaque essai repris, rendue quand tout est remonté.
const ATTENTE_S: f64 = 15.0;
const ATTENTE_MAX_S: f64 = 160.0;
/// Une baisse si tôt après une remontée dit que la remontée était de trop.
const REPRISE_S: f64 = 40.0;
/// La distance d'affichage : le jeu refait ses réglages à chaque changement, donc plus rarement.
pub const DESSIN: i32 = 50;
const ENTRE_DESSINS_S: f64 = 10.0;
/// Le jeu de trop d'au moins cela, gens et voitures au plus bas, pour toucher à la distance.
const DESSIN_MS: f32 = 1.0;
/// Après une cinématique ou un chargement plus long, le monde a changé : tout repart d'en haut.
const COURT_S: f64 = 20.0;
/// Un rapport du pilote plus vieux ne dit plus rien de la carte ; moins que tant d'images non plus.
const VIEUX_S: f64 = 5.0;
const RAPPORTS: usize = 64;
const ASSEZ_RAPPORTS: usize = 8;

/// Entre quoi un niveau peut aller, en millièmes de la valeur du joueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Borne {
    pub bas: i32,
    pub haut: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bornes {
    pub foule: Borne,
    pub trafic: Borne,
    pub dessin: Borne,
}

impl Default for Bornes {
    fn default() -> Self {
        let b = |bas| Borne { bas, haut: 1000 };
        Self { foule: b(500), trafic: b(500), dessin: b(700) }
    }
}

impl Bornes {
    /// `foule:50-100,trafic:50-100,dessin:70-100`, en pour cent de la valeur du joueur, de 10 à 100. Ce qui n'est pas dit
    /// garde sa borne ; un mot de travers refuse tout.
    pub fn lire(texte: &str) -> Result<Self, String> {
        let mut bornes = Self::default();
        for morceau in texte.split(',').map(str::trim).filter(|m| !m.is_empty()) {
            match Self::lire_une(morceau) {
                Some(("foule", b)) => bornes.foule = b,
                Some(("trafic", b)) => bornes.trafic = b,
                Some(("dessin", b)) => bornes.dessin = b,
                _ => return Err(format!("« {morceau} » : foule:50-100, trafic:50-100 ou dessin:70-100 attendu, de 10 à 100")),
            }
        }
        Ok(bornes)
    }

    fn lire_une(morceau: &str) -> Option<(&str, Borne)> {
        let (nom, entre) = morceau.split_once(':')?;
        let (bas, haut) = entre.split_once('-')?;
        let pour_cent = |t: &str| t.trim().trim_end_matches('%').trim_end().parse::<i32>().ok().filter(|v| (10..=100).contains(v));
        let borne = Borne { bas: pour_cent(bas)? * 10, haut: pour_cent(haut)? * 10 };
        (borne.bas <= borne.haut).then_some((nom.trim(), borne))
    }
}

/// Ce que la loi demande, en parts de la valeur du joueur (1 : sa valeur).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Niveaux {
    pub foule: f32,
    pub trafic: f32,
    pub dessin: f32,
}

impl Niveaux {
    pub const PLEINS: Self = Self { foule: 1.0, trafic: 1.0, dessin: 1.0 };
}

/// Ce qui fait la durée de l'image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tient {
    /// L'image est dans son temps.
    Cadence,
    /// Le calcul du jeu.
    Jeu,
    Envoi,
    Carte,
    /// Un trou que ni la carte ni l'envoi n'expliquent.
    Autre,
    /// Pas de rapport du pilote : rien ne baisse.
    Inconnu,
}

/// Pourquoi tout est rendu au joueur, du plus léger au plus lourd.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Arret {
    /// Un menu, la carte du monde ou la pause : au retour, le même endroit.
    Menu,
    Cinematique,
    Chargement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Geste {
    Rien,
    Baisse,
    Remonte,
    BaisseDessin,
    RemonteDessin,
}

/// L'image visée.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visee {
    pub ms: f32,
    /// C'est aussi le plafond d'images : plus vite, le jeu attend, et un tour rempli ne dit pas que le jeu tient.
    pub plafond: bool,
}

impl Visee {
    /// Pour `ips` images par seconde, sous un plafond d'images de `plafond_ips` (0 : aucun).
    pub fn neuve(ips: u32, plafond_ips: u32) -> Self {
        let ms = |ips: u32| 1000.0 / ips.max(1) as f32;
        if plafond_ips != 0 && plafond_ips <= ips {
            Self { ms: ms(plafond_ips), plafond: true }
        } else {
            Self { ms: ms(ips), plafond: false }
        }
    }
}

/// Une fenêtre : médianes en ms, et le 95e centile de l'image, du tour et de la carte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vue {
    pub images: usize,
    pub image: f32,
    pub image_95: f32,
    pub tour: f32,
    pub tour_95: f32,
    /// Du tour au suivant.
    pub trou: f32,
    /// La part des images que leur tour remplit.
    pub collees: f32,
    /// La carte occupée et l'envoi, du rapport du pilote ; le 95e centile de la carte, 0 sans rapport.
    pub rapport: Option<(f32, f32)>,
    pub carte_95: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    pub vue: Vue,
    pub tient: Tient,
    pub geste: Geste,
    pub niveaux: Niveaux,
}

pub struct Loi {
    bornes: Bornes,
    foule: i32,
    trafic: i32,
    dessin: i32,
    /// La fenêtre en cours : chaque image, et son tour.
    images: Vec<(f32, f32)>,
    /// Quand, la carte occupée, l'envoi : les dernières images du rapport du pilote.
    rapports: VecDeque<(f64, f32, f32)>,
    tri: Vec<f32>,
    debut: Option<f64>,
    /// Tout est rendu, pourquoi, et depuis quand.
    arret: Option<(Arret, f64)>,
    /// Fenêtres de suite avec quelque chose de trop, avec de la place.
    trop: u32,
    place: u32,
    baisse_a: f64,
    remonte_a: f64,
    dessin_a: f64,
    attente: f64,
}

impl Loi {
    pub fn neuve(bornes: Bornes) -> Self {
        Self {
            bornes,
            foule: bornes.foule.haut,
            trafic: bornes.trafic.haut,
            dessin: bornes.dessin.haut,
            images: Vec::with_capacity(512),
            rapports: VecDeque::with_capacity(RAPPORTS + 1),
            tri: Vec::with_capacity(512),
            debut: None,
            arret: None,
            trop: 0,
            place: 0,
            baisse_a: f64::NEG_INFINITY,
            remonte_a: f64::NEG_INFINITY,
            dessin_a: f64::NEG_INFINITY,
            attente: ATTENTE_S,
        }
    }

    /// Ce que le jeu doit prendre maintenant.
    pub fn niveaux(&self) -> Niveaux {
        if self.arret.is_some() {
            return Niveaux::PLEINS;
        }
        let part = |milliemes: i32| milliemes as f32 / 1000.0;
        Niveaux { foule: part(self.foule), trafic: part(self.trafic), dessin: part(self.dessin) }
    }

    /// Une image : du début d'un tour du jeu au suivant, et ce tour, en ms.
    pub fn image(&mut self, image: f32, tour: f32) {
        // Une valeur qui n'est pas un nombre rate les deux comparaisons.
        if image > 1.0 && image < COUPURE_MS && tour >= 0.0 && self.images.len() < 4096 {
            self.images.push((image, tour.min(image)));
        }
    }

    /// Une image du rapport du pilote : la carte occupée et l'envoi, en ms.
    pub fn rapport(&mut self, maintenant: f64, carte: f32, envoi: f32) {
        if carte > 0.0 && carte < COUPURE_MS && envoi >= 0.0 {
            self.rapports.push_back((maintenant, carte, envoi.min(COUPURE_MS)));
            if self.rapports.len() > RAPPORTS {
                self.rapports.pop_front();
            }
        }
    }

    /// Après chaque image, `maintenant` en secondes. À la fin d'une fenêtre : ce qu'elle a montré, et ce qui a été fait.
    pub fn decider(&mut self, maintenant: f64, vise: Visee, arret: Option<Arret>) -> Option<Decision> {
        if let Some(raison) = arret {
            match &mut self.arret {
                Some((pire, _)) => *pire = raison.max(*pire),
                None => self.arret = Some((raison, maintenant)),
            }
            self.oublier();
            return None;
        }
        if let Some((raison, depuis)) = self.arret.take() {
            if raison != Arret::Menu && maintenant - depuis >= COURT_S {
                let images = std::mem::take(&mut self.images);
                *self = Self { images, ..Self::neuve(self.bornes) };
            }
            self.oublier();
        }
        let debut = *self.debut.get_or_insert(maintenant);
        if maintenant - debut < FENETRE_S {
            return None;
        }
        self.debut = Some(maintenant);
        let vue = self.voir(maintenant);
        self.images.clear();
        let vue = vue?;
        let tient = qui_tient(&vue, vise.ms);
        let geste = self.agir(maintenant, vise, &vue, tient);
        Some(Decision { vue, tient, geste, niveaux: self.niveaux() })
    }

    /// Les mesures d'avant ne valent plus ; les niveaux, si.
    fn oublier(&mut self) {
        self.images.clear();
        self.rapports.clear();
        self.debut = None;
        (self.trop, self.place) = (0, 0);
    }

    fn voir(&mut self, maintenant: f64) -> Option<Vue> {
        if self.images.len() < ASSEZ {
            return None;
        }
        let (tri, images) = (&mut self.tri, &self.images);
        let [image, image_95] = rangs(tri, images.iter().map(|i| i.0));
        let [tour, tour_95] = rangs(tri, images.iter().map(|i| i.1));
        let [trou, _] = rangs(tri, images.iter().map(|i| i.0 - i.1));
        let collees = images.iter().filter(|i| i.0 - i.1 < COLLE_MS).count() as f32 / images.len() as f32;
        // Rangés du plus vieux au plus récent.
        let vieux = self.rapports.iter().take_while(|r| maintenant - r.0 > VIEUX_S).count();
        let (rapport, carte_95) = if self.rapports.len() - vieux >= ASSEZ_RAPPORTS {
            let [carte, carte_95] = rangs(tri, self.rapports.iter().skip(vieux).map(|r| r.1));
            let [envoi, _] = rangs(tri, self.rapports.iter().skip(vieux).map(|r| r.2));
            (Some((carte, envoi)), carte_95)
        } else {
            (None, 0.0)
        };
        Some(Vue { images: images.len(), image, image_95, tour, tour_95, trou, collees, rapport, carte_95 })
    }

    fn agir(&mut self, t: f64, vise: Visee, vue: &Vue, tient: Tient) -> Geste {
        // Descendre le jeu sous la carte ne rendrait rien : les gens partiraient pour rien.
        let de_trop = match (tient, vue.rapport) {
            (Tient::Jeu, Some((carte, _))) => vue.tour - vise.ms.max(carte * CARTE_ET_RESTE),
            _ => 0.0,
        };
        let place = match tient {
            Tient::Cadence => {
                let mesuree = vue.tour <= vise.ms - LARGE_MS;
                vue.tour_95 <= vise.ms * 1.5 && (mesuree || (vise.plafond && vue.collees >= 0.5))
            }
            Tient::Carte => vue.trou >= PLACE_MS,
            _ => false,
        };
        self.trop = if de_trop > MORTE_MS || tient == Tient::Envoi { self.trop + 1 } else { 0 };
        self.place = if place { self.place + 1 } else { 0 };
        if self.trop >= DE_SUITE {
            return self.baisser(t, de_trop, tient);
        }
        if self.place >= DE_SUITE { self.remonter(t) } else { Geste::Rien }
    }

    fn baisser(&mut self, t: f64, de_trop: f32, tient: Tient) -> Geste {
        let bas = (self.bornes.foule.bas, self.bornes.trafic.bas, self.bornes.dessin.bas);
        let geste = if tient == Tient::Jeu && (self.foule > bas.0 || self.trafic > bas.1) {
            let pas = ((de_trop * BAISSE_PAR_MS) as i32).clamp(BAISSE_MAX / 5, BAISSE_MAX);
            self.foule = (self.foule - pas).max(bas.0);
            self.trafic = (self.trafic - pas).max(bas.1);
            Geste::Baisse
        } else if (tient == Tient::Envoi || de_trop > DESSIN_MS) && self.dessin > bas.2 && t - self.dessin_a >= ENTRE_DESSINS_S {
            self.dessin = (self.dessin - DESSIN).max(bas.2);
            self.dessin_a = t;
            Geste::BaisseDessin
        } else {
            return Geste::Rien;
        };
        if t - self.remonte_a <= REPRISE_S {
            self.attente = (self.attente * 2.0).min(ATTENTE_MAX_S);
            self.remonte_a = f64::NEG_INFINITY;
        }
        self.baisse_a = t;
        geste
    }

    fn remonter(&mut self, t: f64) -> Geste {
        let haut = (self.bornes.foule.haut, self.bornes.trafic.haut, self.bornes.dessin.haut);
        if t - self.baisse_a < self.attente {
            return Geste::Rien;
        }
        let geste = if self.dessin < haut.2 {
            // La distance d'abord : c'est elle qui se voit.
            if t - self.dessin_a < ENTRE_DESSINS_S {
                return Geste::Rien;
            }
            self.dessin = (self.dessin + DESSIN).min(haut.2);
            self.dessin_a = t;
            Geste::RemonteDessin
        } else if (self.foule < haut.0 || self.trafic < haut.1) && t - self.remonte_a >= ENTRE_REMONTEES_S {
            self.foule = (self.foule + REMONTEE).min(haut.0);
            self.trafic = (self.trafic + REMONTEE).min(haut.1);
            Geste::Remonte
        } else {
            return Geste::Rien;
        };
        self.remonte_a = t;
        if (self.foule, self.trafic, self.dessin) == haut {
            self.attente = ATTENTE_S;
        }
        geste
    }
}

/// La médiane et le 95e centile d'au moins une valeur ; `tri` ne sert qu'à les ranger.
fn rangs(tri: &mut Vec<f32>, valeurs: impl Iterator<Item = f32>) -> [f32; 2] {
    tri.clear();
    tri.extend(valeurs);
    tri.sort_unstable_by(f32::total_cmp);
    [tri[tri.len() / 2], tri[(tri.len() * 95).div_ceil(100) - 1]]
}

fn qui_tient(vue: &Vue, vise: f32) -> Tient {
    if vue.image <= vise + TENUE_MS {
        return Tient::Cadence;
    }
    let Some((carte, envoi)) = vue.rapport else { return Tient::Inconnu };
    if carte >= vue.image * CARTE_PLEINE {
        Tient::Carte
    } else if vue.collees >= 0.5 {
        Tient::Jeu
    } else if carte >= vue.image * 0.75 {
        Tient::Carte
    } else if envoi >= vue.image * 0.9 {
        Tient::Envoi
    } else {
        Tient::Autre
    }
}

#[cfg(test)]
#[path = "essais.rs"]
mod essais;
