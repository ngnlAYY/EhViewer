//! Playback of an animation that is too big to keep every frame of.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use ehviewer_locks::Locked;

use crate::decode::Error;

/// Decodes the frames of an animation forward, one at a time, into memory it
/// owns.
pub trait Forward: fmt::Debug + Send {
    /// Goes back before the first frame.
    fn rewind(&mut self);

    /// Draws the next frame.
    ///
    /// # Errors
    /// [`Error`] when the frame cannot be decoded.
    fn advance(&mut self) -> Result<(), Error>;

    /// The pixels of the last frame drawn, as
    /// [`Frame::rgba`](super::Frame::rgba) states.
    fn canvas(&self) -> &[u8];
}

#[derive(Debug)]
struct Cursor {
    decoder: Box<dyn Forward>,
    /// The frame on the canvas, `None` after a failure.
    drawn: Option<usize>,
}

/// An animation that decodes each frame when it is asked for.
#[derive(Debug)]
pub struct Playback {
    durations: Vec<Duration>,
    held_bytes: u64,
    cursor: Mutex<Cursor>,
}

impl Playback {
    /// The animation whose frames show for `durations` each, drawn by
    /// `decoder`, which has drawn the first one. The playback holds
    /// `held_bytes`.
    #[must_use]
    pub fn new(durations: Vec<Duration>, held_bytes: u64, decoder: Box<dyn Forward>) -> Self {
        Self {
            durations,
            held_bytes,
            cursor: Mutex::new(Cursor {
                decoder,
                drawn: Some(0),
            }),
        }
    }

    /// How long each frame shows.
    #[must_use]
    pub fn durations(&self) -> &[Duration] {
        &self.durations
    }

    /// The bytes the playback holds.
    #[must_use]
    pub fn held_bytes(&self) -> u64 {
        self.held_bytes
    }

    /// Calls `take` with the pixels of frame `index`, which do not change
    /// while it runs; false, without the call, for a frame the animation does
    /// not have or cannot decode. Frames asked for in order cost one decode
    /// each; an earlier one starts over from the first. It decodes on the
    /// calling thread, one caller at a time.
    pub fn frame(&self, index: usize, take: impl FnOnce(&[u8])) -> bool {
        let Some(cursor) = self.drawn(index) else {
            return false;
        };
        take(cursor.decoder.canvas());
        true
    }

    /// The cursor with frame `index` on its canvas.
    fn drawn(&self, index: usize) -> Option<MutexGuard<'_, Cursor>> {
        if index >= self.durations.len() {
            return None;
        }
        let mut cursor = self.cursor.locked();
        // Unset while decoding, so a failure or a panic starts over.
        let drawn = cursor.drawn.take();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            draw(cursor.decoder.as_mut(), drawn, index)
        }));
        match outcome {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                log::warn!("animation frame {index}: {error}");
                return None;
            }
            Err(_) => return None,
        }
        cursor.drawn = Some(index);
        Some(cursor)
    }
}

fn draw(decoder: &mut dyn Forward, drawn: Option<usize>, index: usize) -> Result<(), Error> {
    let next = if let Some(drawn) = drawn.filter(|drawn| *drawn <= index) {
        drawn + 1
    } else {
        decoder.rewind();
        0
    };
    for _ in next..=index {
        decoder.advance()?;
    }
    Ok(())
}

/// Two playbacks are equal when they are the same one.
impl PartialEq for Playback {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Playback {}
