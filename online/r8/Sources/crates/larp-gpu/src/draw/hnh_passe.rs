//! HNH, 24 déc. 2026 : la passe des tampons choisis par un indice calculé (`State::heap_buffers`), sans
//! arrêter les autres listes (essai `passe` de `LARP_HNH_ESSAIS`, ou `LARP_HNH_PASSE_LEGERE=1` ; coupé
//! par défaut).
//!
//! Une fois par image, la première liste qui en a besoin remet à jour les vues de tampons du tas de
//! descripteurs. Dans la partie du 24 décembre elle dure 3,3 ms en médiane, et presque tous les fils qui
//! traduisent les listes du jeu dorment derrière elle : 78 % de leurs attentes de verrou.
//!
//! Ils n'attendent que pour repartir avec l'adresse d'une table, qui ne change jamais. Ce que la passe
//! écrit (les vues, et la table des pas d'éléments), seule la carte le lit, quand la liste s'exécute. Ici
//! une liste qui la trouve en cours retient donc qu'elle en dépend ([`Porte::commencer`] le lui fait noter)
//! et continue ; c'est son envoi qui attend la fin ([`avant_envoi`]). Les remises à jour que la passe demande
//! vont dans la liste qui la fait, avec ou sans cet essai : les autres ne les ont jamais eues.
//!
//! À part, coupé par défaut ([`liste_tenue`]) : la liste des copies que les vues lisent, tenue à jour dans
//! `Picks` au lieu d'être jetée et refaite en entier dès qu'une étendue change, et les compteurs de ces
//! copies appelés d'avance ([`appeler`]). Mesuré le 24 décembre : la passe y gagne 11 à 14 %, loin des
//! 50 % qu'il fallait pour l'allumer.

use std::sync::atomic::{AtomicU64, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use crate::host::HostList;
use crate::shadow::Shadow;
use crate::stall::{self, Doing};

/// Où en est la passe. Son numéro est celui de son image, plus un.
pub(super) struct Porte {
    /// La dernière finie. Ceux qui attendent une passe avant un envoi dorment sur cette valeur.
    faite: AtomicU64,
    /// La dernière commencée, dite une fois `verrou` pris ; 0 si elle a échoué.
    en_cours: AtomicU64,
    /// Tenu par le fil qui la fait, du début à la fin.
    verrou: Mutex<()>,
}

/// Une liste qui n'attend pas ici une passe en cours : elle retient de laquelle elle dépend, et son envoi
/// l'attend.
pub(super) trait Retient {
    fn depend_de_la_passe(&self, numero: u64);
}

impl Retient for HostList {
    fn depend_de_la_passe(&self, numero: u64) {
        HostList::depend_de_la_passe(self, numero);
    }
}

/// Ce qu'a donné l'attente d'une passe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attente {
    /// Aucune à attendre, ou déjà finie.
    Rien,
    /// Elle ne l'était pas ; elle l'est, après ce temps.
    Finie(Duration),
    /// Son fil a échoué et personne ne l'a refaite : partir sans elle plutôt que d'attendre pour toujours.
    Echouee,
}

/// La passe que ce fil fait. Rendue sans [`Passe::finir`] (il a échoué) : la prochaine liste la refait.
pub(super) struct Passe<'a> {
    porte: &'a Porte,
    numero: u64,
    _verrou: MutexGuard<'a, ()>,
}

/// Celle du jeu.
pub(super) static PORTE: Porte = Porte::neuve();

impl Porte {
    pub(super) const fn neuve() -> Self {
        Self { faite: AtomicU64::new(0), en_cours: AtomicU64::new(0), verrou: Mutex::new(()) }
    }

    /// Une passe est en cours, ou sur le point de prendre son verrou.
    pub(super) fn occupee(&self) -> bool {
        self.en_cours.load(Acquire) > self.faite.load(Acquire)
    }

