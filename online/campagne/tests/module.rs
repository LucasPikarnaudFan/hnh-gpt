// SPDX-License-Identifier: GPL-3.0-or-later
//! Les regles du module « campagne », jugees par le vrai registre.
mod aide;
use aide::*;
use hnh_campagne::{Campagne, Compte, ModuleCampagne, Valeur};
use hnh_contrat::*;
use serde_json::{Value, json};

fn role(qui: u8, r: &str) -> Value { json!({"k": "role", "joueur": j(qui), "role": r}) }
fn retirer(qui: u8) -> Value { json!({"k": "retirer", "joueur": j(qui)}) }
fn virer(depuis: Value, vers: Value, montant: Value) -> Value { json!({"k": "virer", "depuis": depuis, "vers": vers, "montant": montant}) }

#[test]
fn seul_un_gerant_change_les_roles_et_il_reste_toujours_un_proprietaire() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    p.entrer(2, "membre");
    p.entrer(3, "gestionnaire");
    assert_eq!(code(p.campagne_dit(2, role(2, "gestionnaire"))), "campagne.droit");
    assert_eq!(code(p.campagne_dit(4, role(4, "membre"))), "campagne.droit");
    assert_eq!(code(p.campagne_dit(3, role(3, "proprietaire"))), "campagne.droit");
    assert_eq!(code(p.campagne_dit(3, role(1, "membre"))), "campagne.droit", "un gestionnaire ne touche pas au proprietaire");
    assert_eq!(code(p.campagne_dit(3, retirer(1))), "campagne.droit");
    assert_eq!(code(p.campagne_dit(1, role(2, "inconnu"))), "campagne.droit");
    assert_eq!(code(p.campagne_dit(1, role(5, "membre"))), "campagne.absent");
    assert_eq!(code(p.campagne_dit(1, role(1, "membre"))), "campagne.dernier");
    assert_eq!(code(p.campagne_dit(1, retirer(1))), "campagne.dernier");
    let f = p.campagne_dit(3, role(2, "gestionnaire")).unwrap();
    assert_eq!(f[0].enregistrer(), Some("Membres modifiés"), "un role change s'enregistre aussitot");
    p.campagne_dit(1, role(2, "proprietaire")).unwrap();
    p.campagne_dit(1, retirer(1)).unwrap();
    assert_eq!((p.campagne().role(&j(1)), p.campagne().role(&j(2))), (Role::Inconnu, Role::Proprietaire));
    assert_eq!(code(p.campagne_dit(2, role(2, "gestionnaire"))), "campagne.dernier");
}

#[test]
fn un_inconnu_n_a_aucun_droit_et_un_intrus_ne_se_fait_pas_membre() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    p.entrer(2, "membre");
    let avant = p.r.instantane();
    let tout = [
        json!({"k": "renommer", "nom": "A moi"}), json!({"k": "regler", "combat": "pvp_libre", "passif_permis": true, "caisse_ouverte": true}),
        json!({"k": "inviter", "joueur": j(6), "nom": "J6", "role": "membre"}), json!({"k": "se_nommer", "nom": "Chef"}), role(5, "proprietaire"), retirer(2),
        virer(json!("commun"), json!(j(5)), json!(1)), json!({"k": "donner", "objet": "x", "depuis": "commun", "vers": j(5)}), json!({"k": "utiliser", "objet": "x"}),
    ];
    for q in &tout {
        assert_eq!(code(p.campagne_dit(5, q.clone())), "campagne.droit", "{q}");
    }
    assert_eq!(code(p.campagne_dit(5, json!({"k": "accepter"}))), "campagne.invitation");
    // Meme un proprietaire, si l'hote l'a fait entrer comme inconnu.
    p.gens[0].role = Role::Inconnu;
    for q in &tout {
        assert_eq!(code(p.campagne_dit(1, q.clone())), "campagne.droit", "{q}");
    }
    // Un fait ne se demande pas.
    p.gens[0].role = Role::Proprietaire;
    for q in [json!({"k": "membre", "joueur": j(5), "nom": "J5", "role": "proprietaire"}), json!({"k": "argent", "de": j(1), "nom": "J1", "total": 9}),
        json!({"k": "heberger", "fil": Id([1; 16]), "par": j(1)}), json!({"k": "accepter", "nom": "x"}), json!({"k": "rien"}), json!([1]), json!(null)] {
        assert_eq!(code(p.campagne_dit(1, q.clone())), "campagne.demande", "{q}");
    }
    assert_eq!(p.r.instantane(), avant);
}

