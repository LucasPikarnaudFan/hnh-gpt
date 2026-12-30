//! HNH : ce que le jeu calcule déjà pour lui et que Ray Reconstruction attend.
//!
//! La distance des reflets (`LARP_HNH_REFLETS_DISTANCE=1`). Ray Reconstruction veut savoir, pour chaque point de l'image, quel
//! chemin fait le reflet entre la surface et ce qu'elle reflète (`DLSSD.SpecularHitDistance`) : il en tire où ce reflet était à
//! l'image d'avant. La couche lui donnait la texture du mot 56 de la table du filtre des reflets (`63381c3250b287fa`). Or ce
//! filtre fait : `endroit touché = rayon de la caméra x mot 56 + direction réfléchie x mot 16`. Le mot 56 est donc la
//! profondeur de la surface, le mot 16 la distance cherchée. Un reflet proche (une roue sur la route mouillée) passait pour un
//! reflet lointain, et son passé était pris à côté.
//!
//! On prend ici la distance dont le jeu se sert lui-même, pour la même chose, dans la passe qui suit
//! (`CS_TemporalResolve2_Opaque_FrameStatistics`, mot 16) : le premier nombre est la distance, son signe est un repère du jeu,
//! 10000 veut dire « rien touché ». Sans le réglage, rien n'est noté et l'ancienne source reste, au bit près. Cette texture ne vit que
//! le temps de ce calcul : c'est sa copie, faite juste avant lui, qui est donnée ([`super::hnh_copie`]).
//!
//! Limite : avec une distance seule, Ray Reconstruction suppose immobile ce qui se reflète. C'est juste pour un lampadaire ou une
//! façade, faux pour la voiture que la caméra suit : son reflet est cherché à côté avec l'ancienne source comme avec la vraie
//! (essai `la_voiture_suivie_demande_un_vecteur`). La réparation complète donne le vecteur lui-même : [`super::hnh_mouvement`].
//!
//! Le masque des endroits découverts (`LARP_HNH_MASQUE_DECOUVERT=1`), à comparer à l'œil. Là où une voiture vient de partir,
//! l'image d'avant montre la voiture, pas la route. Le jeu calcule ces points à chaque image (`TAA_Utilities:CS_Disocclusion` :
//! 1 = la surface vue ici est plus loin que celle d'avant) et les met dans les entrées de son agrandisseur, qui n'en fait rien.
//! On les donne à Ray Reconstruction comme « ici, crois l'image présente » (`DLSS.Input.Bias.Current.Color.Mask`), à la place
//! du masque que la couche fabrique d'après la lumière et qui vaut 0 partout où l'image est sombre.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12Resource};

use crate::barriers::{self, Texture};
use crate::host::HostList;

type Note = Mutex<Option<(usize, u64)>>;

static DECOUVERT: Note = Mutex::new(None);

/// `sr_denoising:CS_TemporalResolve2_Opaque_FrameStatistics`, et la place de la distance dans sa table (en mots de 4 octets).
const RESOLUTION_DES_REFLETS: (&str, u32) = ("71883e40620a567a", 16);
/// `TAA_Utilities:CS_Disocclusion`, et la place du masque qu'il écrit.
const ENDROITS_DECOUVERTS: (&str, u32) = ("488b12f581b37bfc", 56);

pub(super) fn demande(cell: &OnceLock<bool>, nom: &str) -> bool {
    *cell.get_or_init(|| super::env_flag(nom) == Some(true))
}

/// `LARP_HNH_REFLETS_DISTANCE=1` : la vraie distance des reflets, au lieu de la profondeur.
pub(crate) fn reflets() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    demande(&OUI, "LARP_HNH_REFLETS_DISTANCE")
}

/// `LARP_HNH_MASQUE_DECOUVERT=1` : le masque des endroits découverts du jeu, au lieu de celui fait d'après la lumière.
pub(crate) fn decouvert() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    demande(&OUI, "LARP_HNH_MASQUE_DECOUVERT")
}

fn noter(note: &Note, texture: usize) {
    *note.lock().unwrap_or_else(|e| e.into_inner()) = Some((texture, crate::queue::presented() + 1));
}

fn note(note: &Note) -> Option<(usize, u64)> {
    *note.lock().unwrap_or_else(|e| e.into_inner())
}

