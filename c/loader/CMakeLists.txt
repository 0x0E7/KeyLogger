# loader — usermode CLI that opens \\.\KeyLoggerFlt and sends START/STOP IOCTLs.

add_executable(keylogger-ctl src/main.c)

set_target_properties(keylogger-ctl PROPERTIES
    OUTPUT_NAME "keylogger-ctl"
)

target_compile_definitions(keylogger-ctl PRIVATE
    _CRT_SECURE_NO_WARNINGS
    WIN32_LEAN_AND_MEAN
    UNICODE
    _UNICODE
)

target_compile_options(keylogger-ctl PRIVATE /W4)

# Bake the SDK / VC include + lib paths into the target. They were captured by
# FindVcvars during configure; ninja won't re-source vcvars at build time, so
# relying on the INCLUDE / LIB env vars at build time is unsafe.
target_include_directories(keylogger-ctl SYSTEM PRIVATE ${VCVARS_INCLUDE_DIRS})
target_link_directories(keylogger-ctl PRIVATE ${VCVARS_LIB_DIRS})

target_link_libraries(keylogger-ctl PRIVATE kernel32.lib)
