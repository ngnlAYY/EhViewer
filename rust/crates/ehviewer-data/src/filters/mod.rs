//! The stored filters and the filtering of galleries and comments by them.

use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryComment, GalleryItemSummary};
use ehviewer_domain::gallery_filter::{self, CommentView, GalleryView, Mode};
use ehviewer_locks::Locked;
use ehviewer_storage::lists::{self, Filter, FilterMode};

use crate::data::{Data, Handles};
use crate::error::Error;

mod pattern;
pub(crate) use pattern::Pattern;

/// Checks that `pattern` can be the text of a comment filter.
///
/// # Errors
/// [`Error::Pattern`] when it is not a regular expression the filtering of
/// comments accepts.
pub fn check_comment_pattern(pattern: &str) -> Result<(), Error> {
    Pattern::new(pattern).map(drop).map_err(|_| Error::Pattern)
}

impl Data {
    /// The stored filters, in storage order.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn filters(&self) -> Result<Vec<Filter>, Error> {
        Ok(lists::filters(&self.database())?)
    }

    /// Stores a filter unless one with its text and mode exists. Returns the
    /// stored filter with its id, or `None` when it already existed.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn add_filter(&self, filter: &Filter) -> Result<Option<Filter>, Error> {
        Ok(lists::add_filter(&mut self.database(), filter)?)
    }

    /// Flips the enabled state of a stored filter and returns the filter as
    /// stored.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn toggle_filter(&self, filter: &Filter) -> Result<Filter, Error> {
        let toggled = Filter {
            enable: !filter.enable,
            ..filter.clone()
        };
        lists::update_filter(&mut self.database(), &toggled)?;
        Ok(toggled)
    }

    /// Deletes a stored filter.
    ///
    /// # Errors
    /// The error of the database write.
    pub fn delete_filter(&self, filter: &Filter) -> Result<(), Error> {
        Ok(lists::delete_filter(&mut self.database(), filter)?)
    }

    /// The comments that stay visible: a comment of the uploader always does;
    /// any other one is dropped at or below the score threshold of the
    /// settings, for an enabled commenter filter naming its author and for an
    /// enabled comment filter whose regular expression finds a match in its
    /// body.
    ///
    /// Bodies are matched as the sanitized HTML the page gives. Patterns are
    /// case-sensitive and may use lookaround, backreferences, atomic groups and
    /// possessive quantifiers; the crate README lists where the syntax differs
    /// from `java.util.regex`.
    ///
    /// # Errors
    /// [`Error::Pattern`] when a comment filter that is evaluated is not a valid
    /// expression, and the errors of reading the filters and settings.
    pub fn filter_comments(
        &self,
        comments: Vec<GalleryComment>,
    ) -> Result<Vec<GalleryComment>, Error> {
        self.handles().filter_comments(comments)
    }
}

impl Handles {
    pub(crate) fn gallery_filters(&self) -> Result<Vec<gallery_filter::Filter>, Error> {
        Ok(lists::filters(&self.database())?
            .into_iter()
            .map(|filter| gallery_filter::Filter {
                mode: match filter.mode {
                    FilterMode::Title => Mode::Title,
                    FilterMode::Uploader => Mode::Uploader,
                    FilterMode::Tag => Mode::Tag,
                    FilterMode::TagNamespace => Mode::TagNamespace,
                    FilterMode::Commenter => Mode::Commenter,
                    FilterMode::Comment => Mode::Comment,
                },
                text: filter.text,
                enabled: filter.enable,
            })
            .collect())
    }

    pub(crate) fn filter_comments(
        &self,
        comments: Vec<GalleryComment>,
    ) -> Result<Vec<GalleryComment>, Error> {
        let filters = self.gallery_filters()?;
        let threshold = self.settings.comment_threshold()?;
        let mut invalid = false;
        let kept: Vec<GalleryComment> = comments
            .into_iter()
            .filter(|comment| {
                let facts = CommentView {
                    score: comment.score,
                    uploader: comment.uploader,
                    commenter: comment.user.as_deref(),
                };
                gallery_filter::keep_comment(&filters, facts, threshold, |pattern| {
                    let regex = {
                        let mut cache = self.comment_patterns.locked();
                        if let Some(entry) = cache.get(pattern) {
                            entry.clone()
                        } else {
                            let compiled = Pattern::new(pattern).ok().map(Arc::new);
                            cache.insert(pattern.to_owned(), compiled.clone());
                            compiled
                        }
                    };
                    if let Some(regex) = regex {
                        regex.is_match(&comment.body_html)
                    } else {
                        invalid = true;
                        false
                    }
                })
            })
            .collect();
        if invalid {
            Err(Error::Pattern)
        } else {
            Ok(kept)
        }
    }
}

#[cfg(test)]
mod tests;

/// The borrowed fields of a listed gallery that filters look at.
pub(crate) fn filtered_fields(gallery: &GalleryItemSummary) -> GalleryView<'_> {
    GalleryView {
        title: Some(&gallery.title),
        uploader: gallery.uploader.as_deref(),
        tags: Some(&gallery.tags),
    }
}
