// Shadow definitions of WDM kernel structs that wdk-sys 0.3 emits as opaque
// (`pub _address: u8`). All layouts here are byte-identical to the C definitions
// in NTDDK.H for x86_64. Compile-time `assert!`s verify offsets and sizes.
//
// We never construct these by value — they are always cast from kernel-supplied
// pointers (e.g. `*mut wdk_sys::DRIVER_OBJECT as *mut DriverObject`). Field
// offsets are what matters. Tail padding keeps `size_of::<T>()` matching the
// kernel's view, which is required for any pointer arithmetic.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(non_camel_case_types)]

use core::ffi::c_void;
use wdk_sys::{
    BOOLEAN, CCHAR, CHAR, IO_STATUS_BLOCK, KIRQL, LIST_ENTRY, NTSTATUS, PVOID, UCHAR, ULONG,
    UNICODE_STRING, USHORT,
};

// DEVICE_TYPE is a ULONG typedef in <wdm.h>; not exported in wdk-sys 0.3.
pub type DEVICE_TYPE = ULONG;

// KEYBOARD_INPUT_DATA lives in <kbdmou.h>; wdk-sys' input.h does not include it.
// Layout below matches the WDK header exactly: 4 USHORTs + 1 ULONG = 12 bytes.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KEYBOARD_INPUT_DATA {
    pub UnitId: USHORT,
    pub MakeCode: USHORT,
    pub Flags: USHORT,
    pub Reserved: USHORT,
    pub ExtraInformation: ULONG,
}

const _: () = assert!(core::mem::size_of::<KEYBOARD_INPUT_DATA>() == 12);

// ---------------------------------------------------------------------------
// Function-pointer typedefs matching WDM dispatch signatures.
// ---------------------------------------------------------------------------

pub type PDRIVER_DISPATCH = Option<
    unsafe extern "C" fn(DeviceObject: *mut DeviceObject, Irp: *mut Irp) -> NTSTATUS,
>;

pub type PDRIVER_UNLOAD = Option<unsafe extern "C" fn(DriverObject: *mut DriverObject)>;

pub type PDRIVER_INITIALIZE = Option<
    unsafe extern "C" fn(
        DriverObject: *mut DriverObject,
        RegistryPath: *mut UNICODE_STRING,
    ) -> NTSTATUS,
>;

pub type PDRIVER_ADD_DEVICE = Option<
    unsafe extern "C" fn(
        DriverObject: *mut DriverObject,
        PhysicalDeviceObject: *mut DeviceObject,
    ) -> NTSTATUS,
>;

pub type PDRIVER_STARTIO =
    Option<unsafe extern "C" fn(DeviceObject: *mut DeviceObject, Irp: *mut Irp)>;

pub type PIO_COMPLETION_ROUTINE = Option<
    unsafe extern "C" fn(
        DeviceObject: *mut DeviceObject,
        Irp: *mut Irp,
        Context: *mut c_void,
    ) -> NTSTATUS,
>;

pub type PDRIVER_CANCEL =
    Option<unsafe extern "C" fn(DeviceObject: *mut DeviceObject, Irp: *mut Irp)>;

// IRP_MJ_MAXIMUM_FUNCTION is 0x1B (27), so the array has 28 slots.
pub const IRP_MJ_MAXIMUM_FUNCTION: usize = 27;
pub const MAJOR_FUNCTION_COUNT: usize = IRP_MJ_MAXIMUM_FUNCTION + 1;

// ---------------------------------------------------------------------------
// DRIVER_EXTENSION  — exposed by wdk-sys but redefined here so the
// AddDevice/DriverObject pointers reference our shadow types instead of the
// opaque wdk-sys ones, avoiding casts at every call site.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct DriverExtension {
    pub DriverObject: *mut DriverObject,         // 0  (8 bytes)
    pub AddDevice: PDRIVER_ADD_DEVICE,           // 8  (8 bytes)
    pub Count: ULONG,                            // 16 (4 bytes)
    pub _pad: ULONG,                             // 20 (4 bytes)
    pub ServiceKeyName: UNICODE_STRING,          // 24 (16 bytes)
    // Trailing fields (ClientDriverExtension, FsFilterCallbacks, KseCallbacks,
    // DvCallbacks, VerifierContext) — not used; left as opaque tail.
    pub _tail: [u8; 40],                         // pad to ~80 bytes
}

