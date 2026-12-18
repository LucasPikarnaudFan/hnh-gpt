#pragma once
// Windows x64, generated from the Vulkan calls of the two consumers.
inline PFN_vkAcquireNextImageKHR vkAcquireNextImageKHR = nullptr;
inline PFN_vkAllocateCommandBuffers vkAllocateCommandBuffers = nullptr;
inline PFN_vkAllocateMemory vkAllocateMemory = nullptr;
inline PFN_vkBeginCommandBuffer vkBeginCommandBuffer = nullptr;
inline PFN_vkBindBufferMemory vkBindBufferMemory = nullptr;
inline PFN_vkBindImageMemory vkBindImageMemory = nullptr;
inline PFN_vkCmdBlitImage vkCmdBlitImage = nullptr;
inline PFN_vkCmdCopyBuffer vkCmdCopyBuffer = nullptr;
inline PFN_vkCmdCopyBufferToImage vkCmdCopyBufferToImage = nullptr;
inline PFN_vkCmdCopyImage vkCmdCopyImage = nullptr;
inline PFN_vkCmdCopyImageToBuffer vkCmdCopyImageToBuffer = nullptr;
inline PFN_vkCmdPipelineBarrier vkCmdPipelineBarrier = nullptr;
inline PFN_vkCreateBuffer vkCreateBuffer = nullptr;
inline PFN_vkCreateCommandPool vkCreateCommandPool = nullptr;
inline PFN_vkCreateDevice vkCreateDevice = nullptr;
inline PFN_vkCreateFence vkCreateFence = nullptr;
inline PFN_vkCreateImage vkCreateImage = nullptr;
inline PFN_vkCreateInstance vkCreateInstance = nullptr;
inline PFN_vkCreateSemaphore vkCreateSemaphore = nullptr;
inline PFN_vkCreateSwapchainKHR vkCreateSwapchainKHR = nullptr;
inline PFN_vkCreateWin32SurfaceKHR vkCreateWin32SurfaceKHR = nullptr;
inline PFN_vkDestroyBuffer vkDestroyBuffer = nullptr;
inline PFN_vkDestroyCommandPool vkDestroyCommandPool = nullptr;
inline PFN_vkDestroyDevice vkDestroyDevice = nullptr;
inline PFN_vkDestroyFence vkDestroyFence = nullptr;
inline PFN_vkDestroyImage vkDestroyImage = nullptr;
inline PFN_vkDestroyInstance vkDestroyInstance = nullptr;
inline PFN_vkDestroySemaphore vkDestroySemaphore = nullptr;
inline PFN_vkDestroySurfaceKHR vkDestroySurfaceKHR = nullptr;
inline PFN_vkDestroySwapchainKHR vkDestroySwapchainKHR = nullptr;
inline PFN_vkDeviceWaitIdle vkDeviceWaitIdle = nullptr;
inline PFN_vkEndCommandBuffer vkEndCommandBuffer = nullptr;
inline PFN_vkEnumeratePhysicalDevices vkEnumeratePhysicalDevices = nullptr;
inline PFN_vkFreeMemory vkFreeMemory = nullptr;
inline PFN_vkGetBufferMemoryRequirements vkGetBufferMemoryRequirements = nullptr;
inline PFN_vkGetDeviceProcAddr vkGetDeviceProcAddr = nullptr;
inline PFN_vkGetDeviceQueue vkGetDeviceQueue = nullptr;
inline PFN_vkGetImageMemoryRequirements vkGetImageMemoryRequirements = nullptr;
inline PFN_vkGetInstanceProcAddr vkGetInstanceProcAddr = nullptr;
inline PFN_vkGetPhysicalDeviceExternalBufferProperties vkGetPhysicalDeviceExternalBufferProperties = nullptr;
inline PFN_vkGetPhysicalDeviceExternalSemaphoreProperties vkGetPhysicalDeviceExternalSemaphoreProperties = nullptr;
inline PFN_vkGetPhysicalDeviceFeatures2 vkGetPhysicalDeviceFeatures2 = nullptr;
inline PFN_vkGetPhysicalDeviceFormatProperties vkGetPhysicalDeviceFormatProperties = nullptr;
inline PFN_vkGetPhysicalDeviceImageFormatProperties2 vkGetPhysicalDeviceImageFormatProperties2 = nullptr;
inline PFN_vkGetPhysicalDeviceMemoryProperties vkGetPhysicalDeviceMemoryProperties = nullptr;
inline PFN_vkGetPhysicalDeviceProperties2 vkGetPhysicalDeviceProperties2 = nullptr;
inline PFN_vkGetPhysicalDeviceQueueFamilyProperties vkGetPhysicalDeviceQueueFamilyProperties = nullptr;
inline PFN_vkGetPhysicalDeviceSurfaceCapabilitiesKHR vkGetPhysicalDeviceSurfaceCapabilitiesKHR = nullptr;
inline PFN_vkGetPhysicalDeviceSurfaceFormatsKHR vkGetPhysicalDeviceSurfaceFormatsKHR = nullptr;
inline PFN_vkGetPhysicalDeviceSurfacePresentModesKHR vkGetPhysicalDeviceSurfacePresentModesKHR = nullptr;
inline PFN_vkGetPhysicalDeviceSurfaceSupportKHR vkGetPhysicalDeviceSurfaceSupportKHR = nullptr;
inline PFN_vkGetSwapchainImagesKHR vkGetSwapchainImagesKHR = nullptr;
inline PFN_vkInvalidateMappedMemoryRanges vkInvalidateMappedMemoryRanges = nullptr;
inline PFN_vkMapMemory vkMapMemory = nullptr;
inline PFN_vkQueuePresentKHR vkQueuePresentKHR = nullptr;
inline PFN_vkQueueSubmit vkQueueSubmit = nullptr;
inline PFN_vkResetCommandBuffer vkResetCommandBuffer = nullptr;
inline PFN_vkResetFences vkResetFences = nullptr;
inline PFN_vkUnmapMemory vkUnmapMemory = nullptr;
inline PFN_vkWaitForFences vkWaitForFences = nullptr;
inline bool hv_bind() noexcept {
    static const bool ok=[]() noexcept {
        HMODULE lib=LoadLibraryExW(L"vulkan-1.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
        if(!lib)return false;
        if(!(vkAcquireNextImageKHR=reinterpret_cast<PFN_vkAcquireNextImageKHR>(GetProcAddress(lib,"vkAcquireNextImageKHR"))))return false;
        if(!(vkAllocateCommandBuffers=reinterpret_cast<PFN_vkAllocateCommandBuffers>(GetProcAddress(lib,"vkAllocateCommandBuffers"))))return false;
        if(!(vkAllocateMemory=reinterpret_cast<PFN_vkAllocateMemory>(GetProcAddress(lib,"vkAllocateMemory"))))return false;
        if(!(vkBeginCommandBuffer=reinterpret_cast<PFN_vkBeginCommandBuffer>(GetProcAddress(lib,"vkBeginCommandBuffer"))))return false;
        if(!(vkBindBufferMemory=reinterpret_cast<PFN_vkBindBufferMemory>(GetProcAddress(lib,"vkBindBufferMemory"))))return false;
        if(!(vkBindImageMemory=reinterpret_cast<PFN_vkBindImageMemory>(GetProcAddress(lib,"vkBindImageMemory"))))return false;
        if(!(vkCmdBlitImage=reinterpret_cast<PFN_vkCmdBlitImage>(GetProcAddress(lib,"vkCmdBlitImage"))))return false;
        if(!(vkCmdCopyBuffer=reinterpret_cast<PFN_vkCmdCopyBuffer>(GetProcAddress(lib,"vkCmdCopyBuffer"))))return false;
        if(!(vkCmdCopyBufferToImage=reinterpret_cast<PFN_vkCmdCopyBufferToImage>(GetProcAddress(lib,"vkCmdCopyBufferToImage"))))return false;
        if(!(vkCmdCopyImage=reinterpret_cast<PFN_vkCmdCopyImage>(GetProcAddress(lib,"vkCmdCopyImage"))))return false;
        if(!(vkCmdCopyImageToBuffer=reinterpret_cast<PFN_vkCmdCopyImageToBuffer>(GetProcAddress(lib,"vkCmdCopyImageToBuffer"))))return false;
        if(!(vkCmdPipelineBarrier=reinterpret_cast<PFN_vkCmdPipelineBarrier>(GetProcAddress(lib,"vkCmdPipelineBarrier"))))return false;
        if(!(vkCreateBuffer=reinterpret_cast<PFN_vkCreateBuffer>(GetProcAddress(lib,"vkCreateBuffer"))))return false;
        if(!(vkCreateCommandPool=reinterpret_cast<PFN_vkCreateCommandPool>(GetProcAddress(lib,"vkCreateCommandPool"))))return false;
        if(!(vkCreateDevice=reinterpret_cast<PFN_vkCreateDevice>(GetProcAddress(lib,"vkCreateDevice"))))return false;
        if(!(vkCreateFence=reinterpret_cast<PFN_vkCreateFence>(GetProcAddress(lib,"vkCreateFence"))))return false;
        if(!(vkCreateImage=reinterpret_cast<PFN_vkCreateImage>(GetProcAddress(lib,"vkCreateImage"))))return false;
        if(!(vkCreateInstance=reinterpret_cast<PFN_vkCreateInstance>(GetProcAddress(lib,"vkCreateInstance"))))return false;
        if(!(vkCreateSemaphore=reinterpret_cast<PFN_vkCreateSemaphore>(GetProcAddress(lib,"vkCreateSemaphore"))))return false;
        if(!(vkCreateSwapchainKHR=reinterpret_cast<PFN_vkCreateSwapchainKHR>(GetProcAddress(lib,"vkCreateSwapchainKHR"))))return false;
        if(!(vkCreateWin32SurfaceKHR=reinterpret_cast<PFN_vkCreateWin32SurfaceKHR>(GetProcAddress(lib,"vkCreateWin32SurfaceKHR"))))return false;
        if(!(vkDestroyBuffer=reinterpret_cast<PFN_vkDestroyBuffer>(GetProcAddress(lib,"vkDestroyBuffer"))))return false;
        if(!(vkDestroyCommandPool=reinterpret_cast<PFN_vkDestroyCommandPool>(GetProcAddress(lib,"vkDestroyCommandPool"))))return false;
        if(!(vkDestroyDevice=reinterpret_cast<PFN_vkDestroyDevice>(GetProcAddress(lib,"vkDestroyDevice"))))return false;
        if(!(vkDestroyFence=reinterpret_cast<PFN_vkDestroyFence>(GetProcAddress(lib,"vkDestroyFence"))))return false;
        if(!(vkDestroyImage=reinterpret_cast<PFN_vkDestroyImage>(GetProcAddress(lib,"vkDestroyImage"))))return false;
        if(!(vkDestroyInstance=reinterpret_cast<PFN_vkDestroyInstance>(GetProcAddress(lib,"vkDestroyInstance"))))return false;
        if(!(vkDestroySemaphore=reinterpret_cast<PFN_vkDestroySemaphore>(GetProcAddress(lib,"vkDestroySemaphore"))))return false;
        if(!(vkDestroySurfaceKHR=reinterpret_cast<PFN_vkDestroySurfaceKHR>(GetProcAddress(lib,"vkDestroySurfaceKHR"))))return false;
        if(!(vkDestroySwapchainKHR=reinterpret_cast<PFN_vkDestroySwapchainKHR>(GetProcAddress(lib,"vkDestroySwapchainKHR"))))return false;
        if(!(vkDeviceWaitIdle=reinterpret_cast<PFN_vkDeviceWaitIdle>(GetProcAddress(lib,"vkDeviceWaitIdle"))))return false;
        if(!(vkEndCommandBuffer=reinterpret_cast<PFN_vkEndCommandBuffer>(GetProcAddress(lib,"vkEndCommandBuffer"))))return false;
        if(!(vkEnumeratePhysicalDevices=reinterpret_cast<PFN_vkEnumeratePhysicalDevices>(GetProcAddress(lib,"vkEnumeratePhysicalDevices"))))return false;
        if(!(vkFreeMemory=reinterpret_cast<PFN_vkFreeMemory>(GetProcAddress(lib,"vkFreeMemory"))))return false;
        if(!(vkGetBufferMemoryRequirements=reinterpret_cast<PFN_vkGetBufferMemoryRequirements>(GetProcAddress(lib,"vkGetBufferMemoryRequirements"))))return false;
        if(!(vkGetDeviceProcAddr=reinterpret_cast<PFN_vkGetDeviceProcAddr>(GetProcAddress(lib,"vkGetDeviceProcAddr"))))return false;
        if(!(vkGetDeviceQueue=reinterpret_cast<PFN_vkGetDeviceQueue>(GetProcAddress(lib,"vkGetDeviceQueue"))))return false;
        if(!(vkGetImageMemoryRequirements=reinterpret_cast<PFN_vkGetImageMemoryRequirements>(GetProcAddress(lib,"vkGetImageMemoryRequirements"))))return false;
        if(!(vkGetInstanceProcAddr=reinterpret_cast<PFN_vkGetInstanceProcAddr>(GetProcAddress(lib,"vkGetInstanceProcAddr"))))return false;
        if(!(vkGetPhysicalDeviceExternalBufferProperties=reinterpret_cast<PFN_vkGetPhysicalDeviceExternalBufferProperties>(GetProcAddress(lib,"vkGetPhysicalDeviceExternalBufferProperties"))))return false;
        if(!(vkGetPhysicalDeviceExternalSemaphoreProperties=reinterpret_cast<PFN_vkGetPhysicalDeviceExternalSemaphoreProperties>(GetProcAddress(lib,"vkGetPhysicalDeviceExternalSemaphoreProperties"))))return false;
        if(!(vkGetPhysicalDeviceFeatures2=reinterpret_cast<PFN_vkGetPhysicalDeviceFeatures2>(GetProcAddress(lib,"vkGetPhysicalDeviceFeatures2"))))return false;
        if(!(vkGetPhysicalDeviceFormatProperties=reinterpret_cast<PFN_vkGetPhysicalDeviceFormatProperties>(GetProcAddress(lib,"vkGetPhysicalDeviceFormatProperties"))))return false;
        if(!(vkGetPhysicalDeviceImageFormatProperties2=reinterpret_cast<PFN_vkGetPhysicalDeviceImageFormatProperties2>(GetProcAddress(lib,"vkGetPhysicalDeviceImageFormatProperties2"))))return false;
        if(!(vkGetPhysicalDeviceMemoryProperties=reinterpret_cast<PFN_vkGetPhysicalDeviceMemoryProperties>(GetProcAddress(lib,"vkGetPhysicalDeviceMemoryProperties"))))return false;
        if(!(vkGetPhysicalDeviceProperties2=reinterpret_cast<PFN_vkGetPhysicalDeviceProperties2>(GetProcAddress(lib,"vkGetPhysicalDeviceProperties2"))))return false;
        if(!(vkGetPhysicalDeviceQueueFamilyProperties=reinterpret_cast<PFN_vkGetPhysicalDeviceQueueFamilyProperties>(GetProcAddress(lib,"vkGetPhysicalDeviceQueueFamilyProperties"))))return false;
        if(!(vkGetPhysicalDeviceSurfaceCapabilitiesKHR=reinterpret_cast<PFN_vkGetPhysicalDeviceSurfaceCapabilitiesKHR>(GetProcAddress(lib,"vkGetPhysicalDeviceSurfaceCapabilitiesKHR"))))return false;
        if(!(vkGetPhysicalDeviceSurfaceFormatsKHR=reinterpret_cast<PFN_vkGetPhysicalDeviceSurfaceFormatsKHR>(GetProcAddress(lib,"vkGetPhysicalDeviceSurfaceFormatsKHR"))))return false;
        if(!(vkGetPhysicalDeviceSurfacePresentModesKHR=reinterpret_cast<PFN_vkGetPhysicalDeviceSurfacePresentModesKHR>(GetProcAddress(lib,"vkGetPhysicalDeviceSurfacePresentModesKHR"))))return false;
        if(!(vkGetPhysicalDeviceSurfaceSupportKHR=reinterpret_cast<PFN_vkGetPhysicalDeviceSurfaceSupportKHR>(GetProcAddress(lib,"vkGetPhysicalDeviceSurfaceSupportKHR"))))return false;
        if(!(vkGetSwapchainImagesKHR=reinterpret_cast<PFN_vkGetSwapchainImagesKHR>(GetProcAddress(lib,"vkGetSwapchainImagesKHR"))))return false;
        if(!(vkInvalidateMappedMemoryRanges=reinterpret_cast<PFN_vkInvalidateMappedMemoryRanges>(GetProcAddress(lib,"vkInvalidateMappedMemoryRanges"))))return false;
        if(!(vkMapMemory=reinterpret_cast<PFN_vkMapMemory>(GetProcAddress(lib,"vkMapMemory"))))return false;
        if(!(vkQueuePresentKHR=reinterpret_cast<PFN_vkQueuePresentKHR>(GetProcAddress(lib,"vkQueuePresentKHR"))))return false;
        if(!(vkQueueSubmit=reinterpret_cast<PFN_vkQueueSubmit>(GetProcAddress(lib,"vkQueueSubmit"))))return false;
        if(!(vkResetCommandBuffer=reinterpret_cast<PFN_vkResetCommandBuffer>(GetProcAddress(lib,"vkResetCommandBuffer"))))return false;
        if(!(vkResetFences=reinterpret_cast<PFN_vkResetFences>(GetProcAddress(lib,"vkResetFences"))))return false;
        if(!(vkUnmapMemory=reinterpret_cast<PFN_vkUnmapMemory>(GetProcAddress(lib,"vkUnmapMemory"))))return false;
        if(!(vkWaitForFences=reinterpret_cast<PFN_vkWaitForFences>(GetProcAddress(lib,"vkWaitForFences"))))return false;
        return true;
    }();
    return ok;
}

// Only commit the SL entry points after boot, feature/Reflex checks and
// selection of the first Vulkan presenter. Until then hv_bind() continues
// to give the normal, system32-only loader, even if a setup step failed.
// The original (unintercepted) commands still use that same Vulkan loader.
struct HvSlHooks {
    PFN_vkGetInstanceProcAddr instanceProc{};
    PFN_vkGetDeviceProcAddr deviceProc{};
    PFN_vkCreateWin32SurfaceKHR createSurface{};
    PFN_vkDestroySurfaceKHR destroySurface{};
    PFN_vkCreateSwapchainKHR createSwap{};
    PFN_vkDestroySwapchainKHR destroySwap{};
    PFN_vkGetSwapchainImagesKHR images{};
    PFN_vkAcquireNextImageKHR acquire{};
    PFN_vkQueuePresentKHR present{};
    PFN_vkDeviceWaitIdle idle{};
    PFN_vkBeginCommandBuffer begin{};
    PFN_vkCmdPipelineBarrier barrier{};
    PFN_vkCreateImage createImage{};

    // The Rust side verifies the signed module before slInit. A raw loader
    // trampoline here would silently bypass the DLSS-G virtual swapchain.
    template<class P> static bool proxy(HMODULE module,P fn) noexcept {
        MEMORY_BASIC_INFORMATION m{};
        return fn && VirtualQuery(reinterpret_cast<const void*>(fn),&m,sizeof(m))==sizeof(m)
            && m.AllocationBase==module && m.Type==MEM_IMAGE;
    }
    bool resolve(HMODULE mod,VkInstance instance,VkDevice dev) noexcept {
        createSurface=reinterpret_cast<PFN_vkCreateWin32SurfaceKHR>(instanceProc(instance,"vkCreateWin32SurfaceKHR"));
        destroySurface=reinterpret_cast<PFN_vkDestroySurfaceKHR>(instanceProc(instance,"vkDestroySurfaceKHR"));
        createSwap=reinterpret_cast<PFN_vkCreateSwapchainKHR>(deviceProc(dev,"vkCreateSwapchainKHR"));
        destroySwap=reinterpret_cast<PFN_vkDestroySwapchainKHR>(deviceProc(dev,"vkDestroySwapchainKHR"));
        images=reinterpret_cast<PFN_vkGetSwapchainImagesKHR>(deviceProc(dev,"vkGetSwapchainImagesKHR"));
        acquire=reinterpret_cast<PFN_vkAcquireNextImageKHR>(deviceProc(dev,"vkAcquireNextImageKHR"));
        present=reinterpret_cast<PFN_vkQueuePresentKHR>(deviceProc(dev,"vkQueuePresentKHR"));
        idle=reinterpret_cast<PFN_vkDeviceWaitIdle>(deviceProc(dev,"vkDeviceWaitIdle"));
        begin=reinterpret_cast<PFN_vkBeginCommandBuffer>(deviceProc(dev,"vkBeginCommandBuffer"));
        barrier=reinterpret_cast<PFN_vkCmdPipelineBarrier>(deviceProc(dev,"vkCmdPipelineBarrier"));
        createImage=reinterpret_cast<PFN_vkCreateImage>(deviceProc(dev,"vkCreateImage"));
        return proxy(mod,createSurface) && proxy(mod,destroySurface)
            && proxy(mod,createSwap) && proxy(mod,destroySwap) && proxy(mod,images)
            && proxy(mod,acquire) && proxy(mod,present) && proxy(mod,idle)
            && begin && barrier && createImage
            && deviceProc(dev,"vkCreateImageView") && deviceProc(dev,"vkDestroyImageView")
            && deviceProc(dev,"vkGetMemoryWin32HandlePropertiesKHR")
            && deviceProc(dev,"vkImportSemaphoreWin32HandleKHR");
    }
    void commit() const noexcept {
        vkGetInstanceProcAddr=instanceProc;
        vkGetDeviceProcAddr=deviceProc;
        vkCreateWin32SurfaceKHR=createSurface;
        vkDestroySurfaceKHR=destroySurface;
        vkCreateSwapchainKHR=createSwap;
        vkDestroySwapchainKHR=destroySwap;
        vkGetSwapchainImagesKHR=images;
        vkAcquireNextImageKHR=acquire;
        vkQueuePresentKHR=present;
        vkDeviceWaitIdle=idle;
        vkBeginCommandBuffer=begin;
        vkCmdPipelineBarrier=barrier;
        vkCreateImage=createImage;
    }
};
