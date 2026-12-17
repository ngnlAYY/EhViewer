use super::*;

fn snapshot() -> DownloadProgressSnapshot {
    DownloadProgressSnapshot {
        state: DownloadState::None,
        speed_bytes_per_second: 7,
        remaining_milliseconds: 9,
        finished: 1,
        downloaded: 2,
        total: 3,
        page_counter: 4,
    }
}

#[test]
fn reset_reinitializes_every_runtime_counter() {
    let reset = plan_download_progress(snapshot(), DownloadProgressCommand::Reset).snapshot;

    assert_eq!(reset.state, DownloadState::Downloading);
    assert_eq!(reset.speed_bytes_per_second, -1);
    assert_eq!(reset.remaining_milliseconds, -1);
    assert_eq!(reset.finished, 0);
    assert_eq!(reset.downloaded, 0);
    assert_eq!(reset.total, -1);
    assert_eq!(reset.page_counter, -1);
}

#[test]
fn set_pages_changes_only_the_total() {
    let before = snapshot();
    let actual = plan_download_progress(
        before.clone(),
        DownloadProgressCommand::SetPages { total: 8 },
    )
    .snapshot;

    assert_eq!(actual, DownloadProgressSnapshot { total: 8, ..before });
}

#[test]
fn set_page_result_changes_only_page_counters() {
    let before = snapshot();
    let actual = plan_download_progress(
        before.clone(),
        DownloadProgressCommand::SetPageResult {
            finished: 4,
            downloaded: 5,
            total: 8,
        },
    )
    .snapshot;

    assert_eq!(
        actual,
        DownloadProgressSnapshot {
            finished: 4,
            downloaded: 5,
            total: 8,
            ..before
        }
    );
}

#[test]
fn estimate_covers_unknown_stalled_empty_and_nontrivial_eta() {
    let base = DownloadProgressSnapshot {
        total: 10,
        downloaded: 2,
        remaining_milliseconds: 9,
        ..snapshot()
    };
    let unknown = plan_download_progress(
        DownloadProgressSnapshot {
            total: 0,
            ..base.clone()
        },
        DownloadProgressCommand::Estimate {
            speed_bytes_per_second: 250,
            transfers: Vec::new(),
        },
    )
    .snapshot;
    assert_eq!(unknown.remaining_milliseconds, -1);

    let stalled = plan_download_progress(
        base.clone(),
        DownloadProgressCommand::Estimate {
            speed_bytes_per_second: 0,
            transfers: Vec::new(),
        },
    )
    .snapshot;
    assert_eq!(
        stalled.remaining_milliseconds,
        300_i64 * 24 * 60 * 60 * 1000
    );

    let empty = plan_download_progress(
        base.clone(),
        DownloadProgressCommand::Estimate {
            speed_bytes_per_second: 250,
            transfers: Vec::new(),
        },
    )
    .snapshot;
    assert_eq!(empty.remaining_milliseconds, 9);

    let estimated = plan_download_progress(
        base,
        DownloadProgressCommand::Estimate {
            speed_bytes_per_second: 250,
            transfers: vec![
                ActiveDownloadTransfer {
                    content_length: 1_000,
                    received_size: 400,
                },
                ActiveDownloadTransfer {
                    content_length: 500,
                    received_size: 100,
                },
            ],
        },
    )
    .snapshot;
    assert_eq!(estimated.speed_bytes_per_second, 250);
    assert_eq!(estimated.remaining_milliseconds, 22_000);
}

#[test]
fn estimate_wraps_for_overflow_and_minimum_division() {
    let actual = plan_download_progress(
        DownloadProgressSnapshot {
            total: 1,
            downloaded: 0,
            ..snapshot()
        },
        DownloadProgressCommand::Estimate {
            speed_bytes_per_second: -1,
            transfers: vec![ActiveDownloadTransfer {
                content_length: i64::MIN,
                received_size: 0,
            }],
        },
    )
    .snapshot;

    assert_eq!(wrapping_div(i64::MIN, -1), i64::MIN);
    assert_eq!(actual.remaining_milliseconds, 0);
}

#[test]
fn finish_sets_success_failure_and_wrapped_page_counter() {
    let success = plan_download_progress(
        snapshot(),
        DownloadProgressCommand::Finish {
            finished: i32::MIN,
            downloaded: 1,
            total: i32::MAX,
            failed: false,
        },
    )
    .snapshot;
    assert_eq!(success.state, DownloadState::Finished);
    assert_eq!(success.finished, i32::MIN);
    assert_eq!(success.downloaded, 1);
    assert_eq!(success.total, i32::MAX);
    assert_eq!(success.page_counter, i32::MAX.wrapping_sub(i32::MIN));

    let failure = plan_download_progress(
        snapshot(),
        DownloadProgressCommand::Finish {
            finished: 3,
            downloaded: 4,
            total: 10,
            failed: true,
        },
    )
    .snapshot;
    assert_eq!(failure.state, DownloadState::Failed);
    assert_eq!(failure.page_counter, 7);
}
