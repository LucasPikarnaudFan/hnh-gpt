//! HNH, 28 déc. 2026 : la mémoire de la carte, palier par palier (`LARP_HNH_MEMOIRE_CARTE=1` ; sans
//! elle, rien ne change).
//!
//! Dans les deux parties du 28 décembre (15:10 et 17:13), la carte ne déborde jamais, mais il n'y reste
//! que 1 624 et 1 441 Mio libres en médiane. Moins il en reste, plus les gels sont fréquents (quatre
//! parties : 0,2 groupe par minute entre 1 500 et 2 400 Mio libres, 0,8 sous 1 200), et plus d'images
//! longues ont un fil du dessin qui attend qu'un objet de la carte soit créé : des liens observés, pas
//! des preuves. Avant la cible, à 465 Mio du budget, seul le regroupement des textures rendait des tas,
//! et seulement quand un quart en était libre ; 507 Mio de textures que rien ne montre restaient là.
//!
//! La règle garde libre un huitième du budget (1 860 Mio sur cette carte). Quand il n'y est plus, elle
//! rend, de ce qui ne se voit pas à ce qui se voit à peine :
//! 1. la place prise pour rien dans nos tas. Un tas ne se rend que vide, et il n'en reste qu'un par
//!    sorte : les 1 030 Mio libres en médiane sont surtout des trous dans des tas occupés. Les textures sont
//!    donc regroupées sans attendre qu'un quart de leurs tas soit libre, au pas ordinaire ; les tas de
//!    tampons neufs font 64 Mio au lieu de 128, pour se vider plus souvent ; et celui que l'on garde
//!    vide est rendu s'il n'a pas servi depuis 30 s, par le fil prévu pour cela ;
//! 2. si cela ne suffit pas en 900 images, les textures que rien ne montre : 2 Mio par image, jusqu'à en
//!    garder 256 Mio au lieu de 512 ;
//! 3. à moins de 930 Mio du budget (la cible moins une demi-réserve) pendant 300 images : jusqu'à en
//!    garder 128, et les deux bandes de textures les plus lointaines perdent un niveau (pression 1).
//!
//! Au-delà de la cible, puis du budget, la pression d'avant est inchangée (2, puis 4). Ce qu'un cran rend
//! ne suffit pas à le quitter, et un tas qu'il a fallu refaire peu après double l'attente du suivant :
//! rien n'est rendu puis repris sans fin. Rien de plus n'est rendu pendant une image déjà longue, ni
//! juste après une. La pression 1 ne presse pas le regroupement, dont les gros pas (32 Mio)
//! tomberaient dans une image.
//!
//! Une ligne par minute dit où en est la mémoire, ce qui a été rendu, et combien d'images longues
//! tombent sur un tas fait ou rendu.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::Figures;
use crate::hostmem::Place;

const M: u64 = 1 << 20;

/// Les paliers : rien à rendre, puis les tas, les textures gardées, le détail lointain.
const LARGE: u32 = 0;
const TAS: u32 = 1;
const GARDE: u32 = 2;
const PLEINE: u32 = 3;
/// La place à garder libre sur une grande carte.
const LIBRE_PLUS: u64 = 2048 * M;

/// Pour chaque palier après « large » : les images de suite au-dessus de son seuil pour y entrer, celles
/// assez bas pour en sortir, et de combien sous ce seuil. C'est plus que ce que le palier rend : 602 Mio
/// au plus dans les deux parties (470 de trous, et un tas gardé vide de chaque sorte), puis 256 et 128
/// Mio de textures gardées.
const ENTREE: [u32; 3] = [60, 900, 300];
const SORTIE: [u32; 3] = [900, 900, 450];
const RETOUR: [u64; 3] = [640 * M, 384 * M, 192 * M];
/// Les textures que rien ne montre (512 Mio au plus d'habitude) : ce qui en reste gardé aux deux
/// derniers paliers, et ce qui en est rendu par image.
const RESTE: [u64; 2] = [256 * M, 128 * M];
const PAS: u64 = 2 * M;
/// Depuis combien de temps un tas de tampons doit être vide pour être rendu. Quand il faut en refaire un
/// moins de [`REPRIS_MS`] après, c'est doublé, jusqu'à [`FROIDE_PLUS_MS`].
const FROIDE_MS: u64 = 30_000;
const FROIDE_PLUS_MS: u64 = 480_000;
const REPRIS_MS: u64 = 120_000;
/// Une image longue, une fois et demie l'ordinaire au moins : rien de plus n'est rendu pendant elle, ni
/// pendant celle d'après.
const LONGUE_MS: u64 = 50;
const MINUTE: Duration = Duration::from_secs(60);

