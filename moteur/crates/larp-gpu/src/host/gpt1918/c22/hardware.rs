//! Opt-in hardware tests. Each runs in a fresh test process, one hardware
//! test per process. No game or player profile. Only the interactive SL test requests foreground.
use super::{FsrOutput, Hybrid};
use crate::host::{Host, c22_retire, host, invalidate_target_views, transition};
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM as FORMAT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const W: u32 = 1280;
const H: u32 = 720;
struct Window {
    handle: HWND,
    stop: Option<mpsc::Sender<()>>,
    pump: Option<std::thread::JoinHandle<()>>,
}
impl Window {
    fn new() -> Self {
        let (created, ready) = mpsc::channel::<usize>();
        let (stop, done) = mpsc::channel::<()>();
        let pump = std::thread::Builder::new().name("hnh-c22-wsi-window".into()).spawn(move || {
            // SAFETY: this thread alone creates, pumps and destroys its own
            // hidden non-activating popup. A builtin class needs no callback.
            unsafe {
                let module=GetModuleHandleW(None).expect("Win32 instance");
                let interactive=std::env::var("HNH_C23_INTERACTIVE").as_deref()==Ok("1");
                let hwnd=if interactive {
                    let style=WS_CAPTION|WS_SYSMENU|WS_POPUP;
                    let ex=WS_EX_APPWINDOW;
                    let mut r=windows::Win32::Foundation::RECT{left:0,top:0,right:W as i32,bottom:H as i32};
                    AdjustWindowRectEx(&mut r,style,false,ex).expect("frame");
                    let (width,height)=(r.right-r.left,r.bottom-r.top);
                    let h=CreateWindowExW(ex,w!("STATIC"),w!("HNH   |   Test Vulkan + DLSS-G   |   Clique dans la fenêtre si nécessaire   |   Échap pour arrêter"),
                         style,(GetSystemMetrics(SM_CXSCREEN)-width)/2,(GetSystemMetrics(SM_CYSCREEN)-height)/2,
                         width,height,None,None,Some(module.into()),None).expect("interactive window");
                    let _=ShowWindow(h,SW_SHOWNORMAL);
                    let _=SetForegroundWindow(h);
                    h
                } else {CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    w!("STATIC"), w!("HNH C22 · WSI test"), WS_POPUP | WS_DISABLED,
                    0,0,W as i32,H as i32,None,None,Some(module.into()),None
                ).expect("hidden synthetic HWND")};
                if created.send(hwnd.0 as usize).is_ok() {
                    let mut msg=MSG::default();
                    while matches!(done.try_recv(),Err(TryRecvError::Empty)) {
                        while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool() {
                            if interactive && (msg.message==WM_CLOSE || (msg.message==WM_KEYDOWN && msg.wParam.0==27)) {
                                C23_STOP.store(true,std::sync::atomic::Ordering::Release);
                                continue;
                            }
                            let _=TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
                let _=DestroyWindow(hwnd);
            }
        }).expect("temporary WSI window thread");
        let value=ready.recv_timeout(Duration::from_secs(5)).expect("temporary window ready");
        assert_ne!(value,0);
        Self { handle:HWND(value as *mut std::ffi::c_void),stop:Some(stop),pump:Some(pump) }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread)=self.pump.take() {
            let _=thread.join();
        }
    }
}

/// For a synthetic clear record both state transitions. After a successful
/// FSR synthetic run the real image is already in COMMON, so only the handoff
/// is recorded. Keep the queue fence separate from interop ready/done.
fn submit(host:&Host, target:&ID3D12Resource, clear:Option<[f32;4]>,
          pack:impl FnOnce(&ID3D12GraphicsCommandList)) {
    // SAFETY: local isolated test objects and a live shared texture
    // acquired by this thread. Hold every resource until fence completion.
    unsafe {
        let desc=target.GetDesc();
        assert_eq!([desc.Width as u32,desc.Height],[W,H]);
        assert_eq!(desc.Format,FORMAT);
        let allocator:ID3D12CommandAllocator=host.device.CreateCommandAllocator(
            D3D12_COMMAND_LIST_TYPE_DIRECT).expect("D3D12 allocator");
        let list:ID3D12GraphicsCommandList=host.device.CreateCommandList(
            0,D3D12_COMMAND_LIST_TYPE_DIRECT,&allocator,None).expect("D3D12 graphics list");
        let fence:ID3D12Fence=host.device.CreateFence(0,D3D12_FENCE_FLAG_NONE).expect("D3D12 fence");
        if let Some(colour)=clear {
            let rtv=host.rtv(0,Some(target),None);
            let common=D3D12_RESOURCE_STATE_COMMON;
            let rt=D3D12_RESOURCE_STATE_RENDER_TARGET;
            list.ResourceBarrier(&[transition(target,common,rt)]);
            list.ClearRenderTargetView(rtv,&colour,None);
            list.ResourceBarrier(&[transition(target,rt,common)]);
        }
        pack(&list);
        list.Close().expect("close HNH synthetic list");
        let sent=host.run_own(&list,&fence,1);
        let until=Instant::now()+Duration::from_secs(5);
        while sent.is_ok() && fence.GetCompletedValue()==0 && Instant::now()<until {
            std::thread::sleep(Duration::from_millis(1));
        }
        if sent.is_err() || fence.GetCompletedValue()!=1 {
            // A failed Signal still permits an accepted list. Keep the
            // test's objects to process exit rather than freeing in flight.
            std::mem::forget((allocator,list,fence,target.clone()));
            panic!("C22 queue retired incorrectly or device lost, stop isolated test process");
        }
        host.device.GetDeviceRemovedReason().expect("D3D12 device after submit");
    }
}

fn plain(host:&Host, view:&mut Hybrid, red:f32) {
    let target=view.back().expect("ordinary image acquire");
    submit(host,&target,Some([red,0.3,0.2,1.]),|l|view.record(l));
    assert!(view.show(),"ordinary image not accepted by Vulkan WSI");
}

fn via_endpoint(host:&Host, output:&FsrOutput, n:u32, use_fsr:bool) {
    let mut lease=output.begin().expect("leased Vulkan shared image");
    let target=lease.back().clone();
    let clear=if use_fsr {
        crate::fsrfg::c22_synthetic(host,&target).expect("FSR synthetic dispatch and copy");
        None
    } else {
        Some([0.1,0.2,n as f32/8.,1.])
    };
    submit(host,&target,clear,|list|lease.record(list));
    assert!(lease.show(),"leased image not accepted by Vulkan WSI");
}

fn test_cycle(use_fsr:bool) {
    assert!(super::enabled(),"enable C22 + C21 schema + Vulkan + shared image in the private test process");
    let host=host().expect("D3D12 host");
    let win=Window::new();
    let mut p=host.presenter(W,H,FORMAT,Some(win.handle)).expect("real HNH Presenter");
    assert!(p.swap_chain.is_none(),"unexpected DXGI fallback");
    assert_eq!([p.width,p.height],[W,H]);
    assert!(crate::host::c22_vulkan_image(),"shared image unavailable");
    let v=p.hybrid.as_mut().expect("Vulkan presenter");
    assert!(!v.needs_copy(),"unexpected buffer path");
    let output=v.fsr_output().expect("shared FSR endpoint");
    plain(host,v,0.05);
    for n in 1..=6 {
        if n==3 {
            let pacer=output.clone();
            std::thread::Builder::new().name("hnh-c22-synthetic-pacer".into()).spawn(
                move || via_endpoint(host,&pacer,n,false)
            ).expect("test worker").join().expect("threaded WSI present");
        } else {
            via_endpoint(host,&output,n,use_fsr && n==5);
        }
    }
    plain(host,v,0.2);
    assert_eq!(output.lock().owner.as_ref().expect("owner still alive").frames,8);
    if std::env::var("LARP_HNH_C27_VK_TIMING").as_deref()==Ok("1") {
        let slot=output.lock();
        let owner=slot.owner.as_ref().expect("live WSI");
        let probe=owner.probe27.as_ref().expect("C27 timing not wired");
        let r=&probe.row;
        println!("C27 serial={} last_ns={} bits={} period_ps={} qpc_hz={} reason={} samples={} rejected={} pending={} bad={}",
            r[0],r[14],r[21],r[22],r[23],r[24],r[25],r[26],r[27],probe.bad);
        assert_eq!((r[0],r[24],r[25],r[26],r[27],probe.bad),(5,0,5,0,3,0));
        assert!(r[14]>0 && r[22]>0 && r[23]>0);
    }
    assert!(!v.restart(FORMAT),"unexpected WSI restart");
    c22_retire();
    invalidate_target_views();
    drop(p);
    assert!(output.begin().is_none(),"expired pacer endpoint was not revoked");
    assert!(!crate::host::c22_vulkan_image());
    assert!(!super::super::DISABLED.load(std::sync::atomic::Ordering::Acquire),"native retirement incomplete");
    // SAFETY: plain status query while the process still owns its device.
    unsafe {host.device.GetDeviceRemovedReason().expect("D3D12 device after Vulkan retirement")};
    println!("C22 Vulkan shared-image test accepted=8 plain=2 endpoint=6 FSR_output={} DXGI=0 retired=true",u8::from(use_fsr));
}

#[test]
#[ignore="isolated Windows D3D12 + Vulkan shared-image WSI process, no game"]
fn c22_hybrid_surface_cycle() { test_cycle(false); }

#[test]
#[ignore="C27 isolated WSI transfer clocks, no game or player settings"]
fn c27_vulkan_transfer_clock() {
    assert_eq!(std::env::var("LARP_HNH_C27_VK_TIMING").as_deref(),Ok("1"));
    test_cycle(false);
}

#[test]
#[ignore="isolated Windows D3D12 + Vulkan shared-image WSI + FidelityFX process, no game"]
fn c22_hybrid_fsr_output() { test_cycle(true); }
static C23_STOP:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
mod c23;
#[test]
#[ignore="isolated Windows D3D12 + Vulkan + NVIDIA Streamline, no game"]
fn c23_dlss_vk(){c23::exercise();}
