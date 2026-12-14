//! Stable stale-file retention plans.
use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// Stable CBOR module identifier.
pub const MODULE: &str = "storageRules";
/// Maximum timestamps per request.
pub const MAX_ITEMS: usize = 100_000;

/// Closed versioned request.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageRequest {
    /// ABI version.
    pub version: u8,
    /// Platform modification timestamps, aligned with the original file array.
    #[serde(default)]
    pub modified: Vec<i64>,
    /// Retained-file count; signed counts retain legacy behavior.
    #[serde(default)]
    pub max_items: i32,
}

/// Complete plan, validated before Android deletes anything.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePlan {
    /// Original file indices to delete, newest files retained.
    pub indices: Vec<u32>,
}

/// Build a fixed-module envelope; input values never appear in failures.
#[must_use]
pub fn build_envelope(request: &StorageRequest) -> ApiEnvelope<StoragePlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(1, MODULE, plan),
        Err(message) => ApiEnvelope::err(1, MODULE, RustError::Error(message.to_owned())),
    }
}

/// Keep the newest files and return stable deletion indices.
///
/// # Errors
/// Rejects unknown versions and oversized timestamp arrays.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "item counts are bounded by 100000 and negative retention counts are clamped before conversion"
)]
pub fn plan(request: &StorageRequest) -> Result<StoragePlan, &'static str> {
    if request.version != 1 || request.modified.len() > MAX_ITEMS {
        return Err("Invalid storage rule request");
    }
    let mut indices: Vec<_> = (0..request.modified.len() as u32).collect();
    indices.sort_by(|left, right| {
        request.modified[*right as usize].cmp(&request.modified[*left as usize])
    });
    Ok(StoragePlan {
        indices: indices
            .into_iter()
            .skip(request.max_items.max(0) as usize)
            .collect(),
    })
}

#[cfg(test)]
mod tests;
