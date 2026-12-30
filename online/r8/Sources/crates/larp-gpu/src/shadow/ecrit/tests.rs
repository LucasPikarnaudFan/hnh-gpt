//! HNH : les essais de la recopie jusqu'où le jeu a écrit. Aucun n'ouvre la carte, sauf celui qui dit « vraie carte ».

use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use super::*;

/// Le réglage est commun au programme : un essai à la fois.
static SEUL: Mutex<()> = Mutex::new(());

struct Allume(#[allow(dead_code)] MutexGuard<'static, ()>);

fn allumer() -> Allume {
    let seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    ALLUMEE.store(true, Relaxed);
    Allume(seul)
}

impl Drop for Allume {
    fn drop(&mut self) {
        ALLUMEE.store(false, Relaxed);
    }
}

/// Des nombres au hasard, toujours les mêmes.
struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// Une table du jeu, sa copie sur la carte, et celle qu'aurait faite l'ancien chemin : toute la table à chaque fermeture.
struct Table {
    debut: usize,
    jeu: Vec<u8>,
    carte: Vec<u8>,
    temoin: Vec<u8>,
    entiere: Entiere,
    /// Une recopie en file, pas encore faite par la carte : ses octets, et ceux de l'ancien chemin.
    file: Option<(Vec<u8>, Vec<u8>)>,
}

impl Table {
    fn neuve(debut: usize, octets: usize) -> Table {
        let (jeu, carte) = (vec![1; octets], vec![0xEE; octets]);
        Table { debut, temoin: carte.clone(), jeu, carte, entiere: Entiere::new(), file: None }
    }

    /// Le jeu écrit au hasard dans `[de, a[`.
    fn ecrire(&mut self, h: &mut Hasard, de: usize, a: usize) {
        for o in &mut self.jeu[de..a] {
            *o = h.sous(256) as u8;
        }
    }

    /// Fermée, écrite sur place ; `refus` : combien de lectures échouent. Combien d'octets sont partis.
    fn fermer(&mut self, refus: usize) -> usize {
        self.vider_la_file();
        let _fermeture = Fermeture(());
        let part = self.entiere.partie(self.debut, self.jeu.len());
        // Combien de lectures échouent encore, et si la dernière a réussi.
        let (reste, lue) = (Cell::new(refus), Cell::new(false));
        let lire = |ou: usize, vers: &mut [u8]| {
            assert_eq!(ou, self.debut);
            lue.set(reste.get() == 0);
            // Une lecture qui échoue a pu écrire des octets avant de tomber sur la page illisible.
            let n = if lue.get() { vers.len() } else { vers.len() / 2 };
            vers[..n].copy_from_slice(&self.jeu[..n]);
            reste.set(reste.get().saturating_sub(1));
            lue.get()
        };
        let partis = refermer(&self.entiere, part, self.debut, &mut self.carte, lire);
        // L'ancien chemin lit toute la table, ou met des zéros partout si elle ne se lit pas.
        if lue.get() {
            self.temoin.copy_from_slice(&self.jeu);
        } else {
            self.temoin.fill(0);
        }
        partis
    }

    /// Fermée pendant que la carte lit encore sa copie : ses octets attendent dans la file, comme le fait `owned_upload_held`.
    fn fermer_en_file(&mut self) -> usize {
        self.vider_la_file();
        let _fermeture = Fermeture(());
        let part = self.entiere.partie(self.debut, self.jeu.len());
        let octets = self.jeu[..part.unwrap_or(self.jeu.len())].to_vec();
        self.entiere.en_file(part, self.jeu.len(), true);
        let n = octets.len();
        self.file = Some((octets, self.jeu.clone()));
        n
    }

    /// Fermée sans qu'une place de recopie se trouve : rien ne part, dans l'ancien chemin non plus.
    fn fermer_sans_place(&mut self) {
        self.vider_la_file();
        let _fermeture = Fermeture(());
        let _ = self.entiere.partie(self.debut, self.jeu.len());
        self.entiere.refaite(false);
    }

    /// La carte fait la recopie en file.
    fn vider_la_file(&mut self) {
        if let Some((octets, entiere)) = self.file.take() {
            self.carte[..octets.len()].copy_from_slice(&octets);
            self.temoin.copy_from_slice(&entiere);
        }
    }

    fn pareille(&self, quand: &str) {
        let faux = self.carte.iter().zip(&self.temoin).position(|(a, b)| a != b);
        assert_eq!(faux, None, "{quand} : table de {} octets", self.jeu.len());
    }
}

/// Le jeu ouvre, écrit, dit ou ne dit pas, referme, de toutes les façons et dans tous les ordres : à chaque fermeture la carte a
/// les octets qu'elle aurait eus si toute la table était repartie.
#[test]
fn la_carte_a_les_octets_de_la_table_entiere() {
    let _allume = allumer();
    let mut h = Hasard(0x9E37_79B9_7F4A_7C15);
    let (mut en_partie, mut fermetures) = (0, 0);
    for octets in [1, 63, 64, 65, 128, 1_000, 4_096, 5_003, 70_000] {
        for k in 0..if octets > 10_000 { 6 } else { 40 } {
            let mut t = Table::neuve(0x10_0000 * (k + 1), octets);
            for _ in 0..120 {
                let ecrits = if h.sous(8) == 0 { h.sous(octets + 1) } else { h.sous(octets / 8 + 1) };
                let sorte = h.sous(12);
                let partis = match sorte {
                    // Le début seul, et le jeu dit jusqu'où : presque toujours.
                    0..=6 => {
                        t.ecrire(&mut h, 0, ecrits);
                        dire(t.debut, ecrits);
                        if sorte == 0 { t.fermer_en_file() } else { t.fermer(0) }
                    }
                    // N'importe où, sans rien dire, ou en parlant d'une autre table, ou de plus que la table.
                    7..=9 => {
                        let de = h.sous(octets);
                        t.ecrire(&mut h, de, octets);
                        match sorte {
                            7 => {}
                            8 => dire(t.debut + 64, 64),
                            _ => dire(t.debut, octets + 1),
                        }
                        let partis = t.fermer(0);
                        assert_eq!(partis, octets, "tout part");
                        partis
                    }
                    // Une page illisible, une fois ou pour de bon.
                    10 => {
                        t.ecrire(&mut h, 0, ecrits);
                        dire(t.debut, ecrits);
                        t.fermer(1 + h.sous(2))
                    }
                    // Aucune place : ces octets-là ne partent pas, et la fermeture d'après doit les porter.
                    _ => {
                        t.ecrire(&mut h, 0, ecrits);
                        dire(t.debut, ecrits);
                        t.fermer_sans_place();
                        let ecrits = h.sous(ecrits + 1);
                        t.ecrire(&mut h, 0, ecrits);
                        dire(t.debut, ecrits);
                        t.fermer(0)
                    }
                };
                t.pareille("après la fermeture");
                t.vider_la_file();
                t.pareille("après la file");
                fermetures += 1;
                en_partie += u32::from(partis < octets);
            }
        }
    }
    assert!(en_partie * 3 > fermetures, "{en_partie} en partie sur {fermetures} : l'essai ne prouve rien sans elles");
}

/// Ce qui est dit vaut pour la fermeture qui suit, sur le même fil, et pour elle seule.
#[test]
fn ce_qui_est_dit_ne_sert_qu_une_fois() {
    let _allume = allumer();
    let mut h = Hasard(7);
    let mut t = Table::neuve(0x5000, 4_096);
    assert_eq!(t.fermer(0), 4_096, "la première est entière");
    dire(0x5000, 100);
    assert_eq!(std::thread::scope(|s| s.spawn(|| t.entiere.partie(0x5000, 4_096)).join().unwrap()), None, "un autre fil n'en sait rien");
    // Une autre table se ferme d'abord : ce qui est dit part avec elle.
    let mut autre = Table::neuve(0x9000, 4_096);
    autre.fermer(0);
    t.ecrire(&mut h, 2_000, 4_096);
    assert_eq!(t.fermer(0), 4_096);
    t.pareille("ce qui était dit est oublié");
    dire(0x5000, 100);
    assert_eq!(t.fermer(0), 128);
    assert_eq!(t.fermer(0), 4_096);
}

/// Un jeu qui écrirait plus loin que ce qu'il dit : la carte a la table entière [`REPRISE`] fermetures après, au plus.
#[test]
fn une_erreur_ne_dure_pas() {
    let _allume = allumer();
    let mut h = Hasard(99);
    let mut t = Table::neuve(0x7000, 8_192);
    t.fermer(0);
    let mut entieres = 0;
    for k in 0..200u32 {
        t.ecrire(&mut h, 0, 8_192);
        dire(0x7000, 640);
        let partis = t.fermer(0);
        assert_eq!(partis, if (k + 1).is_multiple_of(REPRISE + 1) { 8_192 } else { 640 }, "fermeture {k}");
        if partis == 8_192 {
            entieres += 1;
            t.pareille("à la reprise");
        }
    }
    assert_eq!(entieres, 200 / (REPRISE + 1));
}

/// En file, une page illisible part en zéros comme avant ; la fermeture d'après envoie toute la table.
#[test]
fn une_page_illisible_en_file() {
    let _allume = allumer();
    let mut h = Hasard(21);
    let mut t = Table::neuve(0xA000, 4_096);
    t.fermer(0);
    dire(0xA000, 100);
    assert_eq!(t.fermer(0), 128);
    dire(0xA000, 100);
    let part = t.entiere.partie(0xA000, 4_096);
    assert_eq!(part, Some(128));
    t.carte[..128].fill(0);
    t.entiere.en_file(part, 4_096, false);
    for (dit, partis) in [(300, 4_096), (300, 320)] {
        t.ecrire(&mut h, 0, dit);
        dire(0xA000, dit);
        assert_eq!(t.fermer(0), partis);
        t.pareille("après la page illisible");
    }
}

/// Deux fils ferment la même table ; celui qui n'envoie rien passe pendant que l'autre envoie sa partie : la suivante est entière.
#[test]
fn une_perte_au_meme_moment_reste_une_perte() {
    let _allume = allumer();
    let entiere = Entiere::new();
    entiere.refaite(true);
    dire(0xB000, 200);
    let part = entiere.partie(0xB000, 4_096);
    assert_eq!(part, Some(256));
    entiere.refaite(false);
    entiere.en_partie(256, 4_096);
    assert_eq!(entiere.partie(0xB000, 4_096), None);
    entiere.refaite(true);
    assert_eq!(entiere.partie(0xB000, 4_096), Some(256));
    dire(0, 0);
}

/// Réglage absent : rien ne change, quoi qu'on dise.
#[test]
fn sans_le_reglage_tout_part() {
    let _seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
    assert!(!demandee() && fermeture().is_none());
    let mut h = Hasard(3);
    let mut t = Table::neuve(0x3000, 5_000);
    for _ in 0..50 {
        t.ecrire(&mut h, 0, 500);
        dire(0x3000, 500);
        assert_eq!(t.fermer(0), 5_000);
        t.pareille("sans le réglage");
    }
}

/// Le réglage tel qu'on l'écrit, et `=mesure` : autant d'images de chaque côté, chaque début de tranche mis à part.
#[test]
fn le_reglage_et_ses_tranches() {
    for (texte, lu) in [
        (None, Reglage::Coupe),
        (Some(""), Reglage::Coupe),
        (Some("0"), Reglage::Coupe),
        (Some("oui"), Reglage::Coupe),
        (Some(" 1 "), Reglage::Allume),
        (Some("mesure"), Reglage::Mesure),
    ] {
        assert_eq!(lire_reglage(texte), lu, "{texte:?}");
    }
    let etats: Vec<_> = (0..TRANCHE * 4).map(|n| etat(Reglage::Mesure, n)).collect();
    for avec in [false, true] {
        assert_eq!(etats.iter().filter(|e| **e == (avec, true)).count() as u64, 2 * (TRANCHE - 1));
    }
    assert!(etats[..TRANCHE as usize].iter().all(|e| !e.0) && !etats[0].1 && !etats[TRANCHE as usize].1);
    assert!((0..200).all(|n| etat(Reglage::Allume, n) == (true, true) && etat(Reglage::Coupe, n) == (false, false)));
    // Croisées avec les tranches de 32 de l'avance : autant d'images dans chacun des quatre cas.
    let mut cas = [0; 4];
    (0..TRANCHE * 4).for_each(|n| cas[usize::from(etats[n as usize].0) * 2 + (n / 32 % 2) as usize] += 1);
    assert_eq!(cas, [TRANCHE as i32; 4]);
    let durees: Durees = [const { AtomicU32::new(0) }; CASES];
    assert_eq!(milieu(&durees), (0, 0.0));
    [1.02, 3.0, 9.99, 90.0, 3.01].iter().for_each(|ms| _ = durees[case(Duration::from_secs_f64(ms / 1e3))].fetch_add(1, Relaxed));
    let (n, m) = milieu(&durees);
    assert!(n == 5 && (m - 3.025).abs() < 1e-9 && milieu(&durees).0 == 0, "{n} {m}");
}

/// Chaque fil du jeu ferme ses tables, en même temps : ce que l'un dit ne touche pas les autres.
#[test]
fn plusieurs_fils_a_la_fois() {
    let _allume = allumer();
    std::thread::scope(|s| {
        for fil in 0..6usize {
            s.spawn(move || {
                let mut h = Hasard(fil as u64 * 977 + 1);
                // Tous à la même adresse : seule la note du fil distingue leurs tables.
                let mut t = Table::neuve(0x4000, 3_000 + fil * 1_111);
                let octets = t.jeu.len();
                for _ in 0..600 {
                    let n = h.sous(octets / 4);
                    if h.sous(5) == 0 {
                        t.ecrire(&mut h, 0, octets);
                    } else {
                        t.ecrire(&mut h, 0, n);
                        dire(0x4000, n);
                    }
                    t.fermer(0);
                    t.pareille("à plusieurs fils");
                }
            });
        }
    });
}

/// Banc, sans la carte : de la mémoire « write-combined » tient la place de la sienne. Les tables de l'étape 78, telles que le jeu
/// les fait (places et taille lues dans son programme ; places prises supposées) :
/// `larp_gpu-xxxx.exe shadow::ecrit::tests::banc --exact --ignored --nocapture`
#[test]
#[ignore = "banc HNH : seul, PC au repos"]
fn banc() {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, PAGE_WRITECOMBINE, VirtualAlloc};
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    let _allume = allumer();
    // Un cœur rapide, toujours le même.
    // SAFETY: le fil courant.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << 4) };
    let place = |octets: usize, comment: u32| {
        // SAFETY: une réservation neuve, jamais rendue.
        let p = unsafe { VirtualAlloc(std::ptr::null(), octets, MEM_RESERVE | MEM_COMMIT, comment) }.cast::<u8>();
        assert!(!p.is_null());
        // SAFETY: elle a `octets` octets, à nous seuls.
        unsafe { std::slice::from_raw_parts_mut(p, octets) }
    };
    for (nom, prises) in [("peu remplies", 1_000), ("rue", 2_400), ("pleine rue", 6_000)] {
        // Les trois tables : celles de 48, 68 et 176 octets la place.
        let mut tables: Vec<_> = [(48, 65_536), (68, 8_192), (176, 4_096)]
            .into_iter()
            .map(|(taille, places): (usize, usize)| {
                let octets = taille * places;
                let debut = crate::shadow::recopie::tests::un_tas(octets, MEM_RESERVE | MEM_COMMIT);
                // SAFETY: elle a `octets` octets, à nous seuls.
                let jeu = unsafe { std::slice::from_raw_parts_mut(debut as *mut u8, octets) };
                jeu.fill(3);
                (jeu, place(octets, PAGE_READWRITE | PAGE_WRITECOMBINE), Entiere::new(), taille * prises.min(places))
            })
            .collect();
        let froide = vec![5u8; 160 << 20];
        let mut temps = [Vec::new(), Vec::new()];
        for tour in 0..2 * 41 + 2 {
            let dite = tour % 2;
            // Le jeu remplit le début ; le reste n'est dans aucun cache, comme après une image.
            std::hint::black_box(froide.iter().step_by(64).map(|&o| u64::from(o)).sum::<u64>());
            for (jeu, _, _, n) in &mut tables {
                jeu[..*n].fill(tour as u8);
            }
            let depuis = Instant::now();
            for (jeu, carte, entiere, n) in &mut tables {
                let debut = jeu.as_ptr() as usize;
                if dite == 1 {
                    dire(debut, *n);
                }
                let _fermeture = Fermeture(());
                let part = entiere.partie(debut, jeu.len());
                refermer(entiere, part, debut, carte, |ou, vers| crate::host::read_title(ou as *const u8, vers));
            }
            if tour >= 2 {
                temps[dite].push(depuis.elapsed().as_secs_f64() * 1e3);
            }
        }
        let [entieres, en_partie] = temps.map(|mut v| {
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2], v[v.len() / 10], v[v.len() * 9 / 10])
        });
        println!(
            "{nom} ({prises} places prises) : entières {:.3} ms [{:.3} ; {:.3}] -> jusqu'où le jeu a écrit {:.3} [{:.3} ; {:.3}], {:+.0} %",
            entieres.0, entieres.1, entieres.2, en_partie.0, en_partie.1, en_partie.2, 100.0 * (en_partie.0 / entieres.0 - 1.0)
        );
    }
}
