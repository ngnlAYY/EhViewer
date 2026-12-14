//! The speed and the transfers of the running download.

use std::collections::BTreeMap;
use std::time::Duration;

use ehviewer_domain::download::progress::ActiveDownloadTransfer;
use ehviewer_domain::transfer_speed::SpeedWindow;
use tokio::time::Instant;

/// The shortest window the domain accepts.
const MIN_WINDOW: Duration = Duration::from_millis(10);

/// The rolling speed of the running download and the pages it is fetching.
pub(super) struct Speed {
    start: Instant,
    window: SpeedWindow,
    /// Per page: the announced length and the bytes received.
    transfers: BTreeMap<usize, (i64, i64)>,
}

impl Speed {
    /// A tracker over `window`, at least ten milliseconds.
    pub(super) fn new(window: Duration) -> Self {
        let nanos = i64::try_from(window.max(MIN_WINDOW).as_nanos()).unwrap_or(i64::MAX);
        Self {
            start: Instant::now(),
            window: SpeedWindow::new(nanos).expect("the window is at least the minimum"),
            transfers: BTreeMap::new(),
        }
    }

    fn now(&self) -> i64 {
        i64::try_from(self.start.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    /// Records a chunk of page `index`. An unknown length counts as what has
    /// arrived.
    pub(super) fn on_download(
        &mut self,
        index: usize,
        content_length: Option<u64>,
        received: u64,
        bytes_read: u32,
    ) {
        let signed = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
        self.transfers.insert(
            index,
            (signed(content_length.unwrap_or(received)), signed(received)),
        );
        let now = self.now();
        if self.window.track(now, bytes_read).is_err() {
            log::warn!("speed window is full; the chunk is not counted");
        }
    }

    /// Forgets the transfer of a page that ended.
    pub(super) fn on_done(&mut self, index: usize) {
        self.transfers.remove(&index);
    }

    /// Forgets every transfer.
    pub(super) fn finish(&mut self) {
        self.transfers.clear();
    }

    /// The speed in bytes per second, `None` before the first chunk.
    pub(super) fn sample(&mut self) -> Option<i64> {
        let now = self.now();
        self.window.sample(now)
    }

    /// The pages being fetched, in page order.
    pub(super) fn transfers(&self) -> Vec<ActiveDownloadTransfer> {
        self.transfers
            .values()
            .map(|&(content_length, received_size)| ActiveDownloadTransfer {
                content_length,
                received_size,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
