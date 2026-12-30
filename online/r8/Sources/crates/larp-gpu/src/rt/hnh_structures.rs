//! HNH, 26 déc. 2026 : ce que devient la place d'une structure que le jeu rend, et la ligne du journal sur les
//! structures du lancer de rayons.
//!
//! Une liste qui construit une structure, ou qui en copie une, garde un droit sur son adresse jusqu'à sa remise à
//! zéro ([`CopyAccess`]) : tant qu'une copie peut encore être faite, rien ne se construit à la place de ce qu'elle
//! lit. Mais une liste que la carte a finie n'est remise à zéro qu'un peu après, par un fil à nous, alors que le jeu
//! sait déjà que la carte a fini. Il rend ce qu'il vient de compacter, sa réserve redonne la place, il y construit
//! autre chose. Cette construction était écartée sans un mot : l'objet manquait aux ombres et aux reflets tant que le
//! jeu ne le refaisait pas, et il ne refait presque jamais un objet fixe. Vu à la treizième image de
//! `list::hnh_derriere_carte_tests`, l'essai `derriere` éteint.
//!
//! Donc, quand le jeu rend une place, les droits sur elle finissent ([`rendue`]) : ils parlaient de l'ancienne
//! structure. `LARP_HNH_PLACES_RENDUES=0` remet comme avant.
//!
//! `LARP_HNH_STRUCTURES_SERREES=1` (28 déc. 2026, coupé par défaut) corrige deux défauts de la même famille :
//!
//! - Le jeu compacte une structure dès qu'il en lit la taille serrée, que nous lui écrivons quand la carte a fini la
//!   liste. Mais le droit de cette liste durait jusqu'à sa remise à zéro : la taille passait pour provisoire, et la copie
//!   était faite entière, dans une mémoire à nous (35 à 39 % des copies, dans trois parties). Les droits d'écrire d'une
//!   liste finissent donc avec elle ([`finie`]), avant que le jeu lise la taille. Elle ne repassera pas : ce que la carte
//!   exécute a été pris à la liste du jeu quand il l'a envoyée, il ne peut plus la renvoyer.
//! - Une construction dont la mémoire de travail donnée par le jeu ne convient pas (absente ou trop courte) était refusée.
//!   Sa copie serrée ne trouvait alors pas de source ; et si l'objet bouge, chacune de ses mises à jour, sans structure à
//!   mettre à jour, devenait une construction entière, pour laquelle la mémoire d'une mise à jour est trop courte : refusée
//!   elle aussi, image après image, et l'objet manquait aux ombres et aux reflets (le 28 décembre à 18h41, un refus par
//!   image pendant 90 secondes). Elle prend maintenant la nôtre, comme une reprise du disque ([`notre_travail`]).
//!
//! `LARP_HNH_TRAVAIL_A_NOUS=1` (30 déc. 2026, coupé par défaut) : la seconde correction seule. Les droits des listes
//! finissent comme avant. Dans la partie du 30 décembre, à l'arrivée dans le monde, 104 copies refusées d'un coup, puis
//! 8 533 constructions refusées en 11 secondes faute de mémoire de travail : autant d'images où un objet animé manque aux
//! rayons. C'est aussi ce qui empêchait d'allumer `LARP_HNH_TAILLES_DERRIERE` : une copie refusée y coûtait l'objet jusqu'à
//! 6 secondes, au lieu d'une image.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use super::{
    C, C_BUILDS, C_CALL_BUILDS, C_CALL_COPIES, C_CALL_REHYDRATES, C_CLAIMED, C_COMPACT_UNREAD, C_COMPACTED, C_COPIES, C_COPY_WITHOUT,
    C_FREED, C_FREED_OTHER, C_LARGER, C_NO_MEMORY, C_PREBUILD_ZERO, C_REFUSED, C_REHYDRATES, C_SCRATCH_NONE, C_SCRATCH_UNALIGNED,
    C_TOPS, C_UNPLACED, C_UPDATE_WITHOUT, C_UPDATES, COPY_ACCESS, CopyAccess, D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC, Job,
    ListAccess, Range, Recordings, SizeSlot, du_jeu, hnh_derriere::tailles::de_la_place, hnh_garde,
};

