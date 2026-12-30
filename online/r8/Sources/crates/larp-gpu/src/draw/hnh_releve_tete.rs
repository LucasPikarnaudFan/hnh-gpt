//! HNH, 29 déc. 2026 : le relevé des maillages d'une tête (`LARP_HNH_RELEVE_TETE=<dossier>`, coupé par défaut : une case lue
//! par liaison, rien d'autre).
//!
//! Pour donner à Jason la forme d'une autre tête, il faut la sienne : ses sommets au repos, ses triangles, ses UV, tels que le
//! jeu les a. Rien dans le jeu ne dit « ceci est la tête » ; sa peau, si : un dessin nomme ses textures par leur place dans le
//! tas, une place mène au nom de la texture, et la peau de Jason a le sien ([`PEAU`]).
//!
//! À la liaison d'un dessin de personnage qu'il n'a pas encore vu, le fil qui traduit ne copie que des noms : l'adresse du
//! tampon de sommets, celles des tampons bruts de ses tables (les petits blocs en sont un) et les mots de sa matière. Un fil
//! de fond cherche la peau, demande aux morceaux (`crate::pieces::hnh_etendue`) où sont les octets, les lit dans la mémoire du
//! jeu (une page illisible est un refus, jamais une faute) et les écrit. Autour de la tête trouvée, il prend ce que le jeu a créé
//! avec elle (ses autres niveaux de détail, les yeux, les cils) et ce que le même personnage dessine à cet endroit (cheveux, barbe).
//!
//! La matière peut n'avoir ses vrais octets que sur la carte, si le jeu l'y copie : ses mots ne mènent alors à rien. Le calcul qui
//! pose les formes d'un visage ([`FORMES`]) dit aussi quels maillages sont des têtes : sans peau reconnue au bout de
//! [`SANS_PEAU`], celles-là sont écrites (`genre=candidat`), et c'est à l'œil de choisir.
//!
//! Le format est dans le `FORMAT.md` de l'équipe. Ces fichiers contiennent des maillages du jeu : ils ne quittent pas ce PC.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use larp_shader::{ResourceType, RootType, UsedResource};

use super::State;
use super::c32_words::Root;
use crate::cullfirst::program_name;
use crate::descriptor::{DecodedRecord, View};
use crate::object::This;
use crate::pieces::hnh_etendue::{self, Etendue};
use crate::pieces::hnh_sommets::{Blocs, COULEURS, ENTETE, Entete, NORMALES, POSITIONS, UV};
use crate::pipeline::Shader;
use crate::pipeline::host::HostPipeline;

/// La peau du visage de Jason, comme l'écrivent `peaux.txt` et le relevé des textures ; `LARP_HNH_RELEVE_TETE_PEAU` en nomme
/// d'autres, séparées par des virgules.
const PEAU: &str = "5D03373B-5042";
/// Le calcul qui pose les formes d'un visage sur ses sommets au repos, et le registre où il lit ceux-ci.
const FORMES: &str = "CS_BlendshapeTranslations";
const AU_REPOS: u32 = 76;
/// Les calculs suivis : ceux d'une tête, puis ceux de la peau de tout personnage.
const CALCULS: [&str; 9] = [
    FORMES,
    "CS_ComputeBlendshape",
    "CS_ReconstructBlendshape",
    "CS_ComputeStickyLips",
    "CS_AccumStretch",
    "CS_Morphable",
    "CS_PedStandardSkinning",
    "CS_PosOnlyLodSkinning",
    "CSComputeSkinningPed",
];

/// Ce qu'un relevé écrit en tout, ce qu'il lit d'un tampon, ses maillages, et les essais pour chacun.
const EN_TOUT: u64 = 64 << 20;
const GROS: usize = 16 << 20;
const MAILLAGES: usize = 64;
const ESSAIS: u32 = 10;
/// Les dossiers essayés quand le premier a déjà un relevé.
const DOSSIERS: u32 = 10;
/// Sans la peau, ce que le calcul des formes montre est écrit au bout de ce temps, [`CANDIDATS`] maillages à la fois, et
/// [`LOTS`] fois : il reste de la place pour la tête, si elle se montre enfin.
const SANS_PEAU: Duration = Duration::from_secs(30);
const CANDIDATS: usize = 8;
const LOTS: u32 = 4;
/// Le relevé se ferme ce temps après la première tête trouvée.
const APRES: Duration = Duration::from_secs(600);
/// Les images d'un tour : ensuite chaque dessin est regardé de nouveau, sa texture a pu arriver entre-temps.
const TOUR: u64 = 600;
/// Ce qu'un fil regarde en entier par image, et ce qui peut attendre le fil de fond.
const PAR_IMAGE: u32 = 48;
const ATTENTE: usize = 2048;
/// Les derniers dessins gardés, et l'écart d'images entre deux dessins d'un même personnage.
const RECENTS: usize = 4096;
const ENSEMBLE: u64 = 8;
/// Un voisin a son milieu dans la boîte de la tête agrandie d'autant, en mètres.
const MARGE: f32 = 0.05;
/// Les morceaux regardés autour d'une tête, et le mot des maillages trouvés ainsi, sans avoir été dessinés.
const VOISINS: usize = 512;
const RESSOURCE: &str = "ressource";

type Boite = [[f32; 3]; 2];

/// Le nom d'une texture : l'empreinte du chemin de son fichier et son rang dedans.
type Nom = (u32, u32);

fn nom(texte: &str) -> Option<Nom> {
    let (chemin, rang) = texte.trim().split_once('-')?;
    (chemin.len() == 8).then_some(())?;
    Some((u32::from_str_radix(chemin, 16).ok()?, rang.parse().ok()?))
}

fn en_clair((chemin, rang): Nom) -> String {
    format!("{chemin:08X}-{rang}")
}

// ---- Ce que la liaison copie.

/// Une vue d'une table du programme : son paramètre racine, sa place dans la table, son registre, son pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Vue {
    racine: u8,
    place: u32,
    registre: u32,
    pas: u32,
    ecrite: bool,
}

/// Un étage d'un pipeline, comme le relevé le lit.
struct Etage<'a> {
    sorte: &'a str,
    nom: &'a str,
    empreinte: &'a str,
    lus: &'a [UsedResource],
}

