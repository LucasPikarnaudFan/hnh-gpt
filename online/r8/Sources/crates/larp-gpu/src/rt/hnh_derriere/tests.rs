use std::sync::mpsc;

use super::super::hnh_banc_table::{appareil, tampon};
use super::super::*;
use super::*;

const LONGTEMPS: Duration = Duration::from_secs(20);

/// Un lot qui n'a que des adresses.
pub(crate) fn lot(adresses: &[u64]) -> Lot {
    let entete = Header { top: false, flags: 0, count: 0, descs: 0 };
    let job = |&dest: &u64| Job::new(dest, &entete);
    let reste = |dest| Reste { job: job(dest), lues: Vec::new(), instances: 0, travail: 0, la_notre: false, mise_a_jour: false };
    Lot::neuf(adresses.iter().map(reste).collect(), Vec::new())
}

/// [`lot`] qui dit quand un fil le fait, et pour quelle liste.
pub(crate) fn lot_qui_dit(adresses: &[u64], dire: impl FnOnce(usize) + Send + 'static) -> Lot {
    let mut lot = lot(adresses);
    lot.temoin = Some(Box::new(dire));
    lot
}

/// Le même, comme s'il avait une structure du haut.
pub(crate) fn du_haut(mut lot: Lot) -> Lot {
    lot.haut = true;
    lot
}

pub(crate) fn est_en_route(at: u64) -> bool {
    en_route().contains_key(&at)
}

/// Structures encore en route.
pub(crate) fn combien_en_route() -> usize {
    en_route().len()
}

pub(crate) fn vider_les_comptes() {
    COMPTES.iter().for_each(|c| c.store(0, Relaxed));
}

/// La ligne du journal, depuis [`vider_les_comptes`].
pub(crate) fn dire(images: f64) -> Option<String> {
    texte(COMPTES.each_ref().map(|c| c.load(Relaxed)), images)
}

/// Ce que la couche refuse ou ne trouve pas.
const REFUS: [(&str, usize); 16] = [
    ("mise à jour sans structure", C_UPDATE_WITHOUT),
    ("copie sans source", C_COPY_WITHOUT),
    ("écartée par une copie", C_CLAIMED),
    ("pas de mémoire", C_NO_MEMORY),
    ("pas de liste", C_NO_LIST),
    ("compactage non prévu", C_COMPACT_UNFLAGGED),
    ("taille non prévue", C_POST_UNFLAGGED),
    ("taille sans copie", C_POST_NO_COPY),
    ("taille sans tampon", C_POST_NO_BUFFER),
    ("plus grande que sa plage", C_LARGER),
    ("sans place", C_UNPLACED),
    ("rendue, inconnue", C_FREED_NEITHER),
    ("sans mémoire de travail", C_SCRATCH_NONE),
    ("mémoire de travail pas à la carte", C_SCRATCH_NOT_OWNED),
    ("mémoire de travail trop courte", C_SCRATCH_SHORT),
    ("mémoire de travail mal placée", C_SCRATCH_UNALIGNED),
];

/// Tout ce que la couche a refusé ou n'a pas trouvé jusqu'ici.
pub(crate) fn refus() -> Vec<u64> {
    REFUS.into_iter().map(|r| r.1).chain(C_REFUSED..C.len()).map(|i| C[i].load(Relaxed)).collect()
}

/// Copies laissées entières : la liste qui avait construit la source n'était pas encore remise à zéro. Ce n'est pas un
/// refus, la structure est là.
pub(crate) fn entieres() -> u64 {
    C[C_COMPACT_UNREAD].load(Relaxed)
}

/// Ce qui s'est ajouté de `avant` à `apres` ([`refus`]).
pub(crate) fn refus_dits(avant: &[u64], apres: &[u64]) -> String {
    let nom = |i: usize| REFUS.get(i).map_or_else(|| format!("refus {}", i - REFUS.len()), |r| r.0.to_owned());
    let dits: Vec<String> =
        avant.iter().zip(apres).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("{} {}", nom(i), b - a)).collect();
    if dits.is_empty() { "aucun".to_owned() } else { dits.join(", ") }
}

