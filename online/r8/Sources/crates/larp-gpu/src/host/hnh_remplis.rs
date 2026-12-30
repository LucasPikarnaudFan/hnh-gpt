//! HNH, 29 déc. 2026 : les remplissages d'une liste faits par groupes à son envoi
//! (`LARP_HNH_REMPLIS_GROUPES=1`, coupé par défaut).
//!
//! Un remplissage copie des constantes du jeu dans la mémoire que la carte lira. Ceux qu'une liste ne peut
//! pas faire à sa fermeture (`crate::fillclose`) attendent son envoi, sur notre fil d'envoi, que la carte
//! attend : 5 063 par image, de 525 octets en moyenne, dans la partie du 28 décembre (15h10), 1,5 ms par
//! image. Un par un, chacun prend et rend le verrou des lectures de la mémoire du jeu, unique pour tous
//! les fils, et lit deux fois l'horloge.
//!
//! Ici, des fenêtres de [`COTE`] octets, vérifiées puis tenues une fois ([`crate::fillclose::readable`],
//! les mêmes questions que pour un seul), servent à tous les remplissages qui se suivent dedans. L'ordre
//! des copies reste celui de la liste. Celui qu'aucune fenêtre ne couvre, ou dont la copie a échoué, passe
//! par le chemin d'avant, sans rien tenir : le verrou des lectures ne se prend pas deux fois.
//!
//! Petit banc (5 063 remplissages, 2,4 Mio, sources écrites par un autre cœur) : 0,80 ms un par un, 1,04
//! quand trois autres fils prennent le même verrou ; 0,26 et 0,33 par groupes. Demander d'avance au cache
//! les sources suivantes n'y change rien : pas fait.
//!
//! Mêmes octets, au même endroit, dans le même ordre. Le jeu qui veut changer la place d'une page tenue
//! attend au plus [`TOUR`] remplissages et [`LOT`] octets, une dizaine de microsecondes (ou, comme avant,
//! un seul remplissage plus gros).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use super::{PREPARING, Step, copy_mapped};

/// Un remplissage : destination, source, octets.
type Remplissage = (usize, usize, usize);

/// Le côté d'une fenêtre : ce que le jeu place ou retire de sa mémoire d'un seul tenant.
const COTE: usize = 64 << 10;
/// Les fenêtres tenues à la fois : les constantes d'un dessin viennent de deux ou trois endroits.
const FENETRES: usize = 4;
/// Les remplissages faits sous les mêmes fenêtres, au plus.
const TOUR: usize = 64;
/// Et leurs octets, au plus : un remplissage qui dépasse à lui seul est seul sous sa fenêtre.
const LOT: usize = 256 << 10;

/// Depuis la dernière ligne : remplissages faits sous une fenêtre, un par un, et fenêtres ouvertes.
static COMPTES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Pour la liste qui part : elle va en entier d'une façon ou de l'autre. L'essai `remplis` de `LARP_HNH_ESSAIS` le compare
/// pendant une partie.
pub(super) fn allume() -> bool {
    crate::hnh_essais::suit(crate::hnh_essais::Essai::Remplis, fixe)
}

fn fixe() -> bool {
    static ALLUME: OnceLock<bool> = OnceLock::new();
    *ALLUME.get_or_init(|| {
        let oui = std::env::var("LARP_HNH_REMPLIS_GROUPES")
            .is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"));
        if oui {
            tracing::info!("remplissages groupés à l'envoi (HNH, LARP_HNH_REMPLIS_GROUPES)");
        }
        oui
    })
}

struct Fenetre<G> {
    debut: usize,
    fin: usize,
    _tenue: G,
}

