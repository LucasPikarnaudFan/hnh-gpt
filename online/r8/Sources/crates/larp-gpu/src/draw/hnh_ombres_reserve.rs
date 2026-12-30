//! HNH, 28 déc. 2026 : `LARP_HNH_OMBRES_RESERVE=1`, éteint par défaut. Dit au journal si la réserve de carreaux des ombres
//! de lampes se remplit. Un carreau de 8×8 points au bord d'une ombre y prend une place ; sans place, il n'a plus qu'une
//! valeur, celle de son premier point : un carré. Le jeu s'en défend par un seuil, qu'il monte quand elle se remplit : un
//! carreau dont les points diffèrent moins que lui n'a plus qu'une valeur non plus, réserve pleine ou non.
//! Un seul calcul remet les comptes à zéro ([`REMISE`]). Juste avant lui, ils sont ceux de l'image finie : copiés vers le
//! processeur, une fois par seconde au plus, et lus quand la liste a rendu son jeton. Éteint : un booléen lu par calcul.
//!
//! 29 déc. 2026, deux corrections. La capacité était lue dans la mémoire du jeu ; or ce bloc de constantes, le jeu le remplit
//! par une copie de la carte, qui seule a ses vrais octets : les 32 767 places annoncées étaient un vieux reste. Elle vient
//! maintenant de la même copie que les comptes. Et le jeu a deux compteurs, remis à zéro l'un après l'autre à chaque image :
//! celui des rayons, puis celui d'une seconde couche, sans doute les ombres ordinaires. L'ancien relevé ne voyait que le
//! premier ; chacun a ses relevés et sa ligne, avec ses quatre cases.

use std::sync::atomic::{Ordering::Acquire, fence};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{D3D12_HEAP_TYPE_READBACK, ID3D12Resource};

use super::State;
use super::c32_words::Root;
use crate::barriers::{Wait, wait};
use crate::descriptor::View;
use crate::host::HostList;
use crate::pipeline::host::HostPipeline;

/// La remise à zéro : les comptes en tête de sa table 1, ses constantes dans sa table 0 à [`BLOC`] octets.
const REMISE: &str = "e22a5d3d6857a2f5";
const BLOC: u64 = 0x1640;
/// Les cases copiées : les places demandées, la plus haute place donnée, le seuil d'avant, le seuil de l'image.
const CASES: usize = 4;
/// Les constantes copiées, à partir d'ici : les carreaux par rang, les places, un nombre fixe, puis les deux limites du
/// remplissage, la basse dans les 16 bits du bas (65 535 = pleine).
const PLACES: u64 = 0x50;
const MOTS: usize = 2 * CASES;
const OCTETS: u64 = 4 * CASES as u64;
/// Les compteurs suivis au plus : le jeu en a deux, et les refait quand le rendu change de taille.
const COMPTEURS: usize = 8;

fn voulu() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_OMBRES_RESERVE").is_ok_and(|v| v.trim() == "1"))
}

/// Ce que les relevés d'un compteur ont montré depuis sa dernière ligne du journal.
#[derive(Default)]
struct Bilan {
    images: u32,
    releves: u32,
    pleine: u32,
    /// Le relevé le plus demandé : ses quatre cases, puis ses constantes.
    pire: [u32; MOTS],
    /// Le seuil le plus haut, en bits, sans son signe : un nombre abîmé (NaN) passe devant tous les autres et se voit.
    seuil: u32,
}

impl Bilan {
    fn ajouter(&mut self, mots: [u32; MOTS]) {
        if self.releves == 0 || mots[0] > self.pire[0] {
            self.pire = mots;
        }
        self.releves += 1;
        self.pleine += u32::from(mots[0] > mots[CASES + 1]);
        self.seuil = self.seuil.max(mots[3] & 0x7fff_ffff);
    }

    fn ligne(&self, adresse: u64) -> String {
        let Self { images, releves, pleine, pire, seuil } = self;
        let [demandes, haute, avant, actuel, _, places, _, limites] = *pire;
        let [avant, actuel, seuil] = [avant, actuel, *seuil].map(f32::from_bits);
        let [bas, haut] = [limites & 0xffff, limites >> 16].map(|x| f64::from(x) / 655.35);
        let part = 100.0 * f64::from(demandes) / f64::from(places.max(1));
        format!(
            "ombres des lampes (HNH), compteur {adresse:#x} : réserve pleine {pleine} fois sur {releves} relevés ({images} \
             images) ; au plus {demandes} carreaux demandés pour {places} places ({part:.0} %), cases {demandes}, {haute}, \
             {avant:.4}, {actuel:.4} ; seuil au plus {seuil:.4} (0 = rien de simplifié, 0.25 = tout), que le jeu monte au-delà \
             de {haut:.1} % et baisse sous {bas:.1} %"
        )
    }
}

struct Releve {
    /// L'adresse du compteur chez le jeu.
    adresse: u64,
    tampon: ID3D12Resource,
    lus: *const u32,
    /// Tenu aussi par la liste qui porte la copie en route, jusqu'à ce que la carte ait fini.
    jeton: Arc<()>,
    en_route: bool,
    copie: Instant,
    ligne: Instant,
    bilan: Bilan,
}

// SAFETY: un objet sans fil attitré et une carte de mémoire à nous, lue sous le verrou.
unsafe impl Send for Releve {}

