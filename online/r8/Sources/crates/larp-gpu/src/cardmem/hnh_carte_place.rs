//! HNH, 29 déc. 2026 : la carte garde ce que les rayons lisent, et le reprend après un débordement
//! (`LARP_HNH_CARTE_PLACE=1` ; sans elle, rien ne change).
//!
//! Partie du 29 décembre, 22:12 : quatre changements de réglage en 26 secondes, 18 561 Mio pris pour un budget de 15 209.
//! Windows a sorti des tas de la carte et ne les a pas ramenés : 1,1 à 1,7 Go sont restés dans la mémoire du PC jusqu'à la
//! fin, avec 2 Go libres sur la carte ; nos copies de positions prenaient 0,11 ns par triangle en médiane avant, 2,24
//! après. Sans débordement (17:07, 143 minutes, la carte pleine à 95 %), rien ne sort et rien ne ralentit.
//!
//! 1. Windows sort d'abord ce qui a la plus basse priorité. Nos tas de tampons avaient celle des textures, sous les images du
//!    jeu : ils prennent celle des images, et ceux des rayons (structures, positions) passent au-dessus ([`tas_fait`]).
//! 2. Cinq secondes après un débordement fini, s'il reste 500 Mio et si Windows en a gardé 300 au moins dans la mémoire du PC,
//!    chaque tas de la carte est sorti puis ramené, ceux des rayons d'abord, 128 Mio au plus à la fois, dix fois par seconde au
//!    plus ([`retour`]), trois fois par partie au plus ([`Reste`]). La carte est arrêtée pendant ce temps : une liste qui
//!    lirait un tas sorti la ferait perdre. Microsoft ne dit pas que cela ramène un tas : le journal dit combien de mémoire
//!    reste dehors avant et après, et `hnh_retour_banc` compare les remèdes.

use std::collections::VecDeque;
use std::sync::{Once, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::Figures;
use crate::hostmem::{POOLS, Place};

const M: u64 = 1 << 20;
/// Le rang des tas des rayons : au-dessus des images du jeu (haut, plus leur taille), sous le plus haut.
const RAYONS: D3D12_RESIDENCY_PRIORITY = D3D12_RESIDENCY_PRIORITY(D3D12_RESIDENCY_PRIORITY_HIGH.0 | 0xffff);
const TAMPONS: D3D12_RESIDENCY_PRIORITY = D3D12_RESIDENCY_PRIORITY_HIGH;
/// La place à laisser libre sous le budget pour ramener quoi que ce soit.
const GARDE: u64 = 500 * M;
const REGARD: Duration = Duration::from_millis(100);
/// Les regards de suite sous le budget pour dire le débordement fini, et l'attente avant de ramener.
const FINI: u32 = 10;
const ATTENTE_MS: u64 = 5_000;
/// Ce qui sort et revient en un arrêt.
const LOT: u64 = 128 * M;
/// Les Mio à trouver dehors pour ramener (la mesure est à 150 près), et les retours d'une partie.
const DEHORS: u64 = 300;
const RETOURS: u32 = 3;
/// Ce qui fait renoncer à un retour : les arrêts manqués de suite, et les regards sans la place (dix secondes en tout).
const MANQUES: u32 = 5;
const SANS_PLACE: u32 = 100;

pub(crate) fn active() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| {
        let oui = std::env::var("LARP_HNH_CARTE_PLACE").as_deref() == Ok("1");
        if oui {
            tracing::info!("place sur la carte (HNH) : les tas des rayons d'abord, et de retour apres un debordement");
        }
        oui
    })
}

/// Un tas de tampons vient d'être fait sur la carte ; `rayons` : pour les structures et les positions.
pub(crate) fn tas_fait(device: &ID3D12Device, tas: &ID3D12Heap, rayons: bool) {
    if !active() {
        return;
    }
    if let (Ok(device), Ok(objet)) = (device.cast::<ID3D12Device1>(), tas.cast::<ID3D12Pageable>()) {
        let (objets, rangs) = ([Some(objet)], [if rayons { RAYONS } else { TAMPONS }]);
        // SAFETY: un tas vivant et un rang, un de chaque.
        let _ = unsafe { device.SetResidencyPriority(1, objets.as_ptr(), rangs.as_ptr()) };
    }
    static FIL: Once = Once::new();
    FIL.call_once(|| {
        if let Err(e) = std::thread::Builder::new().name("hnh-place".into()).spawn(fil) {
            tracing::warn!(error = %e, "place sur la carte (HNH) : pas de fil pour la suivre");
        }
    });
}

