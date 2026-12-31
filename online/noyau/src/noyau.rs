// SPDX-License-Identifier: GPL-3.0-or-later
//! L'hote relaie et verifie ; l'invite propose. La place d'un joueur vient toujours de la liaison, jamais d'un message.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::horloge::{Horloge, PING_VALIDE_MS, Seau};
use crate::lissage::Tampon;
use crate::message::{self, Element};
use crate::monde::{Copies, Foule, Maitres, Suivi, maitre_de};
use crate::sieges::{Mot, Table};
use crate::{
    Canal, DETRUIT, EN_MISSION, EV_ARRIVEE, EV_COUP, EV_DEGATS, EV_DEPART, EV_DESCENDRE, EV_HEURE, EV_MESSAGE, EV_METEO, EV_MISSION, EV_MONTER, EV_TIR,
    Envoi, FAMILLE_CAPACITE, FAMILLE_COUP, FAMILLE_HOTE, GENRE_COUP, HnhEtat, HnhEvenement, HnhMonde, HnhVehicule, JOUEURS, Juge, MAITRES_INCONNUS,
    MONDE_MAX, Refus, TOUS, VEHICULES, regles,
};

/// Un etat (moi, la voiture que je conduis) part des que le jeu l'a pose, 40 fois par seconde au plus. Le jeu en pose 25 a 30.
const ENTRE_ETATS_MS: u64 = 25;
/// Un vehicule que personne ne conduit : 5 fois par seconde.
const REPOS_MS: u64 = 200;
/// L'hote groupe ce qu'il relaie, chacun groupe ses evenements : 67 messages par seconde au plus, l'autre en accepte 120.
const GROUPE_MS: u64 = 15;
/// Quand la ligne prend du retard, envoyer autant ne fait qu'allonger la file : seul le plus neuf part, vingt fois par seconde, puis
/// huit, puis quatre. Peu de nouvelles fraîches se montrent bien ; soixante vieilles de deux secondes figent tout le monde.
const RYTHMES_MS: [u64; 4] = [GROUPE_MS, 50, 120, 250];
/// L'attente en trop qui fait passer au rythme suivant, puis celle où la file est considérée vide.
const FILE_MS: [f64; 3] = [120.0, 250.0, 900.0];
const FILE_VIDE_MS: f64 = 90.0;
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
/// Degats qu'un joueur peut infliger : d'un coup, puis par seconde (1000 : toute la sante).
const DEGATS_COUP: f64 = 2000.0;
const DEGATS_SECONDE: f64 = 1000.0;
/// Le jeu de la victime est plus strict (15 m et 531 m, retard compris) : ici, seul l'impossible est arrete.
const PORTEE_COUP_M: f32 = 30.0;
const PORTEE_TIR_M: f32 = 600.0;
/// Avec un juge : la voiture est la ou est son conducteur, a un retard pres. Vide, elle depend de l'hote (`autorite`).
const VOITURE_M: f32 = 150.0;
/// Ce que ma version sait faire, dit a l'autre des le debut : `numero`, et le bit 0 de `a`, le monde partage.
const HC: u32 = FAMILLE_CAPACITE << 16 | 1;
const SAIT_LE_MONDE: u64 = 1;
/// L'hote refait le tour des maitres a ce rythme. Un datagramme se perd : un changement se dit trois fois de suite, puis chaque seconde.
const MAITRES_MS: u64 = 200;
const REDIRE_MAITRES_MS: (u64, u64) = (100, 1000);
/// Sans nouvelle des maitres depuis ce temps, chacun reprend sa propre foule.
const MAITRES_VALIDES_MS: u64 = 3500;
/// Un jeu muet depuis ce temps ne montre plus de monde a personne ; plus court, c'est une coupure, et son dernier etat suffit.
const SANS_ETAT_MS: f64 = 2000.0;
/// Une ligne bouchee depuis ce temps ne porte plus de foule : ce joueur reprend la sienne.
const BOUCHEE_MS: u64 = 3000;
/// Les coups sur la foule d'un autre : une rafale de mitraillette, une voiture dans la foule. D'un coup, puis par seconde.
const COUPS: (f64, f64) = (40.0, 20.0);
const FORCES: (f64, f64) = (10_000.0, 5_000.0);

struct Liaison {
    active: bool,
    horloge: Horloge,
    seau_rapide: Seau,
    seau_sur: Seau,
    seau_evenements: Seau,
    degats: Seau,
    demandes: Seau,
    coups: Seau,
    forces: Seau,
    /// Sa version connait les elements du monde partage. Rien de neuf ne part vers qui ne l'a pas dit : il refuserait tout le message.
    sait: bool,
    suivi: Suivi,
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
}

