# KeyLogger — top-level CMake configuration.
#
# Build with Ninja:
#   cmake -B build -G Ninja
#   cmake --build build
#
# Prerequisites on the host:
#   * Visual Studio 2026 (Build Tools or full IDE) with the "Desktop development
#     with C++" workload. To build against a different VS major, pass e.g.
#     -DVCVARS_VS_VERSION="[17.0,18.0)" for VS 2022.
#   * Windows 11 SDK (10.0.28000 or newer).
#   * Windows Driver Kit (WDK) matching the SDK version. The driver target is
#     skipped automatically if the WDK is not detected (loader still builds).
#   * Ninja on PATH (winget install Ninja-build.Ninja).
#
# The MSVC environment is bootstrapped automatically by cmake/FindVcvars.cmake,
# so a plain PowerShell window works — no need to launch a Developer shell first.

cmake_minimum_required(VERSION 3.20)

# FindVcvars must run BEFORE project() because project(... LANGUAGES C) triggers
# compiler detection, and that requires cl.exe to already be on PATH.
list(APPEND CMAKE_MODULE_PATH "${CMAKE_SOURCE_DIR}/cmake")
find_package(Vcvars REQUIRED)

project(KeyLogger
    VERSION 0.1.0
    DESCRIPTION "Windows keyboard upper-filter driver + IOCTL loader CLI"
    LANGUAGES C
)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Default to Debug if the user didn't choose a config (Ninja single-config).
if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE "Debug" CACHE STRING "Build type" FORCE)
    set_property(CACHE CMAKE_BUILD_TYPE PROPERTY STRINGS Debug Release RelWithDebInfo MinSizeRel)
endif()

# Final binaries land at <root>/out/bin/<arch>/<config>/  e.g.
#   out/bin/x64/Debug/keyloggerflt.sys
#   out/bin/x64/Debug/keylogger-ctl.exe
# Pointer size derives the arch (CMake doesn't have a direct CMAKE_TARGET_ARCH
# for MSVC; vcvars's choice of 32- vs 64-bit toolchain decides it).
if(CMAKE_SIZEOF_VOID_P EQUAL 8)
    set(_kl_arch x64)
else()
    set(_kl_arch x86)
endif()
set(_kl_out_root "${CMAKE_SOURCE_DIR}/out/bin/${_kl_arch}")

# Single-config generators (Ninja, Makefiles) read the unsuffixed variables.
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY "${_kl_out_root}/${CMAKE_BUILD_TYPE}")
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY "${_kl_out_root}/${CMAKE_BUILD_TYPE}")
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY "${_kl_out_root}/${CMAKE_BUILD_TYPE}")

# Multi-config generators (Visual Studio, Ninja Multi-Config) read the
# per-config _<CONFIG> variants and ignore the unsuffixed ones above.
foreach(_cfg Debug Release RelWithDebInfo MinSizeRel)
    string(TOUPPER "${_cfg}" _cfg_upper)
    set(CMAKE_RUNTIME_OUTPUT_DIRECTORY_${_cfg_upper} "${_kl_out_root}/${_cfg}")
    set(CMAKE_LIBRARY_OUTPUT_DIRECTORY_${_cfg_upper} "${_kl_out_root}/${_cfg}")
    set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY_${_cfg_upper} "${_kl_out_root}/${_cfg}")
endforeach()

# --- Driver target (kernel mode, requires WDK) -------------------------------
find_package(WDK)
if(WDK_FOUND)
    message(STATUS "WDK found at: ${WDK_ROOT} (version ${WDK_VERSION})")
    add_subdirectory(driver)
else()
    message(WARNING "WDK not found — skipping kernel driver target. Install the WDK from:")
    message(WARNING "  https://learn.microsoft.com/en-us/windows-hardware/drivers/download-the-wdk")
endif()

# --- Loader CLI (usermode, just needs the Windows SDK) -----------------------
add_subdirectory(loader)