/// Recopies du jeu qui ont trouvé leur taille pendant son appel, depuis [`vider_les_comptes`].
pub(crate) fn recopies() -> u64 {
    COMPTES[RECOPIES].load(Relaxed)
}

pub(crate) fn sans_attendre() -> u64 {
    COMPTES[SANS_ATTENDRE].load(Relaxed)
}

/// Une liste d'essai : garde un lot, et le finit à l'attente qu'on veut.
struct Chemin {
    lot: Mutex<Option<Lot>>,
    /// Attentes qui passent encore sans rien finir.
    avant: AtomicUsize,
    attentes: AtomicUsize,
}

impl Chemin {
    /// Avec un lot des structures `adresses`, en route par lui.
    fn neuf(adresses: &[u64], avant: usize) -> Arc<Self> {
        let chemin = Arc::new(Self { lot: Mutex::new(None), avant: AtomicUsize::new(avant), attentes: AtomicUsize::new(0) });
        let mut lot = lot(adresses);
        lot.inscrire(&(chemin.clone() as Arc<dyn EnRoute>));
        *chemin.lot.lock().unwrap() = Some(lot);
        chemin
    }

    fn attentes(&self) -> usize {
        self.attentes.load(Relaxed)
    }

    fn finir(&self) {
        drop(self.lot.lock().unwrap().take());
    }
}

impl EnRoute for Chemin {
    fn attendre(&self) {
        self.attentes.fetch_add(1, Relaxed);
        if self.avant.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1)).is_err() {
            self.finir();
        }
    }
}

/// Sans tampon à décoder, les structures refusées rendent leur réservation : la liste ne les écrira jamais, une autre peut
/// les copier. Les autres gardent la leur.
#[test]
fn une_structure_refusee_rend_sa_reservation() {
    let [a, b, c] = [1, 2, 3].map(|i| 0x7D1B_0000_0000u64 + i * 0x1000);
    let job = |at, drapeaux, decode: bool| {
        let mut job = Job::new(at, &Header { top: false, flags: drapeaux, count: 0, descs: 0 });
        job.positions.extend(decode.then_some((0, (0, 0), 3, 8)));
        job
    };
    let mut jobs = vec![job(a, PERFORM_UPDATE, true), job(b, PERFORM_UPDATE, false), job(c, 0, true), job(b, 0, true)];
    let mut droits = ListAccess::new(0x7D1B_0001);
    let ecrivent = |at| COPY_ACCESS.lock().unwrap().get(&at).map_or(0, |c| c.writers.len());
    {
        let mut tous = COPY_ACCESS.lock().unwrap();
        assert!(jobs.iter().all(|j| droits.write(&mut tous, j.dest)));
    }
    assert_eq!([a, b, c].map(ecrivent), [1, 2, 1]);
    without_decoded(&mut jobs, &mut droits);
    assert_eq!(jobs.iter().map(|j| j.dest).collect::<Vec<_>>(), [b]);
    assert_eq!([a, b, c].map(ecrivent), [0, 1, 0]);
    drop(droits);
    assert_eq!(ecrivent(b), 0);
}

/// Toucher à une structure en route attend le lot qui la fait, et lui seul ; ensuite plus rien n'attend.
#[test]
fn une_structure_en_route_se_fait_attendre() {
    let [a, b, c, ailleurs] = [0x7D01_0000_1000u64, 0x7D01_0000_2000, 0x7D01_0000_3000, 0x7D01_0000_4000];
    let (chemin, autre) = (Chemin::neuf(&[a, b], 0), Chemin::neuf(&[c], 0));
    attendre([ailleurs]);
    assert_eq!((chemin.attentes(), autre.attentes()), (0, 0));
    attendre([ailleurs, b, a]);
    assert_eq!((chemin.attentes(), autre.attentes()), (1, 0), "un lot s'attend une fois, pas le voisin");
    assert!(!est_en_route(a) && !est_en_route(b) && est_en_route(c));
    attendre([a, b]);
    assert_eq!(chemin.attentes(), 1);
    autre.finir();
    assert!(!est_en_route(c));
    attendre([c]);
    assert_eq!(autre.attentes(), 0);
}

