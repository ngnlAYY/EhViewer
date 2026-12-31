//! Where the time goes until a page has its image, for the log.
//!
//! A page a viewer asks for before its image is decoded waits through four
//! stages: until its first bytes arrive, until all of them are stored, until a
//! decoder is free and until the decode ends. The part of the wait during which
//! it was the current page is told apart: a reader most likely sees that one.

use std::collections::HashMap;
use std::fmt;
use std::time::{Duration, Instant};

use ehviewer_image::picture::{Content, Format, Size};

struct Wait {
    asked: Instant,
    arriving: Option<Instant>,
    stored: Option<Instant>,
    decoding: Option<Instant>,
    /// How long it was the current page before another one last became it.
    current: Duration,
    /// Since when it is the current page.
    current_since: Option<Instant>,
}

impl Wait {
    fn pass(&mut self, now: Instant) {
        if let Some(since) = self.current_since.take() {
            self.current += now.saturating_duration_since(since);
        }
    }

    /// The wait as it stands at `now`; a stage that was not reached took no
    /// time.
    fn told(mut self, index: usize, end: End, now: Instant) -> Waited {
        self.pass(now);
        let decoding = self.decoding.unwrap_or(now).min(now);
        let stored = self.stored.unwrap_or(decoding).min(decoding);
        let arriving = self.arriving.unwrap_or(stored).min(stored);
        Waited {
            index,
            end,
            total: now.saturating_duration_since(self.asked),
            current: self.current,
            stages: [
                arriving.saturating_duration_since(self.asked),
                stored.saturating_duration_since(arriving),
                decoding.saturating_duration_since(stored),
                now.saturating_duration_since(decoding),
            ],
        }
    }
}

/// The pages viewers wait for.
#[derive(Default)]
pub(super) struct Waits(HashMap<usize, Wait>);

impl Waits {
    /// A viewer asks for page `index`, which has no image. A page already
    /// waited for goes on waiting.
    pub(super) fn ask(&mut self, index: usize, now: Instant) {
        self.0.entry(index).or_insert(Wait {
            asked: now,
            arriving: None,
            stored: None,
            decoding: None,
            current: Duration::ZERO,
            current_since: None,
        });
    }

    /// Page `index` is the current one.
    pub(super) fn show(&mut self, index: usize, now: Instant) {
        for (other, wait) in &mut self.0 {
            if *other == index {
                wait.current_since.get_or_insert(now);
            } else {
                wait.pass(now);
            }
        }
    }

    /// Bytes of page `index` arrived.
    pub(super) fn arrive(&mut self, index: usize, now: Instant) {
        if let Some(wait) = self.0.get_mut(&index) {
            wait.arriving.get_or_insert(now);
        }
    }

    /// The bytes of page `index` are stored.
    pub(super) fn store(&mut self, index: usize, now: Instant) {
        if let Some(wait) = self.0.get_mut(&index) {
            wait.stored.get_or_insert(now);
        }
    }

    /// A decode of page `index` starts.
    pub(super) fn decode(&mut self, index: usize, now: Instant) {
        if let Some(wait) = self.0.get_mut(&index) {
            wait.decoding = Some(now);
        }
    }

    /// The wait for page `index` is for a decode that already runs.
    pub(super) fn join(&mut self, index: usize, now: Instant) {
        if let Some(wait) = self.0.get_mut(&index) {
            wait.decoding.get_or_insert(now);
        }
    }

    /// The wait for page `index` ends, if a viewer waited for it.
    pub(super) fn end(&mut self, index: usize, end: End, now: Instant) -> Option<Waited> {
        Some(self.0.remove(&index)?.told(index, end, now))
    }

    /// The viewer goes: every wait ends without an image.
    pub(super) fn leave_all(&mut self, now: Instant) -> Vec<Waited> {
        self.0
            .drain()
            .map(|(index, wait)| wait.told(index, End::Left, now))
            .collect()
    }

    /// Page `index` is fetched again: what is asked for next is another wait.
    pub(super) fn forget(&mut self, index: usize) {
        self.0.remove(&index);
    }
}

/// How a wait ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum End {
    /// The page got its image.
    Image,
    /// The page failed.
    Failure,
    /// The viewer left the page.
    Left,
}

/// A wait that ended.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Waited {
    index: usize,
    end: End,
    total: Duration,
    /// How much of it the page was the current one.
    current: Duration,
    stages: [Duration; 4],
}

impl fmt::Display for Waited {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let end = match self.end {
            End::Image => "got its image",
            End::Failure => "failed",
            End::Left => "was left without its image",
        };
        let [arrival, transfer, queue, decode] = self.stages.map(|stage| stage.as_millis());
        write!(
            f,
            "page {} {end} after {} ms, {} ms of them as the current page: {arrival} ms until \
             its bytes came, {transfer} ms for the rest of them, {queue} ms for a decoder, \
             {decode} ms decoding",
            self.index,
            self.total.as_millis(),
            self.current.as_millis(),
        )
    }
}

/// What one decode took.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Effort {
    /// The bytes of the page's file.
    pub(super) bytes: usize,
    pub(super) reading: Duration,
    pub(super) decoding: Duration,
    /// Giving the pixels to the renderer.
    pub(super) uploading: Duration,
}

/// A decode that ended with an image.
pub(super) struct Decoded {
    index: usize,
    format: Format,
    source: Size,
    image: Size,
    pub(super) effort: Effort,
}

impl Decoded {
    pub(super) fn new(index: usize, content: &Content, effort: Effort) -> Self {
        Self {
            index,
            format: content.format,
            source: content.source,
            image: Size {
                width: content.width,
                height: content.height,
            },
            effort,
        }
    }
}

impl fmt::Display for Decoded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "page {} is a {:?} of {} bytes, {}x{} decoded to {}x{}: {} ms reading, {} ms \
             decoding, {} ms uploading",
            self.index,
            self.format,
            self.effort.bytes,
            self.source.width,
            self.source.height,
            self.image.width,
            self.image.height,
            self.effort.reading.as_millis(),
            self.effort.decoding.as_millis(),
            self.effort.uploading.as_millis(),
        )
    }
}

#[cfg(test)]
mod tests;
