//! HNH 1.16.1, 31 déc. 2026 : à l'arrivée dans un lieu, attendre les programmes du monde plutôt que montrer du noir.
//!
//! Un dessin du monde dont le programme de la carte n'est pas prêt est sauté ([`Pending::is_async_geometry`]). Sa passe de
//! profondeur et son ombre, elles, sont attendues : l'objet cache ce qui est derrière lui et n'écrit aucune couleur. Un seul
//! manque ne se voit pas ; un ami arrivé avec 768 programmes à fabriquer a vu les personnages, le sol et les vitres noirs
//! tout le temps de les finir, à quatre fils (« PIPELINES 64 % 492/768 »).
//!
//! `LARP_HNH_ATTENDRE_MONDE=1` : quand [`SEUIL`] programmes du monde au moins manquent à la fois, l'image suivante n'est
//! pas présentée avant qu'ils soient prêts. L'image d'avant reste à l'écran, celle du chargement le plus souvent, et des
//! fils de renfort les fabriquent avec ceux du jeu. Une attente dure au plus [`UNE_FOIS`], toutes ensemble [`PARTIE`] : passé
//! cela, tout redevient comme avant. En jeu normal rien ne change : sur le PC de l'hôte, il en manque trois au plus.
//!
//! [`bilan`] écrit les comptes que le launcher recopie dans le bilan de la partie, avec ou sans l'interrupteur.

use super::*;

/// Autant de programmes du monde qui manquent à la fois : un lieu entier, pas un objet.
const SEUIL: usize = 24;
/// Une attente, au plus. Entre deux, une image part : le pourcentage du bandeau avance, et les autres joueurs voient encore
/// bouger celui qui attend. Une image tenue plus longtemps passerait pour un jeu bloqué.
const UNE_FOIS: Duration = Duration::from_secs(4);
/// Toutes les attentes d'une partie, au plus.
const PARTIE: Duration = Duration::from_secs(90);
/// Trois fils de renfort pour quatre cœurs logiques, et pas plus que cela : au-delà, le pilote se gêne lui-même.
const RENFORTS_MAX: usize = 12;

/// Les programmes du monde sautés depuis le dernier passage, par adresse : le même objet redemande le sien à chaque image.
static MANQUANTS: Mutex<Option<HashMap<usize, Arc<Pending>>>> = Mutex::new(None);
/// Combien sont dans la table, lu sans verrou à chaque image.
static NOMBRE: AtomicUsize = AtomicUsize::new(0);
/// Différents programmes du monde qui ont manqué depuis le lancement.
static ONT_MANQUE: AtomicU64 = AtomicU64::new(0);
/// Attentes faites, et leurs millisecondes.
static ATTENTES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn demande() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LARP_HNH_ATTENDRE_MONDE").is_some_and(|v| v == "1"))
}

/// Un dessin du monde vient d'être sauté : `p` se fabrique encore.
#[cold]
pub(super) fn manque(p: &Arc<Pending>) {
    let mut table = MANQUANTS.lock().unwrap_or_else(|e| e.into_inner());
    let table = table.get_or_insert_default();
    if table.insert(Arc::as_ptr(p) as usize, Arc::clone(p)).is_none() {
        ONT_MANQUE.fetch_add(1, Ordering::Relaxed);
        NOMBRE.store(table.len(), Ordering::Relaxed);
    }
}

/// Ceux qui manquent encore. Les autres quittent la table.
fn restants() -> Vec<Arc<Pending>> {
    let mut table = MANQUANTS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(table) = table.as_mut() else { return Vec::new() };
    table.retain(|_, p| p.made.get().is_none());
    NOMBRE.store(table.len(), Ordering::Relaxed);
    table.values().cloned().collect()
}

/// Le temps qu'une attente peut prendre : rien sous le seuil, ni quand la partie a déjà assez attendu.
fn permis(manquent: usize, deja: Duration) -> Duration {
    if manquent < SEUIL { Duration::ZERO } else { UNE_FOIS.min(PARTIE.saturating_sub(deja)) }
}

/// Avant de présenter une image, sur le fil qui la présente.
#[inline]
pub(crate) fn presente() {
    if NOMBRE.load(Ordering::Relaxed) >= SEUIL {
        arrivee(demande(), make_here);
    }
}

