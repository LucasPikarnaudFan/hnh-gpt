//! HNH : les listes prêtes d'un envoi envoyées avant sa suite ([`super::finish_en_avance`], `LARP_HNH_TETE_EN_AVANCE`).
//! Sans la carte : ce qui part devant, puis derrière, est-ce bien l'envoi entier, dans l'ordre, une fois ?

use super::upload_tests::closed_list;
use super::*;
use crate::host::hnh_tete::{Avance, Refus};
use std::time::Duration;

/// Assez de mots à traduire pour que l'attente cache toujours une tête ; et trop peu.
const LONG: u64 = 1 << 40;
const COURT: u64 = 16;

/// Une liste du jeu fermée, écrite et pas encore traduite, son enregistrement, et la liste à nous où il va.
struct Liste {
    rec: Arc<Recording>,
    a_nous: usize,
    du_jeu: Box<List>,
}

impl Liste {
    fn neuve(mots: u64) -> Self {
        let rec = Arc::new(Recording::new(0));
        let a_nous = Box::into_raw(closed_list()) as usize;
        {
            let mut inner = held(&rec.inner);
            inner.back = a_nous;
            inner.scheduled = true;
            inner.chunks.push(vec![CLOSE]);
            inner.advance(&rec.handed);
        }
        rec.back_ptr.store(a_nous, Release);
        rec.handed_words.store(mots, Release);
        let mut du_jeu = closed_list();
        du_jeu.object = Object::new(&THIN_FUNCTIONS);
        held(&du_jeu.thin).recording = Some(rec.clone());
        Self { rec, a_nous, du_jeu }
    }

    fn nom(&mut self) -> This {
        (&raw mut *self.du_jeu).cast_const().cast()
    }

    fn traduire(&self) {
        assert!(self.rec.run(false).is_none());
        assert!(self.rec.done());
    }

    /// Traduite, mais sans liste à nous (la carte n'en a plus donné) : l'envoi la saute.
    fn perdre(&mut self) {
        self.rendre();
    }

    fn rendre(&mut self) {
        held(&self.rec.inner).back = 0;
        self.rec.back_ptr.store(0, Release);
        if self.a_nous != 0 {
            // SAFETY: faite dans `neuve`, rendue une fois, et plus aucun fil ne la lit.
            unsafe { drop(Box::from_raw(self.a_nous as *mut List)) };
            self.a_nous = 0;
        }
    }
}

impl Drop for Liste {
    fn drop(&mut self) {
        self.rendre();
    }
}

/// Ce que rend [`finish_en_avance`] sur un autre fil, avec les têtes qu'il a proposées : `refus(n)` répond à la
/// n-ième. Pendant ce temps, `ici` traduit. Toute liste proposée doit être déjà traduite.
fn finir(
    closed: Closed,
    refus: impl Fn(usize) -> Option<Refus> + Send,
    ici: impl FnOnce(),
) -> (Vec<Vec<usize>>, Vec<usize>, usize) {
    let enregistrees: Vec<Arc<Recording>> = closed.slots.iter().flatten().cloned().collect();
    let parti = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let parti = &parti;
        let fil = scope.spawn(move || {
            parti.store(true, Release);
            let mut tetes: Vec<Vec<usize>> = Vec::new();
            let (listes, _tenues, parties) = finish_en_avance(closed, &mut |avance| {
                let Avance::Tete(tete) = avance else { panic!("les morceaux sont coupés") };
                // (Lu ici : la liste en retard peut finir entre la décision d'envoyer et ce moment.)
                let traduite = |l: This| enregistrees.iter().any(|rec| rec.back() == l && rec.done());
                assert!(tete.iter().all(|&l| traduite(l)), "une liste part avant d'être traduite");
                tetes.push(tete.iter().map(|&l| l as usize).collect());
                refus(tetes.len()).map_or(Ok(()), Err)
            });
            (tetes, listes.into_iter().map(|l| l as usize).collect(), parties)
        });
        // (Sur un PC chargé, ce fil attend son tour : la course commence avec lui.)
        while !parti.load(Acquire) {
            std::thread::yield_now();
        }
        ici();
        fil.join().unwrap()
    })
}

