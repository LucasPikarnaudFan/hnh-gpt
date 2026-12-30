//! HNH, 29 déc. 2026 : le temps de la carte par FONCTION (« tri des triangles », « cheveux »…), sans
//! reste. Le rapport par étape ([`super::hnh_etapes`]) dit les programmes les plus lourds par leur
//! empreinte ; ce qu'il laissait, 5,4 ms sur 18,8 dans la partie du 28 déc. à 13h44, passait pour
//! « sans nom ». Or le jeu nomme chacun de ses programmes dans son conteneur
//! ([`crate::cullfirst::program_name`], sans le groupe des calculs, que [`super::hnh_regles`] rend) :
//! la fonction s'y lit, une fois par pipeline, et chaque horodatage va à la sienne, même celui d'un
//! programme jamais vu.
//!
//! Au journal, avec le rapport (`LARP_CARD_TIMES`, coupé par défaut) :
//! - `hnh fonctions v1 … file=0 images=7 cheveux=0.3106/30.9/2.0 …` : par image mesurée, ms de carte,
//!   morceaux, et parmi eux ceux de moins d'une microseconde. Un horodatage coûte lui-même 0,4 à
//!   0,6 us (mesuré le 28 déc.) : ces morceaux-là ne font presque rien, et 0,5 us par morceau est à
//!   retirer de tous. `sans_regle` et `sans_nom` sont suivis de leurs programmes : c'est là qu'une
//!   règle manque. Ce qui porte notre nom (`layer: `) n'est pas tout à nous ([`le_notre`]) : jusqu'au
//!   30 déc. 2026, `nous_travail_de_la_couche` réunissait `dlss_reseau_nvidia`,
//!   `structures_des_rayons` et `nous_copies`.
//! - `hnh noms v1 … 3b471c122be79b3e=meshlet_culling:CS_BatchCullMeshlets …` : une seule fois, le nom
//!   que le jeu donne à chaque programme mesuré, pour lire les empreintes des autres lignes.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::hnh_regles::{REGLES, complet, fonction};

/// Après les fonctions du jeu ([`REGLES`]) : ce que le jeu nomme sans qu'une règle le connaisse, ce
/// que rien ne nomme, les débuts de listes, le réseau de NVIDIA (ou un autre agrandisseur), les
/// structures du lancer de rayons que le jeu demande, et nos copies.
const SANS_REGLE: usize = REGLES.len();
const SANS_NOM: usize = SANS_REGLE + 1;
const DEBUTS: usize = SANS_NOM + 1;
const RESEAU: usize = DEBUTS + 1;
const STRUCTURES: usize = RESEAU + 1;
const NOUS: usize = STRUCTURES + 1;
const TOUTES: usize = NOUS + 1;

fn cle(k: usize) -> &'static str {
    match k {
        SANS_REGLE => "sans_regle",
        SANS_NOM => "sans_nom",
        DEBUTS => "nous_debuts_de_listes",
        RESEAU => "dlss_reseau_nvidia",
        STRUCTURES => "structures_des_rayons",
        NOUS => "nous_copies",
        k => REGLES[k].0,
    }
}

/// Où va un travail qui porte notre nom ; rien s'il ne le porte pas. Partie du 30 déc. 2026, 446 images :
/// 5,0 ms, dont 2,9 pour le réseau de NVIDIA et 1,1 pour les structures, avec les positions copiées pour
/// elles.
fn le_notre(travail: &str) -> Option<usize> {
    let quoi = travail.strip_prefix("layer: ")?;
    Some(match quoi {
        "ray-tracing structure builds" | "position copies for the builds" => STRUCTURES,
        _ if quoi.starts_with("DLSS") || quoi.starts_with("upscaler") => RESEAU,
        _ => NOUS,
    })
}

/// Ce que le jeu dit d'un travail : sa fonction, ses programmes par leur nom.
struct Su {
    fonction: usize,
    noms: String,
}

/// Par le nom du travail au rapport ([`super::pipeline`]).
static SUS: Mutex<Option<HashMap<String, Su>>> = Mutex::new(None);
/// Le nom de chaque programme par son empreinte, et s'il est déjà au journal.
static NOMS: Mutex<BTreeMap<String, (String, bool)>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Copy, Default)]
struct Part {
    ticks: u64,
    morceaux: u64,
    /// Ceux de moins d'une microseconde.
    vides: u64,
}

impl Part {
    fn ajouter(&mut self, ticks: u64, vide: u64) {
        self.ticks += ticks;
        self.morceaux += 1;
        self.vides += u64::from(ticks < vide);
    }
}

#[derive(Default)]
struct Sommes {
    parts: Vec<Part>,
    /// `sans_regle` et `sans_nom`, par programme.
    inconnus: BTreeMap<String, Part>,
}