/// Un lot inscrit n'est pas encore dans la liste : qui l'attend ne passe pas pour autant.
#[test]
fn un_lot_pas_encore_remis_s_attend_quand_meme() {
    let a = 0x7D02_0000_1000u64;
    let chemin = Chemin::neuf(&[a], usize::MAX);
    std::thread::scope(|s| {
        let (dire, entendre) = mpsc::channel();
        s.spawn(move || {
            attendre([a]);
            dire.send(est_en_route(a)).unwrap();
        });
        assert!(entendre.recv_timeout(Duration::from_millis(30)).is_err(), "n'a pas attendu");
        chemin.finir();
        assert!(!entendre.recv_timeout(LONGTEMPS).expect("attend sans fin"));
    });
    assert!(chemin.attentes() > 1);
}

/// Deux lots pour la même adresse : la fin du premier ne fait pas passer pour finie la structure du second.
#[test]
fn la_fin_d_un_lot_ne_touche_que_ses_structures() {
    let [a, b] = [0x7D03_0000_1000u64, 0x7D03_0000_2000];
    let (premier, second) = (Chemin::neuf(&[a, b], 0), Chemin::neuf(&[a], 0));
    premier.finir();
    assert!(est_en_route(a) && !est_en_route(b));
    attendre([a]);
    assert_eq!((premier.attentes(), second.attentes()), (0, 1));
    assert!(!est_en_route(a));
}

/// Rendre un bloc attend toutes les structures qui y sont, et pas celles d'à côté.
#[test]
fn rendre_un_bloc_attend_ce_qui_y_est() {
    let (bloc, len) = (0x7D04_0010_0000u64, 0x10_0000u64);
    let resource = tampon(&appareil());
    blocks().by_gpu.insert(bloc, Block { resource, sparse: None, len, width: len, arena: false });
    let [debut, fin] = [bloc, bloc + len - 256].map(|at| Chemin::neuf(&[at], 0));
    let [avant, apres] = [bloc - 256, bloc + len].map(|at| Chemin::neuf(&[at], 0));
    // La réserve du jeu a l'adresse de la première structure qu'elle donne : celle-là rendue, elle seule est attendue.
    attendre_liberation(bloc, true);
    assert_eq!([&debut, &fin, &avant, &apres].map(|c| c.attentes()), [1, 0, 0, 0]);
    let debut = Chemin::neuf(&[bloc], 0);
    attendre_liberation(bloc, false);
    assert_eq!([&debut, &fin, &avant, &apres].map(|c| c.attentes()), [1, 1, 0, 0]);
    // Une adresse qui n'est pas celle d'un bloc : elle seule.
    let seule = Chemin::neuf(&[bloc + 512], 0);
    attendre_liberation(bloc + 256, false);
    assert_eq!(seule.attentes(), 0);
    attendre_liberation(bloc + 512, false);
    assert_eq!(seule.attentes(), 1);
    drop(blocks().by_gpu.remove(&bloc));
    [avant, apres].iter().for_each(|c| c.finir());
}

/// Une description de construction du jeu (80 octets).
fn description(dest: u64, entete: [u32; 4], descs: u64, travail: u64, demandes: u32) -> [u64; 10] {
    let deux = |a: u32, b: u32| u64::from(a) | u64::from(b) << 32;
    [dest, deux(entete[0], entete[1]), deux(entete[2], entete[3]), descs, 0, travail, u64::from(demandes), 0, 0, 0]
}

const HAUTE: u32 = 0;
const BASSE: u32 = 1;

fn lues(descriptions: &[[u64; 10]]) -> Result<Vec<(u64, bool, u32, u64, bool)>, usize> {
    demandes(descriptions.len() as u64, descriptions.as_ptr() as u64)
        .map(|v| v.iter().map(|d| (d.dest, d.entete.top, d.entete.count, d.travail, d.tableau.is_some())).collect())
}

