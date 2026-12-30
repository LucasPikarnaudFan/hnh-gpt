// SPDX-License-Identifier: GPL-3.0-or-later
//! L'hote relaie et verifie ; l'invite propose. La place d'un joueur vient toujours de la liaison, jamais d'un message.

use std::collections::{BTreeMap, VecDeque};

use crate::horloge::{Horloge, Seau};
use crate::lissage::Tampon;
use crate::message::{self, Element};
use crate::sieges::{Mot, Table};
use crate::{
    Canal, DETRUIT, EV_ARRIVEE, EV_COUP, EV_DEGATS, EV_DEPART, EV_DESCENDRE, EV_HEURE, EV_METEO, EV_MISSION, EV_MONTER, EV_TIR, Envoi, GENRE_COUP, HnhEtat,
    HnhEvenement, HnhVehicule, JOUEURS, Juge, Refus, TOUS, VEHICULES, regles,
};

/// Un etat (moi, la voiture que je conduis) part des que le jeu l'a pose, 40 fois par seconde au plus. Le jeu en pose 25 a 30.
const ENTRE_ETATS_MS: u64 = 25;
/// Un vehicule que personne ne conduit : 5 fois par seconde.
const REPOS_MS: u64 = 200;
/// L'hote groupe ce qu'il relaie, chacun groupe ses evenements : 67 messages par seconde au plus, l'autre en accepte 120.
const GROUPE_MS: u64 = 15;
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

struct Liaison {
    active: bool,
    horloge: Horloge,
    seau_rapide: Seau,
    seau_sur: Seau,
    seau_evenements: Seau,
    degats: Seau,
    demandes: Seau,
    ordre_rapide: u32,
    ordre_sur: u32,
    recu_sur: u32,
    rapide: Vec<Element>,
    /// Les etats du dernier paquet, redits une fois dans le suivant : une perte isolee ne se voit pas.
    redites: Vec<Element>,
    sur: Vec<Element>,
    prochain_rapide: u64,
    prochain_sur: u64,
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
            ordre_rapide: 0,
            ordre_sur: 0,
            recu_sur: 0,
            rapide: Vec::new(),
            redites: Vec::new(),
            sur: Vec::new(),
            prochain_rapide: 0,
            prochain_sur: 0,
        }
    }
    fn poser(&mut self, e: Element) {
        if self.active {
            match e.canal() {
                Canal::Sur => self.sur.push(e),
                Canal::Rapide if self.rapide.len() < ATTENTE_MAX => self.rapide.push(e),
                Canal::Rapide => {}
            }
        }
    }
}

