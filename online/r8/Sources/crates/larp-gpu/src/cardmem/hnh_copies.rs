//! HNH, 29 déc. 2026 : de la place en plus sur la carte pour les copies relues à chaque image
//! (`LARP_HNH_COPIES_CARTE=1` ; sans elle, rien ne change). `LARP_HNH_COPIES_CARTE=compte` compte
//! seulement, sans rien déplacer.
//!
//! Une copie de la mémoire du jeu ne se fait sur la carte que si celle-ci reste sous quatre cinquièmes
//! de son budget ([`super::placement_cap`]). Passé ce plafond, elle naît dans la mémoire du PC et y
//! reste : [`super::placeline`], qui sait la ramener, obéit au même plafond. La carte la lit alors à
//! travers le bus. Le 28 décembre à 15:10, la carte était au-dessus de ce plafond dans 190 images
//! mesurées sur 196, et une sur huit coûtait 13,8 ms de plus (46,9 contre 33,1) : les rayons de la
//! lumière indirecte y prenaient dix fois leur temps, nos copies de positions vingt-quatre fois. Rien
//! de tel dans la partie de 13:44, toujours sous le plafond. C'est un lien, pas une preuve, et aucune
//! copie n'est née ni partie aux entrées et aux sorties de cet état : s'il vient d'elles, c'est de
//! vieilles copies que la carte ne lit que par moments. Les lignes du journal sont là pour trancher.
//!
//! La règle : une copie d'au moins 1 Mio, que les ombrages n'écrivent jamais et que la carte relit
//! d'une image à l'autre, peut être ramenée au-dessus du plafond. Ces copies-là tiennent 256 Mio au
//! plus et laissent aux textures leur réserve ([`Figures::reserve`] : 932 Mio sous la cible sur cette
//! carte, et jamais moins de 512). Rien de plus sur une carte de moins de 10 Gio. Les sources des
//! constructions de rayons, que `placeline` ne compte pas comme des lectures (la plupart ne servent
//! qu'une fois), en sont si elles sont relues dans les quatre images.
//!
//! La carte lit les mêmes octets, ailleurs. Mais une fenêtre de la mémoire du PC sert aussi des vues
//! décalées (des éléments de 12 octets, `Shadow::on_element`), qu'une fenêtre de la carte laisse
//! vides : celles qui en ont servi restent au PC. La première vue décalée demandée après un retour
//! serait vide, comme dans toute fenêtre née sous le plafond ; le journal le dit alors (`buffer view:
//! not on an element of its host copy, left null`).
//!
//! Deux lignes au journal. Toutes les cinq secondes, des moyennes par image : ce qui est resté dans la
//! mémoire du PC, ce qui en est relu, ce qu'un ombrage y a écrit et qui sert encore, ce qui a été
//! ramené ou refusé. Et le nom des copies relues, à l'image même que mesure le relevé du temps de la
//! carte (`LARP_CARD_TIMES=echantillon:N` ; sans lui, avec la première ligne) : une image lente et une
//! image normale se comparent alors copie par copie. Un programme peut aussi choisir une vue par son
//! numéro dans le tas du jeu (les sommets et les trous des feuillages, pour les reflets et le soleil) :
//! rien ne dit alors laquelle il a lue, et `placeline` ne ramène jamais une copie lue seulement ainsi,
//! même sous le plafond. Celles-là sont comptées à part, sans dire qu'elles sont relues.

use std::cell::Cell;
use std::cmp::Reverse;
use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::Figures;
use crate::askwhy::Who;

const M: u64 = 1 << 20;
/// Ce que les copies ramenées au-dessus du plafond peuvent tenir ensemble.
const PLUS: u64 = 256 * M;
/// La distance à la cible où elles s'arrêtent, au moins : la réserve des textures est souvent plus
/// grande ([`libre`]).
const MARGE: u64 = 512 * M;
/// Ce qui en est ramené par image. Une copie plus grosse ne l'est jamais.
const PAR_IMAGE: u64 = 16 * M;
/// Deux constructions de rayons qui lisent une copie à ce nombre d'images l'une de l'autre, au plus :
/// elle est relue, pas lue une fois.
const DE_SUITE: u64 = 4;
const PERIODE: Duration = Duration::from_secs(5);
/// Les copies nommées à une image, au plus.
const NOMMEES: usize = 64;

