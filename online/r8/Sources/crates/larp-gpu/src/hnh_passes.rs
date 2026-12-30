//! HNH, 29 déc. 2026 : ce que chaque étape du rendu du jeu demande en dessins, et une sonde qui n'en fait pas
//! certaines, le temps de savoir ce qu'elles coûtent vraiment.
//!
//! Les rapports de la carte (`LARP_CARD_TIMES`) disent les millisecondes de chaque étape, jamais ses dessins. Or c'est
//! leur nombre que le processeur paie : dans deux parties du 28 déc., 1 000 dessins de plus vont avec 1,2 ms d'image
//! de plus en réglages légers et 2,0 en réglages lourds, et avec 31 ms de processeur sur tous les fils réunis.
//!
//! - `LARP_HNH_DESSINS_ETAPE=1` (coupé par défaut) : toutes les dix secondes, une ligne au journal avec, pour chaque
//!   étape et par image, ses morceaux de liste, ses dessins, ses calculs, ses ordres, et le temps que nos fils passent
//!   à les traduire. Avec `=2`, une ligne de plus pour chacune des étapes les plus nombreuses : ses programmes les plus
//!   appelés. Aucun horodatage de la carte : l'image et les ordres qu'elle reçoit sont les mêmes.
//!
//! - `LARP_HNH_PASSES_SONDE=23,24,25,26,48;76;bvh_quality=high;draw_scale=100%` (coupé par défaut) : une MESURE, pas un
//!   réglage de jeu. Des groupes, séparés par `;`. À tour de rôle chacun a sa fenêtre, entre deux fenêtres où rien
//!   n'est changé. Pendant la sienne, les étapes qu'il nomme par leur numéro ne sont pas faites, et les réglages du jeu
//!   qu'il nomme comme dans `settings.ini` prennent cette valeur (`larp_hle`, `settings::hnh_sonde` ; rien n'est écrit
//!   dans le fichier). `LARP_HNH_PASSES_SONDE_S` : la durée d'une fenêtre, en secondes (4 par défaut). L'image change
//!   ou manque de quelque chose une fenêtre sur deux : à réserver aux parties automatiques, et sans `LARP_HNH_ESSAIS`,
//!   qui mesurerait la sonde. À la fin de chaque fenêtre, une ligne au journal : ce qu'ont duré ses images, leurs
//!   dessins et leur temps de processeur, le premier quart laissé (le changement s'installe, le décor se charge). La
//!   différence avec ses deux voisines est ce que coûtent ces étapes ou ce réglage : pour une étape, le plus que
//!   rapporterait n'importe quelle façon de l'éviter.
//!
//! Ne pas faire une étape, c'est ne pas appeler sa fonction : `frame_render_phase_invoke` du jeu n'est qu'un saut vers
//! elle, et les cascades du soleil ont déjà cette sortie dans le jeu (elles rendent la main sans rien dessiner quand
//! leur bit est éteint). Seules celles de [`SONDABLES`] sont acceptées : elles dessinent dans leurs propres images,
//! avec leurs propres listes de tri ; rien de ce qu'elles écrivent ne sert d'adresse, d'indice ou de compte à une
//! autre. La 21 lance aussi, une fois par image, les copies de cartes d'ombre demandées (0x1063fe0) : sans elle, rien
//! ne s'accumule, la liste des demandes est vidée à chaque image par ce qui la remplit (0x50ec920).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Les numéros du jeu, puis une place pour ce qu'aucune étape n'a écrit.
const ETAPES: usize = 257;
const AUCUNE: usize = ETAPES - 1;

/// Les étapes qu'on peut ne pas faire sans danger pour la carte : 21 ombres des lampes, 23 à 26 cascades du soleil,
/// 43 miroirs, 48 cascades des cheveux, 76 arbres, 77 herbe.
const SONDABLES: [u32; 9] = [21, 23, 24, 25, 26, 43, 48, 76, 77];

/// Ce que la sonde change pendant une même fenêtre.
#[derive(Debug, Default, PartialEq, Eq)]
struct Groupe {
    /// Tel qu'écrit, pour le journal.
    texte: String,
    /// Les étapes qui ne se font pas, un bit par numéro.
    etapes: u128,
    /// Des réglages du jeu, et leur valeur pendant la fenêtre.
    reglages: Vec<(String, String)>,
}

impl Groupe {
    fn sans(&self, numero: u32) -> bool {
        self.etapes.checked_shr(numero).is_some_and(|r| r & 1 != 0)
    }
}

/// Ce que les réglages de cette partie demandent.
#[derive(Debug, Default, PartialEq, Eq)]
struct Demande {
    /// 0 : rien n'est compté ; 1 : par étape ; 2 : et par programme.
    niveau: u8,
    /// La sonde.
    groupes: Vec<Groupe>,
    /// Les groupes qu'elle a refusés, tels qu'écrits.
    refuses: Vec<String>,
}