#[test]
fn chacun_garde_sa_part_et_sa_progression_meme_absent() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    p.entrer(2, "membre");
    p.gens[1].present = false;
    p.effets("mission", json!([recompense("mission/le-pont/1", 1001, &[(1, 33), (2, 33), (4, 34)])])).unwrap();
    let c = p.campagne();
    assert_eq!((p.argent(1), p.argent(2), c.hors[&j(4)].argent, c.commun.argent), (330, 330, 340, 1), "le reste de la division va a la caisse");
    assert!(c.commun.missions.contains_key("le-pont") && c.membres[&j(2)].affaires.missions.contains_key("le-pont"));
    // Un invite d'un soir retrouve sa part le jour ou il devient membre.
    p.entrer(4, "membre");
    assert_eq!((p.argent(4), p.campagne().hors.len()), (340, 0));
    // Sans parts : tout a la caisse.
    p.effets("mission", json!([recompense("mission/le-pont/2", 50, &[])])).unwrap();
    assert_eq!(p.campagne().commun.argent, 51);
    for faux in [&[(1, 50), (2, 40)][..], &[(1, 100), (2, 100)], &[(1, 50), (1, 50)]] {
        assert_eq!(code(p.effets("mission", json!([recompense("mission/x/1", 10, faux)]))), "effet.refuse");
    }
}

#[test]
fn une_cle_deja_payee_ne_repaie_jamais() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    let r = recompense("mission/a/1", 100, &[(1, 100)]);
    let badge = json!({"k": "objet", "cle": "mission/a/1", "objet": "badge", "nombre": 2, "pour": j(1)});
    // Dans un meme fait, deux effets differents partagent la cle ; le meme ecrit deux fois ne compte qu'une fois.
    p.effets("mission", json!([r, badge, r])).unwrap();
    let vu = |p: &Partie| (p.argent(1), p.campagne().membres[&j(1)].affaires.objets["badge"]);
    assert_eq!(vu(&p), (100, 2));
    p.effets("mission", json!([r, badge])).unwrap();
    assert_eq!(vu(&p), (100, 2), "le meme objectif rejoue");
    // Un autre PC reprend depuis l'etat : la cle est toujours payee.
    let mut q = Partie::ouvrir(1, &p.r.instantane(), &["mod:x"]);
    q.effets("mission", json!([r])).unwrap();
    assert_eq!(vu(&q), (100, 2));
    // La meme cle chez un autre module est une autre cle : un mod ne bloque pas une mission.
    q.effets("mod:x", json!([{"k": "recompense", "cle": "mission/b/1", "argent": 5}])).unwrap();
    q.effets("mission", json!([recompense("mission/b/1", 7, &[(1, 100)])])).unwrap();
    assert_eq!((q.argent(1), q.campagne().commun.argent), (107, 5));
    // La meme intention renvoyee n'agit qu'une fois : le registre s'en souvient.
    let i = Intention { id: Id::tire(), module: "mission".into(), quoi: json!({"faits": [{"k": "dit", "effets": [{"module": "campagne", "k": "recompense", "cle": "c", "argent": 1}]}]}) };
    let ctx = Contexte { maintenant_ms: 0, participants: &q.gens, hote: q.gens[0].id };
    assert!(matches!(q.r.proposer(&ctx, &j(1), i.clone()).0, Reponse::Accepte { .. }));
    assert!(matches!(q.r.proposer(&ctx, &j(1), i).0, Reponse::DejaFait { .. }));
    assert_eq!(q.campagne().commun.argent, 6);
}

