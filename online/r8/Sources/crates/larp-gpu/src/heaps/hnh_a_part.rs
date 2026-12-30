//! HNH, 29 déc. 2026 : les gros morceaux qui restent, chacun dans un tas à lui (`LARP_HNH_TAS_A_PART=1`). Éteint par défaut : tout
//! se passe comme avant. `mesure` : la ligne de la minute seule, rien ne change.
//!
//! **Le défaut.** Un tas ne revient à Windows que vide. Les morceaux de 4 Mio de la géométrie (`crate::pieces`) et ceux des
//! structures reprises du disque (`crate::rt`, `SLAB`) restent des minutes, et ils sont mêlés, dans les tas de 128 Mio de la
//! carte, aux tampons que le lancer de rayons fait et lâche à chaque image : un seul morceau en retient 128 Mio. MESURÉ dans
//! quatre parties du 28 décembre : quand la géométrie et les rayons baissent de 100 Mio, la place vide de nos tas monte de 55 à
//! 85 ; et elle monte avec les heures (475 Mio pendant la première demi-heure, 866 pendant la dernière, quatre heures après).
//!
//! **Ici** un de ces morceaux a un tas de 4 Mio pour lui seul ([`Kind::CardSeule`]) : quand il part, toute sa place peut
//! revenir. Les tas qui restent aux tampons d'une image font 64 Mio, et rien ne les empêche plus de se vider.
//!
//! **Jamais sur le fil qui l'a vidé.** Un tas vidé reste, prêt à resservir ([`attend`]). Une fois par seconde ([`rendre`]) ceux
//! qui sont vides depuis assez longtemps partent en un lot, que le fil de fond détruit ; s'il n'a pas fini le lot d'avant, rien
//! ne part. Un grand tas qu'il faut refaire aussitôt fait attendre les suivants plus longtemps ([`patience`]).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::{FIXED_TILE_HEAP, Heap, ID3D12Device, ID3D12Heap, Kind, PENDING, UPLOAD_LIMIT, pool, retire_heaps_when, take};
use crate::hostmem::Pool;

const M: u64 = 1 << 20;
/// Les tas d'un seul morceau : combien restent vides pour les prochains, depuis combien de temps les autres doivent l'être, et
/// combien partent en une seconde.
const GARDES: usize = 8;
const FROIDS_MS: u64 = 3_000;
const PAR_SECONDE: usize = 16;
/// Les grands tas : un vide de reste, un par seconde, et depuis combien de temps ; le double, jusqu'à [`GRANDS_PLUS_MS`], quand
/// il a fallu en refaire un moins de [`REFAIT_MS`] après.
const GRANDS_MS: u64 = 30_000;
const GRANDS_PLUS_MS: u64 = 480_000;
const REFAIT_MS: u64 = 120_000;
/// La carte a passé sa cible : tous les vides partent, après cette attente.
const PRESSE_MS: u64 = 1_000;
const MINUTE_MS: u64 = 60_000;

/// Depuis la dernière ligne : grands tas faits et rendus par la règle, tas d'un seul morceau faits et rendus.
static COMPTES: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// L'heure du dernier grand tas rendu (0 : il a fallu en refaire un depuis), et ce que le suivant doit attendre.
static RENDU_A: AtomicU64 = AtomicU64::new(0);
static PATIENCE: AtomicU64 = AtomicU64::new(GRANDS_MS);

/// Ce que la variable demande : agir, écrire la ligne de la minute.
fn demande() -> (bool, bool) {
    static DEMANDE: OnceLock<(bool, bool)> = OnceLock::new();
    *DEMANDE.get_or_init(|| lue(std::env::var("LARP_HNH_TAS_A_PART").ok().as_deref()))
}

fn lue(valeur: Option<&str>) -> (bool, bool) {
    match valeur.map(str::trim) {
        Some("1") => (true, true),
        Some("mesure") => (false, true),
        _ => (false, false),
    }
}

pub(super) fn active() -> bool {
    demande().0
}