#[test]
fn tete_et_suite_font_l_envoi_entier() {
    let mut graine = 0x9E37_79B9_7F4A_7C15_u64;
    let mut tirer = |n: u64| {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        graine % n
    };
    // Combien de fois : une tête partie, refusée, un double, une première liste en retard, une liste perdue devant.
    let mut vus = [0u32; 5];
    for tour in 0..600 {
        let n = 2 + tirer(9) as usize;
        let mut cas: Vec<Liste> = (0..n).map(|_| Liste::neuve(LONG)).collect();
        for liste in &mut cas {
            if tirer(5) < 3 {
                liste.traduire();
                if tirer(6) == 0 {
                    liste.perdre();
                }
            }
        }
        let mut places: Vec<usize> = (0..n).collect();
        let double = tirer(8) == 0;
        if double {
            places.push(tirer(n as u64) as usize);
        }
        let noms: Vec<This> = places.iter().map(|&i| cas[i].nom()).collect();
        let entier: Vec<usize> = places.iter().map(|&i| cas[i].a_nous).filter(|&l| l != 0).collect();
        let pretes = cas.iter().take_while(|l| l.rec.done()).count();
        let en_retard: Vec<usize> = (0..n).filter(|&i| !cas[i].rec.done()).collect();
        let accepte = tirer(4) != 0;
        let patience = Duration::from_micros(tirer(4) * 150);
        let (tetes, listes, parties) =
            finir(close(&noms), move |_| (!accepte).then_some(Refus::Retenue), || {
                let debut = std::time::Instant::now();
                while debut.elapsed() < patience {
                    std::hint::spin_loop();
                }
                // (Dans un autre ordre que celui de l'envoi.)
                for &i in en_retard.iter().rev() {
                    cas[i].traduire();
                }
            });
        assert_eq!(listes, entier, "tour {tour} : les listes rendues sont celles de l'envoi, dans l'ordre");
        assert!(parties <= listes.len());
        for tete in &tetes {
            assert!(!tete.is_empty());
            // (Ou l'envoi entier, si la liste en retard a fini juste avant : la suite est vide, et rien d'autre ne part.)
            assert!(tete.len() <= entier.len(), "tour {tour} : plus de listes que l'envoi");
            assert_eq!(tete[..], entier[..tete.len()], "tour {tour} : une tête est le début de l'envoi");
        }
        if accepte {
            assert!(tetes.len() <= 1, "tour {tour} : une seule tête par envoi");
            assert_eq!(parties, tetes.first().map_or(0, Vec::len), "tour {tour} : la suite commence où la tête finit");
        } else {
            assert_eq!(parties, 0, "tour {tour} : refusée, rien n'est parti");
        }
        if double {
            assert!(tetes.is_empty(), "tour {tour} : une liste nommée deux fois ne se coupe pas");
        }
        vus[0] += u32::from(parties != 0);
        vus[1] += u32::from(!accepte && !tetes.is_empty());
        vus[2] += u32::from(double);
        vus[3] += u32::from(pretes == 0 && tetes.is_empty());
        vus[4] += u32::from(parties != 0 && cas[..pretes].iter().any(|l| l.a_nous == 0));
    }
    assert!(vus.iter().all(|&v| v >= 5), "chaque cas doit se présenter : {vus:?}");
}

#[test]
fn tete_ne_part_pas_pour_une_courte_attente_ni_sans_interrupteur() {
    for (mots, avec) in [(COURT, true), (LONG, false)] {
        let mut cas = [Liste::neuve(mots), Liste::neuve(mots)];
        cas[0].traduire();
        let entier = [cas[0].a_nous, cas[1].a_nous];
        let noms = [cas[0].nom(), cas[1].nom()];
        let closed = close(&noms);
        let traduire = || {
            std::thread::sleep(Duration::from_millis(3));
            cas[1].traduire();
        };
        let listes = if avec {
            let (tetes, listes, parties) = finir(closed, |_| None, traduire);
            assert!(tetes.is_empty() && parties == 0, "l'attente qui reste ne cache pas un envoi");
            listes
        } else {
            std::thread::scope(|scope| {
                let fil = scope.spawn(move || {
                    finish(closed, true).0.into_iter().map(|l| l as usize).collect::<Vec<_>>()
                });
                traduire();
                fil.join().unwrap()
            })
        };
        assert_eq!(listes, entier);
    }
}

