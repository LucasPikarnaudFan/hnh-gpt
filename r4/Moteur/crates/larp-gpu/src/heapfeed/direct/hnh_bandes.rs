//! HNH, 24 déc. 2026 : les annonces du tas graphique du jeu, écrites sur place sans le verrou commun (essai
//! `annonces` de `LARP_HNH_ESSAIS`, ou `LARP_HNH_ANNONCES_PAR_BANDE=1` ; coupé par défaut ; avec
//! `LARP_HEAP_DIRECT=1` seulement).
//!
//! Le jeu annonce environ 7 200 écritures par image. Toutes passaient par un seul verrou (`FEED`), tenu pendant
//! que chacune attend son tour d'écrire. Dans la partie du 24 décembre, les cinq fils du jeu qui lient les
//! matériaux juste avant la plus longue étape de l'image y restent environ 70 % de leur temps, et 93 % pendant
//! la grosse écriture de l'image.
//!
//! Ici chaque bande de 64 Kio du tas (celles des marques, [`Marks`]) a sa porte, et une annonce prend celles
//! qu'elle touche l'une après l'autre. Une porte se prend par lignes de 64 octets ([`masque`]) : dans une même
//! bande, deux annonces ne s'attendent que si elles touchent la même ligne, ou deux lignes à un multiple de
//! 4 Kio l'une de l'autre. Elle est tenue de la décision jusqu'à ce que les octets soient arrivés dans la mémoire
//! de la carte, ou en file : pour un même octet, l'ordre des annonces est gardé, sur place comme en file.
//!
//! La décision ([`Voie::bande`]) est celle de l'ancien chemin, mais bande par bande : une seule bande qu'un envoi
//! voit encore n'envoie plus toute l'annonce en file. Ce qui remplace le verrou commun :
//!
//! - **la coupe d'un envoi** : une écriture sur place s'inscrit dans la case de son fil AVANT de lire quelle est la
//!   dernière coupe. La coupe se dit, puis attend d'avoir vu chaque case vide une fois ([`Voie::couper`]). Une
//!   écriture inscrite trop tard pour être vue a donc lu cette coupe, voit que l'envoi n'est pas encore remis à la
//!   carte, et va en file ;
//! - **une petite écriture mise en file** marque sa bande tout de suite (`Feed::queue`), et non plus quand une
//!   écriture sur place vient vider la file ;
//! - **le passage d'un chemin à l'autre** se fait dans une coupe, toutes les écritures arrivées et l'envoi pas
//!   encore remis ([`Voie::changer`]) : à ce moment personne n'écrit sur place, par aucun des deux chemins.
//!
//! Ordre des verrous : les lignes d'une bande, puis `FEED`, jamais l'inverse ; jamais deux bandes à la fois.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, fence};
use std::time::Instant;

use super::super::{
    CARDS_OWN_ANY, EVENTS, Event, Made, RANGE, REFUSED, SmallWrite, Want, cards_own_mine, count, feed, no_upload_memory,
    outside, published_range, take,
};
use super::{CUT, EXECUTED, MARKS, Marks, SPAN, Verdict, c29_marks, wait_backoff};
use crate::hnh_essais::{Essai, allume};
use crate::stall::{self, Doing};

/// Les lignes de 64 octets que touchent les octets `[de, a)` d'une bande, un bit chacune, la 64e d'après
/// confondue avec elle : au-delà de 4 Kio, toutes.
#[inline]
fn masque(de: usize, a: usize) -> u64 {
    let (premiere, derniere) = (de / 64, (a - 1) / 64);
    match derniere - premiere {
        n @ 0..=62 => ((1u64 << (n + 1)) - 1).rotate_left((premiere % 64) as u32),
        _ => !0,
    }
}

/// La porte d'une bande : les lignes ([`masque`]) qu'un fil écrit, ou met en file, en ce moment.
#[repr(align(64))]
struct Lignes(AtomicU64);

/// Les fils qui dorment devant une porte, toutes bandes ensemble.
static DORMEURS: AtomicU64 = AtomicU64::new(0);

