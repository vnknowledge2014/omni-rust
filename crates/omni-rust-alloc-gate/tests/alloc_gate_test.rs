//! Integration tests installing [`CountingAllocator`] as the global allocator.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::hint::black_box;

use omni_rust_alloc_gate::{
    CountingAllocator, assert_zero_allocs, measure_allocs, reset_counters, snapshot,
};

#[global_allocator]
static ALLOC: CountingAllocator = CountingAllocator;

#[test]
fn detects_vec_with_capacity_allocation() {
    let (len, stats) = measure_allocs(|| {
        let mut v: Vec<u8> = Vec::with_capacity(16);
        v.extend_from_slice(&[1, 2, 3, 4]);
        black_box(v.len())
    });

    assert_eq!(len, 4);
    assert!(
        stats.alloc_count >= 1,
        "expected alloc_count >= 1, got {}",
        stats.alloc_count
    );
    assert!(
        stats.alloc_bytes >= 16,
        "expected alloc_bytes >= 16, got {}",
        stats.alloc_bytes
    );
    assert!(
        stats.dealloc_count >= 1,
        "expected dealloc_count >= 1, got {}",
        stats.dealloc_count
    );
}

#[test]
fn confirms_zero_alloc_slice_summation() {
    let data: [u64; 32] = std::array::from_fn(|i| (i as u64) + 1);
    let (sum, stats) = measure_allocs(|| {
        let mut acc = 0u64;
        for &item in black_box(&data) {
            acc = acc.wrapping_add(item);
        }
        black_box(acc)
    });

    assert_eq!(sum, 32 * 33 / 2);
    assert_eq!(
        stats.alloc_count, 0,
        "unexpected alloc_count={}",
        stats.alloc_count
    );
    assert_eq!(
        stats.alloc_bytes, 0,
        "unexpected alloc_bytes={}",
        stats.alloc_bytes
    );
    assert_eq!(
        stats.realloc_count, 0,
        "unexpected realloc_count={}",
        stats.realloc_count
    );
}

#[test]
fn assert_zero_allocs_passes_for_in_place_and_fails_for_vec() {
    let mut buf = [10u32, 20, 30, 40];
    let total = assert_zero_allocs("in_place_sum", || {
        let mut s = 0u32;
        for x in black_box(&mut buf) {
            *x += 1;
            s += *x;
        }
        s
    });
    assert_eq!(total, Ok(104));

    let err = assert_zero_allocs("heap_vec", || {
        let v: Vec<u8> = black_box(Vec::with_capacity(32));
        v.capacity()
    });
    let msg = err.expect_err("heap allocation must violate zero-alloc gate");
    assert!(msg.contains("heap_vec"));
    assert!(msg.contains("alloc_count="));
}

#[test]
fn reset_and_snapshot_and_realloc_tracking() {
    reset_counters();
    let (_, stats) = measure_allocs(|| {
        let mut v: Vec<u8> = Vec::with_capacity(16);
        v.resize(128, 7u8);
        black_box(v.len())
    });
    assert!(stats.alloc_count >= 1);
    assert!(stats.realloc_count >= 1);
    assert!(stats.alloc_bytes >= 128);
    assert!(snapshot().alloc_count >= stats.alloc_count);
}

#[test]
fn nested_measure_allocs_reports_both_scopes() {
    let (res, outer) = measure_allocs(|| {
        let (inner_sum, inner) = measure_allocs(|| {
            let arr = [1u32, 2, 3, 4];
            arr.iter().copied().sum::<u32>()
        });
        assert_eq!(inner.alloc_count, 0);
        let v: Vec<u8> = black_box(Vec::with_capacity(24));
        (inner_sum, v.capacity())
    });
    assert_eq!(res, (10, 24));
    assert!(outer.alloc_count >= 1);
    assert!(outer.alloc_bytes >= 24);
}