/// Un calcul du jeu part : note le masque qu'il porte s'il est demandé (`lire` rend la texture du mot donné de sa table 1), et rend le
/// mot de la texture à garder avant lui ([`super::hnh_copie::garder`]). Appelé par `draw.rs` (`observe_rr_dispatch`).
pub(crate) fn regarder(empreinte: &str, lire: impl Fn(u32) -> Option<usize>) -> Option<u32> {
    if decouvert() && empreinte == ENDROITS_DECOUVERTS.0 && let Some(texture) = lire(ENDROITS_DECOUVERTS.1) {
        noter(&DECOUVERT, texture);
    }
    (super::hnh_copie::voulue() && empreinte == RESOLUTION_DES_REFLETS.0).then_some(RESOLUTION_DES_REFLETS.1)
}

/// L'image peut changer de numéro entre un calcul du jeu et le DLSS, d'où un de marge.
pub(super) fn de_cette_image(image: u64, maintenant: u64) -> bool {
    image <= maintenant && image + 1 >= maintenant
}

/// Le masque de cette image-ci (`maintenant`) : celui d'une image plus ancienne montrerait d'autres endroits.
fn masque_note(maintenant: u64) -> Option<usize> {
    note(&DECOUVERT).filter(|&(_, image)| de_cette_image(image, maintenant)).map(|(texture, _)| texture)
}

/// Un seul nombre par point, d'une forme que la carte sait lire telle quelle : R32F, R16F, R16, R8.
fn format_de_masque(format: u32) -> bool {
    matches!(format, 41 | 54 | 56 | 61)
}

/// Remet la texture du jeu dans l'état où il l'avait laissée, quand on a fini de la lire.
pub(crate) struct Rendre(ID3D12GraphicsCommandList, Option<Texture>);

impl Drop for Rendre {
    fn drop(&mut self) {
        barriers::record_textures(&self.0, self.1.as_slice());
    }
}

/// Le jeu vient d'écrire cette texture : il peut l'avoir laissée en écriture. On la rend lisible le temps du DLSS. Un état qu'on ne
/// connaît pas : `None`, rien n'est touché.
fn lisible(list: &HostList, adresse: usize) -> Option<Rendre> {
    let copie = crate::resource::host_copy(adresse as crate::object::This)?;
    if copie.shape() != [1, 1, 1] {
        return None;
    }
    let etat = list.layout_of_now(&copie, 0)?;
    // Une texture de la couche (`rest`) est déjà rangée par `HostList::uses`.
    if copie.rest().is_some() || barriers::holds(etat, barriers::ACCESS_SHADER_RESOURCE) {
        return Some(Rendre(list.list.clone(), None));
    }
    if etat != barriers::LAYOUT_UNORDERED_ACCESS {
        return None;
    }
    let [aller, retour] = barriers::around(&copie.texture, barriers::WHOLE, etat, barriers::ACCESS_SHADER_RESOURCE);
    list.flush_pending_barriers();
    barriers::record_textures(&list.list, &[aller]);
    Some(Rendre(list.list.clone(), Some(retour)))
}

/// Le masque du jeu, prêt à donner, et de quoi le lui rendre. `None` : le masque d'avant reste.
pub(super) fn masque(
    list: &HostList,
    render: [u32; 2],
    maintenant: u64,
    held: &mut Vec<crate::resource::Held>,
) -> Option<(ID3D12Resource, Rendre)> {
    let adresse = masque_note(maintenant)?;
    let texture = super::prepared_texture(list, adresse, "disocclusion mask", held, render).ok()?;
    // SAFETY: une ressource vivante.
    let format = unsafe { texture.GetDesc() }.Format.0 as u32;
    let rendre = format_de_masque(format).then(|| lisible(list, adresse)).flatten();
    let donne = rendre.is_some();
    dire(if donne { "le masque des endroits decouverts est donne" } else { "masque des endroits decouverts refuse (format ou etat)" }, &texture);
    Some((texture, rendre?))
}

/// L'ancienne source n'a qu'un nombre par point : R32F, R16F.
pub(super) fn format_de_distance(format: u32) -> bool {
    matches!(format, 41 | 54)
}

