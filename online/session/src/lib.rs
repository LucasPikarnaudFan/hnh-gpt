// SPDX-License-Identifier: GPL-3.0-or-later
//! La session de HNH Online : qui entre, qui demande quoi, qui en est ou, et qui prend la suite quand l'hote s'en va.
//!
//! Aucun reseau, aucun disque, aucune horloge : l'appelant donne les messages et l'heure (`ms`, qui ne recule pas et compte aussi les
//! veilles du PC), et fait ce que disent les `Sortie`, DANS L'ORDRE. Ce qu'il doit tenir :
//! - `de` et `qui` sont prouves par la liaison, jamais lus dans un message ;
//! - entre deux PC, l'ordre est garde et rien ne manque tant que la liaison tient. `relie` a l'ouverture, `delie` a la coupure ; ce qui
//!   restait en route est perdu, la session s'en remet seule ;
//! - `battre` 5 a 20 fois par seconde, meme quand le jeu charge ;
//! - tant que la partie dure, chercher a relier `hote()`. Relier les invites entre eux ne sert qu'a la releve automatique, eteinte d'office ;
//! - ce qu'on ecrit : un `Enregistrer` rendu pendant que `hote()` est ce PC est la suite de sa campagne. « Hôte perdu », chez un invite, est une
//!   copie a garder a cote. « Reprise à part » et « Relève sans l'hôte » commencent une autre branche : jamais la suite automatique de celle de
//!   l'ancien hote, c'est lui qui choisit.
//!
//! « Voir la fiche sans entrer » ne demande pas de session : une liaison, `Paquet::Fiche(None)`, et l'hote repond.
#![forbid(unsafe_code)]

mod hote;
mod invite;
mod porte;
mod releve;
mod seau;

use hnh_contrat::{
    Entree, Fait, FicheSession, Id, Instantane, Intention, JoueurId, ModPret, PROTOCOLE, Paquet, Participant, Refus, Registre, Reponse, Role, nom_propre,
};
use porte::PLACES_MAX;
use seau::{Debit, Seau};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Ce qu'un joueur entre, un inconnu a la porte, peuvent envoyer ; ce qu'un joueur peut demander et dire.
const DEBIT_JOUEUR: Debit = Debit { plein: 400, par_s: 200 };
const DEBIT_VISITEUR: Debit = Debit { plein: 20, par_s: 2 };
const DEBIT_DEMANDES: Debit = Debit { plein: 90, par_s: 30 };
const DEBIT_CHAT: Debit = Debit { plein: 5, par_s: 1 };
/// PC relies a la fois, inconnus compris.
const PAIRS_MAX: usize = 64;
/// Mes demandes encore sans reponse.
const ATTENDUES_MAX: usize = 32;
/// La place d'un joueur coupe reste a lui.
const PLACE_GARDEE: u64 = 15_000;

/// Ce que l'appelant doit faire.
#[derive(Clone, Debug, PartialEq)]
pub enum Sortie {
    Envoyer { vers: JoueurId, paquet: Paquet },
    /// Le jeu et l'interface le montrent.
    Applique(Fait),
    /// L'etat entier vient de changer : tout relire.
    EtatNeuf,
    /// La reponse a une de MES demandes.
    Reponse(Reponse),
    /// A ecrire par `campagne`.
    Enregistrer { motif: String, etat: Box<Instantane> },
    /// Chez l'hote : quelqu'un frappe. Chez un invite, de la part de l'hote : il propose de prendre la suite. `repondre_a` dit oui ou non.
    Demande { de: JoueurId, entree: Entree },
    Message { de: JoueurId, groupe: bool, texte: String },
    /// Pour l'ecran, en francais.
    Annonce { code: String, texte: String },
    /// Couper cette liaison, une fois partis les `Envoyer` d'avant (le `Paquet::Ferme` qui dit pourquoi y est deja).
    Fermer { vers: JoueurId, refus: Refus },
}

/// Ou en est ce PC.
#[derive(Clone, Debug, PartialEq)]
enum Etat {
    /// C'est lui qui juge.
    Hote,
    /// A la porte.
    Porte,
    Dedans,
    /// Dedans, mais l'hote ne repond plus depuis cette heure. Rien ne se juge.
    Perdu { depuis: u64 },
    Fini,
}

