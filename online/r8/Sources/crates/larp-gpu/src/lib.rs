//! D3D12.X on host D3D12.
//!
//! D3D12.X records commands from code inlined into the title, which writes
//! packets into the command list while its put pointer is below a limit and
//! calls the list's method otherwise. Our lists keep the limits at zero, so
//! every command arrives here as a call, to be run on host D3D12. The
//! title's GPU addresses are CPU addresses (console memory is unified).
//!
//! [`device`] is the device object titles create, [`dxgi`] its adapter side,
//! [`resource`] heaps and resources, [`fence`] fences, [`queue`] command
//! queues, [`list`] command allocators and lists, [`descriptor`]
//! descriptor heaps, [`root`] root signatures, [`query`] query heaps,
//! [`signature`] command signatures, [`pipeline`] pipeline states,
//! [`frame`] frame pacing, [`object`] what all console graphics objects
//! share, [`console`] which console model the title sees. Planned:
//! `present` (swap chain).

pub(crate) use larp_core::c29_flow;
mod c29_profile;
mod c31_profile;
mod c32_profile;
/// Active only after the PC profile's common controls have been checked.
pub fn hnh_pc_active() -> bool {
    c32_profile::selected("PC")
}
mod c32_bind;
mod submitzones;
mod submitahead;
mod c23_chain;
mod c23_gate;
// HNH build: `LARP_HNH_DEUX_ETAGES` (P1).
mod deuxetages;
pub mod framewaits;
#[cfg(feature = "aftermath")]
mod aftermath;
mod allocators;
mod askwhy;
mod texheap;
mod barriers;
mod byteviews;
mod cullfirst;
pub mod nvprofile;
mod pix;
mod made;
mod heaps;
mod refill;
mod sparse;
pub mod cardmem;
mod hostmem;
mod poolheap;
mod ownedslab;
pub mod heapfeed;
mod loadring;
mod placement;
/// What ends the host's render passes, counted.
#[cfg(feature = "diagnostics")]
mod passes;
pub mod pager;
pub mod pieces;
/// Streamed mip levels on the card, under handles (in the title's memory's place).
pub mod mips;
mod detile_gpu;
mod bufobj;
/// The title's freed view slots, held back from its pool while lists in flight can name them.
pub mod slotfree;
/// Diagnostics: what each host descriptor shows, and those that show a destroyed object.
mod shows;
/// Diagnostics: the slots a material's texture-index table names, by what each names.
#[cfg(feature = "diagnostics")]
pub mod tableslots;
pub mod bvh;
pub mod dlss;
mod cadence_gpt;
pub mod dlssfg;
pub mod framewarp;
pub mod rr;
pub mod mip_bias;
pub mod ffx;
pub mod fsr;
pub mod xess;
pub mod xefg;
mod fsrfg;
pub mod capture;
pub mod console;
pub mod copyback;
#[cfg(feature = "diagnostics")]
mod constcheck;
#[cfg(feature = "diagnostics")]
pub mod passrec;
#[cfg(feature = "diagnostics")]
mod copystat;
/// The diagnostics build's counting allocator, for the binary to wrap its
/// own in.
#[cfg(feature = "diagnostics")]
pub use copystat::Counting;
pub mod descriptor;
pub mod device;
mod c21_omissions;
mod draw;
mod drivercache;
/// HNH build: `LARP_HNH_RAM_FROIDE`, cold pages given back once the pipelines are built.
mod hnh_ram;
/// HNH build: `LARP_HNH_MEMOIRE_GARDEE`, a floor under the game's RAM once the world is loaded (off by default).
mod hnh_ram_gardee;
/// HNH build, K0: `LARP_HNH_SONDE_COHERENCE`, the coherence probe (off by default).
mod hnh_sonde;
/// HNH build: `LARP_HNH_SONDE_CHARGEMENTS`, the loading probe (G0): our reads and
/// decompression for the title, and its waits for them, by frame and by thread.
pub mod hnh_chargements;
/// HNH build: `LARP_HNH_CHEMIN`, the processor's critical path (off by default): what each of
/// the title's threads waits for, who wakes it, and what each render phase really costs.
pub mod hnh_chemin;
/// Ce que les fils ont fait pendant une image trop longue (HNH, `LARP_HNH_LONGUES`).
mod hnh_longues;
/// HNH : les dessins de chaque étape du jeu, et la sonde de ce qu'elles coûtent (`LARP_HNH_DESSINS_ETAPE`,
/// `LARP_HNH_PASSES_SONDE`, coupés par défaut).
pub mod hnh_passes;
mod hnh_vides;
/// Ce que le moteur faisait quand le jeu s'est arrêté net (HNH, `LARP_HNH_TEMOIN`, coupé d'office).
mod hnh_temoin;
/// Les programmes connus de l'autre profil, et les objets absents (HNH, `LARP_HNH_DESSINS_CONNUS`).
mod hnh_connus;
#[cfg(test)]
mod hnh_amorce;
/// Banc de vraie carte de « 0 fois n'importe quoi = 0 » (`LARP_HNH_ZERO_SUR`, `larp-shader`).
#[cfg(test)]
mod hnh_zero_banc;
/// Banc des lectures du traducteur : ce que chaque façon coûte et rend (`LARP_HNH_LECTURES_JOINTES`, `larp-shader`).
#[cfg(test)]
mod hnh_lectures_banc;
/// HNH build: `LARP_HNH_ESSAIS`, processor settings compared within one game session (off by default).
pub mod hnh_essais;
/// HNH: how long each image of the title's render thread lasts (`LARP_HNH_RENDU_CSV=<new file>`, off by default).
pub mod hnh_rendu;
/// HNH build: `LARP_HNH_ENREG_ECONOMES`, `LARP_HNH_COEUR_RT`, the fast cores kept for what holds the frame (off by default).
pub mod hnh_places;
/// HNH: the fast cores lent to a list worker someone waits for (`LARP_HNH_ATTENDUE_RAPIDE=1`, off by default).
mod hnh_attendue;
/// HNH build: `LARP_HNH_COEURS`, the fast processors kept open and our small threads off them, on an 8P+16E i9 (off by default).
mod hnh_coeurs;
/// HNH build: `LARP_HNH_FOND_PILOTE`, the driver's background compiling kept on a few efficient cores, or only counted (off by default).
mod hnh_fond;
/// HNH build: `LARP_HNH_RENFORTS`, more workers for the title's simulation, on the efficient cores (off by default).
pub mod hnh_renforts;
/// HNH build: `LARP_HNH_COULEURS`, `hnh_colors`, the scene's colours corrected at the present (off by default).
pub mod hnh_couleurs;
/// HNH build: `LARP_HNH_GENERATION_DERRIERE`, DLSS-G's presents made on `larp-submit-ahead` (off by default).
mod hnh_generation;
/// HNH build: `LARP_HNH_CADENCE`, a frame ready early held a little, for even frame times (off by default).
mod hnh_cadence;
/// HNH build: `LARP_HNH_FLUIDITE`, `hnh_smoothness`, a frame the card finishes early waits for its turn (off by default).
pub mod hnh_fluidite;
/// HNH build: `LARP_HNH_FG_REGULIER`, with DLSS-G the real frames leave the card at the title's own pace (off by default).
mod hnh_regulier;
/// HNH: `LARP_HNH_REGULATEUR=<frames a second>`, `hnh_hold_fps`: who holds each frame, and a little less crowd and traffic
/// when the title's simulation does (off by default).
pub mod hnh_regulateur;
/// HNH: `LARP_HNH_ARBRES_FONDU=<metres>`, a wider dissolve between a tree's flat picture and its model, and
/// `LARP_HNH_ARBRES_COMPTE=1`, one line a minute on the trees that change shape near the player (both off by default).
pub mod hnh_arbres;
/// HNH build: `LARP_HNH_FLIP_GENERATION`, the swap chain at the screen's size with DLSS-G too (off by default).
mod hnh_flip;
/// HNH: `LARP_HNH_NETTETE`, fine detail lifted without fringes, after our reduction to the screen where there is one (off by default).
mod hnh_nettete;
/// HNH build: `LARP_HNH_USURE`, one line a minute on what makes long sessions slow down (off by default).
mod hnh_usure;
/// HNH build: `LARP_HNH_GELS`, what stops each thread during a frozen image, one line each (off by default).
mod hnh_gels;
/// HNH build: `LARP_HNH_ARTEFACTS`, what shows as an artefact, counted by kind, one line every ten seconds at most (off by default).
mod hnh_artefacts;
pub mod dxgi;
pub mod fence;
pub mod frame;
pub mod hdr;
mod finals;
pub mod cardzones;
mod fillclose;
mod formatviews;
mod halves;
mod host;
mod indirect;
pub mod list;
#[cfg(feature = "diagnostics")]
mod loopreport;
pub mod object;
pub mod overlay;
mod perf_flags;
pub mod pipeline;
mod primitive;
pub mod query;
pub mod queue;
mod queues;
pub mod reflex;
pub mod streamline;
pub mod regions;
mod residency;
pub mod resource;
pub mod root;
pub mod rootsize;
mod renderopt;
mod rt;
mod sampler;
pub mod shader_cache;
pub mod shader_replace;
pub mod sharpen;
mod memory;
mod shading_rate;
mod shadow;
mod safecopy;
mod staging;
#[cfg(feature = "diagnostics")]
mod nullviews;
#[cfg(feature = "diagnostics")]
mod skinstat;
pub mod signature;
pub mod texevents;
#[cfg(feature = "diagnostics")]
mod pickwatch;
#[cfg(feature = "diagnostics")]
mod texlevels;
mod texture;
mod titleviews;
/// HNH build: `LARP_HNH_ECRAN_JUSTE`, the picture filtered down to the screen by us, the swap chain at the screen's size
/// whatever generates (off by default).
mod hnh_ecran;
mod planes;
mod stall;
#[cfg(feature = "diagnostics")]
pub use stall::ticks;
pub mod streamed;
pub mod tablefill;
mod vmcalls;
mod au_dela_60;
mod watch;
pub mod wcheap;
pub mod wcdemand;
#[cfg(feature = "diagnostics")]
mod writers;

