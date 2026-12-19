//! Automatic defaults only for the measured fixed Direct + four-manager
//! profile. Each flag has an explicit off switch for isolated comparisons.
use std::sync::OnceLock;
fn direct(mut get: impl FnMut(&str) -> Option<String>, flow: bool) -> bool {
    flow && get("HNH_GPT_1930_RC2_EXTERNAL").as_deref() == Some("1")
        && get("LARP_DEFER_LISTS").as_deref() == Some("1")
        && matches!(get("LARP_THIN_TRACE_MS").as_deref(), None | Some("0"))
        && matches!(get("HNH_GPT_1930_RC2_SPLIT").as_deref(), None | Some("0"))
}
fn choose(request: Option<&str>, auto: bool, diagnostics: bool) -> bool {
    !diagnostics
        && match request {
            Some(v) => v == "1",
            None => auto,
        }
}
pub(crate) fn selected(flag: &str) -> bool {
    static AUTO: OnceLock<bool> = OnceLock::new();
    let auto = *AUTO.get_or_init(|| {
        direct(
            |k| std::env::var(k).ok(),
            crate::c29_profile::selected("FLOW"),
        )
    });
    let req = std::env::var_os(flag);
    choose(
        req.as_deref().map(|s| s.to_str().unwrap_or("")),
        auto,
        cfg!(feature = "diagnostics"),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c31_profiles_cancel_and_restore() {
        for n in 0..32 {
            let auto = direct(
                |name| {
                    Some(
                        match name {
                            "HNH_GPT_1930_RC2_EXTERNAL" => {
                                if n & 1 == 0 {
                                    "1"
                                } else {
                                    "0"
                                }
                            }
                            "LARP_DEFER_LISTS" => {
                                if n & 2 == 0 {
                                    "1"
                                } else {
                                    "auto"
                                }
                            }
                            "LARP_THIN_TRACE_MS" => {
                                if n & 4 == 0 {
                                    "0"
                                } else {
                                    "1"
                                }
                            }
                            "HNH_GPT_1930_RC2_SPLIT" => {
                                if n & 8 == 0 {
                                    "0"
                                } else {
                                    "1"
                                }
                            }
                            _ => unreachable!(),
                        }
                        .into(),
                    )
                },
                n & 16 == 0,
            );
            assert_eq!(auto, n == 0);
            for request in [None, Some("0"), Some("1"), Some(""), Some("invalid")] {
                assert!(!choose(request, auto, true));
                assert_eq!(
                    choose(request, auto, false),
                    request == Some("1") || (request.is_none() && n == 0)
                );
            }
        }
    }
}
