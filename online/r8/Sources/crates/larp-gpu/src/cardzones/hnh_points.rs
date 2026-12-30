//! HNH, 29 déc. 2026 : combien de points et de triangles un dessin du jeu fait calculer (`LARP_HNH_POINTS`). Le rapport
//! par programme (`LARP_CARD_TIMES`) dit combien de temps la carte y passe, pas pourquoi : trop de points (des couches
//! cachées les unes par les autres), des points chers, ou des triangles trop petits. Sur les images mesurées seulement,
//! la carte compte autour de chaque suite de dessins des programmes suivis ; ce qui est dessiné ne change pas.
//!
//! `LARP_HNH_POINTS=1` suit le sol ([`SOL`]) ; sinon, des empreintes séparées par des virgules. Au journal, une ligne
//! par liste mesurée où l'un d'eux a dessiné : ses points, divisés par ceux de l'image, font le nombre de couches.
//! Absent : rien n'est créé, rien n'est demandé à la carte.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE_D3D12_OPTIONS9, D3D12_FEATURE_DATA_D3D12_OPTIONS9, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_READBACK, D3D12_QUERY_DATA_PIPELINE_STATISTICS1, D3D12_QUERY_HEAP_DESC,
    D3D12_QUERY_HEAP_TYPE_PIPELINE_STATISTICS1, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12GraphicsCommandList,
    ID3D12QueryHeap, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::Mark;

/// Le programme de pixels du sol à quatre couches : 7 ms par image en moyenne pendant sept minutes de jeu.
const SOL: &str = "d4f7cbbbf181e452";
/// Les suites de dessins comptées dans une liste, au plus.
const PLACES: u32 = 32;

/// Le tas de compteurs d'une liste et le tampon où la carte les rend.
struct Compteurs {
    tas: ID3D12QueryHeap,
    retour: ID3D12Resource,
    /// `retour`, lisible tant qu'il vit.
    lu: *const D3D12_QUERY_DATA_PIPELINE_STATISTICS1,
}

// SAFETY: le pointeur vise un tampon que la structure garde.
unsafe impl Send for Compteurs {}

/// Les compteurs des listes qui ont resservi, pour les prochaines listes mesurées.
static LIBRES: Mutex<Vec<Compteurs>> = Mutex::new(Vec::new());

/// Ce qu'une liste mesurée fait compter.
#[derive(Default)]
pub(super) struct DeLaListe {
    compteurs: Option<Compteurs>,
    /// Le rang de la marque de chaque suite comptée : la suite `i` est au compteur `i`.
    suites: Vec<usize>,
    /// La dernière n'est pas finie.
    ouverte: bool,
    /// Les suites laissées sans compte, faute de place.
    en_trop: u32,
    /// La fin de la liste a demandé les comptes.
    rendus: bool,
}

/// Les programmes suivis ; aucun sans `LARP_HNH_POINTS`.
fn suivis() -> &'static [String] {
    static SUIVIS: OnceLock<Vec<String>> = OnceLock::new();
    SUIVIS.get_or_init(|| programmes(std::env::var("LARP_HNH_POINTS").ok().as_deref()))
}

fn programmes(valeur: Option<&str>) -> Vec<String> {
    match valeur.map(str::trim) {
        None | Some("" | "0") => Vec::new(),
        Some("1") => vec![SOL.to_owned()],
        Some(liste) => liste
            .split(',')
            .map(str::trim)
            .filter(|e| e.len() == 16 && e.bytes().all(|c| c.is_ascii_hexdigit()))
            .map(str::to_ascii_lowercase)
            .collect(),
    }
}

/// Un autre travail commence dans `liste` : la suite comptée est finie.
pub(super) fn finir(liste: &ID3D12GraphicsCommandList, p: &mut DeLaListe) {
    if !std::mem::take(&mut p.ouverte) {
        return;
    }
    if let Some(c) = &p.compteurs {
        // SAFETY: une liste ouverte, son propre tas, le compteur que [`marque`] a ouvert dans cette liste.
        unsafe { liste.EndQuery(&c.tas, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, p.suites.len() as u32 - 1) };
    }
}

