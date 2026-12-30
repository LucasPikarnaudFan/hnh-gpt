//! HNH, 28 déc. 2026 : les couleurs de la scène. Coupé par défaut (`hnh_colors` du fichier de réglages, page Image du menu
//! F10, ou `LARP_HNH_COULEURS` ; `hnh_colors_strength` pour la force). 29 déc. 2026 : le style Réaliste, et l'éclat des lampes
//! (`hnh_lights`, ou `LARP_HNH_LUMIERES`), coupé lui aussi par défaut. Le même jour : l'ambiance selon le temps qu'il fait
//! (`hnh_ambiance`, ou `LARP_HNH_AMBIANCE`), coupée de même : elle s'ajoute à n'importe quel style, ou à aucun (`ambiance.rs`).
//!
//! L'image du jeu est un peu voilée : ses noirs sont gris, ses blancs ternes et jaunes, ses couleurs éteintes. Une seule passe
//! de calcul la corrige quand il la présente (`Host::present`) : le voile est retiré, le contraste posé en douceur, les
//! couleurs ternes ravivées ; les peaux et les couleurs déjà vives bougent à peine, le noir et le blanc pas du tout
//! (`regle.rs`, `shader.hlsl`).
//!
//! - **La scène seulement** : le jeu présente deux plans, la scène et son interface. La correction prend le premier, avant que
//!   le second soit posé dessus. En sortie 3840×2160 le jeu dessine l'interface dans la scène : rien n'est fait.
//! - **Une seule fois** : l'image corrigée remplace celle du jeu pour toute la suite de la présentation. La génération
//!   d'images reçoit donc la même scène dans l'image finale et dans l'image sans interface. Celle du jeu n'est jamais
//!   touchée : son historique (le DLSS) ne voit rien.
//! - **Après la courbe du jeu et après le DLSS**, donc sur une image d'écran, entre 0 et 1 : ce que le jeu a brûlé est perdu.
//!   L'éclat des lampes vient de ce qui touche presque le blanc (`halo.hlsl`), le relief et les nuits du style Réaliste de la
//!   clarté des voisins. Ces deux-là, et l'ambiance, demandent de petites images de plus ; les trois premiers styles, non : leur
//!   programme est resté le même à l'instruction près.
//! - **Elle suit la scène** : la passe compte un point sur 256, et le processeur en tire le voile, la clarté moyenne et le
//!   haut de l'image, lissés dans le temps. Un voile fixe noircirait les nuits.
//! - **Derrière ce que le jeu a envoyé** : une liste à nous sur la file graphique, comme la présentation elle-même. La file de
//!   calcul n'est attendue que si elle a encore en vol un travail qui nomme cette image (`Host::run_own_on_picture`).
//! - **`original`, ou force 0 %, sans les lampes ni l'ambiance** : la passe n'est pas exécutée, l'image du jeu est montrée
//!   telle quelle.

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::Host;
use crate::hostmem::{Pool, committed};
use crate::resource::HostTexture;
use ambiance::{Ambiance, FORCES};
pub use ambiance::{BRUME, COUVERT, FAMILLES, ORAGE, PLUIE, SOLEIL, Temps};
use passe::{PLACES, Passe, Petites, image, tas};
use regle::{AUCUN, LAMPES, MOTS, STYLES, Style, Suivi, mesurer};

mod ambiance;
mod passe;
mod regle;
#[cfg(test)]
mod tests;

/// Le style voulu : 0 l'image du jeu, puis ceux de [`STYLES`]. Et sa force, en centièmes.
static STYLE: AtomicU32 = AtomicU32::new(0);
static FORCE: AtomicU32 = AtomicU32::new(100);
/// L'éclat des lampes voulu : son rang dans [`LAMPES`].
static LUMIERES: AtomicU32 = AtomicU32::new(0);
/// L'ambiance voulue : son rang dans [`FORCES`]. Et le temps qu'il fait dans le jeu ([`Temps::en_un_mot`], 0 : inconnu).
static AMBIANCE: AtomicU32 = AtomicU32::new(0);
static TEMPS: AtomicU64 = AtomicU64::new(0);
/// Elle seule est abandonnée ; le style et les lampes continuent.
static SANS_AMBIANCE: AtomicBool = AtomicBool::new(false);