/// Tours d'attente active avant de dormir : quelques microsecondes, ce que dure l'écriture d'une bande entière.
const TOURS: u32 = 200;

impl Lignes {
    /// Les lignes de `masque`, prises dès que personne n'en tient aucune.
    #[inline]
    fn prendre(&self, masque: u64, moi: &Case) -> Prises<'_> {
        let mut vues = self.0.load(Relaxed);
        loop {
            if vues & masque != 0 {
                vues = self.attendre(masque, moi);
            }
            match self.0.compare_exchange_weak(vues, vues | masque, Acquire, Relaxed) {
                Ok(_) => return Prises { lignes: self, masque },
                Err(changees) => vues = changees,
            }
        }
    }

    /// Revient quand il a vu toutes les lignes de `masque` libres : ce qu'il a lu alors.
    #[cold]
    fn attendre(&self, masque: u64, moi: &Case) -> u64 {
        let depuis = Instant::now();
        let mut vues = self.0.load(Relaxed);
        for _ in 0..TOURS {
            if vues & masque == 0 {
                break;
            }
            std::hint::spin_loop();
            vues = self.0.load(Relaxed);
        }
        if vues & masque != 0 {
            let _dort = stall::doing(Doing::HeapLines, self.0.as_ptr() as u64);
            // Inscrit avant de relire : ou bien celui qui rend les lignes voit un dormeur et le réveille, ou bien
            // cette lecture voit les lignes rendues. Un réveil manqué coûterait une milliseconde.
            DORMEURS.fetch_add(1, SeqCst);
            loop {
                vues = self.0.load(SeqCst);
                if vues & masque == 0 {
                    break;
                }
                // SAFETY: un atomique vivant de 8 octets et la valeur lue, là tous deux pendant tout l'appel.
                unsafe {
                    crate::fence::wait_on_address(
                        self.0.as_ptr().cast_const().cast(),
                        (&raw const vues).cast(),
                        size_of::<u64>(),
                        1,
                    )
                };
            }
            DORMEURS.fetch_sub(1, SeqCst);
        }
        moi.compter(ATTENDUES, depuis.elapsed().as_nanos() as u64);
        vues
    }
}

/// Des lignes prises, rendues avec elle.
struct Prises<'a> {
    lignes: &'a Lignes,
    masque: u64,
}

impl Drop for Prises<'_> {
    #[inline]
    fn drop(&mut self) {
        self.lignes.0.fetch_and(!self.masque, SeqCst);
        if DORMEURS.load(SeqCst) != 0 {
            crate::fence::wake_address(self.lignes.0.as_ptr().cast_const().cast());
        }
    }
}

/// Les fils qui annoncent, une case chacun (au-delà, une case sert à plusieurs : rien ne change que les
/// comptes à plusieurs sur une ligne de mémoire).
const CASES: usize = 64;

/// Un fil qui annonce.
#[repr(align(128))]
struct Case {
    /// Ses écritures sur place décidées et pas encore arrivées. La coupe d'un envoi attend d'y voir zéro.
    dedans: AtomicU64,
    /// Par paires, combien et leur somme : écrites sur place et leurs octets ; mises en file parce qu'une copie
    /// attend dans la bande ; parce qu'un envoi en vol la voit (les places de `direct::COUNTS`) ; attentes devant
    /// une porte et leurs nanosecondes ; puis les annonces par [`Event`] et leurs octets.
    comptes: [AtomicU64; COMPTES],
}

const SUR_PLACE: usize = 0;
const COPIE_EN_ATTENTE: usize = 2;
const ENVOI_EN_VOL: usize = 4;
const ATTENDUES: usize = 6;
const ANNONCES: usize = 8;
const COMPTES: usize = ANNONCES + 2 * EVENTS;

impl Case {
    const fn vide() -> Self {
        Self { dedans: AtomicU64::new(0), comptes: [const { AtomicU64::new(0) }; COMPTES] }
    }

