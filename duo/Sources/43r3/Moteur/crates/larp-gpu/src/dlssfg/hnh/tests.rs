use super::*;
#[test]
fn phases() {
    assert_eq!([phase(0, 2), phase(1, 2)], [1.0 / 3.0, 2.0 / 3.0]);
    assert_eq!([phase(0, 3), phase(1, 3), phase(2, 3)], [0.25, 0.5, 0.75]);
}
#[test]
fn shader_compiles() {
    crate::host::compile(SHADER, s!("main"), s!("cs_5_1")).expect("HNH shader");
}

// GPU fixture: a 4-pixel white stripe translates 12 pixels per render.
// A blend or a duplicated frame cannot produce the expected interior pixels.
#[test]
#[ignore = "requires a DirectX 12 GPU"]
fn gpu_motion() -> windows::core::Result<()> {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::core::Interface;
    // SAFETY: a private D3D12 queue and fence. All resource references are
    // retained until completion. This test never opens the game or a swapchain.
    unsafe {
        let factory = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let adapter = (0..16)
            .filter_map(|i| factory.EnumAdapters1(i).ok())
            .find(|a| a.GetDesc1().is_ok_and(|d| d.VendorId == 0x10de))
            .expect("NVIDIA adapter");
        let desc = adapter.GetDesc1()?;
        eprintln!(
            "GPU {}",
            String::from_utf16_lossy(&desc.Description).trim_end_matches('\0')
        );
        let mut dev = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut dev)?;
        let device: ID3D12Device = dev.unwrap();
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: kind,
            ..Default::default()
        })?;
        let pipeline = Arc::new(Pipeline::new(&device).unwrap());
        for count in [2, 3] {
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(kind)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, kind, &alloc, None)?;
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let size = [64, 16];
            let fmt = DXGI_FORMAT_R8G8B8A8_UNORM;
            let make = |desc: &D3D12_RESOURCE_DESC, ty, state| {
                let mut out: Option<ID3D12Resource> = None;
                device
                    .CreateCommittedResource(
                        &D3D12_HEAP_PROPERTIES {
                            Type: ty,
                            ..Default::default()
                        },
                        D3D12_HEAP_FLAG_NONE,
                        desc,
                        state,
                        None,
                        &mut out,
                    )
                    .unwrap();
                out.unwrap()
            };
            let buffer = |ty, state| {
                make(
                    &D3D12_RESOURCE_DESC {
                        Flags: D3D12_RESOURCE_FLAG_NONE,
                        ..crate::poolheap::buffer_desc(4096)
                    },
                    ty,
                    state,
                )
            };
            let texture = |format, flags, state| {
                make(
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                        Width: 64,
                        Height: 16,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Format: format,
                        Flags: flags,
                        ..Default::default()
                    },
                    D3D12_HEAP_TYPE_DEFAULT,
                    state,
                )
            };
            let copy = |buf: &ID3D12Resource, tex: &ID3D12Resource, upload: bool| {
                let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
                let mut bytes = 0;
                device.GetCopyableFootprints(
                    &tex.GetDesc(),
                    0,
                    1,
                    0,
                    Some(&mut footprint),
                    None,
                    None,
                    Some(&mut bytes),
                );
                assert_eq!(bytes, 4096);
                assert_eq!(footprint.Footprint.RowPitch, 256);
                let a = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: ManuallyDrop::new(Some(buf.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: footprint,
                    },
                };
                let b = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: ManuallyDrop::new(Some(tex.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        SubresourceIndex: 0,
                    },
                };
                if upload {
                    list.CopyTextureRegion(&b, 0, 0, 0, &a, None);
                } else {
                    list.CopyTextureRegion(&a, 0, 0, 0, &b, None);
                }
                drop(ManuallyDrop::into_inner(a.pResource));
                drop(ManuallyDrop::into_inner(b.pResource));
            };
            let dest = D3D12_RESOURCE_STATE_COPY_DEST;
            let mut uploads = Vec::new();
            let mut fill = |tex: &ID3D12Resource, from, to, generate: fn(usize) -> u32| {
                let buf = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
                let mut data = std::ptr::null_mut();
                buf.Map(0, None, Some(&mut data)).unwrap();
                for i in 0..1024 {
                    data.cast::<u32>().add(i).write(generate(i % 64));
                }
                buf.Unmap(0, None);
                if from != dest {
                    list.ResourceBarrier(&[transition(tex, from, dest)]);
                }
                copy(&buf, tex, true);
                list.ResourceBarrier(&[transition(tex, dest, to)]);
                uploads.push(buf);
            };
            let kept = texture(fmt, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, dest);
            fill(&kept, dest, PICTURE_REST, |x| {
                if (16..20).contains(&x) {
                    u32::MAX
                } else {
                    0xff000000
                }
            });
            let mv = texture(DXGI_FORMAT_R16G16_FLOAT, D3D12_RESOURCE_FLAG_NONE, dest);
            fill(&mv, dest, INPUT_REST, |_| 0x0000ca00); // binary16(-12), binary16(0)
            let depth = texture(DXGI_FORMAT_R32_FLOAT, D3D12_RESOURCE_FLAG_NONE, dest);
            fill(&depth, dest, INPUT_REST, |_| 0.75f32.to_bits());
            let input = Arc::new(InputCopies {
                depth,
                vectors: mv,
                made_for: Default::default(),
            });
            let pics = Arc::new(Pictures {
                kept,
                generated: (0..count)
                    .map(|_| {
                        texture(
                            fmt,
                            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                            PICTURE_REST,
                        )
                    })
                    .collect(),
                over: vec![],
                made_for: (64, 16, fmt.0),
                over_for: vec![],
            });
            let history = Arc::new(History {
                key: Made {
                    picture: pics.made_for,
                    render: size,
                    flags: 0,
                },
                source: pics.clone(),
                input: input.clone(),
                jitter: [0.0; 2],
                pipeline: pipeline.clone(),
                color: texture(fmt, D3D12_RESOURCE_FLAG_NONE, INPUT_REST),
            });
            let batch = Batch::prepare(
                &device,
                &mut Vec::new(),
                history,
                &input,
                size,
                [1.0; 2],
                [0.0; 2],
                true,
            )
            .unwrap();
            batch.save(&list);
            fill(&pics.kept, PICTURE_REST, INPUT_REST, |x| {
                if (28..32).contains(&x) {
                    u32::MAX
                } else {
                    0xff000000
                }
            });
            batch.record(&device, &list);
            let mut reads = Vec::new();
            for frame in &pics.generated {
                let buf = buffer(D3D12_HEAP_TYPE_READBACK, dest);
                copy(&buf, frame, false);
                reads.push(buf);
            }
            list.Close()?;
            queue.ExecuteCommandLists(&[Some(list.cast()?)]);
            queue.Signal(&fence, 1)?;
            fence.SetEventOnCompletion(1, Default::default())?;
            assert_eq!(fence.GetCompletedValue(), 1);
            for (i, buf) in reads.iter().enumerate() {
                let mut data = std::ptr::null_mut();
                buf.Map(0, None, Some(&mut data))?;
                let start = 16 + 12 * (i + 1) / (count + 1);
                for y in 0..16 {
                    for x in 12..52 {
                        let value = data.cast::<u32>().add(y * 64 + x).read() & 255;
                        let want = if (start..start + 4).contains(&x) {
                            255
                        } else {
                            0
                        };
                        assert!(
                            value.abs_diff(want) <= 1,
                            "x={x}, expected {want} got {value}"
                        );
                    }
                }
                buf.Unmap(0, None);
                eprintln!(
                    "HNH x{} frame {}: stripe at {} verified",
                    count + 1,
                    i + 1,
                    start
                );
            }
        }
    }
    Ok(())
}