/// Le palier et ce que les textures gardées peuvent tenir, lus par les autres fils.
static PALIER: AtomicU32 = AtomicU32::new(LARGE);
static GARDEES: AtomicU64 = AtomicU64::new(u64::MAX);
/// L'heure où l'image a commencé (0 : celle d'avant était longue), en millisecondes.
static DEBUT: AtomicU64 = AtomicU64::new(0);
/// Les octets des tas de tampons rendus par la règle, l'heure du dernier (0 : il a fallu en refaire un
/// depuis), et depuis combien de temps le suivant doit être vide.
static RENDUS: AtomicU64 = AtomicU64::new(0);
static RENDU_A: AtomicU64 = AtomicU64::new(0);
static FROIDE: AtomicU64 = AtomicU64::new(FROIDE_MS);
static SUIVI: Mutex<Option<Suivi>> = Mutex::new(None);

fn demandee() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| {
        let oui = std::env::var("LARP_HNH_MEMOIRE_CARTE").as_deref() == Ok("1");
        if oui {
            tracing::info!("memoire carte (HNH) : garder un huitieme du budget libre");
        }
        oui
    })
}

/// La règle agit.
fn active() -> bool {
    demandee()
}

/// Les paliers sont suivis, et la ligne par minute écrite.
fn suivie() -> bool {
    demandee()
}

/// Au-dessus de combien d'octets la carte est à ce palier.
fn seuil(f: &Figures, palier: u32) -> u64 {
    if palier == PLEINE {
        f.target().saturating_sub(f.reserve() / 2)
    } else {
        f.budget - (f.budget / 8).min(LIBRE_PLUS)
    }
}

/// Ce que les textures gardées peuvent tenir pendant cette image quand elles tiennent `tenues`, dont `pas`
/// peuvent partir.
fn plafond(palier: u32, tenues: u64, pas: u64) -> u64 {
    match palier {
        GARDE => tenues.saturating_sub(pas).max(RESTE[0]),
        PLEINE => tenues.saturating_sub(pas).max(RESTE[1]),
        _ => u64::MAX,
    }
}

/// Depuis combien de temps le prochain tas rendu devra être vide, s'il a fallu en refaire un `depuis`
/// millisecondes après avoir rendu le dernier : le double s'il a manqué trop tôt, la moitié sinon.
fn patience(froide: u64, depuis: u64) -> u64 {
    if depuis < REPRIS_MS { (froide * 2).min(FROIDE_PLUS_MS) } else { (froide / 2).max(FROIDE_MS) }
}

/// Le niveau que le rangement des tas doit suivre.
fn a_ranger(active: bool, niveau: u32) -> u32 {
    if active && niveau == 1 { 0 } else { niveau }
}

/// Les paliers, une image à la fois.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Echelle {
    palier: u32,
    /// Les images de suite au-dessus du seuil d'après, et assez bas pour quitter celui-ci.
    dessus: u32,
    dessous: u32,
}

impl Echelle {
    /// Une image de plus. Sans budget connu, rien n'est demandé.
    fn image(&mut self, carte: Option<Figures>) {
        let Some(f) = carte.filter(|f| f.budget != 0) else {
            *self = Self::default();
            return;
        };
        let i = self.palier as usize;
        let monte = self.palier < PLEINE && f.used > seuil(&f, self.palier + 1);
        let descend = self.palier > LARGE && f.used <= seuil(&f, self.palier).saturating_sub(RETOUR[i - 1]);
        self.dessus = if monte { self.dessus + 1 } else { 0 };
        self.dessous = if descend { self.dessous + 1 } else { 0 };
        if monte && self.dessus >= ENTREE[i] {
            *self = Self { palier: self.palier + 1, ..Self::default() };
        } else if descend && self.dessous >= SORTIE[i - 1] {
            *self = Self { palier: self.palier - 1, ..Self::default() };
        }
    }
}