    /// Une écriture sur place va peut-être se décider.
    #[inline]
    fn entrer(&self) -> Dedans<'_> {
        self.dedans.fetch_add(1, SeqCst);
        Dedans(self)
    }

    #[inline]
    fn compter(&self, paire: usize, somme: u64) {
        self.comptes[paire].fetch_add(1, Relaxed);
        self.comptes[paire + 1].fetch_add(somme, Relaxed);
    }
}

/// Une inscription, effacée avec elle : l'écriture est arrivée, ou n'aura pas lieu.
struct Dedans<'a>(&'a Case);

impl Drop for Dedans<'_> {
    #[inline]
    fn drop(&mut self) {
        self.0.dedans.fetch_sub(1, Release);
    }
}

/// Les fils qui ont annoncé depuis le départ.
static NUMEROS: AtomicUsize = AtomicUsize::new(0);

#[inline]
fn ma_case(cases: &[Case; CASES]) -> &Case {
    thread_local! {
        static MIEN: Cell<usize> = const { Cell::new(usize::MAX) };
    }
    let n = MIEN.with(|m| {
        if m.get() == usize::MAX {
            m.set(NUMEROS.fetch_add(1, SeqCst));
        }
        m.get()
    });
    &cases[n % CASES]
}

/// Ce que la décision lit, et où elle écrit : le tas du jeu ([`Voie::du_jeu`]), ou celui d'un essai.
struct Voie<'a> {
    marques: &'a Marks,
    lignes: &'a [Lignes],
    cases: &'a [Case; CASES],
    /// La dernière coupe, et le dernier envoi remis à la carte.
    coupe: &'a AtomicU64,
    remis: &'a AtomicU64,
    en_vigueur: &'a AtomicBool,
    /// Le tas dans la mémoire du jeu, et dans celle de la carte vue par le processeur.
    jeu: usize,
    carte: usize,
}

/// Ce qu'est devenue une bande, donc où s'arrête [`Voie::morceau`].
enum Arret<E> {
    /// Écrite, ou en file.
    Fini,
    /// Ce chemin n'est plus en vigueur : rien n'est fait, c'est à l'ancien.
    Change,
    /// La file veut de la mémoire d'envoi, à faire sans aucun verrou : rien n'est fait.
    Veut(E),
}

