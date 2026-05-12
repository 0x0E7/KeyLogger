# FindWDK.cmake — locate the Windows Driver Kit and provide helpers for
# building kernel-mode targets.
#
# Sets on success:
#   WDK_FOUND              TRUE if the WDK was located.
#   WDK_ROOT               Path to the WDK install root (e.g. C:/Program Files (x86)/Windows Kits/10).
#   WDK_VERSION            Detected version (e.g. 10.0.26100.0).
#   WDK_WINVER             Default _WIN32_WINNT macro value (0x0A00 = Win10/11).
#   WDK_NTDDI_VERSION      Default NTDDI_VERSION (0x0A000007 = Win11 22H2).
#
# Helper functions:
#   wdk_add_driver(NAME [SOURCES...] [WINVER 0x0A00] [KMDF 1.15])
#       Adds a kernel driver target. Configures compile flags, link options,
#       imports ntoskrnl.lib + hal.lib + wmilib.lib, sets DriverEntry as the
#       PE entry point, and renames the output to <NAME>.sys.
#
# Adapted from the public-domain FindWDK module by SergiusTheBest, simplified
# to what KeyLogger actually needs (no KMDF/UMDF support; WDM only).

if(NOT WIN32)
    set(WDK_FOUND FALSE)
    return()
endif()

# --- Locate WDK install root --------------------------------------------------
# Strategy: prefer the WDKContentRoot env var (set by the WDK installer), then
# fall back to common install locations.
set(_wdk_search_paths
    $ENV{WDKContentRoot}
    "C:/Program Files (x86)/Windows Kits/10"
    "C:/Program Files/Windows Kits/10"
)

set(WDK_ROOT "")
foreach(p ${_wdk_search_paths})
    if(p AND EXISTS "${p}/Include")
        set(WDK_ROOT "${p}")
        break()
    endif()
endforeach()

if(NOT WDK_ROOT)
    set(WDK_FOUND FALSE)
    return()
endif()

# --- Detect installed SDK/WDK version -----------------------------------------
file(GLOB _wdk_versions RELATIVE "${WDK_ROOT}/Include" "${WDK_ROOT}/Include/*")
list(SORT _wdk_versions)
list(REVERSE _wdk_versions)              # newest first
set(WDK_VERSION "")
foreach(v ${_wdk_versions})
    if(v MATCHES "^10\\.0\\." AND EXISTS "${WDK_ROOT}/Include/${v}/km")
        set(WDK_VERSION "${v}")
        break()
    endif()
endforeach()

if(NOT WDK_VERSION)
    set(WDK_FOUND FALSE)
    return()
endif()

set(WDK_WINVER       "0x0A00"      CACHE STRING "Default _WIN32_WINNT (0x0A00 = Win10/11)")
set(WDK_NTDDI_VERSION "0x0A000007" CACHE STRING "Default NTDDI_VERSION (0x0A000007 = Win11 22H2)")

set(WDK_FOUND TRUE)

# --- Compute architecture-dependent paths -------------------------------------
if(CMAKE_SIZEOF_VOID_P EQUAL 8)
    set(_wdk_arch x64)
    set(_wdk_arch_define _AMD64_)
else()
    set(_wdk_arch x86)
    set(_wdk_arch_define _X86_)
endif()

set(_wdk_km_inc "${WDK_ROOT}/Include/${WDK_VERSION}/km")
set(_wdk_shared_inc "${WDK_ROOT}/Include/${WDK_VERSION}/shared")
set(_wdk_km_lib "${WDK_ROOT}/Lib/${WDK_VERSION}/km/${_wdk_arch}")

# --- wdk_add_driver helper ----------------------------------------------------
function(wdk_add_driver _name)
    cmake_parse_arguments(WDK "" "WINVER" "" ${ARGN})
    if(NOT WDK_WINVER)
        set(WDK_WINVER "${WDK_WINVER}")
    endif()

    add_executable(${_name} ${WDK_UNPARSED_ARGUMENTS})
    set_target_properties(${_name} PROPERTIES
        SUFFIX ".sys"
        OUTPUT_NAME "${_name}"
    )

    target_include_directories(${_name} SYSTEM PRIVATE
        "${_wdk_km_inc}"
        "${_wdk_km_inc}/crt"
        "${_wdk_shared_inc}"
    )

    target_compile_definitions(${_name} PRIVATE
        ${_wdk_arch_define}
        _WIN32_WINNT=${WDK_WINVER}
        NTDDI_VERSION=${WDK_NTDDI_VERSION}
        WIN32_LEAN_AND_MEAN
        _KERNEL_MODE
        DEPRECATE_DDK_FUNCTIONS=1
        WINNT=1
        POOL_NX_OPTIN=1
    )

    # /kernel disables certain user-mode-only features and selects the kernel CRT.
    # /GR- disables RTTI; /Gz uses __stdcall by default; /GS- disables stack
    # cookies (the kernel uses its own __security_check_cookie). The WDK's
    # km/wdm samples use this exact flag set.
    target_compile_options(${_name} PRIVATE
        /kernel        # tells the compiler this is kernel code
        /GR-           # no RTTI
        /GS-           # no /GS stack-cookie checks (kernel CRT supplies its own)
        /W4            # warning level 4
        /wd4324        # struct padded due to alignment specifier — common in WDK
    )

    # Link against the kernel-mode CRT and the WDM import libraries.
    target_link_directories(${_name} PRIVATE "${_wdk_km_lib}")
    target_link_libraries(${_name} PRIVATE
        ntoskrnl.lib
        hal.lib
        wmilib.lib
        BufferOverflowFastFailK.lib   # provides __security_check_cookie / __report_gsfailure
    )

    # Kernel link flags. `/DRIVER` is the magic switch; `/SUBSYSTEM:NATIVE`
    # selects the native subsystem; `/ENTRY:DriverEntry` sets the PE entry
    # point. NODEFAULTLIB strips the user-mode CRT.
    target_link_options(${_name} PRIVATE
        /DRIVER
        /SUBSYSTEM:NATIVE,6.01
        /ENTRY:DriverEntry
        /NODEFAULTLIB
        /MANIFEST:NO
        /INCREMENTAL:NO
        /MERGE:_TEXT=.text
        /MERGE:_PAGE=PAGE
    )
endfunction()