/// Ce que tiennent les tas : les octets de ceux des textures, le nombre de ceux des tampons (toutes
/// sortes, celles de la mémoire du PC comprises).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Tas {
    textures: u64,
    tampons: u64,
}

/// Ce qui s'est passé depuis la dernière ligne.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Minute {
    /// Les images passées à chaque palier.
    paliers: [u64; 4],
    occupe_max: u64,
    /// Les octets de tas de textures faits et rendus, et les tas de tampons.
    textures: [u64; 2],
    tampons: [u64; 2],
    /// Les images où un tas a été fait, celles où il en a été rendu un, et les longues parmi elles.
    fait: [u64; 2],
    rendu: [u64; 2],
    longues: u64,
    longue_max_ms: u64,
}

impl Minute {
    /// Une image de `ms` finit : ce que les tas tenaient quand elle a commencé, et ce qu'ils tiennent.
    fn image(&mut self, ms: u64, avant: Tas, apres: Tas) {
        let textures = [
            apres.textures.saturating_sub(avant.textures),
            avant.textures.saturating_sub(apres.textures),
        ];
        let tampons = [apres.tampons.saturating_sub(avant.tampons), avant.tampons.saturating_sub(apres.tampons)];
        for i in 0..2 {
            self.textures[i] += textures[i];
            self.tampons[i] += tampons[i];
        }
        let longue = u64::from(ms >= LONGUE_MS);
        self.longues += longue;
        self.longue_max_ms = self.longue_max_ms.max(ms);
        for (vues, i) in [(&mut self.fait, 0), (&mut self.rendu, 1)] {
            if textures[i] + tampons[i] != 0 {
                vues[0] += 1;
                vues[1] += longue;
            }
        }
    }

    /// Une image commence à ce palier, avec `occupe` octets pris sur la carte.
    fn commence(&mut self, palier: u32, occupe: u64) {
        self.paliers[palier as usize] += 1;
        self.occupe_max = self.occupe_max.max(occupe);
    }
}

#[derive(Default)]
struct Suivi {
    echelle: Echelle,
    minute: Minute,
    /// Le début de l'image d'avant, et ce que les tas tenaient alors.
    avant: Option<(Instant, Tas)>,
    /// La durée ordinaire d'une image, en microsecondes (moyenne glissante ; 0 : pas encore connue).
    ordinaire: u64,
    /// L'heure de la dernière ligne, et le rangement des tas à ce moment (`crate::mips::compacted`).
    ligne: Option<Instant>,
    ranges: [u64; 4],
    rendus: u64,
}

/// Une image du jeu commence : suit les paliers, écrit la ligne, et rend la pression que la règle
/// demande aux textures (0 : aucune).
pub(super) fn image(carte: Option<Figures>) -> u32 {
    if !suivie() {
        return 0;
    }
    let maintenant = Instant::now();
    let tas = Tas {
        textures: crate::texheap::bytes().map_or(0, |[tas, _]| tas),
        tampons: crate::heaps::counts()[3],
    };
    let mut suivi = SUIVI.lock().unwrap_or_else(PoisonError::into_inner);
    let suivi = suivi.get_or_insert_with(Suivi::default);
    let mut longue = false;
    if let Some((debut, avant)) = suivi.avant.replace((maintenant, tas)) {
        let us = maintenant.duration_since(debut).as_micros() as u64;
        let ms = us / 1_000;
        suivi.minute.image(ms, avant, tas);
        // Au-dessous de 20 images par seconde toutes font 50 ms : la règle doit agir quand même.
        longue = ms >= LONGUE_MS && us * 2 >= suivi.ordinaire * 3;
        let borne = us.min(200_000);
        suivi.ordinaire = if suivi.ordinaire == 0 { borne } else { (suivi.ordinaire * 31 + borne) / 32 };
    }
    let palier_avant = suivi.echelle.palier;
    suivi.echelle.image(carte);
    let palier = suivi.echelle.palier;
    let occupe = carte.map_or(0, |f| f.used);
    suivi.minute.commence(palier, occupe);
    // Le palier qui agit : aucun tant que la règle n'est que suivie.
    let agit = if active() { palier } else { LARGE };
    let pas = if longue { 0 } else { PAS };
    DEBUT.store(if longue { 0 } else { crate::host::now_ms().max(1) }, Relaxed);
    PALIER.store(agit, Relaxed);
    GARDEES.store(plafond(agit, crate::mips::kept_bytes(), pas), Relaxed);
    if palier != palier_avant {
        tracing::info!(palier, palier_avant, occupe_mio = occupe / M, "memoire carte (HNH) : palier");
    }
    let debut = *suivi.ligne.get_or_insert(maintenant);
    if maintenant.duration_since(debut) >= MINUTE {
        suivi.ligne = Some(maintenant);
        ecrire(suivi, carte, tas);
    }
    u32::from(agit == PLEINE)
}