/// Ce que la dernière image a donné, pour la ligne d'état du menu.
static VU: AtomicU32 = AtomicU32::new(RIEN);
const RIEN: u32 = 0;
const ACTIF: u32 = 1;
const INTERFACE: u32 = 2;
const HDR: u32 = 3;
const AUTRE_IMAGE: u32 = 4;
/// Le temps de carte d'un passage, lissé, en microsecondes (les bits d'un `f32`).
static COUT: AtomicU32 = AtomicU32::new(0);
/// Quelque chose est encore à rendre depuis que c'est éteint.
static A_RENDRE: AtomicBool = AtomicBool::new(false);
static RENONCE: OnceLock<String> = OnceLock::new();
static ETAT: Mutex<Option<Etat>> = Mutex::new(None);

/// Une ligne du journal toutes les tant d'images.
const LIGNE: u64 = 1800;

/// Le style demandé (`None` : l'image du jeu). Pris à l'image suivante.
pub fn ask(style: Option<f64>) {
    STYLE.store(style.map_or(0, |v| v as u32).min(STYLES.len() as u32), Relaxed);
}

/// Sa force, de 0 à 1 (`None` : entière).
pub fn ask_strength(force: Option<f64>) {
    FORCE.store((force.unwrap_or(1.0) * 100.0).round().clamp(0.0, 100.0) as u32, Relaxed);
}

/// L'éclat des lampes, des phares et des néons (`None` ou 0 : celui du jeu). Il va avec tous les styles, et avec aucun.
pub fn ask_lights(lumieres: Option<f64>) {
    LUMIERES.store(lumieres.map_or(0, |v| v as u32).min(LAMPES.len() as u32 - 1), Relaxed);
}

/// L'ambiance selon le temps (`None` ou 0 : rien ; 1 réelle, 2 marquée). Elle aussi va avec tous les styles, et avec aucun.
pub fn ask_ambiance(ambiance: Option<f64>) {
    let rang = ambiance.map_or(0, |v| v as u32).min(FORCES.len() as u32 - 1);
    AMBIANCE.store(rang, Relaxed);
    if rang == 0 {
        TEMPS.store(0, Relaxed);
    }
}

/// Faut-il lire le temps qu'il fait dans le jeu ? Sinon, personne ne le lit.
pub fn ambiance_demandee() -> bool {
    AMBIANCE.load(Relaxed) != 0 && !SANS_AMBIANCE.load(Relaxed)
}

/// Le temps qu'il fait dans le jeu, à chaque image de celui-ci.
pub fn temps(temps: Temps) {
    TEMPS.store(temps.en_un_mot(), Relaxed);
}

/// Le style, sa force, l'éclat des lampes, et la force de l'ambiance ; rien si l'image du jeu ne doit pas changer.
fn voulu() -> Option<(&'static Style, f32, f32, f32)> {
    let lampes = LAMPES[LUMIERES.load(Relaxed) as usize];
    let ambiance = if ambiance_demandee() { FORCES[AMBIANCE.load(Relaxed) as usize] } else { 0.0 };
    let force = FORCE.load(Relaxed) as f32 / 100.0;
    match (STYLE.load(Relaxed) as usize).checked_sub(1).and_then(|k| STYLES.get(k)) {
        Some(style) if force != 0.0 => Some((style, force, lampes, ambiance)),
        _ => (lampes != 0.0 || ambiance != 0.0).then_some((&AUCUN, 0.0, lampes, ambiance)),
    }
}

/// Où ça en est, pour le menu F10 (74 signes au plus).
pub fn status() -> String {
    if voulu().is_none() {
        return String::new();
    }
    if RENONCE.get().is_some() {
        return "Indisponible sur cette carte : voir le journal du jeu.".into();
    }
    match VU.load(Relaxed) {
        ACTIF => format!("Actif : {:.2} ms de carte par image.", f32::from_bits(COUT.load(Relaxed)) / 1000.0),
        INTERFACE => "Sans effet en 3840x2160 : l'interface est dessinée dans l'image.".into(),
        HDR => "Sans effet en HDR : l'image garde les couleurs du jeu.".into(),
        AUTRE_IMAGE => "Sans effet sur une image de ce format.".into(),
        _ => "Actif à la prochaine image.".into(),
    }
}

