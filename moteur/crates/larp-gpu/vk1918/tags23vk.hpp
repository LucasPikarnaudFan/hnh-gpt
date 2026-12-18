#pragma once
#include "tags23.h"

// Shared buffers are consumed only on the presenter's graphics queue. Input
// mirrors are private VkImages. The caller waits for slots[i].completed before
// record and for every active slot before drop. Streamline must be given
// eOnlyValidNow on this command buffer (it owns its own snapshots after that).
struct HvTags23 {
    static constexpr auto external=VK_EXTERNAL_MEMORY_HANDLE_TYPE_D3D12_RESOURCE_BIT;
    static constexpr VkImageUsageFlags use=VK_IMAGE_USAGE_SAMPLED_BIT |
        VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT;
    struct Image {
        VkImage image{};
        VkDeviceMemory mem{};
        VkImageView view{};
        VkFormat format{};
        uint32_t width{},height{};
        bool canScale{};
        HvTag tag() const noexcept {
            return {reinterpret_cast<void*>(image),reinterpret_cast<void*>(mem),
                reinterpret_cast<void*>(view),uint32_t(format),width,height,
                uint32_t(VK_IMAGE_LAYOUT_GENERAL),uint32_t(use)};
        }
    };
    struct Slot {
        HvInputs23 in{};
        VkBuffer buffer{};
        VkDeviceMemory memory{};
        Image planes[3]{};
        Image scaled{};
    };
    VkPhysicalDevice gpu{};
    VkDevice dev{};
    VkPhysicalDeviceMemoryProperties types{};
    PFN_vkCreateImageView createView{};
    PFN_vkDestroyImageView destroyView{};
    PFN_vkGetMemoryWin32HandlePropertiesKHR properties{};
    Slot slots[3]{};

    HvTags23() noexcept=default;
    HvTags23(const HvTags23&)=delete;
    HvTags23& operator=(const HvTags23&)=delete;

