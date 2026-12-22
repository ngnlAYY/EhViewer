//! The destinations of the back stack as typed values of the boundary.

use ehviewer_i18n::{Catalog, Str};
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;
use ehviewer_screens::navigator::Target;

use super::access::text;

/// The query a gallery list opens with: what the site's list URL describes.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ListQuery {
    /// The list mode.
    pub mode: i32,
    /// The previous-page cursor.
    pub previous: Option<String>,
    /// The next-page cursor.
    pub next: Option<String>,
    /// The date or toplist page cursor.
    pub seek: Option<String>,
    /// The parsed range.
    pub range: i32,
    /// The category mask, `-1` when absent.
    pub category: i32,
    /// The search, uploader, tag or toplist value.
    pub keyword: Option<String>,
    /// The image-search hash.
    pub image_hash: Option<String>,
    /// The language index, `-1` when none.
    pub language: i32,
    /// The advanced-search option mask, `-1` when disabled.
    pub advanced_search: i32,
    /// The minimum rating, `-1` when disabled.
    pub minimum_rating: i32,
    /// The minimum page count, `-1` when disabled.
    pub page_from: i32,
    /// The maximum page count, `-1` when disabled.
    pub page_to: i32,
}

impl From<&GalleryListUrlState> for ListQuery {
    fn from(state: &GalleryListUrlState) -> Self {
        Self {
            mode: state.mode,
            previous: state.previous.clone(),
            next: state.next.clone(),
            seek: state.seek.clone(),
            range: state.range,
            category: state.category,
            keyword: state.keyword.clone(),
            image_hash: state.image_hash.clone(),
            language: state.language,
            advanced_search: state.advanced_search,
            minimum_rating: state.minimum_rating,
            page_from: state.page_from,
            page_to: state.page_to,
        }
    }
}

impl From<ListQuery> for GalleryListUrlState {
    fn from(query: ListQuery) -> Self {
        Self {
            mode: query.mode,
            previous: query.previous,
            next: query.next,
            seek: query.seek,
            range: query.range,
            category: query.category,
            keyword: query.keyword,
            image_hash: query.image_hash,
            language: query.language,
            advanced_search: query.advanced_search,
            minimum_rating: query.minimum_rating,
            page_from: query.page_from,
            page_to: query.page_to,
        }
    }
}

/// A destination with its arguments.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum Destination {
    /// Sign-in.
    SignIn,
    /// Sign-in through the site's own page.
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
    /// The download settings.
    DownloadSettings,
    /// The EH settings.
    EhSettings,
    /// The privacy settings.
    PrivacySettings,
    /// The advanced settings.
    AdvancedSettings,
    /// The about page.
    AboutSettings,
    /// The filter list.
    Filter,
    /// The site's tag subscriptions.
    MyTags,
    /// The site's own configuration.
    UserConfig,
    /// The libraries and their licenses.
    Licenses,
    /// A gallery list with its query.
    GalleryList {
        /// The query.
        query: ListQuery,
    },
    /// A gallery's detail page.
    GalleryDetail {
        /// The gallery identifier.
        gid: i64,
        /// The gallery token.
        token: String,
        /// The page a link names, `0` when none.
        page: i32,
    },
    /// A gallery's comments.
    GalleryComments {
        /// The gallery identifier.
        gid: i64,
    },
    /// The screen that resolves a reader page to its gallery.
    Progress {
        /// The gallery identifier.
        gid: i64,
        /// The page token.
        page_token: String,
        /// The zero-based page index.
        page_index: i32,
    },
    /// The reader on a gallery.
    Reader {
        /// The gallery identifier.
        gid: i64,
        /// The gallery token.
        token: String,
        /// The page to open from zero; `-1` continues where the reader
        /// stopped.
        page: i32,
    },
    /// The reader on an archive.
    ReaderArchive {
        /// The path or URI text.
        source: String,
    },
    /// The image search.
    ImageSearch,
}

