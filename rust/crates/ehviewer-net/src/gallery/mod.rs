//! Gallery catalog and detail protocols.

mod lenient;
mod listing;
mod mutations;
mod pages;
mod transport;

pub use ehviewer_domain::session::GallerySite;
pub use listing::{favorites, favorites_url, list, list_url, list_url_parser, navigation};
pub use mutations::{favorite_mutation, favorite_note, rate, tag_vote, tags};
pub use pages::{
    archive, archive_request, comment_vote, comments, detail, image_hash, metadata, preview, token,
};
pub use transport::{request, site_links};
