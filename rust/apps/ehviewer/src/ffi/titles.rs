//! The titles of the stack entries.

use ehviewer_i18n::{Catalog, Locale};

use super::tests::{running, signed_in, tags, until};
use super::{Destination, ListQuery, Phase};

fn catalog(tag: &str) -> Catalog {
    Catalog::new(Locale::resolve(&tags(&[tag])))
}

fn query() -> ListQuery {
    ListQuery {
        mode: 0,
        previous: None,
        next: None,
        seek: None,
        range: 0,
        category: -1,
        keyword: Some("tag".to_owned()),
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    }
}

fn titled() -> Vec<(Destination, &'static str, &'static str)> {
    vec![
        (Destination::SignIn, "Sign in", "登录"),
        (Destination::HomePage, "Homepage", "主页"),
        (Destination::Subscription, "Subscription", "订阅"),
        (Destination::Whatshot, "What's hot", "热门"),
        (Destination::Toplist, "Toplist", "排行"),
        (Destination::Favourites, "Favourite", "收藏"),
        (Destination::History, "History", "历史"),
        (Destination::Downloads, "Downloads", "下载"),
        (Destination::Settings, "Settings", "设置"),
        (Destination::DownloadSettings, "Download", "下载"),
        (Destination::EhSettings, "EH", "EH"),
        (Destination::PrivacySettings, "Privacy", "隐私"),
        (Destination::AdvancedSettings, "Advanced", "高级"),
        (Destination::AboutSettings, "About", "关于"),
        (Destination::Filter, "Blockers", "屏蔽列表"),
        (Destination::MyTags, "My tags", "我的标签"),
        (Destination::UserConfig, "EHentai settings", "EHentai 设置"),
        (Destination::Licenses, "License", "许可证"),
        (Destination::ImageSearch, "Image search", "图片搜索"),
        (
            Destination::GalleryComments { gid: 1 },
            "Gallery Comments",
            "画廊评论",
        ),
    ]
}

#[test]
fn a_destination_is_titled_in_the_locale() {
    let (english, chinese) = (catalog("en-US"), catalog("zh-CN"));
    for (destination, en, zh) in titled() {
        assert_eq!(destination.title(english), en, "{destination:?}");
        assert_eq!(destination.title(chinese), zh, "{destination:?}");
    }
    assert_eq!(
        Destination::WebViewSignIn.title(english),
        english.text(ehviewer_i18n::Str::SignInViaWebview)
    );
}

#[test]
fn the_screens_that_name_their_content_have_no_title() {
    let untitled = [
        Destination::GalleryList { query: query() },
        Destination::GalleryDetail {
            gid: 1,
            token: "t".to_owned(),
            page: 0,
        },
        Destination::Progress {
            gid: 1,
            page_token: "p".to_owned(),
            page_index: 0,
        },
        Destination::Reader {
            gid: 1,
            token: "t".to_owned(),
            page: 0,
        },
        Destination::ReaderArchive {
            source: "a".to_owned(),
        },
    ];
    for destination in untitled {
        assert_eq!(destination.title(catalog("en-US")), "", "{destination:?}");
    }
}

#[test]
fn the_stack_entries_carry_their_title_in_the_shells_locale() {
    let (shell, notices) = running(&["zh-Hans-CN"], None, signed_in);
    let snapshot = until(&shell, &notices, |snapshot| {
        snapshot.phase == Phase::Ready && !snapshot.stack.is_empty()
    });
    assert_eq!(snapshot.stack[0].destination, Destination::HomePage);
    assert_eq!(snapshot.stack[0].title, "主页");
    shell.set_locales(tags(&["en-US"]));
    let snapshot = until(&shell, &notices, |snapshot| snapshot.locale == "en-US");
    assert_eq!(snapshot.stack[0].title, "Homepage");
}