impl Destination {
    /// The title the top bar shows for the destination, in the locale of
    /// `catalog`: the drawer label of a drawer destination, the title of
    /// the screen otherwise. A gallery list, a gallery's detail, the page
    /// resolver and the readers have no fixed title: their screens name
    /// their own content, and the title is empty.
    #[must_use]
    pub fn title(&self, catalog: Catalog) -> String {
        let key = match self {
            Self::SignIn => Str::SignIn,
            Self::WebViewSignIn => Str::SignInViaWebview,
            Self::HomePage => Str::Homepage,
            Self::Subscription => Str::Subscription,
            Self::Whatshot => Str::WhatsHot,
            Self::Toplist => Str::Toplist,
            Self::Favourites => Str::Favourite,
            Self::History => Str::History,
            Self::Downloads => Str::Downloads,
            Self::Settings => Str::Settings,
            Self::DownloadSettings => Str::SettingsDownload,
            Self::EhSettings => Str::SettingsEh,
            Self::PrivacySettings => Str::SettingsPrivacy,
            Self::AdvancedSettings => Str::SettingsAdvanced,
            Self::AboutSettings => Str::SettingsAbout,
            Self::Filter => Str::Filter,
            Self::MyTags => Str::MyTags,
            Self::UserConfig => Str::UConfig,
            Self::Licenses => Str::License,
            Self::ImageSearch => Str::ImageSearch,
            Self::GalleryComments { .. } => Str::GalleryComments,
            Self::GalleryList { .. }
            | Self::GalleryDetail { .. }
            | Self::Progress { .. }
            | Self::Reader { .. }
            | Self::ReaderArchive { .. } => return String::new(),
        };
        text(catalog, key)
    }
}

impl From<&Target> for Destination {
    fn from(target: &Target) -> Self {
        match target {
            Target::SignIn => Self::SignIn,
            Target::WebViewSignIn => Self::WebViewSignIn,
            Target::HomePage => Self::HomePage,
            Target::Subscription => Self::Subscription,
            Target::Whatshot => Self::Whatshot,
            Target::Toplist => Self::Toplist,
            Target::Favourites => Self::Favourites,
            Target::History => Self::History,
            Target::Downloads => Self::Downloads,
            Target::Settings => Self::Settings,
            Target::DownloadSettings => Self::DownloadSettings,
            Target::EhSettings => Self::EhSettings,
            Target::PrivacySettings => Self::PrivacySettings,
            Target::AdvancedSettings => Self::AdvancedSettings,
            Target::AboutSettings => Self::AboutSettings,
            Target::Filter => Self::Filter,
            Target::MyTags => Self::MyTags,
            Target::UserConfig => Self::UserConfig,
            Target::Licenses => Self::Licenses,
            Target::GalleryList(query) => Self::GalleryList {
                query: query.into(),
            },
            Target::GalleryDetail { gid, token, page } => Self::GalleryDetail {
                gid: *gid,
                token: token.clone(),
                page: *page,
            },
            Target::GalleryComments { gid } => Self::GalleryComments { gid: *gid },
            Target::Progress {
                gid,
                page_token,
                page_index,
            } => Self::Progress {
                gid: *gid,
                page_token: page_token.clone(),
                page_index: *page_index,
            },
            Target::Reader { gid, token, page } => Self::Reader {
                gid: *gid,
                token: token.clone(),
                page: *page,
            },
            Target::ReaderArchive { source } => Self::ReaderArchive {
                source: source.clone(),
            },
            Target::ImageSearch => Self::ImageSearch,
        }
    }
}

impl From<Destination> for Target {
    fn from(destination: Destination) -> Self {
        match destination {
            Destination::SignIn => Self::SignIn,
            Destination::WebViewSignIn => Self::WebViewSignIn,
            Destination::HomePage => Self::HomePage,
            Destination::Subscription => Self::Subscription,
            Destination::Whatshot => Self::Whatshot,
            Destination::Toplist => Self::Toplist,
            Destination::Favourites => Self::Favourites,
            Destination::History => Self::History,
            Destination::Downloads => Self::Downloads,
            Destination::Settings => Self::Settings,
            Destination::DownloadSettings => Self::DownloadSettings,
            Destination::EhSettings => Self::EhSettings,
            Destination::PrivacySettings => Self::PrivacySettings,
            Destination::AdvancedSettings => Self::AdvancedSettings,
            Destination::AboutSettings => Self::AboutSettings,
            Destination::Filter => Self::Filter,
            Destination::MyTags => Self::MyTags,
            Destination::UserConfig => Self::UserConfig,
            Destination::Licenses => Self::Licenses,
            Destination::GalleryList { query } => Self::GalleryList(query.into()),
            Destination::GalleryDetail { gid, token, page } => {
                Self::GalleryDetail { gid, token, page }
            }
            Destination::GalleryComments { gid } => Self::GalleryComments { gid },
            Destination::Progress {
                gid,
                page_token,
                page_index,
            } => Self::Progress {
                gid,
                page_token,
                page_index,
            },
            Destination::Reader { gid, token, page } => Self::Reader { gid, token, page },
            Destination::ReaderArchive { source } => Self::ReaderArchive { source },
            Destination::ImageSearch => Self::ImageSearch,
        }
    }
}
