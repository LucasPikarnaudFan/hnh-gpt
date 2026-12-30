//! De combien partir avant la place donnée par le pilote : les nombres seulement, sans horloge, sans fil et sans pilote.
//! Les heures et les durées sont en µs, comptées depuis un même début.
//!
//! La loi du pilote (mesurée : 398 avances d'un coup dans la partie du 29 déc. 2026 à 02h09, 131 703 images de celle du
//! 30 à 00h39) :
//! - il compte la place d'une image depuis le départ vrai de celle d'avant : ni un retard ni une avance ne se rattrape
//!   d'un coup. Cette place bouge de 0,27 ms d'une image à l'autre : elle se prévoit ;
//! - il reprend ensuite, à chaque image, 11 à 23 % de ce qui attend en plus devant la carte, 1,7 ms au plus.
//!
//! Le compte ([`Avance::compte`]) prend toute avance pour du retard ajouté aux commandes. Le vrai est plus petit : tant que
//! la carte attend ses listes au milieu de l'image, une image qui part plus tôt finit plus tôt.

use std::time::Duration;

/// La plus grande valeur acceptée : moins d'une image, même à 45 par seconde.
const AU_PLUS_US: u32 = 20_000;
/// La plus petite qui fasse quelque chose.
const AU_MOINS_US: u32 = 2_000;
/// `LARP_HNH_REFLEX_AVANCE=1` : la valeur équilibrée (`missions\rendus\r8-vides.md`).
const EQUILIBREE_US: u32 = 15_000;
/// Gardé sous la borne : une place saute de plus de 3 ms une fois sur quatre-vingts, le compte ne l'apprend qu'après.
const MARGE_US: u32 = 1_000;
/// Ce que le pilote reprend à chaque image, en centièmes de ce qui reste, et au plus : le bas de ce qui est mesuré. Le
/// compte est donc au-dessus de l'avance vraie.
const REPRISE: u32 = 11;
const REPRISE_US: u32 = 1_700;
/// Le plus que la demande atteint, par image, et de combien elle change en une seconde.
const PAS_US: u32 = 2_000;
const MARCHE_US: u32 = 200;
/// Le vide de la carte dans une image, la part de la porte ôtée : au-dessus la demande monte, au-dessous elle descend.
const VIDE_HAUT_US: u32 = 1_500;
const VIDE_BAS_US: u32 = 900;
/// Il faut avoir vu le pilote retenir autant d'images de suite, à la même place, pour prévoir la prochaine.
const ASSEZ: u32 = 2;
/// Le jeu était prêt au moins autant avant sa place : c'est le pilote qui l'a retenu.
const RETENU_US: u64 = 500;
/// Une place qui saute de plus que cela ne se prévoit pas : le compte des images retenues recommence.
const SAUT_US: u32 = 3_000;
/// Autant d'images de suite parties dès qu'elles étaient prêtes ne font pas oublier la place.
const LIBRES: u32 = 3;
/// Un départ aussi loin de celui d'avant : un chargement, une pause.
const TROU_US: u64 = 100_000;
/// Après un retour à zéro, autant d'images sans avance.
const REPOS: u32 = 60;
/// Autant de tours de suite sans pouvoir servir : l'avance repart de zéro.
const ABSENT: u32 = 200;
/// Une ligne du journal toutes les 30 mesures d'une seconde.
const LIGNE: u32 = 30;
/// Windows réveille un fil un peu tard : l'attente dort jusque-là, puis regarde souvent, puis finit éveillée.
const APPROCHE_US: u64 = 2_500;
const EVEILLE_US: u64 = 600;

/// Ce que `LARP_HNH_REFLEX_AVANCE` demande : `<µs>`, ou `<µs>:<secondes>` pour l'allumer une fenêtre sur deux (banc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reglage {
    /// Le plus que le compte peut atteindre ; 0 : éteint.
    pub(super) borne: u32,
    fenetre_us: u64,
}

impl Reglage {
    /// Absent, 0 ou illisible : éteint.
    pub(super) fn lire(valeur: Option<&str>) -> Self {
        let (us, secondes) = valeur.map_or(("0", "0"), |v| v.split_once(':').unwrap_or((v, "0")));
        let borne = match us.trim() {
            "1" | "on" | "true" => EQUILIBREE_US,
            us => us.parse::<u32>().ok().filter(|&us| us != 0).map_or(0, |us| us.clamp(AU_MOINS_US, AU_PLUS_US)),
        };
        Self { borne, fenetre_us: secondes.trim().parse::<u64>().unwrap_or(0).min(600) * 1_000_000 }
    }