/// Les octets des copies ramenées au-dessus du plafond et encore vivantes.
static TENUS: AtomicU64 = AtomicU64::new(0);
/// Ceux ramenés depuis la dernière ligne.
static RAMENES: AtomicU64 = AtomicU64::new(0);
/// Depuis la dernière ligne : les images, puis, par paires, le nombre et les octets des copies vues à
/// chaque image ([`Releve::vue`]).
static VUES: [AtomicU64; SOMMES] = [const { AtomicU64::new(0) }; SOMMES];
const SOMMES: usize = 13;
/// Le rang de chaque paire : restées dans la mémoire du PC faute de place ; de celles-là, relues,
/// relues par les constructions de rayons, et relues mais trop grosses pour revenir ([`PAR_IMAGE`]) ;
/// celles qu'un ombrage a écrites, qui ne reviennent jamais, et dont la carte se sert encore ; et
/// celles, des deux sortes, que rien ne lit sauf peut-être un programme par le numéro d'une vue.
const RESTEES: usize = 1;
const RELUES: usize = 3;
const RAYONS: usize = 5;
const TROP_GROSSES: usize = 7;
const ECRITES_SERVENT: usize = 9;
const PAR_NUMERO: usize = 11;
/// Depuis la dernière ligne : les copies restées dans la mémoire du PC que les ombrages se sont mis à
/// écrire.
static ECRITES: AtomicU64 = AtomicU64::new(0);
/// Depuis la dernière ligne : les retours essayés qui n'ont pas abouti (la limite de toutes les
/// copies sur la carte, ou la copie a changé entre-temps), et le plus long, en microsecondes.
static REFUSES: AtomicU64 = AtomicU64::new(0);
static PLUS_LONG: AtomicU64 = AtomicU64::new(0);
static LIGNE: Mutex<Option<Instant>> = Mutex::new(None);

thread_local! {
    /// Pendant que ce fil ramène une copie : les octets accordés au-dessus du plafond.
    static ACCORDES: Cell<Option<u64>> = const { Cell::new(None) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choix {
    Non,
    Compte,
    Oui,
}

fn lu(valeur: Option<&str>) -> Choix {
    match valeur.map(str::trim) {
        Some("1") => Choix::Oui,
        Some("compte") => Choix::Compte,
        _ => Choix::Non,
    }
}

fn choix() -> Choix {
    static CHOIX: OnceLock<Choix> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let choix = lu(std::env::var("LARP_HNH_COPIES_CARTE").ok().as_deref());
        if choix != Choix::Non {
            tracing::info!(
                ?choix,
                "copies carte (HNH) : les copies relues a chaque image"
            );
        }
        choix
    })
}

/// Les copies restées dans la mémoire du PC sont comptées.
pub(super) fn comptees() -> bool {
    choix() != Choix::Non
}

/// Un usage qui lit ou écrit la copie sur la carte à chaque fois ; les copies d'un bloc à l'autre,
/// que `placeline` ne compte pas non plus, n'en sont pas.
fn sur_place(qui: Who) -> bool {
    !matches!(qui, Who::CopySource | Who::CopyDest | Who::Fill)
}

/// Une vue d'une table : c'est par là que les rayons lisent la fiche de chaque forme.
fn d_une_table(qui: Who) -> bool {
    matches!(
        qui,
        Who::TableSrv | Who::TableUav | Who::TableCbv | Who::TableOther
    )
}

/// Ce qu'une copie garde pour cette règle, dans [`super::placeline::Mark`].
pub(super) struct Suivi {
    /// L'image, plus un, de la dernière construction de rayons qui l'a lue (0 : aucune).
    rayons: AtomicU64,
    /// De même, de la dernière qui l'a relue ([`de_suite`]) : une source lue une fois n'y est pas.
    relue: AtomicU64,
    /// De même, du dernier usage par une table, et du dernier passage où une vue du tas la lisait, que
    /// des programmes choisissent par son numéro.
    table: AtomicU64,
    numero: AtomicU64,
    /// Un ombrage l'a écrite pendant qu'elle était comptée : 1, puis l'image, plus deux, du dernier
    /// usage (0 : jamais écrite, ou rien n'est compté).
    ecrite: AtomicU64,
    /// Ce qu'elle tient au-dessus du plafond, rendu quand elle part.
    plus: AtomicU64,
}

