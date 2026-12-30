use cfg_aliases::cfg_aliases;

fn main() {
    // Setup cfg aliases
    cfg_aliases! {
        // Convenience aliases
        wasm_browser: { all(target_family = "wasm", target_os = "unknown") },
        // Limited POSIX platforms (not wasm)
        // HNH : Windows aussi. Ses interfaces se lisaient par WMI et par une question ARP a la box, sur le fil du reseau.
        posix_minimal: { any(target_os = "espidf", target_os = "windows") },
        // Platforms where the `netdev` crate is available, i.e. everything
        // except esp-idf and wasm-in-browser. Keep in sync with the `netdev`
        // dependency target gate in Cargo.toml.
        netdev: { not(any(target_os = "espidf", target_os = "windows", all(target_family = "wasm", target_os = "unknown"))) },
        // BSD-derived platforms that share the `AF_ROUTE` routing-socket code.
        bsd: { any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "macos", target_os = "ios", target_os = "tvos") },
        // illumos and its derivatives (OmniOS, SmartOS, ...).
        illumos: { target_os = "illumos" },
    }
}
