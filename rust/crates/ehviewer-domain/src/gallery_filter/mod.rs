//! Gallery list and comment filtering.
//!
//! Stored filters hide galleries by title, uploader, tag or tag namespace, and
//! comments by score, commenter or content. Galleries are filtered twice: before
//! metadata enrichment on the title and uploader, and after it on the uploader
//! and tags, so tag filters only need the extra metadata request when
//! [`needs_tags`] says so. Regular-expression evaluation of comment content
//! stays with the caller, which passes a matcher.

use crate::InvalidInput;

/// What a stored filter matches against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A case-insensitive substring of the gallery title.
    Title,
    /// The exact uploader name.
    Uploader,
    /// A tag, optionally with its namespace.
    Tag,
    /// The namespace of a tag.
    TagNamespace,
    /// The exact commenter name.
    Commenter,
    /// A regular expression over the comment text.
    Comment,
}

impl TryFrom<i32> for Mode {
    type Error = InvalidInput;

    /// Reads the stored mode number, `0` for [`Mode::Title`] through `5` for
    /// [`Mode::Comment`].
    fn try_from(value: i32) -> Result<Self, InvalidInput> {
        match value {
            0 => Ok(Self::Title),
            1 => Ok(Self::Uploader),
            2 => Ok(Self::Tag),
            3 => Ok(Self::TagNamespace),
            4 => Ok(Self::Commenter),
            5 => Ok(Self::Comment),
            _ => Err(InvalidInput),
        }
    }
}

/// One stored filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// What the filter matches against.
    pub mode: Mode,
    /// The complete filter text.
    pub text: String,
    /// Whether the filter is enabled; disabled filters never match.
    pub enabled: bool,
}

/// The fields of a gallery that filters look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gallery {
    /// The primary title; absence means an empty title.
    pub title: Option<String>,
    /// The uploader.
    pub uploader: Option<String>,
    /// The simple tags in source order, once metadata is loaded.
    pub tags: Option<Vec<String>>,
}

/// The fields of a comment that filters look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// The signed comment score.
    pub score: i32,
    /// Whether the comment belongs to the gallery uploader.
    pub uploader: bool,
    /// The commenter name; absence means an empty name.
    pub commenter: Option<String>,
}

/// Borrowed fields of a gallery that filters look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GalleryView<'a> {
    /// The primary title; absence means an empty title.
    pub title: Option<&'a str>,
    /// The uploader.
    pub uploader: Option<&'a str>,
    /// The simple tags in source order, once metadata is loaded.
    pub tags: Option<&'a [String]>,
}

/// Borrowed fields of a comment that filters look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentView<'a> {
    /// The signed comment score.
    pub score: i32,
    /// Whether the comment belongs to the gallery uploader.
    pub uploader: bool,
    /// The commenter name; absence means an empty name.
    pub commenter: Option<&'a str>,
}

/// Whether any enabled tag or tag-namespace filter needs gallery tags.
#[must_use]
pub fn needs_tags(filters: &[Filter]) -> bool {
    filters
        .iter()
        .any(|filter| filter.enabled && matches!(filter.mode, Mode::Tag | Mode::TagNamespace))
}

/// Whether the gallery stays in the list before metadata enrichment: no
/// enabled title filter is a case-insensitive substring of its title and no
/// enabled uploader filter equals its uploader.
#[must_use]
pub fn keep_before_enrichment(filters: &[Filter], gallery: &Gallery) -> bool {
    keep_before_enrichment_view(
        filters,
        GalleryView {
            title: gallery.title.as_deref(),
            uploader: gallery.uploader.as_deref(),
            tags: gallery.tags.as_deref(),
        },
    )
}

/// Borrowed variant of [`keep_before_enrichment`].
#[must_use]
pub fn keep_before_enrichment_view(filters: &[Filter], gallery: GalleryView<'_>) -> bool {
    !filters.iter().any(|filter| {
        filter.enabled
            && match filter.mode {
                Mode::Title => {
                    contains_ignore_case(gallery.title.unwrap_or_default(), &filter.text)
                }
                Mode::Uploader => gallery.uploader == Some(filter.text.as_str()),
                Mode::Tag | Mode::TagNamespace | Mode::Commenter | Mode::Comment => false,
            }
    })
}