impl Liaison {
    fn new(active: bool, maintenant: u64) -> Self {
        Self {
            active,
            horloge: Horloge::default(),
            seau_rapide: Seau::new(400.0, 300.0, maintenant),
            seau_sur: Seau::new(480.0, 120.0, maintenant),
            seau_evenements: Seau::new(EVENEMENTS_COUP + EVENEMENTS_SECONDE * RATTRAPAGE_S, EVENEMENTS_SECONDE * 1.1, maintenant),
            degats: Seau::new(DEGATS_COUP, DEGATS_SECONDE, maintenant),
            demandes: Seau::new(DEMANDES_COUP, DEMANDES_SECONDE, maintenant),
            coups: Seau::new(COUPS.0 + COUPS.1 * RATTRAPAGE_S, COUPS.1 * 1.1, maintenant),
            forces: Seau::new(FORCES.0 + FORCES.1 * RATTRAPAGE_S, FORCES.1 * 1.1, maintenant),
            sait: false,
            suivi: Suivi::default(),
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
        }
    }
    fn poser(&mut self, e: Element) {
        if self.active && (self.sait || !e.est_neuf()) {
            match e.canal() {
                Canal::Sur => self.sur.push(e),
                Canal::Rapide if self.rapide.len() < ATTENTE_MAX => self.rapide.push(e),
                Canal::Rapide => {}
            }
        }
    }
    /// Le rythme suit ce que nos envois attendent vraiment. Il baisse tout de suite, et ne remonte que la file vide.
    fn regler(&mut self, maintenant: u64) {
        let (attente, derniere) = self.horloge.attentes(maintenant);
        // Un seul long retard ralentit déjà d'un cran ; deux de suite, ce n'est plus un hasard.
        let voulu = FILE_MS.iter().filter(|seuil| attente > **seuil).count().max(usize::from(derniere > FILE_MS[1]));
        if voulu > self.frein {
            let rechute = self.reprise.is_some_and(|a| maintenant.saturating_sub(a) < 2 * TENIR_MS.1);
            self.tenir = if rechute { (self.tenir * 2).min(TENIR_MS.1) } else { TENIR_MS.0 };
            (self.frein, self.frein_a, self.reprise) = (voulu, maintenant, None);
        } else if attente > FILE_VIDE_MS {
            self.frein_a = maintenant;
        } else if self.frein > 0 && maintenant.saturating_sub(self.frein_a) >= self.tenir {
            (self.frein, self.frein_a, self.reprise) = (self.frein - 1, maintenant, Some(maintenant));
        }
        self.bouchee = if self.frein + 1 == RYTHMES_MS.len() { self.bouchee.or(Some(maintenant)) } else { None };
    }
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
    /// Une autorité quittée ne fournit plus de poses, même pendant le passage de volant.
    releve: bool,
    maj: u64,
    prochain_repos: u64,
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
    place: Option<u32>,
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
    coups: Seau,
    forces: Seau,
    /// Derniers meteo, heure et mission : redits a qui arrive.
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
    redire_maitres: (u32, u64),
    /// Invite : ce que l'hote en a dit, l'ordre du paquet et l'heure de son arrivee.
    maitres_recus: Option<(u16, u32, u64)>,
    /// La foule de chaque maitre : la mienne, et chez l'hote celles qu'il relaie.
    foules: [Foule; JOUEURS],
    copies: Copies,
}

impl Noyau {
    pub fn hote(maintenant_ms: u64) -> Self {
        Self::new(true, maintenant_ms)
    }

    /// L'hote lui donne sa place dans son premier message Sur.
    pub fn invite(maintenant_ms: u64) -> Self {
        Self::new(false, maintenant_ms)
    }

    fn new(hote: bool, maintenant: u64) -> Self {
        Self {
            hote,
            place: hote.then_some(0),
            presents: u32::from(hote),
            generations: [0; JOUEURS],
            liaisons: std::array::from_fn(|i| Liaison::new(!hote && i == 0, maintenant)),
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
            coups: Seau::new(COUPS.0, COUPS.1, maintenant),
            forces: Seau::new(FORCES.0, FORCES.1, maintenant),
            monde: [None; 3],
            prochains_pings: maintenant,
            maintenant,
            juge: None,
            crus: [None; JOUEURS],
            sait_le_monde: true,
            maitres: Maitres::default(),
            prochains_maitres: maintenant,
            redire_maitres: (0, maintenant),
            maitres_recus: None,
            foules: std::array::from_fn(|_| Foule::default()),
            copies: Copies::default(),
        }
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
        if self.hote { &self.horloge_hote } else { &self.liaisons[0].horloge }
    }

