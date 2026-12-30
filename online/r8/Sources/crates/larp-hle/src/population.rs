//! Live crowd/traffic population scaling (`larp_game::hooks::Population`) for
//! reducing dense-scene CPU and draw overhead.
//!
//! Population density getters in the title return a `f32` multiplier in `xmm0`.
//! Multiplying those return values live scales ambient pedestrian counts,
//! scenario peds, active traffic vehicles, and parked vehicles without waiting
//! for a restart or modifying assets.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const MAX_DENSITY_SCALE: f32 = 1.5;

struct HookTargets {
    crowd_cap: &'static AtomicU32,
    crowd: &'static AtomicU32,
    traffic: &'static AtomicU32,
}

struct PopulationState {
    crowd_scale_bits: AtomicU32,
    crowd_cap_scale_bits: AtomicU32,
    traffic_scale_bits: AtomicU32,
    /// HNH (`LARP_HNH_REGULATEUR`): the share of the player's crowd and traffic the title gets for now ([`regler`]).
    crowd_share_bits: AtomicU32,
    traffic_share_bits: AtomicU32,
    crowd_hooked: AtomicBool,
    traffic_hooked: AtomicBool,
    targets: OnceLock<HookTargets>,
}

static STATE: PopulationState = PopulationState::new();

fn clamp_scale(scale: Option<f32>) -> f32 {
    match scale {
        Some(v) if v.is_finite() => v.clamp(0.0, MAX_DENSITY_SCALE),
        _ => 1.0,
    }
}

impl PopulationState {
    const fn new() -> Self {
        Self {
            crowd_scale_bits: AtomicU32::new(1.0_f32.to_bits()),
            crowd_cap_scale_bits: AtomicU32::new(1.0_f32.to_bits()),
            traffic_scale_bits: AtomicU32::new(1.0_f32.to_bits()),
            crowd_share_bits: AtomicU32::new(1.0_f32.to_bits()),
            traffic_share_bits: AtomicU32::new(1.0_f32.to_bits()),
            crowd_hooked: AtomicBool::new(false),
            traffic_hooked: AtomicBool::new(false),
            targets: OnceLock::new(),
        }
    }

    fn set_hook_targets(
        &self,
        crowd_cap: &'static AtomicU32,
        crowd: &'static AtomicU32,
        traffic: &'static AtomicU32,
    ) {
        let _ = self.targets.set(HookTargets {
            crowd_cap,
            crowd,
            traffic,
        });
        self.sync_targets();
    }

    fn mark_hooked(&self, crowd: bool, traffic: bool) {
        self.crowd_hooked.store(crowd, Ordering::Release);
        self.traffic_hooked.store(traffic, Ordering::Release);
        self.sync_targets();
    }

    fn sync_targets(&self) {
        if let Some(t) = self.targets.get() {
            t.crowd_cap.store(self.effective_crowd_cap().to_bits(), Ordering::Release);
            t.crowd.store(self.effective_crowd().to_bits(), Ordering::Release);
            t.traffic.store(self.effective_traffic().to_bits(), Ordering::Release);
        }
    }

    fn set_crowd(&self, scale: Option<f32>) {
        let s = clamp_scale(scale);
        let cap = s.min(1.0).to_bits();
        let dens = s.to_bits();
        self.crowd_cap_scale_bits.store(cap, Ordering::Release);
        self.crowd_scale_bits.store(dens, Ordering::Release);
        self.sync_targets();
    }

    fn crowd(&self) -> f32 {
        f32::from_bits(self.crowd_scale_bits.load(Ordering::Acquire))
    }

    fn crowd_cap(&self) -> f32 {
        f32::from_bits(self.crowd_cap_scale_bits.load(Ordering::Acquire))
    }

    fn is_crowd_hooked(&self) -> bool {
        self.crowd_hooked.load(Ordering::Acquire)
    }