/// `niveau` et `sonde` tels qu'écrits dans l'environnement. Un groupe dont un seul mot n'est pas compris est refusé en
/// entier : il mesurerait autre chose que ce qui est demandé.
fn lire(niveau: Option<&str>, sonde: Option<&str>) -> Demande {
    let niveau = match niveau.map(str::trim) {
        Some("1" | "on" | "true") => 1,
        Some("2") => 2,
        _ => 0,
    };
    let mut d = Demande { niveau, ..Demande::default() };
    for texte in sonde.unwrap_or_default().split(';').map(str::trim).filter(|g| !g.is_empty()) {
        let mut groupe = Groupe { texte: texte.to_owned(), ..Groupe::default() };
        let compris = texte.split(',').map(str::trim).all(|mot| {
            if let Some((cle, valeur)) = mot.split_once('=') {
                let (cle, valeur) = (cle.trim(), valeur.trim());
                groupe.reglages.push((cle.to_owned(), valeur.to_owned()));
                return !cle.is_empty() && !valeur.is_empty();
            }
            let etape = mot.parse::<u32>().ok().filter(|n| SONDABLES.contains(n));
            groupe.etapes |= etape.map_or(0, |n| 1 << n);
            etape.is_some()
        });
        if compris { d.groupes.push(groupe) } else { d.refuses.push(groupe.texte) }
    }
    d
}

fn demande() -> &'static Demande {
    static DEMANDE: OnceLock<Demande> = OnceLock::new();
    DEMANDE.get_or_init(|| {
        let var = |nom| std::env::var(nom).ok();
        lire(var("LARP_HNH_DESSINS_ETAPE").as_deref(), var("LARP_HNH_PASSES_SONDE").as_deref())
    })
}

/// Le niveau du compte, là où passe chaque dessin.
static NIVEAU: AtomicU8 = AtomicU8::new(0);

// Pour un essai : le niveau de son fil à lui.
#[cfg(test)]
thread_local!(static A_MOI: Cell<u8> = const { Cell::new(0) });

#[inline]
fn niveau() -> u8 {
    #[cfg(test)]
    if A_MOI.get() != 0 {
        return A_MOI.get();
    }
    NIVEAU.load(Relaxed)
}

/// Le groupe de la sonde en ce moment : 0, aucun ; 1, le premier ; et [`ETEINTE`] sans sonde.
static EN_COURS: AtomicUsize = AtomicUsize::new(ETEINTE);
const ETEINTE: usize = usize::MAX;
static SONDE: Mutex<Option<(Sonde, Instant, SyncSender<Fait>)>> = Mutex::new(None);

/// À appeler une fois, avant tout code du jeu : le compte, la sonde, et le fil qui les dit.
pub fn demarrer() {
    static FAIT: OnceLock<()> = OnceLock::new();
    let d = demande();
    let essais = std::env::var("LARP_HNH_ESSAIS").is_ok_and(|v| !v.trim().is_empty());
    if FAIT.set(()).is_err() || (d.niveau == 0 && d.groupes.is_empty() && d.refuses.is_empty()) {
        return;
    }
    if !d.refuses.is_empty() {
        tracing::warn!(
            refuses = d.refuses.join(" ; "),
            "passes (HNH, LARP_HNH_PASSES_SONDE) : groupes refusés (un mot n'est ni « clé=valeur », ni une étape \
             qu'on peut ne pas faire sans danger : {SONDABLES:?})"
        );
    }
    let sonde = !d.groupes.is_empty() && !essais;
    if essais && !d.groupes.is_empty() {
        tracing::warn!("passes (HNH, LARP_HNH_PASSES_SONDE) : pas de sonde avec LARP_HNH_ESSAIS, qui la mesurerait");
    }
    let (faits, recus) = sync_channel(64);
    let fil = std::thread::Builder::new().name("hnh-passes".into()).spawn(move || {
        crate::host::background_thread(true);
        travailler(&recus, sonde);
    });
    if let Err(e) = fil {
        tracing::warn!("passes (HNH) : fil non créé, ni compte ni sonde : {e}");
        return;
    }
    NIVEAU.store(d.niveau, Relaxed);
    if sonde {
        let duree = std::env::var("LARP_HNH_PASSES_SONDE_S").ok().and_then(|v| v.trim().parse::<f64>().ok());
        let duree = duree.filter(|s| (1.0..=120.0).contains(s)).unwrap_or(4.0);
        let groupes: Vec<&str> = d.groupes.iter().map(|g| g.texte.as_str()).collect();
        tracing::info!(
            "hnh sonde v1 (LARP_HNH_PASSES_SONDE) : l'image va changer une fenêtre de {duree} s sur deux, pour \
             mesurer ; groupes : {}",
            groupes.join(" ; ")
        );
        let sonde = Sonde::neuve(d.groupes.len(), Duration::from_secs_f64(duree));
        *SONDE.lock().unwrap_or_else(|e| e.into_inner()) = Some((sonde, Instant::now(), faits));
        EN_COURS.store(0, Relaxed);
    } else {
        // Le fil n'attend personne : il parle toutes les dix secondes.
        std::mem::forget(faits);
    }
}

