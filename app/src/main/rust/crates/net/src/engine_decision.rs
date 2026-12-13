//! The decisions `EhEngine` makes around its exchanges ([ADR 0011]):
//! - whether a response landed on the forums' login bounce;
//! - what the original-image response's `Location` means;
//! - whether the torrent key needs `home.php`, and its prefix;
//! - whether the archive list needs the GP funds;
//! - whether a favorites category is valid;
//! - the pause between favorites added one by one.
//!
//! Android passes the facts Ktor gives it, such as a URL's first path segment
//! from `Url.segments`, and acts on the outcome.
//!
//! [ADR 0011]: ../../../../../../docs/rewrite/adr/0011-rust-decides-http.md

use eh_domain::contracts::{ApiEnvelope, RustError};
use serde::{Deserialize, Serialize};

use crate::gallery::GallerySite;

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "engineDecision";
/// The largest request accepted, in CBOR bytes.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// The first path segment of the page the forums send a signed-out user to.
pub const LOGIN_BOUNCE: &str = "bounce_login.php";
/// The pause between the starts of two favorites added one by one
/// (FooIbar/EhViewer#1190: items added faster duplicate when sorted by time).
pub const FAVORITE_ADD_INTERVAL_MILLIS: i64 = 1000;

/// The V1 operations.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DecisionKind {
    /// A response about to be parsed: needs nothing but `firstSegment`, the
    /// final URL's first path segment.
    Response,
    /// `getOriginalImageUrl`'s response: `location` and its
    /// `locationFirstSegment`.
    OriginalImage,
    /// `getTorrentKey`: `userId`, the `ipb_member_id` cookie.
    TorrentKey,
    /// `getArchiveList`: needs `site`.
    ArchiveList,
    /// `modifyFavorites`: needs `category`.
    FavoriteCategory,
    /// `addFavorites`: the pause between items.
    FavoritePacing,
}

/// What Android does next.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Parse the body.
    Parse,
    /// Throw `NotLoggedInException`.
    NotLoggedIn,
    /// Return the `Location`.
    Location,
    /// Throw `InsufficientGpException`.
    InsufficientGp,
    /// No `Location`: read the body as text and classify it as a session
    /// failure, with `InsufficientGpException` as the cause.
    MissingLocation,
    /// Make the request.
    Fetch,
    /// Skip the request.
    Skip,
    /// Go on.
    Valid,
    /// Throw `EhException` with the decision's text.
    Invalid,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionRequest {
    /// Protocol version.
    pub version: u8,
    /// The operation.
    pub kind: DecisionKind,
    /// The final URL's first path segment, when the path has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_segment: Option<String>,
    /// The response's `Location` header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The first path segment of `location`, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_first_segment: Option<String>,
    /// The signed-in member id, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// The gallery site setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<GallerySite>,
    /// The destination favorites category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<i32>,
}

/// A V1 result.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    /// The operation, echoed.
    pub kind: DecisionKind,
    /// What to do; `None` for `favoritePacing`.
    pub outcome: Option<Outcome>,
    /// The torrent key's prefix for `fetch`, or the message for `invalid`.
    pub text: Option<String>,
    /// `favoritePacing`: the pause, in milliseconds.
    pub millis: Option<i64>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &DecisionRequest) -> ApiEnvelope<Decision> {
    match decide(request) {
        Some(decision) => ApiEnvelope::ok(API_VERSION, MODULE, decision),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error("Invalid engine decision request".to_owned()),
        ),
    }
}

fn is_login_bounce(segment: Option<&str>) -> bool {
    segment == Some(LOGIN_BOUNCE)
}

fn decide(request: &DecisionRequest) -> Option<Decision> {
    if request.version != API_VERSION {
        return None;
    }
    let mut decision = Decision {
        kind: request.kind,
        outcome: None,
        text: None,
        millis: None,
    };
    decision.outcome = Some(match request.kind {
        DecisionKind::Response => {
            if is_login_bounce(request.first_segment.as_deref()) {
                Outcome::NotLoggedIn
            } else {
                Outcome::Parse
            }
        }
        DecisionKind::OriginalImage => match request.location {
            None => Outcome::MissingLocation,
            Some(_) if is_login_bounce(request.location_first_segment.as_deref()) => {
                Outcome::InsufficientGp
            }
            Some(_) => Outcome::Location,
        },
        DecisionKind::TorrentKey => match &request.user_id {
            Some(id) => {
                decision.text = Some(format!("{id}x"));
                Outcome::Fetch
            }
            None => Outcome::Skip,
        },
        DecisionKind::ArchiveList => {
            if request.site? == GallerySite::ExHentai {
                Outcome::Fetch
            } else {
                Outcome::Skip
            }
        }
        DecisionKind::FavoriteCategory => {
            let category = request.category?;
            if category == -1 || (0..=9).contains(&category) {
                Outcome::Valid
            } else {
                decision.text = Some(format!("Invalid dstCat: {category}"));
                Outcome::Invalid
            }
        }
        DecisionKind::FavoritePacing => {
            decision.millis = Some(FAVORITE_ADD_INTERVAL_MILLIS);
            return Some(decision);
        }
    });
    Some(decision)
}

#[cfg(test)]
mod tests;
