//! Crash reports and the log capture.
//!
//! While the `save_crash_log` setting is on, a panic writes a report into the
//! crash directory and the application's log reaches the platform's logger;
//! while it is off, neither does. Credentials never appear in either.
//!
//! - `report`: [`Reporter`], the report a failure writes.
//! - `logging`: [`LOG`], the logger with its switch.
//! - `redact`: the removal of credentials from text.

mod logging;
mod redact;
mod report;

use std::panic;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, PoisonError};

pub use logging::{LOG, Stderr, Switch, install as install_log};
pub use redact::redact;
pub use report::{Failure, Info, Memory, Reporter, human_readable_byte_count, render};

static SAVE: AtomicBool = AtomicBool::new(true);
static ACTIVE: Mutex<Option<Arc<Reporter>>> = Mutex::new(None);
static HOOK: Once = Once::new();

/// Turns the reports and the log capture on or off.
pub fn set_enabled(enabled: bool) {
    SAVE.store(enabled, Ordering::SeqCst);
    LOG.set_on(enabled);
}

/// Whether reports are written and the log is captured.
#[must_use]
pub fn enabled() -> bool {
    SAVE.load(Ordering::SeqCst)
}

/// Makes `reporter` the one panics write through, or none, and installs the
/// panic hook the first time. The hook writes a report while [`enabled`] and
/// then calls the hook that was installed before it.
pub fn install(reporter: Option<Reporter>) {
    *ACTIVE.lock().unwrap_or_else(PoisonError::into_inner) = reporter.map(Arc::new);
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if enabled() {
                let reporter = ACTIVE
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                if let Some(reporter) = reporter {
                    let _ = reporter.save(&Failure::of(info));
                }
            }
            previous(info);
        }));
    });
}
