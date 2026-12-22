//! How many decoded pages are kept, by what measure, and how a decode that
//! runs out of memory is retried.

mod cache;

pub(crate) use cache::{PageCache, Removal};
use ehviewer_domain::reader_policy::{image_entry_size, memory_budget};

/// The cache size and decoder limits derived from the device's memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryPolicy {
    /// The bytes of decoded pages the cache keeps.
    pub cache_size: usize,
    /// The decodes that run at once.
    pub decode_concurrency: usize,
    /// The decode attempts per page, the first included.
    pub decode_attempts: usize,
}

impl MemoryPolicy {
    /// The policy of a device with `app_max_memory` bytes of heap and
    /// `total_memory` bytes of RAM (non-positive when unknown): a quarter of
    /// the heap, at most an eighth of the RAM and at most 128 MiB.
    #[must_use]
    pub fn plan(app_max_memory: i64, total_memory: i64) -> Self {
        let budget = memory_budget(app_max_memory, total_memory);
        let positive = |value: i32| usize::try_from(value).unwrap_or(1).max(1);
        Self {
            cache_size: positive(budget.cache_size),
            decode_concurrency: positive(budget.decode_concurrency),
            decode_attempts: positive(budget.decode_attempts),
        }
    }

    /// The bytes one image counts for in the cache: its allocation, at least
    /// one and at most the cache size, so one oversized page still fits.
    #[must_use]
    pub fn entry_size(&self, allocation_size: u64) -> usize {
        let cache = i32::try_from(self.cache_size).unwrap_or(i32::MAX);
        let allocation = i64::try_from(allocation_size).unwrap_or(i64::MAX);
        image_entry_size(allocation, cache)
            .ok()
            .and_then(|size| usize::try_from(size).ok())
            .unwrap_or(self.cache_size)
    }
}

/// Runs `attempt` up to `attempts` times; after a failure `is_memory` accepts,
/// `trim` frees cached images before the next try. Other failures and the
/// last failure are returned.
///
/// # Errors
/// The error of the last attempt.
pub(crate) fn retry_after_trim<T, E>(
    attempts: usize,
    is_memory: impl Fn(&E) -> bool,
    mut trim: impl FnMut(),
    mut attempt: impl FnMut() -> Result<T, E>,
) -> Result<T, E> {
    let mut remaining = attempts.max(1);
    loop {
        remaining -= 1;
        match attempt() {
            Err(error) if remaining > 0 && is_memory(&error) => trim(),
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests;
