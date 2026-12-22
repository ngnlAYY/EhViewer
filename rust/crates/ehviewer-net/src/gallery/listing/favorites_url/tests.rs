use super::{FavoritesUrlPlan, FavoritesUrlRequest, GallerySite, build};

#[test]
fn maps_all_remote_and_non_remote_category_values_exactly() {
    let mut request = request();
    assert_eq!(
        build(&request).url,
        "https://e-hentai.org/favorites.php?favcat=all"
    );

    request.site = GallerySite::ExHentai;
    request.favorite_category = 3;
    assert_eq!(
        build(&request).url,
        "https://exhentai.org/favorites.php?favcat=3"
    );

    for category in [-3, -2, 10, i32::MAX] {
        request.favorite_category = category;
        assert_eq!(build(&request).url, "https://exhentai.org/favorites.php");
    }
}

#[test]
fn preserves_complete_query_order_and_blank_omission() {
    let mut request = request();
    request.favorite_category = 9;
    request.keyword = Some("cats & dogs".to_owned());
    request.previous = Some("10 & old".to_owned());
    request.next = Some("20".to_owned());
    request.seek = Some("2026-08-03 10:20".to_owned());
    assert_eq!(
        build(&request).url,
        "https://e-hentai.org/favorites.php?favcat=9&f_search=cats+%26+dogs&prev=10+%26+old&next=20&seek=2026-08-03+10%3A20"
    );

    request.keyword = Some("  ".to_owned());
    request.previous = Some("\t".to_owned());
    request.next = Some(String::new());
    request.seek = None;
    assert_eq!(
        build(&request).url,
        "https://e-hentai.org/favorites.php?favcat=9"
    );
}

#[test]
fn form_encodes_special_and_unicode_query_values() {
    let mut request = request();
    request.favorite_category = -2;
    request.keyword = Some("%#?+ / 日本語".to_owned());
    request.previous = Some("before+one".to_owned());
    assert_eq!(
        build(&request).url,
        "https://e-hentai.org/favorites.php?f_search=%25%23%3F%2B+%2F+%E6%97%A5%E6%9C%AC%E8%AA%9E&prev=before%2Bone"
    );
}

#[test]
fn builds_the_planned_url_for_a_keyword_and_next_cursor() {
    let request = FavoritesUrlRequest {
        site: GallerySite::ExHentai,
        favorite_category: 4,
        keyword: Some("translated".to_owned()),
        previous: None,
        next: Some("20".to_owned()),
        seek: None,
    };
    assert_eq!(
        build(&request),
        FavoritesUrlPlan {
            url: "https://exhentai.org/favorites.php?favcat=4&f_search=translated&next=20"
                .to_owned(),
        }
    );
}

fn request() -> FavoritesUrlRequest {
    FavoritesUrlRequest {
        site: GallerySite::Public,
        favorite_category: -1,
        keyword: None,
        previous: None,
        next: None,
        seek: None,
    }
}
