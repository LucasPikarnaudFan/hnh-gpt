// SPDX-License-Identifier: GPL-3.0-or-later
use hnh_contrat::*;
use hnh_social::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Une fausse mission : ce qu'on lui demande part en effet vers « social ».
struct Mission(&'static str);

impl Module for Mission {
    fn nom(&self) -> &str { self.0 }
    fn version(&self) -> u32 { 1 }
    fn juger(&self, _: &Contexte, _: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus> {
        Ok(vec![json!({"k": "etape", "effets": [quoi]})])
    }
    fn appliquer(&mut self, _: &Fait) -> Result<(), Refus> { Ok(()) }
    fn instantane(&self) -> Value { Value::Null }
    fn restaurer(&mut self, _: u32, _: &Value) -> Result<(), Refus> { Ok(()) }
}

fn catalogue() -> Catalogue {
    let n = |l: &[u32]| l.iter().copied().collect::<BTreeSet<u32>>();
    Catalogue { modeles: n(&[11, 12, 99]), morphologies: n(&[1]), coiffures: n(&[2]), tenues: n(&[3, 4]), accessoires: n(&[5]), repli: 99 }
}

struct Partie { h: Registre, p: Vec<Participant>, ms: u64 }

impl Partie {
    fn nouvelle(passif: bool) -> Self {
        let p = (0..4u8).map(|i| Participant { id: JoueurId([i + 1; 32]), place: i, nom: format!("J{i}"), role: Role::Membre, present: true }).collect();
        let mut h = Registre::nouveau(vec![Box::new(ModuleSocial::nouveau(passif, catalogue())), Box::new(Mission("mission")), Box::new(Mission("intrus"))]);
        h.ouvrir_epoque(1).unwrap();
        Self { h, p, ms: 1_000_000 }
    }
    fn id(&self, i: usize) -> JoueurId { self.p[i].id }
    fn demander(&mut self, i: usize, module: &str, quoi: Value) -> Result<Vec<Fait>, String> {
        let ctx = Contexte { maintenant_ms: self.ms, participants: &self.p, hote: self.p[0].id };
        let (r, f) = self.h.proposer(&ctx, &self.p[i].id, Intention { id: Id::tire(), module: module.into(), quoi });
        match r { Reponse::Refuse { refus, .. } => Err(refus.code), _ => Ok(f) }
    }
    fn social(&mut self, i: usize, quoi: Value) -> Result<Vec<Fait>, String> { self.demander(i, "social", quoi) }
    fn refus(&mut self, i: usize, quoi: Value) -> String { self.social(i, quoi).unwrap_err() }
    fn battre(&mut self, plus_ms: u64) -> Vec<Fait> {
        self.ms += plus_ms;
        let ctx = Contexte { maintenant_ms: self.ms, participants: &self.p, hote: self.p[0].id };
        self.h.battre(&ctx).unwrap()
    }
    fn etat(&self) -> Etat { serde_json::from_value(self.h.module("social").unwrap().instantane()).unwrap() }
    fn groupe(&mut self) {
        self.social(0, json!({"k": "creer"})).unwrap();
        for i in [1, 2] {
            let qui = self.id(i);
            self.social(0, json!({"k": "inviter", "qui": qui})).unwrap();
            self.social(i, json!({"k": "accepter", "g": 1})).unwrap();
        }
    }
}

#[test]
fn les_refus_de_groupe() {
    let mut p = Partie::nouvelle(false);
    let (lui, moi) = (p.id(1), p.id(0));
    assert_eq!(p.refus(0, json!({"k": "inviter", "qui": lui})), "groupe.aucun");
    assert_eq!(p.refus(0, json!({"k": "quitter"})), "groupe.aucun");
    assert_eq!(p.refus(1, json!({"k": "accepter", "g": 1})), "groupe.sans_invitation");
    p.social(0, json!({"k": "creer"})).unwrap();
    assert_eq!(p.refus(0, json!({"k": "creer"})), "groupe.deja");
    assert_eq!(p.refus(0, json!({"k": "inviter", "qui": moi})), "groupe.membre");
    assert_eq!(p.refus(0, json!({"k": "inviter", "qui": JoueurId([9; 32])})), "groupe.absent");
    assert_eq!(p.refus(0, json!({"k": "inviter", "qui": "abc"})), "identite.fausse");
    assert_eq!(p.refus(0, json!({"k": "danser"})), "social.faux");
    assert_eq!(p.refus(0, json!(12)), "social.faux");
    p.social(0, json!({"k": "inviter", "qui": lui})).unwrap();
    assert_eq!(p.refus(0, json!({"k": "inviter", "qui": lui})), "groupe.invite");
    assert_eq!(p.refus(2, json!({"k": "accepter", "g": 1})), "groupe.sans_invitation");
    // Trop tard.
    assert_eq!(p.battre(bornes::INVITATION_MS).len(), 1);
    assert_eq!(p.refus(1, json!({"k": "accepter", "g": 1})), "groupe.sans_invitation");
}

#[test]
fn le_chef_qui_part_passe_la_main_et_le_groupe_reuni_se_retrouve() {
    let mut p = Partie::nouvelle(false);
    p.groupe();
    let (a, b, c) = (p.id(0), p.id(1), p.id(2));
    assert_eq!(p.refus(1, json!({"k": "ecarter", "qui": c})), "groupe.chef");
    // Coupure du chef : la main passe, il reste membre et revient.
    p.p[0].present = false;
    p.battre(100);
    assert_eq!(p.etat().groupes[&1].chef, b);
    p.p[0].present = true;
    assert!(p.battre(100).is_empty());
    assert_eq!(p.etat().groupes[&1].membres, vec![a, b, c]);
    // Depart voulu du chef.
    p.social(1, json!({"k": "quitter"})).unwrap();
    assert_eq!(p.etat().groupes[&1].chef, a);
    p.social(0, json!({"k": "quitter"})).unwrap();
    p.social(2, json!({"k": "quitter"})).unwrap();
    assert!(p.etat().groupes.is_empty());
}

#[test]
fn marqueurs_bornes_visibles_et_effaces_avec_le_temps() {
    let mut p = Partie::nouvelle(false);
    let m = |tous: bool| json!({"k": "marquer", "x": 1, "y": -2, "z": 3, "genre": 1, "tous": tous});
    assert_eq!(p.refus(3, m(false)), "groupe.aucun");
    p.groupe();
    assert_eq!(p.refus(0, json!({"k": "marquer", "x": 99_999_999, "y": 0, "z": 0, "genre": 0, "tous": true})), "marqueur.loin");
    assert_eq!(p.refus(0, json!({"k": "marquer", "x": 0, "y": 0, "z": 0, "genre": 8, "tous": true})), "social.faux");
    assert_eq!(p.refus(0, json!({"k": "marquer", "x": 0, "y": 0, "z": 0, "genre": 0, "duree_s": 601, "tous": true})), "marqueur.duree");
    p.ms += 20_000;
    for _ in 0..6 {
        p.social(0, m(false)).unwrap();
    }
    let e = p.etat();
    assert_eq!(e.marqueurs.len(), bornes::MARQUEURS_PAR_JOUEUR);
    let un = e.marqueurs.values().next().unwrap().clone();
    assert!(e.voit(&p.id(1), &un) && !e.voit(&p.id(3), &un));
    let n = *e.marqueurs.keys().next().unwrap();
    assert_eq!(p.refus(1, json!({"k": "effacer", "m": n})), "marqueur.autre");
    // Chaque fait se lit par le jeu.
    for f in p.social(1, m(true)).unwrap() {
        ecrire_ligne(&f.module, &f.quoi).unwrap();
    }
    p.battre(bornes::MARQUEUR_DEFAUT_S * 1000);
    assert!(p.etat().marqueurs.is_empty());
}

#[test]
fn trop_de_demandes_d_un_coup() {
    let mut p = Partie::nouvelle(false);
    for i in 0..bornes::DEMANDES {
        p.social(0, json!({"k": "pret", "oui": i % 2 == 0})).unwrap();
    }
    assert_eq!(p.refus(0, json!({"k": "pret", "oui": true})), "social.vite");
    p.social(1, json!({"k": "pret", "oui": true})).unwrap();
    p.ms += 10_000;
    p.social(0, json!({"k": "pret", "oui": true})).unwrap();
    p.p[0].present = false;
    p.battre(1);
    assert_eq!(p.etat().prets, BTreeSet::from([p.id(1)]));
}

#[test]
fn le_passif_a_un_delai_et_jamais_au_milieu_d_un_combat() {
    assert_eq!(Partie::nouvelle(false).refus(0, json!({"k": "passif", "actif": true})), "passif.interdit");
    let mut p = Partie::nouvelle(true);
    let moi = p.id(0);
    p.social(0, json!({"k": "combat"})).unwrap();
    assert_eq!(p.refus(0, json!({"k": "passif", "actif": true})), "passif.combat");
    p.ms += bornes::COMBAT_MS;
    p.social(0, json!({"k": "passif", "actif": true})).unwrap();
    p.social(0, json!({"k": "passif", "actif": false})).unwrap();
    assert_eq!(p.refus(0, json!({"k": "passif", "actif": false})), "passif.deja");
    assert!(p.battre(bornes::SORTIE_PASSIF_MS - 1).is_empty() && p.etat().est_passif(&moi));
    p.battre(1);
    assert!(!p.etat().est_passif(&moi));
    // Seuls la mission et le monde disent qu'un autre se bat.
    let effet = json!({"module": "social", "k": "combat", "qui": moi});
    assert_eq!(p.demander(1, "intrus", effet.clone()).unwrap_err(), "effet.refuse");
    p.demander(1, "mission", effet).unwrap();
    assert_eq!(p.refus(0, json!({"k": "passif", "actif": true})), "passif.combat");
}

#[test]
fn avatar_faux_inconnu_et_repli() {
    let mut p = Partie::nouvelle(false);
    let moi = p.id(0);
    for faux in [
        json!({"k": "avatar"}),
        json!({"k": "avatar", "modele": "11"}),
        json!({"k": "avatar", "modele": -1}),
        json!({"k": "avatar", "modele": 11, "fichier": "x"}),
        json!({"k": "avatar", "modele": 11, "tenue": 4294967296u64}),
    ] {
        assert_eq!(p.refus(0, faux), "avatar.faux");
    }
    assert_eq!(p.refus(0, json!({"k": "avatar", "modele": 13})), "avatar.inconnu");
    assert_eq!(p.refus(0, json!({"k": "avatar", "modele": 11, "acc4": 6})), "avatar.inconnu");
    let f = p.social(0, json!({"k": "avatar", "modele": 11, "coiffure": 2, "tenue": 3})).unwrap();
    ecrire_ligne("social", &f[0].quoi).unwrap();
    // Chez un joueur qui a moins de contenu : jamais une erreur.
    let mut pauvre = catalogue();
    pauvre.tenues.clear();
    assert_eq!(p.etat().apparence(&moi, &pauvre), Avatar { modele: 11, coiffure: 2, ..Avatar::default() });
    pauvre.modeles = BTreeSet::from([99]);
    assert_eq!(p.etat().apparence(&moi, &pauvre), pauvre.repli());
    assert_eq!(p.etat().apparence(&p.id(1), &catalogue()).modele, 99);
    assert_eq!(p.p[0].id, moi);
}

#[test]
fn la_tenue_de_mission_s_en_va_et_l_apparence_revient() {
    let mut p = Partie::nouvelle(false);
    let (moi, c) = (p.id(0), catalogue());
    p.social(0, json!({"k": "avatar", "modele": 11, "tenue": 3})).unwrap();
    let avant = p.etat().apparence(&moi, &c);
    p.demander(1, "mission", json!({"module": "social", "k": "tenue", "qui": moi, "avatar": {"modele": 12, "tenue": 4}})).unwrap();
    let dit = p.battre(1);
    assert!(dit.len() == 1 && dit[0].quoi["modele"] == 12 && dit[0].quoi["imposee"] == true);
    assert_eq!(p.etat().apparence(&moi, &c).modele, 12);
    assert_eq!(p.refus(0, json!({"k": "avatar", "modele": 11})), "avatar.mission");
    // Reconnexion en cours de mission : l'etat entier porte la tenue.
    let mut autre = Partie::nouvelle(false);
    autre.h.restaurer(&p.h.instantane()).unwrap();
    assert_eq!(autre.etat(), p.etat());
    // Echec ou abandon : la mission rend tout le monde.
    p.demander(1, "mission", json!({"module": "social", "k": "tenue_rendue"})).unwrap();
    assert_eq!(p.battre(1)[0].quoi["imposee"], false);
    assert_eq!(p.etat().apparence(&moi, &c), avant);
    assert!(p.battre(1).is_empty());
}

#[test]
fn un_autre_pc_suit_les_memes_faits_et_un_etat_abime_ne_change_rien() {
    let (mut p, mut a) = (Partie::nouvelle(true), Partie::nouvelle(true));
    a.h = Registre::nouveau(vec![Box::new(ModuleSocial::nouveau(true, Catalogue::default()))]);
    let mut faits = p.social(0, json!({"k": "creer"})).unwrap();
    faits.extend(p.social(0, json!({"k": "avatar", "modele": 11})).unwrap());
    faits.extend(p.social(0, json!({"k": "marquer", "x": 1, "y": 1, "z": 1, "genre": 0, "tous": false})).unwrap());
    // Meme epoque que l'hote.
    a.h.ouvrir_epoque(1).unwrap();
    for f in faits {
        assert_eq!(a.h.recevoir(f), Ok(Suite::Applique));
    }
    assert_eq!(a.etat(), p.etat());
    let avant = a.etat();
    for abime in [json!(3), json!({"groupes": 1}), json!({})] {
        let mut i = a.h.instantane();
        i.modules.get_mut("social").unwrap().etat = abime;
        assert!(a.h.restaurer(&i).is_err());
        assert_eq!(a.etat(), avant);
    }
}

#[test]
fn les_listes_survivent_et_un_fichier_abime_ne_perd_que_la_ligne() {
    let d = tempfile::tempdir().unwrap();
    let (x, y) = (JoueurId([1; 32]), JoueurId([2; 32]));
    let mut amis = Amis::ouvrir(d.path());
    let mut blocages = Blocages::ouvrir(d.path());
    amis.ajouter(x, "Ami").unwrap();
    amis.ajouter(y, "Autre").unwrap();
    assert_eq!(amis.ajouter(y, "  ").unwrap_err().code, "nom.faux");
    bloquer(&mut blocages, &mut amis, x, "Ami").unwrap();
    let (blocages, mut sourdines) = (Blocages::ouvrir(d.path()), Sourdines::ouvrir(d.path()));
    assert!(blocages.contient(&x) && !Amis::ouvrir(d.path()).contient(&x));
    assert!(!entend(&x, &blocages, &sourdines) && entend(&y, &blocages, &sourdines));
    sourdines.ajouter(y, "Autre").unwrap();
    assert!(!entend(&y, &blocages, &sourdines));

    let f = d.path().join("blocages.jsonl");
    let mut t = std::fs::read(&f).unwrap();
    t.extend_from_slice(b"\xff\x00 coupe\n{\"id\":\"zz\",\"nom\":\"a\"}\n{\"id\":\"");
    std::fs::write(&f, &t).unwrap();
    assert!(Blocages::ouvrir(d.path()).contient(&x));
    assert_eq!(std::fs::read(d.path().join("blocages.abime")).unwrap(), t);
    // Trop gros : rien n'est lu, rien ne plante.
    std::fs::write(&f, vec![b'a'; 300_000]).unwrap();
    assert!(!Blocages::ouvrir(d.path()).contient(&x));
}

#[test]
#[cfg(windows)]
fn une_liste_tenue_par_un_autre_programme_n_est_pas_vide() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tempfile::tempdir().unwrap();
    let (x, y) = (JoueurId([1; 32]), JoueurId([2; 32]));
    Blocages::ouvrir(d.path()).ajouter(x, "Ancien").unwrap();
    let f = d.path().join("blocages.jsonl");
    let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
    let mut b = Blocages::ouvrir(d.path());
    assert_eq!(b.lisible().unwrap_err().code, "disque", "ce n'est pas une liste vide");
    drop(tenu);
    // Le fichier est libre, mais cette liste-ci ne sait rien de lui : elle n'ecrit pas par-dessus.
    assert_eq!(b.ajouter(y, "Nouveau").unwrap_err().code, "disque");
    assert_eq!(b.retirer(&x).unwrap_err().code, "disque");
    let mut b = Blocages::ouvrir(d.path());
    assert!(b.lisible().is_ok() && b.contient(&x), "l'ancien reste bloque");
    // Tenue un instant : on attend, sans rien dire.
    let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
    let rendre = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(tenu);
    });
    assert!(Blocages::ouvrir(d.path()).contient(&x));
    rendre.join().unwrap();
    b.ajouter(y, "Nouveau").unwrap();
}

