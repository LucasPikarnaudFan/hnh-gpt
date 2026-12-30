// SPDX-License-Identifier: GPL-3.0-or-later
//! La suite de l'hote, releve automatique allumee sauf mention contraire. A chaque fait juge, `Monde` verifie que personne d'autre n'a juge dans
//! cette epoque, ni dans une plus neuve : « jamais deux hotes » est donc controle dans tous les essais, a chaque message.
mod commun;
use commun::*;
use hnh_contrat::*;
use hnh_session::Sortie;
use serde_json::json;
use std::io::Write;

impl Monde {
    /// Les liaisons reviennent, le temps passe : tous d'accord, avec un seul hote.
    fn guerir(&mut self, duree: u64) -> usize {
        self.panne = None;
        self.tout_relier();
        self.avancer(duree);
        let (v, h) = (self.vivants(), self.hotes());
        assert_eq!(h.len(), 1, "un seul hote : {h:?}");
        self.d_accord(&v);
        h[0]
    }
}

#[test]
fn l_hote_passe_la_main_puis_s_en_va() {
    for n in 2..=4 {
        let mut m = Monde::releve(n);
        m.prendre(n - 1, 1);
        m.avancer(2000);
        m.ceder(0, None);
        m.avancer(1500);
        let tous: Vec<_> = (0..n).collect();
        assert_eq!(m.hotes(), [1], "la plus petite place des membres");
        m.d_accord(&tous);
        assert!(m.dit(1, "releve.prise") && m.dit(0, "releve.faite") && m.enregistre(0, "Passage de relais") == 1);
        let id = m.prendre(0, 2);
        m.avancer(500);
        assert!(m.acceptee(0, id), "l'ancien hote joue comme les autres");
        m.quitter(0);
        m.avancer(3000);
        m.d_accord(&tous[1..]);
        assert_eq!((m.s(1).participants().len(), m.objets(1).len()), (n - 1, 2));
        let id = m.prendre(n - 1, 3);
        m.avancer(3000);
        assert!(m.acceptee(n - 1, id));
        for i in 0..n { assert!(!m.dit(i, "releve.perte") && !m.dit(i, "pause"), "{i}"); }
    }
}

#[test]
fn le_successeur_choisi_peut_dire_non_ou_ne_rien_dire() {
    let mut m = Monde::releve(3);
    m.accepter = None;
    m.ceder(0, Some(2));
    m.avancer(500);
    assert_eq!((m.demandes(2), m.demandes(1)), (1, 0));
    let (ms, id) = (m.ms, m.prendre(1, 1));
    let l = m.s(2).repondre_a(jid(0), false, Role::Membre, ms);
    m.faire(2, l);
    m.avancer(500);
    assert!(m.dit(0, "releve.gardee") && m.acceptee(1, id));
    m.ceder(0, Some(2));
    m.avancer(31_000);
    assert_eq!((m.annonces(0, "releve.gardee").len(), m.hotes()), (2, vec![0]));
    // Un oui trop tardif n'y change rien.
    let ms = m.ms;
    let l = m.s(2).repondre_a(jid(0), true, Role::Membre, ms);
    m.faire(2, l);
    m.avancer(1000);
    assert_eq!(m.hotes(), [0]);
    m.d_accord(&[0, 1, 2]);
}

#[test]
fn seul_un_membre_avec_les_memes_mods_prend_la_suite() {
    let mut m = Monde::avec(2, Role::Invite);
    m.ceder(0, Some(1));
    m.ceder(0, None);
    assert!(m.annonces(0, "releve.non")[0].contains("membre") && m.dit(0, "releve.personne"));
    let ms = m.ms;
    let l = m.s(0).repondre_a(jid(1), true, Role::Membre, ms);
    m.faire(0, l);
    m.avancer(200);
    m.ceder(0, Some(1));
    m.avancer(1000);
    assert_eq!(m.hotes(), [1], "devenu membre, il peut");

    let mut m = Monde::seul();
    m.accepter = Some(Role::Membre);
    m.arriver_chez(1, 0, Entree { mods: entree(1).mods.into_iter().filter(|x| x.id != "hnh.trafic").collect(), ..entree(1) }, false);
    m.avancer(1000);
    assert_eq!(m.s(1).participants().len(), 2, "il joue sans le mod de l'hote");
    m.ceder(0, Some(1));
    assert!(m.annonces(0, "releve.non")[0].contains("Trafic"), "{:?}", m.annonces(0, "releve.non"));
    m.tuer(0);
    m.avancer(40_000);
    assert!(m.hotes().is_empty() && m.annonces(1, "hote.absent")[0].contains("Trafic"));
}