/// La ligne : tout est en Mio, et ce qui se compte l'est depuis la ligne d'avant.
fn ecrire(suivi: &mut Suivi, carte: Option<Figures>, tas: Tas) {
    let minute = std::mem::take(&mut suivi.minute);
    let ranges = crate::mips::compacted();
    let ranges_avant = std::mem::replace(&mut suivi.ranges, ranges);
    let rendus = RENDUS.load(Relaxed);
    let rendus_avant = std::mem::replace(&mut suivi.rendus, rendus);
    let compte = crate::hostmem::now();
    let usages = |place: Place| {
        let usages = compte.largest(place);
        usages.iter().map(|(usage, octets)| format!("{usage:?} {}", octets / M)).collect::<Vec<_>>().join(", ")
    };
    let libre = compte.free[Place::Card as usize].saturating_sub(compte.streamed_free);
    let plafond = GARDEES.load(Relaxed);
    tracing::info!(
        actif = active(),
        palier = suivi.echelle.palier,
        pression = super::pressure_level(),
        occupe = carte.map_or(0, |f| f.used) / M,
        occupe_max = minute.occupe_max / M,
        a_ne_pas_passer = carte.map_or(0, |f| seuil(&f, TAS)) / M,
        cible = carte.map_or(0, |f| f.target()) / M,
        budget = carte.map_or(0, |f| f.budget) / M,
        images_par_palier = ?minute.paliers,
        gardees = crate::mips::kept_bytes() / M,
        gardees_plafond = (plafond != u64::MAX).then_some(plafond / M),
        gardees_jetees = ranges[2].saturating_sub(ranges_avant[2]),
        deplacees = ranges[0].saturating_sub(ranges_avant[0]),
        tas_textures = tas.textures / M,
        tas_textures_libre = compte.streamed_free / M,
        tas_textures_faits = minute.textures[0] / M,
        tas_textures_rendus = minute.textures[1] / M,
        tas_tampons_libre = libre / M,
        tas_tampons_faits = minute.tampons[0],
        tas_tampons_rendus = minute.tampons[1],
        tas_vides_rendus = rendus.saturating_sub(rendus_avant) / M,
        images_tas_fait = minute.fait[0],
        images_tas_rendu = minute.rendu[0],
        longues = minute.longues,
        longues_tas_fait = minute.fait[1],
        longues_tas_rendu = minute.rendu[1],
        longue_max_ms = minute.longue_max_ms,
        carte = %usages(Place::Card),
        pc = %usages(Place::Pc),
        "memoire carte (HNH) : la minute"
    );
}

/// Ce que les textures que rien ne montre peuvent tenir (`crate::mips`, `Store::trim`) :
/// `u64::MAX` au large.
pub(crate) fn gardees() -> u64 {
    GARDEES.load(Relaxed)
}

/// Le niveau de pression pour le rangement des tas (`crate::mips::maintenance`) : la pression 1, que
/// la règle demande avant la cible, ne le presse pas.
pub(crate) fn pour_ranger(niveau: u32) -> u32 {
    a_ranger(active(), niveau)
}

