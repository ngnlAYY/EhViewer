use super::*;

#[test]
fn image_key_joins_gallery_and_index() {
    assert_eq!(image_key(-7, -1), "image:-7:-1");
}

#[test]
fn thumb_key_strips_known_prefixes_in_order() {
    for (url, expected) in [
        ("https://ehgt.org/abc.jpg", "abc.jpg"),
        ("https://s.exhentai.org/t/abc.jpg", "abc.jpg"),
        ("https://s.exhentai.org/abc.webp", "abc.webp"),
        ("unknown", "unknown"),
        (
            "https://ehgt.org/https://s.exhentai.org/t/https://s.exhentai.org/x",
            "x",
        ),
    ] {
        assert_eq!(thumb_key(url), expected);
    }
}

#[test]
fn preview_key_normalizes_timed_previews() {
    for (url, expected) in [
        ("https://x.hath.network/cm/token/7-2.webp", "$m/7-2"),
        ("https://x/c1/token/7-2.jpg", "$1/7-2"),
        ("https://x/c2/token/7-2.jpg", "$2/7-2"),
        ("https://x/c2//7-2.jpg", "$https://x/c2//7-2.jpg"),
        ("https://x/c3/t/7-2.jpg", "$https://x/c3/t/7-2.jpg"),
        ("https://x/cm/t/7-2extra", "$m/7-2"),
    ] {
        assert_eq!(preview_key(url), expected);
    }
}

#[test]
fn thumb_url_picks_the_host_of_the_selected_site() {
    for (input, ex, expected) in [
        ("https:opaque", true, "https:opaque"),
        ("x.webp", true, "https://s.exhentai.org/x.webp"),
        ("x.jpg", true, "https://s.exhentai.org/t/x.jpg"),
        ("x.WEBP", true, "https://s.exhentai.org/t/x.WEBP"),
        ("", false, "https://ehgt.org/"),
        ("x.webp", false, "https://ehgt.org/x.webp"),
    ] {
        assert_eq!(thumb_url(input, ex), expected);
    }
}
