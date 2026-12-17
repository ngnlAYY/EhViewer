//! Stateless screen decision rules and shell state machines of `EhViewer`.
//!
//! Each module owns one screen's decisions as typed actions in and effects or
//! updated state out.

pub mod gallery;
pub mod lists;
pub mod settings;
pub mod shell;

pub use gallery::{
    gallery_comments, gallery_detail, gallery_detail_body, gallery_transfers, progress, reader,
};
pub use lists::{
    download, favorites, gallery_list, history, image_search, list_paging, list_pull,
    list_selection, quick_searches, search_bar,
};
pub use settings::{about, advanced, eh_settings, filter, privacy, security};
pub use shell::{common_operations, image_limits, page_actions, web_view_sign_in};
