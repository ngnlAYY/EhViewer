//! The RAM of the host.

use std::fs;
use std::path::Path;

/// Where Linux lists the memory of the host.
const MEMORY_INFO: &str = "/proc/meminfo";

/// The host's RAM in bytes, read from `/proc/meminfo`; -1 when it cannot be
/// read.
pub(super) fn total_bytes() -> i64 {
    total_bytes_in(Path::new(MEMORY_INFO))
}

fn total_bytes_in(path: &Path) -> i64 {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| mem_total_bytes(&text))
        .unwrap_or(-1)
}

/// The bytes of the `MemTotal: <number> kB` line of a memory listing.
fn mem_total_bytes(listing: &str) -> Option<i64> {
    listing.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name != "MemTotal" {
            return None;
        }
        let kibibytes = value.trim_start_matches([' ', '\t']).strip_suffix(" kB")?;
        kibibytes.parse::<i64>().ok()?.checked_mul(1024)
    })
}

#[cfg(test)]
mod tests;
