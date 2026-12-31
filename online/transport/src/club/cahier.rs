// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce que le Club sait et décide : ni réseau, ni fichier, ni horloge à lui. Tout ce qui vient d'un autre PC est borné ici.
//! La règle : on ne répond qu'à un ami, et la réponse dit s'il est là, dans quel genre de partie et avec combien de joueurs. Rien d'autre.

use super::phrases::{self, Phrase};
use hnh_contrat::{Genre, JoueurId, nom_propre};
use hnh_social::repere;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

/// Millisecondes depuis l'ouverture du Club de ce PC.
pub type Ms = u64;

/// Une question par ami présent. Celle qu'il pose compte aussi : une paire d'amis n'en échange qu'une.
pub const PERIODE: Ms = 20_000;
/// Une question sans réponse se repose aussitôt : un paquet se perd. Deux de suite : absent.
const REESSAI: Ms = 300;
/// Mais une ligne qui change de main (du jeu au launcher, d'une partie à l'autre) refuse aussitôt au lieu de se taire, et revient dans la seconde ou
/// deux : on insiste jusque-là avant de dire quelqu'un parti.
const PASSAGE: Ms = 5_000;
const INSISTER: Ms = 700;
/// Un absent qui revient questionne tout le monde : le chercher souvent ne servirait à rien.
const ABSENT: Ms = 45_000;
const ABSENT_LONGTEMPS: Ms = 120_000;
const COURTE_ABSENCE: u32 = 6;
/// Ma partie change : les amis présents le savent sans attendre, mais pas plus souvent que cela.
const POUSSER: Ms = 1_500;
/// Plus un mot depuis ce temps, malgré tout : absent.
const MUET: Ms = 45_000;
/// Un ami qu'on croit là sans l'avoir encore entendu soi-même le reste jusqu'à sa réponse, et pas plus longtemps que cela.
const CROIRE: Ms = 20_000;
/// Secondes. Une invitation, puis le temps où sa fin reste à l'écran.
pub const VALABLE: u64 = 600;
const FINIE: u64 = 30;
/// Un mot qui n'a pas pu partir au bout de ce temps ne partira plus.
const ATTENTE: Ms = 4_000;
/// Celui que j'invite attend que ma partie s'ouvre : le jeu met parfois des minutes à démarrer.
const OUVRIR: Ms = 900_000;
/// Un mot vit moins de cinq secondes. Écrit avant le dernier lu, il a traîné en route ; bien plus vieux, c'est l'horloge de l'ami qui a reculé.
const TRAINE: Ms = 10_000;
/// Demandes d'ami : une par personne, tant par heure, tant en attente.
const DEMANDES_PAR_HEURE: usize = 6;
const DEMANDES_MAX: usize = 20;
const HEURE: Ms = 3_600_000;
const RENCONTRES_MAX: usize = 20;
/// Mots reçus d'un même ami par minute. Au-delà, il attend.
const MOTS_PAR_MINUTE: u32 = 40;
const AVIS_MAX: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ou {
    #[default]
    Launcher,
    EnJeu,
    Partie,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    Aucune,
    Ouverte,
    Pleine,
}

/// Ce qu'un joueur montre à ses amis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Situation {
    pub nom: String,
    pub ou: Ou,
    pub partie: Place,
    pub joueurs: u8,
    /// Il en est l'hôte, et un ami peut y entrer sans invitation.
    pub hote: bool,
    pub libre: bool,
    /// Deux protocoles différents ne jouent pas ensemble : le dire avant de lancer le jeu.
    pub version: u32,
    /// Secondes depuis que c'est ainsi.
    pub depuis: u64,
}

