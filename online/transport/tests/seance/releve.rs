// SPDX-License-Identifier: GPL-3.0-or-later
//! L'hote s'en va : la main passe toute seule, vite, au mieux place. Et lui revient quand il veut, sans nouveau code.
use super::*;
use hnh_online::ordre::MARQUE;
use hnh_online::{code, reprise};

/// Ce qu'un joueur attend au plus quand il quitte sa partie ou ferme son jeu.
const DEUX_SECONDES: Duration = Duration::from_secs(2);

/// Un hote et ses invites, tous relies ; chacun peut prendre la suite.
fn partie(n: usize) -> Vec<Pc> {
    let mut v = vec![Pc::hote_de(Genre::Code, None)];
    for nom in ["B", "C", "D"].iter().take(n - 1) {
        let pc = Pc::invite(v[0].p.code(), nom, &SecretKey::generate());
        pc.attendre("dedans", |p| p.phase() == DEDANS);
        v.push(pc);
    }
    prets(&v);
    v
}

/// Tous relies, tous d'accord pour la suite, et l'hote le sait.
fn prets(v: &[Pc]) {
    for pc in v {
        pc.p.autoriser_relais(true);
        pc.attendre("tous les autres", |p| p.vus().len() == v.len() - 1);
    }
    se_voient(v);
    // Chacun redit toutes les deux secondes comment il va.
    jouer(v, |_| 25, Duration::from_millis(4_300));
    v.iter().for_each(Pc::oublier);
}

/// Chacun joue, `rythme(i)` millisecondes entre deux de ses etats.
fn jouer(v: &[Pc], rythme: impl Fn(usize) -> u64 + Sync, duree: Duration) {
    std::thread::scope(|s| {
        for (i, pc) in v.iter().enumerate() {
            let rythme = &rythme;
            s.spawn(move || {
                let t = Instant::now();
                while t.elapsed() < duree {
                    let _ = pc.p.poser_etat(&HnhEtat { temps_ms: pc.p.ms() as u32, sante: 100, ..HnhEtat::default() });
                    std::thread::sleep(Duration::from_millis(rythme(i)));
                }
            });
        }
    });
}

