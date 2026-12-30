//! HNH, 24 déc. 2026 : le temps de la carte par étape du rendu du jeu (ombres, éclairage, lancer de
//! rayons…), à côté du rapport par programme (`LARP_CARD_TIMES`), où plus de 1 500 sortes sont
//! toutes petites. Le jeu passe par une seule fonction pour chaque étape, sur le fil qui l'écrit
//! dans une liste ([`etape`], `apps/larp/src/hooks.rs`) ; son numéro part devant le morceau de
//! liste ([`du_morceau`], `crate::list::thin`), et le fil qui traduit ce morceau le met sur ses
//! horodatages ([`traduite`], [`super::marked`]).
//!
//! Puis, pour les étapes les plus lourdes de la file graphique, ce qu'elles font : leurs programmes
//! les plus lourds, que le rapport par programme laisse sous ses quarante premiers.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Mutex;

use super::Sum;

/// Les numéros du jeu, puis une place pour ce qu'aucune étape n'a écrit.
const ETAPES: usize = 257;
const AUCUNE: u16 = ETAPES as u16 - 1;

thread_local! {
    /// Sur un fil du jeu : l'étape qu'il écrit, ou la dernière dans la liste en cours.
    static ECRITE: Cell<u16> = const { Cell::new(AUCUNE) };
    /// Il est dedans.
    static DEDANS: Cell<bool> = const { Cell::new(false) };
    /// Sur un fil qui traduit : l'étape du morceau.
    static TRADUITE: Cell<u16> = const { Cell::new(AUCUNE) };
}

type Sommes = [Sum; ETAPES];
/// Le temps de la carte par étape depuis le dernier rapport, sur chaque file.
static SOMMES: [Mutex<Sommes>; 2] =
    [const { Mutex::new([const { Sum { stretches: 0, ticks: 0, longest: 0 } }; ETAPES]) }; 2];

type Programmes = BTreeMap<u16, BTreeMap<String, Sum>>;
/// Le même temps, sur la file graphique, par étape puis par programme.
static PROGRAMMES: Mutex<Programmes> = Mutex::new(BTreeMap::new());
/// Les étapes dites en détail, et leurs programmes.
const LOURDES: usize = 16;
const LOURDS: usize = 120;

/// Le temps de la carte, ou les dessins de chaque étape ([`crate::hnh_passes`]), sont demandés pendant cette partie :
/// [`etape`] sert.
pub fn demandees() -> bool {
    super::summed() || crate::hnh_passes::comptees()
}

/// Le jeu écrit l'étape `numero` sur ce fil.
pub fn etape<R>(numero: impl FnOnce() -> u32, faire: impl FnOnce() -> R) -> R {
    if demandees() { ecrire(numero(), faire) } else { faire() }
}

fn ecrire<R>(numero: u32, faire: impl FnOnce() -> R) -> R {
    let autour = ECRITE.replace(u16::try_from(numero).map_or(AUCUNE, |n| n.min(AUCUNE)));
    let dedans = DEDANS.replace(true);
    let r = faire();
    DEDANS.set(dedans);
    // Une étape finie reste celle de la liste, que le jeu ferme juste après ; mais celle qui en
    // appelait une autre reprend.
    if dedans {
        ECRITE.set(autour);
    }
    r
}

/// Le jeu commence une liste : hors d'une étape, elle n'est plus de la dernière.
pub(crate) fn liste_neuve() {
    if !DEDANS.get() {
        ECRITE.set(AUCUNE);
    }
}

/// L'étape du morceau de liste que le jeu vient de finir, à mettre devant lui (`None` : rien n'est
/// demandé).
pub(crate) fn du_morceau() -> Option<u64> {
    demandees().then(|| u64::from(ECRITE.get()))
}

/// Ce fil traduit un morceau de l'étape `numero` (`None` : d'aucune, ou il a fini).
pub(crate) fn traduite(numero: Option<u64>) {
    TRADUITE.set(numero.map_or(AUCUNE, |n| n.min(u64::from(AUCUNE)) as u16));
}

/// L'étape de l'horodatage que ce fil pose : celle du morceau qu'il traduit ; sur un fil du jeu, où
/// la couche écrit elle-même au milieu d'une liste (les structures du lancer de rayons, DLSS),
/// celle qu'il écrit.
pub(super) fn de_la_marque() -> u16 {
    match TRADUITE.get() {
        AUCUNE => ECRITE.get(),
        n => n,
    }
}