/// Où sont, à la liaison d'un pipeline, les noms qu'il faut copier : trouvé une fois dans ses programmes.
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    nom: String,
    empreinte: String,
    /// Le programme qui pose les sommets d'un dessin : il dit si la peau est calculée avant lui (« PreSkinD ») ou par lui.
    avec: String,
    calcul: bool,
    /// Les paramètres racine qui portent l'adresse d'un tampon de sommets, et ceux qui portent des constantes.
    sommets: Vec<u8>,
    racines: Vec<u8>,
    /// Les tampons bruts d'un dessin ; toutes les vues de tampon d'un calcul.
    vues: Vec<Vue>,
    /// Les blocs de constantes des tables, et les grands tampons de matières que tous partagent.
    constantes: Vec<(u8, u32)>,
    matieres: Vec<(u8, u32)>,
    /// La fiche du dessin et la table des instances, qui disent quel personnage est dessiné.
    fiche: Option<(u8, u32)>,
    instances: Option<(u8, u32)>,
}

/// Le pas de la fiche d'un dessin et le mot de son instance ; le pas d'une instance et le mot de son personnage (moitié haute).
/// LU dans `MS_VS_PedTransformPreSkinD`.
const FICHE: (u32, u64) = (68, 0x14);
const INSTANCE: (u32, u64) = (48, 28);

impl Plan {
    /// Rien pour un pipeline qui ne dessine ni ne calcule un personnage, ou qui n'écrit que la profondeur (ombres) : il n'a pas
    /// de matière.
    fn lire(etages: &[Etage<'_>]) -> Option<Self> {
        let calcul = matches!(etages, [seul] if seul.sorte == "compute");
        let voulu = |e: &Etage<'_>| if calcul { CALCULS.iter().any(|c| e.nom.contains(c)) } else { e.nom.contains("Ped") };
        if !etages.iter().any(voulu) {
            return None;
        }
        let premier = etages.iter().find(|e| calcul || e.sorte == "pixel")?;
        let avec = etages.iter().find(|e| !calcul && e.sorte != "pixel").map_or("", |e| e.nom);
        let mut plan = Self {
            nom: premier.nom.to_owned(),
            empreinte: premier.empreinte.to_owned(),
            avec: avec.to_owned(),
            calcul,
            sommets: Vec::new(),
            racines: Vec::new(),
            vues: Vec::new(),
            constantes: Vec::new(),
            matieres: Vec::new(),
            fiche: None,
            instances: None,
        };
        fn ajouter<T: PartialEq>(vers: &mut Vec<T>, quoi: T) {
            if !vers.contains(&quoi) {
                vers.push(quoi);
            }
        }
        for (e, u) in etages.iter().flat_map(|e| e.lus.iter().map(move |u| (e, u))) {
            let ou = (u.slot, u.table_offset_dwords);
            let ecrite = u.kind == ResourceType::Uav;
            let vue = Vue { racine: u.slot, place: u.table_offset_dwords, registre: u.lower_bound, pas: u.stride, ecrite };
            match (u.kind, u.root) {
                (ResourceType::Srv, RootType::Descriptor) if u.stride == 1 => ajouter(&mut plan.sommets, u.slot),
                (ResourceType::Cbv, RootType::Constants) => ajouter(&mut plan.racines, u.slot),
                (ResourceType::Cbv, RootType::Table) if calcul || u.slot > 0 => ajouter(&mut plan.constantes, ou),
                (ResourceType::Srv | ResourceType::Uav, RootType::Table) if calcul && u.dwords == 4 => ajouter(&mut plan.vues, vue),
                (ResourceType::Srv, RootType::Table) if !calcul && u.dwords == 4 => match (u.slot, u.stride) {
                    (0, 1) if e.sorte == "pixel" => ajouter(&mut plan.matieres, ou),
                    (0, pas) if pas == INSTANCE.0 => plan.instances = plan.instances.or(Some(ou)),
                    (1.., 1) => ajouter(&mut plan.vues, vue),
                    (1.., pas) if pas == FICHE.0 => plan.fiche = plan.fiche.or(Some(ou)),
                    _ => {}
                },
                _ => {}
            }
        }
        (calcul || !plan.sommets.is_empty()).then_some(plan)
    }

    /// Un calcul du visage, pas la peau de tout le corps.
    fn visage(&self) -> bool {
        self.calcul && !self.nom.contains("Skinning")
    }

    /// Ses programmes, comme les lignes `maillage` et `matiere` les disent.
    fn mots(&self) -> String {
        let ou = |nom: &str| if nom.is_empty() { "inconnu".to_owned() } else { nom.to_owned() };
        format!("programme={} groupe={} avec={}", self.empreinte, ou(&self.nom), ou(&self.avec))
    }
}

/// Un dessin de personnage : ce qui nomme son maillage et sa matière.
struct Dessin {
    plan: Arc<Plan>,
    image: u64,
    sommets: u64,
    bruts: Vec<u64>,
    /// Les mots de sa matière qui peuvent être des places du tas, et où celui-ci commence.
    places: Vec<u32>,
    tas: u64,
    personnage: Option<u32>,
}

/// Un calcul de personnage : ses vues (leur rang dans le plan, l'adresse, les octets), et les places du tas que nomment ses constantes.
struct Calcul {
    plan: Arc<Plan>,
    vues: Vec<(usize, u64, u64)>,
    places: Vec<u32>,
    tas: u64,
}

enum Vu {
    Dessin(Dessin),
    Calcul(Calcul),
}

/// Ce qu'un fil qui traduit a déjà regardé.
#[derive(Default)]
struct Vus {
    /// Le plan de chaque pipeline, par ses programmes, tenus ici : leur adresse ne resservira pas à d'autres.
    plans: HashMap<[usize; 2], (Vec<Arc<Shader>>, Option<Arc<Plan>>)>,
    vus: HashSet<[u64; 3]>,
    tour: u64,
    image: u64,
    faits: u32,
}

impl Vus {
    fn plan(&mut self, p: &HostPipeline) -> Option<Arc<Plan>> {
        let (premier, dernier) = (p.stages.first()?, p.stages.last()?);
        let cle = [premier, dernier].map(|s| Arc::as_ptr(&s.shader) as usize);
        let (_, plan) = self.plans.entry(cle).or_insert_with(|| {
            let etages: Vec<Etage<'_>> = p
                .stages
                .iter()
                .map(|s| Etage {
                    sorte: s.shader.stage,
                    nom: program_name(s.shader.container()).unwrap_or(""),
                    empreinte: &s.shader.hash,
                    lus: &s.translated().used,
                })
                .collect();
            (p.stages.iter().map(|s| Arc::clone(&s.shader)).collect(), Plan::lire(&etages).map(Arc::new))
        });
        plan.clone()
    }