/// Fait les `n` remplissages que dit `lire`, dans l'ordre. `lisible` vérifie une fenêtre et la tient ;
/// `direct` copie ce qu'une fenêtre tenue couvre, faux si la copie a échoué ; `seul` est le chemin d'avant,
/// appelé sans rien tenir. Rend les octets, les remplissages faits sous une fenêtre et les fenêtres ouvertes.
fn remplir<G>(
    n: usize,
    lire: impl Fn(usize) -> Remplissage,
    mut lisible: impl FnMut(usize, usize) -> Option<G>,
    mut direct: impl FnMut(Remplissage) -> bool,
    mut seul: impl FnMut(Remplissage),
) -> (usize, usize, usize) {
    let mut tenues: [Option<Fenetre<G>>; FENETRES] = [const { None }; FENETRES];
    let mut suivante = 0;
    let (mut octets, mut couverts, mut ouvertes) = (0, 0, 0);
    // Depuis que rien n'était tenu : remplissages et octets.
    let (mut tour, mut lot) = (0, 0usize);
    for i in 0..n {
        let remplissage = lire(i);
        let (_, src, len) = remplissage;
        if tour == TOUR || lot.saturating_add(len) > LOT {
            tenues = [const { None }; FENETRES];
            (tour, lot) = (0, 0);
        }
        tour += 1;
        lot = lot.saturating_add(len);
        octets += len;
        // (Une longueur nulle ou une fin hors des adresses : le chemin d'avant en décide.)
        if len != 0
            && let Some(fin) = src.checked_add(len)
            && let Some(bord) = fin.checked_next_multiple_of(COTE)
        {
            let mut couvert = tenues
                .iter()
                .flatten()
                .any(|f| f.debut <= src && fin <= f.fin);
            if !couvert {
                let debut = src & !(COTE - 1);
                // La plus ancienne d'abord rendue : jamais plus de FENETRES tenues.
                tenues[suivante] = None;
                if let Some(tenue) = lisible(debut, bord - debut) {
                    tenues[suivante] = Some(Fenetre {
                        debut,
                        fin: bord,
                        _tenue: tenue,
                    });
                    suivante = (suivante + 1) % FENETRES;
                    ouvertes += 1;
                    couvert = true;
                }
            }
            if couvert && direct(remplissage) {
                couverts += 1;
                continue;
            }
        }
        tenues = [const { None }; FENETRES];
        seul(remplissage);
    }
    (octets, couverts, ouvertes)
}

/// Fait les remplissages qui se suivent au début de `suite` et dit combien ; aucun n'est prévu pour la carte
/// ([`super::Planned`]), l'appelant l'a vérifié.
pub(super) fn faire(suite: &[Step]) -> usize {
    let n = suite
        .iter()
        .take_while(|pas| matches!(pas, Step::Fill(..)))
        .count();
    if n == 0 {
        return 0;
    }
    let debut = Instant::now();
    let marque = crate::hnh_sonde::step_mark();
    let phase = crate::vmcalls::enter(crate::vmcalls::Phase::Steps);
    let (octets, couverts, ouvertes) = remplir(
        n,
        |i| match suite[i] {
            Step::Fill(dst, src, len, _) => (dst, src, len),
            _ => unreachable!("compté plus haut"),
        },
        crate::fillclose::readable,
        |(dst, src, len)| crate::safecopy::copy_known(src as *const u8, dst as *mut u8, len),
        |(dst, src, len)| copy_mapped(dst as *mut u8, src as *const u8, len, false),
    );
    drop(phase);
    let duree = debut.elapsed();
    PREPARING[0].fetch_add(duree.as_micros() as u64, Relaxed);
    crate::hnh_sonde::cpu_step(duree, marque);
    PREPARING[1].fetch_add(octets as u64, Relaxed);
    for (compte, de_plus) in COMPTES.iter().zip([couverts, n - couverts, ouvertes]) {
        compte.fetch_add(de_plus as u64, Relaxed);
    }
    n
}

