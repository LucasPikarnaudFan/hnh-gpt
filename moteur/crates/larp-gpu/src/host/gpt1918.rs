//! Only the final display step uses Vulkan. The original D3D12 render and
//! overlay passes are kept. There is one presentation owner per window.
use super::{Host, DXGI_FORMAT, HWND, ID3D12Resource, ID3D12GraphicsCommandList};
use std::ffi::c_void;
use std::sync::{OnceLock,atomic::{AtomicBool, Ordering}};
use std::time::Instant;
use windows::core::Interface;

unsafe extern "C" {
    fn hv_dx_child(parent:*mut c_void)->*mut c_void;
    fn hv_child_message(parent:*mut c_void,msg:u32)->i32;
    fn hv_open(device:*mut c_void, queue:*mut c_void, hwnd:*mut c_void, width:u32, height:u32,
               format:u32, sync:u32, image_mode:u32, status:*mut i32, bytes:*mut u64) -> *mut c_void;
    fn hv_begin(ctx:*mut c_void, out:*mut *mut c_void) -> i32;
    fn hv_pack(ctx:*mut c_void, list:*mut c_void) -> i32;
    fn hv_show(ctx:*mut c_void) -> i32;
    fn hv_timing(ctx:*mut c_void,count:*mut u64,ns:*mut u64,peak:*mut u64)->i32;
    fn hv_mode(ctx:*mut c_void)->i32;
    fn hv_close(ctx:*mut c_void)->i32;
}
static USED_WSI:AtomicBool=AtomicBool::new(false);
pub(super) fn fallback_surface(hwnd:HWND)->windows::core::Result<HWND>{
    if !USED_WSI.load(Ordering::Acquire) { return Ok(hwnd); }
    // SAFETY: handle-only request dispatched to our window thread.
    let child=unsafe {hv_dx_child(hwnd.0)};
    if child.is_null() || child==hwnd.0 {return Err(windows::core::Error::empty());}
    tracing::info!("hnh gpt1919 DXGI fallback on separate child");
    Ok(HWND(child))
}
pub(super) fn child_message(parent:*mut c_void,msg:u32)->bool{
    if !matches!(msg,0x0005 | 0x8619) || !USED_WSI.load(Ordering::Acquire){return false;}
    // SAFETY: called from the window thread with the owning HWND.
    unsafe {hv_child_message(parent,msg)!=0}
}
static DISABLED:AtomicBool=AtomicBool::new(false);
fn requested()->bool {
    static ASK:OnceLock<bool>=OnceLock::new();
    *ASK.get_or_init(|| std::env::var("HNH_GPT_1918_VULKAN").as_deref()==Ok("1"))
}
fn may_retry_buffer(status:i32)->bool {
    // No second WSI owner after a lost device or unfinished retirement.
    !matches!(status,-4|118|130|340|341|342|301..=308)
}
fn suitable(format:i32, hdr:bool, generated:bool)->bool {
    matches!(format,24|28|87) && !hdr && !generated
}
fn compatible(format:DXGI_FORMAT)->bool {
    if c22::enabled() && crate::streamline::c23::requested() {
        return suitable(format.0,crate::hdr::hdr_enabled(),crate::xefg::on() || crate::xefg::presents() || crate::framewarp::active());
    }
    if c22::selected() {
        let conflicting = crate::xefg::on() || crate::xefg::presents() || crate::framewarp::active()
            || (!crate::dlssfg::idle() && crate::dlssfg::running()!=Some(crate::dlssfg::Generator::Fsr));
        return c22::permitted(format.0,crate::hdr::hdr_enabled(),true,conflicting);
    }
    suitable(format.0,crate::hdr::hdr_enabled(),super::presents_at_own_size()
             || crate::dlssfg::asked_or_running() || !crate::dlssfg::idle())
}
fn disable(stage:&'static str, code:i32){
    if !DISABLED.swap(true,Ordering::Relaxed) {
        tracing::warn!(stage,code,"hnh gpt1918 Vulkan unavailable, fallback to DXGI");
    }
}
mod c22;
mod c27;
pub(crate) use c22::Hybrid;
pub(crate) use c22::FsrOutput;

