//! The fetch of one page: the transitions of
//! `ehviewer_domain::reader::fetch`, executed against the site.

use std::sync::Arc;

use ehviewer_domain::contracts::ReaderPage;
use ehviewer_domain::download_files::expected_image_hash;
use ehviewer_domain::reader::fetch::{
    ReaderFetchAction as Action, ReaderFetchErrorSource as ErrorSource,
    ReaderFetchEvent as FetchEvent, ReaderFetchImageFailure as ImageFailure,
    ReaderFetchImageTarget as Target, ReaderFetchPageSource as PageSource,
    ReaderFetchPhase as Phase, ReaderFetchPlan, ReaderFetchState, plan_reader_fetch,
};
use ehviewer_domain::reader_policy::{is_quota_placeholder, speed_kib_per_second};
use ehviewer_net::exchange::{Method, Plan};
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::request::{Navigation, navigation_url};
use sha1::{Digest, Sha1};

use super::Queen;
use super::cancel::{Cancel, Reason};
use super::job::Request;
use crate::den::extension_of;
use crate::error::{Failure, PageError};
use crate::event::{Event, PageState};
use crate::speed::Body;
use ehviewer_i18n::Str;

/// The message of a page the site reports as not existing.
const INVALID_PAGE: &str = "Invalid page.";

/// Fetches page `index` and publishes its state.
///
/// # Errors
/// The reason the job was cancelled.
pub(super) async fn run(
    queen: &Queen,
    index: usize,
    request: Request,
    cancel: &Cancel,
) -> Result<(), Reason> {
    let original = queen.live().download_original || request.original;
    let initial = ReaderFetchState::initial(request.force, request.skip_hath, original);
    let start = step(initial, FetchEvent::Start);
    let (state, p_token, previous) = match bootstrap(queen, index, cancel, start).await? {
        Bootstrap::Done => return Ok(()),
        Bootstrap::Tokens(state, p_token, previous) => (state, p_token, previous),
    };
    let show_key_available = cancel.run(queen.show_key.lock()).await?.is_some();
    let mut attempt = Attempt {
        queen,
        index,
        cancel,
        p_token,
        previous,
        skip_hath_key: None,
        origin_url: None,
        image_url: None,
        resolved: None,
        error: None,
        failure: None,
    };
    let mut plan = step(state, FetchEvent::TokensReady { show_key_available });
    loop {
        let phase = plan.state.phase;
        let mut next = None;
        let mut preapplied = false;
        for action in &plan.actions {
            match *action {
                Action::CheckCache | Action::AcquireTokens => {
                    unreachable!("the bootstrap actions run under the token lock")
                }
                Action::SetDownloading => {
                    queen.update_page_state(index, PageState::Downloading, None);
                }
                Action::SetFinished => {
                    queen.update_page_state(index, PageState::Finished, None);
                    return Ok(());
                }
                Action::SetFailed { error } => {
                    queen.update_page_state(index, PageState::Failed, attempt.message(error));
                    return Ok(());
                }
                Action::FetchPage { source } => {
                    attempt.image_url = None;
                    next = Some(attempt.fetch_page(source).await?);
                }
                Action::ResolveOriginal { append_skip_key } => {
                    next = Some(attempt.resolve_original(append_skip_key).await?);
                }
                Action::DownloadImage { target } => {
                    next = Some(attempt.download(target).await);
                    preapplied = attempt.failure.is_some();
                }
                Action::RemoveIntermediateFiles => {
                    let den = Arc::clone(&queen.den);
                    let _ = super::blocking(move || den.remove_intermediate(index)).await;
                }
                Action::NotifyFatal => {
                    let fatal = attempt.failure.as_ref().and_then(Failure::fatal);
                    queen.notify(&Event::Fatal(
                        fatal.expect("a fatal notification follows a fatal failure"),
                    ));
                }
                Action::CaptureCurrentError => {
                    let failure = attempt
                        .failure
                        .take()
                        .expect("an error is captured after a failure");
                    attempt.error = Some(failure.page_error());
                    if phase == Phase::ClassifyingOuterFailure {
                        next = Some(FetchEvent::OuterFailureClassified {
                            invalid_page: attempt.error.as_ref().map(PageError::text)
                                == Some(INVALID_PAGE),
                        });
                    }
                }
                Action::InvalidateToken => queen.forget_token(index).await,
                Action::RethrowCancellation => {
                    return Err(cancel.reason().unwrap_or(Reason::Dropped));
                }
            }
        }
        let event = next.expect("a plan that does not end the job yields an event");
        let mut following = step(plan.state, event);
        if preapplied {
            // The failed download already removed the intermediate files.
            if let Some(at) = following
                .actions
                .iter()
                .position(|action| *action == Action::RemoveIntermediateFiles)
            {
                following.actions.remove(at);
            }
        }
        plan = following;
    }
}