    /// Une liste a besoin de la passe de l'image `image`. Rend la passe si elle est à faire ici ; rien si
    /// un autre fil l'a faite, ou est en train de la faire et que `qui_attendra` a retenu qu'elle en dépend.
    /// Sans `qui_attendra`, ce fil attend ici la fin d'une passe en cours.
    pub(super) fn commencer<L: Retient>(&self, image: u64, qui_attendra: Option<&L>) -> Option<Passe<'_>> {
        let numero = image.saturating_add(1);
        if self.faite.load(Acquire) >= numero {
            return None;
        }
        let verrou = match self.verrou.try_lock() {
            Ok(verrou) => verrou,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => {
                // Celle d'une image d'avant ne suffit pas : il faudra faire la nôtre derrière elle. Un
                // numéro pas encore dit fait seulement attendre, comme sans l'essai.
                if let Some(liste) = qui_attendra
                    && self.en_cours.load(Acquire) >= numero
                {
                    liste.depend_de_la_passe(numero);
                    compter(NOTEES, 1);
                    return None;
                }
                let _dort = stall::doing(Doing::PassWait, numero);
                let depuis = Instant::now();
                let verrou = self.verrou.lock().unwrap_or_else(|e| e.into_inner());
                let ns = depuis.elapsed().as_nanos() as u64;
                compter(ARRETS, 1);
                compter(ARRETS + 1, ns);
                IMAGE[2].fetch_add(ns, Relaxed);
                verrou
            }
        };
        if self.faite.load(Relaxed) >= numero {
            return None;
        }
        self.en_cours.store(numero, Release);
        Some(Passe { porte: self, numero, _verrou: verrou })
    }

    /// Revient quand la passe `numero`, ou une d'après, est finie (0 : aucune à attendre), ou quand son fil a
    /// échoué. Attend la valeur, pas le verrou : la passe de l'image d'après, commencée aussitôt par un autre
    /// fil, ne retarde personne.
    fn attendre(&self, numero: u64) -> Attente {
        if self.faite.load(Acquire) >= numero {
            return Attente::Rien;
        }
        let _dort = stall::doing(Doing::PassWait, numero);
        let depuis = Instant::now();
        loop {
            // Avant `faite` : une passe finie entre les deux lectures se voit dans la seconde.
            let en_cours = self.en_cours.load(Acquire);
            let faite = self.faite.load(Acquire);
            if faite >= numero {
                return Attente::Finie(depuis.elapsed());
            }
            if en_cours < numero {
                return Attente::Echouee;
            }
            // SAFETY: `faite` est un atomique vivant de 8 octets, et sa valeur lue un entier de 8 octets,
            // tous deux là pendant tout l'appel. Un réveil manqué coûte une milliseconde.
            unsafe {
                crate::fence::wait_on_address(
                    self.faite.as_ptr().cast_const().cast(),
                    (&raw const faite).cast(),
                    size_of::<u64>(),
                    1,
                )
            };
        }
    }

    fn reveiller(&self) {
        crate::fence::wake_address(self.faite.as_ptr().cast_const().cast());
    }
}

impl Passe<'_> {
    /// Tout ce qu'elle avait à écrire est écrit : les listes qui en dépendent peuvent partir.
    pub(super) fn finir(self) {
        // La table des pas d'éléments est dans une mémoire que le processeur écrit par paquets : ils
        // sortent avant qu'un envoi puisse croire la passe finie.
        // SAFETY: SSE est là sur toute machine x86-64.
        unsafe { std::arch::x86_64::_mm_sfence() };
        self.porte.faite.store(self.numero, Release);
        self.porte.reveiller();
    }
}

impl Drop for Passe<'_> {
    fn drop(&mut self) {
        // Encore sous le verrou, que `_verrou` rend après.
        if self.porte.faite.load(Relaxed) < self.numero {
            self.porte.en_cours.store(0, Release);
            self.porte.reveiller();
        }
    }
}

