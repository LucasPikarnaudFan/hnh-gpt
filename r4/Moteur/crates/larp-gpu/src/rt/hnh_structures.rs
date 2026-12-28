//! HNH, 26 déc. 2026 : ce que devient la place d'une structure que le jeu rend, et la ligne du journal sur les
//! structures du lancer de rayons.
//!
//! Une liste qui construit une structure, ou qui en copie une, garde un droit sur son adresse jusqu'à sa remise à
//! zéro ([`CopyAccess`]) : tant qu'une copie peut encore être faite, rien ne se construit à la place de ce qu'elle
//! lit. Mais une liste que la carte a finie n'est remise à zéro qu'un peu après, par un fil à nous, alors que le jeu
//! sait déjà que la carte a fini. Il rend ce qu'il vient de compacter, sa réserve redonne la place, il y construit
//! autre chose. Cette construction était écartée sans un mot : l'objet manquait aux ombres et aux reflets tant que le
//! jeu ne le refaisait pas, et il ne refait presque jamais un objet fixe. Vu à la treizième image de
//! `list::hnh_derriere_carte_tests`, l'essai `derriere` éteint.
//!
//! Donc, quand le jeu rend une place, les droits sur elle finissent ([`rendue`]) : ils parlaient de l'ancienne
//! structure. `LARP_HNH_PLACES_RENDUES=0` remet comme avant.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use super::{
    C, C_BUILDS, C_CALL_BUILDS, C_CALL_COPIES, C_CALL_REHYDRATES, C_CLAIMED, C_COMPACT_UNREAD, C_COMPACTED, C_COPIES, C_COPY_WITHOUT,
    C_FREED, C_FREED_OTHER, C_LARGER, C_NO_MEMORY, C_PREBUILD_ZERO, C_REFUSED, C_REHYDRATES, C_SCRATCH_NONE, C_SCRATCH_UNALIGNED,
    C_TOPS, C_UNPLACED, C_UPDATE_WITHOUT, C_UPDATES, COPY_ACCESS,
};
#[cfg(doc)]
use super::CopyAccess;

type Comptes = [u64; C.len()];

/// Places rendues sur lesquelles une liste avait encore un droit.
static FINIS: AtomicU64 = AtomicU64::new(0);
/// Triangles des structures construites, puis de celles mises à jour.
static TRIANGLES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn allume() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_PLACES_RENDUES").map_or(true, |v| v.trim() != "0"))
}

/// Le jeu rend `octets` à partir de `at` : ce que ses listes y faisaient est fini pour lui.
pub(super) fn rendue(at: u64, octets: u64) {
    if !allume() {
        return;
    }
    let place = at..at.saturating_add(octets.max(1));
    let finis = COPY_ACCESS.lock().unwrap_or_else(|e| e.into_inner()).extract_if(place, |_, _| true).count();
    FINIS.fetch_add(finis as u64, Relaxed);
}

pub(super) fn triangles(mise_a_jour: bool, combien: u64) {
    TRIANGLES[usize::from(mise_a_jour)].fetch_add(combien, Relaxed);
}

/// Au journal : par image, ce que le jeu fait faire de ses structures ; et, depuis la ligne d'avant, ce qui n'a pas été
/// fait comme il le demandait.
pub(crate) fn ligne(images: f64) {
    static AVANT: Mutex<Comptes> = Mutex::new([0; C.len()]);
    let c: Comptes = std::array::from_fn(|i| C[i].load(Relaxed));
    let avant = std::mem::replace(&mut *AVANT.lock().unwrap_or_else(|e| e.into_inner()), c);
    // (avec les diagnostics, `super::report` les remet à zéro)
    let c = std::array::from_fn(|i| c[i].checked_sub(avant[i]).unwrap_or(c[i]));
    let triangles = TRIANGLES.each_ref().map(|t| t.swap(0, Relaxed));
    if let Some(texte) = texte(&c, triangles, FINIS.swap(0, Relaxed), images) {
        tracing::info!("{texte}");
    }
}

