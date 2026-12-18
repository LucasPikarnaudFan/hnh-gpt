use super::*;
use crate::streamline::{self as sl,c23};
use windows::Win32::Graphics::Dxgi::Common::*;
pub(super) fn exercise(){
    let requested:u32=std::env::var("HNH_TEST_EXTRA").unwrap().parse().unwrap();
    let host=host().expect("D3D12 host");
    println!("Streamline Vulkan active={} status={:?}",sl::active(),sl::status());
    assert!(sl::active());
    let win=Window::new();
    let mut p=host.presenter(W,H,FORMAT,Some(win.handle)).expect("presenter");
    assert!(p.swap_chain.is_none() && c23::ready(),"SL WSI unavailable");
    let v=p.hybrid.as_mut().expect("Vulkan");
    println!("C23 WSI ready Vulkan, no DXGI. Initial state {:?}",sl::dlssg_state());
    assert!(sl::reflex_mode(1));
    plain(host,v,0.12);
    let extent=[W,H];
    let rt=D3D12_RESOURCE_STATE_RENDER_TARGET;
    let read=D3D12_RESOURCE_STATE_COPY_SOURCE;
    let common=D3D12_RESOURCE_STATE_COMMON;
    // SAFETY: synthetic textures, same command list and fences as the test's surface.
    let make=|fmt|unsafe{
        let mut r:Option<ID3D12Resource>=None;
        let desc=D3D12_RESOURCE_DESC{Dimension:D3D12_RESOURCE_DIMENSION_TEXTURE2D,Width:W as u64,
            Height:H,DepthOrArraySize:1,MipLevels:1,Format:fmt,SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},
            Flags:D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,..Default::default()};
        host.device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES{Type:D3D12_HEAP_TYPE_DEFAULT,..Default::default()},
             D3D12_HEAP_FLAG_NONE,&desc,rt,None,&mut r).unwrap();
        r.unwrap()
    };
    let depth=make(DXGI_FORMAT_R32_FLOAT);
    let motion=make(DXGI_FORMAT_R16G16_FLOAT);
    let interactive=std::env::var("HNH_C23_INTERACTIVE").as_deref()==Ok("1");
    let mut totals=[0;3];
    let mut resumes=[0;3];
    let mut stopped=0;
    let mut frame=0u64;
    let mut cancelled=false;
    if interactive{
        let deadline=Instant::now()+Duration::from_secs(8);
        while unsafe{GetForegroundWindow()}!=win.handle && !C23_STOP.load(std::sync::atomic::Ordering::Acquire) && Instant::now()<deadline {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    for count in 1u32..=3 {
      if requested!=0 && requested!=count{continue;}
      let index=count as usize-1;
      for local in 1..=104{
        if C23_STOP.load(std::sync::atomic::Ordering::Acquire) {cancelled=true;break;}
        if interactive && (local==1||local==48||local==56) {
            let name=if local==48 {"Désactivée".to_string()}else{format!("DLSS-G ×{}",count+1)};
            let title=format!("HNH   •   Vulkan hybride +     /     {name}     /     Étape {count} sur 3     •     Échap pour arrêter");
            let title:Vec<u16>=title.encode_utf16().chain(Some(0)).collect();
            unsafe {let _=SetWindowTextW(win.handle,windows::core::PCWSTR(title.as_ptr()));}
        }
        frame+=1;
        let _=sl::reflex_sleep(frame);
        for kind in [0,6,1,2]{assert!(sl::marker(kind,frame));}
        let mut constants=sl::Constants::default();
        constants.near=0.1;constants.far=500.;constants.fov=1.;constants.aspect=W as f32/H as f32;
        constants.mvec_scale=[1./W as f32,1./H as f32];constants.reset=u8::from(local==1||local==56);
        assert!(sl::set_constants(frame,&constants));
        let target=v.back().expect("acquire");
        let off=(48..56).contains(&local);
        if off {assert!(sl::dlssg(false,1).is_some());c23::disarm();}
        let red=0.045;
        submit(host,&target,Some([red,0.065,0.12,1.]),|l|unsafe{
            let handle=host.rtv(0,Some(&target),None);
            l.ResourceBarrier(&[transition(&target,common,rt)]);
            let rect=|left,top,right,bottom|windows::Win32::Foundation::RECT{left,top,right,bottom};
            for i in 0..21{
                let x=135+i*50;
                l.ClearRenderTargetView(handle,&[0.10,0.13,0.22,1.],Some(&[rect(x,235,x+2,480)]));
            }
            let x=(640.0+465.0*(frame as f64*0.053).sin()) as i32;
            let col=if off{[0.46,0.50,0.64,1.]}else{[0.32,0.93,0.80,1.]};
            l.ClearRenderTargetView(handle,&col,Some(&[rect(x-8,238,x+8,476),rect(135,546,135+frame as i32*1000/312,552)]));
            l.ResourceBarrier(&[transition(&target,rt,common)]);
            if !off{
                for (im,val) in [(&depth,0.6),(&motion,0.)] {
                    let handle=host.rtv(0,Some(im),None);
                    l.ClearRenderTargetView(handle,&[val,0.,0.,0.],None);
                }
                l.ResourceBarrier(&[transition(&depth,rt,read),transition(&motion,rt,read),transition(&target,common,read)]);
                let rc=v.sl_inputs(l,[&depth,&motion,&target],frame);
                assert_eq!(rc,0,"stage");
                l.ResourceBarrier(&[transition(&depth,read,rt),transition(&motion,read,rt),transition(&target,read,common)]);
                c23::arm(frame,count,extent,extent);
            }
            v.record(l);
        });
        assert!(sl::marker(3,frame));
        assert!(sl::marker(4,frame));
        assert!(v.show(),"present {frame}");
        assert!(sl::marker(5,frame));
        assert_eq!(c23::tagged(),!off,"tags {frame}");
        let state=sl::dlssg_state();
        let err=c23::error();
        if frame<6||frame%4==0||off||err!=0 {println!("frame={frame} off={off} state={state:?} async={err}");}
        assert_eq!(err,0);
        if matches!(state,Some((0,n,_)) if n==count+1){
            if (5..48).contains(&local){totals[index]+=1;}
            if local>60{resumes[index]+=1;}
        }
        if off && local>=51 && matches!(state,Some((0,1,_))){stopped+=1;}
        std::thread::sleep(Duration::from_millis(16));
      }
      assert!(sl::dlssg(false,1).is_some());
      if cancelled{break;}
      println!("C23 Vulkan DLSS-G requested={} confirmed={} DXGI=0 resumed={} off_samples={stopped}",count+1,totals[index],resumes[index]);
    }
    assert!(sl::dlssg(false,1).is_some());
    plain(host,v,0.12);

    c22_retire();
    invalidate_target_views();
    drop(p);
    assert!(!c23::ready());
    unsafe{host.device.GetDeviceRemovedReason().expect("D3D healthy")};
    assert!(!cancelled,"Test interrupted");
    for i in 0..3{
        if requested==0||requested==i+1{assert!(totals[i as usize]>0 && resumes[i as usize]>0,"No DLSS-G confirmation for x{}",i+2);}
    }
    assert!(stopped>=if requested==0{9}else{3},"Off not confirmed");
}