impl Releve {
    fn neuf(adresse: u64) -> Option<Self> {
        let sorte = D3D12_HEAP_TYPE_READBACK;
        let tampon = crate::dlss::hnh_couleur::tampon(&crate::host::host()?.device, sorte, 2 * OCTETS).ok()?;
        let mut lus = std::ptr::null_mut();
        // SAFETY: notre tampon, laissé ouvert tant qu'il vit.
        unsafe { tampon.Map(0, None, Some(&mut lus)) }.ok()?;
        tracing::info!("ombres des lampes (HNH) : relevé de la réserve en place, compteur {adresse:#x}");
        let (jeton, copie) = (Arc::new(()), Instant::now());
        let ligne = copie + Duration::from_secs(10);
        Some(Self { adresse, tampon, lus: lus.cast(), jeton, en_route: false, copie, ligne, bilan: Bilan::default() })
    }
}

impl State {
    /// À appeler avant chaque calcul `p`, ses vues posées.
    pub(super) fn relever_la_reserve(&self, list: &HostList, p: &HostPipeline) {
        static RELEVES: Mutex<Vec<Releve>> = Mutex::new(Vec::new());
        if !voulu() || !p.stages.iter().any(|s| s.shader.hash == REMISE) {
            return;
        }
        let racines = self.roots_ref(true);
        let (Some(&Root::Table(vues)), Some(&Root::Table(comptes))) = (racines.first(), racines.get(1)) else { return };
        let Some(vue) = crate::descriptor::view(comptes) else { return };
        let Some((adresse, octets)) = crate::descriptor::host::buffer_range(&vue) else { return };
        let mut garde = RELEVES.lock().unwrap_or_else(|e| e.into_inner());
        let rang = match garde.iter().position(|r| r.adresse == adresse) {
            Some(rang) => rang,
            None if garde.len() == COMPTEURS => return,
            None => {
                let Some(neuf) = Releve::neuf(adresse) else { return };
                garde.push(neuf);
                garde.len() - 1
            }
        };
        let r = &mut garde[rang];
        r.bilan.images += 1;
        let maintenant = Instant::now();
        if maintenant < r.copie || Arc::strong_count(&r.jeton) != 1 {
            return;
        }
        fence(Acquire);
        if std::mem::take(&mut r.en_route) {
            // SAFETY: notre tampon, que la carte n'écrit plus : la liste de la copie a rendu le jeton.
            r.bilan.ajouter(std::array::from_fn(|k| unsafe { r.lus.add(k).read_volatile() }));
        }
        if maintenant >= r.ligne && r.bilan.releves != 0 {
            tracing::info!("{}", std::mem::take(&mut r.bilan).ligne(adresse));
            r.ligne = maintenant + Duration::from_secs(10);
        }
        r.copie = maintenant + Duration::from_secs(1);
        let Some((copie, ..)) = crate::descriptor::host::try_buffer_copy(&vue).ok().flatten() else { return };
        let Some(View::Constant(bloc, taille)) = crate::descriptor::view(vues + BLOC) else { return };
        // La recherche que fait la vue de la carte : ce que le calcul va lire, pas les octets du processeur.
        let Some(constantes) = crate::shadow::try_found(bloc, u64::from(taille)).ok().flatten() else { return };
        if octets.min(copie.left(adresse)) < OCTETS || constantes.left(bloc) < PLACES + OCTETS {
            return;
        }
        list.hold_copy(&copie);
        list.hold_copy(&constantes);
        list.keep(&r.tampon);
        list.hold(Box::new(r.jeton.clone()));
        wait(list, Wait::CopyBefore);
        // SAFETY: une liste ouverte, qui tient les trois tampons ; les étendues sont dans chacun.
        unsafe {
            list.list.CopyBufferRegion(&r.tampon, 0, &copie.buffer, copie.offset(adresse), OCTETS);
            list.list.CopyBufferRegion(&r.tampon, OCTETS, &constantes.buffer, constantes.offset(bloc) + PLACES, OCTETS);
        }
        wait(list, Wait::CopyAfter);
        r.en_route = true;
    }
}

#[test]
fn la_reserve_est_pleine_quand_on_demande_plus_que_ses_places() {
    let releve =
        |demandes: u32, seuil: f32| [demandes, demandes.min(100) - 1, 0, seuil.to_bits(), 512, 100, 12, 0xfd6f_b0a3];
    let mut bilan = Bilan::default();
    bilan.ajouter(releve(100, 0.0));
    assert_eq!((bilan.releves, bilan.pleine), (1, 0), "cent demandes pour cent places : toutes servies");
    bilan.ajouter(releve(130, 0.125));
    bilan.ajouter(releve(80, 0.0));
    assert_eq!((bilan.releves, bilan.pleine, bilan.pire[0], bilan.seuil), (3, 1, 130, 0.125f32.to_bits()));
    let ligne = bilan.ligne(0x1000);
    for morceau in [
        "compteur 0x1000 : réserve pleine 1 fois sur 3 relevés",
        "au plus 130 carreaux demandés pour 100 places (130 %), cases 130, 99, 0.0000, 0.1250 ;",
        "au-delà de 99.0 % et baisse sous 69.0 %",
    ] {
        assert!(ligne.contains(morceau), "{ligne}");
    }
    bilan.ajouter(releve(80, -f32::NAN));
    bilan.ajouter(releve(80, 0.25));
    let ligne = bilan.ligne(0x1000);
    assert!(ligne.contains("seuil au plus NaN"), "un seuil abîmé se voit : {ligne}");
}
