use std::time::Duration;

use super::{SpeedTracker, min_speed};

#[tokio::test(start_paused = true)]
async fn the_speed_is_unknown_until_the_first_chunk_and_follows_the_window() {
    let mut tracker = SpeedTracker::new(Duration::from_secs(2));
    assert_eq!(tracker.sample(), None);
    tracker.track(1000).unwrap();
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(tracker.sample(), Some(1000));
    tracker.track(1000).unwrap();
    assert_eq!(tracker.sample(), Some(2000));
    // Stalled: the window slides past both chunks.
    tokio::time::advance(Duration::from_secs(5)).await;
    assert_eq!(tracker.sample(), Some(0));
}

#[tokio::test(start_paused = true)]
async fn a_reset_forgets_every_chunk() {
    let mut tracker = SpeedTracker::new(Duration::from_secs(2));
    tracker.track(10).unwrap();
    tracker.reset();
    assert_eq!(tracker.sample(), None);
}

#[tokio::test(start_paused = true)]
async fn a_window_below_the_minimum_is_raised_to_it() {
    let mut tracker = SpeedTracker::new(Duration::ZERO);
    tracker.track(10).unwrap();
    assert_eq!(tracker.sample(), Some(1000));
}

#[tokio::test(start_paused = true)]
async fn too_many_samples_in_one_window_are_refused() {
    let mut tracker = SpeedTracker::new(Duration::from_secs(1000));
    let mut refused = false;
    for _ in 0..70_000 {
        tokio::time::advance(Duration::from_nanos(1)).await;
        refused |= tracker.track(1).is_err();
    }
    assert!(refused);
}

#[tokio::test(start_paused = true)]
async fn a_chunk_larger_than_a_counter_saturates() {
    let mut tracker = SpeedTracker::new(Duration::from_secs(1));
    tracker.track(usize::MAX).unwrap();
    assert!(tracker.sample().unwrap() > 0);
}

#[test]
fn a_speed_level_is_a_power_of_two_in_kibibytes_and_level_three_is_no_minimum() {
    assert_eq!(min_speed(6), 64 * 1024);
    assert_eq!(min_speed(3), 0);
}