    void freeImage(Image& i) noexcept {
        if (i.view) destroyView(dev,i.view,nullptr);
        if (i.image) vkDestroyImage(dev,i.image,nullptr);
        if (i.mem) vkFreeMemory(dev,i.mem,nullptr);
        i={};
    }
    void release(Slot& s) noexcept {
        freeImage(s.scaled);
        for (auto& i:s.planes) freeImage(i);
        if (s.buffer) vkDestroyBuffer(dev,s.buffer,nullptr);
        if (s.memory) vkFreeMemory(dev,s.memory,nullptr);
        s={};
    }
    void drop() noexcept {
        if (dev) for (auto& s:slots) release(s);
        dev=VK_NULL_HANDLE;
    }
    uint32_t memoryType(uint32_t mask) const noexcept {
        for (uint32_t i=0;i<types.memoryTypeCount;++i) {
            const auto flags=types.memoryTypes[i].propertyFlags;
            if ((mask & (uint32_t{1}<<i)) && (flags&VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)
                && !(flags&(VK_MEMORY_PROPERTY_LAZILY_ALLOCATED_BIT|VK_MEMORY_PROPERTY_PROTECTED_BIT)))
                return i;
        }
        return UINT32_MAX;
    }
    int init(VkPhysicalDevice physical,VkDevice device) noexcept {
        if (dev) return gpu==physical && dev==device ? 0 : 520;
        createView=reinterpret_cast<PFN_vkCreateImageView>(vkGetDeviceProcAddr(device,"vkCreateImageView"));
        destroyView=reinterpret_cast<PFN_vkDestroyImageView>(vkGetDeviceProcAddr(device,"vkDestroyImageView"));
        properties=reinterpret_cast<PFN_vkGetMemoryWin32HandlePropertiesKHR>(
            vkGetDeviceProcAddr(device,"vkGetMemoryWin32HandlePropertiesKHR"));
        if (!createView || !destroyView || !properties) return 521;
        VkPhysicalDeviceExternalBufferInfo bi{};
        bi.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_BUFFER_INFO;
        bi.usage=VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
        bi.handleType=external;
        VkExternalBufferProperties bp{};
        bp.sType=VK_STRUCTURE_TYPE_EXTERNAL_BUFFER_PROPERTIES;
        vkGetPhysicalDeviceExternalBufferProperties(physical,&bi,&bp);
        const auto& prop=bp.externalMemoryProperties;
        if (!(prop.externalMemoryFeatures&VK_EXTERNAL_MEMORY_FEATURE_IMPORTABLE_BIT) ||
            !(prop.compatibleHandleTypes&external)) return 522;
        gpu=physical;dev=device;
        vkGetPhysicalDeviceMemoryProperties(gpu,&types);
        return 0;
    }
    int importPacked(Slot& s,const HvInputs23& in) noexcept {
        VkMemoryWin32HandlePropertiesKHR props{};
        props.sType=VK_STRUCTURE_TYPE_MEMORY_WIN32_HANDLE_PROPERTIES_KHR;
        if (properties(dev,external,in.shared,&props)!=VK_SUCCESS) return 523;
        VkExternalMemoryBufferCreateInfo ext{};
        ext.sType=VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_BUFFER_CREATE_INFO;
        ext.handleTypes=external;
        VkBufferCreateInfo info{};
        info.sType=VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO;
        info.pNext=&ext;
        info.size=in.bytes;
        info.usage=VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
        info.sharingMode=VK_SHARING_MODE_EXCLUSIVE;
        if (vkCreateBuffer(dev,&info,nullptr,&s.buffer)!=VK_SUCCESS) return 524;
        VkMemoryRequirements req{};
        vkGetBufferMemoryRequirements(dev,s.buffer,&req);
        const uint32_t index=memoryType(req.memoryTypeBits&props.memoryTypeBits);
        if (!req.size || req.size>in.bytes || index==UINT32_MAX) return 525;
        VkImportMemoryWin32HandleInfoKHR win{};
        win.sType=VK_STRUCTURE_TYPE_IMPORT_MEMORY_WIN32_HANDLE_INFO_KHR;
        win.handleType=external; win.handle=in.shared;
        VkMemoryDedicatedAllocateInfo dedicated{};
        dedicated.sType=VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO;
        dedicated.pNext=&win; dedicated.buffer=s.buffer;
        VkMemoryAllocateInfo alloc{};
        alloc.sType=VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
        alloc.pNext=&dedicated; alloc.allocationSize=req.size; alloc.memoryTypeIndex=index;
        if (vkAllocateMemory(dev,&alloc,nullptr,&s.memory)!=VK_SUCCESS) return 526;
        if (vkBindBufferMemory(dev,s.buffer,s.memory,0)!=VK_SUCCESS) return 527;
        s.in=in; s.in.shared=nullptr;
        return 0;
    }
    int makeImage(Image& dst,VkFormat format,uint32_t width,uint32_t height) noexcept {
        if (!width || !height || width>8192 || height>8192) return 528;
        VkFormatProperties props{};
        vkGetPhysicalDeviceFormatProperties(gpu,format,&props);
        const auto caps=props.optimalTilingFeatures;
        constexpr VkFormatFeatureFlags needed=VK_FORMAT_FEATURE_TRANSFER_SRC_BIT |
            VK_FORMAT_FEATURE_TRANSFER_DST_BIT | VK_FORMAT_FEATURE_SAMPLED_IMAGE_BIT;
        constexpr VkFormatFeatureFlags scale=VK_FORMAT_FEATURE_BLIT_SRC_BIT |
            VK_FORMAT_FEATURE_BLIT_DST_BIT | VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT;
        if ((caps&needed)!=needed) return 529;
        dst.canScale=(caps&scale)==scale;
        VkImageCreateInfo ci{};
        ci.sType=VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO;
        ci.imageType=VK_IMAGE_TYPE_2D; ci.format=format;
        ci.extent={width,height,1};
        ci.mipLevels=ci.arrayLayers=1;
        ci.samples=VK_SAMPLE_COUNT_1_BIT;
        ci.tiling=VK_IMAGE_TILING_OPTIMAL;
        ci.usage=use;
        ci.sharingMode=VK_SHARING_MODE_EXCLUSIVE;
        ci.initialLayout=VK_IMAGE_LAYOUT_UNDEFINED;
        if (vkCreateImage(dev,&ci,nullptr,&dst.image)!=VK_SUCCESS) return 530;
        VkMemoryRequirements req{};
        vkGetImageMemoryRequirements(dev,dst.image,&req);
        const auto index=memoryType(req.memoryTypeBits);
        if (index==UINT32_MAX || !req.size || req.size>256ull*1024*1024) return 531;
        VkMemoryDedicatedAllocateInfo dedicated{};
        dedicated.sType=VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO;
        dedicated.image=dst.image;
        VkMemoryAllocateInfo alloc{};
        alloc.sType=VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
        alloc.pNext=&dedicated; alloc.allocationSize=req.size; alloc.memoryTypeIndex=index;
        if (vkAllocateMemory(dev,&alloc,nullptr,&dst.mem)!=VK_SUCCESS) return 532;
        if (vkBindImageMemory(dev,dst.image,dst.mem,0)!=VK_SUCCESS) return 533;
        VkImageViewCreateInfo vi{};
        vi.sType=VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO;
        vi.image=dst.image; vi.viewType=VK_IMAGE_VIEW_TYPE_2D; vi.format=format;
        vi.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1};
        if (createView(dev,&vi,nullptr,&dst.view)!=VK_SUCCESS) return 534;
        dst.width=width; dst.height=height; dst.format=format;
        return 0;
    }

    static bool valid(const HvInputs23& in) noexcept {
        if (!in.frame || !in.bytes || in.bytes>256ull*1024*1024 || in.slot>=3) return false;
        uint64_t end=0;
        for (const auto& p:in.planes) {
            if (!p.width || !p.height || p.width>8192 || p.height>8192 ||
                !(p.bpp==2 || p.bpp==4 || p.bpp==8) || p.rowBytes%256 ||
                p.rowBytes<p.width*p.bpp || p.offset%512 || p.offset<end ||
                p.offset>=in.bytes || !p.format) return false;
            end=p.offset+uint64_t(p.rowBytes)*p.height;
            if (end>in.bytes) return false;
        }
        return true;
    }

    int stage(VkPhysicalDevice physical,VkDevice device,VkFence completed,const HvInputs23& in) noexcept {
        if (!physical || !device || !completed || !valid(in)) return 535;
        if (const int rc=init(physical,device)) return rc;
        auto& current=slots[in.slot];
        if (current.in.frame) return 536; // no double tagging on an acquisition
        if (!in.shared) {
            if (!current.buffer || current.in.bytes!=in.bytes) return 537;
            for (unsigned i=0;i<3;i++) {
                const auto& p=current.in.planes[i];const auto& q=in.planes[i];
                if (p.format!=q.format || p.offset!=q.offset || p.width!=q.width ||
                    p.height!=q.height || p.bpp!=q.bpp || p.rowBytes!=q.rowBytes) return 538;
            }
            current.in.frame=in.frame;
            return 0;
        }
        // Only on a size/format change. Shared done already advanced in
        // hv_begin. A not-yet-signalled local fence requests a plain frame.
        if (current.buffer && vkWaitForFences(dev,1,&completed,VK_TRUE,0)!=VK_SUCCESS) return 539;
        Slot next{};
        int rc=importPacked(next,in);
        for (unsigned i=0;!rc && i<3;i++) {
            const auto& p=in.planes[i];
            rc=makeImage(next.planes[i],p.format,p.width,p.height);
        }
        if (rc) { release(next); return rc; }
        release(current);
        current=next;
        return 0;
    }

    static void owner(VkCommandBuffer cmd,VkBuffer buffer,uint32_t family,bool acquire) noexcept {
        VkBufferMemoryBarrier b{};
        b.sType=VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER;
        b.buffer=buffer; b.size=VK_WHOLE_SIZE;
        b.srcQueueFamilyIndex=acquire ? VK_QUEUE_FAMILY_EXTERNAL : family;
        b.dstQueueFamilyIndex=acquire ? family : VK_QUEUE_FAMILY_EXTERNAL;
        if (acquire) b.dstAccessMask=VK_ACCESS_TRANSFER_READ_BIT;
        else b.srcAccessMask=VK_ACCESS_TRANSFER_READ_BIT;
        vkCmdPipelineBarrier(cmd,acquire?VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT:VK_PIPELINE_STAGE_TRANSFER_BIT,
            acquire?VK_PIPELINE_STAGE_TRANSFER_BIT:VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,
            0,0,nullptr,1,&b,0,nullptr);
    }
    static void transition(VkCommandBuffer cmd,const Image& img,VkImageLayout oldLayout,
                           VkImageLayout layout,VkAccessFlags access) noexcept {
        VkImageMemoryBarrier b{};
        b.sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER;
        b.srcQueueFamilyIndex=b.dstQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED;
        b.image=img.image; b.oldLayout=oldLayout; b.newLayout=layout;
        b.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1};
        const bool initial=oldLayout==VK_IMAGE_LAYOUT_UNDEFINED;
        if (!initial) b.srcAccessMask=VK_ACCESS_TRANSFER_WRITE_BIT;
        b.dstAccessMask=access;
        vkCmdPipelineBarrier(cmd,initial?VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT:VK_PIPELINE_STAGE_TRANSFER_BIT,
            layout==VK_IMAGE_LAYOUT_GENERAL?VK_PIPELINE_STAGE_ALL_COMMANDS_BIT:VK_PIPELINE_STAGE_TRANSFER_BIT,
            0,0,nullptr,0,nullptr,1,&b);
    }
    bool scaleTarget(Slot& s,VkExtent2D extent) noexcept {
        const auto& src=s.planes[2];
        if (!src.canScale) return false;
        if (s.scaled.width==extent.width && s.scaled.height==extent.height && s.scaled.image)
            return true;
        Image next{};
        if (makeImage(next,src.format,extent.width,extent.height)) {
            freeImage(next); return false;
        }
        freeImage(s.scaled);
        s.scaled=next;
        return true;
    }

    // Called after the real WSI acquisition, so the HUD-less tag matches
    // the actual backbuffer even on a surface extent change.
    void record(VkCommandBuffer cmd,uint32_t index,uint32_t family,VkExtent2D extent) noexcept {
        if (index>=3) return;
        auto& s=slots[index];
        const uint64_t frame=s.in.frame;
        if (!frame) return;
        s.in.frame=0; // a rejected callback must never replay stale tags
        const Image& original=s.planes[2];
        const bool scale=original.width!=extent.width || original.height!=extent.height;
        if (scale && !scaleTarget(s,extent)) {
            (void)hv_sl_tag(frame,cmd,nullptr);
            return;
        }

        // shared.ready protects all three source planes. After releasing
        // the buffer, shared.done is signalled by the existing queue submit.
        constexpr auto to=VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
        constexpr auto from=VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
        constexpr VkAccessFlags read=VK_ACCESS_TRANSFER_READ_BIT|VK_ACCESS_SHADER_READ_BIT;
        owner(cmd,s.buffer,family,true);
        for (unsigned i=0;i<3;i++) {
            const auto& p=s.in.planes[i];
            const Image& img=s.planes[i];
            // Previous contents are unused; slots[index].completed was
            // waited before this command buffer was reset by the presenter.
            transition(cmd,img,VK_IMAGE_LAYOUT_UNDEFINED,to,VK_ACCESS_TRANSFER_WRITE_BIT);
            VkBufferImageCopy copy{};
            copy.bufferOffset=p.offset;
            copy.bufferRowLength=p.rowBytes/p.bpp;
            copy.imageSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1};
            copy.imageExtent={p.width,p.height,1};
            vkCmdCopyBufferToImage(cmd,s.buffer,img.image,to,1,&copy);
            if (i==2 && scale) transition(cmd,img,to,from,VK_ACCESS_TRANSFER_READ_BIT);
            else transition(cmd,img,to,VK_IMAGE_LAYOUT_GENERAL,read);
        }
        owner(cmd,s.buffer,family,false);
        if (scale) {
            transition(cmd,s.scaled,VK_IMAGE_LAYOUT_UNDEFINED,to,VK_ACCESS_TRANSFER_WRITE_BIT);
            VkImageBlit blit{};
            blit.srcSubresource=blit.dstSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1};
            blit.srcOffsets[1]={int32_t(original.width),int32_t(original.height),1};
            blit.dstOffsets[1]={int32_t(extent.width),int32_t(extent.height),1};
            vkCmdBlitImage(cmd,original.image,from,s.scaled.image,to,1,&blit,VK_FILTER_LINEAR);
            transition(cmd,s.scaled,to,VK_IMAGE_LAYOUT_GENERAL,read);
        }
        const HvTag tags[3]={s.planes[0].tag(),s.planes[1].tag(),(scale?s.scaled:original).tag()};
        // The Rust callback disables DLSS-G on any refusal. Presentation
        // of the original WSI frame must remain possible in that case.
        (void)hv_sl_tag(frame,cmd,tags);
    }
};