    /// À l'heure `t` le réglage sert ; au banc, la première fenêtre est éteinte.
    pub(super) fn allume(self, t: u64) -> bool {
        self.borne != 0 && t.checked_div(self.fenetre_us).is_none_or(|n| n % 2 == 1)
    }
}

/// La carte n'a pas plus d'une demi-image devant elle à l'heure `t`, parmi celles déjà présentées : `passees` le sont,
/// `servies` sont finies, la dernière à `finie`, et le jeu en commence une toutes les `jeu` µs. Personne ne compte
/// (`passees` nul) : vrai, le compte seul borne l'avance.
pub(super) fn place_devant((passees, servies, finie, jeu): (u64, u64, u64, u64), t: u64) -> bool {
    match passees.saturating_sub(servies) {
        0 => true,
        n => jeu != 0 && (finie + n * jeu).saturating_sub(t) <= jeu / 2,
    }
}

/// Une image partie dont le sommeil n'est pas encore connu.
#[derive(Clone, Copy, Debug)]
struct Partie {
    /// Quand le jeu a été prêt, quand il est parti, et le départ de l'image d'avant.
    prete: u64,
    depart: u64,
    avant: Option<u64>,
}

/// Ce qui s'est passé depuis la dernière fois qu'on l'a demandé ([`Avance::seconde`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Bilan {
    images: u32,
    /// Celles que le pilote a retenues ; celles parties avant leur place, et de combien en tout.
    retenues: u32,
    avancees: u32,
    pris_us: u64,
    /// La somme du compte à chaque image, et le plus haut.
    compte_us: u64,
    plus_haut_us: u32,
}

#[derive(Debug)]
pub(super) struct Avance {
    borne: u32,
    partie: Option<Partie>,
    /// Le dernier départ.
    depart: Option<u64>,
    /// D'un départ à la place de l'image suivante, la dernière fois que le pilote l'a retenue ; combien de fois de suite à
    /// peu près la même ; et les images parties depuis sans être retenues.
    ecart: u32,
    retenues: u32,
    libres: u32,
    /// L'avance demandée pour chaque image.
    pas: u32,
    /// Ce que l'avance coûte au plus en ce moment : tout ce qui est pris, moins ce que le pilote a repris au moins.
    compte: u32,
    /// Les images qu'il reste à laisser à leur place.
    repos: u32,
    bilan: Bilan,
}

/// Ce qui reste d'un compte une image plus tard.
fn apres_reprise(compte: u32) -> u32 {
    compte - (compte * REPRISE / 100).min(REPRISE_US)
}

impl Avance {
    const fn neuve(borne: u32) -> Self {
        let bilan = Bilan { images: 0, retenues: 0, avancees: 0, pris_us: 0, compte_us: 0, plus_haut_us: 0 };
        Self { borne, partie: None, depart: None, ecart: 0, retenues: 0, libres: 0, pas: 0, compte: 0, repos: 0, bilan }
    }

    /// Le sommeil de la dernière image partie a fini à `place`.
    fn place(&mut self, place: u64) {
        let Some(p) = self.partie.take() else { return };
        let ecart = p.avant.map(|avant| place.saturating_sub(avant).min(TROU_US) as u32);
        let retenue = ecart.filter(|_| place >= p.prete + RETENU_US);
        match (retenue, ecart) {
            (Some(e), _) => {
                let suivie = self.retenues != 0 && e.abs_diff(self.ecart) <= SAUT_US;
                self.retenues = if suivie { self.retenues.saturating_add(1) } else { 1 };
                (self.ecart, self.libres) = (e, 0);
            }
            (None, Some(_)) if self.libres < LIBRES => self.libres += 1,
            _ => self.retenues = 0,
        }
        let pris = place.saturating_sub(p.depart).min(TROU_US) as u32;
        self.compte = apres_reprise(self.compte) + pris;
        let b = &mut self.bilan;
        b.images += 1;
        b.retenues += u32::from(retenue.is_some());
        b.avancees += u32::from(pris != 0);
        b.pris_us += u64::from(pris);
        b.compte_us += u64::from(self.compte);
        b.plus_haut_us = b.plus_haut_us.max(self.compte);
    }