enum Bootstrap {
    Done,
    Tokens(ReaderFetchState, String, Option<String>),
}

/// Checks the cache and acquires the tokens, in the order of requests.
async fn bootstrap(
    queen: &Queen,
    index: usize,
    cancel: &Cancel,
    mut plan: ReaderFetchPlan,
) -> Result<Bootstrap, Reason> {
    let _order = cancel.run(queen.p_token_lock.lock()).await?;
    loop {
        let state = plan.state.clone();
        match plan.actions[0] {
            Action::CheckCache => {
                let den = std::sync::Arc::clone(&queen.den);
                let hit = super::blocking(move || den.contains(index))
                    .await
                    .and_then(|res| res);
                match hit {
                    Ok(hit) => {
                        let event = if hit {
                            FetchEvent::CacheHit
                        } else {
                            FetchEvent::CacheMiss
                        };
                        plan = step(state, event);
                    }
                    Err(error) => {
                        let message = Failure::Storage(error).page_error();
                        queen.update_page_state(index, PageState::Failed, Some(message));
                        return Ok(Bootstrap::Done);
                    }
                }
            }
            Action::AcquireTokens => {
                let signed = i64::try_from(index).unwrap_or(i64::MAX);
                let Some(p_token) = cancel.run(queen.p_token(signed)).await? else {
                    plan = step(state, FetchEvent::TokensMissing);
                    continue;
                };
                let previous = cancel.run(queen.p_token(signed - 1)).await?;
                cancel.run(queen.throttle()).await?;
                return Ok(Bootstrap::Tokens(state, p_token, previous));
            }
            Action::SetFinished => {
                queen.update_page_state(index, PageState::Finished, None);
                return Ok(Bootstrap::Done);
            }
            Action::SetFailed { error } => {
                let message = match error {
                    ErrorSource::PTokenMessage => Some(PageError::keyed(Str::ErrorGetPtokenError)),
                    ErrorSource::Retained => None,
                };
                queen.update_page_state(index, PageState::Failed, message);
                return Ok(Bootstrap::Done);
            }
            _ => unreachable!("the bootstrap plans hold only cache, token and result actions"),
        }
    }
}

/// The values one fetch accumulates.
struct Attempt<'a> {
    queen: &'a Queen,
    index: usize,
    cancel: &'a Cancel,
    p_token: String,
    previous: Option<String>,
    skip_hath_key: Option<String>,
    origin_url: Option<String>,
    image_url: Option<String>,
    resolved: Option<(String, Option<String>)>,
    error: Option<PageError>,
    failure: Option<Failure>,
}