/// Une ligne au journal, la première fois qu'une texture du jeu sert.
pub(super) fn dire(quoi: &'static str, texture: &ID3D12Resource) {
    static DITS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut dits = DITS.lock().unwrap_or_else(|e| e.into_inner());
    if !dits.contains(&quoi) {
        dits.push(quoi);
        // SAFETY: une ressource vivante.
        let d = unsafe { texture.GetDesc() };
        tracing::info!(largeur = d.Width, hauteur = d.Height, format = d.Format.0, "Ray Reconstruction (HNH) : {quoi}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type V = [f64; 3];
    const FIXE: [V; 2] = [[0.0; 3]; 2];
    fn plus(a: V, b: V, k: f64) -> V {
        std::array::from_fn(|i| a[i] + b[i] * k)
    }
    fn longueur(a: V) -> f64 {
        a.iter().map(|x| x * x).sum::<f64>().sqrt()
    }
    /// Où tombe un endroit du monde dans l'image d'une caméra en `ici` qui regarde vers +x, en points du rendu (1104 de haut, 45 degrés).
    fn image(ici: V, endroit: V) -> [f64; 2] {
        let f = 552.0 / (22.5f64).to_radians().tan();
        let d = plus(endroit, ici, -1.0);
        [f * d[1] / d[0], f * d[2] / d[0]]
    }

    /// Le bas d'un pare-chocs (à 25 cm du sol, 8 m devant) dans une route mouillée, la caméra passant de `avant` à `ici` et la
    /// voiture avançant de `bouge`. Rend l'écart, en points, entre l'endroit où ce reflet était et celui où Ray Reconstruction le
    /// cherche avec `distance` et le déplacement `connu` de l'objet reflété.
    fn ecart(avant: V, ici: V, [bouge, connu]: [V; 2], distance: impl Fn(f64, f64) -> f64) -> f64 {
        let miroir = [8.0, 0.5, -0.25];
        let regard = plus(miroir, ici, -1.0);
        let au_sol = plus(ici, regard, ici[2] / (ici[2] - miroir[2]));
        let vraie = longueur(plus(miroir, au_sol, -1.0));
        let profondeur = au_sol[0] - ici[0];
        let vers = regard.map(|x| x / longueur(regard));
        // Ce que fait un reflet : il bouge comme un endroit placé derrière la surface, à la distance du reflet.
        let cherche = image(avant, plus(plus(au_sol, vers, distance(profondeur, vraie)), connu, -1.0));
        let etait = image(avant, plus(miroir, bouge, -1.0));
        ((cherche[0] - etait[0]).powi(2) + (cherche[1] - etait[1]).powi(2)).sqrt()
    }

    #[test]
    fn la_profondeur_prise_pour_la_distance_met_le_reflet_a_cote() {
        let ici = [0.0, 0.0, 1.6];
        // 30 cm de côté par image : 9 m/s à 30 images par seconde.
        let avant = [0.0, -0.3, 1.6];
        let faute = ecart(avant, ici, FIXE, |profondeur, _| profondeur);
        let repare = ecart(avant, ici, FIXE, |_, vraie| vraie);
        assert!(faute > 15.0, "l'ancienne source : {faute:.1} points a cote");
        assert!(repare < 1e-6, "la vraie distance : {repare} points");
        // Caméra immobile : la faute ne se voit pas, c'est pourquoi une image fixe est propre.
        assert!(ecart(ici, ici, FIXE, |profondeur, _| profondeur) < 1e-6);
    }

    #[test]
    fn la_voiture_suivie_demande_un_vecteur() {
        // 20 m/s à 30 images par seconde, la caméra avec la voiture : à l'écran, son reflet ne bouge pas.
        let pas = [20.0 / 30.0, 0.0, 0.0];
        let ici = [0.0, 0.0, 1.6];
        let avant = plus(ici, pas, -1.0);
        let sources: [fn(f64, f64) -> f64; 2] = [|profondeur, _| profondeur, |_, vraie| vraie];
        for source in sources {
            assert!(ecart(avant, ici, [pas, [0.0; 3]], source) > 10.0, "aucune distance seule ne suffit");
        }
        assert!(ecart(avant, ici, [pas, pas], |_, vraie| vraie) < 1e-6, "la distance et le deplacement, comme le jeu");
    }

    #[test]
    fn sans_reglage_rien_ne_change() {
        assert!(!reflets() && !decouvert(), "coupes par defaut");
        for programme in [RESOLUTION_DES_REFLETS.0, ENDROITS_DECOUVERTS.0] {
            assert_eq!(regarder(programme, |_| panic!("la table du jeu n'est pas lue sans le reglage")), None);
        }
        assert_eq!(masque_note(u64::MAX), None);
        for format in 0..=130 {
            assert_eq!(format_de_distance(format), matches!(format, 41 | 54));
        }
        assert!(format_de_masque(61) && !format_de_masque(60) && !format_de_masque(28));
    }
}
