use std::cell::Cell;

use super::*;

#[test]
fn the_plan_follows_the_heap_and_the_ram() {
    let heap_bound = MemoryPolicy::plan(256 << 20, 0, false);
    assert_eq!(heap_bound.cache_size, 64 << 20);
    assert_eq!(heap_bound.decode_concurrency, 2);
    assert_eq!(heap_bound.decode_attempts, 2);
    assert_eq!(heap_bound.third_decode_memory, None);
    let large = |low_ram| MemoryPolicy::plan(1 << 29, 8 << 30, low_ram).third_decode_memory;
    assert_eq!((large(false), large(true)), (Some(1 << 30), None));
    assert_eq!(
        MemoryPolicy::plan(1 << 30, 4 << 30, false).cache_size,
        128 << 20
    );
    assert_eq!(
        MemoryPolicy::plan(1 << 30, 800 << 20, false).cache_size,
        100 << 20
    );
}

#[test]
fn an_entry_counts_between_one_byte_and_the_cache_size() {
    let policy = MemoryPolicy::plan(256 << 20, 0, false);
    assert_eq!(policy.entry_size(0), 1);
    assert_eq!(policy.entry_size(1000), 1000);
    assert_eq!(policy.entry_size(u64::MAX), policy.cache_size);
    let broken = MemoryPolicy {
        cache_size: 0,
        decode_concurrency: 1,
        third_decode_memory: None,
        decode_attempts: 1,
    };
    assert_eq!(broken.entry_size(5), 0);
}

#[test]
fn a_memory_failure_trims_and_retries_once() {
    let trimmed = Cell::new(0);
    let calls = Cell::new(0);
    let result = retry_after_trim(
        2,
        |error: &&str| *error == "memory",
        || trimmed.set(trimmed.get() + 1),
        || {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                Err("memory")
            } else {
                Ok(7)
            }
        },
    );
    assert_eq!(result, Ok(7));
    assert_eq!((calls.get(), trimmed.get()), (2, 1));
}

#[test]
fn the_last_failure_and_other_failures_are_returned_untrimmed() {
    let trimmed = Cell::new(0);
    let always: Result<(), &str> = retry_after_trim(
        2,
        |_| true,
        || trimmed.set(trimmed.get() + 1),
        || Err("memory"),
    );
    assert_eq!(always, Err("memory"));
    assert_eq!(trimmed.get(), 1);
    let other: Result<(), &str> = retry_after_trim(
        2,
        |error| *error == "memory",
        || panic!("no trim"),
        || Err("broken"),
    );
    assert_eq!(other, Err("broken"));
}
