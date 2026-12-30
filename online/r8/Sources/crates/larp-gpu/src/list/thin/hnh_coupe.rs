//! HNH, 29 déc. 2026, `LARP_HNH_COUPE=mesure` (coupé par défaut) : ce que le fil d'envoi gagnerait si la liste qu'il
//! attend était coupée en deux, chaque moitié traduite par un fil, et quelles commandes l'en empêchent. Rien n'est
//! coupé ici : une mesure, pour savoir si ce chantier (un jour environ, vraie carte comprise) vaut la peine.
//!
//! Quand il ne reste plus qu'une liste à attendre, les numéros des commandes qu'elle a encore à traduire sont relus. La
//! seconde moitié ne peut commencer avant la fin de la première que si rien, dans la première, ne change ce qu'elle lira.
//! Des dessins et leurs réglages, sûrement. Des copies aussi, sans doute : elles se font à l'envoi, dans l'ordre
//! (`crate::host`, `Step`). Pas un calcul : une constante que la carte vient d'écrire se lit autrement dans la même liste
//! (`crate::draw`, `promoted_source`). D'où un gain par degré, du plus sûr au plus permis. (Une commande indirecte peut être
//! un calcul, et un dessin peut écrire en mémoire : la coupe devra regarder leur programme, la mesure ne le fait pas.)
//!
//! Au journal toutes les 10 s, par image : « coupe (HNH) ». `gagnable_ms` compte la meilleure coupe entre deux paquets de
//! chaque attente, moins [`COUT`]. À lire : le premier degré qui dépasse 0,3 ms dit ce que la coupe doit savoir passer ;
//! si même « tout » reste dessous, le chantier est à oublier. `mesure_ms` est ce que coûte cette relecture elle-même.

use super::{
    BARRIER, BARRIER_GROUPS, BLEND_FACTOR, CLEAR_DSV, CLEAR_RTV, CLOSE, COMPUTE_CONSTANTS, COPY_TEXTURE, GRAPHICS_CONSTANTS,
    HEAPS, INDEX_BUFFER, Inner, PHASE, Plain, ROOT_VIEW, SCISSORS, TABLE, TARGETS, UPLOAD, VERTEX_BUFFERS, VIEWPORTS,
    next_command,
};
use smallvec::SmallVec;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Une commande qui lie et lance du travail : un dessin ou un calcul.
const LIAISON: u8 = 0x80;
/// Ce qu'une commande peut changer pour la suite de la liste, un bit par sorte ; aucun : rien.
const INDIRECT: u8 = 1;
/// Et les effacements.
const BARRIERE: u8 = 2;
const CALCUL: u8 = 4;
const COPIE: u8 = 8;
/// Des mots écrits ou attendus, une question posée à la carte, une construction pour les rayons, et toute commande que
/// l'on ne connaît pas.
const AUTRE: u8 = 16;

/// Chaque commande, par son numéro.
const CLASSES: [u8; 64] = {
    const fn mettre(mut t: [u8; 64], commandes: &[u64], classe: u8) -> [u8; 64] {
        let mut i = 0;
        while i < commandes.len() {
            t[(commandes[i] & 0xffff) as usize] = classe;
            i += 1;
        }
        t
    }
    use Plain as P;
    let t = mettre(
        [AUTRE; 64],
        &[
            P::TOPOLOGY as u64,
            P::STENCIL_REF as u64,
            P::DEPTH_BOUNDS as u64,
            P::QUAD_MASK as u64,
            P::SHADING_RATE as u64,
            P::COMPUTE_CONSTANT as u64,
            P::GRAPHICS_CONSTANT as u64,
            P::COMPUTE_VIEW as u64,
            P::GRAPHICS_VIEW as u64,
            P::SET_PIPELINE as u64,
            CLOSE,
            UPLOAD,
            VIEWPORTS,
            SCISSORS,
            BLEND_FACTOR,
            HEAPS,
            COMPUTE_CONSTANTS,
            GRAPHICS_CONSTANTS,
            INDEX_BUFFER,
            VERTEX_BUFFERS,
            TARGETS,
            TABLE,
            ROOT_VIEW,
            PHASE,
        ],
        0,
    );
    let t = mettre(t, &[P::DRAW as u64, P::DRAW_INDEXED as u64, P::DISPATCH_MESH as u64], LIAISON);
    let t = mettre(t, &[P::EXECUTE_INDIRECT as u64, P::DISPATCH_MESH_X as u64], LIAISON | INDIRECT);
    let t = mettre(t, &[P::DISPATCH as u64, P::DISPATCH_X as u64], LIAISON | CALCUL);
    let t = mettre(t, &[BARRIER, BARRIER_GROUPS, CLEAR_RTV, CLEAR_DSV], BARRIERE);
    mettre(
        t,
        &[
            P::COPY_BUFFER as u64,
            P::COPY_RESOURCE as u64,
            P::COPY_RESOURCE_X as u64,
            P::COPY_MEMORY as u64,
            P::RESOLVE as u64,
            COPY_TEXTURE,
        ],
        COPIE,
    )
};

