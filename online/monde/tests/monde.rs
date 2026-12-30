// SPDX-License-Identifier: GPL-3.0-or-later
use hnh_contrat::{Contexte, Id, Intention, JoueurId, Participant, Registre, Reponse, Role, ecrire_ligne};
use hnh_monde::{Cle, ModuleMonde, OBJETS_MAX, PART_MAX, PORTES_MAX, RegleRecherche, UNIQUES_MAX};
use serde_json::{Value, json};

const HOTE: JoueurId = JoueurId([1; 32]);
const AMI: JoueurId = JoueurId([2; 32]);

struct Partie {
    r: Registre,
    gens: Vec<Participant>,
    n: u32,
}

impl Partie {
    fn neuve() -> Self {
        let gens = [(HOTE, 0, Role::Proprietaire), (AMI, 1, Role::Membre)]
            .map(|(id, place, role)| Participant { id, place, nom: "x".into(), role, present: true });
        Self { r: Registre::nouveau(vec![Box::new(ModuleMonde::nouveau(HOTE, RegleRecherche::ParJoueur))]), gens: gens.into(), n: 0 }
    }

    /// Le nombre de faits, ou le code du refus.
    fn demander(&mut self, de: JoueurId, quoi: Value) -> Result<usize, String> {
        self.n += 1;
        let mut id = [0; 16];
        id[..4].copy_from_slice(&self.n.to_le_bytes());
        let ctx = Contexte { maintenant_ms: 1000, participants: &self.gens, hote: self.gens[0].id };
        match self.r.proposer(&ctx, &de, Intention { id: Id(id), module: "monde".into(), quoi }) {
            (Reponse::Refuse { refus, .. }, _) => Err(refus.code),
            (_, f) => Ok(f.len()),
        }
    }

    fn battre(&mut self, ms: u64) -> Vec<Value> {
        let ctx = Contexte { maintenant_ms: ms, participants: &self.gens, hote: self.gens[0].id };
        self.r.battre(&ctx).unwrap().into_iter().map(|f| f.quoi).collect()
    }

    fn etat(&self) -> Value {
        self.r.module("monde").unwrap().instantane()
    }
}

fn q(k: &str, x: i32) -> Value {
    json!({"k": k, "modele": 7, "x": x, "y": 0, "z": 0})
}

fn porte(x: i32, etat: &str) -> Value {
    let mut v = q("porte", x);
    v["etat"] = etat.into();
    v
}

#[test]
fn la_meme_porte_poussee_a_deux_ne_change_qu_une_fois() {
    let mut p = Partie::neuve();
    assert_eq!(p.demander(HOTE, porte(3, "ouverte")), Ok(1));
    assert_eq!(p.demander(AMI, porte(3, "ouverte")), Ok(0));
    assert_eq!(p.r.seq(), 1);
    assert_eq!(Cle::de(7, [0.76, 0.0, 0.0]).unwrap().x, 3);
}

#[test]
fn une_porte_verrouillee_ne_s_ouvre_que_par_l_hote() {
    let mut p = Partie::neuve();
    assert_eq!(p.demander(AMI, porte(1, "verrouillee")), Err("porte.verrouillee".into()));
    assert_eq!(p.demander(HOTE, porte(1, "verrouillee")), Ok(1));
    assert_eq!(p.demander(AMI, porte(1, "ouverte")), Err("porte.verrouillee".into()));
    assert_eq!(p.demander(HOTE, porte(1, "ouverte")), Ok(1));
}

#[test]
fn un_objet_pris_a_deux_n_a_qu_un_preneur() {
    let mut p = Partie::neuve();
    assert_eq!(p.demander(AMI, q("prendre", 1)), Ok(1));
    assert_eq!(p.demander(HOTE, q("prendre", 1)), Err("objet.pris".into()));
    assert_eq!(p.demander(HOTE, q("casser", 1)), Err("objet.pris".into()));
    assert!(p.battre(10_000_000).is_empty(), "un objet unique ne revient pas");
}

#[test]
fn un_objet_revient_apres_le_delai_de_l_hote() {
    let mut p = Partie::neuve();
    let delai = json!({"k": "delai", "modele": 7, "secondes": 30});
    assert_eq!(p.demander(AMI, delai.clone()), Err("monde.droit".into()));
    assert_eq!(p.demander(HOTE, delai), Ok(1));
    assert_eq!(p.demander(AMI, q("prendre", 1)), Ok(1));
    assert!(p.battre(1000).is_empty());
    assert!(p.battre(30_999).is_empty());
    assert_eq!(p.battre(31_000).len(), 1);
    assert_eq!(p.demander(AMI, q("prendre", 1)), Ok(1));
}

