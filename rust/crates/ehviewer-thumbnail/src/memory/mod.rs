//! How much memory the UI's cache of decoded images may use.

/// The share of the application's memory class the cache may fill.
const STANDARD_SHARE: f64 = 0.25;
/// The share on a device that reports low RAM.
const LOW_RAM_SHARE: f64 = 0.15;
/// The memory class assumed when the device does not report one.
const DEFAULT_MEMORY_CLASS: u64 = 256 * 1024 * 1024;

/// How many bytes of decoded images the UI's cache holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryBudget {
    /// The limit, in bytes.
    pub bytes: u64,
}

impl MemoryBudget {
    /// A quarter of `memory_class_bytes`, the heap the application may use
    /// (256 MiB when it is non-positive); 15% on a device with low RAM.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the share of a byte count is a float product rounded down"
    )]
    pub fn plan(memory_class_bytes: i64, low_ram: bool) -> Self {
        let class = u64::try_from(memory_class_bytes)
            .ok()
            .filter(|class| *class > 0)
            .unwrap_or(DEFAULT_MEMORY_CLASS);
        let share = if low_ram {
            LOW_RAM_SHARE
        } else {
            STANDARD_SHARE
        };
        Self {
            bytes: (share * class as f64) as u64,
        }
    }
}

#[cfg(test)]
mod tests;
