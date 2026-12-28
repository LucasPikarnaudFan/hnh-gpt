//! C21 v1. All policy is evaluated on menu edits, never on a draw.
//! The launcher owns the request until startup. F10 becomes the sole writer
//! under the session mutex. Environment overrides are still authoritative.
use super::{Pick, State, Target};
use crate::settings::Opt;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Route {
    Dxgi,
    Hybrid,
    HybridFsr,
    HybridChoice,
    Legacy,
}

#[cfg(test)]
thread_local! { static STUB:std::cell::Cell<Option<(Route, Offer)>>=const{std::cell::Cell::new(None)}; }
#[cfg(test)]
pub(super) fn simulated_dxgi(extra:Option<u32>){
    STUB.set(extra.map(|n|(Route::Dxgi,Offer::Extra(n))));
}
#[cfg(test)]
pub(super) fn simulated_next_start(extra: u32) {
    STUB.set(Some((Route::Dxgi, Offer::NextStart(extra))));
}
fn select_route(schema: bool, vulkan: bool, image: bool, trial: bool) -> Route {
    match (schema, vulkan, image, trial) {
        (false, _, _, _) => Route::Legacy,
        (true, false, _, _) => Route::Dxgi,
        (true, true, true, true) => Route::HybridFsr,
        _ => Route::Hybrid,
    }
}
fn route() -> Route {
    #[cfg(test)]
    if let Some((r,_))=STUB.get(){return r;}
    static ROUTE: OnceLock<Route> = OnceLock::new();
    let r = *ROUTE.get_or_init(|| {
        let yes = |key: &str| std::env::var(key).as_deref() == Ok("1");
        let selection=select_route(
            yes("HNH_GPT_C21_SCHEMA"), yes("HNH_GPT_1918_VULKAN"),
            yes("HNH_GPT_1919_IMAGE"), yes("LARP_HNH_C22_VK_FSR"),
        );
        if selection==Route::HybridFsr && yes("LARP_HNH_C23_VK_SL") {Route::HybridChoice} else {selection}
    });
    // Changing the requested provider must never turn off the hybrid guard.
    if r == Route::Dxgi && larp_gpu::dlssfg::intel_at_start() { Route::Legacy } else { r }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Pending,
    Missing,
    Extra(u32),
    /// HNH: DLSS-G's module was left on the disk at this start; up to this many from the next one.
    NextStart(u32),
}