/// « Quitter », dans F4 : qui a la main, au bout de combien de temps, et quand l'ancien hote est vraiment dehors.
fn partir(v: &[Pc], de: usize) -> (usize, Duration, Duration) {
    let t = Instant::now();
    assert!(v[de].p.sortir_du_salon());
    let (mut suite, mut sorti) = (None, None);
    loop {
        if suite.is_none() {
            suite = (0..v.len()).find(|&i| i != de && v[i].p.phase() == HOTE).map(|i| (i, t.elapsed()));
        }
        if sorti.is_none() && v[de].p.finie() && v[de].p.phase() == COUPE {
            sorti = Some(t.elapsed());
        }
        if let (Some((qui, en)), Some(sorti)) = (suite, sorti) {
            return (qui, en, sorti);
        }
        assert!(t.elapsed() < Duration::from_secs(15), "personne : {:?}", v.iter().map(|pc| pc.p.statut()).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Une seule partie : un hote, les autres dedans, tous se voient, et ce que l'un prend, tous le savent.
fn une_seule_partie(v: &[&Pc], jeton: u32) {
    let t = Instant::now();
    let bien = |pc: &&Pc| pc.p.presents().count_ones() as usize == v.len() && matches!(pc.p.phase(), HOTE | DEDANS);
    while !v.iter().all(bien) {
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", v.iter().map(|pc| (pc.p.statut(), pc.p.presents())).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(v.iter().filter(|pc| pc.p.phase() == HOTE).count(), 1);
    for (i, pc) in v.iter().enumerate() {
        un_jeton(jeton + i as u32, pc, v);
    }
}

fn dossier() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(MARQUE), "").unwrap();
    d
}

/// A deux, trois et quatre : la partie continue chez un ami, et l'hote est dehors en moins de deux secondes.
#[test]
fn quitter_passe_la_main() {
    for n in 2..=4 {
        let v = partie(n);
        un_jeton(1, &v[n - 1], &v.iter().collect::<Vec<_>>());
        v.iter().for_each(Pc::oublier);
        let (qui, en, sorti) = partir(&v, 0);
        let restent: Vec<&Pc> = v[1..].iter().collect();
        une_seule_partie(&restent, 10);
        // Ce que chaque ami a attendu : le mot que son jeu ecrit dans son journal.
        let arrets: Vec<u64> = restent.iter().map(|pc| lire_ligne(&pc.recoit("hote\treleve", "voulu=true")).unwrap().1["ms"].as_u64().unwrap()).collect();
        println!("a {n} : la main en {} ms, l'ancien hote dehors en {} ms, la partie arretee {arrets:?} ms chez les amis", en.as_millis(), sorti.as_millis());
        assert!(qui > 0 && en < DEUX_SECONDES && sorti < DEUX_SECONDES && arrets.iter().all(|&a| a < 1_000), "{en:?} {sorti:?} {arrets:?}");
        restent[0].demande("jetons\tprendre\tn=1");
        restent[0].recoit("refus\tjeton.pris", "");
    }
}

/// Un ami dont le jeu vient de se figer ne retient personne : la main va au suivant, dans les memes deux secondes. Lui n'a rien entendu : il ne prend
/// jamais une deuxieme partie, et il lit chez qui aller.
#[test]
fn un_ami_fige_ne_retient_personne() {
    // Reveille aussitot, il lit que la main a passe, et suit les autres sans code.
    let v = partie(4);
    v[1].p.figer_pour_essai(true);
    let (qui, en, sorti) = partir(&v, 0);
    assert!(qui != 1 && en < DEUX_SECONDES && sorti < DEUX_SECONDES, "{qui} {en:?} {sorti:?}");
    v[1].p.figer_pour_essai(false);
    v[1].attendre("il suit les autres", |p| p.phase() == DEDANS);
    une_seule_partie(&[&v[1], &v[2], &v[3]], 10);

    // Reveille longtemps apres, il ne sait plus que chercher : il lit ou aller.
    let v = partie(4);
    v[1].p.figer_pour_essai(true);
    let (qui, en, sorti) = partir(&v, 0);
    println!("un ami fige : la main en {} ms, l'ancien hote dehors en {} ms", en.as_millis(), sorti.as_millis());
    assert!(qui != 1 && en < DEUX_SECONDES && sorti < DEUX_SECONDES, "{qui} {en:?} {sorti:?}");
    std::thread::sleep(Duration::from_millis(3_000));
    v[1].p.figer_pour_essai(false);
    let t = Instant::now();
    while v[1].a_lu("annonce\thote.ailleurs", "").is_none() {
        assert!(t.elapsed() < Duration::from_secs(30) && v[1].p.phase() != HOTE, "{:?}", v[1].p.statut());
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("un ami fige : il lit ou aller {} ms apres son reveil", t.elapsed().as_millis());
    une_seule_partie(&[&v[2], &v[3]], 10);
    assert_ne!(v[1].p.phase(), HOTE);
}

/// Tous figes : l'hote n'attend pas davantage. Une partie finie, pas un hote bloque.
#[test]
fn tous_figes_l_hote_part_quand_meme() {
    let v = partie(3);
    v[1..].iter().for_each(|pc| pc.p.figer_pour_essai(true));
    let t = Instant::now();
    assert!(v[0].p.sortir_du_salon());
    v[0].attendre("dehors", |p| p.finie() && p.phase() == COUPE);
    println!("tous figes : l'hote dehors en {} ms", t.elapsed().as_millis());
    assert!(t.elapsed() < DEUX_SECONDES, "{:?}", t.elapsed());
}

/// Ce que son jeu lui a annonce, sans les phrases.
fn annonces(pc: &Pc) -> Vec<String> {
    pc.lire();
    pc.lues.lock().unwrap().iter().filter(|l| l.starts_with("annonce")).filter_map(|l| l.split('\t').nth(1).map(str::to_owned)).collect()
}

/// L'hote s'en va pendant que le PC de tous ses amis rame, de zero a deux secondes et demie. Il part a l'heure, et la partie a toujours quelqu'un : celui
/// a qui il la laisse la tient des qu'il lit ce mot, meme si l'hote n'est plus la pour l'attendre.
#[test]
fn des_amis_lents_gardent_la_partie() {
    let essais: Vec<(usize, u64)> = [2, 3].into_iter().flat_map(|n| (0..=25).map(move |k| (n, k * 100))).collect();
    let (prochain, perdues, tard) = (std::sync::atomic::AtomicUsize::new(0), Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| while let Some(&(n, lent)) = essais.get(prochain.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
                let v = partie(n);
                v[1..].iter().for_each(|pc| pc.p.figer_pour_essai(true));
                let t = Instant::now();
                assert!(v[0].p.sortir_du_salon());
                let (mut reveil, mut main, mut sorti) = (false, None, None);
                while t.elapsed() < Duration::from_secs(10) && (main.is_none() || sorti.is_none()) {
                    if !reveil && t.elapsed() >= Duration::from_millis(lent) {
                        v[1..].iter().for_each(|pc| pc.p.figer_pour_essai(false));
                        reveil = true;
                    }
                    main = main.or_else(|| v[1..].iter().any(|pc| pc.p.phase() == HOTE).then(|| t.elapsed()));
                    sorti = sorti.or_else(|| (v[0].p.finie() && v[0].p.phase() == COUPE).then(|| t.elapsed()));
                    std::thread::sleep(Duration::from_millis(1));
                }
                if sorti.is_none_or(|x| x >= DEUX_SECONDES) {
                    tard.lock().unwrap().push((n, lent, sorti));
                }
                if main.is_some() {
                    une_seule_partie(&v[1..].iter().collect::<Vec<_>>(), 10);
                } else {
                    println!("a {n}, {lent} ms de lenteur : personne ; les amis lisent {:?}", v[1..].iter().map(|pc| (pc.p.statut(), annonces(pc))).collect::<Vec<_>>());
                    perdues.lock().unwrap().push((n, lent));
                }
            });
        }
    });
    let (perdues, tard) = (perdues.into_inner().unwrap(), tard.into_inner().unwrap());
    println!("{} departs avec des amis lents, la main perdue {} fois, l'hote parti trop tard {} fois", essais.len(), perdues.len(), tard.len());
    assert!(perdues.is_empty() && tard.is_empty(), "perdues {perdues:?}, trop tard {tard:?}");
}