/// Avant d'envoyer `listes` à la carte : la passe dont leurs dessins dépendent est finie. À appeler sans
/// aucun verrou de l'envoi, où ce fil attend déjà la traduction de ses listes.
pub(crate) fn avant_envoi<'a>(listes: impl Iterator<Item = &'a HostList>) {
    attendre_pour(listes, ATTENTES);
}

/// La même garantie, vérifiée là où toutes les listes passent, une fois chacune (`Host::submit`) : rien à
/// attendre si [`avant_envoi`] n'a pas été oublié sur le chemin. Un envoi dont la passe a échoué part sans
/// elle, compté ici.
pub(crate) fn a_l_envoi<'a>(listes: impl Iterator<Item = &'a HostList>) {
    if attendre_pour(listes, TARDIVES) == Attente::Echouee {
        compter(SANS_ELLE, 1);
    }
}

fn attendre_pour<'a>(listes: impl Iterator<Item = &'a HostList>, compte: usize) -> Attente {
    let attente = PORTE.attendre(listes.map(HostList::passe).max().unwrap_or(0));
    if let Attente::Finie(duree) = attente {
        let ns = duree.as_nanos() as u64;
        compter(compte, 1);
        compter(compte + 1, ns);
        COMPTES[PLUS_LONGUE].fetch_max(ns, Relaxed);
    }
    attente
}

/// `LARP_HNH_PASSE_LISTE=1`, lu une fois : la passe se sert de la liste tenue à jour. Et quand elle est préparée d'avance
/// ([`super::hnh_devant`]) : l'instantané serait alors jeté et refait à chaque image.
pub(super) fn liste_tenue() -> bool {
    static OUI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_PASSE_LISTE").is_ok_and(|v| v.trim() == "1")) || super::hnh_devant::allume()
}

/// Combien de copies plus loin dans la liste [`appeler`] regarde : de quoi garder une dizaine de lignes de
/// mémoire en route à la fois.
pub(super) const AVANCE: usize = 12;

/// La passe va bientôt garder `copie` : son compteur, et ce qu'on lui demande avant, sont mis en route vers
/// le processeur. Chacun coûterait sinon un aller à la mémoire vive, l'un après l'autre.
#[inline]
pub(super) fn appeler(copie: &Arc<Shadow>) {
    use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
    let ici = Arc::as_ptr(copie);
    // SAFETY: `copie` la garde en vie ; des indices donnés au processeur, rien n'est lu ici. Le compteur
    // d'un `Arc` est juste avant ce qu'il garde.
    unsafe {
        _mm_prefetch::<_MM_HINT_T0>(ici.cast::<i8>().wrapping_sub(2 * size_of::<usize>()));
        for ou in Shadow::ce_que_la_passe_demande(ici) {
            _mm_prefetch::<_MM_HINT_T0>(ou);
        }
    }
}

/// Depuis la dernière ligne : passes faites, leurs ns, places de descripteur regardées, copies que leurs vues
/// lisent ; listes arrêtées derrière et leurs ns ; listes qui ont continué ; envois qui ont attendu et leurs
/// ns ; les mêmes, sous le verrou de l'envoi (un chemin oublié) ; l'attente la plus longue ; envois partis
/// sans leur passe, qui avait échoué ; ce qui a nommé les places regardées ([`super::HEAP_PASS_WHY`]) : le jeu les a écrites, leur
/// vue a fini, une copie de leur mémoire a changé, une passe sur toutes ; vues dont la mémoire a une autre copie que celle que
/// leur place montre encore ([`super::Picks::remplacees`]).
static COMPTES: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];
const PASSES: usize = 0;
const ARRETS: usize = 4;
const NOTEES: usize = 6;
const ATTENTES: usize = 7;
const TARDIVES: usize = 9;
const PLUS_LONGUE: usize = 11;
const SANS_ELLE: usize = 12;
const POURQUOI: usize = 13;
const REMPLACEES: usize = 17;

