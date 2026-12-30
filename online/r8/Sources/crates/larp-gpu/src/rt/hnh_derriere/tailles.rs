//! HNH, 29 déc. 2026 : une construction dont le jeu demande la taille compactée passe aussi derrière lui
//! (`LARP_HNH_TAILLES_DERRIERE=1`, avec l'essai `derriere` ; coupé par défaut).
//!
//! Dans la partie du 29 décembre, ces appels (2,9 par image) se faisaient encore en entier sur le fil du jeu : 580 µs
//! chacun, contre 28 pour ceux qui passent derrière, soit 1,5 ms par image au fil que l'image attend.
//!
//! Pour chaque structure neuve, le jeu donne une place d'un tampon de passage, et reprend ces places depuis la première à
//! chaque appel. Juste après, il recopie chacune dans le tampon de sa structure, qu'il relit deux images plus tard. Deux
//! choses obligeaient à tout finir pendant l'appel :
//! - la taille n'avait d'adresse qu'une fois l'ordre écrit. Ici c'est une [`Case`] de notre mémoire, choisie pendant
//!   l'appel ; la liste la remplit quand la carte l'a finie ;
//! - quand nos fils arrivent à la recopie, la place a pu resservir ; et la recopie est parfois dans une autre liste,
//!   traduite avant. Ici la recopie trouve sa case pendant l'appel du jeu ([`super::super::taille_de`]), quand la place a
//!   encore son sens.
//!
//! La carte reçoit les mêmes ordres et construit les mêmes structures. Rien n'est rendu plus tôt : la case garde le tampon
//! où la carte écrit, aussi longtemps que la couche le gardait. Une case vaut d'abord la taille entière : si la structure
//! n'est finalement pas construite, le jeu réserve trop, jamais trop peu.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

use super::super::{
    C, C_POST_ASKED, D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_COMPACTED_SIZE, Garde, Job, PostBuild, SLOTS, read,
};
use super::{PROMISES, RECOPIES, compter};
use crate::cardmem::Figures;
use crate::hnh_essais::{Essai, prevu, suit};
use crate::host::HostList;
use crate::queue::Written;

/// Demandes de taille d'une description au plus, comme sur place ([`super::super::post_asks`]).
const PAR_STRUCTURE: u32 = 16;

/// L'appel qui commence passe derrière aussi. Le même du début à la fin de la partie, sauf si un essai compare `tailles`.
pub(crate) fn allume() -> bool {
    #[cfg(test)]
    if let Some(force) = tests::forcee() {
        return force;
    }
    suit(Essai::Tailles, fixe)
}

/// `LARP_HNH_TAILLES_DERRIERE=1`, lu une fois.
pub(crate) fn fixe() -> bool {
    static ALLUME: OnceLock<bool> = OnceLock::new();
    *ALLUME.get_or_init(|| std::env::var("LARP_HNH_TAILLES_DERRIERE").is_ok_and(|v| v.trim() == "1"))
}

/// Une recopie du jeu peut trouver une taille promise ([`promettre`]) : elle la cherche pendant l'appel du jeu. Pendant un
/// essai, toujours : une taille promise juste avant qu'il s'éteigne se recopie après.
pub(crate) fn recopies_suivies() -> bool {
    #[cfg(test)]
    if let Some(force) = tests::forcee() {
        return force;
    }
    fixe() || prevu(Essai::Tailles)
}

/// `LARP_HNH_TAILLES_REUNIES=1`, avec [`allume`] ; coupé par défaut. Ces appels rejoignent l'ordre des lots d'avant, au lieu
/// d'en commencer un chacun : la carte se vide entre deux ordres (237 µs l'ordre, 2,9 par image dans la même partie).
///
/// Le jeu écrit entre deux de ces appels ses barrières et les recopies des tailles, qui ne sont plus des ordres pour la
/// carte. Les constructions d'après passent devant ces barrières ; une seule, la plus forte, les remplace en tête de leur
/// ordre ([`super::groupe::ecrire`]). Le jeu reprend aussi la même mémoire de travail à chaque appel : dans un seul ordre il
/// faudrait attendre entre eux. Ces structures-là travaillent donc dans la nôtre ([`dans_la_notre`]).
pub(crate) fn reunies() -> bool {
    #[cfg(test)]
    if let Some(force) = tests::reunion_forcee() {
        return force;
    }
    static REUNIES: OnceLock<bool> = OnceLock::new();
    let fixe = || *REUNIES.get_or_init(|| std::env::var("LARP_HNH_TAILLES_REUNIES").is_ok_and(|v| v.trim() == "1"));
    allume() && suit(Essai::Reunies, fixe)
}

/// Mémoire de travail d'un appel que la couche prend sur elle, au plus. Au-delà, celle du jeu, et la carte attend.
const TRAVAIL_AU_PLUS: u64 = 8 << 20;

/// Ce qui doit rester libre sur la carte pour que la couche prenne cette mémoire sur elle.
const LIBRE_AU_MOINS: u64 = 1 << 30;

