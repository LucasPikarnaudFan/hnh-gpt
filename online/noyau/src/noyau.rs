// SPDX-License-Identifier: GPL-3.0-or-later
//! L'hote relaie et verifie ; l'invite propose. La place d'un joueur vient toujours de la liaison, jamais d'un message, et ne change pas de toute la
//! partie. Etre l'hote est un role (`chef`) : la place 0 a l'ouverture, une autre si l'hote s'en va. Chacun sait tout ce qu'il faut pour le reprendre.
//! Rien de ce qui passe entre deux invites n'attend une image du jeu de l'hote : ce fil tourne tout seul, jeu fige ou non.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::horloge::{Horloge, PING_VALIDE_MS, Seau};
use crate::lissage::{Echantillon, IMPULSIONS, Tampon};
use crate::message::{self, Element};
use crate::monde::{BUDGET, BUDGET_MIN, Copies, Foule, Ligne, MAITRE_D_AVANT_MS, Maitres, Oeil, Suivi, distance, maitre_de};
use crate::partage::{self, Cadences, Connue, Proprietaires, Proprio};
use crate::sieges::{Mot, Table};
use crate::{
    Canal, DEGAT_FOULE, DETRUIT, EN_MISSION, EV_ARRIVEE, EV_COUP, EV_DEGATS, EV_DEPART, EV_DESCENDRE, EV_HEURE, EV_MESSAGE, EV_METEO, EV_MISSION,
    EV_MONTER, EV_RECHERCHE, EV_TIR, Envoi, FAMILLE_BLESSURE, FAMILLE_PRISE, FAMILLE_CAPACITE, FAMILLE_COUP, FAMILLE_DEGAT, FAMILLE_GESTE, FAMILLE_HOTE, GENRE_COUP,
    HnhBudget, HnhEtat, HnhEvenement, HnhMonde, HnhVehicule, JOUEURS, Juge, MAITRES_INCONNUS, MONDE_LIRE, MONDE_MAX, Refus, TOUS, VEHICULES, regles,
};

/// Un etat (moi, la voiture que je conduis) part des que le jeu l'a pose, 40 fois par seconde au plus. Le jeu en pose 25 a 30.
const ENTRE_ETATS_MS: u64 = 25;
/// Un vehicule que personne ne conduit et qui ne bouge pas : 5 fois par seconde.
const REPOS_MS: u64 = 200;
/// Son proprietaire n'en dit plus rien : l'hote redit sa derniere place. Un invite redit une voiture garee toutes les 700 ms (`POSE_MS`), et une
/// nouvelle peut se perdre.
const REPOS_MUET_MS: u64 = 1500;
/// Le jeu de l'hote n'a rien lu depuis ce temps : il est en pause, il charge ou il est fige. Le reseau juge les sieges a sa place.
const JEU_MUET_MS: u64 = 400;
/// Le budget d'un PC et la foule qu'il montre se disent quand ils changent, une fois par seconde au plus.
const PARTAGE_MS: u64 = 1000;
/// L'hote groupe ce qu'il relaie, chacun groupe ses evenements : 67 messages par seconde au plus, l'autre en accepte 120.
const GROUPE_MS: u64 = 15;
/// Quand la ligne prend du retard, envoyer autant ne fait qu'allonger la file. On ne garde que cette part du débit d'avant : la foule et les
/// redites se taisent d'abord. Si cela ne suffit pas, seul le plus neuf de chaque joueur part, au pire à ces rythmes, les mêmes pour tous,
/// proches ou lointains : peu de nouvelles fraîches se montrent bien ; soixante vieilles de deux secondes figent tout le monde.
const PART_AU_FREIN: [f64; 4] = [1.0, 0.66, 0.28, 0.14];
const INSUFFISANT: f64 = 0.7;
const RYTHMES_MS: [u64; 4] = [GROUPE_MS, 50, 120, 250];
/// Rien n'a bougé depuis la dernière fois : un joueur, une voiture avec son conducteur, une voiture vide. Le premier mouvement part tout de suite.
const POSE_MS: [u64; 3] = [100, 200, 700];
/// L'attente en trop qui fait passer au rythme suivant, puis celle où la file est considérée vide.
const FILE_MS: [f64; 3] = [120.0, 250.0, 900.0];
const FILE_VIDE_MS: f64 = 90.0;
/// Le silence complet d'un autre joueur, qui parle d'ordinaire trente fois par seconde.
const MUET_MS: u64 = 1000;
const PARDON_MS: u64 = 10_000;
/// La file vide depuis ce temps, on reprend d'un cran. Si elle revient dans la minute, on attend deux fois plus, jusqu'au second.
const TENIR_MS: (u64, u64) = (2_000, 30_000);
/// Ce que l'hôte relaie a pu attendre sur sa ligne : l'invité l'accepte jusque-là, et le montre en retard.
const RELAIS_MAX_MS: f64 = 4000.0;
/// Le pire que le menu pose pour un joueur (hnh_online_combat.hpp) : un tir montre toutes les 90 ms, 11 par seconde ; une perte de vie par
/// image et par victime, 180 par seconde si trois joueurs brulent ; un siege, une mort. Soit 192. Une fusillade a la mitraillette : 30.
const EVENEMENTS_SECONDE: f64 = 200.0;
const EVENEMENTS_COUP: f64 = 400.0;
/// L'hote accepte d'un invite ce qui s'est accumule pendant une coupure de tant de secondes : rien de juste n'est jamais refuse a l'arrivee.
const RATTRAPAGE_S: f64 = 5.0;
/// Un jeu en pause ou en chargement ne lit plus rien, parfois des minutes. File pleine : les vieux tirs et les vieux coups s'en vont ;
/// les sieges, la meteo, les arrivees, les messages restent.
const FILE_MAX: usize = 8192;
/// Une demande de siege fait repondre le jeu de l'hote ; en boucle, elle mangerait tous ses messages. Le menu en fait quatre par seconde au
/// plus ; d'un coup : ce que cinq secondes de coupure accumulent.
const DEMANDES_COUP: f64 = 20.0;
const DEMANDES_SECONDE: f64 = 5.0;
const ATTENTE_MAX: usize = 256;
/// L'hote a change : chacun a ce temps pour se relier au neuf avec sa place, son siege et sa voiture. Ensuite il est parti.
const ATTENDRE_MS: u64 = 10_000;
/// L'hote s'est tu : ce que j'ai dit depuis, ou juste avant, n'est peut-etre arrive chez personne. Le suivant l'entend de nouveau.
const EN_ROUTE_MS: u64 = 500;
const DITS_GARDES: usize = 1024;
/// Le neuf redit ce qu'il sait a chacun. Pendant ce temps, ce que j'en savais deja ne revient pas a mon jeu.
const REDITES_MS: u64 = 2000;
/// Et chacun lui redit ou il a laisse ses voitures vides : trois fois, un datagramme peut se perdre.
const REDIRE_MIENNES_MS: [u64; 3] = [50, 300, 600];
/// Chez un invite, la seule liaison qui serve : celle de l'hote, quelle que soit sa place.
const MOYEU: usize = 0;
/// Degats qu'un joueur peut infliger : d'un coup, puis par seconde (1000 : toute la sante).
const DEGATS_COUP: f64 = 2000.0;
const DEGATS_SECONDE: f64 = 1000.0;
/// Le jeu de la victime est plus strict (15 m et 531 m, retard compris) : ici, seul l'impossible est arrete.
const PORTEE_COUP_M: f32 = 30.0;
const PORTEE_TIR_M: f32 = 600.0;
/// Avec un juge : la voiture est la ou est son conducteur, a un retard pres. Vide, elle est pres de lui ou de sa derniere place connue.
const VOITURE_M: f32 = 150.0;
/// Ce que ma version sait faire, dit a l'autre des le debut : `numero`, et dans `a` le bit 0, le monde partage ; le bit 1 (1.16.1), une foule
/// de 96 par joueur, et montrer sans nouvelle ce qui ne bouge pas.
const HC: u32 = FAMILLE_CAPACITE << 16 | 1;
const SAIT_LE_MONDE: u64 = 1;
const SAIT_LA_GRANDE_FOULE: u64 = 2;
/// Une voiture de la foule n'est prise qu'une fois : le premier message arrive chez l'hote gagne. Un numero ne ressert pas avant une minute.
const PRISE_MS: u64 = 30_000;
const PRISES_GARDEES: usize = 64;
/// L'hote refait le tour des maitres a ce rythme. Un datagramme se perd : un changement se dit trois fois de suite, puis chaque seconde.
const MAITRES_MS: u64 = 200;
const REDIRE_MAITRES_MS: (u64, u64) = (100, 1000);
/// Sans nouvelle des maitres depuis ce temps, chacun reprend sa propre foule.
const MAITRES_VALIDES_MS: u64 = 3500;
/// Un jeu muet depuis ce temps ne mene plus personne ; plus court, c'est un accroc, et son dernier etat suffit.
const SANS_ETAT_MS: f64 = 2000.0;
/// `a_envoyer` tourne toutes les 5 ms ; un trou pareil, c'est ce PC qui s'est arrete.
const ARRET_MS: u64 = 500;
/// Une ligne bouchee depuis ce temps ne porte plus de foule : ce joueur reprend la sienne.
const BOUCHEE_MS: u64 = 3000;
/// Les coups sur la foule d'un autre : une rafale de mitraillette, une voiture dans la foule. D'un coup, puis par seconde.
const COUPS: (f64, f64) = (40.0, 20.0);
const FORCES: (f64, f64) = (10_000.0, 5_000.0);
/// Les passants d'un maitre qui blessent les autres joueurs : une fusillade entiere, puis deux vies pleines par seconde.
const BLESSURES: (f64, f64) = (40.0, 20.0);
const PERTES: (f64, f64) = (4_000.0, 2_000.0);
/// Les gestes d'un joueur, et les pieces cassees des voitures : un tonneau en casse une vingtaine, et toutes se redisent a qui arrive.
const GESTES: (f64, f64) = (30.0, 15.0);
const CASSES: (f64, f64) = (200.0, 40.0);
/// Dans la police : cinq etoiles au plus.
const ETOILES_MAX: u32 = 5;

/// Ce que chaque famille a le droit de faire : combien de fois, et pour quelle force en tout.
struct Comptes {
    coups: (Seau, Seau),
    blessures: (Seau, Seau),
    gestes: Seau,
    casses: Seau,
}

impl Comptes {
    /// `retard_s` : ce qui a pu s'accumuler pendant une coupure ; `marge` : le meme compte, tenu par l'autre bout, ne refuse rien de juste.
    fn new(retard_s: f64, marge: f64, maintenant: u64) -> Self {
        let seau = |(coup, seconde): (f64, f64)| Seau::new(coup + seconde * retard_s, seconde * marge, maintenant);
        Self { coups: (seau(COUPS), seau(FORCES)), blessures: (seau(BLESSURES), seau(PERTES)), gestes: seau(GESTES), casses: seau(CASSES) }
    }
    fn prendre(&mut self, e: &HnhEvenement, maintenant: u64) -> Result<(), Refus> {
        let (nombre, forces) = match famille(e) {
            FAMILLE_COUP => (&mut self.coups.0, Some(&mut self.coups.1)),
            FAMILLE_BLESSURE => (&mut self.blessures.0, Some(&mut self.blessures.1)),
            FAMILLE_GESTE => (&mut self.gestes, None),
            FAMILLE_DEGAT => (&mut self.casses, None),
            _ => return Ok(()),
        };
        if !nombre.prendre(maintenant) {
            return Err(Refus::TROP_SOUVENT);
        }
        let force = f64::from(e.force);
        if forces.is_some_and(|f| f.prendre_au_plus(force, maintenant) < force) { Err(Refus::TROP_DE_DEGATS) } else { Ok(()) }
    }
}

struct Liaison {
    active: bool,
    /// L'hote vient de changer, et cette liaison n'est pas encore ouverte. Ce qui ne doit pas se perdre attend ici.
    suspendue: bool,
    horloge: Horloge,
    seau_rapide: Seau,
    seau_sur: Seau,
    seau_evenements: Seau,
    degats: Seau,
    demandes: Seau,
    comptes: Comptes,
    /// Sa version connait les elements du monde partage. Rien de neuf ne part vers qui ne l'a pas dit : il refuserait tout le message.
    sait: bool,
    /// Il a la 1.16.1 (`SAIT_LA_GRANDE_FOULE`).
    grande: bool,
    suivi: Suivi,
    /// Le dernier etat dit de chaque joueur et de chaque voiture, et quand.
    dits: BTreeMap<(u8, u32), (u64, Element)>,
    /// Octets par seconde quand la ligne ne freine pas : les joueurs et leurs voitures, puis tout.
    flux: (f64, f64),
    /// Depuis quand sa ligne est au rythme le plus lent.
    bouchee: Option<u64>,
    ordre_rapide: u32,
    ordre_sur: u32,
    recu_sur: u32,
    rapide: Vec<Element>,
    /// Les etats du dernier paquet, redits une fois dans le suivant si la ligne perd : une perte isolee ne se voit pas.
    redites: Vec<Element>,
    sur: Vec<Element>,
    prochain_rapide: u64,
    prochain_sur: u64,
    /// Quel rythme de `RYTHMES_MS`, depuis quand la file est vide, combien de temps le tenir, et la dernière reprise.
    frein: usize,
    frein_a: u64,
    tenir: u64,
    reprise: Option<u64>,
    /// La derniere fois qu'il a dit quelque chose, le frein a cet instant, et le dernier silence pardonne.
    entendu: u64,
    frein_entendu: usize,
    pardonne: Option<u64>,
}

impl Liaison {
    fn new(active: bool, maintenant: u64) -> Self {
        Self {
            active,
            suspendue: false,
            horloge: Horloge::default(),
            seau_rapide: Seau::new(400.0, 300.0, maintenant),
            seau_sur: Seau::new(480.0, 120.0, maintenant),
            seau_evenements: Seau::new(EVENEMENTS_COUP + EVENEMENTS_SECONDE * RATTRAPAGE_S, EVENEMENTS_SECONDE * 1.1, maintenant),
            degats: Seau::new(DEGATS_COUP, DEGATS_SECONDE, maintenant),
            demandes: Seau::new(DEMANDES_COUP, DEMANDES_SECONDE, maintenant),
            comptes: Comptes::new(RATTRAPAGE_S, 1.1, maintenant),
            sait: false,
            grande: false,
            suivi: Suivi::default(),
            dits: BTreeMap::new(),
            flux: (0.0, 0.0),
            bouchee: None,
            ordre_rapide: 0,
            ordre_sur: 0,
            recu_sur: 0,
            rapide: Vec::new(),
            redites: Vec::new(),
            sur: Vec::new(),
            prochain_rapide: 0,
            prochain_sur: 0,
            frein: 0,
            frein_a: maintenant,
            tenir: TENIR_MS.0,
            reprise: None,
            entendu: maintenant,
            frein_entendu: 0,
            pardonne: None,
        }
    }
    /// L'autre etait deja de la partie, la liaison est a refaire. Il partage le monde comme avant : son accueil le confirmera.
    fn suspendue(maintenant: u64) -> Self {
        Self { suspendue: true, sait: true, grande: true, ..Self::new(true, maintenant) }
    }
    /// Plus un mot de lui, meme en retard, puis il reparle : son PC, le notre ou toute la ligne s'est arrete. Ce n'est pas une file, ou ses
    /// messages continueraient d'arriver : reprendre comme avant, sans remonter cran par cran. Pas plus d'une fois en dix secondes.
    fn entendre(&mut self, maintenant: u64) {
        let muet = maintenant.saturating_sub(self.entendu) >= MUET_MS;
        if muet && self.pardonne.is_none_or(|p| maintenant >= p + PARDON_MS) {
            self.pardonne = Some(maintenant);
            self.horloge.oublier_le_silence(maintenant);
            self.suivi.pardonner();
            (self.frein, self.frein_a, self.bouchee) = (self.frein.min(self.frein_entendu), maintenant, None);
        }
        (self.entendu, self.frein_entendu) = (maintenant, self.frein);
    }
    fn poser(&mut self, e: Element) {
        if self.active && (self.sait || !e.est_neuf()) {
            // Un tir ou un geste ne se montre pas cinq secondes plus tard.
            if self.suspendue && matches!(&e, Element::Evenement(e) if passager(e)) { return; }
            match e.canal() {
                Canal::Sur => self.sur.push(e),
                Canal::Rapide if self.rapide.len() < ATTENTE_MAX && !self.suspendue => self.rapide.push(e),
                Canal::Rapide => {}
            }
        }
    }
    /// Le rythme suit ce que nos envois attendent vraiment. Il baisse tout de suite, et ne remonte que la file vide.
    fn regler(&mut self, maintenant: u64) {
        let (attente, derniere) = self.horloge.attentes(maintenant);
        // Un seul long retard ralentit déjà d'un cran, le temps d'être sûr que ce n'est pas une perte ; deux de suite, ce n'est plus un hasard.
        // À 200 ms d'aller-retour, une mesure perdue faisait freiner l'hôte deux secondes : la rue maigrissait puis revenait.
        let seul = FILE_MS[1].max(self.horloge.savoir_ms());
        let voulu = FILE_MS.iter().filter(|seuil| attente > **seuil).count().max(usize::from(derniere > seul));
        if self.frein == 0 { self.suivi.ceder(attente, maintenant); }
        if voulu > self.frein {
            let rechute = self.reprise.is_some_and(|a| maintenant.saturating_sub(a) < 2 * TENIR_MS.1);
            self.tenir = if rechute { (self.tenir * 2).min(TENIR_MS.1) } else { TENIR_MS.0 };
            // Le deuxieme cran ne suffisait pas : cette ligne porte bien moins que la part gardee du debit d'avant.
            if self.frein == 2 { self.flux.1 = (self.flux.1 * INSUFFISANT).max(self.flux.0); }
            (self.frein, self.frein_a, self.reprise) = (voulu, maintenant, None);
        } else if attente > FILE_VIDE_MS {
            self.frein_a = maintenant;
        } else if self.frein > 0 && maintenant.saturating_sub(self.frein_a) >= self.tenir {
            (self.frein, self.frein_a, self.reprise) = (self.frein - 1, maintenant, Some(maintenant));
        }
        self.bouchee = if self.frein + 1 == RYTHMES_MS.len() { self.bouchee.or(Some(maintenant)) } else { None };
    }
}

