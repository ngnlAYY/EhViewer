//! Gallery lists and favorites pages: what the application does around the
//! engine's list reads.

use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary, GalleryPage};
use ehviewer_domain::entry_actions::Slot;
use ehviewer_domain::favorite_batch::needs_local_overlay;
use ehviewer_domain::gallery_enrichment::{MetadataFacts, infer_language};
use ehviewer_domain::gallery_filter::{keep_after_enrichment, keep_before_enrichment, needs_tags};
use ehviewer_net::gallery::GallerySite;

use crate::clock::format_posted;
use crate::data::Data;
use crate::error::Error;
use crate::filters::filtered_fields;
use crate::library::LOCAL_FAVORITED;

impl Data {
    /// Reads the gallery list at `url` and prepares it for display.
    ///
    /// Galleries are filtered by the stored filters before and after the
    /// metadata fill. A list the filters empty has no
    /// previous or next page.
    ///
    /// # Errors
    /// The errors of the engine read, of the metadata fill, of the filters
    /// and of the database and settings reads.
    pub async fn gallery_list(&self, url: &str) -> Result<GalleryPage, Error> {
        let site = self.site()?;
        let mut page = self.engine.gallery_list(site, url).await?;
        self.enrich(site, &mut page.items, url, true).await?;
        if page.items.is_empty() {
            page.previous = None;
            page.next = None;
        }
        Ok(page)
    }

    /// Reads the cloud favorites page at `url` and prepares its galleries for
    /// display, without filters.
    ///
    /// # Errors
    /// The errors of the engine read, of the metadata fill and of the
    /// database and settings reads.
    pub async fn favorites(&self, url: &str) -> Result<GalleryFavoritesPage, Error> {
        let site = self.site()?;
        let mut page = self.engine.favorites(site, url).await?;
        self.enrich(site, &mut page.page.items, url, false).await?;
        Ok(page)
    }

    /// Reads the cloud favorites page at `url` like [`Self::favorites`] and
    /// stores its category names, their counts and the total in the settings.
    ///
    /// # Errors
    /// Those of [`Self::favorites`] and of [`Self::remember_favorites`].
    pub async fn cloud_favorites(&self, url: &str) -> Result<GalleryFavoritesPage, Error> {
        let page = self.favorites(url).await?;
        self.remember_favorites(&page)?;
        Ok(page)
    }

    /// Stores the category names and counts of a favorites page in the
    /// settings.
    ///
    /// # Errors
    /// [`Error::FavoriteCategories`] unless the page names ten categories, and
    /// the errors of writing the settings.
    pub fn remember_favorites(&self, page: &GalleryFavoritesPage) -> Result<(), Error> {
        self.settings()
            .remember_favorites(&page.categories, &page.counts)
    }

    /// Prepares listed galleries for display.
    ///
    /// With `filter`, galleries whose title or uploader a stored filter hides
    /// are dropped first. The extra metadata request runs when the stored
    /// filters need tags no gallery shows, when page counts are shown and no
    /// gallery has one, or when a gallery is rated; `url` is its referer.
    /// With `filter`, uploader, tag and namespace filters then drop galleries
    /// again. A gallery the site does not list as a favorite becomes a local
    /// favorite (slot -1) when it is one, and the language of galleries the
    /// metadata request did not fill is inferred from title and tags.
    ///
    /// # Errors
    /// The errors of the metadata fill and of the database and settings reads.
    pub(crate) async fn enrich(
        &self,
        site: GallerySite,
        galleries: &mut Vec<GalleryItemSummary>,
        url: &str,
        filter: bool,
    ) -> Result<(), Error> {
        let filters = if filter {
            self.gallery_filters()?
        } else {
            Vec::new()
        };
        if filter {
            galleries.retain(|gallery| keep_before_enrichment(&filters, &filtered_fields(gallery)));
        }
        let facts = MetadataFacts {
            filter,
            needs_tags: filter && needs_tags(&filters),
            has_tags: galleries.iter().any(|gallery| !gallery.tags.is_empty()),
            show_pages: self.settings().show_gallery_pages()?,
            has_pages: galleries.iter().any(|gallery| gallery.page_count != 0),
            has_rated: galleries.iter().any(|gallery| gallery.rated),
        };
        let fetch = facts.needs_metadata();
        if fetch {
            let clock = self.clock.as_ref();
            self.engine
                .fill_gallery_list(site, galleries, Some(url), |seconds| {
                    format_posted(clock, seconds)
                })
                .await?;
        }
        if filter {
            galleries.retain(|gallery| keep_after_enrichment(&filters, &filtered_fields(gallery)));
        }
        self.overlay_local_favorites(galleries, !fetch)
    }

    /// Marks local favorites among galleries the site lists as no favorite and
    /// infers the language of each gallery when `infer` is set.
    fn overlay_local_favorites(
        &self,
        galleries: &mut [GalleryItemSummary],
        infer: bool,
    ) -> Result<(), Error> {
        for gallery in galleries {
            if needs_local_overlay(Slot::from_id(gallery.favorite_slot))
                && self.is_local_favorite(gallery.gallery_id)?
            {
                gallery.favorite_slot = LOCAL_FAVORITED;
            }
            if infer {
                gallery.language = infer_language(Some(&gallery.title), Some(&gallery.tags));
            }
        }
        Ok(())
    }
}