impl Situation {
    fn propre(mut self) -> Self {
        self.nom = nom_propre(&self.nom).unwrap_or_default();
        self.joueurs = self.joueurs.min(crate::api::JOUEURS as u8);
        self.depuis = self.depuis.min(31_536_000);
        if self.ou != Ou::Partie {
            (self.partie, self.joueurs, self.hote, self.libre) = (Place::Aucune, 0, false, false);
        }
        self
    }
    /// Pareille, à l'heure près.
    fn egale(&self, autre: &Self) -> bool {
        Self { depuis: 0, ..self.clone() } == Self { depuis: 0, ..autre.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
enum Dit {
    Presence,
    /// Sans code : il ne part que vers celui qui accepte.
    Inviter,
    Refuser,
    Rejoindre,
    Adieu,
    // Les réponses.
    Recu,
    Code { code: String },
    Non { motif: String },
}

#[derive(Serialize, Deserialize)]
struct Mot {
    v: u32,
    /// Quand il a été écrit, en millisecondes depuis 1970. 0 : une version qui ne le dit pas.
    #[serde(default)]
    ecrit: u64,
    #[serde(default)]
    etat: Situation,
    dit: Dit,
}

/// Ce que l'on attendait en posant la question. `true` : c'était la seconde chance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Suite {
    Presence,
    Inviter(bool),
    Rejoindre(bool),
    Rien,
}
impl Suite {
    /// Le joueur attend devant son écran : deux essais tiennent en moins de sept secondes.
    pub fn delai(self) -> Duration {
        Duration::from_millis(if self == Self::Presence { 4_000 } else { 3_200 })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sens {
    Recue,
    Envoyee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Issue {
    Attend,
    Acceptee,
    Refusee,
    Expiree,
    Echec,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invitation {
    pub id: JoueurId,
    pub sens: Sens,
    pub etat: Issue,
    /// Faux : ma partie s'ouvre, l'invitation partira avec elle.
    pub partie: bool,
    /// Secondes depuis 1970 : elle survit au passage du launcher au jeu.
    pub quand: u64,
    /// Quand elle a fini ; 0 : elle attend.
    pub fin: u64,
    pub fr: String,
    pub en: String,
}

/// Ma partie, telle que la séance la tient.
#[derive(Clone, Debug, PartialEq)]
pub struct Soiree {
    pub hote: bool,
    /// Vide : elle s'ouvre, ou je n'en suis pas l'hôte.
    pub code: String,
    pub pleine: bool,
    pub genre: Genre,
    pub joueurs: Vec<(JoueurId, String)>,
}
impl Soiree {
    fn avec(&self, qui: &JoueurId) -> bool {
        self.joueurs.iter().any(|(q, _)| q == qui)
    }
}

/// Ce que le programme doit faire pour le joueur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Action {
    /// Entrer chez cet ami, avec son code.
    Rejoindre { id: JoueurId, nom: String, code: String },
    /// Ouvrir une partie ; l'invitation partira avec elle.
    Creer { id: JoueurId, nom: String },
}

#[derive(Clone, Debug, Default)]
struct Ami {
    nom: String,
    la: Option<Situation>,
    /// Faute de mieux, et jusqu'à cette heure-là : ce que l'autre programme de ce PC savait de lui, ou « en jeu » quand il sort de ma partie.
    /// Pour l'écran seulement : aucune invitation ne se ferme là-dessus.
    croit: Option<(Situation, Ms)>,
    /// Le Club le voyait quand il est entré dans ma partie, et il ne s'est pas caché depuis. Faux aussi pour qui n'a pas encore accepté d'être mon ami.
    montre: bool,
    recu: Ms,
    prochaine: Ms,
    en_cours: bool,
    echecs: u32,
    /// Quand est partie la première des questions restées sans réponse.
    muet: Ms,
    /// Ce qu'il sait de moi.
    su: Option<Situation>,
    su_a: Ms,
    /// Depuis quand son état dure, en secondes depuis 1970. 0 : jamais vu.
    depuis: u64,
    /// Quand il a écrit le plus neuf de ses mots, à son horloge.
    ecrit: u64,
    mots: (Ms, u32),
}
impl Ami {
    /// Une question longue à s'ouvrir arrive après une réponse plus neuve. Vrai : ce mot-là n'apprend plus rien.
    fn en_retard(&mut self, ecrit: u64) -> bool {
        let retard = ecrit != 0 && ecrit < self.ecrit && self.ecrit - ecrit < TRAINE;
        if ecrit != 0 && !retard {
            self.ecrit = ecrit;
        }
        retard
    }
    /// Où il est : ce qu'il a dit, sinon ce qu'on en croit encore.
    fn connu(&self, t: Ms) -> Option<&Situation> {
        self.la.as_ref().or_else(|| self.croit.as_ref().filter(|(_, fin)| t < *fin).map(|(s, _)| s))
    }
    /// Où il est ne se sait plus. Vrai : on le savait, ou on le croyait.
    fn oublier(&mut self) -> bool {
        let croit = self.croit.take().is_some();
        self.la.take().is_some() || croit
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VueAmi {
    pub id: JoueurId,
    pub repere: String,
    pub nom: String,
    pub etat: String,
    pub partie: Place,
    pub joueurs: u8,
    pub depuis: u64,
    pub rejoindre: bool,
    /// Il n'a pas encore répondu à ma demande d'ami.
    pub attente: bool,
    /// Son HNH n'est pas de la même version : nous ne jouons pas ensemble.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub autre_version: bool,
    /// Avec `autre_version` : c'est à lui de mettre à jour. Sinon, c'est à moi.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plus_ancien: bool,
    /// Il joue avec moi, et le Club ne le voit pas : après la partie, on n'en dira rien de plus.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub discret: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VueJoueur {
    pub id: JoueurId,
    pub repere: String,
    pub nom: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VueInvitation {
    pub id: JoueurId,
    pub nom: String,
    pub sens: Sens,
    pub etat: Issue,
    pub fr: String,
    pub en: String,
}
/// Une phrase pour le joueur. `n` : l'heure, en millisecondes depuis 1970, jamais deux fois la même.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Avis {
    pub n: u64,
    pub code: String,
    pub fr: String,
    pub en: String,
}

/// Les phrases d'un programme, les plus neuves seulement.
#[derive(Default)]
pub struct Dits(VecDeque<Avis>);
impl Dits {
    pub fn dire(&mut self, heure: u64, code: &str, (fr, en): (String, String)) {
        let n = heure.max(self.0.back().map_or(0, |a| a.n + 1));
        self.0.push_back(Avis { n, code: format!("club.{code}"), fr, en });
        while self.0.len() > AVIS_MAX {
            self.0.pop_front();
        }
    }
    pub fn tous(&self) -> Vec<Avis> {
        self.0.iter().cloned().collect()
    }
}

/// Tout ce que l'écran montre : celui du launcher, et celui du jeu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tableau {
    pub moi: Option<VueJoueur>,
    pub visible: bool,
    /// Le relais répond : sans lui, « absent » ne veut rien dire.
    pub en_ligne: bool,
    pub ou: Ou,
    pub hote: bool,
    pub joueurs: u8,
    pub amis: Vec<VueAmi>,
    pub demandes: Vec<VueJoueur>,
    pub rencontres: Vec<VueJoueur>,
    pub invitations: Vec<VueInvitation>,
    pub avis: Vec<Avis>,
}

pub struct Cahier {
    /// L'heure de ce PC, posée avant chaque appel.
    pub t: Ms,
    moi: JoueurId,
    /// Millisecondes depuis 1970, à l'ouverture.
    base: u64,
    nom: String,
    version: u32,
    visible: bool,
    en_ligne: bool,
    ici: Situation,
    ici_a: Ms,
    soiree: Option<Soiree>,
    amis: BTreeMap<JoueurId, Ami>,
    bloques: BTreeSet<JoueurId>,
    /// Retirés ou refusés : ils frappent dans le vide.
    ecartes: BTreeSet<JoueurId>,
    /// Secondes depuis 1970 où un ami m'a répondu pour la dernière fois : c'est aussi la preuve qu'il m'a dans sa liste.
    vus: BTreeMap<JoueurId, u64>,
    demandes: Vec<JoueurId>,
    recentes: VecDeque<Ms>,
    rencontres: Vec<(JoueurId, String)>,
    invitations: Vec<Invitation>,
    /// À inviter dès que ma partie est ouverte.
    vouloir: Vec<(JoueurId, Ms)>,
    /// Ceux que j'ai invités, ou à qui j'ai donné mon code : ma porte s'ouvre sans rien demander à l'hôte.
    attendus: BTreeSet<JoueurId>,
    /// Chez qui je vais : un double clic ne part pas deux fois.
    chez: BTreeSet<JoueurId>,
    courrier: Vec<(JoueurId, Dit, Suite, Ms)>,
    /// Je viens de me cacher : l'adieu à chacun, écrit avant d'oublier qui était là.
    partants: Option<Vec<(JoueurId, Vec<u8>)>>,
    dits: Dits,
    actions: Vec<Action>,
}

pub fn nom_par_defaut(id: &JoueurId) -> String {
    format!("Joueur {}", repere(id).to_uppercase())
}

fn non(motif: &str) -> Dit {
    Dit::Non { motif: motif.into() }
}

/// Seul l'hôte donne son code : il doit nommer celui qui répond, et la liaison a prouvé qui c'est.
fn son_code(code: &str, qui: &JoueurId) -> bool {
    code.len() <= 512 && crate::reseau::salon::hote_du_code(code).is_ok_and(|h| h == *qui)
}

impl Cahier {
    pub fn nouveau(moi: JoueurId, version: u32, base: u64) -> Self {
        Self {
            t: 0, moi, base, nom: String::new(), version, visible: true, en_ligne: false, ici: Situation::default(), ici_a: 0, soiree: None, amis: BTreeMap::new(),
            bloques: BTreeSet::new(), ecartes: BTreeSet::new(), vus: BTreeMap::new(), demandes: Vec::new(), recentes: VecDeque::new(), rencontres: Vec::new(),
            invitations: Vec::new(), vouloir: Vec::new(), attendus: BTreeSet::new(), chez: BTreeSet::new(), courrier: Vec::new(), partants: None, dits: Dits::default(), actions: Vec::new(),
        }
    }
    /// L'heure, à chaque passage. Celle de Windows se recale : le launcher et le jeu, ouverts à des moments différents, datent leurs mots pareil.
    pub fn il_est(&mut self, t: Ms, mur: u64) {
        (self.t, self.base) = (t, mur.saturating_sub(t));
    }
    /// Secondes depuis 1970.
    fn heure(&self) -> u64 {
        (self.base + self.t) / 1000
    }

    // ---- ce que ce PC sait de lui-même ----

    /// Les listes de ce PC, relues. Un ami neuf se questionne tout de suite.
    pub fn listes(&mut self, nom: String, amis: BTreeMap<JoueurId, String>, bloques: BTreeSet<JoueurId>, ecartes: BTreeSet<JoueurId>) {
        self.nom = nom;
        self.amis.retain(|q, _| amis.contains_key(q));
        for (q, n) in amis.into_iter().filter(|(q, _)| *q != self.moi) {
            let vu = self.vus.get(&q).copied().unwrap_or(0);
            self.amis.entry(q).or_insert_with(|| Ami { prochaine: self.t, depuis: vu, ..Ami::default() }).nom = n;
        }
        self.vus.retain(|q, _| self.amis.contains_key(q));
        (self.bloques, self.ecartes) = (bloques, ecartes);
        self.demandes.retain(|q| !self.amis.contains_key(q) && !self.bloques.contains(q) && !self.ecartes.contains(q));
        self.invitations.retain(|i| self.amis.contains_key(&i.id) && !self.bloques.contains(&i.id));
    }
    pub fn souvenirs(&mut self, vus: BTreeMap<JoueurId, u64>, demandes: Vec<JoueurId>, rencontres: Vec<(JoueurId, String)>, invitations: Vec<Invitation>) {
        (self.vus, self.demandes, self.rencontres, self.invitations) = (vus, demandes, rencontres, invitations);
    }
    pub fn vus(&self) -> &BTreeMap<JoueurId, u64> {
        &self.vus
    }
    pub fn a_garder(&self) -> (&[JoueurId], &[(JoueurId, String)], &[Invitation]) {
        (&self.demandes, &self.rencontres, &self.invitations)
    }
    pub fn moi(&self) -> JoueurId {
        self.moi
    }
    pub fn est_visible(&self) -> bool {
        self.visible
    }
    /// Invisible, on ne demande rien non plus : une question dirait que je suis là. Les amis me croient partis tout de suite.
    pub fn se_montrer(&mut self, oui: bool) {
        if self.visible != oui {
            self.partants = (!oui).then(|| self.adieux());
            self.visible = oui;
            self.ne_sait_plus();
        }
    }
    /// Qui est là ne se sait plus : je me cache ou me remontre, ou plus rien ne tient la ligne.
    pub fn ne_sait_plus(&mut self) {
        let ici = self.heure();
        for a in self.amis.values_mut() {
            if a.oublier() {
                a.depuis = ici;
            }
            (a.prochaine, a.en_cours, a.su, a.echecs) = (self.t, false, None, 0);
        }
    }
    /// L'autre programme de ce PC me laisse la ligne : ses amis restent à l'écran tels qu'il les montrait, le temps que chacun me réponde. Repartir
    /// de rien les dirait tous absents pendant ce temps-là.
    pub fn reprendre(&mut self, vus: &[VueAmi]) {
        if !self.visible {
            return;
        }
        let (t, ici, version) = (self.t, self.heure(), self.version);
        for v in vus {
            let Some(a) = self.amis.get_mut(&v.id) else { continue };
            // Il jouait avec moi, et cette partie-là est finie pour moi : il joue, depuis maintenant.
            let ensemble = v.etat == "dans_la_partie";
            let ou = match v.etat.as_str() {
                "launcher" => Some(Ou::Launcher),
                "en_jeu" if v.partie != Place::Aucune => Some(Ou::Partie),
                "en_jeu" | "dans_la_partie" if !v.discret => Some(Ou::EnJeu),
                _ => None,
            };
            let version = if v.plus_ancien { 0 } else if v.autre_version { u32::MAX } else { version };
            let croit = ou.map(|ou| {
                let s = Situation {
                    ou, partie: v.partie, joueurs: v.joueurs, hote: v.rejoindre, libre: v.rejoindre, version, ..Situation::default()
                };
                (s.propre(), t + CROIRE)
            });
            (a.la, a.montre, a.croit, a.depuis, a.prochaine) = (None, croit.is_some(), croit, if ensemble { ici } else { v.depuis }, t);
        }
    }
    /// La liaison au relais s'ouvre ou tombe. Revenue : tout le monde est questionné sans attendre.
    pub fn en_ligne(&mut self, oui: bool) {
        if self.en_ligne != oui {
            self.en_ligne = oui;
            for a in self.amis.values_mut() {
                (a.prochaine, a.en_cours, a.su, a.echecs) = (self.t, false, None, 0);
            }
        }
    }
    /// Sans partie : le launcher, ou un jeu en solo.
    pub fn jouer(&mut self, en_jeu: bool) {
        if self.soiree.is_none() {
            self.me_voici(Situation { ou: if en_jeu { Ou::EnJeu } else { Ou::Launcher }, ..Situation::default() });
        }
    }
    pub fn soiree(&mut self, s: Option<Soiree>) {
        if self.soiree == s {
            return;
        }
        let avant = std::mem::replace(&mut self.soiree, s.clone());
        let (t, ici, version) = (self.t, self.heure(), self.version);
        for (q, _) in s.iter().flat_map(|s| &s.joueurs).filter(|(q, _)| !avant.as_ref().is_some_and(|a| a.avec(q))) {
            // Il joue avec moi : ce qu'il disait avant d'entrer ne vaut plus rien, et on ne lui demande plus rien.
            if let Some(a) = self.amis.get_mut(q) {
                a.montre = a.oublier();
            }
        }
        for (q, _) in avant.iter().flat_map(|a| &a.joueurs).filter(|(q, _)| !s.as_ref().is_some_and(|s| s.avec(q))) {
            // Il ne joue plus avec moi : où est-il ? En jeu, sauf s'il vient de dire autre chose. Sa réponse arrive dans l'instant.
            if let Some(a) = self.amis.get_mut(q) {
                a.prochaine = t;
                if a.la.as_ref().is_none_or(|l| l.ou == Ou::Partie) {
                    let montre = (a.oublier() || a.montre) && self.visible;
                    let s = Situation { ou: Ou::EnJeu, version, ..Situation::default() };
                    (a.croit, a.depuis) = (montre.then_some((s, t + CROIRE)), ici);
                }
            }
        }
        let Some(s) = s else {
            self.attendus.clear();
            let fin = self.heure();
            for i in self.invitations.iter_mut().filter(|i| i.sens == Sens::Envoyee && i.etat == Issue::Attend && i.partie) {
                (i.etat, i.fin, (i.fr, i.en)) = (Issue::Expiree, fin, phrases::MA_FINIE.mots(""));
            }
            return self.me_voici(Situation { ou: Ou::EnJeu, ..Situation::default() });
        };
        for (q, nom) in s.joueurs.iter().filter(|(q, _)| *q != self.moi && !self.amis.contains_key(q) && !self.bloques.contains(q)) {
            self.rencontres.retain(|(r, _)| r != q);
            self.rencontres.insert(0, (*q, nom.clone()));
            self.rencontres.truncate(RENCONTRES_MAX);
        }
        self.me_voici(Situation {
            ou: Ou::Partie,
            partie: if s.pleine { Place::Pleine } else { Place::Ouverte },
            joueurs: s.joueurs.len().min(255) as u8,
            hote: s.hote,
            libre: s.hote && s.genre != Genre::Invitation,
            ..Situation::default()
        });
        if s.hote && !s.code.is_empty() {
            for (qui, _) in std::mem::take(&mut self.vouloir) {
                self.inviter(&qui);
            }
        }
    }
    fn me_voici(&mut self, s: Situation) {
        if (s.ou, s.hote) != (self.ici.ou, self.ici.hote) {
            self.ici_a = self.t;
        }
        self.ici = s;
    }
    fn ma_situation(&self) -> Situation {
        Situation { nom: self.nom.clone(), version: self.version, depuis: self.t.saturating_sub(self.ici_a) / 1000, ..self.ici.clone() }
    }
    /// L'hôte a déjà dit oui à celui-là : il l'a invité, ou il lui a ouvert sa partie.
    pub fn attendu(&self, qui: &JoueurId) -> bool {
        self.attendus.contains(qui) && self.amis.contains_key(qui) && !self.bloques.contains(qui)
    }
    pub fn actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }
    pub fn dire(&mut self, p: &Phrase, nom: &str) {
        self.dits.dire(self.base + self.t, p.code, p.mots(nom));
    }
    /// Une phrase qui vient d'ailleurs : la liste d'amis est pleine, ou ne se lit plus.
    pub fn dire_tel_quel(&mut self, texte: &str) {
        self.dits.dire(self.base + self.t, phrases::PANNE.code, (texte.into(), texte.into()));
    }
    pub fn nom_de(&self, qui: &JoueurId) -> String {
        let defaut = nom_par_defaut(qui);
        let ce_soir = || self.soiree.iter().flat_map(|s| &s.joueurs).chain(&self.rencontres).find(|(q, _)| q == qui).map(|(_, n)| n.clone());
        match self.amis.get(qui) {
            // Ajouté par son identifiant seul : son vrai nom, dès qu'il l'a dit.
            Some(a) if a.nom == defaut || a.nom.is_empty() => a.la.as_ref().map(|s| s.nom.clone()).filter(|n| !n.is_empty()).or_else(ce_soir).unwrap_or(defaut),
            Some(a) => a.nom.clone(),
            None => ce_soir().unwrap_or(defaut),
        }
    }
    /// Un nom appris, pour la liste de ce PC.
    pub fn noms_appris(&self) -> Vec<(JoueurId, String)> {
        self.amis.iter().filter(|(q, a)| a.nom == nom_par_defaut(q)).map(|(q, a)| (q, a, self.nom_de(q))).filter(|(_, a, n)| *n != a.nom).map(|(q, _, n)| (*q, n)).collect()
    }

    // ---- ce qui part ----

    fn ecrire(&self, dit: Dit) -> Vec<u8> {
        serde_json::to_vec(&Mot { v: 1, ecrit: self.base + self.t, etat: self.ma_situation(), dit }).unwrap_or_default()
    }

    /// Ce qu'il est temps de dire, `places` mots au plus.
    pub fn a_dire(&mut self, places: usize) -> Vec<(JoueurId, Vec<u8>, Suite)> {
        self.vieillir();
        if !self.en_ligne || !self.visible {
            return Vec::new();
        }
        let (t, ici) = (self.t, self.ma_situation());
        let mut l = Vec::new();
        while l.len() < places && !self.courrier.is_empty() {
            let (qui, dit, suite, _) = self.courrier.remove(0);
            l.push((qui, self.ecrire(dit), suite));
        }
        let mut dus: Vec<(Ms, JoueurId)> = self.amis.iter().filter_map(|(q, a)| {
            let neuf = a.la.is_some() && !a.su.as_ref().is_some_and(|s| s.egale(&ici)) && t >= a.su_a + POUSSER;
            // Celui qui joue avec moi se voit dans la partie : rien à lui demander.
            let libre = !a.en_cours && !self.bloques.contains(q) && !self.soiree.as_ref().is_some_and(|s| s.avec(q));
            (libre && (neuf || t >= a.prochaine)).then_some((a.prochaine, *q))
        }).collect();
        dus.sort();
        for (_, qui) in dus.into_iter().take(places - l.len()) {
            if let Some(a) = self.amis.get_mut(&qui) {
                a.en_cours = true;
            }
            l.push((qui, self.ecrire(Dit::Presence), Suite::Presence));
        }
        for (qui, ..) in &l {
            if let Some(a) = self.amis.get_mut(qui) {
                (a.su, a.su_a) = (Some(ici.clone()), t);
            }
        }
        l
    }

    pub fn adieux_dus(&mut self) -> Option<Vec<(JoueurId, Vec<u8>)>> {
        self.partants.take()
    }
    /// À tous ceux qui me croient là. Caché, personne ne me croit là : une réponse arrivée après coup ne change rien à cela.
    pub fn adieux(&self) -> Vec<(JoueurId, Vec<u8>)> {
        if !self.visible {
            return Vec::new();
        }
        self.amis.iter().filter(|(_, a)| a.la.is_some() || a.croit.is_some() || a.su.is_some()).map(|(q, _)| (*q, self.ecrire(Dit::Adieu))).collect()
    }

    pub fn reponse(&mut self, qui: &JoueurId, suite: Suite, octets: Option<&[u8]>) {
        let lu = octets.and_then(lire);
        match &lu {
            Some(m) => self.il_est_la(qui, m.etat.clone(), m.ecrit),
            None => self.sans_reponse(qui),
        }
        match (suite, lu.map(|m| m.dit)) {
            (Suite::Presence | Suite::Rien, _) => {}
            // Une seconde chance : un paquet a pu se perdre.
            (Suite::Inviter(false), None) => self.courrier.push((*qui, Dit::Inviter, Suite::Inviter(true), self.t)),
            (Suite::Rejoindre(false), None) => self.courrier.push((*qui, Dit::Rejoindre, Suite::Rejoindre(true), self.t)),
            (Suite::Inviter(_), Some(Dit::Recu)) => drop(self.finir(qui, Sens::Envoyee, Issue::Attend, &phrases::ENVOYEE)),
            (Suite::Inviter(_), Some(Dit::Non { motif })) => drop(self.finir(qui, Sens::Envoyee, Issue::Echec, phrases::du_motif(&motif))),
            (Suite::Inviter(_), _) => drop(self.finir(qui, Sens::Envoyee, Issue::Echec, &phrases::PARTI)),
            (Suite::Rejoindre(_), Some(Dit::Code { code })) if son_code(&code, qui) => {
                self.chez.remove(qui);
                self.actions.push(Action::Rejoindre { id: *qui, nom: self.nom_de(qui), code });
            }
            (Suite::Rejoindre(_), Some(Dit::Non { motif })) => self.rater(qui, phrases::du_motif(&motif)),
            (Suite::Rejoindre(_), _) => self.rater(qui, &phrases::PARTI),
        }
    }
    /// Je n'entre pas chez lui : son invitation le dit, ou une phrase s'il n'y en avait pas.
    fn rater(&mut self, qui: &JoueurId, p: &Phrase) {
        self.chez.remove(qui);
        if !self.finir(qui, Sens::Recue, Issue::Echec, p) {
            let nom = self.nom_de(qui);
            self.dire(p, &nom);
        }
    }

    fn sans_reponse(&mut self, qui: &JoueurId) {
        let (t, ici) = (self.t, self.heure());
        let Some(a) = self.amis.get_mut(qui) else { return };
        (a.en_cours, a.su) = (false, None);
        if a.echecs == 0 {
            a.muet = a.su_a;
        }
        if a.echecs == 1 && t < a.muet + PASSAGE && a.connu(t).is_some() {
            a.prochaine = t + INSISTER;
            return;
        }
        a.echecs = a.echecs.saturating_add(1);
        a.prochaine = t + match a.echecs {
            1 => REESSAI,
            n if n <= COURTE_ABSENCE => ABSENT,
            _ => ABSENT_LONGTEMPS,
        };
        if a.echecs >= 2 && a.oublier() {
            a.depuis = ici;
        }
    }
    fn il_est_la(&mut self, qui: &JoueurId, s: Situation, ecrit: u64) {
        let (t, ici, s) = (self.t, self.heure(), s.propre());
        let Some(a) = self.amis.get_mut(qui) else { return };
        if a.en_retard(ecrit) {
            a.en_cours = false;
            return;
        }
        let debut = ici.saturating_sub(s.depuis);
        // Le même état redit : quelques secondes d'écart ne sont pas une nouvelle.
        let pareil = a.connu(t).is_some_and(|l| (l.ou, l.hote) == (s.ou, s.hote)) && a.depuis.abs_diff(debut) <= 5;
        if !pareil {
            a.depuis = debut;
        }
        (a.la, a.croit, a.recu, a.prochaine, a.en_cours, a.echecs) = (Some(s), None, t, t + PERIODE, false, 0);
        self.vus.insert(*qui, ici);
    }

    // ---- ce qui arrive ----

    /// Quelqu'un frappe, nommé par le relais. Vrai : un ami, on lui ouvre. Sinon rien ne lui répond.
    pub fn frappe(&mut self, qui: &JoueurId) -> bool {
        let t = self.t;
        if self.bloques.contains(qui) || *qui == self.moi {
            return false;
        }
        if let Some(a) = self.amis.get_mut(qui) {
            if t >= a.mots.0 + 60_000 {
                a.mots = (t, 0);
            }
            a.mots.1 += 1;
            return self.visible && a.mots.1 <= MOTS_PAR_MINUTE;
        }
        // Un inconnu qui frappe au Club : il m'a mis dans sa liste. Je le note ; lui n'en saura rien tant qu'il n'est pas dans la mienne.
        if !self.ecartes.contains(qui) && !self.demandes.contains(qui) && self.demandes.len() < DEMANDES_MAX {
            self.recentes.retain(|d| *d + HEURE > t);
            if self.recentes.len() < DEMANDES_PAR_HEURE {
                self.recentes.push_back(t);
                self.demandes.push(*qui);
            }
        }
        false
    }

    /// Prouvé par la liaison. Rien : on ne lui répond pas.
    pub fn recu(&mut self, qui: &JoueurId, octets: &[u8]) -> Option<Vec<u8>> {
        if !self.visible || !self.amis.contains_key(qui) || self.bloques.contains(qui) {
            return None;
        }
        let m = lire(octets)?;
        let autre_version = m.etat.version != self.version;
        if m.dit == Dit::Adieu {
            let (t, ici) = (self.t, self.heure());
            if let Some(a) = self.amis.get_mut(qui) && !a.en_retard(m.ecrit) {
                (a.la, a.croit, a.montre, a.depuis, a.su, a.echecs, a.prochaine) = (None, None, false, ici, None, 2, t + ABSENT);
            }
            return Some(self.ecrire(Dit::Recu));
        }
        self.il_est_la(qui, m.etat, m.ecrit);
        // Il apprend ma situation avec cette réponse : inutile de la lui redire.
        let (t, ici) = (self.t, self.ma_situation());
        if let Some(a) = self.amis.get_mut(qui) {
            (a.su, a.su_a) = (Some(ici), t);
        }
        let r = match m.dit {
            Dit::Presence => Dit::Presence,
            Dit::Inviter | Dit::Rejoindre if autre_version => non("version"),
            Dit::Inviter => {
                self.noter(qui, Sens::Recue, true, &phrases::INVITE);
                Dit::Recu
            }
            Dit::Refuser => {
                if self.invitations.iter().any(|i| (i.id, i.sens, i.etat) == (*qui, Sens::Envoyee, Issue::Attend)) {
                    self.finir(qui, Sens::Envoyee, Issue::Refusee, &phrases::REFUSEE);
                }
                Dit::Recu
            }
            Dit::Rejoindre => self.ouvrir_a(qui),
            _ => return None,
        };
        Some(self.ecrire(r))
    }
    /// Cet ami veut entrer : le code part s'il est invité, ou si ma partie est ouverte à mes amis.
    fn ouvrir_a(&mut self, qui: &JoueurId) -> Dit {
        let Some(s) = &self.soiree else { return non("fermee") };
        let code = s.code.clone();
        match s {
            s if !s.hote => return non("hote"),
            _ if !self.ici.libre && !self.attendus.contains(qui) => return non("invitation"),
            s if s.pleine && !s.avec(qui) => return non("pleine"),
            _ if code.is_empty() => return non("fermee"),
            _ => {}
        }
        self.attendus.insert(*qui);
        if self.invitations.iter().any(|i| (i.id, i.sens) == (*qui, Sens::Envoyee)) {
            self.finir(qui, Sens::Envoyee, Issue::Acceptee, &phrases::ARRIVE);
        }
        Dit::Code { code }
    }

    fn noter(&mut self, qui: &JoueurId, sens: Sens, partie: bool, p: &Phrase) {
        let (fr, en) = p.mots(&self.nom_de(qui));
        self.invitations.retain(|i| (i.id, i.sens) != (*qui, sens));
        self.invitations.push(Invitation { id: *qui, sens, etat: Issue::Attend, partie, quand: self.heure(), fin: 0, fr, en });
    }
    /// Faux : il n'y en avait pas.
    fn finir(&mut self, qui: &JoueurId, sens: Sens, issue: Issue, p: &Phrase) -> bool {
        let (fin, (fr, en)) = (if issue == Issue::Attend { 0 } else { self.heure() }, p.mots(&self.nom_de(qui)));
        let Some(i) = self.invitations.iter_mut().find(|i| (i.id, i.sens) == (*qui, sens)) else { return false };
        (i.etat, i.fin, i.fr, i.en) = (issue, fin, fr, en);
        true
    }

    /// Le temps passe : invitations trop vieilles, amis muets, mots qui n'ont pas pu partir.
    fn vieillir(&mut self) {
        let (t, ici) = (self.t, self.heure());
        for a in self.amis.values_mut().filter(|a| a.la.is_some() && !a.en_cours && t > a.recu + MUET) {
            (a.la, a.depuis, a.prochaine) = (None, ici, t);
        }
        for a in self.amis.values_mut().filter(|a| a.croit.as_ref().is_some_and(|(_, fin)| t >= *fin)) {
            (a.croit, a.depuis) = (None, ici);
        }
        let finies: Vec<_> = self.invitations.iter().filter(|i| i.etat == Issue::Attend).filter_map(|i| {
            let trop = ici >= i.quand + if i.partie { VALABLE } else { OUVRIR / 1000 };
            // L'hôte qui m'invitait ne tient plus de partie.
            let fermee = i.sens == Sens::Recue && self.amis.get(&i.id).and_then(|a| a.la.as_ref()).is_some_and(|s| !s.hote);
            let p = match i.sens {
                Sens::Recue if fermee => &phrases::PARTIE_FINIE,
                Sens::Recue => &phrases::EXPIREE_RECUE,
                Sens::Envoyee if i.partie => &phrases::EXPIREE_ENVOYEE,
                Sens::Envoyee => &phrases::PAS_OUVERTE,
            };
            (trop || fermee).then_some((i.id, i.sens, p))
        }).collect();
        for (qui, sens, p) in finies {
            self.finir(&qui, sens, Issue::Expiree, p);
        }
        self.invitations.retain(|i| i.fin == 0 || ici < i.fin + FINIE);
        self.vouloir.retain(|(_, fin)| t < *fin);
        while let Some(i) = self.courrier.iter().position(|(.., depuis)| !self.visible || t > depuis + ATTENTE) {
            let (qui, _, suite, _) = self.courrier.remove(i);
            match suite {
                Suite::Inviter(_) => drop(self.finir(&qui, Sens::Envoyee, Issue::Echec, &phrases::HORS_LIGNE)),
                Suite::Rejoindre(_) => self.rater(&qui, &phrases::HORS_LIGNE),
                Suite::Presence | Suite::Rien => {}
            }
        }
    }

    // ---- ce que le joueur demande ----

    pub fn inviter(&mut self, qui: &JoueurId) {
        let (a, s) = (self.amis.get(qui), &self.soiree);
        let la = a.and_then(|a| a.connu(self.t));
        let p = match (a, s) {
            (None, _) => &phrases::PAS_AMI,
            _ if !self.visible => &phrases::INVISIBLE,
            (_, Some(s)) if s.avec(qui) => &phrases::DEJA_LA,
            (_, Some(s)) if !s.hote => &phrases::HOTE_SEUL,
            (Some(a), _) if la.is_none() && a.echecs >= 2 => &phrases::ABSENT,
            _ if la.is_some_and(|l| l.version != self.version) => &phrases::VERSION,
            (_, Some(s)) if s.pleine => &phrases::MA_PLEINE,
            (_, Some(s)) if !s.code.is_empty() => {
                self.attendus.insert(*qui);
                self.noter(qui, Sens::Envoyee, true, &phrases::ENVOI);
                return self.courrier.push((*qui, Dit::Inviter, Suite::Inviter(false), self.t));
            }
            (_, s) => {
                let deja = s.is_some() || self.vouloir.iter().any(|(q, _)| q == qui);
                self.inviter_plus_tard(qui);
                if !deja {
                    self.actions.push(Action::Creer { id: *qui, nom: self.nom_de(qui) });
                }
                return;
            }
        };
        let nom = self.nom_de(qui);
        self.dire(p, &nom);
    }
    /// Ma partie s'ouvre, ici ou dans le jeu qui démarre : l'invitation partira avec elle.
    pub fn inviter_plus_tard(&mut self, qui: &JoueurId) {
        if self.soiree.as_ref().is_some_and(|s| s.hote && !s.code.is_empty()) {
            return self.inviter(qui);
        }
        self.vouloir.retain(|(q, _)| q != qui);
        self.vouloir.push((*qui, self.t + OUVRIR));
        if self.amis.contains_key(qui) {
            self.noter(qui, Sens::Envoyee, false, &phrases::PREPARE);
        }
    }
    /// Le jeu tient la ligne : la partie que je voulais ouvrir est la sienne. Gardée ici, la même demande, plus tard, n'ouvrirait plus rien.
    pub fn confie(&mut self) {
        self.vouloir.clear();
    }
    /// La partie que j'ouvrais pour lui ne s'ouvrira pas : il n'en saura rien.
    pub fn annuler(&mut self, qui: &JoueurId) {
        self.vouloir.retain(|(q, _)| q != qui);
        self.invitations.retain(|i| (i.id, i.sens, i.etat, i.partie) != (*qui, Sens::Envoyee, Issue::Attend, false));
    }
    pub fn accepter(&mut self, qui: &JoueurId) {
        match self.invitations.iter().find(|i| (i.id, i.sens) == (*qui, Sens::Recue)).map(|i| i.etat) {
            Some(Issue::Attend) if !self.visible => self.dire(&phrases::INVISIBLE, ""),
            Some(Issue::Attend) => {
                self.finir(qui, Sens::Recue, Issue::Acceptee, &phrases::J_ARRIVE);
                self.aller_chez(qui);
            }
            // Déjà en route.
            Some(Issue::Acceptee) => {}
            _ => {
                let nom = self.nom_de(qui);
                self.dire(&phrases::EXPIREE_RECUE, &nom);
            }
        }
    }
    fn aller_chez(&mut self, qui: &JoueurId) {
        if self.chez.insert(*qui) {
            self.courrier.push((*qui, Dit::Rejoindre, Suite::Rejoindre(false), self.t));
        }
    }
    pub fn refuser(&mut self, qui: &JoueurId) {
        if let Some(i) = self.invitations.iter().position(|i| (i.id, i.sens) == (*qui, Sens::Recue)) {
            if self.invitations.remove(i).etat == Issue::Attend {
                self.courrier.push((*qui, Dit::Refuser, Suite::Rien, self.t));
            }
        }
    }
    pub fn rejoindre(&mut self, qui: &JoueurId) {
        if self.invitations.iter().any(|i| (i.id, i.sens, i.etat) == (*qui, Sens::Recue, Issue::Attend)) {
            return self.accepter(qui);
        }
        let p = match self.amis.get(qui).map(|a| a.connu(self.t)) {
            None => &phrases::PAS_AMI,
            _ if !self.visible => &phrases::INVISIBLE,
            _ if self.soiree.as_ref().is_some_and(|s| s.avec(qui)) => &phrases::DEJA_ENSEMBLE,
            Some(None) => &phrases::ABSENT,
            Some(Some(s)) if s.ou != Ou::Partie => &phrases::PAS_DE_PARTIE,
            Some(Some(s)) if !s.hote => &phrases::PAS_L_HOTE,
            Some(Some(s)) if s.version != self.version => &phrases::VERSION,
            Some(Some(s)) if s.partie == Place::Pleine => &phrases::PLEINE,
            Some(Some(s)) if !s.libre => &phrases::SUR_INVITATION,
            _ => return self.aller_chez(qui),
        };
        let nom = self.nom_de(qui);
        self.dire(p, &nom);
    }

    // ---- ce que l'écran montre ----

    pub fn tableau(&self) -> Tableau {
        let joueur = |id: &JoueurId, nom: String| VueJoueur { id: *id, repere: repere(id), nom };
        let mut amis: Vec<_> = self.amis.iter().map(|(q, a)| {
            let ensemble = self.soiree.as_ref().is_some_and(|s| s.avec(q));
            let connu = a.connu(self.t);
            let s = connu.cloned().unwrap_or_default();
            let etat = match connu {
                _ if ensemble => "dans_la_partie",
                None => "absent",
                Some(s) if s.ou == Ou::Launcher => "launcher",
                Some(_) => "en_jeu",
            };
            let (partie, joueurs) = if ensemble { (self.ici.partie, self.ici.joueurs) } else { (s.partie, s.joueurs) };
            VueAmi {
                id: *q, repere: repere(q), nom: self.nom_de(q), etat: etat.into(), partie, joueurs, depuis: a.depuis,
                rejoindre: !ensemble && s.hote && s.libre && s.partie == Place::Ouverte && s.version == self.version,
                attente: !ensemble && connu.is_none() && !self.vus.contains_key(q),
                autre_version: connu.is_some_and(|s| s.version != self.version),
                plus_ancien: connu.is_some_and(|s| s.version < self.version),
                discret: ensemble && connu.is_none() && !a.montre,
            }
        }).collect();
        // Ceux avec qui l'on peut jouer d'abord.
        let rang = |a: &VueAmi| match a.etat.as_str() {
            "dans_la_partie" => 0,
            _ if a.rejoindre => 1,
            "en_jeu" => 2,
            "launcher" => 3,
            _ => 4 + u8::from(a.attente),
        };
        amis.sort_by_key(|a| (rang(a), a.nom.to_lowercase(), a.id));
        let croise = |q: &JoueurId| !self.amis.contains_key(q) && !self.bloques.contains(q) && !self.demandes.contains(q);
        Tableau {
            moi: Some(joueur(&self.moi, self.nom.clone())),
            visible: self.visible,
            en_ligne: self.en_ligne,
            ou: self.ici.ou,
            hote: self.ici.hote,
            joueurs: self.ici.joueurs,
            amis,
            demandes: self.demandes.iter().map(|q| joueur(q, self.nom_de(q))).collect(),
            rencontres: self.rencontres.iter().filter(|(q, _)| croise(q)).map(|(q, n)| joueur(q, n.clone())).collect(),
            invitations: self.invitations.iter().map(|i| VueInvitation { id: i.id, nom: self.nom_de(&i.id), sens: i.sens, etat: i.etat, fr: i.fr.clone(), en: i.en.clone() }).collect(),
            avis: self.dits.tous(),
        }
    }
}

fn lire(octets: &[u8]) -> Option<Mot> {
    serde_json::from_slice(octets).ok().filter(|m: &Mot| m.v == 1).map(|m| Mot { etat: m.etat.propre(), ..m })
}