// ---------------------------------------------------------------------------
// DRIVER_OBJECT — full layout, 336 bytes.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct DriverObject {
    pub Type: i16,                                                  // 0
    pub Size: i16,                                                  // 2
    _pad0: u32,                                                     // 4
    pub DeviceObject: *mut DeviceObject,                            // 8
    pub Flags: ULONG,                                               // 16
    _pad1: u32,                                                     // 20
    pub DriverStart: PVOID,                                         // 24
    pub DriverSize: ULONG,                                          // 32
    _pad2: u32,                                                     // 36
    pub DriverSection: PVOID,                                       // 40
    pub DriverExtension: *mut DriverExtension,                      // 48
    pub DriverName: UNICODE_STRING,                                 // 56 (16 bytes)
    pub HardwareDatabase: *mut UNICODE_STRING,                      // 72
    pub FastIoDispatch: PVOID,                                      // 80 — opaque
    pub DriverInit: PDRIVER_INITIALIZE,                             // 88
    pub DriverStartIo: PDRIVER_STARTIO,                             // 96
    pub DriverUnload: PDRIVER_UNLOAD,                               // 104
    pub MajorFunction: [PDRIVER_DISPATCH; MAJOR_FUNCTION_COUNT],    // 112  (28 * 8 = 224)
}

const _: () = assert!(core::mem::size_of::<DriverObject>() == 336);
const _: () = assert!(core::mem::offset_of!(DriverObject, MajorFunction) == 112);
const _: () = assert!(core::mem::offset_of!(DriverObject, DriverUnload) == 104);
const _: () = assert!(core::mem::offset_of!(DriverObject, DriverExtension) == 48);

// ---------------------------------------------------------------------------
// DEVICE_OBJECT — full size 336 bytes; we lay out only the fields we touch
// up to DeviceType, then pad the rest opaquely.
// ---------------------------------------------------------------------------

#[repr(C, align(16))]              // MEMORY_ALLOCATION_ALIGNMENT = 16 on x64
pub struct DeviceObject {
    pub Type: i16,                                  // 0
    pub Size: USHORT,                               // 2
    pub ReferenceCount: i32,                        // 4
    pub DriverObject: *mut DriverObject,            // 8
    pub NextDevice: *mut DeviceObject,              // 16
    pub AttachedDevice: *mut DeviceObject,          // 24
    pub CurrentIrp: *mut Irp,                       // 32
    pub Timer: PVOID,                               // 40
    pub Flags: ULONG,                               // 48
    pub Characteristics: ULONG,                     // 52
    pub Vpb: PVOID,                                 // 56  (volatile PVPB — opaque)
    pub DeviceExtension: PVOID,                     // 64
    pub DeviceType: DEVICE_TYPE,                    // 72
    pub StackSize: CCHAR,                           // 76
    _pad_after_stacksize: [u8; 3],                  // 77
    // Trailing fields (Queue union, AlignmentRequirement, DeviceQueue, Dpc,
    // ActiveThreadCount, SecurityDescriptor, DeviceLock, SectorSize, Spare1,
    // DeviceObjectExtension, Reserved) — opaque. Pad to full 336 bytes.
    _tail: [u8; 336 - 80],
}

const _: () = assert!(core::mem::size_of::<DeviceObject>() == 336);
const _: () = assert!(core::mem::offset_of!(DeviceObject, Flags) == 48);
const _: () = assert!(core::mem::offset_of!(DeviceObject, Characteristics) == 52);
const _: () = assert!(core::mem::offset_of!(DeviceObject, DeviceExtension) == 64);
const _: () = assert!(core::mem::offset_of!(DeviceObject, DeviceType) == 72);

// ---------------------------------------------------------------------------
// IRP — full size 208 bytes, align 16.
// ---------------------------------------------------------------------------

#[repr(C)]
pub union AssociatedIrpUnion {
    pub MasterIrp: *mut Irp,
    pub IrpCount: i32,
    pub SystemBuffer: PVOID,
}

// Tail.Overlay layout: only the field we read (CurrentStackLocation at offset
// 64 within Tail) is laid out; everything before it is opaque padding so the
// offset comes out right. The Tail union itself is at IRP offset 120.
#[repr(C)]
pub struct TailOverlay {
    _pad_to_csl: [u8; 64],                  // covers DriverContext[4] (32) + Thread (8) + AuxBuf (8) + ListEntry (16)
    pub CurrentStackLocation: *mut IoStackLocation,   // 64
    _pad_after_csl: [u8; 8],                          // OriginalFileObject (8) -> total 80
}

const _: () = assert!(core::mem::size_of::<TailOverlay>() == 80);
const _: () = assert!(core::mem::offset_of!(TailOverlay, CurrentStackLocation) == 64);

