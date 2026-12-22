use super::*;

#[test]
fn urls_open_a_list_a_detail_or_a_page() {
    assert!(
        SiteLinks
            .list("https://e-hentai.org/?f_search=cat")
            .is_some()
    );
    assert_eq!(
        SiteLinks.detail("https://e-hentai.org/g/1/0123456789/", true),
        Some(GalleryRef {
            gid: 1,
            token: "0123456789".to_owned()
        })
    );
    assert_eq!(
        SiteLinks.page("https://e-hentai.org/s/0123456789/1-3", true),
        Some(PageRef {
            gid: 1,
            token: "0123456789".to_owned(),
            page_index: 2
        })
    );
}

#[test]
fn urls_of_the_other_grammar_are_rejected() {
    assert_eq!(
        SiteLinks.page("https://e-hentai.org/g/1/0123456789/", true),
        None
    );
    assert_eq!(
        SiteLinks.detail("https://e-hentai.org/s/0123456789/1-1", true),
        None
    );
    assert_eq!(SiteLinks.list("not a url"), None);
}

#[test]
fn searches_build_root_lists() {
    let keyword = SiteLinks.keyword_list("cat");
    assert_eq!(keyword.keyword.as_deref(), Some("cat"));
    let image = SiteLinks.image_search_list("abc");
    assert_eq!(image.image_hash.as_deref(), Some("abc"));
}
