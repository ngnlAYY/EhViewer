//! The image fingerprint of a search by image.
//!
//! The site finds galleries by the lowercase hexadecimal SHA-1 of the image
//! file (`f_shash` in [`list_url`](crate::gallery::list_url)).

use std::fmt::Write as _;
use std::io::{self, Read};

use sha1::{Digest as _, Sha1};

const CHUNK_BYTES: usize = 8192;

/// The lowercase hexadecimal SHA-1 of everything `reader` yields from its
/// current position.
///
/// # Errors
///
/// Returns the first read failure.
pub fn sha1_hex(mut reader: impl Read) -> io::Result<String> {
    let mut digest = Sha1::new();
    let mut chunk = [0_u8; CHUNK_BYTES];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => digest.update(&chunk[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    let mut text = String::with_capacity(40);
    for byte in digest.finalize() {
        write!(text, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Error, Read, Seek, SeekFrom};

    use super::sha1_hex;

    #[test]
    fn hashes_empty_and_multi_chunk_input() {
        assert_eq!(
            sha1_hex(Cursor::new(Vec::<u8>::new())).unwrap(),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
        assert_eq!(
            sha1_hex(Cursor::new(vec![b'a'; 16_385])).unwrap(),
            "521b836124c4df1973c7be366d60dc7230b403b7"
        );
    }

    #[test]
    fn starts_at_the_current_position() {
        let mut input = Cursor::new(b"xxabc".to_vec());
        input.seek(SeekFrom::Start(2)).unwrap();
        assert_eq!(
            sha1_hex(input).unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }

    #[test]
    fn retries_interruptions() {
        struct Flaky(u8);
        impl Read for Flaky {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(std::io::ErrorKind::Interrupted.into()),
                    2 => {
                        buffer[..3].copy_from_slice(b"abc");
                        Ok(3)
                    }
                    3 => Ok(0),
                    _ => unreachable!(),
                }
            }
        }
        assert_eq!(
            sha1_hex(Flaky(0)).unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }

    #[test]
    fn reports_read_failures() {
        struct Failing;
        impl Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(Error::other("fixed failure"))
            }
        }
        assert!(sha1_hex(Failing).is_err());
    }
}