type Comptes = [u64; C.len()];

/// Places rendues sur lesquelles une liste avait encore un droit.
static FINIS: AtomicU64 = AtomicU64::new(0);
/// Triangles des structures construites, puis de celles mises à jour.
static TRIANGLES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Droits d'écrire finis avec leur liste, et constructions faites avec une mémoire de travail à nous ([`serrees`]).
static SERREES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Constructions perdues parce que la carte nous a refusé cette mémoire ([`sans_la_notre`]).
static PERDUES: AtomicU64 = AtomicU64::new(0);

fn allume() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_PLACES_RENDUES").map_or(true, |v| v.trim() != "0"))
}

/// Allumées, tant que le garde-fou ne les a pas coupées.
pub(super) fn serrees() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_STRUCTURES_SERREES").is_ok_and(|v| v.trim() == "1")) && !hnh_garde::coupees()
}

/// [`notre_travail`] sans [`serrees`], tant que la carte a de la place ([`de_la_place`]). Le garde-fou n'y change rien : il
/// surveille les places redonnées trop tôt, et la nôtre est tenue par la liste qui s'en sert.
fn travail_a_nous() -> bool {
    #[cfg(test)]
    if let Some(force) = tests::TRAVAIL.get() {
        return force;
    }
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_TRAVAIL_A_NOUS").is_ok_and(|v| v.trim() == "1"))
}

/// La carte a fini la liste numéro `liste`, qui lisait des structures, ou en écrivait (`ecrit`) : elle n'y touchera plus.
pub(crate) fn finie(liste: u64, ecrit: bool) {
    hnh_garde::finie(liste);
    if !ecrit || !serrees() {
        return;
    }
    let finis = finir(&mut COPY_ACCESS.lock().unwrap_or_else(|e| e.into_inner()), liste);
    SERREES[0].fetch_add(finis, Relaxed);
}

/// Finit les droits d'écrire de `liste`, et dit combien elle en avait. Ce qu'elle lisait reste retenu jusqu'à sa remise à
/// zéro : c'est elle qui rend ce droit-là ([`super::ListAccess`]).
fn finir(droits: &mut BTreeMap<u64, CopyAccess>, liste: u64) -> u64 {
    let mut finis = 0;
    droits.retain(|_, droit| {
        let avant = droit.writers.len();
        droit.writers.retain(|ecrivain| *ecrivain != liste);
        finis += (avant - droit.writers.len()) as u64;
        droit.readers != 0 || !droit.writers.is_empty()
    });
    finis
}

/// Le jeu n'a pas donné à une structure la mémoire de travail qu'il lui faut. Vrai : elle prend la nôtre ; faux : elle est
/// refusée.
pub(super) fn notre_travail() -> bool {
    let oui = serrees() || (travail_a_nous() && de_la_place());
    SERREES[1].fetch_add(u64::from(oui), Relaxed);
    oui
}

