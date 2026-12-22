//! The report of an exception no Java or Kotlin code caught.

use crate::services::crash;

/// Writes the crash report of an exception that ends the thread `thread`:
/// `stack_trace` with its causes, credentials removed. Nothing is written while
/// the `save_crash_log` setting is off or before the services start.
#[uniffi::export]
#[allow(
    clippy::needless_pass_by_value,
    reason = "UniFFI passes the strings by value"
)]
pub fn record_crash(thread: String, stack_trace: String) {
    crash::record_exception(&thread, &stack_trace);
}