/// Un morceau de `octets` pour `usage`, demandé à `kind` (`super::take`), et la sorte du tas où il est : un tas à lui, ou un trou
/// des autres si Windows n'en donne plus.
#[track_caller]
pub(super) fn prendre(
    device: &ID3D12Device,
    kind: Kind,
    usage: Pool,
    octets: u64,
) -> Option<(Kind, (ID3D12Heap, usize, u64))> {
    let sorte = if active() { a_part(kind, usage, octets) } else { kind };
    match take(device, sorte, octets) {
        None if sorte != kind => Some((kind, take(device, kind, octets)?)),
        pris => Some((sorte, pris?)),
    }
}

fn a_part(kind: Kind, usage: Pool, octets: u64) -> Kind {
    let reste = matches!(usage, Pool::Geometry | Pool::RayTracing);
    if kind == Kind::Card && reste && octets == FIXED_TILE_HEAP { Kind::CardSeule } else { kind }
}

/// Un tas de cette sorte qui se vide n'est pas rendu aussitôt : [`rendre`] s'en charge.
pub(super) fn attend(kind: Kind) -> bool {
    matches!(kind, Kind::Card | Kind::CardSeule) && active()
}

/// Un tas vient d'être fait.
pub(super) fn fait(kind: Kind) {
    let (agit, ecrit) = demande();
    let compte = match kind {
        Kind::Card => 0,
        Kind::CardSeule => 2,
        _ => return,
    };
    if ecrit {
        COMPTES[compte].fetch_add(1, Relaxed);
    }
    if agit && kind == Kind::Card {
        let rendu = RENDU_A.swap(0, Relaxed);
        if rendu != 0 {
            let depuis = crate::host::now_ms().saturating_sub(rendu);
            PATIENCE.store(patience(PATIENCE.load(Relaxed), depuis), Relaxed);
        }
    }
}

/// Ce que le prochain grand tas vide doit attendre, quand il a fallu en refaire un `depuis` millisecondes après le dernier rendu.
fn patience(avant: u64, depuis: u64) -> u64 {
    if depuis < REFAIT_MS { (avant * 2).min(GRANDS_PLUS_MS) } else { (avant / 2).max(GRANDS_MS) }
}

/// Une fois par seconde, sous le verrou de l'envoi (`super::trim_idle_card_spare`).
pub(super) fn rendre(maintenant: u64) {
    let (agit, ecrit) = demande();
    if agit && PENDING.load(Relaxed) == 0 {
        let presse = crate::cardmem::figures().is_some_and(|f| f.budget != 0 && f.used >= f.target());
        let mut lot = Vec::new();
        for (kind, garde, froid, combien) in
            [(Kind::CardSeule, GARDES, FROIDS_MS, PAR_SECONDE), (Kind::Card, 1, PATIENCE.load(Relaxed), 1)]
        {
            let (garde, froid) = if presse { (0, PRESSE_MS) } else { (garde, froid) };
            let mut pool = pool(kind);
            // Une sorte dont Windows vient de refuser un tas garde les siens.
            if !pool.growth.allowed(maintenant) {
                continue;
            }
            for n in froids(vides(&pool.heaps), maintenant, garde, froid, combien) {
                lot.extend(pool.heaps[n].take().map(|tas| (kind, tas)));
            }
        }
        let grands = lot.iter().filter(|(kind, _)| *kind == Kind::Card).count();
        if grands != 0 {
            RENDU_A.store(maintenant.max(1), Relaxed);
        }
        COMPTES[1].fetch_add(grands as u64, Relaxed);
        COMPTES[3].fetch_add((lot.len() - grands) as u64, Relaxed);
        if !lot.is_empty() {
            retire_heaps_when(lot, UPLOAD_LIMIT, None);
        }
    }
    static LIGNE: AtomicU64 = AtomicU64::new(0);
    if ecrit && maintenant >= LIGNE.load(Relaxed) + MINUTE_MS {
        LIGNE.store(maintenant, Relaxed);
        ecrire(agit);
    }
}

/// Les tas vides : leur numéro, et l'heure depuis laquelle ils le sont.
fn vides<H>(tas: &[Option<Heap<H>>]) -> Vec<(usize, u64)> {
    let vide = |(n, t): (usize, &Option<Heap<H>>)| Some((n, t.as_ref().filter(|t| t.empty())?.empty_since?));
    tas.iter().enumerate().filter_map(vide).collect()
}

