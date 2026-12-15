//! The log of the whole device.

use std::io;

/// The platform's log of the device, from which a log dump takes what the
/// application and the system wrote.
pub trait SystemLog: Send + Sync {
    /// Writes the log as it is now to `out`.
    ///
    /// # Errors
    /// The failure to read the log or to write `out`.
    fn dump(&self, out: &mut dyn io::Write) -> io::Result<()>;
}
