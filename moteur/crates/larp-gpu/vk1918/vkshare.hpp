#pragma once
#include "vkabi.h"
#include <cstring>

// Only the producer owns the five NT handles. Importing them creates Vulkan
// references; none of the handles is retained or closed here.
//
// WSI must initialize new images from UNDEFINED and release them in GENERAL
// to EXTERNAL before the first D3D12 draw. For each frame the producer hands
// off the resource in COMMON, then signals ready. The WSI
// submission waits at ALL_COMMANDS and acquires EXTERNAL -> local for transfer
// reads. It releases local -> EXTERNAL before signaling done. D3D12 waits for
// that slot's done value before writing it again. Bind alone transfers nothing.
struct HvShared {
    VkBuffer buffers[3]{};
    VkImage images[3]{};
    VkSemaphore ready = VK_NULL_HANDLE;
    VkSemaphore done = VK_NULL_HANDLE;
    VkDeviceSize size = 0;
    int status = 0;

    HvShared() noexcept = default;
    HvShared(const HvShared&) = delete;
    HvShared& operator=(const HvShared&) = delete;
    ~HvShared() noexcept { drop(); }

    // Called after retirement of this object's submissions, before destroying
    // the device. Never wait here: the external producer might itself be waiting.
    void drop() noexcept {
        if (owner_) {
            if (done) vkDestroySemaphore(owner_, done, nullptr);
            if (ready) vkDestroySemaphore(owner_, ready, nullptr);
            for (int i = 2; i >= 0; --i) {
                if (buffers[i]) vkDestroyBuffer(owner_, buffers[i], nullptr);
                if (images[i]) vkDestroyImage(owner_, images[i], nullptr);
                if (memory_[i]) vkFreeMemory(owner_, memory_[i], nullptr);
                buffers[i] = VK_NULL_HANDLE;
                images[i] = VK_NULL_HANDLE;
                memory_[i] = VK_NULL_HANDLE;
            }
        }
        done = ready = VK_NULL_HANDLE;
        size = 0;
        owner_ = VK_NULL_HANDLE;
        // Preserve the failing stage for diagnostics after an init rollback.
    }

