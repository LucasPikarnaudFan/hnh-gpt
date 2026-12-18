#pragma once
#include "tags23.h"
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <utility>

// Host sources arrive in COPY_SOURCE. The caller owns these transitions,
// the command list, and submission. No CPU bitmap and no readback path.
namespace tags23 {
using Microsoft::WRL::ComPtr;
struct Plan {
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprints[3]{};
    DXGI_FORMAT formats[3]{};
    HvInputs23 in{};
};

inline bool typed(unsigned channel, DXGI_FORMAT dx, HvPlane23& plane) noexcept {
    plane.bpp = 4;
    if (channel == 0) {
        switch (dx) {
        // Subresource 0 for a depth/stencil source is accepted only if its
        // actual footprint is a single 32-bit depth plane (checked below).
        case DXGI_FORMAT_R32G8X24_TYPELESS:
        case DXGI_FORMAT_D32_FLOAT_S8X24_UINT:
        case DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS:
        case DXGI_FORMAT_D32_FLOAT:
        case DXGI_FORMAT_R32_FLOAT:
        case DXGI_FORMAT_R32_TYPELESS: plane.format=VK_FORMAT_R32_SFLOAT; return true;
        case DXGI_FORMAT_R16_FLOAT: plane.bpp=2; plane.format=VK_FORMAT_R16_SFLOAT; return true;
        case DXGI_FORMAT_D16_UNORM:
        case DXGI_FORMAT_R16_UNORM: plane.bpp=2; plane.format=VK_FORMAT_R16_UNORM; return true;
        default: return false;
        }
    }
    if (channel == 1) {
        switch (dx) {
        case DXGI_FORMAT_R16G16_FLOAT: plane.format=VK_FORMAT_R16G16_SFLOAT; return true;
        case DXGI_FORMAT_R32G32_FLOAT: plane.bpp=8; plane.format=VK_FORMAT_R32G32_SFLOAT; return true;
        case DXGI_FORMAT_R16G16_SNORM: plane.format=VK_FORMAT_R16G16_SNORM; return true;
        default: return false;
        }
    }
    switch (dx) {
    case DXGI_FORMAT_R8G8B8A8_UNORM: plane.format=VK_FORMAT_R8G8B8A8_UNORM; return true;
    case DXGI_FORMAT_B8G8R8A8_UNORM: plane.format=VK_FORMAT_B8G8R8A8_UNORM; return true;
    case DXGI_FORMAT_R10G10B10A2_UNORM: plane.format=VK_FORMAT_A2B10G10R10_UNORM_PACK32; return true;
    default: return false;
    }
}

struct Slot {
    ComPtr<ID3D12Resource> packed;
    Plan plan{};
    bool fits(const D3D12_RESOURCE_DESC* desc) const noexcept {
        if (!packed) return false;
        for (unsigned i=0;i<3;i++) {
            const auto& p=plan.in.planes[i];
            if (plan.formats[i]!=desc[i].Format || p.width!=desc[i].Width || p.height!=desc[i].Height)
                return false;
        }
        return true;
    }