/// Rien si le jeu n'a rien demandé.
fn texte(c: &Comptes, triangles: [u64; 2], finis: u64, images: f64) -> Option<String> {
    if c[C_CALL_BUILDS] + c[C_CALL_REHYDRATES] + c[C_CALL_COPIES] == 0 {
        return None;
    }
    let par = |i: usize| c[i] as f64 / images;
    let milliers = |n: u64| n as f64 / images / 1e3;
    let somme = |place: std::ops::Range<usize>| c[place].iter().sum::<u64>();
    Some(format!(
        "structures du lancer de rayons (HNH), par image : {:.1} appels ; {:.1} construites ({:.1} milliers de triangles), {:.1} mises \
         à jour ({:.1}), {:.1} du haut, {:.2} reprises du disque, {:.2} copiées dont {:.2} compactées, {:.2} rendues ; en tout : {finis} \
         places rendues encore retenues par une liste finie, {} constructions écartées par une copie, {} copies sans source, {} \
         pas compactées faute de taille, {} mises à jour sans structure, {} sans place, {} sans mémoire de travail, {} refusées",
        par(C_CALL_BUILDS),
        par(C_BUILDS),
        milliers(triangles[0]),
        par(C_UPDATES),
        milliers(triangles[1]),
        par(C_TOPS),
        par(C_REHYDRATES),
        par(C_COPIES),
        par(C_COMPACTED),
        par(C_FREED) + par(C_FREED_OTHER),
        c[C_CLAIMED],
        c[C_COPY_WITHOUT],
        c[C_COMPACT_UNREAD],
        c[C_UPDATE_WITHOUT],
        c[C_LARGER] + c[C_UNPLACED] + c[C_NO_MEMORY],
        somme(C_SCRATCH_NONE..C_SCRATCH_UNALIGNED + 1),
        somme(C_REFUSED..C_PREBUILD_ZERO),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::{CopySource, ListAccess, Versions};
    use super::*;

    fn droits() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<u64, super::super::CopyAccess>> {
        COPY_ACCESS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Une structure que la liste `liste` a construite et envoyée.
    fn envoyee(liste: u64) -> Versions<usize> {
        let mut v = Versions::<usize>::new();
        let g = v.record_on(4096, false, liste);
        v.submit(&g, false).unwrap();
        v
    }

    /// Le jeu compacte `at`, la carte finit, il rend `at` et y construit autre chose, avant que la liste de la copie
    /// soit remise à zéro.
    #[test]
    fn la_place_rendue_apres_une_copie_se_reconstruit() {
        let (at, ailleurs) = (0x7A5E_1000_0000, 0x7A5E_1000_1000);
        let (mut copie, mut suivante) = (ListAccess::new(0x7A5E_1002), ListAccess::new(0x7A5E_1003));
        assert!(copie.copy(at, &envoyee(0x7A5E_1001), ailleurs));
        // Tant que le jeu garde la place, la copie la retient.
        assert!(!suivante.write(&mut droits(), at));
        rendue(at, 1);
        assert!(suivante.write(&mut droits(), at));
        // La liste de la copie finit après : ce n'est plus son droit qui est là.
        drop(copie);
        {
            let droits = droits();
            assert_eq!((droits[&at].writers.as_slice(), droits[&at].readers), ([0x7A5E_1003].as_slice(), 0));
            assert!(!droits.contains_key(&ailleurs));
        }
        drop(suivante);
        assert!(!droits().contains_key(&at));
    }

    /// Deux structures l'une après l'autre à la même place : chaque liste ne rend que le droit qu'elle avait pris.
    #[test]
    fn chaque_droit_ne_finit_que_le_sien() {
        let (at, un, deux) = (0x7A5E_2000_0000, 0x7A5E_2000_1000, 0x7A5E_2000_2000);
        let liste = 0x7A5E_2001;
        // La même liste y construit, le jeu rend la place, elle y reconstruit.
        let (mut premiere, mut seconde) = (ListAccess::new(liste), ListAccess::new(liste));
        assert!(premiere.write(&mut droits(), at));
        rendue(at, 1);
        assert!(seconde.write(&mut droits(), at));
        drop(premiere);
        assert_eq!(droits()[&at].writers.as_slice(), [liste]);
        // Une copie de la première, encore là quand on copie la seconde.
        drop(seconde);
        let (mut avant, mut apres) = (ListAccess::new(0x7A5E_2002), ListAccess::new(0x7A5E_2003));
        assert!(avant.copy(at, &envoyee(liste), un));
        rendue(at, 1);
        assert!(apres.copy(at, &envoyee(liste), deux));
        drop(avant);
        assert_eq!(droits()[&at].readers, 1, "la copie de la seconde la retient encore");
        assert!(!ListAccess::new(0x7A5E_2004).write(&mut droits(), at));
        drop(apres);
        assert!([at, un, deux].iter().all(|at| !droits().contains_key(at)));
    }

    /// Un bloc rendu finit les droits de tout ce qui y est, et d'elles seules.
    #[test]
    fn un_bloc_rendu_finit_les_droits_qui_y_sont() {
        let (bloc, octets) = (0x7A5E_3000_0000u64, 0x1000);
        let places = [bloc - 256, bloc, bloc + octets - 256, bloc + octets];
        let mut liste = ListAccess::new(0x7A5E_3001);
        assert!(places.iter().all(|&at| liste.write(&mut droits(), at)));
        rendue(bloc, octets);
        assert_eq!(places.map(|at| droits().contains_key(&at)), [true, false, false, true]);
        // Un droit fini se rend sans rien chercher.
        liste.release(bloc);
        drop(liste);
        assert!(places.iter().all(|at| !droits().contains_key(at)));
    }

    /// La copie d'une structure construite à une place rendue voit cette structure seule, pas les listes d'avant.
    #[test]
    fn une_ancienne_liste_ne_gene_pas_la_copie_de_la_suivante() {
        let at = 0x7A5E_4000_0000;
        let mut ancienne = ListAccess::new(0x7A5E_4001);
        assert!(ancienne.write(&mut droits(), at));
        rendue(at, 1);
        let liste = 0x7A5E_4002;
        let mut nouvelle = ListAccess::new(liste);
        assert!(nouvelle.write(&mut droits(), at));
        assert_eq!(droits().get_mut(&at).unwrap().read(&envoyee(liste), 0x7A5E_4003), Some(CopySource::Pinned));
        droits().get_mut(&at).unwrap().readers -= 1;
        drop((ancienne, nouvelle));
        assert!(!droits().contains_key(&at));
    }

    #[test]
    fn la_ligne_dit_ce_qui_n_a_pas_ete_fait() {
        let mut c = [0; C.len()];
        assert_eq!(texte(&c, [0; 2], 3, 10.0), None);
        for (i, n) in [
            (C_CALL_BUILDS, 200),
            (C_BUILDS, 50),
            (C_UPDATES, 3000),
            (C_TOPS, 40),
            (C_COPIES, 5),
            (C_COMPACTED, 4),
            (C_FREED, 20),
            (C_CLAIMED, 7),
            (C_COPY_WITHOUT, 8),
            (C_COMPACT_UNREAD, 1),
            (C_SCRATCH_NONE, 2),
            (C_SCRATCH_UNALIGNED, 3),
            (C_REFUSED, 1),
            (C_PREBUILD_ZERO - 1, 5),
            (C_PREBUILD_ZERO, 100),
        ] {
            c[i] = n;
        }
        assert_eq!(
            texte(&c, [20_000, 900_000], 11, 10.0).unwrap(),
            "structures du lancer de rayons (HNH), par image : 20.0 appels ; 5.0 construites (2.0 milliers de triangles), 300.0 mises à \
             jour (90.0), 4.0 du haut, 0.00 reprises du disque, 0.50 copiées dont 0.40 compactées, 2.00 rendues ; en tout : 11 places \
             rendues encore retenues par une liste finie, 7 constructions écartées par une copie, 8 copies sans source, 1 pas compactées \
             faute de taille, 0 mises à jour sans structure, 0 sans place, 5 sans mémoire de travail, 6 refusées"
        );
    }
}
