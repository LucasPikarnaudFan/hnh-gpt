// HNH 1.9.19. One serialized owner per context. No borrowed handles survive
// create(), except HWND. The producer queues ready before calling show().
#include "vkabi.h"
#include "vkshare.hpp"
#include "tags23vk.hpp"
#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstring>
#include <vector>

namespace {
// 0 = success, negative = original VkResult, 200..299 = shared imports.
// 401 = submitted, presentation discarded, next show rebuilds the swapchain.
// Other failed shows end the stream. Do not wait for done on a failed call.
enum Status : int {
    BadConfig=100, BadFormat=101, NoLoader12=102, BadWindow=103, NoLuid=104,
    NoGraphicsPresent=105, NoTimeline=106, NoMemoryType=107, NoSurfaceFormat=108,
    NoTransfer=109, NoBlit=110, NoOpaque=111, BadExtent=112, NoImages=113,
    BadSlot=114, BadValue=115, SlotTimeout=116, AcquireTimeout=117,
    IdleTimeout=118, BadIndex=119, ProbeTimeout=120, ProbeSource=121,
    ProbeSwizzle=122, ProbeNeedsRGBA8=123, NoIdentityTransform=124,
    UnexpectedResult=125, HostException=126, ImportFailed=127, BindFailed=128,
    MissingSharedResource=129, ImageInitTimeout=130
};
constexpr uint64_t timeoutNs = 2'000'000'000ULL;
struct Failure { int status; };
[[noreturn]] void fail(int status) { throw Failure{status}; }
void ok(VkResult r) {
    if (r != VK_SUCCESS) fail(r < 0 ? static_cast<int>(r) : int(UnexpectedResult));
}
template<class T, class Func>
void make(T& out, Func f) {
    T t{};
    ok(f(&t));
    out = t;
}

#include "slboot.hpp"

struct Texture {
    VkImage image{};
    VkDeviceMemory memory{};
    void drop(VkDevice d) noexcept {
        if (image) vkDestroyImage(d,image,nullptr);
        if (memory) vkFreeMemory(d,memory,nullptr);
        image = VK_NULL_HANDLE;
        memory = VK_NULL_HANDLE;
    }
};
struct Slot {
    VkCommandBuffer cmd{};
    VkFence completed{};
    VkSemaphore available{};
    VkFence acquired{};
    bool acquiredOnce{};
};
struct Frame {
    VkImage image{};       // borrowed from the swapchain
    VkSemaphore visible{}; // reused only after this image is acquired again
};

// Optional transfer-only counters. Device functions are resolved locally so
// missing profiling support cannot break normal presentation or loader setup.
struct TransferTimings {
    VkQueryPool pool{};
    PFN_vkDestroyQueryPool destroy{};
    PFN_vkCmdResetQueryPool reset{};
    PFN_vkCmdWriteTimestamp write{};
    PFN_vkGetQueryPoolResults read{};
    // Tagged only in private C27 runs. The completed row is consumed by
    // the serialized owner before another show. No extra wait or flush.
    struct Row {
        uint64_t serial{},presented{},frame{},slot{},waitSlot{},slotReady{},acquired{},
                 submit{},submitted{},present{},presentedEnd{},rc{},first{},last{},ns{},
                 readStatus{},blit{},backBegin{},backEnd{},packed{},readySignal{};
    };
    static_assert(sizeof(Row)==21*sizeof(uint64_t));
    struct Pair { bool pending{}; uint64_t submittedMs{}; Row row{}; } pairs[3]{};
    Row resolved{};
    bool bench{};
    uint64_t bitsValid{},periodPs{},frequency{},reason{1},rejected{};
    static uint64_t clock27() noexcept {
        LARGE_INTEGER q{};
        QueryPerformanceCounter(&q);
        return static_cast<uint64_t>(q.QuadPart);
    }
    bool active{};
    uint64_t mask{},samples{},totalNs{},peakNs{};
    double periodNs{},wrapNs{};

    void init(VkDevice device,uint32_t bits,float period) {
        wchar_t flag[2]{};
        bench=GetEnvironmentVariableW(L"LARP_HNH_C27_VK_TIMING",flag,2)==1 && flag[0]==L'1';
        if (!bench && (GetEnvironmentVariableW(L"HNH_GPT_1919_TIMINGS",flag,2)!=1 || flag[0]!=L'1')) return;
        bitsValid=bits;
        LARGE_INTEGER f{};
        if (QueryPerformanceFrequency(&f)) frequency=static_cast<uint64_t>(f.QuadPart);
        reason=2;
        if (bits<36 || bits>64 || !(period>0) || !std::isfinite(period)) return;
        if (period<1.0e12f) periodPs=static_cast<uint64_t>(double(period)*1000.0+0.5);
        reason=3;
        const auto create=reinterpret_cast<PFN_vkCreateQueryPool>(
            vkGetDeviceProcAddr(device,"vkCreateQueryPool"));
        destroy=reinterpret_cast<PFN_vkDestroyQueryPool>(vkGetDeviceProcAddr(device,"vkDestroyQueryPool"));
        reset=reinterpret_cast<PFN_vkCmdResetQueryPool>(vkGetDeviceProcAddr(device,"vkCmdResetQueryPool"));
        write=reinterpret_cast<PFN_vkCmdWriteTimestamp>(vkGetDeviceProcAddr(device,"vkCmdWriteTimestamp"));
        read=reinterpret_cast<PFN_vkGetQueryPoolResults>(vkGetDeviceProcAddr(device,"vkGetQueryPoolResults"));
        if (!create || !destroy || !reset || !write || !read) return;
        VkQueryPoolCreateInfo ci{};
        ci.sType=VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO;
        ci.queryType=VK_QUERY_TYPE_TIMESTAMP;
        ci.queryCount=6;
        VkQueryPool candidate{};
        const auto r=create(device,&ci,nullptr,&candidate);
        if (r==VK_ERROR_DEVICE_LOST) fail(r);
        if (r!=VK_SUCCESS) {reason=4;return;}
        reason=0;
        pool=candidate;
        mask=UINT64_MAX>>(64u-bits);
        periodNs=static_cast<double>(period);
        wrapNs=std::ldexp(periodNs,static_cast<int>(bits));
        active=true;
    }

