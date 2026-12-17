use std::sync::{Arc, Mutex};

use log::{Level, Log, Metadata, Record};

use super::{Stderr, Switch};

struct Collect(Arc<Mutex<Vec<(Level, String, String)>>>);

impl Log for Collect {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() != "refused"
    }

    fn log(&self, record: &Record<'_>) {
        self.0.lock().unwrap().push((
            record.level(),
            record.target().to_owned(),
            record.args().to_string(),
        ));
    }

    fn flush(&self) {
        self.0
            .lock()
            .unwrap()
            .push((Level::Trace, "flush".to_owned(), String::new()));
    }
}

type Seen = Arc<Mutex<Vec<(Level, String, String)>>>;

fn switch() -> (Switch, Seen) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let switch = Switch::new();
    assert!(switch.set_platform(Box::new(Collect(Arc::clone(&seen)))));
    (switch, seen)
}

fn send(switch: &Switch, level: Level, target: &str, message: &str) {
    switch.log(
        &Record::builder()
            .args(format_args!("{message}"))
            .level(level)
            .target(target)
            .build(),
    );
}

#[test]
fn records_reach_the_platform_logger_while_the_switch_is_on() {
    let (switch, seen) = switch();
    send(&switch, Level::Debug, "ehviewer::services", "started");
    assert_eq!(
        *seen.lock().unwrap(),
        [(
            Level::Debug,
            "ehviewer::services".to_owned(),
            "started".to_owned()
        )]
    );
}

#[test]
fn records_are_dropped_while_the_switch_is_off() {
    let (switch, seen) = switch();
    switch.set_on(false);
    assert!(!switch.is_on());
    send(&switch, Level::Error, "ehviewer", "lost");
    assert!(seen.lock().unwrap().is_empty());
    switch.set_on(true);
    send(&switch, Level::Error, "ehviewer", "kept");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn other_crates_are_heard_from_warnings_up() {
    let (switch, seen) = switch();
    send(&switch, Level::Debug, "hyper::client", "request headers");
    send(&switch, Level::Info, "hyper::client", "info");
    send(&switch, Level::Warn, "hyper::client", "warning");
    send(&switch, Level::Error, "hyper::client", "error");
    let levels: Vec<Level> = seen.lock().unwrap().iter().map(|record| record.0).collect();
    assert_eq!(levels, [Level::Warn, Level::Error]);
}

#[test]
fn credentials_never_reach_the_platform_logger() {
    let (switch, seen) = switch();
    send(
        &switch,
        Level::Error,
        "ehviewer::http",
        "sign-in failed: Cookie: ipb_pass_hash=secret; ipb_member_id=1",
    );
    let message = seen.lock().unwrap()[0].2.clone();
    assert_eq!(message, "sign-in failed: Cookie: [redacted]");
}

#[test]
fn the_platform_logger_decides_what_is_enabled_and_is_set_once() {
    let (switch, seen) = switch();
    let metadata = |target| {
        Metadata::builder()
            .level(Level::Error)
            .target(target)
            .build()
    };
    assert!(switch.enabled(&metadata("ehviewer")));
    assert!(!switch.enabled(&metadata("refused")));
    assert!(!switch.set_platform(Box::new(Stderr)));
    switch.flush();
    assert_eq!(seen.lock().unwrap().last().unwrap().1, "flush");
    switch.set_on(false);
    assert!(!switch.enabled(&metadata("ehviewer")));
}

#[test]
fn a_switch_without_a_platform_logger_hears_nothing() {
    let switch = Switch::default();
    send(&switch, Level::Error, "ehviewer", "nobody listens");
    assert!(
        !switch.enabled(
            &Metadata::builder()
                .level(Level::Error)
                .target("ehviewer")
                .build()
        )
    );
    switch.flush();
}

#[test]
fn the_standard_error_logger_accepts_every_record() {
    let stderr = Stderr;
    assert!(
        stderr.enabled(
            &Metadata::builder()
                .level(Level::Trace)
                .target("any")
                .build()
        )
    );
    stderr.log(
        &Record::builder()
            .args(format_args!("a line on standard error"))
            .level(Level::Info)
            .target("ehviewer")
            .build(),
    );
    stderr.flush();
}
