// SPDX-License-Identifier: GPL-3.0-or-later
//! Le troisieme fil : il tient la `Session`, fait ce qu'elle dit, et traduit tout en lignes pour le jeu (`hnh_online_api.h`).

use crate::api::{HOTE, JOUEURS};
use crate::copies::Copies;
use crate::modules::{self, Assemblage, Permis};
use crate::reseau::salon::{Cote, Nouvelle, Route, court, hote_du_code, sans_secret};
use crate::reseau::{Partie, Reglages};
use crate::statut::Statut;
use crate::{identite, ordre, paquets, reprise};
use hnh_apimods::{Observation, Observations};
use hnh_campagne::{Campagne, FIN, MODULE as CAMPAGNE};
use hnh_contrat::{Combat, Entree, Fait, Faire, FicheSession, Genre, Id, JoueurId, Ordre, PLACES_FIXES, PROTOCOLE, Paquet, Refus, Reponse, Role, ecrire_ligne};
use hnh_session::{Session, Sortie};
use hnh_social::{Amis, Blocages, bloquer, repere, squelette};
use iroh::SecretKey;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::Receiver;

/// Ce que mes amis savent de cette partie.
mod club;

const PAS: Duration = Duration::from_millis(5);
const BATTRE: u64 = 100;
/// La liste des joueurs se redit, pour le ping ; et un jeu qui ne lit pas ses lignes ne fait pas tout redire sans fin.
const REDIRE: u64 = 2_000;
/// Le dernier signe de vie, pour la partie a reprendre.
const VIVRE: u64 = 30_000;
/// Chez un invite : un hote qui gonfle la partie fait apres fait ne remplit pas ce PC.
const PESER: u64 = 10_000;
const SORTIS_MAX: usize = 64;
/// « Je suis arrive » : cru si l'hote le voit a tant de metres de la.
const PRES_M: f64 = 40.0;
/// Le reseau attend la seance un peu plus longtemps (`vider`).
const DERNIERE_COPIE: u64 = 2_000;
/// L'hote s'en va. En tout ; pour un successeur muet, s'il y en a un autre ; pour une derniere copie de campagne ; et, la main passee, pour apprendre
/// ou revenir. Ensuite il part quoi qu'il arrive : fermer son jeu n'attend jamais davantage.
const DEPART: u64 = 1_500;
const DEPART_REPONSE: u64 = 600;
const DEPART_COPIE: u64 = 500;
const DEPART_ADRESSE: u64 = 300;
/// Entre deux tours de ceux à qui demander.
const DEPART_RELANCE: u64 = 150;
/// Un invite redit toutes les deux secondes qu'il peut prendre la suite. Muet depuis ce temps : il ne compte plus.
const PRET: u64 = 6_000;
/// Deux retards, ou deux rythmes, qui different de moins que cela se valent.
const RETARD_PAREIL: u32 = 40;
const ETATS_PLEINS: u32 = 30;
const ETATS_PAREILS: u32 = 6;

/// Heberge ou rejoint selon l'ordre du launcher : `texte`, ou sinon le fichier nomme par `HNH_ONLINE_ORDRE`, pris puis efface.
pub fn ouvrir(texte: Option<&str>, permis: Permis) -> Result<Arc<Partie>, Refus> {
    let fichier = ordre::fichier();
    let absent = || Refus::nouveau("ordre.absent", "Aucune partie n'est demandée : ouvre-la depuis le launcher.");
    let o = match texte {
        Some(t) => Ordre::lire(t, ordre::maintenant())?,
        // Le Club d'abord : une invitation acceptée, ici ou dans le launcher, pendant que ce jeu tournait déjà.
        None => match crate::club::prendre_le_passage() {
            Some(o) => o,
            None => ordre::prendre(fichier.as_deref().ok_or_else(absent)?, ordre::maintenant())?,
        },
    };
    let racine = fichier.as_deref().and_then(|f| ordre::racine(f).ok());
    // Sans dossier a nous, une identite d'un soir : rien ne s'ecrit ailleurs.
    let cle = match racine {
        Some(r) => identite::charger_ou_creer(&r.join("identite"))?.0,
        None => SecretKey::generate(),
    };
    let assemblage = modules::assembler(racine, &o, identite::joueur(&cle), permis)?;
    crate::club::accueillir_le_jeu(racine, &o);
    let p = executer(o, cle, assemblage, Reglages::lire())?;
    p.autoriser_relais(std::env::var("HNH_PASSATION").as_deref() == Ok("1"));
    Ok(p)
}

pub fn executer(o: Ordre, cle: SecretKey, a: Assemblage, reglages: Reglages) -> Result<Arc<Partie>, Refus> {
    // `local` : HNH_ONLINE_LOCAL=1, plus fort que l'accord du joueur.
    let route = Route::choisir(o.chemin, o.relais.as_deref(), reglages.local)?;
    let au_club = route.par_relais();
    let moi = identite::joueur(&cle);
    let social = a.racine.as_ref().map(|r| r.join("social"));
    // Le nom que le joueur a choisi. `o.profil` est celui de ses mods.
    let nom = if a.nom.is_empty() { "Joueur".to_owned() } else { a.nom };
    let mut bloques = Vec::new();
    if let Some(d) = &social {
        // Une liste illisible n'est pas une liste vide.
        let b = Blocages::ouvrir(d);
        b.lisible()?;
        bloques.extend(b.tous().map(|(q, _)| *q));
    }
    let Permis(permis) = a.permis;
    let garde = a.racine.clone().map(|r| Garde { racine: r, ordre: o.clone(), faite: None });
    let x = o.exigences;
    let (cote, session, premieres) = match o.faire {
        Faire::Creer => {
            let fiche = FicheSession {
                session: Id::tire(),
                nom: o.nom,
                hote: nom.clone(),
                genre: o.genre,
                places: o.places,
                presents: 1,
                regles: o.regles,
                campagne: a.campagne,
                exigences: x,
            };
            (Cote::Hote { places: o.places, bloques, suite: o.code.filter(|_| o.reprise) }, Session::heberger(moi, &nom, fiche, a.registre, 0)?, Vec::new())
        }
        Faire::Rejoindre => {
            let code = o.code.unwrap_or_default();
            let entree = Entree { nom, protocole: PROTOCOLE, jeu: x.jeu, hnh: x.hnh, mods: a.mods };
            let (session, premieres) = Session::rejoindre(moi, entree, hote_du_code(&code)?, a.registre, 0);
            // L'adresse d'un ami chez qui la partie continuait : elle est peut-etre finie depuis. On ne la cherche pas un quart d'heure.
            let revient = o.reprise && !sans_secret(&code);
            (Cote::Invite { code, bloques, revient }, session, premieres)
        }
    };
    let (avatar, copies, vues) = (a.avatar, a.copies, a.vues);
    Partie::avec_seance(reglages, cote, route, cle, move |p, nouvelles| {
        if let Some(g) = garde.as_ref().filter(|_| au_club) {
            crate::club::Club::suivre(p, &g.racine, &g.ordre);
        }
        if let Some(g) = &garde {
            p.a_une_reprise(&g.racine);
            if !g.ordre.reprise {
                // Le joueur a choisi une autre partie.
                reprise::oublier(&g.racine);
            }
        }
        let hote = session.hote();
        let mut s = Seance {
            permis, dernier_droit: None, p, session, hote, social, avatar, copies, vues, assis: [None; JOUEURS], carnet: Vec::new(), roles: true, montres: BTreeMap::new(), a_la_porte: BTreeMap::new(),
            sortis: Vec::new(), passe: None, depart: Depart::default(), garde, adresses: BTreeMap::new(), adresse_dite: BTreeSet::new(), anciens_hotes: BTreeSet::new(), arret: None,
        };
        if s.p.est_hote() {
            // Le jeu apprend les regles, et ou en est la campagne qu'il reprend.
            s.tout_redire();
        } else {
            s.dire_mes_droits();
        }
        s.obeir(premieres);
        s.tenir(nouvelles);
        Ok(())
    })
}

