//! The MIME type a created document is given.

use ehviewer_domain::file_rules;

const OCTET_STREAM: &str = "application/octet-stream";

/// The MIME type for a file name, from its extension; unknown extensions are
/// `application/octet-stream`, which providers store under the name given.
#[must_use]
pub fn mime_type(name: &str) -> &'static str {
    let Some(extension) = file_rules::extension(name) else {
        return OCTET_STREAM;
    };
    match extension.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "jxl" => "image/jxl",
        "xml" => "text/xml",
        "cbz" | "zip" => "application/zip",
        _ => OCTET_STREAM,
    }
}

#[cfg(test)]
mod tests;
