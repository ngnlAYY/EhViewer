use std::sync::Mutex;

use ehviewer_domain::session::Failure;
use ehviewer_http::{Config, Headers, MemoryJar, Response};
use url::Url;

use super::*;
use crate::engine::Rejection;
use crate::error::Error;

#[derive(Default)]
struct Recorder(Mutex<Vec<(String, Vec<u8>)>>);

impl ParseErrorSink for Recorder {
    fn record(&self, cause: &str, body: &[u8]) {
        self.0
            .lock()
            .unwrap()
            .push((cause.to_owned(), body.to_vec()));
    }
}

fn engine() -> Engine {
    Engine::new(Config::new("141.0.1"), Arc::new(MemoryJar::new())).unwrap()
}

fn response(status: u16, body: &[u8]) -> Response {
    Response::new(
        status,
        Url::parse("https://e-hentai.org/x").unwrap(),
        Headers::default(),
        body.to_vec(),
    )
}

#[test]
fn a_parse_failure_reaches_the_sink_with_its_cause_and_body() {
    let engine = engine();
    let recorder = Arc::new(Recorder::default());
    engine.set_parse_error_sink(recorder.clone());
    let clone = engine.clone();
    let error = clone.classify(
        &response(200, b"<html>\xff</html>"),
        Rejection::Unparsed("no title".to_owned()),
    );
    assert!(matches!(error, Error::ParseFailure), "{error:?}");
    assert_eq!(
        *recorder.0.lock().unwrap(),
        [("no title".to_owned(), b"<html>\xff</html>".to_vec())]
    );
}

#[test]
fn other_failures_and_a_missing_sink_record_nothing() {
    let engine = engine();
    assert!(matches!(
        engine.classify(&response(200, b"page"), Rejection::Unparsed(String::new())),
        Error::ParseFailure
    ));
    let recorder = Arc::new(Recorder::default());
    engine.set_parse_error_sink(recorder.clone());
    for (status, body, rejection) in [
        (200, &b"page"[..], Rejection::Failure(Failure::NoHits)),
        (503, b"page", Rejection::Unparsed("m".to_owned())),
        (200, b"", Rejection::Unparsed("m".to_owned())),
        (200, b"page", Rejection::Rethrow(Error::InsufficientGp)),
    ] {
        let _ = engine.classify(&response(status, body), rejection);
    }
    assert!(recorder.0.lock().unwrap().is_empty());
}

#[test]
fn the_last_sink_set_receives_the_failures() {
    let engine = engine();
    let first = Arc::new(Recorder::default());
    let second = Arc::new(Recorder::default());
    engine.set_parse_error_sink(first.clone());
    engine.set_parse_error_sink(second.clone());
    let _ = engine.classify(&response(200, b"x"), Rejection::Unparsed("m".to_owned()));
    assert!(first.0.lock().unwrap().is_empty());
    assert_eq!(second.0.lock().unwrap().len(), 1);
}
