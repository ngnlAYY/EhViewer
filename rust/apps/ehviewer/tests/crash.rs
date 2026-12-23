//! The panic hook, the Java exception reports and the log switch of the process, in a process of their
//! own. The tests take turns: they change the process's hook, reporter
//! and logger.

use std::fs;
use std::io::Write as _;
use std::sync::{Arc, Mutex, MutexGuard};

use ehviewer::ffi::record_crash;
use ehviewer::services::Package;
use ehviewer::services::crash::{self, LOG, Reporter};
use ehviewer_data::clock::UtcClock;
use ehviewer_locks::Locked;
use log::{Log, Metadata, Record};

static TURN: Mutex<()> = Mutex::new(());

/// A platform logger that writes to standard error.
struct Stderr;

impl Log for Stderr {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        let _ = writeln!(
            std::io::stderr().lock(),
            "{} {}: {}",
            record.level(),
            record.target(),
            record.args()
        );
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

fn turn() -> MutexGuard<'static, ()> {
    TURN.locked()
}

fn reports(directory: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut reports: Vec<_> = fs::read_dir(directory)
        .map_or_default(|entries| entries.map(|entry| entry.unwrap().path()).collect());
    reports.sort();
    reports
}

fn panic_in_a_thread(message: &'static str) {
    let outcome = std::thread::Builder::new()
        .name("crashing".to_owned())
        .spawn(move || panic!("{message}"))
        .unwrap()
        .join();
    assert!(outcome.is_err());
}

fn reporter(directory: &std::path::Path) -> Reporter {
    Reporter::new(
        directory.to_path_buf(),
        Arc::new(UtcClock),
        Package {
            name: "moe.example.app".to_owned(),
            version_name: "1.0".to_owned(),
            version_code: 7,
        },
        "OS=test".to_owned(),
        (1 << 30, 2 << 30),
    )
}

#[test]
fn an_uncaught_java_exception_writes_a_report_while_the_setting_is_on() {
    let _turn = turn();
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crash");
    crash::install(Some(reporter(&directory)));
    let trace = "java.lang.IllegalStateException: Cookie: ipb_pass_hash=secret; igneous=hidden\n\
                 \tat moe.example.Screen.draw(Screen.kt:3)";

    crash::set_enabled(false);
    record_crash("main".to_owned(), trace.to_owned());
    assert_eq!(reports(&directory), [] as [std::path::PathBuf; 0]);

    crash::set_enabled(true);
    record_crash("main".to_owned(), trace.to_owned());
    let written = reports(&directory);
    assert_eq!(written.len(), 1);
    let text = fs::read_to_string(&written[0]).unwrap();
    for field in [
        "TIME=",
        "======== PackageInfo ========\nPackageName=moe.example.app\n",
        "======== CrashInfo ========\nthread 'main' threw:\n\
         java.lang.IllegalStateException: Cookie: [redacted]\n\
         \tat moe.example.Screen.draw(Screen.kt:3)\n",
    ] {
        assert!(text.contains(field), "{field}\n{text}");
    }
    assert!(!text.contains("secret") && !text.contains("hidden"));
    crash::install(None);
}

#[test]
fn a_panic_writes_a_report_while_the_setting_is_on() {
    let _turn = turn();
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crash");
    crash::install(Some(reporter(&directory)));

    crash::set_enabled(true);
    assert!(crash::enabled());
    panic_in_a_thread("the page failed: Cookie: ipb_pass_hash=secret; igneous=hidden");
    let written = reports(&directory);
    assert_eq!(written.len(), 1);
    let name = written[0].file_name().unwrap().to_str().unwrap().to_owned();
    assert!(
        name.starts_with("crash-")
            && written[0]
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("log")),
        "{name}"
    );
    let text = fs::read_to_string(&written[0]).unwrap();
    for field in [
        "TIME=",
        "======== PackageInfo ========\nPackageName=moe.example.app\nVersionName=1.0\nVersionCode=7\n",
        "======== DeviceInfo ========\nOS=test\n",
        "MEMORY=",
        "MEMORY_MAX=1.0 GiB\nMEMORY_TOTAL=2.0 GiB\n",
        "======== CrashInfo ========\nthread 'crashing' panicked at ",
        "the page failed: Cookie: [redacted]",
    ] {
        assert!(text.contains(field), "{field}\n{text}");
    }
    assert!(!text.contains("secret") && !text.contains("hidden"));

    crash::set_enabled(false);
    assert!(!crash::enabled());
    panic_in_a_thread("no report while the setting is off");
    assert_eq!(reports(&directory).len(), 1);

    crash::install(None);
    crash::set_enabled(true);
    panic_in_a_thread("no reporter");
    assert_eq!(reports(&directory).len(), 1);
}

#[test]
fn the_process_log_follows_the_switch() {
    let _turn = turn();
    crash::install_log(Box::new(Stderr));
    crash::install_log(Box::new(Stderr));
    assert!(LOG.is_on());
    LOG.set_on(false);
    assert_eq!(log::max_level(), log::LevelFilter::Off);
    LOG.set_on(true);
    assert_eq!(log::max_level(), log::LevelFilter::Trace);
    log::error!("a record on standard error");
}
