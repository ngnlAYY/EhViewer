//! Filename rules: FAT-safe sanitizing, extension and basename.
//!
//! Names are limited to 200 UTF-8 bytes; longer names lose their middle.

use crate::InvalidInput;

const MAX_FILENAME_BYTES: usize = 200;

/// Replaces FAT-invalid characters, trims trailing spaces and dots, and
/// shortens long names through their middle with `...`.
///
/// # Errors
/// Returns [`InvalidInput`] when nothing remains after trimming.
pub fn sanitize(input: &str) -> Result<String, InvalidInput> {
    let trimmed = input.trim_end_matches([' ', '.']);
    if trimmed.is_empty() {
        return Err(InvalidInput);
    }
    let name: Vec<char> = trimmed
        .chars()
        .map(|c| {
            if matches!(
                c,
                '\0'..='\u{1f}' | '"' | '*' | '/' | ':' | '<' | '>' | '?' | '\\' | '|' | '\u{7f}'
            ) {
                '_'
            } else {
                c
            }
        })
        .collect();
    Ok(shorten(&name))
}

/// The directory of the application below the shared downloads directory.
pub const APP_DIRNAME: &str = "EhViewer";

/// The name of the archive of gallery `gid` titled `title`.
#[must_use]
pub fn archive_name(gid: i64, title: &str) -> String {
    format!("{gid}-{title}.zip")
}

/// The name of the CBZ archive in the download directory of gallery `gid`.
#[must_use]
pub fn cbz_name(gid: i64) -> String {
    format!("{gid}.cbz")
}

/// The path of an archive below the shared downloads directory: its
/// sanitized name in the application's directory.
///
/// # Errors
/// Returns [`InvalidInput`] when nothing remains of the name after
/// sanitizing.
pub fn archive_public_path(name: &str) -> Result<String, InvalidInput> {
    Ok(format!("{APP_DIRNAME}/{}", sanitize(name)?))
}

/// Returns the nonempty suffix after the last dot.
#[must_use]
pub fn extension(input: &str) -> Option<&str> {
    let (_, suffix) = input.rsplit_once('.')?;
    (!suffix.is_empty()).then_some(suffix)
}

/// Returns the nonempty prefix before the last dot, or the complete name.
#[must_use]
pub fn basename(input: &str) -> Option<&str> {
    let end = input.rfind('.').unwrap_or(input.len());
    (end > 0).then(|| &input[..end])
}

fn shorten(name: &[char]) -> String {
    let mut prefix = Vec::with_capacity(name.len() + 1);
    prefix.push(0usize);
    for (i, c) in name.iter().enumerate() {
        prefix.push(prefix[i] + c.len_utf8());
    }
    if prefix[name.len()] <= MAX_FILENAME_BYTES {
        return name.iter().collect();
    }
    let mut suffix = vec![0usize; name.len() + 1];
    for i in (0..name.len()).rev() {
        suffix[i] = suffix[i + 1] + name[i].len_utf8();
    }
    // Repeatedly deleting the character at length / 2 removes one contiguous
    // middle interval; the prefix and suffix byte tables find its ends in
    // linear time.
    let mut left = name.len() / 2;
    let mut right = left;
    while prefix[left] + suffix[right] > MAX_FILENAME_BYTES - 3 {
        let middle = (left + name.len() - right) / 2;
        if middle < left {
            left -= 1;
        } else {
            right += 1;
        }
    }
    let mut result: Vec<char> = name[..left].to_vec();
    result.extend_from_slice(&name[right..]);
    let middle = result.len() / 2;
    result.splice(middle..middle, ['.', '.', '.']);
    result.into_iter().collect()
}

#[cfg(test)]
mod tests;