    int build(ID3D12Device* d,const D3D12_RESOURCE_DESC* desc) noexcept {
        uint64_t end=0;
        for (unsigned i=0;i<3;i++) {
            const auto& src=desc[i];
            HvPlane23& p=plan.in.planes[i];
            plan.formats[i]=src.Format;
            if (!typed(i,src.Format,p)) return 504+int(i);
            UINT rows=0;
            UINT64 rowSize=0, total=0;
            auto& fp=plan.footprints[i];
            const uint64_t offset=(end+511ull)&~511ull;
            d->GetCopyableFootprints(&src,0,1,offset,&fp,&rows,&rowSize,&total);
            const auto& f=fp.Footprint;
            if (!total || total==UINT64_MAX || fp.Offset!=offset ||
                rows!=src.Height || f.Width!=src.Width || f.Height!=src.Height || f.Depth!=1 ||
                rowSize!=src.Width*p.bpp || f.RowPitch<rowSize || f.RowPitch%256) return 507+int(i);
            p.offset=offset; p.width=f.Width; p.height=f.Height; p.rowBytes=f.RowPitch;
            end=offset+uint64_t(f.RowPitch)*rows;
        }
        const uint64_t bytes=(end+65535ull)&~65535ull;
        // A slot also needs its three private images and possibly a scaled
        // HUD-less mirror. Bound the total independently from the framebuffer.
        if (!bytes || bytes>256ull*1024*1024) return 510;
        plan.in.bytes=bytes;
        ComPtr<IDXGIFactory4> factory;
        ComPtr<IDXGIAdapter3> adapter;
        DXGI_QUERY_VIDEO_MEMORY_INFO budget{};
        if (SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))) &&
            SUCCEEDED(factory->EnumAdapterByLuid(d->GetAdapterLuid(),IID_PPV_ARGS(&adapter))) &&
            SUCCEEDED(adapter->QueryVideoMemoryInfo(0,DXGI_MEMORY_SEGMENT_GROUP_LOCAL,&budget)) &&
            budget.Budget && (budget.CurrentUsage>=budget.Budget ||
                budget.Budget-budget.CurrentUsage<bytes*3+128ull*1024*1024)) return 511;
        D3D12_HEAP_PROPERTIES heap{};
        heap.Type=D3D12_HEAP_TYPE_DEFAULT;
        heap.CreationNodeMask=heap.VisibleNodeMask=1;
        D3D12_RESOURCE_DESC buffer{};
        buffer.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
        buffer.Width=bytes; buffer.Height=buffer.MipLevels=buffer.DepthOrArraySize=1;
        buffer.SampleDesc.Count=1;
        buffer.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
        if (FAILED(d->CreateCommittedResource(&heap,D3D12_HEAP_FLAG_SHARED,&buffer,
                D3D12_RESOURCE_STATE_COMMON,nullptr,IID_PPV_ARGS(&packed)))) return 512;
        return 0;
    }

    int stage(ID3D12Device* d,void* display,uint32_t index,uint64_t frame,
              ID3D12GraphicsCommandList* list,ID3D12Resource* const* src) noexcept {
        D3D12_RESOURCE_DESC desc[3]{};
        for (unsigned i=0;i<3;i++) {
            desc[i]=src[i]->GetDesc();
            const auto& x=desc[i];
            if (x.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D || !x.Width || !x.Height ||
                x.Width>8192 || x.Height>8192 || x.DepthOrArraySize!=1 || !x.MipLevels ||
                x.SampleDesc.Count!=1 || x.SampleDesc.Quality) return 513+int(i);
        }
        // hv_begin has already retired this slot on the shared done timeline.
        // Never replace a live slot until the new import has succeeded.
        if (!fits(desc)) {
            Slot next;
            if (const int rc=next.build(d,desc)) return rc;
            auto& in=next.plan.in;
            in.frame=frame; in.slot=index;
            if (FAILED(d->CreateSharedHandle(next.packed.Get(),nullptr,GENERIC_ALL,nullptr,&in.shared)))
                return 516;
            const int rc=hv_vk_inputs23(display,&in);
            CloseHandle(in.shared); in.shared=nullptr;
            if (rc) return rc;
            *this=std::move(next);
        } else {
            plan.in.frame=frame;
            if (const int rc=hv_vk_inputs23(display,&plan.in)) return rc;
        }
        D3D12_RESOURCE_BARRIER b{};
        b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        b.Transition={packed.Get(),D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
            D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_COPY_DEST};
        list->ResourceBarrier(1,&b);
        D3D12_TEXTURE_COPY_LOCATION dst{},from{};
        dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
        dst.pResource=packed.Get();
        from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
        from.SubresourceIndex=0;
        for (unsigned i=0;i<3;i++) {
            dst.PlacedFootprint=plan.footprints[i];
            from.pResource=src[i];
            list->CopyTextureRegion(&dst,0,0,0,&from,nullptr);
        }
        std::swap(b.Transition.StateBefore,b.Transition.StateAfter);
        list->ResourceBarrier(1,&b);
        return 0;
    }
};
}
