//! `ComicInfo` refresh and archive preparation policy.
//!
//! Decides which metadata action to perform next; the caller performs every effect.

use std::fmt;

/// What the caller learned about the stored `ComicInfo` XML.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Metadata {
    /// The XML has not been read yet.
    Unread,
    /// No decodable metadata is available, including failed or malformed reads.
    Missing,
    /// Existing metadata was decoded; its page count may be nonpositive.
    Present {
        /// Page count recorded in the XML.
        pages: i32,
    },
}

/// What the caller does next.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// No directory: perform no metadata, network or database effects.
    Skip,
    /// Observe the XML once and request a final step; apply no partial effects.
    ReadMetadata,
    /// Apply the resolved page count.
    ResolvePages,
    /// Write fresh XML and synchronize download artists after a successful write.
    Create,
    /// Copy only `PageCount` into the existing XML; do not regenerate fields or artists.
    Rewrite,
    /// Keep the existing XML and apply the pinned gallery page count.
    Keep,
}

/// How a metadata network failure is handled; cancellation always propagates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FetchMode {
    /// No metadata network request.
    None,
    /// Direct metadata refresh: every failure propagates.
    Propagate,
    /// Archive preparation: log ordinary failures and continue.
    Continue,
}

/// The complete next step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Step {
    /// The action to perform.
    pub action: Action,
    /// Positive count to apply after network effects; absent for reads and direct writes.
    pub page_count: Option<i32>,
    /// Whether and how to execute a metadata request before persistence.
    pub fetch_mode: FetchMode,
}

/// Why no step exists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The expected or resolved page count is not positive.
    InvalidPages,
    /// A required download directory is missing.
    MissingDirectory,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidPages => "Archive expected page count must be positive",
            Self::MissingDirectory => "Required value was null.",
        })
    }
}

impl std::error::Error for Error {}

/// The step of archive preparation: read the metadata, then keep, create or rewrite it.
///
/// `expected_pages` is the page count pinned for the operation and must be
/// positive; `metadata` is the current XML read observation.
///
/// # Errors
/// Returns [`Error::InvalidPages`] when `expected_pages` is not positive and
/// [`Error::MissingDirectory`] when there is no download directory.
pub fn prepare(
    has_directory: bool,
    detailed_gallery: bool,
    expected_pages: i32,
    metadata: Metadata,
) -> Result<Step, Error> {
    if expected_pages <= 0 {
        return Err(Error::InvalidPages);
    }
    let pages = expected_pages;
    if !has_directory {
        return Err(Error::MissingDirectory);
    }
    Ok(match metadata {
        Metadata::Unread => step(Action::ReadMetadata, None, FetchMode::None),
        Metadata::Missing => step(
            Action::Create,
            Some(pages),
            if detailed_gallery {
                FetchMode::None
            } else {
                FetchMode::Continue
            },
        ),
        Metadata::Present { pages: stored } => step(
            if stored == pages {
                Action::Keep
            } else {
                Action::Rewrite
            },
            Some(pages),
            FetchMode::None,
        ),
    })
}

/// Resolves the page count: `gallery_pages` when positive, else the metadata's.
///
/// # Errors
/// Returns [`Error::InvalidPages`] when no positive page count is available.
pub fn resolve_export(gallery_pages: i32, metadata: Metadata) -> Result<Step, Error> {
    if gallery_pages > 0 {
        return Ok(step(
            Action::ResolvePages,
            Some(gallery_pages),
            FetchMode::None,
        ));
    }
    match metadata {
        Metadata::Unread => Ok(step(Action::ReadMetadata, None, FetchMode::None)),
        Metadata::Present { pages } if pages > 0 => {
            Ok(step(Action::ResolvePages, Some(pages), FetchMode::None))
        }
        Metadata::Missing | Metadata::Present { .. } => Err(Error::InvalidPages),
    }
}

/// Plans an optional metadata refresh, followed by fresh XML and artist
/// persistence; `fetch_metadata` is the caller's refresh preference.
#[must_use]
pub fn write(has_directory: bool, detailed_gallery: bool, fetch_metadata: bool) -> Step {
    step(
        if has_directory {
            Action::Create
        } else {
            Action::Skip
        },
        None,
        if has_directory && !detailed_gallery && fetch_metadata {
            FetchMode::Propagate
        } else {
            FetchMode::None
        },
    )
}

fn step(action: Action, page_count: Option<i32>, fetch_mode: FetchMode) -> Step {
    Step {
        action,
        page_count,
        fetch_mode,
    }
}

#[cfg(test)]
mod tests;
