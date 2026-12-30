//! HNH, 30 déc. 2026 : la passe des tampons choisis par un indice (`State::heap_buffers`) préparée d'avance, sur un cœur
//! économe (`LARP_HNH_PASSE_DEVANT=1`, ou essai `devant` de `LARP_HNH_ESSAIS` ; coupé par défaut).
//!
//! **Ce qui coûte.** Une fois par image, la première liste qui en a besoin regarde toutes les places du tas de vues que
//! quelque chose a nommées depuis la dernière passe : le jeu l'a écrite, sa vue a fini, la copie qu'elle lit a changé. Les
//! autres traducteurs attendent derrière, et avec eux l'envoi, puis le fil du jeu. Partie du 30 déc. 2026 (00h39, 5 203
//! secondes relevées) : 3,8 µs par place. Décor calme : 300 places, 1,5 ms. Décor qui arrive et qui part : 1 200 à 2 600 places
//! à chaque image, 6 à 10 ms, et 20 à 33 ms de listes arrêtées derrière.
//!
//! **Ici** un fil à nous regarde ces places au long de l'image, par bouchées, avec les mêmes appels que la passe. Il lui
//! reste ce qui a été nommé depuis la dernière bouchée, ce qu'il a laissé, et la liste des copies à rattacher
//! ([`hnh_passe::liste_tenue`], allumée avec ceci).
//!
//! **Ce qu'il laisse à la passe** ([`Etat::laissees`]) : ce qui changerait ce que lisent les listes de l'image en route.
//! - Une vue qui a fini sans que sa place soit écrite : elle montre encore sa copie, et la passe la vide.
//! - Une vue dont la copie serait à faire autrement que par son premier envoi, ou à remettre à jour par une liste : seule la
//!   liste de la passe s'en charge ([`descriptor::host::hnh_copie_prete`]).
//!
//! **Ce qui change à l'image.** Une place que le jeu écrit ne montre rien jusqu'à ce qu'on la regarde. Ici elle montre sa
//! copie quelques millisecondes après, au lieu d'attendre la passe de l'image d'après : ce que le jeu écrit au milieu d'une
//! image et lit dans la même se voit une image plus tôt, comme sur la console. Rien d'autre.
//!
//! **Pourquoi aucune place ne se perd.**
//! - Une bouchée se fait sous le verrou de la passe ([`HEAP_PICKS`]), de la prise des places au dernier regard : la passe voit
//!   une place nommée, laissée, ou déjà regardée, jamais entre deux.
//! - Le compte des copies changées est lu avant tout regard, comme par la passe ; les places qu'il nomme sont écrites dans la
//!   même liste que celles que le jeu écrit ([`Tas::nommer`]) avant que ce compte soit retenu. Les vues finies ne sont pas
//!   lues ici : la passe a son compte à elle.
//! - Une place prise et pas regardée (un regard qui échoue) est nommée de nouveau ([`Prises`]).
//! - Une vue faite ici, dont la copie change avant la passe, est refaite ([`Etat::refaire`]) : la passe seule l'aurait faite
//!   sur la copie d'après.
//!
//! Avant la première passe d'un tas, ou quand le journal des copies n'a plus tout, on ne touche à rien.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use super::{HEAP_PICKS, Picked, Picks, hnh_passe, joined};
use crate::descriptor::host::{By, HostHeap, Mirrored};
use crate::descriptor::{self, Heap};
use crate::hnh_essais::{Essai, prevu, suit};
use crate::host::FastSet;
use crate::shadow::Shadow;

/// Les places prises sans rendre le verrou, et le temps qu'il est tenu. Une passe qui arrive n'attend que le regard en cours.
const BOUCHEE: usize = 32;
const TENIR: Duration = Duration::from_micros(200);
/// Entre deux tours du tas.
const PAS: Duration = Duration::from_millis(1);
/// Entre deux lectures des copies changées : une seule peut faire regarder des milliers de places, la passe ne le fait qu'une
/// fois par image.
const COPIES: Duration = Duration::from_millis(8);
/// Éteint par l'alternance.
const ETEINT: Duration = Duration::from_millis(20);
/// La carte refuse des copies (plus de mémoire) : la passe les redemande une fois par image, et nous pas plus souvent.
const REFUS: Duration = Duration::from_millis(250);
const MINUTE: Duration = Duration::from_secs(60);

