//! Gallery catalog and detail protocols.

use serde::{Deserialize, Serialize};
use serde_json::Value;

const PUBLIC_HOST: &str = "e-hentai.org";
const RESTRICTED_HOST: &str = "exhentai.org";

/// Gallery site shared by gallery request planners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GallerySite {
    /// Public e-hentai site.
    #[serde(rename = "public")]
    Public,
    /// Restricted exhentai site.
    #[serde(rename = "exHentai")]
    ExHentai,
}

impl GallerySite {
    pub(crate) fn host(self) -> &'static str {
        match self {
            Self::Public => PUBLIC_HOST,
            Self::ExHentai => RESTRICTED_HOST,
        }
    }
}

/// Ordered HTML form field shared by gallery planners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    /// Field name.
    pub name: String,
    /// Opaque field value.
    pub value: String,
}

mod error;
pub mod listing;
pub mod mutations;
pub mod pages;
pub mod transport;

pub use error::Error;
pub use listing::{
    favorites, favorites_url, list, list_url, list_url_parser, list_url_text, navigation,
};
pub use mutations::{favorite_mutation, favorite_note, rate, tag_vote, tags};
pub use pages::{
    archive, archive_request, comment_vote, comments, detail, image_hash, metadata, preview, token,
};
pub use transport::{network_policy, request, site_links};

/// Reads a signed integer from either a JSON number or the quoted numeric form
/// accepted by the response APIs.
fn lenient_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

/// Reads a floating-point value from either a JSON number or the quoted numeric
/// form accepted by the response APIs.
fn lenient_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}