/// Un PC relie, ou un joueur dont la place est gardee.
struct Pair {
    relie: bool,
    /// Un joueur coupe : depuis quand.
    parti: Option<u64>,
    /// Il a frappe, l'hote n'a pas encore dit oui ou non.
    frappe: Option<(Entree, u64)>,
    /// L'hote a dit oui pendant une pause : il entrera a la reprise, avec ce role.
    accueil: Option<Role>,
    mods: Vec<ModPret>,
    paquets: Seau,
    demandes: Seau,
    chat: Seau,
    /// Le dernier rattrapage servi.
    servi: Option<u64>,
    /// Quand il est entre par cette liaison : une seconde frappe juste apres est la meme.
    admis: Option<u64>,
    /// Chez l'hote : l'heure du dernier battement auquel il a repondu, et la version de la liste qu'il a.
    accord: Option<u64>,
    vu_rev: u64,
    /// Son jeu vient d'etre relance : il a pu oublier a qui il a donne sa voix.
    neuf: bool,
}

impl Pair {
    fn neuf(ms: u64) -> Self {
        Self {
            relie: false, parti: None, frappe: None, accueil: None, mods: Vec::new(), paquets: Seau::plein(DEBIT_VISITEUR, ms),
            demandes: Seau::plein(DEBIT_DEMANDES, ms), chat: Seau::plein(DEBIT_CHAT, ms), servi: None, admis: None, accord: None, vu_rev: 0, neuf: false,
        }
    }
}

pub struct Session {
    moi: JoueurId,
    /// Ce que je presente a un hote, meme si je le suis en ce moment : je peux redevenir invite.
    entree: Entree,
    hote: JoueurId,
    etat: Etat,
    /// Chez un invite : recue en entrant.
    fiche: Option<FicheSession>,
    registre: Registre,
    participants: Vec<Participant>,
    pairs: BTreeMap<JoueurId, Pair>,
    /// Pour toute la session.
    exclus: BTreeSet<JoueurId>,
    /// Chez l'hote : les membres de la campagne.
    inscrits: BTreeSet<JoueurId>,
    /// L'hote a dit non : pas de nouvelle frappe avant un moment.
    refuses: BTreeMap<JoueurId, u64>,
    /// Mes demandes sans reponse, renvoyees telles quelles apres une coupure.
    attendues: Vec<Intention>,
    chat: Seau,
    suivi: invite::Suivi,
    releve: releve::Releve,
    points: hote::Points,
    /// Le dernier controle d'empreinte envoye.
    controle: u64,
    /// La derniere panne d'un module, dite une fois.
    panne: String,
}

impl Session {
    /// Ce PC ouvre une partie. Son role : createur s'il n'y a pas de campagne, membre sinon ; `repondre_a(moi, true, role)` le corrige.
    pub fn heberger(moi: JoueurId, nom: &str, mut fiche: FicheSession, mut registre: Registre, ms: u64) -> Result<Self, Refus> {
        let nom = nom_propre(nom)?;
        if fiche.exigences.protocole != PROTOCOLE {
            return Err(Refus::nouveau("protocole", "Cette partie est décrite pour une autre version de HNH Online."));
        }
        if !(1..=PLACES_MAX).contains(&fiche.places) {
            return Err(Refus::nouveau("places.fausses", format!("Une partie compte de 1 à {PLACES_MAX} places.")));
        }
        let avant = (registre.epoque(), registre.seq());
        registre.ouvrir_epoque(releve::epoque_neuve(releve::mandat_de(avant.0) + 1, avant, ms, &moi, &fiche.session))?;
        fiche.hote = nom.clone();
        let role = if fiche.campagne.is_none() { Role::Proprietaire } else { Role::Membre };
        let x = &fiche.exigences;
        let mods = x.mods.iter().map(|m| ModPret { id: m.id.clone(), version: m.version, empreinte: m.empreinte }).collect();
        let entree = Entree { nom: nom.clone(), protocole: PROTOCOLE, jeu: x.jeu.clone(), hnh: x.hnh.clone(), mods };
        let mut s = Self::neuve(moi, entree, moi, Etat::Hote, registre, ms);
        s.participants.push(Participant { id: moi, place: 0, nom, role, present: true });
        s.fiche = Some(fiche);
        s.liste_changee();
        s.ouvrir_releve(true);
        Ok(s)
    }

