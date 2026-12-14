use std::time::Duration;

use super::*;

#[tokio::test]
async fn a_second_load_of_a_key_waits_for_the_first() {
    let flights = Arc::new(Flights::default());
    let first = flights.enter("a").await;
    let waiting = {
        let flights = Arc::clone(&flights);
        tokio::spawn(async move {
            let _place = flights.enter("a").await;
        })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!waiting.is_finished());
    drop(first);
    waiting.await.unwrap();
    assert_eq!(flights.keys(), 0);
}

#[tokio::test]
async fn different_keys_do_not_wait() {
    let flights = Arc::new(Flights::default());
    let _a = flights.enter("a").await;
    let _b = flights.enter("b").await;
    assert_eq!(flights.keys(), 2);
}

#[tokio::test]
async fn a_cancelled_wait_gives_its_registration_back() {
    let flights = Arc::new(Flights::default());
    let first = flights.enter("a").await;
    let waiting = {
        let flights = Arc::clone(&flights);
        tokio::spawn(async move {
            let _place = flights.enter("a").await;
        })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    waiting.abort();
    let _ = waiting.await;
    drop(first);
    assert_eq!(flights.keys(), 0);
    let _again = flights.enter("a").await;
}