/// Une liste est passée sur `queue` : `marques`, l'étape et le programme de chaque horodatage, et
/// `t`, leurs heures et celle de la fin.
pub(super) fn ajouter<'a>(queue: usize, marques: impl Iterator<Item = (u16, &'a str)>, t: &[u64]) {
    let mut sommes = SOMMES[queue].lock().unwrap_or_else(|e| e.into_inner());
    let mut programmes = (queue == crate::queues::GRAPHICS).then(|| PROGRAMMES.lock().unwrap_or_else(|e| e.into_inner()));
    for ((etape, nom), t) in marques.zip(t.windows(2)) {
        let ticks = t[1].saturating_sub(t[0]);
        un_de_plus(&mut sommes[usize::from(etape)], ticks);
        if let Some(programmes) = &mut programmes {
            let siens = programmes.entry(etape).or_default();
            match siens.get_mut(nom) {
                Some(s) => un_de_plus(s, ticks),
                None => un_de_plus(siens.entry(nom.to_owned()).or_default(), ticks),
            }
        }
    }
}

fn un_de_plus(s: &mut Sum, ticks: u64) {
    s.stretches += 1;
    s.ticks += ticks;
    s.longest = s.longest.max(ticks);
}

/// Pour les essais : les étapes vues sur `queue`, leurs horodatages et leur durée, puis de nouveau
/// rien.
#[cfg(test)]
pub(crate) fn prendre(queue: usize) -> Vec<(u16, u64, u64)> {
    let sommes = std::mem::replace(&mut *SOMMES[queue].lock().unwrap(), [Sum::default(); ETAPES]);
    sommes.iter().zip(0..).filter(|(s, _)| s.stretches != 0).map(|(s, n)| (n, s.stretches, s.ticks)).collect()
}

/// Au journal, une ligne par file : pour chaque étape, ms de carte et morceaux par image mesurée.
pub(super) fn dire(images: f64) {
    for (queue, sommes) in SOMMES.iter().enumerate() {
        let sommes = std::mem::replace(&mut *sommes.lock().unwrap_or_else(|e| e.into_inner()), [Sum::default(); ETAPES]);
        let hz = crate::host::host().and_then(|h| h.queue_clock(queue)).map_or(0, |(_, hz)| hz);
        let texte = texte(&sommes, hz, images);
        if !texte.is_empty() {
            tracing::info!("hnh etapes v1 (LARP_CARD_TIMES) file={queue} images={images:.0}{texte}");
        }
        if queue == crate::queues::GRAPHICS {
            // Vidés avec les étapes, même si l'horloge de la carte n'a pas été lue.
            let programmes = std::mem::take(&mut *PROGRAMMES.lock().unwrap_or_else(|e| e.into_inner()));
            for ligne in if hz == 0 { Vec::new() } else { lignes(&programmes, hz, images) } {
                tracing::info!("hnh programmes v1 (LARP_CARD_TIMES) images={images:.0} {ligne}");
            }
        }
    }
}

pub(super) fn nom(etape: u16) -> String {
    if etape == AUCUNE { "aucune".to_owned() } else { etape.to_string() }
}

/// Une ligne par étape, les plus lourdes d'abord : combien de programmes elle a, ce que font
/// ensemble ceux qui ne sont pas dits, puis les plus lourds. Partout, ms et morceaux par image.
fn lignes(programmes: &Programmes, hz: u64, images: f64) -> Vec<String> {
    let dire = |s: Sum| format!("{:.4}/{:.1}", s.ticks as f64 * 1e3 / hz as f64 / images, s.stretches as f64 / images);
    let ensemble = |v: &[(&String, &Sum)]| {
        v.iter().fold(Sum::default(), |a, (_, s)| Sum { stretches: a.stretches + s.stretches, ticks: a.ticks + s.ticks, longest: 0 })
    };
    let mut etapes: Vec<(u16, Vec<(&String, &Sum)>)> = programmes.iter().map(|(&n, p)| (n, p.iter().collect())).collect();
    etapes.sort_by_key(|(_, p)| std::cmp::Reverse(ensemble(p).ticks));
    let ligne = |(n, mut p): (u16, Vec<(&String, &Sum)>)| {
        p.sort_by_key(|(_, s)| std::cmp::Reverse(s.ticks));
        let (dits, reste) = p.split_at(p.len().min(LOURDS));
        let mut r = format!("etape={} sortes={} reste={}", nom(n), p.len(), dire(ensemble(reste)));
        for (programme, s) in dits {
            let _ = write!(r, " | {programme}={}", dire(**s));
        }
        r
    };
    etapes.into_iter().take(LOURDES).map(ligne).collect()
}