#[test]
fn recherche_heure_et_meteo_selon_les_droits() {
    let mut p = Partie::neuve();
    let r = json!({"k": "recherche", "cible": 1, "niveau": 3});
    assert_eq!(p.demander(AMI, r.clone()), Err("monde.droit".into()));
    assert_eq!(p.demander(HOTE, r), Ok(1));
    assert_eq!(p.demander(AMI, json!({"k": "heure", "minutes": 600})), Err("monde.droit".into()));
    p.gens[1].role = Role::Gestionnaire;
    assert_eq!(p.demander(AMI, json!({"k": "heure", "minutes": 600})), Ok(1));
    assert_eq!(p.demander(AMI, json!({"k": "meteo", "type": 4})), Ok(1));
    p.gens.pop();
    assert_eq!(p.battre(2000), vec![json!({"k": "recherche", "cible": 1, "niveau": 0})]);
}

#[test]
fn les_demandes_fausses_sont_refusees() {
    let mut p = Partie::neuve();
    for faux in [json!(null), json!({"k": "rien"}), q("porte", 1), porte(80_001, "ouverte"), porte(1, "entrouverte"),
        json!({"k": "prendre", "modele": -1, "x": 0, "y": 0, "z": 0}), json!({"k": "heure", "minutes": 1440}),
        json!({"k": "recherche", "cible": 0, "niveau": 6})] {
        assert_eq!(p.demander(HOTE, faux), Err("monde.faux".into()));
    }
    assert_eq!(p.r.seq(), 0);
    assert!(Cle::de(1, [f32::NAN, 0.0, 0.0]).is_none());
}

#[test]
fn l_etat_se_restaure_pareil_et_se_dit_en_lignes() {
    let mut p = Partie::neuve();
    p.demander(HOTE, porte(1, "verrouillee")).unwrap();
    p.demander(AMI, q("casser", 2)).unwrap();
    p.demander(HOTE, json!({"k": "delai", "modele": 9, "secondes": 5})).unwrap();
    p.demander(HOTE, json!({"k": "recherche", "cible": 0, "niveau": 2})).unwrap();
    p.demander(HOTE, json!({"k": "meteo", "type": 3})).unwrap();
    let mut b = Partie::neuve();
    b.r.restaurer(&p.r.instantane()).unwrap();
    assert_eq!(b.etat(), p.etat());
    assert_eq!(b.r.empreinte(), p.r.empreinte());
    // Porte, objet, recherche, meteo : les memes faits qu'au moment ou ils sont arrives.
    let faits = b.r.montrer();
    assert_eq!(faits.len(), 4);
    assert_eq!(faits[0].1, porte(1, "verrouillee"));
    assert_eq!(faits[1].1, json!({"k": "pris", "modele": 7, "x": 2, "y": 0, "z": 0, "casse": true, "secondes": 0, "place": 1}));
    faits.iter().for_each(|(m, f)| {
        ecrire_ligne(m, f).unwrap();
    });
}

#[test]
fn un_etat_abime_ne_change_rien() {
    let mut p = Partie::neuve();
    p.demander(HOTE, porte(1, "ouverte")).unwrap();
    let bon = p.etat();
    let l = bon["portes"][0].clone();
    let mut double = bon.clone();
    double["portes"] = vec![l.clone(); 2].into();
    let mut lourd = bon.clone();
    lourd["portes"] = vec![l; PORTES_MAX + 1].into();
    let mut niveau = bon.clone();
    niveau["recherche"] = json!([[0, 9]]);
    for mauvais in [double, lourd, niveau, json!({}), json!([1])] {
        let mut i = p.r.instantane();
        i.modules.get_mut("monde").unwrap().etat = mauvais;
        assert_eq!(p.r.restaurer(&i).unwrap_err().code, "monde.abime");
        assert_eq!(p.etat(), bon);
    }
}

#[test]
fn plein_on_oublie_le_plus_vieux_qui_ne_compte_pas() {
    let mut p = Partie::neuve();
    p.demander(HOTE, porte(-1, "ouverte")).unwrap();
    p.demander(HOTE, porte(-2, "fermee")).unwrap();
    for x in 0..PORTES_MAX as i32 - 1 {
        p.demander(HOTE, porte(x, "ouverte")).unwrap();
    }
    let e = p.etat();
    let xs: Vec<i64> = e["portes"].as_array().unwrap().iter().map(|l| l[1].as_i64().unwrap()).collect();
    assert_eq!(xs.len(), PORTES_MAX);
    assert!(!xs.contains(&-2) && xs.contains(&-1));
}