    // Called only after this slot's existing submission fence has completed.
    // No WAIT, no flush at shutdown, no reuse of a stale or incomplete pair.
    void collect(VkDevice device,uint32_t slot) {
        auto& pair=pairs[slot];
        if (!pair.pending) return;
        pair.pending=false;
        if (bench) {resolved=pair.row;resolved.readStatus=1;++rejected;}
        uint64_t t[2]{};
        const auto r=read(device,pool,2u*slot,2,sizeof(t),t,sizeof(t[0]),VK_QUERY_RESULT_64_BIT);
        if (r==VK_NOT_READY) return;
        if (r!=VK_SUCCESS) {
            reason=5;
            if (bench) resolved.readStatus=2;
            active=false;
            if (r==VK_ERROR_DEVICE_LOST) fail(r);
            return;
        }
        // A host upper bound, with two coarse timer ticks of slack, rejects
        // ambiguous whole wraps across pauses. Subtraction is unsigned modulo.
        const double boundNs=(double(GetTickCount64()-pair.submittedMs)+32.0)*1.0e6;
        const double ns=double((t[1]-t[0])&mask)*periodNs;
        if (bench) {
            resolved.first=t[0]&mask;
            resolved.last=t[1]&mask;
            resolved.readStatus=3;
        }
        if (boundNs>=wrapNs || ns>boundNs || !std::isfinite(ns) || ns>=0x1p64) return;
        const uint64_t value=static_cast<uint64_t>(ns+0.5);
        if (bench) resolved.readStatus=4;
        if (samples==UINT64_MAX || value>UINT64_MAX-totalNs) return;
        if (bench) {resolved.readStatus=0;resolved.ns=value;--rejected;}
        ++samples;
        totalNs+=value;
        peakNs=std::max(peakNs,value);
    }
};

struct Present {
    // Released last, after all WSI state and per-window objects have retired.
    HvSlLease sl;
    HWND hwnd{};
    VkInstance instance{};
    VkSurfaceKHR surface{};
    VkPhysicalDevice gpu{};
    VkPhysicalDeviceMemoryProperties heaps{};
    VkDevice dev{};
    VkQueue queue{};
    uint32_t family{};
    VkCommandPool pool{};
    Slot slots[3]{};
    TransferTimings timing;
    HvShared shared;
    HvTags23 tags23;
    VkSwapchainKHR swap{};
    std::vector<Frame> frames;
    VkExtent2D source{}, extent{}, client{};
    VkFormat format{};
    uint32_t rowLength{};
    bool vsync{}, blit{}, dirty{}, used{}, lost{}, imageMode{};
    bool tear{},discarded{};
    int presentation=-1;
    uint64_t last{};
    int failed{};
    Texture intermediate, testTarget, testCopy;
    VkBuffer probe{};
    VkDeviceMemory probeMem{};
    void* mapped{};
    bool coherent{};
    VkFence unconsumed{};
    HANDLE idleThread{};

    void destroyFrames() noexcept {
        for (auto& f:frames) if (f.visible) vkDestroySemaphore(dev,f.visible,nullptr);
        frames.clear();
        if (swap) vkDestroySwapchainKHR(dev,swap,nullptr);
        swap=VK_NULL_HANDLE;
    }
    ~Present() noexcept {
        if (sl.held) {
            slReady.store(false);
            if (lost) slLost.store(true);
        }
        if (dev) {
            if (pool) vkDestroyCommandPool(dev,pool,nullptr);
            if (timing.pool) timing.destroy(dev,timing.pool,nullptr);
            destroyFrames();
            for (auto& s:slots) {
                if (s.available) vkDestroySemaphore(dev,s.available,nullptr);
                if (s.acquired) vkDestroyFence(dev,s.acquired,nullptr);
                if (s.completed) vkDestroyFence(dev,s.completed,nullptr);
            }
            if (mapped) vkUnmapMemory(dev,probeMem);
            if (probe) vkDestroyBuffer(dev,probe,nullptr);
            if (probeMem) vkFreeMemory(dev,probeMem,nullptr);
            testCopy.drop(dev);
            testTarget.drop(dev);
            intermediate.drop(dev);
            tags23.drop();
            shared.drop();
            if (!sl.held) vkDestroyDevice(dev,nullptr);
        }
        if (surface) vkDestroySurfaceKHR(instance,surface,nullptr);
        if (instance && !sl.held) vkDestroyInstance(instance,nullptr);
    }

    // WSI owns presentation waits past the submission fence. Wait for device
    // retirement only at resize/drop, never in the steady-state frame loop.
    static DWORD WINAPI idleProc(void* arg) noexcept {
        return static_cast<DWORD>(vkDeviceWaitIdle(static_cast<Present*>(arg)->dev));
    }
    bool quiet(DWORD ms) noexcept {
        if (lost || !dev) return true;
        if (unconsumed) {
            const auto r=vkWaitForFences(dev,1,&unconsumed,VK_TRUE,uint64_t(ms)*1000000);
            if (r==VK_ERROR_DEVICE_LOST) { lost=true; return true; }
            if (r!=VK_SUCCESS) return false;
            unconsumed=VK_NULL_HANDLE;
        }
        if (!used) return true;
        if (!idleThread) idleThread=CreateThread(nullptr,0,idleProc,this,0,nullptr);
        if (!idleThread || WaitForSingleObject(idleThread,ms)!=WAIT_OBJECT_0) return false;
        DWORD status=1;
        const BOOL read=GetExitCodeThread(idleThread,&status);
        CloseHandle(idleThread);
        idleThread=nullptr;
        if (!read) return false;
        lost=status==static_cast<DWORD>(VK_ERROR_DEVICE_LOST);
        if (!lost && status!=0) return false;
        used=false;
        return true;
    }

