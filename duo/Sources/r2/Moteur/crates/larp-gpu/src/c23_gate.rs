//! C23 R2. Le collecteur arme le passage puis émet des impulsions locales.
//! Un seul contrôle non bloquant à la présentation, aucune I/O de fichier.
use std::sync::{OnceLock,atomic::{AtomicBool,AtomicU64,Ordering}};
use std::time::Instant;
use windows_sys::Win32::System::Threading::{OpenEventW, WaitForSingleObject};
static ACTIVE: AtomicBool = AtomicBool::new(false);
static REQUEST: OnceLock<Option<(usize,Instant)>> = OnceLock::new();
static LAST: AtomicU64 = AtomicU64::new(0);

#[inline] pub(crate) fn active() -> bool { ACTIVE.load(Ordering::Relaxed) }
pub(crate) fn poll() {
    let Some((handle, base)) = REQUEST.get_or_init(|| {
        let id = std::env::var("HNH_C23_GATE").ok()?;
        if id.len()!=26 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'){return None;}
        let key = format!("Local\\HNH-C23R2-{id}\0").encode_utf16().collect::<Vec<_>>();
        // SYNCHRONIZE seul. Le handle est borné à un par processus.
        let h = unsafe { OpenEventW(0x0010_0000, 0, key.as_ptr()) };
        if h.is_null(){None}else{Some((h as usize, Instant::now()))}
    }) else { return };
    let us = base.elapsed().as_micros() as u64 + 1;
    let pulse = unsafe {WaitForSingleObject(*handle as _,0)} == 0;
    if pulse { LAST.store(us,Ordering::Relaxed); }
    let last = LAST.load(Ordering::Relaxed);
    ACTIVE.store(last!=0 && us.saturating_sub(last)<1_000_000,Ordering::Relaxed);
}