/// Les dessins de chaque étape sont comptés pendant cette partie : le jeu numérote ses morceaux de liste.
pub(crate) fn comptees() -> bool {
    demande().niveau != 0
}

/// Le passage de chaque étape du jeu est à poser : on les compte, ou la sonde en laisse.
pub fn demandees() -> bool {
    comptees() || demande().groupes.iter().any(|g| g.etapes != 0)
}

/// La sonde ne veut pas de l'étape `numero` en ce moment.
#[inline]
pub fn laissee(numero: impl FnOnce() -> u32) -> bool {
    match EN_COURS.load(Relaxed) {
        0 | ETEINTE => false,
        g => demande().groupes.get(g - 1).is_some_and(|g| g.sans(numero())),
    }
}

/// Le groupe de la sonde en ce moment, pour les réglages du jeu qu'il change : 0, aucun ; 1, le premier.
#[inline]
pub fn groupe() -> usize {
    match EN_COURS.load(Relaxed) {
        ETEINTE => 0,
        g => g,
    }
}

/// Les réglages du jeu du groupe `groupe` ([`groupe`]), et leur valeur pendant ses fenêtres.
pub fn reglages(groupe: usize) -> &'static [(String, String)] {
    groupe.checked_sub(1).and_then(|g| demande().groupes.get(g)).map_or(&[], |g| &g.reglages)
}

/// Où en est la sonde : une fenêtre où rien ne change, une du premier groupe, une où rien ne change, une du deuxième.
struct Sonde {
    groupes: usize,
    duree: Duration,
    rang: u64,
    /// La fenêtre en cours : son début, et ce qu'on y a vu passé son premier quart. `None` : hors du monde.
    fenetre: Option<(Duration, Option<Vu>)>,
    /// Images de suite hors du monde. Une seule n'en est pas une sortie : le jeu qui rattrape un retard en présente.
    dehors: u8,
}

struct Vu {
    derniere: Duration,
    premiere_image: u64,
    dessins: u64,
    processeur: Duration,
    durees: Vec<u32>,
}

/// Une fenêtre finie, sans son premier quart.
#[derive(Clone, Debug, PartialEq)]
struct Fenetre {
    rang: u64,
    groupe: usize,
    /// La première image et la dernière.
    images: (u64, u64),
    /// Microsecondes, image par image.
    durees: Vec<u32>,
    dessins: u64,
    processeur: Duration,
}

/// Ce que le fil de fond doit faire.
#[derive(Debug, PartialEq)]
enum Fait {
    /// Le premier quart d'une fenêtre est passé : ce qui est compté jusqu'ici ne compte pas.
    Jeter,
    Finie(Fenetre),
}

impl Sonde {
    fn neuve(groupes: usize, duree: Duration) -> Self {
        Self { groupes, duree, rang: 0, fenetre: None, dehors: 0 }
    }

    fn groupe(&self) -> usize {
        if self.fenetre.is_none() || self.rang.is_multiple_of(2) {
            0
        } else {
            1 + (self.rang / 2) as usize % self.groupes
        }
    }

    /// Une image présentée à `t` ; `dessins` : ceux du jeu depuis le début ; `processeur` : le temps du programme.
    fn image(
        &mut self,
        t: Duration,
        image: u64,
        dessins: u64,
        monde: bool,
        processeur: impl FnOnce() -> Duration,
    ) -> Option<Fait> {
        self.dehors = if monde { 0 } else { self.dehors.saturating_add(1) };
        if self.dehors >= 3 {
            // La fenêtre est perdue ; la même recommence au retour.
            self.fenetre = None;
            return None;
        }
        let Some((debut, vu)) = &mut self.fenetre else {
            self.fenetre = monde.then_some((t, None));
            return None;
        };
        let passe = t.saturating_sub(*debut);
        let Some(vu) = vu else {
            if passe < self.duree / 4 {
                return None;
            }
            *vu = Some(Vu {
                derniere: t,
                premiere_image: image + 1,
                dessins,
                processeur: processeur(),
                durees: Vec::new(),
            });
            return Some(Fait::Jeter);
        };
        vu.durees.push(t.saturating_sub(vu.derniere).as_micros().try_into().unwrap_or(u32::MAX));
        vu.derniere = t;
        if passe < self.duree {
            return None;
        }
        let finie = Fenetre {
            rang: self.rang,
            images: (vu.premiere_image, image),
            durees: std::mem::take(&mut vu.durees),
            dessins: dessins.saturating_sub(vu.dessins),
            processeur: processeur().saturating_sub(vu.processeur),
            groupe: self.groupe(),
        };
        self.rang += 1;
        self.fenetre = Some((t, None));
        Some(Fait::Finie(finie))
    }
}

