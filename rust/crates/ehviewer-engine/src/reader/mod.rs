//! Reader operations: the original image, page tokens, reader pages and
//! gallery tokens.

use ehviewer_domain::contracts::ReaderPage;
use ehviewer_http::ApiRequest;
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{GalleryRequest, build};
use ehviewer_net::gallery::token;
use ehviewer_net::reader::{mpv, page};

use crate::engine::{Engine, Parsed, Rejection};
use crate::error::Error;

impl Engine {
    /// The location of the original image at `url`, which the site answers
    /// with a redirect that is not followed.
    ///
    /// # Errors
    /// [`Error::InsufficientGp`] when the location is the login bounce or
    /// the answer has none and no other fact explains it, and the errors of
    /// an empty, challenged or non-2xx answer without one.
    pub async fn original_image_url(
        &self,
        url: &str,
        referer: Option<&str>,
    ) -> Result<String, Error> {
        // The plan does not depend on the gallery site.
        let plan = Exchange::OriginalImage {
            url: url.to_owned(),
            referer: referer.map(str::to_owned),
        }
        .plan(GallerySite::Public);
        match self.transport().original_image_location(&plan).await {
            Err(ehviewer_http::Error::MissingLocation(response)) => {
                Err(self.classify(&response, Rejection::Rethrow(Error::InsufficientGp)))
            }
            other => Ok(other?),
        }
    }

    /// The page tokens of a gallery, in page order, from its multi-page
    /// viewer.
    ///
    /// # Errors
    /// The errors of page reads.
    pub async fn page_tokens(
        &self,
        site: GallerySite,
        gid: i64,
        token: &str,
    ) -> Result<Vec<String>, Error> {
        let plan = Exchange::MultiPageViewer {
            gid,
            token: token.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, |text| Ok(mpv::parse(text)?.tokens))
            .await
    }

    /// Reads the reader page at `url` of a gallery.
    ///
    /// # Errors
    /// The errors of page reads.
    pub async fn gallery_page(
        &self,
        site: GallerySite,
        url: &str,
        gid: i64,
        token: &str,
    ) -> Result<ReaderPage, Error> {
        let plan = Exchange::GalleryPage {
            url: url.to_owned(),
            gid,
            token: token.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, reader_page).await
    }

    /// Reads page `index` (from zero) of a gallery through the API. The
    /// request carries the show key of the gallery's earlier pages; after the
    /// first page, the previous page's token makes its referer.
    ///
    /// # Errors
    /// The errors of API reads.
    pub async fn gallery_page_api(
        &self,
        site: GallerySite,
        gid: i64,
        index: i32,
        page_token: &str,
        show_key: Option<&str>,
        previous_token: Option<&str>,
    ) -> Result<ReaderPage, Error> {
        let plan = build(
            site,
            &GalleryRequest::ShowPage {
                gid,
                token: page_token.to_owned(),
                index,
                show_key: show_key.map(str::to_owned),
                previous_token: previous_token.map(str::to_owned),
            },
        );
        self.api(&ApiRequest::from(plan), None, reader_page).await
    }

    /// The gallery token of page `page` (from zero), given its page token.
    ///
    /// # Errors
    /// The errors of API reads.
    pub async fn gallery_token(
        &self,
        site: GallerySite,
        gid: i64,
        page_token: &str,
        page: i32,
    ) -> Result<String, Error> {
        let plan = build(
            site,
            &GalleryRequest::Token {
                gid,
                token: page_token.to_owned(),
                index: page,
            },
        );
        self.api(&ApiRequest::from(plan), None, |text| {
            Ok(token::parse(text)?.token)
        })
        .await
    }
}

/// Parses a reader page; a blank URL or key is not a page.
fn reader_page(text: &str) -> Parsed<ReaderPage> {
    let page = page::parse(text)?;
    let blank = |value: &str| value.trim().is_empty();
    let blank_option = |value: &Option<String>| value.as_deref().is_some_and(blank);
    if blank(&page.image_url)
        || blank_option(&page.skip_hath_key)
        || blank_option(&page.original_image_url)
        || blank_option(&page.show_key)
    {
        return Err(Rejection::Unparsed(
            "the reader page has a blank URL or key".to_owned(),
        ));
    }
    Ok(page)
}
