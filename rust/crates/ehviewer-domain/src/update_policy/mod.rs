//! Update eligibility and release selection.
//!
//! The caller owns HTTP, credentials and persistence. This module decides when
//! an update check is due, which published binary fits the device, and whether
//! the latest release or build differs from the installed one.

use std::fmt;

/// Inclusive minimum epoch second of a supported instant.
pub const MIN_SECOND: i64 = -31_557_014_167_219_200;
/// Inclusive maximum epoch second of a supported instant.
pub const MAX_SECOND: i64 = 31_556_889_864_403_199;

/// Number of leading UTF-16 code units of a workflow SHA that identify a build.
const SHORT_SHA_UNITS: usize = 7;
/// The ABI names a binary can carry; any other device ABI selects the universal binary.
const SUPPORTED_ABIS: [&str; 3] = ["arm64-v8a", "x86_64", "armeabi-v7a"];
/// The ABI part of the universal binary's name.
const UNIVERSAL_ABI: &str = "universal";
const SECONDS_PER_DAY: i128 = 86_400;

/// Why a decision is unavailable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The clock reading is outside the supported instants.
    InvalidClock,
    /// The observed predicate results do not form a valid evaluation prefix.
    InvalidObservations,
    /// The release has no assets.
    EmptyRelease,
    /// The workflow run has no artifacts.
    EmptyArtifacts,
    /// No successful workflow run is available.
    EmptyWorkflows,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidClock => "Invalid update clock",
            Self::InvalidObservations => "Invalid update predicate observations",
            Self::EmptyRelease => "No update release assets available",
            Self::EmptyArtifacts => "No update workflow artifacts available",
            Self::EmptyWorkflows => "No successful update workflow runs available",
        })
    }
}

impl std::error::Error for Error {}

/// A clock reading.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Instant {
    /// Epoch seconds, within [`MIN_SECOND`]..=[`MAX_SECOND`].
    pub seconds: i64,
    /// Nanoseconds within the second, below one billion.
    pub nanos: u32,
}

/// The build being updated: its flavor and the device's ABI preference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Build<'a, S> {
    /// Case-sensitive build flavor substring.
    pub flavor: &'a str,
    /// The device's ABIs in preference order; only the first one participates.
    pub abis: &'a [S],
}

/// Whether the latest release or build differs from the installed one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Comparison {
    /// The installed version or SHA is identical.
    NoUpdate,
    /// The versions differ; this never implies a `SemVer` ordering.
    Candidate,
}

/// Whether an update check is due.
///
/// A forced check is always due. Otherwise a check is due when the interval is
/// not zero and `now` is strictly after `last_seconds` plus the signed
/// `interval_days`. Instants and day offsets saturate at the supported range,
/// never wrap; a stored time beyond the range counts as the range's end.
///
/// # Errors
/// Returns [`Error::InvalidClock`] when `now` is outside the supported instants.
pub fn check_due(
    now: Instant,
    last_seconds: i64,
    interval_days: i32,
    force: bool,
) -> Result<bool, Error> {
    if !(MIN_SECOND..=MAX_SECOND).contains(&now.seconds) || now.nanos >= 1_000_000_000 {
        return Err(Error::InvalidClock);
    }
    let last = clamp_instant(i128::from(last_seconds), 0);
    let threshold = clamp_instant(
        i128::from(last.0) + i128::from(interval_days) * SECONDS_PER_DAY,
        last.1,
    );
    Ok(force || (interval_days != 0 && (now.seconds, now.nanos) > threshold))
}

fn clamp_instant(seconds: i128, nanos: u32) -> (i64, u32) {
    if seconds < i128::from(MIN_SECOND) {
        (MIN_SECOND, 0)
    } else if seconds > i128::from(MAX_SECOND) {
        (MAX_SECOND, 999_999_999)
    } else {
        (
            i64::try_from(seconds).expect("bounded Instant seconds"),
            nanos,
        )
    }
}

impl<S: AsRef<str>> Build<'_, S> {
    /// Whether the binary `name` contains the flavor and the device's ABI.
    ///
    /// Only the first ABI is considered; an ABI without a dedicated binary
    /// selects the universal one.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        let abi = self.abis.first().map_or(UNIVERSAL_ABI, AsRef::as_ref);
        let abi = if SUPPORTED_ABIS.contains(&abi) {
            abi
        } else {
            UNIVERSAL_ABI
        };
        name.contains(self.flavor) && name.contains(abi)
    }
}