impl Liaison {
    /// Le temps entre deux groupes d'etats.
    fn rythme(&self) -> u64 {
        if self.frein == 0 {
            return GROUPE_MS;
        }
        let (joueurs, tout) = self.flux;
        let foule = if self.suivi.actif() { self.pour_la_foule() } else { 0.0 };
        let reste = tout * PART_AU_FREIN[self.frein] - foule;
        if reste >= joueurs { GROUPE_MS } else { (33.0 * joueurs / reste.max(1.0)).min(RYTHMES_MS[self.frein] as f64) as u64 }
    }

    /// Sous un frein, la foule n'a que ce que les joueurs laissent, en octets par seconde.
    fn pour_la_foule(&self) -> f64 {
        let (joueurs, tout) = self.flux;
        (tout * PART_AU_FREIN[self.frein] - joueurs).clamp(BUDGET_MIN[self.frein], BUDGET[self.frein])
    }

    fn compter(&mut self, joueurs: usize, tout: usize, ecoule: f64) {
        if self.frein == 0 {
            let garde = (-ecoule / 1000.0).exp();
            self.flux = (self.flux.0 * garde + joueurs as f64, self.flux.1 * garde + tout as f64);
        }
    }

    /// Ce qui n'a pas bouge depuis qu'on l'a dit attend son tour. Rien d'autre : proche ou loin, chaque joueur et sa voiture se disent au meme
    /// rythme a tout le monde. C'est la foule qui cede.
    fn trier(&mut self, elements: Vec<Element>, table: &Table, maintenant: u64) -> Vec<Element> {
        let (grande, dits) = (self.grande, &mut self.dits);
        let passe = |e: &Element| {
            let (cle, pose) = match e {
                Element::MonEtat { .. } => ((0, 0), POSE_MS[0]),
                Element::Etat { place, .. } => ((1, u32::from(*place)), POSE_MS[0]),
                Element::Vehicule { vehicule: v, .. } => ((2, v.numero), POSE_MS[if table.conducteur(v.numero).is_some() { 1 } else { 2 }]),
                _ => return true,
            };
            if let Some((quand, avant)) = dits.get(&cle) && maintenant.saturating_sub(*quand) < pose && grande && rien_de_neuf(avant, e) {
                return false;
            }
            dits.insert(cle, (maintenant, *e));
            true
        };
        elements.into_iter().filter(passe).collect()
    }
}

/// Deux etats qui se montrent pareil, d'une chose posee : l'autre bout n'a rien a en apprendre.
fn rien_de_neuf(avant: &Element, e: &Element) -> bool {
    let pres = |a: &[f32], b: &[f32], ecart: f32| a.iter().zip(b).all(|(x, y)| (x - y).abs() < ecart);
    match (avant, e) {
        (Element::MonEtat { etat: a, .. }, Element::MonEtat { etat: b, .. }) => meme_joueur(a, b),
        (Element::Etat { etat: a, generation: g, .. }, Element::Etat { etat: b, generation: h, .. }) => g == h && meme_joueur(a, b),
        (Element::Vehicule { vehicule: a, epoque: g, .. }, Element::Vehicule { vehicule: b, epoque: h, .. }) => {
            g == h && a.immobile() && b.immobile() && pres(&a.pos, &b.pos, 0.01) && pres(&a.orientation, &b.orientation, 0.001)
                && pres(&[a.volant, a.gaz, a.frein], &[b.volant, b.gaz, b.frein], 0.02)
                && (a.modele, a.moteur, a.caisse, a.drapeaux, a.fait_foi) == (b.modele, b.moteur, b.caisse, b.drapeaux, b.fait_foi)
        }
        _ => false,
    }
}

fn meme_joueur(a: &HnhEtat, b: &HnhEtat) -> bool {
    a.immobile() && b.immobile() && b.drapeaux & IMPULSIONS == 0 && distance(a.pos, b.pos) < 0.01 && distance(a.vise, b.vise) < 0.05
        && ((a.cap - b.cap + 540.0).rem_euclid(360.0) - 180.0).abs() < 0.5
        && (a.drapeaux, a.modele, a.arme, a.sante, a.armure, a.vehicule, a.siege) == (b.drapeaux, b.modele, b.arme, b.sante, b.armure, b.vehicule, b.siege)
}

/// Un seul état par joueur et par voiture : le dernier posé.
fn plus_neufs(elements: Vec<Element>) -> Vec<Element> {
    let mut vus = BTreeSet::new();
    let mut gardes: Vec<Element> = elements
        .into_iter()
        .rev()
        .filter(|e| match e {
            Element::MonEtat { .. } => vus.insert((0, 0)),
            Element::Etat { place, .. } => vus.insert((1, u32::from(*place))),
            Element::Vehicule { vehicule, .. } => vus.insert((2, vehicule.numero)),
            Element::Pings(_) => vus.insert((3, 0)),
            Element::Maitres(_) => vus.insert((4, 0)),
            _ => true,
        })
        .collect();
    gardes.reverse();
    gardes
}

/// Un vehicule partage, tel qu'on le connait ici.
struct Fiche {
    tampon: Tampon<HnhVehicule>,
    dernier: HnhVehicule,
    auteur: u32,
    ordre_auteur: u32,
    /// Qui en décidait juste avant, et jusqu'à quand : ce qu'il a cassé était déjà en route.
    avant: Option<(u32, u64)>,
    /// Ce qui est casse, pour le redire a qui arrive. Chacun le retient.
    casses: Vec<HnhEvenement>,
    /// La derniere fois que son proprietaire lui-meme l'a decrite.
    dite: u64,
    maj: u64,
    prochain_repos: u64,
}

impl Fiche {
    fn neuve(v: HnhVehicule, maintenant: u64) -> Self {
        Self { tampon: Tampon::new(), dernier: v, auteur: TOUS, ordre_auteur: 0, avant: None, casses: Vec::new(), dite: maintenant, maj: maintenant, prochain_repos: maintenant + REPOS_MS }
    }
}

/// Ce que le jeu d'ici vient de decrire, et l'instant ou il l'a vu, a notre horloge.
struct Mien<T> {
    valeur: T,
    vu: u64,
    neuf: bool,
    prochain: u64,
}

pub struct Noyau {
    hote: bool,
    /// La place de l'hote du moment.
    chef: u32,
    place: Option<u32>,
    /// Hote depuis peu : ceux qui etaient deja la et ne se sont pas encore relies, et jusqu'a quand les attendre.
    attendus: [Option<u64>; JOUEURS],
    /// Invite : l'hote a change, et le neuf ne m'a pas encore accueilli. Puis jusqu'a quand il me redit ce que je sais deja.
    en_suite: bool,
    redites: u64,
    /// Ce que mon jeu a dit de durable depuis la derniere nouvelle de l'hote.
    dits: VecDeque<(u64, HnhEvenement)>,
    /// Mes voitures vides, a redire au nouvel hote : combien de fois c'est fait, et quand recommencer.
    miennes: (Vec<HnhVehicule>, usize, u64),
    presents: u32,
    generations: [u8; JOUEURS],
    liaisons: [Liaison; JOUEURS],
    horloge_hote: Horloge,
    joueurs: [Tampon<HnhEtat>; JOUEURS],
    table: Table,
    vehicules: BTreeMap<u32, Fiche>,
    ordre_vehicules: u32,
    mon_etat: Option<Mien<HnhEtat>>,
    ordre_etat: u32,
    miens: BTreeMap<u32, Mien<HnhVehicule>>,
    // Invités uniquement. Le relevé de l'hôte est un datagramme, donc
    // susceptible de se perdre, d'être répété ou d'arriver en retard.
    pings: [u16; JOUEURS],
    liste_pings: Option<(u32, u64)>,
    evenements: VecDeque<HnhEvenement>,
    seau_evenements: Seau,
    comptes: Comptes,
    /// Derniers meteo, heure et mission : l'hote les redit a qui arrive. Chacun les retient, au cas ou il le deviendrait.
    monde: [Option<HnhEvenement>; 3],
    prochains_pings: u64,
    maintenant: u64,
    juge: Option<Box<dyn Juge>>,
    /// Ou le juge a vu chacun.
    crus: [Option<[f32; 3]>; JOUEURS],
    /// Mon jeu sait montrer et decrire un monde partage.
    sait_le_monde: bool,
    /// Hote : le maitre de chacun, le prochain tour, puis combien de fois le redire vite et quand.
    maitres: Maitres,
    prochains_maitres: u64,
    /// Le dernier appel de `a_envoyer`.
    tour: u64,
    /// Les voitures de la foule prises il y a peu (`a` du message), par qui et quand.
    prises: VecDeque<(u64, u32, u64)>,
    redire_maitres: (u32, u64),
    /// Invite : ce que l'hote en a dit, l'ordre du paquet et l'heure de son arrivee.
    maitres_recus: Option<(u16, u32, u64)>,
    /// Invite : la liste d'avant le dernier changement, et quand il l'a appris.
    maitres_d_avant: Option<(u16, u64)>,
    /// La foule de chaque maitre : la mienne, et chez l'hote celles qu'il relaie.
    foules: [Foule; JOUEURS],
    copies: Copies,
    /// Qui decide de chaque voiture : l'hote le tranche, chacun en garde la meme liste.
    proprietaires: Proprietaires,
    /// Hote : une voiture vide reste a son dernier conducteur. Faux : elle revient a l'hote, comme avant la 1.17.
    au_dernier: bool,
    /// Le modele et la place de chaque voiture accordee, tant que personne ne l'a decrite.
    accordees: BTreeMap<u32, (u64, [f32; 3])>,
    /// Hote : la derniere fois que son jeu a lu ses evenements, et si le reseau juge a sa place quand il ne lit plus.
    lu: u64,
    arbitre: bool,
    /// Ce que chaque PC sait montrer. Le mien : ce que mon jeu en dit, ce que les autres en savent, et quand le redire.
    budgets: [HnhBudget; JOUEURS],
    mon_budget: HnhBudget,
    budget_dit: HnhBudget,
    prochain_budget: u64,
    /// La foule que chaque place dit montrer, celle de quel maitre, et quand elle l'a dit. La mienne, pareil.
    montres: [Option<(u32, Vec<u16>, u64)>; JOUEURS],
    ma_montre: Option<Vec<u16>>,
    montre_dite: Option<(u32, Vec<u16>)>,
    prochaine_montre: u64,
    cadences: Cadences,
}

impl Noyau {
    pub fn hote(maintenant_ms: u64) -> Self {
        Self::hote_a(0, maintenant_ms)
    }

    /// Un hote qui n'a rien connu de la partie d'avant, a la place qu'il y avait.
    pub fn hote_a(place: u32, maintenant_ms: u64) -> Self {
        let mut n = Self::new(true, maintenant_ms);
        if (place as usize) < JOUEURS && place != 0 {
            (n.chef, n.place, n.presents) = (place, Some(place), 1 << place);
            n.proprietaires = Proprietaires::chez(place);
            n.maitres = Maitres::reprendre(MAITRES_INCONNUS, place as usize);
        }
        n
    }

    /// L'hote lui donne sa place dans son premier message Sur.
    pub fn invite(maintenant_ms: u64) -> Self {
        Self::new(false, maintenant_ms)
    }

    fn new(hote: bool, maintenant: u64) -> Self {
        Self {
            hote,
            chef: 0,
            place: hote.then_some(0),
            attendus: [None; JOUEURS],
            en_suite: false,
            redites: 0,
            dits: VecDeque::new(),
            miennes: (Vec::new(), 0, 0),
            presents: u32::from(hote),
            generations: [0; JOUEURS],
            liaisons: std::array::from_fn(|i| Liaison::new(!hote && i == MOYEU, maintenant)),
            horloge_hote: Horloge::hote(maintenant),
            joueurs: std::array::from_fn(|_| Tampon::new()),
            table: Table::default(),
            vehicules: BTreeMap::new(),
            ordre_vehicules: 0,
            mon_etat: None,
            ordre_etat: 0,
            miens: BTreeMap::new(),
            pings: [0; JOUEURS],
            liste_pings: None,
            evenements: VecDeque::new(),
            seau_evenements: Seau::new(EVENEMENTS_COUP, EVENEMENTS_SECONDE, maintenant),
            comptes: Comptes::new(0.0, 1.0, maintenant),
            monde: [None; 3],
            prochains_pings: maintenant,
            maintenant,
            juge: None,
            crus: [None; JOUEURS],
            sait_le_monde: true,
            maitres: Maitres::default(),
            prochains_maitres: maintenant,
            tour: 0,
            prises: VecDeque::new(),
            redire_maitres: (0, maintenant),
            maitres_recus: None,
            maitres_d_avant: None,
            foules: std::array::from_fn(|_| Foule::default()),
            copies: Copies::default(),
            proprietaires: Proprietaires::default(),
            au_dernier: true,
            accordees: BTreeMap::new(),
            lu: maintenant,
            arbitre: true,
            budgets: [HnhBudget::default(); JOUEURS],
            mon_budget: HnhBudget::default(),
            budget_dit: HnhBudget::default(),
            prochain_budget: maintenant,
            montres: std::array::from_fn(|_| None),
            ma_montre: None,
            montre_dite: None,
            prochaine_montre: maintenant,
            cadences: Cadences::default(),
        }
    }

    /// Hote : une voiture vide lui revient aussitot, comme avant la 1.17 (`HNH_PROPRIETAIRE=0`).
    pub fn vide_a_l_hote(&mut self) {
        self.au_dernier = false;
    }

    /// Hote : personne ne monte en voiture tant que son jeu ne repond pas, comme avant la 1.17 (`HNH_ARBITRE_SIEGES=0`).
    pub fn sans_arbitre(&mut self) {
        self.arbitre = false;
    }

    /// Mon jeu ne partage pas son monde : il n'est le maitre de personne et n'en suit aucun. L'hote porte quand meme la foule des autres.
    pub fn sans_monde(&mut self) {
        self.sait_le_monde = false;
    }

    /// Hote : ce juge dit ou est chaque invite.
    pub fn juger_par(&mut self, juge: Box<dyn Juge>) {
        self.juge = Some(juge);
    }

    fn horloge(&self) -> &Horloge {
        if self.hote { &self.horloge_hote } else { &self.liaisons[MOYEU].horloge }
    }

    /// L'heure commune, celle de l'hote, a cet instant d'ici.
    pub fn commun(&self, maintenant_ms: u64) -> u32 {
        self.horloge().commun(maintenant_ms).max(0.0) as u32
    }

