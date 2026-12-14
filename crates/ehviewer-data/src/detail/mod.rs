//! The gallery detail: loading, preparation and the cache of loaded pages.

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryTagPower};
use ehviewer_domain::gallery_enrichment::detail_language_code;

use std::sync::{MutexGuard, PoisonError};

use crate::cache::SieveCache;
use crate::data::Data;
use crate::error::Error;
use crate::library::{LOCAL_FAVORITED, NOT_FAVORITED};

/// A loaded gallery detail page and the event pane notice that came with it.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailLoad {
    /// The page, prepared by [`Data::fill_detail`] with its comments filtered.
    pub page: GalleryDetailPage,
    /// The event pane to show as a notice; `None` when the page has none or
    /// the settings hide it (see [`Data::event_notice`]).
    pub notice: Option<String>,
}

impl Data {
    /// Reads the gallery detail page at `url`.
    ///
    /// A page with an event pane stores today as the last day an event was
    /// seen. The page is then prepared with [`Self::fill_detail`] and its
    /// comments are filtered with [`Self::filter_comments`]. The page is not
    /// cached; see [`Self::cache_detail`].
    ///
    /// # Errors
    /// The errors of the engine read, of the settings and of the filters and
    /// database reads.
    pub async fn gallery_detail(&self, url: &str) -> Result<DetailLoad, Error> {
        let site = self.site()?;
        let mut page = self.engine.gallery_detail(site, url).await?;
        let notice = match page.event_html.clone() {
            Some(html) => self.note_event(html)?,
            None => None,
        };
        self.fill_detail(&mut page)?;
        page.comments.comments =
            self.filter_comments(std::mem::take(&mut page.comments.comments))?;
        Ok(DetailLoad { page, notice })
    }

    /// Prepares a detail page for the database and the lists: the short
    /// language of its language label (when it names a supported language),
    /// its tags as simple tags in group order (a weak tag with a `_` prefix)
    /// and, for a gallery that is no favorite, the local favorite slot when
    /// the gallery is a local favorite.
    ///
    /// # Errors
    /// The error of the database read.
    pub fn fill_detail(&self, page: &mut GalleryDetailPage) -> Result<(), Error> {
        if let Some(code) = page
            .detail
            .language
            .as_deref()
            .and_then(detail_language_code)
        {
            page.detail.gallery_info.language = Some(code.to_owned());
        }
        page.detail.gallery_info.tags = page
            .tag_groups
            .iter()
            .flat_map(|group| &group.tags)
            .map(|tag| match tag.power {
                GalleryTagPower::Weak => format!("_{}", tag.text),
                GalleryTagPower::Solid | GalleryTagPower::Active => tag.text.clone(),
            })
            .collect();
        let info = &mut page.detail.gallery_info;
        if info.favorite_slot == NOT_FAVORITED && self.is_local_favorite(info.gallery_id)? {
            info.favorite_slot = LOCAL_FAVORITED;
        }
        Ok(())
    }

    /// The cached detail page of a gallery.
    #[must_use]
    pub fn cached_detail(&self, gallery_id: i64) -> Option<GalleryDetailPage> {
        self.cache().get(&gallery_id).cloned()
    }

    /// Caches a detail page under its gallery; 25 pages stay cached.
    pub fn cache_detail(&self, page: GalleryDetailPage) {
        self.cache().put(page.detail.gallery_info.gallery_id, page);
    }

    /// Forgets the cached detail page of a gallery.
    pub fn forget_detail(&self, gallery_id: i64) {
        self.cache().remove(&gallery_id);
    }

    pub(crate) fn cache(&self) -> MutexGuard<'_, SieveCache<i64, GalleryDetailPage>> {
        self.details.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
