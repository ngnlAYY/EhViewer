//! The image fingerprint of a search by image.
//!
//! The site finds galleries by the lowercase hexadecimal SHA-1 of the image
//! file (`f_shash` in [`list_url`](crate::gallery::list_url)).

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
    Ok(crate::hex(&digest.finalize()))
}

#[cfg(test)]
mod tests;
