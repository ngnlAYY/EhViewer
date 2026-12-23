//! Screen decision rules and shell state machines of `EhViewer`.
//!
//! Each module takes typed actions and returns effects. One whose `update` is a
//! free function keeps nothing between actions, so each action carries the facts
//! its step reads. [`shell`] is the activity around the screens.

mod gallery;
mod lists;
mod settings;
pub mod shell;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use gallery::{
    common_operations, gallery_comments, gallery_detail, gallery_detail_body, gallery_transfers,
    page_actions, progress, reader,
};
pub use lists::{
    download, favorites, gallery_list, history, image_search, list_paging, list_pull,
    list_selection, quick_searches, search_bar,
};
pub use settings::{
    about, advanced, eh_settings, filter, image_limits, privacy, security, web_view_sign_in,
};
