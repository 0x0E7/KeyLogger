# FindVcvars.cmake — auto-initialize the MSVC build environment.
#
# Problem: when CMake is invoked from a plain PowerShell/cmd window (no vcvars
# sourced), cl.exe is not on PATH and `project(... LANGUAGES C)` fails with
# "No CMAKE_C_COMPILER could be found". The traditional fix is to launch a
# Developer PowerShell, but that is friction for new contributors.
#
# This module locates the newest Visual Studio install via vswhere, runs
# vcvarsall.bat in a child cmd.exe, captures the resulting environment, and
# imports it into CMake's own process so the subsequent compiler-detection
# step sees a fully-configured toolchain.
#
# IMPORTANT: must be `find_package`'d BEFORE the top-level `project()` call.
#
# Cache variables (override via -D...):
#   VCVARS_ARCH            Target arch passed to vcvarsall.bat (default: x64)
#   VCVARS_VS_VERSION      vswhere -version range (default: "[18.0,19.0)" = VS 2026).
#                          Use "[17.0,18.0)" for VS 2022, "[16.0,17.0)" for 2019, etc.
#   VCVARS_VS_INSTALL_DIR  Pin a specific VS install root, bypassing vswhere entirely.
#
# Sets:
#   VCVARS_FOUND          TRUE on success
#   VCVARS_BAT            Path to the vcvarsall.bat that was sourced
#   VCVARS_INCLUDE_DIRS   CMake list of include dirs from %INCLUDE%. Use with
#                         target_include_directories(... SYSTEM PRIVATE ...).
#                         Needed because `cmake --build` runs ninja in a fresh
#                         shell that does NOT inherit configure-time env vars.
#   VCVARS_LIB_DIRS       CMake list of library dirs from %LIB%. Use with
#                         target_link_directories(... PRIVATE ...).
#
# Inspired by scikit-build/cmake-FindVcvars; trimmed to what KeyLogger needs.

if(NOT WIN32)
    set(VCVARS_FOUND FALSE)
    return()
endif()

# If a Developer shell is already active, cl.exe is reachable. Skip — the env
# the user already has is authoritative; we don't want to silently overwrite it.
find_program(_vcvars_existing_cl cl.exe)
if(_vcvars_existing_cl)
    message(STATUS "Vcvars: cl.exe already on PATH; using existing developer environment.")
    set(VCVARS_FOUND TRUE)
    return()
endif()

set(VCVARS_ARCH "x64" CACHE STRING "Target arch for vcvarsall.bat (x64, x86, arm64)")
set(VCVARS_VS_VERSION "[18.0,19.0)" CACHE STRING
    "vswhere -version range. Default targets Visual Studio 2026 (internal version 18.x).")

# --- Locate vswhere -----------------------------------------------------------
# vswhere ships with every VS installer since 2017 and is the supported way to
# enumerate installs (the registry layout has changed across versions).
set(_vswhere "$ENV{ProgramFiles\(x86\)}/Microsoft Visual Studio/Installer/vswhere.exe")
if(NOT EXISTS "${_vswhere}")
    message(WARNING "Vcvars: vswhere.exe not found at ${_vswhere}. "
                    "Install Visual Studio (or the Build Tools) and retry, "
                    "or set -DVCVARS_VS_INSTALL_DIR=<path> manually.")
    set(VCVARS_FOUND FALSE)
    return()
endif()

# --- Find a VS install with the C++ x64 toolset ------------------------------
if(NOT VCVARS_VS_INSTALL_DIR)
    # -latest picks the highest version inside the -version range. Restricting
    # the range pins us to a specific VS major (e.g. 2026) so the build stays
    # reproducible even if 2027 appears on the box later.
    execute_process(
        COMMAND "${_vswhere}"
            -latest
            -products *
            -version "${VCVARS_VS_VERSION}"
            -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64
            -property installationPath
        OUTPUT_VARIABLE VCVARS_VS_INSTALL_DIR
        OUTPUT_STRIP_TRAILING_WHITESPACE
        RESULT_VARIABLE _vswhere_rc
    )
    if(NOT _vswhere_rc EQUAL 0 OR NOT VCVARS_VS_INSTALL_DIR)
        message(WARNING "Vcvars: vswhere found no VS installs matching version "
                        "${VCVARS_VS_VERSION} with the C++ x64 toolset. "
                        "Install Visual Studio 2026 with the 'Desktop development with C++' "
                        "workload, or override -DVCVARS_VS_VERSION=<range>.")
        set(VCVARS_FOUND FALSE)
        return()
    endif()
endif()

set(VCVARS_BAT "${VCVARS_VS_INSTALL_DIR}/VC/Auxiliary/Build/vcvarsall.bat")
if(NOT EXISTS "${VCVARS_BAT}")
    message(WARNING "Vcvars: ${VCVARS_BAT} not found.")
    set(VCVARS_FOUND FALSE)
    return()
