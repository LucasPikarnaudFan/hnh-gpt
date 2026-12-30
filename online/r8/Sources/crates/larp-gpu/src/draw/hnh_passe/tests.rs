use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc;
use std::sync::Barrier;

use super::super::{Picked, Picks, State};
use super::*;
use crate::hnh_essais::{Essai, forcer};

const LONGTEMPS: Duration = Duration::from_secs(20);

/// Une liste sans rien d'autre que ce qu'elle retient.
type Liste = AtomicU64;

impl Retient for Liste {
    fn depend_de_la_passe(&self, numero: u64) {
        self.fetch_max(numero, SeqCst);
    }
}

/// Sans l'essai.
const ATTEND_ICI: Option<&Liste> = None;

/// Les essais qui passent par la porte du jeu, chacun à son tour.
static SEUL: Mutex<()> = Mutex::new(());

/// Des vues que la passe écrit une par une, comme les vraies : rien ne les garde.
struct Vues(Vec<AtomicU64>);

impl Vues {
    fn neuves() -> Self {
        Self((0..512).map(|_| AtomicU64::new(0)).collect())
    }

    fn ecrire(&self, image: u64) {
        for (k, vue) in self.0.iter().enumerate() {
            vue.store(image + 1, Relaxed);
            if k % 64 == 0 {
                std::thread::yield_now();
            }
        }
    }

    /// Toutes sont au moins de l'image `image`.
    fn a_jour(&self, image: u64) -> bool {
        self.0.iter().all(|vue| vue.load(Relaxed) > image)
    }
}

/// Dix fils traduisent les listes de 400 images et les envoient, l'essai changeant au milieu d'une image :
/// une seule passe par image, et jamais une liste partie avant que toutes les vues de son image soient
/// écrites.
#[test]
fn aucune_liste_ne_part_avant_la_passe_dont_elle_depend() {
    const FILS: usize = 10;
    const IMAGES: u64 = 400;
    let (porte, vues) = (Porte::neuve(), Vues::neuves());
    let (faites, continues, parties_trop_tot) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let depart = Barrier::new(FILS);
    std::thread::scope(|s| {
        for fil in 0..FILS as u64 {
            let (porte, vues, depart) = (&porte, &vues, &depart);
            let (faites, continues, parties_trop_tot) = (&faites, &continues, &parties_trop_tot);
            s.spawn(move || {
                for image in 0..IMAGES {
                    depart.wait();
                    let sans_attendre = !(image + fil).is_multiple_of(3);
                    let liste = Liste::new(0);
                    if let Some(passe) = porte.commencer(image, sans_attendre.then_some(&liste)) {
                        assert!(!vues.a_jour(image), "faite deux fois");
                        vues.ecrire(image);
                        faites.fetch_add(1, SeqCst);
                        passe.finir();
                        assert_eq!(liste.load(SeqCst), 0, "elle a fait la sienne : rien à attendre");
                    }
                    let note = liste.load(SeqCst);
                    if note != 0 {
                        assert!(sans_attendre && note == image + 1);
                        continues.fetch_add(1, SeqCst);
                    }
                    // L'envoi.
                    assert_ne!(porte.attendre(note), Attente::Echouee);
                    if !vues.a_jour(image) {
                        parties_trop_tot.fetch_add(1, SeqCst);
                    }
                }
            });
        }
    });
    assert_eq!(parties_trop_tot.into_inner(), 0);
    assert_eq!(faites.into_inner(), IMAGES as usize);
    assert!(continues.into_inner() > 0, "aucune liste n'a trouvé la passe en cours : l'essai n'essaie rien");
}

