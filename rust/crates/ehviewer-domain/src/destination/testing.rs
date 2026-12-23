//! A [`Links`] for tests.

use super::{GalleryRef, Links, PageRef};

/// Links whose lists are strings: a URL containing `/list` is a list, `g/<gid>/<token>`
/// a detail and `s/<token>/<gid>-<page>` a page; strict matching needs `https://`.
pub struct FakeLinks;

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