    uint32_t type(uint32_t mask,VkMemoryPropertyFlags flags) const {
        for (uint32_t i=0;i<heaps.memoryTypeCount;++i)
            if ((mask&(1u<<i)) && (heaps.memoryTypes[i].propertyFlags&flags)==flags) return i;
        fail(NoMemoryType);
    }
    void texture(Texture& t,VkFormat fmt) {
        if (t.image) return;
        VkImageCreateInfo ci{};
        ci.sType=VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO;
        ci.imageType=VK_IMAGE_TYPE_2D;
        ci.format=fmt;
        ci.extent={source.width,source.height,1};
        ci.mipLevels=ci.arrayLayers=1;
        ci.samples=VK_SAMPLE_COUNT_1_BIT;
        ci.tiling=VK_IMAGE_TILING_OPTIMAL;
        ci.usage=VK_IMAGE_USAGE_TRANSFER_SRC_BIT|VK_IMAGE_USAGE_TRANSFER_DST_BIT;
        make(t.image,[&](auto out){return vkCreateImage(dev,&ci,nullptr,out);});
        VkMemoryRequirements req{};
        vkGetImageMemoryRequirements(dev,t.image,&req);
        VkMemoryDedicatedAllocateInfo dedicated{};
        dedicated.sType=VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO;
        dedicated.image=t.image;
        VkMemoryAllocateInfo ai{};
        ai.sType=VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
        ai.pNext=&dedicated;
        ai.allocationSize=req.size;
        ai.memoryTypeIndex=type(req.memoryTypeBits,VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
        make(t.memory,[&](auto out){return vkAllocateMemory(dev,&ai,nullptr,out);});
        ok(vkBindImageMemory(dev,t.image,t.memory,0));
    }
    void semaphore(VkSemaphore& out) {
        VkSemaphoreCreateInfo ci{};
        ci.sType=VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO;
        make(out,[&](auto p){return vkCreateSemaphore(dev,&ci,nullptr,p);});
    }
    void init(const HvConfig& c) {
        if (!c.width || !c.height || c.width>INT32_MAX || c.height>INT32_MAX ||
            !c.bytes || c.imageMode>1) fail(BadConfig);
        imageMode=c.imageMode==1;
        if (imageMode ? c.pitch!=0 :
            ((c.pitch&3u) || c.pitch/4<c.width || uint64_t(c.pitch)*c.height>c.bytes))
            fail(BadConfig);
        switch (c.format) {
        case 28: format=VK_FORMAT_R8G8B8A8_UNORM; break;
        case 87: format=VK_FORMAT_B8G8R8A8_UNORM; break;
        case 24: format=VK_FORMAT_A2B10G10R10_UNORM_PACK32; break;
        default: fail(BadFormat);
        }
        hwnd=c.hwnd;

        source={c.width,c.height};
        rowLength=c.pitch/4;
        vsync=c.vsync==1;
        tear=c.vsync==0;

        if (sl.claim(c)) instance=slContext.instance;
        else systemInstance();
        if (hwnd) {
            if (!IsWindow(hwnd)) fail(BadWindow);
            VkWin32SurfaceCreateInfoKHR wc{};
            wc.sType=VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR;
            wc.hwnd=hwnd;
            wc.hinstance=reinterpret_cast<HINSTANCE>(GetWindowLongPtrW(hwnd,GWLP_HINSTANCE));
            if (!wc.hinstance) wc.hinstance=GetModuleHandleW(nullptr);
            make(surface,[&](auto out){return vkCreateWin32SurfaceKHR(instance,&wc,nullptr,out);});
        }
        float timestampPeriod=0;
        uint32_t timestampBits=0;
        if (sl.held) {
            gpu=slContext.gpu;
            dev=slContext.dev;
            queue=slContext.queue;
            family=slContext.family;
            if (c.width>slContext.maxDimension || c.height>slContext.maxDimension) fail(BadExtent);
            VkBool32 supported=VK_FALSE;
            ok(vkGetPhysicalDeviceSurfaceSupportKHR(gpu,family,surface,&supported));
            if (!supported) fail(NoGraphicsPresent);
            vkGetPhysicalDeviceMemoryProperties(gpu,&heaps);
            timestampPeriod=slContext.timestampPeriod;
            timestampBits=slContext.timestampBits;
        } else systemDevice(c,timestampBits,timestampPeriod);
        initializeSurface(c,timestampBits,timestampPeriod);
    }
    void systemInstance() {
        auto version=reinterpret_cast<PFN_vkEnumerateInstanceVersion>(
            vkGetInstanceProcAddr(nullptr,"vkEnumerateInstanceVersion"));
        uint32_t api=0;
        if (!version || version(&api)!=VK_SUCCESS || api<VK_API_VERSION_1_2) fail(NoLoader12);
        const char* ie[]={VK_KHR_SURFACE_EXTENSION_NAME,VK_KHR_WIN32_SURFACE_EXTENSION_NAME};
        VkApplicationInfo app{};
        app.sType=VK_STRUCTURE_TYPE_APPLICATION_INFO;
        app.pApplicationName="HNH";
        app.apiVersion=VK_API_VERSION_1_2;
        VkInstanceCreateInfo ci{};
        ci.sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO;
        ci.pApplicationInfo=&app;
        ci.enabledExtensionCount=hwnd?2u:0u;
        ci.ppEnabledExtensionNames=ie;
        make(instance,[&](auto out){return vkCreateInstance(&ci,nullptr,out);});
    }
    void systemDevice(const HvConfig& c,uint32_t& timestampBits,float& timestampPeriod) {
        uint32_t count=0;
        ok(vkEnumeratePhysicalDevices(instance,&count,nullptr));
        if (!count) fail(NoLuid);
        std::vector<VkPhysicalDevice> devices(count);
        ok(vkEnumeratePhysicalDevices(instance,&count,devices.data()));
        for (uint32_t i=0;i<count;++i) {
            VkPhysicalDeviceIDProperties id{};
            id.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ID_PROPERTIES;
            VkPhysicalDeviceProperties2 p{};
            p.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2;
            p.pNext=&id;
            vkGetPhysicalDeviceProperties2(devices[i],&p);
            static_assert(sizeof(id.deviceLUID)==sizeof(c.luid));
            if (!id.deviceLUIDValid || id.deviceNodeMask!=1 ||
                std::memcmp(id.deviceLUID,&c.luid,sizeof(c.luid)) ||
                p.properties.apiVersion<VK_API_VERSION_1_2) continue;
            gpu=devices[i];
            timestampPeriod=p.properties.limits.timestampPeriod;
            if (c.width>p.properties.limits.maxImageDimension2D ||
                c.height>p.properties.limits.maxImageDimension2D) fail(BadExtent);
            break;
        }
        if (!gpu) fail(NoLuid);
        vkGetPhysicalDeviceMemoryProperties(gpu,&heaps);
        vkGetPhysicalDeviceQueueFamilyProperties(gpu,&count,nullptr);
        std::vector<VkQueueFamilyProperties> families(count);
        vkGetPhysicalDeviceQueueFamilyProperties(gpu,&count,families.data());
        for (family=0;family<count;++family) {
            if (!families[family].queueCount || !(families[family].queueFlags&VK_QUEUE_GRAPHICS_BIT)) continue;
            VkBool32 supported=VK_TRUE;
            if (hwnd) ok(vkGetPhysicalDeviceSurfaceSupportKHR(gpu,family,surface,&supported));
            if (supported) break;
        }
        if (family==count) fail(NoGraphicsPresent);
        VkPhysicalDeviceTimelineSemaphoreFeatures timeline{};
        timeline.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_FEATURES;
        VkPhysicalDeviceFeatures2 features{};
        features.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2;
        features.pNext=&timeline;
        vkGetPhysicalDeviceFeatures2(gpu,&features);
        if (!timeline.timelineSemaphore) fail(NoTimeline);
        const float priority=0.5f;
        VkDeviceQueueCreateInfo q{};
        q.sType=VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO;
        q.queueFamilyIndex=family;
        q.queueCount=1;
        q.pQueuePriorities=&priority;
        const char* de[]={VK_KHR_EXTERNAL_MEMORY_WIN32_EXTENSION_NAME,
                          VK_KHR_EXTERNAL_SEMAPHORE_WIN32_EXTENSION_NAME,
                          VK_KHR_SWAPCHAIN_EXTENSION_NAME};
        VkDeviceCreateInfo dc{};
        dc.sType=VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO;
        dc.pNext=&timeline;
        dc.queueCreateInfoCount=1;
        dc.pQueueCreateInfos=&q;
        dc.enabledExtensionCount=hwnd?3u:2u;
        dc.ppEnabledExtensionNames=de;
        make(dev,[&](auto out){return vkCreateDevice(gpu,&dc,nullptr,out);});
        vkGetDeviceQueue(dev,family,0,&queue);
        timestampBits=families[family].timestampValidBits;
    }
    void initializeSurface(const HvConfig& c,uint32_t timestampBits,float timestampPeriod) {
        if (!shared.init(gpu,dev,c)) fail(shared.status ? shared.status : int(ImportFailed));
        if (!imageMode && shared.size<uint64_t(c.pitch)*c.height) fail(BadConfig);
        for (uint32_t i=0;i<3;++i)
            if (imageMode ? !shared.images[i] : !shared.buffers[i]) fail(MissingSharedResource);
        VkCommandPoolCreateInfo pc{};
        pc.sType=VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO;
        pc.queueFamilyIndex=family;
        pc.flags=VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT;
        make(pool,[&](auto out){return vkCreateCommandPool(dev,&pc,nullptr,out);});
        for (auto& s:slots) {
            VkCommandBufferAllocateInfo ac{};
            ac.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO;
            ac.commandPool=pool;
            ac.level=VK_COMMAND_BUFFER_LEVEL_PRIMARY;
            ac.commandBufferCount=1;
            ok(vkAllocateCommandBuffers(dev,&ac,&s.cmd));
            VkFenceCreateInfo fc{};
            fc.sType=VK_STRUCTURE_TYPE_FENCE_CREATE_INFO;
            fc.flags=VK_FENCE_CREATE_SIGNALED_BIT;
            make(s.completed,[&](auto out){return vkCreateFence(dev,&fc,nullptr,out);});
            if (hwnd) {
                semaphore(s.available);
                if (!sl.held) {
                    fc.flags=0;
                    make(s.acquired,[&](auto out){return vkCreateFence(dev,&fc,nullptr,out);});
                }
            }
        }
        // No WSI swapchain is bound yet. A rejected import or initial layout
        // cannot leave an active swapchain blocking the producer's buffer retry.
        if (imageMode) initializeImages();
        if (hwnd) configure(); else selftest();
        timing.init(dev,timestampBits,timestampPeriod);
    }

    void initializeImages() {
        // Newly allocated targets only. The producer has not yet rendered.
        // Establish GENERAL/EXTERNAL before returning to D3D12 for its first
        // COMMON -> RENDER_TARGET transition. Never discard a rendered frame.
        auto& s=slots[0];
        VkCommandBufferBeginInfo begin{};
        begin.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO;
        begin.flags=VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
        ok(vkBeginCommandBuffer(s.cmd,&begin));
        VkImageMemoryBarrier barriers[3]{};
        for (uint32_t i=0;i<3;++i) {
            auto& m=barriers[i];
            m.sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER;
            m.srcQueueFamilyIndex=VK_QUEUE_FAMILY_EXTERNAL;
            m.dstQueueFamilyIndex=family;
            m.oldLayout=VK_IMAGE_LAYOUT_UNDEFINED;
            m.newLayout=VK_IMAGE_LAYOUT_GENERAL;
            m.image=shared.images[i];
            m.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1};
        }
        vkCmdPipelineBarrier(s.cmd,VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,VK_PIPELINE_STAGE_ALL_COMMANDS_BIT,
            0,0,nullptr,0,nullptr,3,barriers);
        for (auto& m:barriers) {
            m.srcQueueFamilyIndex=family;
            m.dstQueueFamilyIndex=VK_QUEUE_FAMILY_EXTERNAL;
            m.oldLayout=VK_IMAGE_LAYOUT_GENERAL;
            m.srcAccessMask=VK_ACCESS_MEMORY_WRITE_BIT;
        }
        vkCmdPipelineBarrier(s.cmd,VK_PIPELINE_STAGE_ALL_COMMANDS_BIT,VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,
            0,0,nullptr,0,nullptr,3,barriers);
        ok(vkEndCommandBuffer(s.cmd));
        VkSubmitInfo submit{};
        submit.sType=VK_STRUCTURE_TYPE_SUBMIT_INFO;
        submit.commandBufferCount=1;
        submit.pCommandBuffers=&s.cmd;
        ok(vkResetFences(dev,1,&s.completed));
        ok(vkQueueSubmit(queue,1,&submit,s.completed));
        used=true;
        const auto result=vkWaitForFences(dev,1,&s.completed,VK_TRUE,timeoutNs);
        if (result==VK_TIMEOUT) fail(ImageInitTimeout);
        ok(result);
        used=false; // only submission so far, no presentation waits to retire
    }