#[test]
fn tete_refusee_pour_un_moment_est_redemandee() {
    let mut cas = [Liste::neuve(LONG), Liste::neuve(LONG)];
    cas[0].traduire();
    let entier = [cas[0].a_nous, cas[1].a_nous];
    let noms = [cas[0].nom(), cas[1].nom()];
    let vues = AtomicU64::new(0);
    let (tetes, listes, parties) = finir(
        close(&noms),
        |n| {
            vues.store(n as u64, Release);
            (n < 3).then_some(Refus::Carte)
        },
        || {
            // La liste en retard ne finit qu'une fois la tête partie, ou jamais redemandée.
            let limite = std::time::Instant::now() + Duration::from_secs(20);
            while vues.load(Acquire) < 3 && std::time::Instant::now() < limite {
                std::thread::sleep(Duration::from_micros(200));
            }
            cas[1].traduire();
        },
    );
    assert_eq!(tetes, [[entier[0]]; 3], "la tête doit être redemandée jusqu'à partir");
    assert_eq!((listes, parties), (entier.to_vec(), 1));
}

/// Les refus de la file ([`crate::queue::en_avance`]) : ce qu'elle retient, et une liste qui attend une valeur.
#[test]
fn tete_ne_passe_pas_devant_ce_que_la_file_retient() {
    use crate::object::S_OK;
    use crate::resource::PAGEABLE_IIDS;
    if std::env::var_os("HNH_SANS_CARTE").is_none() {
        return; // (Avec la carte, les listes de cet essai n'iraient pas jusqu'à elle.)
    }
    let _seul = crate::queue::QUEUE_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let description = windows::Win32::Graphics::Direct3D12::D3D12_COMMAND_QUEUE_DESC::default();
    let (mut file, mut barriere) = (std::ptr::null(), std::ptr::null());
    assert_eq!(
        crate::queue::create(std::ptr::null(), (&raw const description).cast(), &PAGEABLE_IIDS[0], &mut file),
        S_OK
    );
    assert_eq!(crate::fence::create(std::ptr::null(), 0, 0, &crate::fence::FENCE_IIDS[0], &mut barriere), S_OK);
    let liste = closed_list();
    let nom: This = (&raw const *liste).cast();
    // Rien ne la retient : elle irait à la carte, s'il y en avait une.
    assert_eq!(crate::queue::en_avance(file, Avance::Tete(&[nom])), Err(Refus::Carte));
    // SAFETY: les entrées des files du jeu : attendre une barrière.
    assert_eq!(crate::queue::wait(file, barriere, 1), S_OK);
    assert_eq!(crate::queue::en_avance(file, Avance::Tete(&[nom])), Err(Refus::Retenue));
    crate::fence::set(barriere, 1);
    crate::queue::release_held(false, crate::queue::Releaser::Fence);
    assert_eq!(crate::queue::en_avance(file, Avance::Tete(&[nom])), Err(Refus::Carte));
    for objet in [file, barriere] {
        // SAFETY: l'entrée 2 de tout objet : le rendre.
        let rendre: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(*(*objet).table().add(2)) };
        rendre(objet);
    }
}