impl Suivi {
    pub(super) const fn new() -> Self {
        Self {
            rayons: AtomicU64::new(0),
            relue: AtomicU64::new(0),
            table: AtomicU64::new(0),
            numero: AtomicU64::new(0),
            ecrite: AtomicU64::new(0),
            plus: AtomicU64::new(0),
        }
    }

    /// Une construction de rayons lit la copie : si c'est une relecture, elle compte comme une lecture.
    pub(super) fn relue(&self) -> bool {
        comptees() && self.lecture(crate::frame::current()) && choix() == Choix::Oui
    }

    /// Une construction de rayons la lit pendant l'image `image` : est-ce une relecture ?
    fn lecture(&self, image: u64) -> bool {
        let avant = self.rayons.swap(image + 1, Relaxed);
        let relue = de_suite(avant, image + 1);
        if relue {
            self.relue.store(image + 1, Relaxed);
        }
        relue
    }

    /// Une construction de rayons l'a relue pendant l'image `image`, ou celle d'avant.
    pub(super) fn par_les_rayons(&self, image: u64) -> bool {
        recente(&self.relue, image)
    }

    /// La carte lit la copie.
    pub(super) fn lue(&self, qui: Who) {
        if d_une_table(qui) && comptees() {
            self.table.store(crate::frame::current() + 1, Relaxed);
        }
    }

    /// Une vue du tas du jeu lit la copie, et un programme en choisit par leur numéro.
    pub(super) fn par_numero(&self) {
        self.numero.store(crate::frame::current() + 1, Relaxed);
    }

    /// Un ombrage écrit la copie, pour la première fois.
    pub(super) fn ecrite(&self) {
        if comptees() && self.ecrite.fetch_max(1, Relaxed) == 0 {
            ECRITES.fetch_add(1, Relaxed);
        }
    }

    /// Un ombrage l'a écrite, et elle est encore comptée pour ça (jamais, éteint).
    pub(super) fn est_ecrite(&self) -> bool {
        self.ecrite.load(Relaxed) != 0
    }

    /// Un usage de plus d'une copie que `placeline` ne ramène plus.
    pub(super) fn encore(&self, qui: Who) {
        if self.est_ecrite() {
            self.usage(qui, crate::frame::current());
            self.lue(qui);
        }
    }

    fn usage(&self, qui: Who, image: u64) {
        if sur_place(qui) && (qui != Who::RtRange || self.lecture(image)) {
            self.ecrite.fetch_max(image + 2, Relaxed);
        }
    }

    /// Écrite par un ombrage, elle a servi pendant l'image `image`, ou celle d'avant.
    fn sert_encore(&self, image: u64) -> bool {
        self.ecrite.load(Relaxed) > image.max(1)
    }

    /// La copie vient d'être faite par ce fil pour en remplacer une ([`pendant`]).
    pub(super) fn ramenee(&self) {
        let octets = ACCORDES.get().unwrap_or(0);
        if octets != 0 {
            self.plus.store(octets, Relaxed);
            TENUS.fetch_add(octets, Relaxed);
            RAMENES.fetch_add(octets, Relaxed);
        }
    }
}

impl Drop for Suivi {
    fn drop(&mut self) {
        let octets = *self.plus.get_mut();
        if octets != 0 {
            TENUS.fetch_sub(octets, Relaxed);
        }
    }
}

/// `quand` (une image, plus un ; 0 : jamais) est l'image `image`, ou celle d'avant.
fn recente(quand: &AtomicU64, image: u64) -> bool {
    let quand = quand.load(Relaxed);
    quand != 0 && quand >= image
}

fn de_suite(avant: u64, image: u64) -> bool {
    avant != 0 && avant < image && image - avant <= DE_SUITE
}

/// Ce qui peut encore être ramené au-dessus du plafond, quand `tenus` octets l'ont été et que `places`
/// l'ont été depuis le relevé `f`.
fn libre(f: Figures, places: u64, tenus: u64) -> u64 {
    if f.budget < super::SHARE_UNDER {
        return 0;
    }
    let plafond = f.target().saturating_sub(f.reserve().max(MARGE));
    plafond
        .saturating_sub(f.used.saturating_add(places))
        .min(PLUS.saturating_sub(tenus))
}