pub use draw::world_drawn_for;
pub use host::{
    c22_vulkan_image, alt_enter, ask_display_mode, closes_game_window, display_mode_status, mesh_shader_support, on_background_thread,
    on_every_report, on_failure, on_frame_thread, on_report, on_window_gone, on_window_input,
    require_gameplay_device, set_frame_threads, window_input,
};
pub use hostmem::title_wc_heap;
pub use titleviews::title_memory_view;
/// For the runtime's changes of mapping (`larp-hle` xmem): `f`, a call
/// that maps (`unmap` false) or takes away (true) a view of title memory,
/// timed with our own memory-map calls in diagnostics builds.
pub fn mapping_call<T>(unmap: bool, f: impl FnOnce() -> T) -> T {
    let _zone = if unmap {
        larp_tracy::zone!("title memory: unmap a view")
    } else {
        larp_tracy::zone!("title memory: map a view")
    };
    vmcalls::timed(f, |_| if unmap { vmcalls::Vm::Unmap } else { vmcalls::Vm::Map })
}
/// The runtime's memory-map calls other than mapping a view into a
/// placeholder and taking one away ([`mapping_call`]).
#[derive(Clone, Copy)]
pub enum MappingCall {
    /// Splitting a placeholder around a range before mapping a view there,
    /// or joining the placeholders a range lies over.
    Split,
}
/// For the runtime's other memory-map calls: `f`, a call of kind `kind`,
/// timed with our own memory-map calls in diagnostics builds; `ok` says
/// whether it did what it was asked (a split that failed is counted apart).
pub fn mapping_call_of<T>(kind: MappingCall, f: impl FnOnce() -> T, ok: impl FnOnce(&T) -> bool) -> T {
    let _zone = match kind {
        MappingCall::Split => larp_tracy::zone!("title memory: split a placeholder"),
    };
    vmcalls::timed(f, |r| match kind {
        MappingCall::Split if ok(r) => vmcalls::Vm::Split,
        MappingCall::Split => vmcalls::Vm::SplitFailed,
    })
}
/// Diagnostics, for the runtime's changes of mapping: counts `n` under
/// `what` (0 scattered mappings, 1 their pages, 2 their runs of addresses
/// that follow one another, 3 pages mapped where they are shown already,
/// 4 placeholder splits not made as the range was known to be one
/// placeholder, 5 of those mappings failing all the same).
pub fn mapping_note(what: usize, n: u64) {
    #[cfg(feature = "diagnostics")]
    vmcalls::mapping_note(what, n);
    #[cfg(not(feature = "diagnostics"))]
    let _ = (what, n);
}
/// Where a change of title memory's mapping comes from ([`mapping_change`]).
#[derive(Clone, Copy)]
pub enum MappingOrigin {
    /// `XMemMapPhysicalPages` called by `XMemMapPhysicalPagesScatter`, page
    /// by page.
    Scatter,
    /// `XMemMapPhysicalPages` called by the title, returning to `at`; the
    /// title's image is at `image` (0 unknown).
    Title { at: usize, image: usize },
}
/// Diagnostics: one change of title memory's mapping from `origin`, mapping
/// (`map`) or clearing `pages` pages.
pub fn mapping_change(origin: MappingOrigin, map: bool, pages: u64) {
    #[cfg(feature = "diagnostics")]
    vmcalls::mapping_change(origin, map, pages);
    #[cfg(not(feature = "diagnostics"))]
    let _ = (origin, map, pages);
}
pub use watch::{
    ViewShort, kernel_write_begins, kernel_wrote, title_memory_reading, title_memory_remapped,
    title_memory_remapping,
    title_memory_view_again, title_memory_view_call, title_memory_view_cut, title_memory_view_short,
};

fn enabled_by_default(name: &str) -> bool {
    !std::env::var(name).is_ok_and(|value| {
        let value = value.trim();
        value == "0" || value.eq_ignore_ascii_case("off")
    })
}
