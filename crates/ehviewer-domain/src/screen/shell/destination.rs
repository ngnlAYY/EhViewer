//! The shell's destinations and the drawer items that lead to them.

/// A destination without its arguments: where the shell is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Screen {
    /// Sign-in.
    SignIn,
    /// Sign-in through the site's own page in a `WebView`.
    WebViewSignIn,
    /// The home list.
    HomePage,
    /// The subscriptions list.
    Subscription,
    /// What's hot.
    Whatshot,
    /// The toplists.
    Toplist,
    /// The favourites.
    Favourites,
    /// The history.
    History,
    /// The downloads list.
    Downloads,
    /// The settings.
    Settings,
    /// The download settings screen.
    DownloadSettings,
    /// The EH settings page.
    EhSettings,
    /// The privacy settings page.
    PrivacySettings,
    /// The advanced settings page.
    AdvancedSettings,
    /// The about page.
    AboutSettings,
    /// The filter list.
    Filter,
    /// The site's tag subscriptions in a `WebView`.
    MyTags,
    /// The site's own configuration in a `WebView`.
    UserConfig,
    /// The libraries the application uses and their licenses.
    Licenses,
    /// A gallery list opened with a query.
    GalleryList,
    /// A gallery's detail page.
    GalleryDetail,
    /// A gallery's comments.
    GalleryComments,
    /// The page-opening progress screen.
    Progress,
    /// The reader.
    Reader,
    /// The image search.
    ImageSearch,
}

/// A destination with its typed arguments. `L` is the caller's gallery-list
/// query value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Destination<L> {
    /// Sign-in.
    SignIn,
    /// Sign-in through the site's own page in a `WebView`.
    WebViewSignIn,
    /// The home list.
    HomePage,
    /// The subscriptions list.
    Subscription,
    /// What's hot.
    Whatshot,
    /// The toplists.
    Toplist,
    /// The favourites.
    Favourites,
    /// The history.
    History,
    /// The downloads list.
    Downloads,
    /// The settings.
    Settings,
    /// The download settings screen.
    DownloadSettings,
    /// The EH settings page.
    EhSettings,
    /// The privacy settings page.
    PrivacySettings,
    /// The advanced settings page.
    AdvancedSettings,
    /// The about page.
    AboutSettings,
    /// The filter list.
    Filter,
    /// The site's tag subscriptions in a `WebView`.
    MyTags,
    /// The site's own configuration in a `WebView`.
    UserConfig,
    /// The libraries the application uses and their licenses.
    Licenses,
    /// A gallery list with its query.
    GalleryList(L),
    /// A gallery's detail page, opened from its identifier and token.
    GalleryDetail {
        /// The gallery identifier.
        gid: i64,
        /// The gallery token.
        token: String,
        /// The page of the gallery a link names, counted as the progress
        /// screen's page index; `0` when no link names one.
        page: i32,
    },
    /// A gallery's comments, from the detail page the cache holds.
    GalleryComments {
        /// The gallery identifier.
        gid: i64,
    },
    /// The progress screen that resolves a reader page to its gallery.
    Progress {
        /// The gallery identifier.
        gid: i64,
        /// The page token.
        page_token: String,
        /// The zero-based page index.
        page_index: i32,
    },
    /// The reader on a gallery, from its identifier and token.
    Reader {
        /// The gallery identifier.
        gid: i64,
        /// The gallery token.
        token: String,
        /// The page to open, counted from zero; `-1` continues where the
        /// reader stopped.
        page: i32,
    },
    /// The reader on an archive, by file path or content URI text.
    ReaderArchive {
        /// The path or URI text.
        source: String,
    },
    /// The image search, which opens a list of the galleries with a picked
    /// image.
    ImageSearch,
}

impl<L> Destination<L> {
    /// The destination without its arguments.
    #[must_use]
    pub const fn screen(&self) -> Screen {
        match self {
            Self::SignIn => Screen::SignIn,
            Self::WebViewSignIn => Screen::WebViewSignIn,
            Self::HomePage => Screen::HomePage,
            Self::Subscription => Screen::Subscription,
            Self::Whatshot => Screen::Whatshot,
            Self::Toplist => Screen::Toplist,
            Self::Favourites => Screen::Favourites,
            Self::History => Screen::History,
            Self::Downloads => Screen::Downloads,
            Self::Settings => Screen::Settings,
            Self::DownloadSettings => Screen::DownloadSettings,
            Self::EhSettings => Screen::EhSettings,
            Self::PrivacySettings => Screen::PrivacySettings,
            Self::AdvancedSettings => Screen::AdvancedSettings,
            Self::AboutSettings => Screen::AboutSettings,
            Self::Filter => Screen::Filter,
            Self::MyTags => Screen::MyTags,
            Self::UserConfig => Screen::UserConfig,
            Self::Licenses => Screen::Licenses,
            Self::GalleryList(_) => Screen::GalleryList,
            Self::GalleryDetail { .. } => Screen::GalleryDetail,
            Self::GalleryComments { .. } => Screen::GalleryComments,
            Self::Progress { .. } => Screen::Progress,
            Self::Reader { .. } | Self::ReaderArchive { .. } => Screen::Reader,
            Self::ImageSearch => Screen::ImageSearch,
        }
    }
}

