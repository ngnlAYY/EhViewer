//! The screen models: the stateful layer between the screen decisions of
//! `ehviewer-screen-rules` and a renderer.
//!
//! The crate depends on no UI toolkit and no platform. A renderer reads
//! plain, semantic view data and sends typed actions; the host supplies its
//! runtime and platform effects through the [`Env`](env::Env) port.
//!
//! - `env`: the [`Env`](env::Env) port.
//! - `base`: [`Base`](base::Base), what every model holds: its work, its
//!   revision and its commands.
//! - `scope`: [`Scope`](scope::Scope), the work of one screen on the host's
//!   runtime, and the [`Slot`](scope::Slot) that drops the answers of
//!   superseded requests.
//! - `search_bar`: [`Bar`](search_bar::Bar), the search bar of the list
//!   screens: its suggestions, the recorded searches and the search it applies.
//! - `router`: [`Router`](router::Router), the owner of the platform's
//!   events, which hands each answer to the screen that asked.
//! - `view`: [`Changes`](view::Changes), the revision counter a renderer
//!   polls or waits on, and [`RowChanges`](view::RowChanges), which rows of a
//!   list changed.
//! - `navigator`: [`Navigator`](navigator::Navigator), the back stack over
//!   the shell's state, and the saved stack.
//! - `root`: [`Root`](root::Root), the application root the navigator holds:
//!   the sign-in gate, the drawer, the notification permission and the URL
//!   prompt.
//! - `factory`: [`Screens`](factory::Screens), which builds the model of each
//!   destination that has one.
//! - `gallery_actions`: [`GalleryActions`](gallery_actions::GalleryActions),
//!   the long-press actions of the galleries a screen lists.
//! - `account_button`: [`AccountButton`](account_button::AccountButton), the
//!   account button of the list screens' bars and the image limits dialog.
//! - `downloads`: [`DownloadsModel`](downloads::DownloadsModel), the download list,
//!   its groups and the queue commands.
//! - `favorites`: [`FavoritesModel`](favorites::FavoritesModel), the local and
//!   cloud favorites, their categories and the batch actions on a selection.
//! - `gallery_comments`: [`GalleryCommentsModel`](gallery_comments::GalleryCommentsModel),
//!   a gallery's comments, the composer and the votes.
//! - `gallery_detail`: [`GalleryDetailModel`](gallery_detail::GalleryDetailModel),
//!   a gallery's detail page, its previews and toolbar.
//! - `gallery_list`: [`GalleryListModel`](gallery_list::GalleryListModel), the
//!   lists of galleries.
//! - `image_search`: [`ImageSearchModel`](image_search::ImageSearchModel), the
//!   search by a picked image.
//! - `history`: [`HistoryModel`](history::HistoryModel), the visited galleries,
//!   their search and their deletion.
//! - `progress`: [`ProgressModel`](progress::ProgressModel), the screen that
//!   resolves a link to a gallery's page.
//! - `reader`: [`ReaderModel`](reader::ReaderModel), a gallery's or an archive's
//!   pages, slider, taps, settings and page actions.
//! - `settings`: [`SettingsModel`](settings::SettingsModel) and the settings
//!   pages, with the application lock.
//! - `sign_in`: [`SignInModel`](sign_in::SignInModel), the password form and
//!   guest mode.
//! - `web_view_sign_in`: [`WebViewSignInModel`](web_view_sign_in::WebViewSignInModel),
//!   signing in through the site's own page.

pub mod account_button;
pub mod base;
pub mod downloads;
pub mod env;
pub mod factory;
pub mod favorites;
pub mod gallery_actions;
pub mod gallery_comments;
pub mod gallery_detail;
pub mod gallery_list;
pub mod history;
pub mod image_search;
pub mod navigator;
pub mod progress;
pub mod reader;
pub mod root;
pub mod router;
pub mod scope;
pub mod search_bar;
pub mod settings;
pub mod sign_in;
pub mod view;
pub mod web_view_sign_in;

#[cfg(test)]
mod testing;