/// La carte nous a refusé la mémoire de travail d'un ordre. Les constructions qui comptaient dessus prennent celle du jeu
/// ([`du_jeu`]) ; celles qu'il n'a pas servies ne se feront pas, et elles seules : leur structure reste ce qu'elle était avant
/// l'ordre. Une adresse construite deux fois perd les deux, la seconde peut partir de ce que la première aurait laissé.
///
/// `descriptions` : ce que l'ordre va écrire, chacune avec le rang de sa structure dans `jobs` ; `memoire` : sa mémoire de
/// travail, dans le même ordre ; `positions` : les copies à faire pour elles ; `publiees` et `droits` : ce que la couche en a
/// déjà dit.
pub(super) fn sans_la_notre(
    jobs: &[Job],
    descriptions: &mut Vec<(D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC, usize, Option<SizeSlot>)>,
    memoire: &mut Vec<(Result<u64, u64>, u64, u64)>,
    positions: &mut Vec<(usize, Arc<Range>)>,
    publiees: &mut Recordings,
    droits: &mut ListAccess,
) {
    let servies = du_jeu(memoire, descriptions.iter().map(|d| jobs[d.1].repli));
    let sans = descriptions.iter().zip(servies).filter(|(_, servie)| !servie);
    let perdues: BTreeSet<u64> = sans.map(|(d, _)| jobs[d.1].dest).collect();
    if perdues.is_empty() {
        return;
    }
    let perdue = |k: usize| perdues.contains(&jobs[k].dest);
    let mut rangs = descriptions.iter().map(|d| d.1);
    memoire.retain(|_| rangs.next().is_some_and(|k| !perdue(k)));
    let annulees: Vec<u64> = descriptions.iter().filter(|d| perdue(d.1)).map(|d| jobs[d.1].dest).collect();
    descriptions.retain(|d| !perdue(d.1));
    positions.retain(|p| !perdue(p.0));
    let (siennes, restent) = std::mem::take(&mut publiees.writes).into_iter().partition(|e| perdues.contains(&e.0));
    publiees.writes = restent;
    // (ce que fait une liste jamais envoyée : elle reprend ce qu'elle avait publié)
    drop(Recordings { writes: siennes, prior: Vec::new(), submitted: Default::default() });
    annulees.iter().for_each(|&at| droits.release(at));
    PERDUES.fetch_add(annulees.len() as u64, Relaxed);
}

/// Le jeu rend `octets` à partir de `at` : ce que ses listes y faisaient est fini pour lui.
pub(super) fn rendue(at: u64, octets: u64) {
    if !allume() {
        return;
    }
    let place = at..at.saturating_add(octets.max(1));
    let finis = COPY_ACCESS.lock().unwrap_or_else(|e| e.into_inner()).extract_if(place, |_, _| true).count();
    FINIS.fetch_add(finis as u64, Relaxed);
}

pub(super) fn triangles(mise_a_jour: bool, combien: u64) {
    TRIANGLES[usize::from(mise_a_jour)].fetch_add(combien, Relaxed);
}

/// Au journal : par image, ce que le jeu fait faire de ses structures ; et, depuis la ligne d'avant, ce qui n'a pas été
/// fait comme il le demandait.
pub(crate) fn ligne(images: f64) {
    static AVANT: Mutex<Comptes> = Mutex::new([0; C.len()]);
    let c: Comptes = std::array::from_fn(|i| C[i].load(Relaxed));
    let avant = std::mem::replace(&mut *AVANT.lock().unwrap_or_else(|e| e.into_inner()), c);
    // (avec les diagnostics, `super::report` les remet à zéro)
    let c = std::array::from_fn(|i| c[i].checked_sub(avant[i]).unwrap_or(c[i]));
    let triangles = TRIANGLES.each_ref().map(|t| t.swap(0, Relaxed));
    if let Some(mut texte) = texte(&c, triangles, FINIS.swap(0, Relaxed), images) {
        if serrees() {
            let [finis, refaites] = SERREES.each_ref().map(|n| n.swap(0, Relaxed));
            texte += &format!(" ; {finis} droits finis avec leur liste, {refaites} construites avec une mémoire de travail à nous");
        } else if travail_a_nous() {
            texte += &format!(" ; {} construites avec une mémoire de travail à nous", SERREES[1].swap(0, Relaxed));
        }
        let perdues = PERDUES.swap(0, Relaxed);
        if perdues != 0 {
            texte += &format!(" ; {perdues} perdues, la carte n'avait plus de mémoire de travail à nous donner");
        }
        texte.extend(hnh_garde::suite(images));
        tracing::info!("{texte}");
    }
}

