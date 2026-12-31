use super::*;
use crate::decode::Error;

#[derive(Debug, Default)]
struct Recorder {
    refuses: bool,
    uploaded: Mutex<Vec<(u64, u32, u32)>>,
    discarded: Mutex<Vec<u64>>,
}

impl Renderer for Recorder {
    fn upload(&self, id: u64, content: &Content) -> bool {
        self.uploaded
            .locked()
            .push((id, content.width, content.height));
        !self.refuses
    }

    fn discard(&self, id: u64) {
        self.discarded.locked().push(id);
    }
}

fn content(bytes: usize, frames: usize) -> Content {
    Content {
        width: 1,
        height: 1,
        layout: Size {
            width: 1,
            height: 1,
        },
        source: Size {
            width: 1,
            height: 1,
        },
        format: Format::Png,
        residency: Residency::Software,
        frames: (0..frames)
            .map(|_| Frame {
                rgba: vec![0; bytes],
                duration: Duration::ZERO,
            })
            .collect(),
        playback: None,
        plays: Some(1),
    }
}

#[test]
fn allocation_size_sums_the_frames() {
    let image = Image::new(content(8, 3));
    assert_eq!(image.allocation_size(), 24);
    assert!(image.content().unwrap().is_animated());
    assert!(!content(4, 1).is_animated());
    assert_eq!((image.size().width, image.size().height), (1, 1));
}

#[test]
fn a_pin_keeps_the_pixels_after_the_owner_releases() {
    let image = Image::new(content(4, 1));
    let pin = image.pin().expect("a live image can be pinned");
    assert_eq!(image.users(), 2);
    assert!(!image.unpin(), "the pin still holds the image");
    assert!(image.content().is_some());
    assert!(Arc::ptr_eq(pin.image(), &image));
    drop(pin);
    assert_eq!(image.users(), 0);
    assert!(image.content().is_none());
}

#[test]
fn images_have_their_own_identities() {
    let (first, second) = (Image::new(content(4, 1)), Image::new(content(4, 1)));
    assert_ne!(first.id(), second.id());
}

#[test]
fn releasing_a_pin_says_whether_it_was_the_last_user() {
    let image = Image::new(content(4, 1));
    let pin = image.pin().expect("a live image can be pinned");
    assert!(!pin.release(), "the owner still holds the image");
    assert_eq!(image.users(), 1);
    assert!(image.unpin());
    let last = Image::new(content(4, 1));
    let pin = last.pin().expect("a live image can be pinned");
    assert!(!last.unpin());
    assert!(pin.release());
    assert!(last.content().is_none());
}

#[test]
fn a_released_image_cannot_be_pinned() {
    let image = Image::new(content(4, 1));
    assert!(image.unpin());
    assert!(image.pin().is_none());
}

#[test]
fn a_renderer_keeps_the_pixels_of_a_still_image_until_its_last_user_leaves() {
    let recorder = Arc::new(Recorder::default());
    let renderer: Arc<dyn Renderer> = recorder.clone();
    let image = Image::uploaded(content(4, 1), &renderer);
    assert_eq!(*recorder.uploaded.locked(), [(image.id(), 1, 1)]);
    assert!(image.is_uploaded());
    assert!(image.content().is_none(), "the renderer has the pixels");
    assert_eq!(image.allocation_size(), 4);
    assert_eq!(image.durations(), [Duration::ZERO]);
    assert_eq!(image.plays(), Some(1));
    let pin = image.pin().expect("an uploaded image can be pinned");
    assert!(!image.unpin());
    assert!(recorder.discarded.locked().is_empty());
    assert!(pin.release());
    assert_eq!(*recorder.discarded.locked(), [image.id()]);
    assert!(!image.is_uploaded());
    drop(image);
    assert_eq!(recorder.discarded.locked().len(), 1, "discarded once");
}

#[test]
fn an_uploaded_image_dropped_with_its_user_is_discarded() {
    let recorder = Arc::new(Recorder::default());
    let renderer: Arc<dyn Renderer> = recorder.clone();
    let id = Image::uploaded(content(4, 1), &renderer).id();
    assert_eq!(*recorder.discarded.locked(), [id]);
}

#[test]
fn an_image_the_renderer_does_not_take_keeps_its_pixels() {
    let recorder = Arc::new(Recorder {
        refuses: true,
        ..Recorder::default()
    });
    let renderer: Arc<dyn Renderer> = recorder.clone();
    let refused = Image::uploaded(content(4, 1), &renderer);
    assert_eq!(recorder.uploaded.locked().len(), 1);
    assert!(!refused.is_uploaded());
    assert!(refused.content().is_some());

    // An animation is not offered.
    let taking = Arc::new(Recorder::default());
    let renderer: Arc<dyn Renderer> = taking.clone();
    let animated = Image::uploaded(content(4, 2), &renderer);
    assert!(taking.uploaded.locked().is_empty());
    assert!(animated.content().is_some());
    assert_eq!(animated.durations().len(), 2);
    assert!(animated.unpin());
    assert!(taking.discarded.locked().is_empty() && recorder.discarded.locked().is_empty());
}

/// An animation whose frames are one pixel of their index; frame 1 panics
/// the first time it is drawn.
#[derive(Debug, Default)]
struct Panicking {
    canvas: [u8; 4],
    next: u8,
    panicked: bool,
}

impl Forward for Panicking {
    fn rewind(&mut self) {
        self.next = 0;
    }

    fn advance(&mut self) -> Result<(), Error> {
        if self.next == 1 && !self.panicked {
            self.panicked = true;
            panic!("a broken frame");
        }
        self.canvas = [self.next; 4];
        self.next += 1;
        Ok(())
    }

    fn canvas(&self) -> &[u8] {
        &self.canvas
    }
}

#[test]
fn a_frame_that_panics_is_not_shown_and_the_next_one_starts_over() {
    let playback = || {
        let mut decoder = Panicking::default();
        decoder.advance().expect("the first frame");
        Playback::new(vec![Duration::ZERO; 3], 4, Box::new(decoder))
    };
    let first = playback();
    assert!(!first.frame(1, |_| panic!("there are no pixels to take")));
    let mut taken = Vec::new();
    assert!(first.frame(2, |pixels| taken.extend_from_slice(pixels)));
    assert_eq!(taken, [2; 4]);

    // Each playback has its own place, so it equals only itself.
    assert_eq!(first, first);
    assert_ne!(first, playback());
}