/// Un depart annonce, casse a chaque message possible, de cinq facons ; pendant ce temps, un joueur demande une recompense.
#[test]
fn un_depart_casse_a_chaque_message_ne_double_et_ne_perd_rien() {
    let mut essais = 0;
    for n in 2..=4 {
        for panne in [Panne::Liaison, Panne::Isoler(0), Panne::Isoler(1), Panne::Tuer(0), Panne::Tuer(1)] {
            for attente in [2000, 25_000] {
                for k in 1.. {
                    let mut m = Monde::releve(n);
                    m.prendre(1, 1);
                    m.avancer(300);
                    (m.livres, m.panne) = (0, Some((k, panne)));
                    let demandeur = n - 1;
                    let id = m.prendre(demandeur, 7);
                    m.ceder(0, Some(1));
                    m.avancer(1200);
                    let fini = m.panne.is_some();
                    m.avancer(attente);
                    essais += 1;
                    let quoi = format!("n={n} {panne:?} attente={attente} message {k}");
                    if n == 2 && matches!(panne, Panne::Tuer(_)) {
                        // Le survivant est l'hote, ou bien il attend et le dit : a lui de choisir.
                        m.panne = None;
                        m.avancer(20_000);
                        let v = m.vivants()[0];
                        if !fini && m.hotes().is_empty() {
                            assert!(m.dit(v, "hote.absent"), "{quoi}");
                            m.a_part = true;
                            m.ceder(v, Some(v));
                            m.avancer(500);
                        }
                        if !fini { assert_eq!(m.hotes(), [v], "{quoi}"); }
                    } else {
                        m.guerir(40_000);
                    }
                    if m.joueurs[demandeur].is_some() {
                        assert_eq!(m.reponses(demandeur, id).len(), 1, "une reponse, une seule : {quoi}");
                        assert!(m.acceptee(demandeur, id) && m.objets(demandeur).contains(&7), "{quoi}");
                    }
                    let v = m.vivants();
                    for i in v {
                        m.compte_juste(i);
                        assert!(m.objets(i).contains(&1) || m.dit(i, "releve.perte"), "perdu sans le dire : {quoi}");
                    }
                    if fini { break; }
                }
            }
        }
    }
    assert!(essais > 500, "{essais}");
}

/// L'hote meurt pendant une recompense, a chaque message possible.
#[test]
fn un_hote_mort_pendant_une_recompense() {
    for n in 3..=4 {
        for panne in [Panne::Tuer(0), Panne::Isoler(0)] {
            for k in 1.. {
                let mut m = Monde::releve(n);
                (m.livres, m.panne) = (0, Some((k, panne)));
                let id = m.prendre(2, 7);
                m.avancer(1200);
                let fini = m.panne.is_some();
                m.avancer(12_000);
                let h = m.guerir(40_000);
                assert_eq!(m.reponses(2, id).len(), 1, "n={n} {panne:?} message {k}");
                assert!(m.objets(h).contains(&7), "n={n} {panne:?} message {k}");
                if fini { break; }
            }
        }
    }
}

