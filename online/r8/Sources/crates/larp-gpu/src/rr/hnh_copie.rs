//! HNH : les reflets du jeu, gardés au moment où il les lit (`LARP_HNH_REFLETS_MOUVEMENT=1`, `LARP_HNH_REFLETS_DISTANCE=1`).
//!
//! Ce que chaque reflet a touché (mot 16 de la table de `71883e40620a567a`) ne vit que le temps de ce calcul. Le jeu reprend ensuite
//! cette mémoire pour autre chose, et remet la texture à l'état « indéfini ». Elle était lue au DLSS, bien plus tard : dans une partie de
//! 130 minutes (30 déc. 2026), 2,3 % seulement des images ont été servies, et rien ne disait que son contenu était encore le bon.
//!
//! [`garder`] la recopie dans une texture à nous, dans la liste du jeu, juste avant ce calcul. La carte s'apprête à l'y lire, donc son
//! état permet aussi la copie (`crate::barriers` : ce que les programmes du jeu lisent, nos copies le lisent) : aucune barrière n'est
//! posée sur elle, seulement sur la nôtre.
//!
//! La bonne image. Plusieurs fils écrivent les listes du jeu, sans ordre entre elles ; la carte les reçoit dans l'ordre du jeu. C'est
//! donc à l'envoi ([`envoyee`]) qu'on sait quelle copie un DLSS trouvera : la dernière partie, et partie depuis le DLSS d'avant.
//! - C'est celle qu'on croyait : rien à faire.
//! - C'en est une autre : les nombres du programme (les caméras) deviennent les siens, avant que la carte les lise.
//! - Il n'y en a pas de neuve : le programme n'en lit aucune et rend les vecteurs ordinaires. Jamais la copie d'une autre image.
//!
//! À l'envoi, l'état de chaque texture est exact aussi. Une ligne par minute dit donc dans lequel Ray Reconstruction trouve ce qu'il lit
//! du jeu (albédo, normales, profondeur...), et celui de la texture d'origine, à la copie puis au DLSS : de quoi prouver ou démentir ce
//! qui est dit ci-dessus.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::Interface;

use super::hnh_guides;
use super::hnh_mouvement::{self, Cameras, DuJeu, Image, MOTS};
use crate::barriers;
use crate::host::HostList;
use crate::resource::HostTexture;

