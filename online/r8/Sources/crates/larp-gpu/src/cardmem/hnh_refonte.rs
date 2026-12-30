//! HNH, 29 déc. 2026 : la mémoire de la carte quand le jeu refait ses images de travail (`LARP_HNH_REFONTE_PROPRE=1` ; sans
//! elle rien ne change : aucune vue notée, aucune priorité donnée, aucune ligne).
//!
//! **Pourquoi.** Un réglage graphique changé en jeu lui fait refaire toutes ses images de travail (sa « frame reset ») : il en
//! rend 650 et en fait 650 neuves, 2,35 Gio de chaque côté. Les emplacements de vues qu'il n'a pas récrits montrent encore les
//! anciennes, et un emplacement garde ce qu'il montre (`crate::descriptor::host`, `kept`) : elles ne partent pas. Partie du
//! 29 déc., 22 h 16, cinq réglages changés : de 11,2 à 18,1 Gio pour un budget de 14,9. Windows range alors 1 à 1,5 Gio dans la
//! mémoire du PC et ne les ramène plus, même avec 3,5 Gio libres : structures des rayons, positions et décor se lisent à travers
//! le bus, et l'image coûte au moins 5 à 7 ms de plus jusqu'à la fermeture. Il reste aussi 0,45 à 1,4 Gio de cibles mortes.
//!
//! Quand les cibles partagent leur place (`super::share_pool`, cartes de moins de 10 Gio), `crate::poolheap` vide déjà ces
//! emplacements : trois images après la refonte, la carte attendue une fois, sous le verrou des envois. Ici, le même chemin sans
//! partage, et une précaution pour les trois images où les deux jeux d'images existent ensemble :
//! - les vues des cibles rendues sont notées ([`Perimees`]) puis vidées par ce chemin-là ;
//! - une cible rendue prend la plus basse priorité ([`morte`]) : si Windows doit faire de la place, qu'il prenne d'abord ce que
//!   plus rien ne lit. Sans consigne, il garde au contraire les cibles avant tout le reste, mortes ou non.
//!
//! **L'image.** Un emplacement vidé montrait un objet que le jeu a détruit : le lire rendrait zéro, et le jeu ne le lit pas. C'est
//! le chemin d'office des cartes de moins de 10 Gio.
//!
//! **Pour le banc.** `LARP_HNH_REFONTE_A=60,64` demande au jeu une refonte 60 puis 64 s après la première image du monde, comme
//! le ferait un réglage changé, sans rien changer d'autre : l'état lent se reproduit sans joueur.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{D3D12_RESIDENCY_PRIORITY_MINIMUM, ID3D12Device1, ID3D12Pageable, ID3D12Resource};
use windows::core::Interface;

use crate::hostmem::{Place, Pool};

/// Combien d'images après le début d'une refonte sa ligne est écrite.
const APRES: u64 = 240;
/// Les refontes que le banc peut demander.
const DEMANDES: usize = 8;

pub(crate) fn proprement() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| demande(std::env::var("LARP_HNH_REFONTE_PROPRE").ok().as_deref()))
}

fn demande(texte: Option<&str>) -> bool {
    matches!(texte.map(str::trim), Some("1" | "on" | "true" | "yes"))
}

/// Les vues des cibles que le jeu a rendues, par placement de sa réserve (`crate::regions::pool_placements`).
#[derive(Default)]
pub(crate) struct Perimees(Vec<(u64, Vec<u64>)>);

impl Perimees {
    pub(crate) fn noter(&mut self, placement: u64, vues: Vec<u64>) {
        if vues.is_empty() {
            return;
        }
        match self.0.iter_mut().find(|(p, _)| *p == placement) {
            Some((_, v)) => v.extend(vues),
            None => self.0.push((placement, vues)),
        }
    }

    /// Celles des placements d'avant `courant` : la réserve a été refaite depuis, elles peuvent partir.
    pub(crate) fn prendre(&mut self, courant: u64) -> Vec<u64> {
        let mut prises = Vec::new();
        self.0.retain_mut(|(p, vues)| {
            if *p < courant {
                prises.append(vues);
                return false;
            }
            true
        });
        prises
    }
}

/// Une refonte en cours de suivi, pour sa ligne.
struct Suivi {
    image: u64,
    avant: Etat,
    plus_haut: u64,
    mortes: u32,
    vues: usize,
    videes: u32,
    vide_a: u64,
}

/// Ce que Windows compte pour le jeu, son budget, et la réserve des textures dans nos comptes, en Mio.
#[derive(Clone, Copy, Default)]
struct Etat {
    prise: u64,
    budget: u64,
    textures: u64,
}

static SUIVI: Mutex<Option<Suivi>> = Mutex::new(None);
/// L'image où la ligne s'écrit ; 0 : aucune refonte suivie.
static LIGNE_A: AtomicU64 = AtomicU64::new(0);
/// Les cibles rendues depuis la dernière ligne, et les refontes commencées depuis le début.
static MORTES: AtomicU32 = AtomicU32::new(0);
static COMMENCEES: AtomicU32 = AtomicU32::new(0);
/// Celles de `LARP_HNH_REFONTE_A` dont une refonte a commencé depuis leur heure.
static SERVIES: AtomicU32 = AtomicU32::new(0);
/// La première image du monde agrandie, d'où comptent ces heures.
static MONDE: OnceLock<Instant> = OnceLock::new();

fn etat() -> Etat {
    let f = super::figures();
    Etat {
        prise: f.as_ref().map_or(0, |f| f.used >> 20),
        budget: f.as_ref().map_or(0, |f| f.budget >> 20),
        textures: crate::hostmem::now().pools[Pool::Textures as usize][Place::Card as usize] >> 20,
    }
}