/// Whether the gallery stays in the list after metadata enrichment: no
/// enabled uploader filter equals its uploader, no tag filter matches one of
/// its tags and no tag-namespace filter equals a tag's namespace.
///
/// Filter text is compared in lower case; a tag without a namespace matches a
/// namespaced filter by name, and the reverse.
#[must_use]
pub fn keep_after_enrichment(filters: &[Filter], gallery: &Gallery) -> bool {
    keep_after_enrichment_view(
        filters,
        GalleryView {
            title: gallery.title.as_deref(),
            uploader: gallery.uploader.as_deref(),
            tags: gallery.tags.as_deref(),
        },
    )
}

/// Borrowed variant of [`keep_after_enrichment`].
#[must_use]
pub fn keep_after_enrichment_view(filters: &[Filter], gallery: GalleryView<'_>) -> bool {
    !filters.iter().any(|filter| {
        filter.enabled
            && match filter.mode {
                Mode::Uploader => gallery.uploader == Some(filter.text.as_str()),
                Mode::Tag => gallery.tags.is_some_and(|tags| {
                    let lowered_filter = filter.text.to_lowercase();
                    tags.iter().any(|tag| matches_tag(tag, &lowered_filter))
                }),
                Mode::TagNamespace => gallery.tags.is_some_and(|tags| {
                    let lowered_filter = filter.text.to_lowercase();
                    tags.iter()
                        .any(|tag| tag_namespace(tag) == Some(lowered_filter.as_str()))
                }),
                Mode::Title | Mode::Commenter | Mode::Comment => false,
            }
    })
}

/// Whether the comment stays visible.
///
/// A comment by the gallery uploader always stays. Any other comment is
/// dropped when its score is at or below `threshold`, when an enabled
/// commenter filter equals its commenter, or when `matches` reports a match
/// for an enabled comment-content filter. `matches` receives each such
/// filter's text in source order and is not called after its first match.
pub fn keep_comment(
    filters: &[Filter],
    comment: &Comment,
    threshold: i32,
    matches: impl FnMut(&str) -> bool,
) -> bool {
    keep_comment_view(
        filters,
        CommentView {
            score: comment.score,
            uploader: comment.uploader,
            commenter: comment.commenter.as_deref(),
        },
        threshold,
        matches,
    )
}

/// Borrowed variant of [`keep_comment`].
pub fn keep_comment_view(
    filters: &[Filter],
    comment: CommentView<'_>,
    threshold: i32,
    mut matches: impl FnMut(&str) -> bool,
) -> bool {
    if comment.uploader {
        return true;
    }
    if comment.score <= threshold {
        return false;
    }
    let commenter = comment.commenter.unwrap_or_default();
    if filters
        .iter()
        .any(|filter| filter.enabled && filter.mode == Mode::Commenter && filter.text == commenter)
    {
        return false;
    }
    !filters
        .iter()
        .filter(|filter| filter.enabled && filter.mode == Mode::Comment)
        .any(|filter| matches(&filter.text))
}

fn matches_tag(tag: &str, filter: &str) -> bool {
    let (tag_namespace, tag_name) = split_tag(tag);
    let (filter_namespace, filter_name) = split_tag(filter);
    if tag_namespace.is_some() && filter_namespace.is_some() && tag_namespace != filter_namespace {
        false
    } else {
        tag_name == filter_name
    }
}

fn tag_namespace(tag: &str) -> Option<&str> {
    split_tag(tag).0
}

fn split_tag(tag: &str) -> (Option<&str>, &str) {
    tag.split_once(':')
        .map_or((None, tag), |(namespace, name)| (Some(namespace), name))
}

fn contains_ignore_case(value: &str, pattern: &str) -> bool {
    if pattern.is_empty() {
        return true;
    }
    let value = value.chars().collect::<Vec<_>>();
    let pattern = pattern.chars().collect::<Vec<_>>();
    value.len() >= pattern.len()
        && value.windows(pattern.len()).any(|window| {
            window
                .iter()
                .zip(&pattern)
                .all(|(left, right)| chars_equal_ignore_case(*left, *right))
        })
}

fn chars_equal_ignore_case(left: char, right: char) -> bool {
    if left == right {
        return true;
    }
    let left_upper = simple_uppercase(left);
    let right_upper = simple_uppercase(right);
    left_upper == right_upper || simple_lowercase(left_upper) == simple_lowercase(right_upper)
}

fn simple_uppercase(value: char) -> char {
    let mut uppercase = value.to_uppercase();
    let first = uppercase.next().unwrap_or(value);
    if uppercase.next().is_none() {
        first
    } else {
        value
    }
}

fn simple_lowercase(value: char) -> char {
    value.to_lowercase().next().unwrap_or(value)
}

#[cfg(test)]
mod tests;