/// Les reflets du jeu servent à quelque chose : un des deux réglages le demande.
pub(super) fn voulue() -> bool {
    hnh_mouvement::mouvement() || hnh_guides::reflets()
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Notre exemplaire de ce que les reflets ont touché. `serie` : le numéro de la copie qui l'a rempli.
#[derive(Clone, Debug)]
pub(super) struct Gardee {
    pub(super) serie: u64,
    pub(super) texture: ID3D12Resource,
    pub(super) taille: [u32; 2],
    pub(super) format: DXGI_FORMAT,
}
// SAFETY: une ressource D3D12 se partage entre les fils.
unsafe impl Send for Gardee {}

/// Le dernier calcul du jeu qui a lu ses reflets, et ce qu'on en a gardé.
#[derive(Clone)]
pub(super) struct Calcul {
    /// L'image en cours quand il a été écrit ([`hnh_guides::de_cette_image`]).
    image: u64,
    liste: u64,
    source: usize,
    pub(super) gardee: Result<Gardee, &'static str>,
    pub(super) cameras: Option<DuJeu>,
}

static DERNIER: Mutex<Option<Calcul>> = Mutex::new(None);
static SERIE: AtomicU64 = AtomicU64::new(0);

/// Le jeu va lire ses reflets : son calcul est posé dans `list`, il ne manque que l'ordre de le faire. Garde la texture `source` qu'il y
/// lit. Vrai si une copie vient d'être écrite. Appelé par `draw.rs`.
pub(crate) fn garder(list: &HostList, source: Option<usize>) -> bool {
    let cameras = hnh_mouvement::prendre_les_cameras();
    let (image, liste) = (crate::queue::presented() + 1, list.id());
    // Le jeu peut faire ce calcul en plusieurs morceaux : une copie suffit.
    let deja = |c: &Calcul| c.liste == liste && Some(c.source) == source && c.gardee.is_ok();
    if verrou(&DERNIER).as_ref().is_some_and(deja) {
        return false;
    }
    let prise = source.ok_or("le jeu ne lit pas ses reflets la ou on les attend").and_then(|s| prendre(list, s));
    let faite = prise.is_ok();
    let gardee = prise.map(|(g, du_jeu)| {
        let copie = Copie { serie: g.serie, texture: g.texture.as_raw() as usize, cameras };
        suivre(liste, Porte::Copie(copie, Some((du_jeu, list.etats_notes()))));
        g
    });
    *verrou(&DERNIER) = Some(Calcul { image, liste, source: source.unwrap_or(0), gardee, cameras });
    faite
}

fn prendre(list: &HostList, adresse: usize) -> Result<(Gardee, Arc<HostTexture>), &'static str> {
    const LUE_PAR_UN_CALCUL: u32 = 0x40;
    let tenue = crate::resource::held_texture(adresse).ok_or("la texture des reflets du jeu n'existe plus")?;
    let source = crate::resource::host_copy(tenue.get()).ok_or("la texture des reflets du jeu n'est pas sur la carte")?;
    let device = &crate::host::host().ok_or("pas de carte")?.device;
    // Le même usage que le calcul du jeu : la liste tient la texture jusqu'à ce que la carte ait fini.
    list.uses(tenue.get(), &source, LUE_PAR_UN_CALCUL);
    copier(list, device, &source).map(|gardee| (gardee, source))
}

/// Écrit la copie de `source` dans `list`. Rien n'y est écrit si elle est refusée.
fn copier(list: &HostList, device: &ID3D12Device, source: &HostTexture) -> Result<Gardee, &'static str> {
    if list.compute {
        return Err("le jeu lit ses reflets sur l'autre file de la carte");
    }
    // SAFETY: une ressource vivante.
    let d = unsafe { source.texture.GetDesc() };
    let plate = d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D && d.SampleDesc.Count == 1 && source.shape() == [1, 1, 1];
    let format = hnh_mouvement::forme(d.Format, &hnh_mouvement::TOUCHES).filter(|_| plate && source.rest().is_none());
    let format = format.ok_or("la texture des reflets du jeu n'a pas la forme attendue")?;
    let taille = [d.Width as u32, d.Height];
    let texture = exemplaire(device, taille, format).ok_or("pas de memoire pour garder les reflets")?;
    list.keep(&texture);
    // D'abord les barrières du jeu encore en attente : ce sont elles qui rendent sa texture lisible ici.
    list.note_gpu_commands(|| true);
    crate::cardzones::own(list, "layer: HNH reflection hits kept");
    let [ecrire, lire] = barriers::around(&texture, barriers::WHOLE, barriers::LAYOUT_SHADER_RESOURCE, barriers::ACCESS_COPY_DEST);
    barriers::record_textures(&list.list, &[ecrire]);
    // SAFETY: une liste ouverte ; deux textures qu'elle tient, de même taille, dont les formats sont de la même famille.
    unsafe { list.list.CopyResource(&texture, &source.texture) };
    barriers::record_textures(&list.list, &[lire]);
    Ok(Gardee { serie: SERIE.fetch_add(1, Relaxed) + 1, texture, taille, format })
}

struct Exemplaire(Option<([u32; 2], DXGI_FORMAT, ID3D12Resource)>);
// SAFETY: une ressource D3D12 se partage entre les fils ; atteinte sous le verrou.
unsafe impl Send for Exemplaire {}
static EXEMPLAIRE: Mutex<Exemplaire> = Mutex::new(Exemplaire(None));

