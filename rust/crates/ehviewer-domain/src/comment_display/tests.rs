use super::*;

fn spans(text: &str) -> Vec<(usize, usize)> {
    links(text)
        .into_iter()
        .map(|range| (range.start, range.end))
        .collect()
}

#[test]
fn links_match_host_path_port_greediness_and_byte_positions() {
    for url in [
        "http://a.b",
        "https://a.b/",
        "https://a.b/a?x=1&b=%20#c",
        "http://a.b:12345/[]()_~-!@$',;=+*",
        "http://a.b.c",
        "http://a.b:12",
    ] {
        let text = format!("😀 {url} 中文");
        assert_eq!(spans(&text), [(5, 5 + url.len())], "{url}");
    }
    for (text, expected) in [
        ("HTTP://a.b", vec![]),
        ("http://a", vec![]),
        ("http://.a.b", vec![]),
        ("http://a..b", vec![]),
        ("xhttp://a.b:123456/end", vec![(1, 17)]),
        ("http://a.b:bad", vec![(0, 10)]),
        ("http://a.b.", vec![(0, 10)]),
        ("http://a.b/ http://c.d", vec![(0, 11), (12, 22)]),
        ("", vec![]),
        ("http://", vec![]),
    ] {
        assert_eq!(spans(text), expected, "{text}");
    }
}

#[test]
fn ports_accept_digits_of_any_script_up_to_five() {
    let ports = "𝟎𝟎𝟎𝟎𝟎𝟎";
    let text = format!("http://a.b:{ports}");
    assert_eq!(spans(&text), [(0, 10 + 1 + 4 * 5)]);
    assert_eq!(spans("http://a.b:\u{661}\u{662}"), [(0, 15)]);
    assert_eq!(spans("http://a.b:\u{d7}"), [(0, 10)]);
}

#[test]
fn decimal_digits_cover_every_script_run() {
    assert_eq!(decimal_digit('7'), Some(7));
    assert_eq!(decimal_digit('\u{663}'), Some(3));
    assert_eq!(decimal_digit('\u{ff19}'), Some(9));
    assert_eq!(decimal_digit('\u{1d7ff}'), Some(9));
    assert_eq!(decimal_digit('\u{1d7cd}'), None);
    for (character, value) in [
        ('/', None),
        (':', None),
        ('a', None),
        ('\u{2460}', None),
        ('\u{10ffff}', None),
    ] {
        assert_eq!(decimal_digit(character), value);
    }
    for zero in DIGIT_ZEROS {
        let zero = char::from_u32(zero).unwrap();
        assert_eq!(decimal_digit(zero), Some(0));
        assert_eq!(
            decimal_digit(char::from_u32(u32::from(zero) + 9).unwrap()),
            Some(9)
        );
    }
}

#[test]
fn integers_follow_signed_64_bit_rules() {
    for (text, expected) in [
        ("0", Some(0)),
        ("+7", Some(7)),
        ("-7", Some(-7)),
        ("\u{661}\u{662}", Some(12)),
        ("9223372036854775807", Some(i64::MAX)),
        ("-9223372036854775808", Some(i64::MIN)),
        ("9223372036854775808", None),
        ("-9223372036854775809", None),
        ("", None),
        ("+", None),
        ("-", None),
        ("+-1", None),
        ("1 ", None),
        (" 1", None),
        ("x", None),
    ] {
        assert_eq!(parse_integer(text), expected, "{text}");
    }
}

#[test]
fn image_sizes_read_the_name_and_do_signed_target_arithmetic() {
    let size = |width, height, target_width, target_height| {
        Ok(Some(ImageSize {
            width,
            height,
            target_width,
            target_height,
        }))
    };
    assert_eq!(
        image_size("a-b-100-200-c_401.jpg"),
        size(100, 200, 401, 600)
    );
    assert_eq!(image_size("a-b-0-0-c_+11"), size(0, 0, 11, 15));
    assert_eq!(image_size("a-b-1-2-c_-11.jpg"), size(1, 2, -11, -15));
    assert_eq!(
        image_size("a-b-1-2-c_not-a-number.jpg"),
        size(1, 2, 200, 300)
    );
    assert_eq!(
        image_size("a-b-1-2-c_2147483647.jpg"),
        size(1, 2, i32::MAX, -1_073_741_827)
    );
    assert_eq!(
        image_size("a-b-1-2-c_-2147483648.jpg"),
        size(1, 2, i32::MIN, 1_073_741_824)
    );
    assert_eq!(image_size("a-b-1-2-c_2147483648.jpg"), size(1, 2, 200, 300));
    assert_eq!(image_size("other.jpg"), Ok(None));
    assert_eq!(image_size("a-b-\u{661}-2-c_\u{663}"), size(1, 2, 3, 3));
}

#[test]
fn image_dimensions_beyond_32_bits_are_rejected() {
    for number in ["2147483648", "4294967299", "10000000000"] {
        assert_eq!(
            image_size(&format!("a-b-{number}-1-c_200")),
            Err(DimensionOverflow)
        );
        assert_eq!(
            image_size(&format!("a-b-1-{number}-c_200")),
            Err(DimensionOverflow)
        );
    }
    assert_ne!(DimensionOverflow.to_string(), "");
}

#[test]
fn an_image_shows_at_its_source_size_fitted_into_its_target_size() {
    let shown = |width, height| DisplaySize { width, height };
    assert_eq!(display_size("a-b-1280-1810-c_200.jpg"), shown(200, 283));
    assert_eq!(display_size("a-b-100-50-c_401.jpg"), shown(401, 201));
    assert_eq!(display_size("a-b-0-10-c_200.jpg"), shown(0, 300));
    assert_eq!(display_size("a-b-0-0-c_200.jpg"), shown(0, 0));
    assert_eq!(display_size("a-b-1-2-c_-11.jpg"), shown(0, 0));
    assert_eq!(display_size("https://e.org/other.jpg"), shown(200, 300));
    assert_eq!(display_size("a-b-2147483648-1-c_200"), shown(200, 300));
}

#[test]
fn an_entity_is_decoded_whatever_follows_it() {
    assert_eq!(entity("&amp;中中"), Some(('&', 5)));
    assert_eq!(entity("&quot;中文"), Some(('"', 6)));
    assert_eq!(entity("&#039;中"), Some(('\'', 6)));
    assert_eq!(entity("&#x1F600;"), Some(('\u{1f600}', 9)));
    assert_eq!(entity("&lt;"), Some(('<', 4)));
    assert_eq!(entity("&gt;"), Some(('>', 4)));
    assert_eq!(entity("&apos;"), Some(('\'', 6)));
    assert_eq!(entity("&nbsp;"), Some((' ', 6)));
    assert_eq!(entity("&unknown;"), None);
    assert_eq!(entity("&#xZZ;"), None);
    assert_eq!(entity("&#1114112;"), None);
    assert_eq!(entity("&#00000065;"), None);
    assert_eq!(entity("& b"), None);
    assert_eq!(entity("amp;"), None);
}