impl Attempt<'_> {
    fn message(&self, source: ErrorSource) -> Option<PageError> {
        match source {
            ErrorSource::PTokenMessage => Some(PageError::keyed(Str::ErrorGetPtokenError)),
            ErrorSource::Retained => self.error.clone(),
        }
    }

    fn raise(&mut self, failure: Failure) -> FetchEvent {
        let fatal = failure.fatal().is_some();
        self.failure = Some(failure);
        FetchEvent::OuterFailureRaised { fatal }
    }

    fn take_page(&mut self, page: &ReaderPage) {
        self.image_url = Some(page.image_url.clone());
        self.skip_hath_key.clone_from(&page.skip_hath_key);
        self.origin_url.clone_from(&page.original_image_url);
    }

    fn ready(&self, source: PageSource, show_key_available: bool) -> FetchEvent {
        FetchEvent::PageReady {
            source,
            origin_available: self.origin_url.is_some(),
            skip_key_available: self.skip_hath_key.is_some(),
            show_key_available,
        }
    }

    async fn fetch_page(&mut self, source: PageSource) -> Result<FetchEvent, Reason> {
        let queen = self.queen;
        let (gid, token) = queen.identity();
        let site = queen.site();
        let index = signed(self.index);
        match source {
            PageSource::Html => {
                let url = navigation_url(
                    site,
                    &Navigation::Page {
                        gid,
                        token: self.p_token.clone(),
                        index,
                        nl: self.skip_hath_key.clone(),
                    },
                );
                let result = self
                    .cancel
                    .run(async {
                        // The show key is shared: one page read at a time.
                        let mut show_key = queen.show_key.lock().await;
                        let page = queen
                            .services
                            .engine
                            .gallery_page(site, &url, gid, &token)
                            .await
                            .map_err(Failure::Engine)?;
                        check_quota(&page.image_url)?;
                        show_key.clone_from(&page.show_key);
                        Ok::<ReaderPage, Failure>(page)
                    })
                    .await?;
                Ok(match result {
                    Ok(page) => {
                        self.take_page(&page);
                        self.ready(PageSource::Html, page.show_key.is_some())
                    }
                    Err(failure) => self.raise(failure),
                })
            }
            PageSource::Api => {
                let show_key = self.cancel.run(queen.show_key.lock()).await?.clone();
                let result = self
                    .cancel
                    .run(queen.services.engine.gallery_page_api(
                        site,
                        gid,
                        index,
                        &self.p_token,
                        show_key.as_deref(),
                        self.previous.as_deref(),
                    ))
                    .await?;
                Ok(match result {
                    Ok(page) => match check_quota(&page.image_url) {
                        Ok(()) => {
                            self.take_page(&page);
                            self.ready(PageSource::Api, show_key.is_some())
                        }
                        Err(failure) => self.raise(failure),
                    },
                    Err(error) => {
                        let failure = Failure::Engine(error);
                        if failure.fatal().is_some() {
                            self.raise(failure)
                        } else {
                            FetchEvent::ApiRecoverableFailure
                        }
                    }
                })
            }
        }
    }

    async fn resolve_original(&mut self, append_skip_key: bool) -> Result<FetchEvent, Reason> {
        let queen = self.queen;
        let (gid, _) = queen.identity();
        let site = queen.site();
        if append_skip_key {
            let key = self
                .skip_hath_key
                .as_deref()
                .expect("the planner saw a skip key");
            let origin = self
                .origin_url
                .as_deref()
                .expect("the planner saw an original");
            self.origin_url = Some(format!("{origin}?nl={key}"));
        }
        let page_url = navigation_url(
            site,
            &Navigation::Page {
                gid,
                token: self.p_token.clone(),
                index: signed(self.index),
                nl: None,
            },
        );
        let origin = self
            .origin_url
            .clone()
            .expect("the planner saw an original");
        let result = self
            .cancel
            .run(
                queen
                    .services
                    .engine
                    .original_image_url(&origin, Some(&page_url)),
            )
            .await?;
        Ok(match result {
            Ok(target) => {
                self.resolved = Some((target, Some(referer(site).to_owned())));
                FetchEvent::OriginalReady
            }
            Err(error) => self.raise(Failure::Engine(error)),
        })
    }

    async fn download(&mut self, target: Target) -> FetchEvent {
        let (url, referer) = match target {
            Target::Original => self.resolved.clone().expect("the original was resolved"),
            Target::Resized => (
                self.image_url.clone().expect("the page gave an image"),
                None,
            ),
        };
        match self
            .queen
            .download_image(self.index, &url, referer.as_deref(), self.cancel)
            .await
        {
            Ok(()) => FetchEvent::ImageSucceeded,
            Err(failure) => {
                let den = std::sync::Arc::clone(&self.queen.den);
                let index = self.index;
                let _ = super::blocking(move || den.remove_intermediate(index)).await;
                let kind = if matches!(failure, Failure::Cancelled) {
                    ImageFailure::Cancellation
                } else if failure.is_not_found() {
                    ImageFailure::FileNotFound
                } else {
                    ImageFailure::Recoverable
                };
                self.failure = Some(failure);
                FetchEvent::ImageFailed { failure: kind }
            }
        }
    }
}