#[test]
fn un_hote_mort_est_remplace_par_celui_qui_a_le_plus_de_faits() {
    for n in 3..=4 {
        let mut m = Monde::releve(n);
        // Le dernier fait n'arrive qu'au joueur 2.
        for i in (1..n).filter(|i| *i != 2) { m.couper(0, i); }
        let vu = m.prendre(2, 5);
        m.vider();
        m.tuer(0);
        assert!(m.acceptee(2, vu));
        m.avancer(9000);
        assert!(m.hotes().is_empty(), "on laisse a l'hote le temps de revenir");
        let id = m.prendre(1, 6);
        m.avancer(1000);
        assert!(m.reponses(1, id).is_empty(), "rien ne se juge pendant l'attente");
        m.avancer(4000);
        assert_eq!(m.hotes(), [2]);
        assert!(m.acceptee(1, id), "la demande gardee est jugee par le neuf");
        m.avancer(20_000);
        let v = m.vivants();
        m.d_accord(&v);
        assert_eq!((m.objets(1).len(), m.s(1).participants().len()), (2, n - 1), "la place du disparu est rendue");
        for i in v { assert!(!m.dit(i, "releve.perte")); }
    }
}

#[test]
fn a_deux_personne_ne_prend_la_suite_tout_seul() {
    let mut m = Monde::releve(2);
    m.prendre(1, 1);
    m.avancer(1000);
    m.couper(0, 1);
    let id = m.prendre(1, 2);
    m.avancer(10_000);
    m.prendre(0, 3);
    m.avancer(170_000);
    assert_eq!(m.hotes(), [0], "trois minutes seul : il attend toujours");
    assert_eq!((m.annonces(1, "hote.perdu").len(), m.annonces(1, "hote.absent").len(), m.enregistre(1, "Hôte perdu")), (1, 1, 1));
    assert!(!m.dit(0, "pause"), "l'hote, lui, a continue");
    m.relier(0, 1);
    m.avancer(1000);
    m.d_accord(&[0, 1]);
    assert!(m.acceptee(1, id) && m.objets(1).len() == 3);
}

#[test]
fn a_deux_l_invite_peut_choisir_une_version_a_part() {
    let mut m = Monde::releve(2);
    m.prendre(1, 1);
    m.avancer(500);
    m.couper(0, 1);
    m.avancer(3000);
    m.ceder(1, Some(1));
    assert!(m.dit(1, "releve.trop_tot"));
    m.avancer(10_000);
    m.a_part = true;
    m.ceder(1, Some(1));
    m.prendre(1, 2);
    m.prendre(0, 3);
    m.avancer(2000);
    assert_eq!((m.hotes(), m.enregistre(1, "Reprise à part")), (vec![0, 1], 1));
    assert_ne!(m.s(0).registre().epoque(), m.s(1).registre().epoque(), "deux versions ne se confondent jamais");
    m.relier(0, 1);
    m.avancer(20_000);
    assert_eq!(m.hotes(), [0, 1], "rien ne se melange tout seul");
    assert!(m.dit(0, "releve.versions") && m.dit(1, "releve.versions"));
    assert_eq!((m.objets(0).len(), m.objets(1).len()), (2, 2));
}

#[test]
fn l_ancien_hote_qui_revient_devient_invite() {
    for n in 3..=4 {
        let mut m = Monde::releve(n);
        m.prendre(1, 1);
        m.avancer(1000);
        m.isoler(0);
        m.avancer(7000);
        assert!(m.dit(0, "pause"));
        let id = m.prendre(0, 9);
        m.avancer(8000);
        assert!(m.reponses(0, id).is_empty(), "sans les autres, il ne juge plus");
        let h: Vec<_> = m.hotes().into_iter().filter(|i| *i != 0).collect();
        assert_eq!(h, [1]);
        m.prendre(2, 4);
        m.avancer(1000);
        assert_eq!(m.guerir(5000), 1);
        assert!(m.enregistre(0, "Version de l'ancien hôte") == 1 && m.dit(0, "releve.faite"));
        assert!(m.acceptee(0, id), "sa demande est jugee par le neuf");
        assert_eq!(m.objets(0).len(), 3);
    }
}

