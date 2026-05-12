// keylogger-ctl — usermode CLI that toggles the KeyLogger driver's recording
// state via DeviceIoControl on \\.\KeyLoggerFlt.
//
// Must run elevated: the driver's SDDL restricts open access to SYSTEM and
// BUILTIN\Administrators.
//
// Usage:
//   keylogger-ctl start
//   keylogger-ctl stop

#include <windows.h>
#include <winioctl.h>
#include <stdio.h>
#include <wchar.h>

// Mirror of the driver's IOCTL codes (driver/src/common.h).
#define IOCTL_KEYLOGGER_START \
    CTL_CODE(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, FILE_ANY_ACCESS)
#define IOCTL_KEYLOGGER_STOP  \
    CTL_CODE(FILE_DEVICE_UNKNOWN, 0x801, METHOD_BUFFERED, FILE_ANY_ACCESS)

#define DEVICE_PATH L"\\\\.\\KeyLoggerFlt"

static int Usage(void)
{
    fwprintf(stderr, L"usage: keylogger-ctl <start|stop>\n");
    return 2;
}

static int SendIoctl(DWORD code)
{
    HANDLE h = CreateFileW(
        DEVICE_PATH,
        GENERIC_READ | GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        NULL,
        OPEN_EXISTING,
        0,
        NULL
    );
    if (h == INVALID_HANDLE_VALUE) {
        DWORD err = GetLastError();
        fwprintf(stderr, L"CreateFile(%s) failed: Win32 error %lu\n", DEVICE_PATH, err);
        if (err == ERROR_FILE_NOT_FOUND) {
            fwprintf(stderr, L"  hint: is the keyloggerflt driver loaded? "
                             L"(sc start keyloggerflt)\n");
        } else if (err == ERROR_ACCESS_DENIED) {
            fwprintf(stderr, L"  hint: run from an elevated (Administrator) prompt.\n");
        }
        return 1;
    }

    DWORD returned = 0;
    BOOL ok = DeviceIoControl(
        h, code,
        NULL, 0,        // input buffer
        NULL, 0,        // output buffer
        &returned,
        NULL
    );
    DWORD err = ok ? 0 : GetLastError();
    CloseHandle(h);

    if (!ok) {
        fwprintf(stderr, L"DeviceIoControl failed: Win32 error %lu\n", err);
        return 1;
    }
    wprintf(L"ok\n");
    return 0;
}

int wmain(int argc, wchar_t **argv)
{
    if (argc != 2) {
        return Usage();
    }
    if (wcscmp(argv[1], L"start") == 0) {
        return SendIoctl(IOCTL_KEYLOGGER_START);
    }
    if (wcscmp(argv[1], L"stop") == 0) {
        return SendIoctl(IOCTL_KEYLOGGER_STOP);
    }
    return Usage();
}
