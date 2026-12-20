// SPDX-License-Identifier: GPL-3.0-or-later
// Read-only startup hint. No adapter names, LUIDs, device IDs or user paths.
// No graphics device, command queue, memory reservation or affinity change.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <algorithm>
#include <array>
#include <cstring>
#include <cstdio>
#include <vector>
#include <cstddef>
using Microsoft::WRL::ComPtr;
using U = unsigned long long;
static constexpr U MiB = 1024ULL*1024;
struct Topology { unsigned logical=0, physical=0, fast=0; };
struct Memory { U vram=0, budget=0, used=0; };
static Topology topology() {
    // When multiple groups or app affinity policies make the topology
    // ambiguous, fall back to the engine's own available CPU count.
    if(GetActiveProcessorGroupCount()!=1) return {};
    DWORD_PTR allowed=0,system=0;
    if(!GetProcessAffinityMask(GetCurrentProcess(),&allowed,&system)||!allowed) return {};
    ULONG bytes=0;
    GetSystemCpuSetInformation(nullptr,0,&bytes,GetCurrentProcess(),0);
    if(bytes==0 || bytes>1024*1024) return {};
    std::vector<unsigned char> data(bytes);
    if(!GetSystemCpuSetInformation(reinterpret_cast<PSYSTEM_CPU_SET_INFORMATION>(data.data()),bytes,&bytes,GetCurrentProcess(),0)
          || bytes>data.size()) return {};
    Topology out;
    std::array<int,256> cls;
    cls.fill(-1);
    int top=-1;
    for(size_t offset=0;offset<bytes;){
        SYSTEM_CPU_SET_INFORMATION info{};
        const size_t remaining=bytes-offset;
        if(remaining<8) return {};
        std::memcpy(&info,data.data()+offset,std::min(remaining,sizeof(info)));
        if(info.Size<8 || info.Size>remaining) return {};
        offset+=info.Size;
        if(info.Type!=CpuSetInformation) continue;
        if(info.Size<20) return {};
        auto& core=info.CpuSet;
        if(core.Group || core.LogicalProcessorIndex>=sizeof(allowed)*8 ||
           !(allowed&(DWORD_PTR(1)<<core.LogicalProcessorIndex)) ||
           (core.Allocated && !core.AllocatedToTargetProcess)) continue;
        ++out.logical;
        auto& k=cls[core.CoreIndex];
        if(k<0) ++out.physical;
        k=std::max(k,static_cast<int>(core.EfficiencyClass));
        top=std::max(top,k);
    }
    if(top<0 || out.logical>64) return {};
    out.fast=static_cast<unsigned>(std::count(cls.begin(),cls.end(),top));
    return out;
}
static Memory graphics(){
    ComPtr<IDXGIFactory1> factory;
    if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return {};
    ComPtr<IDXGIFactory6> pref;
    factory.As(&pref);
    ComPtr<IDXGIAdapter1> gpu;
    U size=0;
    for(UINT i=0;i<32;++i){
        ComPtr<IDXGIAdapter1> a;
        const HRESULT hr=pref?pref->EnumAdapterByGpuPreference(i,DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,IID_PPV_ARGS(&a))
                             :factory->EnumAdapters1(i,&a);
        if(hr==DXGI_ERROR_NOT_FOUND)break;
        if(FAILED(hr))return {};
        DXGI_ADAPTER_DESC1 d{};
        if(FAILED(a->GetDesc1(&d)))return {};
        if(d.Flags&(DXGI_ADAPTER_FLAG_SOFTWARE|DXGI_ADAPTER_FLAG_REMOTE))continue;
        if(d.DedicatedVideoMemory<2048*MiB)continue;
        if(gpu)return {}; // cannot prove which discrete adapter the game selects
        gpu=a; size=d.DedicatedVideoMemory/MiB;
    }
    Memory out{size,0,0};
    ComPtr<IDXGIAdapter3> selected;
    if(!gpu || FAILED(gpu.As(&selected)))return out;
    DXGI_QUERY_VIDEO_MEMORY_INFO info{};
    if(SUCCEEDED(selected->QueryVideoMemoryInfo(0,DXGI_MEMORY_SEGMENT_GROUP_LOCAL,&info))){
        out.budget=info.Budget/MiB;
        out.used=info.CurrentUsage/MiB; // THIS utility only. Never the game's usage.
    }
    return out;
}
int main(int argc,char** argv){
    if(argc!=2 || std::strcmp(argv[1],"--scan")!=0)return 2;
    MEMORYSTATUSEX memory{};memory.dwLength=sizeof(memory);
    if(!GlobalMemoryStatusEx(&memory))return 3;
    auto c=topology();
    auto g=graphics();
    std::printf("36-%u-%u-%u-%llu-%llu-%llu-%llu-%llu\n",c.logical,c.physical,c.fast,
        memory.ullTotalPhys/MiB,memory.ullAvailPhys/MiB,g.vram,g.budget,g.used);
    return 0;
}
