// SPDX-License-Identifier: GPL-3.0-or-later
//! Qui est l'hote, et comment il change. Ces mots passent dans `Paquet::Releve`.
//!
//! D'OFFICE, l'hote reste l'hote tant qu'il n'a pas lui-meme passe la main :
//! - rien de ce que dit un invite ne touche a sa place, et il n'attend jamais les autres pour juger ;
//! - un hote qui passe la main le dit (`Passe`) et ne juge plus jamais ; ses invites n'en croient que lui ;
//! - s'il disparait, la partie est en pause chez les invites, au dernier etat recu. Un invite ne peut pas savoir si l'hote est mort ou si seul
//!   le reseau est tombe ; le seul qui sait est un humain, il peut appeler son ami. Il attend, ou il continue de son cote (`ceder(Some(moi))`) :
//!   une AUTRE session, une version a part. Rien ne se melange, rien ne s'ecrase.
//!
//! La RELEVE AUTOMATIQUE (`Session::releve_automatique`) est eteinte, et le reste tant que les voix ne sont pas signees : un hote qui a perdu les
//! autres croirait encore un membre au programme modifie. Allumee, les joueurs en choisissent un autre :
//! - chaque hote a un MANDAT, le compteur en tete de son epoque ; qui suit un hote, ou lui donne sa voix, ne suit plus jamais un mandat plus
//!   ancien, et ne compte chez le neuf qu'une fois fini le `BAIL` de l'ancien ;
//! - un hote choisi par les voix ne juge rien avant que PLUS de la moitie de la partie l'ait suivi une fois : des lors, aucun hote d'avant ne
//!   peut plus avoir sa moitie ;
//! - ensuite il lui faut la MOITIE (lui compris) de CHAQUE liste de joueurs que quelqu'un peut encore avoir, vue il y a moins de `BAIL` ; sinon la
//!   partie est en pause. Un exclu, ou un absent depuis `ABSENT`, ne compte plus, et l'hote peut decider de continuer sans les absents. S'ils ont
//!   choisi un autre hote entre-temps, il y a deux versions, et chacun l'apprend ;
//! - un hote que la moitie suit ne cede jamais. Celui qui l'a perdue s'efface devant un hote plus neuf, jamais devant une simple voix ;
//! - sans depart annonce, personne ne demande de voix avant `ATTENTE` : l'hote a le temps de revenir. A deux, jamais.
use crate::{Etat, Pair, Session, Sortie, annonce, envoyer, porte};
use hnh_contrat::{Empreinte, Entree, Id, Intention, JoueurId, PROTOCOLE, Paquet, Refus, Reponse, Role};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

