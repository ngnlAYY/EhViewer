//! A large response read at a minimum pace: the connect clock, the low-speed
//! watchdog and the rolling speed it reads.

use std::time::Duration;

use bytes::Bytes;
use ehviewer_domain::InvalidInput;
use ehviewer_domain::reader_policy::speed_kib_per_second;
use ehviewer_domain::transfer_speed::SpeedWindow;
use ehviewer_net::exchange::Plan;
use tokio::time::{Instant, Interval, MissedTickBehavior};
use url::Url;

use crate::credentials::Credentials;
use crate::error::Error;
use crate::response::Download;
use crate::transport::Transport;

/// The shortest window the speed measurement accepts.
const MIN_WINDOW: Duration = Duration::from_millis(10);

/// The clocks of a transfer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timing {
    /// How long a request may take until its response head arrives, and under
    /// a minimum speed how long the first body bytes may take after it.
    pub connect: Duration,
    /// The length of the rolling window the transfer speed is measured over.
    pub speed_window: Duration,
    /// How often the speed is compared with the minimum.
    pub speed_sample: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            speed_window: Duration::from_secs(2),
            speed_sample: Duration::from_secs(1),
        }
    }
}

/// The minimum speed in bytes per second of the speed exponent `level`; zero
/// disables the watchdog.
#[must_use]
pub fn min_speed(level: i32) -> i64 {
    i64::from(speed_kib_per_second(level)) * 1024
}

/// Why a paced transfer stopped.
#[derive(Debug)]
pub enum Stopped {
    /// No response head arrived within the connect clock.
    ConnectTimeout,
    /// The response has a status outside 2xx.
    Status(u16),
    /// The speed of the last window is below the minimum, or the first bytes
    /// are late.
    LowSpeed,
    /// The transport failed.
    Http(Error),
}

/// The rolling speed of one transfer, on the monotonic clock.
struct SpeedTracker {
    start: Instant,
    window: SpeedWindow,
}

impl SpeedTracker {
    /// A `window` shorter than [`MIN_WINDOW`] is raised to it.
    fn new(window: Duration) -> Self {
        let nanos = i64::try_from(window.max(MIN_WINDOW).as_nanos()).unwrap_or(i64::MAX);
        Self {
            start: Instant::now(),
            window: SpeedWindow::new(nanos).expect("the window is at least the minimum"),
        }
    }

    fn now(&self) -> i64 {
        i64::try_from(self.start.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    fn reset(&mut self) {
        self.window.reset();
    }

    /// Records a received chunk; fails when the window holds too many samples.
    fn track(&mut self, bytes: usize) -> Result<(), InvalidInput> {
        let bytes = u32::try_from(bytes).unwrap_or(u32::MAX);
        self.window.track(self.now(), bytes)
    }

    /// The speed in bytes per second, `None` before the first chunk.
    fn sample(&mut self) -> Option<i64> {
        self.window.sample(self.now())
    }
}

/// The body of a successful response, drained chunk by chunk.
pub struct PacedBody {
    download: Download,
    tracker: SpeedTracker,
    ticker: Interval,
    min_speed: i64,
    /// When the head arrived, and how long the first bytes may take from then.
    opened: Instant,
    first_bytes: Duration,
    /// The announced length, read before the body is consumed.
    content_length: Option<u64>,
    received: u64,
}

impl PacedBody {
    /// Sends the plan and waits for a successful response head. The body is
    /// then held to `min_speed` bytes per second, and its first bytes to the
    /// connect clock; zero or less accepts any speed and any wait.
    ///
    /// # Errors
    /// [`Stopped::ConnectTimeout`] when the head takes longer than the connect
    /// clock, [`Stopped::Status`] for a failing status and [`Stopped::Http`].
    pub async fn open(
        transport: &Transport,
        plan: &Plan,
        credentials: Option<&Credentials>,
        timing: &Timing,
        min_speed: i64,
    ) -> Result<Self, Stopped> {
        let download = tokio::time::timeout(timing.connect, transport.stream(plan, credentials))
            .await
            .map_err(|_| Stopped::ConnectTimeout)?
            .map_err(Stopped::Http)?;
        if !(200..300).contains(&download.status) {
            return Err(Stopped::Status(download.status));
        }
        let mut ticker = tokio::time::interval(timing.speed_sample.max(MIN_WINDOW));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Ok(Self {
            content_length: download.content_length(),
            download,
            tracker: SpeedTracker::new(timing.speed_window),
            ticker,
            min_speed,
            opened: Instant::now(),
            first_bytes: timing.connect,
            received: 0,
        })
    }

    /// The URL of the response, after redirects.
    #[must_use]
    pub fn url(&self) -> &Url {
        &self.download.url
    }

    /// The announced length of the body.
    #[must_use]
    pub fn content_length(&self) -> Option<u64> {
        self.content_length
    }

    /// The bytes received so far.
    #[must_use]
    pub fn received(&self) -> u64 {
        self.received
    }

    /// The next chunk, or `None` at the end of the body.
    ///
    /// # Errors
    /// [`Stopped::LowSpeed`] and [`Stopped::Http`].
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, Stopped> {
        loop {
            tokio::select! {
                biased;
                _ = self.ticker.tick(), if self.min_speed > 0 => {
                    // A body that has not started has no speed to sample.
                    let unstarted =
                        self.received == 0 && self.opened.elapsed() >= self.first_bytes;
                    if unstarted
                        || self.tracker.sample().is_some_and(|speed| speed < self.min_speed)
                    {
                        return Err(Stopped::LowSpeed);
                    }
                }
                chunk = self.download.chunk() => {
                    let Some(data) = chunk.map_err(Stopped::Http)? else {
                        self.tracker.reset();
                        return Ok(None);
                    };
                    self.record(data.len());
                    return Ok(Some(data));
                }
            }
        }
    }

    fn record(&mut self, length: usize) {
        self.received += u64::try_from(length).unwrap_or(u64::MAX);
        if self.content_length == Some(self.received) {
            self.tracker.reset();
        } else if self.min_speed > 0 {
            // A full window leaves the chunk out, which only lowers a speed
            // of very many chunks.
            let _ = self.tracker.track(length);
        }
    }
}

#[cfg(test)]
mod tests;