#[test]
fn coupes_en_deux_un_seul_cote_continue() {
    // L'hote et un ami d'un cote, deux de l'autre : la moitie suffit a l'hote, pas aux autres.
    let mut m = Monde::releve(4);
    for a in [0, 1] { for b in [2, 3] { m.couper(a, b); } }
    m.avancer(40_000);
    m.prendre(1, 1);
    m.avancer(500);
    assert_eq!((m.hotes(), m.objets(0).len()), (vec![0], 1));
    assert_eq!(m.guerir(5000), 0);
    // L'hote seul, trois de l'autre cote.
    let mut m = Monde::releve(4);
    m.isoler(0);
    m.avancer(20_000);
    assert_eq!(m.guerir(5000), 1);
    // Trois joueurs, chacun seul : personne ne juge ; au bout d'une minute l'hote continue seul, et tous reviennent chez lui.
    let mut m = Monde::releve(3);
    for i in 0..3 { m.isoler(i); }
    m.avancer(20_000);
    let seq = m.s(0).registre().seq();
    m.avancer(30_000);
    assert_eq!((m.s(0).registre().seq(), m.hotes()), (seq, vec![0]));
    m.avancer(40_000);
    assert!(m.s(0).registre().seq() > seq && m.hotes() == [0]);
    assert_eq!(m.guerir(15_000), 0);
}

#[test]
fn un_hote_qui_quitte_est_remplace_tout_de_suite() {
    for n in 2..=4 {
        let mut m = Monde::releve(n);
        m.quitter(0);
        let id = m.prendre(1, 1);
        m.avancer(4000);
        m.tuer(0);
        let v = m.vivants();
        assert_eq!(m.hotes(), [1], "n={n}");
        m.d_accord(&v);
        assert!(m.acceptee(1, id) && m.dit(n - 1, "hote.parti") && m.s(1).participants().len() == n - 1);
    }
}

#[test]
fn un_exclu_le_reste_et_un_nouveau_trouve_le_nouvel_hote() {
    let mut m = Monde::releve(3);
    let ms = m.ms;
    let l = m.s(0).exclure(jid(2), "essai", ms);
    m.faire(0, l);
    m.avancer(200);
    m.ceder(0, None);
    m.avancer(1000);
    assert_eq!(m.hotes(), [1]);
    m.tuer(2);
    m.vu[2].clear();
    m.arriver_chez(2, 1, entree(2), false);
    m.avancer(1000);
    assert!(m.dit(2, "exclu"));
    // Celui-ci frappe encore chez l'ancien hote : on lui dit ou aller.
    m.arriver(3, false);
    m.avancer(1000);
    assert_eq!(m.s(3).hote(), jid(1));
    m.d_accord(&[0, 1, 3]);
}

#[test]
fn un_revenant_trouve_un_hote_qu_il_n_a_jamais_vu() {
    let mut m = Monde::releve(2);
    m.isoler(1);
    m.avancer(16_000);
    // Le 2 arrive pendant que le 1 est loin, et recoit la main.
    m.arriver(2, false);
    m.couper(1, 2);
    m.couper(0, 1);
    m.avancer(1000);
    m.ceder(0, Some(2));
    m.avancer(1000);
    assert_eq!(m.hotes(), [2]);
    assert_eq!(m.guerir(3000), 2);
}

#[test]
fn un_exclu_ne_peut_pas_se_dire_l_hote() {
    let mut m = Monde::releve(3);
    let ms = m.ms;
    let l = m.s(0).exclure(jid(2), "essai", ms);
    m.faire(0, l);
    m.avancer(500);
    m.tuer(0);
    m.tuer(2);
    m.avancer(500);
    // Il revient avec un client modifie, et se dit l'hote d'une epoque plus neuve.
    m.accepter = None;
    m.arriver(2, false);
    let ici = json!({"k": "ici", "session": fiche(4).session, "epoque": 9u64 << 32, "hote": jid(2)});
    m.poser(2, 1, Some(Paquet::Releve(ici)));
    m.avancer(20_000);
    assert_eq!(m.s(1).hote(), jid(0), "il attend son hote, pas l'exclu");
}

#[test]
fn a_la_porte_d_un_hote_qui_meurt_on_suit_les_autres() {
    let mut m = Monde::releve(4);
    m.isoler(3);
    m.avancer(16_000);
    // Le 3 a perdu sa place ; il refrappe, personne ne repond, et l'hote meurt.
    m.accepter = None;
    m.tout_relier();
    m.avancer(1000);
    assert_eq!(m.annonces(3, "entree.attente").len(), 2);
    m.tuer(0);
    m.accepter = Some(Role::Membre);
    assert_eq!(m.guerir(20_000), 1);
}