static SOMMES: [Mutex<Sommes>; 2] = [const { Mutex::new(Sommes { parts: Vec::new(), inconnus: BTreeMap::new() }) }; 2];
/// Les battements d'une microseconde sur l'horloge de chaque file (0 : pas encore lue).
static MICRO: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn verrou<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Un pipeline reçoit son nom de travail : sa fonction est lue dans les noms que le jeu donne à ses
/// `programmes` (empreinte et conteneur, dans l'ordre des étages).
pub(super) fn apprendre<'a>(travail: &str, programmes: impl Iterator<Item = (&'a str, &'a [u8])>) {
    let noms: Vec<Cow<str>> = programmes
        .filter_map(|(empreinte, conteneur)| {
            let nom = complet(crate::cullfirst::program_name(conteneur)?);
            verrou(&NOMS).entry(empreinte.to_owned()).or_insert_with(|| (nom.clone().into_owned(), false));
            Some(nom)
        })
        .collect();
    let su = Su {
        fonction: if noms.is_empty() { SANS_NOM } else { fonction(noms.iter().map(|n| &**n)).unwrap_or(SANS_REGLE) },
        noms: noms.join(" + "),
    };
    verrou(&SUS).get_or_insert_with(HashMap::new).insert(travail.to_owned(), su);
}

/// Une liste est passée sur `queue` : les `travaux` de ses horodatages, et `t`, leurs heures et celle
/// de la fin.
pub(super) fn ajouter<'a>(queue: usize, travaux: impl Iterator<Item = &'a str>, t: &[u64]) {
    let mut micro = MICRO[queue].load(Relaxed);
    if micro == 0 {
        micro = crate::host::host().and_then(|h| h.queue_clock(queue)).map_or(0, |(_, hz)| hz / 1_000_000);
        MICRO[queue].store(micro, Relaxed);
    }
    compter(&mut verrou(&SOMMES[queue]), travaux, t, micro);
}

fn compter<'a>(sommes: &mut Sommes, travaux: impl Iterator<Item = &'a str>, t: &[u64], micro: u64) {
    let sus = verrou(&SUS);
    sommes.parts.resize(TOUTES, Part::default());
    for (travail, t) in travaux.zip(t.windows(2)) {
        let ticks = t[1].saturating_sub(t[0]);
        let su = sus.as_ref().and_then(|s| s.get(travail));
        let k = match su {
            Some(su) => su.fonction,
            None if travail == super::START => DEBUTS,
            None => le_notre(travail).unwrap_or(SANS_NOM),
        };
        sommes.parts[k].ajouter(ticks, micro);
        if k == SANS_REGLE || k == SANS_NOM {
            let nom = su.map(|s| s.noms.as_str()).filter(|n| !n.is_empty()).unwrap_or(travail);
            sommes.inconnus.entry(nom.to_owned()).or_default().ajouter(ticks, micro);
        }
    }
}

/// Au journal, une ligne par file ; puis les noms des programmes mesurés que le journal n'a pas
/// encore dits. `horloges` : les battements par seconde de chaque file (0 : pas lue).
pub(super) fn dire(images: f64, horloges: [u64; 2]) {
    for (queue, sommes) in SOMMES.iter().enumerate() {
        let sommes = std::mem::take(&mut *verrou(sommes));
        let texte = texte(&sommes, horloges[queue], images);
        if !texte.is_empty() {
            tracing::info!("hnh fonctions v1 (LARP_CARD_TIMES) file={queue} images={images:.0}{texte}");
        }
    }
    for ligne in noms_a_dire(&mut verrou(&NOMS)) {
        tracing::info!("hnh noms v1 (LARP_CARD_TIMES){ligne}");
    }
}

/// Les plus chères d'abord, en ms, morceaux et morceaux presque vides par image ; puis les
/// programmes qu'aucune règle ne connaît, douze au plus.
fn texte(sommes: &Sommes, hz: u64, images: f64) -> String {
    let mut r = String::new();
    if hz == 0 {
        return r;
    }
    let dire = |p: &Part| {
        format!("{:.4}/{:.1}/{:.1}", p.ticks as f64 * 1e3 / hz as f64 / images, p.morceaux as f64 / images, p.vides as f64 / images)
    };
    let mut parts: Vec<(usize, &Part)> = sommes.parts.iter().enumerate().filter(|(_, p)| p.morceaux != 0).collect();
    parts.sort_by_key(|(_, p)| std::cmp::Reverse(p.ticks));
    for (k, p) in parts {
        let _ = write!(r, " {}={}", cle(k), dire(p));
    }
    let mut inconnus: Vec<(&String, &Part)> = sommes.inconnus.iter().collect();
    inconnus.sort_by_key(|(_, p)| std::cmp::Reverse(p.ticks));
    for (nom, p) in inconnus.into_iter().take(12) {
        let _ = write!(r, " | {nom}={}", dire(p));
    }
    r
}