    fn present(&self, place: u32) -> bool {
        (place as usize) < JOUEURS && self.presents & (1 << place) != 0
    }

    /// Celui qui dit ou est ce vehicule : son conducteur ; vide, le dernier ; parti, l'hote. Toujours quelqu'un, jamais deux.
    fn autorite(&self, numero: u32) -> u32 {
        self.proprietaires.de(numero).place
    }

    fn annoncer(&mut self, e: HnhEvenement) {
        if self.evenements.len() >= FILE_MAX {
            self.evenements.retain(|e| !matches!(e.sorte, EV_COUP | EV_TIR | EV_DEGATS));
        }
        if self.evenements.len() >= FILE_MAX {
            self.evenements.pop_front();
        }
        self.evenements.push_back(e);
    }

    // ---- arrivees et departs

    /// Hote : un invite vient d'etre relie.
    pub fn arrivee(&mut self, place: u32, maintenant_ms: u64) {
        let i = place as usize;
        if !self.hote || place == self.chef || i >= JOUEURS {
            return;
        }
        if self.present(place) {
            self.depart(place, maintenant_ms);
        }
        self.maintenant = self.maintenant.max(maintenant_ms);
        self.generations[i] = self.generations[i].wrapping_add(1);
        self.presents |= 1 << place;
        self.liaisons[i] = Liaison::new(true, maintenant_ms);
        self.joueurs[i] = Tampon::new();
        self.crus[i] = None;
        self.table.lever(place);
        self.maitres.arrivee(i);
        self.accueillir(place, false);
        self.redire_le_monde(place);
        self.dire_presents(place);
        self.annoncer(mouvement(EV_ARRIVEE, place));
    }

    /// Hote : tout ce qu'il faut savoir pour jouer avec nous, avant le reste.
    fn accueillir(&mut self, place: u32, suite: bool) {
        let accueil = Element::Accueil {
            place: place as u8,
            chef: self.chef as u8,
            suite,
            presents: self.presents as u8,
            generations: self.generations,
            temps: self.commun(self.maintenant),
            assis: self.table.toutes(),
        };
        self.liaisons[place as usize].poser(accueil);
        self.dire_ce_que_je_sais(place);
        let l = &mut self.liaisons[place as usize];
        // Le registre d'abord : aucune pose ne vaut sans lui.
        for (numero, p) in self.proprietaires.toutes() {
            l.poser(Element::Proprietaire { numero: numero as u8, place: p.place as u8, epoque: p.epoque });
        }
        for (p, budget) in self.budgets.into_iter().enumerate().filter(|(_, b)| b.dit()) {
            l.poser(Element::Budget { place: p as u8, budget });
        }
    }

    /// Hote : l'heure, le temps qu'il fait, la mission, et ce qui est casse, au nom de l'hote : celui qui l'avait dit ne conduit peut-etre plus.
    fn redire_le_monde(&mut self, place: u32) {
        let de = self.chef;
        for e in self.monde.into_iter().flatten().chain(self.vehicules.values().flat_map(|f| f.casses.iter().map(move |c| HnhEvenement { de, ..*c }))) {
            self.liaisons[place as usize].poser(Element::Evenement(e));
        }
    }

    // ---- l'hote change, la partie continue

    /// L'hote est parti ou ne repond plus : la partie continue chez moi, telle que je la montre deja. Personne ne change de place, de siege ni de
    /// voiture, et l'heure est la meme. Les autres sont encore la : ils se relient (`retrouver`), ou s'en vont au bout de `ATTENDRE_MS`.
    /// Faux : je n'y etais pas encore entre, il n'y a rien a reprendre.
    pub fn prendre_la_suite(&mut self, maintenant_ms: u64) -> bool {
        let Some(moi) = self.place.filter(|_| !self.hote && self.horloge().connue()) else { return false };
        self.maintenant = self.maintenant.max(maintenant_ms);
        let (maintenant, ancien) = (self.maintenant, self.chef);
        let dits = self.dits_sans_reponse();
        self.maitres = Maitres::reprendre(self.maitres(), moi as usize);
        (self.prochains_maitres, self.redire_maitres) = (maintenant + 2 * MAITRES_MS, (3, maintenant));
        (self.maitres_recus, self.maitres_d_avant) = (None, None);
        self.horloge_hote = Horloge::suite(&self.liaisons[MOYEU].horloge);
        (self.hote, self.chef, self.en_suite) = (true, moi, false);
        let autre = |p: usize| p as u32 != moi && self.presents & (1 << p) != 0;
        self.attendus = std::array::from_fn(|p| autre(p).then_some(maintenant + ATTENDRE_MS));
        self.liaisons = std::array::from_fn(|p| if autre(p) { Liaison::suspendue(maintenant) } else { Liaison::new(false, maintenant) });
        self.repartir_d_ici(moi);
        (self.crus, self.lu, self.prochains_pings) = ([None; JOUEURS], maintenant, maintenant);
        self.budget_dit = HnhBudget::default();
        self.monde.iter_mut().flatten().for_each(|e| e.de = moi);
        // Ce que l'ancien tenait est a moi, sauf la voiture qu'il conduit : elle le reste tant qu'il est la.
        self.proprietaires.fixer();
        let siennes: Vec<u32> = self.proprietaires.toutes().filter(|(n, p)| p.place == ancien && self.table.conducteur(*n) != Some(ancien)).map(|(n, _)| n).collect();
        siennes.into_iter().for_each(|n| self.confier(n, moi));
        // L'hote ne montre que sa propre foule.
        self.copies = Copies::default();
        for e in dits {
            for p in (0..JOUEURS as u32).filter(|p| *p != moi && (e.vers == TOUS || e.vers == *p)) {
                if self.regarde(&e, p) { self.liaisons[p as usize].poser(Element::Evenement(e)); }
            }
        }
        true
    }

    /// Les messages durables qui ont pu se perdre avec l'ancien hote, du plus vieux au plus neuf.
    fn dits_sans_reponse(&mut self) -> Vec<HnhEvenement> {
        self.oublier_les_dits();
        std::mem::take(&mut self.dits).into_iter().map(|d| d.1).collect()
    }
    fn oublier_les_dits(&mut self) {
        let entendu = if self.hote { self.maintenant } else { self.liaisons[MOYEU].entendu };
        while self.dits.len() > DITS_GARDES || self.dits.front().is_some_and(|d| d.0 + EN_ROUTE_MS < entendu) { self.dits.pop_front(); }
    }

    /// Un autre tient la partie, a cette place. Je garde tout ce que je montre et tout ce que je conduis ; seule la liaison est a refaire.
    /// Faux : je n'y etais pas encore entre, ou cette place n'est pas la sienne : il faut repartir de rien.
    pub fn suivre(&mut self, chef: u32, maintenant_ms: u64) -> bool {
        let Some(moi) = self.place.filter(|p| *p != chef && (chef as usize) < JOUEURS && self.horloge().connue()) else { return false };
        self.maintenant = self.maintenant.max(maintenant_ms);
        let maintenant = self.maintenant;
        // Le premier paquet du neuf porte le numero un : il est plus recent que tout ce que l'ancien a numerote.
        self.maitres_recus = if self.hote { Some((self.maitres.mot(), u32::MAX, maintenant)) } else { self.maitres_recus.map(|r| (r.0, u32::MAX, r.2)) };
        let mut l = Liaison { horloge: Horloge::suite(self.horloge()), ..Liaison::suspendue(maintenant) };
        l.sur = self.dits_sans_reponse().into_iter().map(Element::Evenement).collect();
        self.liaisons = std::array::from_fn(|_| Liaison::new(false, maintenant));
        self.liaisons[MOYEU] = l;
        (self.hote, self.chef, self.en_suite) = (false, chef, true);
        (self.attendus, self.juge) = ([None; JOUEURS], None);
        (self.pings, self.liste_pings) = ([0; JOUEURS], None);
        self.repartir_d_ici(moi);
        self.proprietaires.relire();
        self.copies.a_redire();
        true
    }

    /// Des deux cotes : les poses de l'ancien hote etaient numerotees par lui, et chaque foule se redit en entier au neuf.
    fn repartir_d_ici(&mut self, moi: u32) {
        let maintenant = self.maintenant;
        for f in self.vehicules.values_mut() {
            f.tampon.renumeroter();
            (f.auteur, f.ordre_auteur, f.dite, f.maj, f.prochain_repos) = (TOUS, 0, maintenant, maintenant, maintenant + REPOS_MUET_MS);
        }
        for (_, f) in self.foules.iter_mut().enumerate().filter(|(p, _)| *p as u32 != moi) { *f = Foule::default(); }
        self.montre_dite = None;
    }

    /// Hote : un joueur de la partie d'avant est relie. Il garde tout, et les autres ne le voient ni partir ni arriver. Une poignee de main ratee se
    /// refait : il peut revenir par ici plusieurs fois. Trop tard, il n'est plus la : il arrive.
    pub fn retrouver(&mut self, place: u32, maintenant_ms: u64) {
        let i = place as usize;
        if !self.hote || place == self.chef || !self.present(place) {
            return self.arrivee(place, maintenant_ms);
        }
        self.maintenant = self.maintenant.max(maintenant_ms);
        self.attendus[i] = None;
        let attente = std::mem::take(&mut self.liaisons[i].sur);
        self.liaisons[i] = Liaison { suspendue: false, ..Liaison::suspendue(self.maintenant) };
        self.accueillir(place, true);
        self.redire_le_monde(place);
        // L'accueil dit deja qui est la, qui est assis ou et a qui est chaque voiture.
        let utile = |e: &Element| matches!(e, Element::Montre { .. }) || matches!(e, Element::Evenement(e) if !matches!(e.sorte, EV_MONTER | EV_DESCENDRE));
        self.liaisons[i].sur.extend(attente.into_iter().filter(utile));
    }

    /// Hote : ceux-la sont toujours de la partie. Un attendu qui n'en est plus s'en va tout de suite.
    pub fn attendre(&mut self, places: [bool; JOUEURS], maintenant_ms: u64) {
        for p in (0..JOUEURS).filter(|p| !places[*p]) {
            if self.attendus[p].is_some() { self.depart(p as u32, maintenant_ms); }
        }
    }

    /// Invite : la liaison vers le nouvel hote est ouverte.
    pub fn relier(&mut self, maintenant_ms: u64) {
        self.maintenant = self.maintenant.max(maintenant_ms);
        let l = &mut self.liaisons[MOYEU];
        if !self.hote && l.suspendue {
            (l.suspendue, l.entendu, l.frein_a) = (false, self.maintenant, self.maintenant);
        }
    }

    /// Invite : le nouvel hote me reconnait. Sa table est la bonne, sauf pour mon siege : moi seul sais ou je suis assis.
    fn continuer(&mut self, moi: u32, presents: u8, generations: [u8; JOUEURS], assis: [(u32, i32); JOUEURS]) {
        let (mien, dit) = (self.table.de(moi), assis[moi as usize]);
        let mut table = Table::default();
        assis.into_iter().zip(0_u32..).filter(|(a, p)| a.0 != 0 && *p != moi).for_each(|(a, p)| table.asseoir(p, a.0, a.1));
        // Mon siege a quelqu'un d'autre : l'hote a raison.
        let libre = !table.toutes().contains(&mien);
        if mien.0 != 0 && libre { table.asseoir(moi, mien.0, mien.1); }
        self.table = table;
        self.redites = self.maintenant + REDITES_MS;
        let vides = self.vehicules.iter().filter(|(n, _)| self.autorite(**n) == moi && self.table.conducteur(**n).is_none()).map(|(_, f)| f.dernier).collect();
        self.miennes = (vides, 0, self.maintenant + REDIRE_MIENNES_MS[0]);
        self.vehicules.values_mut().for_each(|f| f.maj = self.maintenant);
        self.dire_ce_que_je_sais(self.chef);
        self.budget_dit = HnhBudget::default();
        if mien != dit {
            let mot = |siege, passagers| Mot { siege, joueur: moi, passagers, reponse: false, accorde: false }.ecrire();
            if dit.0 != 0 {
                // J'en suis descendu, et l'ancien n'a pas eu le temps de le dire.
                self.liaisons[MOYEU].poser(Element::Evenement(HnhEvenement { sorte: EV_DESCENDRE, de: moi, vers: TOUS, numero: dit.0, b: mot(dit.1, 0), ..HnhEvenement::default() }));
            }
            if mien.0 != 0 && libre && let Some((a, pos)) = self.accordees.get(&mien.0).copied() {
                // L'ancien me l'avait accorde, et le neuf ne l'a pas su : je le lui redemande.
                let pos = self.vehicules.get(&mien.0).map_or(pos, |f| f.dernier.pos);
                let passagers = (mien.1 + 1).max(3).cast_unsigned();
                self.liaisons[MOYEU].poser(Element::Evenement(HnhEvenement { sorte: EV_MONTER, de: moi, vers: self.chef, numero: mien.0, a, pos, b: mot(mien.1, passagers), ..HnhEvenement::default() }));
            }
        }
        self.recevoir_presents(presents, generations);
    }

    /// Invite : l'ancien hote n'a peut-etre pas dit a tous ou sont mes voitures vides, et mon jeu ne decrit plus celles qu'il a perdues de vue.
    fn redire_les_miennes(&mut self) {
        if self.maintenant < self.miennes.2 || self.miennes.0.is_empty() { return; }
        let (moi, temps) = (self.place, self.commun(self.maintenant));
        for v in self.miennes.0.clone() {
            let decrite = self.miens.get(&v.numero).is_some_and(|m| m.vu + 1000 > self.maintenant);
            if decrite || Some(self.autorite(v.numero)) != moi || self.table.conducteur(v.numero).is_some() { continue; }
            let v = HnhVehicule { temps_ms: temps, vitesse: [0.0; 3], rotation: [0.0; 3], volant: 0.0, gaz: 0.0, fait_foi: moi.unwrap_or(0), ..v };
            self.ordre_vehicules = self.ordre_vehicules.wrapping_add(1);
            self.dire_la_voiture(TOUS, self.ordre_vehicules, v);
            self.garder_la_mienne(v);
        }
        self.miennes.1 += 1;
        match REDIRE_MIENNES_MS.get(self.miennes.1) {
            Some(d) => self.miennes.2 = self.maintenant + d,
            None => self.miennes.0.clear(),
        }
    }

    pub fn depart(&mut self, place: u32, maintenant_ms: u64) {
        self.maintenant = self.maintenant.max(maintenant_ms);
        if self.hote {
            if place != self.chef && self.present(place) {
                self.liaisons[place as usize] = Liaison::new(false, maintenant_ms);
                self.attendus[place as usize] = None;
                self.oublier(place);
                self.dire_presents(place);
                if let Some(j) = &mut self.juge {
                    j.depart(place, self.maintenant);
                }
            }
        } else if place as usize == MOYEU && self.liaisons[MOYEU].active {
            self.liaisons[MOYEU].active = false;
            self.tout_oublier();
        }
    }

    /// Invite : cette partie est finie pour moi, ou elle recommence.
    fn tout_oublier(&mut self) {
        for p in 0..JOUEURS as u32 {
            if Some(p) != self.place && self.present(p) {
                self.oublier(p);
            }
        }
        self.place = None;
        self.presents = 0;
        (self.en_suite, self.redites) = (false, 0);
        self.dits.clear();
        self.miennes.0.clear();
        self.generations = [0; JOUEURS];
        (self.maitres_recus, self.maitres_d_avant) = (None, None);
        self.foules = std::array::from_fn(|_| Foule::default());
        self.copies = Copies::default();
        self.vehicules.clear();
        self.miens.clear();
        self.mon_etat = None;
        self.table = Table::default();
        self.proprietaires = Proprietaires::default();
        (self.monde, self.accordees) = ([None; 3], BTreeMap::new());
        self.prises.clear();
        (self.budgets, self.budget_dit) = ([HnhBudget::default(); JOUEURS], HnhBudget::default());
        self.montres = std::array::from_fn(|_| None);
        (self.ma_montre, self.montre_dite) = (None, None);
    }