/// Ce qui peut l'être pendant cette image (0 : éteint).
pub(super) fn place() -> u64 {
    if choix() != Choix::Oui {
        return 0;
    }
    let (figures, _, places) = super::look();
    figures.map_or(0, |f| libre(f, places, TENUS.load(Relaxed)).min(PAR_IMAGE))
}

/// Une copie que `placeline` ramènerait reste au PC : elle a servi des vues décalées, qui seraient
/// vides sur la carte. (Éteint, rien n'est demandé et rien ne change.)
pub(super) fn reste_au_pc(decalee: impl FnOnce() -> bool) -> bool {
    choix() == Choix::Oui && decalee()
}

/// `ramener` remplace une copie de la mémoire du PC par une copie sur la carte : pendant ce temps, et
/// pour ce fil seulement, le plafond peut être passé ([`accorde`]).
pub(super) fn pendant(ramener: impl FnOnce() -> bool) -> bool {
    if !comptees() {
        return ramener();
    }
    let debut = Instant::now();
    if choix() == Choix::Oui {
        ACCORDES.set(Some(0));
    }
    let faite = ramener();
    ACCORDES.set(None);
    PLUS_LONG.fetch_max(debut.elapsed().as_micros() as u64, Relaxed);
    if !faite {
        REFUSES.fetch_add(1, Relaxed);
    }
    faite
}

/// Une copie de `octets` refusée par le plafond peut quand même se faire sur la carte.
pub(super) fn accorde(f: Figures, places: u64, octets: u64) -> bool {
    if ACCORDES.get().is_none() || octets > libre(f, places, TENUS.load(Relaxed)) {
        return false;
    }
    ACCORDES.set(Some(octets));
    true
}

/// Dans quel ordre les ramener : celles que relisent les constructions de rayons, puis les plus
/// récentes. Éteint, l'ordre d'avant.
pub(super) fn ranger<T>(mut copies: Vec<T>, rayons: impl Fn(&T) -> bool) -> Vec<T> {
    if choix() == Choix::Oui {
        ordre(&mut copies, rayons);
    }
    copies
}

fn ordre<T>(copies: &mut [T], rayons: impl Fn(&T) -> bool) {
    copies.reverse();
    copies.sort_by_key(|copie| !rayons(copie));
}

/// Une copie de la mémoire du PC dont la carte s'est servie, pour la ligne qui les nomme.
struct Nom {
    adresse: u64,
    octets: u64,
    /// Ce qu'elle est, une lettre chacun ([`LETTRES`]).
    est: [bool; LETTRES.len()],
}

/// Relue par les constructions de rayons ; lue par une table ; lisible par le numéro d'une vue ;
/// écrite par un ombrage ; a servi des vues décalées.
const LETTRES: [char; 5] = ['r', 't', 'n', 'e', 'd'];

/// Ce qu'une image montre des copies restées dans la mémoire du PC.
pub(super) struct Releve {
    image: u64,
    sommes: [u64; SOMMES],
    /// La ligne des moyennes est due.
    due: bool,
    /// Les copies dont la carte s'est servie, si cette image les nomme.
    noms: Option<Vec<Nom>>,
}

impl Releve {
    /// L'image `image` commence (`None` : éteint).
    pub(super) fn neuf(image: u64) -> Option<Self> {
        if !comptees() {
            return None;
        }
        let mut derniere = LIGNE.lock().unwrap_or_else(PoisonError::into_inner);
        let due = derniere.is_some_and(|quand| quand.elapsed() >= PERIODE);
        if due || derniere.is_none() {
            *derniere = Some(Instant::now());
        }
        let nommer = if crate::cardzones::sampling() {
            crate::cardzones::times()
        } else {
            due
        };
        Some(Self::de(image, due, nommer))
    }

    fn de(image: u64, due: bool, nommer: bool) -> Self {
        let mut sommes = [0; SOMMES];
        sommes[0] = 1;
        Self {
            image,
            sommes,
            due,
            noms: nommer.then(Vec::new),
        }
    }

