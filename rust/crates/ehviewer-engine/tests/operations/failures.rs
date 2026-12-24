//! The failure classification, applied to every operation that reads a page.

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_domain::session::{Failure, GallerySite};
use ehviewer_engine::{Engine, Error};
use ehviewer_http::ApiKey;
use ehviewer_http::{CookieJar, Credentials};
use ehviewer_net::gallery::list;
use ehviewer_testing::{Recorded, Reply, Server};

use crate::support::{EX, PUBLIC, engine_for, fixture};

const GALLERY: &str = "https://e-hentai.org/g/42/0123456789/";
const HTML: &str = "<!doctype html><html><body>x</body></html>";

#[derive(Clone, Copy, Debug)]
enum Op {
    SignIn,
    Profile,
    UserConfig,
    ImageLimits,
    ResetImageLimits,
    News,
    GalleryList,
    GalleryDetail,
    Previews,
    Favorites,
    FavoriteNote,
    FillGalleryList,
    ModifyFavorites,
    Comment,
    Rate,
    VoteComment,
    VoteTag,
    PageTokens,
    GalleryPage,
    GalleryPageApi,
    GalleryToken,
    TorrentList,
    TorrentKey,
    ArchiveList,
    ArchiveDownload,
    Versions,
}

use Op::*;

const ALL: [Op; 26] = [
    SignIn,
    Profile,
    UserConfig,
    ImageLimits,
    ResetImageLimits,
    News,
    GalleryList,
    GalleryDetail,
    Previews,
    Favorites,
    FavoriteNote,
    FillGalleryList,
    ModifyFavorites,
    Comment,
    Rate,
    VoteComment,
    VoteTag,
    PageTokens,
    GalleryPage,
    GalleryPageApi,
    GalleryToken,
    TorrentList,
    TorrentKey,
    ArchiveList,
    ArchiveDownload,
    Versions,
];

impl Op {
    /// Whether the operation's first request is a `GET`, whose redirects are
    /// followed.
    fn gets(self) -> bool {
        !matches!(
            self,
            SignIn
                | ResetImageLimits
                | FillGalleryList
                | ModifyFavorites
                | Comment
                | Rate
                | VoteComment
                | VoteTag
                | GalleryPageApi
                | GalleryToken
                | ArchiveDownload
                | Versions
        )
    }

    /// Whether the operation changes something from the answered page, so
    /// that a bad status fails it whatever the page.
    fn changes(self) -> bool {
        matches!(self, ResetImageLimits | ArchiveDownload)
    }

    fn accepts_plain_page(self) -> bool {
        matches!(
            self,
            UserConfig | ResetImageLimits | News | TorrentList | ArchiveDownload
        )
    }
}

fn summary() -> GalleryItemSummary {
    list::parse(&fixture("gallery_list.html"))
        .unwrap()
        .items
        .remove(0)
}

async fn run(engine: &Engine, op: Op) -> Result<(), Error> {
    let key = ApiKey::new(1, "key");
    match op {
        SignIn => engine.sign_in(&Credentials::new("u", "p")).await.map(drop),
        Profile => engine.profile().await.map(drop),
        UserConfig => engine.user_config(PUBLIC).await.map(drop),
        ImageLimits => engine.image_limits().await.map(drop),
        ResetImageLimits => engine.reset_image_limits().await,
        News => engine.news(true).await.map(drop),
        GalleryList => engine.gallery_list(PUBLIC, GALLERY).await.map(drop),
        GalleryDetail => engine.gallery_detail(PUBLIC, GALLERY).await.map(drop),
        Previews => engine.previews(PUBLIC, GALLERY).await.map(drop),
        Favorites => engine.favorites(PUBLIC, GALLERY).await.map(drop),
        FavoriteNote => engine
            .favorite_note(PUBLIC, 42, "0123456789")
            .await
            .map(drop),
        FillGalleryList => {
            let mut galleries = [summary()];
            engine
                .fill_gallery_list(PUBLIC, &mut galleries, None, |_| String::new())
                .await
        }
        ModifyFavorites => engine.modify_favorites(PUBLIC, &[1], 0, 1).await.map(drop),
        Comment => engine
            .comment_gallery(PUBLIC, GALLERY, "c", None)
            .await
            .map(drop),
        Rate => engine
            .rate_gallery(PUBLIC, &key, 42, "0123456789", 4.0)
            .await
            .map(drop),
        VoteComment => engine
            .vote_comment(PUBLIC, &key, 42, "0123456789", 1, 1)
            .await
            .map(drop),
        VoteTag => engine
            .vote_tag(PUBLIC, &key, 42, "0123456789", "a:b", 1)
            .await
            .map(drop),
        PageTokens => engine.page_tokens(PUBLIC, 42, "0123456789").await.map(drop),
        GalleryPage => engine
            .gallery_page(PUBLIC, GALLERY, 42, "0123456789")
            .await
            .map(drop),
        GalleryPageApi => engine
            .gallery_page_api(PUBLIC, 42, 0, "0123456789", None, None)
            .await
            .map(drop),
        GalleryToken => engine
            .gallery_token(PUBLIC, 42, "0123456789", 0)
            .await
            .map(drop),
        TorrentList => engine
            .torrent_list(PUBLIC, 42, "0123456789")
            .await
            .map(drop),
        TorrentKey => engine.torrent_key().await.map(drop),
        ArchiveList => engine
            .archive_list(PUBLIC, 42, "0123456789")
            .await
            .map(drop),
        ArchiveDownload => engine
            .archive_download(PUBLIC, 42, "0123456789", "org", true)
            .await
            .map(drop),
        Versions => engine
            .versions(
                PUBLIC,
                &[VersionKey {
                    gallery_id: 42,
                    token: "0123456789".to_owned(),
                }],
            )
            .await
            .map(drop),
    }
}