    /// HNH : les parts du moment, de 0 à 1, sans toucher à ce que le joueur a choisi ([`Self::crowd`], [`Self::traffic`]).
    fn regler(&self, foule: f32, trafic: f32) {
        let part = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 }.to_bits();
        let (foule, trafic) = (part(foule), part(trafic));
        let avant = (self.crowd_share_bits.swap(foule, Ordering::AcqRel), self.traffic_share_bits.swap(trafic, Ordering::AcqRel));
        if avant != (foule, trafic) {
            self.sync_targets();
        }
    }

    fn crowd_share(&self) -> f32 {
        f32::from_bits(self.crowd_share_bits.load(Ordering::Acquire))
    }

    fn effective_crowd(&self) -> f32 {
        if self.is_crowd_hooked() {
            self.crowd() * self.crowd_share()
        } else {
            1.0
        }
    }

    /// As if the player had chosen that share of his crowd: at a whole share, his cap as it was.
    fn effective_crowd_cap(&self) -> f32 {
        if self.is_crowd_hooked() {
            self.crowd_cap().min(self.crowd() * self.crowd_share())
        } else {
            1.0
        }
    }

    fn set_traffic(&self, scale: Option<f32>) {
        let dens = clamp_scale(scale).to_bits();
        self.traffic_scale_bits.store(dens, Ordering::Release);
        self.sync_targets();
    }

    fn traffic(&self) -> f32 {
        f32::from_bits(self.traffic_scale_bits.load(Ordering::Acquire))
    }

    fn is_traffic_hooked(&self) -> bool {
        self.traffic_hooked.load(Ordering::Acquire)
    }

    fn effective_traffic(&self) -> f32 {
        if self.is_traffic_hooked() {
            self.traffic() * f32::from_bits(self.traffic_share_bits.load(Ordering::Acquire))
        } else {
            1.0
        }
    }

    fn crowd_status(&self) -> String {
        if self.is_crowd_hooked() {
            String::new()
        } else {
            "Crowd density hooks are unavailable for this build.".to_owned()
        }
    }

    fn traffic_status(&self) -> String {
        if self.is_traffic_hooked() {
            String::new()
        } else {
            "Traffic density hooks are unavailable for this build.".to_owned()
        }
    }
}

/// Registers local hook atomics in the binary crate so naked detours can
/// load scale factors with a single local RIP-relative `vmulss`.
pub fn set_hook_targets(
    crowd_cap: &'static AtomicU32,
    crowd: &'static AtomicU32,
    traffic: &'static AtomicU32,
) {
    STATE.set_hook_targets(crowd_cap, crowd, traffic);
}

/// Marks whether crowd (`ped_desired_scale`, `ped_density`, `ped_scenario_density`)
/// and traffic (`vehicle_density`, `vehicle_parked_density`) hook groups were all
/// placed cleanly for this executable build. Incomplete groups stay locked at `1.0`.
pub fn mark_hooked(crowd: bool, traffic: bool) {
    STATE.mark_hooked(crowd, traffic);
}

/// Sets the live ambient pedestrian & scenario crowd density multiplier (`0.0..=1.5`, `None` -> `1.0`).
/// Desired active-pool cap scale is clamped to `<= 1.0` so pool capacity is never exceeded.
pub fn set_crowd(scale: Option<f32>) {
    STATE.set_crowd(scale);
}

/// Current requested pedestrian crowd density multiplier.
pub fn crowd() -> f32 {
    STATE.crowd()
}

/// Current requested pedestrian desired-cap multiplier (clamped to `<= 1.0`).
pub fn crowd_cap() -> f32 {
    STATE.crowd_cap()
}

/// Sets the live road & parked traffic density multiplier (`0.0..=1.5`, `None` -> `1.0`).
pub fn set_traffic(scale: Option<f32>) {
    STATE.set_traffic(scale);
}

/// Current requested vehicle traffic density multiplier.
pub fn traffic() -> f32 {
    STATE.traffic()
}

/// HNH (`LARP_HNH_REGULATEUR`, `larp_gpu::hnh_regulateur`) : la part de la foule et du trafic du joueur que le jeu reçoit
/// pour l'instant, de 0 à 1. Ses choix, ce que F10 montre et `settings.ini` ne changent pas.
pub(crate) fn regler(foule: f32, trafic: f32) {
    STATE.regler(foule, trafic);
}

/// Status string for F10 `crowd_density` diagnostics when crowd hooks are unavailable.
pub fn crowd_status() -> String {
    STATE.crowd_status()
}