type Tables = Option<std::collections::HashMap<usize, Picks>>;

fn fixe() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| demande(std::env::var("LARP_HNH_PASSE_DEVANT").ok().as_deref()))
}

fn demande(texte: Option<&str>) -> bool {
    matches!(texte.map(str::trim), Some("1" | "on" | "true" | "yes"))
}

/// Allumé en ce moment.
pub(super) fn allume() -> bool {
    #[cfg(test)]
    if let Some(oui) = *FORCE.lock().unwrap_or_else(|e| e.into_inner()) {
        return oui;
    }
    suit(Essai::Devant, fixe)
}

/// Les essais du programme l'allument et l'éteignent.
#[cfg(test)]
static FORCE: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

/// Allumé, ou qui peut l'être pendant cette partie : le fil tourne et les passes sont comptées.
fn suivi() -> bool {
    fixe() || prevu(Essai::Devant)
}

/// Ce que ce fil et la passe se laissent, pour un tas. Vide tant que ceci est coupé.
#[derive(Default)]
pub(super) struct Etat {
    /// L'adresse du tas du jeu, notée par chaque passe.
    jeu: usize,
    /// Les places prises ici que la passe doit regarder elle-même.
    laissees: Vec<u32>,
    /// Les places dont la vue a été faite ici depuis la dernière passe.
    faites: FastSet<u32>,
    /// Quand les copies changées ont été lues ici.
    copies: Option<Instant>,
}

impl Etat {
    /// Une passe commence, sur le tas `jeu` : elle regarde aussi ce qui lui a été laissé.
    pub(super) fn passe(&mut self, jeu: usize, places: &mut Vec<u32>) {
        self.jeu = jeu;
        places.append(&mut self.laissees);
    }

    /// `place` est à regarder de nouveau, et ce fil a fait sa vue depuis la dernière passe : sa copie a pu changer entre-temps.
    /// Elle est à refaire, la passe seule l'aurait faite sur la nouvelle.
    #[inline]
    pub(super) fn refaire(&self, place: u32) -> bool {
        !self.faites.is_empty() && self.faites.contains(&place)
    }

    /// La passe a regardé toutes ses places.
    pub(super) fn passee(&mut self) {
        self.faites.clear();
    }
}

/// Ce qu'un regard a fait d'une place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Regard {
    Fait,
    /// À la passe : sa vue a fini.
    Finie,
    /// À la passe : sa copie n'est pas prête.
    PasPrete,
    /// La carte a refusé la copie. La place est nommée de nouveau.
    Refusee,
}

/// Ce que le fil demande à un tas de vues : ce que la passe lui demande, et rien d'autre.
trait Tas<T> {
    /// Le compte des copies changées.
    fn compte(&self) -> u64;
    /// La mémoire dont les copies ont changé entre ce compte et celui de maintenant. Rien si le journal n'a plus tout.
    fn changees(&self, avant: u64, maintenant: u64) -> Option<Vec<(u64, u64)>>;
    /// `place` est à regarder, comme si le jeu venait de l'écrire.
    fn nommer(&self, place: u32);
    /// Prend au plus `n` places nommées, à partir de `depuis`. Rend d'où reprendre, ou rien quand la fin du tas est atteinte.
    fn prendre(&self, depuis: u32, n: usize, places: &mut Vec<u32>) -> Option<u32>;
    /// Fait la vue de `place` et retient dans `picks` ce qu'elle lit, comme la passe, si rien de ce que lit l'image en route
    /// n'en change.
    fn regarder(&self, place: u32, picks: &mut Picks<T>) -> Regard;
}

/// Un tas du jeu, et le nôtre.
struct Vrai<'a> {
    jeu: &'a Heap,
    hote: &'a HostHeap,
}