const BATTEMENT: u64 = 1_000;
const BAIL: u64 = 5_000;
const ATTENTE: u64 = 10_000;
/// Un joueur qui ne suit plus l'hote depuis ce temps ne retient plus la partie.
const ABSENT: u64 = 60_000;
/// Un hote muet est perdu, meme si la liaison semble tenir.
const SILENCE: u64 = 6_000;
/// Frapper de nouveau, si l'hote n'a pas repondu.
const REFRAPPE: u64 = 3_000;
/// Le successeur a tant de temps pour dire oui, puis tant pour prouver qu'il a tout.
const CONSENTEMENT: u64 = 30_000;
const GEL: u64 = 5_000;
const ESSAIS: u8 = 3;
const EXCLUS_MAX: usize = 256;
const LIGNEE_MAX: usize = 64;
/// Les demandes d'un joueur gardees pendant une pause : tant, tant d'octets chacune, et tant en tout.
const RETENUES_MAX: usize = 32;
const RETENUE_OCTETS: usize = 4_096 + 256;
const RETENUES_OCTETS: usize = 32 * 1_024;
const HEURE_MAX: u64 = 1 << 53;
/// Un mandat qui saute plus loin, ou plus haut, est faux : une epoque reste loin sous 2^53.
const MANDAT_SAUT: u64 = 64;
const MANDAT_MAX: u64 = 1 << 20;
/// Rouvrir une epoque envoie l'etat entier a tous : pas plus souvent.
const ROUVRIR: u64 = 5_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Mot {
    // De l'hote a ses invites.
    /// Les faits de ces numeros vont ensemble, tout ou rien.
    Lot { premier: u64, dernier: u64 },
    /// Je suis la, et voici la version de ma liste. `n` revient tel quel ; `heure` est l'heure commune. `auto` : cette partie sait se choisir un
    /// autre hote. `tient` : la moitie me suit en ce moment.
    Bat { n: u64, heure: u64, rev: u64, auto: bool, pause: bool, tient: bool },
    /// Les changements d'hote deja vecus : l'epoque finie, et son dernier numero garde.
    Lignee { l: Vec<(u64, u64)> },
    Exclus { ids: Vec<JoueurId> },
    /// Veux-tu prendre la suite ?
    Propose,
    /// Tout est arrete ici. Montre ou tu en es.
    Prends,
    /// Je ne juge plus rien : c'est a lui. `entier` : il a tout, et la moitie me suivait encore, il commence tout de suite. Sinon, on m'a dit qu'il
    /// avait ete choisi sans moi.
    Passe { a: JoueurId, entier: bool },
    // D'un invite a l'hote.
    /// `neuf` : mon jeu vient d'etre relance, j'ai oublie a qui j'ai pu donner ma voix.
    La { n: u64, rev: u64, epoque: u64, neuf: bool },
    Veut { refus: Option<Refus> },
    Pret { epoque: u64, seq: u64, empreinte: Empreinte },
    // Entre tous.
    /// L'hote que je suis (ou que je suis moi-meme) dans cette session. `tient` : la moitie le suit, a ma connaissance.
    Ici { session: Id, epoque: u64, hote: JoueurId, #[serde(default)] tient: bool },
    /// J'ai perdu l'hote : ou j'en suis, combien d'autres je vois dans ce cas, si je peux prendre la suite, et ma derniere voix (`neuf` : j'ai pu en
    /// oublier une).
    Perdu { session: Id, epoque: u64, seq: u64, rev: u64, vus: u8, apte: bool, mandat: u64, pour: JoueurId, #[serde(default)] neuf: bool },
    /// Donne-moi ta voix pour ce mandat.
    Vote { session: Id, epoque: u64, seq: u64, rev: u64, vus: u8, n: u64, mandat: u64 },
    Voix { session: Id, n: u64, mandat: u64 },
}

impl Mot {
    pub fn paquet(&self) -> Paquet {
        Paquet::Releve(serde_json::to_value(self).expect("un mot s'ecrit toujours"))
    }
}

fn mot(vers: JoueurId, m: &Mot) -> Sortie {
    envoyer(vers, m.paquet())
}

/// Combien comptent dans cette liste ? `dit` : `None` s'il n'est pas avec moi, sinon « son jeu vient d'etre relance ». Celui-la a pu choisir un
/// autre hote et l'oublier : il ne compte que si personne ne manque, car cet hote serait justement celui qui manque.
fn compter(liste: &BTreeSet<JoueurId>, dit: impl Fn(&JoueurId) -> Option<bool>) -> usize {
    let avec: Vec<bool> = liste.iter().filter_map(dit).collect();
    if avec.len() == liste.len() { avec.len() } else { avec.iter().filter(|neuf| !**neuf).count() }
}

pub(crate) fn mandat_de(epoque: u64) -> u64 {
    epoque >> 32
}

/// Une epoque par hote : son mandat, puis 32 bits tires de l'hote, de la session, du point de depart et de l'heure. Deux PC qui repartent du
/// meme point n'ont donc pas la meme, ni un PC qui a relance son jeu.
pub(crate) fn epoque_neuve(mandat: u64, avant: (u64, u64), ms: u64, moi: &JoueurId, session: &Id) -> u64 {
    let e = Empreinte::de(&[&moi.0[..], &session.0[..], &avant.0.to_be_bytes()[..], &avant.1.to_be_bytes()[..], &ms.to_be_bytes()[..]].concat()).0;
    (mandat << 32) | u64::from(u32::from_be_bytes([e[0], e[1], e[2], e[3]]))
}

/// Comment ce PC devient l'hote.
#[derive(Clone, Copy, PartialEq)]
enum Titre {
    /// Par les voix, pour ce mandat.
    Elu(u64),
    /// L'ancien hote lui a passe la main, avec tout, et la moitie le suivait encore.
    Passe,
    /// Sans l'accord des autres : une autre session, avec lui seul dedans.
    APart,
}

/// Du mieux place au moins bien : la liste la plus neuve (sans elle, personne n'est elu), le plus de faits, celui qui voit le plus de monde, la
/// plus petite place. L'hote envoie tout dans l'ordre : qui a la liste la plus neuve a aussi le plus de faits, sauf panne chez lui.
type Cle = (u64, u64, u64, u8, Reverse<u8>);

struct Perdant {
    cle: Cle,
    apte: bool,
    quand: u64,
    /// Sa derniere voix : pour quel mandat, et a qui.
    mandat: u64,
    pour: JoueurId,
    neuf: bool,
}

struct Cession {
    a: JoueurId,
    /// Il a dit oui : plus rien ne se juge ici.
    gelee: bool,
    essais: u8,
    jusqu_a: u64,
}

#[derive(Default)]
pub(crate) struct Releve {
    /// Cette partie sait se choisir un autre hote : le sien le dit a l'ouverture, et cela ne change plus.
    auto: bool,
    /// Le joueur de ce PC veut bien en etre.
    permise: bool,
    /// Au dernier battement, la moitie suivait mon hote (ou moi).
    tient: bool,
    /// La version de la liste : comptee par l'hote, apprise par ses battements.
    rev: u64,
    lignee: Vec<(u64, u64)>,
    /// Le mandat le plus neuf que j'ai suivi, ou a qui j'ai donne ma voix, et son hote. Rien de plus ancien ne me reprend.
    mandat: (u64, Option<JoueurId>),
    /// L'heure commune, moins la mienne, et la plus tardive deja vue : elle ne recule pas quand l'hote change.
    decalage: i64,
    vue: u64,
    /// Mon dernier battement.
    battu: u64,
    /// Ceux que j'ai vus dans cette partie, et si leur role leur permettait de l'heberger.
    anciens: BTreeMap<JoueurId, bool>,
    /// Ceux dont j'ai deja dit qu'ils jouent leur propre version.
    versions: BTreeSet<JoueurId>,
    /// Le dernier qui a dit heberger la partie, sans que mon hote le dise.
    ailleurs: Option<JoueurId>,

    // Chez l'hote.
    /// Les listes que quelqu'un peut encore croire bonnes : il me faut la moitie de CHACUNE. Il n'en reste qu'une, celle d'aujourd'hui, des que la
    /// moitie de chacune l'a recue.
    listes: Vec<BTreeSet<JoueurId>>,
    /// Plus de la moitie m'a suivi une fois dans cette epoque.
    installe: bool,
    /// Ceux d'une liste qui ne me suivent pas : jusqu'a quand ils comptent encore.
    absents: BTreeMap<JoueurId, u64>,
    /// J'ai dit que la partie continue sans eux.
    sans_eux: bool,
    rouverte: Option<u64>,
    /// Des demandes arrivees pendant une pause, encore ecrites : la, un octet recu n'en tient qu'un.
    retenues: Vec<(JoueurId, Id, String)>,
    /// En pause depuis, et si c'est dit.
    pause: Option<(u64, bool)>,
    cession: Option<Cession>,

    // Chez un invite.
    /// Le dernier signe de vie de l'hote.
    contact: u64,
    pause_hote: bool,
    /// Mon jeu vient d'etre relance, et mon hote n'a pas encore dit que la moitie le suit.
    neuf: bool,
    frappe: Option<u64>,
    /// L'hote et l'epoque qu'il annoncait a ma derniere frappe immediate : une seule par annonce neuve, le reste au rythme de `REFRAPPE`.
    chez: Option<(JoueurId, u64)>,
    /// Le dernier hote a qui j'ai dit « je te suis », et quand.
    la: Option<(JoueurId, u64)>,
    /// Ma voix, laissee a celui-la pendant `ATTENTE` : le temps qu'il s'en serve.
    promis: Option<(JoueurId, u64)>,
    /// L'hote est parti en le disant.
    adieu: bool,
    propose: bool,
    /// Mon joueur ne veut pas prendre la suite.
    refuse: bool,
    /// J'ai passe la main a celui-la ; il ne l'a peut-etre pas su.
    passee: Option<JoueurId>,
    absence_dite: bool,
    perdus: BTreeMap<JoueurId, Perdant>,
    voix: BTreeMap<JoueurId, u64>,
}

impl Session {
    /// La releve automatique, eteinte d'office. Chez l'hote, avant le premier invite : s'il disparait, les autres en choisissent un autre ; en
    /// echange, il ne juge qu'avec la moitie des joueurs. Chez un invite : d'accord pour en etre. A laisser eteinte tant que les voix ne sont pas
    /// signees (voir la tete de `releve.rs`).
    pub fn releve_automatique(&mut self, oui: bool) {
        self.releve.permise = oui;
        if self.etat == Etat::Hote && self.participants.len() == 1 {
            self.releve.auto = oui;
        }
    }

    /// Ce PC aide a choisir un autre hote, et en croit les autres joueurs.
    fn participe(&self) -> bool {
        self.releve.auto && self.releve.permise
    }

    /// Ou en est la releve, en une ligne : pour comprendre un essai rate.
    #[doc(hidden)]
    pub fn releve_en_clair(&self) -> String {
        let (r, court) = (&self.releve, |q: &JoueurId| q.0[0]);
        format!(
            "{:?} auto {} tient {} rev {} mandat {}:{:?} installe {} listes {:?} absents {:?} apte {} promis {:?} perdus {:?} voix {:?} passee {:?} relies {:?}",
            self.etat, r.auto, r.tient, r.rev, r.mandat.0, r.mandat.1.as_ref().map(court), r.installe, r.listes.iter().map(|l| l.iter().map(court).collect::<Vec<_>>()).collect::<Vec<_>>(),
            r.absents.iter().map(|(q, t)| (court(q), *t)).collect::<Vec<_>>(), self.candidat(),
            r.promis.as_ref().map(|p| (court(&p.0), p.1)), r.perdus.iter().map(|(q, p)| (court(q), p.cle, p.apte, p.quand, p.mandat)).collect::<Vec<_>>(),
            r.voix.iter().map(|(q, n)| (court(q), *n)).collect::<Vec<_>>(), r.passee.as_ref().map(court),
            self.pairs.iter().filter(|(_, p)| p.relie).map(|(q, _)| court(q)).collect::<Vec<_>>(),
        )
    }

    // ---------------------------------------------------------------- Pour tous.

    /// L'heure commune : celle des `Contexte`. Elle continue quand l'hote change.
    pub fn heure(&self, ms: u64) -> u64 {
        ms.saturating_add_signed(self.releve.decalage)
    }

    fn session(&self) -> Option<Id> {
        self.fiche.as_ref().map(|f| f.session)
    }

    fn ids(&self) -> BTreeSet<JoueurId> {
        self.participants.iter().map(|p| p.id).collect()
    }

    fn est_de_la_partie(&self, q: &JoueurId) -> bool {
        self.participants.iter().any(|p| p.id == *q)
    }

    /// De cette partie, aujourd'hui ou avant.
    pub(crate) fn deja_vu(&self, q: &JoueurId) -> bool {
        self.est_de_la_partie(q) || self.releve.anciens.contains_key(q)
    }

    fn peut_heberger(&self, q: &JoueurId) -> bool {
        self.participants.iter().any(|p| p.id == *q && p.role.droits().heberger)
    }

    /// Un membre, d'aujourd'hui ou d'avant ma coupure : je peux le croire quand il dit qui heberge.
    fn de_confiance(&self, q: &JoueurId) -> bool {
        (self.peut_heberger(q) || self.releve.anciens.get(q) == Some(&true)) && !self.exclus.contains(q)
    }

    /// Puis-je prendre la suite ? `a_part` : pour moi seul ; sans campagne, tout le monde le peut.
    fn apte(&self, a_part: bool) -> Result<(), Refus> {
        let Some(f) = &self.fiche else { return Err(Refus::nouveau("releve.fiche", "Les règles de la partie ne sont pas encore arrivées.")) };
        if !self.peut_heberger(&self.moi) && !(a_part && f.campagne.is_none()) {
            return Err(Refus::nouveau("releve.role", "Seul un membre de la campagne peut l'héberger."));
        }
        porte::pour_heberger(&f.exigences, &self.entree.mods)
    }

    fn relies_de_la_partie(&self) -> Vec<JoueurId> {
        self.pairs.iter().filter(|(q, p)| p.relie && self.deja_vu(q)).map(|(q, _)| *q).collect()
    }

    /// A chaque liaison : dire a quelqu'un de la partie quel hote je suis. C'est ainsi qu'un ancien hote apprend qu'il ne l'est plus.
    pub(crate) fn se_situer(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        if self.etat != Etat::Porte && self.relies_de_la_partie().contains(&vers) {
            self.dire_mon_hote(vers, s);
        }
    }

    pub(crate) fn dire_mon_hote(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        if let Some(session) = self.session() {
            s.push(mot(vers, &Mot::Ici { session, epoque: self.registre.epoque(), hote: self.hote, tient: self.releve.tient }));
        }
    }

    /// La releve automatique peut trouver quelqu'un.
    pub(crate) fn quelqu_un_peut_suivre(&self) -> bool {
        self.participe() && self.participants.iter().any(|p| p.id != self.hote && p.role.droits().heberger)
    }

    pub(crate) fn mot_recu(&mut self, de: JoueurId, v: &Value, ms: u64, s: &mut Vec<Sortie>) {
        let Ok(m) = Mot::deserialize(v) else { return };
        let (juge, mon_hote, de_la_partie) = (self.etat == Etat::Hote, de == self.hote, self.est_de_la_partie(&de));
        let (dedans, perdu) = (self.etat == Etat::Dedans, matches!(self.etat, Etat::Perdu { .. }));
        // Seul un PC qui cherche un hote ecoute ceux qui en cherchent un. Meme quelqu'un que ma liste n'a pas : la sienne est peut-etre plus neuve.
        let cherche = perdu && self.deja_vu(&de) && self.participe();
        match m {
            Mot::Lot { premier, dernier } if mon_hote && dedans => self.ouvrir_lot(premier, dernier),
            Mot::Bat { n, heure, rev, auto, pause, tient } if mon_hote && dedans => {
                (self.releve.auto, self.releve.tient) = (auto, tient);
                self.releve.neuf &= !tient;
                self.battement_recu(n, heure, rev, pause, ms, s);
            }
            // Il n'etait que muet.
            Mot::Bat { .. } if mon_hote && perdu => self.frapper(ms, s),
            Mot::Lignee { l } if mon_hote && l.len() <= LIGNEE_MAX => self.releve.lignee = l,
            Mot::Exclus { ids } if mon_hote && ids.len() <= EXCLUS_MAX => self.exclus = ids.into_iter().collect(),
            Mot::Propose if mon_hote && dedans => self.proposition_recue(s),
            Mot::Prends if mon_hote && dedans => {
                let (epoque, seq, empreinte) = (self.registre.epoque(), self.registre.seq(), self.registre.empreinte());
                s.push(mot(de, &Mot::Pret { epoque, seq, empreinte }));
            }
            Mot::Passe { a, entier } if mon_hote && (dedans || perdu) => self.passage_recu(a, entier, ms, s),
            Mot::La { n, rev, epoque, neuf } if juge && de_la_partie && n <= ms && epoque == self.registre.epoque() => {
                // La moitie me suit : aucun autre hote n'a pu etre choisi, il n'a rien oublie qui compte.
                let (rev, neuf) = (rev.min(self.releve.rev), neuf && !self.suivi(ms));
                if let Some(p) = self.pairs.get_mut(&de) {
                    (p.accord, p.vu_rev, p.neuf) = (p.accord.max(Some(n)), p.vu_rev.max(rev), neuf);
                }
                self.installer(ms);
            }
            Mot::Veut { refus } if juge => self.successeur_repond(de, refus, ms, s),
            Mot::Pret { epoque, seq, empreinte } if juge => self.preuve_recue(de, (epoque, seq, empreinte), ms, s),
            Mot::Ici { session, epoque, hote, tient } => self.ici_recu(de, (session, epoque, hote, tient), ms, s),
            Mot::Perdu { session, epoque, seq, rev, vus, apte, mandat, pour, neuf } if self.releve.auto && Some(session) == self.session() && self.mandat_possible(mandat) => {
                let mien = mandat_de(self.registre.epoque());
                if perdu && !cherche {
                    return;
                }
                if perdu {
                    let cle = self.cle(&de, epoque, seq, rev, vus);
                    self.releve.perdus.insert(de, Perdant { cle, apte: apte && self.de_confiance(&de), quand: ms, mandat, pour, neuf });
                } else if juge && de_la_partie && (mandat > mien || (mandat == mien && pour != self.moi)) {
                    self.voix_ailleurs(de, epoque, mandat, pour, ms, s);
                } else if juge || epoque < self.registre.epoque() {
                    // Meme s'il n'a plus sa place : il saura ou frapper.
                    self.se_situer(de, s);
                }
            }
            Mot::Vote { session, epoque, seq, rev, vus, n, mandat } if cherche && Some(session) == self.session() && self.mandat_possible(mandat) => {
                let cle = self.cle(&de, epoque, seq, rev, vus);
                if self.accorder_ma_voix(de, cle, mandat, ms) {
                    s.push(mot(de, &Mot::Voix { session, n, mandat }));
                }
            }
            Mot::Voix { session, n, mandat } if cherche && Some(session) == self.session() => {
                if self.releve.mandat == (mandat, Some(self.moi)) && n <= ms && ms < n + BAIL {
                    self.releve.voix.insert(de, n);
                    self.compter_les_voix(ms, s);
                }
            }
            _ => {}
        }
    }

    fn ici_recu(&mut self, de: JoueurId, (session, epoque, hote, tient): (Id, u64, JoueurId, bool), ms: u64, s: &mut Vec<Sortie>) {
        // A la porte pour la premiere fois, je n'ecoute que celui chez qui je frappe.
        if self.etat == Etat::Porte && (self.participants.is_empty() || de == self.hote) {
            let neuf = self.participants.is_empty();
            match hote {
                _ if de != self.hote => {}
                // Il me croit l'hote : la partie n'en a plus, je le cherche avec les autres.
                h if h == self.moi => if !neuf { self.perdre(false, ms) },
                // Il n'est plus l'hote et dit qui l'est ; ou il vient de rouvrir la partie.
                h if neuf || h == de => self.frapper_chez(h, epoque, ms, s),
                h => self.suivre(h, ms, s),
            }
            return;
        }
        if !self.deja_vu(&de) && de != self.hote {
            return;
        }
        if Some(session) != self.session() {
            if hote == de {
                self.dire_versions(de, s);
            }
            return;
        }
        if de == self.hote && hote == de {
            if matches!(self.etat, Etat::Perdu { .. }) {
                self.frapper_chez(hote, epoque, ms, s);
            }
            return;
        }
        let (plus_neuf, juge) = (epoque > self.registre.epoque(), self.etat == Etat::Hote);
        let ecoute = de == self.hote || if juge { self.releve.auto } else { self.participe() };
        if !ecoute {
            // D'office, un hote n'ecoute personne, et un invite n'en croit que le sien.
            if plus_neuf && hote == de && !juge {
                self.releve.ailleurs = Some(de);
                self.dire_ailleurs(s);
            }
            return;
        }
        if epoque < self.registre.epoque() && hote == de {
            // Un hote plus ancien que le mien, et la moitie le suit : il a continue sans nous, il y a deux versions.
            if tient && (matches!(self.etat, Etat::Perdu { .. }) || (juge && self.suivi(ms))) {
                self.dire_versions(de, s);
            }
            if matches!(self.etat, Etat::Hote | Etat::Dedans) {
                self.dire_mon_hote(de, s);
            }
            return;
        }
        if epoque == self.registre.epoque() && hote == de && tient && matches!(self.etat, Etat::Perdu { .. } | Etat::Porte) {
            // On m'avait dit d'aller ailleurs, mais je n'ai suivi personne depuis, et mon ancien hote joue toujours.
            return self.suivre(hote, ms, s);
        }
        // Un inconnu, ou un exclu, ne devient pas mon hote parce qu'il le dit : il faut qu'un membre m'envoie chez lui.
        let connu = self.de_confiance(&de) || (!self.exclus.contains(&hote) && (de == self.hote || self.de_confiance(&hote)));
        if !plus_neuf || hote == self.moi || !connu || !self.mandat_possible(mandat_de(epoque)) {
            return;
        }
        match self.etat {
            // Un hote que la moitie suit ne cede rien. Si l'autre a aussi la sienne, il y a deux versions ; sinon c'est a lui de venir, dans une
            // epoque plus neuve que la sienne.
            Etat::Hote if self.suivi(ms) => {
                if hote == de && tient {
                    self.dire_versions(de, s);
                } else if hote == de && self.rouvrir(mandat_de(epoque), ms, s) {
                    // Seulement dans une epoque neuve : sinon nos deux « c'est moi » se repondraient sans fin.
                    self.dire_mon_hote(de, s);
                }
            }
            Etat::Hote => self.redescendre(hote, ms, s),
            Etat::Dedans if de != self.hote => s.push(mot(self.hote, &Mot::Ici { session, epoque, hote, tient })),
            Etat::Perdu { .. } | Etat::Porte if hote == self.hote => self.frapper_chez(hote, epoque, ms, s),
            Etat::Dedans | Etat::Perdu { .. } | Etat::Porte => self.suivre(hote, ms, s),
            _ => {}
        }
    }

    /// Mon hote ne revient pas, et quelqu'un dit heberger la partie. Rien ne le prouve : au joueur de voir, une fois par personne.
    fn dire_ailleurs(&mut self, s: &mut Vec<Sortie>) {
        if let Some(q) = self.releve.ailleurs.take_if(|_| self.releve.absence_dite) && self.releve.versions.insert(q) {
            let nom = self.nom(&q);
            s.push(annonce("hote.ailleurs", format!("{nom} dit héberger la partie maintenant. Si c'est vrai, demande-lui son code pour le rejoindre.")));
        }
    }

    fn dire_versions(&mut self, de: JoueurId, s: &mut Vec<Sortie>) {
        if self.releve.versions.insert(de) {
            let nom = self.nom(&de);
            s.push(annonce("releve.versions", format!("{nom} joue maintenant sa propre version de cette partie. Pour vous retrouver, l'un doit rejoindre l'autre.")));
        }
    }

    // ---------------------------------------------------------------- Chez l'hote.

    /// Combien de cette liste me suivent en ce moment, moi compris ? `a_jour` : et ont ma derniere liste.
    fn suivent(&self, e: &BTreeSet<JoueurId>, a_jour: bool, ms: u64) -> usize {
        let suit = |p: &&Pair| p.relie && p.accord.is_some_and(|n| ms < n + BAIL) && (!a_jour || p.vu_rev >= self.releve.rev);
        compter(e, |q| if *q == self.moi { Some(false) } else { self.pairs.get(q).filter(suit).map(|p| p.neuf) })
    }

    /// Il compte dans une moitie : ni exclu, ni absent depuis trop longtemps.
    fn compte(&self, q: &JoueurId, ms: u64) -> bool {
        !self.exclus.contains(q) && self.releve.absents.get(q).is_none_or(|t| ms < *t)
    }

    /// Depuis quand chacun manque : `ABSENT`, et il ne compte plus.
    fn compter_les_absents(&mut self, ms: u64) {
        let suit = |q: &JoueurId| self.pairs.get(q).is_some_and(|p| p.relie && p.accord.is_some_and(|n| ms < n + BAIL));
        let manquent: BTreeSet<JoueurId> = self.releve.listes.iter().flatten().filter(|q| **q != self.moi && !suit(q)).copied().collect();
        self.releve.absents.retain(|q, _| manquent.contains(q));
        for q in manquent {
            self.releve.absents.entry(q).or_insert(ms + ABSENT);
        }
    }

    /// La moitie de ceux de cette liste qui comptent ? `de_plus` : meme avec tant de joueurs de plus, qui ne me suivraient pas.
    fn assez(&self, e: &BTreeSet<JoueurId>, a_jour: bool, de_plus: usize, ms: u64) -> bool {
        let e: BTreeSet<JoueurId> = e.iter().filter(|q| self.compte(q, ms)).copied().collect();
        2 * self.suivent(&e, a_jour, ms) >= e.len() + de_plus
    }

    /// D'office, l'hote n'attend personne. Releve automatique : aucun autre ne peut juger, car pour etre choisi il lui faudrait plus de la moitie
    /// d'une de ces listes.
    pub(crate) fn suivi(&self, ms: u64) -> bool {
        !self.releve.auto || (self.releve.installe && self.releve.listes.iter().all(|l| self.assez(l, false, 0, ms)))
    }

    /// La moitie de la partie entiere me suit, absents compris : aucun autre n'a pu etre choisi.
    fn moitie_entiere(&self, ms: u64) -> bool {
        self.releve.listes.iter().all(|l| 2 * self.suivent(l, false, ms) >= l.len())
    }

    /// Choisi par les voix, mais pas encore suivi par plus de la moitie : il ne tient rien.
    pub(crate) fn pas_encore_suivi(&self) -> bool {
        self.releve.auto && !self.releve.installe
    }

    /// La liste peut changer : la moitie me suit, et a deja la derniere. Une entree ou un oubli a la fois.
    pub(crate) fn liste_libre(&self, ms: u64) -> bool {
        self.peut_juger(ms) && self.releve.listes.len() == 1
    }

    /// Laisser entrer quelqu'un ne met pas la partie en pause : il me reste la moitie, meme s'il ne me suit pas encore. Quelqu'un d'une liste
    /// encore en route rentre toujours : c'est peut-etre lui qui manque.
    pub(crate) fn peut_entrer(&self, qui: &JoueurId, ms: u64) -> bool {
        let r = &self.releve;
        r.listes.iter().any(|l| l.contains(qui)) || (self.liste_libre(ms) && (!r.auto || r.listes.iter().all(|l| self.assez(l, false, 1, ms))))
    }

    /// Plus de la moitie me suit dans cette epoque : tous les hotes d'avant sont finis.
    fn installer(&mut self, ms: u64) {
        if !self.releve.installe && self.releve.listes.iter().all(|l| 2 * self.suivent(l, false, ms) > l.len()) {
            self.releve.installe = true;
        }
    }

    /// Un mandat neuf est a moi.
    fn ouvrir_mandat(&mut self, avant: (u64, u64)) {
        let r = &mut self.releve;
        r.mandat = (mandat_de(self.registre.epoque()), Some(self.moi));
        r.lignee.push(avant);
        if r.lignee.len() > LIGNEE_MAX {
            r.lignee.remove(0);
        }
    }

    /// Un mandat plus haut que tout ce que je connais, mais pas absurde.
    fn mandat_possible(&self, m: u64) -> bool {
        m < MANDAT_MAX && m <= self.releve.mandat.0.max(mandat_de(self.registre.epoque())) + MANDAT_SAUT
    }

    /// Ce joueur a donne sa voix apres moi : il ne peut plus me suivre dans cette epoque.
    fn voix_ailleurs(&mut self, de: JoueurId, epoque: u64, mandat: u64, pour: JoueurId, ms: u64, s: &mut Vec<Sortie>) {
        if self.suivi(ms) {
            self.rouvrir(mandat, ms, s);
            self.dire_mon_hote(de, s);
        } else if epoque > self.registre.epoque() && self.de_confiance(&de) && self.releve.pause.is_some_and(|(depuis, _)| ms >= depuis + 2 * BATTEMENT) {
            // J'ai moi-meme perdu plus de la moitie, et un membre a suivi un hote plus neuf. Une voix seule n'y suffit pas : la pause finira sans lui.
            // Rien de cela n'est signe : voila pourquoi la releve automatique reste eteinte.
            if let Some(hote) = [pour, de].into_iter().find(|q| *q != self.moi && self.de_confiance(q)) {
                self.redescendre(hote, ms, s);
            }
        }
    }

    /// La moitie me suit, donc personne n'a pu etre choisi : j'ouvre une epoque au-dessus de ces voix, pour que tous puissent me suivre. Je garde
    /// la main : ceux qui me suivent me l'ont promis pour la duree du `BAIL`, et leur promesse ne depend pas du numero. Faux : trop tot.
    fn rouvrir(&mut self, vu: u64, ms: u64, s: &mut Vec<Sortie>) -> bool {
        let Some(session) = self.session() else { return false };
        let avant = (self.registre.epoque(), self.registre.seq());
        if self.releve.rouverte.is_some_and(|t| ms < t + ROUVRIR) || self.registre.ouvrir_epoque(epoque_neuve(vu + 1, avant, ms, &self.moi, &session)).is_err() {
            return false;
        }
        self.releve.rouverte = Some(ms);
        self.ouvrir_mandat(avant);
        self.pairs.values_mut().for_each(|p| p.admis = None);
        for vers in self.autres() {
            self.preparer_successeur(vers, s);
            s.push(envoyer(vers, Paquet::Etat(Box::new(self.registre.instantane()))));
            s.push(self.bat(vers, ms));
        }
        true
    }

    pub(crate) fn peut_juger(&self, ms: u64) -> bool {
        self.suivi(ms) && !self.releve.cession.as_ref().is_some_and(|c| c.gelee)
    }

    pub(crate) fn ouvrir_releve(&mut self, installe: bool) {
        (self.releve.listes, self.releve.installe) = (vec![self.ids()], installe);
        self.releve.mandat = (mandat_de(self.registre.epoque()), Some(self.moi));
    }

    pub(crate) fn pause_dite(&self) -> bool {
        matches!(self.releve.pause, Some((_, true)))
    }

    /// Une demande arrivee pendant une pause : jugee a la reprise, ou renvoyee par son auteur au prochain hote. Sa taille se verifie avant de la
    /// garder, et chacun a sa part : la memoire ne monte pas.
    pub(crate) fn retenir(&mut self, de: JoueurId, i: Intention, s: &mut Vec<Sortie>) {
        let siennes: Vec<_> = self.releve.retenues.iter().filter(|r| r.0 == de).collect();
        if de == self.moi || siennes.iter().any(|r| r.1 == i.id) {
            return;
        }
        let texte = serde_json::to_string(&i).unwrap_or_default();
        let refus = if texte.len() > RETENUE_OCTETS {
            Refus::nouveau("intention.lourde", "Demande trop longue.")
        } else if siennes.len() >= RETENUES_MAX || texte.len() + siennes.iter().map(|r| r.2.len()).sum::<usize>() > RETENUES_OCTETS {
            Refus::nouveau("intention.attente", "La partie est en pause : réessaie quand elle reprend.")
        } else {
            return self.releve.retenues.push((de, i.id, texte));
        };
        s.push(envoyer(de, Paquet::Reponse(Reponse::Refuse { id: i.id, refus })));
    }

    /// Ce que je sais d'un joueur coupe ne vaut plus : il renverra ses demandes.
    pub(crate) fn oublier(&mut self, qui: &JoueurId, parti_pour_de_bon: bool, ms: u64, s: &mut Vec<Sortie>) {
        self.releve.retenues.retain(|r| r.0 != *qui);
        let accord = self.pairs.get_mut(qui).and_then(|p| {
            p.vu_rev = 0;
            p.accord.take()
        });
        if parti_pour_de_bon && accord.is_some_and(|n| ms < n + BAIL) {
            // Il s'en va, et il me suivait encore : il n'a donne sa voix a personne, elle ne compte plus.
            for l in &mut self.releve.listes {
                l.remove(qui);
            }
        }
        if self.releve.cession.as_ref().is_some_and(|c| c.a == *qui) {
            self.garder_la_partie("Il ne répond plus.", s);
        }
    }

    pub(crate) fn liste_changee(&mut self) {
        self.releve.rev += 1;
        self.connaitre();
        let ids = self.ids();
        if !self.releve.auto {
            self.releve.listes.clear();
        }
        if !self.releve.listes.contains(&ids) {
            self.releve.listes.push(ids);
        }
    }

    /// Ceux que j'ai vus dans cette partie.
    pub(crate) fn connaitre(&mut self) {
        self.releve.anciens.extend(self.participants.iter().map(|p| (p.id, p.role.droits().heberger)));
        while self.releve.anciens.len() > crate::PAIRS_MAX {
            self.releve.anciens.pop_first();
        }
    }

    pub(crate) fn bat(&self, vers: JoueurId, ms: u64) -> Sortie {
        mot(vers, &Mot::Bat { n: ms, heure: self.heure(ms), rev: self.releve.rev, auto: self.releve.auto, pause: self.pause_dite(), tient: self.suivi(ms) })
    }

    /// Ce qu'il faudrait a ce joueur pour prendre la suite.
    pub(crate) fn preparer_successeur(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        s.push(mot(vers, &Mot::Lignee { l: self.releve.lignee.clone() }));
        self.dire_exclus(vers, s);
    }

    pub(crate) fn dire_exclus(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        if self.peut_heberger(&vers) && !self.exclus.is_empty() {
            s.push(mot(vers, &Mot::Exclus { ids: self.exclus.iter().take(EXCLUS_MAX).copied().collect() }));
        }
    }

    pub(crate) fn battre_releve(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        self.compter_les_absents(ms);
        // Sans la moitie de la partie entiere, absents compris, les autres ont pu choisir quelqu'un.
        let entiere = self.moitie_entiere(ms);
        // La moitie de chaque liste a la derniere : plus personne ne peut etre choisi avec une ancienne. Les absents comptent la aussi, sauf si j'ai
        // deja dit que la partie continue sans eux : sinon ils se choisiraient un hote avec elle, et personne n'aurait rien dit.
        let listes = &self.releve.listes;
        let a_jour = listes.iter().all(|l| 2 * self.suivent(l, true, ms) >= l.len());
        let sans_eux = !entiere && self.releve.sans_eux && listes.iter().all(|l| self.assez(l, true, 0, ms));
        if self.releve.installe && listes.len() > 1 && (a_jour || sans_eux) {
            self.releve.listes = vec![self.ids()];
        }
        if self.releve.cession.as_ref().is_some_and(|c| ms >= c.jusqu_a) {
            self.garder_la_partie("Pas de réponse à temps.", s);
        }
        self.releve.tient = self.suivi(ms);
        match (self.releve.tient, self.releve.pause) {
            (false, None) => (self.releve.pause, self.releve.sans_eux) = (Some((ms, false)), false),
            (false, Some((depuis, false))) if ms >= depuis + BATTEMENT => {
                self.releve.pause = Some((depuis, true));
                s.push(annonce("pause", if self.releve.installe {
                    "Les autres ne répondent plus : la partie est en pause, une minute au plus. Tu peux aussi continuer tout de suite sans les absents."
                } else {
                    "Les autres ne t'ont pas encore rejoint : la partie est en pause. Attends-les, ou continue de ton côté : ce sera une version à part."
                }));
            }
            (true, pause) => {
                self.releve.pause = None;
                // Dit une fois ; et encore si la moitie revient, puis repart.
                let seul = self.releve.auto && !entiere;
                if !std::mem::replace(&mut self.releve.sans_eux, seul) && seul {
                    s.push(annonce("pause.sans_eux", "La partie continue sans ceux qui ne répondent plus."));
                } else if matches!(pause, Some((_, true))) {
                    s.push(annonce("pause.fin", "La partie reprend."));
                }
            }
            _ => {}
        }
        if ms >= self.releve.battu + BATTEMENT {
            self.releve.battu = ms;
            s.extend(self.autres().into_iter().map(|vers| self.bat(vers, ms)));
            if self.pause_dite() {
                // Un autre hote est peut-etre la : que chacun sache ou en est l'autre.
                self.relies_de_la_partie().into_iter().for_each(|vers| self.se_situer(vers, s));
            }
        }
        if self.peut_juger(ms) {
            for i in std::mem::take(&mut self.attendues) {
                self.juger(self.moi, i, ms, s);
            }
            for (de, _, texte) in std::mem::take(&mut self.releve.retenues) {
                if let Ok(i) = serde_json::from_str(&texte) {
                    self.juger(de, i, ms, s);
                }
            }
        }
    }

    /// `ceder` : confier la partie. A soi-meme, quand elle est en pause : l'hote continue sans les absents, un invite de son cote.
    pub(crate) fn passer_la_main(&mut self, a: Option<JoueurId>, ms: u64, s: &mut Vec<Sortie>) {
        let a_moi = a == Some(self.moi);
        match self.etat {
            Etat::Hote if a_moi && self.releve.cession.as_ref().is_some_and(|c| !c.gelee) => self.garder_la_partie("Tu as changé d'avis.", s),
            Etat::Hote if a_moi && !self.suivi(ms) && self.releve.installe => self.releve.absents.values_mut().for_each(|t| *t = 0),
            Etat::Hote if a_moi && !self.suivi(ms) => self.prendre_la_suite(Titre::APart, ms, s),
            Etat::Perdu { depuis } if a_moi && (ms >= depuis + ATTENTE || self.releve.adieu) => match self.apte(true) {
                Ok(()) => self.prendre_la_suite(Titre::APart, ms, s),
                Err(refus) => s.push(annonce(&refus.code, refus.texte)),
            },
            Etat::Perdu { .. } if a_moi => s.push(annonce("releve.trop_tot", "Laisse encore quelques secondes à l'hôte pour revenir.")),
            Etat::Hote if !a_moi && self.releve.cession.is_none() => self.proposer(a, ms, s),
            _ => s.push(annonce("ceder.non", "Rien à passer pour l'instant.")),
        }
    }

    fn proposer(&mut self, a: Option<JoueurId>, ms: u64, s: &mut Vec<Sortie>) {
        if !self.suivi(ms) {
            return s.push(annonce("pause", "La partie est en pause : attends que les autres reviennent."));
        }
        let manque = |q: &JoueurId| -> Option<String> {
            let nom = self.nom(q);
            if !self.present(q) || *q == self.moi {
                return Some(format!("{nom} n'est pas là."));
            }
            if !self.peut_heberger(q) {
                return Some(format!("{nom} n'est pas membre de la campagne."));
            }
            match (&self.fiche, self.pairs.get(q)) {
                (Some(f), Some(p)) => porte::pour_heberger(&f.exigences, &p.mods).err().map(|r| format!("{nom} ne peut pas prendre la suite. {}", r.texte)),
                _ => Some(format!("{nom} n'est pas là.")),
            }
        };
        let rang = |r: Role| match r { Role::Proprietaire => 0, Role::Gestionnaire => 1, _ => 2 };
        let choix = match a {
            Some(q) => match manque(&q) {
                None => q,
                Some(pourquoi) => return s.push(annonce("releve.non", pourquoi)),
            },
            None => match self.participants.iter().filter(|p| manque(&p.id).is_none()).min_by_key(|p| (rang(p.role), p.place)) {
                Some(p) => p.id,
                None => return s.push(annonce("releve.personne", "Personne ici ne peut prendre la suite : il faut un membre de la campagne qui a les mêmes mods que toi.")),
            },
        };
        self.releve.cession = Some(Cession { a: choix, gelee: false, essais: 0, jusqu_a: ms + CONSENTEMENT });
        s.push(annonce("releve.proposee", format!("On demande à {} de prendre la suite.", self.nom(&choix))));
        s.push(mot(choix, &Mot::Propose));
    }

    pub(crate) fn annuler_cession(&mut self, a: JoueurId) {
        self.releve.cession.take_if(|offre| offre.a == a);
    }

    fn garder_la_partie(&mut self, pourquoi: &str, s: &mut Vec<Sortie>) {
        if self.releve.cession.take().is_some() {
            s.push(annonce("releve.gardee", format!("Tu gardes la partie. {pourquoi}")));
        }
    }

    fn successeur_repond(&mut self, de: JoueurId, refus: Option<Refus>, ms: u64, s: &mut Vec<Sortie>) {
        if !self.releve.cession.as_ref().is_some_and(|c| c.a == de && !c.gelee) {
            return;
        }
        if let Some(refus) = refus {
            let pourquoi = format!("{} ne prend pas la suite : {}", self.nom(&de), porte::phrase(&refus.texte, 200));
            return self.garder_la_partie(&pourquoi, s);
        }
        self.releve.cession = Some(Cession { a: de, gelee: true, essais: 0, jusqu_a: ms + GEL });
        s.push(mot(de, &Mot::Prends));
    }

    /// Le successeur dit ou il en est. Pareil qu'ici : il a tout, et ce PC ne juge plus rien, quoi qu'il arrive ensuite.
    fn preuve_recue(&mut self, de: JoueurId, sienne: (u64, u64, Empreinte), ms: u64, s: &mut Vec<Sortie>) {
        let Some(c) = self.releve.cession.as_mut().filter(|c| c.a == de && c.gelee) else { return };
        if sienne != (self.registre.epoque(), self.registre.seq(), self.registre.empreinte()) {
            c.essais += 1;
            if c.essais >= ESSAIS {
                return self.garder_la_partie("L'autre PC n'arrive pas à la même partie.", s);
            }
            s.push(envoyer(de, Paquet::Etat(Box::new(self.registre.instantane()))));
            return s.push(mot(de, &Mot::Prends));
        }
        if !self.suivi(ms) || self.releve.listes.len() > 1 {
            return self.garder_la_partie("Les autres ne suivent pas encore tous : réessaie dans un instant.", s);
        }
        // Il refuserait en silence, et plus personne ne tiendrait la partie.
        if !self.peut_heberger(&de) {
            return self.garder_la_partie("Il ne peut plus prendre la suite.", s);
        }
        s.push(Sortie::Enregistrer { motif: "Passage de relais".into(), etat: Box::new(self.registre.instantane()) });
        self.descendre(de, true, ms, s);
        self.releve.passee = Some(de);
    }

    /// Entre chez mon hote : il tient la partie, et il m'y a repris.
    pub fn dedans(&self) -> bool {
        self.etat == Etat::Dedans
    }

    /// Ou en est la main proposee a ce joueur ; vrai : il a dit oui, la partie est en route. Rien : elle ne lui est plus proposee.
    pub fn main_proposee(&self, a: &JoueurId) -> Option<bool> {
        self.releve.cession.as_ref().filter(|c| c.a == *a).map(|c| c.gelee)
    }

    /// L'hote s'en va, et n'a plus le temps d'attendre la reponse : tout ce qu'il a juge est deja parti vers ce joueur, dans l'ordre, et la suite est a
    /// lui des qu'il la lit. Ce PC ne juge plus rien ensuite, meme si l'autre ne la lit jamais : jamais deux hotes.
    pub fn leguer(&mut self, a: JoueurId, ms: u64) -> Vec<Sortie> {
        let mut s = Vec::new();
        if self.etat == Etat::Hote && !self.releve.auto && self.present(&a) && self.peut_heberger(&a) && self.main_proposee(&a).is_some() {
            s.push(Sortie::Enregistrer { motif: "Passage de relais".into(), etat: Box::new(self.registre.instantane()) });
            self.descendre(a, true, ms, &mut s);
            self.releve.passee = Some(a);
        }
        s
    }

    /// Un autre a ete choisi pendant ma coupure. Ma version part au coffre avant toute chose.
    fn redescendre(&mut self, hote: JoueurId, ms: u64, s: &mut Vec<Sortie>) {
        s.push(Sortie::Enregistrer { motif: "Version de l'ancien hôte".into(), etat: Box::new(self.registre.instantane()) });
        self.descendre(hote, false, ms, s);
    }

    /// Ne plus etre l'hote, le dire a tous, et aller chez le neuf.
    fn descendre(&mut self, hote: JoueurId, entier: bool, ms: u64, s: &mut Vec<Sortie>) {
        s.extend(self.autres().into_iter().map(|vers| mot(vers, &Mot::Passe { a: hote, entier })));
        (self.releve.cession, self.releve.pause, self.releve.promis, self.releve.la) = (None, None, None, None);
        self.releve.retenues.clear();
        self.points = Default::default();
        self.suivre(hote, ms, s);
        // Ceux de la porte vont frapper chez lui.
        let a_la_porte: Vec<_> = self.pairs.iter_mut().filter_map(|(q, p)| p.frappe.take().map(|_| *q)).collect();
        a_la_porte.into_iter().for_each(|q| self.dire_mon_hote(q, s));
    }

    // ---------------------------------------------------------------- Chez un invite.

    fn battement_recu(&mut self, n: u64, heure: u64, rev: u64, pause: bool, ms: u64, s: &mut Vec<Sortie>) {
        if heure < HEURE_MAX {
            self.releve.decalage = heure.cast_signed().wrapping_sub(ms.cast_signed());
        }
        self.heure_vue(heure);
        let neuve = std::mem::replace(&mut self.releve.rev, rev) != rev;
        // Celui que je viens de quitter compte peut-etre encore sur moi : le neuf attend que ce soit fini. Et des battements restes bouches arrivent
        // tous ensemble : une reponse suffit.
        let hote = self.hote;
        if self.releve.la.is_none_or(|(q, t)| if q == hote { neuve || ms >= t + BATTEMENT / 2 } else { ms >= t + BAIL }) {
            self.releve.la = Some((hote, ms));
            s.push(mot(hote, &Mot::La { n, rev, epoque: self.registre.epoque(), neuf: self.releve.neuf }));
        }
        if pause != self.releve.pause_hote {
            self.releve.pause_hote = pause;
            s.push(if pause { annonce("pause", "Des joueurs ne répondent plus : la partie est en pause.") } else { annonce("pause.fin", "La partie reprend.") });
        }
    }

    pub(crate) fn heure_vue(&mut self, heure: u64) {
        if heure < HEURE_MAX {
            self.releve.vue = self.releve.vue.max(heure);
        }
    }

    pub(crate) fn hote_vivant(&mut self, ms: u64) {
        self.releve.contact = ms;
    }

    /// Je suis dans la partie de cet hote : ce que je savais d'une absence ne vaut plus. `neuf` : c'est ma premiere entree depuis que mon jeu tourne.
    pub(crate) fn hote_retrouve(&mut self, epoque: u64, neuf: bool, ms: u64) -> Vec<(u64, u64)> {
        self.releve.contact = ms;
        self.releve.neuf |= neuf;
        if epoque != self.registre.epoque() {
            // Le numero de liste d'un autre hote ne vaut rien ici : le premier battement dira le bon.
            self.releve.rev = 0;
        }
        (self.releve.passee, self.releve.adieu, self.releve.propose, self.releve.pause_hote) = (None, false, false, false);
        self.releve.ailleurs = None;
        self.releve.perdus.clear();
        self.releve.voix.clear();
        self.releve.lignee.clone()
    }

    /// Je ne reviens jamais a un hote plus ancien que ma derniere voix.
    pub(crate) fn peut_suivre(&self, epoque: u64) -> bool {
        let (haut, pour) = self.releve.mandat;
        mandat_de(epoque) > haut || (mandat_de(epoque) == haut && pour.is_none_or(|q| q == self.hote))
    }

    pub(crate) fn mandat_suivi(&mut self, epoque: u64) {
        self.releve.mandat = (mandat_de(epoque), Some(self.hote));
    }

    /// Le dernier hote que j'ai suivi est celui d'aujourd'hui.
    pub(crate) fn meme_hote(&self) -> bool {
        self.releve.la.is_some_and(|(q, _)| q == self.hote)
    }

    fn proposition_recue(&mut self, s: &mut Vec<Sortie>) {
        if let Err(refus) = self.apte(false) {
            return s.push(mot(self.hote, &Mot::Veut { refus: Some(refus) }));
        }
        self.releve.propose = true;
        let nom = self.nom(&self.hote);
        s.push(annonce("releve.demande", format!("{nom} te propose de prendre la suite : la partie continuerait sur ton PC.")));
        let entree = Entree { nom, protocole: PROTOCOLE, jeu: self.entree.jeu.clone(), hnh: self.entree.hnh.clone(), mods: Vec::new() };
        s.push(Sortie::Demande { de: self.hote, entree });
    }

    /// Mon joueur a l'hote qui lui propose la suite. Hote perdu : non veut dire « pas moi » si la partie se cherche un hote.
    pub(crate) fn repondre_a_l_hote(&mut self, oui: bool, s: &mut Vec<Sortie>) {
        if matches!(self.etat, Etat::Perdu { .. }) {
            self.releve.refuse = !oui;
        } else if std::mem::take(&mut self.releve.propose) {
            s.push(mot(self.hote, &Mot::Veut { refus: (!oui).then(|| Refus::nouveau("releve.non", "pas maintenant.")) }));
        }
    }

    fn passage_recu(&mut self, a: JoueurId, entier: bool, ms: u64, s: &mut Vec<Sortie>) {
        // Il ne juge plus rien : il ne compte plus sur moi.
        let ancien = self.hote;
        self.releve.la.take_if(|l| l.0 == ancien);
        if a != self.moi {
            self.suivre(a, ms, s);
        } else if entier && self.apte(false).is_ok() {
            self.prendre_la_suite(Titre::Passe, ms, s);
        } else {
            // J'ai ete l'hote, puis mon jeu s'est relance : un autre a peut-etre garde la suite. Les voix choisiront.
            self.perdre(false, ms);
        }
    }

    /// Mon hote est maintenant celui-la : y aller des que la liaison existe.
    fn suivre(&mut self, hote: JoueurId, ms: u64, s: &mut Vec<Sortie>) {
        self.hote = hote;
        // Si je l'avais exclu, les autres l'ont choisi depuis.
        self.exclus.remove(&hote);
        self.perdre(false, ms);
        self.frapper(ms, s);
    }

    pub(crate) fn perdre(&mut self, adieu: bool, ms: u64) {
        self.etat = Etat::Perdu { depuis: ms };
        let (hote, r) = (self.hote, &mut self.releve);
        if adieu {
            r.promis.take_if(|p| p.0 == hote);
            r.la.take_if(|l| l.0 == hote);
        }
        (r.adieu, r.tient, r.absence_dite, r.refuse, r.propose, r.frappe, r.battu) = (adieu, false, false, false, false, None, 0);
        r.perdus.clear();
        r.voix.clear();
    }

    /// Se presenter a l'hote, si la liaison existe.
    pub(crate) fn frapper(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        let hote = self.hote;
        let libre = matches!(self.etat, Etat::Porte | Etat::Perdu { .. }) && self.pairs.get(&hote).is_some_and(|p| p.relie);
        if !libre || self.releve.frappe.is_some_and(|t| ms < t + REFRAPPE) {
            return;
        }
        self.releve.frappe = Some(ms);
        if self.releve.passee == Some(hote) {
            s.push(mot(hote, &Mot::Passe { a: hote, entier: true }));
        }
        s.push(envoyer(hote, Paquet::Entree(self.entree.clone())));
    }

    /// Il vient de prendre la suite, ou de rouvrir la partie : une frappe d'avant ne lui a rien dit.
    fn frapper_chez(&mut self, hote: JoueurId, epoque: u64, ms: u64, s: &mut Vec<Sortie>) {
        if self.releve.chez.replace((hote, epoque)) != Some((hote, epoque)) {
            self.releve.frappe = None;
        }
        self.hote = hote;
        self.frapper(ms, s);
    }

    /// Une liaison neuve avec l'hote : l'ancienne frappe est perdue.
    pub(crate) fn hote_relie(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        self.releve.frappe = None;
        self.frapper(ms, s);
    }

    fn promis_ailleurs(&self, qui: &JoueurId, ms: u64) -> bool {
        self.releve.promis.is_some_and(|(q, t)| q != *qui && ms < t + ATTENTE)
    }

    pub(crate) fn suivre_l_hote(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        match self.etat {
            Etat::Dedans if ms >= self.releve.contact + SILENCE => self.perdre_hote(false, ms, s),
            Etat::Porte if self.releve.frappe.is_some_and(|t| ms >= t + ATTENTE) => self.frapper(ms, s),
            Etat::Perdu { depuis } => {
                self.frapper(ms, s);
                self.chercher_une_suite(depuis, ms, s);
            }
            _ => {}
        }
    }

    fn cle(&self, qui: &JoueurId, epoque: u64, seq: u64, rev: u64, vus: u8) -> Cle {
        (epoque, rev, seq, vus, Reverse(self.participants.iter().find(|p| p.id == *qui).map_or(u8::MAX, |p| p.place)))
    }

    fn ma_cle(&self) -> Cle {
        self.cle(&self.moi, self.registre.epoque(), self.registre.seq(), self.releve.rev, self.releve.perdus.len() as u8)
    }

    /// Je me porterais candidat. Pas celui qui vient de passer la main.
    fn candidat(&self) -> bool {
        self.apte(false).is_ok() && !self.releve.refuse && self.releve.passee.is_none()
    }

    fn assez_attendu(&self, depuis: u64, ms: u64) -> bool {
        // Un hote parti en le disant ne juge plus : le temps que chacun dise ou il en est.
        ms >= depuis + if self.releve.adieu { 2 * BATTEMENT } else { ATTENTE }
    }

    /// Ceux dont il faut plus de la moitie.
    fn electeurs(&self) -> BTreeSet<JoueurId> {
        let mut e = self.ids();
        if self.releve.adieu {
            e.remove(&self.hote);
        }
        e
    }

    fn chercher_une_suite(&mut self, depuis: u64, ms: u64, s: &mut Vec<Sortie>) {
        if ms < self.releve.battu + BATTEMENT {
            return;
        }
        self.releve.battu = ms;
        if !self.participe() {
            // Personne ne le remplace sans son accord.
            return self.dire_l_absence(depuis, ms, s);
        }
        let Some(session) = self.session() else { return };
        self.releve.perdus.retain(|_, p| ms < p.quand + 3 * BATTEMENT);
        self.releve.voix.retain(|_, n| ms < *n + BAIL);
        let (e, ma_cle, apte) = (self.electeurs(), self.ma_cle(), self.candidat());
        let autres = self.relies_de_la_partie();
        autres.iter().for_each(|vers| self.dire_ma_perte(*vers, s));
        if !self.assez_attendu(depuis, ms) && e.len() > 1 {
            return;
        }
        // Demander des voix sans pouvoir gagner ne ferait que fermer le chemin du retour.
        let possible = 2 * compter(&e, |q| if *q == self.moi { Some(self.releve.neuf) } else { self.releve.perdus.get(q).map(|p| p.neuf) }) > e.len();
        let le_mieux = apte && self.releve.perdus.values().all(|p| !p.apte || p.cle < ma_cle);
        if possible && le_mieux && !self.promis_ailleurs(&self.moi, ms) {
            let (haut, pour) = self.releve.mandat;
            let vu = self.releve.perdus.values().map(|p| p.mandat).fold(haut, u64::max);
            // Un autre a deja donne sa voix ailleurs pour ce mandat : il ne me la donnera qu'au suivant.
            let pris = self.releve.perdus.values().any(|p| p.mandat >= haut && p.pour != self.moi);
            if pour != Some(self.moi) || pris || haut <= mandat_de(self.registre.epoque()) {
                self.releve.mandat = (vu + 1, Some(self.moi));
                self.releve.voix.clear();
            }
            self.compter_les_voix(ms, s);
            if self.etat == Etat::Hote {
                return;
            }
            let (epoque, rev, seq, vus, _) = ma_cle;
            let demande = Mot::Vote { session, epoque, seq, rev, vus, n: ms, mandat: self.releve.mandat.0 };
            s.extend(autres.iter().map(|vers| mot(*vers, &demande)));
        } else {
            self.releve.voix.clear();
        }
        self.dire_l_absence(depuis, ms, s);
    }

    /// Ou j'en suis, sans hote : a un autre joueur, ou a un hote que je ne peux plus suivre.
    pub(crate) fn dire_ma_perte(&self, vers: JoueurId, s: &mut Vec<Sortie>) {
        let Some(session) = self.session() else { return };
        let ((epoque, rev, seq, vus, _), (mandat, pour)) = (self.ma_cle(), self.releve.mandat);
        s.push(mot(vers, &Mot::Perdu { session, epoque, seq, rev, vus, apte: self.candidat(), mandat, pour: pour.unwrap_or(self.hote), neuf: self.releve.neuf }));
    }

    fn dire_l_absence(&mut self, depuis: u64, ms: u64, s: &mut Vec<Sortie>) {
        if ms >= depuis + ATTENTE + BAIL && !self.releve.absence_dite {
            self.sans_hote("hote.absent", "L'hôte ne revient pas.", s);
            self.dire_ailleurs(s);
        }
    }

    /// Une fois : le dernier etat recu est a garder, et le joueur sait ou en est la partie, ce qui ne compte pas, et ce qu'il peut faire.
    pub(crate) fn sans_hote(&mut self, code: &str, quoi: &str, s: &mut Vec<Sortie>) {
        self.releve.absence_dite = true;
        if self.peut_heberger(&self.moi) {
            s.push(Sortie::Enregistrer { motif: "Hôte perdu".into(), etat: Box::new(self.registre.instantane()) });
        }
        let demandes = match self.attendues.len() {
            0 => String::new(),
            1 => " Ta dernière demande n'a pas eu de réponse : elle ne compte pas pour l'instant.".to_owned(),
            n => format!(" Tes {n} dernières demandes n'ont pas eu de réponse : elles ne comptent pas pour l'instant."),
        };
        let suite = match self.apte(true) {
            Ok(()) => "Tu peux continuer de ton côté : ce sera une version à part, la sienne ne changera pas.".to_owned(),
            Err(refus) => format!("Tu ne peux pas la continuer seul. {}", refus.texte),
        };
        s.push(annonce(code, format!("{quoi} La partie en est restée à ce que tu as vu en dernier.{demandes} {suite}")));
    }

    /// Ma voix a celui-ci ? Une seule par mandat, et pas si je suis mieux place que lui.
    fn accorder_ma_voix(&mut self, de: JoueurId, cle: Cle, mandat: u64, ms: u64) -> bool {
        let Etat::Perdu { depuis } = self.etat else { return false };
        let (mienne, (haut, pour)) = (self.ma_cle(), self.releve.mandat);
        let oui = self.de_confiance(&de) && self.assez_attendu(depuis, ms) && (cle.0, cle.1) >= (mienne.0, mienne.1)
            && !(self.candidat() && mienne > cle) && !self.promis_ailleurs(&de, ms) && (mandat > haut || (mandat == haut && pour == Some(de)));
        if oui {
            (self.releve.mandat, self.releve.promis) = ((mandat, Some(de)), Some((de, ms)));
            self.releve.voix.clear();
        }
        oui
    }

    fn compter_les_voix(&mut self, ms: u64, s: &mut Vec<Sortie>) {
        let (e, r) = (self.electeurs(), &self.releve);
        let voix = |q: &JoueurId| r.voix.get(q).filter(|n| ms < **n + BAIL).map(|_| r.perdus.get(q).is_none_or(|p| p.neuf));
        let pour = compter(&e, |q| if *q == self.moi { Some(r.neuf) } else { voix(q) });
        if 2 * pour > e.len() && self.candidat() {
            self.prendre_la_suite(Titre::Elu(self.releve.mandat.0), ms, s);
        }
    }

    /// Devenir l'hote, au dernier etat recu.
    fn prendre_la_suite(&mut self, titre: Titre, ms: u64, s: &mut Vec<Sortie>) {
        let (moi, nom, ancien, a_part) = (self.moi, self.nom(&self.moi), self.hote, titre == Titre::APart);
        let (epoque, seq) = (self.registre.epoque(), self.registre.seq());
        // Le remplacant direct a le mandat suivant. Si j'ai deja donne ma voix depuis, un autre a pu etre choisi : je passe au-dessus, et j'attends
        // que plus de la moitie me suive.
        let direct = self.releve.mandat.0 <= mandat_de(epoque);
        let mandat = if let Titre::Elu(m) = titre { m } else { self.releve.mandat.0.max(mandat_de(epoque)) + 1 };
        let Some(fiche) = &mut self.fiche else { return };
        if a_part {
            let e = Empreinte::de(&[&fiche.session.0[..], &moi.0[..], &epoque.to_be_bytes()[..], &seq.to_be_bytes()[..]].concat()).0;
            fiche.session.0.copy_from_slice(&e[..16]);
        }
        fiche.hote = nom;
        let sans_campagne = fiche.campagne.is_none();
        if self.registre.ouvrir_epoque(epoque_neuve(mandat, (epoque, seq), ms, &moi, &fiche.session)).is_err() {
            return;
        }
        let adieu = self.releve.adieu;
        self.connaitre();
        self.participants.retain(|p| p.id == moi || !(a_part || (adieu && p.id == ancien)));
        if a_part && sans_campagne {
            // Comme celui qui ouvre une partie sans campagne.
            self.participants.iter_mut().for_each(|p| p.role = Role::Proprietaire);
        }
        (self.etat, self.hote) = (Etat::Hote, moi);
        self.liste_changee();
        for p in &mut self.participants {
            let pair = self.pairs.entry(p.id).or_insert_with(|| Pair::neuf(ms));
            p.present = p.id == moi || pair.relie;
            // Chacun vient frapper ici ; relie ou non, qui ne vient pas rend sa place.
            (pair.parti, pair.vu_rev, pair.accord, pair.admis) = (Some(ms), 0, None, None);
        }
        self.pairs.remove(&moi);
        self.ouvrir_releve(a_part || (titre == Titre::Passe && direct));
        self.ouvrir_mandat((epoque, seq));
        self.installer(ms);
        let r = &mut self.releve;
        (r.cession, r.pause, r.promis, r.la, r.passee, r.adieu, r.neuf, r.battu) = (None, None, None, None, None, false, false, 0);
        r.decalage = r.decalage.max(r.vue.cast_signed().wrapping_sub(ms.cast_signed()));
        (r.tient, r.sans_eux, r.ailleurs) = (false, false, None);
        r.absents.clear();
        r.retenues.clear();
        r.perdus.clear();
        r.voix.clear();
        self.points = Default::default();
        s.push(if a_part {
            annonce("releve.a_part", "Tu continues la partie de ton côté : c'est une version à part, l'autre n'est pas touchée.")
        } else {
            annonce("releve.prise", "Tu es maintenant l'hôte : la partie continue sur ton PC, au dernier état reçu.")
        });
        // Seule la main passee est la suite de la partie de l'ancien hote ; le reste commence une branche a part.
        let motif = match titre {
            Titre::Passe => "Changement d'hôte",
            Titre::Elu(_) => "Relève sans l'hôte",
            Titre::APart => "Reprise à part",
        };
        s.push(Sortie::Enregistrer { motif: motif.into(), etat: Box::new(self.registre.instantane()) });
        for vers in self.relies_de_la_partie() {
            self.se_situer(vers, s);
        }
    }
}
