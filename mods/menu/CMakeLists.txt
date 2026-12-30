# SPDX-License-Identifier: GPL-3.0-or-later
cmake_minimum_required(VERSION 3.24)
project(scripthook_vi VERSION 0.1.0 LANGUAGES C CXX)
if(NOT WIN32 OR NOT MSVC OR NOT CMAKE_SIZEOF_VOID_P EQUAL 8)
  message(FATAL_ERROR "Windows x64, Visual Studio 2022")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_C_STANDARD 11)
# Static CRT: nothing extra to install into the game folder.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
add_compile_definitions(WIN32_LEAN_AND_MEAN NOMINMAX UNICODE _UNICODE _CRT_SECURE_NO_WARNINGS)
add_compile_options($<$<COMPILE_LANGUAGE:C,CXX>:/W4> $<$<COMPILE_LANGUAGE:CXX>:/permissive-> $<$<COMPILE_LANGUAGE:C,CXX>:/utf-8>)


set(minhook_SOURCE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/tiers/minhook")
set(imgui_SOURCE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/tiers/imgui")
add_library(minhook STATIC
  ${minhook_SOURCE_DIR}/src/buffer.c
  ${minhook_SOURCE_DIR}/src/hook.c
  ${minhook_SOURCE_DIR}/src/trampoline.c
  ${minhook_SOURCE_DIR}/src/hde/hde64.c)
target_include_directories(minhook PUBLIC ${minhook_SOURCE_DIR}/include)
target_compile_options(minhook PRIVATE /W0)

# ---------------------------------------------------------------- generic core (static lib)
add_library(shvi_core_lib STATIC
  src/core/log.cpp
  src/core/pe.cpp
  src/core/pattern.cpp
  src/core/crossmap.cpp
  src/core/invoker.cpp
  src/core/fiber_scheduler.cpp
  src/core/online_guard.cpp
  src/core/probes.cpp
  src/core/denylist.cpp
  src/core/native_table.cpp
  src/core/trampoline.cpp
  src/core/hnh_host.cpp
  src/engine/draw.cpp)
target_include_directories(shvi_core_lib PUBLIC src sdk/include)

# ---------------------------------------------------------------- Dear ImGui (pinned) + D3D12 overlay (T7.1)
add_library(imgui STATIC
  ${imgui_SOURCE_DIR}/imgui.cpp
  ${imgui_SOURCE_DIR}/imgui_draw.cpp
  ${imgui_SOURCE_DIR}/imgui_tables.cpp
  ${imgui_SOURCE_DIR}/imgui_widgets.cpp
  ${imgui_SOURCE_DIR}/backends/imgui_impl_dx12.cpp)
target_include_directories(imgui PUBLIC ${imgui_SOURCE_DIR} ${imgui_SOURCE_DIR}/backends)
target_compile_definitions(imgui PUBLIC IMGUI_DISABLE_DEFAULT_SHELL_FUNCTIONS IMGUI_DISABLE_OBSOLETE_FUNCTIONS)
target_compile_options(imgui PRIVATE /W0)

add_library(shvi_overlay STATIC src/core/overlay_d3d12.cpp src/core/overlay_vtables.cpp)
target_link_libraries(shvi_overlay PUBLIC shvi_core_lib minhook imgui d3d12 dxgi d3dcompiler)

# ---------------------------------------------------------------- game profiles (static lib)
add_library(shvi_profiles STATIC
  src/games/gta6/gta6_profile.cpp)
target_link_libraries(shvi_profiles PUBLIC shvi_core_lib minhook)

# ---------------------------------------------------------------- core DLL
add_library(shvi_core SHARED src/core/core_main.cpp)
target_link_libraries(shvi_core PRIVATE shvi_profiles shvi_overlay)


add_library(trainer SHARED samples/trainer/trainer_main.cpp samples/trainer/hnh_online_radar.cpp)
target_include_directories(trainer PRIVATE sdk/include src)
target_compile_definitions(trainer PRIVATE SHVI_PLATFORM_WIN64=1 HNH_RADAR_1153)
target_compile_options(trainer PRIVATE /bigobj)
set_target_properties(trainer PROPERTIES PREFIX "" SUFFIX ".asi")
enable_testing()
add_executable(shvi_trainer_tests tests/trainer_tests.cpp)
target_include_directories(shvi_trainer_tests PRIVATE sdk/include)
target_compile_options(shvi_trainer_tests PRIVATE /bigobj)
add_test(NAME trainer_logic COMMAND shvi_trainer_tests)
add_executable(shvi_hnh_tests tests/hnh_tests.cpp)
target_link_libraries(shvi_hnh_tests PRIVATE shvi_core_lib)
add_test(NAME hnh_don_et_moteur COMMAND shvi_hnh_tests)