/// Notre texture (17 Mo en 1968 x 1104), faite une fois et refaite si le jeu change la taille ou le format de la sienne. Une seule
/// suffit : la carte y copie une image, la lit au DLSS, puis y copie la suivante, sur la même file.
fn exemplaire(device: &ID3D12Device, taille: [u32; 2], format: DXGI_FORMAT) -> Option<ID3D12Resource> {
    let mut garde = verrou(&EXEMPLAIRE);
    if let Some((t, f, texture)) = &garde.0
        && (*t, *f) == (taille, format)
    {
        return Some(texture.clone());
    }
    garde.0 = None;
    let texture = super::convert::create_texture(device, taille, format).ok()?;
    hnh_guides::dire("la texture ou les reflets sont gardes est faite", &texture);
    garde.0 = Some((taille, format, texture.clone()));
    Some(texture)
}

pub(super) fn liberer() {
    let parti = (verrou(&EXEMPLAIRE).0.take(), verrou(&DERNIER).take());
    drop(parti);
}

/// Le dernier calcul du jeu sur ses reflets, s'il est de cette image ou de celle d'avant : l'envoi dira ce que la carte trouve vraiment.
pub(super) fn dernier(maintenant: u64) -> Option<Calcul> {
    verrou(&DERNIER).clone().filter(|c| hnh_guides::de_cette_image(c.image, maintenant))
}

/// La distance de chaque reflet (`LARP_HNH_REFLETS_DISTANCE`) est le premier nombre de la même texture. Chaque copie sert à un seul DLSS.
pub(super) fn distance(list: &HostList, maintenant: u64) -> Option<ID3D12Resource> {
    static LUE: AtomicU64 = AtomicU64::new(0);
    let Gardee { serie, texture, .. } = dernier(maintenant)?.gardee.ok()?;
    if LUE.swap(serie, Relaxed) == serie {
        return None;
    }
    list.keep(&texture);
    hnh_guides::dire("la vraie distance des reflets est donnee", &texture);
    Some(texture)
}

// ----- Les nombres du programme, encore modifiables quand la liste est fermée -----

const PLACES: usize = 16;
const PAS: usize = 256;

struct Nombres {
    tampon: ID3D12Resource,
    debut: *mut u8,
    /// Le jeton d'une place est tenu aussi par la liste qui la lit, jusqu'à ce que la carte ait fini.
    jetons: [Arc<()>; PLACES],
}
// SAFETY: un tampon laissé ouvert tant qu'il vit, chaque place écrite par qui en tient le jeton.
unsafe impl Send for Nombres {}
static NOMBRES: Mutex<Option<Nombres>> = Mutex::new(None);

/// Un tampon que le processeur écrit et que la carte lit, ouvert pour de bon, et où l'écrire.
fn montant(device: &ID3D12Device, octets: u64) -> Option<(ID3D12Resource, *mut u8)> {
    let tas = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
    let forme = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..crate::poolheap::buffer_desc(octets) };
    let (mut tampon, mut debut) = (None::<ID3D12Resource>, std::ptr::null_mut());
    // SAFETY: une création simple, puis notre tampon ouvert.
    unsafe {
        device.CreateCommittedResource(&tas, D3D12_HEAP_FLAG_NONE, &forme, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut tampon).ok()?;
        tampon.as_ref()?.Map(0, None, Some(&mut debut)).ok()?;
    }
    let tampon = tampon?;
    crate::hostmem::committed(crate::hostmem::Pool::RayReconstruction, &tas, &tampon);
    Some((tampon, debut.cast()))
}

/// Une place pour les nombres d'une image : `lire` est son adresse pour la carte.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    ecrire: *mut u32,
    pub(super) lire: u64,
}

impl Place {
    pub(super) fn poser(&self, mots: &[u32; MOTS]) {
        const { assert!(MOTS * 4 <= PAS) };
        // SAFETY: la place est à la liste qui l'a prise, et la carte ne la lit qu'après l'envoi de cette liste.
        unsafe { std::ptr::copy_nonoverlapping(mots.as_ptr(), self.ecrire, MOTS) };
    }
}

