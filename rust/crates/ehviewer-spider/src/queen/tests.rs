use std::time::Duration;

use super::cancel::Cancel;
use super::cancel::Reason;

#[tokio::test]
async fn only_the_first_cancellation_reason_sticks_and_waiters_wake() {
    let cancel = Cancel::new();
    assert_eq!(cancel.reason(), None);

    cancel.cancel(Reason::ForceRetry);
    cancel.cancel(Reason::Dropped);
    assert_eq!(cancel.reason(), Some(Reason::ForceRetry));
    assert_eq!(cancel.cancelled().await, Reason::ForceRetry);

    let result = cancel
        .run(async {
            tokio::time::sleep(Duration::from_secs(60)).await;
            1
        })
        .await;
    assert_eq!(result, Err(Reason::ForceRetry));
}