    fn oublier(&mut self, place: u32) {
        self.presents &= !(1 << place);
        self.joueurs[place as usize] = Tampon::new();
        let avant = self.table;
        self.table.lever(place);
        self.changement_de_volant(avant);
        // Ses voitures restent la ou elles sont : l'hote les reprend.
        if self.hote {
            let siennes: Vec<u32> = self.proprietaires.toutes().filter(|(_, p)| p.place == place).map(|(n, _)| n).collect();
            siennes.into_iter().for_each(|n| self.confier(n, self.chef));
        }
        (self.budgets[place as usize], self.montres[place as usize]) = (HnhBudget::default(), None);
        self.crus[place as usize] = None;
        // La même place réseau peut être réutilisée par un autre joueur, dont
        // le compteur d'émission repart de zéro sur sa nouvelle liaison.
        for f in self.vehicules.values_mut().filter(|f| f.auteur == place) {
            (f.auteur, f.ordre_auteur) = (TOUS, 0);
        }
        self.pings[place as usize] = 0;
        // Sa foule part avec lui, et ceux qui la regardaient changent de maitre tout de suite.
        self.foules[place as usize] = Foule::default();
        self.copies.disparu(place as u8, 0);
        self.prochains_maitres = self.maintenant;
        self.annoncer(mouvement(EV_DEPART, place));
    }

    /// Avant tout element nouveau : une 1.15 recoit un message d'une famille qu'elle ignore, et la partie marche comme avant.
    fn dire_ce_que_je_sais(&mut self, a_qui: u32) {
        if let Some(de) = self.place {
            let a = if self.hote || self.sait_le_monde { SAIT_LE_MONDE | SAIT_LA_GRANDE_FOULE } else { 0 };
            let e = HnhEvenement { sorte: EV_MESSAGE, de, vers: a_qui, numero: HC, a, ..HnhEvenement::default() };
            self.liaisons[if self.hote { a_qui as usize } else { MOYEU }].poser(Element::Evenement(e));
        }
    }

    fn dire_presents(&mut self, sauf: u32) {
        self.relayer(sauf, Element::Presence { presents: self.presents as u8, generations: self.generations });
    }

    // ---- reception

    /// `de` : la place de la liaison, celle que le transport connait ; jamais une place lue dans le message.
    /// Refus : ce message ne vient pas d'un joueur honnete, ou il en vient trop.
    pub fn recevoir(&mut self, de: u32, canal: Canal, octets: &[u8], maintenant_ms: u64) -> Result<(), Refus> {
        self.maintenant = self.maintenant.max(maintenant_ms);
        let maintenant = self.maintenant;
        let l = self.liaisons.get_mut(de as usize).filter(|l| l.active).ok_or(Refus::PAS_RELIE)?;
        let seau = if canal == Canal::Sur { &mut l.seau_sur } else { &mut l.seau_rapide };
        if !seau.prendre(maintenant) {
            return Err(Refus::TROP_SOUVENT);
        }
        let (ordre, elements) = message::lire(canal, octets)?;
        if !elements.iter().all(|e| self.permis(e)) {
            return Err(Refus::message("sens interdit"));
        }
        let l = &mut self.liaisons[de as usize];
        let silence = maintenant.saturating_sub(l.entendu);
        l.entendre(maintenant);
        if !self.hote && silence >= MUET_MS {
            // Toute la ligne se taisait : pendant ce temps, aucune voiture n'a ete oubliee.
            self.vehicules.values_mut().for_each(|f| f.maj = (f.maj + silence).min(maintenant));
        }
        if canal == Canal::Sur {
            if ordre.wrapping_sub(l.recu_sur).cast_signed() <= 0 {
                return Ok(());
            }
            l.recu_sur = ordre;
        }
        let mut suite = Ok(());
        for e in elements {
            if let Element::Evenement(e) = &e && famille(e) == FAMILLE_CAPACITE {
                // Gardee ici : ni rendue au jeu, ni relayee. Un vieil hote pourrait relayer celle d'un autre invite, elle ne dit rien de lui.
                let l = &mut self.liaisons[de as usize];
                if self.hote || e.de == self.chef {
                    let avant = l.sait;
                    (l.sait, l.grande) = (e.a & SAIT_LE_MONDE != 0, e.a & SAIT_LA_GRANDE_FOULE != 0);
                    // Il arrive : sa foule n'attend pas le prochain tour.
                    if l.sait && !avant { self.prochains_maitres = maintenant; }
                }
            } else if e.est_neuf() {
                if !self.appliquer_monde(de, e, ordre) {
                    suite = Err(Refus::message("trop d'entites"));
                }
            } else if !self.hote {
                self.appliquer_invite(e, ordre);
            } else if matches!(e, Element::Evenement(_) | Element::Budget { .. } | Element::Montre { .. }) && !self.liaisons[de as usize].seau_evenements.prendre(maintenant) {
                suite = Err(Refus::TROP_SOUVENT);
            } else {
                self.appliquer_hote(de, e);
            }
        }
        suite
    }

    fn permis(&self, e: &Element) -> bool {
        match e {
            Element::MonEtat { .. } => self.hote,
            Element::Vehicule { .. } | Element::Ping { .. } | Element::Pong { .. } | Element::Evenement(_) => true,
            Element::Monde(_) | Element::Identite { .. } | Element::Disparu { .. } | Element::Budget { .. } | Element::Montre { .. } => true,
            Element::Etat { .. } | Element::Pings(_) | Element::Maitres(_) | Element::Accueil { .. } | Element::Presence { .. } => !self.hote,
            Element::Proprietaire { .. } => !self.hote,
        }
    }

    /// Plus vieux qu'une seconde, un etat ne se montrerait plus : l'accepter laisserait un tricheur present et invisible.
    fn a_l_heure(&self, temps: u32) -> bool {
        (-300.0..=1000.0).contains(&(self.horloge().commun(self.maintenant) - f64::from(temps)))
    }

    /// L'hôte a déjà refusé ce qui était trop vieux en arrivant chez lui. Le retard de sa propre ligne n'est la faute de personne :
    /// le refuser ici figeait tous les personnages alors que leurs positions arrivaient encore.
    fn relaye_a_temps(&self, temps: u32) -> bool {
        (-300.0..=RELAIS_MAX_MS).contains(&(self.horloge().commun(self.maintenant) - f64::from(temps)))
    }

    fn appliquer_hote(&mut self, de: u32, e: Element) {
        let i = de as usize;
        match e {
            Element::MonEtat { ordre, mut etat } if self.a_l_heure(etat.temps_ms) => {
                self.liaisons[i].horloge.entendre(etat.temps_ms);
                (etat.vehicule, etat.siege) = self.table.de(de);
                if let Some(j) = &mut self.juge {
                    if !self.joueurs[i].suivant(ordre, etat.temps_ms) { return; }
                    let ici = j.ou_est(de, &etat, self.maintenant);
                    self.crus[i] = Some(ici);
                    if ici != etat.pos {
                        (etat.pos, etat.vitesse) = (ici, [0.0; 3]);
                    }
                }
                // Il vient de dire ou il est : son maitre se choisit tout de suite, sa foule n'attend que cela.
                if self.joueurs[i].dernier().is_none() { self.prochains_maitres = self.maintenant; }
                let commun = self.horloge_hote.commun(self.maintenant);
                if self.joueurs[i].ajouter(ordre, etat, commun) {
                    self.cadences.joueur(de, commun - f64::from(etat.temps_ms), self.maintenant);
                    self.relayer(de, Element::Etat { place: de as u8, generation: self.generations[i], ordre, etat });
                }
            }
            Element::Vehicule { ordre, epoque, vehicule } if self.a_l_heure(vehicule.temps_ms) && epoque == self.proprietaires.de(vehicule.numero).epoque => {
                let pres = |p: [f32; 3]| distance(p, vehicule.pos) <= VOITURE_M;
                // Vide, son dernier conducteur a pu s'en eloigner a pied : elle ne bouge plus, ou elle est encore pres de lui.
                let garee = || self.table.conducteur(vehicule.numero).is_none() && self.vehicules.get(&vehicule.numero).is_some_and(|f| pres(f.dernier.pos));
                if self.crus[i].is_none_or(pres) || garee() {
                    self.deposer(de, ordre, vehicule);
                }
            }
            Element::Budget { budget, .. } => {
                self.budgets[i] = budget;
                self.relayer(de, Element::Budget { place: de as u8, budget });
            }
            Element::Montre { maitre, combien, numeros, .. } => {
                let m = u32::from(maitre);
                if m == self.chef {
                    self.montres[i] = Some((m, numeros[..usize::from(combien)].to_vec(), self.maintenant));
                } else if m != de && self.maitre(de) == Some(m) {
                    // Elle ne regarde que celui qui fait vivre cette foule.
                    self.liaisons[usize::from(maitre)].poser(Element::Montre { place: de as u8, maitre, combien, numeros });
                }
            }
            Element::Ping { id } => self.repondre(i, id),
            Element::Pong { id, recu, rendu } => self.liaisons[i].horloge.reponse(id, recu, rendu, self.maintenant),
            // Refuse : l'invite n'en sait rien. Son propre noyau lui a deja dit non pour tout ce qui se voit de chez lui.
            Element::Evenement(e) => {
                let _ = self.trancher(HnhEvenement { de, ..e });
            }
            _ => {}
        }
    }

    fn appliquer_invite(&mut self, e: Element, ordre_paquet: u32) {
        match e {
            Element::Accueil { place, chef, suite, presents, generations, temps: _, assis } => {
                if std::mem::take(&mut self.en_suite) {
                    if suite && self.place == Some(u32::from(place)) && u32::from(chef) == self.chef {
                        return self.continuer(u32::from(place), presents, generations, assis);
                    }
                    // Trop tard, ou pas la meme place : ce que je montrais ne vaut plus rien.
                    self.liaisons[MOYEU].sur.clear();
                    self.tout_oublier();
                }
                if self.place.is_none() && usize::from(place) < JOUEURS && place != chef {
                    (self.place, self.chef) = (Some(u32::from(place)), u32::from(chef));
                    self.proprietaires = Proprietaires::chez(self.chef);
                    for (p, (vehicule, siege)) in assis.into_iter().enumerate().filter(|(_, a)| a.0 != 0) {
                        self.table.asseoir(p as u32, vehicule, siege);
                    }
                    self.dire_ce_que_je_sais(self.chef);
                    // Il ne sait rien de moi : ce que mon PC porte et montre se redit.
                    (self.budget_dit, self.montre_dite) = (HnhBudget::default(), None);
                    // Moi : j'entre, ou je reviens apres une longue coupure. Ce que mon jeu savait de la partie ne vaut plus rien.
                    self.annoncer(mouvement(EV_ARRIVEE, u32::from(place)));
                    self.recevoir_presents(presents, generations);
                }
            }
            Element::Presence { presents, generations } if self.place.is_some() => self.recevoir_presents(presents, generations),
            Element::Etat { place, generation, ordre, etat } => {
                let (p, i) = (u32::from(place), place as usize);
                if Some(p) != self.place && self.present(p) && self.generations[i] == generation && self.relaye_a_temps(etat.temps_ms) {
                    let commun = self.horloge().commun(self.maintenant);
                    if self.joueurs[i].ajouter(ordre, etat, commun) {
                        self.cadences.joueur(p, commun - f64::from(etat.temps_ms), self.maintenant);
                    }
                    if p == self.chef {
                        self.liaisons[MOYEU].horloge.entendre(etat.temps_ms);
                    }
                }
            }
            Element::Vehicule { ordre, epoque, vehicule } if self.place.is_some() && self.relaye_a_temps(vehicule.temps_ms) => {
                if self.croire(vehicule.numero, Proprio { place: vehicule.fait_foi, epoque }) {
                    self.ranger(ordre, vehicule);
                }
            }
            Element::Proprietaire { numero, place, epoque } if self.place.is_some() => {
                self.apprendre(u32::from(numero), Proprio { place: u32::from(place), epoque });
            }
            Element::Budget { place, budget } if self.place != Some(u32::from(place)) => self.budgets[usize::from(place)] = budget,
            Element::Montre { place, maitre, combien, numeros } if self.place != Some(u32::from(place)) => {
                self.montres[usize::from(place)] = Some((u32::from(maitre), numeros[..usize::from(combien)].to_vec(), self.maintenant));
            }
            Element::Ping { id } => self.repondre(MOYEU, id),
            Element::Pong { id, recu, rendu } => self.liaisons[MOYEU].horloge.reponse(id, recu, rendu, self.maintenant),
            Element::Pings(p) if self.liste_pings.is_none_or(|(ordre, _)| ordre_paquet.wrapping_sub(ordre).cast_signed() > 0) => {
                self.pings = std::array::from_fn(|i| if self.present(i as u32) { p[i].min(9999) } else { 0 });
                self.liste_pings = Some((ordre_paquet, self.maintenant));
            }
            // Une action de l'hote n'a qu'un auteur possible, meme si le relais est trompe.
            Element::Evenement(e) if self.place.is_some() && (famille(&e) != FAMILLE_HOTE || e.de == self.chef) => {
                if self.maintenant < self.redites && self.deja_su(&e) { return; }
                self.asseoir(&e);
                self.retenir(&e);
                self.annoncer(e);
            }
            _ => {}
        }
    }

    fn recevoir_presents(&mut self, presents: u8, generations: [u8; JOUEURS]) {
        let Some(moi) = self.place else { return };
        let presents = u32::from(presents) & 0xF | 1 << self.chef | 1 << moi;
        for p in (0..JOUEURS as u32).filter(|p| *p != moi) {
            let i = p as usize;
            let la = presents & (1 << p) != 0;
            if self.present(p) && (!la || generations[i] != self.generations[i]) {
                self.oublier(p);
            }
            if la && !self.present(p) {
                self.presents |= 1 << p;
                self.joueurs[i] = Tampon::new();
                self.annoncer(mouvement(EV_ARRIVEE, p));
            }
        }
        self.presents = presents;
        self.generations = generations;
    }

    fn repondre(&mut self, i: usize, id: u32) {
        // Une heure encore inconnue ne mesurerait rien.
        if !self.horloge().connue() {
            return;
        }
        // `rendu` garde l'heure d'ici jusqu'au départ : le temps passé chez nous ne dépend pas d'un réglage de l'heure commune.
        let (recu, ici) = (self.commun(self.maintenant), self.maintenant as u32);
        let l = &mut self.liaisons[i];
        if l.rapide.iter().filter(|e| matches!(e, Element::Pong { .. })).count() < 8 {
            l.poser(Element::Pong { id, recu, rendu: ici });
        }
    }

    // ---- monde partage

    /// Un element que la 1.15 n'avait pas. Chez l'hote, la foule est celle de la place reliee, quoi que dise le message.
    /// Faux : plus d'entites qu'un maitre n'en a le droit.
    fn appliquer_monde(&mut self, de: u32, e: Element, ordre: u32) -> bool {
        let maintenant = self.maintenant;
        if self.place.is_none() {
            return true;
        }
        match e {
            Element::Monde(mut e) if self.horloge().connue() => {
                // Seuls les 16 bits bas de l'heure voyagent : l'instant le plus proche de maintenant qui finit ainsi.
                let commun = self.commun(maintenant);
                e.temps_ms = commun.wrapping_add_signed(i32::from((e.temps_ms as u16).wrapping_sub(commun as u16).cast_signed()));
                if self.hote && self.a_l_heure(e.temps_ms) {
                    self.foules[de as usize].etat(e, maintenant);
                } else if !self.hote && self.relaye_a_temps(e.temps_ms) {
                    let commun = self.horloge().commun(maintenant);
                    self.copies.etat(e, commun, maintenant);
                }
            }
            Element::Identite { numero, qui, .. } if self.hote => return self.foules[de as usize].identite(numero, qui, maintenant),
            Element::Identite { maitre, numero, qui } => return self.copies.identite(maitre, numero, qui, maintenant),
            Element::Disparu { numero, .. } if self.hote => self.foules[de as usize].disparu(numero),
            Element::Disparu { maitre, numero } => self.copies.disparu(maitre, numero),
            Element::Maitres(m) if self.maitres_recus.is_none_or(|(_, o, _)| ordre.wrapping_sub(o).cast_signed() > 0) => {
                if let Some((avant, ..)) = self.maitres_recus.filter(|r| r.0 != m) {
                    self.maitres_d_avant = Some((avant, maintenant));
                }
                self.maitres_recus = Some((m, ordre, maintenant));
            }
            _ => {}
        }
        true
    }

