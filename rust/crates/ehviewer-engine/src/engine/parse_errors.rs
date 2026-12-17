//! The sink that receives the bodies of responses that failed to parse.

use std::sync::{Arc, PoisonError};

use super::Engine;

/// Receives a response body that failed to parse.
///
/// The engine calls it on the task that read the response, before it returns
/// the parse failure; an implementation decides whether and where to keep the
/// body and handles its own errors.
pub trait ParseErrorSink: Send + Sync {
    /// Records the failure: `cause` is why the parser rejected the page and
    /// `body` is the response body as received.
    fn record(&self, cause: &str, body: &[u8]);
}

impl Engine {
    /// Makes `sink` receive the body of every response that fails to parse,
    /// replacing the sink set before; clones of the engine share it.
    pub fn set_parse_error_sink(&self, sink: Arc<dyn ParseErrorSink>) {
        *self
            .shared
            .parse_errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(sink);
    }

    pub(super) fn record_parse_failure(&self, cause: &str, body: &[u8]) {
        let sink = self
            .shared
            .parse_errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(sink) = sink {
            sink.record(cause, body);
        }
    }
}

#[cfg(test)]
mod tests;