/// Le travail nommé `nom` commence dans `liste`, à la marque de rang `rang` : compté s'il est d'un programme suivi. Des
/// dessins seulement : une liste de calcul ne sait pas compter.
pub(super) fn marque(liste: &ID3D12GraphicsCommandList, p: &mut DeLaListe, rang: usize, nom: &str) {
    if !suivis().iter().any(|s| nom.contains(s.as_str())) || !nom.starts_with(super::DRAWS) {
        return;
    }
    if p.compteurs.is_none() {
        let libre = LIBRES.lock().unwrap_or_else(|e| e.into_inner()).pop();
        p.compteurs = libre.or_else(compteurs);
    }
    match &p.compteurs {
        Some(c) if p.suites.len() < PLACES as usize => {
            // SAFETY: une liste ouverte, son propre tas, un compteur qu'elle n'a pas encore ouvert.
            unsafe { liste.BeginQuery(&c.tas, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, p.suites.len() as u32) };
            p.suites.push(rang);
            p.ouverte = true;
        }
        _ => p.en_trop += 1,
    }
}

/// `liste` se ferme : la dernière suite est finie, et la carte rendra les comptes.
pub(super) fn fermer(liste: &ID3D12GraphicsCommandList, p: &mut DeLaListe) {
    finir(liste, p);
    if p.suites.is_empty() {
        return;
    }
    if let Some(c) = &p.compteurs {
        let combien = p.suites.len() as u32;
        // SAFETY: une liste ouverte, son propre tas et son tampon, qui a la place de tous les compteurs.
        unsafe { liste.ResolveQueryData(&c.tas, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, 0, combien, &c.retour, 0) };
        p.rendus = true;
    }
}

/// La liste va resservir : ce que son dernier enregistrement a demandé est passé, son tas sert à une autre.
pub(super) fn vider(p: &mut DeLaListe) {
    p.suites.clear();
    (p.ouverte, p.en_trop, p.rendus) = (false, 0, false);
    if let Some(c) = p.compteurs.take() {
        LIBRES.lock().unwrap_or_else(|e| e.into_inner()).push(c);
    }
}

/// La carte a fini une liste de l'image mesurée `image` sur la file `file` : une ligne du journal par programme suivi.
/// `t` : l'heure de chaque marque, puis celle de la fin.
pub(super) fn lire(file: usize, image: u64, p: &DeLaListe, marques: &[Mark], t: &[u64]) {
    let Some(c) = p.compteurs.as_ref().filter(|_| p.rendus) else {
        return;
    };
    // SAFETY: le tampon où la liste a rendu ce nombre de comptes ; elle est finie.
    let comptes = unsafe { std::slice::from_raw_parts(c.lu, p.suites.len()) };
    let hz = crate::host::host().and_then(|h| h.queue_clock(file)).map_or(0, |(_, hz)| hz);
    for programme in suivis() {
        let mut somme = Somme::default();
        for (&rang, compte) in p.suites.iter().zip(comptes) {
            if marques[rang].name.contains(programme.as_str()) {
                somme.ajouter(compte, t[rang + 1].saturating_sub(t[rang]));
            }
        }
        if somme.suites > 0 {
            let (ligne, en_trop) = (somme.ligne(hz), p.en_trop);
            tracing::info!("hnh points v1 (LARP_HNH_POINTS) image={image} file={file} programme={programme} {ligne} pas_comptees={en_trop}");
        }
    }
}

/// Ce que la carte a compté pour un programme dans une liste.
#[derive(Default)]
struct Somme {
    suites: u64,
    battements: u64,
    points: u64,
    /// Les triangles que le programme de maillage (ou de sommets) a donnés, puis ceux qui restent à remplir.
    triangles: u64,
    remplis: u64,
    fils: u64,
}

impl Somme {
    fn ajouter(&mut self, c: &D3D12_QUERY_DATA_PIPELINE_STATISTICS1, battements: u64) {
        self.suites += 1;
        self.battements += battements;
        self.points += c.PSInvocations;
        self.triangles += c.MSPrimitives + c.IAPrimitives;
        self.remplis += c.CPrimitives;
        self.fils += c.MSInvocations + c.VSInvocations;
    }

