//! The application's log, switched on and off by one setting.

use std::io::Write as _;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use log::{Level, LevelFilter, Log, Metadata, Record};

use super::redact::redact;

/// The application's logger: it passes records to the platform's logger
/// while it is on, with credentials removed from their text.
///
/// Records of the application's own crates pass at every level; those of
/// other crates pass from warnings up.
pub struct Switch {
    on: AtomicBool,
    platform: OnceLock<Box<dyn Log>>,
}

/// The application's logger.
pub static LOG: Switch = Switch::new();

impl Switch {
    /// A switch that is on and has no platform logger.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            on: AtomicBool::new(true),
            platform: OnceLock::new(),
        }
    }

    /// Sets the platform logger the records go to; the first one stays.
    /// Returns whether it was set.
    pub fn set_platform(&self, platform: Box<dyn Log>) -> bool {
        self.platform.set(platform).is_ok()
    }

    /// Turns the log on or off, and the level the `log` macros pass with it.
    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::SeqCst);
        log::set_max_level(if on {
            LevelFilter::Trace
        } else {
            LevelFilter::Off
        });
    }

    /// Whether the log is on.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    fn passes(&self, metadata: &Metadata<'_>) -> bool {
        self.is_on()
            && (metadata.level() <= Level::Warn || metadata.target().starts_with("ehviewer"))
    }
}

impl Default for Switch {
    fn default() -> Self {
        Self::new()
    }
}

impl Log for Switch {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.passes(metadata) && self.platform.get().is_some_and(|log| log.enabled(metadata))
    }

    fn log(&self, record: &Record<'_>) {
        if !self.passes(record.metadata()) {
            return;
        }
        if let Some(platform) = self.platform.get() {
            let message = redact(&record.args().to_string());
            platform.log(
                &Record::builder()
                    .args(format_args!("{message}"))
                    .level(record.level())
                    .target(record.target())
                    .module_path(record.module_path())
                    .file(record.file())
                    .line(record.line())
                    .build(),
            );
        }
    }

    fn flush(&self) {
        if let Some(platform) = self.platform.get() {
            platform.flush();
        }
    }
}

/// A platform logger that writes `LEVEL target: message` lines to standard
/// error.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stderr;

impl Log for Stderr {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        let _ = writeln!(
            std::io::stderr().lock(),
            "{} {}: {}",
            record.level(),
            record.target(),
            record.args()
        );
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

/// Makes [`LOG`] the process's logger over `platform`; the logger and the
/// platform logger that are set first stay.
pub fn install(platform: Box<dyn Log>) {
    LOG.set_platform(platform);
    // A logger that is already set stays; the switch is then not the logger.
    let _ = log::set_logger(&LOG);
    LOG.set_on(LOG.is_on());
}

#[cfg(test)]
mod tests;
