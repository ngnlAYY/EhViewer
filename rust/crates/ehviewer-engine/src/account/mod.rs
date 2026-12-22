//! Account operations: sign-in, profile, settings, image limits, funds and
//! news.

use ehviewer_domain::contracts::{
    AccountProfile, ArchiveFunds, FavoriteCategories, ImageLimits, SignInIdentity,
};
use ehviewer_http::Credentials;
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::{auth, home, news, user_config};
use futures_util::future::try_join;

use crate::engine::{Engine, Rejection};
use crate::error::Error;

/// The account's image limits and funds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImageUsage {
    /// The usage, the maximum and the reset cost.
    pub limits: ImageLimits,
    /// The GP and credits.
    pub funds: ArchiveFunds,
}

/// Sign-in, profile and settings pages carry no gallery site; the plans of
/// these exchanges are the same on both.
const SITE: GallerySite = GallerySite::Public;

impl Engine {
    /// Signs in with `credentials` and returns the identity the site reports.
    ///
    /// # Errors
    /// The site's message when it rejects the credentials, and the errors of
    /// [`Engine`] page reads.
    pub async fn sign_in(&self, credentials: &Credentials) -> Result<SignInIdentity, Error> {
        let plan = Exchange::SignIn.plan(SITE);
        self.page(&plan, Some(credentials), |text| {
            Ok(auth::sign_in::parse(text)?)
        })
        .await
    }

    /// Reads the profile of the signed-in account: the forums index names the
    /// profile page, which names the display name and avatar.
    ///
    /// # Errors
    /// The errors of page reads; a signed-out forums index is
    /// `Failure::NeedLogin`.
    pub async fn profile(&self) -> Result<AccountProfile, Error> {
        let index = Exchange::Forums.plan(SITE);
        let url = self
            .page(&index, None, |text| Ok(auth::profile::parse_url(text)?))
            .await?;
        let page = Exchange::Profile { url }.plan(SITE);
        self.page(&page, None, |text| Ok(auth::profile::parse(text)?))
            .await
    }

    /// Reads the favorite category names of the site's settings page.
    ///
    /// `exhentai.org` may redirect on the first visit, so its page is read
    /// twice at most: the first failure is dropped and the second is the
    /// operation's.
    ///
    /// # Errors
    /// The errors of page reads; the body is a parse failure only when it is
    /// empty or not UTF-8.
    pub async fn user_config(&self, site: GallerySite) -> Result<FavoriteCategories, Error> {
        let plan = Exchange::UserConfig.plan(site);
        for _ in 1..plan.attempts {
            if let Ok(categories) = self.settings_page(&plan).await {
                return Ok(categories);
            }
        }
        self.settings_page(&plan).await
    }

    async fn settings_page(
        &self,
        plan: &ehviewer_net::exchange::Plan,
    ) -> Result<FavoriteCategories, Error> {
        self.page(plan, None, |text| Ok(user_config::parse(text)))
            .await
    }

    /// Reads the image limits and the funds, concurrently.
    ///
    /// # Errors
    /// The first error of the two reads.
    pub async fn image_limits(&self) -> Result<ImageUsage, Error> {
        let limits = async {
            self.page(&Exchange::Home.plan(SITE), None, |text| {
                Ok(home::parse(text)?)
            })
            .await
        };
        let (limits, funds) = try_join(limits, self.funds()).await?;
        Ok(ImageUsage { limits, funds })
    }

    /// Resets the image quota, which costs the reset cost in GP.
    ///
    /// # Errors
    /// `Failure::InsufficientFunds` when the site refuses for lack of funds.
    pub async fn reset_image_limits(&self) -> Result<(), Error> {
        let plan = Exchange::ResetImageLimits.plan(SITE);
        self.page(&plan, None, |text| {
            home::parse_reset_limits(text)
                .map(|_| ())
                .map_err(Rejection::from)
        })
        .await
    }

    /// Reads the GP and credits of the funds page.
    pub(crate) async fn funds(&self) -> Result<ArchiveFunds, Error> {
        self.page(&Exchange::Funds.plan(SITE), None, |text| {
            home::parse_funds(text).map_err(unparsed_message)
        })
        .await
    }

    /// Reads the news page and returns its event pane, when `parse` is set
    /// and the page has one; the page is read and checked either way.
    ///
    /// # Errors
    /// The errors of page reads.
    pub async fn news(&self, parse: bool) -> Result<Option<String>, Error> {
        let plan = Exchange::News.plan(SITE);
        if parse {
            self.page(&plan, None, |text| Ok(news::parse(text)?.event_html))
                .await
        } else {
            self.page_bytes(&plan, None, |_| Ok(None)).await
        }
    }
}

/// A parser's plain message is a parse failure; its other failures are the
/// site's.
pub(crate) fn unparsed_message(error: ehviewer_net::Error) -> Rejection {
    match error {
        ehviewer_net::Error::Invalid(message) => Rejection::Unparsed(message),
        other => other.into(),
    }
}