    /// Ce PC veut entrer chez `hote`. Il frappe des que `relie(hote)` est dit.
    pub fn rejoindre(moi: JoueurId, entree: Entree, hote: JoueurId, registre: Registre, ms: u64) -> (Self, Vec<Sortie>) {
        let mut sorties = Vec::new();
        let refus = nom_propre(&entree.nom).err().or_else(|| (moi == hote).then(|| Refus::nouveau("hote.moi", "C'est ta propre partie.")));
        let mut s = Self::neuve(moi, entree, hote, Etat::Porte, registre, ms);
        if let Some(refus) = refus {
            s.etat = Etat::Fini;
            sorties.push(annonce(&refus.code, refus.texte));
        }
        (s, sorties)
    }

    fn neuve(moi: JoueurId, entree: Entree, hote: JoueurId, etat: Etat, registre: Registre, ms: u64) -> Self {
        Self {
            moi, entree, hote, etat, fiche: None, registre, participants: Vec::new(), pairs: BTreeMap::new(), exclus: BTreeSet::new(), inscrits: BTreeSet::new(),
            refuses: BTreeMap::new(), attendues: Vec::new(), chat: Seau::plein(DEBIT_CHAT, ms), suivi: Default::default(), releve: Default::default(), points: Default::default(), controle: ms, panne: String::new(),
        }
    }

    /// Chez l'hote : les membres de la campagne, a redire quand ils changent. Ils voient la fiche entiere avant d'entrer ; un autre, non.
    pub fn inscrire(&mut self, membres: BTreeSet<JoueurId>) {
        self.inscrits = membres;
    }

    /// La liaison existe. Rien n'est lu de quelqu'un avant ce mot.
    pub fn relie(&mut self, qui: JoueurId, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        if self.etat == Etat::Fini || qui == self.moi {
            return s;
        }
        if !self.pairs.contains_key(&qui) && self.pairs.len() >= PAIRS_MAX {
            self.fermer(qui, Refus::nouveau("porte.encombree", "Trop de monde à la porte. Réessaie plus tard."), &mut s);
            return s;
        }
        self.pairs.entry(qui).or_insert_with(|| Pair::neuf(ms)).relie = true;
        self.se_situer(qui, &mut s);
        if qui == self.hote {
            self.hote_relie(ms, &mut s);
        }
        s
    }

    /// La liaison est tombee : ce qui etait en route est perdu.
    pub fn delie(&mut self, qui: JoueurId, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        let Some(p) = self.pairs.get_mut(&qui).filter(|p| p.relie) else { return s };
        (p.relie, p.frappe, p.accueil, p.admis) = (false, None, None, None);
        if self.etat == Etat::Hote && self.present(&qui) {
            self.manquer(qui, ms, &mut s);
        } else if !self.participants.iter().any(|p| p.id == qui) {
            self.pairs.remove(&qui);
        }
        if qui == self.hote && self.etat == Etat::Dedans {
            self.perdre_hote(false, ms, &mut s);
        } else if qui == self.hote && self.etat == Etat::Porte && !self.participants.is_empty() {
            // J'attendais de reprendre ma place : je cherche de nouveau la suite avec les autres.
            self.perdre(false, ms);
        }
        s
    }

    pub fn recevoir(&mut self, de: JoueurId, p: Paquet, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        // Un ancien qui cherche a revenir parle autant qu'un joueur.
        let (juge, joueur) = (self.etat == Etat::Hote, self.deja_vu(&de) && !self.exclus.contains(&de));
        let Some(pair) = self.pairs.get_mut(&de).filter(|p| p.relie) else { return s };
        // Mon hote m'envoie ce qu'il doit ; tous les autres sont bornes.
        if (juge || de != self.hote) && !pair.paquets.prendre(if joueur { DEBIT_JOUEUR } else { DEBIT_VISITEUR }, ms) {
            if juge {
                self.renvoyer(de, Refus::nouveau("messages.trop", "Trop de messages d'un coup : liaison coupée."), ms, &mut s);
            }
            return s;
        }
        if de == self.hote && self.etat == Etat::Dedans {
            self.hote_vivant(ms);
        }
        match p {
            _ if self.etat == Etat::Fini => {}
            Paquet::Releve(v) => self.mot_recu(de, &v, ms, &mut s),
            p if self.etat == Etat::Hote => self.hote_recoit(de, p, ms, &mut s),
            p => self.invite_recoit(de, p, ms, &mut s),
        }
        s
    }

