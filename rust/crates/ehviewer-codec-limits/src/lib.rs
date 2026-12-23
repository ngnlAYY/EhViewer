//! Application-owned, thread-scoped dictionary and metadata allocation limits.
//! Outside a scope, codec behavior is unchanged; bounds never leak to other readers.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

std::thread_local! {
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "Pinned Android macro expansion warns despite the explicit const initializer"
        )
    )]
    static LIMITS: Cell<(usize, u64)> = const { Cell::new((usize::MAX, u64::MAX)) };
    #[cfg_attr(target_os = "android", allow(clippy::missing_const_for_thread_local, reason = "Const Android TLS fallback expansion"))]
    static BUDGET: RefCell<Option<Arc<AllocationState>>> = const { RefCell::new(None) };
}

/// Run decoding with dictionary and XZ-index bounds, restoring the prior limits on return and
/// unwind. The limits are thread-local, and a nested call can only tighten them.
pub fn with_decoder_limits<T>(
    dictionary_bytes: usize,
    index_records: u64,
    operation: impl FnOnce() -> T,
) -> T {
    struct Restore((usize, u64));
    impl Drop for Restore {
        fn drop(&mut self) {
            LIMITS.with(|limits| limits.set(self.0));
        }
    }
    let previous = LIMITS.with(|limits| {
        let old = limits.get();
        limits.set((old.0.min(dictionary_bytes), old.1.min(index_records)));
        old
    });
    let _restore = Restore(previous);
    operation()
}

/// Reject a dictionary or `PPMd` model before allocating its declared capacity.
///
/// # Errors
/// Returns `OutOfMemory` when the active thread limit would be exceeded.
pub fn check_dictionary(size: usize) -> std::io::Result<()> {
    if LIMITS.with(|limits| size > limits.get().0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::OutOfMemory,
            "archive decoder dictionary exceeds memory limit",
        ));
    }
    Ok(())
}

/// Reject oversized XZ indexes before reserving their entry table.
///
/// # Errors
/// Returns `OutOfMemory` when the active thread record limit would be exceeded.
pub fn check_index(records: u64) -> std::io::Result<()> {
    if LIMITS.with(|limits| records > limits.get().1) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::OutOfMemory,
            "archive XZ index exceeds entry limit",
        ));
    }
    Ok(())
}

struct AllocationState {
    limit: usize,
    used: AtomicUsize,
}

/// A heap budget shared by the decoders of one operation, across threads.
/// A [`DictionaryReservation`] gives its bytes back when dropped; what
/// [`charge_allocation`] takes stays taken for as long as the budget lives.
#[derive(Clone)]
pub struct AllocationBudget(Arc<AllocationState>);

impl AllocationBudget {
    /// A budget of `limit` bytes; nothing is allocated for it.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self(Arc::new(AllocationState {
            limit,
            used: AtomicUsize::new(0),
        }))
    }

    /// Run with this budget. An existing outer budget remains authoritative.
    /// A [`DictionaryReservation`] made inside keeps its charge until it is dropped.
    pub fn run<T>(&self, operation: impl FnOnce() -> T) -> T {
        struct Restore(Option<Arc<AllocationState>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                BUDGET.with(|budget| *budget.borrow_mut() = self.0.take());
            }
        }
        let previous = BUDGET.with(|budget| {
            let previous = budget.borrow().clone();
            if previous.is_none() {
                *budget.borrow_mut() = Some(Arc::clone(&self.0));
            }
            previous
        });
        let _restore = Restore(previous);
        operation()
    }
}

/// Owns one decoder's memory credit until its dictionary/model is destroyed.
pub struct DictionaryReservation {
    state: Option<Arc<AllocationState>>,
    size: usize,
}

impl Drop for DictionaryReservation {
    fn drop(&mut self) {
        if let Some(state) = &self.state {
            state.used.fetch_sub(self.size, Ordering::Relaxed);
        }
    }
}

/// Check per-decoder bounds and reserve shared credit before allocating.
///
/// # Errors
/// Returns `OutOfMemory` if per-decoder or aggregate memory would exceed its budget.
pub fn reserve_dictionary(size: usize) -> std::io::Result<DictionaryReservation> {
    check_dictionary(size)?;
    let state = BUDGET.with(|budget| budget.borrow().clone());
    if let Some(state) = &state {
        state
            .used
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current
                    .checked_add(size)
                    .filter(|used| *used <= state.limit)
            })
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::OutOfMemory,
                    "nested archive decoder memory limit exceeded",
                )
            })?;
    }
    Ok(DictionaryReservation { state, size })
}

/// Charge cumulative codec allocation work to the active budget before allocation.
/// Caller uses a fresh budget per operation and drops decoded temporary state before
/// returning. Conservative cumulative accounting never understates live heap.
///
/// # Errors
/// Returns `OutOfMemory` for size overflow, per-allocation or cumulative budget failure.
pub fn charge_allocation(size: usize) -> std::io::Result<()> {
    check_dictionary(size)?;
    BUDGET.with(|budget| {
        if let Some(state) = budget.borrow().as_ref() {
            state
                .used
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                    current
                        .checked_add(size)
                        .filter(|used| *used <= state.limit)
                })
                .map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::OutOfMemory,
                        "codec allocation budget exceeded",
                    )
                })?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests;
