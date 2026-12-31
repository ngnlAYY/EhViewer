//! Images made from the rows of a decoder as they come: a second thread shrinks
//! the rows while the decoder makes the next ones, and only a few windows of
//! rows are held beside the result.

use std::sync::mpsc;
use std::thread;

use super::Error;
use super::color::Conversion;
use super::resample::Rolling;
use super::sampling::{Channels, append, buffer, is_opaque, premultiply, reserve, shrink};
use crate::picture::Size;

/// The rows the decoder hands over at a time, few enough to stay in the cache.
const WINDOW_ROWS: u32 = 128;

/// The windows in use: one the decoder fills, one that waits and one that is
/// shrunk.
const WINDOWS: usize = 3;

/// An image of fewer pixels is not worth a second thread.
const THREADED_PIXELS: u64 = 1_000_000;

/// A decoder that makes the rows of an image from the top down.
pub(super) trait Rows {
    /// Fills `rows`, which holds whole rows, with the next ones.
    fn read(&mut self, rows: &mut [u8]) -> Result<(), Error>;
}

/// What becomes of the rows of an image.
#[derive(Debug)]
pub(super) struct Plan {
    /// The size of the image.
    pub(super) size: Size,
    /// What the rows hold; RGBA ones have straight colors.
    pub(super) channels: Channels,
    /// Turns the colors of the image into sRGB ones.
    pub(super) color: Option<Conversion>,
    /// The factor by which the image is shrunk first.
    pub(super) sample: u32,
    /// Whether the colors are multiplied by their alpha.
    pub(super) premultiplied: bool,
    /// The size the shrunk image is resampled to, for which its colors have to
    /// be multiplied by their alpha.
    pub(super) resampled: Option<Size>,
}

impl Plan {
    /// The size of the image after the first shrinking.
    pub(super) fn shrunk(&self) -> Size {
        Size {
            width: self.size.width.div_ceil(self.sample),
            height: self.size.height.div_ceil(self.sample),
        }
    }

    /// The bytes of the windows the image comes in, each of whole blocks but
    /// for the last.
    fn windows(&self) -> impl Iterator<Item = usize> {
        let rows = WINDOW_ROWS.max(self.sample);
        let height = self.size.height;
        let stride = self.size.width as usize * self.channels.bytes();
        (0..height.div_ceil(rows))
            .map(move |window| rows.min(height - window * rows) as usize * stride)
    }
}

/// The RGBA pixels `plan` makes of `rows`.
///
/// # Errors
/// What `rows` fails with, and [`Error::OutOfMemory`] when the result cannot be
/// allocated.
pub(super) fn reduce(rows: &mut dyn Rows, plan: &Plan) -> Result<Vec<u8>, Error> {
    let Size { width, height } = plan.size;
    let threaded = u64::from(width) * u64::from(height) >= THREADED_PIXELS;
    match threaded.then(|| on_two_threads(rows, plan)).flatten() {
        Some(rgba) => rgba,
        None => on_this_thread(rows, plan),
    }
}

fn on_this_thread(rows: &mut dyn Rows, plan: &Plan) -> Result<Vec<u8>, Error> {
    let mut reducer = Reducer::new(plan)?;
    let mut window = Vec::new();
    for bytes in plan.windows() {
        window = sized(window, bytes)?;
        rows.read(&mut window)?;
        reducer.push(&mut window)?;
    }
    Ok(reducer.rgba.into_flattened())
}

/// `None` when no thread is left for it; no row is read then.
fn on_two_threads(rows: &mut dyn Rows, plan: &Plan) -> Option<Result<Vec<u8>, Error>> {
    thread::scope(|scope| {
        let (filled, windows) = mpsc::sync_channel::<Vec<u8>>(WINDOWS - 2);
        let (spent, empty) = mpsc::channel();
        let worker = thread::Builder::new()
            .spawn_scoped(scope, move || {
                let mut reducer = Reducer::new(plan)?;
                for mut window in windows {
                    reducer.push(&mut window)?;
                    // The decoder may have filled its last window already.
                    let _ = spent.send(window);
                }
                Ok(reducer.rgba.into_flattened())
            })
            .ok()?;
        let read = fill(rows, plan, &filled, &empty);
        drop(filled);
        let rgba = match worker.join() {
            Ok(rgba) => rgba,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        Some(read.and(rgba))
    })
}

/// Fills the windows of `plan` with `rows` and sends them on. Ends early when
/// nothing takes them any more.
fn fill(
    rows: &mut dyn Rows,
    plan: &Plan,
    filled: &mpsc::SyncSender<Vec<u8>>,
    empty: &mpsc::Receiver<Vec<u8>>,
) -> Result<(), Error> {
    for (index, bytes) in plan.windows().enumerate() {
        let window = if index < WINDOWS {
            Vec::new()
        } else {
            empty.recv().unwrap_or_default()
        };
        let mut window = sized(window, bytes)?;
        rows.read(&mut window)?;
        if filled.send(window).is_err() {
            break;
        }
    }
    Ok(())
}

/// `window` with `bytes` bytes of any value.
fn sized(mut window: Vec<u8>, bytes: usize) -> Result<Vec<u8>, Error> {
    if window.capacity() < bytes {
        window = buffer(bytes as u64)?;
    }
    window.resize(bytes, 0);
    Ok(window)
}

/// Turns windows of rows into the pixels of the result.
struct Reducer<'plan> {
    plan: &'plan Plan,
    resampler: Option<Rolling>,
    /// The rows of a window after the first shrinking.
    shrunk: Vec<u8>,
    rgba: Vec<[u8; 4]>,
}

