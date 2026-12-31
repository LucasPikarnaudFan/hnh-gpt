// SPDX-License-Identifier: GPL-3.0-or-later
//! La porte et les liaisons prouvees, sur 127.0.0.1 : une fausse seance, toute simple, a la place de la vraie.

use hnh_contrat::{
    Chemin, Combat, EDITION, Entree, EtatModule, Exigences, Fait, FicheSession, Genre, Id, Instantane, JoueurId, PROTOCOLE, Paquet, Participant, Refus, Regles, Role, Version,
};
use hnh_online::api::*;
use hnh_online::code::{self, Invitation};
use hnh_online::identite::joueur;
use hnh_online::reseau::salon::{Cote, Nouvelle, Route, chemin_du_code, fiche};
use hnh_online::reseau::{Partie, Reglages};
use hnh_online::statut::Statut;
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, RelayMode, SecretKey};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LOCAL: Reglages = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };
const VIDE: [Option<JoueurId>; JOUEURS] = [None; JOUEURS];

fn attendre(quoi: &str, secondes: u64, mut f: impl FnMut() -> bool) -> Duration {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain : {quoi}");
        std::thread::sleep(Duration::from_millis(2));
    }
    t.elapsed()
}

fn etat(octets: usize) -> Box<Instantane> {
    let modules = [("gros".to_owned(), EtatModule { version: 1, etat: "e".repeat(octets).into() })].into();
    Box::new(Instantane { protocole: PROTOCOLE, epoque: 1, seq: 0, modules, vus: Vec::new() })
}

fn la_fiche() -> FicheSession {
    FicheSession {
        session: Id::tire(),
        nom: "Soirée".into(),
        hote: "A".into(),
        genre: Genre::Amis,
        places: 4,
        presents: 1,
        regles: Regles { combat: Combat::Cooperation, passif_permis: true },
        campagne: None,
        exigences: Exigences { jeu: "1".into(), hnh: "1".into(), protocole: PROTOCOLE, api_mods: Version(1, 0, 0), mods: Vec::new() },
    }
}

/// Ce que la fausse seance de l'hote fait de ceux qui frappent.
#[derive(Clone, Copy, PartialEq)]
enum Avis {
    Oui,
    Non,
    Silence,
}

struct Hote {
    p: Arc<Partie>,
    avis: Arc<Mutex<Avis>>,
    assis: Arc<Mutex<[Option<JoueurId>; JOUEURS]>>,
    recus: Receiver<(JoueurId, Paquet)>,
}

