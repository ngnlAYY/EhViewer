//! The clipboard check: the text a resume reads, its hash and the gallery it
//! names.

use ehviewer_domain::destination::{GalleryRef, Links, PageRef};

/// What the clipboard holds when the check reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipboardSnapshot {
    /// The platform's URL confidence for the clip, present only when the
    /// platform has finished classifying it.
    pub url_confidence: Option<f32>,
    /// The first item's text; `None` when the clipboard holds no item.
    pub first_item_text: Option<String>,
}

/// The gallery a clipboard text names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipboardTarget {
    /// A gallery's detail page.
    Detail(GalleryRef),
    /// A reader page.
    Page(PageRef),
}

/// The hash of a text as the text-hash setting stores it: the sum over
/// UTF-16 code units of `31 * hash + unit`, wrapping in 32 bits.
#[must_use]
pub fn text_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

/// The text the check examines. A clip the platform classified as not a URL
/// (confidence zero or less) yields nothing. A clipboard without an item
/// yields the text "null"; an empty text yields nothing.
#[must_use]
pub fn clipboard_text(snapshot: &ClipboardSnapshot) -> Option<String> {
    if snapshot
        .url_confidence
        .is_some_and(|confidence| confidence <= 0.0)
    {
        return None;
    }
    let text = snapshot.first_item_text.as_deref().unwrap_or("null");
    (!text.is_empty()).then(|| text.to_owned())
}

/// The gallery `text` names, searched loosely in the text: a reader page
/// URL wins over a detail URL.
#[must_use]
pub fn clipboard_target<K: Links>(links: &K, text: &str) -> Option<ClipboardTarget> {
    let mut target = links.detail(text, false).map(ClipboardTarget::Detail);
    if let Some(page) = links.page(text, false) {
        target = Some(ClipboardTarget::Page(page));
    }
    target
}

#[cfg(test)]
mod tests;