#[test]
fn a_la_porte_d_un_hote_qui_s_en_va_on_suit_les_autres() {
    let mut m = Monde::releve(4);
    m.isoler(3);
    m.avancer(16_000);
    m.accepter = None;
    m.relier(0, 3);
    m.avancer(1000);
    assert!(m.dit(3, "entree.attente"));
    m.quitter(0);
    m.accepter = Some(Role::Membre);
    m.avancer(200);
    m.tuer(0);
    assert_eq!(m.guerir(20_000), 1);
}

#[test]
fn attendre_longtemps_a_la_porte_ne_fait_pas_mettre_dehors() {
    let mut m = Monde::releve(3);
    m.isoler(0);
    m.avancer(27_000);
    // Le 1 est l'hote et vient de rendre la place du 0 ; il perd aussi le 2, donc sa partie est en pause quand le 0 revient.
    assert_eq!(m.hotes(), [0, 1]);
    m.isoler(1);
    m.avancer(8000);
    m.relier(0, 1);
    m.relier(0, 2);
    m.avancer(120_000);
    assert!(!m.dit(0, "messages.trop"));
    assert_eq!(m.guerir(5000), 1);
}

/// La place du 1 expire. Le 2 et le 3 recoivent la liste sans lui, puis sont coupes avant de savoir qu'il rentre : chaque camp a la moitie d'une
/// des deux listes, un seul doit continuer.
#[test]
fn deux_listes_en_route_ne_font_pas_deux_hotes() {
    let mut m = Monde::releve(4);
    m.isoler(1);
    m.latence = 100;
    while m.s(0).participants().len() == 4 { m.avancer(100); }
    m.relier(0, 1);
    m.avancer(100);
    assert_eq!((m.s(0).participants().len(), m.s(2).participants().len(), m.s(3).participants().len()), (4, 3, 3));
    m.couper(0, 2);
    m.couper(0, 3);
    m.avancer(40_000);
    assert!(m.dit(0, "pause") && m.hotes() == [0, 2]);
    assert_eq!(m.guerir(20_000), 2);
}

#[test]
fn l_hote_en_pause_laisse_rentrer_celui_qui_lui_manque() {
    let mut m = Monde::releve(3);
    m.isoler(1);
    m.latence = 100;
    while m.s(0).participants().len() == 3 { m.avancer(100); }
    // Le 2 meurt sans avoir dit qu'il a la liste sans le 1.
    m.tuer(2);
    m.latence = 0;
    m.avancer(10_000);
    assert!(m.dit(0, "pause"));
    assert_eq!(m.guerir(20_000), 0);
    let id = m.prendre(1, 1);
    m.avancer(500);
    assert!(m.acceptee(1, id));
}

#[test]
fn un_jeu_relance_ne_rend_pas_la_main_a_l_ancien_hote() {
    let mut m = Monde::releve(4);
    m.isoler(0);
    m.avancer(15_000);
    assert_eq!(m.hotes(), [0, 1]);
    // Le 3 a donne sa voix au 1. Son jeu relance ne le sait plus, et ne joint que l'ancien hote : a deux sur quatre, ils ne reprennent rien.
    m.vu[3].clear();
    m.relancer(3, 0);
    m.avancer(20_000);
    assert!(m.dit(3, "entree.faite") && m.dit(3, "pause"));
    assert_eq!(m.guerir(20_000), 1);
}

/// Le 1 prend la suite, puis son jeu se relance et ne joint que l'ancien hote, qui le croit toujours l'hote. Le 2 a tout garde : c'est lui qui
/// continue, rien n'est perdu.
#[test]
fn un_hote_qui_relance_son_jeu_ne_repart_pas_de_vieilles_donnees() {
    let mut m = Monde::releve(3);
    m.isoler(0);
    m.avancer(15_000);
    assert_eq!(m.hotes(), [0, 1]);
    let id = m.prendre(2, 5);
    m.avancer(1000);
    assert!(m.acceptee(2, id));
    m.relancer(1, 0);
    m.avancer(1000);
    m.relier(0, 2);
    m.avancer(1000);
    assert_eq!(m.guerir(30_000), 2);
    assert!(m.objets(1).contains(&5));
}