    /// Une copie restée dans la mémoire du PC, à `adresse` : `saine` si aucun ombrage ne l'a écrite,
    /// `lue` si la carte l'a lue pendant cette image ou celle d'avant, `decalee` si elle a servi des
    /// vues décalées.
    pub(super) fn vue(
        &mut self,
        (adresse, octets): (u64, u64),
        saine: bool,
        lue: bool,
        suivi: &Suivi,
        decalee: impl FnOnce() -> bool,
    ) {
        let rayons = suivi.par_les_rayons(self.image);
        let numero = recente(&suivi.numero, self.image);
        let sert = if saine {
            lue || rayons
        } else {
            suivi.sert_encore(self.image)
        };
        for (rang, oui) in [
            (RESTEES, saine),
            (RELUES, saine && sert),
            (RAYONS, saine && rayons),
            (TROP_GROSSES, saine && sert && octets > PAR_IMAGE),
            (ECRITES_SERVENT, !saine && sert),
            (PAR_NUMERO, !sert && numero),
        ] {
            if oui {
                self.sommes[rang] += 1;
                self.sommes[rang + 1] += octets;
            }
        }
        if sert && let Some(noms) = &mut self.noms {
            noms.push(Nom {
                adresse,
                octets,
                est: [
                    rayons,
                    recente(&suivi.table, self.image),
                    numero,
                    !saine,
                    decalee(),
                ],
            });
        }
    }

    /// Au journal, ce qui est dû à cette image.
    pub(super) fn dire(self) {
        for (somme, ici) in VUES.iter().zip(self.sommes) {
            somme.fetch_add(ici, Relaxed);
        }
        if let Some(noms) = self.noms {
            let octets: u64 = noms.iter().map(|nom| nom.octets).sum();
            let copies = noms.len();
            let [par_numero, par_numero_octets] =
                [PAR_NUMERO, PAR_NUMERO + 1].map(|rang| self.sommes[rang]);
            tracing::info!(
                image = self.image,
                mesuree = crate::cardzones::sampling(),
                copies,
                mio = octets / M,
                par_numero,
                par_numero_mio = par_numero_octets / M,
                "copies carte (HNH) : lues dans la memoire du PC a cette image (adresse:Mio, r rayons, \
                 t table, n numero, e ecrite, d vues decalees) :{}",
                nommees(noms)
            );
        }
        if self.due {
            moyennes();
        }
    }
}

/// Les plus grosses d'abord, puis celles des constructions de rayons, puis par adresse : deux lignes
/// se comparent même coupées à [`NOMMEES`].
fn nommees(mut noms: Vec<Nom>) -> String {
    noms.sort_by_key(|nom| (Reverse(nom.octets), !nom.est[0], nom.adresse));
    let mut r = String::new();
    for nom in noms.iter().take(NOMMEES) {
        let _ = write!(r, " {:x}:{}", nom.adresse, nom.octets.div_ceil(M));
        r.extend(
            LETTRES
                .iter()
                .zip(nom.est)
                .filter(|(_, est)| *est)
                .map(|(lettre, _)| lettre),
        );
    }
    r
}