/// Le temps que suit l'ambiance, pour la même ligne : dans la langue du menu, parce que c'est la phrase que le joueur lit.
pub fn ambiance_status(en: bool) -> String {
    let dit = |fr: &str, anglais: &str| if en { anglais.to_owned() } else { fr.to_owned() };
    if AMBIANCE.load(Relaxed) == 0 {
        return String::new();
    }
    if RENONCE.get().is_some() || SANS_AMBIANCE.load(Relaxed) {
        return dit("Indisponible sur cette carte : voir le journal du jeu.", "Not available on this card: see the game's log.");
    }
    match VU.load(Relaxed) {
        INTERFACE => dit(
            "Sans effet en 3840x2160 : l'interface est dessinée dans l'image.",
            "No effect at 3840x2160: the game draws its interface into the picture.",
        ),
        HDR => dit(
            "Sans effet en HDR : l'image garde les couleurs du jeu.",
            "No effect in HDR: the picture keeps the game's colours.",
        ),
        AUTRE_IMAGE => dit("Sans effet sur une image de ce format.", "No effect on a picture of this format."),
        _ => match Temps::du_mot(TEMPS.load(Relaxed)) {
            Some(temps) => temps.phrase(en),
            None => dit("Prêt : agit dès que la partie tourne.", "Ready: acts as soon as the game is running."),
        },
    }
}

fn renoncer(pourquoi: String) {
    if RENONCE.set(pourquoi.clone()).is_ok() {
        tracing::warn!("couleurs de la scène (HNH) : abandonnées, l'image du jeu est montrée telle quelle : {pourquoi}");
    }
}

/// Le format dans lequel la passe lit et écrit cette image ; rien pour une image d'une autre sorte.
fn lisible(d: &D3D12_RESOURCE_DESC, [largeur, hauteur]: [u32; 2]) -> Option<DXGI_FORMAT> {
    let simple = d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && d.Width == u64::from(largeur)
        && d.Height == hauteur
        && largeur.min(hauteur) >= 64
        && d.MipLevels == 1
        && d.DepthOrArraySize == 1
        && d.SampleDesc.Count == 1
        && d.Flags.0 & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE.0 == 0;
    let format = match d.Format {
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_TYPELESS | DXGI_FORMAT_R10G10B10A2_UNORM => DXGI_FORMAT_R10G10B10A2_UNORM,
        _ => return None,
    };
    simple.then_some(format)
}

/// Un pas de ce format : le bruit ne le dépasse pas.
fn pas(format: DXGI_FORMAT) -> f32 {
    if format == DXGI_FORMAT_R10G10B10A2_UNORM { 1.0 / 1023.0 } else { 1.0 / 255.0 }
}

/// L'image lue, gardée jusqu'à ce que notre liste ait fini, puis rendue comme le moteur rend ce que ses listes nomment.
pub(crate) struct Lue(pub(crate) Option<ID3D12Resource>);

impl Drop for Lue {
    fn drop(&mut self) {
        if let Some(image) = self.0.take() {
            crate::host::retire(image);
        }
    }
}

struct Liste {
    memoire: ID3D12CommandAllocator,
    liste: ID3D12GraphicsCommandList,
    envoi: u64,
}

struct Etat {
    fini: ID3D12Fence,
    /// Le nombre de listes envoyées : la valeur de `fini` derrière la dernière.
    envois: u64,
    listes: Vec<Liste>,
    passe: Passe,
    image: Option<([u32; 2], DXGI_FORMAT, Arc<HostTexture>)>,
    /// Les petites images des voisins : le style Réaliste et les lampes seulement.
    petites: Option<Arc<Petites>>,
    /// Ce que nomment des listes que la carte n'a peut-être pas finies.
    tenus: Vec<(u64, Box<dyn Any + Send>)>,
    suivi: Suivi,
    ambiance: Ambiance,
    avant: Option<Instant>,
    /// Le dernier relevé lu, et ses comptes.
    lu: (u64, [u32; MOTS]),
    ratees: u32,
    periode: Periode,
}

/// Ce que dit la ligne du journal : les temps de carte et de processeur depuis la précédente.
#[derive(Default)]
struct Periode {
    images: u64,
    /// Les images où la file de calcul a été attendue (`Host::run_own_on_picture`).
    attendues: u64,
    passages: u64,
    carte: f64,
    carte_plus: f64,
    processeur: f64,
}