/// Les morceaux d'une liste attendue : tout part une fois, dans l'ordre (ce qui précède, les morceaux, ce qui en reste),
/// même donnés juste avant sa fin. La carte ne sert qu'à faire des listes à nous : la logicielle suffit.
#[test]
#[ignore = "une carte, même logicielle, LARP_HNH_TETE_EN_AVANCE=1 et LARP_HNH_MORCEAUX=1"]
fn morceaux_jamais_perdus_ni_deranges() {
    let host = crate::host::host().expect("une carte, même logicielle");
    assert!(hnh_tete::morceaux(), "les réglages de l'essai");
    let mut graine = 0xD1B5_4A32_D192_ED03_u64;
    let mut tirer = |n: u64| {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        (graine % n) as usize
    };
    // Combien de fois : une tête, des morceaux derrière des listes entières, des morceaux donnés à la fin de la liste.
    let mut vus = [0usize; 3];
    for tour in 0..400 {
        let n = 2 + tirer(5);
        let mut cas: Vec<Liste> = (0..n).map(|_| Liste::neuve(LONG)).collect();
        let attendue = tirer(n as u64);
        cas[..attendue].iter().for_each(Liste::traduire);
        let donnes: Vec<usize> = (0..n).map(|i| if i < attendue { 0 } else { tirer(4) }).collect();
        let presse = tirer(2) == 0;
        let tete_acceptee = tirer(2) == 0;
        let reveils = tirer(4);
        // Un envoi dure : ce que la liste donnerait pendant ce temps sans qu'on le demande partirait avec la suite.
        let duree = Duration::from_micros(tirer(900) as u64);
        let noms: Vec<This> = cas.iter_mut().map(Liste::nom).collect();
        let entier: Vec<usize> = cas.iter().map(|l| l.a_nous).collect();
        let closed = close(&noms);
        let mut attendu = Vec::new();
        let partis = std::thread::scope(|scope| {
            let fil = scope.spawn(move || {
                let mut partis: Vec<usize> = Vec::new();
                let (mut tetes, mut derriere, mut ensemble) = (0usize, 0usize, 1usize);
                let (listes, _tenues, gone) = finish_en_avance(closed, &mut |avance| match avance {
                    Avance::Tete(_) if !tete_acceptee => Err(Refus::Legere),
                    Avance::Tete(lists) => {
                        partis.extend(lists.iter().map(|&l| l as usize));
                        tetes += 1;
                        Ok(())
                    }
                    Avance::Demande(_) => Ok(()),
                    Avance::Morceaux(avant, morceaux) => {
                        partis.extend(avant.iter().map(|&l| l as usize));
                        partis.extend(morceaux.iter().map(|m| m.host().id() as usize));
                        derriere += usize::from(!avant.is_empty());
                        ensemble = ensemble.max(morceaux.len());
                        std::thread::sleep(duree);
                        Ok(())
                    }
                });
                partis.extend(listes[gone..].iter().map(|&l| l as usize));
                (partis, tetes, derriere, ensemble)
            });
            for (i, liste) in cas.iter().enumerate() {
                for k in 0..donnes[i] {
                    let limite = std::time::Instant::now() + Duration::from_secs(20);
                    while !liste.rec.morceaux.voulu.load(Acquire) && std::time::Instant::now() < limite {
                        std::hint::spin_loop();
                    }
                    // En jeu, chaque paquet traduit réveille le fil d'envoi sans rien lui donner : ce qui vient juste
                    // après ne doit pas se perdre.
                    for _ in 0..reveils {
                        drop(held(&liste.rec.inner));
                        liste.rec.moved.notify_all();
                        std::thread::sleep(Duration::from_micros(100));
                    }
                    let un = super::super::Detached::of_test(host.new_closed_list_for(false).unwrap());
                    attendu.push(un.host().id() as usize);
                    liste.rec.donner(vec![un]);
                    if !presse || k + 1 < donnes[i] {
                        std::thread::sleep(Duration::from_micros(300));
                    } else {
                        vus[2] += 1;
                    }
                }
                attendu.push(entier[i]);
                if i >= attendue {
                    liste.traduire();
                }
            }
            fil.join().unwrap()
        });
        let (partis, tetes, derriere, ensemble) = partis;
        assert_eq!(ensemble, 1, "tour {tour} : deux coupes d'une même liste dans un seul envoi");
        assert_eq!(partis, attendu, "tour {tour} : {n} listes, attendue {attendue}, morceaux {donnes:?}");
        vus[0] += tetes;
        vus[1] += derriere;
    }
    println!("têtes, morceaux derrière des listes entières, morceaux donnés à la fin : {vus:?}");
    assert!(vus.iter().all(|&v| v >= 20), "chaque cas doit se présenter : {vus:?}");
}