    /// Chez l'hote : oui ou non a celui qui frappe ; ou, pour quelqu'un de deja la (soi compris), son nouveau role.
    /// Chez un invite : oui ou non a l'hote qui propose de prendre la suite.
    pub fn repondre_a(&mut self, qui: JoueurId, oui: bool, role: Role, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        if self.etat == Etat::Hote {
            self.repondre_a_la_porte(qui, oui, role, ms, &mut s);
        } else if qui == self.hote {
            self.repondre_a_l_hote(oui, &mut s);
        }
        s
    }

    /// Dehors pour toute la session.
    pub fn exclure(&mut self, qui: JoueurId, raison: &str, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        if self.etat != Etat::Hote || qui == self.moi {
            s.push(annonce("exclure.non", "Seul l'hôte peut exclure quelqu'un d'autre."));
            return s;
        }
        if self.pas_encore_suivi() {
            s.push(annonce("exclure.pause", "Les autres ne t'ont pas encore rejoint : réessaie quand la partie reprend."));
            return s;
        }
        let raison = porte::phrase(raison, 120);
        let texte = if raison.is_empty() { "L'hôte t'a exclu de cette partie.".to_owned() } else { format!("L'hôte t'a exclu : {raison}") };
        self.exclus.insert(qui);
        // Avant la liste sans lui : qui a cette liste sait aussi qu'il est exclu.
        for vers in self.autres().into_iter().filter(|q| *q != qui) {
            self.dire_exclus(vers, &mut s);
        }
        self.renvoyer(qui, Refus::nouveau("exclu", texte), ms, &mut s);
        s
    }

    /// Une intention. Sans reponse, elle est gardee et renvoyee telle quelle : elle n'agit qu'une fois.
    pub fn demander(&mut self, module: &str, quoi: Value, ms: u64) -> (Id, Vec<Sortie>) {
        let (id, mut s) = (Id::tire(), Vec::new());
        let refus = if self.etat == Etat::Fini {
            Some(Refus::nouveau("session.finie", "La partie est finie."))
        } else if module.len() > 128 || quoi.to_string().len() > 4096 {
            Some(Refus::nouveau("intention.lourde", "Demande trop longue."))
        } else if self.attendues.len() >= ATTENDUES_MAX {
            Some(Refus::nouveau("intention.attente", "La partie est en pause : réessaie quand elle reprend."))
        } else {
            None
        };
        if let Some(refus) = refus {
            s.push(Sortie::Reponse(Reponse::Refuse { id, refus }));
            return (id, s);
        }
        let i = Intention { id, module: module.to_owned(), quoi };
        self.attendues.push(i.clone());
        match self.etat {
            Etat::Hote => self.juger(self.moi, i, ms, &mut s),
            Etat::Dedans => s.push(envoyer(self.hote, Paquet::Intention(i))),
            _ => {}
        }
        (id, s)
    }

    /// Le chat : 240 caracteres visibles, relayes par l'hote.
    pub fn dire(&mut self, texte: &str, groupe: bool, ms: u64) -> Vec<Sortie> {
        let Some(texte) = porte::message(texte) else {
            return vec![annonce("chat.long", "Un message compte de 1 à 240 caractères.")];
        };
        if !matches!(self.etat, Etat::Hote | Etat::Dedans) {
            return vec![annonce("chat.coupe", "Message pas envoyé : l'hôte ne répond pas.")];
        }
        if !self.chat.prendre(DEBIT_CHAT, ms) {
            return vec![annonce("chat.vite", "Doucement : attends un instant avant d'écrire encore.")];
        }
        let mut s = vec![Sortie::Message { de: self.moi, groupe, texte: texte.clone() }];
        if self.etat == Etat::Hote {
            self.relayer(self.moi, groupe, &texte, &mut s);
        } else {
            s.push(envoyer(self.hote, Paquet::Message { de: None, groupe, texte }));
        }
        s
    }

    /// L'hote confie la partie (`None` : au mieux place). Il ne s'arrete qu'une fois sur que l'autre a tout, puis reste comme invite :
    /// `quitter` quand l'annonce « releve.faite » arrive.
    /// `Some(moi)`, quand la partie est en pause, est un choix du joueur. Un invite la continue de son cote : une autre session, une version a part.
    /// L'hote continue la sienne sans attendre les absents.
    pub fn ceder(&mut self, a: Option<JoueurId>, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        self.passer_la_main(a, ms, &mut s);
        s
    }

