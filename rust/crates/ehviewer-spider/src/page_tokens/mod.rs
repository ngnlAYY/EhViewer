//! The token map of one gallery, read for something other than fetching its
//! pages: what is stored comes first, then the site is asked one document at a
//! time, the multi-page viewer when the account has it, else preview pages.
//!
//! The caller decides when to send: [`GalleryTokens::next`] names the document
//! that is still needed and [`GalleryTokens::read`] requests it, so a pace can
//! be kept between the two. Every document read goes into the info cache,
//! merged with what is there, where the queen of the gallery finds the tokens.
//! A preview page that brings no new token ends the reading.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryPreview;
use ehviewer_domain::preview_tokens::preview_page;
use ehviewer_domain::session::Failure;
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_engine::{Engine, Error};
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};

use crate::config::{Config, Services};
use crate::info;
use crate::storage::{BlobCache, Directory};

pub use crate::info::is_page_token;

/// A document of the site that lists page tokens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Document(Kind);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Viewer,
    Previews(i32),
}

/// The token map of one gallery. Pages count from zero.
pub struct GalleryTokens {
    engine: Engine,
    info_cache: Arc<dyn BlobCache>,
    site: GallerySite,
    /// Whether the multi-page viewer is still to be tried.
    viewer: bool,
    /// What is known; zero pages while the count is not.
    info: SpiderInfo,
    /// The preview pages read since the preview size last changed.
    listed: BTreeSet<i32>,
    /// Whether a change of the preview size has already counted as progress.
    resized: bool,
    ended: bool,
}

impl GalleryTokens {
    /// What is stored of the gallery: the info cache and, where both know a
    /// page, the metadata file in `directory`. It reads files.
    pub(crate) fn open(
        services: &Services,
        config: &Config,
        gallery_id: i64,
        token: &str,
        directory: Option<&dyn Directory>,
    ) -> Self {
        let info_cache = Arc::clone(&services.info_cache);
        let info = info::read_stored(directory, info_cache.as_ref(), gallery_id, token)
            .unwrap_or_else(|| SpiderInfo {
                gid: gallery_id,
                token: token.to_owned(),
                pages: 0,
                p_token_map: BTreeMap::new(),
                preview_per_page: -1,
            });
        Self {
            engine: services.engine.clone(),
            info_cache,
            site: config.site,
            viewer: config.mpv_available,
            info,
            listed: BTreeSet::new(),
            resized: false,
            ended: false,
        }
    }

    /// The page count, once stored or read from the site.
    #[must_use]
    pub fn pages(&self) -> Option<usize> {
        usize::try_from(self.info.pages)
            .ok()
            .filter(|pages| *pages > 0)
    }

    /// The known page tokens by page, in lower case.
    #[must_use]
    pub fn tokens(&self) -> BTreeMap<usize, String> {
        self.info
            .p_token_map
            .iter()
            .filter(|(_, token)| is_page_token(token))
            .filter_map(|(page, token)| {
                Some((usize::try_from(*page).ok()?, token.to_ascii_lowercase()))
            })
            .collect()
    }

    /// Takes tokens the caller already has, such as those of a gallery page's
    /// own previews. [`GalleryTokens::save`] or the next document read puts
    /// them into the cache.
    pub fn add(&mut self, tokens: &BTreeMap<i32, String>) {
        for (page, token) in tokens {
            if *page >= 0 && is_page_token(token) {
                self.info.p_token_map.insert(*page, token.clone());
            }
        }
    }

    /// Puts what is known into the info cache, merged with what is there; a
    /// gallery with an unknown page count has no entry. It writes a file.
    pub fn save(&self) {
        if self.pages().is_some() {
            info::write_cache(self.info_cache.as_ref(), &self.info);
        }
    }

    fn knows(&self, page: usize) -> bool {
        i32::try_from(page)
            .ok()
            .and_then(|page| self.info.p_token_map.get(&page))
            .is_some_and(|token| is_page_token(token))
    }

