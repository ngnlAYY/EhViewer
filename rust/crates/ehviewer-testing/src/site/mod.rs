//! A fake gallery site: previews, the multi-page viewer, reader pages, the API,
//! original images and image hosts.
//!
//! A test routes [`HOSTS`] to one [`Server`](crate::Server) that runs
//! [`Site::handler`].

use std::sync::Arc;

use crate::{Recorded, Reply};

/// Every host the site answers for; `img.test` serves the images.
pub const HOSTS: [&str; 6] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
    "img.test",
];

/// The gallery most tests fetch.
pub const GID: i64 = 42;
/// A second gallery, for tests that need two.
pub const OTHER: i64 = 43;
/// The token of both galleries.
pub const TOKEN: &str = "abcdef1234";

/// The page token of page `index`.
#[must_use]
pub fn ptoken(index: usize) -> String {
    format!("{index:010x}")
}

/// The body of the image of page `index`.
#[must_use]
pub fn image_bytes(index: usize) -> Vec<u8> {
    format!("image-{index}").into_bytes()
}

type ByIndex = Arc<dyn Fn(usize, &Recorded) -> Reply + Send + Sync>;
type Plain = Arc<dyn Fn(&Recorded) -> Reply + Send + Sync>;

/// The routes of the fake site; each field is the reply of one kind of
/// request, and a test replaces the ones it cares about.
#[derive(Clone)]
pub struct Site {
    /// How many pages the galleries have.
    pub pages: usize,
    /// How many of them a preview page lists.
    pub per_preview: usize,
    /// The preview page of an index.
    pub previews: ByIndex,
    /// The multi-page viewer.
    pub viewer: Plain,
    /// The reader page of an index, as HTML.
    pub page: ByIndex,
    /// The `showpage` API reply of an index.
    pub api: ByIndex,
    /// The image of an index.
    pub image: ByIndex,
    /// The original image location of an index.
    pub original: ByIndex,
    /// The original image itself.
    pub original_file: ByIndex,
    /// The `gdata` API reply.
    pub metadata: Plain,
}

impl Site {
    /// A site whose galleries have `pages` pages and whose every request
    /// succeeds.
    #[must_use]
    pub fn new(pages: usize) -> Self {
        let mut site = Self {
            pages,
            per_preview: 4,
            previews: Arc::new(|_, _| Reply::status(500, "")),
            viewer: Arc::new(|_| Reply::status(404, "")),
            page: Arc::new(|index, request| {
                Reply::ok(page_html(
                    index,
                    &format!("http://img.test/img/{}", page_gid(request)),
                ))
            }),
            api: Arc::new(|index, request| {
                Reply::ok(api_json(
                    index,
                    &format!("http://img.test/img/{}", api_gid(request)),
                ))
            }),
            image: Arc::new(|index, _| Reply::ok(image_bytes(index))),
            original: Arc::new(|index, _| {
                Reply::redirect(&format!("http://img.test/orig/{index}.png"))
            }),
            original_file: Arc::new(|index, _| Reply::ok(format!("original-{index}"))),
            metadata: Arc::new(|request| Reply::ok(metadata_json("Filled", api_gid(request)))),
        };
        let (total, per) = (site.pages, site.per_preview);
        site.previews = Arc::new(move |p, request| {
            Reply::ok(preview_html(total, per, p, preview_gid(request)))
        });
        let tokens = (0..pages).map(ptoken).collect::<Vec<_>>();
        site.viewer = Arc::new(move |_| Reply::ok(viewer_html(&tokens)));
        site
    }

    /// The handler a [`Server`](crate::Server) runs.
    pub fn handler(&self) -> impl Fn(&Recorded) -> Reply + Send + Sync + 'static {
        let site = self.clone();
        move |request| site.reply(request)
    }

    fn reply(&self, request: &Recorded) -> Reply {
        let path = request.path();
        let number = |text: &str| {
            text.trim_end_matches(".jpg")
                .trim_end_matches(".png")
                .parse::<usize>()
                .unwrap_or(0)
        };
        if path.starts_with("/g/") {
            let preview = request.query("p");
            (self.previews)(preview, request)
        } else if path.starts_with("/mpv/") {
            (self.viewer)(request)
        } else if let Some(rest) = path.strip_prefix("/s/") {
            let (_, page) = rest.split_once('/').unwrap_or_default();
            let (_, ordinal) = page.split_once('-').unwrap_or_default();
            (self.page)(number(ordinal).saturating_sub(1), request)
        } else if path == "/api.php" {
            let body = request.body_text();
            if body.contains("\"gdata\"") {
                (self.metadata)(request)
            } else {
                let page = body
                    .split("\"page\":")
                    .nth(1)
                    .and_then(|rest| rest.split([',', '}']).next())
                    .and_then(|digits| digits.parse::<usize>().ok())
                    .unwrap_or(1);
                (self.api)(page - 1, request)
            }
        } else if let Some(name) = path.strip_prefix("/img/") {
            (self.image)(number(name.rsplit('/').next().unwrap_or_default()), request)
        } else if let Some(rest) = path.strip_prefix("/fullimg/") {
            (self.original)(number(rest.split('/').next().unwrap_or_default()), request)
        } else if let Some(name) = path.strip_prefix("/orig/") {
            (self.original_file)(number(name), request)
        } else {
            Reply::status(404, "")
        }
    }
}

