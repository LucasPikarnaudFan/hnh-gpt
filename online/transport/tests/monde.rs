// SPDX-License-Identifier: GPL-3.0-or-later
//! La foule partagee, sur 127.0.0.1. D'abord trois programmes, un hote et deux invites, par les seules fonctions C du jeu. Puis l'hote qui
//! change, ou qui plante et revient : la foule repart de rien, et ses actions sur les autres ne passent que s'il y a droit.

use hnh_contrat::{Genre, JoueurId, Ordre, PROTOCOLE, Version, lire_ligne};
use hnh_noyau::{EV_MESSAGE, FAMILLE_CAPACITE, FAMILLE_COUP, FAMILLE_HOTE, G_PIETON, G_VEHICULE, Refus, SANS_CIBLE};
use hnh_online::api::*;
use hnh_online::identite::joueur;
use hnh_online::modules::{Assemblage, Permis};
use hnh_online::ordre::{VARIABLE, maintenant};
use hnh_online::reseau::{Partie, Reglages};
use hnh_online::seance::executer;
use hnh_online::*;
use iroh::SecretKey;
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Pose pour les deux autres programmes : ce meme essai, cote invite.
const CODE: &str = "HNH_ESSAI_CODE";
/// Pose pour l'hote que l'essai tue : ou sont sa cle et son code. Et ou il se tient dans le monde.
const DOSSIER: &str = "HNH_ESSAI_DOSSIER";
const LIEU: &str = "HNH_ESSAI_LIEU";
/// Un message ordinaire entre deux jeux, comme une tenue.
const ORDINAIRE: u32 = 0x4854;
const NOMBRE: u16 = 90;

/// L'horloge de ces jeux est celle du PC, la meme dans les trois programmes : l'essai sait ainsi ou chacun est vraiment.
fn horloge() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u32
}

/// Vingt voitures qui tournent, leurs vingt conducteurs, cinquante passants. `centre` : ou est leur maitre, sur l'axe des x.
fn vraie(maitre: u32, centre: f32, numero: u16, temps_ms: u32) -> HnhMonde {
    let n = f64::from(numero);
    let base = HnhMonde { temps_ms, numero, maitre: maitre as u8, modele: u64::from(maitre) * 1000 + u64::from(numero), habit: 7, sante: 1000, cible: SANS_CIBLE, ..HnhMonde::default() };
    if (21..=40).contains(&numero) {
        return HnhMonde { genre: G_PIETON, dans: numero - 20, siege: -1, ..base };
    }
    // Un tour en 62,8 secondes, ou en deux fois moins.
    let (genre, rayon, tours) = if numero <= 20 { (G_VEHICULE, 30.0 + 2.0 * n, 2.0) } else { (G_PIETON, 5.0 + 0.6 * n, 1.0) };
    let (a, v) = (f64::from(temps_ms % 62_832) / 10_000.0 * tours + n, 0.1 * tours * rayon);
    let pos = [centre + (rayon * a.cos()) as f32, (rayon * a.sin()) as f32, 5.0];
    HnhMonde { genre, pos, vitesse: [(-v * a.sin()) as f32, (v * a.cos()) as f32, 0.0], cap: (a.to_degrees() + 90.0).rem_euclid(360.0) as f32, ..base }
}

fn foule(maitre: u32, centre: f32) -> Vec<HnhMonde> {
    let t = horloge();
    (1..=NOMBRE).map(|n| vraie(maitre, centre, n, t)).collect()
}

