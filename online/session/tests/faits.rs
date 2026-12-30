// SPDX-License-Identifier: GPL-3.0-or-later
//! Demandes, faits, rattrapage, divergence, chat ; et ce qu'un client modifie peut envoyer.
mod commun;
use commun::*;
use hnh_contrat::*;
use hnh_session::Sortie;
use serde_json::json;

#[test]
fn deux_joueurs_veulent_le_meme_objet_un_seul_l_a() {
    let mut m = Monde::neuf(3);
    let (a, b) = (m.prendre(1, 7), m.prendre(2, 7));
    m.vider();
    assert!(m.acceptee(1, a) && m.refusee(1, a).is_none());
    assert_eq!(m.refusee(2, b).as_deref(), Some("objet.pris"));
    m.d_accord(&[0, 1, 2]);
    assert_eq!(m.total(2), 10);
    let id = m.prendre(2, 20);
    m.vider();
    assert!(m.acceptee(2, id));
    assert_eq!((m.enregistre(0, "Objet rare"), m.enregistre(2, "Objet rare")), (1, 0), "un point de reprise, chez l'hote");
    let id = m.prendre(0, 8);
    assert!(m.acceptee(0, id), "l'hote se repond tout de suite");
}

/// La liaison casse a chaque message possible, puis revient : la demande agit une fois, et une seule.
#[test]
fn une_recompense_survit_a_une_coupure_a_chaque_message() {
    for lot in [false, true] {
        for k in 1.. {
            let mut m = Monde::neuf(3);
            let depart = m.livres;
            m.panne = Some((depart + k, Panne::Liaison));
            let id = m.demander(1, json!({"k": if lot { "lot" } else { "prendre" }, "n": 31}));
            m.vider();
            let fini = m.panne.take().is_some();
            for i in 1..3 {
                let o = m.objets(i).len();
                assert!(o == 0 || o == if lot { 3 } else { 1 }, "un lot arrive entier ou pas du tout ({o})");
            }
            m.avancer(2000);
            m.tout_relier();
            m.avancer(3000);
            assert!(m.acceptee(1, id) && m.refusee(1, id).is_none() && m.reponses(1, id).len() == 1, "coupure {k}");
            m.d_accord(&[0, 1, 2]);
            assert_eq!(m.total(0), if lot { 30 } else { 10 });
            if fini {
                assert_eq!(k, if lot { 11 } else { 5 }, "toutes les coupures ont ete essayees");
                break;
            }
        }
    }
}

#[test]
fn une_demande_faite_pendant_la_coupure_part_au_retour() {
    let mut m = Monde::neuf(2);
    m.couper(0, 1);
    let l: Vec<_> = (0..40).map(|n| m.prendre(1, 100 + n)).collect();
    assert_eq!(m.refusee(1, l[32]).as_deref(), Some("intention.attente"), "la file est bornee");
    m.prendre(0, 100);
    m.avancer(1000);
    m.relier(0, 1);
    m.avancer(1000);
    assert_eq!(m.refusee(1, l[0]).as_deref(), Some("objet.pris"));
    assert!(l[1..32].iter().all(|id| m.acceptee(1, *id)));
    m.d_accord(&[0, 1]);
}

#[test]
fn un_retard_se_rattrape_par_les_faits_ou_par_l_etat() {
    let mut m = Monde::neuf(3);
    m.isoler(1);
    for n in 0..300 { m.prendre(0, 1000 + n); }
    m.tout_relier();
    m.avancer(1000);
    m.d_accord(&[0, 1, 2]);
    // Un invite qui se dit loin derriere, ou plus loin que tout : l'etat entier, sans panique, et une fois par seconde.
    let (mut ms, epoque) = (m.ms + 5000, m.s(0).registre().epoque());
    for (seq, quoi) in [(0, "etat"), (u64::MAX, "etat"), (299, "faits"), (300, "rien")] {
        ms += 2000;
        let l = m.s(0).recevoir(jid(1), Paquet::Rattraper { epoque, seq }, ms);
        let vu = match &l[..] {
            [] => "rien",
            [Sortie::Envoyer { paquet: Paquet::Etat(_), .. }] => "etat",
            _ => "faits",
        };
        assert_eq!(vu, quoi, "{seq}");
        assert!(m.s(0).recevoir(jid(1), Paquet::Rattraper { epoque: 0, seq: 0 }, ms).is_empty(), "trop tot");
    }
}

