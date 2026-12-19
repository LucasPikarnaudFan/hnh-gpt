//! C29 management experiments are selected once, on a CPU-only baseline.
const MODES: [&str; 16] = [
    "PSO", "THIN", "MEMORY", "FEED", "IO", "PREP", "INDEX", "QUEUE", "PIPE", "CACHE", "STREAM",
    "UPLOAD", "RETURN", "STORAGE", "DISPATCH", "FLOW",
];
fn accepts(name: &str, mut get: impl FnMut(&str) -> Option<String>) -> bool {
    MODES.contains(&name)
        && get(&format!("LARP_HNH_C29_{name}")).as_deref() == Some("1")
        && get("LARP_HNH_C26_SUBMIT").as_deref() == Some("cpu")
        && matches!(get("LARP_HNH_C27_CPU_MASK").as_deref(), None | Some("63"))
        && MODES
            .into_iter()
            .filter(|v| *v != name)
            .map(|v| format!("LARP_HNH_C29_{v}"))
            .chain(
                ["THIN_DRAIN", "DRAIN", "BOUND", "PARTS", "OWNER_FILTER"]
                    .map(|v| format!("LARP_HNH_C27_{v}")),
            )
            .all(|v| matches!(get(&v).as_deref(), None | Some("0" | "off" | "")))
}
pub(crate) fn selected(name: &str) -> bool {
    accepts(name, |k| std::env::var(k).ok())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_management_conflicts() {
        for name in MODES {
            for other in MODES {
                let ok = accepts(name, |k| {
                    if k == "LARP_HNH_C26_SUBMIT" {
                        Some("cpu".into())
                    } else if k == format!("LARP_HNH_C29_{name}")
                        || k == format!("LARP_HNH_C29_{other}")
                    {
                        Some("1".into())
                    } else {
                        None
                    }
                });
                assert_eq!(ok, name == other);
            }
            assert!(!accepts(name, |_| Some("1".into())));
        }
    }
}
