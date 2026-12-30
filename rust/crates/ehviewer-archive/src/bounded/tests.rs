use std::io::{self, Read};

use super::copy_exact;

/// Is interrupted before each read that yields bytes.
struct Interrupted {
    data: &'static [u8],
    ready: bool,
}

impl Read for Interrupted {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.ready = !self.ready;
        if self.ready {
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.data.read(bytes)
    }
}

#[test]
fn an_interrupted_read_is_tried_again() {
    let mut source = Interrupted {
        data: b"page",
        ready: false,
    };
    let mut output = Vec::new();
    assert!(matches!(copy_exact(&mut source, &mut output, 4), Ok(4)));
    assert_eq!(output, b"page");
}