/// Tout ce qui est lu est vrai : c'est bien la foule de ce maitre, chacun une fois, la voiture avant ceux qu'elle porte. Rend le pire ecart.
fn verifier(lue: &[HnhMonde], maitre: u32, centre: f32) -> f32 {
    let (mut vus, mut pire) = (BTreeSet::new(), 0.0_f32);
    for e in lue {
        let v = vraie(maitre, centre, e.numero, e.temps_ms);
        assert_eq!((e.maitre, e.genre, e.modele, e.habit, e.dans, e.siege, e.sante, e.cible), (v.maitre, v.genre, v.modele, v.habit, v.dans, v.siege, v.sante, v.cible));
        assert!(e.dans == 0 || vus.contains(&e.dans), "la voiture d'abord");
        assert!(vus.insert(e.numero), "chacun une fois");
        let ici = if e.dans == 0 { v } else { vraie(maitre, centre, e.dans, e.temps_ms) };
        pire = pire.max((0..3).map(|k| (e.pos[k] - ici.pos[k]).powi(2)).sum::<f32>().sqrt());
        assert!(horloge().wrapping_sub(e.temps_ms) < 3000, "date a l'horloge du jeu d'ici");
    }
    pire
}

fn message(famille: u32, vers: u32, a: u64) -> HnhEvenement {
    let force = if famille == FAMILLE_COUP { 40.0 } else { 0.0 };
    HnhEvenement { sorte: EV_MESSAGE, vers, numero: famille << 16 | 1, a, force, ..HnhEvenement::default() }
}

fn etat(x: f32) -> HnhEtat {
    HnhEtat { temps_ms: horloge(), drapeaux: 1, pos: [x, 0.0, 5.0], sante: 1000, modele: 7, ..HnhEtat::default() }
}

fn maitre_dans(mot: u32, place: u32) -> u32 {
    mot >> (4 * place) & 15
}

/// Sans code : heberger. Ecrit comme le launcher l'ecrit : `plus` ajoute ce qu'une version ne connait peut-etre pas.
fn ordre_avec(code: Option<&str>, plus: serde_json::Value) -> Option<Ordre> {
    let mut o = json!({
        "v": 1, "faire": if code.is_none() { "creer" } else { "rejoindre" }, "nom": "Essai", "genre": "code", "places": 4,
        "regles": {"combat": "cooperation", "passif_permis": false}, "campagne": null, "code": code, "profil": "Sans mods",
        "exigences": {"jeu": "1", "hnh": "1", "protocole": PROTOCOLE, "api_mods": Version(1, 0, 0), "mods": []},
        "chemin": "ce_pc", "relais": null, "accord": false, "cree_a": maintenant(),
    });
    o.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone());
    Ordre::lire(&o.to_string(), maintenant()).ok()
}
fn ordre(code: Option<&str>) -> Ordre {
    ordre_avec(code, json!({})).unwrap()
}

// ---- trois programmes, par les fonctions C

struct Jeu {
    x: f32,
    recus: Vec<HnhEvenement>,
    lignes: Vec<String>,
    posee: Instant,
}

