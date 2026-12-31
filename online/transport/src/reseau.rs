// SPDX-License-Identifier: GPL-3.0-or-later
//! Une partie : deux fils a nous. Le premier porte iroh ; le second fait avancer le coeur toutes les 5 ms, sans dependre du reveil de
//! Windows (15,6 ms quand personne n'a demande mieux). Le jeu ne fait que poser et lire sous un verrou tenu quelques microsecondes.
//! Le canal rapide est une etoile : les invites n'y parlent qu'a l'hote (place 0). `Rapide` : datagrammes ; `Sur` : un flux, longueur bornee, numeros et
//! accuses de reception a nous, pour qu'une reconnexion ne perde ni ne double rien.
//! Avec une seance (`salon`), un troisieme fil tient les regles, et chaque joueur est prouve par sa cle.
//! Ordre des verrous : `liens` puis `noyau`. Une place change de main sous les deux : rien ne se glisse entre elles.

mod cadence;
pub mod salon;

use crate::api::*;
use crate::arbitre::Arbitre;
use crate::code::{self, Invitation};
use crate::heure::HeureDuJeu;
use crate::porte::pareils;
use crate::statut::Statut;
use hnh_noyau::{Canal, EV_MESSAGE, Envoi, FAMILLE_HOTE, MESSAGE_MAX, Noyau, Refus};
use iroh::endpoint::{Connection, ConnectionError, Incoming, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr, SecretKey};
use salon::{Route, Salon};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio::time::timeout;

const ALPN: &[u8] = b"hnh/en-ligne/1";
const MAGIE: &[u8; 4] = b"HNH1";
const PAS: Duration = Duration::from_millis(5);
/// Messages `Sur` gardes en attendant l'accuse : une demi-minute. Au-dela, l'autre ne suit plus.
const ATTENTE_MAX: usize = 2048;
const POIGNEE: Duration = Duration::from_secs(6);
/// Plus un signe de vie depuis ce temps (le coeur en donne quatre par seconde) : la liaison est morte, les autres le voient partir.
const ABSENCE: Duration = Duration::from_secs(4);
/// Sa place l'attend jusque-la.
const REPRISE: Duration = Duration::from_secs(15);
/// Un message refuse parce qu'il y en a trop compte pour une faute, un message que notre code n'ecrit jamais pour cinquante.
const FAUTES_MAX: u32 = 1000;

const FIN: u32 = 1; // depart voulu
const REFUSE: u32 = 2; // mauvais code, pleine, version
const COUPURE: u32 = 3; // silence, lien remplace, ou essai
const FAUTE: u32 = 4; // messages hors des regles

const OK: u8 = 0;
const R_CODE: u8 = 1;
const R_PLEINE: u8 = 2;
const R_VERSION: u8 = 3;
/// Jamais envoye : ce PC vient de cesser d'etre l'hote.
const R_CHANGE: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reglages {
    /// 127.0.0.1 seulement, ni relais ni annuaire.
    pub local: bool,
    /// Pour cent des datagrammes jetes, en local seulement.
    pub perte: u32,
    pub retard_ms: u32,
    /// Le jeu ne nous a plus appeles depuis ce temps : on ferme. 0 : jamais (essais).
    pub silence_ms: u32,
}

impl Reglages {
    pub fn lire() -> Self {
        let nombre = |nom: &str, max: u32| std::env::var(nom).ok().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0).min(max);
        // Dix minutes : le menu Pause arrete les scripts, et un hote coupe pour rien, ce sont quatre joueurs dehors. En attendant, un jeu
        // muet n'envoie plus d'etat : les autres ne voient plus ce joueur au bout d'une seconde.
        let silence_ms = 600_000;
        if std::env::var("HNH_ONLINE_LOCAL").is_ok_and(|v| v.trim() == "1") {
            Reglages { local: true, perte: nombre("HNH_ONLINE_PERTE", 100), retard_ms: nombre("HNH_ONLINE_RETARD_MS", 2000), silence_ms }
        } else {
            Reglages { silence_ms, ..Reglages::default() }
        }
    }
}

struct Lien {
    prise: bool,
    /// Les autres l'ont vu partir ; sa place l'attend encore. S'il revient, il repart de rien.
    absent: bool,
    conn: Option<Connection>,
    /// Change a chaque liaison : les taches d'une ancienne liaison ne touchent plus a rien.
    generation: u32,
    jeton: [u8; 16],
    /// Son dernier signe de vie.
    entendu: Instant,
    fautes: u32,
    a_confirmer: VecDeque<(u32, Vec<u8>)>,
    prochain: u32,
    ecrit: u32,
    recu: u32,
    retard: VecDeque<(Instant, Canal, Vec<u8>)>,
    reveil: Arc<Notify>,
}