    /// Quatre bits par place : de qui cette place montre la foule. 15 : pas connu, ou personne a cette place.
    pub fn maitres(&self) -> u16 {
        if self.hote {
            return self.maitres.mot();
        }
        let frais = self.maitres_recus.filter(|(_, _, vu)| self.maintenant.saturating_sub(*vu) < MAITRES_VALIDES_MS);
        let mot = frais.map_or(MAITRES_INCONNUS, |r| r.0);
        // Un absent n'a pas de maitre, meme si la liste date d'avant son depart.
        (0..JOUEURS as u32).filter(|p| !self.present(*p)).fold(mot, |m, p| m | 15 << (4 * p))
    }

    fn maitre(&self, place: u32) -> Option<u32> {
        maitre_de(self.maitres(), place as usize).map(|m| m as u32)
    }

    /// Est-ce `de` qui fait vivre la foule de cette place ? Juste apres un changement, celui d'avant compte encore.
    fn mene(&self, de: u32, place: u32) -> bool {
        let avant = || {
            if self.hote {
                return self.maitres.d_avant(place as usize, self.maintenant).map(|m| m as u32);
            }
            let (mot, _) = self.maitres_d_avant.filter(|(_, quand)| self.maintenant < quand + MAITRE_D_AVANT_MS)?;
            maitre_de(mot, place as usize).map(|m| m as u32)
        };
        de != place && self.present(place) && (self.maitre(place) == Some(de) || avant() == Some(de))
    }

    /// Hote : ou est ce joueur, s'il peut partager un monde. Pas en mission, et une ligne qui porte une foule.
    fn oeil(&self, place: usize) -> Option<Oeil> {
        let commun = self.horloge_hote.commun(self.maintenant);
        let l = &self.liaisons[place];
        let (sait, etat, age) = if place as u32 == self.chef {
            let m = self.mon_etat.as_ref()?;
            (self.sait_le_monde, m.valeur, self.maintenant.saturating_sub(m.vu) as f64)
        } else {
            let e = self.joueurs[place].dernier()?;
            (l.sait && l.bouchee.is_none_or(|b| self.maintenant < b + BOUCHEE_MS), e, commun - f64::from(e.temps_ms))
        };
        (sait && etat.drapeaux & EN_MISSION == 0).then_some(Oeil { pos: etat.pos, muet: age >= SANS_ETAT_MS })
    }

    /// Hote : refaire le tour des maitres, et le dire.
    fn choisir_les_maitres(&mut self) {
        let maintenant = self.maintenant;
        if maintenant >= self.prochains_maitres {
            self.prochains_maitres = maintenant + MAITRES_MS;
            let yeux = std::array::from_fn(|p| self.oeil(p).filter(|_| self.present(p as u32)));
            if self.maitres.choisir(self.presents, &yeux, maintenant) {
                self.redire_maitres = (3, maintenant);
            }
        }
        if maintenant >= self.redire_maitres.1 {
            let vite = self.redire_maitres.0 > 1;
            self.redire_maitres = (self.redire_maitres.0.saturating_sub(1), maintenant + if vite { REDIRE_MAITRES_MS.0 } else { REDIRE_MAITRES_MS.1 });
            self.relayer(self.chef, Element::Maitres(self.maitres.mot()));
        }
    }

    /// Ce que l'autre bout de chaque liaison regarde : la foule de qui, et d'ou.
    fn regards(&self) -> [Option<(usize, Vec<[f32; 3]>)>; JOUEURS] {
        let ou = |p: usize| if self.hote && p as u32 == self.chef { self.mon_etat.as_ref().map(|m| m.valeur.pos) } else { self.joueurs[p].dernier().map(|e| e.pos) };
        std::array::from_fn(|i| {
            if self.hote {
                return self.maitres.autre(i).map(|m| (m, ou(i).into_iter().collect()));
            }
            // Ma foule passe par l'hote : il me suffit de lui dire ce que voient ceux qui en dependent.
            let moi = self.place.filter(|_| i == MOYEU)?;
            let miens: Vec<_> = (0..JOUEURS as u32).filter(|p| *p != moi && self.maitre(*p) == Some(moi)).filter_map(|p| ou(p as usize)).collect();
            (!miens.is_empty()).then_some((moi as usize, miens))
        })
    }

    /// Toute la foule que mon jeu fait vivre, et l'instant ou il a lu chacun, a la meme horloge que `poser_etat`.
    pub fn poser_monde(&mut self, liste: &[(HnhMonde, u64)]) -> Result<(), Refus> {
        let moi = self.place.filter(|_| self.horloge().connue()).ok_or(Refus::PAS_EN_LIGNE)?;
        if liste.len() > MONDE_MAX {
            return Err(Refus::HORS_BORNES);
        }
        let dater = |(e, vu): &(HnhMonde, u64)| Some(HnhMonde { temps_ms: self.commun(*vu), maitre: moi as u8, ..regles::monde(*e)? });
        let liste: Vec<_> = liste.iter().map(dater).collect::<Option<_>>().ok_or(Refus::HORS_BORNES)?;
        let (commun, maintenant) = (self.commun(self.maintenant), self.maintenant);
        self.foules[moi as usize].poser(&liste, commun, maintenant);
        Ok(())
    }

    /// La foule de mon maitre, lissee et datee a l'heure commune, les vehicules avant leurs occupants. Vide si je suis mon propre maitre.
    pub fn lire_monde(&self, maintenant_ms: u64) -> Vec<HnhMonde> {
        let Some(moi) = self.place.filter(|_| !self.hote && self.horloge().connue()) else { return Vec::new() };
        match self.maitre(moi) {
            Some(m) if m != moi => {
                let commun = self.horloge().commun(maintenant_ms);
                let silence = self.joueurs[m as usize].arrivee().map_or(0.0, |a| commun - a);
                self.copies.lire(m as usize, commun, silence, maintenant_ms)
            }
            _ => Vec::new(),
        }
    }

    /// Un coup sur une entite : seulement chez le maitre dont je montre la foule, et sur quelque chose.
    fn coup_permis(&self, e: &HnhEvenement) -> Result<(), Refus> {
        // Son maitre vient de changer : il a touche ce qu'il voyait encore, et l'ancien le fait toujours vivre.
        if self.maitre(e.de) != Some(e.vers) && !self.mene(e.vers, e.de) {
            return Err(Refus::RESERVE);
        }
        let (genre, cible) = (e.numero & 0xFFFF, e.a as u32);
        if (1..=3).contains(&genre) && (1..=0xFFFF).contains(&cible) { Ok(()) } else { Err(Refus::HORS_BORNES) }
    }

    /// Un passant blesse un joueur : seul le maitre de ce joueur peut le dire, et a lui seul. `a` : le passant, son arme au-dessus du bit 32.
    fn blessure_permise(&self, e: &HnhEvenement) -> Result<(), Refus> {
        if e.vers == TOUS || !self.mene(e.de, e.vers) {
            return Err(Refus::RESERVE);
        }
        if (1..=3).contains(&(e.numero & 0xFFFF)) && (1..=0xFFFF).contains(&(e.a as u32)) { Ok(()) } else { Err(Refus::HORS_BORNES) }
    }

    /// Une voiture de la foule prise par un joueur, dit a tous : `a` la nomme, et son maitre au-dessus du bit 32. Elle vient de sa rue.
    fn prise_permise(&self, e: &HnhEvenement) -> Result<(), Refus> {
        let (numero, maitre) = (e.a as u32, (e.a >> 32) as u32);
        if e.numero & 0xFFFF != 1 || !(1..=0xFFFF).contains(&numero) || maitre >= JOUEURS as u32 {
            return Err(Refus::HORS_BORNES);
        }
        if e.vers == TOUS && (maitre == e.de || self.mene(maitre, e.de)) { Ok(()) } else { Err(Refus::RESERVE) }
    }

    /// Hote : deux joueurs prennent la meme voiture dans la meme seconde. Un seul l'a, le meme partout : l'autre ne recoit que l'annonce du premier.
    fn prendre(&mut self, e: &HnhEvenement) -> Result<(), Refus> {
        let maintenant = self.maintenant;
        self.prises.retain(|p| p.2 + PRISE_MS > maintenant);
        if self.prises.iter().any(|p| p.0 == e.a && p.1 != e.de) {
            return Err(Refus::RESERVE);
        }
        if self.prises.len() >= PRISES_GARDEES { self.prises.pop_front(); }
        self.prises.push_back((e.a, e.de, maintenant));
        Ok(())
    }

    /// Les etoiles de la police : un joueur le dit a son maitre (`a` = 0), le maitre a ceux qui dependent de lui (`a` = 1).
    fn recherche_permise(&self, e: &HnhEvenement) -> Result<(), Refus> {
        let juste = match e.a {
            0 => e.vers != TOUS && self.mene(e.vers, e.de),
            1 => (0..JOUEURS as u32).any(|p| (e.vers == TOUS || e.vers == p) && self.mene(e.de, p)),
            _ => return Err(Refus::HORS_BORNES),
        };
        if e.numero > ETOILES_MAX { Err(Refus::HORS_BORNES) } else if juste { Ok(()) } else { Err(Refus::RESERVE) }
    }

    /// Une piece cassee : celui qui decide de cette voiture, ou qui en decidait a l'instant. Celles de la foule sont a leur maitre. Qui vient
    /// d'en abimer la copie le demande a celui qui decide, et a lui seul : son jeu tranche, puis le dit a tous.
    fn degat_permis(&self, e: &HnhEvenement) -> Result<(), Refus> {
        let (genre, numero, maitre) = (e.numero & 0xFFFF, e.a as u32, (e.a & !DEGAT_FOULE) >> 32);
        let foule = e.a & DEGAT_FOULE != 0;
        let bornes = if foule { 1..=0xFFFF } else { 1..=VEHICULES as u32 };
        if !(1..=5).contains(&genre) || !bornes.contains(&numero) || maitre >= JOUEURS as u64 || !foule && maitre != 0 || e.force > 1.0 {
            return Err(Refus::HORS_BORNES);
        }
        let juste = if foule {
            if maitre == u64::from(e.de) { (0..JOUEURS as u32).any(|p| (e.vers == TOUS || e.vers == p) && self.mene(e.de, p)) } else { maitre == u64::from(e.vers) && self.mene(e.vers, e.de) }
        } else {
            let avant = self.vehicules.get(&numero).and_then(|f| f.avant).filter(|(_, fin)| self.maintenant < *fin);
            [e.de, e.vers].contains(&self.autorite(numero)) || avant.is_some_and(|a| a.0 == e.de)
        };
        if juste { Ok(()) } else { Err(Refus::RESERVE) }
    }

    /// Un message dit a tous ne va qu'a ceux qu'il regarde : la foule d'un maitre et ses etoiles, a ceux qui en dependent.
    fn regarde(&self, e: &HnhEvenement, place: u32) -> bool {
        let au_groupe = e.sorte == EV_RECHERCHE && e.a == 1 || famille(e) == FAMILLE_DEGAT && e.a & DEGAT_FOULE != 0;
        e.vers != TOUS || !au_groupe || self.mene(e.de, place)
    }

    fn relayer(&mut self, sauf: u32, e: Element) {
        for (i, l) in self.liaisons.iter_mut().enumerate() {
            if i as u32 != sauf {
                l.poser(e);
            }
        }
    }

    // ---- vehicules

    /// Hote : un volant vient de changer de mains. Celui qui conduit decide de la voiture. Celui qui descend en decide encore : elle reste ou il
    /// l'a laissee, et personne ne la voit sauter ni disparaitre.
    fn changement_de_volant(&mut self, avant: Table) {
        if !self.hote || avant == self.table { return; }
        for (numero, siege) in avant.toutes().into_iter().chain(self.table.toutes()) {
            if numero == 0 || siege != -1 { continue; }
            match self.table.conducteur(numero) {
                Some(p) => self.confier(numero, p),
                None if !self.au_dernier => self.confier(numero, self.chef),
                None => {}
            }
        }
    }

    /// Hote : cette voiture est desormais a cette place, et tous l'apprennent avant d'en recevoir une pose.
    fn confier(&mut self, numero: u32, place: u32) {
        let avant = self.autorite(numero);
        let Some(p) = self.proprietaires.donner(numero, place) else { return };
        self.passer(numero, avant);
        self.relayer(self.chef, Element::Proprietaire { numero: numero as u8, place: place as u8, epoque: p.epoque });
    }

    /// Invite : l'hote l'a donnee a cette place. Faux : c'est plus vieux que ce que je sais.
    fn apprendre(&mut self, numero: u32, dit: Proprio) -> bool {
        let avant = self.autorite(numero);
        let neuf = self.proprietaires.apprendre(numero, dit);
        if neuf { self.passer(numero, avant); }
        neuf
    }

    /// Invite : cette pose vient-elle de celui qui decide ? Un datagramme double parfois le canal sur : plus neuf, il m'apprend le changement.
    fn croire(&mut self, numero: u32, dit: Proprio) -> bool {
        self.proprietaires.de(numero) == dit || self.apprendre(numero, dit)
    }

    /// Un autre en decide maintenant. Ce que j'en disais ne part plus : les poses d'une epoque passee ne valent rien. La derniere place connue
    /// reste vraie jusqu'a la premiere pose du nouveau.
    fn passer(&mut self, numero: u32, avant: u32) {
        self.miens.remove(&numero);
        if let Some(f) = self.vehicules.get_mut(&numero) {
            (f.avant, f.dite) = (Some((avant, self.maintenant + MAITRE_D_AVANT_MS)), self.maintenant);
        }
        for l in &mut self.liaisons {
            let garder = |e: &Element| !matches!(e, Element::Vehicule { vehicule, .. } if vehicule.numero == numero);
            l.rapide.retain(garder);
            l.redites.retain(garder);
        }
    }

    /// Hote : un etat de vehicule, d'un invite ou de son propre jeu. Seul celui qui fait foi est ecoute.
    fn deposer(&mut self, auteur: u32, ordre: u32, mut v: HnhVehicule) {
        if self.autorite(v.numero) != auteur {
            return;
        }
        if let Some(f) = self.vehicules.get(&v.numero) {
            let vieux = f.auteur == auteur && ordre.wrapping_sub(f.ordre_auteur).cast_signed() <= 0;
            if vieux || v.temps_ms <= f.dernier.temps_ms {
                return;
            }
        }
        v.fait_foi = auteur;
        self.ordre_vehicules = self.ordre_vehicules.wrapping_add(1);
        let numero = self.ordre_vehicules;
        if self.ranger(numero, v) {
            if let Some(f) = self.vehicules.get_mut(&v.numero) {
                (f.auteur, f.ordre_auteur, f.dite) = (auteur, ordre, self.maintenant);
            }
            self.dire_la_voiture(auteur, numero, v);
        }
    }

    fn dire_la_voiture(&mut self, sauf: u32, ordre: u32, vehicule: HnhVehicule) {
        let epoque = self.proprietaires.de(vehicule.numero).epoque;
        self.relayer(sauf, Element::Vehicule { ordre, epoque, vehicule });
    }

    /// Invite : ce que je dis de ma voiture, je le garde comme si je l'avais recu. Quand elle passe a un autre, elle part d'ou je l'ai laissee,
    /// pas d'ou je l'avais prise. L'ordre zero est plus vieux que tout ce que l'hote en dira.
    fn garder_la_mienne(&mut self, v: HnhVehicule) {
        let (commun, maintenant) = (self.horloge().commun(self.maintenant), self.maintenant);
        let mut tampon = Tampon::new();
        tampon.ajouter(0, v, commun);
        let f = self.vehicules.entry(v.numero).or_insert_with(|| Fiche::neuve(v, maintenant));
        if f.dernier.modele != v.modele || v.drapeaux & DETRUIT != 0 || v.caisse > f.dernier.caisse.saturating_add(50) { f.casses.clear(); }
        (f.tampon, f.dernier, f.maj) = (tampon, v, maintenant);
    }