/// Les degrés de la coupe : ce que la première moitié a le droit de contenir, en plus des dessins et de leurs réglages.
const DEGRES: [(&str, u8); 6] = [
    ("dessins", 0),
    ("+indirects", INDIRECT),
    ("+barrieres", INDIRECT | BARRIERE),
    ("+copies", INDIRECT | BARRIERE | COPIE),
    ("+calculs", INDIRECT | BARRIERE | COPIE | CALCUL),
    ("tout", !0),
];

/// Ouvrir la seconde liste et y reposer l'état du jeu (ESTIMÉ), en ns.
const COUT: u64 = 100_000;

/// Un paquet de commandes : ce qu'il coûte à traduire (ESTIMÉ : une liaison vaut seize réglages), et ce qu'il contient.
type Resume = (u32, u8);

fn resume(mut mots: &[u64]) -> Resume {
    let (mut cout, mut dedans) = (0, 0);
    while let Some((op, _)) = next_command(&mut mots) {
        let c = CLASSES.get(op as usize).copied().unwrap_or(AUTRE);
        cout += if c & LIAISON != 0 { 16 } else { 1 };
        dedans |= c & !LIAISON;
    }
    (cout, dedans)
}

/// Ce que la meilleure coupe entre deux de ces paquets ôte au coût de leur traduction, si la première moitié ne contient
/// que ce que `permis` accepte.
fn mieux(paquets: &[Resume], permis: u8) -> u32 {
    let total: u32 = paquets.iter().map(|p| p.0).sum();
    let (mut avant, mut m) = (0, 0);
    let coupes = paquets.len().saturating_sub(1);
    for p in paquets[..coupes].iter().take_while(|p| p.1 & !permis == 0) {
        avant += p.0;
        m = m.max(avant.min(total - avant));
    }
    m
}

/// Depuis la dernière ligne : les ns passées à attendre, celles où il ne restait qu'une liste, celles que coûte la mesure ;
/// ces attentes d'une seule liste, et les paquets qui lui restaient.
static ATTENTE: AtomicU64 = AtomicU64::new(0);
static SEULE: AtomicU64 = AtomicU64::new(0);
static MESURE: AtomicU64 = AtomicU64::new(0);
static FOIS: AtomicU64 = AtomicU64::new(0);
static PAQUETS: AtomicU64 = AtomicU64::new(0);
/// Les ns qu'une coupe aurait ôtées, par degré.
static GAGNABLE: [AtomicU64; DEGRES.len()] = [const { AtomicU64::new(0) }; DEGRES.len()];

/// Ce qu'attend un envoi.
#[derive(Default)]
pub(super) struct Attente {
    /// Le fil dort depuis.
    dort: Option<Instant>,
    /// La dernière liste : laquelle, depuis quand il ne reste qu'elle, et la part de son temps que chaque degré ôterait.
    seule: Option<(usize, Instant, [f32; DEGRES.len()])>,
}

impl Attente {
    /// Un envoi va attendre ses listes. Rien si le réglage n'est pas là.
    #[inline]
    pub(super) fn nouvelle() -> Option<Attente> {
        static MESURER: OnceLock<bool> = OnceLock::new();
        MESURER
            .get_or_init(|| {
                let oui = std::env::var("LARP_HNH_COUPE").is_ok_and(|v| v.trim() == "mesure");
                if oui {
                    tracing::info!("coupe (HNH) : ce qu'une liste coupee en deux ferait gagner au fil d'envoi (LARP_HNH_COUPE=mesure)");
                }
                oui
            })
            .then(Attente::default)
    }