fn signed_in(server: &Server) -> Engine {
    let (engine, jar) = engine_for(server);
    jar.store(&"https://e-hentai.org/".parse().unwrap(), "ipb_member_id=1");
    engine
}

async fn every_operation(
    handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static,
    only_gets: bool,
    check: impl Fn(Op, Result<(), Error>),
) {
    let server = Server::start(handler).await;
    let engine = signed_in(&server);
    for op in ALL {
        if only_gets && !op.gets() {
            continue;
        }
        check(op, run(&engine, op).await);
    }
}

#[tokio::test]
async fn a_cloudflare_challenge_is_reported_before_anything_else() {
    every_operation(
        |_| Reply::status(403, HTML).with("cf-mitigated", "challenge"),
        false,
        |op, result| match result {
            Ok(()) => assert!(op.accepts_plain_page() && !op.changes(), "{op:?}"),
            Err(Error::CloudflareChallenge) => {
                assert!(!op.accepts_plain_page() || op.changes(), "{op:?}");
            }
            Err(error) => panic!("{op:?}: {error:?}"),
        },
    )
    .await;
}

#[tokio::test]
async fn a_cloudflare_challenge_wins_over_an_empty_body() {
    every_operation(
        |_| Reply::status(403, "").with("cf-mitigated", "challenge"),
        false,
        |op, result| {
            assert!(
                matches!(result, Err(Error::CloudflareChallenge)),
                "{op:?}: {result:?}"
            );
        },
    )
    .await;
}

#[tokio::test]
async fn an_empty_response_is_an_ip_ban() {
    every_operation(
        |_| Reply::ok(""),
        false,
        |op, result| {
            assert!(
                matches!(result, Err(Error::EmptyResponse(GallerySite::Public))),
                "{op:?}: {result:?}"
            );
        },
    )
    .await;
}

#[tokio::test]
async fn an_empty_response_of_exhentai_is_the_sad_panda() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (engine, _) = engine_for(&server);
    let result = engine.gallery_list(EX, "https://exhentai.org/").await;
    assert!(matches!(
        result,
        Err(Error::EmptyResponse(GallerySite::ExHentai))
    ));
    let result = engine
        .rate_gallery(EX, &ApiKey::new(1, "k"), 1, "0123456789", 1.0)
        .await;
    assert!(matches!(
        result,
        Err(Error::EmptyResponse(GallerySite::Public))
    ));
}

#[tokio::test]
async fn a_bad_status_with_an_unparsable_page_is_the_status() {
    every_operation(
        |_| Reply::status(503, HTML),
        false,
        |op, result| {
            if op.accepts_plain_page() && !op.changes() {
                assert!(result.is_ok(), "{op:?}: {result:?}");
            } else {
                assert!(
                    matches!(result, Err(Error::HttpStatus(503))),
                    "{op:?}: {result:?}"
                );
            }
        },
    )
    .await;
}