/// La carte comme le retour la voit : la vraie ([`crate::host::hnh_place`]), ou celle des essais.
pub(crate) trait Carte {
    type Tas;
    /// Plus rien ne part vers la carte, et elle a fini tout ce qu'elle avait. Faux : elle n'a pas fini à temps, rien n'est arrêté.
    fn arreter(&mut self) -> bool;
    /// La place de ramener est toujours là, lue la carte arrêtée : un autre programme a pu la prendre depuis le regard.
    fn place(&mut self) -> bool;
    fn sortir(&mut self, lot: &[Self::Tas]) -> bool;
    fn ramener(&mut self, lot: &[Self::Tas]) -> bool;
    /// Un tas sorti vient de refuser de revenir, pour la `fois`-ième fois de cet arrêt : ce que dit [`refus`].
    fn patienter(&mut self, fois: u32);
    fn relancer(&mut self);
}

/// Sort `lot` de la carte et l'y ramène, la carte arrêtée du début à la fin : aucune liste ne lit un tas sorti, ni en vol, ni
/// partie entre-temps. Faux si rien n'est sorti : la carte n'a pas fini à temps, ou la place est partie depuis le regard.
pub(crate) fn retour<C: Carte>(carte: &mut C, lot: &[C::Tas]) -> bool {
    if !carte.arreter() {
        return false;
    }
    let sorti = carte.place() && carte.sortir(lot);
    if sorti && !carte.ramener(lot) {
        // Un tas à la fois : ceux qui ont la place reviennent. Tant qu'un seul manque, rien ne repart.
        let mut fois = 0;
        for tas in lot.chunks(1) {
            while !carte.ramener(tas) {
                fois += 1;
                carte.patienter(fois);
            }
        }
    }
    carte.relancer();
    sorti
}

/// Entre deux refus d'un même arrêt.
pub(crate) const REFUS: Duration = Duration::from_millis(10);

/// Que faire d'un tas sorti qui refuse de revenir.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refus {
    Attendre,
    /// Au bout d'un dixième de seconde, puis chaque seconde : rendre nos tas vides, et le dire.
    FaireDeLaPlace,
    /// Au bout de dix secondes : fermer le jeu, en disant pourquoi. Repartir sans ce tas ferait perdre la carte.
    Fermer,
}

pub(crate) fn refus(fois: u32) -> Refus {
    match fois {
        1_000.. => Refus::Fermer,
        n if n % 100 == 10 => Refus::FaireDeLaPlace,
        _ => Refus::Attendre,
    }
}

/// Des tas, et leurs octets.
type Lot<T> = (Vec<T>, u64);

/// Ce qui attend de revenir sur la carte, et ce qui y fait renoncer.
struct Reste<T> {
    lots: VecDeque<Lot<T>>,
    /// Commencés depuis le début de la partie.
    retours: u32,
    /// Les arrêts manqués de suite, et les regards sans la place depuis le début de ce retour.
    manques: u32,
    sans_place: u32,
    /// Les lots laissés en renonçant.
    laisses: usize,
}

impl<T> Reste<T> {
    fn neuf() -> Self {
        Self { lots: VecDeque::new(), retours: 0, manques: 0, sans_place: 0, laisses: 0 }
    }

    /// Commence un retour, si assez de mémoire est restée dehors (`dehors`, en Mio) et s'il en reste un à cette partie.
    fn commencer(&mut self, dehors: Option<u64>, tas: impl FnOnce() -> Vec<(T, u64)>) -> bool {
        let oui = self.retours < RETOURS && dehors.is_some_and(|mio| mio >= DEHORS);
        if oui {
            *self = Self { lots: en_lots(tas()), retours: self.retours + 1, ..Self::neuf() };
        }
        oui
    }

    /// Le lot à ramener maintenant, s'il y a la place. Un lot qui attend garde ses tas en vie, même ceux que nos réserves
    /// veulent rendre : sans la place, on les oublie tous après dix secondes.
    fn prochain(&mut self, place: bool) -> Option<Lot<T>> {
        if place {
            return self.lots.pop_front();
        }
        self.sans_place += 1;
        if self.sans_place >= SANS_PLACE {
            self.renoncer();
        }
        None
    }