    static bool equal(VkExtent2D a,VkExtent2D b) {
        return a.width==b.width && a.height==b.height;
    }
    VkExtent2D clientSize() const {
        RECT r{};
        if (!GetClientRect(hwnd,&r)) fail(BadWindow);
        if (r.right<=0 || r.bottom<=0 || IsIconic(hwnd)) fail(BadExtent);
        return {uint32_t(r.right),uint32_t(r.bottom)};
    }
    void path(VkFormat out,VkExtent2D size) {
        extent=size;
        if (!extent.width || !extent.height || extent.width>INT32_MAX || extent.height>INT32_MAX)
            fail(BadExtent);
        blit=out!=format || !equal(extent,source);
        VkFormatProperties dst{},src{};
        vkGetPhysicalDeviceFormatProperties(gpu,out,&dst);
        if (!(dst.optimalTilingFeatures&VK_FORMAT_FEATURE_TRANSFER_DST_BIT)) fail(NoTransfer);
        if (!hwnd && !(dst.optimalTilingFeatures&VK_FORMAT_FEATURE_TRANSFER_SRC_BIT)) fail(NoTransfer);
        if (imageMode || blit) {
            vkGetPhysicalDeviceFormatProperties(gpu,format,&src);
            if (!(src.optimalTilingFeatures&VK_FORMAT_FEATURE_TRANSFER_SRC_BIT)) fail(NoTransfer);
        }
        if (!blit) return;
        VkFormatFeatureFlags needed=VK_FORMAT_FEATURE_BLIT_SRC_BIT;
        if (!imageMode || !hwnd) needed|=VK_FORMAT_FEATURE_TRANSFER_DST_BIT;
        if (!equal(extent,source)) needed|=VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT;
        if ((src.optimalTilingFeatures&needed)!=needed ||
            !(dst.optimalTilingFeatures&VK_FORMAT_FEATURE_BLIT_DST_BIT)) fail(NoBlit);
        if (!imageMode) texture(intermediate,format);
    }
    void configure() {
        if (sl.held) slReady.store(false);
        if (!quiet(2000)) fail(IdleTimeout);
        if (lost) fail(VK_ERROR_DEVICE_LOST);
        client=clientSize();
        VkSurfaceCapabilitiesKHR caps{};
        ok(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(gpu,surface,&caps));
        if (!(caps.supportedUsageFlags&VK_IMAGE_USAGE_TRANSFER_DST_BIT)) fail(NoTransfer);
        if (!(caps.supportedCompositeAlpha&VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR)) fail(NoOpaque);
        if (!(caps.supportedTransforms&VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR)) fail(NoIdentityTransform);
        auto size=caps.currentExtent;
        if (size.width==UINT32_MAX) size=client;
        if (size.width<caps.minImageExtent.width || size.width>caps.maxImageExtent.width ||
            size.height<caps.minImageExtent.height || size.height>caps.maxImageExtent.height)
            fail(BadExtent);
        uint32_t n=0;
        ok(vkGetPhysicalDeviceSurfaceFormatsKHR(gpu,surface,&n,nullptr));
        if (!n) fail(NoSurfaceFormat);
        std::vector<VkSurfaceFormatKHR> formats(n);
        ok(vkGetPhysicalDeviceSurfaceFormatsKHR(gpu,surface,&n,formats.data()));
        auto supports=[&](VkFormat wanted) {
            for (uint32_t i=0;i<n;++i) {
                const auto& f=formats[i];
                if (f.colorSpace==VK_COLOR_SPACE_SRGB_NONLINEAR_KHR &&
                    (f.format==wanted || (n==1 && f.format==VK_FORMAT_UNDEFINED))) return true;
            }
            return false;
        };
        // UNORM data already contains SDR display values. Never decode sRGB
        // implicitly, truncate 10 bits, or swap channels by raw byte copy.
        VkFormat out=format;
        if (!supports(out)) {
            if (format==VK_FORMAT_A2B10G10R10_UNORM_PACK32) fail(NoSurfaceFormat);
            out=format==VK_FORMAT_R8G8B8A8_UNORM ? VK_FORMAT_B8G8R8A8_UNORM : VK_FORMAT_R8G8B8A8_UNORM;
            if (!supports(out)) fail(NoSurfaceFormat);
        }
        path(out,size);
        VkPresentModeKHR mode=VK_PRESENT_MODE_FIFO_KHR;
        if (!vsync) {
            uint32_t count=0;
            ok(vkGetPhysicalDeviceSurfacePresentModesKHR(gpu,surface,&count,nullptr));
            std::vector<VkPresentModeKHR> modes(count);
            if (count) ok(vkGetPhysicalDeviceSurfacePresentModesKHR(gpu,surface,&count,modes.data()));
            for (uint32_t i=0;i<count;++i) {
                if ((sl.held || tear) && modes[i]==VK_PRESENT_MODE_IMMEDIATE_KHR) { mode=modes[i]; break; }
                if (modes[i]==VK_PRESENT_MODE_MAILBOX_KHR) mode=modes[i];
            }
        }
        // SL 2.14.16 supports FG with VSync only on D3D12. Fail explicitly
        // instead of accepting an implicit FIFO fallback from the driver.
        if (sl.held && mode!=VK_PRESENT_MODE_IMMEDIATE_KHR) fail(SlImmediate);
        VkSwapchainCreateInfoKHR ci{};
        ci.sType=VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR;
        ci.surface=surface;
        ci.minImageCount=std::max(3u,caps.minImageCount);
        if (caps.maxImageCount) ci.minImageCount=std::min(ci.minImageCount,caps.maxImageCount);
        ci.imageFormat=out;
        ci.imageColorSpace=VK_COLOR_SPACE_SRGB_NONLINEAR_KHR;
        ci.imageExtent=extent;
        ci.imageArrayLayers=1;
        ci.imageUsage=VK_IMAGE_USAGE_TRANSFER_DST_BIT;
        if (sl.held) {
            ci.imageUsage|=VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT|VK_IMAGE_USAGE_TRANSFER_SRC_BIT;
            if ((caps.supportedUsageFlags&ci.imageUsage)!=ci.imageUsage) fail(SlSwapUsage);
            if (caps.supportedUsageFlags&VK_IMAGE_USAGE_SAMPLED_BIT)
                ci.imageUsage|=VK_IMAGE_USAGE_SAMPLED_BIT;
        }
        ci.imageSharingMode=VK_SHARING_MODE_EXCLUSIVE;
        ci.preTransform=VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR;
        ci.compositeAlpha=VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR;
        ci.presentMode=mode;
        presentation=int(mode);
        ci.clipped=VK_TRUE;
        ci.oldSwapchain=swap;
        VkSwapchainKHR next{};
        ok(vkCreateSwapchainKHR(dev,&ci,nullptr,&next));
        destroyFrames();
        swap=next;
        n=0;
        ok(vkGetSwapchainImagesKHR(dev,swap,&n,nullptr));
        if (!n) fail(NoImages);
        std::vector<VkImage> images(n);
        ok(vkGetSwapchainImagesKHR(dev,swap,&n,images.data()));
        if (!n) fail(NoImages);
        frames.resize(n);
        for (uint32_t i=0;i<n;++i) {
            frames[i].image=images[i];
            semaphore(frames[i].visible);
        }
        dirty=false;
        if (sl.held) slReady.store(true);
    }
    // Only the explicit null-HWND test imports a synthetic per-frame pattern.
    // Verify both endpoints before and after the RGBA -> BGRA swizzle.
    // In image mode also exercise the exact-format copy. No HWND readback.
    void selftest() {
        const VkFormat out=format==VK_FORMAT_B8G8R8A8_UNORM?VK_FORMAT_R8G8B8A8_UNORM:
            format==VK_FORMAT_R8G8B8A8_UNORM?VK_FORMAT_B8G8R8A8_UNORM:format;
        path(out,source);
        texture(testTarget,out);
        if (imageMode) texture(testCopy,format);
        VkBufferCreateInfo bc{};
        bc.sType=VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO;
        bc.size=16;
        bc.usage=VK_BUFFER_USAGE_TRANSFER_DST_BIT;
        make(probe,[&](auto out){return vkCreateBuffer(dev,&bc,nullptr,out);});
        VkMemoryRequirements req{};
        vkGetBufferMemoryRequirements(dev,probe,&req);
        VkMemoryAllocateInfo ai{};
        ai.sType=VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
        ai.memoryTypeIndex=type(req.memoryTypeBits,VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT);
        ai.allocationSize=req.size;
        coherent=(heaps.memoryTypes[ai.memoryTypeIndex].propertyFlags&VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)!=0;
        make(probeMem,[&](auto out){return vkAllocateMemory(dev,&ai,nullptr,out);});
        ok(vkBindBufferMemory(dev,probe,probeMem,0));
        make(mapped,[&](auto out){return vkMapMemory(dev,probeMem,0,VK_WHOLE_SIZE,0,out);});
    }
    void verify(const Slot& s,uint64_t serial) const {
        const auto r=vkWaitForFences(dev,1,&s.completed,VK_TRUE,timeoutNs);
        if (r==VK_TIMEOUT) fail(ProbeTimeout);
        ok(r);
        if (!coherent) {
            VkMappedMemoryRange range{};
            range.sType=VK_STRUCTURE_TYPE_MAPPED_MEMORY_RANGE;
            range.memory=probeMem;
            range.size=VK_WHOLE_SIZE;
            ok(vkInvalidateMappedMemoryRanges(dev,1,&range));
        }
        const auto channel=uint8_t((serial*13u)%251u);
        const uint8_t rgba[]={channel,255,7,255};
        const uint8_t bgra[]={7,255,channel,255};
        auto p=static_cast<const uint8_t*>(mapped);
        if(format==VK_FORMAT_A2B10G10R10_UNORM_PACK32){
            // Exact integer conversion from the D3D12 clear pattern to 10:10:10:2.
            const uint32_t expected=(uint32_t(channel)*4u) |
                (1023u<<10) | (28u<<20) | (3u<<30);
            for(unsigned k=0;k<4;k++)
                if(std::memcmp(p+4*k,&expected,4)){
#ifdef HV_TEST_INTEROP
                    uint32_t actual{};std::memcpy(&actual,p+4*k,4);
                    std::printf("synthetic 10-bit serial=%llu endpoint=%u expected=%08x actual=%08x\n",(unsigned long long)serial,k,expected,actual);
#endif
                    fail(k<2?ProbeSource:ProbeSwizzle);
                }
        }else{
            const bool redFirst=format==VK_FORMAT_R8G8B8A8_UNORM;
            auto in=redFirst?rgba:bgra;
            auto out=redFirst?bgra:rgba;
            if (std::memcmp(p,in,4) || std::memcmp(p+4,in,4)) fail(ProbeSource);
            if (std::memcmp(p+8,out,4) || std::memcmp(p+12,out,4)) fail(ProbeSwizzle);
        }
    }
    static void layout(VkCommandBuffer cmd,VkImage image,VkImageLayout oldLayout,
                       VkImageLayout next,VkAccessFlags from,VkAccessFlags to) {
        VkImageMemoryBarrier m{};
        m.sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER;
        m.srcQueueFamilyIndex=m.dstQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED;
        m.image=image;
        m.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1};
        m.oldLayout=oldLayout;
        m.newLayout=next;
        m.srcAccessMask=from;
        m.dstAccessMask=to;
        // TRANSFER -> TRANSFER also orders the last read of the scratch image
        // on this queue before the next submission overwrites it.
        vkCmdPipelineBarrier(cmd,VK_PIPELINE_STAGE_TRANSFER_BIT,
            next==VK_IMAGE_LAYOUT_PRESENT_SRC_KHR ? VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT :
                VK_PIPELINE_STAGE_TRANSFER_BIT,0,0,nullptr,0,nullptr,1,&m);
    }
    void ownership(VkCommandBuffer cmd,VkBuffer b,bool acquire) const {
        VkBufferMemoryBarrier m{};
        m.sType=VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER;
        m.buffer=b;
        m.size=VK_WHOLE_SIZE;
        m.srcQueueFamilyIndex=acquire ? VK_QUEUE_FAMILY_EXTERNAL : family;
        m.dstQueueFamilyIndex=acquire ? family : VK_QUEUE_FAMILY_EXTERNAL;
        if (acquire) m.dstAccessMask=VK_ACCESS_TRANSFER_READ_BIT;
        else m.srcAccessMask=VK_ACCESS_TRANSFER_READ_BIT;
        vkCmdPipelineBarrier(cmd,acquire?VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT:VK_PIPELINE_STAGE_TRANSFER_BIT,
            acquire?VK_PIPELINE_STAGE_TRANSFER_BIT:VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,0,
            0,nullptr,1,&m,0,nullptr);
    }
    void imageOwnership(VkCommandBuffer cmd,VkImage src,bool acquire) const {
        VkImageMemoryBarrier m{};
        m.sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER;
        m.image=src;
        m.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1};
        m.srcQueueFamilyIndex=acquire ? VK_QUEUE_FAMILY_EXTERNAL : family;
        m.dstQueueFamilyIndex=acquire ? family : VK_QUEUE_FAMILY_EXTERNAL;
        m.oldLayout=acquire ? VK_IMAGE_LAYOUT_GENERAL : VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
        m.newLayout=acquire ? VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL : VK_IMAGE_LAYOUT_GENERAL;
        if (acquire) m.dstAccessMask=VK_ACCESS_TRANSFER_READ_BIT;
        else m.srcAccessMask=VK_ACCESS_TRANSFER_READ_BIT;
        vkCmdPipelineBarrier(cmd,acquire?VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT:VK_PIPELINE_STAGE_TRANSFER_BIT,
            acquire?VK_PIPELINE_STAGE_TRANSFER_BIT:VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,
            0,0,nullptr,0,nullptr,1,&m);
    }
    void copyExact(VkCommandBuffer cmd,VkImage src,VkImage target) const {
        VkImageCopy region{};
        region.srcSubresource=region.dstSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1};
        region.extent={source.width,source.height,1};
        vkCmdCopyImage(cmd,src,VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
            target,VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,1,&region);
    }
    void readEndpoints(VkCommandBuffer cmd,VkImage src,VkDeviceSize base) const {
        VkBufferImageCopy pixels[2]{};
        for (uint32_t i=0;i<2;++i) {
            pixels[i].bufferOffset=base+4*i;
            pixels[i].imageSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1};
            pixels[i].imageExtent={1,1,1};
        }
        pixels[1].imageOffset={int32_t(source.width-1),int32_t(source.height-1),0};
        vkCmdCopyImageToBuffer(cmd,src,VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,probe,2,pixels);
    }
    void record(VkCommandBuffer cmd,uint32_t index,VkImage target) {
        ok(vkResetCommandBuffer(cmd,0));
        VkCommandBufferBeginInfo begin{};
        begin.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO;
        begin.flags=VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
        ok(vkBeginCommandBuffer(cmd,&begin));
        if (timing.active) {
            timing.reset(cmd,timing.pool,2u*index,2);
            timing.write(cmd,VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,timing.pool,2u*index);
        }
        constexpr auto dst=VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
        constexpr auto read=VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
        constexpr auto written=VK_ACCESS_TRANSFER_WRITE_BIT;
        constexpr auto reading=VK_ACCESS_TRANSFER_READ_BIT;
        const VkImage input=imageMode ? shared.images[index] : intermediate.image;
        if (imageMode) {
            imageOwnership(cmd,input,true);
            if (!hwnd) {
                layout(cmd,testCopy.image,VK_IMAGE_LAYOUT_UNDEFINED,dst,0,written);
                copyExact(cmd,input,testCopy.image);
                layout(cmd,testCopy.image,dst,read,written,reading);
                readEndpoints(cmd,testCopy.image,0);
            }
        } else {
            const auto buffer=shared.buffers[index];
            ownership(cmd,buffer,true);
            const auto initial=blit ? input : target;
            layout(cmd,initial,VK_IMAGE_LAYOUT_UNDEFINED,dst,0,written);
            VkBufferImageCopy copy{};
            copy.bufferRowLength=rowLength;
            copy.imageSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1};
            copy.imageExtent={source.width,source.height,1};
            vkCmdCopyBufferToImage(cmd,buffer,initial,dst,1,&copy);
            if (!hwnd) {
                const VkDeviceSize tail=(VkDeviceSize(source.height-1)*rowLength+source.width-1)*4;
                const VkBufferCopy endpoints[]={{0,0,4},{tail,4,4}};
                vkCmdCopyBuffer(cmd,buffer,probe,2,endpoints);
            }
            ownership(cmd,buffer,false);
            if (blit) layout(cmd,input,dst,read,written,reading);
        }
        if (imageMode || blit) layout(cmd,target,VK_IMAGE_LAYOUT_UNDEFINED,dst,0,written);
        if (blit) {
            VkImageBlit region{};
            region.srcSubresource=region.dstSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1};
            region.srcOffsets[1]={int32_t(source.width),int32_t(source.height),1};
            region.dstOffsets[1]={int32_t(extent.width),int32_t(extent.height),1};
            vkCmdBlitImage(cmd,input,read,target,dst,1,&region,
                equal(extent,source)?VK_FILTER_NEAREST:VK_FILTER_LINEAR);
        } else if (imageMode) {
            copyExact(cmd,input,target);
        }
        if (imageMode) imageOwnership(cmd,input,false);
        if (hwnd) {
            layout(cmd,target,dst,VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,written,0);
        } else {
            layout(cmd,target,dst,read,written,reading);
            readEndpoints(cmd,target,8);
            VkMemoryBarrier m{};
            m.sType=VK_STRUCTURE_TYPE_MEMORY_BARRIER;
            m.srcAccessMask=written;
            m.dstAccessMask=VK_ACCESS_HOST_READ_BIT;
            vkCmdPipelineBarrier(cmd,VK_PIPELINE_STAGE_TRANSFER_BIT,VK_PIPELINE_STAGE_HOST_BIT,
                0,1,&m,0,nullptr,0,nullptr);
        }
        if (hwnd && imageMode) tags23.record(cmd,index,family,extent);
        // Headless results also cover synthetic validation transfers. They
        // must not be pooled with WSI transfer durations.
        if (timing.active)
            timing.write(cmd,VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,timing.pool,2u*index+1u);
        ok(vkEndCommandBuffer(cmd));
    }
    uint32_t acquire(Slot& s) {
        if (dirty || !equal(client,clientSize())) configure();
        if (s.acquiredOnce) {
            const auto prior=vkWaitForFences(dev,1,&s.acquired,VK_TRUE,timeoutNs);
            if (prior==VK_TIMEOUT) fail(AcquireTimeout);
            ok(prior);
            ok(vkResetFences(dev,1,&s.acquired));
            s.acquiredOnce=false;
        }
        uint32_t image=0;
        for (unsigned attempt=0;attempt<2;++attempt) {
            // SL owns the asynchronous acquire. Its binary semaphore is
            // consumed in the same submission that copies the rendered
            // frame, independently of the D3D12 ready/done timeline pair.
            // A failed recording after acquisition still needs WSI drain.
            if (sl.held) used=true;
            const auto r=vkAcquireNextImageKHR(dev,swap,timeoutNs,s.available,s.acquired,&image);
            if (r==VK_ERROR_OUT_OF_DATE_KHR && !attempt) { configure(); continue; }
            if (r==VK_TIMEOUT || r==VK_NOT_READY) fail(AcquireTimeout);
            if (r==VK_SUBOPTIMAL_KHR) dirty=true;
            else ok(r);
            s.acquiredOnce=!sl.held;
            unconsumed=s.acquired;
            if (image>=frames.size()) fail(BadIndex);
            return image;
        }
        fail(VK_ERROR_OUT_OF_DATE_KHR);
    }
    void show(uint32_t index,uint64_t value) {
        if (index>=3) fail(BadSlot);
        if (!value || value<=last || value==UINT64_MAX) fail(BadValue);
        Slot& s=slots[index];
        const auto start27=timing.bench?TransferTimings::clock27():0;
        const auto complete=vkWaitForFences(dev,1,&s.completed,VK_TRUE,timeoutNs);
        if (complete==VK_TIMEOUT) fail(SlotTimeout);
        ok(complete);
        const auto slot27=timing.bench?TransferTimings::clock27():0;
        if (timing.active) timing.collect(dev,index);
        const uint32_t image=hwnd?acquire(s):0;
        auto& row=timing.pairs[index].row;
        if (timing.bench) {
            row={};row.serial=value;row.slot=index;row.waitSlot=start27;
            row.slotReady=slot27;row.acquired=TransferTimings::clock27();row.blit=blit;
        }
        record(s.cmd,index,hwnd?frames[image].image:testTarget.image);

        const VkSemaphore waits[]={shared.ready,s.available};
        const VkSemaphore signals[]={shared.done,hwnd?frames[image].visible:VK_NULL_HANDLE};
        constexpr VkPipelineStageFlags stages[]={VK_PIPELINE_STAGE_ALL_COMMANDS_BIT,
                                                 VK_PIPELINE_STAGE_ALL_COMMANDS_BIT};
        const uint32_t count=hwnd?2u:1u;
        // Binary WSI semaphores occupy an entry with an ignored value of zero.
        const uint64_t values[]={value,0};
        VkTimelineSemaphoreSubmitInfo timeline{};
        timeline.sType=VK_STRUCTURE_TYPE_TIMELINE_SEMAPHORE_SUBMIT_INFO;
        timeline.waitSemaphoreValueCount=timeline.signalSemaphoreValueCount=count;
        timeline.pWaitSemaphoreValues=timeline.pSignalSemaphoreValues=values;
        VkSubmitInfo submit{};
        submit.sType=VK_STRUCTURE_TYPE_SUBMIT_INFO;
        submit.pNext=&timeline;
        submit.waitSemaphoreCount=submit.signalSemaphoreCount=count;
        submit.pWaitSemaphores=waits;
        submit.pWaitDstStageMask=stages;
        submit.commandBufferCount=1;
        submit.pCommandBuffers=&s.cmd;
        submit.pSignalSemaphores=signals;
        ok(vkResetFences(dev,1,&s.completed));
        if (timing.active) timing.pairs[index].submittedMs=GetTickCount64();
        if (timing.bench) row.submit=TransferTimings::clock27();
        ok(vkQueueSubmit(queue,1,&submit,s.completed));
        if (timing.bench) row.submitted=TransferTimings::clock27();
        if (timing.active) timing.pairs[index].pending=true;
        used=true;
        last=value;
        unconsumed=VK_NULL_HANDLE;
        if (!hwnd) {
            verify(s,value);
            return;
        }
        VkPresentInfoKHR info{};
        info.sType=VK_STRUCTURE_TYPE_PRESENT_INFO_KHR;
        info.waitSemaphoreCount=1;
        info.pWaitSemaphores=&frames[image].visible;
        info.swapchainCount=1;
        info.pSwapchains=&swap;
        info.pImageIndices=&image;
        if (timing.bench) row.present=TransferTimings::clock27();
        const auto rc=vkQueuePresentKHR(queue,&info);
        if (timing.bench) {
            row.presentedEnd=TransferTimings::clock27();
            row.rc=static_cast<uint64_t>(static_cast<int64_t>(rc));
        }
        // Present waits remain enqueued on OUT_OF_DATE. Rebuild before
        // acquiring again, without resubmitting this slot or counting a frame.
        if (rc==VK_ERROR_OUT_OF_DATE_KHR) {dirty=true;discarded=true;return;}
        if (rc==VK_SUBOPTIMAL_KHR) dirty=true;
        else ok(rc); // Never signal the same done value twice after a failed present.
    }
};