impl Lien {
    fn libre(generation: u32) -> Self {
        Self {
            prise: false,
            absent: false,
            conn: None,
            generation,
            jeton: [0; 16],
            entendu: Instant::now(),
            fautes: 0,
            a_confirmer: VecDeque::new(),
            prochain: 0,
            ecrit: 0,
            recu: 0,
            retard: VecDeque::new(),
            reveil: Arc::default(),
        }
    }
    fn neuf(generation: u32, conn: Connection, jeton: [u8; 16]) -> Self {
        Self { prise: true, conn: Some(conn), jeton, ..Self::libre(generation) }
    }
    /// L'autre a recu jusque-la : est-ce que j'ai encore toute la suite ?
    fn peut_reprendre(&self, deja_recu: u32) -> bool {
        let premier = self.a_confirmer.front().map_or(self.prochain, |(n, _)| n - 1);
        self.prise && !self.absent && (premier..=self.prochain).contains(&deja_recu)
    }
    /// La meme liaison continue sur une autre connexion.
    fn reprendre(&mut self, conn: Connection, deja_recu: u32) {
        self.fermer_l_ancienne(&conn);
        self.conn = Some(conn);
        self.generation += 1;
        self.entendu = Instant::now();
        self.confirmer(deja_recu);
        self.ecrit = deja_recu;
    }
    fn confirmer(&mut self, jusqu_a: u32) {
        while self.a_confirmer.front().is_some_and(|(n, _)| *n <= jusqu_a) {
            self.a_confirmer.pop_front();
        }
    }
    /// Le canal rapide peut repartir sur la meme connexion : celle-la reste ouverte.
    fn fermer_l_ancienne(&mut self, neuve: &Connection) {
        if self.conn.as_ref().is_some_and(|c| c.stable_id() != neuve.stable_id()) {
            self.fermer(COUPURE, b"remplace");
        }
    }
    fn fermer(&mut self, raison: u32, mot: &[u8]) {
        if let Some(c) = self.conn.take() {
            c.close(raison.into(), mot);
        }
    }
}

/// Comment une liaison s'est finie.
#[derive(Clone, Copy, PartialEq)]
enum Fin {
    Voulue,
    Faute,
    Perdue,
}

pub struct Partie {
    reglages: Reglages,
    /// Avec une seance, l'hote peut changer en route.
    hote: AtomicBool,
    secret: [u8; 16],
    phase: AtomicU32,
    statut: Mutex<Statut>,
    code: Mutex<String>,
    noyau: Mutex<Option<Noyau>>,
    /// Chez l'hote : ce qu'il croit des autres.
    arbitre: Arbitre,
    liens: Mutex<[Lien; JOUEURS]>,
    heure: Mutex<HeureDuJeu>,
    cadence: cadence::Cadence,
    debut: Instant,
    /// Dernier appel du jeu, en ms depuis `debut`.
    parle: AtomicU64,
    // Seule la fermeture explicite du salon demande une passation.
    // Les pannes et les réveils de liaison gardent leur sémantique actuelle.
    relais_sortie: AtomicBool,
    depart_voulu: AtomicBool,
    /// Les etats que ce jeu a donnes : a 30 par seconde au plus, leur rythme dit s'il est fluide.
    etats: AtomicU32,
    fin: AtomicBool,
    reveil: Notify,
    hasard: AtomicU32,
    /// Messages recus et refuses.
    pub refus: AtomicU32,
    fige: AtomicBool,
    /// Combien de fois le relais a dit qu'il freinait ce que ce PC envoie, depuis que nous y sommes relies.
    relais_freine: AtomicU32,
    /// Les actions de l'hote de maintenant (famille HM) ont le droit de passer. La seance le tient a jour ; sans seance, jamais.
    actions: AtomicBool,
    /// Vide : la partie simple de la version 1.
    salon: Option<Salon>,
}

/// Ce qu'un invite dit a la place de son jeton quand l'hote vient de changer : « j'etais deja de la partie, je garde ma place et tout ce que je
/// montre ». C'est le noyau du neuf qui tranche ; s'il ne me connait pas, je repars de rien.
const SUITE: [u8; 16] = [0xFF; 16];
/// Chez un invite, la seule liaison qui serve : celle de l'hote, quelle que soit sa place.
const MOYEU: usize = 0;

/// Le fil de la seance.
type Travail = Box<dyn FnOnce(&Arc<Partie>) -> Result<(), String> + Send>;

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Seize octets au hasard, tires par le systeme (une cle iroh neuve est faite de hasard pur).
fn hasard16() -> [u8; 16] {
    let cle = SecretKey::generate().to_bytes();
    std::array::from_fn(|i| cle[i])
}

/// `HNH_MONDE_PARTAGE=0` : ce jeu garde sa foule pour lui et ne montre pas celle d'un autre. Chez l'hote : `HNH_PROPRIETAIRE=0`, une voiture vide lui
/// revient aussitot ; `HNH_ARBITRE_SIEGES=0`, personne ne monte tant que son jeu ne repond pas. Tout le reste marche comme avant.
/// Et `HNH_SUITE=0` (`changer_d_hote`) : quand l'hote change, ce PC repart de rien.
fn selon_ce_jeu(mut n: Noyau) -> Noyau {
    if coupe("HNH_MONDE_PARTAGE") {
        n.sans_monde();
    }
    if coupe("HNH_PROPRIETAIRE") {
        n.vide_a_l_hote();
    }
    if coupe("HNH_ARBITRE_SIEGES") {
        n.sans_arbitre();
    }
    n
}

fn coupe(nom: &str) -> bool {
    std::env::var(nom).is_ok_and(|v| v.trim() == "0")
}

fn est_une_action(e: &HnhEvenement) -> bool {
    e.sorte == EV_MESSAGE && e.numero >> 16 == FAMILLE_HOTE
}

/// Nos fils travaillent quelques microsecondes a la fois, sous un verrou que le jeu peut attendre : un cran au-dessus des autres, pour ne
/// pas etre suspendus en le tenant.
fn un_cran_au_dessus() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadPriority(fil: isize, cran: i32) -> i32;
        }
        // SAFETY : le pseudo-identifiant du fil qui appelle, toujours valable. Refuse par Windows : le fil garde son rang.
        unsafe { SetThreadPriority(GetCurrentThread(), 1) };
    }
}

