//! The host's side of the screens.

mod account;
mod comments;
mod configuration;
mod details;
mod downloads;
mod favorites;
mod filters;
mod history;
mod libraries;
mod lists;
mod readers;
mod search;
mod transfers;

use std::sync::Arc;

use ehviewer_effects::port::Effects;
use tokio::runtime::Handle;

pub use account::{Account, Failure, Handoff, Usage, Work};
pub use comments::Comments;
pub use configuration::{Backup, Build, Cleared, Configuration, FavoritesPage, Offer};
pub use details::{
    Borrowed, Details, Download, FavoriteChange, FavoriteFeed, Fetched, PreviewSettings, ReadFeed,
};
pub use downloads::{
    DefaultLabel, Downloads, Event as DownloadEvent, Feed as DownloadFeed, FilterMode,
    Item as DownloadItem, Options as DownloadOptions, SortMode,
};
pub use ehviewer_signin::web_page::{Cookies, Event, Settings, Surface};
pub use favorites::{CloudQuery, Favorites, LOCAL_PAGE_SIZE, LocalPage};
pub use filters::Filters;
pub use history::{Histories, Options as HistoryOptions, Page as HistoryPage};
pub use libraries::{Libraries, Library};
pub use lists::{ALL_CATEGORIES, Advanced, ListDisplay, Lists, LoadError, SearchOptions};
pub use readers::{Archive, Locked, Opened, Platform, Readers};
pub use search::{QuickSearch, Searches};
pub use transfers::{Torrents, Transfers};

/// Receives the sign-in page's events, on the thread that reports them.
pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// One `WebView` of the sign-in page with the cookie store it reads.
pub struct WebPage {
    /// Where the page is shown.
    pub surface: Box<dyn Surface + Send>,
    /// The cookie store the sign-in reads.
    pub cookies: Box<dyn Cookies + Send>,
    /// How the page is configured.
    pub settings: Settings,
}

/// Where the platform opens the sign-in page.
pub trait WebPages: Send + Sync {
    /// A page whose events go to `events`, or `None` when the platform has
    /// no `WebView`.
    fn open(&self, events: Sink) -> Option<WebPage>;
}

/// What the screen models need from the host. The host implements it over
/// its services; tests implement it over fakes.
pub trait Env: Send + Sync {
    /// The runtime every screen's work runs on.
    fn handle(&self) -> Handle;

    /// The platform effects the screens request.
    fn effects(&self) -> Arc<dyn Effects>;

    /// What the application says after it put a text on the clipboard;
    /// `None` where the system announces the copy itself.
    fn copy_notice(&self) -> Option<String>;

    /// The session operations of the sign-in screens.
    fn account(&self) -> Arc<dyn Account>;

    /// The platform's `WebView` of the sign-in page, when it has one.
    fn web_pages(&self) -> Option<Arc<dyn WebPages>>;

    /// The gallery lists' pages, search options and tag dictionary.
    fn lists(&self) -> Arc<dyn Lists>;

    /// The search bar's history, the quick searches and the image search.
    fn searches(&self) -> Arc<dyn Searches>;

    /// The gallery detail page, its previews, votes and downloads.
    fn details(&self) -> Arc<dyn Details>;

    /// The comments of a gallery.
    fn comments(&self) -> Arc<dyn Comments>;

    /// The torrent and archive lists of a gallery.
    fn transfers(&self) -> Arc<dyn Transfers>;

    /// The reader's page loaders, settings and progress.
    fn readers(&self) -> Arc<dyn Readers>;

    /// The download list, its labels and the download queue.
    fn downloads(&self) -> Arc<dyn Downloads>;

    /// The favorites lists, their categories and the batch actions.
    fn favorites(&self) -> Arc<dyn Favorites>;

    /// The paged history and its deletions.
    fn histories(&self) -> Arc<dyn Histories>;

    /// The stored settings and what the settings screens run.
    fn configuration(&self) -> Arc<dyn Configuration>;

    /// The stored filters.
    fn filters(&self) -> Arc<dyn Filters>;

    /// The libraries the application is built from.
    fn libraries(&self) -> Arc<dyn Libraries>;
}

impl<E: Env + ?Sized> Env for Arc<E> {
    fn handle(&self) -> Handle {
        (**self).handle()
    }

    fn effects(&self) -> Arc<dyn Effects> {
        (**self).effects()
    }

    fn copy_notice(&self) -> Option<String> {
        (**self).copy_notice()
    }

    fn account(&self) -> Arc<dyn Account> {
        (**self).account()
    }

    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        (**self).web_pages()
    }

    fn lists(&self) -> Arc<dyn Lists> {
        (**self).lists()
    }

    fn searches(&self) -> Arc<dyn Searches> {
        (**self).searches()
    }

    fn details(&self) -> Arc<dyn Details> {
        (**self).details()
    }

    fn comments(&self) -> Arc<dyn Comments> {
        (**self).comments()
    }

    fn transfers(&self) -> Arc<dyn Transfers> {
        (**self).transfers()
    }

    fn readers(&self) -> Arc<dyn Readers> {
        (**self).readers()
    }

    fn downloads(&self) -> Arc<dyn Downloads> {
        (**self).downloads()
    }

    fn favorites(&self) -> Arc<dyn Favorites> {
        (**self).favorites()
    }

    fn histories(&self) -> Arc<dyn Histories> {
        (**self).histories()
    }

    fn configuration(&self) -> Arc<dyn Configuration> {
        (**self).configuration()
    }

    fn filters(&self) -> Arc<dyn Filters> {
        (**self).filters()
    }

    fn libraries(&self) -> Arc<dyn Libraries> {
        (**self).libraries()
    }
}

#[cfg(test)]
mod tests;
