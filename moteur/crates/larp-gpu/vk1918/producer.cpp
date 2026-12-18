// HNH hybrid presenter: the graphics queue stays in charge of all D3D12
// drawing. Optional C23 generation inputs use a separate per-slot transport.
#include "vkabi.h"
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <array>
#include <atomic>
#include <cstring>
#include <memory>
#include <new>
#include <limits>
#include "vkload.h"
#include "tags23dx.hpp"
using Microsoft::WRL::ComPtr;

namespace {
struct Exports {
    HvConfig cfg{};
    ~Exports() noexcept {
        for(auto h:cfg.resources)if(h)CloseHandle(h);
        if(cfg.ready)CloseHandle(cfg.ready);
        if(cfg.done)CloseHandle(cfg.done);
    }
};
struct Bridge final {
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12Device> device;
    tags23::Slot inputs[3];
    bool tagged=false;
    ComPtr<ID3D12Resource> target;
    std::array<ComPtr<ID3D12Resource>,3> shared;
    ComPtr<ID3D12Fence> ready,done;
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint{};
    uint64_t value=0;
    HANDLE event=nullptr;
    void* display=nullptr;
    bool image=false;
    bool acquired=false, recorded=false, fault=false;
    uint64_t bytes=0;
    int wait(ID3D12Fence* fence,uint64_t serial,DWORD ms) noexcept {
        if(!serial)return 0;
        uint64_t current=fence->GetCompletedValue();
        if(current==UINT64_MAX)return 330;
        if(current>=serial)return 0;
        if(FAILED(fence->SetEventOnCompletion(serial,event)))return 331;
        if(WaitForSingleObject(event,ms)!=WAIT_OBJECT_0)return 332;
        current=fence->GetCompletedValue();
        return current==UINT64_MAX||current<serial ? 333:0;
    }
    int init(ID3D12Device* d,ID3D12CommandQueue* q,HWND wnd,
             uint32_t width,uint32_t height,uint32_t fmt,uint32_t sync,uint32_t imageMode) noexcept {
        if(imageMode>1)return 323;
        image=imageMode==1;
        if(!d||!q||!width||!height||width>8192||height>8192||sync>2)return 301;
        if(fmt!=28&&fmt!=87&&fmt!=24)return 302;
        if(wnd&&!IsWindow(wnd))return 303;
        if(d->GetNodeCount()!=1||q->GetDesc().Type!=D3D12_COMMAND_LIST_TYPE_DIRECT)return 304;
        if(!hv_bind())return 305;
        device=d; queue=q;
        Exports exports;
        auto& cfg=exports.cfg;
        cfg.hwnd=wnd;cfg.imageMode=imageMode;
        cfg.width=width;cfg.height=height;cfg.format=fmt;cfg.vsync=sync;
        auto id=d->GetAdapterLuid();
        static_assert(sizeof(id)==sizeof(cfg.luid));
        std::memcpy(&cfg.luid,&id,sizeof(id));
        D3D12_HEAP_PROPERTIES heap{};heap.Type=D3D12_HEAP_TYPE_DEFAULT;
        heap.CreationNodeMask=heap.VisibleNodeMask=1;
        D3D12_RESOURCE_DESC tex{};
        tex.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;tex.Width=width;tex.Height=height;
        tex.Format=DXGI_FORMAT(fmt);tex.DepthOrArraySize=tex.MipLevels=1;tex.SampleDesc.Count=1;
        tex.Flags=D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
        d->GetCopyableFootprints(&tex,0,1,0,&footprint,nullptr,nullptr,nullptr);
        cfg.pitch=footprint.Footprint.RowPitch;
        if(cfg.pitch<width*4||cfg.pitch%256||footprint.Offset!=0)return 306;
        cfg.bytes=(uint64_t(cfg.pitch)*height+65535ull)&~65535ull;
        auto info=d->GetResourceAllocationInfo(0,1,&tex);
        if(info.SizeInBytes==UINT64_MAX||!cfg.bytes)return 307;
        if(!info.SizeInBytes || info.SizeInBytes>1024ull*1024*1024)return 307;
        if(image){
            cfg.pitch=0;
            cfg.bytes=info.SizeInBytes;
        }
        bytes=3*cfg.bytes+(image?0:info.SizeInBytes);
        // Don't compete with texture residency when the local video-memory
        // budget is near its limit. Vulkan swap images need additional space.
        ComPtr<IDXGIFactory4> factory;
        ComPtr<IDXGIAdapter3> adapter;
        DXGI_QUERY_VIDEO_MEMORY_INFO mem{};
        if(SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))) &&
           SUCCEEDED(factory->EnumAdapterByLuid(id,IID_PPV_ARGS(&adapter))) &&
           SUCCEEDED(adapter->QueryVideoMemoryInfo(0,DXGI_MEMORY_SEGMENT_GROUP_LOCAL,&mem)) &&
           mem.Budget>0 && (mem.CurrentUsage>=mem.Budget ||
             mem.Budget-mem.CurrentUsage<bytes+cfg.bytes*4+128ull*1024*1024))return 308;
        if(!image && FAILED(d->CreateCommittedResource(&heap,D3D12_HEAP_FLAG_NONE,&tex,
             D3D12_RESOURCE_STATE_COMMON,nullptr,IID_PPV_ARGS(&target))))return 309;
        D3D12_RESOURCE_DESC buf{};
        buf.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;buf.Width=cfg.bytes;
        buf.Height=buf.DepthOrArraySize=buf.MipLevels=1;buf.SampleDesc.Count=1;
        buf.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
        for(unsigned i=0;i<3;i++){
            if(FAILED(d->CreateCommittedResource(&heap,D3D12_HEAP_FLAG_SHARED,image?&tex:&buf,
                  D3D12_RESOURCE_STATE_COMMON,nullptr,IID_PPV_ARGS(&shared[i]))))return 310;
            if(FAILED(d->CreateSharedHandle(shared[i].Get(),nullptr,GENERIC_ALL,nullptr,&cfg.resources[i])))return 311;
        }
        if(FAILED(d->CreateFence(0,D3D12_FENCE_FLAG_SHARED,IID_PPV_ARGS(&ready)))||
           FAILED(d->CreateFence(0,D3D12_FENCE_FLAG_SHARED,IID_PPV_ARGS(&done))))return 312;
        if(FAILED(d->CreateSharedHandle(ready.Get(),nullptr,GENERIC_ALL,nullptr,&cfg.ready))||
           FAILED(d->CreateSharedHandle(done.Get(),nullptr,GENERIC_ALL,nullptr,&cfg.done)))return 313;
        event=CreateEventW(nullptr,FALSE,FALSE,nullptr);
        if(!event)return 314;
        int status=0;
        display=hv_vk_create(&cfg,&status);
        return display?0:(status?status:315);
    }
    ~Bridge(){
        if(display)hv_vk_drop(display);
        if(event)CloseHandle(event);
    }
};
}
extern "C" void* hv_open(ID3D12Device* d,ID3D12CommandQueue* q,HWND window,uint32_t w,uint32_t h,
                         uint32_t fmt,uint32_t sync,uint32_t imageMode,int* status,uint64_t* total) noexcept {
    if(!status||!total)return nullptr;
    *total=0;*status=300;
    std::unique_ptr<Bridge> b(new(std::nothrow) Bridge);
    if(!b)return nullptr;
    *status=b->init(d,q,window,w,h,fmt,sync,imageMode);
    if(*status)return nullptr;
    *total=b->bytes;
    return b.release();
}
extern "C" int hv_begin(void* ptr,ID3D12Resource** out) noexcept {
    if(!ptr||!out)return 316;
    auto& b=*static_cast<Bridge*>(ptr);
    *out=nullptr;
    if(b.fault||b.acquired||b.value>=UINT64_MAX-1)return 317;
    // Three slots. No wait unless the same slot is still in use by Vulkan.
    int status=b.wait(b.done.Get(),b.value>=3?b.value-2:0,1000);
    if(status){b.fault=true;return status;}
    b.acquired=true; b.tagged=false;
    // Shared render targets rotate under the same per-slot fence as buffers.
    *out=b.image?b.shared[b.value%3].Get():b.target.Get();
    (*out)->AddRef();
    return 0;
}
extern "C" int hv_sl_inputs(void* ptr,void* commands,void* depth,void* vectors,
                            void* hudless,uint64_t frame) noexcept {
    if (!ptr || !commands || !depth || !vectors || !hudless || !frame) return 501;
    auto& b=*static_cast<Bridge*>(ptr);
    if (!b.image || !b.acquired || b.recorded || b.fault || b.tagged) return 502;
    auto* list=static_cast<ID3D12GraphicsCommandList*>(commands);
    if (list->GetType()!=D3D12_COMMAND_LIST_TYPE_DIRECT) return 503;
    ID3D12Resource* src[]={static_cast<ID3D12Resource*>(depth),static_cast<ID3D12Resource*>(vectors),
                           static_cast<ID3D12Resource*>(hudless)};
    const auto index=uint32_t(b.value%3);
    const int rc=b.inputs[index].stage(b.device.Get(),b.display,index,frame,list,src);
    if (!rc) b.tagged=true;
    return rc;
}
extern "C" int hv_pack(void* ptr,ID3D12GraphicsCommandList* list) noexcept {
    if(!ptr||!list)return 318;
    auto& b=*static_cast<Bridge*>(ptr);
    if(b.fault||!b.acquired||b.recorded)return 319;
    // The host owns the final transition to COMMON for both paths.
    // In image mode it renders into the shared texture directly.
    if(b.image){b.recorded=true;return 0;}
    auto* buffer=b.shared[b.value%3].Get();
    D3D12_TEXTURE_COPY_LOCATION dst{},src{};
    dst.pResource=buffer;dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
    dst.PlacedFootprint=b.footprint;
    src.pResource=b.target.Get();src.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
    // Implicit promotion of the DEFAULT buffer from COMMON to COPY_DEST.
    // The target enters and leaves this function as COPY_SOURCE.
    list->CopyTextureRegion(&dst,0,0,0,&src,nullptr);
    D3D12_RESOURCE_BARRIER end{};
    end.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    end.Transition={buffer,D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_COMMON};
    list->ResourceBarrier(1,&end);
    b.recorded=true;
    return 0;
}
extern "C" int hv_show(void* ptr) noexcept {
    if(!ptr)return 320;
    auto& b=*static_cast<Bridge*>(ptr);
    if(!b.recorded||b.fault)return 321;
    const auto slot=uint32_t(b.value%3);
    b.acquired=b.recorded=false;
    if(FAILED(b.queue->Signal(b.ready.Get(),b.value+1))){b.fault=true;return 322;}
    ++b.value;
    int status=hv_vk_show(b.display,slot,b.value);
    if(status && status!=401)b.fault=true;
    return status;
}
extern "C" int hv_vk_timing(void*,uint64_t*,uint64_t*,uint64_t*) noexcept;
extern "C" int hv_timing(void* ptr,uint64_t* count,uint64_t* ns,uint64_t* peak) noexcept {
    if(!ptr || !count || !ns || !peak)return 0;
    return hv_vk_timing(static_cast<Bridge*>(ptr)->display,count,ns,peak);
}
extern "C" int hv_vk_c27(void*,uint64_t,uint64_t*,size_t) noexcept;
extern "C" int hv_c27(void* ptr,uint64_t* out,size_t len) noexcept {
    if (!ptr) return 0;
    auto& b=*static_cast<Bridge*>(ptr);
    return hv_vk_c27(b.display,b.value,out,len);
}
extern "C" uint64_t hv_qpc27() noexcept {
    LARGE_INTEGER q{};
    QueryPerformanceCounter(&q);
    return static_cast<uint64_t>(q.QuadPart);
}
extern "C" int hv_mode(void* ptr) noexcept {
    return ptr?hv_vk_mode(static_cast<Bridge*>(ptr)->display):-1;
}
extern "C" int hv_close(void* ptr) noexcept {
    if(!ptr)return 0;
    auto* b=static_cast<Bridge*>(ptr);
    // Never wait on done for a failed submit. The owner's queue must be
    // retired before closing if the submission of the ready signal failed.
    if(b->value && b->wait(b->ready.Get(),b->value,3000))return 342;
    int rc=hv_vk_drop(b->display);
    b->display=nullptr;
    delete b;
    return rc;
}

