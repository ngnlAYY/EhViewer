use std::fs;
use std::sync::Arc;

use ehviewer_data::clock::Clock;

use super::{Failure, Info, Memory, Reporter, human_readable_byte_count, render, status_bytes};

#[test]
fn a_failure_reads_a_text_payload_a_string_payload_and_any_other() {
    let here = std::panic::Location::caller();
    let text = Failure::new(&"static text: igneous=hidden", Some(here));
    assert_eq!(text.message, "static text: igneous=[redacted]");
    assert!(text.location.unwrap().contains("report/tests.rs"));
    assert_eq!(Failure::new(&"owned".to_owned(), None).message, "owned");
    let other = Failure::new(&7_u8, None);
    assert_eq!(other.message, "Box<dyn Any>");
    assert_eq!(other.location, None);
}
use crate::services::environment::Package;

struct Still;

impl Clock for Still {
    fn now_millis(&self) -> i64 {
        1_700_000_000_123
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        8 * 3600
    }
}

fn package() -> Package {
    Package {
        name: "moe.example.app".to_owned(),
        version_name: "1.2.3".to_owned(),
        version_code: 42,
    }
}

fn failure() -> Failure {
    Failure {
        message: "boom".to_owned(),
        location: Some("src/lib.rs:1:2".to_owned()),
        thread: "worker".to_owned(),
        backtrace: "   0: frame".to_owned(),
    }
}

fn reporter(directory: &std::path::Path) -> Reporter {
    Reporter::new(
        directory.to_path_buf(),
        Arc::new(Still),
        package(),
        "BOARD=x\nSDK_INT=34".to_owned(),
        (512 * 1024 * 1024, 6 * 1024 * 1024 * 1024),
    )
}

#[test]
fn byte_counts_are_read_in_binary_units() {
    assert_eq!(human_readable_byte_count(-1), "-1 B");
    assert_eq!(human_readable_byte_count(0), "0 B");
    assert_eq!(human_readable_byte_count(1023), "1023 B");
    assert_eq!(human_readable_byte_count(1024), "1.0 KiB");
    assert_eq!(human_readable_byte_count(1536), "1.5 KiB");
    assert_eq!(human_readable_byte_count(5 * 1024 * 1024), "5.0 MiB");
    assert_eq!(human_readable_byte_count(i64::MAX), "8.0 EiB");
}

#[test]
fn the_process_status_gives_kibibytes_as_bytes() {
    let status = "Name:\tx\nVmRSS:\t   2048 kB\nVmData:\t4 kB\nVmBad:\tmany kB\n";
    assert_eq!(status_bytes(status, "VmRSS"), 2048 * 1024);
    assert_eq!(status_bytes(status, "VmData"), 4096);
    assert_eq!(status_bytes(status, "VmBad"), -1);
    assert_eq!(status_bytes(status, "VmAbsent"), -1);
    assert_eq!(status_bytes("", "VmRSS"), -1);
}

#[test]
fn the_memory_of_this_process_is_known_on_linux() {
    let memory = Memory::of_process(10, 20);
    assert_eq!((memory.max, memory.total), (10, 20));
    if cfg!(target_os = "linux") {
        assert!(memory.allocated > 0 && memory.native > 0);
    }
}

#[test]
fn a_report_lists_the_package_the_device_the_memory_and_the_failure() {
    let memory = Memory {
        allocated: 2048,
        native: 1024,
        max: -1,
        total: 3 * 1024 * 1024,
    };
    let text = render(
        "2023-11-15-06-13-20-123",
        &Info::new(package(), "BOARD=x\nSDK_INT=34".to_owned(), (0, 0)),
        memory,
        &failure(),
    );
    let build = crate::services::build::Build::current();
    let commit = format!(
        "CommitSha={}\nCommitTime={}\n",
        build.commit_sha, build.commit_time
    );
    assert_eq!(
        text,
        format!(
            "TIME=2023-11-15-06-13-20-123\n\n\
             ======== PackageInfo ========\n\
             PackageName=moe.example.app\n\
             VersionName=1.2.3\n\
             VersionCode=42\n\
             {commit}\n\
             ======== DeviceInfo ========\n\
             BOARD=x\nSDK_INT=34\n\
             MEMORY=2.0 KiB\n\
             MEMORY_NATIVE=1.0 KiB\n\
             MEMORY_MAX=-1 B\n\
             MEMORY_TOTAL=3.0 MiB\n\n\
             ======== CrashInfo ========\n\
             thread 'worker' panicked at src/lib.rs:1:2:\nboom\n   0: frame\n\n"
        )
    );
}

#[test]
fn the_facts_list_the_package_and_the_device() {
    let info = Info::new(package(), "BOARD=x".to_owned(), (1024, 2048));
    let text = info.render();
    assert!(text.starts_with("======== PackageInfo ========\nPackageName="));
    assert!(text.contains("======== DeviceInfo ========\nBOARD=x\nMEMORY="));
    assert!(text.contains("MEMORY_MAX=1.0 KiB\nMEMORY_TOTAL=2.0 KiB\n\n"));
}

#[test]
fn a_failure_without_a_location_names_only_its_thread() {
    let mut failure = failure();
    failure.location = None;
    let text = render(
        "t",
        &Info::new(package(), String::new(), (0, 0)),
        Memory::of_process(0, 0),
        &failure,
    );
    assert!(text.contains("thread 'worker' panicked:\nboom"));
}

#[test]
fn a_saved_report_is_named_by_local_time_and_holds_the_text() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("crash");

    let path = reporter(&directory).save(&failure()).unwrap();

    assert_eq!(
        path.file_name().unwrap().to_str().unwrap(),
        "crash-2023-11-15-06-13-20-123.log"
    );
    let text = fs::read_to_string(path).unwrap();
    assert!(text.starts_with("TIME=2023-11-15-06-13-20-123\n\n======== PackageInfo ========\n"));
    assert!(text.contains("PackageName=moe.example.app\n"));
    assert!(text.contains(
        "======== CrashInfo ========\nthread 'worker' panicked at src/lib.rs:1:2:\nboom\n"
    ));
}

#[test]
fn a_report_that_cannot_be_written_leaves_nothing_behind() {
    let root = tempfile::tempdir().unwrap();
    // A directory of the report's own name makes the write fail.
    fs::create_dir_all(root.path().join("crash-2023-11-15-06-13-20-123.log")).unwrap();
    assert!(reporter(root.path()).save(&failure()).is_err());
    assert!(
        root.path()
            .join("crash-2023-11-15-06-13-20-123.log")
            .is_dir()
    );

    let blocked = root.path().join("file");
    fs::write(&blocked, b"x").unwrap();
    assert!(reporter(&blocked.join("crash")).save(&failure()).is_err());
}