#[inline]
fn compter(ou: usize, n: u64) {
    COMPTES[ou].fetch_add(n, Relaxed);
}

/// Une passe vient d'être faite : son temps, les places regardées, les copies que ses vues lisent, ce qui a nommé ces places,
/// celles qui montrent encore une copie remplacée.
pub(super) fn faite(duree: Duration, places: usize, copies: usize, pourquoi: [u64; 5], remplacees: u64) {
    for (k, n) in [1, duree.as_nanos() as u64, places as u64, copies as u64].into_iter().enumerate() {
        compter(PASSES + k, n);
    }
    for (k, n) in pourquoi.into_iter().take(REMPLACEES - POURQUOI).enumerate() {
        compter(POURQUOI + k, n);
    }
    compter(REMPLACEES, remplacees);
    IMAGE[0].fetch_add(duree.as_nanos() as u64, Relaxed);
    IMAGE[1].fetch_add(places as u64, Relaxed);
    super::hnh_devant::passe_faite(duree, places);
}

/// Depuis l'image d'avant : ns de la passe, places qu'elle a regardées, ns des listes arrêtées derrière elle (sommées sur les
/// fils). Pour la ligne des images longues (`LARP_HITCH_MS`), qui ne disait rien de la passe.
static IMAGE: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub(crate) struct Image([u64; 3]);

pub(crate) fn image() -> Image {
    Image(IMAGE.each_ref().map(|c| c.swap(0, Relaxed)))
}

impl std::fmt::Display for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [ns, places, arrets] = self.0;
        write!(f, " passe_ms={:.2} passe_places={places} passe_arrets_ms={:.1}", ns as f64 / 1e6, arrets as f64 / 1e6)
    }
}

/// La ligne du journal, par image, depuis la dernière.
pub(crate) fn ligne(images: f64) {
    if let Some(texte) = texte(std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed)), images) {
        tracing::info!("{texte}");
    }
}

/// Rien si rien ne s'est passé. Un envoi parti sans sa passe se dit toujours, même si aucune n'a été finie.
fn texte(c: [u64; COMPTES.len()], images: f64) -> Option<String> {
    if c.iter().all(|&n| n == 0) {
        return None;
    }
    let par = |n: u64| n as f64 / images;
    let ms = |ns: u64| ns as f64 / 1e6;
    let par_passe = |n: u64| n as f64 / c[PASSES].max(1) as f64;
    Some(format!(
        "vues de tampons choisies par un indice (HNH, passe) : {:.2} passe par image, {:.3} ms chacune ({:.0} places \
         regardées, {:.0} copies) ; listes arrêtées derrière {:.2} par image ({:.3} ms), qui ont continué {:.2} ; places \
         nommées par une écriture du jeu {:.0}, une vue finie {:.0}, une copie changée {:.0}, une passe sur toutes {:.0}, qui \
         montrent encore une copie remplacée {} ; envois qui ont attendu {:.2} ({:.3} ms, la plus longue {:.2}), sous le \
         verrou de l'envoi {} ; partis sans elle {}",
        par(c[PASSES]),
        par_passe(c[PASSES + 1]) / 1e6,
        par_passe(c[PASSES + 2]),
        par_passe(c[PASSES + 3]),
        par(c[ARRETS]),
        ms(c[ARRETS + 1]) / images,
        par(c[NOTEES]),
        par_passe(c[POURQUOI]),
        par_passe(c[POURQUOI + 1]),
        par_passe(c[POURQUOI + 2]),
        par_passe(c[POURQUOI + 3]),
        c[REMPLACEES],
        par(c[ATTENTES]),
        ms(c[ATTENTES + 1]) / images,
        ms(c[PLUS_LONGUE]),
        c[TARDIVES],
        c[SANS_ELLE],
    ))
}

#[cfg(test)]
mod tests;