/// Ce qu'un invite dit de lui a son hote.
struct Pret {
    vu: u64,
    /// Combien des autres invites il a en ligne directe, et le plus grand de leurs retards.
    relies: usize,
    retard: u32,
    /// Les etats que son jeu donne en une seconde, `ETATS_PLEINS` au plus : en dessous, il rame.
    etats: u32,
}

impl Pret {
    /// Du mieux place au moins bien : qui a tous les autres en ligne directe, le plus court retard, le jeu le plus fluide ; puis la place.
    fn rang(&self, autres: usize, place: u8) -> (usize, u32, u32, u8) {
        (autres.saturating_sub(self.relies), self.retard / RETARD_PAREIL, ETATS_PLEINS.saturating_sub(self.etats) / ETATS_PAREILS, place)
    }
}

// On garde uniquement les identités authentifiées et déjà admises dans ce salon.
// Aucune élection par silence. Seul l'hôte sortant initie la passation.
#[derive(Default)]
struct Depart {
    prets: BTreeMap<JoueurId, Pret>,
    redire: u64,
    /// Chez un invite : quand ses etats ont ete comptes, combien il y en avait, et le rythme trouve.
    compte: (u64, u32, u32),
    debut: Option<u64>,
    fin: Option<u64>,
    exclus: Vec<JoueurId>,
    /// Pas de nouveau tour avant cet instant.
    relance: u64,
    offre: Option<(JoueurId, u64, Option<Role>)>,
}

/// De quoi reprendre cette partie si le jeu s'arrete d'un coup (`reprise`).
struct Garde {
    racine: PathBuf,
    /// Celui du launcher.
    ordre: Ordre,
    /// Celui qui est garde en ce moment.
    faite: Option<Ordre>,
}

struct Seance<'a> {
    depart: Depart,
    garde: Option<Garde>,
    /// Qui garde ses mods.
    permis: fn(&JoueurId) -> bool,
    dernier_droit: Option<bool>,
    p: &'a Arc<Partie>,
    session: Session,
    /// Celui que le reseau connait ; la session peut en avoir change.
    hote: JoueurId,
    /// Le dossier des amis et des blocages, s'il est connu.
    social: Option<PathBuf>,
    /// Son apparence, tant qu'elle n'est pas demandee.
    avatar: Option<Value>,
    copies: Option<Copies>,
    /// Chez l'hote : ou il voit chacun, pour les defis des mods.
    vues: Vec<Observations>,
    /// Chez l'hote : qui est a quelle place du canal rapide.
    assis: [Option<JoueurId>; JOUEURS],
    /// Chez l'hote : ou il voit chacun, tel qu'il l'a dit aux invites.
    carnet: Vec<(JoueurId, Option<SocketAddr>)>,
    /// Chez l'hote : les roles sont a relire dans la campagne.
    roles: bool,
    /// Ce que le jeu sait deja : les joueurs par place, et la ligne de chacun de ceux qui frappent.
    montres: BTreeMap<usize, (JoueurId, Value)>,
    a_la_porte: BTreeMap<JoueurId, Value>,
    /// Chez l'hote : les noms de ceux qu'il a fait sortir ce soir.
    sortis: Vec<String>,
    /// Chez l'hote : a qui passer la main des que sa derniere copie est arrivee, et au plus tard a cet instant.
    passe: Option<(Option<JoueurId>, u64)>,
    /// Ou trouver chacun de la partie, dit par lui-meme ; et a qui j'ai dit ou me trouver.
    adresses: BTreeMap<JoueurId, String>,
    adresse_dite: BTreeSet<JoueurId>,
    /// Ceux qui ont tenu cette partie avant l'hote d'aujourd'hui.
    anciens_hotes: BTreeSet<JoueurId>,
    /// L'hote vient de changer : depuis quand, et s'il l'avait voulu. Vide une fois la partie repartie.
    arret: Option<(u64, bool)>,
}

/// « Je suis arrive en x, y, z », dit par un invite : ce qui compte, c'est ou l'hote le voit. Pas vu : nulle part.
fn situer(quoi: &mut Value, vu: Option<[f32; 3]>) {
    if quoi["k"] != "arrive" {
        return;
    }
    let axes = ["x", "y", "z"];
    let pres = |(k, axe): (usize, &str)| vu.zip(quoi[axe].as_f64()).is_some_and(|(ici, dit)| (dit - f64::from(ici[k])).abs() <= PRES_M);
    if !axes.into_iter().enumerate().all(pres) {
        for (k, axe) in axes.into_iter().enumerate() {
            quoi[axe] = vu.map_or(i64::MAX, |ici| ici[k].round() as i64).into();
        }
    }
}

/// La place que le jeu connait : celle de la liste des joueurs, qui ne change jamais. Sans `PLACES_FIXES`, l'hote est toujours a la place 0 : s'il en a
/// une autre dans la liste, les deux s'echangent.
fn place_rapide(place: u8, celle_de_l_hote: u8, fixes: bool) -> usize {
    usize::from(match place {
        p if fixes => p,
        p if p == celle_de_l_hote => 0,
        0 => celle_de_l_hote,
        p => p,
    })
}

