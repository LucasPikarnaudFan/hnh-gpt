//! Offline only. Synthetic colours, motion vectors and depth, never a title resource.
use super::{Context, Frame, flags};
use crate::{ffx,host::{Host,transition}};
use windows::Win32::Graphics::{Direct3D12::*,Dxgi::Common::*};

pub(crate) fn c22_synthetic(host:&Host,target:&ID3D12Resource)->Result<(),String>{
    let device=&host.device;
    let size=[1280u32,720];
    let format=DXGI_FORMAT_R8G8B8A8_UNORM;
    // SAFETY: target is the test-owned surface held throughout this function.
    let desc=unsafe{target.GetDesc()};
    if (desc.Width,desc.Height,desc.Format)!=(1280,720,format){return Err("unexpected synthetic surface".into());}
    println!("runtime {}",ffx::prepare()?);
    let ctx=Context::make(size,format,size,flags(false,false,true,format))?;
    println!("frame generation provider {}",ctx.provider);
    // SAFETY: these descriptor heaps and textures live until the host fence completes.
    unsafe {
            let rt = D3D12_RESOURCE_STATE_RENDER_TARGET;
            let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
            let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
            let src = D3D12_RESOURCE_STATE_COPY_SOURCE;
            let make = |fmt, output| {
                let mut resource: Option<ID3D12Resource> = None;
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: size[0] as u64,
                    Height: size[1],
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: fmt,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Flags: if output {
                        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
                    } else {
                        D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                    },
                    ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    ..Default::default()
                };
                device
                    .CreateCommittedResource(
                        &heap,
                        D3D12_HEAP_FLAG_NONE,
                        &desc,
                        if output { write } else { rt },
                        None,
                        &mut resource,
                    )
                    .unwrap();
                resource.unwrap()
            };
            let color = make(DXGI_FORMAT_R8G8B8A8_UNORM, false);
            let depth = make(DXGI_FORMAT_R32_FLOAT, false);
            let motion = make(DXGI_FORMAT_R16G16_FLOAT, false);
            let out = make(DXGI_FORMAT_R8G8B8A8_UNORM, true);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            // These raw D3D12 textures bypass HostTexture::drop. Never feed their
            // recyclable COM addresses to the host's persistent RTV cache.
            let heap: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: 3,
                    ..Default::default()
                })
                .unwrap();
            let step =
                device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
            let base = heap.GetCPUDescriptorHandleForHeapStart().ptr;
            let rtv = |slot: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: base + slot * step,
            };
            for (slot, tex) in [&color, &depth, &motion].into_iter().enumerate() {
                device.CreateRenderTargetView(tex, None, rtv(slot));
            }

        for n in 0..3u64 {
                let allocator: ID3D12CommandAllocator = device
                    .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
                    .unwrap();
                let list: ID3D12GraphicsCommandList = device
                    .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)
                    .unwrap();
                use windows::Win32::Foundation::RECT;
                let red = [0.8, 0.1, 0.1, 1.0];
                let blue = [0.1, 0.1, 0.8, 1.0];
                for (slot, tex, value) in [
                    (0, &color, blue),
                    (1, &depth, [0.5; 4]),
                    (2, &motion, [0.0; 4]),
                ] {
                    list.ClearRenderTargetView(rtv(slot), &value, None);
                    if slot == 0 {
                        // Synthetic moving edge. The camera and background remain fixed.
                        let rect = RECT {
                            left: 0,
                            top: 0,
                            right: 624 + n as i32 * 8,
                            bottom: 720,
                        };
                        list.ClearRenderTargetView(rtv(slot), &red, Some(&[rect]));
                    }
                    list.ResourceBarrier(&[transition(tex, rt, read)]);
                }

            let frame=Frame {
                swap_chain:std::ptr::null_mut(),depth:&depth,vectors:&motion,picture:&color,output:&out,
                size,render:size,format,jitter:[0.0;2],vectors_scale:[-1280.0,-720.0],planes:[0.1,1000.0],
                fov:1.04,frame_ms:25.0,reset:n==0,position:[0.0;3],up:[0.0,1.0,0.0],
                right:[1.0,0.0,0.0],forward:[0.0,0.0,1.0],
            };
            ctx.generate(&list,&frame)?;
            for input in [&color,&depth,&motion] {
                list.ResourceBarrier(&[transition(input,read,rt)]);
            }
            list.ResourceBarrier(&[transition(&out,write,src)]);
            let probe=if n==2 {
                let readback=crate::capture::read_back(device,&list,&out).ok_or("no readback")?;
                let dest=D3D12_RESOURCE_STATE_COPY_DEST;
                let shared=D3D12_RESOURCE_STATE_COMMON;
                list.ResourceBarrier(&[transition(target,shared,dest)]);
                list.CopyResource(target,&out);
                list.ResourceBarrier(&[transition(target,dest,shared)]);
                Some(readback)
            } else { None };
                list.ResourceBarrier(&[transition(&out, src, write)]);
                list.Close().unwrap();
                host.run_own(&list, &fence, n + 1).unwrap();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while fence.GetCompletedValue() < n + 1 {
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                assert_eq!(fence.GetCompletedValue(), n + 1);

            device.GetDeviceRemovedReason().map_err(|e|e.to_string())?;
            if let Some((buffer,footprint))=probe{
                let mut ptr=std::ptr::null_mut();
                buffer.Map(0,None,Some(&mut ptr)).map_err(|e|e.to_string())?;
                let address=(ptr as *const u8).add(footprint.Offset as usize + 360*footprint.Footprint.RowPitch as usize);
                let row=std::slice::from_raw_parts(address.cast::<[u8;4]>(),1280);
                let (left,right)=(row[200],row[1000]);
                let edge=row.iter().position(|p|p[2]>p[0]);
                buffer.Unmap(0,None);
                println!("FSR no DXGI proxy, 3 dispatches, final RGB probes {:?} {:?} edge {:?}",left,right,edge);
                if left[0]<=left[2] || right[2]<=right[0] || !matches!(edge,Some(500..=740)){
                    return Err("unexpected synthetic output".into());
                }
            }
        }
    }
    Ok(())
}
