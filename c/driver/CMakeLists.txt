# Driver target — builds keyloggerflt.sys.

# CMake auto-appends CMAKE_C_STANDARD_LIBRARIES (kernel32.lib, user32.lib, etc.)
# to every executable target it produces. Kernel drivers must not link those —
# and /NODEFAULTLIB doesn't help because CMake lists them EXPLICITLY on the
# link line, not via /DEFAULTLIB pragmas. Clear at directory scope so it only
# affects driver targets, not the user-mode loader.
set(CMAKE_C_STANDARD_LIBRARIES "")

# Strip user-mode flags CMake adds by default for MSVC:
#   /RTC1     pulls in _RTC_InitBase / _RTC_Shutdown / _RTC_CheckStackVars,
#             which only exist in the user-mode CRT.
#   /MD /MT   selects the user-mode CRT linkage (DLL vs static, debug vs release).
#             Kernel drivers use the kernel CRT, selected by /kernel.
foreach(_cfg DEBUG RELEASE RELWITHDEBINFO MINSIZEREL)
    string(REGEX REPLACE "/RTC[1csu]+" ""  CMAKE_C_FLAGS_${_cfg} "${CMAKE_C_FLAGS_${_cfg}}")
    string(REGEX REPLACE "/M[DT]d?"   ""  CMAKE_C_FLAGS_${_cfg} "${CMAKE_C_FLAGS_${_cfg}}")
endforeach()

wdk_add_driver(keyloggerflt
    src/driver.c
    src/control_device.c
    src/filter.c
    src/log_writer.c
    src/ring_buffer.c
)

target_include_directories(keyloggerflt PRIVATE src)

# IoCreateDeviceSecure + SDDL_DEVOBJ_* live in wdmsec.lib. Linked here (not in
# FindWDK) because not every kernel driver needs it.
target_link_libraries(keyloggerflt PRIVATE wdmsec.lib)

# Copy the INF next to the .sys so the build directory is directly deployable.
configure_file(
    ${CMAKE_CURRENT_SOURCE_DIR}/keylogger.inf
    ${CMAKE_RUNTIME_OUTPUT_DIRECTORY}/keylogger.inf
    COPYONLY
)