#[test]
fn trop_de_passifs_se_refuse_et_la_partie_se_relit_toujours() {
    let mut p = Partie::nouvelle(true);
    p.p = (0..=bornes::JOUEURS as u8).map(|i| Participant { id: JoueurId([i + 1; 32]), place: i, nom: format!("J{i}"), role: Role::Membre, present: true }).collect();
    for i in 0..bornes::JOUEURS {
        p.social(i, json!({"k": "passif", "actif": true})).unwrap();
    }
    assert_eq!(p.refus(bornes::JOUEURS, json!({"k": "passif", "actif": true})), "passif.trop");
    let i = p.h.instantane();
    p.h.restaurer(&i).unwrap();
    p.social(0, json!({"k": "passif", "actif": false})).unwrap();
}

#[test]
fn un_inconnu_n_engage_personne_et_un_invite_joue() {
    let mut p = Partie::nouvelle(true);
    let engage = [json!({"k": "creer"}), json!({"k": "marquer", "x": 1, "y": 1, "z": 1, "genre": 0, "tous": true}), json!({"k": "pret", "oui": true})];
    p.p[1].role = Role::Inconnu;
    for q in &engage {
        assert_eq!(p.refus(1, q.clone()), "role.aucun", "{q}");
    }
    p.social(1, json!({"k": "avatar", "modele": 11})).unwrap();
    p.p[1].role = Role::Invite;
    p.p[0].role = Role::Inconnu;
    for q in engage {
        p.social(1, q.clone()).unwrap();
        p.social(0, q).unwrap();
    }
}

