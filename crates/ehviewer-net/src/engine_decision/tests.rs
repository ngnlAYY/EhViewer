use super::*;

#[test]
fn responses_on_the_login_bounce_are_not_logged_in() {
    assert_eq!(response(Some("bounce_login.php")), Response::NotLoggedIn);
    for segment in [
        None,
        Some(""),
        Some("g"),
        Some("Bounce_login.php"),
        Some("bounce_login.php5"),
    ] {
        assert_eq!(response(segment), Response::Parse);
    }
}

#[test]
fn the_original_image_location_decides_the_result() {
    assert_eq!(original_image(None, None), OriginalImage::MissingLocation);
    assert_eq!(
        original_image(None, Some("bounce_login.php")),
        OriginalImage::MissingLocation
    );
    assert_eq!(
        original_image(
            Some("https://forums.e-hentai.org/bounce_login.php?b=d"),
            Some("bounce_login.php")
        ),
        OriginalImage::InsufficientGp
    );
    assert_eq!(
        original_image(Some("https://x.hath.network/h/a/b.jpg"), Some("h")),
        OriginalImage::Location
    );
    assert_eq!(original_image(Some(""), None), OriginalImage::Location);
}

#[test]
fn the_torrent_key_needs_a_member_id() {
    assert_eq!(
        torrent_key_prefix(Some("1234567")).as_deref(),
        Some("1234567x")
    );
    assert_eq!(torrent_key_prefix(None), None);
}

#[test]
fn only_exhentai_archive_lists_read_the_funds() {
    assert!(archive_list_needs_funds(GallerySite::ExHentai));
    assert!(!archive_list_needs_funds(GallerySite::Public));
}

#[test]
fn favorite_categories_are_minus_one_or_zero_to_nine() {
    for valid in [-1, 0, 3, 5, 9] {
        assert_eq!(check_favorite_category(valid), Ok(()));
    }
    for invalid in [-2, 10, i32::MIN, i32::MAX] {
        let error = check_favorite_category(invalid).unwrap_err();
        assert_eq!(error, InvalidCategory(invalid));
        assert_eq!(error.to_string(), format!("Invalid dstCat: {invalid}"));
    }
}

#[test]
fn favorites_added_one_by_one_start_a_second_apart() {
    assert_eq!(FAVORITE_ADD_INTERVAL_MILLIS, 1000);
}