#[test]
fn un_mod_ne_donne_que_ce_qui_est_a_lui_et_pas_trop() {
    let mut p = Partie::ouvrir(1, &neuve(), &["mod:convoi"]);
    let mut m = |e: Value| code(p.effets("mod:convoi", json!([e])));
    assert_eq!(m(json!({"k": "recompense", "cle": "mod:convoi", "argent": 10_000})), "oui");
    assert_eq!(m(json!({"k": "objet", "cle": "o", "objet": "mod:convoi:badge", "nombre": 99})), "oui");
    assert_eq!(m(json!({"k": "progres", "nom": "mod:convoi:record", "valeur": 42})), "oui");
    for q in [
        json!({"k": "recompense", "cle": "x", "argent": 10_001}), json!({"k": "recompense", "cle": "x", "argent": 1, "mission": "le-pont"}),
        json!({"k": "objet", "cle": "x", "objet": "badge"}), json!({"k": "objet", "cle": "x", "objet": "mod:convoi2:badge"}),
        json!({"k": "objet", "cle": "x", "objet": "mod:convoi:badge", "nombre": 100}), json!({"k": "unique", "cle": "x", "objet": "cle-du-phare"}),
        json!({"k": "progres", "nom": "choix", "valeur": true}), json!({"k": "payer", "cle": "x", "argent": 1, "qui": "commun"}),
        json!({"k": "recompense", "cle": "", "argent": 1}), json!({"k": "recompense", "cle": "é\n", "argent": 1}),
    ] {
        assert_eq!(m(q.clone()), "effet.refuse", "{q}");
    }
    // En tout, un million ; et chaque cle ne sert qu'une fois.
    let donne = (0..200).filter(|n| m(json!({"k": "recompense", "cle": format!("tour-{n}"), "argent": 10_000})) == "oui").count();
    assert_eq!(donne, 99);
    assert_eq!(p.campagne().commun.argent, 1_000_000);
    // Le jeu, lui, ne touche pas aux affaires d'un mod, et « social » ne donne rien.
    assert_eq!(code(p.effets("mission", json!([{"k": "objet", "cle": "x", "objet": "mod:convoi:badge"}]))), "effet.refuse");
    assert_eq!(code(p.effets("social", json!([{"k": "recompense", "cle": "x", "argent": 1}]))), "effet.refuse");
}

#[test]
fn l_argent_est_entier_borne_et_ne_se_cree_pas() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    p.entrer(2, "membre");
    p.effets("mission", json!([recompense("mission/a/1", 1000, &[]), recompense("mission/a/2", 500, &[(1, 100)])])).unwrap();
    let (commun, un, deux) = (json!("commun"), json!(j(1)), json!(j(2)));
    for faux in [json!(1.5), json!(-1), json!("10"), json!(null), json!(1e30)] {
        assert_eq!(code(p.campagne_dit(1, virer(un.clone(), deux.clone(), faux))), "campagne.demande");
    }
    assert_eq!(code(p.effets("mission", json!([{"k": "recompense", "cle": "f", "argent": 0.5}]))), "effet.faux");
    assert_eq!(code(p.effets("mission", json!([{"k": "recompense", "cle": "f", "argent": 5, "bonus": 1}]))), "effet.faux", "un champ inconnu ne passe pas en silence");
    assert_eq!(code(p.effets("mission", json!([{"k": "recompense", "cle": "f", "argent": 10_000_001}]))), "effet.refuse");
    assert_eq!(code(p.campagne_dit(1, virer(un.clone(), deux.clone(), json!(501)))), "campagne.argent");
    assert_eq!(code(p.campagne_dit(1, virer(deux.clone(), un.clone(), json!(1)))), "campagne.droit");
    assert_eq!(code(p.campagne_dit(1, virer(un.clone(), un.clone(), json!(1)))), "campagne.demande");
    assert_eq!(code(p.campagne_dit(1, virer(un.clone(), json!(j(5)), json!(1)))), "campagne.absent");
    assert_eq!(code(p.campagne_dit(2, virer(commun.clone(), deux.clone(), json!(1)))), "campagne.droit", "la caisse est aux gerants");
    p.campagne_dit(1, json!({"k": "regler", "combat": "cooperation", "passif_permis": false, "caisse_ouverte": true})).unwrap();
    let f = p.campagne_dit(2, virer(commun.clone(), deux.clone(), json!(400))).unwrap();
    assert_eq!((f[0].quoi["total"].clone(), f[1].quoi["total"].clone()), (json!(600), json!(400)));
    p.campagne_dit(1, virer(un, commun, json!(500))).unwrap();
    assert_eq!((p.campagne().commun.argent, p.argent(1), p.argent(2)), (1100, 0, 400));
    assert_eq!(code(p.effets("mission", json!([{"k": "payer", "cle": "achat", "argent": 401, "qui": deux}]))), "campagne.argent");
    p.effets("mission", json!([{"k": "payer", "cle": "achat", "argent": 400, "qui": deux}])).unwrap();
    assert_eq!(p.argent(2), 0);
}

