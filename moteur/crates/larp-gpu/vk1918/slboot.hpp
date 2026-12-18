#pragma once
// Private implementation of vkpresent.cpp. The engine already verified the
// 2.14.16 module, requested Vulkan + DLSS-G/Reflex/PCL and called slInit.
// Never look up or load another copy of sl.interposer.dll.
enum HvSlError : int {
    SlBadArgument=431, SlBusy=432, SlMissingProxy=433, SlVersion=434,
    SlDevice=435, SlMissingWsi=436, SlRequiresImage=437, SlImmediate=438,
    SlSwapUsage=439, SlModule=440
};

struct HvSlContext {
    HMODULE module{};
    uint64_t luid{};
    HvSlHooks hooks{};
    VkInstance instance{};
    VkPhysicalDevice gpu{};
    VkDevice dev{};
    VkQueue queue{};
    uint32_t family{},timestampBits{},maxDimension{};
    float timestampPeriod{};

    void init(HMODULE mod,uint64_t requested) {
        if (!hv_bind()) fail(BindFailed);
        auto version=reinterpret_cast<PFN_vkEnumerateInstanceVersion>(
            vkGetInstanceProcAddr(nullptr,"vkEnumerateInstanceVersion"));
        // SL 2.14.16 raises the application's requested API to 1.3. Our
        // Win32 headers expose the 1.2 subset needed by the producer.
        constexpr uint32_t api13=VK_MAKE_API_VERSION(0,1,3,0);
        uint32_t api=0;
        if (!version || version(&api)!=VK_SUCCESS || api<api13) fail(SlVersion);
        hooks.instanceProc=reinterpret_cast<PFN_vkGetInstanceProcAddr>(GetProcAddress(mod,"vkGetInstanceProcAddr"));
        hooks.deviceProc=reinterpret_cast<PFN_vkGetDeviceProcAddr>(GetProcAddress(mod,"vkGetDeviceProcAddr"));
        if (!hooks.proxy(mod,hooks.instanceProc) || !hooks.proxy(mod,hooks.deviceProc)) fail(SlMissingProxy);
        auto create=reinterpret_cast<PFN_vkCreateInstance>(hooks.instanceProc(nullptr,"vkCreateInstance"));
        if (!hooks.proxy(mod,create)) fail(SlMissingProxy);

        // Keep the exact, authenticated module alive for the process. SL
        // retains the device too, so no presenter may independently tear
        // down the instance, the device or this dispatch table on resize.
        if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                reinterpret_cast<LPCWSTR>(hooks.instanceProc),&module) || module!=mod) fail(SlModule);
        luid=requested;
        const char* ie[]={VK_KHR_SURFACE_EXTENSION_NAME,VK_KHR_WIN32_SURFACE_EXTENSION_NAME};
        VkApplicationInfo app{};
        app.sType=VK_STRUCTURE_TYPE_APPLICATION_INFO;
        app.pApplicationName="HNH";
        app.apiVersion=api13;
        VkInstanceCreateInfo ci{};
        ci.sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO;
        ci.pApplicationInfo=&app;
        ci.enabledExtensionCount=2;
        ci.ppEnabledExtensionNames=ie;
        make(instance,[&](auto out){return create(&ci,nullptr,out);});

        // The interposer builds its physical-device -> instance table on
        // the second enumerate call. Bypassing that call can leave a null
        // instance at plugin startup, even when device creation succeeded.
        auto enumerate=reinterpret_cast<PFN_vkEnumeratePhysicalDevices>(
            hooks.instanceProc(instance,"vkEnumeratePhysicalDevices"));
        auto createDevice=reinterpret_cast<PFN_vkCreateDevice>(
            hooks.instanceProc(instance,"vkCreateDevice"));
        auto win32=reinterpret_cast<PFN_vkGetPhysicalDeviceWin32PresentationSupportKHR>(
            hooks.instanceProc(instance,"vkGetPhysicalDeviceWin32PresentationSupportKHR"));
        if (!hooks.proxy(mod,enumerate) || !hooks.proxy(mod,createDevice) || !win32)
            fail(SlMissingProxy);
        uint32_t count=0;
        ok(enumerate(instance,&count,nullptr));
        if (!count) fail(NoLuid);
        std::vector<VkPhysicalDevice> devices(count);
        ok(enumerate(instance,&count,devices.data()));
        for (uint32_t i=0;i<count;++i) {
            VkPhysicalDeviceIDProperties id{};
            id.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ID_PROPERTIES;
            VkPhysicalDeviceProperties2 p{};
            p.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2;
            p.pNext=&id;
            vkGetPhysicalDeviceProperties2(devices[i],&p);
            static_assert(sizeof(id.deviceLUID)==sizeof(luid));
            if (!id.deviceLUIDValid || id.deviceNodeMask!=1 ||
                std::memcmp(id.deviceLUID,&luid,sizeof(luid))) continue;
            if (p.properties.vendorID!=0x10de) fail(SlDevice);
            if (p.properties.apiVersion<api13) fail(SlVersion);
            gpu=devices[i];
            maxDimension=p.properties.limits.maxImageDimension2D;
            timestampPeriod=p.properties.limits.timestampPeriod;
            break;
        }
        if (!gpu) fail(NoLuid);
        vkGetPhysicalDeviceQueueFamilyProperties(gpu,&count,nullptr);
        if (!count) fail(NoGraphicsPresent);
        std::vector<VkQueueFamilyProperties> families(count);
        vkGetPhysicalDeviceQueueFamilyProperties(gpu,&count,families.data());
        constexpr VkQueueFlags required=VK_QUEUE_GRAPHICS_BIT|VK_QUEUE_COMPUTE_BIT;
        for (family=0;family<count;++family) {
            if (families[family].queueCount && (families[family].queueFlags&required)==required
                && win32(gpu,family)) break;
        }
        if (family==count) fail(NoGraphicsPresent);
        timestampBits=families[family].timestampValidBits;

        VkPhysicalDeviceVulkan12Features v12{};
        v12.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES;
        VkPhysicalDeviceFeatures2 features{};
        features.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2;
        features.pNext=&v12;
        vkGetPhysicalDeviceFeatures2(gpu,&features);
        if (!v12.timelineSemaphore) fail(NoTimeline);
        // Request only the feature needed by the HNH bridge. SL augments
        // this pNext chain and the queue/extension lists for loaded plugins.
        v12={};
        v12.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES;
        v12.timelineSemaphore=VK_TRUE;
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
        dc.pNext=&v12;
        dc.queueCreateInfoCount=1;
        dc.pQueueCreateInfos=&q;
        dc.enabledExtensionCount=3;
        dc.ppEnabledExtensionNames=de;
        make(dev,[&](auto out){return createDevice(gpu,&dc,nullptr,out);});
        vkGetDeviceQueue(dev,family,0,&queue);
        if (!queue) fail(SlDevice);
        if (!hooks.resolve(mod,instance,dev)) fail(SlMissingWsi);
    }
    void discardBeforeDevice() noexcept {
        // Once the device exists the plugins may reference it. Shutdown
        // belongs to Rust. Never destroy a device out from under a plugin.
        if (dev) return;
        if (instance) {
            auto destroy=reinterpret_cast<PFN_vkDestroyInstance>(hooks.instanceProc(instance,"vkDestroyInstance"));
            if (destroy) destroy(instance,nullptr);
            else vkDestroyInstance(instance,nullptr);
            instance=VK_NULL_HANDLE;
        }
        if (module) {FreeLibrary(module);module=nullptr;}
    }
};