#[test]
fn un_joueur_ne_remplit_pas_le_monde_des_autres() {
    let mut p = Partie::neuve();
    p.demander(HOTE, q("prendre", -1)).unwrap();
    for x in 0..OBJETS_MAX as i32 + 500 {
        assert!(p.demander(AMI, q("prendre", x)).is_ok(), "le {x}e objet invente");
    }
    assert_eq!(p.demander(HOTE, q("prendre", -2)), Ok(1), "les autres ramassent toujours");
    for x in [-1, -2] {
        assert_eq!(p.demander(AMI, q("prendre", x)), Err("objet.pris".into()), "rien de ce qu'ils ont pris n'est oublie");
    }
    assert_eq!(p.demander(HOTE, q("prendre", OBJETS_MAX as i32 + 499)), Err("objet.pris".into()));
    assert_eq!(p.demander(HOTE, q("prendre", 0)), Ok(1), "ses plus vieux sont revenus");
}

#[test]
fn un_inconnu_se_promene_sans_toucher_et_un_invite_joue() {
    let mut p = Partie::neuve();
    let gestes = [q("prendre", 1), q("casser", 2), porte(3, "ouverte")];
    p.gens[1].role = Role::Inconnu;
    for g in &gestes {
        assert_eq!(p.demander(AMI, g.clone()), Err("role.aucun".into()), "{g}");
    }
    p.gens[1].role = Role::Invite;
    for g in gestes {
        assert_eq!(p.demander(AMI, g), Ok(1));
    }
    // L'hote d'une partie libre garde la main, quel que soit son role.
    p.gens[0].role = Role::Inconnu;
    assert_eq!(p.demander(HOTE, porte(4, "verrouillee")), Ok(1));
}

#[test]
fn l_hote_dit_ce_qui_est_unique_et_peut_tout_remettre() {
    let mut p = Partie::neuve();
    let unique = |x: i32, oui: bool| {
        let mut v = q("unique", x);
        v["oui"] = oui.into();
        v
    };
    assert_eq!(p.demander(AMI, unique(-1, true)), Err("monde.droit".into()));
    assert_eq!((p.demander(HOTE, unique(-1, true)), p.demander(HOTE, unique(-1, true))), (Ok(1), Ok(0)));
    p.demander(AMI, q("prendre", -1)).unwrap();
    for x in 0..OBJETS_MAX as i32 {
        p.demander(AMI, q("prendre", x)).unwrap();
    }
    assert_eq!(p.demander(HOTE, q("prendre", -1)), Err("objet.pris".into()), "un unique ne revient jamais tout seul");
    assert_eq!(p.etat()["objets"].as_array().unwrap().len(), PART_MAX + 1);
    assert_eq!(p.demander(AMI, q("prendre", -3)), Ok(2), "le plus vieux des siens revient chez tous, dans le meme lot");
    // Plein de monde : le plus vieux de tous revient, jamais un unique, et l'etat se relit pareil.
    for place in 2..12 {
        p.gens[1].place = place;
        for x in 0..PART_MAX as i32 {
            p.demander(AMI, q("prendre", 5_000 * i32::from(place) + x)).unwrap();
        }
    }
    assert_eq!(p.etat()["objets"].as_array().unwrap().len(), OBJETS_MAX);
    assert_eq!(p.demander(HOTE, q("prendre", -1)), Err("objet.pris".into()));
    let mut b = Partie::neuve();
    b.r.restaurer(&p.r.instantane()).unwrap();
    assert_eq!((b.etat(), b.r.empreinte()), (p.etat(), p.r.empreinte()));
    for x in 1..UNIQUES_MAX as i32 {
        assert_eq!(p.demander(HOTE, unique(x, true)), Ok(1));
    }
    assert_eq!(p.demander(HOTE, unique(-9, true)), Err("monde.plein".into()));
    assert_eq!((p.demander(HOTE, unique(5, false)), p.demander(HOTE, unique(-9, true))), (Ok(1), Ok(1)));
    // La remise a zero : a l'hote seul, et une fois suffit.
    let vider = json!({"k": "vider"});
    assert_eq!(p.demander(AMI, vider.clone()), Err("monde.droit".into()));
    assert_eq!((p.demander(HOTE, vider.clone()), p.demander(HOTE, vider)), (Ok(1), Ok(0)));
    assert_eq!(p.demander(AMI, q("prendre", -1)), Ok(1));
    // Une vieille sauvegarde ne dit rien des uniques : elle se relit.
    let mut vieux = p.r.instantane();
    vieux.modules.get_mut("monde").unwrap().etat.as_object_mut().unwrap().remove("uniques");
    b.r.restaurer(&vieux).unwrap();
}
