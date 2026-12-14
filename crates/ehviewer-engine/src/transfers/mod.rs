//! Transfer preparation: torrents and archives.

use std::time::Duration;

use ehviewer_domain::contracts::{ArchiveListPage, TorrentListPage};
use ehviewer_domain::session::Failure;
use ehviewer_net::cookie::store::site_cookies;
use ehviewer_net::engine_decision::{archive_list_needs_funds, torrent_key_prefix};
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::archive::{parse_list, parse_target};
use ehviewer_net::gallery::archive_request::{
    ArchiveRequestKind, GalleryArchiveRequest, plan as archive_plan,
};
use ehviewer_net::gallery::network_policy::{
    GalleryArchiveNullOutcome, GalleryArchiveParsedOutcome, plan_archive_download,
};
use ehviewer_net::{home, torrent};
use url::Url;

use crate::account::unparsed_message;
use crate::engine::{Engine, Rejection};
use crate::error::Error;
use crate::requests;

/// The message of an archive the site does not hand out.
const ARCHIVE_UNAVAILABLE: &str = "Archive unavailable";

/// The page whose cookies name the signed-in user.
const USER_PAGE: &str = "https://e-hentai.org";

impl Engine {
    /// Reads the torrents of a gallery.
    ///
    /// # Errors
    /// [`Error::ParseFailure`] for a page the parser rejects, and the errors
    /// of page reads.
    pub async fn torrent_list(
        &self,
        site: GallerySite,
        gid: i64,
        token: &str,
    ) -> Result<TorrentListPage, Error> {
        let plan = Exchange::TorrentList {
            gid,
            token: token.to_owned(),
        }
        .plan(site);
        self.page(&plan, None, |text| {
            torrent::parse(text).map_err(|_| Rejection::Unparsed)
        })
        .await
    }

    /// The torrent key: the user id the cookies name, then `x`, then the key
    /// of the home page. `None` when no user is signed in, without a
    /// request.
    ///
    /// # Errors
    /// [`Error::ParseFailure`] when the home page has no key, and the errors
    /// of page reads.
    pub async fn torrent_key(&self) -> Result<Option<String>, Error> {
        let stored = Url::parse(USER_PAGE)
            .ok()
            .and_then(|url| self.jar().stored(&url));
        let cookies = site_cookies(stored.as_deref());
        let Some(prefix) = torrent_key_prefix(cookies.member_id.as_deref()) else {
            return Ok(None);
        };
        let key = self
            .page(&Exchange::Home.plan(GallerySite::Public), None, |text| {
                home::parse_torrent_key(text).map_err(unparsed_message)
            })
            .await?;
        Ok(Some(format!("{prefix}{}", key.key)))
    }

    /// Reads the archive options of a gallery with the account's funds: the
    /// archive page names them on `e-hentai.org`, and `exhentai.org` has them
    /// read from the funds page first.
    ///
    /// # Errors
    /// The errors of page reads.
    pub async fn archive_list(
        &self,
        site: GallerySite,
        gid: i64,
        token: &str,
    ) -> Result<ArchiveListPage, Error> {
        let plan = archive_plan(&GalleryArchiveRequest {
            site,
            kind: ArchiveRequestKind::List,
            gid,
            token: token.to_owned(),
        });
        let funds = if archive_list_needs_funds(site) {
            Some(self.funds().await?)
        } else {
            None
        };
        let request = requests::get(&plan.url, Some(&plan.referer));
        let page = self
            .page(&request, None, |text| {
                Ok(parse_list(text, funds.is_none())?)
            })
            .await?;
        Ok(ArchiveListPage {
            funds: funds.or(page.funds),
            options: page.options,
        })
    }

    /// Requests the archive `resolution` (`org` for the original) of a
    /// gallery and returns its download URL.
    ///
    /// An H@H download is asked for once and has no URL to return: the result
    /// is `None`. Another archive is asked for up to twice, a second apart,
    /// while the site has not prepared it.
    ///
    /// # Errors
    /// `Failure::NoHathClient` and `Failure::InsufficientFunds` when the site
    /// says so, `Failure::Other` when the archive stays unavailable, and the
    /// errors of page reads.
    pub async fn archive_download(
        &self,
        site: GallerySite,
        gid: i64,
        token: &str,
        resolution: &str,
        is_hath: bool,
    ) -> Result<Option<String>, Error> {
        let plan = archive_plan(&GalleryArchiveRequest {
            site,
            kind: ArchiveRequestKind::Download {
                resolution: resolution.to_owned(),
                is_hath,
            },
            gid,
            token: token.to_owned(),
        });
        let request = requests::form_post(
            &plan.url,
            Some(&plan.referer),
            plan.origin.as_deref(),
            plan.form,
        );
        let policy = plan_archive_download(is_hath);
        for attempt in &policy.attempts {
            let delay = u64::try_from(attempt.delay_before_millis).unwrap_or(0);
            if delay != 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            let target = self
                .page(&request, None, |text| Ok(parse_target(text)?))
                .await?;
            if let Some(url) = target.url {
                return Ok(match policy.parsed_outcome {
                    GalleryArchiveParsedOutcome::ReturnUrl => Some(url),
                    GalleryArchiveParsedOutcome::ReturnNull => None,
                });
            }
        }
        match policy.exhausted_null_outcome {
            GalleryArchiveNullOutcome::ReturnNull => Ok(None),
            GalleryArchiveNullOutcome::ArchiveUnavailable => {
                Err(Failure::Other(ARCHIVE_UNAVAILABLE.to_owned()).into())
            }
        }
    }
}
