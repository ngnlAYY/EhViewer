//! A stable, bounded snapshot of a GIF file for decoders that read memory.

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;

use anyhow::{Context as _, Result, ensure};

use super::{is_gif, rewrite_short_frame_delays};

/// The most bytes of a GIF file that is snapshotted (512 MiB).
pub const MAX_SOURCE_BYTES: u64 = 512 * 1024 * 1024;

const HEADER_BYTES: usize = 6;
const CHANGED: &str = "GIF source changed while it was being prepared";

/// Reads `file` completely and applies the short-frame-delay rewrite to the copy.
///
/// The file position and contents are untouched: every read is positional.
/// Returns `None` for a file that does not start with a GIF header and for a
/// source that cannot seek (a pipe), which the caller decodes some other way.
/// The copy is accepted only when the length, the modification time and the
/// header agree before and after the read.
///
/// # Errors
///
/// Returns an error when the file is larger than `maximum_bytes`, changes while
/// it is read, or a read or allocation fails.
pub fn prepare_source(file: &File, maximum_bytes: u64) -> Result<Option<Vec<u8>>> {
    let mut header = [0_u8; HEADER_BYTES];
    let header_bytes = match read_at(file, &mut header, 0) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotSeekable => return Ok(None),
        Err(error) => return Err(error).context("Failed to read GIF source header"),
    };
    if header_bytes < HEADER_BYTES || !is_gif(&header) {
        return Ok(None);
    }
    let before = file.metadata().context("Failed to read GIF source size")?;
    ensure!(
        before.len() <= maximum_bytes,
        "GIF source exceeds the supported byte limit"
    );
    let length = usize::try_from(before.len()).context("GIF source size exceeds Rust range")?;
    let mut source = Vec::new();
    source
        .try_reserve_exact(length)
        .context("Failed to reserve bounded GIF source bytes")?;
    source.resize(length, 0);
    let copied = read_at(file, &mut source, 0).context("Failed to snapshot GIF source")?;
    ensure!(copied == length && is_gif(&source), CHANGED);
    let mut trailing = [0_u8; 1];
    ensure!(read_at(file, &mut trailing, before.len())? == 0, CHANGED);
    let after = file
        .metadata()
        .context("Failed to recheck GIF source size")?;
    ensure!(after.len() == before.len(), CHANGED);
    if let (Ok(first), Ok(second)) = (before.modified(), after.modified()) {
        ensure!(first == second, CHANGED);
    }
    let _rewritten = rewrite_short_frame_delays(&mut source);
    Ok(Some(source))
}

fn read_at(file: &File, mut destination: &mut [u8], mut offset: u64) -> io::Result<usize> {
    let expected = destination.len();
    while !destination.is_empty() {
        let read = file.read_at(destination, offset)?;
        if read == 0 {
            break;
        }
        offset += u64::try_from(read).map_err(io::Error::other)?;
        destination = &mut destination[read..];
    }
    Ok(expected - destination.len())
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    const FAST_GIF: &[u8] = b"GIF89a\0\x21\xf9\x04\0\x01\0\0\0tail";
    static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

    fn fixture(bytes: &[u8]) -> File {
        let id = FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ehviewer-gif-source-{}-{id}.fixture",
            std::process::id()
        ));
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        file.write_all(bytes).unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        file
    }

    #[test]
    fn snapshots_and_rewrites_without_touching_the_file_or_its_position() {
        let mut file = fixture(FAST_GIF);
        file.seek(SeekFrom::Start(3)).unwrap();
        let first = prepare_source(&file, 1024).unwrap().unwrap();
        let second = prepare_source(&file, 1024).unwrap().unwrap();
        assert_eq!(first, second);
        assert_eq!(&first[11..13], &[10, 0]);
        assert_eq!(file.stream_position().unwrap(), 3);
        let mut original = vec![0; FAST_GIF.len()];
        assert_eq!(read_at(&file, &mut original, 0).unwrap(), FAST_GIF.len());
        assert_eq!(original, FAST_GIF);
    }

    #[test]
    fn other_content_and_pipes_are_not_snapshotted() {
        let non_gif = fixture(&[b'N'; 64]);
        assert_eq!(prepare_source(&non_gif, 6).unwrap(), None);
        assert_eq!(prepare_source(&fixture(b"GIF89"), 4).unwrap(), None);
        let (mut writer, reader) = UnixStream::pair().unwrap();
        writer.write_all(FAST_GIF).unwrap();
        let reader = File::from(OwnedFd::from(reader));
        assert_eq!(prepare_source(&reader, 1024).unwrap(), None);
        let mut unchanged = vec![0; FAST_GIF.len()];
        (&reader).read_exact(&mut unchanged).unwrap();
        assert_eq!(unchanged, FAST_GIF);
    }

    #[test]
    fn the_byte_limit_applies_and_a_header_only_file_is_kept() {
        let error = prepare_source(&fixture(FAST_GIF), 6).unwrap_err();
        assert!(error.to_string().contains("byte limit"));
        let prepared = prepare_source(&fixture(b"GIF89a"), 1024).unwrap();
        assert_eq!(prepared.as_deref(), Some(b"GIF89a".as_slice()));
    }

    #[test]
    fn unreadable_descriptors_fail() {
        let directory = File::open(std::env::temp_dir()).unwrap();
        assert!(prepare_source(&directory, 1024).is_err());
        let write_only = OpenOptions::new().write(true).open("/dev/null").unwrap();
        assert!(prepare_source(&write_only, 1024).is_err());
    }
}