endif()

# --- Source vcvarsall.bat and capture the resulting environment --------------
# Direct `cmd /C "..."` invocation can't safely quote a vcvarsall.bat path that
# contains spaces ("Program Files") because cmd.exe doesn't honor backslash-
# escaped quotes. Sidestep the whole quoting problem by emitting a tiny .bat
# file into the build dir and running THAT — quoting inside a .bat literal is
# unambiguous.
#
# `set` with no args prints every env var as NAME=VALUE. The sentinel separates
# vcvars's own banner output (which we still want to inspect on failure) from
# the env dump.
set(_vcvars_sentinel "===VCVARS_ENV_BEGIN===")
set(_vcvars_capture "${CMAKE_BINARY_DIR}/_vcvars_capture.bat")
set(_vcvars_stderr "${CMAKE_BINARY_DIR}/_vcvars_stderr.log")
# vcvarsall.bat in VS 2026 emits a benign "vswhere.exe not recognized" stderr
# warning from an internal probe even when it succeeds. Capture stderr to a
# file and only surface it on real failure so the configure log stays clean.
file(WRITE "${_vcvars_capture}"
    "@echo off\r\n"
    "call \"${VCVARS_BAT}\" ${VCVARS_ARCH} 1>NUL 2>\"${_vcvars_stderr}\"\r\n"
    "if errorlevel 1 exit /b 1\r\n"
    "echo ${_vcvars_sentinel}\r\n"
    "set\r\n"
)
execute_process(
    COMMAND cmd.exe /C "${_vcvars_capture}"
    OUTPUT_VARIABLE _vcvars_out
    RESULT_VARIABLE _vcvars_rc
    OUTPUT_STRIP_TRAILING_WHITESPACE
)
if(NOT _vcvars_rc EQUAL 0)
    set(_vcvars_err "")
    if(EXISTS "${_vcvars_stderr}")
        file(READ "${_vcvars_stderr}" _vcvars_err)
    endif()
    message(FATAL_ERROR "Vcvars: ${VCVARS_BAT} ${VCVARS_ARCH} failed (rc=${_vcvars_rc}).\n"
                        "stdout:\n${_vcvars_out}\nstderr:\n${_vcvars_err}")
endif()

# Drop everything before the sentinel (vcvars banner) and parse the rest.
string(FIND "${_vcvars_out}" "${_vcvars_sentinel}" _sent_pos)
if(_sent_pos LESS 0)
    message(FATAL_ERROR "Vcvars: sentinel not found in vcvarsall.bat output. Raw output:\n${_vcvars_out}")
endif()
string(LENGTH "${_vcvars_sentinel}" _sent_len)
math(EXPR _env_start "${_sent_pos} + ${_sent_len}")
string(SUBSTRING "${_vcvars_out}" ${_env_start} -1 _vcvars_env)

# Split on CRLF, then apply each KEY=VALUE pair. Subtle: CMake lists use `;` as
# separator, but env values like PATH/INCLUDE/LIB are themselves semicolon-
# separated — so we must escape `;` to `\;` BEFORE the line split, otherwise
# foreach(... IN LISTS ...) shreds each path list into separate elements.
# Skip CMake-internal names and cmd.exe bookkeeping vars (PROMPT, =ExitCode).
# execute_process normalises CRLF to LF on Windows, so split on LF only.
string(REPLACE ";" "\\;" _vcvars_env_safe "${_vcvars_env}")
string(REPLACE "\n" ";" _vcvars_lines "${_vcvars_env_safe}")
foreach(_line IN LISTS _vcvars_lines)
    # Trim any stray CR a previous shell might have left behind.
    string(REGEX REPLACE "\r$" "" _line "${_line}")
    if(_line MATCHES "^([A-Za-z_][A-Za-z0-9_]*)=(.*)$")
        set(_k "${CMAKE_MATCH_1}")
        set(_v "${CMAKE_MATCH_2}")
        if(NOT _k MATCHES "^(CMAKE_|_)" AND NOT _k STREQUAL "PROMPT")
            set(ENV{${_k}} "${_v}")
        endif()
    endif()
endforeach()

# Expose INCLUDE / LIB as CMake lists. `cmake --build` does NOT re-source
# vcvars, so ninja can't rely on configure-time env. Targets that need system
# headers/libs (especially user-mode ones) must inject these explicitly via
# target_include_directories / target_link_directories. Windows paths can't
# contain `;`, so the env var's native semicolon separator already matches
# CMake's list syntax.
set(VCVARS_INCLUDE_DIRS "$ENV{INCLUDE}")
set(VCVARS_LIB_DIRS     "$ENV{LIB}")

set(VCVARS_FOUND TRUE)
message(STATUS "Vcvars: imported MSVC env from ${VCVARS_BAT} (arch=${VCVARS_ARCH})")
message(STATUS "Vcvars:   VS install: ${VCVARS_VS_INSTALL_DIR}")