/// Une place que la carte ne lit plus, tenue par `list`. `None` : toutes sont prises.
pub(super) fn place(list: &HostList, device: &ID3D12Device) -> Option<Place> {
    let (place, jeton) = {
        let mut nombres = verrou(&NOMBRES);
        if nombres.is_none() {
            let (tampon, debut) = montant(device, (PLACES * PAS) as u64)?;
            *nombres = Some(Nombres { tampon, debut, jetons: std::array::from_fn(|_| Arc::new(())) });
        }
        let n = nombres.as_ref()?;
        let i = n.jetons.iter().position(|j| Arc::strong_count(j) == 1)?;
        std::sync::atomic::fence(Ordering::Acquire);
        // SAFETY: `i` est une des places du tampon.
        let (ecrire, lire) = unsafe { (n.debut.add(i * PAS), n.tampon.GetGPUVirtualAddress() + (i * PAS) as u64) };
        (Place { ecrire: ecrire.cast(), lire }, n.jetons[i].clone())
    };
    list.hold(Box::new(jeton));
    Some(place)
}

// ----- À l'envoi, dans l'ordre du jeu -----

/// Une copie, et les caméras que le jeu donnait au même calcul.
#[derive(Clone)]
struct Copie {
    serie: u64,
    texture: usize,
    cameras: Option<DuJeu>,
}

/// Le programme des reflets d'un DLSS, prêt pour la copie `serie`.
#[derive(Clone, Copy)]
pub(super) struct Lecture {
    pub(super) serie: u64,
    pub(super) texture: usize,
    pub(super) place: Place,
    pub(super) mots: [u32; MOTS],
    pub(super) render: [u32; 2],
    pub(super) image: Image,
}

impl Lecture {
    /// Ce que ses nombres doivent devenir, la carte trouvant `trouvee` : rien (`Ok(None)`) si c'est la copie prévue.
    fn nombres(&self, trouvee: Option<&Copie>) -> Result<Option<[u32; MOTS]>, &'static str> {
        let copie = trouvee.ok_or("aucune copie neuve a l'envoi, les vecteurs ordinaires sont donnes")?;
        if copie.serie == self.serie {
            return Ok(None);
        }
        if copie.texture != self.texture {
            return Err("les reflets gardes viennent de changer de taille");
        }
        let (vue, deux) = copie.cameras.as_ref().ok_or("la camera de cette image n'est pas connue")?;
        let cameras = Cameras::de(vue, deux, self.image.plans, self.image.inversee)?;
        Ok(Some(cameras.mots(self.render, self.image.echelle)))
    }
}

/// Un DLSS : ce que son programme des reflets y lit, et les textures du jeu que Ray Reconstruction y lit. `notes` : combien d'états du
/// jeu sa liste portait à cet endroit.
#[derive(Default)]
struct Dlss {
    lecture: Option<Lecture>,
    lues: Vec<(&'static str, Arc<HostTexture>)>,
    notes: usize,
}

/// Ce qu'une liste pas encore envoyée porte de nous.
enum Porte {
    /// Et la texture du jeu, avec le nombre d'états que la liste portait à cet endroit.
    Copie(Copie, Option<(Arc<HostTexture>, usize)>),
    Dlss(Dlss),
}

struct Envois {
    en_route: Vec<(u64, Porte)>,
    /// La dernière copie partie. `passee` : un DLSS est parti depuis, elle est donc d'une image d'avant.
    derniere: Option<Copie>,
    passee: bool,
    minute: Minute,
}
// SAFETY: des textures et des adresses qui se partagent entre les fils, atteintes sous le verrou.
unsafe impl Send for Envois {}

static ENVOIS: Mutex<Envois> = Mutex::new(Envois::neufs());
/// Combien de [`Envois::en_route`] : zéro sans le réglage, et le reste n'est alors jamais regardé.
static EN_ROUTE: AtomicUsize = AtomicUsize::new(0);
/// Une liste que le jeu jette ne part jamais : au-delà, la plus vieille s'en va.
const AU_PLUS: usize = 64;

impl Envois {
    const fn neufs() -> Envois {
        Envois { en_route: Vec::new(), derniere: None, passee: false, minute: Minute::neuve() }
    }