/// Le premier arrive rame, le second non : c'est lui qui prend la suite.
#[test]
fn la_main_va_au_jeu_le_plus_fluide() {
    let v = partie(3);
    jouer(&v, |i| if i == 1 { 125 } else { 25 }, Duration::from_millis(5_200));
    let (qui, _, sorti) = partir(&v, 0);
    assert_eq!(qui, 2, "le jeu de l'autre ne donne que huit etats par seconde");
    assert!(sorti < DEUX_SECONDES);
    une_seule_partie(&[&v[1], &v[2]], 10);
}

/// L'ancien hote revient par « Reprendre » : sans nouveau code, sans que personne ait a dire oui, et avec tout ce qui s'est passe sans lui.
#[test]
fn l_ancien_hote_revient_sans_code() {
    for genre in [Genre::Code, Genre::Invitation] {
        let (d, cle) = (dossier(), SecretKey::generate());
        let h = Pc::chez(Some(d.path()), Ordre { genre, ..ordre(Faire::Creer, None) }, "A", &cle);
        h.recoit("invitation\tprete", "numero=1");
        let mut v = vec![h];
        for nom in ["B", "C"] {
            v.push(Pc::invite(v[0].p.code(), nom, &SecretKey::generate()));
            if genre == Genre::Invitation {
                v[0].laisse_entrer();
            }
            v.last().unwrap().attendre("dedans", |p| p.phase() == DEDANS);
        }
        prets(&v);
        un_jeton(1, &v[0], &v.iter().collect::<Vec<_>>());
        let vieux = v[0].p.code();
        let (qui, ..) = partir(&v, 0);
        let (o, _) = reprise::lire(d.path()).expect("de quoi revenir");
        assert_eq!((o.faire, o.places, o.reprise), (Faire::Rejoindre, 4, false));
        let garde = o.code.clone().unwrap();
        let i = code::lire(&garde).unwrap();
        assert!(garde != vieux && i.adresse.id == iroh::PublicKey::from_bytes(&v[qui].p.moi().0).unwrap() && i.secret == [0; 16], "une adresse, pas un code");
        une_seule_partie(&[&v[1], &v[2]], 10);
        v[1..].iter().for_each(Pc::oublier);

        // Cette adresse, sans la cle de quelqu'un de la partie, n'ouvre rien.
        let autre = Pc::invite(garde.clone(), "X", &SecretKey::generate());
        autre.attendre("dehors", |p| matches!(p.statut(), Statut::Refuse(_)));

        let t = Instant::now();
        let a = Pc::chez(Some(d.path()), Ordre { reprise: true, ..o.clone() }, "A", &cle);
        a.attendre("de retour", |p| p.phase() == DEDANS);
        println!("{genre:?} : de retour en {} ms", t.elapsed().as_millis());
        assert!(v[qui].a_lu("entree\tdemande", "").is_none(), "personne n'a eu a repondre");
        v[qui].recoit("hote\tretour", "");
        v[qui].recoit("joueur\tla\t", "role=\"membre");
        let tous = [&a, &v[1], &v[2]];
        une_seule_partie(&tous, 20);
        for n in [1, 10, 11] {
            a.recoit("jetons\tpris", &format!("n={n}"));
        }
        // Le meme chemin reste garde tant qu'il joue ; quand il quitte en invite, il n'y a plus rien a reprendre.
        a.attendre("sa place gardee", |_| reprise::lire(d.path()).is_some_and(|(o, _)| o.faire == Faire::Rejoindre));
        a.p.quitter();
        a.attendre("oubliee", |_| reprise::lire(d.path()).is_none());
    }
}

