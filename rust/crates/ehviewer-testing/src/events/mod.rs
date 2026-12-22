//! Waiting for an event a test expects.

use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;

/// How long an expected event may take: far longer than any test needs.
const PATIENCE: Duration = Duration::from_secs(20);

/// Waits for the first event `matching` accepts and returns what it made of
/// it.
///
/// # Panics
///
/// When no such event arrives in 20 seconds or the channel closes first.
pub async fn until<E, T>(
    events: &mut UnboundedReceiver<E>,
    mut matching: impl FnMut(&E) -> Option<T>,
) -> T {
    let wait = async {
        while let Some(event) = events.recv().await {
            if let Some(found) = matching(&event) {
                return found;
            }
        }
        panic!("the event channel closed");
    };
    tokio::time::timeout(PATIENCE, wait)
        .await
        .expect("the expected event arrives")
}
