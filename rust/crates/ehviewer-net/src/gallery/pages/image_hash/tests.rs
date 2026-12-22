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
fn a_failure_after_an_interruption_and_data_is_reported() {
    struct Scripted(std::vec::IntoIter<std::io::Result<&'static [u8]>>);
    impl Read for Scripted {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let bytes = self.0.next().unwrap_or(Ok(b""))?;
            buffer[..bytes.len()].copy_from_slice(bytes);
            Ok(bytes.len())
        }
    }
    let script = |last: std::io::Result<&'static [u8]>| {
        let interrupted = Err(std::io::ErrorKind::Interrupted.into());
        Scripted(vec![interrupted, Ok(b"abc".as_slice()), last].into_iter())
    };
    assert_eq!(
        sha1_hex(script(Ok(b""))).unwrap(),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    let error = sha1_hex(script(Err(Error::other("fixed failure")))).unwrap_err();
    assert_eq!(error.to_string(), "fixed failure");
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