/// Fait sortir, l'ancien hote ne revient pas par la : la porte dit non.
#[test]
fn sorti_il_ne_revient_pas() {
    let (d, cle) = (dossier(), SecretKey::generate());
    let h = Pc::chez(Some(d.path()), Ordre { genre: Genre::Code, ..ordre(Faire::Creer, None) }, "A", &cle);
    h.recoit("invitation\tprete", "numero=1");
    let b = Pc::invite(h.p.code(), "B", &SecretKey::generate());
    b.attendre("dedans", |p| p.phase() == DEDANS);
    let v = [h, b];
    prets(&v);
    partir(&v, 0);
    let o = Ordre { reprise: true, ..reprise::lire(d.path()).unwrap().0 };
    let a = Pc::chez(None, o.clone(), "A", &cle);
    a.attendre("de retour", |p| p.phase() == DEDANS);
    v[1].demande(&format!("joueur\tsortir\tplace={}", a.p.place()));
    a.attendre("dehors", |p| matches!(p.statut(), Statut::Refuse(_)));
    let encore = Pc::chez(None, o, "A", &cle);
    encore.attendre("la porte fermee", |p| matches!(p.statut(), Statut::Refuse(t) if t.contains("ne te laisse pas entrer")));
}

/// Quelqu'un frappe pendant que l'hote s'en va, a tous les moments : il suit la main, ou lit un refus clair. Jamais deux parties.
#[test]
fn partir_pendant_une_arrivee() {
    for avance in [0, 15, 40, 80, 150, 300] {
        let mut v = partie(3);
        let code = v[0].p.code();
        let d = Pc::invite(code, "D", &SecretKey::generate());
        std::thread::sleep(Duration::from_millis(avance));
        let (qui, en, sorti) = partir(&v, 0);
        // Il insiste quinze secondes chez l'ancien hote, comme avant, puis il lit un refus.
        d.patienter(25, "dedans ou refuse", |p| p.phase() == DEDANS && p.presents().count_ones() == 3 || p.phase() == PERDU);
        let suivi = d.p.phase() == DEDANS;
        println!("arrivee {avance} ms avant : {}, main {} ms, dehors {} ms", if suivi { "il suit" } else { "refuse" }, en.as_millis(), sorti.as_millis());
        assert!(en < DEUX_SECONDES && sorti < DEUX_SECONDES && qui > 0, "{en:?} {sorti:?}");
        if suivi {
            v.push(d);
        } else {
            println!("  il lit : {:?}", d.p.statut());
            assert!(!matches!(d.p.statut(), Statut::Rejoint | Statut::Reconnexion), "{:?}", d.p.statut());
        }
        une_seule_partie(&v[1..].iter().collect::<Vec<_>>(), 10);
    }
}

