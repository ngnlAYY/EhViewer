use super::*;

#[test]
fn naming_preserves_sign_width_wrap_locale_and_raw_extension() {
    for (index, expected) in [
        (0, "00000001.jpg"),
        (-1, "00000000.jpg"),
        (-2, "-0000001.jpg"),
        (99_999_999, "100000000.jpg"),
        (i32::MAX, "-2147483648.jpg"),
        (i32::MIN, "-2147483647.jpg"),
    ] {
        assert_eq!(page_filename(index, '0', "jpg").unwrap(), expected);
    }
    assert_eq!(
        page_filename(0, '\u{660}', "").unwrap(),
        "\u{660}\u{660}\u{660}\u{660}\u{660}\u{660}\u{660}\u{661}."
    );
    assert_eq!(
        page_filename(11, '\u{e50}', "\u{10001}").unwrap(),
        "\u{e50}\u{e50}\u{e50}\u{e50}\u{e50}\u{e50}\u{e51}\u{e52}.\u{10001}"
    );
    assert!(page_filename(0, '\u{d7fb}', "").is_err());
    assert!(page_filename(0, char::MAX, "").is_err());
    assert_eq!(page_filename(0, '\u{ffff}', "").unwrap().chars().count(), 9);
}

#[test]
fn hash_grammar_is_first_substring_lowercase_and_not_host_or_end_anchored() {
    let hash = "0123456789abcdef0123456789abcdef01234567";
    for url in [
        format!("/h/{hash}"),
        format!("prefix/h/{hash}f/trailer"),
        format!("/h/invalid/h/{hash}/h/{}", "a".repeat(40)),
        format!("\u{10000}/h/{hash}"),
    ] {
        assert_eq!(expected_image_hash(&url).as_deref(), Some(hash));
    }
    for url in [
        String::new(),
        "/H/".to_owned() + hash,
        "/h/".to_owned() + &hash[..39],
        "/h/".to_owned() + &"A".repeat(40),
    ] {
        assert_eq!(expected_image_hash(&url), None);
    }
    assert_eq!(expected_image_hash(&"\0".repeat(16 * 1024)), None);
}

#[test]
fn cleanup_preserves_slot_order_and_only_reported_matches() {
    assert_eq!(post_archive_pages(&[]), Vec::<usize>::new());
    assert_eq!(post_archive_pages(&[false, true, false, true]), [1, 3]);
    assert_eq!(post_archive_pages(&[false; 3]), Vec::<usize>::new());
    assert_eq!(
        post_archive_pages(&vec![true; 100_000]).last(),
        Some(&99_999)
    );
}