impl Seance<'_> {
    fn tenir(&mut self, mut nouvelles: Receiver<Nouvelle>) {
        let (mut battu, mut redit, mut tout, mut pese, mut vecu) = (0, 0, 0, 0, 0);
        while !self.p.finie() {
            // Le réseau peut passer d'ouverture à HOTE sans faire suivre de nouvel état.
            if self.dernier_droit != Some(self.mods_locaux()) {
                self.dire_mes_droits();
            }
            self.suivre_les_actions();
            if self.p.figee() {
                std::thread::sleep(PAS);
                continue;
            }
            for _ in 0..256 {
                let Some(n) = self.p.prendre(&mut nouvelles) else { break };
                self.apprendre(n);
            }
            let ms = self.p.ms();
            // Un depart ne dure qu'un instant : il avance a chaque pas.
            if self.p.depart_voulu() {
                self.suivre_depart(ms);
            }
            if ms >= battu + BATTRE {
                battu = ms;
                self.observer(ms);
                self.avertir();
                let mut s = self.session.battre(ms);
                if self.session.participants().iter().any(|p| p.id == self.p.moi())
                    && let Some(a) = self.avatar.take()
                {
                    s.extend(self.session.demander("social", a, ms).1);
                }
                self.obeir(s);
                self.accorder_les_roles(ms);
                self.tenir_le_carnet();
                self.annoncer_les_copies();
                self.passer_la_main(ms);
                self.me_dire_pret(ms);
                self.dire_mon_adresse();
                self.mesurer_l_arret(ms);
                self.dire_au_club();
            }
            if ms >= redit + REDIRE {
                redit = ms;
                // Une bascule entre deux lectures C++ peut faire écarter la première autorisation.
                // Relire le rôle à chaque rappel. Une ancienne autorisation n'est jamais rejouée.
                if self.dernier_droit == Some(true) {
                    self.dire_mes_droits();
                }
                self.montrer_les_joueurs(true);
                self.qui_se_blesse();
                let vieux = ms >= vecu + VIVRE;
                if vieux {
                    vecu = ms;
                }
                self.garder_la_partie(vieux);
            }
            if ms >= pese + PESER {
                pese = ms;
                if !self.p.est_hote() && paquets::etat_trop_lourd(&self.session.registre().instantane()) {
                    self.p.couper(&self.hote, paquets::trop_lourd());
                }
            }
            if ms >= tout + REDIRE && self.p.lignes_perdues() {
                tout = ms;
                self.tout_redire();
            }
            std::thread::sleep(PAS);
        }
        self.dire_mes_droits();
        self.finir_la_garde();
        // Le dernier mot de l'hote est peut-etre encore la, et le jeu doit le lire.
        for _ in 0..256 {
            let Ok(n) = nouvelles.try_recv() else { break };
            self.apprendre(n);
        }
        self.derniere_copie(&mut nouvelles);
        let s = self.session.quitter(self.p.ms());
        self.obeir(s);
    }

    /// Gardee des qu'un ami peut venir, ou que l'hote m'a laisse entrer. L'hote change en route : elle suit, chez lui ou chez moi.
    fn garder_la_partie(&mut self, vivre: bool) {
        let neuve = self.garde.as_ref().and_then(|g| self.pour_revenir(&g.ordre));
        let Some(g) = &mut self.garde else { return };
        match neuve {
            Some(o) if g.faite.as_ref() != Some(&o) => {
                if self.p.garder_la_reprise(&g.racine, &o) {
                    g.faite = Some(o);
                }
            }
            _ if vivre && g.faite.is_some() => reprise::vivre(&g.racine),
            _ => {}
        }
    }

    /// L'ordre qui me ramene dans cette partie telle qu'elle est maintenant : chez moi avec mon code, ou chez celui qui la tient. Rien : pas encore.
    fn pour_revenir(&self, o: &Ordre) -> Option<Ordre> {
        if self.p.est_hote() {
            let code = Some(self.p.code()).filter(|c| !c.is_empty())?;
            if o.faire == Faire::Creer {
                return Some(Ordre { code: Some(code), ..o.clone() });
            }
            // J'ai pris la suite : ce que la partie est pour tous, et mes propres versions.
            let f = self.session.fiche()?;
            let campagne = self.campagne().and_then(|c| c.id);
            return Some(Ordre { faire: Faire::Creer, nom: f.nom.clone(), genre: f.genre, places: f.places, regles: f.regles, campagne, code: Some(code), ..o.clone() });
        }
        let premier = o.code.as_ref().filter(|c| o.faire == Faire::Rejoindre && hote_du_code(c).is_ok_and(|h| h == self.hote));
        let code = premier.or_else(|| self.adresses.get(&self.hote)).cloned()?;
        // Entre chez lui ; ou je m'en vais, et je viens de lui passer la main.
        let la = self.p.phase() == crate::api::DEDANS || self.p.depart_voulu();
        la.then(|| Ordre { faire: Faire::Rejoindre, campagne: None, code: Some(code), ..o.clone() })
    }

    /// Une fin voulue, par ce joueur ou par l'hote : rien a reprendre. Une panne, un jeu muet ou un hote disparu : si. Et la partie que j'ai confiee a un
    /// ami en partant : elle continue, j'y ai toujours ma place.
    fn finir_la_garde(&mut self) {
        let confiee = self.p.depart_voulu() && !self.p.est_hote() && self.garde.as_ref().is_some_and(|g| g.faite.as_ref().is_some_and(|o| o.faire == Faire::Rejoindre));
        if !confiee && !(self.p.phase() == crate::api::PERDU && matches!(self.p.statut(), Statut::Perdu | Statut::JeuMuet | Statut::Panne(_))) {
            self.p.oublier_la_reprise();
        }
    }

    /// Chacun sait ou trouver les autres : si l'hote change, ou si un jeu s'arrete, on revient sans nouveau code.
    fn dire_mon_adresse(&mut self) {
        let hote = self.hote;
        let la: BTreeSet<JoueurId> = self.session.participants().iter().map(|p| p.id).collect();
        self.adresses.retain(|q, _| la.contains(q) || *q == hote);
        if !la.contains(&self.p.moi()) {
            return;
        }
        let neufs: Vec<_> = self.p.vus().into_iter().map(|(q, _)| q).filter(|q| la.contains(q) && !self.adresse_dite.contains(q)).collect();
        let Some(ici) = (if neufs.is_empty() { None } else { self.p.mon_adresse_dite() }) else { return };
        for q in neufs {
            self.p.envoyer(&q, &Paquet::Releve(json!({"k": "adresse1170", "c": ici})));
            self.adresse_dite.insert(q);
        }
    }

    /// L'hote a change, et la partie est repartie : le jeu l'ecrit dans son journal, des nombres seulement.
    fn mesurer_l_arret(&mut self, ms: u64) {
        if !matches!(self.p.phase(), HOTE | crate::api::DEDANS) {
            return;
        }
        if let Some((depuis, voulu)) = self.arret.take() {
            self.ligne("hote", &json!({"k": "releve", "ms": ms.saturating_sub(depuis), "voulu": voulu, "moi": self.p.est_hote()}));
        }
    }

    /// L'hote s'en va : le dernier point s'ecrit d'abord, puis part chez les amis encore la.
    fn derniere_copie(&mut self, nouvelles: &mut Receiver<Nouvelle>) {
        if !self.p.est_hote() {
            return;
        }
        // Un dernier battement : celui qui vient de prendre la suite n'est l'hote de la campagne qu'apres lui.
        let s = self.session.battre(self.p.ms());
        self.obeir(s);
        if self.session.hote() != self.p.moi() {
            // Il a donne la main a un autre : la fin s'ecrira chez lui.
            return;
        }
        self.enregistrer(FIN);
        self.annoncer_les_copies();
        let fin = self.p.ms() + DERNIERE_COPIE;
        while self.p.ms() < fin && self.copies.as_ref().is_some_and(Copies::en_route) {
            while let Ok(n) = nouvelles.try_recv() {
                self.apprendre(n);
            }
            std::thread::sleep(PAS);
        }
    }

    /// La derniere copie est arrivee, ou tarde trop : la main passe.
    fn passer_la_main(&mut self, ms: u64) {
        let en_route = self.copies.as_ref().is_some_and(Copies::en_route);
        if let Some((a, _)) = self.passe.take_if(|(_, fin)| !en_route || ms >= *fin) {
            let s = self.session.ceder(a, ms);
            self.obeir(s);
        }
    }

    /// Chez un invite : son hote sait qu'il peut prendre la suite, et comment il va.
    fn me_dire_pret(&mut self, ms: u64) {
        let present = |q: &JoueurId| self.session.participants().iter().any(|p| p.id == *q && p.present);
        if !self.p.relais_actif() || self.p.est_hote() || ms < self.depart.redire || !present(&self.p.moi()) {
            return;
        }
        let retards: Vec<u32> = self.p.retards().into_iter().filter(|(q, _)| *q != self.hote && present(q)).map(|(_, r)| r).collect();
        let (depuis, avant, _) = self.depart.compte;
        if ms >= depuis + 1_000 {
            let donnes = self.p.etats_donnes();
            let par_s = u64::from(donnes.wrapping_sub(avant)) * 1_000 / (ms - depuis);
            self.depart.compte = (ms, donnes, u32::try_from(par_s).unwrap_or(ETATS_PLEINS).min(ETATS_PLEINS));
        }
        let mot = json!({"k": "pret1155", "relies": retards.len(), "retard": retards.iter().max().copied().unwrap_or(0), "etats": self.depart.compte.2});
        self.p.envoyer(&self.hote, &Paquet::Releve(mot));
        self.depart.redire = ms + 2_000;
    }

    /// L'ancien hôte s'efface seulement après validation de la copie par la Session.
    /// Les délais bornent l'attente de la file réseau, jamais le fil du jeu.
    fn suivre_depart(&mut self, ms: u64) {
        let debut = *self.depart.debut.get_or_insert(ms);
        // Une seule relève.
        if !self.p.est_hote() {
            // Le Passe est écrit, mais écrit n'est pas lu : ce PC part une fois entré chez le nouvel hôte, la preuve que quelqu'un tient la partie. Il lui
            // reste à savoir où revenir ; il le sait presque toujours déjà. Dans tous les cas, il part à la fin du délai.
            let depuis = *self.depart.fin.get_or_insert(ms);
            let entre = self.session.dedans();
            if entre && (self.adresses.contains_key(&self.hote) || ms >= depuis + DEPART_ADRESSE) || ms >= debut + DEPART {
                self.garder_la_partie(false);
                self.p.quitter();
            }
            return;
        }
        if debut == ms {
            self.passe = None;
            // Une offre faite à la main attendait peut-être une réponse : ce départ la remplace.
            let tous: Vec<_> = self.session.participants().iter().map(|q| q.id).collect();
            tous.into_iter().for_each(|q| self.session.annuler_offre_depart(q));
            self.enregistrer(FIN);
            self.annoncer_les_copies();
        }
        if let Some((qui, limite, ancien)) = self.depart.offre {
            let present = self.session.participants().iter().any(|q| q.id == qui && q.present);
            // Il a dit oui, et la partie est en route : il a tout le temps qui reste. Il a dit non : au suivant, tout de suite.
            let limite = match self.session.main_proposee(&qui) {
                Some(true) => debut + DEPART,
                Some(false) => limite,
                None => ms,
            };
            if ms < limite && present { return; }
            if ms >= debut + DEPART {
                // Il répond trop lentement pour ce PC, pas pour la partie : elle est à lui dès qu'il lira ce mot. Ce PC ne la tient plus.
                let s = self.session.leguer(qui, ms);
                self.obeir(s);
                if self.session.hote() != self.p.moi() {
                    self.depart.offre = None;
                    return;
                }
            }
            self.session.annuler_offre_depart(qui);
            self.depart.offre = None;
            if let Some(role) = ancien && self.session.participants().iter().any(|j| j.id == qui) {
                let s = self.session.repondre_a(qui, true, role, ms);
                self.obeir(s);
            }
        }
        if ms >= debut + DEPART {
            self.p.quitter();
            return;
        }
        if ms < debut + DEPART_COPIE && self.copies.as_ref().is_some_and(Copies::en_route) { return; }
        // Un invité par code en partie libre peut tenir CE salon, jamais acquérir
        // une campagne. Les campagnes restent réservées à leurs membres désignés.
        let libre = self.session.fiche().is_some_and(|f| f.campagne.is_none() && f.genre != Genre::Publique)
            && self.campagne().and_then(|c| c.id).is_none();
        let la = self.session.participants().iter().filter(|j| j.present && j.id != self.p.moi()).count();
        let mut candidats: Vec<_> = self.session.participants().iter().filter(|j| {
            j.id != self.p.moi() && j.present && !self.depart.exclus.contains(&j.id)
            && (j.role.droits().heberger || (libre && j.role == Role::Invite))
        }).filter_map(|j| {
            let p = self.depart.prets.get(&j.id).filter(|p| ms.saturating_sub(p.vu) <= PRET)?;
            Some((p.rang(la - 1, j.place), j.id, j.role))
        }).collect();
        candidats.sort_by_key(|c| c.0);
        // Personne n'a encore dit qu'il pouvait : celui qui vient d'entrer va le dire. Tous ont été sollicités, et il reste du temps : on recommence.
        let Some(&(_, qui, role)) = candidats.first() else {
            if ms >= self.depart.relance {
                self.depart.exclus.clear();
            }
            return;
        };
        self.depart.exclus.push(qui);
        self.depart.relance = ms + DEPART_RELANCE;
        // Chacun sait où joindre les autres avant que ce PC ne puisse plus le leur dire.
        self.tenir_le_carnet();
        let ancien = (!role.droits().heberger).then_some(role);
        if ancien.is_some() {
            let s = self.session.repondre_a(qui, true, Role::Membre, ms);
            self.obeir(s);
        }
        // La relève existante conserve le contrôle de l'empreinte, du numéro
        // de séquence et du mandat. Pas de second hôte si la preuve est refusée.
        let mut s = self.session.ceder(Some(qui), ms);
        let mut envoyee = false;
        for e in &mut s {
            if let Sortie::Envoyer { vers, paquet: Paquet::Releve(m) } = e
                && *vers == qui && m["k"] == "propose" {
                m["k"] = "depart1155".into();
                envoyee = true;
            }
        }
        // Le dernier à qui demander a tout le temps qui reste.
        let limite = if !envoyee { ms } else if candidats.len() > 1 { (ms + DEPART_REPONSE).min(debut + DEPART) } else { debut + DEPART };
        self.depart.offre = Some((qui, limite, ancien));
        self.obeir(s);
    }

    fn apprendre(&mut self, n: Nouvelle) {
        let ms = self.p.ms();
        let s = match n {
            Nouvelle::Relie(qui) => self.session.relie(qui, ms),
            Nouvelle::Delie(qui) => {
                self.adresse_dite.remove(&qui);
                self.depart.prets.remove(&qui);
                if self.hote == qui { self.depart.redire = 0; }
                self.ne_frappe_plus(&qui);
                if let Some(c) = &mut self.copies {
                    c.oublier(&qui);
                }
                self.session.delie(qui, ms)
            }
            Nouvelle::Paquet(de, Paquet::Releve(mot)) if mot["k"] == "pret1155" => {
                if self.p.est_hote() && de != self.p.moi() && self.session.participants().iter().any(|q| q.present && q.id == de) {
                    let n = |cle: &str| mot[cle].as_u64().and_then(|v| u32::try_from(v).ok());
                    let (relies, retard) = (n("relies").map_or(0, |v| v as usize), n("retard").unwrap_or(u32::MAX));
                    self.depart.prets.insert(de, Pret { vu: ms, relies, retard, etats: n("etats").unwrap_or(0).min(ETATS_PLEINS) });
                }
                return;
            }
            Nouvelle::Paquet(de, Paquet::Releve(mot)) if mot["k"] == "adresse1170" => {
                if let Some(ici) = mot["c"].as_str().filter(|c| self.session.participants().iter().any(|q| q.id == de) && self.p.adresse_juste(&de, c)) {
                    self.adresses.insert(de, ici.to_owned());
                }
                return;
            }
            Nouvelle::Paquet(de, Paquet::Releve(mot)) if mot["k"] == "depart1155" => {
                // Utiliser les contrôles de la proposition normale (état, rôle, mods).
                // Le nom d'un joueur ou une prétention envoyée par un tiers ne suffit pas.
                if de != self.hote || self.p.est_hote() || !self.p.relais_actif() { return; }
                let mut offre = self.session.recevoir(de, Paquet::Releve(json!({"k":"propose"})), ms);
                let accepte = offre.iter().any(|e| matches!(e, Sortie::Demande { de: q, .. } if *q == de));
                if accepte {
                    offre.retain(|e| !matches!(e, Sortie::Demande { .. } | Sortie::Annonce { .. }));
                    offre.extend(self.session.repondre_a(de, true, Role::Membre, ms));
                }
                offre
            }
            Nouvelle::Paquet(de, Paquet::Campagne(mot)) => return self.copie_recue(de, mot),
            Nouvelle::Paquet(de, Paquet::Releve(mot)) if mot["k"] == "carnet" => return self.carnet_recu(de, &mot["l"]),
            Nouvelle::Paquet(de, mut p) => {
                if let Paquet::Intention(i) = &mut p && i.module == "mission" && self.p.est_hote() {
                    let place = self.places().find(|(_, q)| *q == de).map(|(place, _)| place as u32);
                    situer(&mut i.quoi, place.and_then(|n| self.p.ou_est(n)).map(|e| e.pos));
                }
                self.session.recevoir(de, p, ms)
            }
            Nouvelle::Demande(module, quoi) => self.demande(&module, quoi, ms).unwrap_or_else(|refus| {
                self.refuser(&refus);
                Vec::new()
            }),
        };
        self.obeir(s);
    }

    // ---- l'hote peut changer ----

    /// La session a un autre hote : le reseau suit, avant tout ce qui part vers lui. Vrai : le reste est a ranger.
    fn suivre_l_hote(&mut self) -> bool {
        let hote = self.session.hote();
        if hote == self.hote {
            return false;
        }
        if self.session.participants().is_empty() {
            // Pas encore entre : chez le neuf, cette invitation ne vaut rien.
            self.p.couper(&self.hote, Refus::nouveau("hote.change", "L'hôte de cette partie a changé : demande-lui son nouveau code."));
            return false;
        }
        // Ma porte connait aussi celui qui est entre depuis mon dernier battement : il vient frapper chez le neuf, et c'est peut-etre moi.
        self.tenir_le_carnet();
        self.anciens_hotes.insert(self.hote);
        self.anciens_hotes.remove(&hote);
        self.arret.get_or_insert((self.p.ms(), true));
        (self.hote, self.assis, self.roles) = (hote, [None; JOUEURS], true);
        self.carnet.clear();
        self.depart.prets.clear();
        self.depart.redire = 0;
        let place = self.places().find(|(_, q)| *q == hote).map_or(u32::MAX, |(p, _)| p as u32);
        self.p.changer_d_hote(hote, place);
        self.dire_mes_droits();
        true
    }

    /// Les invites se relient aussi entre eux : ainsi l'hote peut passer la main sans que personne ne sorte. C'est lui qui dit ou il voit chacun.
    fn tenir_le_carnet(&mut self) {
        let l = self.session.participants();
        let tous: Vec<_> = l.iter().map(|p| p.id).collect();
        self.depart.prets.retain(|q, _| tous.contains(q));
        // Sans départ explicite, aucune élection sur perte de liaison. Un membre peut continuer de son côté.
        let libre = self.session.fiche().is_some_and(|f| f.campagne.is_none());
        self.p.connaitre(&tous, l.iter().any(|p| p.id == self.p.moi() && (libre || p.role.droits().heberger)));
        if !self.p.est_hote() {
            return;
        }
        let vus: Vec<_> = self.p.vus().into_iter().filter(|(q, _)| tous.contains(q)).collect();
        if vus != self.carnet {
            let mot = Paquet::Releve(json!({"k": "carnet", "l": vus}));
            for (qui, ou) in &vus {
                self.p.noter(*qui, *ou);
                self.p.envoyer(qui, &mot);
            }
            self.carnet = vus;
        }
    }

    fn carnet_recu(&self, de: JoueurId, l: &Value) {
        if de != self.hote || self.p.est_hote() {
            return;
        }
        let l: Vec<(JoueurId, Option<SocketAddr>)> = serde_json::from_value(l.clone()).unwrap_or_default();
        for (qui, ou) in l {
            if self.session.participants().iter().any(|p| p.id == qui) {
                self.p.noter(qui, ou);
            }
        }
    }

    /// Dans une campagne, chacun a le role qu'il y a : seul un de ses membres peut en devenir l'hote.
    fn accorder_les_roles(&mut self, ms: u64) {
        if !std::mem::take(&mut self.roles) || !self.p.est_hote() {
            return;
        }
        let Some(c) = self.campagne().filter(|c| c.id.is_some()) else { return };
        // Eux voient la fiche entiere avant d'entrer.
        self.session.inscrire(c.membres.keys().copied().collect());
        let faux: Vec<_> = self.session.participants().iter().filter_map(|p| {
            let role = c.membres.get(&p.id).map_or(Role::Invite, |m| m.role);
            (role != p.role).then_some((p.id, role))
        }).collect();
        for (qui, role) in faux {
            let s = self.session.repondre_a(qui, true, role, ms);
            self.obeir(s);
        }
    }

    // ---- la campagne, et les mods ----

    fn copie_recue(&mut self, de: JoueurId, mot: Value) {
        let (hote, ce_soir) = (de == self.session.hote(), self.campagne().and_then(|c| c.id));
        match self.copies.as_mut().map(|c| c.recevoir(de, hote, ce_soir, mot)) {
            Some(Ok(Some(reponse))) => self.p.envoyer(&de, &reponse),
            Some(Err(refus)) => self.annoncer(&refus),
            _ => {}
        }
    }

    fn enregistrer(&mut self, motif: &str) {
        if let Some(Err(refus)) = self.copies.as_mut().map(|c| c.enregistrer(motif, &self.session.registre().instantane())) {
            self.annoncer(&refus);
        }
    }

    fn annoncer_les_copies(&mut self) {
        let Some(c) = &mut self.copies else { return };
        let la: Vec<_> = self.session.participants().iter().filter(|p| p.present).map(|p| p.id).collect();
        match c.battre().and_then(|()| c.annoncer(&la)) {
            Ok(annonces) => annonces.iter().for_each(|(ami, p)| self.p.envoyer(ami, p)),
            Err(refus) => self.annoncer(&refus),
        }
        if self.copies.as_mut().is_some_and(Copies::a_choisir) {
            let dit = "Une autre suite de cette campagne attend ton choix. Après la partie, ouvre « Campagnes » dans le launcher.";
            self.annoncer(&Refus::nouveau("campagne.a_part", dit));
        }
    }

    // ---- les mods, et la garde (`hnh-garde`) ----

    /// La liste ne suffit jamais. Les trois observations du rôle doivent être cohérentes.
    fn mods_locaux(&self) -> bool {
        !self.p.finie() && !self.p.depart_voulu() && self.p.est_hote() && self.p.phase() == HOTE && self.session.hote() == self.p.moi() && (self.permis)(&self.p.moi())
    }

    /// Les actions de l'hôte : arrêtées à l'envoi chez lui, à la lecture chez les autres. C'est l'hôte de maintenant qui compte, prouvé par sa clé.
    fn suivre_les_actions(&self) {
        let hote = self.session.hote();
        let oui = if self.p.est_hote() { self.mods_locaux() } else { !self.p.finie() && hote == self.hote && (self.permis)(&hote) };
        self.p.permettre_les_actions(oui);
    }

    /// Le menu de mods du jeu suit cette ligne, même lorsque la relève n'envoie aucun autre fait.
    fn dire_mes_droits(&mut self) {
        let permis = self.mods_locaux();
        self.dernier_droit = Some(permis);
        self.ligne("droits", &json!({"k": "moi", "mods": permis}));
    }

    /// Chez l'hote : ce qui s'est repete. Il decide.
    fn avertir(&self) {
        for a in self.p.arbitre().avis() {
            let nom = self.session.participants().iter().find(|p| p.id == a.qui).map_or("Un joueur", |p| p.nom.as_str());
            self.annoncer(&Refus::nouveau("garde.ecart", a.texte(nom)));
        }
    }

    fn qui_se_blesse(&self) {
        if !self.p.est_hote() {
            return;
        }
        let blessures = self.session.fiche().is_some_and(|f| f.regles.combat != Combat::Cooperation);
        let etat = self.session.registre().module("social").and_then(|m| serde_json::from_value::<hnh_social::Etat>(m.instantane()).ok());
        let mut l = [false; JOUEURS];
        self.places().filter(|(p, _)| *p < JOUEURS).for_each(|(p, q)| l[p] = etat.as_ref().is_some_and(|e| blessures && !e.est_passif(&q)));
        self.p.arbitre().blessables(l);
    }

    /// Chez l'hote : ou IL voit chacun. Jamais ce qu'une demande pretend.
    fn observer(&self, ms: u64) {
        if self.vues.is_empty() || !self.p.est_hote() {
            return;
        }
        let ms = self.session.heure(ms);
        for (place, qui) in self.places() {
            let Some(e) = self.p.ou_est(place as u32) else { continue };
            let [x, y, z] = e.pos.map(f64::from);
            // Le jeu compte les sieges depuis -1, le volant ; les mods depuis 0.
            let siege = e.siege.saturating_add(1).clamp(0, 255) as u8;
            let o = Observation { x, y, z, vehicule: (e.vehicule != 0).then_some(e.vehicule), siege };
            self.vues.iter().for_each(|v| v.noter(qui, o, ms));
        }
    }

    fn campagne(&self) -> Option<Campagne> {
        let m = self.session.registre().module(CAMPAGNE)?;
        Campagne::lire(m.version(), &m.instantane()).ok()
    }

    /// Son groupe, selon « social ».
    fn groupe_de(&self, qui: &JoueurId) -> Option<u32> {
        let etat = self.session.registre().module("social")?.instantane();
        serde_json::from_value::<hnh_social::Etat>(etat).ok()?.groupe_de(qui)
    }
    fn ensemble(&self, a: &JoueurId, b: &JoueurId) -> bool {
        a == b || self.groupe_de(a).is_some_and(|g| self.groupe_de(b) == Some(g))
    }

    // ---- du jeu vers la session ----

    /// Ce que la bibliotheque lit elle-meme (la liste est dans l'en-tete) ; le reste va au module nomme.
    fn demande(&mut self, module: &str, quoi: Value, ms: u64) -> Result<Vec<Sortie>, Refus> {
        let k = quoi["k"].as_str().unwrap_or_default();
        let texte = quoi["texte"].as_str().unwrap_or_default();
        let nombre = |cle: &str, defaut: u64, min: u64, max: u64| match &quoi[cle] {
            Value::Null => Ok(defaut),
            v => v.as_u64().filter(|n| (min..=max).contains(n)).ok_or_else(|| Refus::nouveau("ligne.fausse", format!("« {cle} » va de {min} à {max}."))),
        };
        let personne = || Refus::nouveau("joueur.absent", "Ce joueur n'est plus là.");
        match (module, k) {
            ("entree", "oui" | "non") => {
                let id: Option<JoueurId> = quoi["id"].as_str().and_then(|t| t.parse().ok());
                let qui = id.filter(|q| self.a_la_porte.contains_key(q)).ok_or_else(personne)?;
                let role = if quoi["role"] == "membre" { Role::Membre } else { Role::Invite };
                self.ne_frappe_plus(&qui);
                Ok(self.session.repondre_a(qui, k == "oui", role, ms))
            }
            ("hote", "oui" | "non") => Ok(self.session.repondre_a(self.session.hote(), k == "oui", Role::Membre, ms)),
            ("hote", "ceder") => {
                // La place 0 nomme un joueur comme une autre. Aucune place, la mienne, ou la 0 et personne n'y est : a qui peut la prendre.
                let place = nombre("place", u64::from(self.p.place()), 0, JOUEURS as u64 - 1)?;
                let a = self.a_la_place(place);
                if a.is_none() && place != 0 {
                    return Err(personne());
                }
                let a = a.filter(|q| *q != self.p.moi());
                if !self.p.est_hote() {
                    return Ok(self.session.ceder(a, ms));
                }
                // D'abord le dernier point, et sa copie : un role change a l'instant doit venir d'ici, pas de celui qui prend la suite.
                self.enregistrer(FIN);
                self.annoncer_les_copies();
                self.passe = Some((a, ms + DERNIERE_COPIE));
                Ok(Vec::new())
            }
            ("hote", "a_part") => Ok(self.session.ceder(Some(self.p.moi()), ms)),
            ("joueur", "sortir" | "bloquer") => {
                let qui = self.a_la_place(nombre("place", u64::MAX, 0, JOUEURS as u64 - 1)?).filter(|q| *q != self.p.moi()).ok_or_else(personne)?;
                let bloque = k == "bloquer";
                if !bloque && !self.p.est_hote() {
                    return Err(Refus::nouveau("hote.seul", "Seul l'hôte peut faire sortir quelqu'un."));
                }
                let nom = self.session.participants().iter().find(|p| p.id == qui).map(|p| p.nom.clone()).unwrap_or_default();
                if let Some(d) = self.social.as_deref().filter(|_| bloque) {
                    bloquer(&mut Blocages::ouvrir(d), &mut Amis::ouvrir(d), qui, &nom)?;
                }
                if !self.p.est_hote() {
                    return Ok(vec![Sortie::Annonce { code: "joueur.bloque".into(), texte: "Ce joueur ne pourra plus frapper à ta porte.".into() }]);
                }
                if self.sortis.len() < SORTIS_MAX {
                    self.sortis.push(nom);
                }
                self.p.exclure(&qui, bloque);
                Ok(self.session.exclure(qui, texte, ms))
            }
            ("chat", "dire") => {
                let groupe = quoi["groupe"] == true;
                if groupe && self.groupe_de(&self.p.moi()).is_none() {
                    return Err(Refus::nouveau("groupe.aucun", "Tu n'es dans aucun groupe."));
                }
                Ok(self.session.dire(texte, groupe, ms))
            }
            ("invitation", "creer") => {
                let (minutes, usages) = (nombre("minutes", 120, 1, 1440)?, nombre("usages", 1, 1, 32)?);
                let (numero, code) = self.p.inviter(60 * minutes, usages as u32)?;
                self.ligne("invitation", &json!({"k": "prete", "numero": numero, "code": code, "minutes": minutes, "usages": usages}));
                Ok(Vec::new())
            }
            ("invitation", "annuler") => {
                let numero = nombre("numero", 0, 1, u64::from(u32::MAX))? as u32;
                if !self.p.annuler(numero) {
                    return Err(Refus::nouveau("invitation.inconnue", "Cette invitation n'existe plus."));
                }
                self.ligne("invitation", &json!({"k": "fermee", "numero": numero}));
                Ok(Vec::new())
            }
            ("entree" | "hote" | "joueur" | "chat" | "invitation" | "etat" | "refus" | "annonce", _) => {
                Err(Refus::nouveau("ligne.inconnue", "Cette demande n'existe pas."))
            }
            _ => {
                if let (CAMPAGNE, "accepter", Some(c), Some(etat)) = (module, k, &self.copies, self.campagne()) {
                    c.accepter(&etat, &self.p.moi(), self.session.hote())?;
                }
                Ok(self.session.demander(module, quoi, ms).1)
            }
        }
    }

    /// Une place du canal rapide, celle que le jeu connait.
    fn a_la_place(&self, place: u64) -> Option<JoueurId> {
        self.places().find(|(p, _)| *p as u64 == place).map(|(_, q)| q)
    }

    fn places(&self) -> impl Iterator<Item = (usize, JoueurId)> + '_ {
        let (l, hote) = (self.session.participants(), self.session.hote());
        let celle_de_l_hote = l.iter().find(|p| p.id == hote).map_or(0, |p| p.place);
        l.iter().map(move |p| (place_rapide(p.place, celle_de_l_hote, PLACES_FIXES), p.id))
    }

    /// Ce que le genre de la partie repond a la place de l'hote ; rien : a lui de dire. Un exclu ou un bloque n'arrive pas jusqu'ici.
    fn d_office(&self, qui: &JoueurId) -> Option<Result<Role, Refus>> {
        // L'hôte l'a invité par le Club, ou lui a ouvert sa partie : il a déjà dit oui.
        if self.p.le_club().is_some_and(|c| c.attendu(qui)) {
            return Some(Ok(Role::Invite));
        }
        // Il a tenu cette partie avant moi : il y revient chez lui.
        if self.anciens_hotes.contains(qui) {
            return Some(Ok(Role::Membre));
        }
        match self.session.fiche()?.genre {
            Genre::Code => Some(Ok(Role::Invite)),
            Genre::Amis if !self.social.as_deref().is_some_and(|d| Amis::ouvrir(d).contient(qui)) => {
                Some(Err(Refus::nouveau("amis.seulement", "Cette partie est réservée aux amis de l'hôte. Demande-lui de t'ajouter à ses amis.")))
            }
            // Il n'y a pas d'annuaire : une partie publique se rejoint comme une invitation.
            Genre::Amis | Genre::Invitation | Genre::Publique => None,
        }
    }

    /// De quoi reconnaitre celui qui frappe : un nom se choisit, une cle non.
    fn qui_frappe(&self, qui: JoueurId, nom: &str) -> Value {
        let mut l = json!({"k": "demande", "id": qui, "nom": nom, "repere": repere(&qui)});
        let (amis, bloques) = (self.social.as_deref().map(Amis::ouvrir), self.social.as_deref().map(Blocages::ouvrir));
        let membres = self.campagne().map(|c| c.membres).unwrap_or_default();
        let ami = amis.iter().flat_map(Amis::tous).find(|(q, _)| **q == qui);
        if let Some((_, nom)) = ami {
            l["ami"] = nom.into();
        }
        if membres.contains_key(&qui) {
            l["membre"] = true.into();
        }
        if ami.is_none() && !membres.contains_key(&qui) {
            let connus = amis.iter().flat_map(Amis::tous).chain(bloques.iter().flat_map(Blocages::tous)).map(|(_, n)| n);
            let connus = connus.chain(membres.values().map(|m| m.nom.as_str())).chain(self.sortis.iter().map(String::as_str));
            let connus = connus.chain(self.session.participants().iter().map(|p| p.nom.as_str()));
            let sien = squelette(nom);
            if connus.into_iter().any(|n| squelette(n) == sien) {
                l["nom_d_ami"] = true.into();
            }
        }
        l
    }

    // ---- de la session vers les autres PC et vers le jeu ----

    fn obeir(&mut self, sorties: Vec<Sortie>) {
        let change = self.suivre_l_hote();
        if sorties.is_empty() {
            return;
        }
        if self.p.est_hote() {
            // Avant d'envoyer `Admis` : celui qui le recoit demande aussitot sa place.
            let (mut assis, moi) = ([None; JOUEURS], self.p.moi());
            self.places().filter(|(p, q)| *p < JOUEURS && *q != moi).for_each(|(p, q)| assis[p] = Some(q));
            self.p.asseoir(&self.assis, &assis);
            self.assis = assis;
        }
        let mut campagne = false;
        for s in sorties {
            match s {
                // Un message de groupe ne part que vers ce groupe : les autres PC ne le recoivent pas.
                Sortie::Envoyer { vers, paquet: Paquet::Message { de: Some(de), groupe: true, .. } } if !self.ensemble(&de, &vers) => {}
                Sortie::Message { de, groupe: true, .. } if !self.ensemble(&de, &self.p.moi()) => {}
                // Rien a attendre : la reponse part avec la demande qui suit.
                Sortie::Envoyer { vers, paquet: Paquet::Attente } if self.d_office(&vers).is_some() => {}
                Sortie::Envoyer { vers, paquet } => {
                    if matches!(paquet, Paquet::Admis { .. }) {
                        self.p.admettre(&vers);
                        self.roles = true;
                        if let Some(c) = &mut self.copies {
                            c.quelqu_un_arrive();
                        }
                    }
                    self.p.envoyer(&vers, &paquet);
                }
                Sortie::Fermer { vers, refus } => {
                    // Meme edition, mais pas les memes fichiers : mon joueur l'apprend comme si la porte l'avait vu.
                    if refus.code == "version" && self.p.est_hote() {
                        self.p.dire_l_autre_version();
                    }
                    self.ne_frappe_plus(&vers);
                    self.p.couper(&vers, court(&refus));
                }
                Sortie::Applique(f) => {
                    if f.module == "mission" && matches!(f.quoi["k"].as_str(), Some("depart" | "reprise" | "echec")) {
                        self.p.arbitre().deplacement_voulu(self.p.ms());
                    }
                    campagne |= f.module == CAMPAGNE || f.effets().is_ok_and(|l| l.iter().any(|(m, _)| *m == CAMPAGNE));
                    self.montrer_un_fait(&f);
                    // La campagne sait qu'elle est ici maintenant : son premier point chez ce PC.
                    if f.module == CAMPAGNE && f.quoi["k"] == "heberger" && self.p.est_hote() {
                        self.enregistrer("Changement d'hôte");
                    }
                }
                Sortie::EtatNeuf => self.tout_redire(),
                Sortie::Reponse(Reponse::Refuse { refus, .. }) => self.refuser(&refus),
                Sortie::Reponse(_) => {}
                Sortie::Enregistrer { motif, etat } => {
                    if let Some(Err(refus)) = self.copies.as_mut().map(|c| c.enregistrer(&motif, &etat)) {
                        self.annoncer(&refus);
                    }
                }
                // Celui qui entre sans que l'hote ait a repondre entre encore : il suivra la main avec les autres.
                Sortie::Demande { de, .. } if self.p.est_hote() && self.p.depart_voulu() && !matches!(self.d_office(&de), Some(Ok(_))) => {
                    let refus = Refus::nouveau("hote.change", "Transmission en cours. Rejoins avec le code du nouvel hôte.");
                    self.p.renvoyer(&de, refus);
                }
                Sortie::Demande { de, entree } if self.p.est_hote() => match self.d_office(&de) {
                    None => {
                        let l = self.qui_frappe(de, &entree.nom);
                        self.ligne("entree", &l);
                        self.a_la_porte.insert(de, l);
                    }
                    Some(Ok(role)) => {
                        let revenu = self.anciens_hotes.contains(&de);
                        let s = self.session.repondre_a(de, true, role, self.p.ms());
                        self.obeir(s);
                        if revenu {
                            self.ligne("hote", &json!({"k": "retour"}));
                        }
                        if self.p.depart_voulu() {
                            self.tenir_le_carnet();
                        }
                    }
                    Some(Err(refus)) => {
                        self.p.envoyer(&de, &Paquet::Ferme(refus.clone()));
                        self.p.couper(&de, refus);
                    }
                },
                Sortie::Demande { de, entree } => self.ligne("hote", &json!({"k": "propose", "id": de, "nom": entree.nom})),
                Sortie::Message { de, groupe, texte } => {
                    let auteur = self.session.participants().iter().find(|p| p.id == de).map(|p| p.nom.clone());
                    if let (Some(nom), Some((place, _))) = (auteur, self.places().find(|(_, q)| *q == de)) {
                        self.ligne("chat", &json!({"k": "dit", "place": place, "nom": nom, "texte": texte, "groupe": groupe}));
                    }
                }
                Sortie::Annonce { code, texte } => self.annoncer(&Refus { code, texte }),
            }
        }
        self.roles |= campagne;
        if change {
            let ici = self.campagne().and_then(|c| c.id).filter(|_| self.p.est_hote());
            if let Some(c) = &mut self.copies {
                c.heberger(ici);
            }
        }
        // Une recompense ne dit pas le nouveau total : la campagne se redit en entier.
        if let Some(m) = self.session.registre().module(CAMPAGNE).filter(|_| campagne) {
            self.ligne(CAMPAGNE, &json!({"k": "neuf"}));
            m.montrer().iter().for_each(|q| self.ligne(CAMPAGNE, q));
        }
        self.montrer_les_joueurs(false);
    }

    fn ne_frappe_plus(&mut self, qui: &JoueurId) {
        if self.a_la_porte.remove(qui).is_some() {
            self.ligne("entree", &json!({"k": "partie", "id": qui}));
        }
    }

    /// Une ligne que le jeu ne saurait pas lire (un objet dans un objet) ne part pas.
    fn ligne(&self, module: &str, quoi: &Value) {
        if let Ok(l) = ecrire_ligne(module, quoi) {
            self.p.dire_au_jeu(l);
        }
    }
    fn refuser(&self, r: &Refus) {
        let r = court(r);
        self.ligne("refus", &json!({"k": r.code, "texte": r.texte}));
    }
    fn annoncer(&self, r: &Refus) {
        let r = court(r);
        self.ligne("annonce", &json!({"k": r.code, "texte": r.texte}));
    }

    /// Le fait, puis ce qu'il change dans les autres modules : une ligne chacun.
    fn montrer_un_fait(&self, f: &Fait) {
        self.ligne(&f.module, &f.quoi);
        for (module, effet) in f.effets().unwrap_or_default() {
            let mut effet = effet.clone();
            if let Some(o) = effet.as_object_mut() {
                o.remove("module");
            }
            self.ligne(module, &effet);
        }
    }

    fn montrer_les_joueurs(&mut self, le_ping_aussi: bool) {
        let places: BTreeMap<JoueurId, usize> = self.places().map(|(p, q)| (q, p)).collect();
        let la: BTreeMap<usize, (JoueurId, Value)> = self.session.participants().iter().map(|p| {
            let place = places[&p.id];
            (place, (p.id, json!({"k": "la", "place": place, "id": p.id, "nom": p.nom, "role": p.role, "present": p.present})))
        }).collect();
        for (place, (qui, _)) in &self.montres {
            if la.get(place).is_none_or(|(q, _)| q != qui) {
                self.ligne("joueur", &json!({"k": "parti", "place": place}));
            }
        }
        for (place, joueur) in &la {
            if le_ping_aussi || self.montres.get(place) != Some(joueur) {
                let mut quoi = joueur.1.clone();
                quoi["ping"] = self.p.ping_ms(*place as u32).into();
                self.ligne("joueur", &quoi);
            }
        }
        self.montres = la;
    }

    fn tout_redire(&mut self) {
        self.ligne("etat", &json!({"k": "neuf"}));
        self.dire_mes_droits();
        if let Some(Ok(regles)) = self.session.fiche().map(|f| serde_json::to_string(&f.regles)) {
            self.p.dire_au_jeu(format!("regles\t{regles}"));
        }
        for (module, quoi) in self.session.registre().montrer() {
            self.ligne(module, &quoi);
        }
        self.montres.clear();
        self.montrer_les_joueurs(true);
        self.a_la_porte.values().for_each(|l| self.ligne("entree", l));
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn arriver_c_est_etre_vu_la() {
        let but = json!({"k": "arrive", "partie": "1-0", "essai": 0, "etape": 0, "x": 400, "y": 250, "z": 10});
        let dit = |vu| {
            let mut q = but.clone();
            situer(&mut q, vu);
            [q["x"].as_i64(), q["y"].as_i64(), q["z"].as_i64()].map(Option::unwrap)
        };
        assert_eq!(dit(Some([385.0, 262.0, 12.0])), [400, 250, 10], "la, au retard pres");
        assert_eq!(dit(Some([-2_000.4, 250.0, 10.0])), [-2_000, 250, 10], "il est encore loin");
        assert_eq!(dit(None), [i64::MAX; 3], "il ne dit pas ou il est");
        for autre in [json!({"k": "fait", "action": "colis_1"}), json!("arrive"), json!(null), json!([1]), json!({"k": "arrive", "x": "ici"})] {
            let mut q = autre.clone();
            situer(&mut q, Some([1.0; 3]));
            assert_eq!(q == autre, autre["k"] != "arrive", "{q}");
        }
    }

    /// La liaison d'abord, la fluidite ensuite, la place pour finir. Un petit ecart ne decide de rien.
    #[test]
    fn le_mieux_place() {
        let rang = |place, (relies, retard, etats)| Pret { vu: 0, relies, retard, etats }.rang(2, place);
        let premier = |gens: [(usize, u32, u32); 3]| (1..=3u8).min_by_key(|&i| rang(i, gens[usize::from(i) - 1])).unwrap();
        assert_eq!(premier([(2, 20, 30), (2, 20, 30), (2, 20, 30)]), 1, "egaux : la place");
        assert_eq!(premier([(1, 5, 30), (2, 35, 12), (1, 5, 30)]), 2, "relie a tous, meme s'il rame");
        assert_eq!(premier([(2, 180, 30), (2, 170, 30), (2, 30, 14)]), 3, "le plus court retard");
        assert_eq!(premier([(2, 20, 9), (2, 35, 29), (2, 20, 11)]), 2, "a liaison egale, le jeu le plus fluide");
        assert_eq!(premier([(2, 38, 27), (2, 2, 30), (2, 2, 30)]), 1, "un ecart sans importance");
        // Un vieux programme ne dit rien de lui : apres tous ceux qui parlent, mais il compte.
        assert_eq!(premier([(0, u32::MAX, 0), (2, 300, 5), (0, u32::MAX, 0)]), 2);
        assert_eq!(premier([(0, u32::MAX, 0), (0, u32::MAX, 0), (0, u32::MAX, 0)]), 1);
    }

    #[test]
    fn l_hote_est_toujours_a_la_place_zero() {
        assert_eq!([0, 1, 2, 3].map(|p| place_rapide(p, 0, false)), [0, 1, 2, 3]);
        assert_eq!([0, 1, 2, 3].map(|p| place_rapide(p, 2, false)), [2, 1, 0, 3]);
    }

    #[test]
    fn une_place_ne_change_jamais() {
        for hote in 0..4 {
            assert_eq!([0, 1, 2, 3].map(|p| place_rapide(p, hote, true)), [0, 1, 2, 3]);
        }
    }
}
