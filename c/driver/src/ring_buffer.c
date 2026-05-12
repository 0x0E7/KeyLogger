// ring_buffer.c — Spinlock-protected ring of KEYBOARD_INPUT_DATA records.
//
// Producer: read-completion routine (may run at DISPATCH_LEVEL).
// Consumer: log-writer worker thread (PASSIVE_LEVEL).
//
// Backed by NonPagedPoolNx because the producer cannot touch paged memory.

#include "common.h"

#define KLOG_RING_SIZE  4096                // power of two
#define KLOG_RING_MASK  (KLOG_RING_SIZE - 1)

struct _KLOG_RING {
    KSPIN_LOCK              Lock;
    ULONG                   Head;           // writer index
    ULONG                   Tail;           // reader index
    ULONG64                 Dropped;        // overflow counter
    KEYBOARD_INPUT_DATA     Data[KLOG_RING_SIZE];
};

NTSTATUS
KlogRingCreate(_Out_ PKLOG_RING *Ring)
{
    PKLOG_RING r = (PKLOG_RING)ExAllocatePool2(
        POOL_FLAG_NON_PAGED,
        sizeof(*r),
        KLOG_POOL_TAG
    );
    if (!r) {
        return STATUS_INSUFFICIENT_RESOURCES;
    }
    KeInitializeSpinLock(&r->Lock);
    r->Head = 0;
    r->Tail = 0;
    r->Dropped = 0;
    *Ring = r;
    return STATUS_SUCCESS;
}

VOID
KlogRingDestroy(_In_ PKLOG_RING Ring)
{
    ExFreePoolWithTag(Ring, KLOG_POOL_TAG);
}

BOOLEAN
KlogRingPush(_In_ PKLOG_RING Ring, _In_ PCKEYBOARD_INPUT_DATA Entry)
{
    KIRQL   oldIrql;
    BOOLEAN pushed;

    KeAcquireSpinLock(&Ring->Lock, &oldIrql);
    {
        ULONG nextHead = (Ring->Head + 1) & KLOG_RING_MASK;
        if (nextHead == Ring->Tail) {
            // Full — drop newest, preserve oldest unread data.
            Ring->Dropped++;
            pushed = FALSE;
        } else {
            Ring->Data[Ring->Head] = *Entry;
            Ring->Head = nextHead;
            pushed = TRUE;
        }
    }
    KeReleaseSpinLock(&Ring->Lock, oldIrql);

    return pushed;
}

ULONG
KlogRingDrain(
    _In_ PKLOG_RING                       Ring,
    _Out_writes_(MaxEntries) PKEYBOARD_INPUT_DATA Out,
    _In_ ULONG                            MaxEntries
)
{
    KIRQL oldIrql;
    ULONG written = 0;

    KeAcquireSpinLock(&Ring->Lock, &oldIrql);
    {
        while (written < MaxEntries && Ring->Head != Ring->Tail) {
            Out[written++] = Ring->Data[Ring->Tail];
            Ring->Tail = (Ring->Tail + 1) & KLOG_RING_MASK;
        }
    }
    KeReleaseSpinLock(&Ring->Lock, oldIrql);

    return written;
}

ULONG64
KlogRingDropped(_In_ PKLOG_RING Ring)
{
    KIRQL   oldIrql;
    ULONG64 v;

    KeAcquireSpinLock(&Ring->Lock, &oldIrql);
    v = Ring->Dropped;
    KeReleaseSpinLock(&Ring->Lock, oldIrql);

    return v;
}