/// La passe d'une image d'avant, encore en cours, ne suffit pas à une liste de l'image d'après : elle
/// l'attend, puis fait la sienne.
#[test]
fn la_passe_d_une_image_d_avant_ne_suffit_pas() {
    let porte = Porte::neuve();
    let avant = porte.commencer(4, ATTEND_ICI).expect("à faire");
    std::thread::scope(|s| {
        let (dire, entendre) = mpsc::channel();
        s.spawn(|| {
            let dire = dire;
            // Une liste en retard se contente de celle d'une image d'après.
            let (en_retard, liste) = (Liste::new(0), Liste::new(0));
            dire.send(porte.commencer(3, Some(&en_retard)).is_none() && en_retard.load(SeqCst) == 4).unwrap();
            let passe = porte.commencer(5, Some(&liste)).expect("celle de l'image 4 ne suffit pas");
            dire.send(porte.faite.load(Acquire) == 5 && liste.load(SeqCst) == 0).unwrap();
            passe.finir();
        });
        assert!(entendre.recv_timeout(LONGTEMPS).unwrap());
        assert!(entendre.recv_timeout(Duration::from_millis(50)).is_err(), "n'a pas attendu celle de l'image 4");
        avant.finir();
        assert!(entendre.recv_timeout(LONGTEMPS).unwrap());
    });
    assert!(porte.commencer(5, Some(&Liste::new(0))).is_none());
    assert!(porte.commencer(4, ATTEND_ICI).is_none());
}

/// Un envoi qui attend la passe de son image part dès qu'elle est finie, même si un autre fil a déjà pris la
/// porte pour celle d'après.
#[test]
fn la_passe_d_apres_ne_retarde_pas_l_envoi() {
    let mut attendues = 0;
    for _ in 0..20 {
        let porte = Porte::neuve();
        let avant = porte.commencer(4, ATTEND_ICI).expect("à faire");
        std::thread::scope(|s| {
            let (dire, entendre) = mpsc::channel();
            s.spawn(|| {
                let dire = dire;
                dire.send(porte.attendre(5)).unwrap();
            });
            assert!(entendre.recv_timeout(Duration::from_millis(5)).is_err(), "parti pendant la passe");
            avant.finir();
            let apres = porte.commencer(5, ATTEND_ICI).expect("à faire");
            match entendre.recv_timeout(LONGTEMPS) {
                Ok(Attente::Finie(_)) => attendues += 1,
                // Sur un PC chargé, son fil a pu ne partir qu'une fois la passe finie.
                autre => assert_eq!(autre, Ok(Attente::Rien)),
            }
            apres.finir();
        });
    }
    assert!(attendues > 0, "jamais arrivé, l'essai n'essaie rien");
}

/// Sans l'essai, une liste attend la fin de la passe avant de continuer, comme avant.
#[test]
fn sans_l_essai_la_liste_attend_la_fin() {
    let porte = Porte::neuve();
    let passe = porte.commencer(0, ATTEND_ICI).expect("à faire");
    std::thread::scope(|s| {
        let (dire, entendre) = mpsc::channel();
        s.spawn(|| {
            let dire = dire;
            dire.send(porte.commencer(0, ATTEND_ICI).is_none()).unwrap();
        });
        assert!(entendre.recv_timeout(Duration::from_millis(50)).is_err());
        passe.finir();
        assert!(entendre.recv_timeout(LONGTEMPS).unwrap());
    });
}

