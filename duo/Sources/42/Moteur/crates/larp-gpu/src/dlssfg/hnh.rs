// SPDX-License-Identifier: GPL-3.0-or-later
//! Motion-compensated interpolation, independent of the vendor FG SDKs.
//! Colour history is the previous real image, never an interpolation.
use super::{INPUT_REST, InputCopies, Inputs, Made, PICTURE_REST, Pictures, transition};
use std::mem::ManuallyDrop;
use std::sync::Arc;
use windows::Win32::Graphics::{Direct3D12::*, Dxgi::Common::*};
use windows::core::s;

const SHADER: &str = include_str!("hnh.hlsl");

pub(super) struct Pipeline {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}
pub(super) struct History {
    pub key: Made,
    pub source: Arc<Pictures>,
    pub input: Arc<InputCopies>,
    pub jitter: [f32; 2],
    pub pipeline: Arc<Pipeline>,
    pub color: ID3D12Resource,
}

// Reuse a descriptor heap only after the presentation fence retired its last owner.
pub(super) struct Slot(ID3D12DescriptorHeap);
pub(super) struct Batch {
    pub slot: Arc<Slot>,
    pub history: Arc<History>,
    constants: [u32; 12],
}
fn table(range: &D3D12_DESCRIPTOR_RANGE) -> D3D12_ROOT_PARAMETER {
    D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 {
            DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                NumDescriptorRanges: 1,
                pDescriptorRanges: range,
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    }
}
impl Pipeline {
    pub(super) fn new(device: &ID3D12Device) -> Result<Self, String> {
        let srv = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 5,
            ..Default::default()
        };
        let uav = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
            NumDescriptors: 1,
            ..Default::default()
        };
        let root = crate::host::root_signature_from_params(
            device,
            &[
                crate::host::root_param_constants(0, 12),
                table(&srv),
                table(&uav),
            ],
        )
        .map_err(|e| format!("HNH FG signature: {e}"))?;
        let code = crate::host::compile(SHADER, s!("main"), s!("cs_5_1"))
            .map_err(|e| format!("HNH FG shader: {e}"))?;
        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(root.clone())),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: code.as_ptr().cast(),
                BytecodeLength: code.len(),
            },
            ..Default::default()
        };
        // SAFETY: the owned root and bytecode outlive the creation call.
        let pso = unsafe { device.CreateComputePipelineState(&desc) };
        drop(ManuallyDrop::into_inner(desc.pRootSignature));
        Ok(Self {
            root,
            pso: pso.map_err(|e| format!("HNH FG pipeline: {e}"))?,
        })
    }
}
fn srv_format(format: DXGI_FORMAT, depth: bool) -> Result<DXGI_FORMAT, String> {
    Ok(match (depth, format) {
        (true, DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT) => DXGI_FORMAT_R32_FLOAT,
        (true, DXGI_FORMAT_R24G8_TYPELESS) => DXGI_FORMAT_R24_UNORM_X8_TYPELESS,
        (true, DXGI_FORMAT_R32G8X24_TYPELESS) => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
        (true, DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_UNORM) => DXGI_FORMAT_R16_UNORM,
        (false, DXGI_FORMAT_R16G16_TYPELESS | DXGI_FORMAT_R16G16_FLOAT) => DXGI_FORMAT_R16G16_FLOAT,
        (false, DXGI_FORMAT_R32G32_TYPELESS | DXGI_FORMAT_R32G32_FLOAT) => DXGI_FORMAT_R32G32_FLOAT,
        (false, DXGI_FORMAT_R16G16_SNORM | DXGI_FORMAT_R16G16B16A16_FLOAT) => format,
        _ => return Err(format!("HNH FG unsupported input format {}", format.0)),
    })
}
fn check(resource: &ID3D12Resource, extent: [u32; 2], depth: bool) -> Result<DXGI_FORMAT, String> {
    let (desc, _) = super::describe(resource);
    if extent.contains(&0)
        || desc.Width < u64::from(extent[0])
        || desc.Height < extent[1]
        || desc.DepthOrArraySize != 1
        || desc.SampleDesc.Count != 1
        || desc
            .Flags
            .contains(D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE)
    {
        return Err("HNH FG invalid input".into());
    }
    srv_format(desc.Format, depth)
}
fn phase(index: usize, count: usize) -> f32 {
    (index + 1) as f32 / (count + 1) as f32
}