    /// `lot` a eu son arrêt ; `sorti` : ce qu'a dit [`retour`]. Un lot manqué repasse.
    fn passe(&mut self, lot: Lot<T>, sorti: bool) {
        if sorti {
            self.manques = 0;
            return;
        }
        self.lots.push_front(lot);
        self.manques += 1;
        if self.manques >= MANQUES {
            self.renoncer();
        }
    }

    fn renoncer(&mut self) {
        self.laisses = self.lots.len();
        self.lots.clear();
    }
}

/// Des tas par lots de [`LOT`] au plus, un plus gros tout seul, dans leur ordre.
fn en_lots<T>(tas: Vec<(T, u64)>) -> VecDeque<Lot<T>> {
    let mut lots: VecDeque<Lot<T>> = VecDeque::new();
    for (t, octets) in tas {
        match lots.back_mut() {
            Some((lot, dedans)) if *dedans + octets <= LOT => {
                lot.push(t);
                *dedans += octets;
            }
            _ => lots.push_back((vec![t], octets)),
        }
    }
    lots
}

pub(crate) fn a_la_place(f: &Figures) -> bool {
    f.budget != 0 && f.used.saturating_add(GARDE) <= f.budget
}

#[derive(Debug, PartialEq, Eq)]
enum Quoi {
    Rien,
    Deborde,
    Fini { ms: u64, images: u64, pic: u64 },
    Ramener,
}

/// Les débordements, un regard à la fois.
#[derive(Default)]
struct Suivi {
    /// Celui en cours : depuis quand, depuis quelle image, le plus pris.
    cours: Option<(u64, u64, u64)>,
    dessous: u32,
    /// Quand le dernier a fini, tant que rien n'est ramené.
    fini: Option<u64>,
}

impl Suivi {
    fn regard(&mut self, f: &Figures, ms: u64, image: u64) -> Quoi {
        if f.over_budget() {
            (self.fini, self.dessous) = (None, 0);
            if let Some((.., pic)) = &mut self.cours {
                *pic = f.used.max(*pic);
                return Quoi::Rien;
            }
            self.cours = Some((ms, image, f.used));
            return Quoi::Deborde;
        }
        if let Some((depuis, premiere, pic)) = self.cours {
            self.dessous += 1;
            if self.dessous < FINI {
                return Quoi::Rien;
            }
            (self.cours, self.fini) = (None, Some(ms));
            return Quoi::Fini { ms: ms.saturating_sub(depuis), images: image.saturating_sub(premiere), pic };
        }
        if self.fini.is_some_and(|fin| ms.saturating_sub(fin) >= ATTENTE_MS) && a_la_place(f) {
            self.fini = None;
            return Quoi::Ramener;
        }
        Quoi::Rien
    }
}

/// Ce que la carte tient, par usage, et la place libre de nos tas.
#[derive(Clone, Copy)]
struct Photo {
    pris: u64,
    usages: [u64; POOLS.len()],
    libre: u64,
}

impl Photo {
    fn prendre(pris: u64) -> Self {
        let compte = crate::hostmem::now();
        let sur_la_carte = Place::Card as usize;
        Self { pris, usages: compte.pools.map(|p| p[sur_la_carte]), libre: compte.free[sur_la_carte] }
    }

    /// Ce qui a grossi depuis `avant`, du plus gros au moins, à partir de 32 Mio.
    fn grossi(&self, avant: &Self) -> String {
        let mut plus: Vec<(String, u64)> = POOLS
            .iter()
            .map(|&p| (format!("{p:?}"), self.usages[p as usize].saturating_sub(avant.usages[p as usize])))
            .chain([("libre dans nos tas".to_owned(), self.libre.saturating_sub(avant.libre))])
            .collect();
        let comptes = plus.iter().map(|(_, n)| n).sum::<u64>();
        plus.push(("hors de nos comptes".to_owned(), self.pris.saturating_sub(avant.pris).saturating_sub(comptes)));
        plus.retain(|(_, n)| *n >= 32 * M);
        plus.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        plus.iter().map(|(nom, n)| format!("{nom} +{}", n / M)).collect::<Vec<_>>().join(", ")
    }
}