/// Le fil qui la fait échoue : une liste qui en dépend n'attend pas pour toujours, et la suivante qui en a
/// besoin la refait. Personne ne croit qu'elle est encore en cours.
#[test]
fn une_passe_qui_echoue_ne_fige_personne() {
    let porte = Porte::neuve();
    std::thread::scope(|s| {
        let (dire, entendre) = mpsc::channel();
        let (repartir, reprendre) = mpsc::channel::<()>();
        let (porte, dire2) = (&porte, dire.clone());
        let fil = s.spawn(move || {
            let _passe = porte.commencer(7, ATTEND_ICI).expect("à faire");
            dire2.send(Attente::Rien).unwrap();
            reprendre.recv_timeout(LONGTEMPS).unwrap();
            // La passe est rendue en déroulant la panique, verrou empoisonné.
            std::panic::resume_unwind(Box::new("échec voulu"));
        });
        entendre.recv_timeout(LONGTEMPS).unwrap();
        let liste = Liste::new(0);
        assert!(porte.commencer(7, Some(&liste)).is_none());
        assert_eq!(liste.load(SeqCst), 8, "en cours, elle le retient");
        s.spawn(move || dire.send(porte.attendre(8)).unwrap());
        assert!(entendre.recv_timeout(Duration::from_millis(50)).is_err(), "partie pendant la passe");
        repartir.send(()).unwrap();
        assert_eq!(entendre.recv_timeout(LONGTEMPS).unwrap(), Attente::Echouee);
        assert!(fil.join().is_err());
    });
    assert_eq!((porte.faite.load(Relaxed), porte.en_cours.load(Relaxed)), (0, 0));
    let liste = Liste::new(0);
    porte.commencer(7, Some(&liste)).expect("à refaire").finir();
    assert_eq!((liste.load(SeqCst), porte.attendre(8)), (0, Attente::Rien));
}

/// Rien à attendre pour une liste qui ne dépend d'aucune passe, même si une est en cours.
#[test]
fn une_liste_sans_passe_ne_l_attend_pas() {
    let porte = Porte::neuve();
    let _passe = porte.commencer(0, ATTEND_ICI).expect("à faire");
    assert_eq!(porte.attendre(0), Attente::Rien);
}

/// Un envoi parti sans sa passe se lit dans le journal, même si aucune passe n'a été finie depuis la ligne
/// d'avant ; et rien ne s'écrit quand rien ne s'est passé.
#[test]
fn un_echec_se_lit_toujours_dans_le_journal() {
    let mut comptes = [0; COMPTES.len()];
    assert_eq!(texte(comptes, 60.0), None);
    comptes[SANS_ELLE] = 2;
    let ligne = texte(comptes, 60.0).unwrap();
    assert!(ligne.ends_with("partis sans elle 2") && !ligne.contains("NaN") && !ligne.contains("inf"), "{ligne}");
    comptes[PASSES] = 60;
    comptes[PASSES + 1] = 60 * 3_300_000;
    comptes[SANS_ELLE] = 0;
    let ligne = texte(comptes, 60.0).unwrap();
    assert!(ligne.contains("1.00 passe par image, 3.300 ms chacune") && ligne.ends_with("partis sans elle 0"), "{ligne}");
    comptes[POURQUOI..].copy_from_slice(&[60 * 300, 60 * 4, 60 * 16, 0, 7]);
    let ligne = texte(comptes, 60.0).unwrap();
    let raisons = "une écriture du jeu 300, une vue finie 4, une copie changée 16, une passe sur toutes 0, qui montrent encore \
                   une copie remplacée 7 ; envois";
    assert!(ligne.contains(raisons), "{ligne}");
}

/// Une liste et un tas de descripteurs donnés à un autre fil, comme le jeu donne les siens à celui qui les
/// traduit et les envoie.
struct Donnes<'a>(&'a HostList, &'a crate::descriptor::Heap);

// SAFETY: un seul fil s'en sert à la fois : l'essai attend celui qui les a reçus.
unsafe impl Send for Donnes<'_> {}

impl<'a> Donnes<'a> {
    fn prendre(self) -> (&'a HostList, &'a crate::descriptor::Heap) {
        (self.0, self.1)
    }
}

