use super::*;

fn sanitized(input: &str) -> String {
    sanitize(input).unwrap()
}

#[test]
fn sanitizes_invalid_characters_and_only_trailing_spaces_and_dots() {
    assert_eq!(sanitized("  a:/\\*?<>|\"\u{0}\u{7f}. "), "  a___________");
    assert_eq!(sanitized("中😀\t X"), "中😀_ X");
    assert_eq!(sanitized("a:/中😀. "), "a__中😀");
    assert_eq!(sanitized(&"a".repeat(200)), "a".repeat(200));
    assert_eq!(sanitized(&"a".repeat(201)).len(), 200);
}

#[test]
fn rejects_names_that_are_empty_after_trimming() {
    for name in ["", " ", "...  "] {
        assert_eq!(sanitize(name), Err(InvalidInput));
    }
}

#[test]
fn extracts_last_dot_and_null_empty_hidden_filename_semantics() {
    for (input, extension_expected, basename_expected) in [
        ("", None, None),
        (".jpg", Some("jpg"), None),
        ("a.tar.gz", Some("gz"), Some("a.tar")),
        ("a.", None, Some("a")),
        ("a", None, Some("a")),
        ("a . JPG", Some(" JPG"), Some("a ")),
    ] {
        assert_eq!(extension(input), extension_expected);
        assert_eq!(basename(input), basename_expected);
    }
}

// Reference middle-delete loop: remove the middle character until the name fits.
fn reference_shorten(name: &[char]) -> String {
    let mut result = name.to_vec();
    let bytes = |v: &[char]| v.iter().map(|c| c.len_utf8()).sum::<usize>();
    if bytes(&result) > 200 {
        while bytes(&result) > 197 {
            result.remove(result.len() / 2);
        }
        result.splice(result.len() / 2..result.len() / 2, ['.', '.', '.']);
    }
    result.into_iter().collect()
}

#[test]
fn linear_shortening_matches_middle_deletion() {
    for input in [
        "😀".repeat(200),
        "中".repeat(200),
        "é".repeat(201),
        "a😀中é".repeat(100),
    ] {
        let chars = input.chars().collect::<Vec<_>>();
        assert_eq!(shorten(&chars), reference_shorten(&chars));
    }
    let mut seed = 17u32;
    for count in 0..512 {
        let mut chars = Vec::new();
        for _ in 0..count {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            chars
                .push(['A', '\u{800}', '\u{7ff}', '😀', '\u{ffff}', '\u{80}'][(seed % 6) as usize]);
        }
        assert_eq!(shorten(&chars), reference_shorten(&chars));
    }
}

#[test]
fn an_archive_is_named_by_gallery_and_title_and_saved_under_the_application_directory() {
    assert_eq!(archive_name(42, "A/B"), "42-A/B.zip");
    assert_eq!(
        archive_public_path(&archive_name(42, "A/B")).unwrap(),
        "EhViewer/42-A_B.zip"
    );
    assert!(archive_public_path("...").is_err());
}

#[test]
fn a_download_directory_names_its_cbz_archive_by_the_gallery_id() {
    assert_eq!(cbz_name(7), "7.cbz");
}