/// Un ami frappe pendant que l'hote s'en va, a chaque milliseconde ou les deux se croisent. Quel que soit l'instant, quelqu'un tient la partie, dans les
/// memes deux secondes : une arrivee ne fait jamais perdre la main. `HNH_ESSAI_ARRIVEES=0-120` : une autre plage, a la demande.
#[test]
fn une_arrivee_ne_fait_pas_perdre_la_main() {
    let plage = std::env::var("HNH_ESSAI_ARRIVEES").unwrap_or_else(|_| "24-55".into());
    let (premier, dernier) = plage.split_once('-').map(|(a, b)| (a.parse::<u64>().unwrap(), b.parse::<u64>().unwrap())).unwrap();
    let (prochain, perdues) = (std::sync::atomic::AtomicU64::new(premier), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| loop {
                let avance = prochain.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if avance > dernier {
                    return;
                }
                let v = partie(3);
                let _d = Pc::invite(v[0].p.code(), "D", &SecretKey::generate());
                std::thread::sleep(Duration::from_millis(avance));
                let t = Instant::now();
                v[0].p.sortir_du_salon();
                let (mut main, mut sorti) = (None, None);
                while t.elapsed() < Duration::from_secs(4) && (main.is_none() || sorti.is_none()) {
                    main = main.or_else(|| v[1..].iter().any(|pc| pc.p.phase() == HOTE).then(|| t.elapsed().as_millis()));
                    sorti = sorti.or_else(|| (v[0].p.finie() && v[0].p.phase() == COUPE).then(|| t.elapsed().as_millis()));
                    std::thread::sleep(Duration::from_millis(1));
                }
                let bien = main.is_some_and(|m| m < 2_000) && sorti.is_some_and(|x| x < 2_000);
                if !bien || main.is_some_and(|m| m > 300) {
                    v[0].lire();
                    let dits: Vec<_> = v[0].lues.lock().unwrap().iter().filter(|l| l.starts_with("annonce")).cloned().collect();
                    println!("arrivee {avance} ms avant : main {main:?}, dehors {sorti:?} ; il lit {dits:?}");
                }
                if !bien {
                    perdues.lock().unwrap().push(avance);
                }
            });
        }
    });
    let perdues = perdues.into_inner().unwrap();
    println!("{} arrivees, la main perdue {} fois", dernier - premier + 1, perdues.len());
    assert!(perdues.is_empty(), "{perdues:?}");
}

/// Il vient a peine d'entrer quand l'hote s'en va. Les autres PC l'ont appris a l'instant : le nouvel hote le laisse entrer quand meme, et l'ancien, en
/// partant, ne le met pas dehors.
#[test]
fn a_peine_entre_il_suit() {
    for avance in [0, 10, 20, 30, 45, 60] {
        let mut v = vec![Pc::hote_de(Genre::Code, None)];
        for nom in ["B", "C"] {
            let pc = Pc::invite(v[0].p.code(), nom, &SecretKey::generate());
            pc.p.autoriser_relais(true);
            pc.attendre("dedans", |p| p.phase() == DEDANS);
            v.push(pc);
        }
        v[0].p.autoriser_relais(true);
        std::thread::sleep(Duration::from_millis(400));
        let d = Pc::invite(v[0].p.code(), "D", &SecretKey::generate());
        d.recoit("etat\tneuf", "");
        std::thread::sleep(Duration::from_millis(avance));
        partir(&v, 0);
        d.attendre("il suit", |p| p.phase() == DEDANS && p.place_hote() != 0 || p.phase() == PERDU);
        assert_eq!(d.p.phase(), DEDANS, "entre {avance} ms avant : {:?}", d.p.statut());
        v.push(d);
        une_seule_partie(&v[1..].iter().collect::<Vec<_>>(), 10);
    }
}