/// Rien si le jeu n'a rien demandé.
fn texte(c: &Comptes, triangles: [u64; 2], finis: u64, images: f64) -> Option<String> {
    if c[C_CALL_BUILDS] + c[C_CALL_REHYDRATES] + c[C_CALL_COPIES] == 0 {
        return None;
    }
    let par = |i: usize| c[i] as f64 / images;
    let milliers = |n: u64| n as f64 / images / 1e3;
    let somme = |place: std::ops::Range<usize>| c[place].iter().sum::<u64>();
    Some(format!(
        "structures du lancer de rayons (HNH), par image : {:.1} appels ; {:.1} construites ({:.1} milliers de triangles), {:.1} mises \
         à jour ({:.1}), {:.1} du haut, {:.2} reprises du disque, {:.2} copiées dont {:.2} compactées, {:.2} rendues ; en tout : {finis} \
         places rendues encore retenues par une liste finie, {} constructions écartées par une copie, {} copies sans source, {} \
         pas compactées faute de taille, {} mises à jour sans structure, {} sans place, {} sans mémoire de travail, {} refusées",
        par(C_CALL_BUILDS),
        par(C_BUILDS),
        milliers(triangles[0]),
        par(C_UPDATES),
        milliers(triangles[1]),
        par(C_TOPS),
        par(C_REHYDRATES),
        par(C_COPIES),
        par(C_COMPACTED),
        par(C_FREED) + par(C_FREED_OTHER),
        c[C_CLAIMED],
        c[C_COPY_WITHOUT],
        c[C_COMPACT_UNREAD],
        c[C_UPDATE_WITHOUT],
        c[C_LARGER] + c[C_UNPLACED] + c[C_NO_MEMORY],
        somme(C_SCRATCH_NONE..C_SCRATCH_UNALIGNED + 1),
        somme(C_REFUSED..C_PREBUILD_ZERO),
    ))
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;

    use super::super::cpu_overhaul_tests::{accepted, structure, warp_buffer, warp_device};
    use super::super::{AcceptedBuild, CopySource, Header, PublishedInto, Versions, copy_plan, map, map_read, publish_builds};
    use super::*;

    thread_local! {
        pub(super) static TRAVAIL: Cell<Option<bool>> = const { Cell::new(None) };
    }

    /// Pour ce fil, le temps de `quoi` : `LARP_HNH_TRAVAIL_A_NOUS`, allumé ou non.
    pub(in crate::rt) fn avec_notre_travail<R>(allume: bool, quoi: impl FnOnce() -> R) -> R {
        TRAVAIL.set(Some(allume));
        let r = quoi();
        TRAVAIL.set(None);
        r
    }

    fn droits() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<u64, super::super::CopyAccess>> {
        COPY_ACCESS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Une structure que la liste `liste` a construite et envoyée.
    fn envoyee(liste: u64) -> Versions<usize> {
        let mut v = Versions::<usize>::new();
        let g = v.record_on(4096, false, liste);
        v.submit(&g, false).unwrap();
        v
    }

    /// Le jeu compacte `at`, la carte finit, il rend `at` et y construit autre chose, avant que la liste de la copie
    /// soit remise à zéro.
    #[test]
    fn la_place_rendue_apres_une_copie_se_reconstruit() {
        let (at, ailleurs) = (0x7A5E_1000_0000, 0x7A5E_1000_1000);
        let (mut copie, mut suivante) = (ListAccess::new(0x7A5E_1002), ListAccess::new(0x7A5E_1003));
        assert!(copie.copy(at, &envoyee(0x7A5E_1001), ailleurs));
        // Tant que le jeu garde la place, la copie la retient.
        assert!(!suivante.write(&mut droits(), at));
        rendue(at, 1);
        assert!(suivante.write(&mut droits(), at));
        // La liste de la copie finit après : ce n'est plus son droit qui est là.
        drop(copie);
        {
            let droits = droits();
            assert_eq!((droits[&at].writers.as_slice(), droits[&at].readers), ([0x7A5E_1003].as_slice(), 0));
            assert!(!droits.contains_key(&ailleurs));
        }
        drop(suivante);
        assert!(!droits().contains_key(&at));
    }

    /// Deux structures l'une après l'autre à la même place : chaque liste ne rend que le droit qu'elle avait pris.
    #[test]
    fn chaque_droit_ne_finit_que_le_sien() {
        let (at, un, deux) = (0x7A5E_2000_0000, 0x7A5E_2000_1000, 0x7A5E_2000_2000);
        let liste = 0x7A5E_2001;
        // La même liste y construit, le jeu rend la place, elle y reconstruit.
        let (mut premiere, mut seconde) = (ListAccess::new(liste), ListAccess::new(liste));
        assert!(premiere.write(&mut droits(), at));
        rendue(at, 1);
        assert!(seconde.write(&mut droits(), at));
        drop(premiere);
        assert_eq!(droits()[&at].writers.as_slice(), [liste]);
        // Une copie de la première, encore là quand on copie la seconde.
        drop(seconde);
        let (mut avant, mut apres) = (ListAccess::new(0x7A5E_2002), ListAccess::new(0x7A5E_2003));
        assert!(avant.copy(at, &envoyee(liste), un));
        rendue(at, 1);
        assert!(apres.copy(at, &envoyee(liste), deux));
        drop(avant);
        assert_eq!(droits()[&at].readers, 1, "la copie de la seconde la retient encore");
        assert!(!ListAccess::new(0x7A5E_2004).write(&mut droits(), at));
        drop(apres);
        assert!([at, un, deux].iter().all(|at| !droits().contains_key(at)));
    }

    /// Un bloc rendu finit les droits de tout ce qui y est, et d'elles seules.
    #[test]
    fn un_bloc_rendu_finit_les_droits_qui_y_sont() {
        let (bloc, octets) = (0x7A5E_3000_0000u64, 0x1000);
        let places = [bloc - 256, bloc, bloc + octets - 256, bloc + octets];
        let mut liste = ListAccess::new(0x7A5E_3001);
        assert!(places.iter().all(|&at| liste.write(&mut droits(), at)));
        rendue(bloc, octets);
        assert_eq!(places.map(|at| droits().contains_key(&at)), [true, false, false, true]);
        // Un droit fini se rend sans rien chercher.
        liste.release(bloc);
        drop(liste);
        assert!(places.iter().all(|at| !droits().contains_key(at)));
    }

    /// La copie d'une structure construite à une place rendue voit cette structure seule, pas les listes d'avant.
    #[test]
    fn une_ancienne_liste_ne_gene_pas_la_copie_de_la_suivante() {
        let at = 0x7A5E_4000_0000;
        let mut ancienne = ListAccess::new(0x7A5E_4001);
        assert!(ancienne.write(&mut droits(), at));
        rendue(at, 1);
        let liste = 0x7A5E_4002;
        let mut nouvelle = ListAccess::new(liste);
        assert!(nouvelle.write(&mut droits(), at));
        assert_eq!(droits().get_mut(&at).unwrap().read(&envoyee(liste), 0x7A5E_4003), Some(CopySource::Pinned));
        droits().get_mut(&at).unwrap().readers -= 1;
        drop((ancienne, nouvelle));
        assert!(!droits().contains_key(&at));
    }

    /// La carte a fini la liste qui a construit `at`, le jeu lit la taille serrée et compacte avant la remise à zéro.
    #[test]
    fn une_structure_se_compacte_des_que_la_carte_a_fini_sa_liste() {
        let (at, liste) = (0x7A5E_5000_0000, 0x7A5E_5001);
        let mut construction = ListAccess::new(liste);
        assert!(construction.write(&mut droits(), at));
        let versions = envoyee(liste);
        let serree = || copy_plan(&versions, droits().get(&at), 4096, true, false, |_| Some(2048)).compact;
        assert_eq!(serree(), None, "la taille peut encore changer");
        assert_eq!(finir(&mut droits(), 0x7A5E_5002), 0, "une autre liste");
        assert_eq!(serree(), None);
        assert_eq!(finir(&mut droits(), liste), 1);
        assert_eq!(serree(), Some(2048));
        // La copie retient sa source, et la remise à zéro de la première liste n'y change rien.
        let ailleurs = 0x7A5E_5000_1000;
        let mut copie = ListAccess::new(0x7A5E_5003);
        assert!(copie.copy(at, &versions, ailleurs));
        drop(construction);
        assert_eq!(droits()[&at].readers, 1);
        // Finie elle aussi, elle ne retient plus sa destination ; sa source, si, jusqu'à sa remise à zéro.
        assert_eq!(finir(&mut droits(), 0x7A5E_5003), 1);
        assert!(!droits().contains_key(&ailleurs));
        assert!(!ListAccess::new(0x7A5E_5004).write(&mut droits(), at));
        drop(copie);
        assert!(!droits().contains_key(&at));
    }

    /// Deux listes ont mis à jour la structure, la première est finie : une troisième copie ce que laisse la seconde.
    #[test]
    fn une_liste_finie_ne_cache_pas_la_suivante() {
        let (at, une, deux) = (0x7A5E_6000_0000, 0x7A5E_6001, 0x7A5E_6002);
        let (mut premiere, mut seconde) = (ListAccess::new(une), ListAccess::new(deux));
        assert!(premiere.write(&mut droits(), at));
        assert!(seconde.write(&mut droits(), at));
        let versions = envoyee(deux);
        assert_eq!(droits().get_mut(&at).unwrap().read(&versions, 0x7A5E_6003), None);
        assert_eq!(finir(&mut droits(), une), 1);
        assert_eq!(droits().get_mut(&at).unwrap().read(&versions, 0x7A5E_6003), Some(CopySource::Pinned));
        droits().get_mut(&at).unwrap().readers -= 1;
        // Chaque liste remise à zéro ne rend que ce qu'elle a encore.
        drop(premiere);
        assert_eq!(droits()[&at].writers.as_slice(), [deux]);
        drop(seconde);
        assert!(!droits().contains_key(&at));
    }

    /// La carte refuse notre mémoire de travail : se perdent les constructions que le jeu n'a pas servies, et elles seules.
    #[test]
    fn notre_memoire_refusee_ne_perd_que_ce_que_le_jeu_n_a_pas_servi() {
        let Some(tampon) = warp_device().and_then(|carte| warp_buffer(&carte)) else {
            eprintln!("pas de carte logicielle : essai sauté");
            return;
        };
        let ou = |i: u64| 0x7A5E_7000_0000 + i * 0x1000;
        let (liste, avant) = (0x7A5E_7001, 0x7A5E_7002);
        // L'adresse, la mémoire de travail du jeu, son repli : servie ; un repli ; rien, à la place d'une structure déjà là ;
        // rien, neuve ; un repli trop court ; servie, puis la même adresse sans rien.
        let ordre = [
            (0, Some(0x9000), None),
            (1, None, Some((0x1000, 256))),
            (2, None, None),
            (3, None, None),
            (4, None, Some((0x2000, 255))),
            (5, Some(0x9100), None),
            (5, None, None),
        ];
        let a_faire = |&(i, _, repli): &(u64, Option<u64>, Option<(u64, u64)>)| {
            let mut job = Job::new(ou(i), &Header { top: false, flags: 0, count: 0, descs: 0 });
            job.repli = repli;
            job
        };
        let jobs: Vec<Job> = ordre.iter().map(a_faire).collect();
        let debout = {
            let mut m = map();
            let v = m.get_or_insert_with(BTreeMap::new).entry(ou(2)).or_insert_with(Versions::new);
            let g = v.record_on(structure(&tampon, ou(2), false), false, avant);
            v.submit(&g, false).unwrap();
            g.build
        };
        let mut pris = ListAccess::new(liste);
        assert!(jobs.iter().all(|j| pris.write(&mut droits(), j.dest)));
        let (mut positions, mut travail, mut memoire, mut tampons) = (Vec::new(), 0, Vec::new(), Vec::new());
        let (mut tailles, mut publiees, mut descriptions) = (0, Recordings::default(), Vec::new());
        #[cfg(feature = "diagnostics")]
        let mut notes = Vec::new();
        let mut vers = PublishedInto {
            list: liste,
            writes: &mut positions,
            scratch_len: &mut travail,
            build_memory: &mut memoire,
            build_resources: &mut tampons,
            slots: &mut tailles,
            recording: &mut publiees,
            descs: &mut descriptions,
            #[cfg(feature = "diagnostics")]
            published: &mut notes,
        };
        for (k, (&(_, title_scratch, _), job)) in ordre.iter().zip(&jobs).enumerate() {
            let precedente = map_read().as_ref().unwrap().get(&job.dest).map(|v| v.build);
            let mut lot = vec![AcceptedBuild { title_scratch, ..accepted(k, job.dest, precedente, &tampon) }];
            publish_builds(&mut lot, &mut vers, &mut pris);
        }
        assert_eq!(memoire.iter().map(|m| m.0.is_ok()).collect::<Vec<_>>(), [true, false, false, false, false, true, false]);
        // (une place de positions fausse, jamais rendue)
        let place = Arc::new(Range { at: 0, len: 0, triangles: 0, array: false, span: None });
        std::mem::forget(place.clone());
        positions.extend((0..jobs.len()).map(|k| (k, place.clone())));

        sans_la_notre(&jobs, &mut descriptions, &mut memoire, &mut positions, &mut publiees, &mut pris);
        assert_eq!(descriptions.iter().map(|d| d.1).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(memoire, [(Ok(0x9000), 256, 256), (Ok(0x1000), 256, 256)]);
        assert_eq!(positions.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(publiees.writes.iter().map(|e| e.0).collect::<Vec<_>>(), [ou(0), ou(1)]);
        let de_qui = |i: u64| map_read().as_ref().unwrap().get(&ou(i)).map(|v| v.list);
        assert_eq!([0, 1, 2, 3, 4, 5].map(de_qui), [Some(liste), Some(liste), Some(avant), None, None, None]);
        assert_eq!(map_read().as_ref().unwrap()[&ou(2)].build, debout, "celle d'avant l'ordre");
        assert_eq!([0, 1, 2, 3, 4, 5].map(|i| droits().contains_key(&ou(i))), [true, true, false, false, false, false]);

        // La liste n'est pas envoyée : rien de l'ordre ne reste.
        drop((publiees, pris));
        assert_eq!([0, 1, 2].map(de_qui), [None, None, Some(avant)]);
        assert_eq!([0, 1].map(|i| droits().contains_key(&ou(i))), [false, false]);
        let reste = map().as_mut().unwrap().remove(&ou(2));
        drop(reste);
    }

    #[test]
    fn la_ligne_dit_ce_qui_n_a_pas_ete_fait() {
        let mut c = [0; C.len()];
        assert_eq!(texte(&c, [0; 2], 3, 10.0), None);
        for (i, n) in [
            (C_CALL_BUILDS, 200),
            (C_BUILDS, 50),
            (C_UPDATES, 3000),
            (C_TOPS, 40),
            (C_COPIES, 5),
            (C_COMPACTED, 4),
            (C_FREED, 20),
            (C_CLAIMED, 7),
            (C_COPY_WITHOUT, 8),
            (C_COMPACT_UNREAD, 1),
            (C_SCRATCH_NONE, 2),
            (C_SCRATCH_UNALIGNED, 3),
            (C_REFUSED, 1),
            (C_PREBUILD_ZERO - 1, 5),
            (C_PREBUILD_ZERO, 100),
        ] {
            c[i] = n;
        }
        assert_eq!(
            texte(&c, [20_000, 900_000], 11, 10.0).unwrap(),
            "structures du lancer de rayons (HNH), par image : 20.0 appels ; 5.0 construites (2.0 milliers de triangles), 300.0 mises à \
             jour (90.0), 4.0 du haut, 0.00 reprises du disque, 0.50 copiées dont 0.40 compactées, 2.00 rendues ; en tout : 11 places \
             rendues encore retenues par une liste finie, 7 constructions écartées par une copie, 8 copies sans source, 1 pas compactées \
             faute de taille, 0 mises à jour sans structure, 0 sans place, 5 sans mémoire de travail, 6 refusées"
        );
    }
}