fn texte(sommes: &Sommes, hz: u64, images: f64) -> String {
    let mut r = String::new();
    if hz == 0 {
        return r;
    }
    for (n, s) in sommes.iter().enumerate().filter(|(_, s)| s.stretches != 0) {
        let _ = write!(r, " {}={:.4}/{:.1}", nom(n as u16), s.ticks as f64 * 1e3 / hz as f64 / images, s.stretches as f64 / images);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La liste est de l'étape qui l'écrit, même fermée après elle ; celle d'après, commencée hors
    /// d'une étape, n'est plus d'aucune.
    #[test]
    fn la_liste_garde_son_etape() {
        let vue = || ECRITE.get();
        liste_neuve();
        assert_eq!(vue(), AUCUNE);
        ecrire(78, || {
            assert_eq!(vue(), 78);
            liste_neuve();
            assert_eq!(vue(), 78, "une liste commencée dedans est d'elle");
            ecrire(9, || assert_eq!(vue(), 9));
            assert_eq!(vue(), 78, "celle qui en appelait une autre reprend");
        });
        assert_eq!(vue(), 78);
        liste_neuve();
        assert_eq!(vue(), AUCUNE);
        ecrire(1_000_000, || assert_eq!(vue(), AUCUNE));
    }

    /// Rien n'est demandé : le jeu écrit sans que rien soit noté.
    #[test]
    fn sans_demande_rien_n_est_note() {
        assert!(!demandees());
        assert_eq!(etape(|| panic!("le numéro n'est pas lu"), || 5), 5);
        assert_eq!(du_morceau(), None);
    }

    #[test]
    fn chaque_horodatage_va_a_son_etape() {
        traduite(Some(78));
        assert_eq!(de_la_marque(), 78);
        traduite(Some(u64::MAX));
        assert_eq!(de_la_marque(), AUCUNE);
        traduite(None);
        assert_eq!(de_la_marque(), AUCUNE);
        ecrire(47, || assert_eq!(de_la_marque(), 47, "la couche écrit elle-même dans la liste du jeu"));
        liste_neuve();
        ajouter(1, [(78, "a"), (78, "b"), (9, "a"), (AUCUNE, "a")].into_iter(), &[1_000, 3_000, 4_000, 4_500, 4_600]);
        let sommes = std::mem::replace(&mut *SOMMES[1].lock().unwrap(), [Sum::default(); ETAPES]);
        assert_eq!(texte(&sommes, 1_000_000, 2.0), " 9=0.2500/0.5 78=1.5000/1.0 aucune=0.0500/0.5");
        assert_eq!(texte(&sommes, 0, 2.0), "", "l'horloge de la carte n'a pas été lue");
        assert_eq!(texte(&[Sum::default(); ETAPES], 1_000_000, 2.0), "");
    }

    /// L'étape la plus lourde d'abord, ses programmes de même ; ceux qui ne sont pas dits sont
    /// comptés ensemble, et rien ne se perd.
    #[test]
    fn les_programmes_des_etapes_les_plus_lourdes() {
        let s = |stretches, ticks| Sum { stretches, ticks, longest: ticks };
        let mut p = Programmes::new();
        p.entry(1).or_default().extend([("compute a".to_owned(), s(3, 200)), ("draws: mesh b + pixel c".to_owned(), s(1, 800))]);
        p.entry(AUCUNE).or_default().insert("layer: x".to_owned(), s(2, 4_000));
        assert_eq!(lignes(&p, 1_000_000, 2.0), [
            "etape=aucune sortes=1 reste=0.0000/0.0 | layer: x=2.0000/1.0",
            "etape=1 sortes=2 reste=0.0000/0.0 | draws: mesh b + pixel c=0.4000/0.5 | compute a=0.1000/1.5",
        ]);
        for n in 0..LOURDS as u64 + 5 {
            p.entry(1).or_default().insert(format!("compute {n:03}"), s(1, 10_000 - n));
        }
        for n in 2..20 {
            p.entry(n).or_default().insert("compute".to_owned(), s(1, 1));
        }
        let l = lignes(&p, 1_000_000, 1.0);
        assert_eq!(l.len(), LOURDES);
        assert_eq!(l[0].matches(" | ").count(), LOURDS);
        // Les cinq derniers, et les deux d'avant : 5 x 10 ms moins (120 + 121 + 122 + 123 + 124) us, puis 1 ms.
        let debut = format!("etape=1 sortes={} reste=50.3900/9.0 | compute 000=10.0000/1.0 | ", LOURDS + 7);
        assert!(l[0].starts_with(&debut), "{}", l[0]);
        assert!(l[1].starts_with("etape=aucune "));
    }
}
