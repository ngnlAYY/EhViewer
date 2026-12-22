//! The surface of the site's own pages in a `WebView`: the handle of the
//! entry of my tags and of the user configuration.

use std::sync::Arc;

use ehviewer_i18n::{Catalog, Str};
use ehviewer_screens::settings::site_page::{Notice, SitePageModel, View};
use ehviewer_signin::web_page::Area;

use super::access::{Access, text};
use super::shell::Shell;
use super::web_view_sign_in::{PageArea, PageLoading};

/// What a site page's screen shows.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact the screen reads"
)]
pub struct SitePageSnapshot {
    /// The platform has a `WebView` for the page.
    pub available: bool,
    /// The `WebView` is on the screen.
    pub shown: bool,
    /// The page's loading state.
    pub loading: PageLoading,
    /// Back navigates inside the page.
    pub can_go_back: bool,
    /// The `WebViewClient.ERROR_*` code the page last reported.
    pub failure_code: Option<i32>,
    /// The apply action shows in the top bar.
    pub can_apply: bool,
    /// The message to show once, in the shell's locale.
    pub notice: Option<String>,
}

fn snapshot_of(view: View, catalog: Catalog) -> SitePageSnapshot {
    SitePageSnapshot {
        available: view.available,
        shown: view.shown,
        loading: view.loading.into(),
        can_go_back: view.can_go_back,
        failure_code: view.failure.map(|failure| failure.code),
        can_apply: view.can_apply,
        notice: view.notice.map(|notice| match notice {
            Notice::ApplyTip => text(catalog, Str::ApplyTip),
        }),
    }
}

/// The handle of the entry of a site page, my tags or the user
/// configuration. The platform's `WebView` reports its page events to the
/// model itself; the screen gives it the area it fills and sends the apply
/// action. Back goes through the shell.
#[derive(uniffi::Object)]
pub struct SitePageScreen {
    access: Access,
}

#[uniffi::export]
impl SitePageScreen {
    /// The handle of the site page (my tags or the user configuration) at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<SitePageSnapshot> {
        self.access
            .snapshot_with(|model: &SitePageModel, catalog, _| snapshot_of(model.view(), catalog))
    }

    /// The area of the window the page fills; the `WebView` shows with the
    /// first area and moves when the area changes.
    pub fn place(&self, area: PageArea) {
        let area = Area {
            left: area.left,
            top: area.top,
            width: area.width,
            height: area.height,
        };
        let _ = self
            .access
            .write::<SitePageModel, _>(|model| model.place(area));
    }

    /// The apply action: the configuration page's own apply control is
    /// pressed and the screen leaves.
    pub fn apply(&self) {
        let _ = self.access.write::<SitePageModel, _>(SitePageModel::apply);
    }

    /// The message was read.
    pub fn dismiss_notice(&self) {
        let _ = self
            .access
            .write::<SitePageModel, _>(SitePageModel::dismiss_notice);
    }
}

#[cfg(test)]
mod tests;