/// The order in which release assets are evaluated: the server's order.
///
/// # Errors
/// Returns [`Error::EmptyRelease`] when there are no assets.
pub fn release_order(count: usize) -> Result<Vec<usize>, Error> {
    if count == 0 {
        Err(Error::EmptyRelease)
    } else {
        Ok((0..count).collect())
    }
}

/// The order in which workflow artifacts are evaluated: stable by name,
/// comparing UTF-16 code units, so duplicate names keep their source order.
///
/// # Errors
/// Returns [`Error::EmptyArtifacts`] when there are no artifacts.
pub fn artifact_order<S: AsRef<str>>(names: &[S]) -> Result<Vec<usize>, Error> {
    if names.is_empty() {
        return Err(Error::EmptyArtifacts);
    }
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by(|&left, &right| {
        names[left]
            .as_ref()
            .encode_utf16()
            .cmp(names[right].as_ref().encode_utf16())
    });
    Ok(order)
}

/// The release asset to download: the first in server order that fits the
/// build, else the first asset.
///
/// # Errors
/// Returns [`Error::EmptyRelease`] when there are no assets.
pub fn select_release<S: AsRef<str>, A: AsRef<str>>(
    names: &[S],
    build: &Build<'_, A>,
) -> Result<usize, Error> {
    let order = release_order(names.len())?;
    Ok(first_fitting(&order, names, build))
}

/// The workflow artifact to download: the first in name order that fits the
/// build, else the first artifact in name order.
///
/// # Errors
/// Returns [`Error::EmptyArtifacts`] when there are no artifacts.
pub fn select_artifact<S: AsRef<str>, A: AsRef<str>>(
    names: &[S],
    build: &Build<'_, A>,
) -> Result<usize, Error> {
    let order = artifact_order(names)?;
    Ok(first_fitting(&order, names, build))
}

fn first_fitting<S: AsRef<str>, A: AsRef<str>>(
    order: &[usize],
    names: &[S],
    build: &Build<'_, A>,
) -> usize {
    order
        .iter()
        .copied()
        .find(|&index| build.matches(names[index].as_ref()))
        .unwrap_or(order[0])
}

/// The workflow run to use: the first one the server lists.
///
/// # Errors
/// Returns [`Error::EmptyWorkflows`] when there are no successful runs.
pub fn select_workflow(count: usize) -> Result<usize, Error> {
    if count == 0 {
        Err(Error::EmptyWorkflows)
    } else {
        Ok(0)
    }
}

/// The selection after a caller-evaluated predicate ran lazily over `order`.
///
/// `observed` holds the predicate results for a prefix of `order`: evaluation
/// stops at the first `true`, which selects that source; all `false` results
/// must cover the whole order and select the first source.
///
/// # Errors
/// Returns [`Error::InvalidObservations`] when `observed` is empty, longer than
/// `order`, has a `true` before its last result, or ends in `false` without
/// covering `order`.
pub fn select_observed(order: &[usize], observed: &[bool]) -> Result<usize, Error> {
    let Some((&last, earlier)) = observed.split_last() else {
        return Err(Error::InvalidObservations);
    };
    if observed.len() > order.len()
        || earlier.iter().any(|&value| value)
        || (!last && observed.len() != order.len())
    {
        return Err(Error::InvalidObservations);
    }
    Ok(if last {
        order[observed.len() - 1]
    } else {
        order[0]
    })
}

/// Compares release strings; they are not parsed as versions.
#[must_use]
pub fn compare_release(current: &str, latest: &str) -> Comparison {
    if current == latest {
        Comparison::NoUpdate
    } else {
        Comparison::Candidate
    }
}

/// Compares the installed short SHA with the first seven UTF-16 code units of
/// the latest SHA; a seven-unit prefix may end inside a surrogate pair.
#[must_use]
pub fn compare_workflow(current: &str, latest: &str) -> Comparison {
    if current
        .encode_utf16()
        .eq(latest.encode_utf16().take(SHORT_SHA_UNITS))
    {
        Comparison::NoUpdate
    } else {
        Comparison::Candidate
    }
}

#[cfg(test)]
mod tests;