/// Regrouper les textures sans attendre qu'un quart de leurs tas soit libre
/// (`crate::texheap::compaction_wanted`).
pub(crate) fn regrouper() -> bool {
    PALIER.load(Relaxed) >= TAS
}

/// Les tas de tampons neufs de la carte font 64 Mio (`crate::heaps::heap_size_of`), pour toute la partie.
pub(crate) fn petits_tas() -> bool {
    demandee()
}

/// Depuis combien de temps le tas de tampons gardé vide doit l'être pour être rendu
/// (`crate::heaps::trim_idle_card_spare`, une fois par seconde) ; `None` : il reste.
pub(crate) fn tas_froid() -> Option<u64> {
    if PALIER.load(Relaxed) < TAS {
        return None;
    }
    let debut = DEBUT.load(Relaxed);
    let calme = debut != 0 && crate::host::now_ms().saturating_sub(debut) < LONGUE_MS;
    calme.then(|| FROIDE.load(Relaxed))
}

/// Un tas de tampons vide, de `octets`, part vers le fil qui le rend ; `grand` : ce n'est pas l'un des
/// petits tas de 4 Mio du lancer de rayons.
pub(crate) fn tas_rendu(grand: bool, octets: u64) {
    RENDUS.fetch_add(octets, Relaxed);
    if grand {
        RENDU_A.store(crate::host::now_ms().max(1), Relaxed);
    }
}