/// Un banc : ce que coûte un envoi à notre fil, de l'appel à la suite partie, entier puis avec sa tête en avance.
/// Les attentes et les durées d'envoi sont celles de la partie du 28 décembre (15h10, `attentes.py`) ; le vrai
/// code attend, réveille et décide ; préparer et traduire sont des tours à vide. Un envoi de plus coûte 0,64 à
/// 0,78 ms (mesuré) ; la part du travail qui va avec la tête ne l'est pas : plusieurs valeurs.
#[test]
#[ignore = "un banc, dix secondes, seul sur la machine"]
fn tete_banc() {
    let tourner = |ms: f64| {
        let debut = std::time::Instant::now();
        while debut.elapsed().as_secs_f64() * 1e3 < ms {
            std::hint::spin_loop();
        }
    };
    let passage = |attente: f64, envoi: f64, tete: Option<(f64, f64)>| {
        let mut cas = [Liste::neuve(1), Liste::neuve((attente * 1e6 / 260.0) as u64)];
        cas[0].traduire();
        let noms = [cas[0].nom(), cas[1].nom()];
        let closed = close(&noms);
        let depart = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let (depart, tourner) = (&depart, &tourner);
            let fil = scope.spawn(move || {
                depart.wait();
                let debut = std::time::Instant::now();
                let ms = || debut.elapsed().as_secs_f64() * 1e3;
                let mut premiere = 0.0;
                let mut reste = envoi;
                match tete {
                    None => drop(finish(closed, true)),
                    Some((part, de_plus)) => {
                        let (_, _, parties) = finish_en_avance(closed, &mut |_| {
                            let avant = std::time::Instant::now();
                            tourner(envoi * part + de_plus);
                            crate::host::hnh_tete::partie(1, avant.elapsed());
                            premiere = ms();
                            Ok(())
                        });
                        if parties != 0 {
                            reste = envoi * (1.0 - part);
                        }
                    }
                }
                tourner(reste);
                if premiere == 0.0 {
                    premiere = ms();
                }
                (premiere, ms())
            });
            depart.wait();
            tourner(attente);
            cas[1].traduire();
            fil.join().unwrap()
        })
    };
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() / 10], v[v.len() * 9 / 10])
    };
    // Par image : combien d'attentes de cette durée, et l'envoi qui suit, en ms.
    let formes = [(0.64, 0.6, 0.90), (0.45, 1.8, 0.95), (0.31, 3.0, 1.10), (0.17, 4.6, 1.40), (0.12, 8.0, 1.67)];
    for (part, de_plus) in [(0.1, 0.7), (0.2, 0.7), (0.35, 0.7)] {
        let (mut fil, mut carte) = (0.0, 0.0);
        for (fois, attente, envoi) in formes {
            // Entier et coupé en alternance.
            let mut t: [[Vec<f64>; 2]; 2] = Default::default();
            for tour in 0..80 {
                let avec = tour % 2 == 1;
                let (premiere, tout) = passage(attente, envoi, avec.then_some((part, de_plus)));
                t[usize::from(avec)][0].push(premiere);
                t[usize::from(avec)][1].push(tout);
            }
            let [[mut p0, mut t0], [mut p1, mut t1]] = t;
            let ((p0, ..), (t0, a0, b0), (p1, ..), (t1, a1, b1)) =
                (milieu(&mut p0), milieu(&mut t0), milieu(&mut p1), milieu(&mut t1));
            println!(
                "part {part:.2}, {de_plus:.2} ms de plus, attente {attente:.1} : fil {t0:.2} [{a0:.2} à {b0:.2}] -> {t1:.2} [{a1:.2} à {b1:.2}] ; première liste partie à {p0:.2} -> {p1:.2}"
            );
            fil += fois * (t0 - t1);
            carte += fois * (p0 - p1);
        }
        println!("  par image : le fil d'envoi gagne {fil:.2} ms ; les listes de tête partent {carte:.2} ms plus tôt en tout");
    }
}
