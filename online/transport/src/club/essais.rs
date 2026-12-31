// SPDX-License-Identifier: GPL-3.0-or-later
//! Trois amis, un inconnu, un bloqué : le Club sans réseau, à l'heure que l'essai choisit.
use super::cahier::*;
use crate::code;
use super::fichiers::{self, Souvenirs};
use super::{Club, Ligne, PRISE, Role, verrou};
use hnh_contrat::{Chemin, Exigences, Faire, Genre, JoueurId, Ordre, PROTOCOLE, Regles, Version};
use hnh_social::Amis;
use iroh::{EndpointAddr, SecretKey};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// 2027, en millisecondes.
const BASE: u64 = 1_798_761_600_000;

struct Pc {
    id: JoueurId,
    nom: &'static str,
    c: Cahier,
    amis: BTreeMap<JoueurId, String>,
    bloques: BTreeSet<JoueurId>,
    ecartes: BTreeSet<JoueurId>,
    /// Les paquets qu'il a envoyés, même sans réponse.
    partis: usize,
    actions: Vec<Action>,
}

struct Monde {
    t: Ms,
    l: Vec<Pc>,
    coupes: BTreeSet<usize>,
    /// Leur ligne change de main : elle refuse tout de suite, au lieu de se taire.
    fermes: BTreeSet<usize>,
}

fn cle(n: u8) -> SecretKey {
    SecretKey::from_bytes(&[n; 32])
}
/// Un vrai code, avec l'identité de son hôte.
fn code_de(n: u8) -> String {
    let adresse = EndpointAddr::new(cle(n).public()).with_relay_url("https://relais.essai/".parse().unwrap());
    code::ecrire(&code::Invitation { adresse, secret: [n; 16] })
}

impl Monde {
    fn nouveau(noms: &[&'static str]) -> Self {
        let l = noms.iter().enumerate().map(|(i, nom)| {
            let id = crate::identite::joueur(&cle(i as u8 + 1));
            let mut c = Cahier::nouveau(id, 2, BASE);
            c.en_ligne(true);
            Pc { id, nom, c, amis: BTreeMap::new(), bloques: BTreeSet::new(), ecartes: BTreeSet::new(), partis: 0, actions: Vec::new() }
        }).collect();
        let mut m = Self { t: 0, l, coupes: BTreeSet::new(), fermes: BTreeSet::new() };
        (0..m.l.len()).for_each(|i| m.relire(i));
        m
    }
    fn id(&self, i: usize) -> JoueurId {
        self.l[i].id
    }
    fn relire(&mut self, i: usize) {
        let p = &mut self.l[i];
        p.c.t = self.t;
        p.c.listes(p.nom.into(), p.amis.clone(), p.bloques.clone(), p.ecartes.clone());
    }
    fn ajouter(&mut self, qui: usize, ami: usize) {
        let (id, nom) = (self.id(ami), self.l[ami].nom.to_owned());
        self.l[qui].amis.insert(id, nom);
        self.relire(qui);
    }
    fn amis(noms: &[&'static str]) -> Self {
        let mut m = Self::nouveau(noms);
        for a in 0..noms.len() {
            (0..noms.len()).filter(|b| *b != a).for_each(|b| m.ajouter(a, b));
        }
        m
    }
    fn a(&mut self, i: usize) -> &mut Cahier {
        self.l[i].c.t = self.t;
        &mut self.l[i].c
    }
    /// Avance par quarts de seconde, comme le vrai fil du réseau. Une question perdue prend son délai entier.
    fn passer(&mut self, secondes: u64) {
        let fin = self.t + secondes * 1000;
        while self.t < fin {
            self.t += 250;
            for i in 0..self.l.len() {
                let dits = self.a(i).a_dire(12);
                self.l[i].partis += dits.len();
                for (vers, mot, suite) in dits {
                    let j = self.l.iter().position(|p| p.id == vers).unwrap();
                    let moi = self.id(i);
                    if self.fermes.contains(&i) || self.fermes.contains(&j) {
                        self.a(i).reponse(&vers, suite, None);
                        continue;
                    }
                    let perdu = self.coupes.contains(&i) || self.coupes.contains(&j);
                    let reponse = if !perdu && self.a(j).frappe(&moi) { self.a(j).recu(&moi, &mot) } else { None };
                    if reponse.is_none() {
                        // Les autres n'attendent pas celui-là : l'essai compte seulement son retard.
                        self.l[i].c.t = self.t + suite.delai().as_millis() as u64;
                        self.l[i].c.reponse(&vers, suite, None);
                    } else {
                        self.a(i).reponse(&vers, suite, reponse.as_deref());
                    }
                }
                let actions = self.a(i).actions();
                self.l[i].actions.extend(actions);
            }
        }
    }
    fn vue(&mut self, qui: usize, ami: usize) -> VueAmi {
        let id = self.id(ami);
        self.a(qui).tableau().amis.into_iter().find(|a| a.id == id).unwrap()
    }
    fn invitation(&mut self, qui: usize, sens: Sens) -> Option<VueInvitation> {
        self.a(qui).tableau().invitations.into_iter().find(|i| i.sens == sens)
    }
    fn phrase(&mut self, qui: usize) -> String {
        self.a(qui).tableau().avis.last().map(|a| a.code.clone()).unwrap_or_default()
    }
    /// `qui` ouvre une partie à lui, avec ces joueurs en plus.
    fn ouvrir(&mut self, qui: usize, genre: Genre, avec: &[usize], places: usize) {
        let joueurs: Vec<_> = std::iter::once(&qui).chain(avec).map(|j| (self.id(*j), self.l[*j].nom.to_owned())).collect();
        for j in std::iter::once(&qui).chain(avec) {
            let (hote, code) = (*j == qui, if *j == qui { code_de(qui as u8 + 1) } else { String::new() });
            let s = Soiree { hote, code, pleine: joueurs.len() >= places, genre, joueurs: joueurs.clone() };
            self.a(*j).soiree(Some(s));
        }
    }
    /// Aucun mot de `un` ne nomme `autre`, nulle part.
    fn ne_sait_rien_de(&mut self, un: usize, autre: usize) {
        let v = self.vue(un, autre);
        assert_eq!((v.etat.as_str(), v.partie, v.joueurs, v.rejoindre), ("absent", Place::Aucune, 0, false));
    }
}

/// Il se cache pendant qu'une question est en route. Sa réponse arrive après : il ne redit rien à personne en quittant.
#[test]
fn un_absent_ne_dit_plus_au_revoir() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(1);
    let (lea, tom) = (m.id(0), m.id(1));
    let (vers, mot, suite) = loop {
        m.t += 250;
        assert!(m.t < 120_000, "Léa questionne Tom de temps en temps");
        if let Some(d) = m.a(0).a_dire(12).into_iter().find(|d| d.0 == tom) {
            break d;
        }
    };
    assert!(m.a(1).frappe(&lea));
    let reponse = m.a(1).recu(&lea, &mot);
    assert!(reponse.is_some());
    m.a(0).se_montrer(false);
    assert_eq!(m.a(0).adieux_dus().map(|l| l.len()), Some(1), "Tom l'apprend une fois");
    m.a(0).reponse(&vers, suite, reponse.as_deref());
    assert_eq!(m.a(0).adieux().len(), 0, "et plus un mot ensuite");
}

#[test]
fn deux_amis_se_voient_et_se_suivent() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(1);
    let v = m.vue(0, 1);
    assert_eq!((v.etat.as_str(), v.partie, v.rejoindre, v.attente), ("launcher", Place::Aucune, false, false));
    // Tom lance le jeu, puis ouvre une partie : Léa le voit en quelques secondes, sans l'avoir demandé.
    m.a(1).jouer(true);
    m.passer(3);
    assert_eq!(m.vue(0, 1).etat, "en_jeu");
    m.ouvrir(1, Genre::Code, &[], 4);
    m.passer(3);
    let v = m.vue(0, 1);
    assert_eq!((v.etat.as_str(), v.partie, v.joueurs, v.rejoindre), ("en_jeu", Place::Ouverte, 1, true));
    // Depuis quand : le début de sa partie, pas la dernière question.
    let debut = v.depuis;
    m.passer(90);
    assert!(m.vue(0, 1).depuis.abs_diff(debut) <= 5, "l'heure du début ne bouge pas");
    // Une paire d'amis échange une question toutes les vingt secondes, pas deux.
    let avant = m.l[0].partis + m.l[1].partis;
    m.passer(200);
    let n = m.l[0].partis + m.l[1].partis - avant;
    assert!((8..=12).contains(&n), "{n} questions en 200 s");
}

