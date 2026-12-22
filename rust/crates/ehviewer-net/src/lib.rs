//! Network request and response parsing for `EhViewer`.
//!
//! This crate owns remote-protocol knowledge: URL shapes, request plans, the
//! HTTP decisions around an exchange, cookies and HTML/JSON response parsing.
//! It depends on [`ehviewer_domain`] for the page types it produces. Parsers
//! accept response bytes or text and run on the host against checked-in
//! offline fixtures.

macro_rules! regex {
    ($pattern:literal $(,)?) => {{
        static REGEX: std::sync::OnceLock<regex_lite::Regex> = std::sync::OnceLock::new();
        REGEX.get_or_init(|| {
            regex_lite::Regex::new($pattern).expect("a source-controlled regex must compile")
        })
    }};
}

pub mod auth;
pub mod cache_keys;
pub mod cookie;
pub mod engine_decision;
mod error;
pub mod exchange;
pub mod gallery;
pub mod home;
mod html;
pub mod http_defaults;
pub mod news;
pub mod reader;
pub mod tag_translation;
mod text;
pub mod torrent;
pub mod updater;
pub mod user_config;

pub use error::Error;
pub use text::hex;