    /// Range un etat de vehicule ; table pleine, le plus ancien que personne n'occupe laisse sa place.
    fn ranger(&mut self, ordre: u32, v: HnhVehicule) -> bool {
        // Les datagrammes rapides peuvent doubler la décision de siège fiable.
        // Seule la réservation déjà confirmée autorise la réception d'une pose.
        if v.fait_foi != self.autorite(v.numero) {
            return false;
        }
        let commun = self.horloge().commun(self.maintenant);
        if !self.vehicules.contains_key(&v.numero) && self.vehicules.len() >= VEHICULES {
            let libre = self.vehicules.iter().filter(|(n, _)| !self.table.occupe(**n)).min_by_key(|(_, f)| f.maj);
            let Some(ancien) = libre.map(|(n, _)| *n) else { return false };
            self.vehicules.remove(&ancien);
        }
        let maintenant = self.maintenant;
        let f = self.vehicules.entry(v.numero).or_insert_with(|| Fiche::neuve(v, maintenant));
        if f.dernier.modele != v.modele || (f.dernier.drapeaux ^ v.drapeaux) & DETRUIT != 0 {
            if v.temps_ms <= f.dernier.temps_ms { return false; }
            if f.dernier.modele != v.modele || v.drapeaux & DETRUIT != 0 { f.casses.clear(); }
            // Ne pas interpoler la fin de vie d'une copie avec une nouvelle
            // voiture ni laisser une correction antérieure tirer une épave.
            f.tampon = Tampon::new();
        }
        if !f.tampon.ajouter(ordre, v, commun) {
            return false;
        }
        if v.temps_ms >= f.dernier.temps_ms {
            // Reparee : il n'y a plus rien de casse a redire.
            if v.caisse > f.dernier.caisse.saturating_add(50) { f.casses.clear(); }
            f.dernier = v;
        }
        f.maj = maintenant;
        f.prochain_repos = maintenant + if v.fait_foi == self.chef { REPOS_MS + 100 } else { REPOS_MUET_MS };
        if Some(v.fait_foi) != self.place && self.table.conducteur(v.numero) == Some(v.fait_foi) {
            self.cadences.auto(v.fait_foi, commun - f64::from(v.temps_ms), maintenant);
        }
        true
    }

    /// Hote : un vehicule sans conducteur et que son proprietaire ne decrit pas reste la, immobile, pour tout le monde, lui compris : il l'a
    /// peut-etre perdu de vue, et son jeu la remettra a cette place.
    fn reposer(&mut self) {
        let (temps, commun) = (self.commun(self.maintenant), self.horloge().commun(self.maintenant));
        let a_dire: Vec<u32> = self.vehicules.iter().filter(|(_, f)| f.prochain_repos <= self.maintenant).map(|(n, _)| *n).collect();
        for numero in a_dire {
            let Some(f) = self.vehicules.get(&numero) else { continue };
            if !self.table.occupe(numero) && f.dernier.drapeaux & DETRUIT != 0 {
                self.vehicules.remove(&numero);
                self.accordees.remove(&numero);
            } else if self.table.conducteur(numero).is_none() && temps > f.dernier.temps_ms {
                // La ou chacun la montre : elle a encore roule un quart de seconde apres le dernier mot de son conducteur. Elle ne recule pas.
                let ici = f.tampon.arret(commun).unwrap_or(f.dernier);
                let v = HnhVehicule { temps_ms: temps, vitesse: [0.0; 3], rotation: [0.0; 3], volant: 0.0, gaz: 0.0, fait_foi: self.autorite(numero), ..ici };
                self.ordre_vehicules = self.ordre_vehicules.wrapping_add(1);
                let ordre = self.ordre_vehicules;
                if self.ranger(ordre, v) {
                    self.dire_la_voiture(self.chef, ordre, v);
                }
                if let Some(f) = self.vehicules.get_mut(&numero) {
                    f.prochain_repos = self.maintenant + REPOS_MS;
                }
            }
        }
    }

    // ---- evenements

    /// La table suit ce que l'hote accorde, et ceux qui descendent, comme le `Registre` de chaque jeu. Un mot que le menu n'ecrit pas
    /// n'assoit personne.
    fn asseoir(&mut self, e: &HnhEvenement) {
        let avant = self.table;
        if e.sorte == EV_DESCENDRE && e.vers == TOUS {
            // Le menu ignore déjà une fin d'animation tardive de l'ancien siège.
            // Le noyau doit conserver la même table. Le format historique sans
            // numéro utilise le siège AUCUN_SIEGE pour une sortie générique.
            let (numero, siege) = self.table.de(e.de);
            let Some(m) = Mot::lire(e.b) else { return };
            if m.joueur != e.de || (e.numero != 0 && e.numero != numero)
                || (m.siege != Mot::AUCUN_SIEGE && (m.siege != siege || e.numero == 0)) { return; }
            self.table.lever(e.de);
        } else if e.sorte == EV_MONTER
            && e.de == self.chef
            && (1..=VEHICULES as u32).contains(&e.numero)
            && let Some(m) = Mot::lire(e.b).filter(|m| m.reponse && m.accorde && m.siege >= -1 && self.present(m.joueur))
        {
            self.table.asseoir(m.joueur, e.numero, m.siege);
            self.changement_de_volant(avant);
            return self.accorder(e, m);
        }
        self.changement_de_volant(avant);
    }

    /// Hote : ce numero designe cette voiture. Un passager monte dans une voiture que personne d'autre n'a decrite, un taxi de sa rue : lui seul
    /// sait ou elle est, elle est donc a lui jusqu'a ce que quelqu'un la conduise.
    fn accorder(&mut self, e: &HnhEvenement, m: Mot) {
        self.accordees.insert(e.numero, (e.a, e.pos));
        if !self.hote { return; }
        let connue = self.vehicules.get(&e.numero).is_some_and(|f| f.dernier.modele == e.a);
        if self.au_dernier && !connue && self.table.conducteur(e.numero).is_none() {
            self.confier(e.numero, m.joueur);
        }
    }

