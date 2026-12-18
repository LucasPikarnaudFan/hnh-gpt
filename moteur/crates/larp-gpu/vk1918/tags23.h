#pragma once
#include "vkabi.h"

// ABI shared with Rust; the first three handles name the private Vulkan
// mirror, never a D3D pointer, shared transport buffer or live swap image.
struct HvTag {
    void* image;
    void* memory;
    void* view;
    uint32_t format, width, height, layout, usage;
};
static_assert(sizeof(void*) == 8 && sizeof(HvTag) == 48, "x64 HvTag ABI");
extern "C" int hv_sl_tag(uint64_t frame, void* cmd, const HvTag* three) noexcept;

// Internal transport contract. One imported, GPU-local linear buffer per
// slot, with independent row pitches and offsets for the three planes.
struct HvPlane23 {
    uint64_t offset{};
    uint32_t width{}, height{}, rowBytes{}, bpp{};
    VkFormat format{};
};
struct HvInputs23 {
    uint64_t frame{}, bytes{};
    uint32_t slot{};
    HANDLE shared{}; // Valid only during import. Null on reuse.
    HvPlane23 planes[3]{};
};
extern "C" int hv_vk_inputs23(void* ctx, const HvInputs23* in) noexcept;
extern "C" int hv_sl_inputs(void* bridge, void* list, void* depth,
                             void* vectors, void* hudless, uint64_t frame) noexcept;