/// La refonte du jeu commence (`crate::dlss::resetting`, sur son fil du dessin).
pub(crate) fn commencee() {
    if !proprement() && heures().is_empty() {
        return;
    }
    if let Some(monde) = MONDE.get() {
        // Une refonte que le jeu fait de lui-même avant l'heure ne sert aucune demande.
        SERVIES.fetch_max(dues(heures(), monde.elapsed().as_secs()), Relaxed);
    }
    COMMENCEES.fetch_add(1, Relaxed);
    let (image, avant) = (crate::frame::current(), etat());
    let mut s = SUIVI.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(s) = &mut *s {
        // Une autre avant la ligne de celle-ci : une seule ligne pour les deux.
        s.image = image;
    } else {
        *s = Some(Suivi { image, avant, plus_haut: avant.prise, mortes: 0, vues: 0, videes: 0, vide_a: 0 });
    }
    LIGNE_A.store(image + APRES, Relaxed);
}

/// Le jeu a rendu ce qu'il avait fait à l'adresse `a`, et voici sa copie : plus rien ne la lira. Une priorité ne déplace rien tant
/// que la place ne manque pas.
pub(crate) fn morte(a: usize, copie: &ID3D12Resource) {
    // Dans sa réserve d'images de travail seulement. Partagée, la copie est posée dans un tas, qui seul a une priorité.
    if proprement() && crate::regions::pool_range_of(a).is_some() && !super::share_pool() && ecarter(copie) {
        MORTES.fetch_add(1, Relaxed);
    }
}

fn ecarter(copie: &ID3D12Resource) -> bool {
    let mut carte: Option<ID3D12Device1> = None;
    // SAFETY: une question simple à un objet vivant.
    let Some(carte) = unsafe { copie.GetDevice(&mut carte) }.ok().and(carte) else { return false };
    let Ok(objet) = copie.cast::<ID3D12Pageable>() else { return false };
    let (objets, rangs) = ([Some(objet)], [D3D12_RESIDENCY_PRIORITY_MINIMUM]);
    // SAFETY: un objet vivant à sa propre mémoire, et un rang pour lui.
    unsafe { carte.SetResidencyPriority(1, objets.as_ptr(), rangs.as_ptr()) }.is_ok()
}

/// Sous le verrou des envois, la carte attendue : `vues` périmées, `videes` emplacements qui en montraient une.
pub(crate) fn nettoyee(vues: usize, videes: u32) {
    if let Some(s) = &mut *SUIVI.lock().unwrap_or_else(PoisonError::into_inner) {
        s.vues += vues;
        s.videes += videes;
        s.vide_a = crate::frame::current().saturating_sub(s.image);
    }
}

/// À chaque image (`super::pressure_tick`).
pub(crate) fn image(numero: u64) {
    let a = LIGNE_A.load(Relaxed);
    if a == 0 {
        return;
    }
    let mut garde = SUIVI.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(s) = &mut *garde else { return };
    let prise = super::figures().map_or(0, |f| f.used >> 20);
    s.plus_haut = s.plus_haut.max(prise);
    if numero < a {
        return;
    }
    s.mortes = MORTES.swap(0, Relaxed);
    let Some(s) = garde.take() else { return };
    LIGNE_A.store(0, Relaxed);
    drop(garde);
    tracing::info!("{}", ligne(COMMENCEES.load(Relaxed), proprement(), &s, etat()));
}

fn ligne(numero: u32, allume: bool, s: &Suivi, apres: Etat) -> String {
    let fait = if allume {
        format!(
            "{} cibles rendues, {} vues périmées, {} emplacements vidés {} images après",
            s.mortes, s.vues, s.videes, s.vide_a
        )
    } else {
        "suivie seulement, le réglage est éteint".into()
    };
    format!(
        "refonte des images (HNH, LARP_HNH_REFONTE_PROPRE), n° {numero} : {fait} ; carte {} Mio avant, {} au plus haut, {} après, \
         budget {} ; textures à nous {} puis {} Mio",
        s.avant.prise, s.plus_haut, apres.prise, apres.budget, s.avant.textures, apres.textures
    )
}

fn heures() -> &'static [u32] {
    static H: OnceLock<Vec<u32>> = OnceLock::new();
    H.get_or_init(|| lire(std::env::var("LARP_HNH_REFONTE_A").ok().as_deref()))
}

/// Des secondes séparées par des virgules, rangées ; une liste mal écrite ne demande rien.
fn lire(texte: Option<&str>) -> Vec<u32> {
    let Some(texte) = texte.map(str::trim).filter(|t| !t.is_empty()) else { return Vec::new() };
    let lues: Option<Vec<u32>> = texte.split(',').map(|t| t.trim().parse().ok()).collect();
    let mut lues = lues.filter(|l| l.len() <= DEMANDES).unwrap_or_default();
    lues.sort_unstable();
    lues
}

/// Combien de refontes devraient avoir commencé après `depuis` secondes dans le monde.
fn dues(heures: &[u32], depuis: u64) -> u32 {
    heures.iter().filter(|&&h| u64::from(h) <= depuis).count() as u32
}

/// Le banc demande une refonte maintenant (`crate::dlss::render_frame_begins`), jusqu'à ce que le jeu l'ait commencée. `monde` :
/// une image du monde a été agrandie.
pub(crate) fn a_demander(monde: bool) -> bool {
    let heures = heures();
    if heures.is_empty() || (!monde && MONDE.get().is_none()) {
        return false;
    }
    let depuis = MONDE.get_or_init(Instant::now).elapsed().as_secs();
    dues(heures, depuis) > SERVIES.load(Relaxed)
}

#[cfg(test)]
#[path = "hnh_refonte/tests.rs"]
mod tests;