#[test]
fn un_ami_coupe_devient_absent_en_moins_de_trente_secondes() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(5);
    m.coupes.insert(1);
    let mut s = 0;
    while m.vue(0, 1).etat != "absent" {
        m.passer(1);
        s += 1;
        assert!(s <= 30, "encore là après {s} s");
    }
    // Revenu, il questionne tout le monde : Léa le voit aussitôt, sans attendre sa propre question.
    m.coupes.clear();
    m.a(1).en_ligne(false);
    m.a(1).en_ligne(true);
    m.passer(1);
    assert_eq!(m.vue(0, 1).etat, "launcher");
}

/// Il quitte ma partie : il joue toujours, et se voit « en jeu » tout de suite, même si je ne lui avais plus rien demandé depuis longtemps.
#[test]
fn un_ami_qui_sort_de_ma_partie_reste_la() {
    for dedans in [2, 60] {
        let mut m = Monde::amis(&["Lea", "Tom"]);
        m.passer(2);
        m.ouvrir(0, Genre::Code, &[1], 4);
        m.passer(dedans);
        assert_eq!(m.vue(0, 1).etat, "dans_la_partie");
        m.ouvrir(0, Genre::Code, &[], 4);
        let v = m.vue(0, 1);
        assert_eq!((v.etat.as_str(), v.partie, v.rejoindre, v.autre_version, v.attente), ("en_jeu", Place::Aucune, false, false, false), "sorti après {dedans} s");
        // Il répond : rien ne bouge, pas même l'heure.
        m.a(1).soiree(None);
        m.passer(1);
        assert_eq!(m.vue(0, 1).etat, "en_jeu");
        assert!(m.vue(0, 1).depuis.abs_diff(v.depuis) <= 5, "il joue depuis qu'il est sorti");
    }
    // Son PC s'est coupé : deux questions sans réponse, et il est absent.
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(2);
    m.ouvrir(0, Genre::Code, &[1], 4);
    m.passer(60);
    m.coupes.insert(1);
    m.ouvrir(0, Genre::Code, &[], 4);
    assert_eq!(m.vue(0, 1).etat, "en_jeu");
    m.passer(12);
    assert_eq!(m.vue(0, 1).etat, "absent");
}

/// Sa ligne passe du jeu au launcher, ou d'une partie à l'autre : elle refuse deux questions coup sur coup, et il est toujours là. Vu dans la soirée à quatre
/// menus : « absent » pendant 0,8 s, et le bouton « Inviter » avec.
#[test]
fn une_ligne_qui_change_de_main_ne_rend_pas_absent() {
    for sort_de_ma_partie in [true, false] {
        let mut m = Monde::amis(&["Lea", "Tom"]);
        m.passer(2);
        m.a(1).jouer(true);
        m.passer(3);
        if sort_de_ma_partie {
            m.ouvrir(0, Genre::Code, &[1], 4);
            m.passer(10);
        }
        m.fermes.insert(1);
        if sort_de_ma_partie {
            m.ouvrir(0, Genre::Code, &[], 4);
        } else {
            m.passer(17); // ma question de routine tombe pendant ce passage-là
        }
        for s in 1..=3 {
            assert_eq!(m.vue(0, 1).etat, "en_jeu", "à {s} s, sorti de ma partie : {sort_de_ma_partie}");
            m.passer(1);
        }
        m.fermes.clear();
        m.a(1).soiree(None);
        m.passer(1);
        assert_eq!(m.vue(0, 1).etat, "en_jeu");
        // Elle ne revient pas : il est parti, et cela se dit sans attendre longtemps.
        m.fermes.insert(1);
        m.passer(28);
        assert_eq!(m.vue(0, 1).etat, "absent");
    }
}

/// Il se montre absent, et joue avec moi : après la partie, le Club n'en dit rien de plus. Celui qui n'a pas encore accepté ma demande non plus.
#[test]
fn un_ami_discret_le_reste_apres_la_partie() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.passer(2);
    m.a(1).se_montrer(false);
    let adieux = m.a(1).adieux_dus().unwrap();
    m.a(0).recu(&tom, &adieux[0].1).unwrap();
    m.ouvrir(0, Genre::Code, &[1], 4);
    let vus = m.a(0).tableau().amis;
    assert_eq!((vus[0].etat.as_str(), vus[0].discret), ("dans_la_partie", true));
    m.ouvrir(0, Genre::Code, &[], 4);
    assert_eq!(m.vue(0, 1).etat, "absent");
    // Le programme qui prend la suite n'en sait pas plus.
    m.l[0].c = Cahier::nouveau(lea, 2, BASE);
    m.relire(0);
    m.a(0).reprendre(&vus);
    assert_eq!(m.vue(0, 1).etat, "absent");
    // Il se cache en pleine partie : pareil.
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(2);
    m.ouvrir(0, Genre::Code, &[1], 4);
    m.a(1).se_montrer(false);
    let adieux = m.a(1).adieux_dus().unwrap();
    m.a(0).recu(&tom, &adieux[0].1).unwrap();
    m.ouvrir(0, Genre::Code, &[], 4);
    assert_eq!(m.vue(0, 1).etat, "absent");
    let mut m = Monde::nouveau(&["Lea", "Max"]);
    m.ajouter(0, 1);
    m.passer(2);
    m.ouvrir(0, Genre::Code, &[1], 4);
    m.ouvrir(0, Genre::Code, &[], 4);
    let v = m.vue(0, 1);
    assert_eq!((v.etat.as_str(), v.attente), ("absent", true));
}

