//! Local download metadata observation and persistence policy.
//!
//! A refresh runs in two steps. [`plan_reads`] decides which sidecar files to
//! observe for a batch of download rows; once those observations complete,
//! [`plan_patches`] decides which rows to patch. The decoded tag and artist
//! lists are already canonical, so this module preserves them, including
//! duplicate artists, instead of projecting or deduplicating them again.

use crate::InvalidInput;

/// Which fields of one download row are missing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// Current pages; zero alone means missing.
    pub pages: i32,
    /// Absent tags, not an empty list, mean missing.
    pub tags_missing: bool,
    /// Empty relation means missing artists.
    pub artists_missing: bool,
    /// A download directory can be resolved.
    pub has_directory: bool,
}

/// The decoded `ComicInfo` fields a patch uses.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComicFacts {
    /// Decoded `PageCount`, including zero and negative counts.
    pub pages: i32,
    /// The decoder's canonical simple-tag projection.
    pub simple_tags: Option<Vec<String>>,
    /// The decoder's penciller list; duplicates and empty lists are retained.
    pub penciller: Option<Vec<String>>,
}

/// One completed sidecar observation. Missing, unreadable and corrupt files all
/// map to `None`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Source snapshot index.
    pub index: usize,
    /// Decoded `ComicInfo` facts, if available.
    pub comic: Option<ComicFacts>,
    /// Decoded `.ehviewer` pages, observed only after `ComicInfo` is missing
    /// and pages are zero. Gallery identity is deliberately not compared.
    pub spider_pages: Option<i32>,
}

/// One observation action: `ComicInfo` first, `.ehviewer` second when needed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadPlan {
    /// Source snapshot index.
    pub index: usize,
    /// Read `.ehviewer` only if `ComicInfo` is missing, unreadable or corrupt.
    pub spider_if_comic_missing: bool,
}

/// Field patch plus the exact persistence intent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Patch {
    /// Source snapshot index.
    pub index: usize,
    /// Page count to apply, or no page change.
    pub pages: Option<i32>,
    /// Distinguishes clearing tags to null from not modifying tags.
    pub update_tags: bool,
    /// New tags; `None` clears them when [`Self::update_tags`] is set.
    pub simple_tags: Option<Vec<String>>,
    /// New artist names; `None` leaves the relation as it is.
    pub artists: Option<Vec<String>>,
    /// Persist the gallery row even if the assigned values are unchanged.
    pub persist_gallery: bool,
    /// Persist the artist relation even if the decoded list is empty.
    pub persist_artists: bool,
}

/// Decides the patches once every requested observation has completed.
///
/// `observations` holds one result per read plan, in plan order. No-op rows
/// are omitted from the result.
///
/// # Errors
/// Returns [`InvalidInput`] when the observations do not match the read plans
/// (count, index or sidecar priority).
pub fn plan_patches(
    entries: &[Snapshot],
    observations: &[Observation],
) -> Result<Vec<Patch>, InvalidInput> {
    let reads = plan_reads(entries);
    let valid = observations.len() == reads.len()
        && observations.iter().zip(&reads).all(|(fact, read)| {
            fact.index == read.index
                && (fact.spider_pages.is_none()
                    || (fact.comic.is_none() && read.spider_if_comic_missing))
        });
    if !valid {
        return Err(InvalidInput);
    }
    Ok(observations
        .iter()
        .filter_map(|fact| patch(&entries[fact.index], fact))
        .collect())
}

/// Decides which sidecars to observe, in source order.
#[must_use]
pub fn plan_reads(entries: &[Snapshot]) -> Vec<ReadPlan> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            entry.has_directory && (entry.pages == 0 || entry.tags_missing || entry.artists_missing)
        })
        .map(|(index, entry)| ReadPlan {
            index,
            spider_if_comic_missing: entry.pages == 0,
        })
        .collect()
}
fn patch(entry: &Snapshot, fact: &Observation) -> Option<Patch> {
    let mut result = Patch {
        index: fact.index,
        pages: None,
        update_tags: false,
        simple_tags: None,
        artists: None,
        persist_gallery: false,
        persist_artists: false,
    };
    if let Some(comic) = &fact.comic {
        if entry.pages == 0 || entry.tags_missing {
            result.pages = Some(comic.pages);
            result.update_tags = true;
            result.simple_tags.clone_from(&comic.simple_tags);
            result.persist_gallery = true;
        }
        if entry.artists_missing {
            result.artists.clone_from(&comic.penciller);
            result.persist_artists = comic.penciller.is_some();
        }
    } else if let Some(pages) = fact.spider_pages {
        result.pages = Some(pages);
        result.persist_gallery = true;
    }
    (result.persist_gallery || result.persist_artists).then_some(result)
}

#[cfg(test)]
mod tests;