impl Batch {
    pub(super) fn prepare(
        device: &ID3D12Device,
        pool: &mut Vec<Arc<Slot>>,
        history: Arc<History>,
        current: &InputCopies,
        mv: [u32; 2],
        scale: [f32; 2],
        jitter: [f32; 2],
        reverse: bool,
    ) -> Result<Self, String> {
        let pics = &history.source;
        let (w, h, f) = history.key.picture;
        let render = history.key.render;
        if !(1..=3).contains(&pics.generated.len())
            || !matches!(
                DXGI_FORMAT(f),
                DXGI_FORMAT_R8G8B8A8_UNORM
                    | DXGI_FORMAT_R10G10B10A2_UNORM
                    | DXGI_FORMAT_R16G16B16A16_FLOAT
                    | DXGI_FORMAT_B8G8R8A8_UNORM
            )
            || !scale.iter().chain(jitter.iter()).all(|v| v.is_finite())
        {
            return Err(format!(
                "HNH FG invalid colour surface or motion scale ({f})"
            ));
        }
        let views = [
            (&history.color, DXGI_FORMAT(f)),
            (&pics.kept, DXGI_FORMAT(f)),
            (&current.vectors, check(&current.vectors, mv, false)?),
            (&current.depth, check(&current.depth, render, true)?),
            (
                &history.input.depth,
                check(&history.input.depth, render, true)?,
            ),
        ];
        let slot = if let Some(free) = pool.iter().find(|s| Arc::strong_count(s) == 1) {
            free.clone()
        } else {
            // SAFETY: CPU writes to a new heap, retired with the GPU list.
            let heap = unsafe {
                device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 8,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
            }
            .map_err(|e| format!("HNH FG descriptors: {e}"))?;
            let slot = Arc::new(Slot(heap));
            pool.push(slot.clone());
            slot
        };
        // SAFETY: all five reads use live, single-sample textures in the SRV state
        // at dispatch. Each output is a distinct, typed single-mip texture.
        unsafe {
            let stride = device
                .GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)
                as usize;
            let cpu = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: slot.0.GetCPUDescriptorHandleForHeapStart().ptr + i * stride,
            };
            for (i, (texture, format)) in views.into_iter().enumerate() {
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D12_TEX2D_SRV {
                            MipLevels: 1,
                            ..Default::default()
                        },
                    },
                };
                device.CreateShaderResourceView(texture, Some(&desc), cpu(i));
            }
            for (i, target) in pics.generated.iter().enumerate() {
                device.CreateUnorderedAccessView(target, None, None, cpu(5 + i));
            }
        }
        let normalized =
            |i: usize| ((if scale[i] == 0.0 { 1.0 } else { scale[i] }) / mv[i] as f32).to_bits();
        let constants = [
            w,
            h,
            mv[0],
            mv[1],
            render[0],
            render[1],
            normalized(0),
            normalized(1),
            jitter[0].to_bits(),
            jitter[1].to_bits(),
            u32::from(reverse),
            0,
        ];
        Ok(Self {
            slot,
            history,
            constants,
        })
    }

    /// Save the last *real* image before the regular presenter overwrites kept.
    pub(super) fn save(&self, list: &ID3D12GraphicsCommandList) {
        let history = &self.history;
        // SAFETY: kept rests in COPY_SOURCE, both textures have the same description.
        unsafe {
            list.ResourceBarrier(&[transition(
                &history.color,
                INPUT_REST,
                D3D12_RESOURCE_STATE_COPY_DEST,
            )]);
            list.CopyResource(&history.color, &history.source.kept);
            list.ResourceBarrier(&[transition(
                &history.color,
                D3D12_RESOURCE_STATE_COPY_DEST,
                INPUT_REST,
            )]);
        }
    }

    pub(super) fn record(&self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList) {
        let pipeline = &self.history.pipeline;
        let generated = &self.history.source.generated;
        let heap = &self.slot.0;
        let barriers = |from, to| {
            generated
                .iter()
                .map(|t| transition(t, from, to))
                .collect::<Vec<_>>()
        };
        let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        // SAFETY: dedicated list and heap. Resources and descriptors are retained
        // by the presenter's fence. The inputs are already in NON_PIXEL_SHADER_RESOURCE.
        unsafe {
            let stride = u64::from(
                device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV),
            );
            let base = heap.GetGPUDescriptorHandleForHeapStart();
            list.ResourceBarrier(&barriers(PICTURE_REST, write));
            list.SetDescriptorHeaps(&[Some(heap.clone())]);
            list.SetComputeRootSignature(&pipeline.root);
            list.SetPipelineState(&pipeline.pso);
            list.SetComputeRootDescriptorTable(1, base);
            let mut cb = self.constants;
            for i in 0..generated.len() {
                cb[11] = phase(i, generated.len()).to_bits();
                list.SetComputeRoot32BitConstants(0, 12, cb.as_ptr().cast(), 0);
                list.SetComputeRootDescriptorTable(
                    2,
                    D3D12_GPU_DESCRIPTOR_HANDLE {
                        ptr: base.ptr + (5 + i as u64) * stride,
                    },
                );
                list.Dispatch(cb[0].div_ceil(8), cb[1].div_ceil(8), 1);
            }
            list.ResourceBarrier(&barriers(write, PICTURE_REST));
        }
    }
}