/// Un carnet neuf prend la suite d'un autre : il croit ce que l'autre savait, jusqu'à la réponse de chacun, et vingt secondes au plus.
#[test]
fn un_carnet_neuf_croit_ce_que_l_autre_savait() {
    let suite = |m: &mut Monde| {
        let (lea, vus) = (m.id(0), m.a(0).tableau().amis);
        m.l[0].c = Cahier::nouveau(lea, 2, BASE);
        m.relire(0);
        assert_eq!(m.vue(0, 1).etat, "absent", "sans l'autre, il ne sait rien");
        m.a(0).reprendre(&vus);
        assert_eq!(m.vue(0, 1), vus[0]);
    };
    let ouverte = || {
        let mut m = Monde::amis(&["Lea", "Tom"]);
        m.ouvrir(1, Genre::Code, &[], 4);
        m.passer(5);
        assert!(m.vue(0, 1).rejoindre);
        m
    };
    // Le relais répond : Tom aussi, et rien n'a bougé.
    let mut m = ouverte();
    let avant = m.vue(0, 1);
    suite(&mut m);
    m.a(0).en_ligne(true);
    m.passer(1);
    let v = m.vue(0, 1);
    assert_eq!((v.etat, v.partie, v.joueurs, v.rejoindre), (avant.etat, avant.partie, avant.joueurs, avant.rejoindre));
    assert!(v.depuis.abs_diff(avant.depuis) <= 5);
    // Tom s'est coupé pendant ce temps-là.
    let mut m = ouverte();
    suite(&mut m);
    m.coupes.insert(1);
    m.a(0).en_ligne(true);
    m.passer(12);
    assert_eq!(m.vue(0, 1).etat, "absent");
    // Le relais ne me répond pas : rien ne part, rien n'arrive.
    let mut m = ouverte();
    suite(&mut m);
    m.coupes.insert(0);
    m.passer(19);
    assert_eq!(m.vue(0, 1).etat, "en_jeu");
    m.passer(2);
    assert_eq!(m.vue(0, 1).etat, "absent");
    // Caché, je ne sais rien de personne.
    let mut m = ouverte();
    let vus = m.a(0).tableau().amis;
    m.a(0).se_montrer(false);
    m.a(0).reprendre(&vus);
    m.ne_sait_rien_de(0, 1);
}

#[test]
fn sans_reciprocite_personne_n_apprend_rien() {
    let mut m = Monde::nouveau(&["Lea", "Tom", "Max"]);
    // Léa ajoute Tom ; Tom ne l'a pas dans sa liste.
    m.ajouter(0, 1);
    m.ouvrir(1, Genre::Code, &[], 4);
    m.passer(10);
    m.ne_sait_rien_de(0, 1);
    assert!(m.vue(0, 1).attente, "demande envoyée, pas encore acceptée");
    let lea = m.id(0);
    assert!(!m.a(1).frappe(&lea), "aucune réponse");
    // Tom voit une demande, sans rien apprendre d'autre. Il l'accepte : ils se voient tous les deux.
    let d = m.a(1).tableau().demandes;
    assert_eq!((d.len(), d[0].id, d[0].nom.starts_with("Joueur ")), (1, m.id(0), true));
    m.ajouter(1, 0);
    m.passer(2);
    assert!(m.a(1).tableau().demandes.is_empty());
    assert_eq!((m.vue(0, 1).etat.as_str(), m.vue(1, 0).etat.as_str()), ("en_jeu", "launcher"));
    // Tom retire Léa : elle ne voit plus rien, et n'en est pas prévenue.
    let lea = m.id(0);
    m.l[1].amis.clear();
    m.l[1].ecartes.insert(lea);
    m.relire(1);
    m.passer(60);
    m.ne_sait_rien_de(0, 1);
    assert!(!m.vue(0, 1).attente && m.a(1).tableau().demandes.is_empty(), "retiré : il ne redemande pas");
}

#[test]
fn un_bloque_n_existe_plus() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(2);
    let lea = m.id(0);
    m.l[1].bloques.insert(lea);
    m.relire(1);
    assert!(!m.a(1).frappe(&lea));
    m.passer(60);
    m.ne_sait_rien_de(0, 1);
    m.l[1].amis.clear();
    m.relire(1);
    m.passer(200);
    assert!(m.a(1).tableau().demandes.is_empty(), "un bloqué n'envoie pas de demande");
    assert!(m.invitation(1, Sens::Recue).is_none());
}

#[test]
fn les_demandes_d_ami_sont_comptees() {
    let mut m = Monde::nouveau(&["Lea"]);
    let inconnus: Vec<_> = (0..40u8).map(|n| crate::identite::joueur(&cle(n + 100))).collect();
    for q in &inconnus {
        for _ in 0..50 {
            assert!(!m.a(0).frappe(q));
        }
    }
    assert_eq!(m.a(0).tableau().demandes.len(), 6, "six par heure, une par personne");
    for h in 1..10 {
        m.t = h * 3_600_001;
        inconnus.iter().for_each(|q| assert!(!m.a(0).frappe(q)));
    }
    assert_eq!(m.a(0).tableau().demandes.len(), 20, "vingt en attente au plus");
}

