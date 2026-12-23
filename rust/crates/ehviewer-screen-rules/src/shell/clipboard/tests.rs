use super::{ClipboardSnapshot, ClipboardTarget, clipboard_target, clipboard_text, text_hash};
use ehviewer_domain::destination::testing::FakeLinks;
use ehviewer_domain::destination::{GalleryRef, PageRef};

fn snapshot(confidence: Option<f32>, text: Option<&str>) -> ClipboardSnapshot {
    ClipboardSnapshot {
        url_confidence: confidence,
        first_item_text: text.map(str::to_owned),
    }
}

#[test]
fn the_hash_is_the_wrapping_sum_over_utf16_units() {
    assert_eq!(text_hash(""), 0);
    assert_eq!(text_hash("a"), 97);
    assert_eq!(text_hash("hello"), 99_162_322);
    assert_eq!(text_hash("polygenelubricants"), i32::MIN);
    assert_eq!(text_hash("\u{1F600}"), 1_772_899);
}

#[test]
fn the_text_is_the_first_item_unless_the_platform_says_it_is_no_url() {
    assert_eq!(
        clipboard_text(&snapshot(None, Some("abc"))),
        Some("abc".to_owned())
    );
    assert_eq!(
        clipboard_text(&snapshot(Some(0.8), Some("abc"))),
        Some("abc".to_owned())
    );
    assert_eq!(clipboard_text(&snapshot(Some(0.0), Some("abc"))), None);
    assert_eq!(clipboard_text(&snapshot(Some(-1.0), Some("abc"))), None);
    assert_eq!(clipboard_text(&snapshot(None, Some(""))), None);
}

#[test]
fn a_clipboard_without_an_item_reads_as_the_text_null() {
    assert_eq!(
        clipboard_text(&snapshot(None, None)),
        Some("null".to_owned())
    );
}

#[test]
fn the_target_is_searched_loosely_and_a_page_wins_over_a_detail() {
    assert_eq!(clipboard_target(&FakeLinks, "nothing"), None);
    assert_eq!(
        clipboard_target(&FakeLinks, "see g/3/aaaaaaaaaa"),
        Some(ClipboardTarget::Detail(GalleryRef {
            gid: 3,
            token: "aaaaaaaaaa".to_owned()
        }))
    );
    assert_eq!(
        clipboard_target(&FakeLinks, "g/3/aaaaaaaaaa s/bbbbbbbbbb/3-2"),
        Some(ClipboardTarget::Page(PageRef {
            gid: 3,
            token: "bbbbbbbbbb".to_owned(),
            page_index: 1
        }))
    );
}