// Keep in-flight handles alive even if the driver stalls. A timeout is not
// a cancellation. A permanently stalled device is retained until process exit.
DWORD WINAPI finishLater(void* arg) noexcept {
    auto* p=static_cast<Present*>(arg);
    if (p->quiet(30000)) delete p;
    return 0;
}
} // namespace

extern "C" int hv_sl_boot(void* module,uint64_t luid,void** physical) noexcept {
    return slBoot(static_cast<HMODULE>(module),luid,physical);
}
extern "C" void hv_sl_abandon() noexcept {
    // Called by Rust after a rejected setup and before slShutdown. Never
    // switch dispatch tables under a live presenter or a pending retirement.
    auto phase=HvSlPhase::Staged;
    slPhase.compare_exchange_strong(phase,HvSlPhase::Ordinary);
}
extern "C" int hv_sl_wsi_ready() noexcept {
    // Routing capability only. Actual generated frames come from the SL
    // presentation counter collected on the presenting thread by Rust.
    return slReady.load()?1:0;
}

extern "C" void* hv_vk_create(const HvConfig* cfg,int* status) noexcept {
    if (!status) return nullptr;
    *status=BadConfig;
    if (!cfg) return nullptr;
#ifdef VK_NO_PROTOTYPES
    if (!hv_bind()) { *status=BindFailed; return nullptr; }
#endif
    Present* p=nullptr;
    try {
        p=new Present();
        p->init(*cfg);
        *status=0;
        return p;
    } catch (const Failure& error) {
        *status=error.status;
    } catch (...) {
        *status=HostException;
    }
    // The first transition may still be executing when its finite wait fails.
    // Do not free its command pool or imported resources until retired.
    if (p && *status==VK_ERROR_DEVICE_LOST) p->lost=true;
    if (p && p->used) {
        if (const int retired=hv_vk_drop(p)) *status=retired;
    } else delete p;
    return nullptr;
}
extern "C" int hv_vk_show(void* ctx,uint32_t slot,uint64_t value) noexcept {
    auto* p=static_cast<Present*>(ctx);
    if (!p) return BadConfig;
    if (p->failed) return p->failed;
    try {
        p->discarded=false;
        p->show(slot,value);
        return p->discarded?401:0;
    } catch (const Failure& error) {
        p->failed=error.status;
        if (error.status==VK_ERROR_DEVICE_LOST) p->lost=true;
    } catch (...) {
        p->failed=HostException;
    }
    if (p->sl.held) slReady.store(false);
    return p->failed;
}
extern "C" int hv_vk_mode(void* ctx) noexcept {
    return ctx?static_cast<Present*>(ctx)->presentation:-1;
}
// Same serialized owner as show/drop. This is a CPU snapshot only. The last
// submitted pair of each slot remains outstanding until that slot is reused.
extern "C" int hv_vk_timing(void* ctx,uint64_t* samples,uint64_t* total_ns,uint64_t* peak_ns) noexcept {
    const auto* p=static_cast<const Present*>(ctx);
    const bool active=p && p->timing.active;
    if (samples) *samples=active?p->timing.samples:0;
    if (total_ns) *total_ns=active?p->timing.totalNs:0;
    if (peak_ns) *peak_ns=active?p->timing.peakNs:0;
    return active?1:0;
}
// Supply the current identity only AFTER a successful submit. Copy out
// the older slot's resolved result, whose serial is not the current serial.
extern "C" int hv_vk_c27(void* ctx,uint64_t serial,uint64_t* out,size_t len) noexcept {
    if (!ctx || !out || len!=28) return 0;
    auto& t=static_cast<Present*>(ctx)->timing;
    if (!t.bench) return 0;
    if (serial) {
        auto& row=t.pairs[(serial-1)%3].row;
        if (row.serial!=serial) return 0;
        row.presented=out[1];row.frame=out[2];row.backBegin=out[17];row.backEnd=out[18];
        row.packed=out[19];row.readySignal=out[20];
    }
    std::memcpy(out,&t.resolved,sizeof(t.resolved));
    t.resolved={};
    out[21]=t.bitsValid;out[22]=t.periodPs;out[23]=t.frequency;out[24]=t.reason;
    out[25]=t.samples;out[26]=t.rejected;
    out[27]=uint64_t(t.pairs[0].pending)+uint64_t(t.pairs[1].pending)+uint64_t(t.pairs[2].pending);
    return 1;
}
extern "C" int hv_vk_drop(void* ctx) noexcept {
    auto* p=static_cast<Present*>(ctx);
    if (!p) return 0;
    if (p->sl.held) slReady.store(false);
    if (p->quiet(2000)) {delete p;return 0;}
    return QueueUserWorkItem(finishLater,p,WT_EXECUTELONGFUNCTION)?340:341;
}

extern "C" int hv_vk_inputs23(void* ctx,const HvInputs23* in) noexcept {
    auto* p=static_cast<Present*>(ctx);
    if (!p || !in || in->slot>=3 || !p->hwnd || !p->imageMode ||
        p->lost || p->failed || !p->dev || !p->gpu) return 551;
    return p->tags23.stage(p->gpu,p->dev,p->slots[in->slot].completed,*in);
}
