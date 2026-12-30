use super::{GalleryListMode, GalleryListUrlPlan, GalleryListUrlRequest, GallerySite, build};
use crate::Error;

#[test]
fn normal_mode_preserves_guest_category_search_and_parameter_order() {
    let mut request = normal_request();
    request.signed_in = false;
    request.keyword = Some("cats & dogs".to_owned());
    request.language_tag = Some("language:english".to_owned());
    request.previous = Some("  ".to_owned());
    request.next = Some("20-1".to_owned());
    request.seek = Some("2026-08-03 10:20".to_owned());
    request.range = 15;
    request.advanced_search = 1 | 2 | 4 | 8 | 16;
    request.minimum_rating = 4;
    request.page_from = 10;
    request.page_to = 200;

    assert_eq!(
        build(&request)
            .expect("a complete normal request should build")
            .url,
        "https://e-hentai.org/?f_cats=767&f_search=language%3Aenglish+cats+%26+dogs&next=20-1&seek=2026-08-03+10%3A20&range=15&advsearch=1&f_sh=on&f_sto=on&f_sfl=on&f_sfu=on&f_sft=on&f_srdd=4&f_spf=10&f_spt=200"
    );

    request.signed_in = true;
    request.category = 1;
    assert!(
        build(&request)
            .expect("a signed-in category request should build")
            .url
            .starts_with("https://e-hentai.org/?f_cats=1022&")
    );
}

#[test]
fn language_prefix_matches_empty_and_explicit_operator_rules() {
    let mut request = normal_request();
    request.site = GallerySite::ExHentai;
    request.language_tag = Some("language:chinese".to_owned());
    request.keyword = Some(String::new());
    assert_eq!(
        build(&request)
            .expect("a language-only query should build")
            .url,
        "https://exhentai.org/?f_search=language%3Achinese"
    );

    for keyword in ["gid:12", "l:chinese", "language:chinese"] {
        request.keyword = Some(keyword.to_owned());
        assert_eq!(
            build(&request)
                .expect("an explicit operator should build")
                .url,
            format!(
                "https://exhentai.org/?f_search={}",
                keyword.replace(':', "%3A")
            )
        );
    }

    request.keyword = Some("   ".to_owned());
    request.language_tag = None;
    assert_eq!(
        build(&request)
            .expect("a blank query should be omitted")
            .url,
        "https://exhentai.org/"
    );
}

#[test]
fn category_base_cases_preserve_signed_in_and_guest_rules() {
    let mut request = normal_request();
    assert_eq!(
        build(&request)
            .expect("the signed-in default should build")
            .url,
        "https://e-hentai.org/"
    );

    request.category = 0;
    assert_eq!(
        build(&request)
            .expect("a signed-in zero category should build")
            .url,
        "https://e-hentai.org/"
    );

    request.signed_in = false;
    request.category = 5;
    assert_eq!(
        build(&request)
            .expect("a positive guest category should build")
            .url,
        "https://e-hentai.org/?f_cats=1018"
    );
}

#[test]
fn named_catalog_navigation_preserves_all_fields_and_order() {
    let mut request = normal_request();
    request.mode = GalleryListMode::Uploader;
    request.keyword = Some("alice".to_owned());
    request.previous = Some("10 & old".to_owned());
    request.next = Some("20".to_owned());
    request.seek = Some("2026-08-03".to_owned());
    request.range = 8;
    assert_eq!(
        build(&request)
            .expect("complete uploader navigation should build")
            .url,
        "https://e-hentai.org/uploader/alice?prev=10+%26+old&next=20&seek=2026-08-03&range=8"
    );

    request.mode = GalleryListMode::Tag;
    request.keyword = Some("female:full color".to_owned());
    request.previous = Some("\t".to_owned());
    request.next = Some(String::new());
    request.seek = Some(" ".to_owned());
    request.range = -1;
    assert_eq!(
        build(&request)
            .expect("blank navigation fields should be omitted")
            .url,
        "https://e-hentai.org/tag/female:full%20color"
    );
}