    /// Une autre image commence : le compte repart, et tout se regarde de nouveau à chaque [`TOUR`].
    fn image(&mut self, image: u64) {
        if self.image != image {
            (self.image, self.faits) = (image, 0);
            if self.tour != image / TOUR {
                self.tour = image / TOUR;
                self.vus.clear();
            }
        }
    }

    /// Pas encore vu dans ce tour, et il reste du temps dans cette image.
    fn neuf(&mut self, cle: &[u64; 3]) -> bool {
        if self.faits >= PAR_IMAGE || self.vus.contains(cle) {
            return false;
        }
        self.faits += 1;
        true
    }
}

thread_local! {
    static VUS: RefCell<Vus> = RefCell::default();
}

/// Lit la mémoire que nomme une adresse de la carte ; faux si une page n'est pas lisible.
fn lire(adresse: u64, vers: &mut [u8]) -> bool {
    crate::host::read_title(crate::pieces::system(adresse).unwrap_or(adresse) as *const u8, vers)
}

/// Ajoute à `vers` les mots `[depart, depart + 4 * combien)` d'un tampon, coupés à sa fin.
fn ajouter_mots(tampon: (u64, u64), depart: u32, combien: usize, vers: &mut Vec<u32>) {
    let ((adresse, taille), depart) = (tampon, u64::from(depart));
    let Some(reste) = taille.checked_sub(depart).filter(|_| depart.is_multiple_of(4)) else { return };
    let mut lus = vec![0u8; reste.min(4 * combien as u64) as usize & !3];
    if let Some(at) = adresse.checked_add(depart)
        && !lus.is_empty()
        && lire(at, &mut lus)
    {
        vers.extend(lus.chunks_exact(4).map(|m| u32::from_le_bytes([m[0], m[1], m[2], m[3]])));
    }
}

/// Ce qui dit qu'un calcul est le même d'une image à l'autre : les morceaux qu'il lit, pas ses tampons du moment.
fn mele(mots: impl Iterator<Item = u64>) -> u64 {
    mots.fold(0xcbf2_9ce4_8422_2325, |h, m| (h ^ m).wrapping_mul(0x0100_0000_01b3).rotate_left(23))
}

impl State {
    /// À la liaison d'un dessin ou d'un calcul de `p` ([`marche`]) : ce qui le nomme part au fil de fond, une fois par tour.
    #[inline(never)]
    pub(super) fn relever_la_tete(&self, p: &HostPipeline) {
        let Some(vers) = envoi() else { return };
        VUS.with_borrow_mut(|vus| {
            let image = crate::frame::current();
            vus.image(image);
            if vus.faits >= PAR_IMAGE {
                return;
            }
            let Some(plan) = vus.plan(p) else { return };
            let vu = if plan.calcul { self.calcul_a_relever(plan, vus) } else { self.dessin_a_relever(plan, image, vus) };
            // Une file pleine n'est pas « vu » : il reviendra.
            if let Some((cle, vu)) = vu
                && vers.try_send(vu).is_ok()
            {
                vus.vus.insert(cle);
            }
        });
    }

    /// La mémoire que nomme la vue d'une table : son début et ses octets.
    fn tampon_de_table(&self, compute: bool, (racine, place): (u8, u32)) -> Option<(u64, u64)> {
        let &Root::Table(table) = self.roots_ref(compute).get(usize::from(racine))? else { return None };
        match crate::descriptor::view(table + u64::from(place) * 4)? {
            View::Constant(adresse, taille) => Some((adresse, u64::from(taille))),
            vue => crate::descriptor::host::buffer_range(&vue),
        }
    }

    fn dessin_a_relever(&self, plan: Arc<Plan>, image: u64, vus: &mut Vus) -> Option<([u64; 3], Vu)> {
        let sommets = plan.sommets.iter().find_map(|&r| match self.graphics.get(usize::from(r)) {
            Some(&Root::View(adresse, _)) if adresse != 0 => Some(adresse),
            _ => None,
        })?;
        let racines = plan.racines.iter().filter_map(|&r| self.graphics.get(usize::from(r))?.words()).flatten().copied();
        // LU : la seconde constante est la place de la matière. Un même maillage peut en avoir plusieurs (la peau, les yeux).
        let cle = [Arc::as_ptr(&plan) as u64, sommets, u64::from(racines.clone().nth(1).unwrap_or(0))];
        if !vus.neuf(&cle) {
            return None;
        }
        // LU dans `PS_DeferredPedTexturedNC` : ses textures sont nommées dans les grands tampons de matières, à l'endroit que
        // disent les constantes du dessin, et dans un bloc plus long à celui que dit le huitième mot de ses constantes de table.
        let mut mots = Vec::with_capacity(1024);
        let mut departs: Vec<(u32, usize)> = racines.take(4).map(|m| (m, 64)).collect();
        for &ou in &plan.constantes {
            let avant = mots.len();
            if let Some(tampon) = self.tampon_de_table(false, ou) {
                ajouter_mots(tampon, 0, 64, &mut mots);
            }
            departs.extend(mots.get(avant + 7).map(|&m| (m, 1024)));
        }
        for &ou in &plan.matieres {
            let Some(tampon) = self.tampon_de_table(false, ou) else { continue };
            for &(depart, combien) in &departs {
                ajouter_mots(tampon, depart, combien, &mut mots);
            }
        }
        let (tas, places) = self.places_du_tas(mots);
        let mot = |ou: Option<(u8, u32)>, at: u64| {
            let mut mots = Vec::new();
            ajouter_mots(self.tampon_de_table(false, ou?)?, u32::try_from(at).ok()?, 1, &mut mots);
            mots.first().copied()
        };
        let personnage = mot(plan.fiche, FICHE.1)
            .and_then(|i| mot(plan.instances, u64::from(i) * u64::from(INSTANCE.0) + INSTANCE.1))
            // Une table faite sur la carte se lit à zéro ici : elle ne dit rien.
            .filter(|&m| m != 0)
            .map(|m| m >> 16);
        let bruts = plan.vues.iter().filter_map(|v| self.tampon_de_table(false, (v.racine, v.place))).map(|t| t.0);
        let bruts = bruts.filter(|&a| crate::pieces::holds(a, 1)).collect();
        Some((cle, Vu::Dessin(Dessin { image, sommets, bruts, places, tas, personnage, plan })))
    }

