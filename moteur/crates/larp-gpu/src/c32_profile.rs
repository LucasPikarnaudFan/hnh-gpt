//! C32. One immutable switchboard. Never read or format an environment
//! variable from the per-draw hot path. The current launcher can still
//! reproduce the exact C31 defaults when the master switch is absent.
use std::sync::OnceLock;
const MODES: [&str; 5] = ["SCHED", "PIPE", "VRAM", "UPLOAD", "BIND"];
fn configure(mut get: impl FnMut(&str) -> Option<String>, flow: bool, debug: bool) -> u8 {
    if !flow
        || debug
        || get("LARP_HNH_C32_PC").as_deref() != Some("1")
        || get("HNH_GPT_1930_RC2_EXTERNAL").as_deref() != Some("1")
        || get("LARP_DEFER_LISTS").as_deref() != Some("1")
        || ![
            "HNH_GPT_1930_RC2_SPLIT",
            "HNH_GPT_1930_TIMING",
            "LARP_THIN_TRACE_MS",
        ]
        .iter()
        .all(|k| matches!(get(k).as_deref(), None | Some("0")))
    {
        return 0;
    }
    let mut mask = 0;
    for (i, key) in MODES.iter().enumerate() {
        match get(&format!("LARP_HNH_C32_{key}")).as_deref() {
            None if *key == "UPLOAD" => {}
            None | Some("1") => mask |= 1 << i,
            Some("0") => {}
            _ => return 0,
        }
    }
    mask
}
#[inline]
pub(crate) fn selected(name: &str) -> bool {
    static ACTIVE: OnceLock<u8> = OnceLock::new();
    let mask = *ACTIVE.get_or_init(|| {
        let mask = configure(
            |k| std::env::var_os(k).map(|s| s.to_string_lossy().into_owned()),
            crate::c29_profile::selected("FLOW"),
            cfg!(feature = "diagnostics"),
        );
        #[cfg(not(test))]
        tracing::info!(
            "hnh c32 pc sched={} pipe={} vram={} upload={} bind={}",
            mask & 1 != 0,
            mask & 2 != 0,
            mask & 4 != 0,
            mask & 8 != 0,
            mask & 16 != 0
        );
        mask
    });
    let bit = match name {
        "PC" => 31,
        "SCHED" => 1,
        "PIPE" => 2,
        "VRAM" => 4,
        "UPLOAD" => 8,
        "BIND" => 16,
        _ => 0,
    };
    (mask & bit) != 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c32_live_selection() {
        if let Ok(s) = std::env::var("HNH_RC2_EXPECT_C32") {
            let mask = s.parse::<u8>().unwrap();
            assert_eq!(selected("PC"), mask != 0);
            for (i, k) in MODES.iter().enumerate() {
                assert_eq!(selected(k), mask & (1 << i) != 0, "{k}");
            }
        }
    }
    #[test]
    fn c32_default_keeps_upload_opt_in() {
        let get = |key: &str| {
            matches!(
                key,
                "LARP_HNH_C32_PC" | "HNH_GPT_1930_RC2_EXTERNAL" | "LARP_DEFER_LISTS"
            )
            .then(|| "1".to_owned())
        };
        assert_eq!(configure(get, true, false), 23);
    }
    #[test]
    fn c32_control_matrix() {
        for expected in 0..32u8 {
            let get = |key: &str| {
                for (i, m) in MODES.iter().enumerate() {
                    if key == format!("LARP_HNH_C32_{m}") {
                        return Some(((expected >> i) & 1).to_string());
                    }
                }
                matches!(
                    key,
                    "LARP_HNH_C32_PC" | "HNH_GPT_1930_RC2_EXTERNAL" | "LARP_DEFER_LISTS"
                )
                .then(|| "1".to_owned())
            };
            assert_eq!(configure(get, true, false), expected);
            assert_eq!(configure(get, false, false), 0);
            assert_eq!(configure(get, true, true), 0);
            for k in [
                "LARP_HNH_C32_PC",
                "HNH_GPT_1930_RC2_EXTERNAL",
                "LARP_DEFER_LISTS",
            ] {
                assert_eq!(
                    configure(|s| if s == k { None } else { get(s) }, true, false),
                    0
                );
            }
            for k in [
                "HNH_GPT_1930_RC2_SPLIT",
                "HNH_GPT_1930_TIMING",
                "LARP_THIN_TRACE_MS",
                "LARP_HNH_C32_BIND",
            ] {
                assert_eq!(
                    configure(
                        |s| if s == k { Some("2".into()) } else { get(s) },
                        true,
                        false
                    ),
                    0
                );
            }
        }
        assert!(!selected("UNKNOWN"));
    }
}
