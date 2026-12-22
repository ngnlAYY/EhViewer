//! Crash reports and the log capture.
//!
//! While the `save_crash_log` setting is on, a panic and an uncaught Java
//! exception write a report into the crash directory and the application's log
//! reaches the platform's logger; while it is off, neither does. Credentials never appear in either.
//!
//! - `report`: [`Reporter`], the report a failure writes.
//! - `logging`: [`LOG`], the logger with its switch.
//! - `redact`: the removal of credentials from text.

mod logging;
mod redact;
mod report;

use std::io;
use std::panic;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use ehviewer_locks::Locked;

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

/// Makes `reporter` the one failures write through, or none, and installs the
/// panic hook the first time. The hook writes a report while [`enabled`] and
/// then calls the hook that was installed before it.
pub fn install(reporter: Option<Reporter>) {
    *ACTIVE.locked() = reporter.map(Arc::new);
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            report(|reporter| reporter.save(&Failure::of(info)));
            previous(info);
        }));
    });
}

/// Writes the report of an uncaught Java exception on the thread `thread`
/// while [`enabled`].
pub fn record_exception(thread: &str, stack_trace: &str) {
    report(|reporter| reporter.save_exception(thread, stack_trace));
}

/// Writes through the installed reporter while [`enabled`]. A report that
/// cannot be written is dropped: the process is failing already.
fn report(save: impl FnOnce(&Reporter) -> io::Result<PathBuf>) {
    if enabled() {
        let reporter = ACTIVE.locked().clone();
        if let Some(reporter) = reporter {
            let _ = save(&reporter);
        }
    }
}