/// The gallery a preview page request names: `/g/<gid>/<token>/`.
fn preview_gid(request: &Recorded) -> i64 {
    request
        .path()
        .split('/')
        .nth(2)
        .and_then(|gid| gid.parse().ok())
        .unwrap_or(GID)
}

/// The gallery a reader page request names: `/s/<token>/<gid>-<n>`.
fn page_gid(request: &Recorded) -> i64 {
    request
        .path()
        .rsplit('/')
        .next()
        .and_then(|last| last.split_once('-'))
        .and_then(|(gid, _)| gid.parse().ok())
        .unwrap_or(GID)
}

/// The gallery an API request names, as `"gid":<n>` or `[[<n>,"token"]]`.
fn api_gid(request: &Recorded) -> i64 {
    let body = request.body_text();
    let digits = |text: &str| -> Option<i64> {
        let end = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        text[..end].parse().ok()
    };
    body.split("\"gid\":")
        .nth(1)
        .and_then(digits)
        .or_else(|| body.split("[[").nth(1).and_then(digits))
        .unwrap_or(GID)
}

/// The preview page `page` of a gallery of `total` pages, `per` to a page.
#[must_use]
pub fn preview_html(total: usize, per: usize, page: usize, gid: i64) -> String {
    let pages: Vec<String> = ((page * per)..total.min((page + 1) * per))
        .map(|index| {
            format!(
                "<a href=\"https://e-hentai.org/s/{}/{gid}-{number}\"><div title=\"Page {number}\" style=\"width:100px;height:150px;background:url(https://img.example/{index}.jpg)\"></div></a>",
                ptoken(index),
                number = index + 1,
            )
        })
        .collect();
    format!(
        "<!doctype html><html><body><div id=\"gdd\"><table><tr><td class=\"gdt1\">Length:</td><td class=\"gdt2\">{total} pages</td></tr></table></div><div id=\"gdt\">{}</div></body></html>",
        pages.concat()
    )
}

/// The multi-page viewer that lists `tokens`.
#[must_use]
pub fn viewer_html(tokens: &[String]) -> String {
    let rows: Vec<String> = tokens
        .iter()
        .map(|token| format!("{{\"k\":\"{token}\"}}"))
        .collect();
    format!(
        "<html><body><script>var imagelist = [{}];</script></body></html>",
        rows.join(",")
    )
}

/// A reader page whose image is `<images>/<index>.jpg`.
#[must_use]
pub fn page_html(index: usize, images: &str) -> String {
    page_markup(index, &format!("{images}/{index}.jpg"))
}

/// A reader page whose image is `image_url`.
#[must_use]
pub fn page_markup(index: usize, image_url: &str) -> String {
    format!(
        "<html><body><script>var showkey=\"show{index}\";</script><img src=\"{image_url}\" style=\"width:1px\"><a onclick=\"return nl('skip{index}')\">retry</a><a href=\"http://img.test/fullimg/{index}/orig.png\">original</a></body></html>"
    )
}

/// A `showpage` reply whose image is `<images>/<index>.jpg`.
#[must_use]
pub fn api_json(index: usize, images: &str) -> String {
    api_markup(index, &format!("{images}/{index}.jpg"))
}

/// A `showpage` reply whose image is `image_url`.
#[must_use]
pub fn api_markup(index: usize, image_url: &str) -> String {
    format!(
        "{{\"i\":\"<img src=\\\"{image_url}\\\" style=\\\"width:1px\\\"><a onclick=\\\"return nl('skip{index}')\\\">retry</a><a href=\\\"http://img.test/fullimg/{index}/orig.png\\\">original</a>\",\"s\":\"var showkey=\\\"show{index}\\\";\"}}"
    )
}

/// A `gdata` reply that titles the gallery `gid` `title`.
#[must_use]
pub fn metadata_json(title: &str, gid: i64) -> String {
    format!(
        "{{\"gmetadata\":[{{\"gid\":{gid},\"title\":\"{title}\",\"title_jpn\":\"\",\"category\":\"Misc\",\"thumb\":\"https://ehgt.org/key.jpg\",\"uploader\":null,\"posted\":\"1\",\"filecount\":\"3\",\"rating\":\"4.5\",\"tags\":[\"language:english\"]}}]}}"
    )
}