impl Voie<'_> {
    /// Les octets `[de, a)` du tas, tels que le jeu les a maintenant, vont à la carte : une bande après l'autre,
    /// écrits sur place, ou mis en file par `file`. `fini` : le dernier envoi que la carte a terminé. Rend où il
    /// s'est arrêté, et pourquoi.
    #[inline]
    fn morceau<E>(
        &self,
        mut de: usize,
        a: usize,
        moi: &Case,
        fini: impl Fn() -> u64,
        mut file: impl FnMut(usize, usize) -> Arret<E>,
    ) -> (usize, Arret<E>) {
        while de < a {
            let bout = a.min((de / SPAN + 1) * SPAN);
            match self.bande(de, bout, moi, &fini, &mut file) {
                Arret::Fini => de = bout,
                arret => return (de, arret),
            }
        }
        (de, Arret::Fini)
    }

    /// [`Voie::morceau`] dans une seule bande.
    #[inline]
    fn bande<E>(
        &self,
        de: usize,
        a: usize,
        moi: &Case,
        fini: impl Fn() -> u64,
        file: impl FnOnce(usize, usize) -> Arret<E>,
    ) -> Arret<E> {
        let bande = de / SPAN;
        let octets = (a - de) as u64;
        let _lignes = self.lignes[bande].prendre(masque(de, a), moi);
        // Inscrite, puis la coupe lue, une seule fois.
        let dedans = moi.entrer();
        let coupe = self.coupe.load(SeqCst);
        let verdict = if coupe != self.remis.load(Acquire) {
            // Coupé et pas encore remis : écrits maintenant, ces octets arriveraient sous les yeux d'un envoi qui
            // ne doit pas les voir.
            Verdict::InFlight
        } else if !self.en_vigueur.load(Acquire) {
            return Arret::Change;
        } else {
            self.marques.check(de, a, fini(), coupe)
        };
        match verdict {
            Verdict::InPlace => {
                c29_marks::advance(&self.marques.direct[bande], coupe + 1);
                take(self.jeu + de, (self.carte + de) as *mut u8, a - de);
                vider();
                drop(dedans);
                moi.compter(SUR_PLACE, octets);
            }
            refus => {
                // Rien à attendre ici pour la coupe : celle-ci tient peut-être `FEED`, que `file` va prendre.
                drop(dedans);
                let arret = file(de, a);
                if !matches!(arret, Arret::Fini) {
                    return arret;
                }
                moi.compter(if refus == Verdict::CopyPending { COPIE_EN_ATTENTE } else { ENVOI_EN_VOL }, octets);
            }
        }
        Arret::Fini
    }

    /// Dans la coupe d'un envoi, après l'avoir dite : revient quand les écritures sur place décidées avant elle sont
    /// arrivées. Vrai s'il a fallu en attendre une ; rien si ce chemin ne sert pas : personne n'écrit alors par lui.
    fn couper(&self) -> Option<bool> {
        self.en_vigueur.load(Acquire).then(|| self.attendre())
    }

    /// À la fin de la coupe d'un envoi, pas encore remis à la carte, donc quand aucune écriture sur place ne se
    /// décide : ce chemin sert à partir de là, ou ne sert plus. `verrou` prend celui sous lequel l'ancien le vérifie.
    fn changer<V>(&self, voulu: bool, verrou: impl FnOnce() -> V) {
        if voulu == self.en_vigueur.load(Relaxed) {
            return;
        }
        if voulu {
            // Tant qu'il ne servait pas, les coupes n'attendaient personne. Un fil inscrit entre deux d'entre elles, et
            // arrêté juste avant de regarder s'il sert, écrirait sinon sur place après celle-ci.
            self.attendre();
        }
        let _verrou = verrou();
        self.en_vigueur.store(voulu, Release);
    }

    /// Revient quand toutes les écritures sur place inscrites avant sont arrivées. Vrai s'il a fallu en attendre une.
    fn attendre(&self) -> bool {
        // Une inscription que les lectures d'après ne voient pas vient, dans l'ordre de toutes ces opérations,
        // après cette barrière, donc après la coupe : elle lira cette coupe.
        fence(SeqCst);
        let mut attendu = false;
        for case in &self.cases[..NUMEROS.load(SeqCst).min(CASES)] {
            if case.dedans.load(SeqCst) != 0 {
                attendu = true;
                let _attend = stall::doing(Doing::HeapCut, self.coupe.load(Relaxed));
                wait_backoff(&case.dedans);
            }
        }
        attendu
    }
}

/// Les octets écrits dans la mémoire de la carte y sont : les paquets du processeur sont vidés.
#[inline]
fn vider() {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: SSE est là sur toute machine x86-64.
    unsafe {
        std::arch::x86_64::_mm_sfence()
    };
    #[cfg(not(target_arch = "x86_64"))]
    fence(SeqCst);
}

/// Le tas du jeu : ses portes, son adresse, celle de sa place dans la mémoire de la carte.
struct Tas {
    lignes: Box<[Lignes]>,
    jeu: usize,
    carte: usize,
}

static TAS: OnceLock<Tas> = OnceLock::new();
static CASES_DU_JEU: [Case; CASES] = [const { Case::vide() }; CASES];
/// Ce chemin sert en ce moment. Changé dans une coupe seulement, sous `FEED` ([`changer`]).
static EN_VIGUEUR: AtomicBool = AtomicBool::new(false);
/// Envois coupés par l'ancien chemin, par celui-ci ; de ceux-ci, ceux qui ont attendu une écriture, leurs
/// nanosecondes, la plus longue.
static COUPES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

impl Voie<'static> {
    fn du_jeu() -> Option<Self> {
        let (marques, tas) = (MARKS.get()?, TAS.get()?);
        Some(Self {
            marques,
            lignes: &tas.lignes,
            cases: &CASES_DU_JEU,
            coupe: &CUT,
            remis: &EXECUTED,
            en_vigueur: &EN_VIGUEUR,
            jeu: tas.jeu,
            carte: tas.carte,
        })
    }
}

