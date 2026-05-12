// keylogger-ctl — sends START / STOP IOCTLs to the KeyLogger driver.
//
// Usage:
//   keylogger-ctl start
//   keylogger-ctl stop
//
// Requires the driver to be loaded (sc start keyloggerflt or via INF install)
// and the symbolic link \\.\KeyLoggerFlt to exist. Must run elevated because
// the driver's SDDL restricts access to SYSTEM and Administrators.

use std::ffi::c_void;
use std::process::ExitCode;
use std::ptr;

use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    },
    System::IO::DeviceIoControl,
};

// Mirror of the driver's IOCTL formula:
//   (DeviceType << 16) | (Access << 14) | (Function << 2) | Method
const FILE_DEVICE_UNKNOWN: u32 = 0x22;
const METHOD_BUFFERED: u32 = 0;

const fn ctl_code(device_type: u32, function: u32, method: u32, access: u32) -> u32 {
    (device_type << 16) | (access << 14) | (function << 2) | method
}

const IOCTL_KEYLOGGER_START: u32 = ctl_code(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, 0);
const IOCTL_KEYLOGGER_STOP:  u32 = ctl_code(FILE_DEVICE_UNKNOWN, 0x801, METHOD_BUFFERED, 0);

const DEVICE_PATH: &str = r"\\.\KeyLoggerFlt";

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let cmd = match args.next().as_deref() {
        Some("start") => IOCTL_KEYLOGGER_START,
        Some("stop")  => IOCTL_KEYLOGGER_STOP,
        Some(other) => {
            eprintln!("unknown command: {other}");
            usage();
            return ExitCode::from(2);
        }
        None => {
            usage();
            return ExitCode::from(2);
        }
    };

    match send_ioctl(cmd) {
        Ok(()) => {
            println!("ok");
            ExitCode::SUCCESS
        }
        Err(code) => {
            eprintln!("ioctl failed: Win32 error {code}");
            ExitCode::FAILURE
        }
    }
}

fn usage() {
    eprintln!("usage: keylogger-ctl <start|stop>");
}

fn send_ioctl(code: u32) -> Result<(), u32> {
    let path: Vec<u16> = DEVICE_PATH.encode_utf16().chain(std::iter::once(0)).collect();

    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            0,                               // hTemplateFile — HANDLE is isize in windows-sys
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(unsafe { GetLastError() });
    }

    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            code,
            ptr::null(),                  // no input buffer (start/stop are parameterless)
            0,
            ptr::null_mut() as *mut c_void,
            0,
            &mut returned,
            ptr::null_mut(),
        )
    };
    let err = if ok == 0 { unsafe { GetLastError() } } else { 0 };
    unsafe { CloseHandle(handle) };
    if ok == 0 { Err(err) } else { Ok(()) }
}