    /// The document to read for the tokens of `wanted` that are not known;
    /// `None` when all are known or the site lists nothing more. While the
    /// page count is unknown a document is named even for no wanted page.
    #[must_use]
    pub fn next(&self, wanted: &[usize]) -> Option<Document> {
        if self.ended {
            return None;
        }
        let pages = self.pages();
        let mut missing = wanted
            .iter()
            .copied()
            .filter(|page| pages.is_none_or(|pages| *page < pages) && !self.knows(*page))
            .peekable();
        if pages.is_some() && missing.peek().is_none() {
            return None;
        }
        if self.viewer {
            return Some(Document(Kind::Viewer));
        }
        // The first preview page tells the count and the preview size.
        let size = self.info.preview_per_page;
        if pages.is_none() || size <= 0 {
            return (!self.listed.contains(&0)).then_some(Document(Kind::Previews(0)));
        }
        missing
            .filter_map(|page| i32::try_from(page).ok())
            .map(|page| preview_page(page, size))
            .find(|preview| !self.listed.contains(preview))
            .map(|preview| Document(Kind::Previews(preview)))
    }

    /// Requests `document`, takes its tokens and puts them into the info
    /// cache. Dropping the future drops the request. A multi-page viewer that
    /// cannot be read leaves the preview pages to be named instead.
    ///
    /// # Errors
    /// The engine's error of the request.
    pub async fn read(&mut self, document: Document) -> Result<(), Error> {
        let (gid, token) = (self.info.gid, self.info.token.clone());
        match document.0 {
            Kind::Viewer => match self.engine.page_tokens(self.site, gid, &token).await {
                Ok(tokens) if !tokens.is_empty() => self.take_all(tokens),
                Ok(_) => self.viewer = false,
                // The page is not a viewer, as for an account without one;
                // a ban, a sign-in or a lost connection is not that, and
                // neither is a site that is busy or limits the pace.
                Err(error @ Error::HttpStatus(429 | 500..=599)) => return Err(error),
                Err(
                    error @ (Error::ParseFailure
                    | Error::HttpStatus(_)
                    | Error::Failure(Failure::Other(_))),
                ) => {
                    log::warn!("viewer tokens unavailable: {error}");
                    self.viewer = false;
                }
                Err(error) => return Err(error),
            },
            Kind::Previews(index) => {
                let url = navigation_url(
                    self.site,
                    &Navigation::Detail {
                        gid,
                        token,
                        index,
                        all_comments: false,
                    },
                );
                let page = self.engine.previews(self.site, &url).await?;
                self.take_previews(index, page.total, &page.previews);
            }
        }
        self.cache().await;
        Ok(())
    }

    /// The viewer lists the whole gallery, so nothing is left to read, unless
    /// it gives a page no token: the preview pages are read for that one.
    fn take_all(&mut self, tokens: Vec<String>) {
        self.info.pages = i32::try_from(tokens.len()).unwrap_or(i32::MAX);
        let mut complete = true;
        for (page, token) in (0..).zip(tokens) {
            if is_page_token(&token) {
                self.info.p_token_map.insert(page, token);
            } else {
                complete = false;
            }
        }
        self.viewer = false;
        self.ended = complete;
    }

    fn take_previews(&mut self, index: i32, total: i32, previews: &[GalleryPreview]) {
        let known = self.tokens().len();
        let (size, counted) = (self.info.preview_per_page, self.pages().is_some());
        self.listed.insert(index);
        self.info.pages = total;
        // Only an empty preview page is refused, which the engine reports as an
        // error; it would bring no new token and end the reading below.
        let _ = info::apply_previews(&mut self.info, index, previews);
        let resized = self.info.preview_per_page != size;
        if resized {
            self.listed.retain(|listed| *listed == index);
        }
        // Without a new token, only the first look at the count and one change
        // of the preview size are progress.
        let learned = !counted || resized && !self.resized;
        self.resized |= resized && counted;
        self.ended = self.tokens().len() <= known && !learned;
    }

    async fn cache(&self) {
        if self.pages().is_none() {
            return;
        }
        let cache = Arc::clone(&self.info_cache);
        let info = self.info.clone();
        // A write that fails is logged where it is made.
        let _ = tokio::task::spawn_blocking(move || info::write_cache(cache.as_ref(), &info)).await;
    }
}