impl Partie {
    fn nouvelle(reglages: Reglages, hote: bool, secret: [u8; 16], salon: Option<Salon>) -> Arc<Self> {
        let arbitre = Arbitre::default();
        Arc::new(Partie {
            reglages,
            hote: AtomicBool::new(hote),
            secret,
            phase: AtomicU32::new(if hote { OUVRE } else { REJOINT }),
            statut: Mutex::new(if hote { Statut::Ouvre } else { Statut::Rejoint }),
            code: Mutex::default(),
            noyau: Mutex::new(hote.then(|| selon_ce_jeu(arbitre.noyau(0, 0)))),
            arbitre,
            liens: Mutex::new(std::array::from_fn(|_| Lien::libre(0))),
            heure: Mutex::default(),
            cadence: cadence::Cadence::nouvelle(PAS),
            debut: Instant::now(),
            parle: AtomicU64::new(0),
            relais_sortie: AtomicBool::new(false),
            depart_voulu: AtomicBool::new(false),
            etats: AtomicU32::new(0),
            fin: AtomicBool::new(false),
            reveil: Notify::new(),
            hasard: AtomicU32::new(u32::from_le_bytes([secret[0], secret[1], secret[2], secret[3]]) | 1),
            refus: AtomicU32::new(0),
            fige: AtomicBool::new(false),
            relais_freine: AtomicU32::new(0),
            actions: AtomicBool::new(false),
            salon,
        })
    }

    pub fn heberger(reglages: Reglages) -> Result<Arc<Self>, Statut> {
        if !reglages.local {
            return Err(Statut::InternetFerme);
        }
        Self::nouvelle(reglages, true, hasard16(), None).partir(None, None)
    }

    pub fn rejoindre(texte: &str, reglages: Reglages) -> Result<Arc<Self>, Statut> {
        if !reglages.local {
            return Err(Statut::InternetFerme);
        }
        let Invitation { adresse, secret } = code::lire(texte).ok_or(Statut::CodeMalEcrit)?;
        // En local, seules les adresses de ce PC sont suivies, quoi que dise le code.
        if adresse.relay_urls().next().is_some() || !adresse.ip_addrs().all(|a| a.ip().is_loopback()) {
            return Err(Statut::InternetFerme);
        }
        Self::nouvelle(reglages, false, secret, None).partir(Some(adresse), None)
    }

    fn partir(self: Arc<Self>, vers: Option<EndpointAddr>, seance: Option<Travail>) -> Result<Arc<Self>, Statut> {
        let fil = |nom: &str, travail: Travail| {
            let p = self.clone();
            let lance = std::thread::Builder::new().name(nom.into()).spawn(move || {
                un_cran_au_dessus();
                let e = match catch_unwind(AssertUnwindSafe(|| travail(&p))) {
                    Ok(Ok(())) => return,
                    Ok(Err(e)) => e,
                    Err(_) => "erreur interne".into(),
                };
                p.dire(PERDU, Statut::Panne(e));
                p.quitter();
            });
            lance.map(drop).map_err(|e| {
                self.quitter();
                Statut::Panne(e.to_string())
            })
        };
        fil("hnh-pas", Box::new(|p| p.avancer()))?;
        if let Some(travail) = seance {
            fil("hnh-seance", travail)?;
        }
        fil("hnh-en-ligne", Box::new(move |p| p.clone().relier(vers)))?;
        Ok(self)
    }

    fn ms_justes(&self) -> f64 {
        self.debut.elapsed().as_secs_f64() * 1000.0
    }
    /// Perdue, elle le reste, avec sa premiere raison.
    fn dire(&self, phase: u32, statut: Statut) {
        let mut s = verrou(&self.statut);
        if self.phase.load(SeqCst) != PERDU {
            *s = statut;
            self.phase.store(phase, SeqCst);
        }
    }
    pub fn finie(&self) -> bool {
        self.fin.load(SeqCst)
    }
    fn avec<R>(&self, f: impl FnOnce(&mut Noyau, u64) -> R) -> Option<R> {
        let ms = self.ms_justes() as u64;
        verrou(&self.noyau).as_mut().map(|n| f(n, ms))
    }

    // ---- ce que le jeu appelle : tout rend la main tout de suite ----