    /// Il va dormir jusqu'à ce que la liste `laquelle` avance ; il tient son verrou, d'où `inner`. `derniere` : il n'attend
    /// plus qu'elle.
    pub(super) fn avant(&mut self, laquelle: usize, derniere: bool, inner: &Inner) {
        let t = Instant::now();
        self.dort = Some(t);
        if !derniere || self.seule.is_some_and(|s| s.0 == laquelle) {
            return;
        }
        self.solder();
        // (Le paquet en cours de traduction est sorti de sa place.)
        let reste = inner.chunks.get(inner.finished + usize::from(inner.executing)..).unwrap_or_default();
        let paquets: SmallVec<[Resume; 64]> = reste.iter().map(|c| resume(c)).collect();
        // (Celui-là en est à sa moitié, en moyenne : un demi-paquet moyen de plus à attendre, que nulle coupe n'ôte.)
        let total = paquets.iter().map(|p| p.0).sum::<u32>() as f32 * (1.0 + 0.5 / paquets.len().max(1) as f32);
        let part = |(_, permis)| if total > 0.0 { mieux(&paquets, permis) as f32 / total } else { 0.0 };
        self.seule = Some((laquelle, t, DEGRES.map(part)));
        PAQUETS.fetch_add(paquets.len() as u64, Relaxed);
        MESURE.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    }

    /// Il se réveille ; `traduite` : la liste est finie.
    pub(super) fn apres(&mut self, traduite: bool) {
        if let Some(t) = self.dort.take() {
            ATTENTE.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        }
        if traduite {
            self.solder();
        }
    }

    /// La dernière liste est traduite : ce qu'une coupe aurait ôté à son attente.
    fn solder(&mut self) {
        let Some((_, depuis, parts)) = self.seule.take() else { return };
        let ns = depuis.elapsed().as_nanos() as u64;
        FOIS.fetch_add(1, Relaxed);
        SEULE.fetch_add(ns, Relaxed);
        for (g, part) in GAGNABLE.iter().zip(parts) {
            g.fetch_add(((ns as f64 * f64::from(part)) as u64).saturating_sub(COUT), Relaxed);
        }
    }
}

impl Drop for Attente {
    fn drop(&mut self) {
        self.solder();
        dire();
    }
}