#[test]
fn une_invitation_de_bout_en_bout() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.ouvrir(0, Genre::Invitation, &[], 4);
    m.passer(3);
    assert!(!m.vue(1, 0).rejoindre, "sur invitation");
    m.a(1).rejoindre(&lea);
    assert_eq!(m.phrase(1), "club.invitation");
    m.a(0).inviter(&tom);
    assert_eq!(m.invitation(0, Sens::Envoyee).unwrap().etat, Issue::Attend);
    m.passer(1);
    let i = m.invitation(1, Sens::Recue).unwrap();
    assert_eq!((i.etat, i.nom.as_str(), i.fr.as_str()), (Issue::Attend, "Lea", "Lea t'invite dans sa partie."));
    assert!(m.l[1].actions.is_empty(), "rien ne part sans un clic");
    // Double clic : un seul départ.
    m.a(1).accepter(&lea);
    m.a(1).accepter(&lea);
    m.passer(1);
    assert_eq!(m.l[1].actions, [Action::Rejoindre { id: lea, nom: "Lea".into(), code: code_de(1) }]);
    assert_eq!(m.invitation(0, Sens::Envoyee).unwrap().etat, Issue::Acceptee);
    assert!(m.a(0).attendu(&tom), "la porte s'ouvre sans rien demander à l'hôte");
    m.passer(40);
    assert!(m.invitation(0, Sens::Envoyee).is_none() && m.invitation(1, Sens::Recue).is_none(), "une invitation finie s'efface");
}

#[test]
fn refusee_expiree_finie_pleine() {
    let mut m = Monde::amis(&["Lea", "Tom", "Max"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.ouvrir(0, Genre::Code, &[], 4);
    m.passer(2);
    m.a(0).inviter(&tom);
    m.passer(1);
    m.a(1).refuser(&lea);
    m.passer(1);
    let i = m.invitation(0, Sens::Envoyee).unwrap();
    assert_eq!((i.etat, i.fr.as_str()), (Issue::Refusee, "Tom ne vient pas cette fois."));
    assert!(m.invitation(1, Sens::Recue).is_none());
    // Dix minutes sans réponse : les deux côtés le disent.
    m.a(0).inviter(&tom);
    m.passer(VALABLE + 1);
    assert_eq!((m.invitation(0, Sens::Envoyee).unwrap().etat, m.invitation(1, Sens::Recue).unwrap().etat), (Issue::Expiree, Issue::Expiree));
    m.a(1).accepter(&lea);
    assert_eq!((m.phrase(1).as_str(), m.l[1].actions.len()), ("club.expiree", 0));
    m.passer(40);
    // La partie se remplit entre l'invitation et le oui.
    m.a(0).inviter(&tom);
    m.passer(1);
    m.ouvrir(0, Genre::Code, &[2], 2);
    m.a(1).accepter(&lea);
    m.passer(1);
    let i = m.invitation(1, Sens::Recue).unwrap();
    assert_eq!((i.etat, i.fr.contains("pleine"), m.l[1].actions.len()), (Issue::Echec, true, 0));
    m.passer(40);
    // Elle se ferme : l'invitation ne vaut plus rien, des deux côtés.
    m.ouvrir(0, Genre::Code, &[], 4);
    m.a(0).inviter(&tom);
    m.passer(1);
    m.a(0).soiree(None);
    m.passer(3);
    assert_eq!((m.invitation(0, Sens::Envoyee).unwrap().etat, m.invitation(1, Sens::Recue).unwrap().etat), (Issue::Expiree, Issue::Expiree));
    assert!(!m.a(0).attendu(&tom), "partie finie : plus personne n'est attendu");
}

#[test]
fn rejoindre_la_partie_ouverte_d_un_ami() {
    let mut m = Monde::amis(&["Lea", "Tom", "Max"]);
    let (lea, tom, max) = (m.id(0), m.id(1), m.id(2));
    m.passer(1);
    m.a(1).rejoindre(&lea);
    assert_eq!(m.phrase(1), "club.aucune");
    m.ouvrir(0, Genre::Code, &[2], 4);
    m.passer(3);
    // Max n'est pas l'hôte : Tom apprend chez qui demander.
    m.a(1).rejoindre(&max);
    assert_eq!(m.phrase(1), "club.hote");
    let v = m.vue(1, 2);
    assert_eq!((v.partie, v.joueurs, v.rejoindre), (Place::Ouverte, 2, false));
    m.a(2).inviter(&tom);
    assert_eq!(m.phrase(2), "club.hote");
    m.a(1).rejoindre(&lea);
    m.passer(1);
    assert_eq!(m.l[1].actions, [Action::Rejoindre { id: lea, nom: "Lea".into(), code: code_de(1) }]);
    assert!(m.a(0).attendu(&tom));
    // Partie pleine : dit sans même la questionner.
    m.ouvrir(0, Genre::Code, &[2], 2);
    m.passer(3);
    m.a(1).rejoindre(&lea);
    assert_eq!(m.phrase(1), "club.pleine");
    // Partie avec lui : déjà ensemble, et « Dans ta partie » chez les trois.
    m.ouvrir(0, Genre::Code, &[1, 2], 4);
    assert_eq!((m.vue(1, 0).etat.as_str(), m.vue(0, 1).etat.as_str(), m.vue(1, 2).joueurs), ("dans_la_partie", "dans_la_partie", 3));
    m.a(1).rejoindre(&lea);
    assert_eq!(m.phrase(1), "club.deja");
}

#[test]
fn un_ami_parti_recoit_une_phrase_en_moins_de_huit_secondes() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.ouvrir(0, Genre::Code, &[], 4);
    m.passer(2);
    m.coupes.insert(0);
    m.a(1).rejoindre(&lea);
    let debut = m.t;
    while m.phrase(1).is_empty() {
        m.passer(1);
        assert!(m.t - debut <= 8_000);
    }
    assert_eq!((m.phrase(1).as_str(), m.l[1].actions.len()), ("club.parti", 0));
    // Et une fois absent, tout de suite.
    m.passer(30);
    m.a(1).inviter(&lea);
    assert_eq!(m.phrase(1), "club.absent");
    // Mon propre réseau est coupé : ce n'est pas la faute de l'ami.
    m.coupes.clear();
    m.a(1).en_ligne(false);
    m.a(1).en_ligne(true);
    m.passer(3);
    m.a(1).en_ligne(false);
    m.a(1).rejoindre(&lea);
    m.passer(5);
    assert_eq!(m.phrase(1), "club.hors_ligne");
    let _ = tom;
}

#[test]
fn une_autre_version_le_dit_avant_de_lancer_le_jeu() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.l[1].c = Cahier::nouveau(tom, 3, BASE);
    m.a(1).en_ligne(true);
    m.relire(1);
    m.ouvrir(0, Genre::Code, &[], 4);
    m.passer(2);
    assert!(!m.vue(1, 0).rejoindre);
    m.a(1).rejoindre(&lea);
    m.a(0).inviter(&tom);
    assert_eq!((m.phrase(0).as_str(), m.phrase(1).as_str()), ("club.version", "club.version"));
}