    pub fn arbitre(&self) -> &Arbitre {
        &self.arbitre
    }
    /// Chaque appel du jeu passe par la : sans nouvelles, la partie se ferme.
    pub fn le_jeu_parle(&self) {
        self.parle.store(self.ms_justes() as u64, SeqCst);
    }
    pub fn autoriser_relais(&self, actif: bool) {
        self.relais_sortie.store(actif, SeqCst);
    }
    pub(crate) fn relais_actif(&self) -> bool {
        self.relais_sortie.load(SeqCst)
    }
    pub(crate) fn depart_voulu(&self) -> bool {
        self.depart_voulu.load(SeqCst)
    }
    pub(crate) fn etats_donnes(&self) -> u32 {
        self.etats.load(SeqCst)
    }
    /// Le jeu se ferme : partir comme avec « Quitter », puis attendre que la main soit passee et le dernier mot parti, `au_plus`. Vrai : tout est dit.
    pub fn fermer_le_jeu(&self, au_plus: Duration) -> bool {
        let debut = Instant::now();
        if !self.finie() && !self.depart_voulu() {
            self.sortir_du_salon();
        }
        while !(self.finie() && matches!(self.phase.load(SeqCst), COUPE | PERDU)) {
            if debut.elapsed() >= au_plus {
                return false;
            }
            std::thread::sleep(PAS);
        }
        true
    }
    /// Non bloquant. La séance reste en vie pour les derniers échanges.
    pub fn sortir_du_salon(&self) -> bool {
        if self.relais_actif() && self.a_une_seance() && self.est_hote() && self.phase() == HOTE
            && !self.finie() && self.presents().count_ones() > 1 {
            self.le_jeu_parle();
            self.depart_voulu.store(true, SeqCst);
            return true;
        }
        self.quitter();
        false
    }
    pub fn quitter(&self) {
        self.fin.store(true, SeqCst);
        // Le Club l'apprend tout de suite : fermer le réseau prend encore une seconde, et une invitation partirait pour cette partie-ci.
        if let Some(c) = self.le_club() {
            c.soiree(None);
        }
        self.reveil.notify_one();
    }
    /// Dedans : quand je connais ma place, pas avant. Sinon le jeu se croirait l'hote pendant quelques images.
    pub fn phase(&self) -> u32 {
        match self.phase.load(SeqCst) {
            DEDANS if self.avec(|n, _| n.place()).flatten().is_none() => REJOINT,
            p => p,
        }
    }
    pub fn code(&self) -> String {
        verrou(&self.code).clone()
    }
    pub fn statut(&self) -> Statut {
        let joueurs = self.presents().count_ones();
        match (self.phase.load(SeqCst), self.phase()) {
            (_, HOTE) => Statut::Hote { joueurs },
            (_, DEDANS) => Statut::Dedans { place: self.place(), joueurs },
            (DEDANS, _) => Statut::Rejoint,
            _ => verrou(&self.statut).clone(),
        }
    }
    pub fn place(&self) -> u32 {
        self.avec(|n, _| n.place()).flatten().unwrap_or(0)
    }
    /// La place de l'hote du moment ; `u32::MAX` : pas en ligne. Etre l'hote est un role, il peut passer a une autre place.
    pub fn place_hote(&self) -> u32 {
        self.avec(|n, _| n.place().map(|_| n.chef())).flatten().unwrap_or(u32::MAX)
    }
    pub fn presents(&self) -> u32 {
        self.avec(|n, _| n.presents()).unwrap_or(0)
    }
    pub fn age_etat_ms(&self, place: u32) -> u32 {
        self.avec(|n, ms| n.age_etat_ms(place, ms)).flatten().unwrap_or(u32::MAX)
    }
    pub fn ping_ms(&self, place: u32) -> u32 {
        self.avec(|n, _| n.ping_ms(place)).unwrap_or(0)
    }
    /// Bits 0 à 7 : le rythme de chaque liaison (`Noyau::freins`) ; 8 à 15 : les freinages annoncés par le relais ; 16 à 19 : qui sait
    /// partager le monde (`Noyau::savent`) ; 31 : ces quatre-là sont dits.
    pub fn freins(&self) -> u32 {
        self.avec(|n, _| n.freins() | n.savent() << 16 | 1 << 31).unwrap_or(0) | self.relais_freine.load(SeqCst).min(255) << 8
    }
    pub fn poser_etat(&self, e: &HnhEtat) -> Result<(), Refus> {
        let vu = verrou(&self.heure).etat(e.temps_ms, self.ms_justes());
        self.avec(|n, _| n.poser_etat(e, vu.round() as u64)).unwrap_or(Err(Refus::PAS_EN_LIGNE))?;
        self.etats.fetch_add(1, SeqCst);
        // Hors des verrous du jeu. Le noyau garde ses limites de débit et
        // décide de l'envoi. Le pas régulier couvre aussi les pertes de signal.
        self.cadence.signaler();
        Ok(())
    }
    pub fn poser_vehicule(&self, v: &HnhVehicule) -> Result<(), Refus> {
        let vu = verrou(&self.heure).instant(v.temps_ms, self.ms_justes());
        self.avec(|n, _| n.poser_vehicule(v, vu.round() as u64)).unwrap_or(Err(Refus::PAS_EN_LIGNE))
    }
    /// Toute la foule de ce jeu. Chaque entite porte l'instant ou le jeu l'a lue.
    pub fn poser_monde(&self, liste: &[HnhMonde]) -> Result<(), Refus> {
        let ms = self.ms_justes();
        let datee: Vec<_> = {
            let heure = verrou(&self.heure);
            liste.iter().map(|e| (*e, heure.passant(e.temps_ms, ms).round() as u64)).collect()
        };
        self.avec(|n, _| n.poser_monde(&datee)).unwrap_or(Err(Refus::PAS_EN_LIGNE))
    }
    /// Quatre bits par place : de qui chacun montre la foule ; 15, pas connu.
    pub fn maitres(&self) -> u32 {
        self.avec(|n, _| n.maitres()).unwrap_or(hnh_noyau::MAITRES_INCONNUS).into()
    }
    /// La seance dit si les actions de l'hote passent. Un autre hote : `changer_d_hote` les arrete d'abord.
    pub(crate) fn permettre_les_actions(&self, oui: bool) {
        self.actions.store(oui, SeqCst);
    }
    pub fn poser_evenement(&self, e: &HnhEvenement) -> Result<(), Refus> {
        if est_une_action(e) && !self.actions.load(SeqCst) {
            return Err(Refus::RESERVE);
        }
        self.avec(|n, _| n.poser_evenement(e)).unwrap_or(Err(Refus::PAS_EN_LIGNE))
    }
    /// L'heure commune, dite a l'horloge du jeu d'ici.
    fn dater(&self, temps: &mut u32, commun: u32, ms: u64) {
        *temps = verrou(&self.heure).au_jeu(ms as f64 - f64::from(commun.saturating_sub(*temps)));
    }
    pub fn lire_etat(&self, place: u32) -> Option<HnhEtat> {
        let (mut e, commun, ms) = self.avec(|n, ms| n.lire_etat(place, ms).map(|e| (e, n.commun(ms), ms))).flatten()?;
        self.dater(&mut e.temps_ms, commun, ms);
        Some(e)
    }
    /// Ou est ce joueur vu d'ici, moi compris.
    pub fn ou_est(&self, place: u32) -> Option<HnhEtat> {
        self.avec(|n, ms| n.ou_est(place, ms)).flatten()
    }
    pub fn lire_vehicules(&self) -> Vec<HnhVehicule> {
        let Some((mut liste, commun, ms)) = self.avec(|n, ms| (n.lire_vehicules(ms), n.commun(ms), ms)) else { return Vec::new() };
        liste.iter_mut().for_each(|v| self.dater(&mut v.temps_ms, commun, ms));
        liste
    }
    /// La foule de mon maitre, les vehicules d'abord : ce qui depasse manque a la fin, jamais une voiture sous son conducteur.
    pub fn lire_monde(&self) -> Vec<HnhMonde> {
        let Some((mut liste, commun, ms)) = self.avec(|n, ms| (n.lire_monde(ms), n.commun(ms), ms)) else { return Vec::new() };
        liste.truncate(MONDE_LIRE);
        liste.iter_mut().for_each(|e| self.dater(&mut e.temps_ms, commun, ms));
        liste
    }
    /// Ce que mon PC sait montrer. Seul un changement voyage.
    pub fn dire_budget(&self, mien: HnhBudget) {
        self.avec(|n, _| n.dire_budget(mien));
    }
    /// Combien nous partageons ma rue, et le plus petit budget d'entre nous ; `None` : pas en ligne.
    pub fn budget(&self) -> Option<(u32, HnhBudget)> {
        self.avec(|n, ms| n.budget(ms)).flatten()
    }
    /// Ce que mon jeu montre vraiment de la foule de mon maitre.
    pub fn dire_montre(&self, numeros: &[u16]) -> Result<(), Refus> {
        self.avec(|n, _| n.dire_montre(numeros)).unwrap_or(Err(Refus::PAS_EN_LIGNE))
    }
    /// Chez le maitre : ce que cette place montre de ma foule.
    pub fn montre(&self, place: u32) -> Option<Vec<u16>> {
        self.avec(|n, _| n.montre(place).map(<[u16]>::to_vec)).flatten()
    }
    /// Le rythme et l'age de ce qui est arrive de chaque place depuis l'appel d'avant ; vide : personne d'autre ici.
    pub fn journal(&self) -> String {
        self.avec(|n, ms| n.journal(ms)).unwrap_or_default()
    }
    /// Une action que rien ne permet se jette ici, sans un mot : la liaison n'y est pour rien. Sous le verrou du noyau, pour que ce soit
    /// bien l'hote de ce noyau-la qui est juge.
    pub fn evenement(&self) -> Option<HnhEvenement> {
        self.avec(|n, _| {
            loop {
                let e = n.evenement()?;
                if !est_une_action(&e) || self.actions.load(SeqCst) {
                    return Some(e);
                }
            }
        })
        .flatten()
    }
    /// Pour les essais : coupe la liaison comme une panne de ligne (l'invite se reconnecte seul).
    pub fn couper_pour_essai(&self, place: usize) {
        if let Some(c) = &verrou(&self.liens)[place].conn {
            c.close(COUPURE.into(), b"essai");
        }
    }
    /// Pour les essais : ce PC ne dit et n'ecoute plus rien, sans prevenir, comme un programme tue ou un cable arrache.
    pub fn figer_pour_essai(&self, fige: bool) {
        self.fige.store(fige, SeqCst);
    }
    pub fn figee(&self) -> bool {
        self.fige.load(SeqCst)
    }

