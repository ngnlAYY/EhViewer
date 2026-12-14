//! A gallery list's paging: the original `GalleryListViewModel.kt`'s page
//! source.
//!
//! A toplist is paged by number. A load with a key goes to the page the key
//! numbers; the first load, which has none, stays on the query's page; the
//! pages around a loaded page are its neighbours by number
//! (`ehviewer_domain::catalog_state`). Any other list is paged by the site's links:
//! a load before a page moves the query to the galleries before the key, a
//! load after it to the galleries after the key, a first load with a key
//! starts before it and one without loads the query as it is; the loaded
//! page brings the links to the pages around it.
//!
//! Nothing is kept between loads: each request carries the kind of load,
//! whether it has a key and whether the list is paged by number. The key,
//! the query and the galleries stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "listPaging";
/// The largest request accepted, in CBOR bytes: a request is a few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid list paging request";

/// The paging library's kinds of load.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ListLoad {
    /// The first load, or a reload.
    Refresh,
    /// A load before the first page loaded.
    Prepend,
    /// A load after the last page loaded.
    Append,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPagingRequest {
    /// Protocol version.
    pub version: u8,
    /// The kind of load.
    pub load: ListLoad,
    /// Whether the load has a key: a page number, or the gallery a page
    /// starts or ends with.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keyed: bool,
    /// Whether the list is paged by number, as a toplist is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub numbered: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ListPagingEffect {
    /// Move the query to the page the key numbers.
    GoToPage,
    /// Move the query to the galleries before the key.
    IndexBefore,
    /// Move the query to the galleries after the key.
    IndexAfter,
    /// Load the query's page; the pages around it are its neighbours by
    /// number.
    LoadNumberedPage,
    /// Load the query's page; the pages around it are the ones it links to.
    LoadLinkedPage,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPagingPlan {
    /// What Android runs, in order.
    pub effects: Vec<ListPagingEffect>,
}

/// Plans one V1 load.
#[must_use]
pub fn build_envelope(request: &ListPagingRequest) -> ApiEnvelope<ListPagingPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

fn plan(request: &ListPagingRequest) -> Option<ListPagingPlan> {
    use ListLoad::{Append, Prepend, Refresh};
    use ListPagingEffect::{GoToPage, IndexAfter, IndexBefore, LoadLinkedPage, LoadNumberedPage};
    if request.version != API_VERSION {
        return None;
    }
    let effects = match (request.numbered, request.load, request.keyed) {
        // The paging library keys every load before or after a page.
        (_, Prepend | Append, false) => return None,
        (true, _, true) => vec![GoToPage, LoadNumberedPage],
        (true, Refresh, false) => vec![LoadNumberedPage],
        (false, Refresh | Prepend, true) => vec![IndexBefore, LoadLinkedPage],
        (false, Append, true) => vec![IndexAfter, LoadLinkedPage],
        (false, Refresh, false) => vec![LoadLinkedPage],
    };
    Some(ListPagingPlan { effects })
}

#[cfg(test)]
mod tests;
