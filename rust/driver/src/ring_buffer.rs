// Lock-protected ring buffer for KEYBOARD_INPUT_DATA records.
//
// Producer: read-completion routine (may run at DISPATCH_LEVEL).
// Consumer: log-writer worker thread (PASSIVE_LEVEL).
//
// All memory backing this struct lives in NonPagedPoolNx — the allocation
// happens in DriverEntry. Push/pop run under a KSPIN_LOCK because the
// completion routine may execute at DISPATCH_LEVEL where blocking
// synchronization (FAST_MUTEX, KMUTEX with timeout) is illegal.

use core::mem::MaybeUninit;
use wdk_sys::{ntddk::*, KIRQL, KSPIN_LOCK};

use crate::wdm::KEYBOARD_INPUT_DATA;

/// Power of two — `& (RING_SIZE - 1)` works as the modulus.
pub const RING_SIZE: usize = 4096;
const RING_MASK: usize = RING_SIZE - 1;

#[repr(C)]
pub struct RingBuffer {
    lock: KSPIN_LOCK,
    /// Writer index. Always points to the next free slot.
    head: usize,
    /// Reader index. Equal to `head` when empty.
    tail: usize,
    /// Count of records discarded due to overflow. Lifetime counter — does
    /// not reset between START/STOP cycles.
    pub dropped: u64,
    data: [MaybeUninit<KEYBOARD_INPUT_DATA>; RING_SIZE],
}

impl RingBuffer {
    pub unsafe fn init(&mut self) {
        KeInitializeSpinLock(&mut self.lock);
        self.head = 0;
        self.tail = 0;
        self.dropped = 0;
    }

    /// Push a single record. Caller must NOT hold the lock.
    /// Returns true if pushed, false if dropped due to overflow.
    pub unsafe fn push(&mut self, entry: &KEYBOARD_INPUT_DATA) -> bool {
        let old_irql: KIRQL = KeAcquireSpinLockRaiseToDpc(&mut self.lock);

        let next_head = (self.head + 1) & RING_MASK;
        let pushed = if next_head == self.tail {
            self.dropped = self.dropped.wrapping_add(1);
            false
        } else {
            self.data[self.head].write(*entry);
            self.head = next_head;
            true
        };

        KeReleaseSpinLock(&mut self.lock, old_irql);
        pushed
    }

    /// Drain up to `out.len()` entries into `out`. Returns the number written.
    /// Caller must NOT hold the lock.
    pub unsafe fn drain(&mut self, out: &mut [MaybeUninit<KEYBOARD_INPUT_DATA>]) -> usize {
        let old_irql: KIRQL = KeAcquireSpinLockRaiseToDpc(&mut self.lock);

        let mut written = 0;
        while written < out.len() && self.head != self.tail {
            out[written].write(self.data[self.tail].assume_init_read());
            self.tail = (self.tail + 1) & RING_MASK;
            written += 1;
        }

        KeReleaseSpinLock(&mut self.lock, old_irql);
        written
    }
}