impl<'plan> Reducer<'plan> {
    fn new(plan: &'plan Plan) -> Result<Self, Error> {
        let shrunk = plan.shrunk();
        let size = plan.resampled.unwrap_or(shrunk);
        Ok(Self {
            plan,
            resampler: plan
                .resampled
                .map(|size| Rolling::new(shrunk, size, plan.channels)),
            shrunk: Vec::new(),
            rgba: buffer(u64::from(size.width) * u64::from(size.height))?,
        })
    }

    /// Takes the next window of the image, whose bytes are used up.
    fn push(&mut self, window: &mut [u8]) -> Result<(), Error> {
        let Plan {
            channels, sample, ..
        } = *self.plan;
        if let Some(color) = &self.plan.color {
            color.apply(window)?;
        }
        let translucent = channels == Channels::Rgba && !is_opaque(window);
        let rows = if sample > 1 {
            self.shrunk.clear();
            let width = self.plan.size.width;
            let lines = window.len() / (width as usize * channels.bytes());
            let bytes = self.plan.shrunk().width as usize * channels.bytes();
            reserve(&mut self.shrunk, lines.div_ceil(sample as usize) * bytes)?;
            shrink(
                window,
                channels,
                width,
                sample,
                translucent,
                &mut self.shrunk,
            );
            self.shrunk.as_mut_slice()
        } else {
            window
        };
        if translucent && self.plan.premultiplied {
            premultiply(rows);
        }
        match &mut self.resampler {
            Some(resampler) => resampler.push(rows, &mut self.rgba)?,
            None => append(rows, channels, &mut self.rgba),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows of noise, which fail after `left` of them.
    struct Noise {
        seed: u64,
        stride: usize,
        left: usize,
    }

    impl Noise {
        fn new(plan: &Plan) -> Self {
            Self {
                seed: 0x9e37_79b9_7f4a_7c15,
                stride: plan.size.width as usize * plan.channels.bytes(),
                left: usize::MAX,
            }
        }
    }

    impl Rows for Noise {
        fn read(&mut self, rows: &mut [u8]) -> Result<(), Error> {
            for row in rows.chunks_exact_mut(self.stride) {
                if self.left == 0 {
                    return Err(Error::Corrupt("cut".to_owned()));
                }
                self.left -= 1;
                for byte in row {
                    self.seed ^= self.seed << 13;
                    self.seed ^= self.seed >> 7;
                    self.seed ^= self.seed << 17;
                    *byte = self.seed.to_le_bytes()[3];
                }
            }
            Ok(())
        }
    }

    fn plan(width: u32, height: u32, channels: Channels, sample: u32) -> Plan {
        Plan {
            size: Size { width, height },
            channels,
            color: None,
            sample,
            premultiplied: true,
            resampled: None,
        }
    }

    #[test]
    fn the_windows_hold_whole_blocks_and_every_row() {
        for (height, sample, rows) in [
            (1, 1, vec![1]),
            (300, 1, vec![128, 128, 44]),
            (300, 4, vec![128, 128, 44]),
            (600, 256, vec![256, 256, 88]),
        ] {
            let plan = plan(5, height, Channels::Rgb, sample);
            let windows: Vec<usize> = plan.windows().map(|bytes| bytes / 15).collect();
            assert_eq!(windows, rows);
        }
    }

    #[test]
    fn two_threads_make_the_pixels_of_one() {
        for channels in [Channels::Gray, Channels::Rgb, Channels::Rgba] {
            for (sample, resampled) in [(1, None), (2, None), (1, Some(19)), (4, Some(9))] {
                let mut plan = plan(37, 1100, channels, sample);
                plan.resampled = resampled.map(|width| Size {
                    width,
                    height: plan.shrunk().height / 2,
                });
                let one = on_this_thread(&mut Noise::new(&plan), &plan).unwrap();
                let two = on_two_threads(&mut Noise::new(&plan), &plan).unwrap();
                assert_eq!(two.unwrap(), one, "{channels:?} by {sample}");
                let size = plan.resampled.unwrap_or(plan.shrunk());
                assert_eq!(one.len(), (size.width * size.height * 4) as usize);
            }
        }
    }

    #[test]
    fn a_decoder_that_fails_ends_the_image_on_either_thread() {
        let plan = plan(1000, 1000, Channels::Gray, 2);
        for left in [0, 500, 999] {
            let cut = || Noise {
                left,
                ..Noise::new(&plan)
            };
            let one = on_this_thread(&mut cut(), &plan);
            assert!(matches!(one, Err(Error::Corrupt(_))), "{left}");
            let two = reduce(&mut cut(), &plan);
            assert!(matches!(two, Err(Error::Corrupt(_))), "{left}");
        }
    }

    #[test]
    fn a_result_that_cannot_be_allocated_ends_the_decoder() {
        let mut plan = plan(1000, 1000, Channels::Gray, 1);
        plan.resampled = Some(Size {
            width: u32::MAX,
            height: u32::MAX,
        });
        let mut rows = Noise::new(&plan);
        assert!(matches!(reduce(&mut rows, &plan), Err(Error::OutOfMemory)));
        let rows = &mut Noise::new(&plan);
        let one = on_this_thread(rows, &plan);
        assert!(matches!(one, Err(Error::OutOfMemory)));
    }

    #[test]
    fn straight_colors_stay_as_they_are_when_the_plan_says_so() {
        let mut plan = plan(6, 5, Channels::Rgba, 1);
        plan.premultiplied = false;
        let mut stored = vec![0; 6 * 5 * 4];
        Noise::new(&plan).read(&mut stored).unwrap();
        assert_eq!(reduce(&mut Noise::new(&plan), &plan).unwrap(), stored);
        plan.premultiplied = true;
        premultiply(&mut stored);
        assert_eq!(reduce(&mut Noise::new(&plan), &plan).unwrap(), stored);
    }
}