#[test]
fn un_objet_unique_n_existe_qu_une_fois_et_ne_disparait_pas_avec_un_joueur() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    p.entrer(2, "membre");
    p.effets("mission", json!([{"k": "unique", "cle": "a", "objet": "cle-du-phare", "pour": j(2)}])).unwrap();
    assert_eq!(code(p.effets("mission", json!([{"k": "unique", "cle": "b", "objet": "cle-du-phare", "pour": j(1)}]))), "campagne.unique");
    p.effets("mission", json!([{"k": "unique", "cle": "a", "objet": "cle-du-phare", "pour": j(1)}])).unwrap();
    let chez = |p: &Partie| p.campagne().commun.uniques["cle-du-phare"];
    assert_eq!(chez(&p), Compte::Joueur(j(2)));
    let donner = |de: Value, a: Value| json!({"k": "donner", "objet": "cle-du-phare", "depuis": de, "vers": a});
    assert_eq!(code(p.campagne_dit(1, donner(json!(j(1)), json!("commun")))), "campagne.objet");
    assert_eq!(code(p.campagne_dit(2, json!({"k": "utiliser", "objet": "cle-du-phare"}))), "campagne.objet");
    p.campagne_dit(1, retirer(2)).unwrap();
    assert_eq!(chez(&p), Compte::Commun, "l'histoire en a besoin");
    p.campagne_dit(1, donner(json!("commun"), json!(j(1)))).unwrap();
    assert_eq!((chez(&p), p.campagne().commun.uniques.len()), (Compte::Joueur(j(1)), 1));
}

#[test]
fn partir_puis_revenir_retrouve_ses_affaires() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    assert_eq!(code(p.campagne_dit(2, json!({"k": "accepter"}))), "campagne.invitation");
    p.entrer(2, "membre");
    assert_eq!(p.campagne().membres[&j(2)].invite_par, Some(j(1)));
    assert_eq!(code(p.campagne_dit(1, json!({"k": "inviter", "joueur": j(2), "nom": "J2", "role": "membre"}))), "campagne.deja");
    assert_eq!(code(p.campagne_dit(2, json!({"k": "inviter", "joueur": j(3), "nom": "J3", "role": "gestionnaire"}))), "campagne.droit");
    p.effets("mission", json!([{"k": "objet", "cle": "o", "objet": "trousse", "nombre": 3, "pour": j(2)}, recompense("mission/a/1", 80, &[(2, 100)])])).unwrap();
    p.campagne_dit(2, json!({"k": "utiliser", "objet": "trousse"})).unwrap();
    assert_eq!(code(p.campagne_dit(2, json!({"k": "utiliser", "objet": "trousse", "nombre": 3}))), "campagne.objet");
    p.campagne_dit(2, retirer(2)).unwrap();
    assert_eq!(code(p.campagne_dit(2, json!({"k": "utiliser", "objet": "trousse"}))), "campagne.droit");
    // Une invitation retiree ne sert plus.
    p.campagne_dit(1, json!({"k": "inviter", "joueur": j(2), "nom": "J2", "role": "membre"})).unwrap();
    p.campagne_dit(1, json!({"k": "desinviter", "joueur": j(2)})).unwrap();
    assert_eq!(code(p.campagne_dit(2, json!({"k": "accepter"}))), "campagne.invitation");
    p.entrer(2, "membre");
    assert_eq!((p.argent(2), p.campagne().membres[&j(2)].affaires.objets["trousse"]), (80, 2));
}

#[test]
fn les_objets_d_un_mod_absent_attendent_a_part() {
    let mut p = Partie::ouvrir(1, &neuve(), &["mod:x"]);
    p.effets("mod:x", json!([{"k": "objet", "cle": "o", "objet": "mod:x:fusee", "nombre": 2, "pour": j(1)}])).unwrap();
    let montre = |e: &Instantane| {
        let mut m = ModuleCampagne::nouveau(j(1));
        m.restaurer(1, &e.modules["campagne"].etat).unwrap();
        m.montrer().iter().filter(|l| l["k"] == "objet").count()
    };
    let mut e = p.r.instantane();
    assert_eq!(montre(&e), 1);
    // Sans le mod : ni montre, ni utilise, ni donne, mais toujours la.
    e.modules.get_mut("campagne").unwrap().etat["mods"] = json!([]);
    e.modules.remove("mod:x");
    assert_eq!(montre(&e), 0);
    let mut q = Partie::ouvrir(1, &e, &[]);
    assert_eq!(code(q.campagne_dit(1, json!({"k": "utiliser", "objet": "mod:x:fusee"}))), "campagne.objet");
    assert_eq!(code(q.campagne_dit(1, json!({"k": "donner", "objet": "mod:x:fusee", "depuis": j(1), "vers": "commun"}))), "campagne.objet");
    assert_eq!(q.campagne().membres[&j(1)].affaires.objets["mod:x:fusee"], 2);
}