// The only public lifecycle is Fresh -> Starting -> Staged -> Active.
// An ordinary presenter or a failed/abandoned startup seals Ordinary for
// this process. No global command pointer can change under a running call.
enum class HvSlPhase {Fresh,Starting,Staged,Active,Ordinary};
HvSlContext slContext;
std::atomic<HvSlPhase> slPhase{HvSlPhase::Fresh};
std::atomic<bool> slOwner{false},slReady{false},slLost{false};

int slBoot(HMODULE module,uint64_t luid,void** out) noexcept {
    if (!out) return SlBadArgument;
    *out=nullptr;
    if (!module) return SlBadArgument;
    auto expected=HvSlPhase::Fresh;
    if (!slPhase.compare_exchange_strong(expected,HvSlPhase::Starting)) {
        if ((expected==HvSlPhase::Staged || expected==HvSlPhase::Active)
            && slContext.module==module && slContext.luid==luid && !slLost.load()) {
            *out=slContext.gpu;
            return 0;
        }
        return SlBusy;
    }
    int error=HostException;
    try {
        slContext.init(module,luid);
        *out=slContext.gpu;
        slPhase.store(HvSlPhase::Staged);
        return 0;
    } catch (const Failure& f) {error=f.status;} catch (...) {}
    slContext.discardBeforeDevice();
    slPhase.store(HvSlPhase::Ordinary);
    return error;
}

struct HvSlLease {
    bool held{};
    HvSlLease()=default;
    HvSlLease(const HvSlLease&)=delete;
    HvSlLease& operator=(const HvSlLease&)=delete;
    ~HvSlLease() noexcept {
        if (held) {slReady.store(false);slOwner.store(false);}
    }
    bool claim(const HvConfig& c) {
        auto phase=HvSlPhase::Fresh;
        if (slPhase.compare_exchange_strong(phase,HvSlPhase::Ordinary)
            || phase==HvSlPhase::Ordinary) return false;
        if (phase==HvSlPhase::Starting) fail(SlBusy);
        if (!c.hwnd || !c.imageMode) fail(SlRequiresImage);
        if (c.vsync==1) fail(SlImmediate);
        if (slContext.luid!=c.luid) fail(NoLuid);
        if (slOwner.exchange(true)) fail(SlBusy);
        held=true;
        if (slLost.load()) fail(VK_ERROR_DEVICE_LOST);
        if (phase==HvSlPhase::Staged) {
            if (!slPhase.compare_exchange_strong(phase,HvSlPhase::Active)) fail(SlBusy);
            slContext.hooks.commit();
        }
        return true;
    }
};
