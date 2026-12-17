//! The favorites screen's side of the host over the services.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::session::SessionController;
use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_domain::favorite_batch::Plan;
use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{CloudQuery, Failure, Favorites, LOCAL_PAGE_SIZE, LocalPage, Work};

use super::blocking::{offload, try_blocking};
use super::failure::failure;

const RECENT_FAVORITE_CATEGORY: &str = catalog::RECENT_FAVORITE_CATEGORY.key;
/// The category the screen opens with until another is picked: the local
/// favorites.
const LOCAL_CATEGORY: i32 = -2;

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
    fn signed_in(&self) -> bool {
        let session = self
            .session
            .store()
            .snapshot()
            .is_ok_and(|snapshot| snapshot.has_auth_cookies);
        Self::logged(
            "signed-in setting",
            self.data.settings().has_signed_in(session),
        )
        .unwrap_or(session)
    }

    fn recent_category(&self) -> i32 {
        self.settings
            .read()
            .ok()
            .and_then(
                |preferences| match preferences.get(RECENT_FAVORITE_CATEGORY) {
                    Some(Value::Integer(category)) => Some(*category),
                    _ => None,
                },
            )
            .unwrap_or(LOCAL_CATEGORY)
    }

    fn set_recent_category(&self, category: i32) {
        let stored = self.settings.change(|preferences| {
            preferences.set(
                RECENT_FAVORITE_CATEGORY.to_owned(),
                Value::Integer(category),
            );
        });
        if let Err(error) = stored {
            log::error!("recent favorite category: {error}");
        }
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

    fn local(&self, keyword: Option<String>, offset: usize) -> Work<Result<LocalPage, Failure>> {
        let data = Arc::clone(&self.data);
        try_blocking(move || {
            data.local_favorites(keyword.as_deref(), offset, LOCAL_PAGE_SIZE)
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