/// Dans une campagne, un simple invite ne pourrait pas continuer seul : la fin de l'hote est la sienne. Mais la main est passee : meme si son PC ramait a cet
/// instant, il lit d'abord chez qui elle est, et il suit.
#[test]
fn un_simple_invite_qui_rame_suit() {
    let d = tempfile::tempdir().unwrap();
    let [la, lb, lc] = ["a", "b", "c"].map(|n| d.path().join(n));
    [&la, &lb, &lc].into_iter().for_each(|d| std::fs::create_dir(d).unwrap());
    let (a, b) = (SecretKey::generate(), SecretKey::generate());
    let chez_a = Coffre::ouvrir(&la.join("campagnes"), joueur(&a)).unwrap();
    let id = chez_a.creer("Nos soirées", "A", &ordre(Faire::Creer, None).exigences, maintenant()).unwrap().campagne;
    let h = avec_dossier(&la, Ordre { campagne: Some(id), ..ordre(Faire::Creer, None) }, &a);
    h.recoit("invitation\tprete", "numero=1");
    let i = avec_dossier(&lb, ordre(Faire::Rejoindre, Some(h.p.code())), &b);
    h.laisse_entrer();
    i.attendre("dedans", |p| p.phase() == DEDANS);
    h.demande(&format!("campagne\tinviter\tjoueur=\"{}\tnom=\"B\trole=\"membre", joueur(&b)));
    i.recoit("campagne\tinvitation", "nom=\"B");
    i.demande("campagne\taccepter");
    h.recoit("campagne\tmembre", &joueur(&b).to_string());
    h.oublier();
    let c = avec_dossier(&lc, ordre(Faire::Rejoindre, Some(h.p.code())), &SecretKey::generate());
    let l = h.recoit("entree\tdemande", "");
    h.demande(&format!("entree\toui\tid=\"{}\trole=\"invite", lire_ligne(&l).unwrap().1["id"].as_str().unwrap()));
    for pc in [&h, &i, &c] {
        pc.p.autoriser_relais(true);
        pc.attendre("les deux autres", |p| p.vus().len() == 2);
    }
    std::thread::sleep(Duration::from_millis(400));
    // Une ligne attend son jeu ; il met une seconde a la lire, et rien n'avance chez lui pendant ce temps.
    c.oublier();
    c.demande("rien\tdu_tout");
    std::thread::sleep(Duration::from_millis(100));
    std::thread::scope(|s| {
        s.spawn(|| c.p.ligne(|_| {
            c.demande("rien\tdu_tout");
            std::thread::sleep(Duration::from_secs(1));
            (true, ())
        }).expect("une ligne attendait"));
        std::thread::sleep(Duration::from_millis(50));
        assert!(h.p.sortir_du_salon());
    });
    i.attendre("B tient la partie", |p| p.phase() == HOTE);
    c.attendre("il suit", |p| p.phase() == DEDANS && p.place_hote() == 1 || p.phase() == PERDU);
    assert_eq!(c.p.phase(), DEDANS, "{:?}", c.p.statut());
    i.demande("chat\tdire\ttexte=\"La suite est ici");
    c.recoit("chat\tdit", "texte=\"La suite est ici");
}