impl Tas<Shadow> for Vrai<'_> {
    fn compte(&self) -> u64 {
        descriptor::stage::seq()
    }

    fn changees(&self, avant: u64, maintenant: u64) -> Option<Vec<(u64, u64)>> {
        descriptor::stage::changes_in(avant, maintenant)
    }

    fn nommer(&self, place: u32) {
        self.hote.hnh_nommer(place);
    }

    fn prendre(&self, depuis: u32, n: usize, places: &mut Vec<u32>) -> Option<u32> {
        self.hote.hnh_prendre(depuis, n, places)
    }

    fn regarder(&self, place: u32, picks: &mut Picks<Shadow>) -> Regard {
        let Some(fiche) = self.jeu.handle(place) else { return Regard::Finie };
        let Some(vue) = descriptor::view(fiche) else {
            // Rien à montrer, et rien de montré depuis que le jeu l'a vidée : il ne reste qu'à l'oublier.
            if !self.hote.hnh_vide(place) {
                return Regard::Finie;
            }
            let montre = self.hote.mirror_for_heap_pass(place, fiche);
            picks.refresh(place, montre, |_, _| None);
            return Regard::Fait;
        };
        if !descriptor::host::hnh_copie_prete(&vue) {
            return Regard::PasPrete;
        }
        if picks.devant.refaire(place) {
            self.hote.remake(place, fiche, By::HeapPass);
        } else if !self.hote.hnh_faite(place, fiche) {
            picks.devant.faites.insert(place);
        }
        let montre = self.hote.mirror_for_heap_pass(place, fiche);
        let refusee = matches!(montre, Mirrored::Resolved(None));
        picks.refresh(place, montre, |_, vue| {
            let (copie, watch) = descriptor::host::buffer_copy_watched(&vue?).ok().flatten()?;
            let copy = copie.map(|(copie, adresse, octets)| (copie.shared(), adresse, adresse + octets));
            Some(Picked { copy, watch, entry: descriptor::entry_at(fiche) })
        });
        if refusee { Regard::Refusee } else { Regard::Fait }
    }
}

/// Des places prises : celles qui ne sont pas regardées à la fin sont nommées de nouveau.
struct Prises<'a, T, H: Tas<T>> {
    tas: &'a H,
    places: Vec<u32>,
    regardees: usize,
    _de: PhantomData<T>,
}

impl<T, H: Tas<T>> Drop for Prises<'_, T, H> {
    fn drop(&mut self) {
        for &place in &self.places[self.regardees..] {
            self.tas.nommer(place);
        }
    }
}

/// Ce qu'une bouchée a fait : les places regardées, et combien de chaque [`Regard`].
#[derive(Debug, Default, PartialEq, Eq)]
struct Bouchee {
    regards: [usize; 4],
    /// D'où reprendre ; rien : la fin du tas.
    suite: Option<u32>,
}

impl Bouchee {
    fn places(&self) -> usize {
        self.regards.iter().sum()
    }
}

/// Une bouchée, sous le verrou de la passe. Rien si seule une vraie passe peut repartir de là : la première d'un tas, celle
/// d'après un échec, ou quand le journal des copies n'a plus tout. `copies` : lire aussi les copies changées. `assez`, demandé
/// après chaque regard, l'arrête. `a_lacher` reçoit les copies quittées, à lâcher sans le verrou : la dernière référence rend
/// le tampon à la carte.
fn bouchee<T>(
    picks: &mut Picks<T>,
    tas: &impl Tas<T>,
    (depuis, n): (u32, usize),
    copies: bool,
    assez: impl Fn() -> bool,
    a_lacher: &mut Vec<Arc<T>>,
) -> Option<Bouchee> {
    if picks.passes == 0 || picks.flat.len() != picks.spans.len() {
        return None;
    }
    if copies {
        // Lu avant de regarder quoi que ce soit : ce qui arrive ensuite aura un compte plus grand.
        let compte = tas.compte();
        if compte != picks.seq {
            let changees = joined(tas.changees(picks.seq, compte)?);
            let mut nommees = Vec::new();
            picks.slots_meeting(&changees, &mut nommees);
            nommees.into_iter().for_each(|place| tas.nommer(place));
            picks.seq = compte;
        }
    }
    let mut prises = Prises { tas, places: Vec::with_capacity(n), regardees: 0, _de: PhantomData::<T> };
    let mut fait = Bouchee { suite: tas.prendre(depuis, n, &mut prises.places), ..Bouchee::default() };
    while let Some(&place) = prises.places.get(prises.regardees) {
        if prises.regardees != 0 && assez() {
            fait.suite = Some(place);
            break;
        }
        if let Some((copie, ..)) = picks.slots.get(&place).and_then(|avant| avant.copy.as_ref()) {
            a_lacher.push(copie.clone());
        }
        let regard = tas.regarder(place, picks);
        if matches!(regard, Regard::Finie | Regard::PasPrete) {
            picks.devant.laissees.push(place);
        }
        prises.regardees += 1;
        fait.regards[regard as usize] += 1;
    }
    Some(fait)
}