impl Queen {
    /// Downloads one image into the den.
    async fn download_image(
        &self,
        index: usize,
        url: &str,
        referer: Option<&str>,
        cancel: &Cancel,
    ) -> Result<(), Failure> {
        let plan = Plan {
            method: Method::Get,
            url: url.to_owned(),
            referer: referer.map(str::to_owned),
            origin: None,
            form: Vec::new(),
            follow_redirects: true,
            attempts: 1,
            accept: None,
        };
        let min_speed = i64::from(speed_kib_per_second(self.live().timeout_speed_level)) * 1024;
        let mut body = Body::open(
            &self.services.engine,
            &plan,
            &self.config.timing,
            min_speed,
            cancel,
        )
        .await?;
        let final_url = body.url().to_string();
        let den = std::sync::Arc::clone(&self.den);
        let extension = extension_of(&final_url);
        let mut sink = super::blocking(move || den.open_sink(index, &extension))
            .await
            .and_then(|res| res)
            .map_err(Failure::Storage)?
            .ok_or(Failure::NotSaved)?;
        sink.reserve(body.content_length());
        let expected = expected_image_hash(&final_url);
        let mut hasher = expected.as_ref().map(|_| Sha1::new());
        while let Some(chunk) = body.next(cancel).await? {
            if let Some(hasher) = hasher.as_mut() {
                hasher.update(&chunk);
            }
            self.notify(&Event::Download {
                index,
                content_length: body.content_length(),
                received: body.received(),
                bytes_read: u32::try_from(chunk.len()).unwrap_or(u32::MAX),
            });
            sink = sink.write_chunk(chunk).await.map_err(Failure::Storage)?;
        }
        if let (Some(expected), Some(hasher)) = (expected, hasher) {
            let actual = crate::hex::encode(&hasher.finalize());
            if actual != expected {
                return Err(Failure::Hash {
                    expected,
                    actual,
                    url: final_url,
                });
            }
        }
        let den = std::sync::Arc::clone(&self.den);
        super::blocking(move || den.finish(sink))
            .await
            .and_then(|res| res)
            .map_err(Failure::Storage)
    }

    /// Waits until the delay since the last request has passed.
    pub(super) async fn throttle(&self) {
        let elapsed = self.last_request.locked().elapsed();
        tokio::time::sleep(self.config.delay.saturating_sub(elapsed)).await;
        *self.last_request.locked() = tokio::time::Instant::now();
    }

    /// Drops the token of a page the site called invalid.
    async fn forget_token(&self, index: usize) {
        let _order = self.p_token_lock.lock().await;
        if let Some(info) = self.info.locked().as_mut() {
            info.p_token_map.remove(&signed(index));
        }
    }
}

use crate::locks::Locked;

fn step(state: ReaderFetchState, event: FetchEvent) -> ReaderFetchPlan {
    plan_reader_fetch(state, event).expect("the executor applies only the events a plan asks for")
}

fn check_quota(url: &str) -> Result<(), Failure> {
    if is_quota_placeholder(url) {
        Err(Failure::Quota)
    } else {
        Ok(())
    }
}

fn referer(site: GallerySite) -> &'static str {
    match site {
        GallerySite::Public => "https://e-hentai.org",
        GallerySite::ExHentai => "https://exhentai.org",
    }
}

fn signed(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}