/// Un membre encore relie a l'hote ment : « je n'entends plus l'hote », « l'hote, c'est moi ». Tant que la moitie suit l'hote, il garde la main,
/// sans une pause.
#[test]
fn un_hote_que_la_moitie_suit_ne_cede_jamais() {
    let mut m = Monde::releve(4);
    let session = fiche(4).session;
    for n in 0..60 {
        let mandat = (m.s(0).registre().epoque() >> 32) + 1 + n % 5;
        let mot = if n % 2 == 0 {
            json!({"k": "perdu", "session": session, "epoque": 0, "seq": 0, "rev": 0, "vus": 0, "apte": true, "mandat": mandat, "pour": jid(3)})
        } else {
            json!({"k": "ici", "session": session, "epoque": (mandat << 32) | 1, "hote": jid(3)})
        };
        m.poser(3, 0, Some(Paquet::Releve(mot)));
        let id = m.prendre(1, 100 + n);
        m.avancer(500);
        assert!(m.acceptee(1, id) && m.hotes() == [0], "au mot {n} : {}", m.decrire());
    }
    for i in 0..3 { assert!(!m.dit(i, "pause") && !m.dit(i, "hote.perdu"), "{i}"); }
    m.d_accord(&[0, 1, 2]);
}

/// La pause ne dure pas contre l'hote : une minute, un geste, ou faire sortir ceux qui manquent. S'ils ont choisi un autre hote entre-temps, personne
/// ne cede et rien ne se melange.
#[test]
fn l_hote_continue_sans_les_absents() {
    for geste in 0..3 {
        let mut m = Monde::releve(3);
        m.prendre(1, 1);
        m.avancer(1000);
        m.isoler(0);
        m.avancer(8000);
        let id = m.prendre(0, 2);
        m.avancer(500);
        assert!(m.dit(0, "pause") && m.reponses(0, id).is_empty());
        match geste {
            0 => m.avancer(60_000),
            1 => m.ceder(0, Some(0)),
            _ => assert!(m.exclure(0, 1) && m.exclure(0, 2)),
        }
        m.avancer(1000);
        assert!(m.acceptee(0, id) && m.dit(0, "pause.sans_eux"), "geste {geste} : {}", m.decrire());
        m.avancer(15_000);
        assert_eq!(m.hotes(), [0, 1], "geste {geste}");
        m.tout_relier();
        m.avancer(20_000);
        assert_eq!(m.hotes(), [0, 1], "geste {geste} : {}", m.decrire());
        assert!(m.dit(1, "releve.versions") && (geste == 2 || m.dit(0, "releve.versions")), "geste {geste} : {}", m.decrire());
        m.d_accord(&[1, 2]);
        assert_eq!((m.objets(0).len(), m.objets(1).len()), (2, 1));
    }
}

/// Le 2 se tait depuis plus d'une minute, puis se coupe. L'hote l'oublie, mais le 1, dont la liaison se bouche, n'en sait rien : a deux, avec leur
/// ancienne liste, ils se choisissent un hote. Celui d'avant ne continue pas sans le dire.
#[test]
fn oublier_un_absent_ne_cache_pas_deux_versions() {
    let mut deux = 0;
    for t in 0..30 {
        let mut m = Monde::releve(3);
        m.prendre(1, 1);
        m.avancer(1000);
        m.bouches.insert((2, 0));
        m.avancer(70_000);
        m.couper(0, 2);
        m.avancer(t * 1000);
        m.bouches.insert((0, 1));
        m.avancer(40_000);
        let h = m.hotes();
        assert!(h == [0] || m.dit(0, "pause.sans_eux"), "apres {t} s : {}", m.decrire());
        deux += usize::from(h.len() == 2);
    }
    assert!(deux > 0);
}