/// Un tour de chaque tas, une bouchée à la fois ; s'arrête dès qu'une passe commence. Rend le temps de repos.
fn tour() -> Duration {
    let mut a_lacher = Vec::with_capacity(BOUCHEE);
    let mut finis: Vec<usize> = Vec::new();
    let mut depuis = 0;
    // Une passe qui attend le verrou est déjà commencée : le lui laisser, sans le reprendre avant elle.
    while !hnh_passe::PORTE.occupee() {
        let mut gardes = match HEAP_PICKS.try_lock() {
            Ok(gardes) => gardes,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => break,
        };
        let debut = Instant::now();
        let assez = || hnh_passe::PORTE.occupee() || debut.elapsed() >= TENIR;
        // Avec ceci la passe se sert de la liste tenue à jour : l'instantané ne sert plus, et le jeter prend du temps.
        let mut instantane = None;
        let mut fait = None;
        for (&cle, picks) in gardes.iter_mut().flat_map(|tables| tables.iter_mut()) {
            if picks.devant.jeu == 0 || finis.contains(&cle) {
                continue;
            }
            // SAFETY: l'adresse d'un tas du jeu, notée par une passe ([`Etat::jeu`]). Sa fin commence par ôter `picks` de cette
            // table, sous le verrou tenu ici (`forget_heap`) : `picks` est là, donc lui aussi.
            let jeu = unsafe { &*(picks.devant.jeu as *const Heap) };
            if let Some(hote) = jeu.host().filter(|&hote| std::ptr::from_ref(hote) as usize == cle) {
                instantane = picks.published.take();
                let copies = picks.devant.copies.is_none_or(|t| t.elapsed() >= COPIES);
                if copies {
                    picks.devant.copies = Some(debut);
                }
                fait = bouchee(picks, &Vrai { jeu, hote }, (depuis, BOUCHEE), copies, assez, &mut a_lacher)
                    .filter(|fait| fait.places() != 0);
            }
            match fait.as_ref().and_then(|fait| fait.suite) {
                Some(suite) => depuis = suite,
                None => {
                    finis.push(cle);
                    depuis = 0;
                }
            }
            if fait.is_some() {
                break;
            }
        }
        drop(gardes);
        let tenu = debut.elapsed().as_nanos() as u64;
        drop(instantane);
        a_lacher.clear();
        let Some(fait) = fait else { break };
        for (compte, n) in AVANCE[REGARDS..].iter().zip(fait.regards) {
            compter(compte, n as u64);
        }
        compter(&AVANCE[TENU], tenu);
        AVANCE[TENU_AU_PLUS].fetch_max(tenu, Relaxed);
        if fait.regards[Regard::Refusee as usize] != 0 || descriptor::host::device_removed().is_some() {
            return REFUS;
        }
    }
    PAS
}

/// Le fil, une fois, s'il doit servir. `economes` : les cœurs économes (0 : tous les mêmes).
pub(crate) fn demarrer(economes: usize) {
    static UNE: std::sync::Once = std::sync::Once::new();
    if suivi() {
        UNE.call_once(|| naitre(economes));
    }
}

fn naitre(economes: usize) {
    let fil = std::thread::Builder::new().name("hnh-devant".into()).spawn(move || {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadAffinityMask, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
        };
        crate::host::disable_thread_power_throttling();
        // SAFETY: le fil courant ; des cœurs de ce programme.
        unsafe {
            if economes != 0 {
                SetThreadAffinityMask(GetCurrentThread(), economes);
            }
            // Un fil du jeu qui lui prendrait son cœur pendant qu'il tient le verrou ferait attendre la passe.
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
        let mut minute = Instant::now();
        loop {
            std::thread::sleep(if allume() { tour() } else { ETEINT });
            if minute.elapsed() >= MINUTE {
                minute = Instant::now();
                ligne();
            }
        }
    });
    match fil {
        Ok(_) => tracing::info!("passe des vues de tampons préparée d'avance (HNH, LARP_HNH_PASSE_DEVANT)"),
        Err(e) => tracing::warn!("passe des vues (HNH, devant) : fil non créé, la passe fait tout comme avant : {e}"),
    }
}

