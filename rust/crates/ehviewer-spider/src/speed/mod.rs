//! The transfer of one image: the connect watchdog, the low-speed watchdog and
//! the rolling speed they read.

use std::time::Duration;

use bytes::Bytes;
use ehviewer_domain::InvalidInput;
use ehviewer_domain::transfer_speed::SpeedWindow;
use ehviewer_engine::Engine;
use ehviewer_http::Download;
use ehviewer_net::exchange::Plan;
use tokio::time::{Instant, Interval, MissedTickBehavior};
use url::Url;

use crate::config::Timing;
use crate::error::Failure;
use crate::queen::Cancel;

/// The shortest window the domain accepts.
const MIN_WINDOW: Duration = Duration::from_millis(10);

/// The rolling speed of one transfer, on the monotonic clock.
pub(crate) struct SpeedTracker {
    start: Instant,
    window: SpeedWindow,
}

impl SpeedTracker {
    /// A tracker over `window`, at least ten milliseconds.
    pub(crate) fn new(window: Duration) -> Self {
        let nanos = i64::try_from(window.max(MIN_WINDOW).as_nanos()).unwrap_or(i64::MAX);
        Self {
            start: Instant::now(),
            window: SpeedWindow::new(nanos).expect("the window is at least the minimum"),
        }
    }

    fn now(&self) -> i64 {
        i64::try_from(self.start.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    /// Forgets every measurement.
    pub(crate) fn reset(&mut self) {
        self.window.reset();
    }

    /// Records a received chunk.
    ///
    /// # Errors
    /// `InvalidInput` when the window holds too many samples.
    pub(crate) fn track(&mut self, bytes: usize) -> Result<(), InvalidInput> {
        let bytes = u32::try_from(bytes).unwrap_or(u32::MAX);
        self.window.track(self.now(), bytes)
    }

    /// The speed in bytes per second, `None` before the first chunk.
    pub(crate) fn sample(&mut self) -> Option<i64> {
        self.window.sample(self.now())
    }
}

/// The body of a successful image response, drained chunk by chunk.
pub(crate) struct Body {
    download: Download,
    tracker: SpeedTracker,
    ticker: Interval,
    min_speed: i64,
    /// The announced length, read before the body is consumed.
    content_length: Option<u64>,
    received: u64,
}

impl Body {
    /// Sends the plan and waits for a successful response head.
    ///
    /// # Errors
    /// [`Failure::ConnectTimeout`] when the head takes longer than the
    /// connect clock, [`Failure::Status`] for a failing status,
    /// [`Failure::Cancelled`] and the transport's errors.
    pub(crate) async fn open(
        engine: &Engine,
        plan: &Plan,
        timing: &Timing,
        min_speed: i64,
        cancel: &Cancel,
    ) -> Result<Self, Failure> {
        let request = tokio::time::timeout(timing.connect, engine.transport().stream(plan, None));
        let download = match cancel.run(request).await {
            Err(_) => return Err(Failure::Cancelled),
            Ok(Err(_)) => return Err(Failure::ConnectTimeout),
            Ok(Ok(result)) => result.map_err(Failure::Http)?,
        };
        if !(200..300).contains(&download.status) {
            return Err(Failure::Status(download.status));
        }
        let mut ticker = tokio::time::interval(timing.speed_sample.max(MIN_WINDOW));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Ok(Self {
            content_length: download.content_length(),
            download,
            tracker: SpeedTracker::new(timing.speed_window),
            ticker,
            min_speed,
            received: 0,
        })
    }

    /// The URL of the response, after redirects.
    pub(crate) fn url(&self) -> &Url {
        &self.download.url
    }

    /// The announced length of the body.
    pub(crate) fn content_length(&self) -> Option<u64> {
        self.content_length
    }

    /// The bytes received so far.
    pub(crate) fn received(&self) -> u64 {
        self.received
    }

    /// The next chunk, or `None` at the end of the body. A transfer slower
    /// than the minimum speed fails.
    ///
    /// # Errors
    /// [`Failure::LowSpeed`], [`Failure::Cancelled`] and the transport's
    /// errors.
    pub(crate) async fn next(&mut self, cancel: &Cancel) -> Result<Option<Bytes>, Failure> {
        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(Failure::Cancelled),
                _ = self.ticker.tick() => {
                    if self.tracker.sample().is_some_and(|speed| speed < self.min_speed) {
                        return Err(Failure::LowSpeed);
                    }
                }
                chunk = self.download.chunk() => {
                    let Some(data) = chunk.map_err(Failure::Http)? else {
                        self.tracker.reset();
                        return Ok(None);
                    };
                    self.record(data.len())?;
                    return Ok(Some(data));
                }
            }
        }
    }

    fn record(&mut self, length: usize) -> Result<(), Failure> {
        self.received += u64::try_from(length).unwrap_or(u64::MAX);
        if self.content_length() == Some(self.received) {
            self.tracker.reset();
            Ok(())
        } else {
            self.tracker.track(length).map_err(|_| Failure::LowSpeed)
        }
    }
}

#[cfg(test)]
mod tests;