/// Ceux de `vides` à rendre : les plus froids d'abord, `combien` au plus ; jamais les `garde` derniers vidés, ni un qui l'est
/// depuis moins de `froid`.
fn froids(mut vides: Vec<(usize, u64)>, maintenant: u64, garde: usize, froid: u64, combien: usize) -> Vec<usize> {
    vides.sort_unstable_by_key(|&(n, depuis)| (depuis, n));
    vides.truncate(vides.len().saturating_sub(garde).min(combien));
    vides.into_iter().take_while(|v| maintenant.saturating_sub(v.1) >= froid).map(|v| v.0).collect()
}

/// Ce que des tas tiennent : leur nombre, leurs octets, les octets libres, et ceux des tas tout à fait vides.
fn etat<H>(tas: &[Option<Heap<H>>]) -> [u64; 4] {
    tas.iter().flatten().fold([0; 4], |[nombre, octets, libres, vides], t| {
        [nombre + 1, octets + t.size, libres + t.free_bytes, vides + if t.empty() { t.size } else { 0 }]
    })
}

/// La ligne de la minute : où est la place vide de nos tas de la carte, sorte par sorte.
fn ecrire(agit: bool) {
    let [grands, seuls, rayons] =
        [Kind::Card, Kind::CardSeule, Kind::CardTilesFixed].map(|kind| etat(&pool(kind).heaps));
    let [grands_faits, grands_rendus, seuls_faits, seuls_rendus] =
        std::array::from_fn(|i| COMPTES[i].swap(0, Relaxed));
    tracing::info!(
        agit,
        grands = grands[0],
        grands_mio = grands[1] / M,
        grands_libres_mio = grands[2] / M,
        grands_vides_mio = grands[3] / M,
        grands_faits,
        grands_rendus,
        attente_s = PATIENCE.load(Relaxed) / 1_000,
        seuls = seuls[0],
        seuls_mio = seuls[1] / M,
        seuls_vides_mio = seuls[3] / M,
        seuls_faits,
        seuls_rendus,
        petits = rayons[0],
        petits_mio = rayons[1] / M,
        petits_libres_mio = rayons[2] / M,
        "tas de la carte (HNH) : la minute"
    );
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    const PAS: u64 = 64 << 10;

    fn neuf(taille: u64) -> Heap<()> {
        Heap { heap: (), size: taille, free: BTreeMap::from([(0, taille)]), free_bytes: taille, empty_since: Some(0) }
    }

    #[test]
    fn eteint_sans_valeur_connue() {
        for rien in [None, Some(""), Some("0"), Some("oui"), Some("2")] {
            assert_eq!(lue(rien), (false, false));
        }
        assert_eq!(lue(Some(" 1 ")), (true, true));
        assert_eq!(lue(Some("mesure")), (false, true));
    }

    #[test]
    fn seuls_les_gros_morceaux_qui_restent_changent_de_tas() {
        for usage in [Pool::Geometry, Pool::RayTracing] {
            assert_eq!(a_part(Kind::Card, usage, 4 * M), Kind::CardSeule);
            for octets in [PAS, M, 4 * M - PAS, 4 * M + PAS, 32 * M] {
                assert_eq!(a_part(Kind::Card, usage, octets), Kind::Card);
            }
            for kind in [Kind::Upload, Kind::ReadBack, Kind::Shared, Kind::CardTilesFixed] {
                assert_eq!(a_part(kind, usage, 4 * M), kind);
            }
        }
        for usage in [Pool::Bind, Pool::Copies, Pool::Streamed, Pool::Textures] {
            assert_eq!(a_part(Kind::Card, usage, 4 * M), Kind::Card);
        }
    }

    #[test]
    fn les_plus_froids_partent_et_les_derniers_vides_restent() {
        let vides = vec![(7, 9_000), (3, 1_000), (5, 4_000), (9, 9_500), (1, 1_000)];
        assert_eq!(froids(vides.clone(), 10_000, 2, 3_000, 16), [1, 3, 5]);
        assert_eq!(froids(vides.clone(), 10_000, 2, 3_000, 2), [1, 3]);
        assert_eq!(froids(vides.clone(), 6_500, 2, 3_000, 16), [1, 3]);
        assert_eq!(froids(vides.clone(), 10_000, 0, 1_000, 16), [1, 3, 5, 7]);
        assert!(froids(vides.clone(), 10_000, 5, 0, 16).is_empty());
        assert!(froids(vides, 0, 0, 1, 16).is_empty());
        assert!(froids(Vec::new(), 10_000, 0, 0, 16).is_empty());
    }

    #[test]
    fn un_lot_tient_dans_ce_que_le_fil_de_fond_accepte() {
        assert!(PAR_SECONDE as u64 * FIXED_TILE_HEAP + super::super::HEAP <= super::super::MAX_DEFERRED_BYTES);
    }

    #[test]
    fn la_patience_double_et_revient() {
        let mut attente = GRANDS_MS;
        for attendue in [60_000, 120_000, 240_000, 480_000, 480_000] {
            attente = patience(attente, REFAIT_MS - 1);
            assert_eq!(attente, attendue);
        }
        for attendue in [240_000, 120_000, 60_000, 30_000, 30_000] {
            attente = patience(attente, REFAIT_MS);
            assert_eq!(attente, attendue);
        }
    }

    #[test]
    fn un_tas_repris_n_est_plus_vide() {
        let mut tas = [Some(neuf(4 * M)), None, Some(neuf(4 * M))];
        assert_eq!(vides(&tas), [(0, 0), (2, 0)]);
        assert_eq!(etat(&tas), [2, 8 * M, 8 * M, 8 * M]);
        let pris = tas[2].as_mut().unwrap();
        let (ici, long) = pris.first_fit(4 * M).unwrap();
        pris.cut(ici, long, 4 * M);
        assert_eq!(vides(&tas), [(0, 0)]);
        assert_eq!(etat(&tas), [2, 8 * M, 4 * M, 4 * M]);
        // Vidé, mais pas encore daté : il n'est pas rendu.
        tas[2].as_mut().unwrap().give_back(0, 4 * M);
        assert_eq!(vides(&tas), [(0, 0)]);
    }

    /// Des morceaux de 4 Mio qui restent et des tampons d'une image, pris et rendus par la règle du moteur (le tas le plus plein
    /// qui a la place) : la place que les tas tiennent à la fin, quand les deux ont baissé.
    fn tenue(a_part: bool) -> u64 {
        fn prend(tas: &mut Vec<Option<Heap<()>>>, taille: u64, octets: u64) -> (usize, u64) {
            let plein = |t: &Option<Heap<()>>| {
                let t = t.as_ref()?;
                t.first_fit(octets).map(|trou| (t.free_bytes, trou))
            };
            let choisi = tas.iter().enumerate().filter_map(|(n, t)| Some((n, plein(t)?))).min_by_key(|c| c.1.0);
            let (n, (ici, long)) = choisi.map_or_else(
                || {
                    tas.push(Some(neuf(taille)));
                    (tas.len() - 1, (0, taille))
                },
                |(n, (_, trou))| (n, trou),
            );
            tas[n].as_mut().unwrap().cut(ici, long, octets);
            (n, ici)
        }
        let (mut grands, mut seuls) = (Vec::new(), Vec::new());
        let taille = if a_part { 64 * M } else { 128 * M };
        let mut morceaux = Vec::new();
        for tour in 0..320u64 {
            // Un morceau qui reste, puis un tampon d'une image : ils se suivent dans les mêmes tas.
            morceaux.push(if a_part { prend(&mut seuls, 4 * M, 4 * M) } else { prend(&mut grands, taille, 4 * M) });
            let image = prend(&mut grands, taille, (1 + tour % 8) * M);
            grands[image.0].as_mut().unwrap().give_back(image.1, (1 + tour % 8) * M);
        }
        // La moitié s'en va, un sur deux.
        for (n, ici) in morceaux.into_iter().step_by(2) {
            let tas = if a_part { &mut seuls } else { &mut grands };
            tas[n].as_mut().unwrap().give_back(ici, 4 * M);
        }
        [&mut grands, &mut seuls].map(|tas| tas.iter().flatten().filter(|t| !t.empty()).map(|t| t.size).sum::<u64>()).iter().sum()
    }

    #[test]
    fn la_moitie_partie_rend_sa_place() {
        // 1 280 Mio de morceaux, dont 640 s'en vont.
        assert_eq!(tenue(true), 640 * M);
        assert!(tenue(false) >= 1_280 * M);
    }
}