fn offer() -> Offer {
    #[cfg(test)]
    if let Some((_,cap))=STUB.get(){return cap;}
    if matches!(route(),Route::HybridFsr|Route::HybridChoice) && !larp_gpu::c22_vulkan_image() {
        return Offer::Missing;
    }
    match larp_gpu::dlssfg::menu_capacity_v1() {
        None => Offer::Pending,
        Some(0) => match larp_gpu::dlssfg::at_next_start() {
            Some(max @ 1..) => Offer::NextStart(max.min(3)),
            _ => Offer::Missing,
        },
        Some(_) if route() == Route::HybridFsr => match larp_gpu::dlssfg::offered() {
            Ok((larp_gpu::dlssfg::Generator::Fsr, 1..)) => Offer::Extra(1),
            _ => Offer::Missing,
        },
        Some(max) => Offer::Extra(max.min(3)),
    }
}
/// HNH: DLSS-G chosen now comes with the next start, and changes nothing of this run.
pub(super) fn at_next_start() -> bool {
    matches!(offer(), Offer::NextStart(_))
}
fn allowed(extra: u32, cap: Offer) -> bool {
    extra == 0 || matches!(cap,Offer::Extra(max)|Offer::NextStart(max) if extra<=max && extra<=3)
}
pub(super) fn hidden(extra: u32) -> bool {
    if extra == 0 { return false; }
    match route() {
        Route::Legacy => false,
        Route::Hybrid => true,
        r => compatible(extra, offer(), r).is_err(),
    }
}
fn fsr_or_auto(value: Option<f64>) -> bool {
    matches!(value, None | Some(2.0))
}
pub(super) fn hidden_provider(value: Option<f64>) -> bool {
    match route() {
        Route::HybridChoice => !matches!(value, Some(2.0)) && !(value==Some(1.0) && larp_gpu::dlssfg::c23_sl_ready()),
        Route::HybridFsr => !fsr_or_auto(value),
        _=>false,
    }
}
pub(super) fn value(opt: &Opt, pick: Pick) -> String {
    if opt.def.target == Target::FrameGenerator && pick.is_none() && route() == Route::HybridFsr {
        return "Auto (FSR)".to_owned();
    }
    opt.text(pick)
}
fn compatible(extra: u32, cap: Offer, r: Route) -> Result<(), &'static str> {
    if extra == 0 || r == Route::Legacy {
        return Ok(());
    }
    if r == Route::Hybrid {
        return Err("Choisis DirectX 12 dans le lanceur pour activer la generation.");
    }
    if r == Route::HybridFsr && extra != 1 {
        return Err("Vulkan hybride + accepte uniquement FSR x2 ou Desactive.");
    }
    match cap {
        Offer::Pending => Err("Capacites en attente. Reessaie apres le chargement."),
        Offer::Missing => {
            Err("Fournisseur indisponible. Verifie le module ou choisis un autre moteur.")
        }
        _ if !allowed(extra, cap) => {
            Err("Mode hors capacites. La preference enregistree reste inchangee.")
        }
        _ => Ok(()),
    }
}
pub(super) fn validate(s: &State, o: usize, to: Pick) -> Result<(), &'static str> {
    let d = s.opts[o].def;
    if !matches!(d.target, Target::FrameGeneration | Target::FrameGenerator)
        || route() == Route::Legacy
    {
        return Ok(());
    }
    if d.target == Target::FrameGenerator {
        if s.opts
            .iter()
            .any(|a| a.def.target == Target::FrameGeneration
                && (a.written().unwrap_or(0.0) > 0.0 || a.wanted.is_some_and(|i| a.def.choices[i].value > 0.0)))
        {
            return Err("Desactive la generation avant de changer de fournisseur.");
        }
        if matches!(route(), Route::HybridFsr|Route::HybridChoice) {
            if larp_gpu::dlssfg::running().is_some() || larp_gpu::dlssfg::generated_each() != 0 {
                return Err("Arret en cours. Attends la fin de la generation.");
            }
            if hidden_provider(to.map(|i| d.choices[i].value)) {
                return Err("Choisis un generateur disponible sur cette sortie Vulkan.");
            }
        }
        return Ok(());
    }
    let count = to.map_or(0, |i| d.choices[i].value as u32);
    if count > 0 && route() == Route::HybridFsr {
        // Recheck the live surface and effective profile on confirmation.
        if !larp_gpu::c22_vulkan_image() {
            return Err("Image Vulkan indisponible. Generation desactivee.");
        }
        if !s.opts.iter().any(|a| a.def.target == Target::FrameGenerator && fsr_or_auto(a.written())) {
            return Err("Choisis FSR comme fournisseur avant d'activer x2.");
        }
    }
    if count>0 && route()==Route::HybridChoice {
        if !larp_gpu::c22_vulkan_image(){return Err("Surface Vulkan indisponible.");}
        let provider=s.opts.iter().find(|a| a.def.target==Target::FrameGenerator).and_then(|a|a.written());
        if hidden_provider(provider) {return Err("Selectionne DLSS-G ou FSR dans Frame generator.");}
        if provider==Some(2.0) && count!=1 {return Err("FSR prend en charge x2.");}
    }
    compatible(count, offer(), route())
}
pub(super) fn info(o: &Opt) -> Option<String> {
    if o.def.target == Target::FrameGenerator && route() == Route::HybridFsr && o.env.is_none() {
        return Some("Auto utilise FSR. Coupe la generation pour changer de fournisseur.".into());
    }
    if o.def.target == Target::FrameGenerator && route()==Route::HybridChoice && o.env.is_none(){
        return Some(if larp_gpu::dlssfg::c23_sl_ready() {
            "Vulkan +. Coupe la generation pour choisir DLSS-G ou FSR."
        }else{"DLSS-G indisponible sur cette sortie. FSR x2 reste optionnel."}.into());
    }
    if o.def.target != Target::FrameGeneration || route() == Route::Legacy {
        return None;
    }
    if o.env.is_some() {
        return Some("Valeur imposee pour cette session. Profil conserve.".into());
    }
    if route() == Route::HybridFsr {
        return Some(if !larp_gpu::c22_vulkan_image() {
            "Image Vulkan non confirmee. Generation indisponible."
        } else {
            match offer() {
                Offer::Pending => "FSR en attente. Reessaie apres le chargement.",
                Offer::Missing => "Verifie le module FSR et choisis FSR comme fournisseur.",
                Offer::Extra(_) if o.written().unwrap_or(0.0) > 1.0 =>
                    "Mode conserve mais incompatible. Choisis Desactive ou FSR x2.",
                Offer::Extra(_) if o.written().unwrap_or(0.0) == 1.0 =>
                    "FSR x2 demande. Consulter les mesures pour la cadence reelle.",
                Offer::Extra(_) | Offer::NextStart(_) => "Vulkan hybride +. FSR x2 disponible. DLSS-G via DirectX 12.",
            }
        }.into());
    }
    if route() == Route::Hybrid {
        return Some(
            "Vulkan hybride + actif ou demande. Generation via DirectX 12 au lancement.".into(),
        );
    }
    if o.written().unwrap_or(0.0) > 0.0 {
        return None;
    }
    if let Offer::NextStart(max) = offer() {
        return Some(match o.wanted.map(|i| o.def.choices[i].value as u32) {
            Some(n @ 1..) => format!("DLSS-G x{} enregistré : il démarre au prochain lancement du jeu.", n + 1),
            _ => format!("DLSS-G jusqu'à x{} : choisi ici, il démarre au prochain lancement.", max + 1),
        });
    }
    match offer() {
        Offer::NextStart(_) => None, // said above
        Offer::Pending => Some("Capacites en attente. La preference reste enregistree.".into()),
        Offer::Missing => Some(
            larp_gpu::dlssfg::offered()
                .err()
                .unwrap_or_else(|| "Fournisseur indisponible.".into()),
        ),
        Offer::Extra(n) => larp_gpu::dlssfg::offered().ok().map(|(g, _)| {
            format!(
                "Desactive. {} propose jusqu'a x{}. Entree ou A pour choisir.",
                g.name(),
                n + 1
            )
        }),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c22_requires_each_signal_and_fsr_only() {
        for mask in 0..16 {
            let yes = |bit| mask & bit != 0;
            let r = select_route(yes(1), yes(2), yes(4), yes(8));
            assert_eq!(r == Route::HybridFsr, mask == 15);
            assert!(compatible(0, Offer::Missing, r).is_ok());
            if yes(1) && yes(2) {
                for n in 1..=4 {
                    assert_eq!(compatible(n, Offer::Extra(3), r).is_ok(), mask == 15 && n == 1);
                }
            }
        }
        assert!(!fsr_or_auto(Some(1.0)));
        assert!(!fsr_or_auto(Some(3.0)));
        assert!(fsr_or_auto(Some(2.0)));
        assert!(fsr_or_auto(None));
        assert!(compatible(1, Offer::Pending, Route::HybridFsr).is_err());
        assert!(compatible(1, Offer::Missing, Route::HybridFsr).is_err());
    }
    #[test]
    fn simulated_matrix() {
        for cap in [
            Offer::Pending,
            Offer::Missing,
            Offer::Extra(1),
            Offer::Extra(2),
            Offer::Extra(3),
            Offer::NextStart(1),
            Offer::NextStart(3),
        ] {
            for r in [Route::Dxgi, Route::Hybrid] {
                assert!(compatible(0, cap, r).is_ok());
                for n in 1..=4 {
                    assert_eq!(
                        compatible(n, cap, r).is_ok(),
                        r == Route::Dxgi && matches!(cap,Offer::Extra(m) | Offer::NextStart(m) if n<=m)
                    );
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn c23_hybrid_only_off_and_offered_multipliers(){
    for cap in 0..=3{
        for ask in 0..=4{
            assert_eq!(compatible(ask,Offer::Extra(cap),Route::HybridChoice).is_ok(),ask<=cap);
        }
    }
    assert!(compatible(0,Offer::Missing,Route::HybridChoice).is_ok());
    assert!(compatible(1,Offer::Pending,Route::HybridChoice).is_err());
}