/// La main qui passe toute seule n'ouvre rien : la regle de chaque PC est la meme avant, pendant et apres.
#[test]
fn les_droits_ne_suivent_pas_la_main() {
    let regle = |oui| if oui { Permis(|_| true) } else { Permis(|_| false) };
    for premier in [true, false] {
        let d = dossier();
        let cle = SecretKey::generate();
        let o = || Ordre { genre: Genre::Code, ..ordre(Faire::Creer, None) };
        let a = Pc::avec(Some(d.path()), o(), "A", &cle, vec![], regle(premier));
        a.recoit("invitation\tprete", "numero=1");
        a.recoit("droits\tmoi", &format!("mods={premier}"));
        let b = Pc::avec(None, ordre(Faire::Rejoindre, Some(a.p.code())), "B", &SecretKey::generate(), vec![], regle(!premier));
        b.attendre("dedans", |p| p.phase() == DEDANS);
        let v = [a, b];
        prets(&v);
        assert!(v[1].a_lu("droits\tmoi", "mods=true").is_none());
        partir(&v, 0);
        let [a, b] = v;
        // Des que A s'en va : plus rien chez lui. Chez B : sa propre regle, pas celle de A.
        a.recoit("droits\tmoi", "mods=false");
        b.recoit("droits\tmoi", &format!("mods={}", !premier));
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(b.a_lu("droits\tmoi", "mods=true").is_some(), !premier);

        // A revient en invite : rien, quelle que soit sa regle.
        let o = Ordre { reprise: true, ..reprise::lire(d.path()).unwrap().0 };
        drop(a);
        let a = Pc::avec(Some(d.path()), o, "A", &cle, vec![], regle(premier));
        a.attendre("de retour", |p| p.phase() == DEDANS);
        a.recoit("droits\tmoi", "mods=false");
        std::thread::sleep(Duration::from_millis(600));
        assert!(a.a_lu("droits\tmoi", "mods=true").is_none());
        // B s'en va a son tour : A tient de nouveau la partie, avec sa regle a lui.
        let v = [a, b];
        prets(&v);
        partir(&v, 1);
        v[0].recoit("droits\tmoi", &format!("mods={premier}"));
        assert_eq!(v[0].a_lu("droits\tmoi", "mods=true").is_some(), premier);
        v[1].recoit("droits\tmoi", "mods=false");
    }
}

/// La fenetre se ferme : l'appel rend la main quand tout est dit, et jamais apres deux secondes.
#[test]
fn fermer_le_jeu_est_borne() {
    let fermer = |pc: &Pc| {
        let t = Instant::now();
        (pc.p.fermer_le_jeu(DEUX_SECONDES), t.elapsed())
    };
    let v = partie(3);
    let (tout_dit, en) = fermer(&v[0]);
    println!("hote : ferme en {} ms", en.as_millis());
    assert!(tout_dit && en < DEUX_SECONDES);
    une_seule_partie(&[&v[1], &v[2]], 10);
    let invite = v[1..].iter().find(|pc| pc.p.phase() == DEDANS).unwrap();
    let (tout_dit, en) = fermer(invite);
    println!("invite : ferme en {} ms", en.as_millis());
    assert!(tout_dit && en < DEUX_SECONDES);
    let seul = v[1..].iter().find(|pc| pc.p.phase() == HOTE).unwrap();
    seul.attendre("seul", |p| p.presents().count_ones() == 1);
    let (tout_dit, en) = fermer(seul);
    println!("seul : ferme en {} ms", en.as_millis());
    assert!(tout_dit && en < DEUX_SECONDES);
    // Personne ne repond : borne quand meme.
    let v = partie(3);
    v[1..].iter().for_each(|pc| pc.p.figer_pour_essai(true));
    let (_, en) = fermer(&v[0]);
    println!("tous figes : ferme en {} ms", en.as_millis());
    assert!(en < DEUX_SECONDES + Duration::from_millis(100), "{en:?}");
}

/// Sans le reglage du launcher, rien ne change : l'hote part tout de suite, et ses amis choisissent.
#[test]
fn coupee_par_le_reglage() {
    let v = partie(3);
    v[0].p.autoriser_relais(false);
    assert!(!v[0].p.sortir_du_salon());
    for pc in &v[1..] {
        pc.recoit("annonce\thote.parti", "");
        assert_eq!(pc.p.phase(), REJOINT);
    }
}