    // ---- le fil du pas ----

    fn avancer(&self) -> Result<(), String> {
        while !self.finie() {
            if !self.fige.load(SeqCst) {
                self.un_pas();
            }
            self.cadence.attendre();
        }
        Ok(())
    }

    fn un_pas(&self) {
        let muet = (self.ms_justes() as u64).saturating_sub(self.parle.load(SeqCst));
        if self.reglages.silence_ms > 0 && muet > u64::from(self.reglages.silence_ms) {
            return self.fermer(Statut::JeuMuet);
        }
        let maintenant = Instant::now();
        let echeance = maintenant + Duration::from_millis(u64::from(self.reglages.retard_ms));
        let mut liens = verrou(&self.liens);
        let hote = self.est_hote();
        for Envoi { vers, canal, octets } in self.avec(|n, ms| n.a_envoyer(ms)).unwrap_or_default() {
            if let Some(l) = liens.get_mut(vers as usize).filter(|l| l.prise && !l.absent) {
                l.retard.push_back((echeance, canal, octets));
            }
        }
        for (place, l) in liens.iter_mut().enumerate().filter(|(_, l)| l.prise) {
            while l.retard.front().is_some_and(|(t, ..)| *t <= maintenant) {
                let Some((_, canal, o)) = l.retard.pop_front() else { break };
                self.expedier(l, canal, o);
            }
            let muet = maintenant.saturating_duration_since(l.entendu);
            let trop = l.a_confirmer.len() > ATTENTE_MAX;
            if hote && (trop || muet > REPRISE) {
                l.fermer(COUPURE, b"perdu");
                self.liberer(l, place);
            } else if trop || muet > ABSENCE && !l.absent {
                l.fermer(COUPURE, b"silence");
                if hote {
                    *l = Lien { prise: true, absent: true, jeton: l.jeton, entendu: l.entendu, ..Lien::libre(l.generation + 1) };
                    self.avec(|n, ms| n.depart(place as u32, ms));
                } else if trop {
                    l.jeton = [0; 16]; // il manquera des messages : revenir, c'est repartir de rien
                }
            }
        }
    }

    /// La place est rendue, et tous le savent. Sous le verrou `liens`.
    fn liberer(&self, l: &mut Lien, place: usize) {
        *l = Lien::libre(l.generation + 1);
        self.avec(|n, ms| n.depart(place as u32, ms));
    }