#[test]
fn query_values_use_form_encoding_without_changing_field_order() {
    let mut request = normal_request();
    request.keyword = Some("%#?+ / 日本語".to_owned());
    request.previous = Some("before+one".to_owned());
    assert_eq!(
        build(&request)
            .expect("special search characters should encode")
            .url,
        "https://e-hentai.org/?f_search=%25%23%3F%2B+%2F+%E6%97%A5%E6%9C%AC%E8%AA%9E&prev=before%2Bone"
    );

    request.mode = GalleryListMode::ImageSearch;
    request.image_hash = Some("ab+/=%?# 日本語".to_owned());
    assert_eq!(
        build(&request)
            .expect("special hash characters should encode")
            .url,
        "https://e-hentai.org/?f_shash=ab%2B%2F%3D%25%3F%23+%E6%97%A5%E6%9C%AC%E8%AA%9E"
    );
}

#[test]
fn special_modes_preserve_site_path_encoding_and_toplist_host() {
    let mut request = normal_request();
    request.site = GallerySite::ExHentai;
    request.mode = GalleryListMode::Subscription;
    request.category = 0;
    assert_eq!(
        build(&request)
            .expect("a subscription URL should build")
            .url,
        "https://exhentai.org/watched"
    );

    request.mode = GalleryListMode::Uploader;
    request.keyword = Some("artist/name + 日本語".to_owned());
    request.next = Some("30".to_owned());
    assert_eq!(
        build(&request).expect("an uploader URL should build").url,
        "https://exhentai.org/uploader/artist%2Fname%20+%20%E6%97%A5%E6%9C%AC%E8%AA%9E?next=30"
    );

    request.mode = GalleryListMode::Tag;
    request.keyword = Some(String::new());
    request.next = None;
    assert_eq!(
        build(&request).expect("an empty tag segment is valid").url,
        "https://exhentai.org/tag/"
    );

    request.mode = GalleryListMode::WhatsHot;
    assert_eq!(
        build(&request).expect("a popular URL should build").url,
        "https://exhentai.org/popular"
    );

    request.mode = GalleryListMode::ImageSearch;
    request.image_hash = Some(String::new());
    assert_eq!(
        build(&request).expect("an empty image hash is valid").url,
        "https://exhentai.org/?f_shash="
    );

    request.mode = GalleryListMode::Toplist;
    request.keyword = Some("15".to_owned());
    request.seek = Some("2".to_owned());
    assert_eq!(
        build(&request).expect("a toplist URL should build").url,
        "https://e-hentai.org/toplist.php?tl=15&p=2"
    );
}

#[test]
fn required_values_return_sanitized_errors() {
    let mut request = normal_request();
    request.mode = GalleryListMode::Uploader;
    assert_eq!(
        build(&request),
        Err(Error::Other(
            "gallery-list URL keyword is missing".to_owned()
        ))
    );
    request.mode = GalleryListMode::Tag;
    assert_eq!(
        build(&request),
        Err(Error::Other(
            "gallery-list URL keyword is missing".to_owned()
        ))
    );
    request.mode = GalleryListMode::Toplist;
    assert_eq!(
        build(&request),
        Err(Error::Other(
            "gallery-list toplist value is missing".to_owned()
        ))
    );
    request.mode = GalleryListMode::ImageSearch;
    assert_eq!(
        build(&request),
        Err(Error::Other(
            "gallery-list image-search hash is missing".to_owned()
        ))
    );
}

#[test]
fn tag_mode_builds_the_tag_path_on_the_restricted_site() {
    let mut request = normal_request();
    request.site = GallerySite::ExHentai;
    request.mode = GalleryListMode::Tag;
    request.keyword = Some("artist:alice".to_owned());
    assert_eq!(
        build(&request),
        Ok(GalleryListUrlPlan {
            url: "https://exhentai.org/tag/artist:alice".to_owned(),
        })
    );
}

#[test]
fn disabled_advanced_options_stay_off_beside_a_rating() {
    let mut request = normal_request();
    request.advanced_search = -1;
    request.minimum_rating = 3;
    assert_eq!(
        build(&request)
            .expect("a rating-only search should build")
            .url,
        "https://e-hentai.org/?advsearch=1&f_srdd=3"
    );
}

fn normal_request() -> GalleryListUrlRequest {
    GalleryListUrlRequest {
        site: GallerySite::Public,
        signed_in: true,
        mode: GalleryListMode::Normal,
        previous: None,
        next: None,
        seek: None,
        range: 0,
        category: -1,
        keyword: None,
        image_hash: None,
        language_tag: None,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    }
}
