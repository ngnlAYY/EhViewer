use std::time::Duration;

use super::Speed;

#[tokio::test(start_paused = true)]
async fn the_speed_is_unknown_until_a_chunk_arrives_then_follows_the_window() {
    let mut speed = Speed::new(Duration::from_secs(1));
    assert_eq!(speed.sample(), None);
    speed.on_download(0, Some(100), 50, 50);
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(speed.sample(), Some(50));
    tokio::time::advance(Duration::from_secs(5)).await;
    assert_eq!(speed.sample(), Some(0));
}

#[tokio::test(start_paused = true)]
async fn transfers_follow_the_pages_that_are_being_fetched() {
    let mut speed = Speed::new(Duration::ZERO);
    speed.on_download(2, Some(100), 10, 10);
    speed.on_download(0, None, 7, 7);
    speed.on_download(2, Some(100), 40, 30);
    let transfers = speed.transfers();
    assert_eq!(
        transfers
            .iter()
            .map(|t| (t.content_length, t.received_size))
            .collect::<Vec<_>>(),
        [(7, 7), (100, 40)]
    );
    speed.on_done(0);
    assert_eq!(speed.transfers().len(), 1);
    speed.finish();
    assert_eq!(speed.transfers(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_full_window_drops_the_chunk() {
    let mut speed = Speed::new(Duration::from_hours(1));
    for _ in 0..65_537 {
        tokio::time::advance(Duration::from_nanos(1)).await;
        speed.on_download(0, None, 1, 1);
    }
    assert!(speed.sample().is_some());
}