/// Un grand tas de tampons de la carte vient d'être fait.
pub(crate) fn tas_fait() {
    let rendu = RENDU_A.swap(0, Relaxed);
    if rendu != 0 {
        let depuis = crate::host::now_ms().saturating_sub(rendu);
        FROIDE.store(patience(FROIDE.load(Relaxed), depuis), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La carte des deux parties : 14 870 Mio donnés, donc 1 859 à garder libres.
    fn carte(occupe: u64) -> Figures {
        Figures { budget: 14_870 * M, system: 14_870 * M, used: occupe * M }
    }

    fn pendant(e: &mut Echelle, images: u32, occupe: u64) -> u32 {
        for _ in 0..images {
            e.image(Some(carte(occupe)));
        }
        e.palier
    }

    #[test]
    fn au_large_rien_ne_change() {
        let mut e = Echelle::default();
        assert_eq!(pendant(&mut e, 10_000, 13_011), LARGE);
        assert_eq!(e, Echelle::default());
        assert_eq!(plafond(LARGE, 510 * M, PAS), u64::MAX);
        for niveau in 0..=4 {
            assert_eq!(a_ranger(false, niveau), niveau);
        }
    }

    #[test]
    fn les_seuils_se_suivent_sur_toutes_les_cartes() {
        let f = carte(0);
        assert_eq!([TAS, GARDE, PLEINE].map(|p| seuil(&f, p) / M), [13_011, 13_011, 13_940]);
        for go in [4u64, 6, 8, 10, 12, 16, 24, 32] {
            let f = Figures { budget: go << 30, system: go << 30, used: 0 };
            assert!(seuil(&f, TAS) < seuil(&f, PLEINE) && seuil(&f, PLEINE) < f.target());
            assert!(f.budget - seuil(&f, TAS) <= LIBRE_PLUS);
        }
    }

    #[test]
    fn un_palier_a_la_fois_et_pas_pour_une_pointe() {
        let mut e = Echelle::default();
        assert_eq!(pendant(&mut e, ENTREE[0] - 1, 14_600), LARGE);
        assert_eq!(pendant(&mut e, 1, 13_000), LARGE);
        for (i, palier) in [TAS, GARDE, PLEINE].into_iter().enumerate() {
            assert_eq!(pendant(&mut e, ENTREE[i] - 1, 14_600), palier - 1);
            assert_eq!(pendant(&mut e, 1, 14_600), palier);
        }
        assert_eq!(pendant(&mut e, 10_000, 14_600), PLEINE);
        // Le détail lointain n'est touché que près de la cible.
        assert_eq!(pendant(&mut Echelle::default(), 10_000, 13_900), GARDE);
        // Si les tas ont suffi, les textures gardées restent.
        let mut e = Echelle::default();
        assert_eq!(pendant(&mut e, 200, 13_100), TAS);
        assert_eq!(pendant(&mut e, 100_000, 12_900), TAS);
    }

    #[test]
    fn ce_qu_un_palier_rend_ne_le_fait_pas_quitter() {
        // Juste au-dessus de chaque seuil, puis moins tout ce que le palier rend.
        let entree = [60, 960, 1_260];
        let au_dessus = [13_012, 13_012, 13_941];
        for (i, rendu) in [602, 512 - RESTE[0] / M, (RESTE[0] - RESTE[1]) / M].into_iter().enumerate() {
            let mut e = Echelle::default();
            let palier = i as u32 + 1;
            assert_eq!(pendant(&mut e, entree[i], au_dessus[i]), palier);
            assert_eq!(pendant(&mut e, 100_000, au_dessus[i] - rendu), palier);
            assert_eq!(pendant(&mut e, SORTIE[i] - 1, 12_300), palier);
            assert_eq!(pendant(&mut e, 1, 12_300), palier - 1);
        }
    }

    #[test]
    fn sans_budget_tout_revient_comme_avant() {
        let mut e = Echelle::default();
        assert_eq!(pendant(&mut e, 2_000, 14_600), PLEINE);
        e.image(None);
        assert_eq!(e, Echelle::default());
        assert_eq!(pendant(&mut e, 2_000, 14_600), PLEINE);
        e.image(Some(Figures { budget: 0, ..carte(14_600) }));
        assert_eq!(e, Echelle::default());
    }

    #[test]
    fn les_textures_gardees_partent_apres_les_tas_et_par_petits_pas() {
        assert_eq!(plafond(TAS, 510 * M, PAS), u64::MAX);
        let mut tenues = 510 * M;
        for _ in 0..127 {
            // Pendant une image longue, rien de plus.
            assert_eq!(plafond(GARDE, tenues, 0), tenues);
            let limite = plafond(GARDE, tenues, PAS);
            assert_eq!(tenues - limite, PAS);
            tenues = limite;
        }
        assert_eq!(tenues, RESTE[0]);
        assert_eq!(plafond(GARDE, tenues, PAS), RESTE[0]);
        assert_eq!(plafond(PLEINE, tenues, PAS), RESTE[0] - PAS);
        assert_eq!(plafond(PLEINE, 0, PAS), RESTE[1]);
        // La pression d'avant la cible ne presse pas le regroupement ; celles d'après, si.
        assert_eq!([0, 1, 2, 3, 4].map(|n| a_ranger(true, n)), [0, 0, 2, 3, 4]);
    }

    #[test]
    fn un_tas_repris_trop_tot_fait_attendre_le_suivant() {
        assert_eq!(patience(FROIDE_MS, 10_000), 2 * FROIDE_MS);
        assert_eq!(patience(FROIDE_MS, REPRIS_MS), FROIDE_MS);
        assert_eq!((0..10).fold(FROIDE_MS, |f, _| patience(f, 0)), FROIDE_PLUS_MS);
    }

    #[test]
    fn la_minute_compte_les_tas_et_les_images_longues() {
        let tas = |textures: u64, tampons: u64| Tas { textures: textures * M, tampons };
        let mut m = Minute::default();
        m.image(20, tas(2_000, 9), tas(2_000, 9));
        m.image(90, tas(2_000, 9), tas(2_128, 9));
        m.image(20, tas(2_128, 9), tas(2_064, 10));
        m.image(50, tas(2_064, 10), tas(2_064, 8));
        m.image(170, tas(2_064, 8), tas(2_064, 8));
        assert_eq!(m.textures, [128 * M, 64 * M]);
        assert_eq!(m.tampons, [1, 2]);
        assert_eq!((m.fait, m.rendu), ([2, 1], [2, 1]));
        assert_eq!((m.longues, m.longue_max_ms), (3, 170));
        m.commence(GARDE, 13_500 * M);
        m.commence(PLEINE, 14_000 * M);
        m.commence(GARDE, 12_000 * M);
        assert_eq!((m.paliers, m.occupe_max), ([0, 0, 2, 1], 14_000 * M));
    }
}