    /// Hote : son jeu ne lit plus rien, il est en pause, il charge ou il est fige. Les autres montent en voiture sans l'attendre : le reseau
    /// repond a sa place, et le lui dira a son retour.
    fn juger_sans_le_jeu(&mut self) {
        let chef = self.chef;
        let demande = |e: &HnhEvenement| e.sorte == EV_MONTER && e.de != chef && Mot::lire(e.b).is_some_and(|m| !m.reponse);
        if !self.evenements.iter().any(demande) { return; }
        let (demandes, reste): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut self.evenements).into_iter().partition(demande);
        self.evenements = reste;
        for e in demandes {
            let Some(m) = Mot::lire(e.b) else { continue };
            let mut connues: BTreeMap<u32, Connue> = self.accordees.iter().map(|(n, a)| (*n, Connue { modele: a.0, pos: a.1, detruite: false })).collect();
            connues.extend(self.vehicules.iter().map(|(n, f)| (*n, Connue { modele: f.dernier.modele, pos: f.dernier.pos, detruite: f.dernier.drapeaux & DETRUIT != 0 })));
            let oui = partage::juger(&e, m, &self.table, &connues, &self.proprietaires);
            let (numero, siege) = oui.unwrap_or((e.numero, m.siege));
            let b = Mot { siege, reponse: true, accorde: oui.is_some(), ..m }.ecrire();
            let dit = HnhEvenement { de: chef, vers: if oui.is_some() { TOUS } else { m.joueur }, numero, b, ..e };
            if self.trancher(dit).is_ok() && oui.is_some() {
                self.annoncer(dit);
            }
        }
    }

    /// Ce qu'un joueur n'a jamais le droit de dire. Verifie chez lui, puis chez l'hote, qui ne croit personne.
    fn controler(&self, mut e: HnhEvenement) -> Result<HnhEvenement, Refus> {
        match e.sorte {
            EV_ARRIVEE | EV_DEPART => return Err(Refus::RESERVE),
            EV_METEO | EV_HEURE if e.de != self.chef => return Err(Refus::RESERVE),
            // Une demande ne va qu'a l'hote.
            EV_MONTER | EV_MISSION if e.de != self.chef => e.vers = self.chef,
            EV_MESSAGE => match famille(&e) {
                FAMILLE_CAPACITE => return Err(Refus::RESERVE),
                FAMILLE_HOTE if e.de != self.chef => return Err(Refus::RESERVE),
                FAMILLE_COUP => self.coup_permis(&e)?,
                FAMILLE_BLESSURE => self.blessure_permise(&e)?,
                FAMILLE_DEGAT => self.degat_permis(&e)?,
                FAMILLE_PRISE => self.prise_permise(&e)?,
                // Dix gestes ; dans les huit premiers bits de `a`, la place de celui qu'ils visent, comptee a partir de un ; `force`, le cap.
                FAMILLE_GESTE if !(1..=10).contains(&(e.numero & 0xFFFF)) || e.a & 0xFF > JOUEURS as u64 || e.force > 360.0 => return Err(Refus::HORS_BORNES),
                _ => {}
            },
            EV_RECHERCHE => self.recherche_permise(&e)?,
            _ => {}
        }
        if e.vers == e.de || e.vers != TOUS && !self.present(e.vers) {
            return Err(Refus::PERSONNE);
        }
        // Un invite ne demande un siege que pour lui, et ne se l'accorde pas ; personne ne descend a la place d'un autre.
        match Mot::lire(e.b) {
            Some(m) if e.sorte == EV_MONTER && e.de != self.chef && (m.reponse || m.accorde || m.joueur != e.de) => Err(Refus::RESERVE),
            Some(m) if e.sorte == EV_DESCENDRE && m.joueur != e.de => Err(Refus::RESERVE),
            _ => Ok(e),
        }
    }

    /// Hote : verifier, puis porter a qui de droit. `e.de` vient de la liaison.
    fn trancher(&mut self, e: HnhEvenement) -> Result<(), Refus> {
        let mut e = self.controler(e)?;
        if e.sorte == EV_DEGATS {
            e.force = self.degats(&e)?;
            if let Some(j) = self.juge.as_mut().filter(|_| (e.vers as usize) < JOUEURS && e.vers != self.chef) {
                j.degats(&e, self.maintenant);
            }
        }
        if famille(&e) == FAMILLE_HOTE && let Some(j) = &mut self.juge {
            for vers in (0..JOUEURS as u32).filter(|p| *p != self.chef && self.presents & (1 << p) != 0 && (e.vers == TOUS || e.vers == *p)) {
                j.action(&HnhEvenement { vers, ..e }, self.maintenant);
            }
        }
        if e.sorte == EV_MONTER && e.de != self.chef && !self.liaisons[e.de as usize].demandes.prendre(self.maintenant) {
            return Err(Refus::TROP_SOUVENT);
        }
        // L'hote compte les siens comme chaque invite compte les siens ; ceux d'un invite, avec de quoi rattraper une coupure.
        let comptes = if e.de == self.chef { &mut self.comptes } else { &mut self.liaisons[e.de as usize].comptes };
        comptes.prendre(&e, self.maintenant)?;
        if famille(&e) == FAMILLE_PRISE { self.prendre(&e)?; }
        self.asseoir(&e);
        self.retenir(&e);
        for p in (0..JOUEURS as u32).filter(|p| *p != e.de && (e.vers == TOUS || e.vers == *p)) {
            if !self.regarde(&e, p) {
                continue;
            }
            if p == self.chef { self.annoncer(e) } else { self.liaisons[p as usize].poser(Element::Evenement(e)) }
        }
        Ok(())
    }

    /// Ce que celui qui arrivera plus tard devra savoir : l'heure, le temps qu'il fait, la mission, ce qui est casse. Un invite le retient aussi, et les
    /// voitures prises a la foule : l'hote de tout a l'heure, c'est peut-etre lui.
    fn retenir(&mut self, e: &HnhEvenement) {
        if e.de == self.chef && e.vers == TOUS && [EV_METEO, EV_HEURE, EV_MISSION].contains(&e.sorte) {
            self.monde[(e.sorte - EV_METEO) as usize] = Some(*e);
        }
        if famille(e) == FAMILLE_DEGAT && e.vers == TOUS && e.a & DEGAT_FOULE == 0 && let Some(f) = self.vehicules.get_mut(&(e.a as u32)) {
            retenir(&mut f.casses, *e);
        }
        if famille(e) == FAMILLE_PRISE && !self.hote {
            // Il a tranche : son mot remplace le mien.
            if Some(e.de) != self.place { self.prises.retain(|p| p.0 != e.a); }
            let _ = self.prendre(e);
        }
    }

    /// Le nouvel hote me redit ce qu'il sait, a son nom : mon jeu n'a pas a le refaire.
    fn deja_su(&self, e: &HnhEvenement) -> bool {
        let meme = |a: &HnhEvenement| HnhEvenement { de: e.de, ..*a } == *e;
        self.monde.iter().flatten().any(meme) || self.vehicules.values().any(|f| f.casses.iter().any(meme))
    }

    /// La force qui passe : ni de l'autre bout de la carte, ni plus qu'un joueur ne peut en infliger.
    fn degats(&mut self, e: &HnhEvenement) -> Result<f32, Refus> {
        let portee = if e.a >> 32 == GENRE_COUP { PORTEE_COUP_M } else { PORTEE_TIR_M };
        // Le jeu n'applique jamais un degat adresse a tous. Qui ne dit pas ou il est ne blesse personne.
        if e.vers != TOUS && self.distance(e.de, e.vers).is_none_or(|d| d > portee) {
            return Err(Refus::TROP_LOIN);
        }
        let voulue = f64::from(e.force);
        let passe = self.liaisons[e.de as usize].degats.prendre_au_plus(voulue, self.maintenant);
        if passe < voulue.min(1.0) { Err(Refus::TROP_DE_DEGATS) } else { Ok(passe as f32) }
    }

    /// Entre deux joueurs, d'apres l'hote ; `None` : l'un des deux n'a encore rien dit.
    fn distance(&self, a: u32, b: u32) -> Option<f32> {
        let commun = self.horloge_hote.commun(self.maintenant);
        let ou = |p: u32| if p == self.chef { self.mon_etat.as_ref().map(|m| m.valeur.pos) } else { self.joueurs[p as usize].lire(commun).map(|e| e.pos) };
        let (p, q) = (ou(a)?, ou(b)?);
        Some((0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>().sqrt())
    }

    // ---- envoi

    /// A appeler toutes les 5 ms environ.
    pub fn a_envoyer(&mut self, maintenant_ms: u64) -> Vec<Envoi> {
        let ecoule = maintenant_ms.saturating_sub(self.maintenant).min(1000) as f64;
        self.maintenant = self.maintenant.max(maintenant_ms);
        let maintenant = self.maintenant;
        // Ce PC s'est arrete un moment : les autres n'y sont pour rien. Lire d'abord ce qu'ils ont dit pendant ce temps, juger ensuite.
        if self.tour != 0 && maintenant > self.tour + ARRET_MS {
            self.prochains_maitres = maintenant + 2 * MAITRES_MS;
        }
        self.tour = maintenant;
        for p in 0..JOUEURS {
            if self.attendus[p].is_some_and(|fin| maintenant >= fin) { self.depart(p as u32, maintenant); }
        }
        if !self.hote { self.liaisons[MOYEU].horloge.glisser(ecoule); }
        self.oublier_les_dits();
        let commun = self.horloge().commun(maintenant);
        self.joueurs.iter_mut().for_each(|t| {
            t.glisser(ecoule);
            t.attendre(commun, ecoule);
        });
        self.vehicules.values_mut().for_each(|f| {
            f.tampon.glisser(ecoule);
            f.tampon.attendre(commun, ecoule);
        });
        self.copies.glisser(ecoule);
        self.copies.purger(maintenant);
        self.foules.iter_mut().for_each(|f| f.purger(maintenant));
        // Cette place suit un autre maitre depuis un moment : ce qu'elle montrait de ma foule ne vaut plus rien.
        for p in 0..JOUEURS {
            if self.montres[p].as_ref().is_some_and(|m| maintenant > m.2 + 5000 && self.maitre(p as u32) != Some(m.0)) { self.montres[p] = None; }
        }
        if self.place.is_some() && self.horloge().connue() {
            self.dire_mon_etat();
            self.dire_mes_vehicules();
            if !self.hote { self.redire_les_miennes(); }
            self.dire_mon_budget();
            self.dire_ma_montre();
            if self.hote {
                self.reposer();
                if self.arbitre && maintenant >= self.lu + JEU_MUET_MS { self.juger_sans_le_jeu(); }
            } else if !self.en_suite && maintenant < self.liaisons[MOYEU].entendu + MUET_MS {
                // L'hote parle, et de celle-la il ne dit plus rien. S'il se tait tout entier, elles restent toutes ou elles sont.
                self.vehicules.retain(|n, f| f.maj + 5000 > maintenant || self.table.occupe(*n));
            }
        }
        if self.hote && maintenant >= self.prochains_pings {
            self.prochains_pings = maintenant + 1000;
            // Relire aussi les liaisons sans réponse récente. Sinon une
            // ancienne mesure serait rediffusée indéfiniment aux invités.
            let pings = std::array::from_fn(|i| self.ping_ms(i as u32).min(9999) as u16);
            self.relayer(self.chef, Element::Pings(pings));
        }
        if self.hote {
            self.choisir_les_maitres();
        }
        let regards = self.regards();
        let mut envois = Vec::new();
        for (i, l) in self.liaisons.iter_mut().enumerate().filter(|(_, l)| l.active && !l.suspendue) {
            l.regler(maintenant);
            let du = (!self.hote && l.frein == 0) || maintenant >= l.prochain_rapide;
            // La mesure part avec ce groupe : attendre le suivant ressemblerait à une file.
            if du && let Some(id) = l.horloge.lancer(maintenant) {
                l.poser(Element::Ping { id });
            }
            // La foule vient en dernier, dans la place que les joueurs et leurs voitures laissent.
            let mut foule = Vec::new();
            if l.sait {
                l.suivi.suivre(regards[i].as_ref().map(|r| r.0), &mut l.sur);
                if du && let Some((maitre, yeux)) = &regards[i] && (!l.rapide.is_empty() || l.suivi.presse(maintenant)) {
                    let ligne = Ligne { frein: l.frein, reste: l.pour_la_foule(), grande: l.grande, relais: self.hote && *maitre as u32 != self.chef };
                    foule = l.suivi.dire(&self.foules[*maitre], yeux, ligne, maintenant, &mut l.sur);
                }
            }
            let mut tout = 0;
            let mut ajouter = |canal, messages: Vec<Vec<u8>>| {
                tout += messages.iter().map(Vec::len).sum::<usize>();
                envois.extend(messages.into_iter().map(|octets| Envoi { vers: i as u32, canal, octets }));
            };
            if !l.sur.is_empty() && maintenant >= l.prochain_sur {
                l.prochain_sur = maintenant + GROUPE_MS;
                ajouter(Canal::Sur, message::ecrire(Canal::Sur, &mut l.ordre_sur, &std::mem::take(&mut l.sur)));
            }
            let mut joueurs = 0;
            if du && !(l.rapide.is_empty() && foule.is_empty()) {
                l.prochain_rapide = maintenant + l.rythme();
                for e in &mut l.rapide {
                    if let Element::Pong { recu, rendu, .. } = e {
                        *rendu = recu.wrapping_add((maintenant as u32).wrapping_sub(*rendu));
                    }
                }
                // D'abord le plus neuf de chacun, ensuite seulement ce qui peut attendre : sinon c'est le plus vieux qui partirait.
                let neufs = std::mem::take(&mut l.rapide);
                let neufs = if l.frein == 0 { neufs } else { plus_neufs(neufs) };
                let neufs = l.trier(neufs, &self.table, maintenant);
                joueurs = neufs.iter().map(Element::taille).sum();
                let mut elements = std::mem::take(&mut l.redites);
                if l.frein > 0 {
                    elements.clear();
                } else if l.horloge.perd(maintenant) {
                    // Redire double l'envoi. Un relais ne perd rien, mais il cesse de lire qui lui en envoie trop : ne redire que si
                    // cette ligne perd des paquets.
                    l.redites = neufs.iter().filter(|e| e.est_un_etat()).copied().collect();
                }
                elements.extend(neufs);
                elements.extend(foule);
                ajouter(Canal::Rapide, message::ecrire(Canal::Rapide, &mut l.ordre_rapide, &elements));
            }
            l.compter(joueurs, tout, ecoule);
        }
        envois
    }

    fn dire_mon_etat(&mut self) {
        let (hote, maintenant, horloge) = (self.hote, self.maintenant, if self.hote { &self.horloge_hote } else { &self.liaisons[MOYEU].horloge });
        let (Some(m), Some(moi)) = (self.mon_etat.as_mut().filter(|m| m.neuf && maintenant >= m.prochain), self.place) else { return };
        (m.neuf, m.prochain) = (false, maintenant + ENTRE_ETATS_MS);
        let mut etat = m.valeur;
        etat.temps_ms = horloge.commun(m.vu).max(0.0) as u32;
        (etat.vehicule, etat.siege) = self.table.de(moi);
        self.ordre_etat = self.ordre_etat.wrapping_add(1);
        let ordre = self.ordre_etat;
        if hote {
            self.relayer(moi, Element::Etat { place: moi as u8, generation: self.generations[moi as usize], ordre, etat });
        } else {
            self.liaisons[MOYEU].poser(Element::MonEtat { ordre, etat });
        }
    }

    fn dire_mes_vehicules(&mut self) {
        let Some(moi) = self.place else { return };
        let maintenant = self.maintenant;
        self.miens.retain(|_, m| m.vu + 5000 > maintenant);
        let mut a_dire = Vec::new();
        for (numero, m) in self.miens.iter_mut().filter(|(_, m)| m.neuf && maintenant >= m.prochain) {
            m.neuf = false;
            // Vide mais encore en mouvement, dans une pente ou poussee : aussi souvent que si quelqu'un la conduisait.
            let bouge = self.table.conducteur(*numero) == Some(moi) || !m.valeur.immobile();
            m.prochain = maintenant + if bouge { ENTRE_ETATS_MS } else { REPOS_MS };
            if self.proprietaires.de(*numero).place == moi {
                a_dire.push((m.valeur, m.vu));
            }
        }
        for (vehicule, vu) in a_dire {
            let vehicule = HnhVehicule { temps_ms: self.commun(vu), fait_foi: moi, ..vehicule };
            self.ordre_vehicules = self.ordre_vehicules.wrapping_add(1);
            let ordre = self.ordre_vehicules;
            if self.hote {
                self.deposer(moi, ordre, vehicule);
            } else {
                self.dire_la_voiture(TOUS, ordre, vehicule);
                self.garder_la_mienne(vehicule);
            }
        }
    }

    // ---- ce que chaque PC porte et montre

    fn dire_mon_budget(&mut self) {
        let Some(moi) = self.place.filter(|_| self.mon_budget != self.budget_dit && self.maintenant >= self.prochain_budget) else { return };
        (self.budget_dit, self.prochain_budget) = (self.mon_budget, self.maintenant + PARTAGE_MS);
        self.budgets[moi as usize] = self.mon_budget;
        self.relayer(if self.hote { moi } else { TOUS }, Element::Budget { place: moi as u8, budget: self.mon_budget });
    }

    /// Au seul maitre de ma rue. Quand il change, ses numeros ne veulent plus rien dire : j'attends que mon jeu parle de la nouvelle.
    fn dire_ma_montre(&mut self) {
        let Some(moi) = self.place else { return };
        let maitre = self.maitre(moi).filter(|m| *m != moi);
        if self.montre_dite.as_ref().is_some_and(|d| Some(d.0) != maitre) {
            (self.ma_montre, self.montre_dite) = (None, None);
        }
        let (Some(maitre), Some(liste)) = (maitre, &self.ma_montre) else { return };
        if self.maintenant < self.prochaine_montre || self.montre_dite.as_ref().is_some_and(|d| d.1 == *liste) { return; }
        let mut numeros = [0; MONDE_LIRE];
        numeros[..liste.len()].copy_from_slice(liste);
        let e = Element::Montre { place: moi as u8, maitre: maitre as u8, combien: liste.len() as u8, numeros };
        self.montre_dite = Some((maitre, liste.clone()));
        self.prochaine_montre = self.maintenant + PARTAGE_MS;
        self.liaisons[if self.hote { maitre as usize } else { MOYEU }].poser(e);
    }

    /// Ce que mon PC sait montrer. Le dire souvent ne coute rien : il ne part que s'il change, une fois par seconde au plus.
    pub fn dire_budget(&mut self, mien: HnhBudget) {
        self.mon_budget = mien.borne();
    }

    /// Le plus petit budget de ceux qui partagent ma rue, moi compris, et combien nous sommes ; seul : 0, et le mien. Qui n'a rien dit, ou dont le
    /// jeu se tait depuis deux secondes, ne compte pas. `None` : pas encore en ligne.
    pub fn budget(&self, maintenant_ms: u64) -> Option<(u32, HnhBudget)> {
        let moi = self.place.filter(|_| self.horloge().connue())?;
        let (rue, commun) = (self.maitre(moi).unwrap_or(moi), self.horloge().commun(maintenant_ms));
        let vivant = |p: u32| self.joueurs[p as usize].dernier().is_some_and(|e| commun - f64::from(e.temps_ms) < SANS_ETAT_MS);
        let autres = (0..JOUEURS as u32).filter(|p| *p != moi && self.present(*p) && self.maitre(*p) == Some(rue) && vivant(*p));
        let dits: Vec<HnhBudget> = autres.map(|p| self.budgets[p as usize]).filter(HnhBudget::dit).collect();
        let tous = dits.iter().copied().chain(Some(self.mon_budget).filter(HnhBudget::dit)).reduce(HnhBudget::commun);
        Some((if dits.is_empty() { 0 } else { dits.len() as u32 + 1 }, tous.unwrap_or_default()))
    }

    /// Les numeros de la foule de mon maitre que mon jeu montre vraiment.
    pub fn dire_montre(&mut self, numeros: &[u16]) -> Result<(), Refus> {
        self.place.ok_or(Refus::PAS_EN_LIGNE)?;
        if numeros.len() > MONDE_LIRE {
            return Err(Refus::HORS_BORNES);
        }
        self.ma_montre = Some(numeros.iter().copied().filter(|n| *n != 0).collect::<BTreeSet<u16>>().into_iter().collect());
        Ok(())
    }

    /// Chez le maitre : ce que cette place montre de ma foule, dans l'ordre. `None` : elle ne l'a pas encore dit, ou elle n'en depend pas.
    pub fn montre(&self, place: u32) -> Option<&[u16]> {
        let moi = self.place.filter(|m| (place as usize) < JOUEURS && *m != place && self.maitre(place) == Some(*m))?;
        self.montres.get(place as usize)?.as_ref().filter(|m| m.0 == moi).map(|m| m.1.as_slice())
    }

    /// Une ligne pour le journal : ce qui est arrive de chaque place depuis l'appel d'avant. Vide : personne d'autre ici.
    pub fn journal(&mut self, maintenant_ms: u64) -> String {
        let autres = self.place.map_or(0, |moi| self.presents & !(1 << moi));
        let mesures = self.cadences.ligne(autres, maintenant_ms);
        if autres == 0 || mesures.is_empty() {
            return String::new();
        }
        let mut texte = format!("hnh_serveur1170 amis={}", autres.count_ones());
        if let Some((_, b)) = self.budget(maintenant_ms).filter(|(_, b)| b.dit()) {
            // Les paliers de la charte : bas 16 pietons, moyen 24, haut 40.
            texte += &format!(" budget={}", if b.pietons >= 40 { 2 } else { u8::from(b.pietons >= 24) });
        }
        let gene = self.liaisons.iter().filter(|l| l.active).map(|l| l.frein).max().unwrap_or(0);
        texte + &format!(" frein={gene}") + &mesures
    }

    // ---- le jeu d'ici

    /// `vu_ms` : l'instant que cet etat decrit, a l'horloge de `maintenant_ms`. `temps_ms` est ignore : le noyau y met l'heure commune.
    pub fn poser_etat(&mut self, e: &HnhEtat, vu_ms: u64) -> Result<(), Refus> {
        let valeur = regles::etat(*e).ok_or(Refus::HORS_BORNES)?;
        if self.mon_etat.as_ref().is_some_and(|m| m.vu > vu_ms) { return Ok(()); }
        let prochain = self.mon_etat.as_ref().map_or(0, |m| m.prochain);
        self.mon_etat = Some(Mien { valeur, vu: vu_ms, neuf: true, prochain });
        Ok(())
    }

    /// Meme heure que `poser_etat`. Envoye seulement si c'est a moi de dire ou il est.
    pub fn poser_vehicule(&mut self, v: &HnhVehicule, vu_ms: u64) -> Result<(), Refus> {
        let valeur = regles::vehicule(*v).ok_or(Refus::HORS_BORNES)?;
        // Vide, et son dernier conducteur n'en dit plus rien : son jeu l'a oubliee. Celui de l'hote la decrit, elle est a lui.
        let muette = |f: &Fiche| self.maintenant.saturating_sub(f.dite) >= REPOS_MUET_MS;
        if self.hote && self.autorite(v.numero) != self.chef && self.table.conducteur(v.numero).is_none() && self.vehicules.get(&v.numero).is_some_and(muette) {
            self.confier(v.numero, self.chef);
        }
        if self.place != Some(self.autorite(v.numero)) { return Ok(()); }
        if self.miens.get(&v.numero).is_some_and(|m| m.vu > vu_ms) { return Ok(()); }
        if self.miens.len() >= VEHICULES && !self.miens.contains_key(&v.numero) {
            return Err(Refus::TROP_SOUVENT);
        }
        let prochain = self.miens.get(&v.numero).map_or(0, |m| m.prochain);
        self.miens.insert(v.numero, Mien { valeur, vu: vu_ms, neuf: true, prochain });
        Ok(())
    }

    pub fn poser_evenement(&mut self, e: &HnhEvenement) -> Result<(), Refus> {
        let de = self.place.ok_or(Refus::PAS_EN_LIGNE)?;
        let e = regles::evenement(HnhEvenement { de, ..*e }).ok_or(Refus::HORS_BORNES)?;
        if !self.seau_evenements.prendre(self.maintenant) {
            return Err(Refus::TROP_SOUVENT);
        }
        if self.hote {
            self.trancher(e)?;
        } else {
            let e = self.controler(e)?;
            self.comptes.prendre(&e, self.maintenant)?;
            self.asseoir(&e);
            self.retenir(&e);
            self.liaisons[MOYEU].poser(Element::Evenement(e));
        }
        if durable(&e) { self.dits.push_back((self.maintenant, e)); }
        Ok(())
    }

    /// Diagnostic ponctuel de la source, y compris si le dernier état ne peut plus être affiché.
    pub fn age_etat_ms(&self, place: u32, maintenant_ms: u64) -> Option<u32> {
        if place as usize >= JOUEURS || Some(place) == self.place || !self.present(place) || !self.horloge().connue() {
            return None;
        }
        self.joueurs[place as usize].age_source(self.horloge().commun(maintenant_ms))
    }

    /// Lisse, environ 100 ms en retard, date a l'heure commune. `None` : ma place, personne, ou plus rien de frais depuis 1 s.
    pub fn lire_etat(&self, place: u32, maintenant_ms: u64) -> Option<HnhEtat> {
        if Some(place) == self.place || !self.present(place) || !self.horloge().connue() {
            return None;
        }
        let mut vu = self.joueurs[place as usize].afficher(self.horloge().commun(maintenant_ms))?;
        // La pose est interpolée, le droit d'occuper un siège ne l'est pas.
        (vu.vehicule, vu.siege) = self.table.de(place);
        Some(vu)
    }

    /// Ou est ce joueur, moi compris : pour juger, pas pour montrer.
    pub fn ou_est(&self, place: u32, maintenant_ms: u64) -> Option<HnhEtat> {
        if Some(place) != self.place {
            return self.lire_etat(place, maintenant_ms);
        }
        self.mon_etat.as_ref().filter(|m| m.vu + 1000 > maintenant_ms).map(|m| m.valeur)
    }

    /// Tous les vehicules partages. Ceux qui dependent de moi (`fait_foi` = ma place) sont rendus tels que mon jeu les a poses. Leur proprietaire se
    /// tait ou vient de changer : la voiture s'arrete a sa derniere place, elle ne disparait pas.
    pub fn lire_vehicules(&self, maintenant_ms: u64) -> Vec<HnhVehicule> {
        let Some(moi) = self.place.filter(|_| self.horloge().connue()) else { return Vec::new() };
        let commun = self.horloge().commun(maintenant_ms);
        let lire = |(numero, f): (&u32, &Fiche)| {
            let fait_foi = self.autorite(*numero);
            let mien = self.miens.get(numero).filter(|m| fait_foi == moi && m.vu + 1000 > maintenant_ms);
            let v = match mien {
                Some(m) => HnhVehicule { temps_ms: self.commun(m.vu), ..m.valeur },
                None => f.tampon.voiture(commun, true)?,
            };
            Some(HnhVehicule { fait_foi, ..v })
        };
        self.vehicules.iter().filter_map(lire).collect()
    }

    pub fn evenement(&mut self) -> Option<HnhEvenement> {
        self.lu = self.maintenant;
        self.evenements.pop_front()
    }

    pub fn place(&self) -> Option<u32> {
        self.place
    }

    /// La place de l'hote du moment.
    pub fn chef(&self) -> u32 {
        self.chef
    }

    /// Un bit par place.
    pub fn presents(&self) -> u32 {
        self.presents
    }

    /// Le rythme de chaque liaison d'ici, deux bits par place : 0 normal, 3 le plus lent. Diagnostic seulement.
    pub fn freins(&self) -> u32 {
        self.liaisons.iter().enumerate().filter(|(_, l)| l.active).map(|(i, l)| (l.frein as u32) << (2 * self.au_bout(i))).sum()
    }

    /// Qui a dit que son jeu sait partager le monde, un bit par place : l'hôte le sait de chacun, un invité ne le sait que de l'hôte.
    pub fn savent(&self) -> u32 {
        self.liaisons.iter().enumerate().filter(|(i, l)| l.sait && self.present(self.au_bout(*i))).map(|(i, _)| 1 << self.au_bout(i)).sum()
    }

    /// La place de celui qui est au bout de cette liaison.
    fn au_bout(&self, i: usize) -> u32 {
        if self.hote { i as u32 } else { self.chef }
    }

    /// L'aller-retour entre cette place et l'hôte. Zéro si inconnu ou périmé.
    pub fn ping_ms(&self, place: u32) -> u32 {
        if self.hote {
            return self.liaisons.get(place as usize).filter(|l| l.active).map_or(0, |l| l.horloge.ping_ms(self.maintenant));
        }
        if !self.liaisons[MOYEU].active {
            return 0;
        }
        if place == self.chef || Some(place) == self.place {
            return self.liaisons[MOYEU].horloge.ping_ms(self.maintenant);
        }
        if !self.present(place) || self.liste_pings.is_none_or(|(_, vu)| self.maintenant.saturating_sub(vu) >= PING_VALIDE_MS) {
            return 0;
        }
        u32::from(self.pings[place as usize])
    }
}