    /// `hz` : l'horloge de la file ; 0, elle n'a pas été lue : aucun temps inventé.
    fn ligne(&self, hz: u64) -> String {
        let par = |a: f64, b: u64| if b == 0 { 0.0 } else { a / b as f64 };
        let ns = par(self.battements as f64 * 1e9, hz);
        format!(
            "suites={} ms={:.3} points={} ns_par_point={:.3} triangles={} remplis={} points_par_triangle={:.2} fils_de_maillage={}",
            self.suites,
            ns / 1e6,
            self.points,
            par(ns, self.points),
            self.triangles,
            self.remplis,
            par(self.points as f64, self.remplis),
            self.fils,
        )
    }
}

/// Un tas de [`PLACES`] compteurs et son tampon de retour ; rien si la carte ne compte pas les dessins par maillage.
fn compteurs() -> Option<Compteurs> {
    let device = &crate::host::host()?.device;
    static PERMIS: OnceLock<bool> = OnceLock::new();
    let permis = *PERMIS.get_or_init(|| {
        let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS9::default();
        // SAFETY: une question à la carte, dans une structure de la bonne taille.
        let lu = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS9, (&raw mut o).cast(), size_of_val(&o) as u32) };
        let permis = lu.is_ok() && o.MeshShaderPipelineStatsSupported.as_bool();
        if !permis {
            tracing::warn!("hnh points : cette carte ne compte pas les points des dessins par maillage (LARP_HNH_POINTS sans effet)");
        }
        permis
    });
    if !permis {
        return None;
    }
    let (mut tas, mut retour) = (None::<ID3D12QueryHeap>, None::<ID3D12Resource>);
    let proprietes = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: u64::from(PLACES) * size_of::<D3D12_QUERY_DATA_PIPELINE_STATISTICS1>() as u64,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut lu = std::ptr::null_mut();
    // SAFETY: de simples créations ; un tampon de retour peut rester lisible.
    unsafe {
        device
            .CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_PIPELINE_STATISTICS1, Count: PLACES, NodeMask: 0 },
                &mut tas,
            )
            .ok()?;
        device
            .CreateCommittedResource(&proprietes, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut retour)
            .ok()?;
        retour.as_ref()?.Map(0, None, Some(&mut lu)).ok()?;
    }
    crate::hostmem::committed(crate::hostmem::Pool::Diagnostics, &proprietes, retour.as_ref()?);
    Some(Compteurs { tas: tas?, retour: retour?, lu: lu.cast() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_variable_dit_quels_programmes() {
        for rien in [None, Some(""), Some("0"), Some("sol")] {
            assert!(programmes(rien).is_empty());
        }
        assert_eq!(programmes(Some("1")), [SOL]);
        assert_eq!(programmes(Some("D4F7CBBBF181E452, 64d9a8c65c927eaf,sol")), [SOL, "64d9a8c65c927eaf"]);
    }

    /// Dix battements par microseconde : 20 000 battements font 2 ms.
    #[test]
    fn la_ligne_dit_le_prix_d_un_point_et_la_taille_d_un_triangle() {
        let mut somme = Somme::default();
        let compte = D3D12_QUERY_DATA_PIPELINE_STATISTICS1 {
            PSInvocations: 1_000_000,
            MSInvocations: 64,
            MSPrimitives: 500_000,
            CPrimitives: 250_000,
            ..Default::default()
        };
        somme.ajouter(&compte, 10_000);
        somme.ajouter(&compte, 10_000);
        assert_eq!(
            somme.ligne(10_000_000),
            "suites=2 ms=2.000 points=2000000 ns_par_point=1.000 triangles=1000000 remplis=500000 points_par_triangle=4.00 fils_de_maillage=128"
        );
        assert!(somme.ligne(0).contains(" ms=0.000 "), "horloge pas lue : aucun temps inventé");
    }
}