    /// L'heure commune, celle de l'hote, a cet instant d'ici.
    pub fn commun(&self, maintenant_ms: u64) -> u32 {
        self.horloge().commun(maintenant_ms).max(0.0) as u32
    }

    fn present(&self, place: u32) -> bool {
        (place as usize) < JOUEURS && self.presents & (1 << place) != 0
    }

    /// Celui qui dit ou est ce vehicule : son conducteur, sinon l'hote.
    fn autorite(&self, numero: u32) -> u32 {
        self.table.conducteur(numero).unwrap_or(0)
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
        if !self.hote || i == 0 || i >= JOUEURS {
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
        let accueil = Element::Accueil {
            place: place as u8,
            presents: self.presents as u8,
            generations: self.generations,
            temps: self.commun(maintenant_ms),
            assis: self.table.toutes(),
        };
        self.liaisons[i].poser(accueil);
        self.dire_ce_que_je_sais(place);
        for e in self.monde.into_iter().flatten() {
            self.liaisons[i].poser(Element::Evenement(e));
        }
        self.dire_presents(place);
        self.annoncer(mouvement(EV_ARRIVEE, place));
    }

    pub fn depart(&mut self, place: u32, maintenant_ms: u64) {
        self.maintenant = self.maintenant.max(maintenant_ms);
        if self.hote {
            if place != 0 && self.present(place) {
                self.liaisons[place as usize] = Liaison::new(false, maintenant_ms);
                self.oublier(place);
                self.dire_presents(place);
                if let Some(j) = &mut self.juge {
                    j.depart(place, self.maintenant);
                }
            }
        } else if place == 0 && self.liaisons[0].active {
            self.liaisons[0].active = false;
            for p in 0..JOUEURS as u32 {
                if Some(p) != self.place && self.present(p) {
                    self.oublier(p);
                }
            }
            self.place = None;
            self.presents = 0;
            self.maitres_recus = None;
            self.foules = std::array::from_fn(|_| Foule::default());
            self.copies = Copies::default();
            self.vehicules.clear();
            self.miens.clear();
            self.mon_etat = None;
            self.table = Table::default();
        }
    }

    fn oublier(&mut self, place: u32) {
        self.presents &= !(1 << place);
        self.joueurs[place as usize] = Tampon::new();
        let avant = self.table;
        self.table.lever(place);
        self.changement_de_volant(avant);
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
        if let Some(de) = self.place.filter(|_| self.hote || self.sait_le_monde) {
            let e = HnhEvenement { sorte: EV_MESSAGE, de, vers: a_qui, numero: HC, a: SAIT_LE_MONDE, ..HnhEvenement::default() };
            self.liaisons[if self.hote { a_qui as usize } else { 0 }].poser(Element::Evenement(e));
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
                self.liaisons[de as usize].sait |= (self.hote || e.de == 0) && e.a & SAIT_LE_MONDE != 0;
            } else if e.est_neuf() {
                if !self.appliquer_monde(de, e, ordre) {
                    suite = Err(Refus::message("trop d'entites"));
                }
            } else if !self.hote {
                self.appliquer_invite(e, ordre);
            } else if matches!(e, Element::Evenement(_)) && !self.liaisons[de as usize].seau_evenements.prendre(maintenant) {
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
            Element::Monde(_) | Element::Identite { .. } | Element::Disparu { .. } => true,
            Element::Etat { .. } | Element::Pings(_) | Element::Maitres(_) | Element::Accueil { .. } | Element::Presence { .. } => !self.hote,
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
                if self.joueurs[i].ajouter(ordre, etat, self.horloge_hote.commun(self.maintenant)) {
                    self.relayer(de, Element::Etat { place: de as u8, generation: self.generations[i], ordre, etat });
                }
            }
            Element::Vehicule { ordre, vehicule } if self.a_l_heure(vehicule.temps_ms) => {
                let loin = |p: [f32; 3]| (0..3).map(|k| (p[k] - vehicule.pos[k]).powi(2)).sum::<f32>() > VOITURE_M * VOITURE_M;
                if !self.crus[i].is_some_and(loin) {
                    self.deposer(de, ordre, vehicule);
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
            Element::Accueil { place, presents, generations, temps: _, assis } => {
                if self.place.is_none() && (1..JOUEURS as u8).contains(&place) {
                    self.place = Some(u32::from(place));
                    for (p, (vehicule, siege)) in assis.into_iter().enumerate().filter(|(_, a)| a.0 != 0) {
                        self.table.asseoir(p as u32, vehicule, siege);
                    }
                    self.dire_ce_que_je_sais(0);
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
                    self.joueurs[i].ajouter(ordre, etat, commun);
                    if p == 0 {
                        self.liaisons[0].horloge.entendre(etat.temps_ms);
                    }
                }
            }
            Element::Vehicule { ordre, vehicule } if self.place.is_some() && self.relaye_a_temps(vehicule.temps_ms) => {
                self.ranger(ordre, vehicule);
            }
            Element::Ping { id } => self.repondre(0, id),
            Element::Pong { id, recu, rendu } => self.liaisons[0].horloge.reponse(id, recu, rendu, self.maintenant),
            Element::Pings(p) if self.liste_pings.is_none_or(|(ordre, _)| ordre_paquet.wrapping_sub(ordre).cast_signed() > 0) => {
                self.pings = std::array::from_fn(|i| if self.present(i as u32) { p[i].min(9999) } else { 0 });
                self.liste_pings = Some((ordre_paquet, self.maintenant));
            }
            // Une action de l'hote n'a qu'un auteur possible, meme si le relais est trompe.
            Element::Evenement(e) if self.place.is_some() && (famille(&e) != FAMILLE_HOTE || e.de == 0) => {
                self.asseoir(&e);
                self.annoncer(e);
            }
            _ => {}
        }
    }

    fn recevoir_presents(&mut self, presents: u8, generations: [u8; JOUEURS]) {
        let Some(moi) = self.place else { return };
        let presents = u32::from(presents) & 0xF | 1 | 1 << moi;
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

    /// Hote : ou est ce joueur, s'il peut partager un monde. Pas en mission, pas muet, et une ligne qui porte une foule.
    fn oeil(&self, place: usize) -> Option<[f32; 3]> {
        let commun = self.horloge_hote.commun(self.maintenant);
        let l = &self.liaisons[place];
        let (sait, etat, age) = if place == 0 {
            let m = self.mon_etat.as_ref()?;
            (self.sait_le_monde, m.valeur, self.maintenant.saturating_sub(m.vu) as f64)
        } else {
            let e = self.joueurs[place].dernier()?;
            (l.sait && l.bouchee.is_none_or(|b| self.maintenant < b + BOUCHEE_MS), e, commun - f64::from(e.temps_ms))
        };
        (sait && age < SANS_ETAT_MS && etat.drapeaux & EN_MISSION == 0).then_some(etat.pos)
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
            self.relayer(0, Element::Maitres(self.maitres.mot()));
        }
    }

    /// Ce que l'autre bout de chaque liaison regarde : la foule de qui, et d'ou.
    fn regards(&self) -> [Option<(usize, Vec<[f32; 3]>)>; JOUEURS] {
        let ou = |p: usize| if self.hote && p == 0 { self.mon_etat.as_ref().map(|m| m.valeur.pos) } else { self.joueurs[p].dernier().map(|e| e.pos) };
        std::array::from_fn(|i| {
            if self.hote {
                return self.maitres.autre(i).map(|m| (m, ou(i).into_iter().collect()));
            }
            // Ma foule passe par l'hote : il me suffit de lui dire ce que voient ceux qui en dependent.
            let moi = self.place.filter(|_| i == 0)?;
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
            Some(m) if m != moi => self.copies.lire(m as usize, self.horloge().commun(maintenant_ms), maintenant_ms),
            _ => Vec::new(),
        }
    }

    /// Un coup sur une entite : seulement chez le maitre dont je montre la foule, et sur quelque chose.
    fn coup_permis(&self, e: &HnhEvenement) -> Result<(), Refus> {
        if self.maitre(e.de) != Some(e.vers) {
            return Err(Refus::RESERVE);
        }
        let (genre, cible) = (e.numero & 0xFFFF, e.a as u32);
        if (1..=3).contains(&genre) && (1..=0xFFFF).contains(&cible) { Ok(()) } else { Err(Refus::HORS_BORNES) }
    }

    fn relayer(&mut self, sauf: u32, e: Element) {
        for (i, l) in self.liaisons.iter_mut().enumerate() {
            if i as u32 != sauf {
                l.poser(e);
            }
        }
    }

    // ---- vehicules

    /// Une place conducteur acquise ou perdue invalide aussi les poses locales
    /// en attente et les redites rapides. Ne jamais les signer du nouveau conducteur.
    fn changement_de_volant(&mut self, avant: Table) {
        if avant == self.table { return; }
        for (numero, siege) in avant.toutes().into_iter().chain(self.table.toutes()) {
            if numero == 0 || siege != -1 { continue; }
            let (de, vers) = (avant.conducteur(numero), self.table.conducteur(numero));
            if de == vers { continue; }
            self.miens.remove(&numero);
            if de.unwrap_or(0) == vers.unwrap_or(0) { continue; }
            if let Some(f) = self.vehicules.get_mut(&numero) {
                f.releve = true;
            }
            for l in &mut self.liaisons {
                let garder = |e: &Element| !matches!(e, Element::Vehicule { vehicule, .. } if vehicule.numero == numero);
                l.rapide.retain(garder);
                l.redites.retain(garder);
            }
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
                (f.auteur, f.ordre_auteur) = (auteur, ordre);
            }
            self.relayer(auteur, Element::Vehicule { ordre: numero, vehicule: v });
        }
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
        let f = self.vehicules.entry(v.numero).or_insert_with(|| Fiche {
            tampon: Tampon::new(),
            dernier: v,
            auteur: TOUS,
            ordre_auteur: 0,
            releve: false,
            maj: maintenant,
            prochain_repos: maintenant + REPOS_MS,
        });
        if f.releve || f.dernier.modele != v.modele || (f.dernier.drapeaux ^ v.drapeaux) & DETRUIT != 0 {
            if v.temps_ms <= f.dernier.temps_ms { return false; }
            // Ne pas interpoler la fin de vie d'une copie avec une nouvelle
            // voiture ni laisser une correction antérieure tirer une épave.
            f.tampon = Tampon::new();
            f.releve = false;
        }
        if !f.tampon.ajouter(ordre, v, commun) {
            return false;
        }
        if v.temps_ms >= f.dernier.temps_ms {
            f.dernier = v;
        }
        f.maj = maintenant;
        f.prochain_repos = maintenant + REPOS_MS + 100;
        true
    }

    /// Hote : un vehicule sans conducteur et que son jeu ne decrit pas reste la, immobile, pour tout le monde.
    fn reposer(&mut self) {
        let temps = self.commun(self.maintenant);
        let a_dire: Vec<u32> = self.vehicules.iter().filter(|(_, f)| f.prochain_repos <= self.maintenant).map(|(n, _)| *n).collect();
        for numero in a_dire {
            let Some(f) = self.vehicules.get(&numero) else { continue };
            if !self.table.occupe(numero) && f.dernier.drapeaux & DETRUIT != 0 {
                self.vehicules.remove(&numero);
            } else if self.table.conducteur(numero).is_none() && temps > f.dernier.temps_ms {
                let v = HnhVehicule { temps_ms: temps, vitesse: [0.0; 3], rotation: [0.0; 3], volant: 0.0, gaz: 0.0, fait_foi: 0, ..f.dernier };
                self.ordre_vehicules = self.ordre_vehicules.wrapping_add(1);
                let ordre = self.ordre_vehicules;
                if self.ranger(ordre, v) {
                    self.relayer(0, Element::Vehicule { ordre, vehicule: v });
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
            && e.de == 0
            && (1..=VEHICULES as u32).contains(&e.numero)
            && let Some(m) = Mot::lire(e.b).filter(|m| m.reponse && m.accorde && m.siege >= -1 && self.present(m.joueur))
        {
            self.table.asseoir(m.joueur, e.numero, m.siege);
        }
        self.changement_de_volant(avant);
    }

    /// Ce qu'un joueur n'a jamais le droit de dire. Verifie chez lui, puis chez l'hote, qui ne croit personne.
    fn controler(&self, mut e: HnhEvenement) -> Result<HnhEvenement, Refus> {
        match e.sorte {
            EV_ARRIVEE | EV_DEPART => return Err(Refus::RESERVE),
            EV_METEO | EV_HEURE if e.de != 0 => return Err(Refus::RESERVE),
            // Une demande ne va qu'a l'hote.
            EV_MONTER | EV_MISSION if e.de != 0 => e.vers = 0,
            EV_MESSAGE => match famille(&e) {
                FAMILLE_CAPACITE => return Err(Refus::RESERVE),
                FAMILLE_HOTE if e.de != 0 => return Err(Refus::RESERVE),
                FAMILLE_COUP => self.coup_permis(&e)?,
                _ => {}
            },
            _ => {}
        }
        if e.vers == e.de || e.vers != TOUS && !self.present(e.vers) {
            return Err(Refus::PERSONNE);
        }
        // Un invite ne demande un siege que pour lui, et ne se l'accorde pas ; personne ne descend a la place d'un autre.
        match Mot::lire(e.b) {
            Some(m) if e.sorte == EV_MONTER && e.de != 0 && (m.reponse || m.accorde || m.joueur != e.de) => Err(Refus::RESERVE),
            Some(m) if e.sorte == EV_DESCENDRE && m.joueur != e.de => Err(Refus::RESERVE),
            _ => Ok(e),
        }
    }

    /// Hote : verifier, puis porter a qui de droit. `e.de` vient de la liaison.
    fn trancher(&mut self, e: HnhEvenement) -> Result<(), Refus> {
        let mut e = self.controler(e)?;
        if e.sorte == EV_DEGATS {
            e.force = self.degats(&e)?;
            if let Some(j) = self.juge.as_mut().filter(|_| (1..JOUEURS as u32).contains(&e.vers)) {
                j.degats(&e, self.maintenant);
            }
        }
        if famille(&e) == FAMILLE_HOTE && let Some(j) = &mut self.juge {
            for vers in (1..JOUEURS as u32).filter(|p| self.presents & (1 << p) != 0 && (e.vers == TOUS || e.vers == *p)) {
                j.action(&HnhEvenement { vers, ..e }, self.maintenant);
            }
        }
        if e.sorte == EV_MONTER && e.de != 0 && !self.liaisons[e.de as usize].demandes.prendre(self.maintenant) {
            return Err(Refus::TROP_SOUVENT);
        }
        if famille(&e) == FAMILLE_COUP {
            let l = &mut self.liaisons[e.de as usize];
            compter(&mut l.coups, &mut l.forces, &e, self.maintenant)?;
        }
        self.asseoir(&e);
        if e.de == 0 && e.vers == TOUS && [EV_METEO, EV_HEURE, EV_MISSION].contains(&e.sorte) {
            self.monde[(e.sorte - EV_METEO) as usize] = Some(e);
        }
        for p in (0..JOUEURS as u32).filter(|p| *p != e.de && (e.vers == TOUS || e.vers == *p)) {
            if p == 0 { self.annoncer(e) } else { self.liaisons[p as usize].poser(Element::Evenement(e)) }
        }
        Ok(())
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
        let ou = |p: u32| if p == 0 { self.mon_etat.as_ref().map(|m| m.valeur.pos) } else { self.joueurs[p as usize].lire(commun).map(|e| e.pos) };
        let (p, q) = (ou(a)?, ou(b)?);
        Some((0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>().sqrt())
    }

    // ---- envoi

    /// A appeler toutes les 5 ms environ.
    pub fn a_envoyer(&mut self, maintenant_ms: u64) -> Vec<Envoi> {
        let ecoule = maintenant_ms.saturating_sub(self.maintenant).min(1000) as f64;
        self.maintenant = self.maintenant.max(maintenant_ms);
        let maintenant = self.maintenant;
        self.liaisons[0].horloge.glisser(ecoule);
        self.joueurs.iter_mut().for_each(|t| t.glisser(ecoule));
        self.vehicules.values_mut().for_each(|f| f.tampon.glisser(ecoule));
        self.copies.glisser(ecoule);
        self.copies.purger(maintenant);
        self.foules.iter_mut().for_each(|f| f.purger(maintenant));
        if self.place.is_some() && self.horloge().connue() {
            self.dire_mon_etat();
            self.dire_mes_vehicules();
            if self.hote {
                self.reposer();
            } else {
                self.vehicules.retain(|n, f| f.maj + 5000 > maintenant || self.table.occupe(*n));
            }
        }
        if self.hote && maintenant >= self.prochains_pings {
            self.prochains_pings = maintenant + 1000;
            // Relire aussi les liaisons sans réponse récente. Sinon une
            // ancienne mesure serait rediffusée indéfiniment aux invités.
            let pings = std::array::from_fn(|i| self.ping_ms(i as u32).min(9999) as u16);
            self.relayer(0, Element::Pings(pings));
        }
        if self.hote {
            self.choisir_les_maitres();
        }
        let regards = self.regards();
        let mut envois = Vec::new();
        for (i, l) in self.liaisons.iter_mut().enumerate().filter(|(_, l)| l.active) {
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
                    foule = l.suivi.dire(&self.foules[*maitre], yeux, l.frein, maintenant, &mut l.sur);
                }
            }
            let mut ajouter = |canal, messages: Vec<Vec<u8>>| {
                envois.extend(messages.into_iter().map(|octets| Envoi { vers: i as u32, canal, octets }));
            };
            if !l.sur.is_empty() && maintenant >= l.prochain_sur {
                l.prochain_sur = maintenant + GROUPE_MS;
                ajouter(Canal::Sur, message::ecrire(Canal::Sur, &mut l.ordre_sur, &std::mem::take(&mut l.sur)));
            }
            if du && !(l.rapide.is_empty() && foule.is_empty()) {
                l.prochain_rapide = maintenant + RYTHMES_MS[l.frein];
                for e in &mut l.rapide {
                    if let Element::Pong { recu, rendu, .. } = e {
                        *rendu = recu.wrapping_add((maintenant as u32).wrapping_sub(*rendu));
                    }
                }
                let neufs = std::mem::take(&mut l.rapide);
                let mut elements = std::mem::take(&mut l.redites);
                if l.frein == 0 {
                    // Redire double l'envoi. Un relais ne perd rien, mais il cesse de lire qui lui en envoie trop : ne redire que si
                    // cette ligne perd des paquets.
                    if l.horloge.perd(maintenant) {
                        l.redites = neufs.iter().filter(|e| e.est_un_etat()).copied().collect();
                    }
                    elements.extend(neufs);
                } else {
                    elements = plus_neufs(neufs);
                }
                elements.extend(foule);
                ajouter(Canal::Rapide, message::ecrire(Canal::Rapide, &mut l.ordre_rapide, &elements));
            }
        }
        envois
    }

    fn dire_mon_etat(&mut self) {
        let (hote, maintenant, horloge) = (self.hote, self.maintenant, if self.hote { &self.horloge_hote } else { &self.liaisons[0].horloge });
        let (Some(m), Some(moi)) = (self.mon_etat.as_mut().filter(|m| m.neuf && maintenant >= m.prochain), self.place) else { return };
        (m.neuf, m.prochain) = (false, maintenant + ENTRE_ETATS_MS);
        let mut etat = m.valeur;
        etat.temps_ms = horloge.commun(m.vu).max(0.0) as u32;
        (etat.vehicule, etat.siege) = self.table.de(moi);
        self.ordre_etat = self.ordre_etat.wrapping_add(1);
        let ordre = self.ordre_etat;
        if hote {
            self.relayer(0, Element::Etat { place: 0, generation: self.generations[0], ordre, etat });
        } else {
            self.liaisons[0].poser(Element::MonEtat { ordre, etat });
        }
    }

    fn dire_mes_vehicules(&mut self) {
        let Some(moi) = self.place else { return };
        let maintenant = self.maintenant;
        self.miens.retain(|_, m| m.vu + 5000 > maintenant);
        let mut a_dire = Vec::new();
        for (numero, m) in self.miens.iter_mut().filter(|(_, m)| m.neuf && maintenant >= m.prochain) {
            let conducteur = self.table.conducteur(*numero);
            m.neuf = false;
            m.prochain = maintenant + if conducteur == Some(moi) { ENTRE_ETATS_MS } else { REPOS_MS };
            if conducteur.unwrap_or(0) == moi {
                a_dire.push((m.valeur, m.vu));
            }
        }
        for (mut vehicule, vu) in a_dire {
            vehicule.temps_ms = self.commun(vu);
            self.ordre_vehicules = self.ordre_vehicules.wrapping_add(1);
            let ordre = self.ordre_vehicules;
            if self.hote { self.deposer(0, ordre, vehicule) } else { self.liaisons[0].poser(Element::Vehicule { ordre, vehicule }) }
        }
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
            return self.trancher(e);
        }
        let e = self.controler(e)?;
        if famille(&e) == FAMILLE_COUP {
            compter(&mut self.coups, &mut self.forces, &e, self.maintenant)?;
        }
        self.asseoir(&e);
        self.liaisons[0].poser(Element::Evenement(e));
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

    /// Tous les vehicules partages. Ceux qui dependent de moi (`fait_foi` = ma place) sont rendus tels que mon jeu les a poses. Le jeu du
    /// conducteur se tait (menu Pause) : la voiture s'arrete, elle ne disparait pas sous ses passagers.
    pub fn lire_vehicules(&self, maintenant_ms: u64) -> Vec<HnhVehicule> {
        let Some(moi) = self.place.filter(|_| self.horloge().connue()) else { return Vec::new() };
        let commun = self.horloge().commun(maintenant_ms);
        let lire = |(numero, f): (&u32, &Fiche)| {
            let fait_foi = self.autorite(*numero);
            let mien = self.miens.get(numero).filter(|m| fait_foi == moi && m.vu + 1000 > maintenant_ms);
            let v = match mien {
                Some(m) => HnhVehicule { temps_ms: self.commun(m.vu), ..m.valeur },
                None if f.releve || f.dernier.fait_foi != fait_foi => return None,
                None => f.tampon.voiture(commun, self.table.occupe(*numero))?,
            };
            Some(HnhVehicule { fait_foi, ..v })
        };
        self.vehicules.iter().filter_map(lire).collect()
    }

    pub fn evenement(&mut self) -> Option<HnhEvenement> {
        self.evenements.pop_front()
    }

    pub fn place(&self) -> Option<u32> {
        self.place
    }

    /// Un bit par place.
    pub fn presents(&self) -> u32 {
        self.presents
    }

    /// Le rythme de chaque liaison d'ici, deux bits par place : 0 normal, 3 le plus lent. Diagnostic seulement.
    pub fn freins(&self) -> u32 {
        self.liaisons.iter().enumerate().filter(|(_, l)| l.active).map(|(i, l)| (l.frein as u32) << (2 * i)).sum()
    }

    /// Qui a dit que son jeu sait partager le monde, un bit par place : l'hôte le sait de chacun, un invité ne le sait que de l'hôte.
    pub fn savent(&self) -> u32 {
        self.liaisons.iter().enumerate().filter(|(i, l)| l.sait && self.present(*i as u32)).map(|(i, _)| 1 << i).sum()
    }

    /// L'aller-retour entre cette place et l'hôte. Zéro si inconnu ou périmé.
    pub fn ping_ms(&self, place: u32) -> u32 {
        if self.hote {
            return self.liaisons.get(place as usize).filter(|l| l.active).map_or(0, |l| l.horloge.ping_ms(self.maintenant));
        }
        if !self.liaisons[0].active {
            return 0;
        }
        if place == 0 || Some(place) == self.place {
            return self.liaisons[0].horloge.ping_ms(self.maintenant);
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

/// Les coups sur la foule d'un autre : ni trop, ni trop fort.
fn compter(coups: &mut Seau, forces: &mut Seau, e: &HnhEvenement, maintenant: u64) -> Result<(), Refus> {
    let force = f64::from(e.force);
    if !coups.prendre(maintenant) {
        return Err(Refus::TROP_SOUVENT);
    }
    if forces.prendre_au_plus(force, maintenant) < force { Err(Refus::TROP_DE_DEGATS) } else { Ok(()) }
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
    #[test]
    fn passage_de_volant_sans_rejouer_la_pose_precedente() {
        let mut h = Noyau::hote(0);
        h.arrivee(1, 0);
        h.arrivee(2, 0);
        h.poser_vehicule(&auto(1000, 0., 0), 0).unwrap();
        h.a_envoyer(0);
        h.asseoir(&siege(1, 1, -1, true));
        assert!(h.lire_vehicules(10).is_empty());
        h.deposer(1, 727, auto(1020, 4., 1));
        h.asseoir(&siege(2, 1, -1, true));
        h.deposer(1, 728, auto(1030, 300., 1));
        assert!(!h.ranger(999, auto(1040, 300., 1)));
        assert!(h.lire_vehicules(60).is_empty());
        h.deposer(2, 1, auto(1055, 6., 2));
        let v = h.lire_vehicules(65);
        assert_eq!((v[0].fait_foi, v[0].pos[0]), (2, 6.));
        h.asseoir(&siege(2, 1, -1, false));
        assert!(h.lire_vehicules(78).is_empty());
        h.poser_vehicule(&auto(1100, 7., 0), 100).unwrap();
        h.poser_vehicule(&auto(1080, 100., 0), 80).unwrap();
        assert_eq!(h.lire_vehicules(100)[0].pos[0], 7.);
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
        assert_eq!(h.lire_vehicules(60)[0].pos[0], 5.);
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