    fn calcul_a_relever(&self, plan: Arc<Plan>, vus: &mut Vus) -> Option<([u64; 3], Vu)> {
        let vues = plan.vues.iter().enumerate();
        let vues: Vec<_> = vues.filter_map(|(i, v)| self.tampon_de_table(true, (v.racine, v.place)).map(|(a, n)| (i, a, n))).collect();
        let mut mots = Vec::new();
        for &ou in &plan.constantes {
            if let Some(tampon) = self.tampon_de_table(true, ou) {
                ajouter_mots(tampon, 0, 24, &mut mots);
            }
        }
        // LU dans `CS_PedStandardSkinning` : la place des sommets dans le tas est le dix-septième mot de ses constantes.
        let sommets = mots.get(16).map_or(0, |&m| u64::from(m));
        let morceaux = vues.iter().map(|v| v.1).filter(|&a| crate::pieces::holds(a, 1));
        let cle = [Arc::as_ptr(&plan) as u64, mele(morceaux), sommets];
        if !vus.neuf(&cle) {
            return None;
        }
        let (tas, places) = self.places_du_tas(mots);
        Some((cle, Vu::Calcul(Calcul { plan, vues, places, tas })))
    }

    /// Le début du tas des vues lié, et ceux de ces mots qui peuvent y être une place, une fois chacun.
    fn places_du_tas(&self, mut mots: Vec<u32>) -> (u64, Vec<u32>) {
        if self.heaps[0] == 0 {
            return (0, Vec::new());
        }
        let (debut, places) = crate::descriptor::heap(self.heaps[0] as This).places();
        mots.retain(|&m| m != 0 && m < places);
        mots.sort_unstable();
        mots.dedup();
        (debut, mots)
    }
}

// ---- Le fil de fond.

/// Ce que le relevé demande au moteur ; un essai y met des données inventées.
trait Monde {
    /// Le morceau qui tient une adresse de la carte, et ceux créés avec lui.
    fn morceau(&self, adresse: u64) -> Option<Etendue>;
    fn voisins(&self, de: &Etendue) -> Vec<Etendue>;
    /// Copie la mémoire du jeu ; faux si une page n'est pas lisible.
    fn lire(&self, jeu: usize, vers: &mut [u8]) -> bool;
    /// Ce que nomme une place du tas des vues : une texture, ou un tampon à cette adresse.
    fn texture(&self, tas: u64, place: u32) -> Option<Nom>;
    fn tampon(&self, tas: u64, place: u32) -> Option<u64>;
}

struct Moteur;

/// L'adresse de ce que montre la vue à cette place : celle d'un tampon, ou le nom de la mémoire d'une texture. La fiche est lue
/// comme de la mémoire du jeu : une fiche refaite pendant la lecture ne donne qu'un mauvais nom, revu au tour d'après.
fn adresse_en(tas: u64, place: u32) -> Option<u64> {
    let mut fiche = [0u8; 32];
    if !crate::host::read_title(tas.checked_add(u64::from(place) * 32)? as *const u8, &mut fiche) {
        return None;
    }
    let mot = |i: usize| u64::from_le_bytes(std::array::from_fn(|k| fiche[8 * i + k]));
    match crate::descriptor::record_from_words([mot(0), mot(1), mot(2), mot(3)])? {
        DecodedRecord::Staged(r) => match crate::descriptor::view_of_record(&r)? {
            View::Placed(_, _, vue) => Some(u64::from(vue[10]) | u64::from(vue[11]) << 32),
            _ => None,
        },
        DecodedRecord::Constant(..) => None,
    }
}

impl Monde for Moteur {
    fn morceau(&self, adresse: u64) -> Option<Etendue> {
        hnh_etendue::etendue(adresse)
    }

    fn voisins(&self, de: &Etendue) -> Vec<Etendue> {
        hnh_etendue::voisins(de, VOISINS)
    }

    fn lire(&self, jeu: usize, vers: &mut [u8]) -> bool {
        crate::host::read_title(jeu as *const u8, vers)
    }

    fn texture(&self, tas: u64, place: u32) -> Option<Nom> {
        adresse_en(tas, place).filter(|&a| crate::mips::is_handle(a)).and_then(crate::mips::nom_hnh)
    }

    fn tampon(&self, tas: u64, place: u32) -> Option<u64> {
        adresse_en(tas, place).filter(|&a| crate::pieces::holds(a, 1))
    }
}

/// Ce qu'est un maillage écrit, du moins sûr au plus sûr.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Genre {
    Candidat,
    Voisin,
    Tete,
}

impl Genre {
    fn mot(self) -> &'static str {
        match self {
            Self::Candidat => "candidat",
            Self::Voisin => "voisin",
            Self::Tete => "tete",
        }
    }
}

/// Un tampon de sommets et ses triangles. Deux dessins peuvent partager les premiers et pas les seconds : deux maillages.
struct Maillage {
    n: usize,
    morceau: Etendue,
    /// Le rang du morceau de ses petits blocs, s'il est connu.
    blocs: Option<u64>,
    genre: Genre,
    bornes: Boite,
    /// Les mots de sa ligne qui ne changent pas avec son genre.
    corps: String,
}

/// Un dessin lu : les textures qu'il nomme, avec leur place dans le tas.
#[derive(Clone)]
struct Rencontre {
    plan: Arc<Plan>,
    image: u64,
    sommets: u64,
    bruts: Vec<u64>,
    personnage: Option<u32>,
    textures: Vec<(Nom, u32)>,
}

#[derive(Default)]
struct Comptes {
    dessins: u64,
    places: u64,
    textures: HashSet<Nom>,
    calculs: u64,
    refus: u64,
}

struct Releve<M> {
    monde: M,
    dossier: PathBuf,
    texte: File,
    peaux: Vec<Nom>,
    debut: Instant,
    octets: u64,
    /// Le fichier de chaque tampon écrit, par l'empreinte de ses octets.
    fichiers: HashMap<[u8; 32], String>,
    maillages: Vec<Maillage>,
    /// Les essais faits pour chaque morceau, par son rang.
    essais: HashMap<u64, u32>,
    recents: VecDeque<Rencontre>,
    /// Le personnage de chaque tête vue, l'image, et son maillage.
    tetes: VecDeque<(u32, u64, usize)>,
    entourees: HashSet<u64>,
    /// Les maillages que le calcul des formes a montrés : combien de fois, avec quels tampons bruts.
    candidats: HashMap<u64, (u32, Vec<u64>)>,
    premier_candidat: Option<Instant>,
    lots: u32,
    peau_vue: bool,
    /// Quand la première tête a été écrite.
    premiere_tete: Option<Instant>,
    plein: bool,
    dites: HashSet<String>,
    comptes: Comptes,
    prochain_point: Instant,
}

fn milieu_dans([a, b]: Boite, [bas, haut]: Boite) -> bool {
    (0..3).all(|k| {
        let m = (a[k] + b[k]) / 2.0;
        bas[k] - MARGE <= m && m <= haut[k] + MARGE
    })
}

