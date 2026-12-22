//! The favorites screen's side of the host over the services.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::session::SessionController;
use ehviewer_data::settings::TypedRead;
use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_domain::favorite_batch::Plan;
use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{CloudQuery, Failure, Favorites, LocalPage, Work};

use super::blocking::{offload, try_blocking};
use super::failure::failure;
use super::settings_read;

/// The favorites lists, categories and batches over the services.
pub(super) struct Shelf {
    pub data: Arc<Data>,
    pub session: Arc<SessionController>,
    pub settings: SharedPreferences,
}

impl Shelf {
    fn logged<T>(what: &str, result: Result<T, ehviewer_data::Error>) -> Option<T> {
        result.map_err(|error| log::error!("{what}: {error}")).ok()
    }
}

impl Favorites for Shelf {
    /// The signed-in setting, else whether the cookies are present.
    fn signed_in(&self) -> bool {
        Self::logged("signed-in setting", self.data.settings().stored_signed_in())
            .flatten()
            .unwrap_or_else(|| self.session.store().has_auth_cookies())
    }

    fn recent_category(&self) -> i32 {
        settings_read::read(&self.settings, |preferences| {
            preferences.number(catalog::RECENT_FAVORITE_CATEGORY)
        })
    }

    fn set_recent_category(&self, category: i32) {
        settings_read::write_value(
            &self.settings,
            catalog::RECENT_FAVORITE_CATEGORY.key,
            Some(Value::Integer(category)),
        );
    }

    fn names(&self) -> Vec<String> {
        Self::logged(
            "favorite category names",
            self.data.settings().favorite_categories(),
        )
        .unwrap_or_default()
    }

    fn counts(&self) -> Vec<i32> {
        Self::logged(
            "favorite category counts",
            self.data.settings().favorite_counts(),
        )
        .unwrap_or_default()
    }

    fn cloud_count(&self) -> i32 {
        Self::logged(
            "cloud favorite count",
            self.data.settings().favorite_cloud_count(),
        )
        .unwrap_or_default()
    }

    fn local_count(&self) -> usize {
        Self::logged("local favorite count", self.data.local_favorite_count()).unwrap_or_default()
    }

    fn local(
        &self,
        keyword: Option<String>,
        offset: usize,
        limit: usize,
    ) -> Work<Result<LocalPage, Failure>> {
        let data = Arc::clone(&self.data);
        try_blocking(move || {
            data.local_favorites(keyword.as_deref(), offset, limit)
                .map(|page| LocalPage {
                    galleries: page.galleries,
                    next: page.next,
                })
                .map_err(failure)
        })
    }

    fn random_local(&self) -> Option<GalleryItemSummary> {
        Self::logged("random local favorite", self.data.random_local_favorite()).flatten()
    }

    fn cloud(&self, query: CloudQuery) -> Work<Result<GalleryFavoritesPage, Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            let reader = Arc::clone(&data);
            let url = offload(move || {
                reader
                    .favorites_url(query.category, query.keyword.as_deref(), &query.navigation)
                    .map_err(failure)
            })
            .await?;
            data.favorites(&url).await.map_err(failure)
        })
    }

    fn remember(&self, page: &GalleryFavoritesPage) {
        let _ = Self::logged("favorite categories", self.data.remember_favorites(page));
    }

    fn run_batch(
        &self,
        plan: Plan,
        galleries: Vec<GalleryItemSummary>,
        source: i32,
        destination: Option<i32>,
    ) -> Work<Result<(), Failure>> {
        let data = Arc::clone(&self.data);
        Box::pin(async move {
            data.run_favorite_batch(&plan, &galleries, source, destination)
                .await
                .map_err(failure)
        })
    }
}

#[cfg(test)]
mod tests;