#[test]
fn une_ecriture_impossible_ne_change_rien() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("amis.jsonl")).unwrap();
    let mut amis = Amis::ouvrir(d.path());
    let x = JoueurId([1; 32]);
    assert_eq!(amis.ajouter(x, "Ami").unwrap_err().code, "disque");
    assert!(!amis.contient(&x));
}

#[test]
fn personnage_et_signalement() {
    let (d, c) = (tempfile::tempdir().unwrap(), catalogue());
    assert_eq!(Personnage::lire(d.path()), Personnage::default());
    let mut moi = Personnage { nom: "Moi".into(), avatar: Avatar { modele: 11, ..Avatar::default() } };
    moi.enregistrer(d.path(), &c).unwrap();
    assert_eq!(Personnage::lire(d.path()), moi);
    moi.avatar.modele = 13;
    assert_eq!(moi.enregistrer(d.path(), &c).unwrap_err().code, "avatar.inconnu");
    std::fs::write(d.path().join("personnage.json"), b"{\"nom\":\"Mo").unwrap();
    assert_eq!(Personnage::lire(d.path()), Personnage::default());

    let mut s = Signalement { contre: JoueurId([2; 32]), nom: "X".into(), motif: Motif::Insultes, note: "n".into(), messages: vec![], quand: 1 };
    assert_eq!((signaler(d.path(), &s), signaler(d.path(), &s)), (Ok(0), Ok(1)));
    s.note = "a".repeat(501);
    assert_eq!(signaler(d.path(), &s).unwrap_err().code, "signalement.long");
}

