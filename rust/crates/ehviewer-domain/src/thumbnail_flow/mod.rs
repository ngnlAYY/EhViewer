//! Download thumbnail phases.
//!
//! A downloaded thumbnail is read from the gallery's download directory when
//! the file exists and otherwise fetched, then written to the cache. Each
//! function decides the next [`Action`] after one completed effect, so a
//! cache miss still reaches the cleanup of the old file and a failing effect
//! never advances a phase.

/// The next effect the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Request the thumbnail from the network.
    RemoteRequest,
    /// Decode the thumbnail file in the download directory.
    LocalDecode,
    /// Return the result of the last effect.
    ReturnResult,
    /// Write the fetched thumbnail to the cache.
    CacheWrite,
}

/// A decided action together with the old-file cleanup that goes with it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Step {
    /// The next effect.
    pub action: Action,
    /// Whether the thumbnail file at the old path is deleted now.
    pub delete_old: bool,
}

/// Whether the downloaded thumbnail is used: the gallery has download info
/// and its directory name is not blank.
#[must_use]
pub const fn uses_downloaded_thumbnail(has_info: bool, dirname_blank: bool) -> bool {
    has_info && !dirname_blank
}

/// Whether the stored thumbnail key must be updated: it differs from the new one.
#[must_use]
pub const fn needs_key_update(same_key: bool) -> bool {
    !same_key
}

/// The prefix of a thumbnail key whose cover is read from the download
/// directory instead of the site.
pub const LOCAL_COVER_PREFIX: &str = "local-";

/// The thumbnail key of an imported download whose cover is local and has
/// `extension`.
#[must_use]
pub fn local_cover_key(gid: i64, extension: &str) -> String {
    format!("{LOCAL_COVER_PREFIX}{gid}.{extension}")
}

/// Whether `key` names a local cover rather than a thumbnail stored by the
/// site.
#[must_use]
pub fn is_local_cover_key(key: &str) -> bool {
    key.starts_with(LOCAL_COVER_PREFIX)
}

/// The thumbnail file extension of `key`: the text after the last `.`.
///
/// The case is preserved. A key without a dot, or with an empty or blank
/// extension, has none; blank means only whitespace, which includes the
/// Unicode space separators.
#[must_use]
pub fn file_suffix(key: &str) -> Option<&str> {
    let (_, suffix) = key.rsplit_once('.')?;
    (!suffix.chars().all(is_whitespace)).then_some(suffix)
}

const fn is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\u{1c}'..='\u{20}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// The first effect: decode the local file when it exists, else fetch.
#[must_use]
pub const fn first_action(local_exists: bool) -> Action {
    if local_exists {
        Action::LocalDecode
    } else {
        Action::RemoteRequest
    }
}

/// The step after the local decode: a success returns its result and deletes
/// the old file when the path differs; a failure falls through to the fetch.
#[must_use]
pub const fn after_local(succeeded: bool, different_old_path: bool) -> Step {
    Step {
        action: if succeeded {
            Action::ReturnResult
        } else {
            Action::RemoteRequest
        },
        delete_old: succeeded && different_old_path,
    }
}

/// The action after the fetch: a success is cached when the cache directory
/// exists; otherwise the result is returned as is.
#[must_use]
pub const fn after_remote(succeeded: bool, directory_exists: bool) -> Action {
    if succeeded && directory_exists {
        Action::CacheWrite
    } else {
        Action::ReturnResult
    }
}

/// The step after the cache write: return the result and delete the old
/// file when the path differs.
#[must_use]
pub const fn after_cache_write(different_old_path: bool) -> Step {
    Step {
        action: Action::ReturnResult,
        delete_old: different_old_path,
    }
}

#[cfg(test)]
mod tests;
