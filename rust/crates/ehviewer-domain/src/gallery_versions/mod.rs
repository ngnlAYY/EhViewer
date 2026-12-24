//! Versions of a gallery. An uploader's update is a new gallery on the site,
//! with its own identifier and token; these rules say what an answer of the
//! site tells about the newer one, and what becomes of an earlier download
//! that the newer one replaces.

use crate::contracts::GalleryVersionSummary;
use crate::download::DownloadState;

/// The identifier and token that address one version of a gallery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionKey {
    /// Gallery identifier.
    pub gallery_id: i64,
    /// Gallery access token.
    pub token: String,
}

impl VersionKey {
    /// The key a source names as a version other than `of`; `None` when the
    /// identifier is not positive or is `of` itself, or the token is empty or
    /// not ASCII letters and digits.
    #[must_use]
    pub fn newer(of: i64, gallery_id: i64, token: &str) -> Option<Self> {
        let valid = gallery_id > 0
            && gallery_id != of
            && !token.is_empty()
            && token.bytes().all(|byte| byte.is_ascii_alphanumeric());
        valid.then(|| Self {
            gallery_id,
            token: token.to_owned(),
        })
    }
}

/// What a metadata record says about the newest version of its gallery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CurrentVersion {
    /// The record names none: the gallery is the newest.
    Absent,
    /// The record names the newest version.
    Newer(VersionKey),
    /// The record names one in a way that cannot be read.
    Unreadable,
}

/// Something learned about the versions of one gallery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionFact {
    /// No version of the gallery is newer.
    Latest {
        /// The gallery.
        gallery_id: i64,
    },
    /// The site names the newest version of the gallery.
    Replaced {
        /// The gallery.
        gallery_id: i64,
        /// The newest version.
        newest: VersionKey,
    },
    /// The gallery's page lists newer versions; the list may lag behind what
    /// the metadata API names.
    Listed {
        /// The gallery.
        gallery_id: i64,
        /// The newest version the page lists.
        newest: VersionKey,
    },
}

/// What the metadata API answered about several galleries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VersionAnswers {
    /// What the answer tells, in its order.
    pub facts: Vec<VersionFact>,
    /// The galleries the site refused to describe, such as for a wrong token.
    pub refused: Vec<i64>,
}

/// What the metadata record of `gallery_id` tells; nothing when its newest
/// version is unreadable.
#[must_use]
pub fn api_fact(gallery_id: i64, current: &CurrentVersion) -> Option<VersionFact> {
    match current {
        CurrentVersion::Absent => Some(VersionFact::Latest { gallery_id }),
        CurrentVersion::Newer(newest) => Some(VersionFact::Replaced {
            gallery_id,
            newest: newest.clone(),
        }),
        CurrentVersion::Unreadable => None,
    }
}

/// What the page of `gallery_id` tells by the newer versions it links: the
/// one with the largest identifier above the gallery's, since the site assigns
/// identifiers in upload order. A page that links none tells nothing.
#[must_use]
pub fn detail_fact(gallery_id: i64, versions: &[GalleryVersionSummary]) -> Option<VersionFact> {
    versions
        .iter()
        .filter(|version| version.gallery_id > gallery_id)
        .filter_map(|version| VersionKey::newer(gallery_id, version.gallery_id, &version.token))
        .max_by_key(|key| key.gallery_id)
        .map(|newest| VersionFact::Listed { gallery_id, newest })
}

/// What to do about deleting an earlier download once a newer one is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replacement {
    /// Delete the earlier download.
    Delete,
    /// Forget about it and keep the earlier download.
    Drop,
    /// The newer download may still finish.
    Wait,
}

/// Decides by the state of the newer download, `None` when it is not listed.
#[must_use]
pub const fn replacement(newer: Option<DownloadState>) -> Replacement {
    match newer {
        Some(DownloadState::Finished) => Replacement::Delete,
        Some(DownloadState::Failed) | None => Replacement::Drop,
        Some(_) => Replacement::Wait,
    }
}

#[cfg(test)]
mod tests;