#[repr(C, align(16))]
pub struct Irp {
    pub Type: i16,                                                  // 0
    pub Size: USHORT,                                               // 2
    pub AllocationProcessorNumber: USHORT,                          // 4
    pub Reserved: USHORT,                                           // 6
    pub MdlAddress: PVOID,                                          // 8
    pub Flags: ULONG,                                               // 16
    _pad0: u32,                                                     // 20
    pub AssociatedIrp: AssociatedIrpUnion,                          // 24 (8 bytes)
    pub ThreadListEntry: LIST_ENTRY,                                // 32 (16 bytes)
    pub IoStatus: IO_STATUS_BLOCK,                                  // 48 (16 bytes)
    pub RequestorMode: CCHAR,                                       // 64
    pub PendingReturned: BOOLEAN,                                   // 65
    pub StackCount: CHAR,                                           // 66
    pub CurrentLocation: CHAR,                                      // 67
    pub Cancel: BOOLEAN,                                            // 68
    pub CancelIrql: KIRQL,                                          // 69
    pub ApcEnvironment: CCHAR,                                      // 70
    pub AllocationFlags: UCHAR,                                     // 71
    pub UserIosb: *mut IO_STATUS_BLOCK,                             // 72
    pub UserEvent: PVOID,                                           // 80 (PKEVENT — opaque to us)
    pub Overlay: [u8; 16],                                          // 88 — async params union
    pub CancelRoutine: PDRIVER_CANCEL,                              // 104
    pub UserBuffer: PVOID,                                          // 112
    pub Tail: TailOverlay,                                          // 120 (80 bytes -> ends at 200)
    _tail_pad: [u8; 8],                                             // 200..208 — KAPC overhang
}

const _: () = assert!(core::mem::size_of::<Irp>() == 208);
const _: () = assert!(core::mem::offset_of!(Irp, IoStatus) == 48);
const _: () = assert!(core::mem::offset_of!(Irp, AssociatedIrp) == 24);
const _: () = assert!(core::mem::offset_of!(Irp, PendingReturned) == 65);
const _: () = assert!(core::mem::offset_of!(Irp, CurrentLocation) == 67);
const _: () = assert!(core::mem::offset_of!(Irp, Tail) == 120);

// ---------------------------------------------------------------------------
// IO_STACK_LOCATION — 72 bytes, align 8.
// ---------------------------------------------------------------------------

// Parameters union — 32 bytes (largest variant). We only access two variants:
// Read (for IRP_MJ_READ length/offset) and DeviceIoControl (for the IOCTL code).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct ParamsRead {
    pub Length: ULONG,
    pub Key: ULONG,
    pub Flags: ULONG,
    _pad: ULONG,
    pub ByteOffset: i64,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct ParamsDeviceIoControl {
    pub OutputBufferLength: ULONG,
    pub InputBufferLength: ULONG,
    pub IoControlCode: ULONG,
    _pad: ULONG,
    pub Type3InputBuffer: PVOID,
}

#[repr(C)]
pub union ParametersUnion {
    pub Read: ParamsRead,
    pub DeviceIoControl: ParamsDeviceIoControl,
    _bytes: [u8; 32],
}

#[repr(C)]
pub struct IoStackLocation {
    pub MajorFunction: UCHAR,                // 0
    pub MinorFunction: UCHAR,                // 1
    pub Flags: UCHAR,                        // 2
    pub Control: UCHAR,                      // 3
    _pad0: u32,                              // 4
    pub Parameters: ParametersUnion,         // 8 (32 bytes)
    pub DeviceObject: *mut DeviceObject,     // 40
    pub FileObject: PVOID,                   // 48 (PFILE_OBJECT — opaque)
    pub CompletionRoutine: PIO_COMPLETION_ROUTINE,  // 56
    pub Context: PVOID,                      // 64
}

const _: () = assert!(core::mem::size_of::<IoStackLocation>() == 72);
const _: () = assert!(core::mem::offset_of!(IoStackLocation, Parameters) == 8);
const _: () = assert!(core::mem::offset_of!(IoStackLocation, CompletionRoutine) == 56);
const _: () = assert!(core::mem::offset_of!(IoStackLocation, Context) == 64);

// ---------------------------------------------------------------------------
// IRP-stack helper functions — these are macros in NTDDK.H, so they are NOT
// exposed by wdk-sys. We reimplement them with the same semantics here.
// ---------------------------------------------------------------------------

/// `IoGetCurrentIrpStackLocation(irp)` -> IRP's current stack location pointer.
#[inline(always)]
pub unsafe fn IoGetCurrentIrpStackLocation(irp: *mut Irp) -> *mut IoStackLocation {
    (*irp).Tail.CurrentStackLocation
}

/// `IoGetNextIrpStackLocation(irp)` -> the slot used by the layer below ours.
#[inline(always)]
pub unsafe fn IoGetNextIrpStackLocation(irp: *mut Irp) -> *mut IoStackLocation {
    (*irp).Tail.CurrentStackLocation.sub(1)
}

/// `IoSkipCurrentIrpStackLocation(irp)` — forward our slot to the next layer
/// without copying. Used when we don't need a completion callback.
#[inline(always)]
pub unsafe fn IoSkipCurrentIrpStackLocation(irp: *mut Irp) {
    (*irp).CurrentLocation += 1;
    (*irp).Tail.CurrentStackLocation = (*irp).Tail.CurrentStackLocation.add(1);
}