impl Fenetre {
    /// Par image : la durée, moyenne et médiane, puis la moyenne où aucune image ne compte plus d'une fois et demie la
    /// médiane ; combien la dépassent ; les dessins du jeu ; le temps de processeur de tous les fils.
    fn ligne(&self) -> String {
        let n = self.durees.len().max(1) as f64;
        let mut tri = self.durees.clone();
        tri.sort_unstable();
        let mediane = tri.get(tri.len() / 2).copied().unwrap_or(0);
        let borne = u64::from(mediane) * 3 / 2;
        let somme = |f: &dyn Fn(u64) -> u64| tri.iter().map(|&d| f(d.into())).sum::<u64>() as f64 / n / 1e3;
        format!(
            "rang={} groupe={} images={}..{} moyenne_ms={:.3} mediane_ms={:.3} bornee_ms={:.3} longues={} \
             dessins={:.0} processeur_ms={:.2}",
            self.rang,
            self.groupe,
            self.images.0,
            self.images.1,
            somme(&|d| d),
            f64::from(mediane) / 1e3,
            somme(&|d| d.min(borne)),
            tri.iter().filter(|&&d| u64::from(d) > borne).count(),
            self.dessins as f64 / n,
            self.processeur.as_secs_f64() * 1e3 / n,
        )
    }
}

/// Le temps de processeur de tous les fils du programme depuis son début ; zéro si Windows ne le dit pas.
fn processeur() -> Duration {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let [mut ne, mut fini, mut noyau, mut calcul] = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    // SAFETY: this process's own pseudo handle, and four times of ours to write.
    let lu = unsafe { GetProcessTimes(GetCurrentProcess(), &mut ne, &mut fini, &mut noyau, &mut calcul) } != 0;
    let centaines = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    if lu { Duration::from_nanos((centaines(noyau) + centaines(calcul)) * 100) } else { Duration::ZERO }
}

#[cold]
fn sonder(numero: u64, dessins: u64, monde: bool) {
    let mut sonde = SONDE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((sonde, base, faits)) = &mut *sonde else { return };
    let fait = sonde.image(base.elapsed(), numero, dessins, monde, processeur);
    EN_COURS.store(sonde.groupe(), Relaxed);
    if let Some(fait) = fait {
        // Plein : une ligne de moins, et le lecteur ne prend que des voisines.
        let _ = faits.try_send(fait);
    }
}

