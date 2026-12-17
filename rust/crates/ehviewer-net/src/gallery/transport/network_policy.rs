//! Pure batching, rate-limit, and retry plans for gallery networking.
//!
//! This module owns deterministic policy only. The caller keeps HTTP transport,
//! response parsing, cancellation, concurrent wave execution, and delay effects.
//! One operation is planned before any request starts.

use crate::gallery::Error;

const METADATA_ITEMS_PER_REQUEST: i32 = 25;
const METADATA_REQUESTS_PER_WAVE: i32 = 5;
const METADATA_WAVE_DELAY_MILLIS: i64 = 5_000;
const ARCHIVE_RETRY_DELAY_MILLIS: i64 = 1_000;
const NEGATIVE_ITEM_COUNT: &str = "gallery metadata item count is negative";

/// Whole-list Gallery Metadata batching and wave-rate-limit plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryMetadataPolicyPlan {
    /// Item count the plan was made for.
    pub item_count: i32,
    /// Maximum gallery items carried by one `gdata` request.
    pub items_per_request: i32,
    /// Maximum requests executed concurrently in one wave.
    pub requests_per_wave: i32,
    /// Total request batches needed for `item_count`.
    pub request_count: i32,
    /// Total sequential waves needed for `request_count`.
    pub wave_count: i32,
    /// Delay before every wave after the first, in milliseconds.
    pub wave_delay_millis: i64,
}

/// One archive HTTP attempt and its delay relative to the previous null result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GalleryArchiveAttemptPlan {
    /// Delay before this attempt, in milliseconds; the first attempt is always zero.
    pub delay_before_millis: i64,
}

/// Action taken when an archive response parser returns a URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryArchiveParsedOutcome {
    /// Return the parsed direct-download URL.
    ReturnUrl,
    /// Discard the parsed value and preserve the H@H `null` result.
    ReturnNull,
}

/// Action taken after all planned archive attempts return `null`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryArchiveNullOutcome {
    /// Preserve the H@H `null` result.
    ReturnNull,
    /// Fail with an archive-unavailable error.
    ArchiveUnavailable,
}

/// Whole-operation Gallery Archive attempt and terminal-outcome plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryArchiveDownloadPolicyPlan {
    /// Whether the selected archive option is H@H.
    pub is_hath: bool,
    /// Ordered attempts. A retry happens only by advancing after a parsed `null`.
    pub attempts: Vec<GalleryArchiveAttemptPlan>,
    /// Outcome for the first non-null parsed URL.
    pub parsed_outcome: GalleryArchiveParsedOutcome,
    /// Outcome when every planned parse result is `null`.
    pub exhausted_null_outcome: GalleryArchiveNullOutcome,
}

/// Plans the batches and waves for `item_count` metadata items.
///
/// # Errors
///
/// Returns [`Error::Invalid`] when `item_count` is negative.
pub fn plan_metadata(item_count: i32) -> Result<GalleryMetadataPolicyPlan, Error> {
    if item_count < 0 {
        return Err(Error::Invalid(NEGATIVE_ITEM_COUNT.to_owned()));
    }
    let request_count = ceil_div_non_negative(item_count, METADATA_ITEMS_PER_REQUEST);
    let wave_count = ceil_div_non_negative(request_count, METADATA_REQUESTS_PER_WAVE);
    Ok(GalleryMetadataPolicyPlan {
        item_count,
        items_per_request: METADATA_ITEMS_PER_REQUEST,
        requests_per_wave: METADATA_REQUESTS_PER_WAVE,
        request_count,
        wave_count,
        wave_delay_millis: METADATA_WAVE_DELAY_MILLIS,
    })
}

/// Plans the attempts and terminal outcomes of one archive download.
#[must_use]
pub fn plan_archive_download(is_hath: bool) -> GalleryArchiveDownloadPolicyPlan {
    let attempt = |delay_before_millis| GalleryArchiveAttemptPlan {
        delay_before_millis,
    };
    if is_hath {
        GalleryArchiveDownloadPolicyPlan {
            is_hath,
            attempts: vec![attempt(0)],
            parsed_outcome: GalleryArchiveParsedOutcome::ReturnNull,
            exhausted_null_outcome: GalleryArchiveNullOutcome::ReturnNull,
        }
    } else {
        GalleryArchiveDownloadPolicyPlan {
            is_hath,
            attempts: vec![attempt(0), attempt(ARCHIVE_RETRY_DELAY_MILLIS)],
            parsed_outcome: GalleryArchiveParsedOutcome::ReturnUrl,
            exhausted_null_outcome: GalleryArchiveNullOutcome::ArchiveUnavailable,
        }
    }
}

#[allow(
    clippy::manual_div_ceil,
    reason = "the pinned Rust toolchain still gates signed integer div_ceil"
)]
fn ceil_div_non_negative(value: i32, divisor: i32) -> i32 {
    value / divisor + i32::from(value % divisor != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_policy_preserves_batch_wave_and_delay_boundaries() {
        let cases = [
            (0, 0, 0),
            (1, 1, 1),
            (25, 1, 1),
            (26, 2, 1),
            (125, 5, 1),
            (126, 6, 2),
            (i32::MAX, 85_899_346, 17_179_870),
        ];

        for (item_count, request_count, wave_count) in cases {
            assert_eq!(
                plan_metadata(item_count),
                Ok(GalleryMetadataPolicyPlan {
                    item_count,
                    items_per_request: 25,
                    requests_per_wave: 5,
                    request_count,
                    wave_count,
                    wave_delay_millis: 5_000,
                })
            );
        }
    }

    #[test]
    fn archive_policy_retries_only_direct_null_results_once() {
        assert_eq!(
            plan_archive_download(false),
            GalleryArchiveDownloadPolicyPlan {
                is_hath: false,
                attempts: vec![
                    GalleryArchiveAttemptPlan {
                        delay_before_millis: 0,
                    },
                    GalleryArchiveAttemptPlan {
                        delay_before_millis: 1_000,
                    },
                ],
                parsed_outcome: GalleryArchiveParsedOutcome::ReturnUrl,
                exhausted_null_outcome: GalleryArchiveNullOutcome::ArchiveUnavailable,
            }
        );
        assert_eq!(
            plan_archive_download(true),
            GalleryArchiveDownloadPolicyPlan {
                is_hath: true,
                attempts: vec![GalleryArchiveAttemptPlan {
                    delay_before_millis: 0,
                }],
                parsed_outcome: GalleryArchiveParsedOutcome::ReturnNull,
                exhausted_null_outcome: GalleryArchiveNullOutcome::ReturnNull,
            }
        );
    }

    #[test]
    fn negative_item_counts_return_one_sanitized_error() {
        for item_count in [-1, i32::MIN] {
            assert_eq!(
                plan_metadata(item_count),
                Err(Error::Invalid(NEGATIVE_ITEM_COUNT.to_owned()))
            );
        }
    }
}