/// Un appel passe derrière en entier ou pas du tout, et ce qui ne peut pas attendre l'en empêche.
#[test]
fn un_appel_passe_derriere_en_entier_ou_pas_du_tout() {
    let [a, b] = [0x7D05_0000_1000u64, 0x7D05_0000_2000];
    let une = description(a, [BASSE, 2, 3, 0], 0x1234, 0x5600, 0);
    assert_eq!(lues(&[une]), Ok(vec![(a, false, 3, 0x5600, false)]));
    // Une adresse nulle se saute, comme sur place.
    assert_eq!(lues(&[description(0, [BASSE, 0, 1, 7], 0, 0, 9), une]).unwrap().len(), 1);
    assert_eq!(lues(&[une, description(b, [BASSE, 2, 3, 0], 0x1234, 0x5700, 1)]), Err(TAILLE));
    // (une disposition autre qu'un tableau)
    assert_eq!(lues(&[une, description(b, [BASSE, 2, 3, 1], 0x1234, 0x5700, 0)]), Err(ILLISIBLE));
    assert_eq!(demandes(1, 0x10).map(|v| v.len()), Ok(0), "une description illisible n'a pas d'adresse");
    assert_eq!(lues(&[une, description(b, [HAUTE, 2, 3, 0], 0x1234, 0x5700, 0)]), Err(HAUT));
}

/// Une structure du haut ne passe derrière que si une autre liste la lierait déjà telle qu'elle sera.
#[test]
fn une_structure_du_haut_garde_son_tableau() {
    let dest = 0x7D06_0000_1000u64;
    let resource = tampon(&appareil());
    let plage = |at: u64, len: u64| Arc::new(Range { at, len, triangles: 0, array: true, span: None });
    let standing = |top: bool, gpu: u64, range: &Arc<Range>| {
        let structure = Structure {
            resource: resource.clone(),
            gpu,
            size: 256,
            lease: None,
            span: None,
            top,
            updatable: true,
            build_flags: 0,
            geom_sig: 0,
            holds: None,
            range: Some(range.clone()),
            ranges: None,
            compactable: false,
            compacted: None,
            refitted: false,
            serree: false,
            updated: None,
        };
        let mut garde = map();
        let v = garde.get_or_insert_with(BTreeMap::new).entry(dest).or_insert_with(Versions::new);
        let g = v.record_on(structure, true, 0x7D06_0001);
        v.submit(&g, false).unwrap();
    };
    let (sien, autre) = (plage(1 << 40, 400), plage(1 << 41, 400));
    let pret = |count: u32| tableau_pret(dest, count).map(|r| r.at);
    arrays().insert(dest, sien.clone());
    assert_eq!(pret(1), None, "jamais construite");
    standing(true, dest, &sien);
    assert_eq!((pret(100), pret(0)), (Some(sien.at), Some(sien.at)));
    assert_eq!(pret(101), None, "tableau trop court");
    let entete = [HAUTE, 2, 100, 0];
    assert_eq!(lues(&[description(dest, entete, 0x1234, 0x5700, 0)]), Ok(vec![(dest, true, 100, 0x5700, true)]));
    standing(true, dest, &autre);
    assert_eq!(pret(100), None, "une liste lierait un autre tableau");
    standing(true, dest + 256, &sien);
    assert_eq!(pret(100), None, "elle n'est pas à son nom");
    standing(false, dest, &sien);
    assert_eq!(pret(100), None, "une structure du bas");
    standing(true, dest, &sien);
    assert_eq!(pret(100), Some(sien.at));
    arrays().remove(&dest);
    assert_eq!(pret(100), None, "tableau rendu");
    let parties = map().as_mut().and_then(|m| m.remove(&dest));
    drop(parties);
}