/// Un retour en cours : ce qui est passé, le temps des arrêts, le plus long, et ceux où rien n'est sorti.
#[derive(Default)]
struct Bilan {
    tas: usize,
    octets: u64,
    ms: f64,
    pire: f64,
    manques: u32,
    dehors: Option<u64>,
}

fn fil() {
    let libre = crate::hnh_usure::lecteur_de_place();
    // Ce que Windows dit pris plus ce qui est vraiment libre : toujours la même somme tant que tout est sur la carte (15 248 à
    // 15 260 Mio le 29 décembre), plus après un débordement (16 400 à 16 928). Les autres programmes la bougent de 150.
    let somme = |pris: u64| libre.as_ref().map(|lire| lire() + pris / M).filter(|s| *s > pris / M);
    let Some(mut carte) = crate::host::hnh_place::Arret::neuf() else { return };
    let (mut suivi, mut reste, mut bilan) = (Suivi::default(), Reste::neuf(), Bilan::default());
    // (`calme` a deux à quatre secondes : d'avant ce qui fait déborder)
    let [mut calme, mut recente, mut pic] = [Photo::prendre(0); 3];
    let (mut reference, mut deja) = (None, false);
    for tour in 0u64.. {
        std::thread::sleep(REGARD);
        let Some(f) = super::fresh_figures() else { continue };
        let dehors = move |s: Option<u64>| reference.and_then(|r: u64| Some(s?.saturating_sub(r)));
        match suivi.regard(&f, crate::host::now_ms(), crate::frame::current()) {
            Quoi::Deborde => {
                (pic, deja) = (Photo::prendre(f.used), true);
                reste.lots.clear();
                tracing::warn!("place sur la carte (HNH) : debordement, {} Mio pris pour {}", f.used / M, f.budget / M);
            }
            Quoi::Fini { ms, images, pic: plus } => tracing::warn!(
                dans_la_memoire_du_pc = ?dehors(somme(f.used)),
                "place sur la carte (HNH) : debordement fini, {ms} ms, {images} images, {} Mio au plus pour {} ; a grossi : {}",
                plus / M,
                f.budget / M,
                pic.grossi(&calme)
            ),
            Quoi::Ramener => {
                bilan = Bilan { dehors: dehors(somme(f.used)), ..Bilan::default() };
                if !reste.commencer(bilan.dehors, crate::heaps::chauds) {
                    tracing::warn!(
                        dans_la_memoire_du_pc = ?bilan.dehors,
                        "place sur la carte (HNH) : rien n'est ramene (il faut {DEHORS} Mio dehors, et {RETOURS} retours au plus ; \
                         deja {})",
                        reste.retours
                    );
                }
            }
            Quoi::Rien if f.used > pic.pris && suivi.cours.is_some() => pic = Photo::prendre(f.used),
            Quoi::Rien if suivi.cours.is_none() && tour.is_multiple_of(20) => {
                (calme, recente) = (recente, Photo::prendre(f.used));
                if !deja {
                    reference = somme(f.used).or(reference);
                }
            }
            Quoi::Rien => {}
        }
        if reste.lots.is_empty() {
            continue;
        }
        if let Some(lot) = reste.prochain(a_la_place(&f)) {
            let debut = Instant::now();
            let sorti = retour(&mut carte, &lot.0);
            let ms = debut.elapsed().as_secs_f64() * 1e3;
            (bilan.ms, bilan.pire) = (bilan.ms + ms, bilan.pire.max(ms));
            if sorti {
                (bilan.tas, bilan.octets) = (bilan.tas + lot.0.len(), bilan.octets + lot.1);
            } else {
                bilan.manques += 1;
            }
            reste.passe(lot, sorti);
        }
        if reste.lots.is_empty() {
            let apres = super::fresh_figures().and_then(|f| dehors(somme(f.used)));
            tracing::warn!(
                avant = ?bilan.dehors,
                ?apres,
                "place sur la carte (HNH) : {} tas ({} Mio) sortis et ramenes en {:.0} ms d'arret, {:.1} au pire, {} arrets \
                 manques, {} lots laisses ; Mio de la carte dans la memoire du PC (a 150 pres) avant et apres",
                bilan.tas,
                bilan.octets / M,
                bilan.ms,
                bilan.pire,
                bilan.manques,
                reste.laisses
            );
        }
    }
}

#[cfg(test)]
mod tests;
