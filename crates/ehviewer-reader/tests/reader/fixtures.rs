//! Image fixtures from `test_data/reader` and a decoder double.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use ehviewer_reader::decode::{DecodeOptions, Decoder, Error};
use ehviewer_reader::picture::{Alpha, Content, Format, Frame, Residency};

/// The bytes of a fixture file.
pub fn bytes(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_data/reader")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Options with no down-sampling, hardware bitmaps on and no crop.
pub fn options() -> DecodeOptions {
    DecodeOptions {
        target_edge: 4096,
        hardware_threshold: 16_384,
        hardware_supported: true,
        hardware_crop_supported: true,
        crop_border: false,
        gif_delay_workaround: false,
    }
}

/// Content of one frame with `bytes` bytes of pixels.
pub fn content(bytes: usize) -> Content {
    Content {
        width: 1,
        height: 1,
        format: Format::Png,
        alpha: Alpha::Straight,
        residency: Residency::Software,
        frames: vec![Frame {
            rgba: vec![0; bytes],
            duration: std::time::Duration::ZERO,
        }],
        plays: Some(1),
    }
}

/// How a [`Scripted`] decoder answers a page.
#[derive(Debug)]
pub enum Answer {
    /// Content of this many bytes.
    Pixels(usize),
    /// A memory failure.
    Memory,
    /// A corrupt-image failure.
    Corrupt,
    /// A panic.
    Panic,
}

/// A decoder that answers from a script, one answer per call, and counts calls.
#[derive(Debug)]
pub struct Scripted {
    answers: Mutex<Vec<Answer>>,
    default: usize,
    pub calls: AtomicUsize,
}

impl Scripted {
    /// Answers `answers` in order, then content of `default` bytes.
    pub fn new(default: usize, answers: Vec<Answer>) -> Self {
        let mut answers = answers;
        answers.reverse();
        Self {
            answers: Mutex::new(answers),
            default,
            calls: AtomicUsize::new(0),
        }
    }
}

impl Decoder for Scripted {
    fn decode(&self, _source: Vec<u8>) -> Result<Content, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let answer = self
            .answers
            .lock()
            .expect("script")
            .pop()
            .unwrap_or(Answer::Pixels(self.default));
        match answer {
            Answer::Pixels(bytes) => Ok(content(bytes)),
            Answer::Memory => Err(Error::OutOfMemory),
            Answer::Corrupt => Err(Error::Corrupt("scripted".to_owned())),
            Answer::Panic => panic!("scripted decoder panic"),
        }
    }
}