/// Les structures d'un appel qui demande des tailles travaillent dans notre mémoire : `besoins` en tout.
///
/// Carte presque pleine ([`LIBRE_AU_MOINS`]) : celle du jeu, et la carte attend. La nôtre, refusée, ferait perdre les
/// constructions que le jeu n'a pas servies, et il ne refait presque jamais un objet fixe.
pub(super) fn dans_la_notre(demande_des_tailles: bool, besoins: u64) -> bool {
    demande_des_tailles && besoins <= TRAVAIL_AU_PLUS && reunies() && assez_de_place(chiffres())
}

/// La carte a de quoi nous donner une mémoire de travail. Refusée, les constructions qui n'ont qu'elle sont perdues.
pub(in crate::rt) fn de_la_place() -> bool {
    assez_de_place(chiffres())
}

/// La mémoire de la carte en ce moment. Un essai ne la demande jamais : la question ouvrirait la vraie carte.
fn chiffres() -> Option<Figures> {
    #[cfg(test)]
    let chiffres = tests::carte();
    #[cfg(not(test))]
    let chiffres = crate::cardmem::figures();
    chiffres
}

/// (sans chiffres, ou sans limite connue : comme si la place y était)
fn assez_de_place(carte: Option<Figures>) -> bool {
    carte.is_none_or(|f| f.budget == 0 || f.budget.saturating_sub(f.used) >= LIBRE_AU_MOINS)
}

/// La taille compactée d'une structure, à une adresse connue dès l'appel du jeu.
pub(in crate::rt) struct Case {
    valeur: AtomicU64,
    /// Le tampon où la carte écrit cette taille, une fois l'ordre fait.
    tampon: OnceLock<Arc<PostBuild>>,
}

impl Case {
    fn neuve(entiere: u64) -> Arc<Self> {
        Arc::new(Self { valeur: AtomicU64::new(entiere), tampon: OnceLock::new() })
    }

    /// Où elle se lit ; valable tant qu'un [`Garde`] la tient.
    fn adresse(&self) -> usize {
        self.valeur.as_ptr() as usize
    }

    /// Quand la liste `l` aura tourné, la carte aura laissé la taille à `de`, dans `tampon` : elle ira dans la case, et aux
    /// places du jeu comme sur place.
    pub(in crate::rt) fn tenir(self: &Arc<Self>, l: &HostList, tampon: &Arc<PostBuild>, de: usize, places: &[u64]) {
        l.defer_write(self.adresse() as *mut u8, Written::Mapped(de), 8);
        for &place in places {
            crate::bufobj::destination(place as usize, 8);
            l.defer_write(place as *mut u8, Written::Mapped(de), 8);
        }
        // (une structure n'est construite que par un ordre : la case n'a qu'un tampon)
        let _ = self.tampon.set(tampon.clone());
        l.hold(Box::new(self.clone()));
    }
}

/// Les places que la description à `d` donne à ses `n` demandes, si toutes peuvent passer derrière : la taille compactée,
/// dans de la mémoire que `possedee` dit à la carte (le tampon de passage du jeu).
pub(super) fn places(d: u64, n: u32, possedee: impl Fn(u64) -> bool) -> Option<Vec<u64>> {
    if n > PAR_STRUCTURE {
        return None;
    }
    let compactee = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_COMPACTED_SIZE.0 as u32;
    let liste = read::<u64>(d + 0x38)?;
    let place = |i: u64| {
        let (place, quoi) = (read::<u64>(liste + i * 16)?, read::<u32>(liste + i * 16 + 8)?);
        (place != 0 && quoi == compactee && possedee(place)).then_some(place)
    };
    (0..u64::from(n)).map(place).collect()
}

/// La place `at` est du tampon de passage du jeu : ce que [`super::super::give_sizes`] y écrit une fois la liste finie.
pub(super) fn possedee(at: u64) -> bool {
    !crate::pieces::holds(at, 8) && crate::regions::owned(at as usize, 8)
}

/// Promet la taille de `job` à ses `places` : la recopie du jeu la trouve dès maintenant. `entiere` : ses octets si rien ne
/// la compacte.
pub(super) fn promettre(job: &mut Job, places: Vec<u64>, entiere: u64) {
    if places.is_empty() {
        return;
    }
    let case = Case::neuve(entiere);
    let adresse = case.adresse();
    let avant: Vec<_> = {
        let mut slots = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
        places.iter().filter_map(|&place| slots.insert(place, (case.clone() as Garde, adresse))).collect()
    };
    // (la dernière à tenir un tampon de la carte le rend : pas sous le verrou)
    drop(avant);
    let n = places.len() as u64;
    C[C_POST_ASKED].fetch_add(n, Relaxed);
    compter(PROMISES, n);
    job.posts = places;
    job.case = Some(case);
}

/// Une recopie du jeu a trouvé sa taille pendant son appel.
pub(crate) fn recopiee() {
    compter(RECOPIES, 1);
}

#[cfg(test)]
pub(crate) mod tests;