struct Native {
    handle:std::ptr::NonNull<c_void>,
    vsync:bool,
    hwnd:HWND,
    image_mode:bool,
    frames:u64,
    wait:u64,
    submit:u64,
    max:u64,
    probe27:Option<c27::Probe>,
    failed:bool,
}
// Serialized by Host::presenter or the shared slot. D3D12 and Vulkan objects have no thread
// affinity. The window and message pump stay owned by the window thread.
unsafe impl Send for Native {}
impl Drop for Native {
    fn drop(&mut self){
        if let Some(p)=&self.probe27 {p.finish();}
        // SAFETY: sole owner. The host drains its D3D12 work on the switch.
        let code=unsafe {hv_close(self.handle.as_ptr())};
        if code!=0 {
            tracing::error!(code,"hnh gpt1918 Vulkan retirement incomplete, restart with DirectX 12 if window unavailable");
            disable("retirement",code);
        }
    }
}
impl Native {
    pub(super) fn open(host:&Host,hwnd:HWND,w:u32,h:u32,fmt:DXGI_FORMAT,no_tear:bool)->Option<Self>{
        if !requested() || DISABLED.load(Ordering::Relaxed) {return None;}
        if hwnd.0.is_null() || !compatible(fmt) {disable("configuration",400);return None;}
        let mut status=0;
        let mut bytes=0;
        let vsync=super::vsync_requested();
        let policy=if vsync {1} else if no_tear {2} else {0};
        let mut image_mode = std::env::var("HNH_GPT_1919_IMAGE").as_deref()==Ok("1");
        // SAFETY: valid device and direct queue, no references escape. Only retry
        // initialization after the failed owner has retired all its GPU work.
        let open = |image:bool, code:&mut i32,size:&mut u64| unsafe {
            hv_open(host.device.as_raw(),host.queues[crate::queues::GRAPHICS].as_raw(),
                hwnd.0,w,h,fmt.0 as u32,policy,u32::from(image),code,size)
        };
        USED_WSI.store(true,Ordering::Release);
        let mut ptr=open(image_mode,&mut status,&mut bytes);
        if ptr.is_null() && image_mode && c22::selected() {
            tracing::warn!(status,"hnh c22 Vulkan FSR image import failed, no buffer substitute, falling back to DXGI");
            disable("c22 image import",status);
            return None;
        }
        if ptr.is_null() && image_mode && may_retry_buffer(status) {
            tracing::warn!(status,"hnh gpt1919 shared image unavailable, retrying shared buffer");
            image_mode=false;
            ptr=open(false,&mut status,&mut bytes);
        }
        let Some(handle)=std::ptr::NonNull::new(ptr) else {disable("initialization",status);return None;};
        // SAFETY: active owner just created and serialized by presenter.
        let wsi_mode=unsafe {hv_mode(handle.as_ptr())};
        tracing::info!(w,h,bytes,vsync,policy,wsi_mode,"hnh gpt1918 Vulkan WSI initialized, D3D12 renderer");
        tracing::info!(image_mode,bytes,"hnh gpt1919 Vulkan handoff");
        let probe27=c27::Probe::open(handle);
        Some(Self {handle,vsync,hwnd,image_mode,frames:0,wait:0,submit:0,max:0,probe27,failed:false})
    }
    pub(super) fn restart(&self,fmt:DXGI_FORMAT)->bool {
        self.failed||self.vsync!=super::vsync_requested()||!compatible(fmt)
    }
    fn error(&mut self,where_:&'static str,code:i32){
        self.failed=true;
        disable(where_,code);
    }
    pub(super) fn back(&mut self)->Option<ID3D12Resource>{
        use windows::Win32::UI::WindowsAndMessaging::{GetClientRect,IsIconic};
        let mut rect=windows::Win32::Foundation::RECT::default();
        // SAFETY: query only. Do not start a copy for a minimized window.
        if unsafe {IsIconic(self.hwnd).as_bool() ||
                   GetClientRect(self.hwnd,&mut rect).is_err()} ||
                   rect.right<=rect.left || rect.bottom<=rect.top {return None;}
        let mut p=std::ptr::null_mut();
        if let Some(probe)=&mut self.probe27 { probe.begin(); }
        let now=Instant::now();
        // SAFETY: exclusive handle. On success native returns one owned COM ref.
        let code=unsafe {hv_begin(self.handle.as_ptr(),&mut p)};
        if let Some(probe)=&mut self.probe27 {probe.acquired();}
        self.wait+=now.elapsed().as_micros() as u64;
        if code!=0 || p.is_null() {self.error("acquire",code);return None;}
        // SAFETY: the C++ owner called AddRef before returning this pointer.
        Some(unsafe {ID3D12Resource::from_raw(p)})
    }
    pub(super) fn needs_copy(&self)->bool { !self.image_mode }
    pub(super) fn record(&mut self,list:&ID3D12GraphicsCommandList){
        // SAFETY: buffer path requires COPY_SOURCE. Image path issues no commands here.
        let code=unsafe {hv_pack(self.handle.as_ptr(),list.as_raw())};
        if let Some(probe)=&mut self.probe27 {probe.packed();}
        if code!=0 {self.error("copy",code);}
    }
    pub(super) fn show(&mut self)->bool {
        if self.failed {return false;}
        if let Some(probe)=&mut self.probe27 {probe.before_signal();}
        let start=Instant::now();
        // SAFETY: recorded list has just been submitted on the graphics queue.
        let code=unsafe {hv_show(self.handle.as_ptr())};
        let cost=start.elapsed().as_micros() as u64;
        if matches!(code,0|401) {
            if let Some(probe)=&mut self.probe27 {probe.after(self.handle);}
        }
        if code==401 {
            if c22::enabled() {
                tracing::warn!("hnh c22 Vulkan present discarded, swap chain out of date, retry on next image");
            } else {
                tracing::debug!("hnh gpt1918 swap chain out of date, resize pending");
            }
            return false;
        }
        if code!=0 {self.error("present",code);return false;}
        self.frames+=1;
        self.max=self.max.max(cost);
        self.submit+=cost;
        if self.frames==1 || self.frames%300==0 {
            let (mut samples,mut ns,mut peak)=(0,0,0);
            // SAFETY: presenter lock protects the native counters. This reads
            // previously resolved results, never waits for a new timestamp.
            let supported=unsafe {hv_timing(self.handle.as_ptr(),&mut samples,&mut ns,&mut peak)}!=0;
            tracing::info!(supported,samples,total_ns=ns,peak_ns=peak,image_mode=self.image_mode,
                "hnh gpt1919 Vulkan GPU transfer cumulative");
            tracing::info!(frames=self.frames,wait_us=self.wait,submit_us=self.submit,max_us=self.max,
                "hnh gpt1918 Vulkan presented cumulative");
        }
        true
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn gpt1919_no_retry_after_unretired_work() {
        for c in [-4,130,340,341,342,301,308] {assert!(!may_retry_buffer(c));}
        for c in [129,310,311,-11] {assert!(may_retry_buffer(c));}
    }
    #[test] fn gpt1918_only_supported_sdr(){
        for fmt in [0,10,24,28,87,91] {
            assert_eq!(suitable(fmt,false,false),[24,28,87].contains(&fmt));
            assert!(!suitable(fmt,true,false));
            assert!(!suitable(fmt,false,true));
        }
    }
}

