//! The filter screen's side of the host over the stored filters.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::filters::check_comment_pattern;
use ehviewer_screen_rules::filter::{Mode, StoredFilter};
use ehviewer_screens::env::{Failure, Filters, Work};
use ehviewer_storage::lists::{Filter, FilterMode};

use super::blocking::try_blocking;
use super::failure::failure;

/// The stored filters and their changes over the services.
pub(super) struct Stored {
    pub data: Arc<Data>,
}

fn stored_mode(mode: FilterMode) -> Mode {
    match mode {
        FilterMode::Title => Mode::Title,
        FilterMode::Uploader => Mode::Uploader,
        FilterMode::Tag => Mode::Tag,
        FilterMode::TagNamespace => Mode::TagNamespace,
        FilterMode::Commenter => Mode::Commenter,
        FilterMode::Comment => Mode::Comment,
    }
}

fn storage_mode(mode: Mode) -> FilterMode {
    match mode {
        Mode::Title => FilterMode::Title,
        Mode::Uploader => FilterMode::Uploader,
        Mode::Tag => FilterMode::Tag,
        Mode::TagNamespace => FilterMode::TagNamespace,
        Mode::Commenter => FilterMode::Commenter,
        Mode::Comment => FilterMode::Comment,
    }
}

fn shown(filter: Filter) -> Option<StoredFilter> {
    Some(StoredFilter {
        id: filter.id?,
        mode: stored_mode(filter.mode),
        text: filter.text,
        enable: filter.enable,
    })
}

impl Stored {
    fn find(data: &Data, id: i64) -> Result<Filter, Failure> {
        data.filters()
            .map_err(failure)?
            .into_iter()
            .find(|filter| filter.id == Some(id))
            .ok_or_else(|| Failure::new(format!("the filter {id} is not stored")))
    }
}

impl Filters for Stored {
    fn load(&self) -> Work<Result<Vec<StoredFilter>, Failure>> {
        let data = Arc::clone(&self.data);
        try_blocking(move || {
            Ok(data
                .filters()
                .map_err(failure)?
                .into_iter()
                .filter_map(shown)
                .collect())
        })
    }

    fn add(&self, mode: Mode, text: String) -> Work<Result<Option<i64>, Failure>> {
        let data = Arc::clone(&self.data);
        try_blocking(move || {
            if mode == Mode::Comment {
                check_comment_pattern(&text).map_err(failure)?;
            }
            let filter = Filter {
                mode: storage_mode(mode),
                text,
                enable: true,
                id: None,
            };
            Ok(data
                .add_filter(&filter)
                .map_err(failure)?
                .and_then(|added| added.id))
        })
    }

    fn toggle(&self, id: i64) -> Work<Result<bool, Failure>> {
        let data = Arc::clone(&self.data);
        try_blocking(move || {
            let filter = Self::find(&data, id)?;
            Ok(data.toggle_filter(&filter).map_err(failure)?.enable)
        })
    }

    fn delete(&self, id: i64) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        try_blocking(move || {
            let filter = Self::find(&data, id)?;
            data.delete_filter(&filter).map_err(failure)
        })
    }
}

#[cfg(test)]
mod tests;