    bool init(VkPhysicalDevice gpu, VkDevice device, const HvConfig& cfg) noexcept {
        if (owner_) {
            status = 200; // live owner, caller must retire and drop it first
            return false;
        }
        if (!gpu || !device || !cfg.width || !cfg.height || !cfg.bytes || cfg.imageMode > 1 ||
            (cfg.imageMode ? cfg.pitch != 0
                           : (!cfg.pitch || VkDeviceSize(cfg.pitch) * cfg.height > cfg.bytes)))
            return fail(201);
        const HANDLE handles[] = {cfg.resources[0], cfg.resources[1], cfg.resources[2],
                                  cfg.ready, cfg.done};
        for (int i = 0; i < 5; ++i) {
            if (!handles[i] || handles[i] == INVALID_HANDLE_VALUE) return fail(202);
            for (int j = 0; j < i; ++j)
                if (handles[j] == handles[i]) return fail(203);
        }

        VkPhysicalDeviceIDProperties id{};
        id.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ID_PROPERTIES;
        VkPhysicalDeviceProperties2 props{};
        props.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2;
        props.pNext = &id;
        vkGetPhysicalDeviceProperties2(gpu, &props);
        static_assert(sizeof(cfg.luid) == VK_LUID_SIZE, "D3D12 LUID size");
        if (props.properties.apiVersion < VK_API_VERSION_1_2) return fail(204);
        if (!id.deviceLUIDValid || std::memcmp(&cfg.luid, id.deviceLUID, VK_LUID_SIZE))
            return fail(205);

        // timelineSemaphore must also be enabled when the caller creates device.
        VkPhysicalDeviceTimelineSemaphoreFeatures timeline{};
        timeline.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_FEATURES;
        VkPhysicalDeviceFeatures2 features{};
        features.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2;
        features.pNext = &timeline;
        vkGetPhysicalDeviceFeatures2(gpu, &features);
        if (!timeline.timelineSemaphore) return fail(206);

        auto getProperties = reinterpret_cast<PFN_vkGetMemoryWin32HandlePropertiesKHR>(
            vkGetDeviceProcAddr(device, "vkGetMemoryWin32HandlePropertiesKHR"));
        auto importSemaphore = reinterpret_cast<PFN_vkImportSemaphoreWin32HandleKHR>(
            vkGetDeviceProcAddr(device, "vkImportSemaphoreWin32HandleKHR"));
        if (!getProperties) return fail(207);
        if (!importSemaphore) return fail(208);

        VkExternalMemoryImageCreateInfo externalImage{};
        VkImageCreateInfo image{};
        if (cfg.imageMode) {
            externalImage.sType = VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO;
            externalImage.handleTypes = resource_;
            image.sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO;
            image.pNext = &externalImage;
            image.imageType = VK_IMAGE_TYPE_2D;
            // Typed DXGI render targets only. Never reinterpret or swizzle.
            switch (cfg.format) {
                case 28: image.format = VK_FORMAT_R8G8B8A8_UNORM; break;
                case 87: image.format = VK_FORMAT_B8G8R8A8_UNORM; break;
                case 24: image.format = VK_FORMAT_A2B10G10R10_UNORM_PACK32; break;
                default: return fail(211);
            }
            image.extent = {cfg.width, cfg.height, 1};
            image.mipLevels = 1;
            image.arrayLayers = 1;
            image.samples = VK_SAMPLE_COUNT_1_BIT;
            image.tiling = VK_IMAGE_TILING_OPTIMAL;
            image.usage = VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT;
            image.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
            image.initialLayout = VK_IMAGE_LAYOUT_UNDEFINED;
            if (!checkImage(gpu, image)) return false;
        } else {
            VkPhysicalDeviceExternalBufferInfo info{};
            info.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_BUFFER_INFO;
            info.usage = usage_;
            info.handleType = resource_;
            VkExternalBufferProperties bufProps{};
            bufProps.sType = VK_STRUCTURE_TYPE_EXTERNAL_BUFFER_PROPERTIES;
            vkGetPhysicalDeviceExternalBufferProperties(gpu, &info, &bufProps);
            if (!canImport(bufProps.externalMemoryProperties)) return fail(209);
        }

        // Without this pNext the capability query checks binary semaphores.
        VkSemaphoreTypeCreateInfo type{};
        type.sType = VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO;
        type.semaphoreType = VK_SEMAPHORE_TYPE_TIMELINE;
        type.initialValue = 0;
        VkPhysicalDeviceExternalSemaphoreInfo semInfo{};
        semInfo.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_SEMAPHORE_INFO;
        semInfo.pNext = &type;
        semInfo.handleType = fence_;
        VkExternalSemaphoreProperties semProps{};
        semProps.sType = VK_STRUCTURE_TYPE_EXTERNAL_SEMAPHORE_PROPERTIES;
        vkGetPhysicalDeviceExternalSemaphoreProperties(gpu, &semInfo, &semProps);
        if (!(semProps.externalSemaphoreFeatures & VK_EXTERNAL_SEMAPHORE_FEATURE_IMPORTABLE_BIT) ||
            !(semProps.compatibleHandleTypes & fence_)) return fail(210);

        owner_ = device;
        size = cfg.bytes;
        VkPhysicalDeviceMemoryProperties types{};
        vkGetPhysicalDeviceMemoryProperties(gpu, &types);
        for (int i = 0; i < 3; ++i)
            if (!importResource(i, cfg.resources[i], types, getProperties,
                                cfg.imageMode ? &image : nullptr)) return false;
        if (!importFence(ready, cfg.ready, type, importSemaphore, 250)) return false;
        if (!importFence(done, cfg.done, type, importSemaphore, 252)) return false;
        status = 0;
        return true;
    }

private:
    static constexpr VkBufferUsageFlags usage_ = VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
    // CreateSharedHandle on a committed resource does not yield a heap handle.
    static constexpr auto resource_ = VK_EXTERNAL_MEMORY_HANDLE_TYPE_D3D12_RESOURCE_BIT;
    static constexpr auto fence_ = VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_D3D12_FENCE_BIT;
    VkDevice owner_ = VK_NULL_HANDLE;
    VkDeviceMemory memory_[3]{};

