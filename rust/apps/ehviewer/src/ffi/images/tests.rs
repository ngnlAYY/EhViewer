use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_thumbnail::error::Error;

use super::{ImageFailure, ImageListener, ImageTicket, PixelBuffer, deliver_unless};

#[derive(Default)]
struct Heard(AtomicUsize);

impl ImageListener for Heard {
    fn loaded(&self, _pixels: PixelBuffer) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn failed(&self, _failure: ImageFailure) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_cancelled_request_delivers_no_result() {
    let ticket = ImageTicket {
        task: Mutex::new(None),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    let heard = Heard::default();
    deliver_unless(&ticket.cancelled, Err(Error::Empty), &heard);
    assert_eq!(heard.0.load(Ordering::SeqCst), 1);
    ticket.cancel();
    deliver_unless(&ticket.cancelled, Err(Error::Empty), &heard);
    assert_eq!(heard.0.load(Ordering::SeqCst), 1);
}
