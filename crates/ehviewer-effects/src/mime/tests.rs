use super::image_type;

#[test]
fn known_extensions_have_their_types() {
    for (name, expected) in [
        ("a.png", "image/png"),
        ("a.GIF", "image/gif"),
        ("a.webp", "image/webp"),
        ("a.bmp", "image/bmp"),
        ("a.heic", "image/heic"),
        ("a.heif", "image/heif"),
        ("a.avif", "image/avif"),
        ("a.jpg", "image/jpeg"),
    ] {
        assert_eq!(image_type(name), expected, "{name}");
    }
}

#[test]
fn only_the_last_segment_counts() {
    assert_eq!(image_type("content://a.png/cache/x"), "image/jpeg");
    assert_eq!(
        image_type("content://moe.tarsin.fileprovider/cache/1-2.png"),
        "image/png"
    );
}

#[test]
fn a_name_without_an_extension_is_a_jpeg() {
    assert_eq!(image_type("page"), "image/jpeg");
    assert_eq!(image_type(""), "image/jpeg");
    assert_eq!(image_type("page.unknown"), "image/jpeg");
}
