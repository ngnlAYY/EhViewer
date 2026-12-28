//! The pages the earlier versions of a gallery have stored, addressed by page
//! token, so that a download copies them instead of fetching them.

use std::io::{self, Write};

use sha1::{Digest, Sha1};

/// One stored page of an earlier version.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredPage {
    /// The gallery that stored it.
    pub gallery_id: i64,
    /// Its page there, from zero.
    pub page: usize,
    /// The file extension of the image.
    pub extension: String,
}

/// The stored pages of the earlier versions of one gallery. The pages may
/// change or go away at any time; they are only read.
pub trait StoredPages: Send + Sync {
    /// Every stored page with that page token, the best one to read first.
    fn find(&self, token: &str) -> Vec<StoredPage>;

    /// Writes the image of `page` to `out`.
    ///
    /// # Errors
    /// Any failure to read the page, and the error of `out`.
    fn copy(&self, page: &StoredPage, out: &mut dyn Write) -> io::Result<()>;
}

/// Copies a stored page to `out` and checks what was copied: the image is not
/// empty and, with `original`, its SHA-1 starts with `token`, which only the
/// original image of that token does.
///
/// # Errors
/// Those of [`StoredPages::copy`], and [`io::ErrorKind::InvalidData`] for an
/// image that fails the check; `out` then holds bytes that are not the page.
pub fn copy_stored_page(
    pages: &dyn StoredPages,
    page: &StoredPage,
    token: &str,
    original: bool,
    out: &mut dyn Write,
) -> io::Result<()> {
    let mut checked = Checked {
        out,
        length: 0,
        hasher: original.then(Sha1::new),
    };
    pages.copy(page, &mut checked)?;
    let invalid = |reason| Err(io::Error::new(io::ErrorKind::InvalidData, reason));
    if checked.length == 0 {
        return invalid("the stored page is empty");
    }
    if let Some(hasher) = checked.hasher
        && !ehviewer_net::hex(&hasher.finalize()).starts_with(&token.to_ascii_lowercase())
    {
        return invalid("the stored page is not the original image");
    }
    Ok(())
}

/// Whether a stored page with that token is usable. Without `original` any page
/// of the token is; with it, one is read and hashed until one matches, so this
/// belongs on a blocking thread.
#[must_use]
pub fn holds_page(pages: &dyn StoredPages, token: &str, original: bool) -> bool {
    let found = pages.find(token);
    if !original {
        return !found.is_empty();
    }
    found
        .iter()
        .any(|page| copy_stored_page(pages, page, token, true, &mut io::sink()).is_ok())
}

/// What passes through to `out`, counted and hashed.
struct Checked<'a> {
    out: &'a mut dyn Write,
    length: u64,
    hasher: Option<Sha1>,
}

impl Write for Checked<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.out.write(bytes)?;
        self.length += written as u64;
        if let Some(hasher) = &mut self.hasher {
            hasher.update(&bytes[..written]);
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}