/// La ligne, avec celle des images.
pub(crate) fn ligne(images: f64) {
    if !fixe() && !crate::hnh_essais::prevu(crate::hnh_essais::Essai::Remplis) {
        return;
    }
    let [groupes, seuls, fenetres]: [f64; 3] =
        std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed) as f64 / images);
    tracing::info!(
        "remplissages à l'envoi (HNH, groupés) par image : {groupes:.0} sous {fenetres:.0} fenêtres, {seuls:.0} un par un"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::StepFrom;
    use std::cell::{Cell, RefCell};

    /// Une fenêtre tenue, comptée.
    struct Tenue<'a>(&'a Cell<usize>);
    impl Drop for Tenue<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }

    /// Des nombres au hasard, toujours les mêmes.
    fn hasard(graine: &mut u64) -> usize {
        *graine ^= *graine << 13;
        *graine ^= *graine >> 7;
        *graine ^= *graine << 17;
        (*graine >> 16) as usize
    }

    #[test]
    fn remplis_groupes_donnent_les_memes_octets_dans_le_meme_ordre() {
        const MEMOIRE: usize = 12 * COTE;
        let source: Vec<u8> = (0..MEMOIRE).map(|i| (i * 31 + i / 251) as u8).collect();
        let mut graine = 0x9E37_79B9_7F4A_7C15;
        for tour in 0..60 {
            // Trois endroits de source, comme les constantes d'un dessin ; des destinations qui se
            // recouvrent, pour qu'un ordre changé se voie.
            let n = 1 + hasard(&mut graine) % 300;
            let fills: Vec<Remplissage> = (0..n)
                .map(|i| {
                    let len = [0, 1, 16, 64, 256, 700, 4096][hasard(&mut graine) % 7];
                    let src = match i % 3 {
                        0 => i * 256,
                        1 => 5 * COTE + hasard(&mut graine) % (3 * COTE),
                        _ => hasard(&mut graine) % (MEMOIRE - 4096),
                    };
                    (hasard(&mut graine) % 30_000, src, len)
                })
                .collect();
            let mut attendu = vec![0u8; 40_000];
            for &(dst, src, len) in &fills {
                attendu[dst..dst + len].copy_from_slice(&source[src..src + len]);
            }
            // Une fenêtre sur `refus` n'est pas lisible, une copie sur `faute` échoue après un octet.
            let (refus, faute) = (tour % 5, tour % 7);
            let (questions, copies) = (Cell::new(0), Cell::new(0));
            let (tenues, plus) = (Cell::new(0), Cell::new(0));
            let couvertes = RefCell::new(Vec::new());
            let sortie = RefCell::new(vec![0u8; 40_000]);
            let (octets, couverts, ouvertes) = remplir(
                n,
                |i| fills[i],
                |debut, octets| {
                    assert_eq!((debut % COTE, octets % COTE), (0, 0));
                    questions.set(questions.get() + 1);
                    if refus != 0 && questions.get() % refus == 0 {
                        return None;
                    }
                    tenues.set(tenues.get() + 1);
                    plus.set(plus.get().max(tenues.get()));
                    couvertes.borrow_mut().push((debut, debut + octets));
                    Some(Tenue(&tenues))
                },
                |(dst, src, len)| {
                    assert!(tenues.get() > 0 && len != 0);
                    assert!(
                        couvertes
                            .borrow()
                            .iter()
                            .any(|&(a, b)| a <= src && src + len <= b)
                    );
                    copies.set(copies.get() + 1);
                    let rate = faute != 0 && copies.get() % (faute * 11) == 0;
                    let fait = if rate { 1 } else { len };
                    sortie.borrow_mut()[dst..dst + fait].copy_from_slice(&source[src..src + fait]);
                    !rate
                },
                |(dst, src, len)| {
                    assert_eq!(tenues.get(), 0, "le chemin d'avant ne tient rien");
                    sortie.borrow_mut()[dst..dst + len].copy_from_slice(&source[src..src + len]);
                },
            );
            assert_eq!(sortie.into_inner(), attendu, "tour {tour}");
            assert_eq!(tenues.get(), 0);
            assert!(plus.get() <= FENETRES);
            assert_eq!(octets, fills.iter().map(|f| f.2).sum::<usize>());
            assert!(couverts <= n && ouvertes <= questions.get());
        }
    }

    #[test]
    fn remplis_groupes_ne_gardent_rien_longtemps_et_laissent_les_cas_etranges() {
        // Des sources qui se suivent : une fenêtre par tour, pas une par remplissage.
        let tenues = Cell::new(0);
        let depuis = Cell::new(0);
        let (_, couverts, ouvertes) = remplir(
            5 * TOUR,
            |i| (i * 64, COTE + i * 64, 64),
            |_, _| {
                depuis.set(0);
                tenues.set(tenues.get() + 1);
                Some(Tenue(&tenues))
            },
            |_| {
                depuis.set(depuis.get() + 1);
                assert!(depuis.get() <= TOUR);
                true
            },
            |_| unreachable!(),
        );
        assert_eq!((couverts, ouvertes, tenues.get()), (5 * TOUR, 5, 0));
        // De gros remplissages, dans les mêmes fenêtres : jamais plus de LOT octets sans tout rendre, sauf un
        // seul qui les dépasse.
        let gros = [40, 40, 40, 40, 40, 40, 40, 64, 64, 64, 64, 64, 700, 8, 300, 8, 8].map(|k| k << 10);
        let (sous, plus) = (Cell::new((0, 0)), Cell::new(0));
        let (octets, couverts, _) = remplir(
            gros.len(),
            |i| (0, (i % 2) * 16 * COTE, gros[i]),
            |_, _| {
                if tenues.get() == 0 {
                    sous.set((0, 0));
                }
                tenues.set(tenues.get() + 1);
                Some(Tenue(&tenues))
            },
            |(_, _, len)| {
                let (n, deja) = sous.get();
                sous.set((n + 1, deja + len));
                assert!(n == 0 || deja + len <= LOT, "{n} remplissages, {deja} octets et {len}");
                plus.set(plus.get().max(n + 1));
                true
            },
            |_| unreachable!(),
        );
        assert_eq!((octets, couverts), (gros.iter().sum(), gros.len()));
        assert!(plus.get() > 2 && tenues.get() == 0);
        // Une longueur nulle, une fin hors des adresses, un bord hors des adresses.
        let etranges = [
            (0, 80, 0),
            (1, usize::MAX - 8, 100),
            (2, usize::MAX - 100, 50),
        ];
        let vus = RefCell::new(Vec::new());
        remplir(
            3,
            |i| etranges[i],
            |_, _| -> Option<()> { unreachable!() },
            |_| unreachable!(),
            |r| {
                vus.borrow_mut().push(r);
            },
        );
        assert_eq!(vus.into_inner(), etranges);
    }

    /// Le vrai chemin, sur de la mémoire montrée comme celle du jeu.
    #[test]
    fn remplis_groupes_lisent_la_memoire_du_jeu_comme_un_par_un() {
        let bytes: Vec<u8> = (0..5 * COTE).map(|i| (i * 7 + i / 509) as u8).collect();
        let debut = bytes.as_ptr().align_offset(COTE);
        let at = bytes[debut..].as_ptr() as usize;
        // Deux blocs montrés, un trou, un autre montré.
        crate::titleviews::title_memory_view(at, 2 * COTE, at, 0);
        crate::titleviews::title_memory_view(at + 3 * COTE, COTE, at + 3 * COTE, 0);
        let mut sortie = vec![0u8; 64 * 512];
        let base = sortie.as_mut_ptr() as usize;
        // Le deuxième est à cheval sur les deux premiers blocs ; tous les quatre, un dans le trou.
        let de = |i: usize| {
            [
                i * 520,
                COTE - 100 + (i / 4) * 512,
                2 * COTE + 8 * i,
                3 * COTE + i * 400,
            ][i % 4]
        };
        let suite: Vec<Step> = (0..64)
            .map(|i| Step::Fill(base + i * 512, at + de(i), 512, StepFrom::FillUpload))
            .chain([Step::Host(Box::new(|| ()))])
            .collect();
        assert_eq!(faire(&suite), 64);
        let attendu = |i: usize| &bytes[debut + de(i)..][..512];
        for i in 0..64 {
            assert_eq!(&sortie[i * 512..][..512], attendu(i), "remplissage {i}");
        }
        // La place de ces pages en train de changer : le chemin d'avant, les mêmes octets.
        sortie.fill(0);
        let change = crate::watch::title_memory_remapping(at, 4 * COTE);
        assert_eq!(faire(&suite[..64]), 64);
        drop(change);
        for i in 0..64 {
            assert_eq!(
                &sortie[i * 512..][..512],
                attendu(i),
                "remplissage {i}, pendant un changement"
            );
        }
        // Rien n'est resté tenu : un changement n'attend personne.
        let change = crate::watch::title_memory_remapping(at, 4 * COTE);
        crate::titleviews::views_gone(at, 4 * COTE);
        drop(change);
        assert_eq!(faire(&[]), 0);
    }
}
