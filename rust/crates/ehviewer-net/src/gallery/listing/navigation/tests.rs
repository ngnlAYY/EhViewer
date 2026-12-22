use super::{GalleryRef, PageRef, detail, page};

fn gallery(gid: i64, token: &str) -> GalleryRef {
    GalleryRef {
        gid,
        token: token.to_owned(),
    }
}

fn reader(gid: i64, token: &str, page_index: i32) -> PageRef {
    PageRef {
        gid,
        token: token.to_owned(),
        page_index,
    }
}

#[test]
fn parses_strict_detail_and_multi_page_urls_for_supported_hosts() {
    for (input, gid, token) in [
        ("https://e-hentai.org/g/42/0123456789", 42, "0123456789"),
        ("http://exhentai.org/mpv/7/abcdef0123", 7, "abcdef0123"),
        (
            "prefix https://e-hentai.org/lofi/g/9/aaaaaaaaaa?ignored=1 suffix",
            9,
            "aaaaaaaaaa",
        ),
    ] {
        assert_eq!(detail(input, true), Some(gallery(gid, token)));
    }
}

#[test]
fn parses_strict_reader_pages_with_zero_based_indices() {
    for (input, gid, token, page_index) in [
        (
            "https://e-hentai.org/s/0123456789/42-1",
            42,
            "0123456789",
            0,
        ),
        (
            "http://exhentai.org/s/abcdef0123/7-0/trailing",
            7,
            "abcdef0123",
            -1,
        ),
        (
            "prefix https://e-hentai.org/lofi/s/aaaaaaaaaa/9-2147483647 suffix",
            9,
            "aaaaaaaaaa",
            i32::MAX - 1,
        ),
        (
            "https://e-hentai.org/s/0123456789/42-3",
            42,
            "0123456789",
            2,
        ),
    ] {
        assert_eq!(page(input, true), Some(reader(gid, token, page_index)));
    }
}

#[test]
fn preserves_loose_search_and_detail_token_boundary_behavior() {
    assert_eq!(
        detail("prefix 00042/abcdef0123! suffix", false),
        Some(gallery(42, "abcdef0123"))
    );
    assert_eq!(
        page("prefix 0123456789/42-12 trailing", false),
        Some(reader(42, "0123456789", 11))
    );
    assert_eq!(detail("42/abcdef01234", false), None);
    assert_eq!(detail("", false), None);
}

#[test]
fn returns_none_for_wrong_shapes_hosts_case_and_numeric_overflow() {
    for input in [
        "https://example.com/g/42/0123456789",
        "https://e-hentai.org/g/42/ABCDEF0123",
        "https://e-hentai.org/g/9223372036854775808/0123456789",
    ] {
        assert_eq!(detail(input, true), None);
    }
    for input in [
        "https://e-hentai.org/g/42/0123456789",
        "https://e-hentai.org/s/0123456789/42-2147483648",
    ] {
        assert_eq!(page(input, true), None);
    }
}