#[test]
fn une_divergence_se_voit_se_dit_et_se_repare() {
    for (n, module) in [(13, "objets"), (14, "objets")] {
        let mut m = Monde::neuf(2);
        m.accepter = Some(Role::Membre);
        m.arriver(2, true);
        m.avancer(1000);
        m.prendre(1, n);
        m.vider();
        // Un fait refuse se voit tout de suite ; un fait mal applique, au prochain controle.
        assert_eq!(m.s(0).registre().empreinte() == m.s(2).registre().empreinte(), n == 14);
        m.avancer(8000);
        m.d_accord(&[0, 1, 2]);
        assert_eq!(m.annonces(2, "divergence").len(), 1);
        assert!(m.annonces(2, "divergence")[0].contains(&format!("({module})")), "{:?}", m.annonces(2, "divergence"));
        assert!(m.annonces(1, "divergence").is_empty());
    }
}

#[test]
fn trop_de_demandes_se_refusent_et_un_deluge_se_coupe() {
    let mut m = Monde::neuf(2);
    let ms = m.ms;
    let i = |n: u64| Intention { id: Id::tire(), module: "objets".into(), quoi: json!({"k": "prendre", "n": n}) };
    let l: Vec<_> = (0..200).flat_map(|n| m.s(0).recevoir(jid(1), Paquet::Intention(i(1000 + n)), ms)).collect();
    let refus = l.iter().filter(|x| matches!(x, Sortie::Envoyer { paquet: Paquet::Reponse(Reponse::Refuse { refus, .. }), .. } if refus.code == "intention.trop_vite")).count();
    assert_eq!((refus, m.total(0)), (110, 900));
    let lourde = Intention { quoi: json!({"k": "prendre", "n": 1, "x": "a".repeat(5000)}), ..i(1) };
    let l = m.s(0).recevoir(jid(1), Paquet::Intention(lourde), ms + 5000);
    assert!(matches!(&l[..], [Sortie::Envoyer { paquet: Paquet::Reponse(Reponse::Refuse { refus, .. }), .. }] if refus.code == "intention.lourde"));
    let l: Vec<_> = (0..500).flat_map(|n| m.s(0).recevoir(jid(1), Paquet::Intention(i(5000 + n)), ms + 5000)).collect();
    assert_eq!(l.iter().filter(|x| matches!(x, Sortie::Fermer { .. })).count(), 1);
    assert_eq!(m.s(0).participants().len(), 1);
    let (_, l) = m.s(1).demander("objets", json!({"x": "a".repeat(5000)}), ms);
    assert!(matches!(&l[..], [Sortie::Reponse(Reponse::Refuse { refus, .. })] if refus.code == "intention.lourde"));
}