/// The icon a drawer item shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawerIcon {
    /// Home.
    Home,
    /// Subscriptions.
    Subscriptions,
    /// Whatshot.
    Whatshot,
    /// A numbered list.
    FormatListNumbered,
    /// A heart.
    Favorite,
    /// A clock with an arrow.
    History,
    /// A download arrow.
    Download,
    /// A gear.
    Settings,
}

/// An entry of the navigation drawer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawerItem {
    /// The home list.
    HomePage,
    /// The subscriptions list.
    Subscription,
    /// What's hot.
    Whatshot,
    /// The toplists.
    Toplist,
    /// The favourites.
    Favourites,
    /// The history.
    History,
    /// The downloads list.
    Downloads,
    /// The settings.
    Settings,
}

impl DrawerItem {
    /// The items in the order the drawer lists them; the launch-page setting
    /// indexes this order.
    pub const ALL: [Self; 8] = [
        Self::HomePage,
        Self::Subscription,
        Self::Whatshot,
        Self::Toplist,
        Self::Favourites,
        Self::History,
        Self::Downloads,
        Self::Settings,
    ];

    /// The item at a launch-page setting value, `None` outside `0..8`.
    #[must_use]
    pub fn from_launch_page(index: i32) -> Option<Self> {
        usize::try_from(index)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
    }

    /// The screen the item opens.
    #[must_use]
    pub const fn screen(self) -> Screen {
        match self {
            Self::HomePage => Screen::HomePage,
            Self::Subscription => Screen::Subscription,
            Self::Whatshot => Screen::Whatshot,
            Self::Toplist => Screen::Toplist,
            Self::Favourites => Screen::Favourites,
            Self::History => Screen::History,
            Self::Downloads => Screen::Downloads,
            Self::Settings => Screen::Settings,
        }
    }

    /// The destination the item opens.
    #[must_use]
    pub const fn destination<L>(self) -> Destination<L> {
        match self {
            Self::HomePage => Destination::HomePage,
            Self::Subscription => Destination::Subscription,
            Self::Whatshot => Destination::Whatshot,
            Self::Toplist => Destination::Toplist,
            Self::Favourites => Destination::Favourites,
            Self::History => Destination::History,
            Self::Downloads => Destination::Downloads,
            Self::Settings => Destination::Settings,
        }
    }

    /// The icon the item shows.
    #[must_use]
    pub const fn icon(self) -> DrawerIcon {
        match self {
            Self::HomePage => DrawerIcon::Home,
            Self::Subscription => DrawerIcon::Subscriptions,
            Self::Whatshot => DrawerIcon::Whatshot,
            Self::Toplist => DrawerIcon::FormatListNumbered,
            Self::Favourites => DrawerIcon::Favorite,
            Self::History => DrawerIcon::History,
            Self::Downloads => DrawerIcon::Download,
            Self::Settings => DrawerIcon::Settings,
        }
    }

    /// The item selected while `current` shows: the one whose screen it is.
    #[must_use]
    pub fn selected(current: Screen) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.screen() == current)
    }
}

/// A gallery named by its identifier and token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GalleryRef {
    /// The gallery identifier.
    pub gid: i64,
    /// The gallery token.
    pub token: String,
}

/// A reader page named by its gallery, page token and index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageRef {
    /// The gallery identifier.
    pub gid: i64,
    /// The page token.
    pub token: String,
    /// The zero-based page index.
    pub page_index: i32,
}

/// The URL grammars the shell reads, supplied by the caller from the site
/// parsers. `strict` requires the scheme, host and path prefix; otherwise the
/// identifiers are searched anywhere in the text.
pub trait Links {
    /// The caller's gallery-list query value.
    type List;

    /// The list a gallery-list URL describes.
    fn list(&self, url: &str) -> Option<Self::List>;

    /// The gallery a detail URL names.
    fn detail(&self, url: &str, strict: bool) -> Option<GalleryRef>;

    /// The reader page a page URL names.
    fn page(&self, url: &str, strict: bool) -> Option<PageRef>;

    /// The list that searches `keyword`.
    fn keyword_list(&self, keyword: &str) -> Self::List;

    /// The list that searches by the image hash `hash`.
    fn image_search_list(&self, hash: &str) -> Self::List;
}

/// The destination a URL opens: a gallery list first, then a gallery detail,
/// then a reader page; `None` for an empty or unrecognised URL.
#[must_use]
pub fn url_destination<K: Links>(links: &K, url: &str) -> Option<Destination<K::List>> {
    if url.is_empty() {
        return None;
    }
    if let Some(list) = links.list(url) {
        return Some(Destination::GalleryList(list));
    }
    if let Some(GalleryRef { gid, token }) = links.detail(url, true) {
        return Some(Destination::GalleryDetail {
            gid,
            token,
            page: 0,
        });
    }
    links.page(url, true).map(
        |PageRef {
             gid,
             token,
             page_index,
         }| Destination::Progress {
            gid,
            page_token: token,
            page_index,
        },
    )
}

#[cfg(test)]
mod tests;