#[test]
fn se_cacher_est_total() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.passer(2);
    m.a(0).se_montrer(false);
    // L'adieu part tout de suite.
    let adieux = m.a(0).adieux_dus().unwrap();
    assert_eq!(adieux.len(), 1);
    m.a(1).recu(&lea, &adieux[0].1).unwrap();
    assert_eq!(m.vue(1, 0).etat, "absent");
    assert!(m.a(0).adieux_dus().is_none());
    let avant = m.l[0].partis;
    m.ouvrir(0, Genre::Code, &[], 4);
    m.passer(300);
    assert_eq!(m.l[0].partis, avant, "caché, ce PC ne demande rien");
    m.ne_sait_rien_de(1, 0);
    assert!(!m.a(0).frappe(&tom), "et ne répond à personne");
    m.a(0).inviter(&tom);
    assert_eq!(m.phrase(0), "club.invisible");
    m.a(0).se_montrer(true);
    m.passer(1);
    assert_eq!(m.vue(1, 0).etat, "en_jeu");
}

/// Le joueur change d'avis pendant que sa partie s'ouvre : personne ne reçoit rien, même si elle s'ouvre plus tard.
#[test]
fn une_partie_annulee_n_invite_personne() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.passer(1);
    let tom = m.id(1);
    m.a(0).inviter(&tom);
    m.passer(1);
    assert_eq!(m.l[0].actions.len(), 1);
    assert_eq!(m.invitation(0, Sens::Envoyee).unwrap().etat, Issue::Attend);
    m.a(0).annuler(&tom);
    assert_eq!(m.invitation(0, Sens::Envoyee), None);
    m.ouvrir(0, Genre::Code, &[], 4);
    m.passer(5);
    assert_eq!((m.invitation(0, Sens::Envoyee), m.invitation(1, Sens::Recue)), (None, None));
    // Celle qui est déjà partie ne se rattrape pas ainsi.
    m.a(0).inviter(&tom);
    m.passer(1);
    m.a(0).annuler(&tom);
    assert_eq!(m.invitation(0, Sens::Envoyee).unwrap().etat, Issue::Attend);
}

/// Deux versions qui ne jouent pas ensemble : dit dans la liste, avant tout clic.
#[test]
fn une_autre_version_se_voit() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    m.l[1].c = Cahier::nouveau(m.id(1), 1, BASE);
    m.l[1].c.en_ligne(true);
    m.relire(1);
    m.passer(1);
    m.ouvrir(1, Genre::Code, &[], 4);
    m.passer(3);
    let v = m.vue(0, 1);
    assert_eq!((v.partie, v.rejoindre, v.autre_version, v.plus_ancien), (Place::Ouverte, false, true, true), "c'est à lui de mettre à jour");
    let v = m.vue(1, 0);
    assert_eq!((v.autre_version, v.plus_ancien), (true, false), "chez lui, c'est à lui aussi");
    let tom = m.id(1);
    m.a(0).rejoindre(&tom);
    assert_eq!(m.phrase(0), "club.version");
}

#[test]
fn inviter_sans_partie_en_ouvre_une() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.passer(1);
    m.a(0).inviter(&tom);
    m.a(0).inviter(&tom);
    m.passer(1);
    assert_eq!(m.l[0].actions, [Action::Creer { id: tom, nom: "Tom".into() }], "une seule partie s'ouvre");
    let i = m.invitation(0, Sens::Envoyee).unwrap();
    assert_eq!((i.etat, i.fr.as_str()), (Issue::Attend, "Ta partie s'ouvre. Tom sera invité dès qu'elle est prête."));
    assert!(m.invitation(1, Sens::Recue).is_none());
    // Le jeu met du temps à démarrer.
    m.passer(120);
    m.ouvrir(0, Genre::Code, &[], 4);
    m.passer(1);
    assert_eq!(m.invitation(1, Sens::Recue).unwrap().id, lea);
}

/// Le launcher demande la partie, le jeu l'ouvre et la joue. Deux clics de suite n'en ouvrent qu'une ; plus tard, le même ami s'invite encore.
#[test]
fn inviter_le_meme_ami_apres_une_partie_en_ouvre_une_autre() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let tom = m.id(1);
    let creer = Action::Creer { id: tom, nom: "Tom".into() };
    m.passer(1);
    m.a(0).inviter(&tom);
    m.a(0).inviter(&tom);
    m.passer(1);
    assert_eq!(m.l[0].actions, [creer.clone()]);
    m.a(0).confie();
    m.passer(60);
    m.a(0).inviter(&tom);
    m.passer(1);
    assert_eq!(m.l[0].actions, [creer.clone(), creer]);
}

