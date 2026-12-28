//! HNH, 27 déc. 2026 : quelles textures neuves font attendre l'envoi, et combien de temps (mesure, toujours allumée) ; et
//! l'essai `textures`, qui leur évite cette attente (`LARP_HNH_ESSAIS`, ou `LARP_HNH_TEXTURES_RANGEES=1` ; coupé par défaut).
//!
//! Une texture du jeu que la carte ne fait que lire est créée absente, puis demandée ([`super::enqueue`]). Si une vue d'elle
//! doit s'écrire avant qu'elle soit là, le fil qui l'écrit attend ([`super::settle`]). Relevé le 24 déc. 2026 : c'est le fil
//! d'envoi, 2,6 ms par image en général et 9 ms dans les images trop longues. Ce relevé ne disait pas quelles textures, ni
//! si elles étaient demandées depuis longtemps ou juste avant.
//!
//! **L'essai** : une texture que le jeu a déjà remplie en entier est taillée dans la place libre des tas des textures
//! diffusées ([`crate::texheap`]) au lieu d'avoir une réservation à elle ([`rangee`]). Ces tas sont déjà là : rien à demander,
//! rien à attendre. Aucun tas n'est jamais fait pour elle, et sans place, ou si une condition manque ([`Refus`]), elle se fait
//! à part comme avant.
//!
//! **Les octets d'avant** sont encore dans sa place, alors qu'une texture à part arrive à zéro. Elle n'est donc montrée que
//! si son remplissage est en file devant le prochain envoi ; sinon elle est lâchée et refaite à part ([`montrer`]).
//!
//! **Sa place revient** quand D3D12 détruit la texture. La couche ne la lâche que quand la carte a fini avec elle
//! (`crate::host::retire`), comme toutes celles de ces tas. D'ici là son tas ne se vide pas : le tassement de
//! [`crate::mips`] ne déplace que les textures qu'il connaît, et laisse les tas trop creux où il y en a une ici.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_BOUNDS, E_OUTOFMEMORY};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE_DATA_FORMAT_INFO, D3D12_FEATURE_FORMAT_INFO, D3D12_RESOURCE_DESC, ID3D12Device, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::HRESULT;

use crate::hnh_essais::{Essai, allume};
use crate::object::This;
use crate::resource::ResourceDesc;

/// Pourquoi une texture neuve se fait à part quand l'essai est allumé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refus {
    /// Aucun tas n'a la place.
    SansPlace,
    /// Un autre fil fait peut-être un tas là où elle irait : on ne l'attend pas.
    Occupee,
    /// Plus de 16 Mio : ces tas n'en prennent pas.
    TropGrosse,
    /// Le jeu ne l'a pas encore dite remplie en entier, ou la carte l'a déjà écrite.
    PasRemplie,
    /// Le jeu veut la lire aussi dans d'autres formats.
    Convertible,
    /// Dans la réserve où les textures du jeu partagent leur mémoire (`crate::poolheap`).
    Partagee,
    /// Son remplissage n'écrirait que le premier de ses plans.
    DeuxPlans,
    Autre,
}

const REFUS: usize = Refus::Autre as usize + 1;

/// `E_PENDING`, que la caisse `windows` n'a pas.
const E_PENDING: HRESULT = HRESULT(0x8000_000A_u32 as i32);

/// Ce que dit un refus de [`crate::texheap::texture_in_layout`].
fn pourquoi(code: HRESULT) -> Refus {
    match code {
        E_OUTOFMEMORY => Refus::SansPlace,
        E_PENDING => Refus::Occupee,
        E_BOUNDS => Refus::TropGrosse,
        _ => Refus::Autre,
    }
}

/// Largeur, hauteur, épaisseur, niveaux, format.
type Sorte = (u64, u32, u16, u16, i32);

/// Depuis la dernière ligne.
struct Releve {
    demandees: u64,
    attendues: u64,
    attente: Duration,
    la_plus_longue: Duration,
    /// Entre la demande et la fin de l'attente, de toutes.
    depuis_la_demande: Duration,
    /// Par sorte de texture attendue : combien de fois, et le temps en tout.
    sortes: Option<HashMap<Sorte, (u64, Duration)>>,
    /// L'essai : les textures rangées, les octets de leurs places, le temps de toutes et de la plus longue à faire.
    rangees: u64,
    octets: u64,
    rangement: Duration,
    rangement_max: Duration,
    /// Rangées, puis refaites à part faute de remplissage.
    refaites: u64,
    /// Faites à part sans avoir été rangées, par [`Refus`].
    refus: [u64; REFUS],
}

