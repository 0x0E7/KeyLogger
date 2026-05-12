// Per-filter-device extension. Allocated as the DEVICE_OBJECT->DeviceExtension
// when AddDevice creates each filter device above a kbdclass instance.

use wdk_sys::KSPIN_LOCK;

use crate::wdm::DeviceObject;

#[repr(C)]
pub struct FilterDeviceExtension {
    /// Pointer to the next-lower device in the stack (returned by
    /// IoAttachDeviceToDeviceStack). All forwarded IRPs go to this device.
    pub lower_device: *mut DeviceObject,

    /// PnP state — set when IRP_MN_REMOVE_DEVICE is received so dispatch
    /// routines can fail subsequent I/O cleanly.
    pub removed: KSPIN_LOCK, // protects `is_removed` flag below
    pub is_removed: bool,
}

impl FilterDeviceExtension {
    pub unsafe fn init(&mut self, lower: *mut DeviceObject) {
        self.lower_device = lower;
        wdk_sys::ntddk::KeInitializeSpinLock(&mut self.removed);
        self.is_removed = false;
    }
}