/// Seul, sur la vraie carte : `larp_gpu-xxxx.exe draw::hnh_passe::tests::l_envoi_attend_la_passe --exact --ignored`
///
/// Une vraie liste arrive par le chemin d'un dessin qui choisit ses tampons par un indice, pendant qu'un
/// autre fil fait la passe de l'image. Avec l'essai elle continue, retient qu'elle en dépend, et n'est
/// envoyée qu'après, par le chemin de toutes les listes du jeu ; sans lui elle s'arrête là. Remise à zéro,
/// elle ne dépend plus de rien.
#[test]
#[ignore = "HNH : seul, sur la vraie carte"]
fn l_envoi_attend_la_passe() {
    let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("une carte Direct3D 12");
    let tas = crate::descriptor::test_view_heap();
    for tour in 0..80u64 {
        let (image, essai) = (1_000 + tour, tour % 4 != 3);
        crate::frame::begun_for_test(image);
        forcer(Essai::Passe, essai);
        let liste = host.new_list().unwrap();
        let passe = PORTE.commencer(image, None::<&HostList>).expect("à faire");
        let finie = AtomicBool::new(false);
        std::thread::scope(|s| {
            let (dire, entendre) = mpsc::channel();
            let (donnes, finie) = (Donnes(&liste, &tas), &finie);
            s.spawn(move || {
                let (liste, tas) = donnes.prendre();
                let mut etat = Box::<State>::default();
                etat.set_heaps(&[std::ptr::from_ref(tas).cast()]);
                assert_eq!(etat.heap_buffers(liste), tas.host().unwrap().strides_gpu());
                assert_eq!(finie.load(SeqCst), !essai, "arrêtée derrière la passe sans l'essai seulement");
                liste.note_gpu_work();
                liste.close();
                dire.send(liste.passe()).unwrap();
                host.execute(&[liste]);
                assert!(finie.load(SeqCst), "la liste est partie avant la fin de la passe");
            });
            if essai {
                assert_eq!(entendre.recv_timeout(LONGTEMPS).unwrap(), image + 1);
                std::thread::sleep(Duration::from_millis(tour % 4));
            } else {
                assert!(entendre.recv_timeout(Duration::from_millis(20)).is_err(), "n'a pas attendu");
            }
            finie.store(true, SeqCst);
            passe.finir();
            if !essai {
                assert_eq!(entendre.recv_timeout(LONGTEMPS).unwrap(), 0, "arrêtée jusque-là, elle n'en dépend pas");
            }
        });
        assert_eq!(liste.passe(), if essai { image + 1 } else { 0 });
        liste.release();
        assert_eq!(liste.passe(), 0);
    }
    forcer(Essai::Passe, false);
    assert_eq!((COMPTES[TARDIVES].load(Relaxed), COMPTES[SANS_ELLE].load(Relaxed)), (0, 0));
    assert_eq!((COMPTES[NOTEES].load(Relaxed), COMPTES[ARRETS].load(Relaxed)), (60, 20));
    assert!(COMPTES[ATTENTES].load(Relaxed) > 0, "aucun envoi n'a attendu : l'essai n'essaie rien");
}