impl Releve {
    const fn vide() -> Self {
        Self {
            demandees: 0,
            attendues: 0,
            attente: Duration::ZERO,
            la_plus_longue: Duration::ZERO,
            depuis_la_demande: Duration::ZERO,
            sortes: None,
            rangees: 0,
            octets: 0,
            rangement: Duration::ZERO,
            rangement_max: Duration::ZERO,
            refaites: 0,
            refus: [0; REFUS],
        }
    }

    fn attendue(&mut self, sorte: Sorte, attente: Duration, depuis_la_demande: Duration) {
        self.attendues += 1;
        self.attente += attente;
        self.la_plus_longue = self.la_plus_longue.max(attente);
        self.depuis_la_demande += depuis_la_demande;
        let celle = self.sortes.get_or_insert_with(HashMap::new).entry(sorte).or_default();
        celle.0 += 1;
        celle.1 += attente;
    }

    /// Les deux lignes du journal, par image ; la seconde seulement si une vue a attendu. Rien si rien n'a été demandé.
    fn textes(&self, images: f64) -> Option<(String, Option<String>)> {
        if self.demandees + self.attendues == 0 {
            return None;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let chacune = self.attendues.max(1) as f64;
        let ligne = format!(
            "textures neuves (HNH, textures), par image : demandées {:.2} ; vues qui ont attendu la leur {:.2}, {:.3} ms (la plus \
             longue {:.3} ms) ; à la fin de l'attente, la texture était demandée depuis {:.3} ms, dont {:.3} ms d'attente",
            self.demandees as f64 / images,
            self.attendues as f64 / images,
            ms(self.attente) / images,
            ms(self.la_plus_longue),
            ms(self.depuis_la_demande) / chacune,
            ms(self.attente) / chacune,
        );
        let mut sortes: Vec<_> = self.sortes.iter().flatten().collect();
        sortes.sort_by_key(|&(sorte, &(_, temps))| (std::cmp::Reverse(temps), *sorte));
        let dites: Vec<String> = sortes
            .iter()
            .take(6)
            .map(|((l, h, e, n, f), (fois, temps))| format!("{l}x{h}x{e} n{n} f{f} : {fois} fois, {:.3} ms", ms(*temps)))
            .collect();
        let detail = (!dites.is_empty()).then(|| format!("textures attendues (HNH) : {}", dites.join(" | ")));
        Some((ligne, detail))
    }

    /// Une texture que l'essai a rangée (les octets de sa place) ou refusée, en `temps`.
    fn essayee(&mut self, faite: Result<u64, Refus>, temps: Duration) {
        match faite {
            Ok(octets) => {
                self.rangees += 1;
                self.octets += octets;
                self.rangement += temps;
                self.rangement_max = self.rangement_max.max(temps);
            }
            Err(refus) => self.refus[refus as usize] += 1,
        }
    }

    /// La ligne de l'essai ; rien s'il n'a vu passer aucune texture, éteint par exemple.
    fn rangement(&self, images: f64) -> Option<String> {
        let refusees: u64 = self.refus.iter().sum();
        if self.rangees + refusees == 0 {
            return None;
        }
        let combien = |r: Refus| self.refus[r as usize];
        Some(format!(
            "textures rangées (HNH, textures), par image : {:.2} ({:.3} Mo) en {:.1} µs chacune, la plus longue {:.3} ms ; refaites \
             à part faute de remplissage {} ; à part comme avant {:.2} par image, dont sans place {}, réserve occupée {}, trop \
             grosses {}, pas remplies {}, convertibles {}, réserve partagée {}, à deux plans {}, autres {}",
            self.rangees as f64 / images,
            self.octets as f64 / 1e6 / images,
            self.rangement.as_secs_f64() * 1e6 / self.rangees.max(1) as f64,
            self.rangement_max.as_secs_f64() * 1e3,
            self.refaites,
            refusees as f64 / images,
            combien(Refus::SansPlace),
            combien(Refus::Occupee),
            combien(Refus::TropGrosse),
            combien(Refus::PasRemplie),
            combien(Refus::Convertible),
            combien(Refus::Partagee),
            combien(Refus::DeuxPlans),
            combien(Refus::Autre),
        ))
    }
}

static RELEVE: Mutex<Releve> = Mutex::new(Releve::vide());

fn releve() -> std::sync::MutexGuard<'static, Releve> {
    RELEVE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn demandee() {
    releve().demandees += 1;
}

/// Une vue de `texture` vient d'attendre `attente` ; la texture était demandée depuis `depuis_la_demande`.
pub(super) fn attendue(texture: &ID3D12Resource, attente: Duration, depuis_la_demande: Duration) {
    // SAFETY: une question simple sur une texture vivante.
    let d: D3D12_RESOURCE_DESC = unsafe { texture.GetDesc() };
    let sorte = (d.Width, d.Height, d.DepthOrArraySize, d.MipLevels, d.Format.0);
    releve().attendue(sorte, attente, depuis_la_demande);
}

/// La copie sur la carte de `this`, une texture que le jeu remplit et que la carte ne fait que lire, taillée dans la place
/// libre d'un tas : elle naît dans la disposition `layout`, avec les octets d'avant, donc à ne montrer que par [`montrer`].
/// `None`, sans avoir rien fait, si l'essai est éteint ou si elle ne s'y prête pas : elle se fait à part, comme avant.
/// `casts` : les autres formats où le jeu veut la lire ; `at` : son adresse, si elle peut être dans la réserve partagée.
pub(crate) fn rangee(this: This, desc: &ResourceDesc, casts: &[u32], layout: u32, at: usize) -> Option<ID3D12Resource> {
    if !allume(Essai::Textures) {
        return None;
    }
    let debut = Instant::now();
    let faite = s_y_prete(this, casts, crate::regions::pool_range_of(at).is_some()).and_then(|()| {
        let host = crate::host::host().ok_or(Refus::Autre)?;
        tailler(&host.device, &crate::resource::host_desc_of(desc), |d| crate::texheap::texture_in_layout(host, d, layout))
    });
    let temps = debut.elapsed();
    let (texture, dite) = match faite {
        Ok((texture, octets)) => (Some(texture), Ok(octets)),
        Err(refus) => (None, Err(refus)),
    };
    releve().essayee(dite, temps);
    if let Some(texture) = &texture {
        // Pour le rapport d'une faute de la carte, comme une texture à part.
        crate::host::note_texture("texture", texture);
    }
    texture
}

/// Ce qui se sait sans la carte ; `partagee` : son adresse est dans la réserve partagée.
fn s_y_prete(this: This, casts: &[u32], partagee: bool) -> Result<(), Refus> {
    if !casts.is_empty() {
        Err(Refus::Convertible)
    } else if partagee {
        Err(Refus::Partagee)
    } else if !crate::texevents::object_fills_whole(this) {
        Err(Refus::PasRemplie)
    } else {
        Ok(())
    }
}

/// La place d'une texture de `desc`, que prend `placer` ([`crate::texheap::texture_in_layout`], ou celui d'un essai).
fn tailler(
    device: &ID3D12Device,
    desc: &D3D12_RESOURCE_DESC,
    placer: impl FnOnce(&D3D12_RESOURCE_DESC) -> windows::core::Result<(ID3D12Resource, u64)>,
) -> Result<(ID3D12Resource, u64), Refus> {
    if plans(device, desc.Format) != 1 {
        return Err(Refus::DeuxPlans);
    }
    placer(desc).map_err(|erreur| {
        let refus = pourquoi(erreur.code());
        if refus == Refus::Autre {
            static DIT: std::sync::Once = std::sync::Once::new();
            DIT.call_once(|| {
                tracing::warn!(%erreur, ?desc, "texture à ranger (HNH, textures) refusée : faite à part (dit une fois, compté)");
            });
        }
        refus
    })
}

/// Les plans d'une texture de `format` : deux avec une profondeur et un gabarit. Zéro si la carte ne le dit pas.
fn plans(device: &ID3D12Device, format: DXGI_FORMAT) -> u8 {
    let mut d = D3D12_FEATURE_DATA_FORMAT_INFO { Format: format, PlaneCount: 0 };
    // SAFETY: une question simple ; la réponse va dans une structure de la taille donnée.
    let su = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_INFO, (&raw mut d).cast(), size_of_val(&d) as u32) };
    if su.is_ok() { d.PlaneCount } else { 0 }
}

/// Ce que le jeu verra : la texture `rangee`, si `finir` a mis son remplissage en file. Sinon `finir` l'a lâchée, et une autre
/// se fait `a_part`, qui arrive à zéro : une place garde les octets d'avant, personne ne doit les voir.
pub(crate) fn montrer<T, M>(rangee: Option<T>, finir: impl FnOnce(T) -> Option<M>, a_part: impl FnOnce() -> Option<M>) -> Option<M> {
    if let Some(texture) = rangee {
        if let Some(finie) = finir(texture) {
            return Some(finie);
        }
        refaite();
    }
    a_part()
}

/// Une texture rangée se refait à part : son remplissage n'est pas parti.
fn refaite() {
    releve().refaites += 1;
}

pub(crate) fn ligne(images: f64) {
    let fini = std::mem::replace(&mut *releve(), Releve::vide());
    if let Some((ligne, detail)) = fini.textes(images) {
        tracing::info!("{ligne}");
        if let Some(detail) = detail {
            tracing::info!("{detail}");
        }
    }
    if let Some(ligne) = fini.rangement(images) {
        tracing::info!("{ligne}");
    }
}

#[cfg(test)]
mod tests;