impl<M: Monde> Releve<M> {
    fn ouvrir(monde: M, dossier: &Path, peaux: Vec<Nom>) -> io::Result<Self> {
        let mut raison = io::Error::from(io::ErrorKind::AlreadyExists);
        for i in 1..=DOSSIERS {
            // Un relevé déjà là n'est jamais écrasé : le suivant va dans un sous-dossier.
            let dossier = if i == 1 { dossier.to_owned() } else { dossier.join(i.to_string()) };
            let ouvert = std::fs::create_dir_all(&dossier)
                .and_then(|()| File::options().write(true).create_new(true).open(dossier.join("releve.txt")));
            match ouvert {
                Ok(mut texte) => {
                    texte.write_all(b"# HNH releve de tete 1\n")?;
                    let maintenant = Instant::now();
                    return Ok(Self {
                        monde,
                        dossier,
                        texte,
                        peaux,
                        debut: maintenant,
                        octets: 0,
                        fichiers: HashMap::new(),
                        maillages: Vec::new(),
                        essais: HashMap::new(),
                        recents: VecDeque::new(),
                        tetes: VecDeque::new(),
                        entourees: HashSet::new(),
                        candidats: HashMap::new(),
                        premier_candidat: None,
                        lots: 0,
                        peau_vue: false,
                        premiere_tete: None,
                        plein: false,
                        dites: HashSet::new(),
                        comptes: Comptes::default(),
                        prochain_point: maintenant + Duration::from_secs(60),
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => raison = e,
                Err(e) => return Err(e),
            }
        }
        Err(raison)
    }

    fn vu(&mut self, vu: Vu) -> io::Result<()> {
        match vu {
            Vu::Dessin(d) => self.dessin(d),
            Vu::Calcul(c) => self.calcul(c),
        }
    }

    /// Une ligne du relevé, une seule fois.
    fn dire(&mut self, ligne: String) -> io::Result<bool> {
        if self.dites.contains(&ligne) {
            return Ok(false);
        }
        self.texte.write_all(format!("{ligne}\n").as_bytes())?;
        self.dites.insert(ligne);
        Ok(true)
    }

    fn refus(&mut self, quoi: u64, pourquoi: &str) -> io::Result<()> {
        self.comptes.refus += 1;
        // Au-delà, les mêmes raisons reviennent : le journal et le relevé n'en gagnent rien.
        if self.comptes.refus <= 256 && self.dire(format!("refus quoi={quoi:#x} pourquoi={}", pourquoi.replace(' ', "_")))? {
            tracing::info!("relevé de tête (HNH) : {quoi:#x} n'est pas écrit : {pourquoi}");
        }
        Ok(())
    }

    // ---- Les octets.

    /// Les octets d'un morceau, s'il est encore le même après la lecture.
    fn octets(&self, m: &Etendue) -> Result<Vec<u8>, &'static str> {
        if m.ecrit {
            return Err("la carte y écrit, la mémoire du jeu n'a pas ses octets");
        }
        if m.taille == 0 || m.taille > GROS {
            return Err("trop gros, ou vide");
        }
        let mut b = vec![0; m.taille];
        if !self.monde.lire(m.jeu, &mut b) {
            return Err("une page n'est pas lisible");
        }
        if self.monde.morceau(m.adresse) != Some(*m) {
            return Err("repris par le jeu pendant la lecture");
        }
        Ok(b)
    }

    /// Écrit ces octets s'ils ne le sont pas déjà : le nom du fichier, et sa ligne s'il est neuf.
    fn fichier(&mut self, m: &Etendue, b: &[u8], genre: &str, maillage: usize, plus: &str) -> Result<(String, String), String> {
        let empreinte = blake3::hash(b);
        if let Some(fichier) = self.fichiers.get(empreinte.as_bytes()) {
            return Ok((fichier.clone(), String::new()));
        }
        if self.octets + b.len() as u64 > EN_TOUT {
            self.plein = true;
            return Err("le relevé est plein".to_owned());
        }
        let fichier = format!("{:03}-{genre}.bin", self.fichiers.len() + 1);
        let ecrit = File::options().write(true).create_new(true).open(self.dossier.join(&fichier)).and_then(|mut f| f.write_all(b));
        ecrit.map_err(|e| format!("{fichier} ne s'écrit pas ({e})"))?;
        self.octets += b.len() as u64;
        self.fichiers.insert(*empreinte.as_bytes(), fichier.clone());
        let ligne = format!(
            "tampon fichier={fichier} genre={genre} empreinte={} taille={}{plus} adresse={:#x} jeu={:#x} maillage={maillage}",
            empreinte.to_hex(),
            b.len(),
            m.adresse,
            m.jeu
        );
        Ok((fichier, ligne))
    }

    // ---- Les maillages.

    fn maillage_de(&self, adresse: u64) -> Option<usize> {
        let rang = self.monde.morceau(adresse)?.rang;
        self.maillages.iter().position(|m| m.morceau.rang == rang)
    }

    /// Écrit le maillage dont les sommets sont à `adresse`, avec celui des tampons `bruts` qui est ses petits blocs. Rien, et une
    /// raison au relevé, s'il ne se lit pas ; rien du tout s'il est hors de `dans`.
    fn maillage(
        &mut self,
        adresse: u64,
        bruts: &[u64],
        genre: Genre,
        vu: Option<&Rencontre>,
        dans: Option<Boite>,
        par: &str,
    ) -> io::Result<Option<usize>> {
        let Some(m) = self.monde.morceau(adresse) else {
            self.refus(adresse, "aucun morceau à cette adresse")?;
            return Ok(None);
        };
        let rangs: Vec<u64> = bruts.iter().filter_map(|&b| self.monde.morceau(b)).map(|b| b.rang).collect();
        let connu = |x: &Maillage| x.morceau.rang == m.rang && x.blocs.is_none_or(|b| rangs.is_empty() || rangs.contains(&b));
        let deja = self.maillages.iter().position(connu);
        if let Some(i) = deja
            && genre > self.maillages[i].genre
        {
            self.maillages[i].genre = genre;
            self.dire_maillage(i, vu, par)?;
        }
        // Un maillage écrit sans ses triangles se complète quand un dessin les nomme.
        if deja.is_some_and(|i| self.maillages[i].blocs.is_some() || rangs.is_empty()) {
            return Ok(deja);
        }
        let essais = self.essais.entry(m.rang).or_default();
        if *essais >= ESSAIS || deja.is_none() && self.maillages.len() >= MAILLAGES {
            return Ok(deja);
        }
        *essais += 1;
        let n = deja.map_or(self.maillages.len() + 1, |i| self.maillages[i].n);
        match self.lire_maillage(n, &m, adresse, bruts, genre, dans, par == RESSOURCE) {
            Ok(Some((mut maillage, lignes))) => {
                let i = deja.unwrap_or(self.maillages.len());
                match self.maillages.get_mut(i) {
                    Some(_) if maillage.blocs.is_none() => return Ok(deja),
                    Some(avant) => {
                        maillage.genre = avant.genre.max(genre);
                        *avant = maillage;
                    }
                    None => self.maillages.push(maillage),
                }
                self.dire_maillage(i, vu, par)?;
                for ligne in lignes {
                    self.dire(ligne)?;
                }
                Ok(Some(i))
            }
            // Un voisin qui n'est pas là où est la tête : ce n'en est pas un, et il ne bougera pas.
            Ok(None) => {
                self.essais.insert(m.rang, ESSAIS);
                Ok(None)
            }
            Err(raison) => {
                // Ce que le jeu a créé avec la tête n'est pas toujours un maillage : rien à dire.
                if par != RESSOURCE {
                    self.refus(adresse, &raison)?;
                }
                Ok(deja)
            }
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn lire_maillage(
        &mut self,
        n: usize,
        m: &Etendue,
        adresse: u64,
        bruts: &[u64],
        genre: Genre,
        dans: Option<Boite>,
        pas_dessine: bool,
    ) -> Result<Option<(Maillage, Vec<String>)>, String> {
        // Un en-tête d'abord : la plupart des morceaux voisins s'arrêtent là.
        let mut debut = [0u8; ENTETE];
        let decalage = (adresse - m.adresse) as usize;
        let taille = m.taille.checked_sub(decalage).filter(|&n| n >= ENTETE).ok_or("trop court pour un tampon de sommets")?;
        if !self.monde.lire(m.jeu + decalage, &mut debut) {
            return Err("une page n'est pas lisible".to_owned());
        }
        let entete = Entete::lire(&debut, taille)?;
        let tout = self.octets(m)?;
        let b = &tout[decalage..];
        if b[..ENTETE] != debut {
            return Err("changé pendant la lecture".to_owned());
        }
        let tient = entete.tient(taille);
        // Ses petits blocs : ceux dont le dernier sommet est le plus près du sien, et jamais au-delà.
        let mut blocs: Option<(Blocs, Etendue, Vec<u8>, usize)> = None;
        for &brut in bruts {
            let Some(e) = self.monde.morceau(brut).filter(|e| e.rang != m.rang) else { continue };
            let Ok(octets) = self.octets(&e) else { continue };
            let debut = (brut - e.adresse) as usize;
            let Some(Ok(lus)) = octets.get(debut..).map(Blocs::lire) else { continue };
            // Pris autour de la tête sans être dessinés, deux tampons ne vont ensemble que si l'un montre tout l'autre.
            let vont = lus.sommets <= tient && (!pas_dessine || tient - lus.sommets < 4);
            if vont && blocs.as_ref().is_none_or(|(avant, ..)| avant.sommets < lus.sommets) {
                blocs = Some((lus, e, octets, debut));
            }
        }
        let nombre = blocs.as_ref().map_or(tient, |(lus, ..)| lus.sommets);
        let bornes = entete.bornes(b, nombre).ok_or("ses positions ne se lisent pas")?;
        if dans.is_some_and(|tete| !milieu_dans(bornes, tete)) {
            return Ok(None);
        }
        let (fichier, ligne) = self.fichier(m, &tout, "sommets", n, "")?;
        let mut lignes = vec![ligne];
        let mut corps = format!("sommets={fichier}");
        if decalage != 0 {
            let _ = write!(corps, " decalage={decalage}");
        }
        if let Some((_, e, octets, debut)) = &blocs {
            let (fichier, ligne) = self.fichier(e, octets, "blocs", n, "")?;
            lignes.push(ligne);
            let _ = write!(corps, " blocs={fichier}");
            if *debut != 0 {
                let _ = write!(corps, " decalage_blocs={debut}");
            }
        }
        let flux = |i: usize| format!("{},{},{}", entete.flux[i].format, entete.flux[i].pas, entete.flux[i].place);
        let nombres = |b: Boite| b.iter().flatten().map(|x| format!("{x:.6}")).collect::<Vec<_>>().join(",");
        let _ = write!(
            corps,
            " nombre={nombre} triangles={} position={},{},{} normale={} uv0={} couleur={} boite={}",
            blocs.as_ref().map_or(0, |(lus, ..)| lus.triangles),
            entete.format.mot(),
            entete.flux[POSITIONS].pas,
            entete.flux[POSITIONS].place,
            flux(NORMALES),
            flux(UV),
            flux(COULEURS),
            nombres(bornes)
        );
        // Tous les flux, par leur mot de l'en-tête : ceux qu'on ne nomme pas peuvent servir aussi.
        let tous = (0..entete.flux.len()).filter(|&i| entete.flux[i].pas != 0).map(|i| format!("{i}:{}", flux(i)));
        let _ = write!(corps, " flux={}", tous.collect::<Vec<_>>().join(";"));
        lignes.retain(|l| !l.is_empty());
        Ok(Some((Maillage { n, morceau: *m, blocs: blocs.map(|(_, e, ..)| e.rang), genre, bornes, corps }, lignes)))
    }

    fn dire_maillage(&mut self, i: usize, vu: Option<&Rencontre>, par: &str) -> io::Result<()> {
        let m = &self.maillages[i];
        let (genre, n) = (m.genre.mot(), m.n);
        let mut ligne = format!("maillage n={n} genre={genre} par={par}");
        if let Some(r) = vu {
            let _ = write!(ligne, " {}", r.plan.mots());
            if let Some((peau, _)) = r.textures.iter().find(|(nom, _)| self.peaux.contains(nom)) {
                let _ = write!(ligne, " texture={}", en_clair(*peau));
            }
            if let Some(p) = r.personnage {
                let _ = write!(ligne, " personnage={p}");
            }
            if !r.textures.is_empty() {
                let noms: Vec<_> = r.textures.iter().take(32).map(|(nom, _)| en_clair(*nom)).collect();
                let _ = write!(ligne, " textures={}", noms.join(","));
            }
        }
        let _ = write!(ligne, " {}", m.corps);
        tracing::info!("relevé de tête (HNH) : maillage {n}, {genre} ({par}) : {}", m.corps);
        self.dire(ligne).map(drop)
    }

    /// Une matière de plus sur un maillage connu : les yeux, ou les dents, peuvent avoir les mêmes sommets que la peau.
    fn dire_matiere(&mut self, i: usize, r: &Rencontre) -> io::Result<()> {
        if r.textures.is_empty() {
            return Ok(());
        }
        let noms: Vec<_> = r.textures.iter().take(32).map(|(nom, _)| en_clair(*nom)).collect();
        self.dire(format!("matiere maillage={} {} textures={}", self.maillages[i].n, r.plan.mots(), noms.join(","))).map(drop)
    }

    /// Ce que le jeu a créé avec la tête `i`, puis ce que son personnage dessine au même endroit.
    fn entourer(&mut self, i: usize) -> io::Result<()> {
        let (tete, bornes) = (self.maillages[i].morceau, self.maillages[i].bornes);
        if self.entourees.insert(tete.rang) {
            let voisins = self.monde.voisins(&tete);
            let bruts: Vec<Etendue> = voisins.iter().filter(|e| !self.est_sommets(e)).copied().collect();
            for m in voisins.iter().filter(|e| !bruts.contains(e)) {
                // Les tampons d'un maillage sont créés l'un près de l'autre.
                let mut proches = bruts.clone();
                proches.sort_by_key(|e| e.rang.abs_diff(m.rang));
                let proches: Vec<u64> = proches.iter().take(12).map(|e| e.adresse).collect();
                self.maillage(m.adresse, &proches, Genre::Voisin, None, Some(bornes), RESSOURCE)?;
            }
        }
        let vues: Vec<Rencontre> = self.recents.iter().filter(|r| self.meme_personnage(r) == Some(i)).cloned().collect();
        for r in vues {
            self.maillage(r.sommets, &r.bruts, Genre::Voisin, Some(&r), Some(bornes), "personnage")?;
        }
        Ok(())
    }

    fn est_sommets(&self, m: &Etendue) -> bool {
        let mut debut = [0u8; ENTETE];
        !m.ecrit && m.taille >= ENTETE && self.monde.lire(m.jeu, &mut debut) && Entete::lire(&debut, m.taille).is_ok()
    }

    /// La tête du personnage que ce dessin montre, si elle vient d'être vue.
    fn meme_personnage(&self, r: &Rencontre) -> Option<usize> {
        let p = r.personnage?;
        self.tetes.iter().rev().find(|t| t.0 == p && t.1.abs_diff(r.image) <= ENSEMBLE).map(|t| t.2)
    }

    fn dessin(&mut self, d: Dessin) -> io::Result<()> {
        self.comptes.dessins += 1;
        self.comptes.places += d.places.len() as u64;
        let mut textures: Vec<(Nom, u32)> = Vec::new();
        for &place in &d.places {
            if let Some(nom) = self.monde.texture(d.tas, place)
                && !textures.iter().any(|t| t.0 == nom)
            {
                textures.push((nom, place));
                if self.comptes.textures.len() < 65_536 {
                    self.comptes.textures.insert(nom);
                }
            }
        }
        let r = Rencontre { plan: d.plan, image: d.image, sommets: d.sommets, bruts: d.bruts, personnage: d.personnage, textures };
        let peau = r.textures.iter().find(|(nom, _)| self.peaux.contains(nom)).copied();
        if let Some((nom, place)) = peau {
            if !self.peau_vue {
                self.peau_vue = true;
                let ms = self.debut.elapsed().as_millis();
                self.dire(format!("texture nom={} indice={place} t={ms}", en_clair(nom)))?;
            }
            if let Some(i) = self.maillage(r.sommets, &r.bruts, Genre::Tete, Some(&r), None, "peau")? {
                self.premiere_tete.get_or_insert_with(Instant::now);
                if let Some(p) = r.personnage {
                    if self.tetes.len() == 64 {
                        self.tetes.pop_front();
                    }
                    self.tetes.push_back((p, r.image, i));
                }
                self.entourer(i)?;
            }
        } else if let Some(i) = self.meme_personnage(&r) {
            let bornes = self.maillages[i].bornes;
            self.maillage(r.sommets, &r.bruts, Genre::Voisin, Some(&r), Some(bornes), "personnage")?;
        }
        if let Some(i) = self.maillage_de(r.sommets) {
            self.dire_matiere(i, &r)?;
        }
        if self.recents.len() == RECENTS {
            self.recents.pop_front();
        }
        self.recents.push_back(r);
        Ok(())
    }

    // ---- Les calculs.

    fn calcul(&mut self, c: Calcul) -> io::Result<()> {
        self.comptes.calculs += 1;
        /// Une vue du calcul : son registre, son adresse, ses octets, son pas.
        struct Lue {
            place: String,
            adresse: u64,
            octets: u64,
            pas: u32,
            ecrite: bool,
        }
        let mut vues: Vec<Lue> = Vec::new();
        for &(i, adresse, octets) in &c.vues {
            let Some(v) = c.plan.vues.get(i) else { continue };
            let place = format!("{}{}", if v.ecrite { 'u' } else { 't' }, v.registre);
            vues.push(Lue { place, adresse, octets, pas: v.pas, ecrite: v.ecrite });
        }
        // La peau nomme ses sommets par leur place dans le tas ; les autres mots de ses constantes n'en sont pas une.
        for &place in &c.places {
            if let Some(adresse) = self.monde.tampon(c.tas, place)
                && self.maillage_de(adresse).is_some()
            {
                vues.push(Lue { place: "tas".to_owned(), adresse, octets: 0, pas: 1, ecrite: false });
            }
        }
        let Some(i) = vues.iter().filter(|v| !v.ecrite).find_map(|v| self.maillage_de(v.adresse)) else {
            // Une tête que rien ne nomme encore.
            if c.plan.nom.contains(FORMES)
                && self.lots < LOTS
                && let Some(repos) = vues.iter().find(|v| v.place == format!("t{AU_REPOS}"))
                && (self.candidats.len() < 256 || self.candidats.contains_key(&repos.adresse))
            {
                let bruts = vues.iter().filter(|v| !v.ecrite && v.adresse != repos.adresse).map(|v| v.adresse).collect();
                self.candidats.entry(repos.adresse).or_insert((0, bruts)).0 += 1;
                self.premier_candidat.get_or_insert_with(Instant::now);
            }
            return Ok(());
        };
        let (n, siens) = (self.maillages[i].n, [Some(self.maillages[i].morceau.rang), self.maillages[i].blocs]);
        for v in vues {
            let morceau = self.monde.morceau(v.adresse);
            let ou = if morceau.is_some_and(|m| !m.ecrit) { "jeu" } else { "carte" };
            // Les tampons du moment changent d'adresse à chaque image : une ligne par vue, pas une par adresse.
            if !self.dites.insert(format!("{n} {} {}", c.plan.empreinte, v.place)) {
                continue;
            }
            self.dire(format!(
                "lien maillage={n} programme={} nom={} place={} adresse={:#x} taille={} pas={} octets={ou}",
                c.plan.empreinte, c.plan.nom, v.place, v.adresse, v.octets, v.pas
            ))?;
            // Ce qu'un calcul du visage lit de plus que les sommets et les blocs : les formes, ou ce qui les range.
            if let Some(m) = morceau.filter(|m| c.plan.visage() && !v.ecrite && !m.ecrit && !siens.contains(&Some(m.rang))) {
                let plus = format!(" pas={} place={} nom={}", v.pas, v.place, c.plan.nom);
                match self.octets(&m).map_err(str::to_owned).and_then(|b| self.fichier(&m, &b, "formes", n, &plus)) {
                    Ok((_, ligne)) if ligne.is_empty() => {}
                    Ok((_, ligne)) => {
                        self.dire(ligne)?;
                    }
                    Err(raison) => self.refus(v.adresse, &raison)?,
                }
            }
        }
        Ok(())
    }

    /// Les têtes que seul le calcul des formes a montrées, les plus souvent vues d'abord.
    fn candidats(&mut self) -> io::Result<()> {
        (self.premier_candidat, self.lots) = (None, self.lots + 1);
        let mut trouves: Vec<_> = self.candidats.drain().collect();
        trouves.sort_by_key(|(adresse, (fois, _))| (std::cmp::Reverse(*fois), *adresse));
        tracing::warn!(
            "relevé de tête (HNH) : aucun dessin ne nomme la peau cherchée ; les {} maillages que le calcul des formes de visage a montrés sont écrits comme candidats",
            trouves.len().min(CANDIDATS)
        );
        for (adresse, (_, mut bruts)) in trouves.into_iter().take(CANDIDATS) {
            let vu = self.recents.iter().rev().find(|r| r.sommets == adresse).cloned();
            bruts.extend(vu.iter().flat_map(|r| r.bruts.iter().copied()));
            self.maillage(adresse, &bruts, Genre::Candidat, vu.as_ref(), None, "formes")?;
        }
        Ok(())
    }

    /// Ce qui se fait avec le temps ; vrai quand le relevé est fini.
    fn battre(&mut self, maintenant: Instant) -> io::Result<bool> {
        if self.premiere_tete.is_none() {
            if self.premier_candidat.is_some_and(|t| maintenant.saturating_duration_since(t) >= SANS_PEAU) {
                self.candidats()?;
            }
            if maintenant >= self.prochain_point {
                self.prochain_point = maintenant + Duration::from_secs(60);
                self.point();
            }
        }
        let assez = self.premiere_tete.is_some_and(|t| maintenant.saturating_duration_since(t) >= APRES);
        Ok(assez || self.plein || self.maillages.len() >= MAILLAGES)
    }

    fn point(&self) {
        let c = &self.comptes;
        tracing::info!(
            "relevé de tête (HNH) : {} dessins et {} calculs de personnage regardés, {} places de texture lues, {} textures nommées ; {} maillages, {} fichiers, {:.1} Mo ; la peau {}",
            c.dessins,
            c.calculs,
            c.places,
            c.textures.len(),
            self.maillages.len(),
            self.fichiers.len(),
            self.octets as f64 / 1e6,
            if self.peau_vue { "est trouvée" } else { "n'est pas encore passée" }
        );
    }

    fn finir(&mut self) -> io::Result<()> {
        self.point();
        self.dire(format!("fin maillages={} tampons={} octets={}", self.maillages.len(), self.fichiers.len(), self.octets)).map(drop)
    }
}

/// Lit ce qui arrive jusqu'à la fin du relevé, ou de ceux qui envoient.
fn noter<M: Monde>(releve: &mut Releve<M>, arrivee: &Receiver<Vu>) -> io::Result<()> {
    loop {
        match arrivee.recv_timeout(Duration::from_secs(5)) {
            Ok(vu) => releve.vu(vu)?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return releve.finir(),
        }
        if releve.battre(Instant::now())? {
            return releve.finir();
        }
    }
}

/// Le relevé est écrit, ou arrêté par une faute : plus rien n'est regardé.
static FINI: AtomicBool = AtomicBool::new(false);

fn envoi() -> Option<&'static SyncSender<Vu>> {
    static ENVOI: OnceLock<Option<SyncSender<Vu>>> = OnceLock::new();
    ENVOI
        .get_or_init(|| {
            let dossier = std::env::var_os("LARP_HNH_RELEVE_TETE").filter(|d| !d.is_empty()).map(PathBuf::from)?;
            let peaux = std::env::var("LARP_HNH_RELEVE_TETE_PEAU").ok().filter(|p| !p.trim().is_empty());
            lancer(Moteur, &dossier, peaux.as_deref().unwrap_or(PEAU))
        })
        .as_ref()
}

fn lancer(monde: impl Monde + Send + 'static, dossier: &Path, peaux: &str) -> Option<SyncSender<Vu>> {
    let noms: Vec<Nom> = peaux.split(',').filter_map(nom).collect();
    if noms.len() != peaux.split(',').count() {
        tracing::warn!("relevé de tête (HNH) : « {peaux} » n'est pas une suite de noms de textures ; pas de relevé");
        return None;
    }
    let mut releve = match Releve::ouvrir(monde, dossier, noms) {
        Ok(releve) => releve,
        Err(e) => {
            tracing::warn!("relevé de tête (HNH) : {} ne s'ouvre pas ({e}) ; pas de relevé", dossier.display());
            return None;
        }
    };
    tracing::info!("relevé de tête (HNH) : cherche la peau {peaux}, écrit dans {}", releve.dossier.display());
    let (envoi, arrivee) = sync_channel(ATTENTE);
    std::thread::Builder::new()
        .name("hnh-releve-tete".into())
        .spawn(move || {
            crate::host::background_thread(true);
            if let Err(e) = noter(&mut releve, &arrivee) {
                tracing::warn!("relevé de tête (HNH) : arrêté ({e})");
            }
            FINI.store(true, Relaxed);
        })
        .ok()?;
    Some(envoi)
}

/// Un relevé est demandé et n'est pas fini.
#[inline]
pub(super) fn marche() -> bool {
    envoi().is_some() && !FINI.load(Relaxed)
}

#[cfg(test)]
mod tests;
