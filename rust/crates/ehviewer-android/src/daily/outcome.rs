//! What a run reports to the scheduler.

/// The result of one run of the daily check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The run is complete: the check ran, found nothing to do or posted its
    /// notice.
    Success,
    /// The check or the reading of the event pane failed; the scheduler runs
    /// the job again after its backoff.
    Retry,
}
