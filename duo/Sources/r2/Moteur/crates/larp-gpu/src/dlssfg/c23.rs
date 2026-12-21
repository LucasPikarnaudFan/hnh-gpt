//! Vulkan NVIDIA path. DLSS-G owns interpolation only while the selected
//! mode, camera, inputs, surface, Reflex token and tags are all valid.
use super::*;
use crate::streamline::{self,c23 as vk};
static ERRORS:AtomicU64=AtomicU64::new(0);
static EXTRAS:AtomicU64=AtomicU64::new(0);
static PREVIOUS:AtomicBool=AtomicBool::new(true);
static SAMPLES:AtomicU64=AtomicU64::new(0);

fn report(reason:&'static str,code:i32) {
    tracing::info!(reason,code,extra_confirmed=EXTRAS.load(Relaxed),rejected=ERRORS.load(Relaxed),
                   generated_each=SL_EACH.load(Relaxed),"hnh c23 DLSS-G Vulkan WSI evidence");
}
pub(crate) fn pending()->bool {vk::requested() && SL_EACH.load(Relaxed)!=0}
fn pause(reason:&'static str,code:i32){
    let _=streamline::dlssg(false,1);
    vk::disarm();
    *held(&SL_EARLIER)=None;
    PREVIOUS.store(true,Relaxed);
    SL_PRESENTS.store(0,Relaxed);
    if code!=0 {
        let n=ERRORS.fetch_add(1,Relaxed);
        if n==0||n%300==0 {report(reason,code);}
    }
}
pub(crate) fn clear(){
    if pending(){
        vk::disarm();
        PREVIOUS.store(true,Relaxed);
        report("stop",0);
        streamline_off();
    }
}
pub(super) fn update()->bool {
    if !vk::requested(){return false;}
    if !vk::ready() || crate::xefg::on() || crate::xefg::presents() || crate::framewarp::active()
        || ASKED_GENERATOR.load(Relaxed)!=1 || asked()==0 {
        clear();
        return false;
    }
    // Never allow two pacers to own the same output, even on consecutive
    // menu edits. Let present_fsr retire any outstanding lease first.
    if running()==Some(Generator::Fsr){return false;}
    if crate::submitahead::on_worker() && idle(){return true;}
    let (provider,count)=wanted();
    if provider!=Generator::Dlss || count==0 || count!=asked(){
        clear();
        return true;
    }
    if SL_EACH.load(Relaxed)!=count {
        clear();
        SL_EACH.store(count,Relaxed);
        GENERATED_EACH.store(count,Relaxed);
        RUNNING.store(Generator::Dlss.index() as u32+1,Relaxed);
        report("request",0);
    }
    true
}

pub(crate) fn record(viewport:&crate::host::C23Hybrid,list:&ID3D12GraphicsCommandList,
                     back:&ID3D12Resource,plain:bool)->Option<impl Send + use<>>{
    TITLE_FRAMES.fetch_add(1,Relaxed);
    let inputs=take_submitted();
    let frame=crate::reflex::presenting_frame();
    if plain || !vk::ready() || frame==0 {
        pause("plain or missing frame token",if plain{0}else{-4});return None;
    }
    let Some(inputs)=inputs else {pause("no inputs",0);return None;};
    let Some(view)=inputs.camera.as_ref().and_then(|camera|View::of(camera,&inputs)) else {
        pause("missing camera",-5); return None;
    };
    let [right,up,forward,position]=view.axes();
    let mut constants=streamline::Constants::default();
    constants.view_to_clip=single(&view.to_clip);
    constants.clip_to_view=single(&view.from_clip);
    let reset=view.set_history(&mut constants,held(&SL_EARLIER).as_ref(),pc43_gap(true)||inputs.reset);
    constants.jitter=inputs.jitter;
    constants.mvec_scale=std::array::from_fn(|i|{
        let scale=inputs.vectors_scale[i];
        (if scale==0.0 {1.0} else {scale}) / inputs.vectors_size[i].max(1) as f32
    });
    constants.position=position;
    constants.up=up;
    constants.right=right;
    constants.forward=forward;
    constants.near=view.near;
    constants.far=view.far;
    constants.fov=view.fov;
    constants.aspect=view.aspect;
    constants.depth_inverted=u8::from(inputs.depth_inverted);
    constants.camera_motion_included=1;
    constants.motion_vectors_3d=0;
    constants.motion_vectors_jittered=u8::from(inputs.vectors_jittered);
    if !streamline::set_constants(frame,&constants){
        pause("set constants",-6);return None;
    }
    let d=&inputs.copies.depth;
    let m=&inputs.copies.vectors;
    let read=D3D12_RESOURCE_STATE_COPY_SOURCE;
    // SAFETY: private input copies rest in INPUT_REST; host already put
    // back in COPY_SOURCE. The list retains the Arc until fence retirement.
    unsafe{list.ResourceBarrier(&[transition(d,INPUT_REST,read),transition(m,INPUT_REST,read)])};
    let rc=viewport.sl_inputs(list,[d,m,back],frame);
    unsafe{list.ResourceBarrier(&[transition(d,read,INPUT_REST),transition(m,read,INPUT_REST)])};
    if rc!=0 {
        if ERRORS.load(Relaxed)==0 {
            let formats=unsafe{[d.GetDesc().Format.0,m.GetDesc().Format.0,back.GetDesc().Format.0]};
            tracing::warn!(?formats,rc,"hnh c23 Vulkan input formats rejected");
        }
        pause("staging",rc);
    }else{
        vk::arm(frame,SL_EACH.load(Relaxed),inputs.render,inputs.vectors_size);
        if reset {PREVIOUS.store(true,Relaxed);}
        *held(&SL_EARLIER)=Some(view);
    }
    Some(inputs.copies)
}
pub(crate) fn shown(){
    if !pending(){return;}
    let error=vk::error();
    if !vk::tagged() || error!=0 {
        let missed=held(&SL_EARLIER).is_some();
        if error!=0||missed {pause("tag or WSI",if error!=0{error}else{-7});}
        return;
    }
    vk::disarm();
    let state=streamline::dlssg_state();
    let continuous=!PREVIOUS.swap(false,Relaxed);
    let more=gpt_reported_extra(continuous,state);
    SL_PRESENTS.store(recent_presents(SL_PRESENTS.load(Relaxed),continuous,state),Relaxed);
    let first=more>0 && EXTRAS.fetch_add(more,Relaxed)==0;
    if more!=0{
        GPT_EXTRA.fetch_add(more,Relaxed);
        GENERATED[Generator::Dlss.index()].fetch_add(more,Relaxed);
        crate::overlay::perf::presented_more(more);
    }
    if let Some((_,_,most))=state{raise_most(&DLSS_MOST,most);}
    let n=SAMPLES.fetch_add(1,Relaxed);
    if first || n%120==0 {
        report("state",state.map_or(-1,|s|s.0 as i32));
    }
}