// A Win32 window that hosted Vulkan must never be reused for a DXGI
// swapchain (VK_KHR_win32_surface, issue 2). On fallback, have the existing
// window message pump create and resize a non-interactive DXGI child.
namespace {
constexpr UINT childRequest=WM_APP+0x619;
std::atomic<HWND> parentRequested{nullptr}, childReady{nullptr};
LRESULT CALLBACK surfaceProc(HWND h,UINT msg,WPARAM wp,LPARAM lp) noexcept {
    if(msg==WM_NCHITTEST)return HTTRANSPARENT;
    if(msg==WM_MOUSEACTIVATE)return MA_NOACTIVATE;
    if(msg==WM_ERASEBKGND)return 1;
    if(msg==WM_NCDESTROY){
        auto expected=h;
        childReady.compare_exchange_strong(expected,nullptr);
    }
    return DefWindowProcW(h,msg,wp,lp);
}
HWND currentChild(HWND p) noexcept {
    HWND h=childReady.load();
    return h && IsWindow(h) && GetParent(h)==p?h:nullptr;
}
}
extern "C" int hv_child_message(HWND parent,UINT msg) noexcept {
    if(!parent || parent!=parentRequested.load() || (msg!=childRequest && msg!=WM_SIZE))return 0;
    if(GetCurrentThreadId()!=GetWindowThreadProcessId(parent,nullptr))return 0;
    RECT rect{};
    if(!GetClientRect(parent,&rect))return 0;
    HWND h=currentChild(parent);
    if(msg==childRequest && !h){
        static const ATOM atom=[](){
            WNDCLASSEXW wc{};wc.cbSize=sizeof(wc);
            wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=surfaceProc;
            wc.lpszClassName=L"HnhGpt1919FallbackSurface";
            return RegisterClassExW(&wc);
        }();
        if(!atom)return 1;
        h=CreateWindowExW(WS_EX_NOPARENTNOTIFY|WS_EX_NOACTIVATE,MAKEINTRESOURCEW(atom),L"",
            WS_CHILD|WS_VISIBLE|WS_DISABLED,0,0,rect.right,rect.bottom,parent,nullptr,
            GetModuleHandleW(nullptr),nullptr);
        if(h)childReady.store(h);
    }else if(h && msg==WM_SIZE && rect.right>0 && rect.bottom>0){
        SetWindowPos(h,nullptr,0,0,rect.right,rect.bottom,SWP_NOACTIVATE|SWP_NOZORDER|SWP_NOMOVE);
    }
    return msg==childRequest;
}
extern "C" HWND hv_dx_child(HWND parent) noexcept {
    DWORD pid=0;
    DWORD tid=GetWindowThreadProcessId(parent,&pid);
    if(!tid||pid!=GetCurrentProcessId())return nullptr;
    if(auto h=currentChild(parent))return h;
    parentRequested.store(parent);
    if(tid==GetCurrentThreadId())hv_child_message(parent,childRequest);
    else PostMessageW(parent,childRequest,0,0);
    // Never block the presenter mutex waiting for a window thread.
    return currentChild(parent);
}