pub(super) fn setup(
    p: &mut super::Presenting,
    device: &ID3D12Device,
    pics: &Arc<Pictures>,
    key: Made,
    inputs: &Inputs,
    reset: bool,
) -> Result<Option<Batch>, String> {
    let old = p
        .history
        .take()
        .filter(|h| h.key == key && Arc::ptr_eq(&h.source, pics));
    let (pipeline, color) = if let Some(h) = &old {
        (h.pipeline.clone(), h.color.clone())
    } else {
        let mut desc = super::describe(&pics.kept).0;
        let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT {
            Format: desc.Format,
            ..Default::default()
        };
        // SAFETY: the query writes one correctly sized format-support record.
        unsafe {
            device.CheckFeatureSupport(
                D3D12_FEATURE_FORMAT_SUPPORT,
                (&raw mut support).cast(),
                size_of_val(&support) as u32,
            )
        }
        .map_err(|e| format!("HNH FG format support: {e}"))?;
        if !support
            .Support2
            .contains(D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE)
            || !support.Support1.contains(D3D12_FORMAT_SUPPORT1_SHADER_LOAD)
        {
            return Err("HNH FG surface does not support shader reads and typed stores".into());
        }
        desc.Flags = D3D12_RESOURCE_FLAG_NONE;
        let color = super::texture(&desc, INPUT_REST).ok_or("HNH FG history allocation")?;
        (Arc::new(Pipeline::new(device)?), color)
    };
    p.history = Some(Arc::new(History {
        key,
        source: pics.clone(),
        input: inputs.copies.clone(),
        jitter: inputs.jitter,
        pipeline,
        color,
    }));
    let Some(history) = old.filter(|_| !reset) else {
        return Ok(None);
    };
    let jitter = std::array::from_fn(|i| {
        if inputs.vectors_jittered {
            (history.jitter[i] - inputs.jitter[i]) / inputs.render[i].max(1) as f32
        } else {
            0.0
        }
    });
    Batch::prepare(
        device,
        &mut p.hnh_slots,
        history,
        &inputs.copies,
        inputs.vectors_size,
        inputs.vectors_scale,
        jitter,
        inputs.depth_inverted,
    )
    .map(Some)
}

pub(super) fn cut(a: &super::View, b: &super::View) -> bool {
    let [_, _, forward, previous] = a.axes();
    let [_, _, next, current] = b.axes();
    (a.fov - b.fov).abs() > 0.15
        || (a.aspect - b.aspect).abs() > 0.02
        || (0..3).map(|i| forward[i] * next[i]).sum::<f32>() < 0.85
        || (0..3)
            .map(|i| (previous[i] - current[i]).powi(2))
            .sum::<f32>()
            > 100.0
}

#[cfg(test)]
mod tests;