#[cold]
fn arrivee(demande: bool, fabriquer: impl Fn(&Pending) + Sync) {
    let manquent = restants();
    let deja = Duration::from_millis(ATTENTES[1].load(Ordering::Relaxed));
    let au_plus = if demande { permis(manquent.len(), deja) } else { Duration::ZERO };
    if au_plus.is_zero() {
        return;
    }
    let image = crate::frame::current();
    let _dit = crate::stall::doing(crate::stall::Doing::PipelineWait, image);
    // Le chien de garde du jeu est nourri tant que la file n'est pas vide.
    feeder();
    crate::hnh_fond::reveiller();
    let debut = Instant::now();
    let logiques = std::thread::available_parallelism().map_or(4, |n| n.get());
    let fils = (logiques * 3 / 4).clamp(2, RENFORTS_MAX);
    let memoire = avail_memory_headroom();
    let base = effective_compile_slots(fils, memoire.map(|(engagee, vive)| engagee.min(vive)));
    let prets = manquent.iter().filter(|p| pret(p)).count();
    let renforts = hnh_juste::renforts(hnh_juste::demande(), base, fils, memoire, prets, manquent.len());
    tenir(&manquent, debut + au_plus, renforts, fabriquer);
    let ms = debut.elapsed().as_millis() as u64;
    ATTENTES[0].fetch_add(1, Ordering::Relaxed);
    ATTENTES[1].fetch_add(ms, Ordering::Relaxed);
    let restent = manquent.iter().filter(|p| p.made.get().is_none()).count();
    tracing::info!(
        image, manquaient = manquent.len(), restent, renforts, ms, prets, memoire_mb = ?memoire.map(|(e, v)| (e >> 20, v >> 20)),
        "arrivée (HNH, images) : l'image a attendu les programmes du monde (LARP_HNH_ATTENDRE_MONDE)"
    );
}

/// Prêt sur le disque : il n'y a qu'à le relire.
fn pret(p: &Pending) -> bool {
    super::super::manifest::expected(&p.key).is_some_and(|nom| super::super::blobs::on_disk(&nom))
}

/// Les programmes de `manquent`, faits ici par `renforts` fils à côté des ouvriers de la base, jusqu'à `fin`.
fn tenir(manquent: &[Arc<Pending>], fin: Instant, renforts: usize, fabriquer: impl Fn(&Pending) + Sync) {
    let suivant = AtomicUsize::new(0);
    std::thread::scope(|fils| {
        for i in 0..renforts.min(manquent.len()) {
            let (suivant, fabriquer) = (&suivant, &fabriquer);
            let lance = super::super::worker_builder().name(format!("larp-hnh-arrivee-{i}")).spawn_scoped(fils, move || {
                super::super::blobs::waits_for_room();
                while Instant::now() < fin
                    && let Some(p) = manquent.get(suivant.fetch_add(1, Ordering::Relaxed))
                {
                    if p.made.get().is_none() && claim(p) {
                        fabriquer(p);
                    }
                }
            });
            if lance.is_err() {
                break;
            }
        }
        for p in manquent {
            let reste = fin.saturating_duration_since(Instant::now());
            if reste.is_zero() {
                break;
            }
            until_made(p, reste);
        }
    });
}

/// La ligne du bilan : ce qui était connu, ce qui était prêt, ce qui a manqué. Le launcher la relit (`Images1161.cs`).
fn texte(moment: &str, connus: usize, [relus, fabriques]: [u64; 2], [manques, attentes, ms]: [u64; 3], restent: u64) -> String {
    format!(
        "images (HNH) : moment={moment} connus={connus} relus={relus} fabriques={fabriques} manques={manques} \
         attentes={attentes} attentes_ms={ms} restent={restent}"
    )
}

/// Écrit la ligne : `depart` quand le jeu a fini son chargement, `jeu` ensuite, quand un compte a changé.
pub(crate) fn bilan(moment: &'static str) {
    use super::super::blobs::{LOADED, MADE};
    static DERNIER: Mutex<Option<([u64; 3], Instant)>> = Mutex::new(None);
    let comptes = [&ONT_MANQUE, &ATTENTES[0], &ATTENTES[1]].map(|c| c.load(Ordering::Relaxed));
    let restent = waiting();
    {
        let mut dernier = DERNIER.lock().unwrap_or_else(|e| e.into_inner());
        if moment == "jeu"
            && dernier.is_none_or(|(avant, quand)| avant == comptes || quand.elapsed() < Duration::from_secs(20))
        {
            return;
        }
        *dernier = Some((comptes, Instant::now()));
    }
    let faits = [&LOADED, &MADE].map(|c| c.load(Ordering::Relaxed));
    tracing::info!("{}", texte(moment, prior_draws().len() + prior_quads().len(), faits, comptes, restent));
}

#[cfg(test)]
pub(super) mod essais {
    use super::*;

    /// Les essais qui touchent la file, la table et les comptes, chacun son tour.
    static SEUL: Mutex<()> = Mutex::new(());