    fn expedier(&self, l: &mut Lien, canal: Canal, o: Vec<u8>) {
        match canal {
            Canal::Rapide if self.reglages.perte > 0 && self.de() % 100 < self.reglages.perte => {}
            // Trop long ou liaison en panne : jete, comme un paquet perdu ; le suivant le remplace.
            Canal::Rapide => drop(l.conn.as_ref().map(|c| c.send_datagram(o.into()))),
            Canal::Sur => {
                l.prochain += 1;
                l.a_confirmer.push_back((l.prochain, o));
                l.reveil.notify_one();
            }
        }
    }

    /// Un de (xorshift), seulement pour simuler des pertes.
    fn de(&self) -> u32 {
        let mut x = self.hasard.load(SeqCst);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.hasard.store(x, SeqCst);
        x
    }

    // ---- le fil du reseau ----

    fn relier(self: Arc<Self>, vers: Option<EndpointAddr>) -> Result<(), String> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let r = rt.block_on(self.clone().vivre(vers));
        rt.shutdown_timeout(Duration::from_secs(1));
        self.rendre_le_club();
        r
    }

    async fn ouvrir(&self) -> Result<Endpoint, String> {
        match &self.salon {
            // Un invite aussi se laisse appeler, mais par ceux de la partie seulement.
            Some(s) => s.ouvrir_ma_prise(vec![salon::ALPN.to_vec(), salon::club::ALPN.to_vec()]).await,
            // La version 1 ne sort jamais de ce PC.
            None => salon::ouvrir_bout(&Route::default(), SecretKey::generate(), if self.est_hote() { vec![ALPN.to_vec()] } else { vec![] }, 1).await,
        }
    }

    async fn vivre(self: Arc<Self>, vers: Option<EndpointAddr>) -> Result<(), String> {
        let bout = timeout(Duration::from_secs(10), self.ouvrir()).await.map_err(|_| "ouverture trop longue")??;
        let travail = match vers {
            None if self.salon.is_some() => {
                self.ouvrir_salon(&bout).await?;
                tokio::spawn(self.clone().tenir_salon(bout.clone()))
            }
            None => {
                let mut a = EndpointAddr::new(bout.id());
                for s in bout.bound_sockets().into_iter().filter(|s| s.ip().is_loopback()) {
                    a = a.with_ip_addr(s);
                }
                *verrou(&self.code) = code::ecrire(&Invitation { adresse: a, secret: self.secret });
                self.dire(HOTE, Statut::Hote { joueurs: 1 });
                tokio::spawn(self.clone().accueillir(bout.clone()))
            }
            Some(a) => tokio::spawn(self.clone().suivre(bout.clone(), a)),
        };
        while !self.finie() {
            self.reveil.notified().await;
        }
        if self.salon.is_some() {
            self.vider().await;
        }
        travail.abort();
        verrou(&self.liens).iter_mut().for_each(|l| l.fermer(FIN, b"fin"));
        verrou(&self.code).clear();
        let _ = timeout(Duration::from_secs(1), bout.close()).await;
        // Perdu : le coeur reste, pour que le jeu lise encore les departs.
        if self.phase.load(SeqCst) != PERDU {
            *verrou(&self.noyau) = None;
            self.dire(COUPE, Statut::Coupe);
        }
        Ok(())
    }

    // ---- l'hote ----

    async fn accueillir(self: Arc<Self>, bout: Endpoint) {
        let guichet = Arc::new(tokio::sync::Semaphore::new(8));
        while let Some(entrant) = bout.accept().await {
            match guichet.clone().try_acquire_owned() {
                Ok(tour) => {
                    let moi = self.clone();
                    tokio::spawn(async move {
                        let recu = timeout(POIGNEE, moi.poignee_hote(entrant)).await;
                        drop(tour);
                        if let Ok(Some((conn, envoi, lecture, place, generation))) = recu {
                            moi.tenir(conn, envoi, lecture, place, generation).await;
                        }
                    });
                }
                Err(_) => entrant.refuse(),
            }
        }
    }

    async fn poignee_hote(&self, entrant: Incoming) -> Option<(Connection, SendStream, RecvStream, usize, u32)> {
        let conn = entrant.accept().ok()?.await.ok()?;
        let (envoi, lecture) = conn.accept_bi().await.ok()?;
        self.saluer(conn, envoi, lecture, None).await
    }

    /// 44 octets de l'invite, 22 de reponse. `imposee` : la place que la seance lui a donnee ; sa cle est alors deja prouvee.
    async fn saluer(
        &self,
        conn: Connection,
        mut envoi: SendStream,
        mut lecture: RecvStream,
        imposee: Option<usize>,
    ) -> Option<(Connection, SendStream, RecvStream, usize, u32)> {
        let mut b = [0u8; 44];
        lecture.read_exact(&mut b).await.ok()?;
        let version = u32::from_le_bytes(b[4..8].try_into().ok()?);
        let jeton: [u8; 16] = b[24..40].try_into().ok()?;
        let deja_recu = u32::from_le_bytes(b[40..44].try_into().ok()?);
        let place = if &b[..4] != MAGIE || version != VERSION {
            Err(R_VERSION)
        } else if imposee.is_none() && !pareils(&b[8..24], &self.secret) {
            Err(R_CODE)
        } else {
            self.placer(&conn, jeton, deja_recu, imposee)
        };
        let mut rep = [0u8; 22];
        match place {
            Err(R_CHANGE) => None,
            Err(r) => {
                rep[0] = r;
                envoi.write_all(&rep).await.ok()?;
                let _ = envoi.finish();
                let _ = timeout(Duration::from_secs(1), conn.closed()).await;
                conn.close(REFUSE.into(), b"refuse");
                None
            }
            Ok((place, generation, jeton, recu)) => {
                rep[0] = OK;
                rep[1] = place as u8;
                rep[2..18].copy_from_slice(&jeton);
                rep[18..].copy_from_slice(&recu.to_le_bytes());
                if envoi.write_all(&rep).await.is_err() {
                    self.perdre(place, generation, Fin::Perdue);
                    return None;
                }
                Some((conn, envoi, lecture, place, generation))
            }
        }
    }

    /// La place d'avant si le jeton est bon, sinon la premiere libre de 1 a 3. Revenu a temps, il continue ; sinon il arrive de nouveau. Une seance dit
    /// elle-meme la place : la 0 peut alors etre celle d'un invite.
    fn placer(&self, conn: &Connection, jeton: [u8; 16], deja_recu: u32, imposee: Option<usize>) -> Result<(usize, u32, [u8; 16], u32), u8> {
        let mut liens = verrou(&self.liens);
        if !self.est_hote() {
            return Err(R_CHANGE);
        }
        let suite = jeton == SUITE;
        let sienne = (0..JOUEURS).find(|&p| liens[p].prise && !suite && jeton != [0; 16] && pareils(&liens[p].jeton, &jeton));
        let p = imposee.or(sienne).or_else(|| (1..JOUEURS).find(|&p| !liens[p].prise)).ok_or(R_PLEINE)?;
        let l = &mut liens[p];
        if sienne == Some(p) && l.peut_reprendre(deja_recu) {
            l.reprendre(conn.clone(), deja_recu);
        } else {
            l.fermer_l_ancienne(conn);
            *l = Lien::neuf(l.generation + 1, conn.clone(), hasard16());
            self.avec(|n, ms| if suite { n.retrouver(p as u32, ms) } else { n.arrivee(p as u32, ms) });
        }
        Ok((p, l.generation, l.jeton, l.recu))
    }

    // ---- l'invite ----

    async fn suivre(self: Arc<Self>, bout: Endpoint, vers: EndpointAddr) {
        let mut limite = Instant::now() + REPRISE;
        let mut dedans = false;
        loop {
            self.degel().await;
            match timeout(POIGNEE, self.poignee_invite(&bout, &vers)).await {
                Ok(Ok((conn, envoi, lecture, generation))) => {
                    dedans = true;
                    self.dire(DEDANS, Statut::Dedans { place: 0, joueurs: 0 });
                    match self.tenir(conn, envoi, lecture, 0, generation).await {
                        Fin::Voulue => return self.fermer(Statut::HoteParti),
                        Fin::Faute => return self.fermer(Statut::AutreVersion),
                        Fin::Perdue => self.dire(REJOINT, Statut::Reconnexion),
                    }
                    limite = Instant::now() + REPRISE;
                }
                Ok(Err(Some(refus))) => return self.fermer(refus),
                Ok(Err(None)) | Err(_) => {}
            }
            if Instant::now() > limite {
                return self.fermer(if dedans { Statut::Perdu } else { Statut::Introuvable });
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    fn fermer(&self, s: Statut) {
        self.avec(|n, ms| n.depart(0, ms));
        self.dire(PERDU, s);
        self.quitter();
    }

    async fn poignee_invite(&self, bout: &Endpoint, vers: &EndpointAddr) -> Result<(Connection, SendStream, RecvStream, u32), Option<Statut>> {
        let conn = salon::appeler(bout, vers, ALPN).await.ok_or(None)?;
        self.saluer_l_hote(conn).await
    }

    async fn saluer_l_hote(&self, conn: Connection) -> Result<(Connection, SendStream, RecvStream, u32), Option<Statut>> {
        let (mut envoi, mut lecture) = conn.open_bi().await.map_err(|_| None)?;
        let (jeton, recu) = {
            let l = &verrou(&self.liens)[MOYEU];
            (l.jeton, l.recu)
        };
        let mut b = [0u8; 44];
        b[..4].copy_from_slice(MAGIE);
        b[4..8].copy_from_slice(&VERSION.to_le_bytes());
        b[8..24].copy_from_slice(&self.secret);
        b[24..40].copy_from_slice(&jeton);
        b[40..].copy_from_slice(&recu.to_le_bytes());
        envoi.write_all(&b).await.map_err(|_| None)?;
        let mut rep = [0u8; 22];
        lecture.read_exact(&mut rep).await.map_err(|_| None)?;
        match rep[0] {
            OK => {}
            R_CODE => return Err(Some(Statut::CodeRefuse)),
            R_PLEINE => return Err(Some(Statut::Pleine)),
            _ => return Err(Some(Statut::AutreVersion)),
        }
        let donne: [u8; 16] = std::array::from_fn(|i| rep[2 + i]);
        let deja_recu = u32::from_le_bytes([rep[18], rep[19], rep[20], rep[21]]);
        let mut liens = verrou(&self.liens);
        if self.salon.is_some() && self.hote_du_moment().0 != *conn.remote_id().as_bytes() {
            return Err(None);
        }
        let l = &mut liens[MOYEU];
        if donne == l.jeton && l.peut_reprendre(deja_recu) {
            l.reprendre(conn.clone(), deja_recu);
        } else {
            let suite = l.jeton == SUITE;
            *l = Lien::neuf(l.generation + 1, conn.clone(), donne);
            if !(suite && self.avec(|n, ms| n.relier(ms)).is_some()) {
                *verrou(&self.noyau) = Some(selon_ce_jeu(Noyau::invite(self.ms_justes() as u64)));
            }
        }
        Ok((conn, envoi, lecture, l.generation))
    }

    // ---- une liaison vivante, des deux cotes ----

    async fn tenir(&self, conn: Connection, envoi: SendStream, lecture: RecvStream, place: usize, generation: u32) -> Fin {
        // `fini` : l'autre a ferme ses flux sans faute, et la liaison tient encore.
        let (raison, fini) = tokio::select! {
            r = conn.closed() => (Some(r), false),
            _ = self.ecrire(envoi, place, generation) => (None, true),
            fini = self.lire(lecture, place, generation) => (None, fini),
            _ = self.lire_datagrammes(&conn, place, generation) => (None, false),
        };
        let raison = match raison {
            None => timeout(Duration::from_millis(200), conn.closed()).await.ok(),
            r => r,
        };
        let fin = match raison {
            Some(ConnectionError::ApplicationClosed(a)) if a.error_code == FIN.into() => Fin::Voulue,
            Some(ConnectionError::ApplicationClosed(a)) if a.error_code == FAUTE.into() => Fin::Faute,
            Some(_) => Fin::Perdue,
            // La seance a repris sa place : c'est elle qui ferme, une fois son dernier mot parti.
            None if verrou(&self.liens)[place].generation != generation => Fin::Perdue,
            // L'hote a change : le canal rapide repart ailleurs, les paquets restent.
            None if fini && self.salon.is_some() => Fin::Perdue,
            // La ligne tient, mais ce qui en sort ne respecte pas les regles.
            None => {
                conn.close(FAUTE.into(), b"faute");
                Fin::Faute
            }
        };
        self.perdre(place, generation, fin);
        fin
    }

    fn perdre(&self, place: usize, generation: u32, fin: Fin) {
        let mut liens = verrou(&self.liens);
        let l = &mut liens[place];
        if l.generation != generation {
            return;
        }
        l.conn = None;
        l.retard.retain(|(_, c, _)| *c == Canal::Sur);
        if self.est_hote() && fin != Fin::Perdue {
            self.liberer(l, place);
        }
    }

    async fn ecrire(&self, mut flux: SendStream, place: usize, generation: u32) {
        let mut confirme = None;
        loop {
            let (suite, reveil) = {
                let mut liens = verrou(&self.liens);
                let l = &mut liens[place];
                if l.generation != generation {
                    return;
                }
                let mut o = Vec::new();
                if confirme != Some(l.recu) {
                    confirme = Some(l.recu);
                    o.extend_from_slice(&5u32.to_le_bytes());
                    o.push(1);
                    o.extend_from_slice(&l.recu.to_le_bytes());
                }
                let mut ecrit = l.ecrit;
                for (n, m) in l.a_confirmer.iter().skip_while(|(n, _)| *n <= l.ecrit) {
                    if o.len() > 4 * MESSAGE_MAX {
                        break;
                    }
                    o.extend_from_slice(&(m.len() as u32 + 5).to_le_bytes());
                    o.push(0);
                    o.extend_from_slice(&n.to_le_bytes());
                    o.extend_from_slice(m);
                    ecrit = *n;
                }
                l.ecrit = ecrit;
                (o, l.reveil.clone())
            };
            if suite.is_empty() {
                reveil.notified().await;
            } else if flux.write_all(&suite).await.is_err() {
                return;
            }
        }
    }

    /// Un message : longueur (u32), sorte (0 : message, 1 : accuse), numero (u32), octets. Vrai : le flux est ferme ; faux : une regle n'est pas respectee.
    async fn lire(&self, mut flux: RecvStream, place: usize, generation: u32) -> bool {
        let mut b = Vec::new();
        loop {
            let mut t = [0u8; 9];
            if flux.read_exact(&mut t).await.is_err() {
                return true;
            }
            let long = u32::from_le_bytes([t[0], t[1], t[2], t[3]]) as usize;
            let numero = u32::from_le_bytes([t[5], t[6], t[7], t[8]]);
            if !(5..=MESSAGE_MAX + 5).contains(&long) || t[4] > 1 || t[4] == 1 && long != 5 {
                return false;
            }
            b.resize(long - 5, 0);
            if flux.read_exact(&mut b).await.is_err() {
                return true;
            }
            self.degel().await;
            let mut liens = verrou(&self.liens);
            let l = &mut liens[place];
            if l.generation != generation {
                return true;
            }
            if t[4] == 1 {
                if numero > l.ecrit {
                    return false;
                }
                l.confirmer(numero);
                continue;
            }
            if numero <= l.recu {
                continue; // deja recu avant la coupure
            }
            if numero != l.recu + 1 {
                return false;
            }
            l.recu = numero;
            l.reveil.notify_one();
            if !self.livrer(l, place, Canal::Sur, &b) {
                return false;
            }
        }
    }

    async fn lire_datagrammes(&self, conn: &Connection, place: usize, generation: u32) {
        while let Ok(d) = conn.read_datagram().await {
            self.degel().await;
            let mut liens = verrou(&self.liens);
            let l = &mut liens[place];
            if l.generation != generation || !self.livrer(l, place, Canal::Rapide, &d) {
                return;
            }
        }
    }

    async fn degel(&self) {
        while self.fige.load(SeqCst) {
            tokio::time::sleep(PAS).await;
        }
    }

    /// Faux : trop de fautes, cette liaison doit finir.
    fn livrer(&self, l: &mut Lien, place: usize, canal: Canal, o: &[u8]) -> bool {
        l.entendu = Instant::now();
        if let Some(Err(r)) = self.avec(|n, ms| n.recevoir(place as u32, canal, o, ms)) {
            self.refus.fetch_add(1, SeqCst);
            l.fautes += if r.0 == Refus::FAUX_MESSAGE { 50 } else { 1 };
        }
        // L'hote relaie : ce qui vient d'arriver pour les autres n'attend pas le prochain pas.
        if canal == Canal::Rapide && self.est_hote() {
            self.cadence.signaler();
        }
        l.fautes < FAUTES_MAX
    }
}