/// Le fil de fond : sans sonde, les comptes toutes les dix secondes ; avec elle, ceux de chaque fenêtre.
fn travailler(recus: &Receiver<Fait>, sonde: bool) {
    loop {
        match recus.recv_timeout(Duration::from_secs(10)) {
            Ok(Fait::Jeter) => drop(relever()),
            Ok(Fait::Finie(f)) => {
                tracing::info!("hnh sonde v1 (LARP_HNH_PASSES_SONDE) {}", f.ligne());
                dire(&format!("rang={} groupe={} ", f.rang, f.groupe));
            }
            Err(RecvTimeoutError::Timeout) if sonde => {}
            Err(RecvTimeoutError::Timeout) => dire(""),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Ce qu'une étape a demandé.
struct Compte {
    morceaux: AtomicU64,
    dessins: AtomicU64,
    calculs: AtomicU64,
    ordres: AtomicU64,
    ns: AtomicU64,
}

/// Les comptes par étape depuis la dernière ligne, et les images présentées, dans le monde et en tout.
static COMPTES: [Compte; ETAPES] = [const {
    Compte {
        morceaux: AtomicU64::new(0),
        dessins: AtomicU64::new(0),
        calculs: AtomicU64::new(0),
        ordres: AtomicU64::new(0),
        ns: AtomicU64::new(0),
    }
}; ETAPES];
static IMAGES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

type Programmes = BTreeMap<u16, HashMap<&'static str, u64>>;
/// Et par programme, au niveau 2.
static PROGRAMMES: Mutex<Programmes> = Mutex::new(BTreeMap::new());

thread_local! {
    /// Ce que le morceau que ce fil traduit a demandé jusqu'ici.
    static DESSINS: Cell<u32> = const { Cell::new(0) };
    static CALCULS: Cell<u32> = const { Cell::new(0) };
    static SIENS: RefCell<HashMap<&'static str, u32>> = RefCell::new(HashMap::new());
}

/// Un dessin ou un calcul du jeu passe à la carte ; `nom` : son programme.
#[inline]
pub(crate) fn dessin(calcul: bool, nom: impl FnOnce() -> std::borrow::Cow<'static, str>) {
    let niveau = niveau();
    if niveau != 0 {
        noter(calcul, (niveau > 1).then(nom));
    }
}

fn noter(calcul: bool, nom: Option<std::borrow::Cow<'static, str>>) {
    let n = if calcul { &CALCULS } else { &DESSINS };
    n.set(n.get().saturating_add(1));
    if let Some(std::borrow::Cow::Borrowed(nom)) = nom {
        SIENS.with_borrow_mut(|s| *s.entry(nom).or_insert(0) += 1);
    }
}

/// Ce fil commence à traduire un morceau : l'heure, si l'on compte.
#[inline]
pub(crate) fn commencer() -> Option<Instant> {
    if niveau() == 0 {
        return None;
    }
    // Ce qui a pu passer hors d'un morceau n'est d'aucune étape : il ne va pas dans celle-ci.
    DESSINS.set(0);
    CALCULS.set(0);
    SIENS.with_borrow_mut(HashMap::clear);
    Some(Instant::now())
}

/// Il l'a fini : `etape` est son numéro (`None` : d'aucune), `ordres` ce qu'il portait.
#[inline]
pub(crate) fn finir(debut: Option<Instant>, etape: Option<u64>, ordres: u64) {
    if let Some(debut) = debut {
        ranger(etape, ordres, debut.elapsed().as_nanos() as u64);
    }
}

fn ranger(etape: Option<u64>, ordres: u64, ns: u64) {
    let etape = etape.map_or(AUCUNE, |n| usize::try_from(n).unwrap_or(AUCUNE).min(AUCUNE));
    let c = &COMPTES[etape];
    c.morceaux.fetch_add(1, Relaxed);
    c.dessins.fetch_add(DESSINS.replace(0).into(), Relaxed);
    c.calculs.fetch_add(CALCULS.replace(0).into(), Relaxed);
    c.ordres.fetch_add(ordres, Relaxed);
    c.ns.fetch_add(ns, Relaxed);
    SIENS.with_borrow_mut(|siens| {
        if !siens.is_empty() {
            let mut tous = PROGRAMMES.lock().unwrap_or_else(|e| e.into_inner());
            let tous = tous.entry(etape as u16).or_default();
            for (nom, n) in siens.drain() {
                *tous.entry(nom).or_insert(0) += u64::from(n);
            }
        }
    });
}

/// Une image vient d'être présentée ; `dessins` compte ceux du jeu depuis le début.
#[inline]
pub(crate) fn image(numero: u64, dessins: u64, monde: bool) {
    if niveau() != 0 {
        IMAGES[1].fetch_add(1, Relaxed);
        IMAGES[0].fetch_add(monde.into(), Relaxed);
    }
    if EN_COURS.load(Relaxed) != ETEINTE {
        sonder(numero, dessins, monde);
    }
}

/// Pour un essai : `faire`, compté sur ce fil ; puis ce que l'étape `etape` a eu (morceaux, dessins, calculs, ordres).
#[cfg(test)]
pub(crate) fn compter<R>(etape: usize, faire: impl FnOnce() -> R) -> (R, [u64; 4]) {
    A_MOI.set(1);
    let r = faire();
    A_MOI.set(0);
    let c = &COMPTES[etape];
    (r, [&c.morceaux, &c.dessins, &c.calculs, &c.ordres].map(|x| x.swap(0, Relaxed)))
}

/// Une étape, comptée depuis la dernière ligne.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Vue {
    etape: u16,
    morceaux: u64,
    dessins: u64,
    calculs: u64,
    ordres: u64,
    ns: u64,
}

/// Tout ce qui est compté depuis la dernière fois ; le compte repart de zéro.
fn relever() -> ([u64; 2], Vec<Vue>, Programmes) {
    let images = IMAGES.each_ref().map(|i| i.swap(0, Relaxed));
    let vues = COMPTES.iter().zip(0..).map(|(c, etape)| Vue {
        etape,
        morceaux: c.morceaux.swap(0, Relaxed),
        dessins: c.dessins.swap(0, Relaxed),
        calculs: c.calculs.swap(0, Relaxed),
        ordres: c.ordres.swap(0, Relaxed),
        ns: c.ns.swap(0, Relaxed),
    });
    let vues: Vec<Vue> = vues.collect();
    (images, vues, std::mem::take(&mut *PROGRAMMES.lock().unwrap_or_else(|e| e.into_inner())))
}

/// `quand` : la fenêtre de la sonde, s'il y en a une.
fn dire(quand: &str) {
    if NIVEAU.load(Relaxed) == 0 {
        return;
    }
    let (images, vues, programmes) = relever();
    for ligne in lignes(vues, &programmes, images[0], images[1]) {
        tracing::info!("hnh dessins v1 (LARP_HNH_DESSINS_ETAPE) {quand}{ligne}");
    }
}

/// Les étapes dites avec leurs programmes, et les programmes dits de chacune.
const NOMBREUSES: usize = 16;
const APPELES: usize = 24;

/// D'abord toutes les étapes sur une ligne, les plus nombreuses devant ; puis, au niveau 2, les programmes de ces
/// étapes-là. Partout, par image présentée. Rien si aucune image n'est passée.
fn lignes(mut vues: Vec<Vue>, programmes: &Programmes, monde: u64, images: u64) -> Vec<String> {
    if images == 0 {
        return Vec::new();
    }
    let par = |n: u64| n as f64 / images as f64;
    let nom = |e: u16| if usize::from(e) == AUCUNE { "aucune".to_owned() } else { e.to_string() };
    vues.retain(|v| v.morceaux != 0);
    vues.sort_by_key(|v| (std::cmp::Reverse(v.dessins + v.calculs), v.etape));
    let tout = vues.iter().fold(Vue::default(), |t, v| Vue {
        etape: 0,
        morceaux: t.morceaux + v.morceaux,
        dessins: t.dessins + v.dessins,
        calculs: t.calculs + v.calculs,
        ordres: t.ordres + v.ordres,
        ns: t.ns + v.ns,
    });
    let un = |v: &Vue| {
        format!(
            "{:.1}/{:.0}/{:.0}/{:.0}/{:.3}",
            par(v.morceaux),
            par(v.dessins),
            par(v.calculs),
            par(v.ordres),
            par(v.ns) / 1e6
        )
    };
    let mut premiere = format!(
        "images={images} monde={monde} etape=morceaux/dessins/calculs/ordres/traduction_ms par image : tout={}",
        un(&tout)
    );
    for v in &vues {
        let _ = write!(premiere, " {}={}", nom(v.etape), un(v));
    }
    let mut r = vec![premiere];
    for v in vues.iter().take(NOMBREUSES) {
        let Some(siens) = programmes.get(&v.etape) else { continue };
        let mut siens: Vec<(&str, u64)> = siens.iter().map(|(n, c)| (*n, *c)).collect();
        siens.sort_by_key(|&(n, c)| (std::cmp::Reverse(c), n));
        let (dits, reste) = siens.split_at(siens.len().min(APPELES));
        let mut l = format!(
            "images={images} etape={} programmes={} reste={:.1}",
            nom(v.etape),
            siens.len(),
            par(reste.iter().map(|s| s.1).sum())
        );
        for (n, c) in dits {
            let _ = write!(l, " | {n}={:.1}", par(*c));
        }
        r.push(l);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    #[test]
    fn rien_n_est_demande_par_defaut() {
        assert_eq!(lire(None, None), Demande::default());
        assert_eq!(lire(Some("0"), Some("")), Demande::default());
        assert_eq!(lire(Some("oui"), Some(" ; ")), Demande::default());
        assert!(!demandees() && !comptees());
        assert_eq!((groupe(), reglages(0).len(), reglages(1).len(), reglages(usize::MAX).len()), (0, 0, 0, 0));
        assert!(!laissee(|| panic!("le numéro n'est pas lu sans sonde")));
        assert!(commencer().is_none());
        // Et rien ne se compte : ni un dessin, ni un morceau, ni une image.
        dessin(false, || panic!("le programme n'est pas nommé"));
        finir(None, Some(3), 1);
        image(1, 5_000, true);
        assert_eq!((DESSINS.get(), COMPTES[3].morceaux.load(Relaxed), IMAGES[1].load(Relaxed)), (0, 0, 0));
        assert_eq!(EN_COURS.load(Relaxed), ETEINTE);
    }

    /// Chaque groupe garde ses étapes et ses réglages ; un mot qui n'est pas compris ôte son groupe, et lui seul.
    #[test]
    fn la_sonde_ne_prend_que_ce_qu_elle_comprend() {
        let r = |cle: &str, valeur: &str| (cle.to_owned(), valeur.to_owned());
        let d = lire(Some("2"), Some("23,24, 25,26,48;77 ; bvh_quality = high ;21,draw_scale=100%,grass_lod=1;77"));
        assert_eq!((d.niveau, d.refuses.len()), (2, 0));
        let etapes: Vec<u128> = d.groupes.iter().map(|g| g.etapes).collect();
        assert_eq!(etapes, [1 << 23 | 1 << 24 | 1 << 25 | 1 << 26 | 1 << 48, 1 << 77, 0, 1 << 21, 1 << 77]);
        assert_eq!(d.groupes[2].reglages, [r("bvh_quality", "high")]);
        assert_eq!(d.groupes[3].reglages, [r("draw_scale", "100%"), r("grass_lod", "1")]);
        assert!(d.groupes[0].reglages.is_empty() && d.groupes[2].texte == "bvh_quality = high");
        let d = lire(None, Some("78;76;24,62;64;-1;x;300;=high;bvh_quality=;77,,76;43,bvh"));
        assert_eq!(d.groupes.iter().map(|g| g.etapes).collect::<Vec<_>>(), [1 << 76]);
        assert_eq!(d.refuses, ["78", "24,62", "64", "-1", "x", "300", "=high", "bvh_quality=", "77,,76", "43,bvh"]);
        for n in 0..=300 {
            let d = lire(None, Some(&n.to_string()));
            assert_eq!(d.groupes.len() == 1, SONDABLES.contains(&n), "étape {n}");
            assert!((0..400).all(|m| d.groupes.iter().all(|g| g.sans(m) == (m == n))), "étape {n}");
        }
    }

    /// Une image toutes les 20 ms, 5 000 dessins chacune, 0,2 s de processeur par seconde et par cœur occupé.
    fn defiler(s: &mut Sonde, de: u64, a: u64, monde: impl Fn(u64) -> bool) -> (Vec<Fait>, Vec<(u64, usize)>) {
        let (mut faits, mut groupes) = (Vec::new(), Vec::new());
        for i in de..a {
            let t = Duration::from_millis(20 * i);
            faits.extend(s.image(t, i, 5_000 * i, monde(i), || t * 4));
            if groupes.last().is_none_or(|&(_, g)| g != s.groupe()) {
                groupes.push((i, s.groupe()));
            }
        }
        (faits, groupes)
    }

    /// Rien, le premier groupe, rien, le deuxième, rien, le premier… chacun une fenêtre entière, et ce que dit une
    /// fenêtre ne compte ni son premier quart, ni une image d'une autre.
    #[test]
    fn chaque_groupe_a_sa_fenetre_entre_deux_ou_rien_ne_change() {
        let mut s = Sonde::neuve(2, Duration::from_secs(2));
        // 100 images par fenêtre de 2 s ; la première commence à l'image 1.
        let (faits, groupes) = defiler(&mut s, 1, 700, |_| true);
        assert_eq!(groupes, [(1, 0), (101, 1), (201, 0), (301, 2), (401, 0), (501, 1), (601, 0)]);
        let finies: Vec<&Fenetre> =
            faits.iter().filter_map(|f| if let Fait::Finie(f) = f { Some(f) } else { None }).collect();
        assert_eq!(faits.len(), 13, "six fenêtres finies, chacune après son premier quart, et une septième entamée");
        assert!(faits.iter().step_by(2).all(|f| *f == Fait::Jeter));
        for (n, f) in finies.iter().enumerate() {
            let debut = 1 + 100 * n as u64;
            assert_eq!((f.rang, f.groupe), (n as u64, [0, 1, 0, 2, 0, 1][n]));
            // Le quart : 25 images ; les 75 d'après sont dedans, la dernière est celle qui la finit.
            assert_eq!((f.images, f.durees.len()), ((debut + 26, debut + 100), 75));
            assert!(f.durees.iter().all(|&d| d == 20_000));
            assert_eq!((f.dessins, f.processeur), (75 * 5_000, Duration::from_millis(75 * 80)));
        }
        assert_eq!(
            finies[1].ligne(),
            "rang=1 groupe=1 images=127..201 moyenne_ms=20.000 mediane_ms=20.000 bornee_ms=20.000 longues=0 \
             dessins=5000 processeur_ms=80.00"
        );
        let longue = Fenetre { durees: vec![20_000, 20_000, 20_000, 100_000], ..finies[1].clone() };
        assert!(
            longue.ligne().contains(" moyenne_ms=40.000 mediane_ms=20.000 bornee_ms=22.500 longues=1 "),
            "{}",
            longue.ligne()
        );
    }

    /// Hors du monde, rien n'est changé et rien n'est mesuré ; au retour, la même fenêtre recommence du début. Une
    /// image ou deux trop légères n'en sont pas une sortie.
    #[test]
    fn hors_du_monde_la_sonde_se_tait() {
        let mut s = Sonde::neuve(3, Duration::from_secs(2));
        let (faits, groupes) = defiler(&mut s, 1, 400, |i| !(130..200).contains(&i) && i != 330 && i != 331);
        // Sortie vue à la troisième image, 132 ; retour à 200 : la fenêtre du premier groupe repart de zéro.
        assert_eq!(groupes, [(1, 0), (101, 1), (132, 0), (200, 1), (300, 0)]);
        let finies: Vec<_> = faits
            .iter()
            .filter_map(|f| if let Fait::Finie(f) = f { Some((f.rang, f.groupe, f.images)) } else { None })
            .collect();
        assert_eq!(finies, [(0, 0, (27, 101)), (1, 1, (226, 300))]);
        let mut s = Sonde::neuve(1, Duration::from_secs(2));
        assert_eq!(defiler(&mut s, 1, 500, |_| false), (vec![], vec![(1, 0)]), "jamais dans le monde");
    }

    #[test]
    fn le_temps_de_processeur_avance() {
        let avant = processeur();
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(60) {
            std::hint::spin_loop();
        }
        assert!(processeur() > avant);
    }

    /// Un morceau donne à son étape ce qu'il a demandé, et rien ne passe d'un morceau au suivant.
    #[test]
    fn un_morceau_va_a_son_etape() {
        // Des numéros que le jeu n'a pas : aucun autre essai n'y compte.
        let vu = |n: usize| {
            let c = &COMPTES[n];
            [&c.morceaux, &c.dessins, &c.calculs, &c.ordres, &c.ns].map(|x| x.swap(0, Relaxed))
        };
        noter(false, Some(Cow::Borrowed("draws a")));
        noter(false, Some(Cow::Borrowed("draws a")));
        noter(true, Some(Cow::Borrowed("compute b")));
        ranger(Some(200), 50, 1_000);
        noter(true, None);
        ranger(Some(200), 7, 500);
        ranger(Some(201), 3, 10);
        assert_eq!(vu(200), [2, 2, 2, 57, 1_500]);
        assert_eq!(vu(201), [1, 0, 0, 3, 10]);
        let programmes = PROGRAMMES.lock().unwrap().remove(&200).unwrap();
        assert_eq!((programmes["draws a"], programmes["compute b"], programmes.len()), (2, 1, 2));
        // Un numéro hors des bornes ne sort pas du tableau.
        let avant = COMPTES[AUCUNE].morceaux.load(Relaxed);
        ranger(Some(u64::MAX), 1, 1);
        ranger(Some(257), 1, 1);
        ranger(None, 1, 1);
        assert!(COMPTES[AUCUNE].morceaux.load(Relaxed) >= avant + 3, "un essai voisin peut y compter aussi");
    }

    #[test]
    fn les_lignes_vont_de_la_plus_nombreuse_a_la_moins() {
        let v = |etape, morceaux, dessins, calculs, ordres, ns| Vue { etape, morceaux, dessins, calculs, ordres, ns };
        let vues = vec![
            v(1, 40, 10, 2_000, 9_000, 8_000_000),
            Vue { etape: 5, ..Vue::default() },
            v(25, 20, 6_000, 60, 30_000, 5_000_000),
            v(256, 2, 0, 0, 4, 1_000),
        ];
        let mut programmes = Programmes::new();
        programmes.insert(25, HashMap::from([("draws x", 4_000), ("draws y", 2_000), ("compute z", 60)]));
        let l = lignes(vues.clone(), &programmes, 9, 10);
        assert_eq!(
            l,
            [
                "images=10 monde=9 etape=morceaux/dessins/calculs/ordres/traduction_ms par image : \
                 tout=6.2/601/206/3900/1.300 25=2.0/600/6/3000/0.500 \
                 1=4.0/1/200/900/0.800 aucune=0.2/0/0/0/0.000",
                "images=10 etape=25 programmes=3 reste=0.0 | draws x=400.0 | draws y=200.0 | compute z=6.0",
            ]
        );
        assert!(lignes(vues, &programmes, 0, 0).is_empty(), "aucune image : rien à dire");
        let noms: Vec<String> = (0..APPELES + 3).map(|i| format!("compute {i:02}")).collect();
        let noms: Vec<&'static str> = noms.into_iter().map(|n| &*Box::leak(n.into_boxed_str())).collect();
        programmes.insert(1, noms.iter().zip(0..).map(|(n, i)| (*n, 100 - i)).collect());
        let l = lignes(vec![v(1, 1, 0, 1, 1, 1)], &programmes, 1, 1);
        assert_eq!(l[1].matches(" | ").count(), APPELES);
        // Les trois derniers ensemble : 76 + 75 + 74.
        assert!(
            l[1].starts_with(&format!("images=1 etape=1 programmes={} reste=225.0 | compute 00=100.0 | ", APPELES + 3)),
            "{}",
            l[1]
        );
    }
}