/// Cent noms par ligne ; chacun est dit une fois.
fn noms_a_dire(noms: &mut BTreeMap<String, (String, bool)>) -> Vec<String> {
    let neufs: Vec<String> = noms
        .iter_mut()
        .filter(|(_, (_, dit))| !dit)
        .map(|(empreinte, (nom, dit))| {
            *dit = true;
            format!(" {empreinte}={nom}")
        })
        .collect();
    neufs.chunks(100).map(<[String]>::concat).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un conteneur ne sert ici que par le nom qu'il porte, comme dans le jeu : jamais son groupe.
    fn conteneur(nom: &str) -> Vec<u8> {
        [&b"DXBC\x01\x02"[..], nom.as_bytes(), b"_Wrapped\0\xff\xfe"].concat()
    }

    fn appris(travail: &str, noms: &[&str]) {
        let conteneurs: Vec<Vec<u8>> = noms.iter().map(|n| conteneur(n)).collect();
        apprendre(travail, conteneurs.iter().map(|c| ("essai fonctions", c.as_slice())));
    }

    /// Chaque horodatage va à la fonction que le nom du jeu dit, rien ne se perd, et ce qu'aucune
    /// règle ne connaît est écrit en toutes lettres.
    #[test]
    fn chaque_horodatage_va_a_sa_fonction() {
        appris("compute f1", &["CS_BatchCullMeshlets_445ed429"]);
        appris("draws: mesh f2 + pixel f3", &["MS_VS_TransformD_0123abcd", "PS_DeferredTextured_0123abcd"]);
        appris("compute f4", &["CS_Jamais_Vu_0123abcd"]);
        appris("compute f5", &[]);
        let travaux = [
            super::super::START, "compute f1", "draws: mesh f2 + pixel f3", "compute f1", "compute f4", "compute f5", "layer: the present's copy", "compute f6",
        ];
        let t = [0, 100, 5_100, 5_600, 5_900, 6_900, 7_000, 9_000, 9_010];
        let mut s = Sommes::default();
        compter(&mut s, travaux.into_iter(), &t, 1_000);
        assert_eq!(s.parts.iter().map(|p| p.ticks).sum::<u64>(), 9_010, "tout le temps y est");
        assert_eq!(s.parts.iter().map(|p| p.morceaux).sum::<u64>(), travaux.len() as u64);
        assert_eq!(
            texte(&s, 1_000_000, 2.0),
            " tri_des_triangles=2.6500/1.0/0.5 nous_copies=1.0000/0.5/0.0 sans_regle=0.5000/0.5/0.0 \
             decor_vehicules_personnages=0.2500/0.5/0.5 sans_nom=0.0550/1.0/1.0 nous_debuts_de_listes=0.0500/0.5/0.5 \
             | CS_Jamais_Vu=0.5000/0.5/0.0 | compute f5=0.0500/0.5/0.5 | compute f6=0.0050/0.5/0.5"
        );
        assert_eq!(texte(&s, 0, 2.0), "", "l'horloge de la carte n'a pas été lue");
        assert_eq!(texte(&Sommes::default(), 1_000_000, 2.0), "");
        // L'horloge n'est pas encore lue : aucun morceau n'est dit presque vide.
        let mut s = Sommes::default();
        compter(&mut s, travaux.into_iter(), &t, 0);
        assert_eq!(s.parts.iter().map(|p| p.vides).sum::<u64>(), 0);
    }

    /// Le réseau de NVIDIA et les structures que le jeu demande ne passent plus pour notre travail.
    #[test]
    fn ce_qui_porte_notre_nom_n_est_pas_tout_a_nous() {
        for (travail, ou) in [
            ("layer: DLSS Ray Reconstruction", Some("dlss_reseau_nvidia")),
            ("layer: DLSS upscale", Some("dlss_reseau_nvidia")),
            ("layer: upscaler (XeSS)", Some("dlss_reseau_nvidia")),
            ("layer: ray-tracing structure builds", Some("structures_des_rayons")),
            ("layer: position copies for the builds", Some("structures_des_rayons")),
            ("layer: AMD RCAS sharpening of DLSS's picture", Some("nous_copies")),
            ("layer: uploads into texture objects", Some("nous_copies")),
            ("compute 3b471c122be79b3e", None),
        ] {
            assert_eq!(le_notre(travail).map(cle), ou, "{travail}");
        }
    }

    #[test]
    fn un_nom_est_dit_une_seule_fois() {
        let mut noms: BTreeMap<String, (String, bool)> = (0..150).map(|k| (format!("{k:016x}"), (format!("g:CS_{k}"), false))).collect();
        let lignes = noms_a_dire(&mut noms);
        assert_eq!(lignes.len(), 2);
        assert!(lignes[0].starts_with(" 0000000000000000=g:CS_0 0000000000000001=g:CS_1 "), "{}", lignes[0]);
        assert_eq!(lignes.iter().map(|l| l.matches('=').count()).sum::<usize>(), 150);
        assert!(noms_a_dire(&mut noms).is_empty());
        noms.insert("00000000000000ff".to_owned(), ("PS_Neuf".to_owned(), false));
        assert_eq!(noms_a_dire(&mut noms), [" 00000000000000ff=PS_Neuf"]);
    }
}