fn portes(octets: usize) -> Box<[Lignes]> {
    (0..octets.div_ceil(SPAN)).map(|_| Lignes(AtomicU64::new(0))).collect()
}

/// Le tas du jeu est dans la mémoire de la carte, vue par le processeur en `carte`. Avant que son étendue soit
/// publiée.
pub(in crate::heapfeed) fn ouvrir(jeu: usize, carte: usize, octets: usize) {
    let _ = TAS.set(Tas { lignes: portes(octets), jeu, carte });
}

/// Ce chemin sert en ce moment. Sûr sous `FEED` ; ailleurs, une première réponse que [`annoncer`] revérifie.
#[inline]
pub(in crate::heapfeed) fn en_vigueur() -> bool {
    EN_VIGUEUR.load(Acquire)
}

/// `heapfeed::written` des octets `[at, end)` du jeu, une fois le tas publié. Rend où reprendre par l'ancien chemin
/// si celui-ci n'est plus en vigueur avant la fin.
pub(in crate::heapfeed) fn annoncer(at: usize, end: usize, event: Event) -> Option<usize> {
    let Some(voie) = Voie::du_jeu() else { return Some(at) };
    let (start, stop) = published_range(&RANGE);
    let (from, to) = (at.max(start), end.min(stop));
    if from >= to {
        return None;
    }
    let moi = ma_case(voie.cases);
    // Le prochain octet à voir, et ceux qui sont partis.
    let (mut ici, mut envoyes) = (from, 0);
    let mut change = false;
    // De la mémoire d'envoi faite pour la file ; ce qui en reste est rendu sans aucun verrou.
    let mut faite: Option<Made> = None;
    'reprendre: loop {
        // Ce que la carte est seule à écrire, relu à chaque reprise : il change quand le jeu refait ses tampons.
        let morceaux = if CARDS_OWN_ANY.load(Acquire) {
            cards_own_mine(|own| outside(ici, to, own.unwrap_or_default()))
        } else {
            outside(ici, to, &[])
        };
        for (a, b) in morceaux {
            let (la, arret) = voie.morceau(a - start, b - start, moi, crate::host::finished, |de, a| {
                let mut feed = feed();
                // L'ancien chemin a pu revenir pendant l'attente de ce verrou, et écrire ici même : lui seul sait
                // encore l'attendre.
                if !en_vigueur() {
                    return Arret::Change;
                }
                feed.queue(start, start + de, start + a, &mut faite).map_or_else(Arret::Veut, |()| Arret::Fini)
            });
            ici = start + la;
            if ici > a {
                envoyes += ici - a;
                moi.compter(ANNONCES + 2 * event as usize, (ici - a) as u64);
            }
            let veut: Want = match arret {
                Arret::Fini => continue,
                Arret::Change => {
                    change = true;
                    break 'reprendre;
                }
                Arret::Veut(veut) => veut,
            };
            drop(faite.take());
            let Some(m) = veut.make() else {
                no_upload_memory();
                return None;
            };
            faite = Some(m);
            continue 'reprendre;
        }
        ici = to;
        break;
    }
    // Ce que la carte est seule à écrire, laissé de côté.
    let laisses = ici - from - envoyes;
    if laisses != 0 {
        count(REFUSED, 1);
        count(REFUSED + 1, laisses as u64);
    }
    change.then_some(ici)
}

/// Dans `heapfeed::cut`, la coupe dite : les écritures sur place décidées avant elle sont arrivées.
pub(in crate::heapfeed) fn attendre() {
    let depuis = Instant::now();
    let attendu = Voie::du_jeu().and_then(|voie| voie.couper());
    COUPES[usize::from(attendu.is_some())].fetch_add(1, Relaxed);
    if attendu == Some(true) {
        let ns = depuis.elapsed().as_nanos() as u64;
        COUPES[2].fetch_add(1, Relaxed);
        COUPES[3].fetch_add(ns, Relaxed);
        COUPES[4].fetch_max(ns, Relaxed);
    }
}