    bool fail(int code) noexcept {
        status = code;
        drop();
        return false;
    }

    static bool canImport(const VkExternalMemoryProperties& ext) noexcept {
        return (ext.externalMemoryFeatures & VK_EXTERNAL_MEMORY_FEATURE_IMPORTABLE_BIT) &&
               (ext.compatibleHandleTypes & resource_);
    }

    bool checkImage(VkPhysicalDevice gpu, const VkImageCreateInfo& image) noexcept {
        // Query the exact tuple passed to vkCreateImage, including RT usage.
        VkPhysicalDeviceExternalImageFormatInfo external{};
        external.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO;
        external.handleType = resource_;
        VkPhysicalDeviceImageFormatInfo2 info{};
        info.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_FORMAT_INFO_2;
        info.pNext = &external;
        info.format = image.format;
        info.type = image.imageType;
        info.tiling = image.tiling;
        info.usage = image.usage;
        info.flags = image.flags;
        VkExternalImageFormatProperties extProps{};
        extProps.sType = VK_STRUCTURE_TYPE_EXTERNAL_IMAGE_FORMAT_PROPERTIES;
        VkImageFormatProperties2 props{};
        props.sType = VK_STRUCTURE_TYPE_IMAGE_FORMAT_PROPERTIES_2;
        props.pNext = &extProps;
        if (vkGetPhysicalDeviceImageFormatProperties2(gpu, &info, &props) != VK_SUCCESS)
            return fail(212);
        if (!canImport(extProps.externalMemoryProperties)) return fail(213);
        const auto& limits = props.imageFormatProperties;
        if (image.extent.width > limits.maxExtent.width ||
            image.extent.height > limits.maxExtent.height ||
            image.extent.depth > limits.maxExtent.depth ||
            image.mipLevels > limits.maxMipLevels || image.arrayLayers > limits.maxArrayLayers ||
            !(limits.sampleCounts & image.samples) ||
            VkDeviceSize(image.extent.width) * image.extent.height > limits.maxResourceSize / 4)
            return fail(214);
        return true;
    }