#[tokio::test]
async fn a_good_status_with_an_unparsable_page_is_the_parsers_failure() {
    every_operation(
        |_| Reply::ok(HTML),
        false,
        |op, result| match result {
            Ok(()) => assert!(op.accepts_plain_page(), "{op:?}"),
            Err(
                Error::Failure(Failure::Other(_) | Failure::NeedLogin | Failure::NoHits)
                | Error::ParseFailure,
            ) => assert!(!op.accepts_plain_page(), "{op:?}"),
            Err(error) => panic!("{op:?}: {error:?}"),
        },
    )
    .await;
}

#[tokio::test]
async fn a_body_that_is_not_utf8_is_a_parse_failure() {
    every_operation(
        |_| Reply::ok([0xff, 0xfe, b'<']),
        false,
        |op, result| {
            assert!(
                matches!(result, Err(Error::ParseFailure)),
                "{op:?}: {result:?}"
            );
        },
    )
    .await;
}

#[tokio::test]
async fn a_page_that_lands_on_the_login_bounce_needs_a_login() {
    every_operation(
        |request| match request.path() {
            "/bounce_login.php" => Reply::ok("log in"),
            _ => Reply::redirect("/bounce_login.php"),
        },
        true,
        |op, result| match result {
            Err(Error::Failure(Failure::NeedLogin)) => {}
            other => panic!("{op:?}: {other:?}"),
        },
    )
    .await;
}

#[tokio::test]
async fn a_post_redirect_is_returned_and_its_empty_body_is_an_ip_ban() {
    every_operation(
        |_| Reply::redirect("/"),
        false,
        |op, result| {
            if !op.gets() && !matches!(op, Comment) {
                assert!(
                    matches!(result, Err(Error::EmptyResponse(GallerySite::Public))),
                    "{op:?}: {result:?}"
                );
            }
        },
    )
    .await;
}

#[tokio::test]
async fn a_post_redirected_to_the_login_bounce_needs_a_login() {
    every_operation(
        |_| Reply::redirect("https://forums.e-hentai.org/bounce_login.php?b=d"),
        false,
        |op, result| {
            // The page read after a comment follows the redirect.
            if !op.gets() && !matches!(op, Comment) {
                assert!(
                    matches!(result, Err(Error::Failure(Failure::NeedLogin))),
                    "{op:?}: {result:?}"
                );
            }
        },
    )
    .await;
}

#[tokio::test]
async fn transport_failures_are_not_classified() {
    let engine = crate::support::unreachable_engine();
    for op in ALL {
        if matches!(op, TorrentKey) {
            continue;
        }
        let result = run(&engine, op).await;
        assert!(matches!(result, Err(Error::Http(_))), "{op:?}: {result:?}");
    }
}

#[derive(Default)]
struct Recorder(std::sync::Mutex<Vec<(String, Vec<u8>)>>);

impl ehviewer_engine::ParseErrorSink for Recorder {
    fn record(&self, cause: &str, body: &[u8]) {
        self.0
            .lock()
            .unwrap()
            .push((cause.to_owned(), body.to_vec()));
    }
}

#[tokio::test]
async fn a_page_that_fails_to_parse_is_recorded_with_its_body() {
    let (engine, _server) = crate::support::serving(HTML).await;
    let recorder = std::sync::Arc::new(Recorder::default());
    engine.set_parse_error_sink(recorder.clone());
    let result = engine.favorite_note(PUBLIC, 42, "0123456789").await;
    assert!(matches!(result, Err(Error::ParseFailure)), "{result:?}");
    let saved = recorder.0.lock().unwrap();
    assert_eq!(saved.len(), 1);
    assert_ne!(saved[0].0, "");
    assert_eq!(saved[0].1, HTML.as_bytes());
}

#[tokio::test]
async fn a_body_that_is_not_text_is_recorded_as_received() {
    let (engine, _server) = crate::support::serving([0xff, 0xfe, b'<']).await;
    let recorder = std::sync::Arc::new(Recorder::default());
    engine.set_parse_error_sink(recorder.clone());
    let result = engine.favorite_note(PUBLIC, 42, "0123456789").await;
    assert!(matches!(result, Err(Error::ParseFailure)), "{result:?}");
    assert_eq!(recorder.0.lock().unwrap()[0].1, [0xff, 0xfe, b'<']);
}