/// La ligne du journal, toutes les 10 s, par le fil d'envoi qui passe.
fn dire() {
    static DERNIERE: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    let Ok(mut d) = DERNIERE.try_lock() else { return };
    let ici = (Instant::now(), crate::queue::presented());
    let (quand, avant) = *d.get_or_insert(ici);
    if quand.elapsed() < Duration::from_secs(10) {
        return;
    }
    *d = Some(ici);
    drop(d);
    let images = ici.1.wrapping_sub(avant);
    let par_image = |c: &AtomicU64| c.swap(0, Relaxed) as f64 / images.max(1) as f64;
    let ms = |c: &AtomicU64| par_image(c) / 1e6;
    let gagnable: Vec<String> = DEGRES.iter().zip(&GAGNABLE).map(|((degre, _), g)| format!("{degre} {:.2}", ms(g))).collect();
    let (fois, paquets) = (par_image(&FOIS), par_image(&PAQUETS));
    tracing::info!(
        images,
        attente_ms = format_args!("{:.2}", ms(&ATTENTE)),
        derniere_liste_ms = format_args!("{:.2} en {fois:.1} fois", ms(&SEULE)),
        paquets_restants = format_args!("{:.1}", paquets / fois.max(1e-9)),
        gagnable_ms = %gagnable.join(", "),
        mesure_ms = format_args!("{:.3}", ms(&MESURE)),
        "coupe (HNH)"
    );
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un paquet de ces commandes, chacune avec son nombre de mots ; ces mots ressemblent tous à une copie.
    fn paquet(commandes: &[(u64, usize)]) -> Vec<u64> {
        let faux = Plain::COPY_BUFFER as u64;
        commandes.iter().flat_map(|&(op, n)| [(op & 0xffff) | (n as u64) << 16].into_iter().chain((0..n).map(move |_| faux))).collect()
    }

    #[test]
    fn un_paquet_est_ce_que_disent_ses_commandes() {
        let r = |c: &[(u64, usize)]| resume(&paquet(c));
        assert_eq!(r(&[]), (0, 0));
        assert_eq!(r(&[(PHASE, 1), (Plain::SET_PIPELINE as u64, 1), (TABLE, 4), (Plain::DRAW_INDEXED as u64, 5)]), (19, 0));
        assert_eq!(r(&[(Plain::DRAW as u64, 4), (Plain::DISPATCH as u64, 3)]), (32, CALCUL));
        assert_eq!(r(&[(Plain::EXECUTE_INDIRECT as u64, 6), (BARRIER, 9)]), (17, INDIRECT | BARRIERE));
        assert_eq!(r(&[(Plain::COPY_BUFFER as u64, 5), (CLEAR_DSV, 20)]), (2, COPIE | BARRIERE));
        for op in [Plain::WAIT_VALUE as u64, Plain::END_QUERY as u64, Plain::WRITE32 as u64, super::super::STRUCTURES, super::super::RESET, 63, 500, 0xffff] {
            assert_eq!(r(&[(op, 2)]), (1, AUTRE), "commande {op}");
        }
        // La numérotation tient dans la table.
        assert!(super::super::TAILLE < 63);
    }

    #[test]
    fn la_meilleure_coupe_est_celle_qu_on_trouve_en_les_essayant_toutes() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut hasard = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) % n
        };
        for _ in 0..20_000 {
            let paquets: Vec<Resume> = (0..hasard(9))
                .map(|_| (hasard(400) as u32, if hasard(3) == 0 { 1 << hasard(5) } else { 0 }))
                .collect();
            let mut avant = 0;
            for (nom, permis) in DEGRES {
                let toutes = (1..paquets.len())
                    .filter(|&k| paquets[..k].iter().all(|p| p.1 & !permis == 0))
                    .map(|k| {
                        let cout = |p: &[Resume]| p.iter().map(|p| p.0).sum::<u32>();
                        cout(&paquets) - cout(&paquets[..k]).max(cout(&paquets[k..]))
                    })
                    .max()
                    .unwrap_or(0);
                let m = mieux(&paquets, permis);
                assert_eq!(m, toutes, "{nom} {paquets:?}");
                assert!(m >= avant, "un degré plus permis ne gagne pas moins");
                avant = m;
            }
        }
    }

    #[test]
    fn seuls_les_paquets_qui_restent_d_une_derniere_liste_sont_comptes() {
        let dessins = paquet(&[(Plain::DRAW as u64, 4); 10]);
        let calculs = paquet(&[(Plain::DISPATCH as u64, 3); 10]);
        // Un paquet fini, un en cours (sorti de sa place), puis ceux qui restent.
        let mut inner = Inner { chunks: vec![calculs.clone(), Vec::new(), dessins.clone(), dessins.clone(), calculs, dessins], ..Inner::default() };
        (inner.finished, inner.executing) = (1, true);
        let mut a = Attente::default();
        a.avant(7, false, &inner);
        assert!(a.seule.is_none(), "d'autres listes sont attendues avec elle");
        a.avant(7, true, &inner);
        // Quatre paquets égaux et un demi : couper au milieu en ôte deux, et aucun calcul n'est avant.
        let parts = a.seule.expect("la dernière").2;
        assert!(parts.iter().all(|p| (p - 2.0 / 4.5).abs() < 1e-5), "{parts:?}");
        // Le même somme, la même liste : son reste n'est pas relu.
        inner.finished = 5;
        a.avant(7, true, &inner);
        assert_eq!(a.seule.expect("toujours elle").2, parts);
        a.apres(false);
        assert!(a.seule.is_some() && a.dort.is_none());
        // Une autre, dont il ne reste que le paquet en cours : rien à couper.
        a.avant(8, true, &inner);
        assert_eq!(a.seule.map(|s| (s.0, s.2)), Some((8, [0.0; DEGRES.len()])));
        // Le calcul d'abord : seuls les degrés qui le passent y gagnent.
        (inner.finished, inner.executing) = (4, false);
        a.avant(9, true, &inner);
        let parts = a.seule.expect("la troisième").2;
        assert_eq!(parts[..4], [0.0; 4]);
        assert!(parts[4..].iter().all(|p| (p - 1.0 / 2.5).abs() < 1e-5), "{parts:?}");
        a.apres(true);
        assert!(a.seule.is_none());
    }
}
