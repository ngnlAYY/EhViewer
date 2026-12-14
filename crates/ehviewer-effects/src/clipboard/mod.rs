//! Which clipboard text a link prompt may read.

/// The text of the clipboard's first item when it can be a link: not empty,
/// and not classified as no link at all.
///
/// `url_confidence` is the score the system gives the text as a URL once its
/// classification is complete, and `None` when the system gives none. A score
/// of zero or less rules the text out.
#[must_use]
pub fn url_text(text: &str, url_confidence: Option<f32>) -> Option<String> {
    if url_confidence.is_some_and(|score| score <= 0.0) || text.is_empty() {
        return None;
    }
    Some(text.to_owned())
}

#[cfg(test)]
mod tests;