impl Etat {
    fn neuf(host: &Host) -> Result<Etat, String> {
        // SAFETY: une création simple.
        let fini = unsafe { host.device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE) }
            .map_err(|e| format!("pas de repère de fin : {e}"))?;
        Ok(Etat {
            fini,
            envois: 0,
            listes: Vec::new(),
            passe: Passe::neuve(&host.device, host.graphics_timestamp_frequency().unwrap_or(0))?,
            image: None,
            petites: None,
            tenus: Vec::new(),
            suivi: Suivi::neuf(),
            ambiance: Ambiance::neuve(),
            avant: None,
            lu: (0, [0; MOTS]),
            ratees: 0,
            periode: Periode::default(),
        })
    }

    /// Rend ce que la carte a fini de lire ; le dernier envoi qu'elle a fini. Rien si la carte est perdue.
    fn recueillir(&mut self) -> Option<u64> {
        // SAFETY: notre repère.
        let fini = unsafe { self.fini.GetCompletedValue() };
        if fini == u64::MAX {
            return None;
        }
        self.tenus.retain(|(envoi, _)| *envoi > fini);
        Some(fini)
    }

    /// Le dernier relevé que la carte a écrit, s'il est neuf : les points comptés depuis le précédent, et son temps.
    fn relever(&mut self, fini: u64) -> Option<regle::Mesure> {
        if fini <= self.lu.0 {
            return None;
        }
        let releve = self.passe.relire(fini % PLACES);
        let points = std::array::from_fn(|k| releve.comptes[k].wrapping_sub(self.lu.1[k]));
        self.lu = (fini, releve.comptes);
        if let Some(us) = releve.microsecondes.filter(|us| *us < 100_000.0) {
            let avant = f32::from_bits(COUT.load(Relaxed));
            let lisse = if avant == 0.0 { us as f32 } else { avant + (us as f32 - avant) * 0.05 };
            COUT.store(lisse.to_bits(), Relaxed);
            self.periode.passages += 1;
            self.periode.carte += us;
            self.periode.carte_plus = self.periode.carte_plus.max(us);
        }
        mesurer(&points)
    }

    fn image(&mut self, host: &Host, taille: [u32; 2], format: DXGI_FORMAT) -> Option<Arc<HostTexture>> {
        if let Some((t, f, image)) = &self.image
            && *t == taille
            && *f == format
        {
            return Some(image.clone());
        }
        self.image = None;
        match image(&host.device, taille, format) {
            Ok(faite) => {
                committed(Pool::Sharpen, &tas(D3D12_HEAP_TYPE_DEFAULT), &faite);
                crate::host::name(&faite, || "HNH couleurs".to_owned());
                let faite = Arc::new(HostTexture::own(faite, D3D12_RESOURCE_STATE_COMMON.0 as u32));
                self.image = Some((taille, format, faite.clone()));
                Some(faite)
            }
            Err(e) => {
                renoncer(format!("pas de place pour l'image {taille:?} : {e}"));
                None
            }
        }
    }

    /// Les petites images de cette taille ; les précédentes vivent tant qu'un envoi les tient (`tenus`).
    fn petites(&mut self, host: &Host, taille: [u32; 2]) -> Option<Arc<Petites>> {
        if let Some(petites) = self.petites.as_ref().filter(|p| p.taille == taille) {
            return Some(petites.clone());
        }
        self.petites = None;
        match Petites::neuves(&host.device, taille) {
            Ok(faites) => {
                for image in faites.ressources() {
                    committed(Pool::Sharpen, &tas(D3D12_HEAP_TYPE_DEFAULT), image);
                    crate::host::name(image, || "HNH lampes".to_owned());
                }
                let faites = Arc::new(faites);
                self.petites = Some(faites.clone());
                Some(faites)
            }
            Err(e) => {
                renoncer(format!("pas de place pour les petites images de {taille:?} : {e}"));
                None
            }
        }
    }

    /// Une liste que la carte a finie, ou une neuve.
    fn liste(&mut self, host: &Host, fini: u64) -> windows::core::Result<usize> {
        if let Some(i) = self.listes.iter().position(|l| l.envoi <= fini) {
            return Ok(i);
        }
        // SAFETY: des créations simples.
        let neuve = unsafe {
            let sorte = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let memoire: ID3D12CommandAllocator = host.device.CreateCommandAllocator(sorte)?;
            let liste: ID3D12GraphicsCommandList = host.device.CreateCommandList(0, sorte, &memoire, None)?;
            liste.Close()?;
            Liste { memoire, liste, envoi: 0 }
        };
        self.listes.push(neuve);
        Ok(self.listes.len() - 1)
    }

    /// Tout ce que demande l'ambiance est-il prêt ? Les premiers appels font faire ses programmes, l'un après l'autre.
    fn ambiance_prete(&mut self) -> bool {
        let prete = match self.passe.voisins_prets() {
            Ok(true) => self.passe.ambiances_pretes(),
            attente => attente,
        };
        prete.unwrap_or_else(|pourquoi| {
            if !SANS_AMBIANCE.swap(true, Relaxed) {
                tracing::warn!("ambiance selon le temps (HNH) : abandonnée, le reste continue : {pourquoi}");
            }
            false
        })
    }

    /// La scène corrigée, envoyée à la carte ; rien si cette image doit être montrée telle quelle.
    fn passer(
        &mut self,
        host: &Host,
        scene: &HostTexture,
        taille: [u32; 2],
        format: DXGI_FORMAT,
        (style, force, lampes, ambiance): (&Style, f32, f32, f32),
    ) -> Option<Arc<HostTexture>> {
        let Some(fini) = self.recueillir() else {
            renoncer("la carte ne répond plus".to_owned());
            return None;
        };
        let envoi = self.envois + 1;
        if envoi > fini + PLACES {
            // La place est celle d'une liste que la carte n'a pas finie.
            return None;
        }
        // Tant que ses programmes se font, et si la carte les refuse : le style et les lampes sans l'ambiance.
        let ambiance = if ambiance != 0.0 && self.ambiance_prete() { ambiance } else { 0.0 };
        if force == 0.0 && lampes == 0.0 && ambiance == 0.0 {
            return None;
        }
        let voisins = style.realiste.is_some() || lampes != 0.0 || ambiance != 0.0;
        if voisins {
            match self.passe.voisins_prets() {
                Ok(true) => {}
                // Leurs programmes se font sur un autre fil : l'image du jeu en attendant.
                Ok(false) => return None,
                Err(pourquoi) => {
                    renoncer(pourquoi);
                    return None;
                }
            }
        }
        let vue = self.relever(fini);
        let secondes = self.avant.replace(Instant::now()).map_or(0.0, |avant| avant.elapsed().as_secs_f32());
        let mesure = self.suivi.avancer(vue, secondes);
        let image = self.image(host, taille, format)?;
        let mut reglage = style.constantes(force, lampes, mesure, taille, envoi as u32, pas(format));
        if ambiance != 0.0 {
            self.ambiance.avancer(Temps::du_mot(TEMPS.load(Relaxed)), secondes, self.suivi.coupe());
            self.ambiance.poser(ambiance, mesure, &mut reglage);
        } else {
            self.ambiance = Ambiance::neuve();
        }
        let petites = if voisins { Some(self.petites(host, taille)?) } else { None };
        if let Some(petites) = &petites {
            reglage.petite_inv = petites.inverse(0);
        } else {
            self.petites = None;
        }
        let choisie = self.liste(host, fini);
        let enregistree = choisie.and_then(|i| {
            let Liste { memoire, liste, .. } = &self.listes[i];
            let (lire, rendre) = crate::barriers::bracket(scene, crate::barriers::ACCESS_SHADER_RESOURCE);
            let deplacee = !lire.is_empty();
            // SAFETY: la carte a fini cette liste ; la scène est prise là où un programme peut la lire, puis rendue ; les deux
            // images sont tenues plus bas jusqu'à ce que la carte ait fini.
            unsafe {
                memoire.Reset()?;
                liste.Reset(memoire, None)?;
                crate::barriers::record_textures(liste, &lire);
                self.passe.enregistrer(
                    liste,
                    envoi % PLACES,
                    (&scene.texture, format),
                    (&image.texture, format),
                    &reglage,
                    petites.as_deref().map(|p| (p, style.realiste.is_some())),
                );
                crate::barriers::record_textures(liste, &rendre);
                liste.Close()?;
            }
            Ok((i, deplacee))
        });
        let (i, deplacee) = match enregistree {
            Ok(faite) => faite,
            Err(e) => {
                self.ratees += 1;
                if self.ratees >= 8 {
                    renoncer(format!("huit listes refusées, la dernière : {e}"));
                }
                return None;
            }
        };
        // Sans repère derrière la liste, rien de ce qu'elle nomme ne pourrait être rendu.
        match host.run_own_on_picture(&self.listes[i].liste, &self.fini, envoi, scene, deplacee) {
            Ok(attendue) => self.periode.attendues += u64::from(attendue),
            Err(e) => crate::host::fail(format_args!("couleurs de la scène (HNH) : une liste envoyée ne peut pas être suivie ({e})")),
        }
        self.envois = envoi;
        self.listes[i].envoi = envoi;
        self.tenus.push((envoi, Box::new((Lue(Some(scene.texture.clone())), image.clone(), petites))));
        if envoi == 1 {
            tracing::info!(
                style = style.nom,
                force,
                lampes,
                ambiance,
                ?taille,
                format = format.0,
                "couleurs de la scène (HNH) : première image"
            );
        }
        self.periode.images += 1;
        if self.periode.images >= LIGNE {
            let p = std::mem::take(&mut self.periode);
            tracing::info!(
                "couleurs de la scène (HNH) : {} à {:.0} %, lampes {lampes}, {}x{}, carte {:.3} ms par image (au plus {:.3}), processeur {:.3} ms, \
                 file de calcul attendue {} fois ; voile {:.4}, clarté moyenne {:.2}, haut {:.2}",
                style.nom,
                force * 100.0,
                taille[0],
                taille[1],
                p.carte / p.passages.max(1) as f64 / 1000.0,
                p.carte_plus / 1000.0,
                p.processeur / p.images as f64 / 1000.0,
                p.attendues,
                mesure.voile,
                mesure.moyenne,
                mesure.haut,
            );
            if ambiance != 0.0 {
                // L'heure du jeu et la clarté de l'image, côte à côte : de quoi trouver ses vraies heures de lever et de coucher.
                let temps = Temps::du_mot(TEMPS.load(Relaxed)).map_or_else(|| "temps inconnu".into(), |t| t.phrase(false));
                tracing::info!("ambiance selon le temps (HNH) : force {ambiance}, clarté moyenne {:.2}. {temps}", mesure.moyenne);
            }
        }
        Some(image)
    }
}

