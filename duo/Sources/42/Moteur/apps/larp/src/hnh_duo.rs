// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from the hosted API in 4PlayersCoop 1.1.0, 2026-12-19.
// HNH RC3: require the isolated Duo package. No local shared-camera or
// input-routing patch. No unverified fallback to a different engine.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const SUPPORTED_TIMESTAMP: u32 = 1_794_606_036;
const DLL_LOAD_DIR_AND_DEFAULT_DIRS: u32 = 0x1100;

#[repr(C)]
struct TitleInfo {
    struct_size: u32,
    version: u32,
    image_base: *mut c_void,
    image_size: u64,
    exe_path: *const u16,
}

const _: () = assert!(std::mem::size_of::<TitleInfo>() == 32);
type HostedStart = unsafe extern "C" fn(*const TitleInfo) -> i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

fn folder() -> std::io::Result<PathBuf> {
    use std::{env, fs, io};
    let missing = || io::Error::other("HNH C22-07 requires an isolated Duo session");
    let path = |n: &str| {
        env::var_os(n)
            .map(PathBuf::from)
            .ok_or_else(missing)?
            .canonicalize()
    };
    let dir = path("C22_DUO_DIR")?;
    let root = path("VICTORY_SCRIPTHOOK_DIR")?;
    let app = env::current_exe()?.canonicalize()?;
    let kit = app.parent().and_then(Path::parent).ok_or_else(missing)?;

    let sessions = kit.join("online").join("Duo-C22-05").join("sessions");
    let cache = match env::var("C22_DUO_SERIE").as_deref() {
        Ok("X") => sessions.join("cache-X"),
        Ok("S") => sessions.join("cache-S"),
        _ => return Err(missing()),
    };
    if dir.parent() != Some(&sessions)
        || !matches!(env::var("C22_DUO_LOCAL").as_deref(), Ok("0" | "1"))
        || env::var("C22_DUO_INSTANCE")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or_default()
            == 0
        || path("LARP_DATA_DIR")? != dir.join("data")
        || path("LARP_CACHE_DIR")? != cache
        || root != dir.join("runtime")
        || env::current_dir()?.canonicalize()? != dir
    {
        return Err(missing());
    }
    let shvi = root.join("shvi");
    let plugins = shvi.join("plugins");
    for name in [
        "shvi_core.dll",
        "plugins/C22Duo.asi",
        "natives/1794606036.json",
        "coop.ini",
    ] {
        let file = name
            .split('/')
            .fold(shvi.clone(), |base, part| base.join(part));
        if !file.is_file() || file.canonicalize()? != file {
            return Err(missing());
        }
    }
    if fs::read_dir(plugins)?.count() != 1 {
        return Err(missing());
    }
    Ok(root)
}


// Mode selection is independent of the title. Do not silently run solo
// if a Duo session is incomplete, nor accept inherited network settings.
pub(crate) fn is_duo() -> anyhow::Result<bool> {
    use std::env;
    match env::var("HNH_GPT_1942_MODE").as_deref() {
        Ok("solo") => {
            let mixed = env::vars_os().any(|(name, _)| {
                let key = name.to_string_lossy().to_ascii_uppercase();
                ["C22_", "VICTORY_", "HNH_DUO_"].iter().any(|p| key.starts_with(*p))
            });
            anyhow::ensure!(!mixed, "Solo/Duo environment conflict");
            anyhow::ensure!(env::var("LARP_NO_MODS").as_deref() == Ok("1"), "Isolated solo required");
            anyhow::ensure!(matches!(env::var("HNH_GPT_SERIE").as_deref(), Ok("X" | "S")), "Series required");
            Ok(false)
        }
        Ok("duo") if env::var("VICTORY_SCRIPTHOOK").as_deref() == Ok("1") => Ok(true),
        _ => anyhow::bail!("Explicit HNH 1.9.42 mode required"),
    }
}

pub(crate) fn check_solo() -> anyhow::Result<()> {
    anyhow::ensure!(!is_duo()?, "Solo required");
    let data = std::env::var_os("LARP_DATA_DIR").ok_or_else(|| anyhow::anyhow!("Data required"))?;
    let cache = std::env::var_os("LARP_CACHE_DIR").ok_or_else(|| anyhow::anyhow!("Cache required"))?;
    let data = PathBuf::from(data).canonicalize()?;
    let cache = PathBuf::from(cache).canonicalize()?;
    anyhow::ensure!(data.is_dir() && cache.is_dir() && data != cache && data.parent() == cache.parent(), "Check profile paths");
    println!("HNH 1.9.42 SOLO {} ready", std::env::var("HNH_GPT_SERIE")?);
    Ok(())
}

pub(crate) fn check() -> anyhow::Result<()> {
    anyhow::ensure!(is_duo()?, "Duo required");
    folder()?;
    println!("HNH 1.9.42 DUO C22-07 ready");
    Ok(())
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// The original HNH solver has finished binding the local title.
pub(crate) fn start(
    title_dir: &Path,
    base: usize,
    size: u64,
    timestamp: u32,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        std::env::var("VICTORY_SCRIPTHOOK").as_deref() == Ok("1"),
        "Duo session required"
    );
    anyhow::ensure!(
        timestamp == SUPPORTED_TIMESTAMP,
        "Unsupported Duo title version"
    );
    let root = folder()?;
    anyhow::ensure!(
        !root.starts_with(title_dir.canonicalize()?),
        "Duo requires a separate folder"
    );
    let dll = root.join("shvi/shvi_core.dll");
    // SAFETY: the absolute path is nul-terminated and all loader arguments are valid.
    let module = unsafe {
        LoadLibraryExW(
            wide(&dll).as_ptr(),
            std::ptr::null_mut(),
            DLL_LOAD_DIR_AND_DEFAULT_DIRS,
        )
    };
    anyhow::ensure!(!module.is_null(), "HNH Duo local runtime unavailable");
    // SAFETY: this is a live module and the export name is a C string.
    let entry = unsafe { GetProcAddress(module, c"victory_on_title_mapped".as_ptr().cast()) };
    if entry.is_null() {
        // SAFETY: no exported function has been called and this is our loader reference.
        unsafe { FreeLibrary(module) };
        anyhow::bail!("Duo runtime ABI unavailable");
    }
    // The fake title path selects the local shvi directory. Keep it for the
    // life of the process, including any deferred initialization by the core.
    let path = Box::leak(wide(&root.join("game_scarlett_master.exe")).into_boxed_slice());
    let info = TitleInfo {
        struct_size: std::mem::size_of::<TitleInfo>() as u32,
        version: 1,
        image_base: base as *mut c_void,
        image_size: size,
        exe_path: path.as_ptr(),
    };
    // SAFETY: the named export has the published hosted ABI. The caller keeps
    // the bound image mapped throughout execution. Keep the loaded DLL alive
    // because hosted startup may have started a worker or installed callbacks.
    let result = unsafe { std::mem::transmute::<*const c_void, HostedStart>(entry)(&info) };
    anyhow::ensure!(result == 0, "HNH Duo refused startup ({result})");
    eprintln!("HNH RC3 C22-07: runtime accepted");
    Ok(())
}