    /// L'heure à laquelle l'image suivante part, même si le pilote la retient encore ; `None` : elle attend sa place.
    /// Celle de l'image d'avant est connue ([`Self::place`]).
    fn limite(&self) -> Option<u64> {
        if self.repos != 0 || self.retenues < ASSEZ {
            return None;
        }
        let libre = self.borne.saturating_sub(MARGE_US).saturating_sub(apres_reprise(self.compte));
        let avance = self.pas.min(libre);
        (avance != 0).then_some(self.depart? + u64::from(self.ecart.saturating_sub(avance)))
    }

    /// L'image prête à `prete` est partie à `depart`.
    pub(super) fn partir(&mut self, prete: u64, depart: u64) {
        let avant = self.depart.replace(depart).filter(|&a| depart.saturating_sub(a) <= TROU_US);
        self.repos = self.repos.saturating_sub(1);
        self.partie = Some(Partie { prete, depart, avant });
    }

    /// Une fois par seconde, avec le vide de la carte mesuré dans les images (µs par image, la porte ôtée ; `None` : pas de
    /// mesure) : change la demande, et rend ce qui s'est passé depuis la dernière fois.
    fn seconde(&mut self, vide_us: Option<u32>) -> Bilan {
        let bilan = std::mem::take(&mut self.bilan);
        if bilan.images != 0 && bilan.retenues * 2 < bilan.images {
            // Le jeu part dès qu'il est prêt : le processeur est le mur, il n'y a rien à avancer.
            self.pas = 0;
        } else if bilan.images != 0
            && let Some(vide) = vide_us
        {
            if vide > VIDE_HAUT_US && self.compte < self.borne.saturating_sub(MARGE_US) / 10 * 9 {
                self.pas = (self.pas + MARCHE_US).min(PAS_US);
            } else if vide < VIDE_BAS_US {
                self.pas = self.pas.saturating_sub(MARCHE_US);
            }
        }
        bilan
    }

    /// Tout repart de zéro : l'image suivante attend sa place, et la demande remontera doucement. Le compte reste, le pilote
    /// reprend ce qu'il n'a pas repris.
    fn zero(&mut self) {
        (self.pas, self.retenues, self.repos) = (0, 0, REPOS);
    }
}

/// Ce qu'on sait au début d'un tour de jeu.
#[derive(Clone, Copy, Debug)]
pub(super) struct Debut {
    /// Quand le jeu a été prêt, et quand le dernier sommeil du pilote a fini.
    pub(super) prete: u64,
    pub(super) place: u64,
    /// L'avance peut servir en ce moment ; et la fenêtre du banc est allumée.
    pub(super) permis: bool,
    pub(super) fenetre: bool,
    /// L'état de Reflex et de la génération d'images : quand il change, tout repart de zéro.
    pub(super) vu: (u8, bool),
    /// Ce que la porte de la cadence régulière prend à la carte, par image : ce vide-là n'est pas à remplir.
    pub(super) porte: u32,
}

pub(super) struct Conduite {
    pub(super) avance: Avance,
    vu: Option<(u8, bool)>,
    absent: u32,
    derniere: u64,
    /// Depuis la dernière ligne du journal.
    somme: Bilan,
    vide: (u64, u32),
    mesures: u32,
    zeros: u32,
    /// Les images laissées à leur place parce que la carte avait déjà de quoi faire.
    refus: u32,
}

impl Conduite {
    pub(super) const fn neuve(borne: u32) -> Self {
        let avance = Avance::neuve(borne);
        Self { somme: avance.bilan, avance, vu: None, absent: 0, derniere: 0, vide: (0, 0), mesures: 0, zeros: 0, refus: 0 }
    }