impl Jeu {
    fn ouvrir(o: &Ordre) -> Self {
        // SAFETY : avant tout autre fil de ce programme. Sans fichier du launcher : une identite d'un soir, rien ne s'ecrit.
        unsafe {
            std::env::set_var("HNH_ONLINE_LOCAL", "1");
            std::env::remove_var(VARIABLE);
        }
        assert_eq!(ouvrir_avec(Some(&serde_json::to_string(o).unwrap()), Permis(|_| true)), 0);
        Self { x: 0.0, recus: Vec::new(), lignes: Vec::new(), posee: Instant::now() }
    }
    /// Une image du jeu : dire ou je suis, decrire ma foule si quelqu'un en depend, lire ce qui arrive.
    fn image(&mut self) {
        let (moi, mot) = (hnh_online_place(), hnh_online_maitres());
        unsafe { hnh_online_envoyer_etat(&etat(self.x)) };
        if hnh_online_phase() != REJOINT && self.posee.elapsed() > Duration::from_millis(120) && (0..4).any(|p| p != moi && maitre_dans(mot, p) == moi) {
            self.posee = Instant::now();
            let f = foule(moi, self.x);
            assert_eq!(unsafe { hnh_online_envoyer_monde(f.as_ptr(), f.len() as u32) }, 0);
        }
        let mut e = HnhEvenement::default();
        while unsafe { hnh_online_evenement(&mut e) } == 1 {
            self.recus.push(e);
        }
        let mut t = vec![0u8; 4097];
        while let n @ 1.. = unsafe { hnh_online_ligne(t.as_mut_ptr().cast(), 4097) } {
            self.lignes.push(String::from_utf8_lossy(&t[..n as usize]).into_owned());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    fn jusqu_a(&mut self, quoi: &str, mut f: impl FnMut(&mut Self) -> bool) {
        let t = Instant::now();
        while !f(self) {
            assert!(t.elapsed() < Duration::from_secs(25), "attendu en vain : {quoi}, phase {}, maitres {:04x}\n{:#?}", hnh_online_phase(), hnh_online_maitres(), self.lignes);
            self.image();
        }
    }
    fn lire() -> Vec<HnhMonde> {
        let mut l = vec![HnhMonde::default(); MONDE_LIRE + 4];
        let n = unsafe { hnh_online_lire_monde(l.as_mut_ptr(), l.len() as u32) };
        assert!((0..=MONDE_LIRE as i32).contains(&n));
        l.truncate(n as usize);
        l
    }
    /// Regarde la foule de ce maitre pendant ce temps, une fois qu'elle est la.
    fn regarder(&mut self, maitre: u32, centre: f32, ms: u64) {
        self.jusqu_a("la foule", |_| Self::lire().len() >= 40);
        let (fin, mut pires, mut nombres) = (Instant::now() + Duration::from_millis(ms), Vec::new(), Vec::new());
        while Instant::now() < fin {
            let l = Self::lire();
            pires.push(verifier(&l, maitre, centre));
            nombres.push(l.len());
            self.image();
        }
        pires.sort_by(f32::total_cmp);
        let (mediane, pire) = (pires[pires.len() / 2], pires[pires.len() * 98 / 100]);
        println!("place {} regarde la foule de {maitre} : {} a {} entites, la plus mal placee a {mediane:.2} m d'ordinaire, {pire:.2} m au pire", hnh_online_place(), nombres.iter().min().unwrap(), nombres.iter().max().unwrap());
        assert!(mediane < 0.5 && pire < 2.0 && *nombres.iter().min().unwrap() >= 40);
    }
    fn a_recu(&self, famille: u32, de: u32, a: u64) -> bool {
        self.recus.iter().any(|e| (e.sorte, e.numero >> 16, e.de, e.a) == (EV_MESSAGE, famille, de, a))
    }
}

fn envoyer(e: &HnhEvenement) -> i32 {
    unsafe { hnh_online_envoyer_evenement(e) }
}

/// Les autres programmes ne survivent pas a cet essai.
struct Invite(Child);
impl Drop for Invite {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

#[test]
fn une_foule_a_trois_programmes() {
    let un = [vraie(0, 0.0, 1, horloge())];
    let mut place = [HnhMonde::default(); 3];
    let poser = |l: *const HnhMonde, n| unsafe { hnh_online_envoyer_monde(l, n) };
    assert_eq!((hnh_online_maitres(), poser(un.as_ptr(), 1), unsafe { hnh_online_lire_monde(place.as_mut_ptr(), 3) }), (0xFFFF, -1, 0), "rien n'est ouvert");
    let mut h = Jeu::ouvrir(&ordre(None));
    h.jusqu_a("le code", |j| j.lignes.iter().any(|l| l.starts_with("invitation\tprete")));
    let code = h.lignes.iter().find_map(|l| lire_ligne(l).ok().and_then(|l| l.1["code"].as_str().map(str::to_owned))).unwrap();
    // Une taille ou une valeur fausse : rien n'est lu, rien n'est pris.
    let nan = [HnhMonde { cap: f32::NAN, ..un[0] }];
    assert_eq!([poser(un.as_ptr(), 1), poser(std::ptr::null(), 0), poser(std::ptr::null(), 1), poser(un.as_ptr(), MONDE_MAX as u32 + 1), poser(un.as_ptr(), u32::MAX), poser(nan.as_ptr(), 1)], [0, 0, -2, -2, -2, -2]);
    assert_eq!(unsafe { hnh_online_lire_monde(std::ptr::null_mut(), 9) }, 0);

    let invite = || Invite(Command::new(std::env::current_exe().unwrap()).args(["un_invite", "--exact", "--nocapture"]).env(CODE, &code).spawn().unwrap());
    let mut autres = [invite(), invite()];
    // L'hote est le maitre des deux. Il agit sur eux, ils touchent sa foule.
    let mut redit = Instant::now();
    h.jusqu_a("les deux ont tout vu", |j| {
        if hnh_online_presents() == 7 && redit.elapsed() > Duration::from_millis(500) {
            redit = Instant::now();
            assert_eq!(envoyer(&message(FAMILLE_HOTE, TOUS, 77)), 0);
        }
        assert!(Jeu::lire().is_empty(), "l'hote vit dans sa foule");
        (1..3).all(|p| j.a_recu(ORDINAIRE, p, 1))
    });
    assert!((1..3).all(|p| h.a_recu(FAMILLE_COUP, p, 5)), "chacun a touche l'entite 5");
    assert!(h.recus.iter().all(|e| e.sorte != EV_MESSAGE || [ORDINAIRE, FAMILLE_COUP].contains(&(e.numero >> 16))), "le reste ne se voit pas");
    // Il s'en va loin : le premier invite porte la foule du second, a travers l'hote.
    h.x = 5000.0;
    h.jusqu_a("le second a vu la foule du premier", |j| j.a_recu(ORDINAIRE, 2, 2));
    for a in &mut autres {
        h.jusqu_a("la fin d'un invite", |_| a.0.try_wait().unwrap().is_some());
        assert!(a.0.wait().unwrap().success());
    }
    hnh_online_quitter();
}

/// L'autre programme. Sans sa variable, rien a faire.
#[test]
fn un_invite() {
    let Ok(code) = std::env::var(CODE) else { return };
    let mut j = Jeu::ouvrir(&ordre(Some(&code)));
    j.x = 10.0;
    j.jusqu_a("dedans", |_| hnh_online_phase() == DEDANS);
    let moi = hnh_online_place();
    j.jusqu_a("l'hote est mon maitre", |_| maitre_dans(hnh_online_maitres(), moi) == 0 && hnh_online_presents() == 7);
    j.regarder(0, 0.0, 5000);
    let trois = unsafe { hnh_online_lire_monde([HnhMonde::default(); 3].as_mut_ptr(), 3) };
    assert_eq!(trois, 3, "pas plus que la place donnee");
    // Un coup va au maitre, a personne d'autre. Le reste n'est pas a moi de le dire.
    let coup = |vers| message(FAMILLE_COUP, vers, 5);
    assert_eq!([envoyer(&coup(0)), envoyer(&coup(3 - moi)), envoyer(&message(FAMILLE_HOTE, 0, 1)), envoyer(&message(FAMILLE_CAPACITE, 0, 1))], [0, -4, -4, -4]);
    j.jusqu_a("une action de l'hote", |j| j.a_recu(FAMILLE_HOTE, 0, 77));
    assert_eq!(envoyer(&message(ORDINAIRE, 0, 1)), 0);
    j.jusqu_a("l'hote est loin", |_| (1..3).all(|p| maitre_dans(hnh_online_maitres(), p) == 1));
    if moi == 2 {
        // La foule de l'hote s'en va d'abord : deux foules ne se melangent jamais.
        j.jusqu_a("la nouvelle foule", |_| Jeu::lire().iter().filter(|e| e.maitre == 1).count() >= 40);
        j.regarder(1, 10.0, 4000);
        assert_eq!(envoyer(&message(ORDINAIRE, TOUS, 2)), 0);
        (0..50).for_each(|_| j.image());
    } else {
        j.jusqu_a("le second a vu ma foule", |j| {
            assert!(Jeu::lire().is_empty(), "je vis dans la mienne");
            j.a_recu(ORDINAIRE, 2, 2)
        });
    }
    hnh_online_quitter();
}

// ---- l'hote change

/// Le seul a qui la liste de cet essai donne des droits.
static AUTORISE: OnceLock<JoueurId> = OnceLock::new();
fn la_liste(q: &JoueurId) -> bool {
    AUTORISE.get() == Some(q)
}

struct Pc {
    p: Arc<Partie>,
    x: f32,
    recus: Vec<HnhEvenement>,
}

impl Pc {
    fn ouvrir(o: Ordre, nom: &str, cle: SecretKey, permis: Permis) -> Self {
        let a = Assemblage { nom: nom.into(), permis, ..Assemblage::default() };
        let local = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };
        Self { p: executer(o, cle, a, local).unwrap(), x: 0.0, recus: Vec::new() }
    }
    fn demande(&self, ligne: &str) {
        let (module, quoi) = lire_ligne(ligne).unwrap();
        assert!(self.p.demander(module, quoi));
    }
    /// Ce joueur dit toujours oui : a qui frappe, en membre, et a qui lui passe la main.
    fn lire_les_lignes(&self) {
        while let Some(l) = self.p.ligne(|l| (true, l.to_owned())) {
            if l.starts_with("entree\tdemande") {
                let id = lire_ligne(&l).unwrap().1["id"].as_str().unwrap().to_owned();
                self.demande(&format!("entree\toui\tid=\"{id}\trole=\"membre"));
            } else if l.starts_with("hote\tpropose") {
                self.demande("hote\toui");
            }
        }
    }
    fn messages(&self, famille: u32) -> Vec<(u32, u64)> {
        self.recus.iter().filter(|e| e.sorte == EV_MESSAGE && e.numero >> 16 == famille).map(|e| (e.de, e.a)).collect()
    }
}

/// Les trois jeux avancent ensemble jusqu'a ce que ce soit vrai.
fn jusqu_a(quoi: &str, l: &mut [Pc], mut f: impl FnMut(&mut [Pc]) -> bool) {
    let (debut, mut n) = (Instant::now(), 0);
    while !f(l) {
        assert!(debut.elapsed() < Duration::from_secs(60), "attendu en vain : {quoi} ; {:?}", l.iter().map(|q| (q.p.phase(), q.p.place(), q.p.maitres(), q.p.lire_monde().len())).collect::<Vec<_>>());
        for q in l.iter_mut().filter(|q| !q.p.figee()) {
            let _ = q.p.poser_etat(&etat(q.x));
            let (moi, mot) = (q.p.place(), q.p.maitres());
            if n % 12 == 0 && (0..4).any(|p| p != moi && maitre_dans(mot, p) == moi) {
                let _ = q.p.poser_monde(&foule(moi, q.x));
            }
            while let Some(e) = q.p.evenement() {
                q.recus.push(e);
            }
            q.lire_les_lignes();
        }
        n += 1;
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Chacun de ces jeux voit la foule de l'hote de maintenant, et rien d'une autre : celles de deux hotes sont a dix metres l'une de l'autre.
fn voient_la_foule(quoi: &str, l: &mut [Pc], qui: &[usize], x: f32) {
    jusqu_a(quoi, l, |l| {
        qui.iter().all(|i| {
            let lue = l[*i].p.lire_monde();
            verifier(&lue, 0, x);
            lue.len() >= 40
        })
    });
    let fin = Instant::now() + Duration::from_millis(1500);
    let mut pire = 0.0_f32;
    jusqu_a(quoi, l, |l| {
        for i in qui {
            let lue = l[*i].p.lire_monde();
            assert!(lue.len() >= 40, "{}", lue.len());
            pire = pire.max(verifier(&lue, 0, x));
        }
        Instant::now() > fin
    });
    println!("{quoi} : au pire a {pire:.2} m");
    assert!(pire < 2.0, "{pire}");
}

/// A a droit a ses actions, B non ; mais le programme de B est modifie, et le laisse les envoyer. C et A suivent la liste.
#[test]
fn les_actions_suivent_l_hote_et_la_foule_repart_de_rien() {
    let cle = SecretKey::generate();
    AUTORISE.set(joueur(&cle)).unwrap();
    let action = |a| message(FAMILLE_HOTE, TOUS, a);
    let mut l = vec![Pc::ouvrir(Ordre { genre: Genre::Invitation, ..ordre(None) }, "A", cle, Permis(la_liste))];
    jusqu_a("ouverte", &mut l, |l| l[0].p.phase() == HOTE && !l[0].p.code().is_empty());
    let code = l[0].p.code();
    for (nom, permis) in [("B", Permis(|_| true)), ("C", Permis(la_liste))] {
        l.push(Pc::ouvrir(ordre(Some(&code)), nom, SecretKey::generate(), permis));
        let i = l.len() - 1;
        jusqu_a("dedans", &mut l, |l| l[i].p.phase() == DEDANS && l[i].p.place() == i as u32);
    }
    voient_la_foule("la foule de A", &mut l, &[1, 2], 0.0);

    assert_eq!(l[0].p.poser_evenement(&action(1)), Ok(()));
    assert_eq!(l[1].p.poser_evenement(&action(2)), Err(Refus::RESERVE));
    jusqu_a("l'action de A", &mut l, |l| (1..3).all(|i| l[i].messages(FAMILLE_HOTE) == [(0, 1)]));

    // C disparait plus longtemps que sa place ne l'attend : il revient avec un noyau neuf, comme devant un hote qui a plante.
    l[2].p.figer_pour_essai(true);
    let debut = Instant::now();
    jusqu_a("C n'est plus la", &mut l, |l| l[0].p.presents() == 3 && debut.elapsed() > Duration::from_secs(5));
    l[2].p.figer_pour_essai(false);
    jusqu_a("C est revenu", &mut l, |l| l[0].p.presents() == 7 && l[2].p.phase() == DEDANS);
    voient_la_foule("la foule de A, apres une absence", &mut l, &[1, 2], 0.0);

    // La main passe a B, dix metres plus loin : memes numeros, meme place 0, mais ce sont d'autres gens, a une autre heure commune.
    l[1].x = 10.0;
    l[0].demande("hote\tceder\tplace=1");
    jusqu_a("la releve", &mut l, |l| l[1].p.phase() == HOTE && [0, 2].iter().all(|i| l[*i].p.phase() == DEDANS) && l[1].p.presents() == 7);
    voient_la_foule("la foule de B", &mut l, &[0, 2], 10.0);

    // B, modifie, envoie quand meme. Personne ne le suit, personne ne coupe, et les messages ordinaires passent toujours.
    l.iter_mut().for_each(|q| q.recus.clear());
    for (k, e) in [action(3), message(ORDINAIRE, TOUS, 4), action(5), message(ORDINAIRE, TOUS, 6)].iter().enumerate() {
        assert_eq!(l[1].p.poser_evenement(e), Ok(()), "{k}");
    }
    jusqu_a("les messages ordinaires", &mut l, |l| [0, 2].iter().all(|i| l[*i].messages(ORDINAIRE).len() == 2));
    assert_eq!([0, 2].map(|i| (l[i].messages(FAMILLE_HOTE), l[i].messages(ORDINAIRE))), [(vec![], vec![(0, 4), (0, 6)]), (vec![], vec![(0, 4), (0, 6)])]);
    // L'ancien hote n'est plus qu'un invite, meme s'il est sur la liste.
    assert_eq!(l[0].p.poser_evenement(&action(7)), Err(Refus::RESERVE));
    voient_la_foule("la foule de B, toujours", &mut l, &[0, 2], 10.0);
    l.iter().for_each(|q| q.p.quitter());
}

/// L'hote amene B d'un bout de la carte a l'autre, plusieurs fois : l'hote et C le voient tout de suite la ou son jeu l'a mis. C, lui, saute
/// sans que personne ne l'ait demande : il reste juge, au meme moment. Et quand l'hote va vers un ami, chacun le voit la-bas aussitot.
#[test]
fn celui_que_l_hote_amene_se_voit_la_bas_tout_de_suite() {
    let mut l = vec![Pc::ouvrir(ordre(None), "A", SecretKey::generate(), Permis(|_| true))];
    jusqu_a("ouverte", &mut l, |l| l[0].p.phase() == HOTE && !l[0].p.code().is_empty());
    let code = l[0].p.code();
    for nom in ["B", "C"] {
        l.push(Pc::ouvrir(ordre(Some(&code)), nom, SecretKey::generate(), Permis(|_| true)));
        let i = l.len() - 1;
        jusqu_a("dedans", &mut l, |l| l[i].p.phase() == DEDANS && l[i].p.place() == i as u32);
    }
    let voient = |l: &[Pc], qui: [usize; 2], place: u32, x: f32| qui.iter().all(|i| l[*i].p.lire_etat(place).is_some_and(|e| (e.pos[0] - x).abs() < 1.0));
    jusqu_a("tous se voient", &mut l, |l| voient(l, [1, 2], 0, 0.0) && voient(l, [0, 2], 1, 0.0) && voient(l, [0, 1], 2, 0.0));
    let temps = |l: &mut [Pc], qui, place, x| {
        let debut = Instant::now();
        jusqu_a("vu la-bas", l, |l| voient(l, qui, place, x));
        debut.elapsed()
    };
    let mut pire = Duration::ZERO;
    for (k, x) in [3000.0, -3000.0, 2500.0, 0.0].into_iter().enumerate() {
        assert_eq!(l[0].p.poser_evenement(&HnhEvenement { pos: [x, 0.0, 5.0], ..message(FAMILLE_HOTE, 1, 0) }), Ok(()));
        jusqu_a("l'ordre", &mut l, |l| l[1].messages(FAMILLE_HOTE).len() == k + 1);
        l[1].x = x;
        pire = pire.max(temps(&mut l, [0, 2], 1, x));
    }
    l[2].x = 3000.0;
    let fin = Instant::now() + Duration::from_secs(2);
    jusqu_a("C n'est pas cru", &mut l, |l| {
        assert!(voient(l, [0, 1], 2, 0.0), "son saut n'est pas excuse par l'ordre donne a B");
        Instant::now() > fin
    });
    l[2].x = 0.0;
    for x in [2000.0, 0.0] {
        l[0].x = x;
        pire = pire.max(temps(&mut l, [1, 2], 0, x));
    }
    println!("vu a sa nouvelle place en {} ms au plus", pire.as_millis());
    assert!(pire < Duration::from_secs(2), "{pire:?}");
    l.iter().for_each(|q| q.p.quitter());
}

/// Un hote qui n'y a pas droit : sa propre bibliotheque refuse, avec le mot de tous les refus de ce genre.
#[test]
fn sans_droit_rien_ne_part() {
    let mut l = vec![Pc::ouvrir(ordre(None), "A", SecretKey::generate(), Permis(|_| false))];
    jusqu_a("ouverte", &mut l, |l| l[0].p.phase() == HOTE);
    let code = l[0].p.code();
    l.push(Pc::ouvrir(ordre(Some(&code)), "B", SecretKey::generate(), Permis(|_| true)));
    jusqu_a("dedans", &mut l, |l| l[1].p.phase() == DEDANS && l[0].p.presents() == 3);
    let fin = Instant::now() + Duration::from_millis(500);
    jusqu_a("rien", &mut l, |l| {
        assert_eq!(l[0].p.poser_evenement(&message(FAMILLE_HOTE, TOUS, 1)), Err(Refus::RESERVE));
        Instant::now() > fin
    });
    assert!(l[1].messages(FAMILLE_HOTE).is_empty());
    l.iter().for_each(|q| q.p.quitter());
}

// ---- l'hote plante, et revient

/// L'hote, seul dans son programme. Il n'en sort jamais de lui-meme : l'essai le tue, comme un jeu qui plante.
#[test]
fn un_hote_a_tuer() {
    let Ok(d) = std::env::var(DOSSIER) else { return };
    let (cle, code) = (Path::new(&d).join("cle"), Path::new(&d).join("code"));
    let cle = SecretKey::from_bytes(&std::fs::read(cle).unwrap().try_into().unwrap());
    let avant = std::fs::read_to_string(&code).ok();
    let o = avant.map_or_else(|| ordre(None), |c| ordre_avec(None, json!({"code": c, "reprise": true})).unwrap());
    let mut l = vec![Pc::ouvrir(o, "A", cle, Permis(|_| true))];
    l[0].x = std::env::var(LIEU).unwrap().parse().unwrap();
    jusqu_a("ouverte", &mut l, |l| l[0].p.phase() == HOTE && !l[0].p.code().is_empty());
    std::fs::write(&code, l[0].p.code()).unwrap();
    let mut dit = Instant::now();
    jusqu_a("la fin", &mut l, |l| {
        if dit.elapsed() > Duration::from_millis(300) {
            dit = Instant::now();
            let _ = l[0].p.poser_evenement(&message(FAMILLE_HOTE, TOUS, l[0].x as u64));
        }
        false
    });
}

/// L'hote plante. Ses deux amis restent en jeu ; il revient avec le meme code, une horloge, des numeros et des maitres tout neufs. Ils voient
/// sa foule d'aujourd'hui, rien de celle d'avant, et lui obeissent encore.
#[test]
fn un_hote_plante_et_revient() {
    if ordre_avec(None, json!({"code": "x", "reprise": true})).is_none() {
        println!("cette version ne reprend pas une partie : rien a essayer");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("cle"), SecretKey::generate().to_bytes()).unwrap();
    let hote = |lieu: &str| {
        let mut c = Command::new(std::env::current_exe().unwrap());
        Invite(c.args(["un_hote_a_tuer", "--exact", "--nocapture"]).env(DOSSIER, d.path()).env(LIEU, lieu).spawn().unwrap())
    };
    let premier = hote("0");
    let mut l = Vec::new();
    jusqu_a("le code", &mut l, |_| d.path().join("code").is_file());
    std::thread::sleep(Duration::from_millis(100));
    let code = std::fs::read_to_string(d.path().join("code")).unwrap();
    for nom in ["B", "C"] {
        l.push(Pc::ouvrir(ordre(Some(&code)), nom, SecretKey::generate(), Permis(|_| true)));
        let i = l.len() - 1;
        jusqu_a("dedans", &mut l, |l| l[i].p.phase() == DEDANS);
    }
    voient_la_foule("avant", &mut l, &[0, 1], 0.0);
    // Il vit assez pour que son heure d'avant soit loin devant celle d'apres.
    let debut = Instant::now();
    jusqu_a("une partie qui dure", &mut l, |_| debut.elapsed() > Duration::from_secs(6));
    drop(premier);
    let debut = Instant::now();
    jusqu_a("plus rien de sa foule", &mut l, |l| l.iter().all(|q| q.p.lire_monde().is_empty()));
    println!("plante : sa foule a disparu en {} ms", debut.elapsed().as_millis());
    assert!(debut.elapsed() < Duration::from_secs(4));
    jusqu_a("sans lui", &mut l, |l| l.iter().all(|q| q.p.phase() == REJOINT && q.p.maitres() == 0xFFFF));
    l.iter_mut().for_each(|q| q.recus.clear());

    let _second = hote("10");
    let debut = Instant::now();
    jusqu_a("de retour", &mut l, |l| l.iter().all(|q| q.p.phase() == DEDANS && q.p.presents() == 7));
    println!("ses amis l'ont retrouve en {} ms", debut.elapsed().as_millis());
    voient_la_foule("apres", &mut l, &[0, 1], 10.0);
    jusqu_a("ses actions", &mut l, |l| l.iter().all(|q| q.messages(FAMILLE_HOTE).contains(&(0, 10))));
    assert!(l.iter().all(|q| q.messages(FAMILLE_HOTE).iter().all(|m| *m == (0, 10))), "rien de l'hote d'avant");
    for q in &l {
        assert_eq!(q.p.poser_evenement(&message(FAMILLE_COUP, 0, 5)), Ok(()));
        q.p.quitter();
    }
}