/// La famille d'un message entre deux jeux ; 0 : ce n'en est pas un.
fn famille(e: &HnhEvenement) -> u32 {
    if e.sorte == EV_MESSAGE { e.numero >> 16 } else { 0 }
}

/// Il ne vaut qu'a l'instant : plus tard, il ne se montre plus.
fn passager(e: &HnhEvenement) -> bool {
    matches!(e.sorte, EV_COUP | EV_TIR | EV_DEGATS) || matches!(famille(e), FAMILLE_COUP | FAMILLE_BLESSURE | FAMILLE_GESTE)
}

/// Il change quelque chose pour de bon, et personne ne le redira de lui-meme. Les sieges se remettent d'accord a part (`continuer`).
fn durable(e: &HnhEvenement) -> bool {
    e.sorte == EV_RECHERCHE || e.sorte == EV_MESSAGE && !passager(e) && !matches!(famille(e), FAMILLE_CAPACITE | FAMILLE_HOTE)
}

/// Les pieces dont parle ce degat (hnh_online_degats.hpp) : pneus, vitres et portes se nomment une a une, ou d'un masque ; un choc et les feux
/// disent tout leur etat a la fois.
fn pieces(e: &HnhEvenement) -> u32 {
    match (e.numero & 0xFFFF, (e.b >> 16 & 0xFF) as u32) {
        (2..=4, 0) => 1 << (e.b & 31),
        (2..=4, masque) => masque,
        _ => 1,
    }
}

/// Garde de quoi redire l'etat d'une voiture : pour chaque piece, la derniere nouvelle. Ainsi vingt-quatre messages au plus.
fn retenir(casses: &mut Vec<HnhEvenement>, e: HnhEvenement) {
    let genre = |c: &HnhEvenement| c.numero & 0xFFFF;
    // Trois fois mille : reparee. Ses feux restent ce qu'ils sont.
    if genre(&e) == 1 && [0, 16, 32].iter().all(|d| e.b >> d & 0xFFFF == 1000) {
        return casses.retain(|c| genre(c) == 5);
    }
    casses.push(e);
    let mut redites = [0_u32; 6];
    // De la plus neuve a la plus ancienne : celle dont tout a ete redit depuis ne sert plus.
    for i in (0..casses.len()).rev() {
        let (vues, siennes) = (&mut redites[genre(&casses[i]) as usize % 6], pieces(&casses[i]));
        let inutile = siennes & !*vues == 0;
        *vues |= siennes;
        if inutile { casses.remove(i); }
    }
}

fn mouvement(sorte: u32, place: u32) -> HnhEvenement {
    HnhEvenement { sorte, de: place, vers: TOUS, numero: place, ..HnhEvenement::default() }
}

#[cfg(test)]
mod tests_ping {
    use super::*;

    fn paquet(element: Element, ordre: u32) -> Vec<u8> {
        let mut avant = ordre.wrapping_sub(1);
        message::ecrire(Canal::Rapide, &mut avant, &[element]).remove(0)
    }

    #[test]
    fn ping_hote_perime_relaye_zero_sans_changer_les_places() {
        let mut h = Noyau::hote(0);
        h.arrivee(1, 0);
        h.arrivee(2, 0);
        let id = h.liaisons[2].horloge.lancer(0).unwrap();
        let reponse = paquet(Element::Pong { id, recu: 1035, rendu: 1035 }, 1);
        h.recevoir(2, Canal::Rapide, &reponse, 70).unwrap();
        let mut i = Noyau::invite(0);
        let mut ancien = Vec::new();
        for p in h.a_envoyer(70).into_iter().filter(|p| p.vers == 1) {
            i.recevoir(0, p.canal, &p.octets, 100).unwrap();
            if p.canal == Canal::Rapide {
                ancien = p.octets;
            }
        }
        assert_eq!((h.ping_ms(2), i.ping_ms(2)), (70, 70));
        h.recevoir(2, Canal::Rapide, &reponse, 5069).unwrap(); // redite sans mesure
        assert_eq!(h.ping_ms(2), 70);
        for p in h.a_envoyer(5070).into_iter().filter(|p| p.vers == 1) {
            i.recevoir(0, p.canal, &p.octets, 5075).unwrap();
        }
        // L'invité n'a pas encore épuisé ses propres 5 s. Le zéro vient de l'hôte.
        assert_eq!((h.ping_ms(2), i.ping_ms(2)), (0, 0));
        i.recevoir(0, Canal::Rapide, &ancien, 5080).unwrap();
        assert_eq!(i.ping_ms(2), 0);
        assert_eq!((h.presents(), i.presents()), (7, 7));
    }

    #[test]
    fn ping_invite_expire_independamment_des_paquets_repetes() {
        let mut i = Noyau::invite(0);
        i.place = Some(1);
        i.presents = 7;
        let id = i.liaisons[0].horloge.lancer(0).unwrap();
        let reponse = paquet(Element::Pong { id, recu: 1040, rendu: 1040 }, 1);
        let liste = paquet(Element::Pings([0, 10, 4799, 0]), u32::MAX);
        i.recevoir(0, Canal::Rapide, &reponse, 80).unwrap();
        i.recevoir(0, Canal::Rapide, &liste, 120).unwrap();
        i.recevoir(0, Canal::Rapide, &liste, 5079).unwrap();
        assert_eq!((i.ping_ms(0), i.ping_ms(1), i.ping_ms(2)), (80, 80, 4799));
        let _ = i.a_envoyer(5080);
        assert_eq!((i.ping_ms(0), i.ping_ms(1), i.ping_ms(2)), (0, 0, 4799));
        let _ = i.a_envoyer(5120);
        assert_eq!(i.ping_ms(2), 0);
        i.recevoir(0, Canal::Rapide, &paquet(Element::Pings([0, 0, 85, 0]), 0), 5130).unwrap();
        assert_eq!(i.ping_ms(2), 85);
        i.depart(0, 5131);
        assert_eq!((i.ping_ms(0), i.ping_ms(2), i.ping_ms(u32::MAX)), (0, 0, 0));
    }
}

#[cfg(test)]
mod tests_releve {
    use super::*;
    fn siege(joueur: u32, numero: u32, siege: i32, monte: bool) -> HnhEvenement {
        let b = Mot { siege, joueur, passagers: 3, reponse: monte, accorde: monte }.ecrire();
        HnhEvenement {
            sorte: if monte { EV_MONTER } else { EV_DESCENDRE },
            de: if monte { 0 } else { joueur }, vers: TOUS, numero, a: 10, b, ..Default::default()
        }
    }
    fn auto(t: u32, x: f32, auteur: u32) -> HnhVehicule {
        HnhVehicule { numero: 1, modele: 10, temps_ms: t, pos: [x, 0., 0.], orientation: [0., 0., 0., 1.], fait_foi: auteur, ..Default::default() }
    }
    #[test]
    fn sortie_precedente_ne_libere_pas_le_nouveau_siege() {
        let mut h = Noyau::hote(0);
        h.arrivee(1, 0);
        h.asseoir(&siege(1, 1, -1, true));
        h.asseoir(&siege(1, 2, -1, true));
        h.asseoir(&siege(1, 1, -1, false));
        h.asseoir(&siege(1, 2, 0, false));
        assert_eq!(h.table.de(1), (2, -1));
        h.asseoir(&siege(1, 2, -1, false));
        assert_eq!(h.table.de(1), (0, 0));
    }
    /// Le volant change de mains : pas un instant sans voiture, jamais une pose de l'ancien. Vide, elle reste a celui qui l'a laissee.
    #[test]
    fn passage_de_volant_sans_trou_et_sans_rejouer_la_pose_precedente() {
        let mut h = Noyau::hote(0);
        h.arrivee(1, 0);
        h.arrivee(2, 0);
        h.poser_vehicule(&auto(1000, 0., 0), 0).unwrap();
        h.a_envoyer(0);
        h.asseoir(&siege(1, 1, -1, true));
        let v = h.lire_vehicules(10);
        assert_eq!((v[0].fait_foi, v[0].pos[0]), (1, 0.), "accordee, pas encore decrite : elle est toujours la");
        h.deposer(1, 727, auto(1020, 4., 1));
        h.asseoir(&siege(2, 1, -1, true));
        h.deposer(1, 728, auto(1030, 300., 1));
        assert!(!h.ranger(999, auto(1040, 300., 1)));
        let v = h.lire_vehicules(60);
        assert!(v[0].fait_foi == 2 && (0. ..=4.).contains(&v[0].pos[0]), "{:?}", v[0].pos);
        h.deposer(2, 1, auto(1055, 6., 2));
        let v = h.lire_vehicules(400);
        assert_eq!((v[0].fait_foi, v[0].pos[0]), (2, 6.));
        h.asseoir(&siege(2, 1, -1, false));
        assert_eq!(h.lire_vehicules(410)[0].fait_foi, 2, "il descend : elle est encore a lui");
        h.deposer(2, 2, auto(1420, 7., 2));
        h.poser_vehicule(&auto(1500, 100., 0), 500).unwrap();
        h.a_envoyer(505);
        assert_eq!(h.lire_vehicules(700)[0].pos[0], 7., "l'hote n'en decide plus");
        h.depart(2, 710);
        let v = h.lire_vehicules(720);
        assert_eq!((v[0].fait_foi, v[0].pos[0]), (0, 7.), "il quitte la partie : l'hote la reprend ou elle est");
    }
    /// `HNH_PROPRIETAIRE=0` : la regle d'avant, sans le trou d'avant.
    #[test]
    fn regle_d_avant_sans_trou() {
        let mut h = Noyau::hote(0);
        h.vide_a_l_hote();
        h.arrivee(1, 0);
        h.asseoir(&siege(1, 1, -1, true));
        h.deposer(1, 1, auto(1020, 4., 1));
        h.asseoir(&siege(1, 1, -1, false));
        let v = h.lire_vehicules(300);
        assert_eq!((v[0].fait_foi, v[0].pos[0]), (0, 4.));
    }
    /// Un ami monte derriere, dans une voiture que lui seul a : c'est lui qui dit ou elle est, pas l'hote qui ne l'a jamais vue.
    #[test]
    fn un_taxi_de_sa_rue_est_a_lui() {
        let mut h = Noyau::hote(0);
        h.arrivee(2, 0);
        h.asseoir(&siege(2, 6, 1, true));
        assert_eq!(h.autorite(6), 2);
        h.deposer(2, 1, HnhVehicule { numero: 6, ..auto(1010, 3., 2) });
        assert_eq!(h.lire_vehicules(200)[0].pos[0], 3.);
        // Un autre monte a cote : la voiture est connue, elle ne change pas de mains.
        h.arrivee(3, 200);
        h.asseoir(&siege(3, 6, 0, true));
        assert_eq!(h.autorite(6), 2);
        h.asseoir(&siege(3, 6, -1, true));
        assert_eq!(h.autorite(6), 3, "il prend le volant");
    }
    #[test]
    fn une_pose_isolee_ne_rajeunit_pas_et_repart_sans_ancien_paquet() {
        let mut h = Noyau::hote(0);
        h.arrivee(1, 0);
        h.asseoir(&siege(1, 1, -1, true));
        h.deposer(1, 11, HnhVehicule { vitesse: [20., 0., 0.], ..auto(1010, 0., 1) });
        let en_route = h.lire_vehicules(220)[0];
        assert!((1010..1260).contains(&en_route.temps_ms) && en_route.pos[0] > 0.);
        for t in [450, 900, 2000, 5000] {
            let figee = h.lire_vehicules(t)[0];
            assert_eq!(figee.temps_ms, 1260);
            assert_eq!(figee.vitesse, [0.; 3]);
            assert_eq!(figee.pos, [5., 0., 0.]);
        }
        h.deposer(1, 10, auto(5990, 999., 1));
        assert_eq!(h.lire_vehicules(5100)[0].temps_ms, 1260);
        h.deposer(1, 12, auto(6100, 7., 1));
        let retour = h.lire_vehicules(5300)[0];
        assert!(retour.temps_ms >= 6100);
        assert_eq!(retour.pos[0], 7.);
    }
    #[test]
    fn meme_place_reconnectee_nouveau_compteur() {
        let mut h = Noyau::hote(0);
        h.arrivee(1, 0);
        h.asseoir(&siege(1, 1, -1, true));
        h.deposer(1, 8282, auto(1010, 1., 1));
        h.depart(1, 20);
        h.arrivee(1, 30);
        h.asseoir(&siege(1, 1, -1, true));
        h.deposer(1, 1, auto(1040, 5., 1));
        assert_eq!(h.lire_vehicules(300)[0].pos[0], 5.);
    }
    #[test]
    fn epave_sans_vitesse_et_sans_interpolation_avec_le_vehicule_suivant() {
        let mut h = Noyau::hote(0);
        h.deposer(0, 1, auto(1000, 1., 0));
        let epave = HnhVehicule { drapeaux: DETRUIT, vitesse: [55., 0., 0.], rotation: [0., 0., 8.], gaz: 1., ..auto(1040, 3., 0) };
        h.deposer(0, 2, epave);
        let v = h.lire_vehicules(300)[0];
        assert_eq!((v.pos[0], v.vitesse, v.rotation, v.gaz), (3., [0.;3], [0.;3], 0.));
        h.deposer(0, 3, HnhVehicule { modele: 11, ..auto(1300, 15., 0) });
        let v = h.lire_vehicules(305)[0];
        assert_eq!((v.modele, v.pos[0], v.drapeaux), (11, 15., 0));
    }
    #[test]
    fn perte_de_pose_en_virage_sans_recul_a_la_fin_de_prediction() {
        let mut t = Tampon::new();
        let v = HnhVehicule { vitesse: [30., 0., 0.], rotation: [0., 0., 0.5], gaz: 1., ..auto(1000, 0., 0) };
        assert!(t.ajouter(1, v, 1100.));
        let mut dernier = 0.;
        for instant in 1100..=1390 {
            let e = t.afficher(f64::from(instant)).unwrap();
            let x = e.pos[0] + e.vitesse[0] * 0.1;
            assert!(x >= dernier - 0.001);
            dernier = x;
            assert!((e.orientation.iter().map(|q| q*q).sum::<f32>() - 1.).abs() < 1e-5);
        }
        let v = t.afficher(1400.).unwrap();
        assert!(v.orientation[2] > 0.05 && v.pos[1] > 0.);
        assert_eq!((v.vitesse, v.rotation, v.gaz), ([0.;3], [0.;3], 0.));
    }
}