/// `IoCopyCurrentIrpStackLocationToNext(irp)` — copy our slot into the next
/// layer's slot. Required before setting a completion routine.
#[inline(always)]
pub unsafe fn IoCopyCurrentIrpStackLocationToNext(irp: *mut Irp) {
    let next = IoGetNextIrpStackLocation(irp);
    let curr = IoGetCurrentIrpStackLocation(irp);
    // Copy bytes 0..36 (everything except CompletionRoutine/Context, which the
    // C macro deliberately skips so the next layer doesn't inherit our callback).
    core::ptr::copy_nonoverlapping(
        curr as *const u8,
        next as *mut u8,
        core::mem::offset_of!(IoStackLocation, CompletionRoutine),
    );
    (*next).Control = 0;
}

/// `IoSetCompletionRoutine(irp, routine, ctx, on_success, on_error, on_cancel)`
/// — populate the next-layer slot with a callback. Must be paired with
/// `IoCopyCurrentIrpStackLocationToNext` first.
pub const SL_INVOKE_ON_SUCCESS: UCHAR = 0x40;
pub const SL_INVOKE_ON_ERROR:   UCHAR = 0x80;
pub const SL_INVOKE_ON_CANCEL:  UCHAR = 0x20;
pub const SL_PENDING_RETURNED:  UCHAR = 0x01;

#[inline(always)]
pub unsafe fn IoSetCompletionRoutine(
    irp: *mut Irp,
    routine: PIO_COMPLETION_ROUTINE,
    context: PVOID,
    invoke_on_success: bool,
    invoke_on_error: bool,
    invoke_on_cancel: bool,
) {
    let next = IoGetNextIrpStackLocation(irp);
    (*next).CompletionRoutine = routine;
    (*next).Context = context;
    let mut control: UCHAR = 0;
    if invoke_on_success { control |= SL_INVOKE_ON_SUCCESS; }
    if invoke_on_error   { control |= SL_INVOKE_ON_ERROR; }
    if invoke_on_cancel  { control |= SL_INVOKE_ON_CANCEL; }
    (*next).Control = control;
}

/// `IoMarkIrpPending(irp)` — set SL_PENDING_RETURNED on the current stack
/// location. Required from a completion routine when the IRP came back with
/// PendingReturned set.
#[inline(always)]
pub unsafe fn IoMarkIrpPending(irp: *mut Irp) {
    let curr = IoGetCurrentIrpStackLocation(irp);
    (*curr).Control |= SL_PENDING_RETURNED;
}

/// `IoCallDriver(device, irp)` — forward IRP to the next driver. Computes
/// the dispatch routine from the next stack location's MajorFunction.
///
/// In C this is `IofCallDriver` (an exported function); we call it directly
/// since it IS exposed by wdk-sys.
#[inline(always)]
pub unsafe fn IoCallDriver(device: *mut DeviceObject, irp: *mut Irp) -> NTSTATUS {
    wdk_sys::ntddk::IofCallDriver(
        device as *mut wdk_sys::DEVICE_OBJECT,
        irp as *mut wdk_sys::IRP,
    )
}

/// `IoCompleteRequest(irp, priority_boost)` — terminate IRP, fire completion
/// routines from each stack frame, then return to caller of IoCallDriver.
#[inline(always)]
pub unsafe fn IoCompleteRequest(irp: *mut Irp, priority_boost: CCHAR) {
    wdk_sys::ntddk::IofCompleteRequest(irp as *mut wdk_sys::IRP, priority_boost);
}

// ---------------------------------------------------------------------------
// Pointer-cast helpers — make calls into wdk-sys functions less verbose
// when the function expects an opaque wdk_sys pointer.
// ---------------------------------------------------------------------------

#[inline(always)]
pub fn as_sys_driver(p: *mut DriverObject) -> *mut wdk_sys::DRIVER_OBJECT {
    p as *mut wdk_sys::DRIVER_OBJECT
}

#[inline(always)]
pub fn as_sys_device(p: *mut DeviceObject) -> *mut wdk_sys::DEVICE_OBJECT {
    p as *mut wdk_sys::DEVICE_OBJECT
}

#[inline(always)]
pub fn from_sys_driver(p: *mut wdk_sys::DRIVER_OBJECT) -> *mut DriverObject {
    p as *mut DriverObject
}

#[inline(always)]
pub fn from_sys_device(p: *mut wdk_sys::DEVICE_OBJECT) -> *mut DeviceObject {
    p as *mut DeviceObject
}

#[inline(always)]
pub fn from_sys_irp(p: *mut wdk_sys::IRP) -> *mut Irp {
    p as *mut Irp
}
