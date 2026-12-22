//! The crash report: what a failure writes to a file.

use std::any::Any;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::panic::{Location, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ehviewer_data::clock::{Clock, format_file_time};

use super::redact::redact;
use crate::services::build::Build;
use crate::services::environment::Package;

const UNITS: &str = "KMGTPE";

/// What failed in a panic, with credentials removed from its message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Failure {
    /// The panic message.
    pub message: String,
    /// Where it happened, `file:line:column`.
    pub location: Option<String>,
    /// The name of the thread, or `<unnamed>`.
    pub thread: String,
    /// The captured backtrace.
    pub backtrace: String,
}

impl Failure {
    /// The failure a panic hook is told about.
    #[must_use]
    pub fn of(info: &PanicHookInfo<'_>) -> Self {
        Self::new(info.payload(), info.location())
    }

    /// The failure of a panic with `payload` at `location`.
    #[must_use]
    pub fn new(payload: &(dyn Any + Send), location: Option<&Location<'_>>) -> Self {
        let message = payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "Box<dyn Any>".to_owned());
        Self {
            message: redact(&message),
            location: location.map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            }),
            thread: std::thread::current()
                .name()
                .unwrap_or("<unnamed>")
                .to_owned(),
            backtrace: std::backtrace::Backtrace::force_capture().to_string(),
        }
    }
}

/// The memory the report lists, in bytes; negative when unknown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Memory {
    /// What the process holds in RAM.
    pub allocated: i64,
    /// What the process holds in data pages.
    pub native: i64,
    /// The most the heap may grow to.
    pub max: i64,
    /// The device's RAM.
    pub total: i64,
}

impl Memory {
    /// The memory of this process, with the device's `max` and `total`.
    #[must_use]
    pub fn of_process(max: i64, total: i64) -> Self {
        let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
        Self {
            allocated: status_bytes(&status, "VmRSS"),
            native: status_bytes(&status, "VmData"),
            max,
            total,
        }
    }
}

/// The bytes of the `key` line of a `/proc/<pid>/status` text, or -1.
fn status_bytes(status: &str, key: &str) -> i64 {
    status
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
        .and_then(|rest| rest.trim().strip_suffix("kB")?.trim().parse::<i64>().ok())
        .map_or(-1, |kib| kib.saturating_mul(1024))
}

/// `bytes` as `1023 B`, `1.5 KiB`, `2.0 MiB` and so on.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "a rounded display value; precision beyond a tenth is not shown"
)]
pub fn human_readable_byte_count(bytes: i64) -> String {
    let mut exponent = None::<usize>;
    let mut value = bytes as f64;
    while value >= 1024.0 && exponent.is_none_or(|exponent| exponent < UNITS.len() - 1) {
        exponent = Some(exponent.map_or(0, |exponent| exponent + 1));
        value /= 1024.0;
    }
    match exponent {
        None => format!("{bytes} B"),
        Some(exponent) => format!("{value:.1} {}iB", &UNITS[exponent..=exponent]),
    }
}

/// What the device and the application report about themselves.
#[derive(Clone, Debug)]
pub struct Info {
    package: Package,
    device: String,
    max_memory: i64,
    total_memory: i64,
}

impl Info {
    /// The facts of `package` on a device whose `Build` fields are
    /// `device`, with the heap limit and RAM of `memory`.
    #[must_use]
    pub fn new(package: Package, device: String, memory: (i64, i64)) -> Self {
        Self {
            package,
            device,
            max_memory: memory.0,
            total_memory: memory.1,
        }
    }

    /// The package and device sections, with the memory of this process.
    #[must_use]
    pub fn render(&self) -> String {
        self.render_with(Memory::of_process(self.max_memory, self.total_memory))
    }

    fn render_with(&self, memory: Memory) -> String {
        let build = Build::current();
        format!(
            "======== PackageInfo ========\n\
             PackageName={}\n\
             VersionName={}\n\
             VersionCode={}\n\
             CommitSha={}\n\
             CommitTime={}\n\n\
             ======== DeviceInfo ========\n\
             {}\n\
             MEMORY={}\n\
             MEMORY_NATIVE={}\n\
             MEMORY_MAX={}\n\
             MEMORY_TOTAL={}\n\n",
            self.package.name,
            self.package.version_name,
            self.package.version_code,
            build.commit_sha,
            build.commit_time,
            self.device,
            human_readable_byte_count(memory.allocated),
            human_readable_byte_count(memory.native),
            human_readable_byte_count(memory.max),
            human_readable_byte_count(memory.total),
        )
    }
}

/// The text of a panic's report written at `time` (see `format_file_time`).
#[must_use]
pub fn render(time: &str, info: &Info, memory: Memory, failure: &Failure) -> String {
    let mut text = format!(
        "{}thread '{}' panicked",
        heading(time, info, memory),
        failure.thread,
    );
    if let Some(location) = &failure.location {
        let _ = write!(text, " at {location}");
    }
    let _ = write!(text, ":\n{}\n{}\n\n", failure.message, failure.backtrace);
    text
}

/// The text of the report of an exception that ended the Java thread
/// `thread`, with credentials removed from its stack trace.
fn render_exception(
    time: &str,
    info: &Info,
    memory: Memory,
    thread: &str,
    stack_trace: &str,
) -> String {
    format!(
        "{}thread '{thread}' threw:\n{}\n\n",
        heading(time, info, memory),
        redact(stack_trace),
    )
}

/// What every report starts with, up to the description of the failure.
fn heading(time: &str, info: &Info, memory: Memory) -> String {
    format!(
        "TIME={time}\n\n{}======== CrashInfo ========\n",
        info.render_with(memory),
    )
}

/// Writes crash reports into one directory.
pub struct Reporter {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
    info: Info,
}

impl Reporter {
    /// A reporter that writes into `directory`, naming files by the time of
    /// `clock`.
    #[must_use]
    pub fn new(
        directory: PathBuf,
        clock: Arc<dyn Clock>,
        package: Package,
        device_info: String,
        memory: (i64, i64),
    ) -> Self {
        Self {
            directory,
            clock,
            info: Info::new(package, device_info, memory),
        }
    }

    /// Writes `crash-<yyyy-MM-dd-HH-mm-ss-SSS>.log` for `failure` and returns
    /// its path. A report that cannot be written completely is removed.
    ///
    /// # Errors
    /// Any failure to create the directory or the file.
    pub fn save(&self, failure: &Failure) -> io::Result<PathBuf> {
        self.write(|time, memory| render(time, &self.info, memory, failure))
    }

    /// Writes the report of an uncaught Java exception as [`Reporter::save`]
    /// writes a panic's.
    ///
    /// # Errors
    /// Any failure to create the directory or the file.
    pub fn save_exception(&self, thread: &str, stack_trace: &str) -> io::Result<PathBuf> {
        self.write(|time, memory| render_exception(time, &self.info, memory, thread, stack_trace))
    }

    fn write(&self, text: impl FnOnce(&str, Memory) -> String) -> io::Result<PathBuf> {
        let time = format_file_time(&*self.clock, self.clock.now_millis());
        fs::create_dir_all(&self.directory)?;
        let path = self.directory.join(format!("crash-{time}.log"));
        let text = text(
            &time,
            Memory::of_process(self.info.max_memory, self.info.total_memory),
        );
        write_whole(&path, &text)?;
        Ok(path)
    }
}

fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    fs::write(path, text).inspect_err(|_| {
        let _ = fs::remove_file(path);
    })
}

#[cfg(test)]
mod tests;