#[test]
fn noms_qui_s_imitent_et_reperes() {
    let p = |i: u8, nom: &str, present| Participant { id: JoueurId([i; 32]), place: i, nom: nom.into(), role: Role::Membre, present };
    let l = [p(1, "Marie L", true), p(2, "marie1", true), p(3, "Mar\u{0456}e  l", true), p(4, "Paul", true), p(5, "PAUL", false), p(6, "Zoe", true)];
    assert_eq!(ressemblants(&l), BTreeSet::from([l[0].id, l[1].id, l[2].id]));
    assert_eq!(squelette("Arno"), squelette("Amo"));
    let id = JoueurId([0xab; 32]);
    assert_eq!(repere(&id).len(), 6);
    assert!(!etiquette("Zoe", &id).contains(&id.to_string()));
}

#[test]
fn la_cadence() {
    let mut c = Cadence::nouvelle(2, 100);
    assert!(c.essayer(10) && c.essayer(20) && !c.essayer(30));
    assert!(c.essayer(110));
    // L'horloge recule (autre hote) : on ne reste pas bloque.
    assert!(c.essayer(5));
}

#[test]
fn l_etat_se_redit_au_jeu_qui_arrive() {
    let mut p = Partie::nouvelle(true);
    assert!(p.h.montrer().iter().all(|(n, _)| *n != "social"));
    p.groupe();
    let lui = p.id(3);
    p.social(0, json!({"k": "inviter", "qui": lui})).unwrap();
    p.social(1, json!({"k": "marquer", "x": 1, "y": 2, "z": 3, "genre": 0, "tous": false})).unwrap();
    p.social(2, json!({"k": "pret", "oui": true})).unwrap();
    p.social(2, json!({"k": "passif", "actif": true})).unwrap();
    p.social(0, json!({"k": "avatar", "modele": 11})).unwrap();
    let dit: Vec<Value> = p.h.montrer().into_iter().filter(|(n, _)| *n == "social").map(|(_, q)| q).collect();
    for q in &dit {
        ecrire_ligne("social", q).unwrap();
    }
    let k: Vec<&str> = dit.iter().map(|q| q["k"].as_str().unwrap()).collect();
    assert_eq!(k, ["groupe", "entre", "entre", "invite", "marqueur", "pret", "passif", "apparence"]);
}
