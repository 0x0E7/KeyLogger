// Filter dispatch routines — IRP forwarding, AddDevice, read interception.

use core::ptr;
use core::sync::atomic::Ordering;

use wdk_sys::{
    ntddk::*,
    *,
};

use crate::wdm::KEYBOARD_INPUT_DATA;

use crate::device_extension::FilterDeviceExtension;
use crate::wdm::{
    self, DeviceObject, DriverObject, Irp, IoCallDriver, IoCopyCurrentIrpStackLocationToNext,
    IoGetCurrentIrpStackLocation, IoMarkIrpPending, IoSetCompletionRoutine,
    IoSkipCurrentIrpStackLocation,
};
use crate::{G_RECORDING, G_RING, G_WORKER_EVENT};

// IRP_MN_* constants we care about (PnP minor functions).
const IRP_MN_REMOVE_DEVICE: u8 = 0x02;

// ---- AddDevice -------------------------------------------------------------
pub unsafe extern "C" fn add_device(
    driver_object: *mut DriverObject,
    physical_device_object: *mut DeviceObject,
) -> NTSTATUS {
    let mut filter_device_sys: *mut DEVICE_OBJECT = ptr::null_mut();

    let status = IoCreateDevice(
        wdm::as_sys_driver(driver_object),
        core::mem::size_of::<FilterDeviceExtension>() as u32,
        ptr::null_mut(),
        FILE_DEVICE_KEYBOARD,
        FILE_DEVICE_SECURE_OPEN,
        FALSE as u8,
        &mut filter_device_sys,
    );
    if !crate::nt_success(status) {
        return status;
    }

    let lower_sys = IoAttachDeviceToDeviceStack(
        filter_device_sys,
        wdm::as_sys_device(physical_device_object),
    );
    if lower_sys.is_null() {
        IoDeleteDevice(filter_device_sys);
        return STATUS_DEVICE_NOT_CONNECTED;
    }

    let filter_device = wdm::from_sys_device(filter_device_sys);
    let lower = wdm::from_sys_device(lower_sys);

    let ext = (*filter_device).DeviceExtension as *mut FilterDeviceExtension;
    (*ext).init(lower);

    (*filter_device).Flags |= (*lower).Flags & (DO_BUFFERED_IO | DO_DIRECT_IO | DO_POWER_PAGABLE);
    (*filter_device).DeviceType      = (*lower).DeviceType;
    (*filter_device).Characteristics = (*lower).Characteristics;
    (*filter_device).Flags &= !DO_DEVICE_INITIALIZING;

    STATUS_SUCCESS
}

// ---- Pass-through dispatch (catch-all) -------------------------------------
pub unsafe extern "C" fn dispatch_pass_through(
    device_object: *mut DeviceObject,
    irp: *mut Irp,
) -> NTSTATUS {
    let ext = (*device_object).DeviceExtension as *mut FilterDeviceExtension;
    IoSkipCurrentIrpStackLocation(irp);
    IoCallDriver((*ext).lower_device, irp)
}

// ---- Power IRP forwarding (must use PoCallDriver) --------------------------
pub unsafe extern "C" fn dispatch_power(
    device_object: *mut DeviceObject,
    irp: *mut Irp,
) -> NTSTATUS {
    let ext = (*device_object).DeviceExtension as *mut FilterDeviceExtension;
    PoStartNextPowerIrp(irp as *mut wdk_sys::IRP);
    IoSkipCurrentIrpStackLocation(irp);
    PoCallDriver(
        wdm::as_sys_device((*ext).lower_device),
        irp as *mut wdk_sys::IRP,
    )
}

// ---- PnP dispatch (must observe REMOVE_DEVICE) -----------------------------
pub unsafe extern "C" fn dispatch_pnp(
    device_object: *mut DeviceObject,
    irp: *mut Irp,
) -> NTSTATUS {
    let ext = (*device_object).DeviceExtension as *mut FilterDeviceExtension;
    let stack = IoGetCurrentIrpStackLocation(irp);
    let minor = (*stack).MinorFunction;

    if minor == IRP_MN_REMOVE_DEVICE {
        IoSkipCurrentIrpStackLocation(irp);
        let status = IoCallDriver((*ext).lower_device, irp);
        IoDetachDevice(wdm::as_sys_device((*ext).lower_device));
        IoDeleteDevice(wdm::as_sys_device(device_object));
        status
    } else {
        IoSkipCurrentIrpStackLocation(irp);
        IoCallDriver((*ext).lower_device, irp)
    }
}

// ---- IRP_MJ_READ — keystroke interception path -----------------------------
pub unsafe extern "C" fn dispatch_read(
    device_object: *mut DeviceObject,
    irp: *mut Irp,
) -> NTSTATUS {
    let ext = (*device_object).DeviceExtension as *mut FilterDeviceExtension;

    IoCopyCurrentIrpStackLocationToNext(irp);
    IoSetCompletionRoutine(
        irp,
        Some(read_completion),
        ptr::null_mut(),
        true,
        true,
        true,
    );
    IoCallDriver((*ext).lower_device, irp)
}

// ---- Read completion — runs at <= DISPATCH_LEVEL ---------------------------
unsafe extern "C" fn read_completion(
    _device_object: *mut DeviceObject,
    irp: *mut Irp,
    _context: *mut core::ffi::c_void,
) -> NTSTATUS {
    let status = (*irp).IoStatus.__bindgen_anon_1.Status;
    let bytes = (*irp).IoStatus.Information as usize;

    if crate::nt_success(status)
        && bytes >= core::mem::size_of::<KEYBOARD_INPUT_DATA>()
        && G_RECORDING.load(Ordering::Acquire)
    {
        let buffer = (*irp).AssociatedIrp.SystemBuffer as *const KEYBOARD_INPUT_DATA;
        let count = bytes / core::mem::size_of::<KEYBOARD_INPUT_DATA>();
        let ring = G_RING.load(Ordering::Acquire);

        if !buffer.is_null() && !ring.is_null() {
            let mut signaled = false;
            for i in 0..count {
                if (*ring).push(&*buffer.add(i)) {
                    signaled = true;
                }
            }
            if signaled {
                KeSetEvent(ptr::addr_of_mut!(G_WORKER_EVENT), 0, FALSE as u8);
            }
        }
    }

    if (*irp).PendingReturned != 0 {
        IoMarkIrpPending(irp);
    }

    STATUS_SUCCESS
}