/// Le verrou de la passe, pour la passe elle-même : ce qu'elle attend derrière une bouchée est compté.
pub(super) fn pour_la_passe() -> MutexGuard<'static, Tables> {
    if !suivi() {
        return HEAP_PICKS.lock().unwrap_or_else(|e| e.into_inner());
    }
    if let Ok(gardes) = HEAP_PICKS.try_lock() {
        return gardes;
    }
    let depuis = Instant::now();
    let gardes = HEAP_PICKS.lock().unwrap_or_else(|e| e.into_inner());
    let ns = depuis.elapsed().as_nanos() as u64;
    compter(&AVANCE[ATTENTES], 1);
    compter(&AVANCE[ATTENDU], ns);
    AVANCE[ATTENDU_AU_PLUS].fetch_max(ns, Relaxed);
    gardes
}

/// Depuis la dernière ligne : ns du verrou tenu ici, la plus longue fois ; passes qui l'ont attendu, ces ns, la plus longue
/// fois ; places regardées d'avance, par [`Regard`].
static AVANCE: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
const TENU: usize = 0;
const TENU_AU_PLUS: usize = 1;
const ATTENTES: usize = 2;
const ATTENDU: usize = 3;
const ATTENDU_AU_PLUS: usize = 4;
const REGARDS: usize = 5;
/// Éteint, puis allumé : passes, leurs ns, la plus longue, les places qu'elles ont regardées.
static PASSES: [[AtomicU64; 4]; 2] = [const { [const { AtomicU64::new(0) }; 4] }; 2];

#[inline]
fn compter(ou: &AtomicU64, n: u64) {
    ou.fetch_add(n, Relaxed);
}

/// Une passe vient d'être faite.
pub(super) fn passe_faite(duree: Duration, places: usize) {
    if !suivi() {
        return;
    }
    let ns = duree.as_nanos() as u64;
    let [combien, temps, longue, vues] = &PASSES[usize::from(allume())];
    compter(combien, 1);
    compter(temps, ns);
    longue.fetch_max(ns, Relaxed);
    compter(vues, places as u64);
}

fn ligne() {
    let prendre = |c: &AtomicU64| c.swap(0, Relaxed);
    if let Some(texte) = texte(PASSES.each_ref().map(|c| c.each_ref().map(prendre)), AVANCE.each_ref().map(prendre)) {
        tracing::info!("{texte}");
    }
}

/// La ligne de la minute ; rien sans aucune passe.
fn texte([eteint, allume]: [[u64; 4]; 2], a: [u64; AVANCE.len()]) -> Option<String> {
    use std::fmt::Write;
    let ms = |ns: u64| ns as f64 / 1e6;
    let cote = |c: [u64; 4]| {
        let n = c[0].max(1) as f64;
        format!("{} passes de {:.2} ms (la plus longue {:.2}), {:.0} places chacune", c[0], ms(c[1]) / n, ms(c[2]), c[3] as f64 / n)
    };
    if eteint[0] + allume[0] == 0 {
        return None;
    }
    let mut t = String::from("passe des vues de tampons préparée d'avance (HNH, devant), en une minute : ");
    if allume[0] != 0 {
        let n = allume[0] as f64;
        let [faites, finies, pas_pretes, refusees] = [0, 1, 2, 3].map(|k| a[REGARDS + k]);
        let _ = write!(
            t,
            "allumé {} ; d'avance {:.0} places par passe en {:.2} ms d'un cœur économe, laissées à la passe {:.0} dont la vue a \
             fini et {:.0} dont la copie n'est pas prête, refusées {refusees} ; verrou tenu {:.2} ms au plus ; {} passes l'ont \
             attendu ({:.2} ms en tout, {:.2} au plus)",
            cote(allume),
            faites as f64 / n,
            ms(a[TENU]) / n,
            finies as f64 / n,
            pas_pretes as f64 / n,
            ms(a[TENU_AU_PLUS]),
            a[ATTENTES],
            ms(a[ATTENDU]),
            ms(a[ATTENDU_AU_PLUS]),
        );
    }
    if eteint[0] != 0 {
        let _ = write!(t, "{}éteint {}", if allume[0] != 0 { " ; " } else { "" }, cote(eteint));
    }
    Some(t)
}

#[cfg(test)]
mod tests;