/// Status string for F10 `traffic_density` diagnostics when traffic hooks are unavailable.
pub fn traffic_status() -> String {
    STATE.traffic_status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowd_and_traffic_scales_clamp_safely() {
        set_crowd(None);
        assert_eq!(crowd(), 1.0);
        assert_eq!(crowd_cap(), 1.0);
        set_crowd(Some(-0.5));
        assert_eq!(crowd(), 0.0);
        assert_eq!(crowd_cap(), 0.0);
        set_crowd(Some(2.5));
        assert_eq!(crowd(), 1.5);
        assert_eq!(crowd_cap(), 1.0);
        set_crowd(Some(f32::NAN));
        assert_eq!(crowd(), 1.0);

        set_traffic(None);
        assert_eq!(traffic(), 1.0);
        set_traffic(Some(-1.0));
        assert_eq!(traffic(), 0.0);
        set_traffic(Some(3.0));
        assert_eq!(traffic(), 1.5);
        set_traffic(Some(f32::INFINITY));
        assert_eq!(traffic(), 1.0);

        set_crowd(None);
        set_traffic(None);
    }

    #[test]
    fn partial_hook_readiness_locks_failed_group_scales() {
        static TEST_CROWD_CAP: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
        static TEST_CROWD: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
        static TEST_TRAFFIC: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

        let state = PopulationState::new();
        let bits = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Acquire));

        state.set_crowd(Some(0.4));
        state.set_traffic(Some(0.6));
        state.set_hook_targets(&TEST_CROWD_CAP, &TEST_CROWD, &TEST_TRAFFIC);
        assert_eq!(bits(&TEST_CROWD_CAP), 1.0);
        assert_eq!(bits(&TEST_CROWD), 1.0);
        assert_eq!(bits(&TEST_TRAFFIC), 1.0);

        state.mark_hooked(false, true);
        assert_eq!(bits(&TEST_CROWD_CAP), 1.0);
        assert_eq!(bits(&TEST_CROWD), 1.0);
        assert!((bits(&TEST_TRAFFIC) - 0.6).abs() < 1e-6);

        state.mark_hooked(true, true);
        assert!((bits(&TEST_CROWD_CAP) - 0.4).abs() < 1e-6);
        assert!((bits(&TEST_CROWD) - 0.4).abs() < 1e-6);
        assert!((bits(&TEST_TRAFFIC) - 0.6).abs() < 1e-6);
    }

    /// HNH : une part du choix du joueur arrive au jeu ; son choix reste le sien, un nouveau choix garde la part, et la part
    /// entière rend, au bit près, ce que le jeu recevait avant. Sans accroche, rien n'arrive.
    #[test]
    fn hnh_une_part_de_la_foule_ne_change_pas_le_choix_du_joueur() {
        static PLAFOND: AtomicU32 = AtomicU32::new(0);
        static FOULE: AtomicU32 = AtomicU32::new(0);
        static TRAFIC: AtomicU32 = AtomicU32::new(0);
        let recu = || [&PLAFOND, &FOULE, &TRAFIC].map(|a| f32::from_bits(a.load(Ordering::Acquire)));
        let presque = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);

        let s = PopulationState::new();
        s.set_hook_targets(&PLAFOND, &FOULE, &TRAFIC);
        s.regler(0.5, 0.5);
        assert_eq!(recu(), [1.0; 3], "sans accroche");
        s.mark_hooked(true, true);
        assert!(presque(recu(), [0.5; 3]), "{:?}", recu());
        for (foule, trafic) in [(1.5, 1.2), (1.0, 1.0), (0.7, 0.3), (0.0, 0.0)] {
            s.regler(1.0, 1.0);
            s.set_crowd(Some(foule));
            s.set_traffic(Some(trafic));
            let entier = recu();
            assert_eq!(entier, [foule.min(1.0), foule, trafic]);
            s.regler(0.8, 0.6);
            // Une foule de 150 % à 80 % est une foule de 120 % : le nombre de places reste entier.
            assert!(presque(recu(), [(foule * 0.8).min(1.0), foule * 0.8, trafic * 0.6]), "{foule} : {:?}", recu());
            assert_eq!((s.crowd(), s.crowd_cap(), s.traffic()), (foule, foule.min(1.0), trafic), "le choix du joueur");
            s.set_crowd(Some(foule));
            assert!(presque(recu(), [(foule * 0.8).min(1.0), foule * 0.8, trafic * 0.6]), "un choix de F10 garde la part");
            s.regler(1.0, 1.0);
            assert_eq!(recu(), entier);
        }
        // Jamais plus que le choix du joueur, ni une part folle.
        s.set_crowd(Some(1.0));
        s.set_traffic(Some(1.0));
        for folle in [f32::NAN, f32::INFINITY, 3.0] {
            s.regler(folle, folle);
            assert_eq!(recu(), [1.0; 3], "{folle}");
        }
    }
}