/// La ligne des moyennes, et de nouveau rien.
fn moyennes() {
    let sommes: [u64; SOMMES] = std::array::from_fn(|n| VUES[n].swap(0, Relaxed));
    let images = sommes[0].max(1);
    let nombre = |rang: usize| sommes[rang] as f64 / images as f64;
    let mio = |rang: usize| nombre(rang + 1) / M as f64;
    let (figures, _, places) = super::look();
    let tenus = TENUS.load(Relaxed);
    tracing::info!(
        images,
        restees = format_args!("{:.1}", nombre(RESTEES)),
        restees_mio = format_args!("{:.1}", mio(RESTEES)),
        relues = format_args!("{:.1}", nombre(RELUES)),
        relues_mio = format_args!("{:.1}", mio(RELUES)),
        rayons = format_args!("{:.1}", nombre(RAYONS)),
        rayons_mio = format_args!("{:.1}", mio(RAYONS)),
        ecrites = ECRITES.swap(0, Relaxed),
        ecrites_servent = format_args!("{:.1}", nombre(ECRITES_SERVENT)),
        ecrites_servent_mio = format_args!("{:.1}", mio(ECRITES_SERVENT)),
        par_numero = format_args!("{:.1}", nombre(PAR_NUMERO)),
        par_numero_mio = format_args!("{:.1}", mio(PAR_NUMERO)),
        ramenees_mio = RAMENES.swap(0, Relaxed) / M,
        tenues_mio = tenus / M,
        trop_grandes = format_args!("{:.1}", nombre(TROP_GROSSES)),
        trop_grandes_mio = format_args!("{:.1}", mio(TROP_GROSSES)),
        refusees = REFUSES.swap(0, Relaxed),
        plus_long_us = PLUS_LONG.swap(0, Relaxed),
        libre_mio = figures.map_or(0, |f| libre(f, places, tenus)) / M,
        occupe_mio = figures.map_or(0, |f| f.used) / M,
        "copies carte (HNH) : copies de la memoire du PC, moyennes par image"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carte(budget: u64, used: u64) -> Figures {
        Figures {
            budget: budget * M,
            system: budget * M,
            used: used * M,
        }
    }

    #[test]
    fn eteint_sans_reglage() {
        assert_eq!(lu(None), Choix::Non);
        assert_eq!(lu(Some("0")), Choix::Non);
        assert_eq!(lu(Some("")), Choix::Non);
        assert_eq!(lu(Some("compte")), Choix::Compte);
        assert_eq!(lu(Some(" compte ")), Choix::Compte);
        assert_eq!(lu(Some("1")), Choix::Oui);
        assert_eq!(lu(Some("1 ")), Choix::Oui);
    }

    #[test]
    fn la_place_des_textures_reste_libre() {
        // Cette carte : cible a 14 446 Mio, reserve des textures 932, donc rien au-dela de 13 514.
        assert_eq!(libre(carte(14_912, 13_130), 0, 0), 256 * M);
        assert_eq!(libre(carte(14_912, 13_130), 0, 200 * M), 56 * M);
        assert_eq!(libre(carte(14_912, 13_130), 0, 300 * M), 0);
        assert_eq!(libre(carte(14_912, 13_480), 0, 0), 34 * M);
        assert_eq!(libre(carte(14_912, 13_480), 30 * M, 0), 4 * M);
        assert_eq!(libre(carte(14_912, 13_520), 0, 0), 0);
        // Une carte de 8 Go : rien de plus.
        assert_eq!(libre(carte(7_500, 3_000), 0, 0), 0);
    }

    #[test]
    fn une_source_lue_une_fois_ne_compte_pas() {
        assert!(!de_suite(0, 1));
        assert!(!de_suite(10, 10));
        assert!(de_suite(9, 10));
        assert!(de_suite(6, 10));
        assert!(!de_suite(5, 10));

        let suivi = Suivi::new();
        assert!(!suivi.par_les_rayons(0));
        assert!(!suivi.lecture(20));
        assert!(!suivi.lecture(20), "deux fois dans la meme image");
        assert!(!suivi.par_les_rayons(20));
        assert!(suivi.lecture(22));
        assert!(suivi.par_les_rayons(22) && suivi.par_les_rayons(23));
        assert!(!suivi.par_les_rayons(24));
        // Laissee longtemps, elle repart de zero.
        assert!(!suivi.lecture(40));
        assert!(!suivi.par_les_rayons(40));
    }

    #[test]
    fn une_copie_ecrite_compte_tant_qu_elle_sert() {
        let suivi = Suivi::new();
        suivi.encore(Who::TableSrv);
        assert!(!suivi.est_ecrite(), "jamais ecrite : rien n'est garde");
        suivi.ecrite.store(1, Relaxed);
        assert!(suivi.est_ecrite() && !suivi.sert_encore(0) && !suivi.sert_encore(30));
        suivi.usage(Who::CopySource, 30);
        suivi.usage(Who::RtRange, 30);
        assert!(!suivi.sert_encore(30));
        suivi.usage(Who::TableUav, 30);
        assert!(suivi.sert_encore(30) && suivi.sert_encore(31));
        assert!(!suivi.sert_encore(32));
        suivi.usage(Who::RtRange, 32);
        assert!(suivi.sert_encore(32) && suivi.par_les_rayons(32));
    }

    #[test]
    fn une_image_compte_et_nomme_ce_qui_sert() {
        let mut releve = Releve::de(50, false, true);
        let (seule, relue, ecrite) = (Suivi::new(), Suivi::new(), Suivi::new());
        relue.lecture(49);
        relue.lecture(50);
        ecrite.ecrite.store(1, Relaxed);
        ecrite.usage(Who::TableUav, 49);
        ecrite.table.store(50, Relaxed);
        relue.numero.store(51, Relaxed);
        relue.table.store(49, Relaxed);
        let non = || false;
        releve.vue((0x100_0000, 4 * M), true, false, &seule, || {
            panic!("pas nommee")
        });
        releve.vue((0x200_0000, 4 * M), true, true, &seule, || true);
        releve.vue((0x300_0000, 20 * M), true, true, &seule, non);
        releve.vue((0x500_0000, 4 * M), true, false, &relue, non);
        releve.vue((0x600_0000, 4 * M + 1), false, false, &ecrite, non);
        let paire = |rang: usize| (releve.sommes[rang], releve.sommes[rang + 1]);
        assert_eq!(releve.sommes[0], 1);
        assert_eq!(paire(RESTEES), (4, 32 * M));
        assert_eq!(paire(RELUES), (3, 28 * M));
        assert_eq!(paire(RAYONS), (1, 4 * M));
        assert_eq!(paire(TROP_GROSSES), (1, 20 * M));
        assert_eq!(paire(ECRITES_SERVENT), (1, 4 * M + 1));
        assert_eq!(
            nommees(releve.noms.take().unwrap()),
            " 3000000:20 6000000:5te 5000000:4rn 2000000:4d"
        );
        // Lue seulement par numero : a part, et sans nom.
        let mut releve = Releve::de(50, false, true);
        let numero = Suivi::new();
        numero.numero.store(50, Relaxed);
        releve.vue((0x100_0000, 4 * M), true, false, &numero, non);
        releve.vue((0x100_0000, 4 * M), true, true, &numero, non);
        assert_eq!(releve.sommes[RESTEES], 2);
        assert_eq!(releve.sommes[RELUES], 1);
        assert_eq!(releve.sommes[PAR_NUMERO], 1);
        assert_eq!(nommees(releve.noms.take().unwrap()), " 1000000:4n");
        // Une image qui ne nomme rien compte autant.
        let mut releve = Releve::de(50, false, false);
        releve.vue((0x200_0000, 4 * M), true, true, &seule, || {
            panic!("pas nommee")
        });
        assert_eq!(releve.sommes[RELUES], 1);
        assert!(releve.noms.is_none());
    }

    #[test]
    fn soixante_quatre_noms_au_plus() {
        let noms = (0..70).map(|n| Nom {
            adresse: n << 22,
            octets: if n == 69 { 8 * M } else { 4 * M },
            est: [n == 68, false, false, false, false],
        });
        let ligne = nommees(noms.collect());
        assert_eq!(ligne.split_whitespace().count(), NOMMEES);
        assert!(
            ligne.starts_with(" 11400000:8 11000000:4r 0:4 400000:4 "),
            "{ligne}"
        );
    }

    #[test]
    fn les_rayons_puis_les_plus_recentes() {
        let mut copies = [1, 2, 3, 4, 5];
        ordre(&mut copies, |&n| n == 2 || n == 4);
        assert_eq!(copies, [4, 2, 5, 3, 1]);
    }

    #[test]
    fn ce_qui_est_pris_est_rendu_avec_la_copie() {
        let f = carte(14_912, 13_130);
        // Hors d'un deplacement, le plafond tient.
        assert!(!accorde(f, 0, M));
        ACCORDES.set(Some(0));
        assert!(!accorde(f, 0, 257 * M));
        assert!(accorde(f, 0, 100 * M));
        let suivi = Suivi::new();
        suivi.ramenee();
        ACCORDES.set(None);
        assert_eq!(TENUS.load(Relaxed), 100 * M);
        Suivi::new().ramenee();
        assert_eq!(TENUS.load(Relaxed), 100 * M);
        drop(suivi);
        assert_eq!(TENUS.load(Relaxed), 0);
    }
}
