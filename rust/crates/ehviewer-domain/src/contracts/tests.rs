use super::{GalleryPreview, GalleryPreviewKind};

#[test]
fn standalone_preview_has_no_clip_geometry() {
    let preview = GalleryPreview::v1("https://example.test/p.jpg", 3, "token");

    assert_eq!(preview.kind, GalleryPreviewKind::V1);
    assert_eq!(preview.url, "https://example.test/p.jpg");
    assert_eq!(preview.position, 3);
    assert_eq!(preview.page_token, "token");
    assert_eq!(
        (preview.offset_x, preview.clip_width, preview.clip_height),
        (None, None, None)
    );
}

#[test]
fn sprite_preview_carries_complete_clip_geometry() {
    let preview = GalleryPreview::v2("https://example.test/s.jpg", 7, "", 200, 100, 144);

    assert_eq!(preview.kind, GalleryPreviewKind::V2);
    assert_eq!(preview.position, 7);
    assert_eq!(preview.page_token, "");
    assert_eq!(
        (preview.offset_x, preview.clip_width, preview.clip_height),
        (Some(200), Some(100), Some(144))
    );
}