/// Banc : seul, sur la vraie carte, PC au repos, essais compilés en « release » (`compiler-essais.ps1`).
/// `LARP_OBJECT_DIRECT=1 larp_gpu-xxxx.exe draw::hnh_passe::tests::banc --exact --ignored --nocapture`
///
/// Ce que coûte une passe une fois les vues relues, avec autant de copies que l'auteur de VODKA en a compté
/// (6 400) et de 0 à 1 500 vues changées depuis la dernière : la liste des copies jetée, refaite et
/// rattachée comme aujourd'hui, ou tenue à jour et rattachée. Aujourd'hui, la liste est jetée dès la
/// première vue changée : ce que coûtent les deux se lit donc sur la passe entière, vues changées comprises.
/// Chaque façon a ses propres vues, qui reçoivent les mêmes changements : aucune ne paie pour l'autre.
/// Entre deux passes les caches se remplissent d'autre chose, comme pendant une image ; chaque passe va
/// dans une autre liste, remise à zéro ensuite.
#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const COPIES: usize = 6_400;
    const VUES: usize = 80_000;
    const PASSES_DU_BANC: usize = 60;
    let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    let host = crate::host::host().expect("une carte Direct3D 12");
    // Une page chacune, dans un seul bloc que personne d'autre ne lit.
    let memoire: &'static mut [u8] = Box::leak(vec![0u8; (COPIES + 1) * 4_096].into_boxed_slice());
    let debut = (memoire.as_ptr() as usize).next_multiple_of(4_096);
    let copies: Vec<Arc<Shadow>> = (0..COPIES)
        .map(|k| {
            let (ou, octets) = (debut + k * 4_096, 4_096);
            let objet = crate::bufobj::Object::new(ou, octets, 0, 0, crate::bufobj::Heap::Coherent, false, false);
            assert!(crate::bufobj::created(&objet).is_empty());
            crate::shadow::register_object(objet);
            crate::shadow::find(ou as u64, octets as u64).expect("sa copie sur la carte")
        })
        .collect();
    let simples = copies.iter().filter(|c| c.only_held() && !c.fed() && !c.has_uploaded()).count();
    let listes: Vec<HostList> = (0..8).map(|_| host.new_list().unwrap()).collect();
    let mut froid = vec![0u8; 64 << 20];
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() * 9 / 10])
    };
    println!("{COPIES} copies ({simples} seulement gardées en vie), {VUES} vues ; en ms, médiane (9 sur 10 sous)");
    for (coeurs, ou) in [(1usize << 4, "coeur rapide"), (0xFFFF_0000, "coeurs economes")] {
        // SAFETY: le fil courant.
        unsafe { SetThreadAffinityMask(GetCurrentThread(), coeurs) };
        for changees in [0usize, 20, 300, 1_500] {
            let mut picks: [Picks<Shadow>; 2] = Default::default();
            let vue = |k: usize, tour: usize| {
                let copie = &copies[(k + tour * 7_919) % COPIES];
                let de = debut as u64 + ((k + tour * 7_919) % COPIES * 4_096) as u64;
                let bout = de + 256 * (1 + (k + tour) as u64 % 16);
                Some(Picked { copy: Some((copie.clone(), de, bout)), watch: (de, de + 4_096), entry: Some(k as u32) })
            };
            for k in 0..VUES {
                for p in &mut picks {
                    p.update(k as u32, vue(k, 0));
                }
            }
            // Les vues changées ; la liste rattachée ; la passe entière ; aujourd'hui puis tenue à jour.
            let mut temps: [[Vec<f64>; 2]; 3] = Default::default();
            for passe in 0..2 * PASSES_DU_BANC {
                let (tour, legere) = (1 + passe / 2, passe % 2 == 1);
                let picks = &mut picks[usize::from(legere)];
                for (k, o) in froid.iter_mut().enumerate().step_by(64) {
                    *o = o.wrapping_add(k as u8);
                }
                let liste = &listes[passe % listes.len()];
                let depuis = Instant::now();
                for n in 0..changees {
                    let k = (tour * 104_729 + n * 7_907) % VUES;
                    picks.update(k as u32, vue(k, tour));
                }
                let vues_changees = depuis.elapsed();
                let etendues = picks.etendues(legere);
                etendues.confier_a(liste, legere);
                if let super::super::Etendues::Pretees(flat) = etendues {
                    picks.flat = flat;
                }
                let entiere = depuis.elapsed();
                for (t, duree) in temps.iter_mut().zip([vues_changees, entiere - vues_changees, entiere]) {
                    t[usize::from(legere)].push(duree.as_secs_f64() * 1e3);
                }
                assert_eq!(picks.flat.len(), COPIES);
                liste.close();
                liste.reset();
            }
            let [[va, vl], [ra, rl], [a, l]] = temps.map(|p| p.map(|mut v| milieu(&mut v)));
            println!(
                "{ou:>15}, {changees:>5} vues changées : passe {:.3} ({:.3}) -> {:.3} ({:.3}), {:+.1} % ; dont vues {:.3} ({:.3}) -> {:.3} ({:.3}), \
                 liste rattachée {:.3} ({:.3}) -> {:.3} ({:.3})",
                a.0, a.1, l.0, l.1, 100.0 * (l.0 / a.0 - 1.0), va.0, va.1, vl.0, vl.1, ra.0, ra.1, rl.0, rl.1
            );
        }
    }
}
