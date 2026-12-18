#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef VK_USE_PLATFORM_WIN32_KHR
#define VK_USE_PLATFORM_WIN32_KHR
#endif
#include <windows.h>
#include <cstdint>
#define VK_NO_PROTOTYPES 1
#include <vulkan/vulkan.h>
#include "vkload.h"
struct HvConfig {
    HWND hwnd;
    uint64_t luid;
    uint32_t width,height,format,pitch;
    uint64_t bytes;
    HANDLE resources[3];
    HANDLE ready,done;
    uint32_t vsync, imageMode;
};
extern "C" void* hv_vk_create(const HvConfig* cfg, int* status) noexcept;
extern "C" int hv_vk_show(void* ctx, uint32_t slot, uint64_t value) noexcept;
extern "C" int hv_vk_drop(void* ctx) noexcept;
extern "C" int hv_vk_mode(void* ctx) noexcept;