/// Les adresses de remplacement ne changent ni la signature d'une structure, ni ce que la carte lira.
#[test]
fn une_adresse_de_remplacement_ne_se_voit_pas() {
    // Type, drapeaux, transformation, formats, nombres, indices, sommets, pas.
    let geometrie = |transformation: u64, indices: (u32, u32, u64), sommets: (u32, u32, u64), pas: u64| -> [u64; 7] {
        let deux = |a: u32, b: u32| u64::from(a) | u64::from(b) << 32;
        [deux(0, 1), transformation, deux(indices.0, sommets.0), deux(indices.1, sommets.1), indices.2, sommets.2, pas]
    };
    let matrice = [0x3F80_0000u32; 12];
    let toutes = [
        geometrie(0, (0, 0, 0), (6, 30, 0x9000), 12),
        geometrie(matrice.as_ptr() as u64, (57, 30, 0x8000), (6, 30, 0x9000), 12),
        geometrie(0, (42, 30, 0x8000), (10, 30, 0x9000), 8),
        geometrie(matrice.as_ptr() as u64, (53, 31, 0x8000), (16, 30, 0x9020), 8 | 0x8000),
    ];
    for g in &toutes {
        let g = g.as_ptr() as u64;
        let deux = [0x1000u64, 0x7D07_0000_0000].map(|ou| read_geometry(g, ou).ok().expect("lisible"));
        let [une, autre] = deux.each_ref().map(|l| geom_signature(false, 1, &[l.described.desc]));
        assert_eq!(une, autre);
        // SAFETY: `describe` ne fait que des triangles.
        let presentes = |l: &ReadGeometry| unsafe {
            let t = l.described.desc.Anonymous.Triangles;
            [t.Transform3x4 != 0, t.IndexBuffer != 0, t.VertexBuffer.StartAddress != 0]
        };
        let (transform, lue) = (deux[0].described.transform, &deux[0]);
        assert_eq!(presentes(lue), [transform != 0, lue.described.index_format != 0, true]);
        assert_eq!(lue.transform.map(|t| t.1), (transform != 0).then_some(matrice));
    }
    // Sans sommets ni indices, rien à trouver : plus une adresse de remplacement ne reste.
    let vide = geometrie(matrice.as_ptr() as u64, (0, 0, 0), (6, 0, 0), 12);
    let lue = read_geometry(vide.as_ptr() as u64, 0x7D07_0000_0000).ok().expect("lisible");
    let (desc, ..) = geometry(&lue, &mut Vec::new()).ok().expect("rien à trouver");
    // SAFETY: comme au-dessus.
    let t = unsafe { desc.Anonymous.Triangles };
    assert_eq!((t.Transform3x4, t.IndexBuffer, t.VertexBuffer.StartAddress), (0, 0, 0));
}

/// Une image sans lot n'a pas de ligne, un appel refusé en a une.
#[test]
fn la_ligne_du_journal() {
    let mut c = [0; COMPTES.len()];
    c[ICI] = 40;
    c[ICI_NS] = 5_400_000;
    assert_eq!(texte(c, 2.0), None, "essai coupé");
    c[TAILLE] = 3;
    assert!(texte(c, 2.0).unwrap().contains("taille demandée 3"));
    c[LOTS] = 40;
    c[LOTS_NS] = 1_400_000;
    c[STRUCTURES] = 640;
    c[HAUTS] = 2;
    c[FAITS] = 38;
    c[FAITS_NS] = 5_700_000;
    c[FAITS_MAX] = 900_000;
    c[ORDRES] = 9;
    c[ORDRE_MAX] = 96;
    c[AIDES] = 30;
    c[AIDES_NS] = 1_100_000;
    c[ATTENDU_NS] = 42_000;
    c[JETES] = 2;
    assert!(texte(c, 2.0).unwrap().ends_with("lots jetés 2"), "rien de plus sans le réglage des tailles");
    c[PROMISES] = 6;
    c[RECOPIES] = 5;
    c[DEVANT] = 4;
    let dite = texte(c, 2.0).unwrap();
    for attendu in [
        "20.0 appels, 320 structures (1.0 du haut)",
        "sur le fil du jeu 0.700 ms (35 µs l'appel)",
        "sur ceux de leurs listes 2.850 ms en 4.5 ordres (le plus gros 96 structures, le plus long passage 0.90 ms)",
        "par les fils d'aide 15.0 appels préparés en 0.550 ms, attendus 0.021 ms ; appels entiers",
        "appels entiers sur le fil du jeu 20.0, 2.700 ms (135 µs)",
        "lots jetés 2 ; tailles compactées promises pendant l'appel 6, recopiées 5, appels réunis aux précédents 4",
    ] {
        assert!(dite.contains(attendu), "« {attendu} » manque : {dite}");
    }
}