/// À la fin de `heapfeed::cut`, l'envoi pas encore remis à la carte : c'est là, et là seulement, que l'essai prend effet
/// ou cesse.
pub(in crate::heapfeed) fn changer() {
    let voulu = !cfg!(feature = "diagnostics") && allume(Essai::Annonces);
    let Some(voie) = Voie::du_jeu() else { return };
    voie.changer(voulu, || {
        let feed = feed();
        if voulu {
            marquer(&feed.pending_small);
        }
        feed
    });
}

/// Ces petites écritures sont encore à copier : par ce chemin, leurs bandes le disent. L'ancien les vide avant de
/// rien écrire sur place. Sous `FEED`.
#[inline]
pub(in crate::heapfeed) fn restent(petites: &[SmallWrite]) {
    if en_vigueur() {
        marquer(petites);
    }
}

fn marquer(petites: &[SmallWrite]) {
    for w in petites {
        super::queued(w.at as usize, (w.at + u64::from(w.len)) as usize);
    }
}

/// Ce que les fils ont compté depuis la dernière fois.
fn relever() -> [u64; COMPTES] {
    let mut total = [0; COMPTES];
    for case in &CASES_DU_JEU {
        for (t, c) in total.iter_mut().zip(&case.comptes) {
            *t += c.swap(0, Relaxed);
        }
    }
    total
}

/// Les annonces de ce chemin ajoutées à celles de l'ancien (`evenements`, par [`Event`], et `direct::COUNTS`), pour
/// les lignes du journal qui étaient là avant ; puis la sienne, par image de ce chemin.
pub(in crate::heapfeed) fn ligne(images: f64, evenements: &mut [u64]) {
    let c = relever();
    for (total, n) in evenements.iter_mut().zip(&c[ANNONCES..]) {
        *total += n;
    }
    for (total, n) in super::COUNTS.iter().zip(&c[..ATTENDUES]) {
        total.fetch_add(*n, Relaxed);
    }
    let coupes: [u64; COUPES.len()] = std::array::from_fn(|i| COUPES[i].swap(0, Relaxed));
    if let Some(texte) = texte(&c, coupes, images) {
        tracing::info!("{texte}");
    }
}

fn texte(c: &[u64; COMPTES], coupes: [u64; COUPES.len()], images: f64) -> Option<String> {
    if c[..ANNONCES].iter().all(|&n| n == 0) {
        return None;
    }
    // Les images de ce chemin : celles de la ligne, à la part de ses envois.
    let part = coupes[1] as f64 / (coupes[0] + coupes[1]).max(1) as f64;
    let siennes = (images * part).max(1.0);
    let par = |n: u64| n as f64 / siennes;
    let (mo, ms) = (|n: u64| par(n) / 1e6, |ns: u64| par(ns) / 1e6);
    Some(format!(
        "annonces du tas par bandes (HNH, annonces), {:.0} % des envois ; par image de ce chemin : écrites sur place {:.0} \
         ({:.2} Mo), en file derrière une copie {:.0} ({:.2}), derrière un envoi en vol {:.0} ({:.2}) ; ont attendu une \
         autre {:.1} ({:.3} ms) ; envois qui ont attendu une écriture {:.2} ({:.3} ms, la plus longue {:.3})",
        100.0 * part,
        par(c[SUR_PLACE]),
        mo(c[SUR_PLACE + 1]),
        par(c[COPIE_EN_ATTENTE]),
        mo(c[COPIE_EN_ATTENTE + 1]),
        par(c[ENVOI_EN_VOL]),
        mo(c[ENVOI_EN_VOL + 1]),
        par(c[ATTENDUES]),
        ms(c[ATTENDUES + 1]),
        par(coupes[2]),
        ms(coupes[3]),
        coupes[4] as f64 / 1e6,
    ))
}

#[cfg(test)]
pub(in crate::heapfeed) mod tests;