#[test]
fn un_invite_ne_parle_pas_comme_un_hote() {
    let mut m = Monde::neuf(3);
    m.prendre(0, 1);
    m.vider();
    let (avant, epoque) = (m.s(0).registre().instantane(), m.s(0).registre().epoque());
    let f = Fait { epoque, seq: 2, ms: 0, par: None, cause: None, module: "objets".into(), quoi: json!({"k": "pris", "n": 5}) };
    let mut etat = avant.clone();
    etat.seq = 50;
    let l = m.s(0).participants()[..2].to_vec();
    let faux = [
        Paquet::Fait(f), Paquet::Etat(Box::new(etat.clone())), Paquet::Participants(l.clone()), Paquet::Adieu, Paquet::Ferme(Refus::nouveau("x", "x")),
        Paquet::Admis { place: 0, participants: l, etat: Box::new(etat) }, Paquet::Controle { epoque, seq: 1, empreinte: Empreinte([0; 32]) },
        Paquet::Releve(json!({"k": "lot", "premier": 1, "dernier": 9})), Paquet::Releve(json!([1, 2])), Paquet::Campagne(json!(1)), Paquet::Attente,
    ];
    for p in faux { m.poser(2, 1, Some(p.clone())); if p != Paquet::Adieu { m.poser(2, 0, Some(p)); } }
    m.avancer(6000);
    assert_eq!(m.s(0).registre().instantane(), avant);
    m.d_accord(&[0, 1, 2]);
    assert!(m.annonces(1, "divergence").is_empty());
}

#[test]
fn un_hote_absurde_ne_fait_pas_tomber_un_invite() {
    let mut m = Monde::neuf(2);
    let e = m.s(0).registre().instantane();
    let l = m.s(0).participants().to_vec();
    let mut loin = e.clone();
    (loin.epoque, loin.seq) = (u64::MAX, u64::MAX);
    let mut autre = e.clone();
    autre.modules.insert("mod:inconnu".into(), EtatModule { version: 1, etat: json!(1) });
    for etat in [loin, autre] {
        let mut m = Monde::neuf(2);
        m.poser(0, 1, Some(Paquet::Etat(Box::new(Instantane { epoque: etat.epoque.max(e.epoque), seq: etat.seq.max(5), ..etat }))));
        m.vider();
        assert_eq!(m.annonces(1, "etat.illisible").len(), 1);
        assert_eq!(m.s(0).participants().len(), 1, "il est parti proprement");
    }
    m.poser(0, 1, Some(Paquet::Participants(vec![l[0].clone()])));
    m.poser(0, 1, Some(Paquet::Releve(json!({"k": "lot", "premier": 1, "dernier": u64::MAX}))));
    m.poser(0, 1, Some(Paquet::Reponse(Reponse::Accepte { id: Id([0; 16]), premier: 1, dernier: 1 })));
    m.vider();
    assert_eq!(m.s(1).participants(), &l[..]);
}

#[test]
fn le_chat_est_signe_par_l_hote_borne_et_cadence() {
    let mut m = Monde::neuf(3);
    let dire = |m: &mut Monde, i: usize, t: &str| { let ms = m.ms; let l = m.s(i).dire(t, false, ms); m.faire(i, l); m.vider(); };
    dire(&mut m, 1, "  salut\nvous ");
    for i in 0..3 { assert_eq!(m.messages(i), [(1, false, "salut vous")], "{i}"); }
    m.poser(2, 0, Some(Paquet::Message { de: Some(jid(1)), groupe: true, texte: "c'est moi".into() }));
    m.poser(2, 0, Some(Paquet::Message { de: None, groupe: false, texte: "a".repeat(241) }));
    m.vider();
    assert_eq!(m.messages(1)[1], (2, true, "c'est moi"), "le vrai auteur");
    assert_eq!(m.messages(0).len(), 2, "trop long : rien");
    dire(&mut m, 1, &"é".repeat(241));
    assert_eq!(m.annonces(1, "chat.long").len(), 1);
    for _ in 0..9 { dire(&mut m, 0, "encore"); }
    assert_eq!((m.messages(1).len(), m.annonces(0, "chat.vite").len()), (7, 4));
    for _ in 0..50 { m.poser(2, 0, Some(Paquet::Message { de: None, groupe: false, texte: "spam".into() })); }
    m.vider();
    assert_eq!(m.messages(1).iter().filter(|x| x.2 == "spam").count(), 4, "un jeton deja pris");
    m.couper(0, 1);
    dire(&mut m, 1, "allo");
    assert_eq!(m.annonces(1, "chat.coupe").len(), 1);
}