    fn ajouter(&mut self, liste: u64, porte: Porte) {
        if self.en_route.len() >= AU_PLUS {
            self.en_route.remove(0);
        }
        self.en_route.push((liste, porte));
    }

    /// Ce que porte la liste `id`, qui part, dans l'ordre où elle le porte.
    fn de(&mut self, id: u64) -> Vec<Porte> {
        if !self.en_route.iter().any(|(liste, _)| *liste == id) {
            return Vec::new();
        }
        let (siens, autres): (Vec<_>, Vec<_>) = std::mem::take(&mut self.en_route).into_iter().partition(|(liste, _)| *liste == id);
        self.en_route = autres;
        siens.into_iter().map(|(_, porte)| porte).collect()
    }

    fn copie(&mut self, copie: Copie) {
        self.minute.copies += 1;
        (self.derniere, self.passee) = (Some(copie), false);
    }

    /// Un DLSS part : la copie qu'il trouve, si elle est de son image.
    fn dlss(&mut self) -> Option<Copie> {
        let passee = std::mem::replace(&mut self.passee, true);
        self.derniere.clone().filter(|_| !passee)
    }
}

fn suivre(liste: u64, porte: Porte) {
    let mut envois = verrou(&ENVOIS);
    envois.ajouter(liste, porte);
    EN_ROUTE.store(envois.en_route.len(), Relaxed);
}

/// Ray Reconstruction va passer dans `list`, qu'il serve ou non.
pub(super) fn passage(list: &HostList) {
    if voulue() {
        suivre(list.id(), Porte::Dlss(Dlss::default()));
    }
}

/// Le passage en cours de `list` ([`passage`]).
fn au_passage(list: &HostList, faire: impl FnOnce(&mut Dlss)) {
    let id = list.id();
    let mut envois = verrou(&ENVOIS);
    let en_cours = envois.en_route.iter_mut().rev().find_map(|(liste, porte)| match porte {
        Porte::Dlss(dlss) if *liste == id => Some(dlss),
        _ => None,
    });
    if let Some(dlss) = en_cours {
        faire(dlss);
    }
}

/// Le programme des reflets est écrit dans `list` : l'envoi vérifiera sa copie.
pub(super) fn lire(list: &HostList, lecture: Lecture) {
    au_passage(list, |d| d.lecture = Some(lecture));
}

/// Les textures du jeu que Ray Reconstruction lit ici, par leur adresse, et la source de nos copies.
pub(super) fn lues(list: &HostList, maintenant: u64, textures: &[(&'static str, usize)]) {
    if !voulue() {
        return;
    }
    let source = dernier(maintenant).map(|c| ("reflets au DLSS", c.source));
    let lues: Vec<_> = textures
        .iter()
        .copied()
        .chain(source)
        .filter_map(|(nom, adresse)| Some((nom, crate::resource::host_copy(crate::resource::held_texture(adresse)?.get())?)))
        .collect();
    let notes = list.etats_notes();
    au_passage(list, |d| (d.lues, d.notes) = (lues, notes));
}

/// `list` part vers la carte, dans l'ordre du jeu, et ses propres états ne comptent pas encore. Appelé par `host.rs`.
#[inline(always)]
pub(crate) fn envoyee(list: &HostList) {
    if EN_ROUTE.load(Relaxed) != 0 {
        partie(list);
    }
}

#[cold]
fn partie(list: &HostList) {
    let (mut verdicts, mut phrase) = (Vec::new(), None);
    {
        let envois = &mut *verrou(&ENVOIS);
        let siens = envois.de(list.id());
        EN_ROUTE.store(envois.en_route.len(), Relaxed);
        for porte in siens {
            match porte {
                Porte::Copie(copie, du_jeu) => {
                    if let Some((texture, notes)) = du_jeu {
                        envois.minute.etat("reflets a la copie", list.etat_a(&texture, notes));
                    }
                    envois.copie(copie);
                }
                Porte::Dlss(dlss) => {
                    for (nom, texture) in &dlss.lues {
                        envois.minute.etat(*nom, list.etat_a(texture, dlss.notes));
                    }
                    let trouvee = envois.dlss();
                    if let Some(lecture) = dlss.lecture {
                        let nombres = lecture.nombres(trouvee.as_ref());
                        match &nombres {
                            Ok(None) => {}
                            Ok(Some(mots)) => {
                                envois.minute.remises += 1;
                                lecture.place.poser(mots);
                            }
                            Err(_) => lecture.place.poser(&hnh_mouvement::sans_reflets(lecture.mots)),
                        }
                        verdicts.push(nombres.err());
                    }
                    phrase = envois.minute.image(Instant::now()).or(phrase);
                }
            }
        }
    }
    for refus in verdicts {
        match refus {
            None => super::hnh_entrees::compter(None),
            Some(pourquoi) => _ = hnh_mouvement::refuse::<()>(pourquoi),
        }
    }
    if let Some(phrase) = phrase {
        tracing::info!("Ray Reconstruction (HNH) : {phrase}");
    }
}

// ----- Une ligne par minute -----

pub(super) const UNE_MINUTE: Duration = Duration::from_secs(60);

struct Minute {
    depuis: Option<Instant>,
    images: u32,
    copies: u32,
    /// Les images où la caméra du programme a été remise à celle de la copie trouvée.
    remises: u32,
    etats: Vec<(&'static str, &'static str, u32)>,
}

/// Le nom d'un état (`crate::barriers`), du point de vue de qui veut lire la texture.
fn nom_de_l_etat(etat: Option<u32>) -> &'static str {
    match etat {
        None => "inconnu",
        Some(barriers::LAYOUT_UNDEFINED) => "indefini",
        Some(e) if barriers::holds(e, barriers::ACCESS_SHADER_RESOURCE) => "lisible",
        Some(barriers::LAYOUT_UNORDERED_ACCESS) => "en ecriture",
        Some(2) => "en rendu",
        Some(4) => "en ecriture de profondeur",
        Some(5) => "en lecture de profondeur",
        Some(barriers::LAYOUT_COPY_SOURCE | barriers::LAYOUT_COPY_DEST) => "en copie",
        Some(_) => "autre",
    }
}

impl Minute {
    const fn neuve() -> Minute {
        Minute { depuis: None, images: 0, copies: 0, remises: 0, etats: Vec::new() }
    }

    fn etat(&mut self, texture: &'static str, etat: Option<u32>) {
        let etat = nom_de_l_etat(etat);
        match self.etats.iter_mut().find(|(t, e, _)| (*t, *e) == (texture, etat)) {
            Some((.., n)) => *n += 1,
            None => self.etats.push((texture, etat, 1)),
        }
    }

    /// Une image de plus ; la phrase à dire, et tout repart de zéro, quand la minute est finie.
    fn image(&mut self, maintenant: Instant) -> Option<String> {
        self.images += 1;
        if maintenant.duration_since(*self.depuis.get_or_insert(maintenant)) < UNE_MINUTE {
            return None;
        }
        let Minute { images, copies, remises, mut etats, .. } = std::mem::replace(self, Minute::neuve());
        etats.sort_by_key(|&(texture, _, n)| (texture, std::cmp::Reverse(n)));
        let etats: Vec<String> = etats.iter().map(|(texture, etat, n)| format!("{texture} {etat} {n}")).collect();
        Some(format!(
            "reflets gardes {copies} fois pour {images} images, camera remise a l'envoi {remises} fois ; etats exacts : {}",
            etats.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests;