#[test]
fn les_joueurs_croises_et_les_noms_appris() {
    let mut m = Monde::nouveau(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    m.ouvrir(0, Genre::Code, &[1], 4);
    m.a(0).soiree(None);
    let r = m.a(0).tableau().rencontres;
    assert_eq!((r.len(), r[0].id, r[0].nom.as_str()), (1, tom, "Tom"));
    // Ajouté par son identifiant seul : son vrai nom arrive avec sa première réponse.
    let mut n = Monde::nouveau(&["Lea", "Tom"]);
    n.l[0].amis.insert(tom, nom_par_defaut(&tom));
    n.relire(0);
    n.ajouter(1, 0);
    assert_eq!(n.a(0).noms_appris(), []);
    n.passer(1);
    assert_eq!((n.vue(0, 1).nom.as_str(), n.a(0).noms_appris()), ("Tom", vec![(tom, "Tom".to_owned())]));
    let _ = lea;
}

#[test]
fn ce_qui_arrive_est_borne() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    let mots: [&[u8]; 5] = [b"", b"{}", b"\xff\xfe", br#"{"v":2,"etat":{},"dit":{"k":"presence"}}"#, br#"{"v":1,"etat":{},"dit":{"k":"effacer"}}"#];
    for o in mots {
        assert!(m.a(0).recu(&tom, o).is_none());
    }
    m.ne_sait_rien_de(0, 1);
    let faux = r#"{"v":1,"etat":{"nom":"\u202eTom\u0000","ou":"launcher","partie":"ouverte","joueurs":255,"hote":true,"libre":true,"version":2,"depuis":18446744073709551615},"dit":{"k":"presence"}}"#;
    m.a(0).recu(&tom, faux.as_bytes()).unwrap();
    let v = m.vue(0, 1);
    assert_eq!((v.nom.as_str(), v.etat.as_str(), v.partie, v.joueurs, v.rejoindre), ("Tom", "launcher", Place::Aucune, 0, false));
    // Un ami bavard attend, comme tout le monde.
    let n = (0..200).filter(|_| m.a(0).frappe(&tom)).count();
    assert!(n <= 40, "{n} mots en une minute");
    // Le code d'un autre hôte ne fait partir personne.
    m.ouvrir(1, Genre::Code, &[], 4);
    m.t += 61_000;
    m.passer(3);
    m.a(0).rejoindre(&tom);
    m.a(0).a_dire(12);
    let code = format!(r#"{{"v":1,"etat":{{"ou":"partie","hote":true}},"dit":{{"k":"code","code":"{}"}}}}"#, code_de(9));
    m.a(0).reponse(&tom, Suite::Rejoindre(true), Some(code.as_bytes()));
    assert_eq!((m.phrase(0).as_str(), m.a(0).actions().len()), ("club.parti", 0));
    let _ = lea;
}

/// Une question écrite avant que je change, mais longue à s'ouvrir, arrive après ma réponse : elle n'efface pas le neuf.
#[test]
fn un_mot_en_retard_n_efface_pas_le_neuf() {
    let mut m = Monde::amis(&["Lea", "Tom"]);
    let (lea, tom) = (m.id(0), m.id(1));
    let mot = |m: &mut Monde, qui: usize| m.a(qui).a_dire(12).remove(0).1;
    // Tom demande, Léa répond : il apprend où elle en est.
    let demande = |m: &mut Monde| {
        let r = { let q = br#"{"v":1,"etat":{"ou":"launcher","version":2},"dit":{"k":"presence"}}"#; m.a(0).recu(&tom, q).unwrap() };
        m.a(1).reponse(&lea, Suite::Presence, Some(&r));
    };
    let ici = |m: &mut Monde| { let v = m.vue(1, 0); (v.etat, v.partie, v.joueurs) };
    // Sa question part, et cherche Tom, qui n'est pas encore là. Elle lance son jeu ; Tom arrive et demande.
    let traine = mot(&mut m, 0);
    m.t += 500;
    m.a(0).jouer(true);
    m.t += 1_000;
    demande(&mut m);
    assert_eq!(ici(&mut m).0, "en_jeu");
    m.t += 1_500;
    assert!(m.a(1).recu(&lea, &traine).is_some(), "Tom répond quand même");
    assert_eq!(ici(&mut m).0, "en_jeu", "la vieille question a gagné");
    // La place et le nombre de joueurs courent le même risque, et une réponse en retard aussi.
    m.ouvrir(0, Genre::Code, &[], 4);
    m.t += 2_000;
    let traine = mot(&mut m, 0);
    m.ouvrir(0, Genre::Code, &[], 1);
    m.t += 500;
    demande(&mut m);
    assert_eq!(ici(&mut m), ("en_jeu".into(), Place::Pleine, 1));
    m.a(1).reponse(&lea, Suite::Presence, Some(&traine));
    assert_eq!(ici(&mut m), ("en_jeu".into(), Place::Pleine, 1));
    // Elle s'en va : ce qu'elle avait écrit avant son au revoir ne la fait pas revenir.
    m.t += 2_000;
    m.a(0).soiree(None);
    let traine = mot(&mut m, 0);
    m.t += 200;
    let adieu = m.a(0).adieux().remove(0).1;
    m.a(1).recu(&lea, &adieu).unwrap();
    m.t += 1_000;
    m.a(1).recu(&lea, &traine);
    assert_eq!(ici(&mut m).0, "absent");
    // Elle revient : son au revoir, s'il arrive encore une fois, ne la chasse pas.
    m.t += 1_000;
    demande(&mut m);
    m.a(1).recu(&lea, &adieu).unwrap();
    assert_eq!(ici(&mut m).0, "en_jeu");
    // Une version qui ne dit pas l'heure se lit comme avant. Une horloge reculée d'une heure est crue, elle aussi : ce n'est pas un retard.
    let sans = br#"{"v":1,"etat":{"ou":"launcher","version":2},"dit":{"k":"presence"}}"#;
    m.a(1).recu(&lea, sans).unwrap();
    assert_eq!(ici(&mut m).0, "launcher");
    let recule = format!(r#"{{"v":1,"ecrit":{},"etat":{{"ou":"en_jeu","version":2}},"dit":{{"k":"presence"}}}}"#, BASE + m.t - 3_600_000);
    m.a(1).recu(&lea, recule.as_bytes()).unwrap();
    assert_eq!(ici(&mut m).0, "en_jeu");
}

/// Windows recale son horloge de deux secondes pendant que le launcher tourne. Ses mots suivent : sinon, ceux du jeu ouvert ensuite passeraient pour des retards.
#[test]
fn les_mots_suivent_l_horloge_de_windows() {
    let d = tempfile::tempdir().unwrap();
    let c = Club::nouveau(Some(d.path().to_owned()), Role::Launcher, JoueurId([1; 32]));
    let (tom, avant) = (JoueurId([2; 32]), super::millis());
    Amis::ouvrir(&d.path().join("social")).ajouter(tom, "Tom").unwrap();
    c.battre();
    // Comme si ce programme avait démarré avec une horloge en avance.
    verrou(&c.cahier).il_est(0, avant + 2_000);
    let r = c.recu(&tom, br#"{"v":1,"etat":{"ou":"launcher","version":2},"dit":{"k":"presence"}}"#).unwrap();
    let ecrit = serde_json::from_slice::<serde_json::Value>(&r).unwrap()["ecrit"].as_u64().unwrap();
    assert!((avant..=super::millis()).contains(&ecrit), "{ecrit} et non {avant}");
}

/// La ligne passe au jeu : son premier mot à un ami dit « en jeu », jamais « launcher ouvert ».
#[test]
fn le_premier_mot_du_jeu_dit_qu_il_joue() {
    let d = tempfile::tempdir().unwrap();
    let j = Club::nouveau(Some(d.path().to_owned()), Role::Jeu, JoueurId([1; 32]));
    let tom = JoueurId([2; 32]);
    Amis::ouvrir(&d.path().join("social")).ajouter(tom, "Tom").unwrap();
    let _ligne = j.prendre_la_ligne();
    let r = j.recu(&tom, br#"{"v":1,"etat":{"ou":"launcher","version":2},"dit":{"k":"presence"}}"#).unwrap();
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&r).unwrap()["etat"]["ou"], "en_jeu");
}

/// Une mission, une longue scène : le départ attend cinq minutes, puis la phrase dit « Recommence ». Le même clic rouvre alors une partie.
#[test]
fn un_depart_trop_tard_se_recommence() {
    let d = tempfile::tempdir().unwrap();
    let [moi, tom] = [1, 2].map(|n| JoueurId([n; 32]));
    Amis::ouvrir(&d.path().join("social")).ajouter(tom, "Tom").unwrap();
    let ouvrir = |role| Club::nouveau(Some(d.path().to_owned()), role, moi);
    let (l, j) = (ouvrir(Role::Launcher), ouvrir(Role::Jeu));
    let _ouvert = fichiers::prendre(&d.path().join("club").join("launcher.present")).unwrap();
    let exigences = Exigences { jeu: "1".into(), hnh: "2.0.0".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
    j.retenir(&Ordre {
        v: 1, faire: Faire::Creer, nom: "Chez moi".into(), genre: Genre::Code, places: 4, regles: Regles::default(), campagne: None, code: None, profil: "Sans mods".into(),
        exigences, chemin: Chemin::Relais, relais: Some("https://relais.essai/".into()), accord: true, cree_a: 0, reprise: false,
    });
    let lues = || std::iter::from_fn(|| j.ligne(|l| (true, l.to_owned()))).collect::<Vec<_>>();
    let tour = || (0..3).for_each(|_| { j.battre(); l.battre(); });
    assert!(j.demander(json!({"k": "lister"})));
    tour();
    for fois in 1..=2 {
        assert!(j.demander(json!({"k": "inviter", "id": tom})));
        tour();
        let vues = lues();
        assert!(vues.iter().any(|l| l.starts_with("club\tpartir") && l.contains("creer=true")), "fois {fois} : {vues:#?}");
        // Les cinq minutes sont passées.
        verrou(&j.passage).as_mut().unwrap().fin = Instant::now();
        tour();
        let vues = lues();
        assert!(vues.iter().any(|l| l.starts_with("refus\tclub.expiree")), "fois {fois} : {vues:#?}");
    }
}

/// La partie se ferme et le joueur clique aussitôt. Le launcher est ouvert, mais il n'a pas encore repris la ligne ; ici, c'est l'essai qui bat la mesure.
#[test]
fn la_ligne_revient_au_launcher() {
    let d = tempfile::tempdir().unwrap();
    let [moi, tom, zoe, ana] = [1, 2, 3, 4].map(|n| JoueurId([n; 32]));
    let mut amis = Amis::ouvrir(&d.path().join("social"));
    [(tom, "Tom"), (ana, "Ana")].iter().for_each(|(q, n)| amis.ajouter(*q, n).unwrap());
    let ouvrir = |role| Club::nouveau(Some(d.path().to_owned()), role, moi);
    let (l, j) = (ouvrir(Role::Launcher), ouvrir(Role::Jeu));
    let ouvert = fichiers::prendre(&d.path().join("club").join("launcher.present")).unwrap();
    let lues = |j: &Club| std::iter::from_fn(|| j.ligne(|l| (true, l.to_owned()))).collect::<Vec<_>>();
    let a = |l: &[String], quoi: &str| l.iter().any(|l| l.contains(quoi));
    let clic = |c: &Club, k: &str, q: JoueurId| assert!(c.demander(json!({"k": k, "id": q})));
    let exigences = Exigences { jeu: "1".into(), hnh: "2.0.0".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
    j.retenir(&Ordre {
        v: 1, faire: Faire::Creer, nom: "Chez moi".into(), genre: Genre::Code, places: 4, regles: Regles::default(), campagne: None, code: None, profil: "Sans mods".into(),
        exigences, chemin: Chemin::Relais, relais: Some("https://relais.essai/".into()), accord: true, cree_a: 0, reprise: false,
    });

    // Tom est invité dans le launcher : son miroir montre l'invitation. Le jeu ouvre la partie, y croise Zoé, et la quitte.
    l.battre();
    clic(&l, "inviter", tom);
    l.battre();
    let ligne = j.prendre_la_ligne();
    let soiree = Soiree { hote: true, code: "HNH1-ESSAI".into(), pleine: false, genre: Genre::Code, joueurs: vec![(moi, "Lea".into()), (zoe, "Zoe".into())] };
    j.soiree(Some(soiree.clone()));
    clic(&j, "lister", moi);
    j.battre();
    l.battre();
    drop(ligne);
    lues(&j);

    // Son premier clic : ni « fermé », ni une phrase sur l'invitation d'avant.
    clic(&j, "inviter", ana);
    (0..3).for_each(|_| j.battre());
    let vues = lues(&j);
    assert!(!a(&vues, "refus"), "{vues:#?}");
    assert!(!a(&vues, "Ta partie s'ouvre"), "le miroir d'avant la partie : {vues:#?}");
    // Le launcher reprend : la demande n'est pas perdue, et ce que le jeu a appris non plus.
    l.battre();
    j.battre();
    let vues = lues(&j);
    assert!(a(&vues, "club\tpartir") && a(&vues, "Ana sera invité"), "{vues:#?}");
    assert!(!a(&vues, "annulée"), "{vues:#?}");
    let garde: Souvenirs = fichiers::lire(&d.path().join("club").join("souvenirs.json")).unwrap();
    assert_eq!(garde.rencontres, [(zoe, "Zoe".to_owned())], "les joueurs croisés sont oubliés");
    assert!(garde.invitations.iter().any(|i| i.id == ana));

    // Autre partie. Le launcher ne montre pas la précédente, et ce qu'il lâche en retard n'efface pas ce que le jeu écrit.
    let en_retard = Ligne(l.clone());
    let ligne = j.prendre_la_ligne();
    l.battre();
    assert!(verrou(&l.miroir).is_none(), "le miroir de la partie d'avant");
    j.demander(json!({"k": "visible", "oui": false}));
    j.battre();
    l.cahier().inviter_plus_tard(&tom);
    drop(en_retard);
    let garde = || fichiers::lire::<Souvenirs>(&d.path().join("club").join("souvenirs.json")).unwrap();
    assert!(garde().cache, "caché dans le jeu, montré après la partie");
    j.demander(json!({"k": "visible", "oui": true}));
    j.battre();
    drop(ligne);
    l.battre();
    j.battre();

    // Une partie si courte que le launcher ne l'a pas vue : il ne récrit rien. Le jeu garde ce qu'il sait, puis se contente du miroir qui est là.
    let ligne = j.prendre_la_ligne();
    j.battre();
    drop(ligne);
    j.battre();
    assert!(verrou(&j.miroir).is_none());
    verrou(&j.atelier).perime.as_mut().unwrap().1 -= PRISE;
    j.battre();
    assert!(verrou(&j.miroir).is_some());

    // Tom est là, la partie se ferme, et le launcher aussi : fermé, cette fois, et plus personne n'est montré présent.
    let ligne = j.prendre_la_ligne();
    j.cahier().recu(&tom, br#"{"v":1,"etat":{"ou":"launcher","version":2},"dit":{"k":"presence"}}"#).unwrap();
    j.battre();
    drop(ligne);
    j.battre();
    let etat = |j: &Club| j.voir().amis.into_iter().find(|x| x.id == tom).unwrap().etat;
    assert_eq!(etat(&j), "launcher");
    assert!(!a(&lues(&j), "refus"));
    drop(ouvert);
    clic(&j, "inviter", ana);
    j.battre();
    assert!(a(&lues(&j), "refus\tclub.ferme"));
    assert_eq!(etat(&j), "absent");
}

/// La ligne va du launcher au jeu, puis revient. Tom joue, puis entre dans ma partie : aucun des deux programmes ne le dit absent un seul instant.
#[test]
fn personne_ne_disparait_quand_la_ligne_change_de_main() {
    let d = tempfile::tempdir().unwrap();
    let [moi, tom, zoe] = [1, 2, 3].map(|n| JoueurId([n; 32]));
    let mut amis = Amis::ouvrir(&d.path().join("social"));
    [(tom, "Tom"), (zoe, "Zoe")].iter().for_each(|(q, n)| amis.ajouter(*q, n).unwrap());
    let ouvrir = |role| Club::nouveau(Some(d.path().to_owned()), role, moi);
    let (l, j) = (ouvrir(Role::Launcher), ouvrir(Role::Jeu));
    let _ouvert = fichiers::prendre(&d.path().join("club").join("launcher.present")).unwrap();
    let ami = |c: &Club, q: JoueurId| c.voir().amis.into_iter().find(|a| a.id == q).unwrap();
    let mot = |version: u64| format!(r#"{{"v":1,"etat":{{"nom":"Tom","ou":"partie","partie":"ouverte","joueurs":2,"hote":true,"libre":true,"version":{version},"depuis":100}},"dit":{{"k":"presence"}}}}"#);
    l.battre();
    // Tom a la même version que moi : celle que ce Club annonce dans sa réponse, quel que soit son nom dans le code.
    let reponse: serde_json::Value = serde_json::from_slice(&l.recu(&tom, mot(0).as_bytes()).unwrap()).unwrap();
    l.recu(&tom, mot(reponse["etat"]["version"].as_u64().unwrap()).as_bytes()).unwrap();
    l.battre();
    let avant = ami(&l, tom);
    assert_eq!((avant.etat.as_str(), avant.rejoindre), ("en_jeu", true));
    // Le jeu prend la ligne : son carnet est neuf, et Tom n'a pas encore eu le temps de lui répondre.
    let ligne = j.prendre_la_ligne();
    assert_eq!((ami(&j, tom), ami(&j, zoe).etat.as_str()), (avant.clone(), "absent"));
    for _ in 0..2 {
        l.battre();
        assert_eq!(ami(&l, tom), avant, "chez le launcher, qui montre le miroir du jeu");
        j.battre();
    }
    // Tom entre dans ma partie, et je la quitte.
    let joueurs = vec![(moi, "Lea".to_owned()), (tom, "Tom".to_owned())];
    j.soiree(Some(Soiree { hote: true, code: "HNH1-ESSAI".into(), pleine: false, genre: Genre::Code, joueurs }));
    j.battre();
    l.battre();
    assert_eq!((ami(&j, tom).etat.as_str(), ami(&l, tom).etat.as_str()), ("dans_la_partie", "dans_la_partie"));
    drop(ligne);
    // Le launcher ne l'a pas encore vu : il montre toujours le miroir du jeu.
    assert_eq!((ami(&j, tom).etat.as_str(), ami(&l, tom).etat.as_str()), ("en_jeu", "dans_la_partie"));
    for _ in 0..2 {
        l.battre();
        j.battre();
        for c in [&j, &l] {
            let a = ami(c, tom);
            assert_eq!((a.etat.as_str(), a.partie, a.rejoindre), ("en_jeu", Place::Aucune, false), "{:?}", c.role);
        }
    }
}

/// Le menu sait si ma partie passe par le relais du Club : sinon, y inviter un ami en ouvre une autre, et il prévient avant de fermer celle-ci.
#[test]
fn le_menu_sait_par_ou_passe_ma_partie() {
    let d = tempfile::tempdir().unwrap();
    let j = Club::nouveau(Some(d.path().to_owned()), Role::Jeu, JoueurId([1; 32]));
    let _ouvert = fichiers::prendre(&d.path().join("club").join("launcher.present")).unwrap();
    let moi = |quoi: &str| {
        j.battre();
        std::iter::from_fn(|| j.ligne(|l| (true, l.to_owned()))).any(|l| l.starts_with("club\tmoi") && l.contains(quoi))
    };
    assert!(j.demander(json!({"k": "lister"})));
    assert!(moi("relais=false"));
    let ligne = j.prendre_la_ligne();
    assert!(moi("relais=true"));
    drop(ligne);
    assert!(moi("relais=false"));
}

/// Le jeu a ouvert une partie sur son propre réseau, puis un ami du Club l'attend : il y va par le relais accepté dans le launcher.
#[test]
fn d_une_partie_sur_son_reseau_a_un_ami_du_club() {
    let d = tempfile::tempdir().unwrap();
    let c = Club::nouveau(Some(d.path().to_owned()), Role::Jeu, JoueurId([1; 32]));
    let depart = serde_json::json!({"k": "partir", "quoi": {"k": "rejoindre", "id": JoueurId([2; 32]), "nom": "Tom", "code": "HNH1-ESSAI"}, "relais": "https://relais.essai/"});
    // Aucun ordre n'a jamais été ouvert ici : rien ne part, et une phrase le dit.
    c.obeir(depart.clone());
    assert!(c.prendre_le_passage().is_none());
    assert_eq!(super::verrou(&c.ici).tous().last().map(|x| x.code.clone()).as_deref(), Some("club.chemin"));
    let exigences = Exigences { jeu: "1".into(), hnh: "2.0.0".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() };
    c.retenir(&Ordre {
        v: 1, faire: Faire::Creer, nom: "Chez moi".into(), genre: Genre::Code, places: 2, regles: Regles::default(), campagne: None, code: None, profil: "Sans mods".into(),
        exigences, chemin: Chemin::CePc, relais: None, accord: false, cree_a: 0, reprise: false,
    });
    c.obeir(depart);
    // Je vais chez lui : ce n'est pas ma partie qui s'ouvre.
    assert!(std::iter::from_fn(|| c.ligne(|l| (true, l.to_owned()))).any(|l| l.starts_with("club\tpartir") && l.contains("creer=false")));
    let o = c.prendre_le_passage().unwrap();
    assert_eq!((o.faire, o.chemin, o.relais.as_deref(), o.accord, o.code.as_deref()), (Faire::Rejoindre, Chemin::Relais, Some("https://relais.essai/"), true, Some("HNH1-ESSAI")));
    assert!(c.prendre_le_passage().is_none(), "un départ ne sert qu'une fois");
}