#[test]
fn au_hasard_jamais_deux_hotes_et_tous_d_accord_a_la_fin() { au_hasard(true); }

/// D'office : personne ne remplace un hote mort ou parti, et la main ne change que s'il la passe.
#[test]
fn au_hasard_aux_reglages_d_office() { au_hasard(false); }

/// Des centaines de parties malmenees au hasard : liaisons coupees, bouchees ou lentes, recompenses, passages de main, et dans chacune un joueur qui
/// meurt, s'en va, est exclu ou relance son jeu. A la fin, tout le monde est d'accord.
fn au_hasard(auto: bool) {
    // `HNH_GRAINES=5000` pour en essayer bien plus, `HNH_GRAINE=808` pour partir de celle-la.
    let lire = |n: &str, d: u64| std::env::var(n).ok().and_then(|n| n.parse().ok()).unwrap_or(d);
    let (premiere, derniere) = (lire("HNH_GRAINE", 1), lire("HNH_GRAINES", 400));
    let (mut sans_hote, mut deux, mut ratees) = (0, 0, vec![]);
    for graine in premiere..=derniere {
        match std::panic::catch_unwind(|| une_partie(graine, auto)) {
            Ok(Fin::Bien) => {}
            Ok(Fin::SansHote) => sans_hote += 1,
            Ok(Fin::DeuxVersions) => deux += 1,
            Err(_) => ratees.push(graine),
        }
        if ratees.len() == 5 { break; }
    }
    let parties = derniere + 1 - premiere;
    // Tout droit sur la sortie : ces nombres se lisent aussi quand tout va bien.
    let _ = writeln!(std::io::stderr(), "releve {auto} : {parties} parties, {sans_hote} sans hote a la fin, {deux} en deux versions, ratees {ratees:?}");
    assert!(ratees.is_empty(), "graines ratees : {ratees:?}");
    assert!(sans_hote <= parties / if auto { 5 } else { 2 } && deux <= parties / 4, "{sans_hote} parties sans hote, {deux} en deux");
}

/// Comment une partie au hasard finit.
enum Fin {
    Bien,
    /// Personne n'a pris la suite, et chacun le sait.
    SansHote,
    DeuxVersions,
}

