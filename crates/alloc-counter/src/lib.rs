use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Global allocation counter for the hot path.
/// Incremented on every allocation, decremented on deallocation.
pub static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
pub static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
pub static DEALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
pub static DEALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

/// Whether we're currently in the hot path (tracking enabled).
static mut HOT_PATH_ACTIVE: bool = false;

pub fn hot_path_enter() {
    unsafe { HOT_PATH_ACTIVE = true };
}

pub fn hot_path_exit() {
    unsafe { HOT_PATH_ACTIVE = false };
}

pub fn hot_path_active() -> bool {
    unsafe { HOT_PATH_ACTIVE }
}

pub fn reset_counters() {
    ALLOC_COUNT.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    DEALLOC_COUNT.store(0, Ordering::Relaxed);
    DEALLOC_BYTES.store(0, Ordering::Relaxed);
}

pub fn current_allocations() -> usize {
    ALLOC_COUNT.load(Ordering::Relaxed) - DEALLOC_COUNT.load(Ordering::Relaxed)
}

pub fn current_bytes() -> usize {
    ALLOC_BYTES.load(Ordering::Relaxed) - DEALLOC_BYTES.load(Ordering::Relaxed)
}

struct TrackingAllocator;

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if HOT_PATH_ACTIVE && !ptr.is_null() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if HOT_PATH_ACTIVE {
            DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            DEALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static GLOBAL: TrackingAllocator = TrackingAllocator;