fn heberger(places: u8, octets: usize) -> Hote {
    let (vers, recus) = channel();
    let (avis, assis) = (Arc::new(Mutex::new(Avis::Oui)), Arc::new(Mutex::new(VIDE)));
    let (a, t) = (avis.clone(), assis.clone());
    let p = Partie::avec_seance(LOCAL, Cote::Hote { places, bloques: Vec::new(), suite: None }, Route::default(), SecretKey::generate(), move |p, mut nouvelles| {
        while !p.finie() {
            while let Ok(n) = nouvelles.try_recv() {
                let Nouvelle::Paquet(de, paquet) = n else { continue };
                match &paquet {
                    Paquet::Fiche(None) => p.envoyer(&de, &Paquet::Fiche(Some(Box::new(la_fiche())))),
                    Paquet::Entree(_) => match *a.lock().unwrap() {
                        Avis::Oui => {
                            let mut t = t.lock().unwrap();
                            let avant = *t;
                            if let Some(libre) = (1..JOUEURS).find(|&i| t[i] == Some(de)).or_else(|| (1..JOUEURS).find(|&i| t[i].is_none())) {
                                t[libre] = Some(de);
                                p.asseoir(&avant, &t);
                                p.admettre(&de);
                                let participants = vec![Participant { id: de, place: libre as u8, nom: "B".into(), role: Role::Invite, present: true }];
                                p.envoyer(&de, &Paquet::Admis { place: libre as u8, participants, etat: etat(octets) });
                            }
                        }
                        Avis::Non => p.renvoyer(&de, Refus::nouveau("hote.non", "L'hôte a dit non.")),
                        Avis::Silence => p.envoyer(&de, &Paquet::Attente),
                    },
                    _ => {}
                }
                let _ = vers.send((de, paquet));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    });
    let p = p.unwrap();
    attendre("le code", 5, || !p.code().is_empty());
    Hote { p, avis, assis, recus }
}

impl Hote {
    fn a(&self, place: usize) -> Option<JoueurId> {
        self.assis.lock().unwrap()[place]
    }
    fn sortir(&self, place: usize, bloque: bool) {
        let mut t = self.assis.lock().unwrap();
        let (avant, qui) = (*t, t[place].unwrap());
        t[place] = None;
        self.p.exclure(&qui, bloque);
        self.p.asseoir(&avant, &t);
        self.p.renvoyer(&qui, Refus::nouveau("exclu", "L'hôte t'a exclu de cette partie."));
    }
}

fn entree() -> Paquet {
    Paquet::Entree(Entree { nom: "B".into(), protocole: PROTOCOLE, jeu: "1".into(), hnh: "1".into(), mods: Vec::new() })
}

/// Un invite qui frappe a chaque liaison, et garde ce qu'il recoit.
fn rejoindre(code: &str, cle: &SecretKey) -> (Arc<Partie>, Receiver<Paquet>) {
    let (vers, recus) = channel();
    let p = Partie::avec_seance(LOCAL, Cote::Invite { code: code.into(), bloques: Vec::new(), revient: false }, Route::default(), cle.clone(), move |p, mut nouvelles| {
        while !p.finie() {
            while let Ok(n) = nouvelles.try_recv() {
                match n {
                    Nouvelle::Relie(hote) => p.envoyer(&hote, &entree()),
                    Nouvelle::Paquet(_, paquet) => drop(vers.send(paquet)),
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    });
    (p.unwrap(), recus)
}

fn dedans(p: &Partie) -> bool {
    p.phase() == DEDANS
}
/// Attend que la partie se ferme sur ces mots.
fn refuse(p: &Partie, mots: &str) {
    attendre(mots, 8, || p.phase() == PERDU);
    assert!(matches!(p.statut(), Statut::Refuse(t) if t.contains(mots)), "{:?} au lieu de : {mots}", p.statut());
}

#[test]
fn entrer_jouer_partir() {
    let h = heberger(4, 3_000_000);
    let cle = SecretKey::generate();
    let (b, recus) = rejoindre(&h.p.code(), &cle);
    let t = attendre("l'invite dedans", 8, || dedans(&b) && h.p.presents() == 0b11);
    println!("dedans en {t:?}, avec 3 Mo d'etat");
    assert_eq!((b.place(), h.a(1)), (1, Some(joueur(&cle))), "sa cle, prouvee par la liaison");
    let admis = recus.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(matches!(admis, Paquet::Admis { place: 1, etat: e, .. } if e == etat(3_000_000)));
    // Le canal rapide sert, a la place que la seance a donnee.
    let e = HnhEtat { pos: [12.0, 0.0, 0.0], sante: 1000, siege: -1, ..HnhEtat::default() };
    attendre("ses gestes", 3, || {
        b.poser_etat(&HnhEtat { temps_ms: b.ms() as u32 + 1, ..e }).is_ok() && h.p.lire_etat(1).is_some_and(|v| (v.pos[0] - 12.0).abs() < 0.01)
    });
    // Un texte passe, dans l'ordre, a cote.
    for n in 0..50 {
        b.envoyer(&h.p.moi(), &Paquet::Message { de: None, groupe: false, texte: n.to_string() });
    }
    let dits = || h.recus.try_iter().filter_map(|(_, p)| if let Paquet::Message { texte, .. } = p { Some(texte) } else { None });
    let mut lus = Vec::new();
    attendre("les messages", 3, || {
        lus.extend(dits());
        lus.len() == 50
    });
    assert!(lus.iter().enumerate().all(|(n, t)| *t == n.to_string()));
    b.quitter();
    attendre("sa place", 6, || h.p.presents() == 1);
    h.p.quitter();
}

#[test]
fn l_hote_parti_se_dit() {
    let h = heberger(2, 0);
    let (b, _r) = rejoindre(&h.p.code(), &SecretKey::generate());
    attendre("dedans", 8, || dedans(&b));
    h.p.quitter();
    attendre("la fin", 5, || b.phase() == PERDU);
    assert_eq!(b.statut(), Statut::HoteParti);
}

#[test]
fn l_hote_dit_non_ou_rien() {
    let h = heberger(4, 0);
    *h.avis.lock().unwrap() = Avis::Non;
    refuse(&rejoindre(&h.p.code(), &SecretKey::generate()).0, "L'hôte a dit non");
    *h.avis.lock().unwrap() = Avis::Silence;
    let (b, _r) = rejoindre(&h.p.code(), &SecretKey::generate());
    attendre("la patience", 5, || b.statut() == Statut::Attend);
    assert_eq!((b.phase(), h.p.presents()), (REJOINT, 1), "tant que l'hote n'a pas dit oui, il n'est nulle part");
}

/// Un code pour un joueur : il ne sert qu'une fois, s'annule, et celui qui est entre revient sans lui.
#[test]
fn invitations() {
    let h = heberger(4, 0);
    let (_, un) = h.p.inviter(3600, 1).unwrap();
    let (n, annule) = h.p.inviter(3600, 1).unwrap();
    let (_, court) = h.p.inviter(0, 1).unwrap();
    assert!(h.p.annuler(n) && !h.p.annuler(99));
    refuse(&rejoindre(&annule, &SecretKey::generate()).0, "annulée");
    refuse(&rejoindre(&court, &SecretKey::generate()).0, "n'est plus valable");
    let mut faux = code::lire(&un).unwrap();
    faux.secret[15] ^= 1;
    refuse(&rejoindre(&code::ecrire(&faux), &SecretKey::generate()).0, "ne reconnaît pas ce code");
    let cle = SecretKey::generate();
    let (b, _r) = rejoindre(&un, &cle);
    attendre("dedans", 8, || dedans(&b));
    refuse(&rejoindre(&un, &SecretKey::generate()).0, "déjà servi");
    b.quitter();
    attendre("sa place", 6, || h.p.presents() == 1);
    let (b, _r) = rejoindre(&un, &cle);
    attendre("de retour", 8, || dedans(&b));
}

/// Sorti par l'hote : sa place est rendue tout de suite, et ni le bon code ni un nouveau ne le ramenent. Les autres ne sentent rien.
#[test]
fn faire_sortir_dure() {
    let h = heberger(4, 0);
    let (cle, cle2) = (SecretKey::generate(), SecretKey::generate());
    let (b, _r) = rejoindre(&h.p.code(), &cle);
    attendre("b", 8, || dedans(&b));
    let (c, _r2) = rejoindre(&h.p.code(), &cle2);
    attendre("c", 8, || dedans(&c) && h.p.presents() == 0b111);
    let vieux = h.p.code();
    h.sortir(1, false);
    let t = attendre("sa place", 1, || h.p.presents() == 0b101);
    println!("place rendue en {t:?}");
    refuse(&b, "exclu");
    refuse(&rejoindre(&h.p.code(), &cle).0, "ne te laisse pas entrer");
    refuse(&rejoindre(&vieux, &SecretKey::generate()).0, "annulée");
    refuse(&rejoindre(&h.p.inviter(60, 1).unwrap().1, &cle).0, "ne te laisse pas entrer");
    std::thread::sleep(Duration::from_millis(500));
    assert!(dedans(&c) && h.p.presents() == 0b101);
    h.sortir(2, true);
    refuse(&c, "exclu");
}

/// La meme cle deux fois : une seule place, la derniere liaison gagne.
#[test]
fn une_place_par_joueur() {
    let h = heberger(4, 0);
    let cle = SecretKey::generate();
    let (b, _r) = rejoindre(&h.p.code(), &cle);
    attendre("b", 8, || dedans(&b));
    let (encore, _r2) = rejoindre(&h.p.code(), &cle);
    attendre("encore", 8, || dedans(&encore));
    b.quitter();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((h.a(1), h.a(2)), (Some(joueur(&cle)), None));
    // Et l'hote n'entre pas chez lui.
    let i = code::lire(&h.p.code()).unwrap();
    assert_eq!(JoueurId(*i.adresse.id.as_bytes()), h.p.moi());
}

/// Une coupure : il revient seul, a la meme place, et la seance le revoit frapper.
#[test]
fn coupure_et_retour() {
    let h = heberger(4, 0);
    let (b, recus) = rejoindre(&h.p.code(), &SecretKey::generate());
    attendre("dedans", 8, || dedans(&b));
    while recus.try_recv().is_ok() {}
    b.couper_pour_essai(0);
    attendre("de nouveau admis", 8, || recus.try_iter().any(|p| matches!(p, Paquet::Admis { .. })));
    attendre("dedans encore", 8, || dedans(&b) && b.place() == 1 && h.p.presents() == 0b11);
}

/// Une prise entre l'invite et l'hote, sur ce PC : elle fait suivre tout, ou plus rien du tout, comme une box qui decroche.
struct Fil {
    porte: std::net::SocketAddr,
    coupe: Arc<std::sync::atomic::AtomicBool>,
}

fn fil(hote: std::net::SocketAddr) -> Fil {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let (devant, derriere) = (Arc::new(std::net::UdpSocket::bind("127.0.0.1:0").unwrap()), Arc::new(std::net::UdpSocket::bind("127.0.0.1:0").unwrap()));
    let (coupe, invite) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
    let porte = devant.local_addr().unwrap();
    let (d, a, c, i) = (devant.clone(), derriere.clone(), coupe.clone(), invite.clone());
    std::thread::spawn(move || {
        let mut o = [0; 65_536];
        loop {
            let Ok((n, de)) = d.recv_from(&mut o) else { continue };
            *i.lock().unwrap() = Some(de);
            if !c.load(SeqCst) {
                let _ = a.send_to(&o[..n], hote);
            }
        }
    });
    let c = coupe.clone();
    std::thread::spawn(move || {
        let mut o = [0; 65_536];
        loop {
            let Ok((n, _)) = derriere.recv_from(&mut o) else { continue };
            if let Some(vers) = *invite.lock().unwrap() && !c.load(SeqCst) {
                let _ = devant.send_to(&o[..n], vers);
            }
        }
    });
    Fil { porte, coupe }
}

/// La box decroche huit ou douze secondes : moins de trois secondes apres son retour, l'invite est de nouveau dedans, a sa place.
#[test]
fn la_ligne_coupee_se_retrouve_en_moins_de_trois_secondes() {
    use std::sync::atomic::Ordering::SeqCst;
    let h = heberger(4, 0);
    let mut i = code::lire(&h.p.code()).unwrap();
    let f = fil(*i.adresse.ip_addrs().next().unwrap());
    i.adresse = EndpointAddr::new(i.adresse.id).with_ip_addr(f.porte);
    let (b, _recus) = rejoindre(&code::ecrire(&i), &SecretKey::generate());
    attendre("dedans", 8, || dedans(&b));
    for duree in [7500, 12_000] {
        std::thread::sleep(Duration::from_millis(1500));
        f.coupe.store(true, SeqCst);
        std::thread::sleep(Duration::from_millis(duree));
        assert!(!dedans(&b), "la coupure est vraie : rien ne passe a cote");
        f.coupe.store(false, SeqCst);
        let t = attendre("retour", 15, || dedans(&b) && b.place() == 1 && h.p.presents() == 0b11);
        println!("ligne coupee {duree} ms : dedans {} ms apres son retour", t.as_millis());
        assert!(t < Duration::from_secs(3), "{duree} : {t:?}");
    }
}

#[test]
fn la_fiche_sans_entrer() {
    let h = heberger(4, 0);
    let f = fiche(&h.p.code(), &Route::default()).unwrap();
    assert_eq!((f.nom.as_str(), f.places), ("Soirée", 4));
    assert_eq!(h.p.presents(), 1);
    let mut faux = code::lire(&h.p.code()).unwrap();
    faux.secret[0] ^= 1;
    assert_eq!(fiche(&code::ecrire(&faux), &Route::default()).unwrap_err().code, "code.inconnu");
    assert_eq!(fiche("bonjour", &Route::default()).unwrap_err().code, "code.faux");
    h.p.quitter();
    attendre("coupe", 5, || h.p.phase() == COUPE);
    assert_eq!(fiche(&code::ecrire(&faux), &Route::default()).unwrap_err().code, "hote.absent");
}

/// Un code qui demande de sortir de ce PC n'ouvre rien : le refus vient avant toute prise.
#[test]
fn aucun_chemin_sans_accord() {
    let id = SecretKey::generate().public();
    let vers = |a: EndpointAddr| code::ecrire(&code::Invitation { adresse: a, secret: [1; 16] });
    let ip = |t: &str| EndpointAddr::new(id).with_ip_addr(t.parse().unwrap());
    let relais = "https://relais.exemple/".parse().unwrap();
    let codes = [
        (vers(ip("192.168.1.20:4000")), Chemin::Maison, "chemin.autre"),
        (vers(ip("8.8.8.8:4000")), Chemin::Direct, "chemin.autre"),
        (vers(EndpointAddr::new(id).with_relay_url(relais)), Chemin::Relais, "chemin.autre"),
    ];
    let essai = |code: &str, route: Route| {
        let r = Partie::avec_seance(LOCAL, Cote::Invite { code: code.into(), bloques: Vec::new(), revient: false }, route, SecretKey::generate(), |_, _| panic!("rien ne doit partir"));
        r.err().map(|r| r.code)
    };
    for (code, chemin, refus) in &codes {
        assert_eq!(chemin_du_code(code).unwrap().0, *chemin);
        assert_eq!(essai(code, Route::default()).as_deref(), Some(*refus));
        assert_eq!(fiche(code, &Route::default()).unwrap_err().code, *refus);
    }
    // Un code melange, une adresse de rien : pas un code a nous.
    for a in [ip("127.0.0.1:0"), ip("169.254.1.1:5"), EndpointAddr::new(id), ip("8.8.8.8:1").with_relay_url("https://x.exemple/".parse().unwrap())] {
        assert_eq!(chemin_du_code(&vers(a)).unwrap_err().code, "code.faux");
    }
    // En local, aucun autre chemin, meme avec l'accord ; et un relais se choisit, sans valeur par defaut.
    for c in [Chemin::Maison, Chemin::Direct, Chemin::Relais] {
        assert_eq!(Route::choisir(c, Some("https://relais.exemple/"), true).unwrap_err().code, "chemin.interdit");
    }
    for r in [None, Some(""), Some("http://relais.exemple/"), Some("https://")] {
        assert_eq!(Route::choisir(Chemin::Relais, r, false).unwrap_err().code, "relais.faux");
    }
    // Le relais du code n'est pas celui que le joueur a accepte.
    let autre = Route::choisir(Chemin::Relais, Some("https://autre.exemple/"), false).unwrap();
    assert_eq!(essai(&codes[2].0, autre).as_deref(), Some("relais.autre"));
}

// ---- en face : un programme qui ecrit ses octets lui-meme ----

fn dans<F: Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
}
async fn bout() -> Endpoint {
    let b = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled).clear_address_lookup().clear_ip_transports();
    b.alpns(vec![b"hnh/en-ligne/2".to_vec()]).bind_addr("127.0.0.1:0").unwrap().bind().await.unwrap()
}
fn son_adresse(b: &Endpoint) -> EndpointAddr {
    EndpointAddr::new(b.id()).with_ip_addr(b.bound_sockets()[0])
}
async fn frapper(b: &Endpoint, code: &str, suite: &[u8]) -> Option<(Connection, SendStream, RecvStream)> {
    let i = code::lire(code).unwrap();
    frapper_en(b, code, (EDITION, VERSION), &[&i.secret, suite].concat()).await
}
/// Le premier mot d'un HNH de cette edition, avec ce canal rapide.
async fn frapper_en(b: &Endpoint, code: &str, (edition, rapide): (u32, u32), suite: &[u8]) -> Option<(Connection, SendStream, RecvStream)> {
    let conn = b.connect(code::lire(code).unwrap().adresse, b"hnh/en-ligne/2").await.ok()?;
    let (mut envoi, lecture) = conn.open_bi().await.ok()?;
    envoi.write_all(&[b"HNH2", &edition.to_le_bytes()[..], &rapide.to_le_bytes(), suite].concat()).await.ok()?;
    Some((conn, envoi, lecture))
}
async fn lire_un_paquet(l: &mut RecvStream) -> Option<Paquet> {
    let mut t = [0u8; 5];
    l.read_exact(&mut t).await.ok()?;
    let mut b = vec![0u8; u32::from_le_bytes([t[0], t[1], t[2], t[3]]) as usize];
    l.read_exact(&mut b).await.ok()?;
    serde_json::from_slice(&b).ok()
}
/// Comme notre code les ecrit : au-dela de 256 Ko, en morceaux.
fn trame(p: &Paquet) -> Vec<u8> {
    let j = serde_json::to_vec(p).unwrap();
    let n = j.len().div_ceil(262_144);
    j.chunks(262_144).enumerate().flat_map(|(i, c)| [&(c.len() as u32).to_le_bytes()[..], &[u8::from(i + 1 < n)], c].concat()).collect()
}

/// Une 1.16 (2, 1) frappe chez une 1.17, une plus neuve aussi. Non au premier mot, avec ce qu'il faut faire ; l'hote l'apprend une fois, sans nom ;
/// la partie continue. Puis l'inverse : une 1.17 chez un hote 1.16, qui repond avec ses mots d'alors.
#[test]
fn deux_versions_se_refusent_en_le_disant() {
    let h = heberger(4, 0);
    let (ami, _r) = rejoindre(&h.p.code(), &SecretKey::generate());
    attendre("l'ami", 8, || dedans(&ami));
    let annonces = || std::iter::from_fn(|| h.p.ligne(|l| (true, l.to_owned()))).filter(|l| l.starts_with("annonce\t")).collect::<Vec<_>>();
    let bon = code::lire(&h.p.code()).unwrap().secret;
    let frappe = |sienne, secret: [u8; 16]| {
        let t = Instant::now();
        let refus = dans(async {
            let b = bout().await;
            let (conn, _e, mut l) = frapper_en(&b, &h.p.code(), sienne, &secret).await.unwrap();
            let Some(Paquet::Ferme(r)) = lire_un_paquet(&mut l).await else { panic!("il ne sait pas pourquoi") };
            tokio::time::timeout(Duration::from_secs(3), conn.closed()).await.expect("encore ouverte");
            r
        });
        assert!(t.elapsed() < Duration::from_secs(3), "tout de suite : {:?}", t.elapsed());
        assert!(refus.code == "version" && refus.texte.contains("launcher à jour"), "{refus}");
        refus.texte
    };
    assert!(frappe((2, 1), [9; 16]).contains("plus ancien que celui de l'hôte"));
    assert_eq!(annonces(), Vec::<String>::new(), "un inconnu, sans le code : l'hote n'en sait rien");
    for (sienne, dit) in [((2, 1), "plus ancien que celui de l'hôte"), ((EDITION, VERSION - 1), "plus ancien que celui de l'hôte"), ((EDITION, VERSION + 1), "plus ancien que le tien"), ((EDITION + 10, 1), "plus ancien que le tien")] {
        let texte = frappe(sienne, bon);
        assert!(texte.contains(dit), "{sienne:?} : {texte}");
    }
    let dites = annonces();
    assert!(dites.len() == 1 && dites[0].contains("ami.version") && dites[0].contains("Mettez vos deux launchers à jour"), "une seule, meme s'il insiste : {dites:?}");
    assert!(dedans(&ami) && h.p.presents() == 0b11, "l'ami deja la n'a rien senti");

    dans(async {
        let b = bout().await;
        let (neuf, _r) = rejoindre(&code::ecrire(&Invitation { adresse: son_adresse(&b), secret: [7; 16] }), &SecretKey::generate());
        let conn = b.accept().await.unwrap().accept().unwrap().await.unwrap();
        let (mut envoi, mut lecture) = conn.accept_bi().await.unwrap();
        let mut salut = [0u8; 28];
        lecture.read_exact(&mut salut).await.unwrap();
        assert_ne!(salut[..12], [b"HNH2", &2u32.to_le_bytes()[..], &1u32.to_le_bytes()].concat(), "une 1.16 ne s'y trompe pas");
        let alors = "L'hôte n'a pas la même version de HNH Online que toi. Mettez-la à jour tous les deux.";
        envoi.write_all(&trame(&Paquet::Ferme(Refus::nouveau("version", alors)))).await.unwrap();
        let _ = envoi.finish();
        let _ = envoi.stopped().await;
        conn.close(2u32.into(), b"");
        refuse(&neuf, alors);
    });
}

#[test]
fn octets_hostiles() {
    let h = heberger(4, 0);
    let (ami, _r) = rejoindre(&h.p.code(), &SecretKey::generate());
    attendre("l'ami", 8, || dedans(&ami));
    let fausses: [(&str, Vec<u8>); 5] = [
        ("quatre milliards d'octets annonces", vec![0xFF; 64]),
        ("pas du JSON", [&4u32.to_le_bytes()[..], &[0], b"{{{{"].concat()),
        ("un etat en morceaux, venu d'un invite", [&262_144u32.to_le_bytes()[..], &[1], &[b' '; 100]].concat()),
        ("une sorte inconnue", [&2u32.to_le_bytes()[..], &[9], b"{}"].concat()),
        ("de bons mots, puis n'importe quoi", [trame(&entree()), vec![0xEE; 32]].concat()),
    ];
    for (quoi, octets) in &fausses {
        dans(async {
            let b = bout().await;
            let (conn, _e, _l) = frapper(&b, &h.p.code(), octets).await.unwrap();
            let fin = tokio::time::timeout(Duration::from_secs(5), conn.closed()).await;
            assert!(fin.is_ok(), "encore la : {quoi}");
            b.close().await;
        });
    }
    assert!(dedans(&ami), "l'ami n'a rien senti");
}

/// Un hote hostile ne remplit pas la memoire de ce PC : l'invite s'en va, et son joueur sait pourquoi.
#[test]
fn un_hote_trop_lourd() {
    let miettes = |n: usize| serde_json::Value::from(vec![serde_json::json!({"a": 1}); n]);
    let modules = [("gros".to_owned(), EtatModule { version: 1, etat: miettes(100_000) })].into();
    let etat = Paquet::Etat(Box::new(Instantane { modules, ..*etat(0) }));
    let fait = Paquet::Fait(Fait { epoque: 1, seq: 1, ms: 0, par: None, cause: None, module: "gros".into(), quoi: miettes(200) });
    for lourd in [etat, fait] {
        dans(async {
            let b = bout().await;
            let (ami, _r) = rejoindre(&code::ecrire(&Invitation { adresse: son_adresse(&b), secret: [7; 16] }), &SecretKey::generate());
            let conn = b.accept().await.unwrap().accept().unwrap().await.unwrap();
            let (mut envoi, _lecture) = conn.accept_bi().await.unwrap();
            let _ = envoi.write_all(&trame(&lourd)).await;
            assert!(tokio::time::timeout(Duration::from_secs(5), conn.closed()).await.is_ok(), "encore la");
            refuse(&ami, "plus de données");
        });
    }
}

/// Il ne lit plus : la file de l'hote a une fin, en octets aussi, et lui seul est coupe.
#[test]
fn qui_ne_lit_plus_est_coupe() {
    let h = heberger(4, 0);
    let (ami, _r) = rejoindre(&h.p.code(), &SecretKey::generate());
    attendre("l'ami", 8, || dedans(&ami));
    dans(async {
        let b = bout().await;
        let (conn, _e, _l) = frapper(&b, &h.p.code(), &trame(&entree())).await.unwrap();
        let x = JoueurId(*b.id().as_bytes());
        for _ in 0..500 {
            if h.a(2) == Some(x) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(h.a(2), Some(x));
        (0..12).for_each(|_| h.p.envoyer(&x, &Paquet::Etat(etat(3_000_000))));
        assert!(tokio::time::timeout(Duration::from_secs(5), conn.closed()).await.is_ok(), "36 Mo l'attendent encore");
    });
    assert!(dedans(&ami), "l'ami n'a rien senti");
}

/// Sa liaison repond encore, mais son programme ne lit plus rien. Bouchee, elle rendrait tout d'un coup bien plus tard : elle se coupe.
#[test]
fn une_liaison_muette_dans_un_sens_est_coupee() {
    let h = heberger(4, 0);
    dans(async {
        let b = bout().await;
        let (conn, _e, _l) = frapper(&b, &h.p.code(), &trame(&entree())).await.unwrap();
        let x = JoueurId(*b.id().as_bytes());
        for _ in 0..500 {
            if h.a(1) == Some(x) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(h.a(1), Some(x));
        // Moins que la file : ce n'est pas elle qui le coupe.
        (0..7).for_each(|_| h.p.envoyer(&x, &Paquet::Etat(etat(3_000_000))));
        assert!(tokio::time::timeout(Duration::from_secs(12), conn.closed()).await.is_err(), "un PC lent a le temps de lire");
        assert!(tokio::time::timeout(Duration::from_secs(40), conn.closed()).await.is_ok(), "plus rien ne part depuis trente secondes");
    });
}

/// Un visiteur peut nommer des adresses, pour percer les box ensemble. Ce PC ne leur envoie rien : il ne parle qu'a qui lui a parle.
#[test]
fn un_visiteur_ne_choisit_pas_a_qui_ce_pc_parle() {
    async fn visiteur(b: &Endpoint) -> tokio::net::UdpSocket {
        let autre = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        b.add_external_addr(autre.local_addr().unwrap()).await;
        autre
    }
    async fn entend(autre: &tokio::net::UdpSocket) -> bool {
        matches!(tokio::time::timeout(Duration::from_secs(4), autre.recv_from(&mut [0; 2048])).await, Ok(Ok(_)))
    }
    let h = heberger(4, 0);
    dans(async {
        // D'abord un programme sans garde : lui envoie. Sinon, cet essai ne prouverait rien.
        let (nu, b) = (bout().await, bout().await);
        let autre = visiteur(&b).await;
        let (_ici, _la) = tokio::join!(async { nu.accept().await.unwrap().accept().unwrap().await.unwrap() }, async {
            b.connect(son_adresse(&nu), b"hnh/en-ligne/2").await.unwrap()
        });
        assert!(entend(&autre).await, "la demande du visiteur ne fait plus rien : essai a refaire");
        let b = bout().await;
        let autre = visiteur(&b).await;
        let _liaison = frapper(&b, &h.p.code(), &trame(&entree())).await.unwrap();
        assert!(!entend(&autre).await, "ce PC a parle a une adresse choisie par un visiteur");
    });
}

/// Chez un invite, seuls ceux de la partie passent, et pas plus longtemps qu'elle : le code de l'hote n'y ouvre rien.
#[test]
fn la_porte_d_un_invite() {
    let h = heberger(4, 0);
    let cle = SecretKey::generate();
    let (ami, _r) = rejoindre(&h.p.code(), &cle);
    attendre("l'ami", 8, || dedans(&ami) && h.p.vus().iter().any(|(_, ou)| ou.is_some()));
    let adresse = EndpointAddr::new(cle.public()).with_ip_addr(h.p.vus()[0].1.unwrap());
    let chez_lui = code::ecrire(&Invitation { adresse, secret: code::lire(&h.p.code()).unwrap().secret });
    let connu = SecretKey::generate();
    refuse(&rejoindre(&chez_lui, &connu).0, "a changé");
    ami.connaitre(&[joueur(&connu)], false);
    let (_autre, _r) = rejoindre(&chez_lui, &connu);
    attendre("relie", 5, || ami.vus().len() == 2);
    ami.connaitre(&[], false);
    attendre("coupe", 5, || ami.vus().len() == 1);
    assert!(dedans(&ami));
}

/// Quatre muets au plus par adresse, coupes au bout de dix secondes ; la porte sert de nouveau aussitot.
#[test]
fn les_muets_ne_gardent_pas_la_porte() {
    let h = heberger(4, 0);
    dans(async {
        let b = bout().await;
        let mut muets = Vec::new();
        for _ in 0..4 {
            let sien = bout().await;
            let liaison = frapper(&sien, &h.p.code(), &[]).await.unwrap();
            muets.push((sien, liaison));
        }
        let cinquieme = frapper(&b, &h.p.code(), &trame(&Paquet::Fiche(None))).await;
        let refuse = match cinquieme {
            None => true,
            Some((conn, ..)) => tokio::time::timeout(Duration::from_secs(2), conn.closed()).await.is_ok(),
        };
        assert!(refuse, "le cinquieme passe");
        let t = Instant::now();
        for (_, (conn, ..)) in &muets {
            assert!(tokio::time::timeout(Duration::from_secs(14), conn.closed()).await.is_ok(), "un muet est encore la");
        }
        println!("muets coupes en {:?}", t.elapsed());
    });
    assert!(fiche(&h.p.code(), &Route::default()).is_ok());
}
