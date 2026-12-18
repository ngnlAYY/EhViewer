//! A backup of the cloud favorites into the local ones.

use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_data::Data;
use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::GalleryFavoritesPage;
use ehviewer_screens::env::{Backup, Failure, FavoritesPage, Work};

use super::super::blocking::offload;
use super::super::failure::failure;

/// One backup of the cloud favorites.
pub(super) struct Favorites {
    data: Arc<Data>,
    loaded: Arc<Mutex<Option<GalleryFavoritesPage>>>,
}

impl Favorites {
    /// A backup that has loaded no page yet.
    pub(super) fn new(data: Arc<Data>) -> Self {
        Self {
            data,
            loaded: Arc::default(),
        }
    }
}

impl Backup for Favorites {
    fn load(&self, next: bool) -> Work<Result<FavoritesPage, Failure>> {
        let (data, loaded) = (Arc::clone(&self.data), Arc::clone(&self.loaded));
        Box::pin(async move {
            let cursor = if next {
                loaded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_ref()
                    .and_then(|page| page.page.next.clone())
            } else {
                None
            };
            let navigation = Navigation {
                next: cursor,
                ..Navigation::default()
            };
            let url = data.favorites_url(-1, None, &navigation).map_err(failure)?;
            let page = data.cloud_favorites(&url).await.map_err(failure)?;
            let summary = FavoritesPage {
                count: i32::try_from(page.page.items.len()).unwrap_or(i32::MAX),
                counts: page.counts.clone(),
                has_next: page.page.next.is_some(),
            };
            *loaded.lock().unwrap_or_else(PoisonError::into_inner) = Some(page);
            Ok(summary)
        })
    }

    fn store(&self) -> Work<Result<(), Failure>> {
        let (data, loaded) = (Arc::clone(&self.data), Arc::clone(&self.loaded));
        Box::pin(async move {
            let galleries = loaded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .map(|page| page.page.items.clone())
                .ok_or_else(|| Failure::new("no page was loaded"))?;
            offload(move || data.add_local_favorites(&galleries).map_err(failure)).await
        })
    }
}