type Faute<'a> = (&'a dyn Fn(&mut EtatModule), &'a str);

#[test]
fn une_forme_plus_recente_est_refusee_et_ne_change_rien() {
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    let bon = p.r.instantane();
    let essai = |p: &mut Partie, f: &dyn Fn(&mut EtatModule)| {
        let mut e = bon.clone();
        f(e.modules.get_mut("campagne").unwrap());
        code(p.r.restaurer(&e))
    };
    let un = j(1).to_string();
    assert_eq!(essai(&mut p, &|m| m.version = 2), "campagne.recente");
    let inconnues: [Faute; 6] = [
        (&|m| m.etat["bonus"] = json!(1), "un champ de plus"),
        (&|m| m.etat["commun"]["reglages"]["neige"] = json!(true), "un reglage de plus"),
        (&|m| m.etat["commun"]["reglages"]["combat"] = json!("duel"), "un mot de plus"),
        (&|m| m.etat["membres"][&un]["role"] = json!("empereur"), "un role de plus"),
        (&|m| m.etat["commun"]["argent"] = json!(10.0), "un nombre a virgule"),
        (&|m| drop(m.etat.as_object_mut().unwrap().remove("payees")), "un champ de moins"),
    ];
    for (f, quoi) in inconnues {
        assert_eq!(essai(&mut p, f), "campagne.inconnue", "{quoi}");
    }
    let fausses: [Faute; 5] = [
        (&|m| m.etat["commun"]["argent"] = json!(u64::MAX), "trop d'argent"),
        (&|m| m.etat["membres"][&un]["role"] = json!("membre"), "sans proprietaire"),
        (&|m| m.etat["membres"][&un]["nom"] = json!("a\u{202e}b"), "un nom piege"),
        (&|m| m.etat["commun"]["uniques"]["x"] = json!(j(9)), "un objet chez personne"),
        (&|m| m.etat["commun"]["objets"]["../x\n"] = json!(1), "un objet au nom impossible"),
    ];
    for (f, quoi) in fausses {
        assert_eq!(essai(&mut p, f), "campagne.fausse", "{quoi}");
    }
    assert_eq!(p.r.instantane(), bon);
}

#[test]
fn des_faits_menteurs_ne_font_rien_tomber() {
    let mut p = Partie::suivre(2, &neuve(), &[]);
    let avant = p.r.instantane();
    for (module, quoi) in [
        ("campagne", json!({"k": "argent", "de": j(9), "nom": "", "total": 1})), ("campagne", json!({"k": "argent", "de": "commun", "nom": "", "total": u64::MAX})),
        ("campagne", json!({"k": "objet", "de": "commun", "nom": "", "objet": "é", "nombre": 1})), ("campagne", json!({"k": "unique", "objet": "x", "de": j(9), "nom": ""})),
        ("campagne", json!({"k": "parti", "joueur": j(1), "nom": "J1"})), ("campagne", json!({"k": "membre", "joueur": j(1), "nom": "J1", "role": "membre"})),
        ("campagne", json!({"k": "mission", "mission": "x"})), ("campagne", json!(7)),
        ("mission", json!({"k": "dit", "effets": [{"module": "campagne", "k": "recompense", "cle": "x", "argent": u64::MAX}]})),
        ("mission", json!({"k": "dit", "effets": [{"module": "campagne", "k": "recompense", "cle": "x", "argent": 9, "parts": [{"joueur": j(1), "part": 255}, {"joueur": j(2), "part": 101}]}]})),
        ("mission", json!({"k": "dit", "effets": [{"module": "campagne", "k": "objet", "cle": "x", "objet": "x", "nombre": u32::MAX}]})),
    ] {
        let f = Fait { epoque: 0, seq: 1, ms: 0, par: None, cause: None, module: module.into(), quoi: quoi.clone() };
        assert!(p.r.recevoir(f).is_err(), "{quoi}");
        assert_eq!(p.r.instantane(), avant, "{quoi}");
    }
}

