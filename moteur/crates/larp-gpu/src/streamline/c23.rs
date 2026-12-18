//! NVIDIA Vulkan provider. No DXGI factory proxy and no D3D resource tags here.
use super::*;
use std::cell::Cell;
use std::sync::atomic::AtomicI32;
unsafe extern "C" {
    pub(super) fn hv_sl_boot(module:*mut c_void,luid:u64,physical:*mut *mut c_void)->i32;
    pub(super) fn hv_sl_abandon();
    fn hv_sl_wsi_ready()->i32;
}

pub(crate) fn requested()->bool {
    static VK:OnceLock<bool>=OnceLock::new();
    *VK.get_or_init(|| ["HNH_GPT_C21_SCHEMA","HNH_GPT_1918_VULKAN","HNH_GPT_1919_IMAGE",
        "LARP_HNH_C22_VK_FSR","LARP_HNH_C23_VK_SL"].iter().all(|k|std::env::var(k).as_deref()==Ok("1")))
}
pub(crate) fn ready()->bool {
    // SAFETY: atomic read only, also valid before boot and after retirement.
    requested() && active() && unsafe{hv_sl_wsi_ready()==1}
}
static ERR:AtomicI32=AtomicI32::new(0);
pub(super) unsafe extern "C" fn on_error(e:*const i32){
    // SAFETY: SL's APIError contains a single 32-bit union. No logging from its thread.
    if !e.is_null(){ERR.store(unsafe{*e},Relaxed);}
}
pub(crate) fn error()->i32 {ERR.swap(0,Relaxed)}

#[repr(C)]
struct HvTag {
    image:*mut c_void,memory:*mut c_void,view:*mut c_void,
    format:u32,width:u32,height:u32,layout:u32,usage:u32,
}
const _:()=assert!(std::mem::size_of::<HvTag>()==48);
#[derive(Default,Copy,Clone)]
struct Pending {
    frame:u64,
    count:u32,
    depth:[u32;2],
    vectors:[u32;2],
}
// hv_sl_inputs and the synchronous recording callback run on the *same*
// presentation thread. Never transfer armed state to the FSR pacing thread.
thread_local! {
    static NEXT:Cell<Pending>=Cell::new(Pending::default());
    static TAGGED:Cell<bool>=const{Cell::new(false)};
}
pub(crate) fn arm(frame:u64,count:u32,depth:[u32;2],vectors:[u32;2]){
    NEXT.set(Pending{frame,count,depth,vectors});
    TAGGED.set(false);
}
pub(crate) fn disarm(){NEXT.set(Pending::default());TAGGED.set(false);}
pub(crate) fn tagged()->bool {TAGGED.get()}
fn dimensions(w:u32,h:u32,active:[u32;2])->bool{
    active[0]>0 && active[1]>0 && active[0]<=w && active[1]<=h
}
fn bind(p:Pending,cmd:*mut c_void,three:&[HvTag;3])->bool {
    let Some(api)=api() else{return false};
    let Some(token)=token(api,p.frame) else{return false};
    let viewport=viewport();
    let mut resources=std::array::from_fn::<_,3,_>(|i|{
        let t=&three[i];
        Resource{
            base:Base::new(Guid(0x3a9d70cf,0x2418,0x4b72,[0x83,0x91,0x13,0xf8,0x72,0x1c,0x72,0x61]),1),
            kind:0,native:t.image,memory:t.memory,view:t.view,state:t.layout,
            width:t.width,height:t.height,native_format:t.format,
            mip_levels:1,array_layers:1,gpu_virtual_address:0,flags:0,usage:t.usage,internal_flags:0,reserved:0,
        }
    });
    let sizes=[p.depth,p.vectors,[three[2].width,three[2].height]];
    for (t,size) in three.iter().zip(sizes) {
        if t.image.is_null() || t.memory.is_null() || t.view.is_null() || t.layout==0 || t.format==0
            || !dimensions(t.width,t.height,size) {return false;}
    }
    let kinds=[BUFFER_DEPTH,BUFFER_MOTION_VECTORS,BUFFER_HUDLESS];
    let tags=std::array::from_fn::<_,4,_>(|i|ResourceTag{
        base:Base::new(Guid(0x4c6a5aad,0xb445,0x496c,[0x87,0xff,0x1a,0xf3,0x84,0x5b,0xe6,0x53]),1),
        resource:if i==3 {std::ptr::null_mut()} else {&mut resources[i]},kind:if i==3 {53} else {kinds[i]},lifecycle:ONLY_VALID_NOW,
        extent:Extent{top:0,left:0,width:sizes[i.min(2)][0],height:sizes[i.min(2)][1]}
    });
    // SAFETY: the C++ owner records on this command buffer and holds the
    // VkImages through the submission fence. SL copies the volatile inputs here.
    if dlssg(true,p.count)!=Some(p.count) {return false;}
    let r=unsafe{(api.set_tag_for_frame)(token,&viewport,tags.as_ptr(),4,cmd)};
    if r!=0 {
        #[cfg(test)] eprintln!("C23 tag error {r}");
        said("slSetTagForFrame Vulkan",r);
        return false;
    }
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hv_sl_tag(frame:u64,cmd:*mut c_void,tags:*const HvTag)->i32{
    let p=NEXT.take();
    let ok=std::panic::catch_unwind(||{
        if frame==0 || frame!=p.frame || !(1..=3).contains(&p.count) || !ready() || cmd.is_null() || tags.is_null(){return false;}
        // SAFETY: tags23vk.hpp passes a live fixed array of three C records.
        bind(p,cmd,unsafe{&*tags.cast::<[HvTag;3]>()})
    }).unwrap_or(false);
    TAGGED.set(ok);
    if !ok{let _=std::panic::catch_unwind(||dlssg(false,1));}
    i32::from(!ok)
}
#[cfg(test)]
mod tests{
    #[test]fn c23_vk_dimensions_fit(){
        assert!(super::dimensions(1920,1080,[1712,960]));
        assert!(!super::dimensions(1920,1080,[1921,960]));
        assert!(!super::dimensions(1920,1080,[0,960]));
    }
}