    fn du_monde(n: usize) -> Vec<Arc<Pending>> {
        (0..n).map(|_| Arc::new(Pending::new(Vec::new(), None))).collect()
    }

    fn sautes(programmes: &[Arc<Pending>]) {
        for p in programmes {
            p.queue_state.store(REQUESTED, Ordering::Relaxed);
            // Deux images de suite : le même programme ne compte qu'une fois.
            manque(p);
            manque(p);
        }
    }

    fn a_neuf() -> std::sync::MutexGuard<'static, ()> {
        let seul = SEUL.lock().unwrap_or_else(|e| e.into_inner());
        *MANQUANTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        NOMBRE.store(0, Ordering::Relaxed);
        ONT_MANQUE.store(0, Ordering::Relaxed);
        ATTENTES.iter().for_each(|c| c.store(0, Ordering::Relaxed));
        seul
    }

    /// Fabriquer : quelques millisecondes, puis la réponse.
    fn lent(p: &Pending) {
        std::thread::sleep(Duration::from_millis(5));
        let _ = p.made.set(None);
        notify_done();
    }

    /// Le défaut de la photo : quarante programmes d'un lieu manquent. Sans l'interrupteur (la 1.16.0), l'image part avec
    /// ces trous ; avec lui, aucune image ne part avant qu'ils soient prêts.
    #[test]
    fn une_arrivee_ne_montre_pas_de_trous() {
        let _seul = a_neuf();
        let lieu = du_monde(40);
        sautes(&lieu);
        assert_eq!(ONT_MANQUE.load(Ordering::Relaxed), 40);
        let trous = || lieu.iter().filter(|p| p.made.get().is_none()).count();
        arrivee(false, lent);
        assert_eq!(trous(), 40, "la 1.16.0 présente l'image et son noir");
        assert_eq!(ATTENTES[0].load(Ordering::Relaxed), 0);
        arrivee(true, lent);
        assert_eq!(trous(), 0);
        assert_eq!(ATTENTES[0].load(Ordering::Relaxed), 1);
        // Tout est prêt : l'image suivante n'attend plus.
        arrivee(true, |_| panic!("rien à refaire"));
        assert_eq!(ATTENTES[0].load(Ordering::Relaxed), 1);
        assert_eq!(NOMBRE.load(Ordering::Relaxed), 0);
    }

    /// En jeu normal, un objet neuf ne doit pas arrêter l'image.
    #[test]
    fn quelques_objets_neufs_n_arretent_rien() {
        let _seul = a_neuf();
        let objets = du_monde(SEUIL - 1);
        sautes(&objets);
        arrivee(true, |_| panic!("sous le seuil"));
        assert_eq!(ATTENTES[0].load(Ordering::Relaxed), 0);
        assert!(NOMBRE.load(Ordering::Relaxed) < SEUIL);
    }

    /// Un programme pris par un ouvrier de la base n'est pas fait deux fois ; s'il ne finit jamais, l'attente finit.
    #[test]
    fn une_attente_finit_toujours() {
        let _seul = a_neuf();
        let lieu = du_monde(SEUIL);
        sautes(&lieu);
        lieu[0].queue_state.store(MAKING, Ordering::Relaxed);
        let faits = AtomicUsize::new(0);
        let debut = Instant::now();
        tenir(&lieu, debut + Duration::from_millis(400), 4, |p| {
            faits.fetch_add(1, Ordering::Relaxed);
            lent(p);
        });
        assert!((Duration::from_millis(390)..Duration::from_secs(5)).contains(&debut.elapsed()));
        assert_eq!(faits.load(Ordering::Relaxed), SEUIL - 1);
        assert_eq!(restants().len(), 1);
    }

    #[test]
    fn les_bornes_d_une_attente_et_d_une_partie() {
        assert_eq!(permis(SEUIL - 1, Duration::ZERO), Duration::ZERO);
        assert_eq!(permis(SEUIL, Duration::ZERO), UNE_FOIS);
        assert_eq!(permis(768, PARTIE - Duration::from_secs(4)), Duration::from_secs(4));
        assert_eq!(permis(768, PARTIE), Duration::ZERO);
        assert_eq!(permis(768, PARTIE * 2), Duration::ZERO);
    }

    /// Le launcher relit cette ligne telle quelle.
    #[test]
    fn la_ligne_du_bilan() {
        assert_eq!(
            texte("depart", 7264, [9073, 12], [40, 1, 2500], 3),
            "images (HNH) : moment=depart connus=7264 relus=9073 fabriques=12 manques=40 attentes=1 attentes_ms=2500 restent=3"
        );
    }
}