#[test]
fn ce_que_le_jeu_lit_est_plat_et_dit_la_meme_chose_que_les_faits() {
    let mut p = Partie::ouvrir(1, &neuve(), &["mod:x"]);
    p.entrer(2, "membre");
    p.effets("mission", json!([recompense("mission/le-pont/1", 300, &[(1, 50), (2, 50)]), {"k": "objet", "cle": "o", "objet": "trousse", "nombre": 3, "pour": j(1)},
        {"k": "unique", "cle": "u", "objet": "cle-du-phare"}, {"k": "progres", "nom": "choix:pont", "valeur": "sauver"}])).unwrap();
    let mut faits = p.campagne_dit(1, virer(json!(j(1)), json!("commun"), json!(100))).unwrap();
    faits.extend(p.campagne_dit(1, json!({"k": "donner", "objet": "trousse", "nombre": 1, "depuis": j(1), "vers": j(2)})).unwrap());
    let m = p.r.module("campagne").unwrap().montrer();
    // Chaque vrai fait se retrouve tel quel dans ce qui se redit a celui qui arrive.
    for f in &faits {
        assert!(m.contains(&f.quoi), "{}", f.quoi);
    }
    for l in &m {
        let texte = ecrire_ligne("campagne", l).unwrap();
        assert_eq!(lire_ligne(&texte).unwrap(), ("campagne".to_owned(), l.clone()));
        assert!(l.get("enregistrer").is_none(), "redire n'enregistre rien");
    }
    let combien = |k: &str| m.iter().filter(|l| l["k"] == k).count();
    assert_eq!(["nom", "reglages", "membre", "argent", "mission", "progres", "objet", "unique"].map(combien), [1, 1, 2, 3, 1, 1, 2, 1]);
    assert_eq!(p.campagne().commun.progres["choix:pont"], Valeur::Texte("sauver".into()));
}

/// Des demandes et des effets au hasard : l'hote et l'invite restent pareils, et l'etat se relit toujours.
#[test]
fn au_hasard_l_hote_et_l_invite_ne_divergent_jamais() {
    let mut p = Partie::ouvrir(1, &neuve(), &["mod:x"]);
    let mut q = Partie::suivre(2, &p.r.instantane(), &["mod:x"]);
    let mut graine = 12345_u64;
    let mut de = |n: u64| { graine = graine.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); (graine >> 33) % n };
    let mut acceptes = 0;
    for tour in 0..900 {
        let (qui, a, b, n) = (de(5) as u8 + 1, de(6) as u8 + 1, de(6) as u8 + 1, de(400));
        let compte = |c: u8| if c == 6 { json!("commun") } else { json!(j(c)) };
        let roles = ["proprietaire", "gestionnaire", "membre", "invite"];
        let r = match de(9) {
            0 => p.campagne_dit(qui, json!({"k": "inviter", "joueur": j(a), "nom": format!("J{a}"), "role": roles[de(4) as usize]})),
            1 | 2 => p.campagne_dit(qui, json!({"k": "accepter"})),
            3 => p.campagne_dit(qui, role(a, roles[de(4) as usize])),
            4 if de(3) == 0 => p.campagne_dit(qui, retirer(a)),
            5 => p.campagne_dit(qui, virer(compte(a), compte(b), json!(n))),
            6 => p.campagne_dit(qui, json!({"k": "donner", "objet": "trousse", "nombre": n % 4, "depuis": compte(a), "vers": compte(b)})),
            7 => p.effets("mod:x", json!([{"k": "recompense", "cle": format!("t{}", tour / 2), "argent": n * 30}])),
            _ => p.effets("mission", json!([recompense(&format!("mission/m{}/{}", n % 7, tour / 3), n, &[(a, 60), (a % 6 + 1, 40)]),
                {"k": "objet", "cle": format!("o{}", tour / 3), "objet": "trousse", "nombre": n % 5 + 1, "pour": compte(b)}])),
        };
        let faits = r.unwrap_or_default();
        acceptes += usize::from(!faits.is_empty());
        for f in faits {
            assert_eq!(q.r.recevoir(f), Ok(Suite::Applique));
        }
        assert_eq!(q.r.empreinte(), p.r.empreinte(), "tour {tour}");
        let c = p.campagne();
        assert!(c.membres.values().any(|m| m.role == Role::Proprietaire) && !c.membres.keys().any(|k| c.hors.contains_key(k)));
        let relu: Instantane = serde_json::from_str(&serde_json::to_string(&p.r.instantane()).unwrap()).unwrap();
        assert_eq!((Campagne::de(&relu).unwrap(), &relu), (c, &p.r.instantane()));
    }
    assert!(acceptes > 250, "{acceptes}");
}