fn une_partie(graine: u64, auto: bool) -> Fin {
    let mut x = graine.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut hasard = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 33) as usize % n
    };
    let n = 2 + hasard(3);
    let accident = ["meurt", "s'en va", "exclut", "relance"][hasard(4)];
    let mut m = if auto { Monde::releve(n) } else { Monde::a_l_heure(n) };
    let (mut objet, mut demandes, mut fait, mut parti, mut exclu) = (0, vec![], false, None, None);
    for _ in 0..40 {
        let (a, b, quoi) = (hasard(n), hasard(n), hasard(14));
        let nom = ["couper", "couper", "couper", "relier", "relier", "relier", "isoler", "tout relier", "prendre", "prendre", "ceder", "boucher", "accident", "latence"][quoi];
        m.trace += &format!(" {} {nom} {a} {b},", m.ms);
        match quoi {
            0..=2 if a != b => m.couper(a, b),
            3..=5 if a != b => m.relier(a, b),
            6 => m.isoler(a),
            7 => m.tout_relier(),
            8 | 9 if m.joueurs[a].is_some() => {
                objet += 1;
                let id = m.prendre(a, objet);
                demandes.push((a, id, objet));
            }
            10 if m.joueurs[a].is_some() && a != b => m.ceder(a, Some(b)),
            11 if !m.bouches.remove(&(a, b)) && m.relies(a, b) => {
                m.bouches.insert((a, b));
            }
            12 if !fait && a != b && hasard(3) == 0 => {
                fait = true;
                match accident {
                    "meurt" => m.tuer(a),
                    "s'en va" => {
                        m.quitter(a);
                        parti = Some(a);
                    }
                    "relance" => {
                        demandes.retain(|d| d.0 != a);
                        m.relancer(a, b);
                    }
                    _ => {
                        fait = m.hotes().contains(&a) && m.exclure(a, b);
                        exclu = fait.then_some(b);
                    }
                }
                if fait { m.trace += &format!(" (le {a} {accident} {b})"); }
            }
            13 => m.latence = hasard(4) as u64 * 60,
            _ => {}
        }
        let duree = [100, 300, 1000, 4000, 12_000][hasard(5)];
        m.avancer(duree);
        if let Some(a) = parti.take() { m.tuer(a); }
    }
    m.latence = 0;
    m.bouches.clear();
    m.tout_relier();
    m.avancer(150_000);
    // L'exclu est dehors ; ou bien l'hote qui l'avait exclu a disparu avant de le dire aux autres.
    let mut v: Vec<_> = m.vivants().into_iter().filter(|i| Some(*i) != exclu || !m.dit(*i, "exclu")).collect();
    let h: Vec<_> = m.hotes().into_iter().filter(|i| v.contains(i)).collect();
    if h.is_empty() {
        // Ils n'etaient plus que deux dans la partie, dont le disparu : c'est au joueur de choisir, et on le lui a dit.
        // D'office, personne ne remplace l'hote : chacun a su qu'il n'est plus la, sauf un jeu relance, encore a la porte.
        let su = |i: &usize| ["hote.perdu", "hote.parti", "hote.absent"].iter().any(|c| m.dit(*i, c));
        let sus: Vec<_> = v.iter().map(su).collect();
        let attend = if auto && !m.a_part {
            v.iter().any(|i| m.s(*i).participants().len() == 2 && m.dit(*i, "hote.absent"))
        } else {
            v.iter().zip(sus).all(|(i, su)| su || m.s(*i).participants().is_empty())
        };
        assert!(fait && exclu.is_none() && attend, "graine {graine} : personne n'a pris la suite{}", m.decrire());
        return Fin::SansHote;
    }
    if m.a_part {
        // L'hote a continue sans les absents. S'ils en avaient suivi un autre, il y a deux versions : chacun est d'accord avec son hote, ou sait
        // que le sien n'est plus la.
        let mut restent = v.clone();
        for i in &h {
            let camp: Vec<_> = v.iter().copied().filter(|j| m.s(*j).hote() == jid(*i)).collect();
            m.d_accord(&camp);
            restent.retain(|j| !camp.contains(j));
        }
        // Un jeu relance qui frappe chez l'un d'eux n'en sait pas plus.
        restent.retain(|i| !m.s(*i).participants().is_empty());
        for i in &restent { assert!(m.dit(*i, "hote.absent") && m.dit(*i, "releve.versions"), "graine {graine} : le {i} ne sait rien{}", m.decrire()); }
        if h.len() > 1 || h.iter().any(|i| v.iter().any(|j| m.s(*j).hote() != jid(*i))) {
            return Fin::DeuxVersions;
        }
    }
    assert_eq!(h.len(), 1, "graine {graine} : {}", m.decrire());
    // D'office, qui etait coupe pendant que la main passait n'en croit que l'ancien hote. S'il a disparu : on lui dit chez qui demander un code ;
    // et un jeu relance qui frappe chez lui n'en saura pas plus.
    v.retain(|i| auto || m.s(*i).hote() == jid(h[0]) || !(m.dit(*i, "hote.ailleurs") || m.s(*i).participants().is_empty()));
    m.d_accord(&v);
    let h = h[0];
    for (i, id, o) in demandes.into_iter().filter(|d| v.contains(&d.0)).collect::<Vec<_>>() {
        assert_eq!(m.reponses(i, id).len(), 1, "graine {graine} : une reponse pour l'objet {o}{}", m.decrire());
        assert!(m.objets(h).contains(&o) || m.dit(i, "releve.perte"), "graine {graine} : l'objet {o} est perdu sans le dire{}", m.decrire());
    }
    let dehors: Vec<_> = m.vu.iter().flatten().filter_map(|x| if let Sortie::Fermer { vers, refus } = x { Some((vers.0[0], refus.code.clone())) } else { None }).collect();
    assert!(dehors.is_empty() || (fait && matches!(accident, "s'en va" | "exclut")), "graine {graine} : personne n'est mis dehors, {dehors:?}{}", m.decrire());
    Fin::Bien
}
