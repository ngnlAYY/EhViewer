//! The MIME type of an image from its name.

/// The type an image is given: by the extension of the last path segment of
/// `name` (a file name, a path or a URI), `image/jpeg` when the extension is
/// unknown.
#[must_use]
pub fn image_type(name: &str) -> &'static str {
    let segment = name.rsplit('/').next().unwrap_or(name);
    let extension = segment
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_deref() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("heic") => "image/heic",
        Some("heif") => "image/heif",
        Some("avif") => "image/avif",
        _ => "image/jpeg",
    }
}

#[cfg(test)]
mod tests;