    /// Abandonne une offre qui n'a pas encore changé l'hôte. Après Passe,
    /// cette instance n'a plus aucun mandat, donc aucun retour en arrière.
    pub fn annuler_offre_depart(&mut self, a: JoueurId) {
        if self.etat == Etat::Hote {
            self.annuler_cession(a);
        }
    }

    /// 5 a 20 fois par seconde.
    pub fn battre(&mut self, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        match self.etat {
            Etat::Fini => {}
            Etat::Hote => self.battre_hote(ms, &mut s),
            _ => self.battre_invite(ms, &mut s),
        }
        s
    }

    /// Sortie propre. L'hote laisse un dernier point de reprise ; ses invites savent qu'il ne jugera plus rien.
    pub fn quitter(&mut self, _ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        if self.etat == Etat::Fini {
            return s;
        }
        let adieu = Refus::nouveau("parti", "Partie quittée.");
        // Un ancien qui attend sa place ne finit pas la : sa liaison tombe, et il cherche la suite avec les autres.
        let a_la_porte: Vec<_> = self.pairs.iter().filter(|(q, p)| p.frappe.is_some() && !self.deja_vu(q)).map(|(q, _)| *q).collect();
        if self.etat == Etat::Hote {
            s.push(Sortie::Enregistrer { motif: "Fin de partie".into(), etat: Box::new(self.registre.instantane()) });
            a_la_porte.into_iter().for_each(|q| self.fermer(q, Refus::nouveau("hote.parti", "L'hôte vient de partir."), &mut s));
        }
        for (vers, _) in std::mem::take(&mut self.pairs).into_iter().filter(|(_, p)| p.relie) {
            if self.participants.iter().any(|p| p.id == vers) || vers == self.hote {
                s.push(envoyer(vers, Paquet::Adieu));
            }
            s.push(Sortie::Fermer { vers, refus: adieu.clone() });
        }
        self.etat = Etat::Fini;
        s
    }

    pub fn registre(&self) -> &Registre {
        &self.registre
    }

    /// Celle de l'hote. Rien tant qu'on n'est pas entre.
    pub fn fiche(&self) -> Option<&FicheSession> {
        self.fiche.as_ref()
    }

    /// Par place. Vide tant qu'on n'est pas entre.
    pub fn participants(&self) -> &[Participant] {
        &self.participants
    }

    pub fn hote(&self) -> JoueurId {
        self.hote
    }

    fn present(&self, qui: &JoueurId) -> bool {
        self.participants.iter().any(|p| p.id == *qui && p.present)
    }

    fn nom(&self, qui: &JoueurId) -> String {
        self.participants.iter().find(|p| p.id == *qui).map_or_else(|| "Quelqu'un".into(), |p| p.nom.clone())
    }

    /// Dire pourquoi, puis couper.
    fn fermer(&mut self, vers: JoueurId, refus: Refus, s: &mut Vec<Sortie>) {
        s.push(envoyer(vers, Paquet::Ferme(refus.clone())));
        s.push(Sortie::Fermer { vers, refus });
        self.pairs.remove(&vers);
    }

    /// Ce qui a change dans la liste, pour l'ecran.
    fn annoncer_liste(&self, avant: &[Participant], s: &mut Vec<Sortie>) {
        for p in self.participants.iter().filter(|p| p.id != self.moi) {
            match avant.iter().find(|a| a.id == p.id) {
                None => s.push(annonce("joueur.la", format!("{} rejoint la partie.", p.nom))),
                Some(a) if a.present && !p.present => s.push(annonce("joueur.coupe", format!("{} ne répond plus. Sa place est gardée un moment.", p.nom))),
                Some(a) if !a.present && p.present => s.push(annonce("joueur.revenu", format!("{} est de retour.", p.nom))),
                Some(_) => {}
            }
        }
        for a in avant.iter().filter(|a| a.id != self.moi && !self.participants.iter().any(|p| p.id == a.id)) {
            s.push(annonce("joueur.parti", format!("{} n'est plus dans la partie.", a.nom)));
        }
    }
}

fn envoyer(vers: JoueurId, paquet: Paquet) -> Sortie {
    Sortie::Envoyer { vers, paquet }
}

fn annonce(code: &str, texte: impl Into<String>) -> Sortie {
    Sortie::Annonce { code: code.into(), texte: texte.into() }
}