    /// Un tour commence : l'heure à laquelle il part au plus tard, ou rien s'il attend sa place. `mesure` rend le vide
    /// (µs) et les images du rapport du pilote depuis la dernière fois ; `devant` dit si la carte manquera bientôt de
    /// travail à une heure ([`place_devant`]). La phrase du journal, s'il y en a une.
    pub(super) fn tour(
        &mut self,
        d: Debut,
        mesure: impl FnOnce() -> (u64, u32),
        devant: impl FnOnce(u64) -> bool,
    ) -> (Option<u64>, Option<String>) {
        self.avance.place(d.place);
        self.absent = if d.permis { 0 } else { self.absent.saturating_add(1) };
        if self.vu.replace(d.vu).is_some_and(|avant| avant != d.vu) || self.absent == ABSENT {
            self.avance.zero();
            self.zeros += 1;
        }
        let mut phrase = None;
        if d.prete >= self.derniere + 1_000_000 {
            self.derniere = d.prete;
            phrase = self.seconde(d.permis && d.fenetre, mesure(), d.porte);
        }
        // Une heure déjà passée ne dit rien : le jeu est en retard, le pilote décide.
        let limite = self.avance.limite().filter(|&l| d.permis && d.fenetre && l > d.prete);
        let retenue = limite.is_some_and(|l| !devant(l));
        self.refus += u32::from(retenue);
        (limite.filter(|_| !retenue), phrase)
    }

    /// Une seconde de plus : `vide` µs de carte à vide dans `vues` images, dont `porte` chacune à la porte.
    fn seconde(&mut self, sert: bool, (vide, vues): (u64, u32), porte: u32) -> Option<String> {
        let net = vide.saturating_sub(u64::from(porte) * u64::from(vues));
        // Tant qu'elle ne sert pas, la demande ne monte pas : elle grandirait sans rien changer au vide.
        let par_image = net.checked_div(u64::from(vues)).filter(|_| sert);
        let b = self.avance.seconde(par_image.map(|us| us.min(u64::from(u32::MAX)) as u32));
        let s = &mut self.somme;
        s.images += b.images;
        s.retenues += b.retenues;
        s.avancees += b.avancees;
        s.pris_us += b.pris_us;
        s.compte_us += b.compte_us;
        s.plus_haut_us = s.plus_haut_us.max(b.plus_haut_us);
        self.vide = (self.vide.0 + net, self.vide.1 + vues);
        self.mesures += 1;
        (self.mesures == LIGNE).then(|| {
            let phrase = self.phrase();
            (self.somme, self.vide, self.mesures, self.zeros, self.refus) = (Bilan::default(), (0, 0), 0, 0, 0);
            phrase
        })
    }

    fn phrase(&self) -> String {
        let s = &self.somme;
        let images = f64::from(s.images.max(1));
        let ms = |us: u64, n: f64| us as f64 / 1e3 / n;
        let vide = match self.vide {
            (_, 0) => "vide de la carte non mesuré (il faut LARP_HNH_LATENCE=1), donc aucune avance".to_owned(),
            (us, vues) => format!("vide de la carte dans l'image, porte ôtée, {:.2} ms", ms(us, f64::from(vues))),
        };
        format!(
            "sur {} images, {:.0} % retenues par le pilote, {:.0} % parties avant leur place, de {:.2} ms ; retard ajouté au \
             plus {:.1} ms en moyenne, {:.1} au pire (borne {:.0}) ; {vide} ; demande {:.1} ms par image ; {} laissées, la \
             carte avait de quoi faire ; {} retours à zéro",
            s.images,
            100.0 * f64::from(s.retenues) / images,
            100.0 * f64::from(s.avancees) / images,
            ms(s.pris_us, f64::from(s.avancees.max(1))),
            ms(s.compte_us, images),
            f64::from(s.plus_haut_us) / 1e3,
            f64::from(self.avance.borne) / 1e3,
            f64::from(self.avance.pas) / 1e3,
            self.refus,
            self.zeros,
        )
    }
}

/// Attend que le sommeil confié finisse (`en_vol` devient faux), au plus tard à `limite`. `dormir` rend la main dès que ce
/// sommeil finit, ou après la durée.
pub(super) fn attendre(
    limite: u64,
    maintenant: impl Fn() -> u64,
    en_vol: impl Fn() -> bool,
    dormir: impl Fn(Duration),
) {
    loop {
        let reste = limite.saturating_sub(maintenant());
        if reste == 0 || !en_vol() {
            return;
        } else if reste > APPROCHE_US {
            dormir(Duration::from_micros(reste - APPROCHE_US));
        } else if reste > EVEILLE_US {
            std::thread::sleep(Duration::from_micros(200));
        } else {
            std::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests;
