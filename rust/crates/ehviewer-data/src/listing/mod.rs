//! Gallery lists and favorites pages: what the application does around the
//! engine's list reads.

use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary, GalleryPage};
use ehviewer_domain::entry_actions::Slot;
use ehviewer_domain::favorite_batch::needs_local_overlay;
use ehviewer_domain::gallery_enrichment::language_tag;
use ehviewer_domain::gallery_enrichment::{MetadataFacts, infer_language};
use ehviewer_domain::gallery_filter::{
    keep_after_enrichment_view, keep_before_enrichment_view, needs_tags,
};
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::favorites_url::{self, FavoritesUrlRequest};
use ehviewer_net::gallery::list_url::{self, GalleryListMode, GalleryListUrlRequest};
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;

use crate::clock::format_posted;
use crate::data::{Data, Handles, blocking};
use crate::error::Error;
use crate::filters::filtered_fields;
use crate::library::LOCAL_FAVORITED;

impl Data {
    /// The request URL of the gallery list `query` describes, for the stored
    /// gallery site. `session_signed_in` answers while the signed-in setting
    /// is absent; a guest's home list is limited to non-H galleries. The
    /// query's language index selects its `language:` tag; an index outside
    /// the table, such as -1, selects none.
    ///
    /// # Errors
    /// The error of reading the settings, and [`Error::Engine`] for a mode
    /// without its keyword or image hash or a mode outside the list modes.
    pub fn list_url(
        &self,
        query: &GalleryListUrlState,
        session_signed_in: bool,
    ) -> Result<String, Error> {
        let mode = list_mode(query.mode).ok_or(Error::InvalidInput)?;
        let request = GalleryListUrlRequest {
            site: self.site()?,
            signed_in: self.settings().has_signed_in(session_signed_in)?,
            mode,
            previous: query.previous.clone(),
            next: query.next.clone(),
            seek: query.seek.clone(),
            range: query.range,
            category: query.category,
            keyword: query.keyword.clone(),
            image_hash: query.image_hash.clone(),
            language_tag: language_tag(query.language),
            advanced_search: query.advanced_search,
            minimum_rating: query.minimum_rating,
            page_from: query.page_from,
            page_to: query.page_to,
        };
        let plan = list_url::build(&request).map_err(ehviewer_engine::Error::from)?;
        Ok(plan.url)
    }

    /// The request URL of a cloud favorites page for the stored gallery site:
    /// `category` is -1 for all or a slot `0..=9`, `keyword` the search
    /// text and `navigation` the cursors.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub fn favorites_url(
        &self,
        category: i32,
        keyword: Option<&str>,
        navigation: &Navigation,
    ) -> Result<String, Error> {
        let request = FavoritesUrlRequest {
            site: self.site()?,
            favorite_category: category,
            keyword: keyword.map(str::to_owned),
            previous: navigation.previous.clone(),
            next: navigation.next.clone(),
            seek: navigation.seek.clone(),
        };
        Ok(favorites_url::build(&request).url)
    }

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
        let handles = self.handles();
        let site = blocking(move || handles.site()).await??;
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
        let handles = self.handles();
        let site = blocking(move || handles.site()).await??;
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
        let handles = self.handles();
        let categories = page.categories.clone();
        let counts = page.counts.clone();
        blocking(move || handles.settings.remember_favorites(&categories, &counts)).await??;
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
        let handles = self.handles();
        let (filters, show_pages) = blocking(move || -> Result<_, Error> {
            let filters = if filter {
                handles.gallery_filters()?
            } else {
                Vec::new()
            };
            let show_pages = handles.settings.show_gallery_pages()?;
            Ok((filters, show_pages))
        })
        .await??;
        if filter {
            galleries
                .retain(|gallery| keep_before_enrichment_view(&filters, filtered_fields(gallery)));
        }
        let facts = MetadataFacts {
            filter,
            needs_tags: filter && needs_tags(&filters),
            has_tags: galleries.iter().any(|gallery| !gallery.tags.is_empty()),
            show_pages,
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
            galleries
                .retain(|gallery| keep_after_enrichment_view(&filters, filtered_fields(gallery)));
        }
        let handles = self.handles();
        let mut owned = std::mem::take(galleries);
        *galleries = blocking(move || {
            handles.overlay_local_favorites(&mut owned, !fetch)?;
            Ok::<_, Error>(owned)
        })
        .await??;
        Ok(())
    }
}

impl Handles {
    /// Marks local favorites among galleries the site lists as no favorite and
    /// infers the language of each gallery when `infer` is set.
    fn overlay_local_favorites(
        &self,
        galleries: &mut [GalleryItemSummary],
        infer: bool,
    ) -> Result<(), Error> {
        let probe: Vec<i64> = galleries
            .iter()
            .filter(|gallery| needs_local_overlay(Slot::from_id(gallery.favorite_slot)))
            .map(|gallery| gallery.gallery_id)
            .collect();
        let local_ids = if probe.is_empty() {
            std::collections::HashSet::new()
        } else {
            ehviewer_storage::library::local_favorite_ids(&self.database(), &probe)?
        };
        for gallery in galleries {
            if needs_local_overlay(Slot::from_id(gallery.favorite_slot))
                && local_ids.contains(&gallery.gallery_id)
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

/// The list mode a numeric mode code names.
const fn list_mode(code: i32) -> Option<GalleryListMode> {
    Some(match code {
        0 => GalleryListMode::Normal,
        1 => GalleryListMode::Uploader,
        2 => GalleryListMode::Tag,
        3 => GalleryListMode::WhatsHot,
        4 => GalleryListMode::ImageSearch,
        5 => GalleryListMode::Subscription,
        6 => GalleryListMode::Toplist,
        _ => return None,
    })
}