    bool importResource(int slot, HANDLE handle, const VkPhysicalDeviceMemoryProperties& types,
                        PFN_vkGetMemoryWin32HandlePropertiesKHR getProperties,
                        const VkImageCreateInfo* image) noexcept {
        const int base = (image ? 260 : 220) + 10 * slot;
        VkMemoryWin32HandlePropertiesKHR props{};
        props.sType = VK_STRUCTURE_TYPE_MEMORY_WIN32_HANDLE_PROPERTIES_KHR;
        if (getProperties(owner_, resource_, handle, &props) != VK_SUCCESS) return fail(base);

        VkMemoryRequirements req{};
        if (image) {
            VkImage texture = VK_NULL_HANDLE;
            if (vkCreateImage(owner_, image, nullptr, &texture) != VK_SUCCESS) return fail(base + 1);
            images[slot] = texture;
            vkGetImageMemoryRequirements(owner_, texture, &req);
        } else {
            VkExternalMemoryBufferCreateInfo external{};
            external.sType = VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_BUFFER_CREATE_INFO;
            external.handleTypes = resource_;
            VkBufferCreateInfo create{};
            create.sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO;
            create.pNext = &external;
            create.size = size;
            create.usage = usage_;
            create.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
            VkBuffer buffer = VK_NULL_HANDLE;
            if (vkCreateBuffer(owner_, &create, nullptr, &buffer) != VK_SUCCESS) return fail(base + 1);
            buffers[slot] = buffer;
            vkGetBufferMemoryRequirements(owner_, buffer, &req);
        }
#ifdef HV_TEST_INTEROP
        if(slot==0 && image)std::printf("vk_required=%llu dx_estimate=%llu ",(unsigned long long)req.size,(unsigned long long)size);
#endif
        // D3D12_RESOURCE imports get their allocation size from the OS, per
        // VkMemoryAllocateInfo. A D3D12 allocation estimate is not the size
        // returned by Windows for a committed shared texture. Binding is checked.
        if (!req.size || (!image && req.size > size)) return fail(base + 2);
        const uint32_t mask = req.memoryTypeBits & props.memoryTypeBits;
        uint32_t index = UINT32_MAX;
        for (uint32_t i = 0; i < types.memoryTypeCount; ++i) {
            if (!(mask & (uint32_t{1} << i))) continue;
            const auto flags = types.memoryTypes[i].propertyFlags;
            if (flags & (VK_MEMORY_PROPERTY_LAZILY_ALLOCATED_BIT | VK_MEMORY_PROPERTY_PROTECTED_BIT))
                continue;
            if (index == UINT32_MAX) index = i;
            if (flags & VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT) {
                index = i;
                break;
            }
        }
        if (index == UINT32_MAX) return fail(base + 3);

        // One dedicated allocation per committed resource, also valid when
        // DEDICATED_ONLY is required. The driver queries the actual size from
        // Windows for this handle type. The only binding offset is zero.
        VkImportMemoryWin32HandleInfoKHR importInfo{};
        importInfo.sType = VK_STRUCTURE_TYPE_IMPORT_MEMORY_WIN32_HANDLE_INFO_KHR;
        importInfo.handleType = resource_;
        importInfo.handle = handle;
        VkMemoryDedicatedAllocateInfo dedicated{};
        dedicated.sType = VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO;
        dedicated.pNext = &importInfo;
        dedicated.buffer = buffers[slot];
        dedicated.image = images[slot];
        VkMemoryAllocateInfo allocate{};
        allocate.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
        allocate.pNext = &dedicated;
        allocate.allocationSize = req.size;
        allocate.memoryTypeIndex = index;
        VkDeviceMemory memory = VK_NULL_HANDLE;
        if (vkAllocateMemory(owner_, &allocate, nullptr, &memory) != VK_SUCCESS) return fail(base + 4);
        memory_[slot] = memory;
        const VkResult bound = image ? vkBindImageMemory(owner_, images[slot], memory, 0)
                                     : vkBindBufferMemory(owner_, buffers[slot], memory, 0);
        if (bound != VK_SUCCESS) return fail(base + 5);
        return true;
    }

    bool importFence(VkSemaphore& out, HANDLE handle, const VkSemaphoreTypeCreateInfo& type,
                     PFN_vkImportSemaphoreWin32HandleKHR importSemaphore, int base) noexcept {
        VkSemaphoreCreateInfo create{};
        create.sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO;
        create.pNext = &type;
        VkSemaphore semaphore = VK_NULL_HANDLE;
        if (vkCreateSemaphore(owner_, &create, nullptr, &semaphore) != VK_SUCCESS) return fail(base);
        out = semaphore;
        VkImportSemaphoreWin32HandleInfoKHR importInfo{};
        importInfo.sType = VK_STRUCTURE_TYPE_IMPORT_SEMAPHORE_WIN32_HANDLE_INFO_KHR;
        importInfo.semaphore = semaphore;
        importInfo.flags = 0; // permanent reference, never a temporary payload
        importInfo.handleType = fence_;
        importInfo.handle = handle;
        if (importSemaphore(owner_, &importInfo) != VK_SUCCESS) return fail(base + 1);
        return true;
    }
};
