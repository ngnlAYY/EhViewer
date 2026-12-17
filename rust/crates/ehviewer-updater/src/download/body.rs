//! The body of a package response with its low-speed watchdog.

use std::time::Duration;

use bytes::Bytes;
use ehviewer_domain::transfer_speed::SpeedWindow;
use ehviewer_http::Download;
use tokio::time::{Instant, Interval, MissedTickBehavior};

use super::{Progress, Timing};
use crate::Error;

/// The shortest window the speed measurement accepts.
const MIN_WINDOW: Duration = Duration::from_millis(10);

/// A response body that fails when it is slower than the minimum speed.
pub(super) struct Body {
    download: Download,
    window: SpeedWindow,
    start: Instant,
    ticker: Interval,
    min_speed: i64,
    total: Option<u64>,
    received: u64,
}

impl Body {
    /// The body of `download`, watched at `min_speed` bytes per second; zero
    /// disables the watchdog.
    pub(super) fn new(download: Download, timing: &Timing, min_speed: i64) -> Self {
        let nanos =
            i64::try_from(timing.speed_window.max(MIN_WINDOW).as_nanos()).unwrap_or(i64::MAX);
        let mut ticker = tokio::time::interval(timing.speed_sample.max(MIN_WINDOW));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Self {
            total: download.content_length(),
            download,
            window: SpeedWindow::new(nanos).expect("the window is at least the minimum"),
            start: Instant::now(),
            ticker,
            min_speed,
            received: 0,
        }
    }

    fn now(&self) -> i64 {
        i64::try_from(self.start.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    /// The progress after the last chunk.
    pub(super) fn progress(&self, chunk: usize) -> Progress {
        Progress {
            received: self.received,
            total: self.total,
            chunk,
        }
    }

    /// The next chunk, or `None` at the end.
    ///
    /// # Errors
    /// [`Error::LowSpeed`] when the speed of the last window is below the
    /// minimum, and the transport's errors.
    pub(super) async fn next(&mut self) -> Result<Option<Bytes>, Error> {
        loop {
            tokio::select! {
                biased;
                _ = self.ticker.tick() => {
                    let now = self.now();
                    if self.min_speed > 0
                        && self.window.sample(now).is_some_and(|speed| speed < self.min_speed)
                    {
                        return Err(Error::LowSpeed);
                    }
                }
                chunk = self.download.chunk() => {
                    let Some(chunk) = chunk? else {
                        self.window.reset();
                        return Ok(None);
                    };
                    let length = chunk.len();
                    self.received += u64::try_from(length).unwrap_or(u64::MAX);
                    if self.total == Some(self.received) {
                        self.window.reset();
                    } else {
                        let now = self.now();
                        self.window
                            .track(now, u32::try_from(length).unwrap_or(u32::MAX))
                            .map_err(|_| Error::LowSpeed)?;
                    }
                    return Ok(Some(chunk));
                }
            }
        }
    }
}
