use super::{
    Destination, DrawerIcon, DrawerItem, GalleryRef, Links, PageRef, Screen, url_destination,
};

struct FakeLinks;

impl Links for FakeLinks {
    type List = String;

    fn list(&self, url: &str) -> Option<String> {
        url.contains("/list").then(|| url.to_owned())
    }

    fn detail(&self, url: &str, strict: bool) -> Option<GalleryRef> {
        if strict && !url.starts_with("https://") {
            return None;
        }
        let rest = &url[url.find("g/")? + 2..];
        let mut parts = rest.split('/');
        let gid = parts.next()?.parse().ok()?;
        let token = parts.next()?.get(..10)?.to_owned();
        Some(GalleryRef { gid, token })
    }

    fn page(&self, url: &str, strict: bool) -> Option<PageRef> {
        if strict && !url.starts_with("https://") {
            return None;
        }
        let rest = &url[url.find("s/")? + 2..];
        let (token, numbers) = rest.split_once('/')?;
        let (gid, page) = numbers.split_once('-')?;
        Some(PageRef {
            gid: gid.parse().ok()?,
            token: token.to_owned(),
            page_index: page.parse::<i32>().ok()? - 1,
        })
    }

    fn keyword_list(&self, keyword: &str) -> String {
        format!("keyword:{keyword}")
    }

    fn image_search_list(&self, hash: &str) -> String {
        format!("image:{hash}")
    }
}

#[test]
fn the_drawer_lists_eight_items_in_order_each_with_its_screen_and_icon() {
    let screens = DrawerItem::ALL.map(DrawerItem::screen);
    assert_eq!(
        screens,
        [
            Screen::HomePage,
            Screen::Subscription,
            Screen::Whatshot,
            Screen::Toplist,
            Screen::Favourites,
            Screen::History,
            Screen::Downloads,
            Screen::Settings,
        ]
    );
    assert_eq!(
        DrawerItem::ALL.map(DrawerItem::icon),
        [
            DrawerIcon::Home,
            DrawerIcon::Subscriptions,
            DrawerIcon::Whatshot,
            DrawerIcon::FormatListNumbered,
            DrawerIcon::Favorite,
            DrawerIcon::History,
            DrawerIcon::Download,
            DrawerIcon::Settings,
        ]
    );
    for item in DrawerItem::ALL {
        assert_eq!(item.destination::<()>().screen(), item.screen());
        assert_eq!(DrawerItem::selected(item.screen()), Some(item));
    }
}

#[test]
fn the_launch_page_indexes_the_drawer_items() {
    assert_eq!(DrawerItem::from_launch_page(0), Some(DrawerItem::HomePage));
    assert_eq!(DrawerItem::from_launch_page(7), Some(DrawerItem::Settings));
    assert_eq!(DrawerItem::from_launch_page(8), None);
    assert_eq!(DrawerItem::from_launch_page(-1), None);
}

#[test]
fn destinations_report_their_screens() {
    assert_eq!(Destination::<()>::SignIn.screen(), Screen::SignIn);
    assert_eq!(
        Destination::<()>::WebViewSignIn.screen(),
        Screen::WebViewSignIn
    );
    assert_eq!(Destination::GalleryList(()).screen(), Screen::GalleryList);
    assert_eq!(
        Destination::<()>::GalleryDetail {
            gid: 1,
            token: String::new(),
            page: 0
        }
        .screen(),
        Screen::GalleryDetail
    );
    assert_eq!(
        Destination::<()>::GalleryComments { gid: 1 }.screen(),
        Screen::GalleryComments
    );
    assert_eq!(
        Destination::<()>::Progress {
            gid: 1,
            page_token: String::new(),
            page_index: 0
        }
        .screen(),
        Screen::Progress
    );
    assert_eq!(
        Destination::<()>::Reader {
            gid: 1,
            token: "t".to_owned(),
            page: -1,
        }
        .screen(),
        Screen::Reader
    );
    assert_eq!(
        Destination::<()>::ReaderArchive {
            source: String::new()
        }
        .screen(),
        Screen::Reader
    );
    assert_eq!(
        Destination::<()>::DownloadSettings.screen(),
        Screen::DownloadSettings
    );
    for (destination, screen) in [
        (Destination::<()>::EhSettings, Screen::EhSettings),
        (Destination::PrivacySettings, Screen::PrivacySettings),
        (Destination::AdvancedSettings, Screen::AdvancedSettings),
        (Destination::AboutSettings, Screen::AboutSettings),
        (Destination::Filter, Screen::Filter),
        (Destination::MyTags, Screen::MyTags),
        (Destination::UserConfig, Screen::UserConfig),
        (Destination::Licenses, Screen::Licenses),
    ] {
        assert_eq!(destination.screen(), screen);
    }
    assert_eq!(DrawerItem::selected(Screen::Reader), None);
}

#[test]
fn a_url_opens_a_list_before_a_detail_before_a_reader_page() {
    let url = |url| url_destination(&FakeLinks, url);
    assert_eq!(
        url("https://x/list/g/1/aaaaaaaaaa"),
        Some(Destination::GalleryList(
            "https://x/list/g/1/aaaaaaaaaa".to_owned()
        ))
    );
    assert_eq!(
        url("https://x/g/1/aaaaaaaaaa s/bbbbbbbbbb/1-5"),
        Some(Destination::GalleryDetail {
            gid: 1,
            token: "aaaaaaaaaa".to_owned(),
            page: 0
        })
    );
    assert_eq!(
        url("https://x/s/bbbbbbbbbb/2-5"),
        Some(Destination::Progress {
            gid: 2,
            page_token: "bbbbbbbbbb".to_owned(),
            page_index: 4
        })
    );
}

#[test]
fn an_empty_or_unknown_url_opens_nothing() {
    assert_eq!(url_destination(&FakeLinks, ""), None);
    assert_eq!(url_destination(&FakeLinks, "https://x/other"), None);
    assert_eq!(url_destination(&FakeLinks, "g/1/aaaaaaaaaa"), None);
}
