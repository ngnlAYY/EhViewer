use super::*;

fn content(bytes: usize, frames: usize) -> Content {
    Content {
        width: 1,
        height: 1,
        format: Format::Png,
        alpha: Alpha::Straight,
        residency: Residency::Software,
        frames: (0..frames)
            .map(|_| Frame {
                rgba: vec![0; bytes],
                duration: Duration::ZERO,
            })
            .collect(),
        plays: Some(1),
    }
}

#[test]
fn allocation_size_sums_the_frames() {
    let image = Image::new(content(8, 3));
    assert_eq!(image.allocation_size(), 24);
    assert!(image.content().unwrap().is_animated());
    assert!(!content(4, 1).is_animated());
    assert_eq!((image.width(), image.height()), (1, 1));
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
