//! Reader memory budgets, page completion counters and quota rules.

use crate::InvalidInput;

/// Download state of a page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageState {
    /// Not requested.
    None,
    /// Download in progress.
    Downloading,
    /// Successfully downloaded.
    Finished,
    /// Terminal failure.
    Failed,
}

/// Listener intent after a page transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageNotification {
    /// No page listener notification.
    None,
    /// Notify page success.
    Success,
    /// Notify page failure.
    Failure,
}

/// Gallery completion intent after a page transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageCompletion {
    /// No completion effect.
    None,
    /// Start the lazy archive job.
    Archive,
    /// Notify failed gallery completion.
    Failure,
}

/// Positive cache and decoder budgets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryBudget {
    /// Maximum cache bytes.
    pub cache_size: i32,
    /// The decodes that always may run at once.
    pub decode_concurrency: i32,
    /// The memory the decodes may take while one more than those runs;
    /// `None` when no further one may.
    pub third_decode_memory: Option<u64>,
    /// Total decode attempts, including the first.
    pub decode_attempts: i32,
}

/// Updated counters and effects after a page transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageTransition {
    /// Successfully downloaded pages.
    pub finished: i32,
    /// Terminal pages.
    pub downloaded: i32,
    /// Single-page listener intent.
    pub notification: PageNotification,
    /// Gallery completion intent.
    pub completion: PageCompletion,
}

/// The cache weight of an image: its allocation size clamped to
/// `1..=cache_size`, so an oversized page is still retained.
///
/// # Errors
/// Returns [`InvalidInput`] for a non-positive cache size.
#[allow(
    clippy::missing_panics_doc,
    reason = "clamping guarantees the signed conversion"
)]
pub fn image_entry_size(allocation_size: i64, cache_size: i32) -> Result<i32, InvalidInput> {
    if cache_size <= 0 {
        return Err(InvalidInput);
    }
    Ok(
        i32::try_from(allocation_size.clamp(1, i64::from(cache_size)))
            .expect("bounded cache entry"),
    )
}

/// A decode of a page no viewer holds starts only while fewer than this many
/// such decodes run, however many decodes may run.
pub const UNHELD_DECODES: usize = 2;

/// The decodes that run when the third one does.
const THREE_DECODES: u64 = 3;

/// The memory one decode takes at its peak, in bytes a pixel of its source.
const DECODE_BYTES_PER_PIXEL: u64 = 10;

/// Whether three decodes of sources of `pixels` pixels fit `memory` bytes.
#[must_use]
pub const fn three_decodes_fit(pixels: u64, memory: u64) -> bool {
    pixels.saturating_mul(DECODE_BYTES_PER_PIXEL * THREE_DECODES) <= memory
}

/// The budgets: the cache takes a quarter of the heap, at most an eighth of the
/// device RAM and at most 128 MiB. Decodes may take an eighth of the RAM with
/// a third one running, unless the device is a low-RAM one or its RAM is
/// unknown.
///
/// `app_max_memory` is the heap limit in bytes; `total_memory` is the device
/// RAM, or non-positive when unknown.
#[must_use]
#[allow(
    clippy::missing_panics_doc,
    reason = "clamping guarantees the signed cache conversion"
)]
pub fn memory_budget(app_max_memory: i64, total_memory: i64, low_ram: bool) -> MemoryBudget {
    let heap = (app_max_memory / 4).max(1);
    let device = if total_memory > 0 {
        total_memory / 8
    } else {
        heap
    };
    MemoryBudget {
        cache_size: i32::try_from(heap.min(device).clamp(1, 128 * 1024 * 1024))
            .expect("bounded cache"),
        decode_concurrency: 2,
        third_decode_memory: u64::try_from(total_memory / 8)
            .ok()
            .filter(|_| !low_ram && total_memory > 0),
        decode_attempts: 2,
    }
}

/// Reduces one page transition.
///
/// `pages` is the total page count; `finished` and `downloaded` are the
/// finished and terminal page counts before this transition.
///
/// # Errors
/// Returns [`InvalidInput`] for inconsistent counters.
pub fn page_transition(
    pages: i32,
    finished: i32,
    downloaded: i32,
    old_state: PageState,
    new_state: PageState,
) -> Result<PageTransition, InvalidInput> {
    if pages <= 0 || finished < 0 || finished > downloaded || downloaded > pages {
        return Err(InvalidInput);
    }
    let done = |state| matches!(state, PageState::Finished | PageState::Failed);
    let finished = finished + i32::from(new_state == PageState::Finished)
        - i32::from(old_state == PageState::Finished);
    let downloaded = downloaded + i32::from(done(new_state)) - i32::from(done(old_state));
    if finished < 0 || finished > downloaded || downloaded > pages {
        return Err(InvalidInput);
    }
    Ok(PageTransition {
        finished,
        downloaded,
        notification: match new_state {
            PageState::Failed => PageNotification::Failure,
            PageState::Finished => PageNotification::Success,
            _ => PageNotification::None,
        },
        completion: if downloaded != pages {
            PageCompletion::None
        } else if finished == pages {
            PageCompletion::Archive
        } else {
            PageCompletion::Failure
        },
    })
}

/// Whether the URL is exactly a known quota placeholder image, decided without
/// any network access.
#[must_use]
pub fn is_quota_placeholder(url: &str) -> bool {
    [
        "https://ehgt.org/g/509.gif",
        "https://ehgt.org/g/509s.gif",
        "https://exhentai.org/img/509.gif",
        "https://exhentai.org/img/509s.gif",
    ]
    .contains(&url)
}

/// Converts the stored speed exponent to KiB/second, rounding halves up. Level
/// three disables the low-speed watchdog and yields zero.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "float-to-int conversion saturates"
)]
pub fn speed_kib_per_second(level: i32) -> i32 {
    if level == 3 {
        0
    } else {
        2_f32.powi(level).round() as i32
    }
}

#[cfg(test)]
mod tests;
