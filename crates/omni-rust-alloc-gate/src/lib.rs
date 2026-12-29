//! Isolated test-only [`GlobalAlloc`] counter for zero-allocation regression gates.
//!
//! This is the only crate in the workspace permitted to contain `unsafe` code
//! (solely for implementing [`GlobalAlloc`] on [`CountingAllocator`]).
//!
//! Consumers and integration tests install the allocator via:
//!
//! ```no_run
//! use omni_rust_alloc_gate::CountingAllocator;
//!
//! #[global_allocator]
//! static ALLOC: CountingAllocator = CountingAllocator;
//! ```
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static DEALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static REALLOC_COUNT: AtomicU64 = AtomicU64::new(0);

/// Serializes top-level `measure_allocs` windows so concurrent measurements
/// within the same process do not interleave their snapshots.
///
/// This mutex is never acquired inside [`GlobalAlloc`] methods, so allocator
/// hooks remain strictly lock-free and wait-free.
static MEASURE_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    /// Tracks nested `measure_allocs` calls on the current thread so re-entrant
    /// calls do not deadlock on `MEASURE_LOCK`. Never touched inside allocator hooks.
    static MEASURE_DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Snapshot of global allocator counters observed by [`CountingAllocator`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocStats {
    /// Number of successful `alloc` and `alloc_zeroed` calls.
    pub alloc_count: u64,
    /// Total bytes requested via `alloc`, `alloc_zeroed`, and positive `realloc` growth.
    pub alloc_bytes: u64,
    /// Number of `dealloc` calls.
    pub dealloc_count: u64,
    /// Number of successful `realloc` calls.
    pub realloc_count: u64,
}

impl AllocStats {
    /// Computes the saturating difference `self - earlier`.
    #[must_use]
    pub const fn saturating_sub(self, earlier: Self) -> Self {
        Self {
            alloc_count: self.alloc_count.saturating_sub(earlier.alloc_count),
            alloc_bytes: self.alloc_bytes.saturating_sub(earlier.alloc_bytes),
            dealloc_count: self.dealloc_count.saturating_sub(earlier.dealloc_count),
            realloc_count: self.realloc_count.saturating_sub(earlier.realloc_count),
        }
    }

    /// Returns `true` if no allocations or reallocations were recorded.
    #[must_use]
    pub const fn is_zero_alloc(self) -> bool {
        self.alloc_count == 0 && self.alloc_bytes == 0 && self.realloc_count == 0
    }
}

/// Pass-through global allocator wrapping [`System`] with atomic counters.
///
/// None of the [`GlobalAlloc`] methods allocate, lock, or touch thread-local
/// storage, eliminating allocator re-entrancy hazards.
pub struct CountingAllocator;

// SAFETY: Every method delegates directly to `std::alloc::System` with the exact
// invariants passed in by the caller and only performs wait-free relaxed atomic
// increments on static `AtomicU64` counters without allocating, locking, or accessing TLS.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Forwarded directly to `System::alloc` with caller-guaranteed `layout`.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Forwarded directly to `System::alloc_zeroed` with caller-guaranteed `layout`.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: Forwarded directly to `System::dealloc` with caller-guaranteed `ptr` and `layout`.
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: Forwarded directly to `System::realloc` with caller-guaranteed arguments.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            REALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            let growth = new_size.saturating_sub(layout.size()) as u64;
            if growth > 0 {
                ALLOC_BYTES.fetch_add(growth, Ordering::Relaxed);
            }
        }
        new_ptr
    }
}

/// Resets all global allocator counters to zero.
///
/// Acquires the internal measurement lock when called outside a `measure_allocs`
/// scope so concurrent `reset_counters` calls cannot corrupt an active measurement
/// window.
pub fn reset_counters() {
    let is_outermost = MEASURE_DEPTH
        .try_with(|depth| depth.get() == 0)
        .unwrap_or(true);
    let _lock_guard = if is_outermost {
        Some(
            MEASURE_LOCK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    } else {
        None
    };
    ALLOC_COUNT.store(0, Ordering::Release);
    ALLOC_BYTES.store(0, Ordering::Release);
    DEALLOC_COUNT.store(0, Ordering::Release);
    REALLOC_COUNT.store(0, Ordering::Release);
}

/// Reads a snapshot of the current global allocator counters.
#[must_use]
pub fn snapshot() -> AllocStats {
    AllocStats {
        alloc_count: ALLOC_COUNT.load(Ordering::Acquire),
        alloc_bytes: ALLOC_BYTES.load(Ordering::Acquire),
        dealloc_count: DEALLOC_COUNT.load(Ordering::Acquire),
        realloc_count: REALLOC_COUNT.load(Ordering::Acquire),
    }
}

struct DepthGuard;

impl Drop for DepthGuard {
    fn drop(&mut self) {
        let _ = MEASURE_DEPTH.try_with(|depth| {
            let current = depth.get();
            depth.set(current.saturating_sub(1));
        });
    }
}

/// Executes `f` and returns its output together with the allocator delta observed
/// while `f` ran.
///
/// Re-entrant calls on the same thread are safe and never deadlock on the
/// internal measurement lock.
pub fn measure_allocs<F, R>(f: F) -> (R, AllocStats)
where
    F: FnOnce() -> R,
{
    let is_outermost = MEASURE_DEPTH
        .try_with(|depth| {
            let current = depth.get();
            depth.set(current.saturating_add(1));
            current == 0
        })
        .unwrap_or(true);
    let _depth_guard = DepthGuard;

    let _lock_guard = if is_outermost {
        Some(
            MEASURE_LOCK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    } else {
        None
    };

    let before = snapshot();
    let result = f();
    let after = snapshot();
    (result, after.saturating_sub(before))
}

/// Executes `f` and returns an error if any allocation or reallocation occurred.
///
/// Error message formatting happens after the measurement window ends so it
/// cannot pollute the measured delta.
pub fn assert_zero_allocs<F, R>(label: &str, f: F) -> Result<R, String>
where
    F: FnOnce() -> R,
{
    let (result, stats) = measure_allocs(f);
    if stats.is_zero_alloc() {
        Ok(result)
    } else {
        Err(format!(
            "allocation gate '{label}' violated: alloc_count={}, alloc_bytes={}, realloc_count={}, dealloc_count={}",
            stats.alloc_count, stats.alloc_bytes, stats.realloc_count, stats.dealloc_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_stats_saturating_sub_and_zero_check() {
        let a = AllocStats {
            alloc_count: 2,
            alloc_bytes: 64,
            dealloc_count: 1,
            realloc_count: 0,
        };
        let b = AllocStats {
            alloc_count: 5,
            alloc_bytes: 128,
            dealloc_count: 4,
            realloc_count: 1,
        };
        let delta = b.saturating_sub(a);
        assert_eq!(delta.alloc_count, 3);
        assert_eq!(delta.alloc_bytes, 64);
        assert_eq!(delta.dealloc_count, 3);
        assert_eq!(delta.realloc_count, 1);
        assert!(!delta.is_zero_alloc());
        assert!(AllocStats::default().is_zero_alloc());
        assert_eq!(a.saturating_sub(b), AllocStats::default());
    }

    #[test]
    fn reentrant_measure_allocs_does_not_deadlock() {
        let (outer_val, _outer_stats) = measure_allocs(|| {
            let (inner_val, _inner_stats) = measure_allocs(|| 42u64);
            inner_val + 1
        });
        assert_eq!(outer_val, 43);
    }
}