/// Les images de suite que nous n'avons pas eu à corriger, style allumé.
static SANS: AtomicU32 = AtomicU32::new(0);
/// Au bout de combien d'entre elles la grande image est rendue : pas pour un menu qui ne fait que passer.
const ATTENTE: u32 = 600;

/// Rend la grande image et les petites ; le reste (quelques kilo-octets) attend la prochaine image à corriger.
fn ranger() {
    if A_RENDRE.load(Relaxed) {
        let mut etat = ETAT.lock().unwrap_or_else(|e| e.into_inner());
        let reste = etat.as_mut().is_some_and(|e| {
            e.image = None;
            e.petites = None;
            e.ambiance = Ambiance::neuve();
            e.recueillir().is_some() && !e.tenus.is_empty()
        });
        A_RENDRE.store(reste, Relaxed);
    }
}

/// L'image que le jeu présente, corrigée, pour toute la suite de la présentation ; rien si elle doit être montrée telle
/// quelle. `scene_seule` : l'interface est sur un autre plan. Sous le verrou de la présentation.
pub(crate) fn present(host: &Host, shown: &HostTexture, taille: [u32; 2], scene_seule: bool) -> Option<Arc<HostTexture>> {
    let Some(voulu) = voulu().filter(|_| RENONCE.get().is_none()) else {
        ranger();
        return None;
    };
    // SAFETY: une ressource vivante.
    let format = lisible(&unsafe { shown.texture.GetDesc() }, taille);
    let vu = match format {
        _ if !scene_seule => INTERFACE,
        _ if crate::hdr::hdr_active() => HDR,
        None => AUTRE_IMAGE,
        Some(_) => ACTIF,
    };
    if VU.swap(vu, Relaxed) != vu && vu != ACTIF {
        tracing::info!("couleurs de la scène (HNH) : {}", status());
    }
    let Some(format) = format.filter(|_| vu == ACTIF) else {
        // En 4K et en HDR rien ne sera corrigé : la grande image n'a pas à rester.
        if SANS.fetch_add(1, Relaxed) >= ATTENTE {
            ranger();
        }
        return None;
    };
    SANS.store(0, Relaxed);
    let _zone = larp_tracy::zone!("couleurs de la scène (HNH)");
    let debut = Instant::now();
    let mut etat = ETAT.lock().unwrap_or_else(|e| e.into_inner());
    if etat.is_none() {
        match Etat::neuf(host) {
            Ok(neuf) => *etat = Some(neuf),
            Err(pourquoi) => {
                renoncer(pourquoi);
                return None;
            }
        }
    }
    A_RENDRE.store(true, Relaxed);
    let etat = etat.as_mut()?;
    let faite = etat.passer(host, shown, taille, format, voulu);
    etat.periode.processeur += debut.elapsed().as_secs_f64() * 1e6;
    faite
}