/// Un vehicule partage, tel qu'on le connait ici.
struct Fiche {
    tampon: Tampon<HnhVehicule>,
    dernier: HnhVehicule,
    auteur: u32,
    ordre_auteur: u32,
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
    pings: [u16; JOUEURS],
    evenements: VecDeque<HnhEvenement>,
    seau_evenements: Seau,
    /// Derniers meteo, heure et mission : redits a qui arrive.
    monde: [Option<HnhEvenement>; 3],
    prochains_pings: u64,
    maintenant: u64,
    juge: Option<Box<dyn Juge>>,
    /// Ou le juge a vu chacun.
    crus: [Option<[f32; 3]>; JOUEURS],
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
            evenements: VecDeque::new(),
            seau_evenements: Seau::new(EVENEMENTS_COUP, EVENEMENTS_SECONDE, maintenant),
            monde: [None; 3],
            prochains_pings: maintenant,
            maintenant,
            juge: None,
            crus: [None; JOUEURS],
        }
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
            self.vehicules.clear();
        }
    }

    fn oublier(&mut self, place: u32) {
        self.presents &= !(1 << place);
        self.joueurs[place as usize] = Tampon::new();
        self.table.lever(place);
        self.pings[place as usize] = 0;
        self.annoncer(mouvement(EV_DEPART, place));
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
            if !self.hote {
                self.appliquer_invite(e);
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
            Element::Etat { .. } | Element::Pings(_) | Element::Accueil { .. } | Element::Presence { .. } => !self.hote,
        }
    }

    /// Plus vieux qu'une seconde, un etat ne se montrerait plus : l'accepter laisserait un tricheur present et invisible.
    fn a_l_heure(&self, temps: u32) -> bool {
        (-300.0..=1000.0).contains(&(self.horloge().commun(self.maintenant) - f64::from(temps)))
    }

    fn appliquer_hote(&mut self, de: u32, e: Element) {
        let i = de as usize;
        match e {
            Element::MonEtat { ordre, mut etat } if self.a_l_heure(etat.temps_ms) => {
                (etat.vehicule, etat.siege) = self.table.de(de);
                if let Some(j) = &mut self.juge {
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
            Element::Pong { id, recu, rendu } => {
                self.liaisons[i].horloge.reponse(id, recu, rendu, self.maintenant);
                self.pings[i] = self.liaisons[i].horloge.ping_ms().min(9999) as u16;
            }
            // Refuse : l'invite n'en sait rien. Son propre noyau lui a deja dit non pour tout ce qui se voit de chez lui.
            Element::Evenement(e) => {
                let _ = self.trancher(HnhEvenement { de, ..e });
            }
            _ => {}
        }
    }

    fn appliquer_invite(&mut self, e: Element) {
        match e {
            Element::Accueil { place, presents, generations, temps: _, assis } => {
                if self.place.is_none() && (1..JOUEURS as u8).contains(&place) {
                    self.place = Some(u32::from(place));
                    for (p, (vehicule, siege)) in assis.into_iter().enumerate().filter(|(_, a)| a.0 != 0) {
                        self.table.asseoir(p as u32, vehicule, siege);
                    }
                    // Moi : j'entre, ou je reviens apres une longue coupure. Ce que mon jeu savait de la partie ne vaut plus rien.
                    self.annoncer(mouvement(EV_ARRIVEE, u32::from(place)));
                    self.recevoir_presents(presents, generations);
                }
            }
            Element::Presence { presents, generations } if self.place.is_some() => self.recevoir_presents(presents, generations),
            Element::Etat { place, generation, ordre, etat } => {
                let (p, i) = (u32::from(place), place as usize);
                if Some(p) != self.place && self.present(p) && self.generations[i] == generation && self.a_l_heure(etat.temps_ms) {
                    let commun = self.horloge().commun(self.maintenant);
                    self.joueurs[i].ajouter(ordre, etat, commun);
                }
            }
            Element::Vehicule { ordre, vehicule } if self.place.is_some() && self.a_l_heure(vehicule.temps_ms) => {
                self.ranger(ordre, vehicule);
            }
            Element::Ping { id } => self.repondre(0, id),
            Element::Pong { id, recu, rendu } => self.liaisons[0].horloge.reponse(id, recu, rendu, self.maintenant),
            Element::Pings(p) => self.pings = p.map(|x| x.min(9999)),
            Element::Evenement(e) if self.place.is_some() => {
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
        let recu = self.commun(self.maintenant);
        let l = &mut self.liaisons[i];
        if l.rapide.iter().filter(|e| matches!(e, Element::Pong { .. })).count() < 8 {
            l.poser(Element::Pong { id, recu, rendu: recu });
        }
    }

    fn relayer(&mut self, sauf: u32, e: Element) {
        for (i, l) in self.liaisons.iter_mut().enumerate() {
            if i as u32 != sauf {
                l.poser(e);
            }
        }
    }

    // ---- vehicules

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
            maj: maintenant,
            prochain_repos: maintenant + REPOS_MS,
        });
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
        if e.sorte == EV_DESCENDRE && e.vers == TOUS {
            self.table.lever(e.de);
        } else if e.sorte == EV_MONTER
            && e.de == 0
            && (1..=VEHICULES as u32).contains(&e.numero)
            && let Some(m) = Mot::lire(e.b).filter(|m| m.reponse && m.accorde && m.siege >= -1 && self.present(m.joueur))
        {
            self.table.asseoir(m.joueur, e.numero, m.siege);
        }
    }

    /// Ce qu'un joueur n'a jamais le droit de dire. Verifie chez lui, puis chez l'hote, qui ne croit personne.
    fn controler(&self, mut e: HnhEvenement) -> Result<HnhEvenement, Refus> {
        match e.sorte {
            EV_ARRIVEE | EV_DEPART => return Err(Refus::RESERVE),
            EV_METEO | EV_HEURE if e.de != 0 => return Err(Refus::RESERVE),
            // Une demande ne va qu'a l'hote.
            EV_MONTER | EV_MISSION if e.de != 0 => e.vers = 0,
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
        if e.sorte == EV_MONTER && e.de != 0 && !self.liaisons[e.de as usize].demandes.prendre(self.maintenant) {
            return Err(Refus::TROP_SOUVENT);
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
            self.relayer(0, Element::Pings(self.pings));
        }
        let commun = self.commun(maintenant);
        let mut envois = Vec::new();
        for (i, l) in self.liaisons.iter_mut().enumerate().filter(|(_, l)| l.active) {
            if let Some(id) = l.horloge.lancer(maintenant) {
                l.poser(Element::Ping { id });
            }
            let mut ajouter = |canal, messages: Vec<Vec<u8>>| {
                envois.extend(messages.into_iter().map(|octets| Envoi { vers: i as u32, canal, octets }));
            };
            if !l.sur.is_empty() && maintenant >= l.prochain_sur {
                l.prochain_sur = maintenant + GROUPE_MS;
                ajouter(Canal::Sur, message::ecrire(Canal::Sur, &mut l.ordre_sur, &std::mem::take(&mut l.sur)));
            }
            if !l.rapide.is_empty() && (!self.hote || maintenant >= l.prochain_rapide) {
                l.prochain_rapide = maintenant + GROUPE_MS;
                for e in &mut l.rapide {
                    if let Element::Pong { rendu, .. } = e {
                        *rendu = commun;
                    }
                }
                let neufs = std::mem::take(&mut l.rapide);
                let mut elements = std::mem::take(&mut l.redites);
                l.redites = neufs.iter().filter(|e| e.est_un_etat()).copied().collect();
                elements.extend(neufs);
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
        let prochain = self.mon_etat.as_ref().map_or(0, |m| m.prochain);
        self.mon_etat = Some(Mien { valeur, vu: vu_ms, neuf: true, prochain });
        Ok(())
    }

    /// Meme heure que `poser_etat`. Envoye seulement si c'est a moi de dire ou il est.
    pub fn poser_vehicule(&mut self, v: &HnhVehicule, vu_ms: u64) -> Result<(), Refus> {
        let valeur = regles::vehicule(*v).ok_or(Refus::HORS_BORNES)?;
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
        self.asseoir(&e);
        self.liaisons[0].poser(Element::Evenement(e));
        Ok(())
    }

    /// Lisse, environ 100 ms en retard, date a l'heure commune. `None` : ma place, personne, ou plus rien de frais depuis 1 s.
    pub fn lire_etat(&self, place: u32, maintenant_ms: u64) -> Option<HnhEtat> {
        if Some(place) == self.place || !self.present(place) || !self.horloge().connue() {
            return None;
        }
        self.joueurs[place as usize].afficher(self.horloge().commun(maintenant_ms))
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
                None => f.tampon.afficher(commun).or_else(|| f.tampon.arret(commun).filter(|_| self.table.occupe(*numero)))?,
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

    /// L'aller-retour entre cette place et l'hote.
    pub fn ping_ms(&self, place: u32) -> u32 {
        if !self.hote && (place == 0 || Some(place) == self.place) {
            return self.liaisons[0].horloge.ping_ms();
        }
        self.pings.get(place as usize).copied().map_or(0, u32::from)
    }
}

fn mouvement(sorte: u32, place: u32) -> HnhEvenement {
    HnhEvenement { sorte, de: place, vers: TOUS, numero: place, ..HnhEvenement::default() }
}
