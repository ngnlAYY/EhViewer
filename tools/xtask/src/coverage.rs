//! Owner coverage gate.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::json::{self, Json};
use crate::layout::is_test_only;
use crate::support::{relative_posix, run_checked, walk_files};

pub const REPORT_REL: &str = "build/coverage/coverage.json";
pub const MINIMUM: f64 = 95.0;

/// What the tests share; only tests depend on it.
const TEST_CRATE: &str = "rust/crates/ehviewer-testing";

pub const EXEMPT: &[(&str, &str)] = &[
    (
        "rust/apps/ehviewer/src/daily_check_worker/mod.rs",
        "the native method of the DailyCheckWorker class over JNI, device only",
    ),
    (
        "rust/apps/ehviewer/src/entry/mod.rs",
        "the native methods of the NativeHost and DownloadService classes over JNI and the logcat logger, device only",
    ),
    (
        "rust/apps/ehviewer/src/ffi/launch.rs",
        "starts the process's services with the Android platform, device only",
    ),
    (
        "rust/apps/ehviewer/src/services/android.rs",
        "the Android platform over JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/daily/notifier.rs",
        "HtmlCompat, NotificationCompat and PendingIntentCompat calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/daily/work.rs",
        "WorkManager and time zone calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/framework/mod.rs",
        "platform calls the adapters share over JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/install/mod.rs",
        "FileProvider, installer intent and settings screen calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/images/calls.rs",
        "android.graphics.ImageDecoder calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/cookies/completion.rs",
        "the removeAllCookies callback, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/cookies/mod.rs",
        "WebView CookieManager calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/app_links.rs",
        "DomainVerificationManager calls through JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/authentication.rs",
        "BiometricManager and BiometricPrompt calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/clipboard.rs",
        "ClipboardManager and ClipData calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/downloads.rs",
        "DownloadManager request and enqueue calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/gallery.rs",
        "MediaStore, ContentResolver and Environment calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/install.rs",
        "package install effect over the installer and settings intents, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/intents.rs",
        "chooser, custom tab, view and settings intent calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/locale.rs",
        "AppCompatDelegate application locale calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/mod.rs",
        "the Effects implementation over JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/native.rs",
        "native methods of the EffectResult and AuthenticationResult classes, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/network.rs",
        "ConnectivityManager call, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/provider.rs",
        "FileProvider.getUriForFile calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/pickers.rs",
        "activity result registry and permission calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/effects/window.rs",
        "window flag, orientation, brightness and insets controller calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/entry/native.rs",
        "native methods of the MainActivity and ShortcutsActivity classes, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/entry/read.rs",
        "android.content.Intent reads, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/environment/device.rs",
        "package manager and Build class reads through JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/environment/mod.rs",
        "application directories and device facts through JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/environment/zone.rs",
        "TimeZone.getDefault offset read through JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/proxy/system.rs",
        "ProxySelector and Proxy calls through JNI, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/saf/mod.rs",
        "content resolver and DocumentsContract entry points, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/saf/permissions.rs",
        "persisted URI permission calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/saf/store.rs",
        "DocumentsContract and ContentResolver calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/runtime/mod.rs",
        "JNI access to the JVM, the Context and the main thread queue, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/service/builder.rs",
        "NotificationCompat.Builder and PendingIntent calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/service/native.rs",
        "native methods of the DownloadService class, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/service/system.rs",
        "notification manager, power manager and Service calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/threads/mod.rs",
        "android.os.Process calls, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/webview/calls.rs",
        "android.webkit.WebView and FrameLayout calls on the main thread, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/webview/native.rs",
        "native methods of the WebPageClient class, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/webview/surface.rs",
        "the main-thread queue over the WebView calls and the cookie store adapter, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/trust/mod.rs",
        "platform verifier initialization, device only",
    ),
    (
        "rust/crates/ehviewer-android/src/trust/store.rs",
        "AndroidCAStore calls over JNI, device only",
    ),
];

pub fn run(root: &Path, run_cov: bool, report_path: Option<&Path>) -> Result<(), String> {
    let report = match report_path {
        Some(path) => {
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            }
        }
        None => root.join(REPORT_REL),
    };

    if run_cov {
        if let Some(parent) = report.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        let mut cmd = Command::new("cargo");
        cmd.current_dir(root)
            .args([
                "llvm-cov",
                "--locked",
                "--workspace",
                "--lib",
                "--tests",
                "--json",
                "--output-path",
            ])
            .arg(&report);
        run_checked(&mut cmd, "cargo llvm-cov")?;
    }

    let text =
        fs::read_to_string(&report).map_err(|e| format!("Coverage report unreadable: {e}"))?;
    let parsed = json::parse(&text).map_err(|e| format!("Coverage report unreadable: {e}"))?;
    let index = ReportIndex::from_json(&parsed);
    let checked = owners(&index, root)?;
    let mut failures = 0usize;
    for owner in &checked {
        match check(&index, owner) {
            Ok((lines, functions)) => {
                println!("{owner}: lines {lines:.2}%, functions {functions:.2}%");
            }
            Err(error) => {
                println!("FAIL {error}");
                failures += 1;
            }
        }
    }
    println!(
        "{}/{} owners at {MINIMUM:.0}% or more",
        checked.len() - failures,
        checked.len()
    );
    if failures > 0 {
        return Err(format!("{failures} coverage owner(s) below {MINIMUM:.0}%"));
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Metric {
    count: Option<i64>,
    covered: Option<i64>,
}

#[derive(Clone, Debug)]
struct FileSummary {
    lines: Option<Metric>,
    functions: Option<Metric>,
}

pub struct ReportIndex {
    records: Vec<FileSummary>,
    by_suffix: HashMap<String, Vec<usize>>,
}

impl ReportIndex {
    pub fn from_json(report: &Json) -> Self {
        let mut records = Vec::new();
        let mut by_suffix: HashMap<String, Vec<usize>> = HashMap::new();
        let Some(data) = report.get("data").and_then(Json::as_array) else {
            return Self { records, by_suffix };
        };
        for entry in data {
            let Some(files) = entry.get("files").and_then(Json::as_array) else {
                continue;
            };
            for file in files {
                let filename = file.get("filename").and_then(Json::as_str).unwrap_or("");
                let normalized = filename.replace('\\', "/");
                let normalized = normalized.strip_prefix("./").unwrap_or(&normalized);

                let summary = file.get("summary");
                let parse_metric = |name: &str| -> Option<Metric> {
                    let metric = summary.and_then(|s| s.get(name))?;
                    Some(Metric {
                        count: metric.get("count").and_then(Json::as_i64),
                        covered: metric.get("covered").and_then(Json::as_i64),
                    })
                };
                let idx = records.len();
                records.push(FileSummary {
                    lines: parse_metric("lines"),
                    functions: parse_metric("functions"),
                });

                by_suffix
                    .entry(normalized.to_owned())
                    .or_default()
                    .push(idx);
                for (pos, ch) in normalized.char_indices() {
                    if ch == '/' {
                        let suffix = &normalized[pos + 1..];
                        if !suffix.is_empty() {
                            by_suffix.entry(suffix.to_owned()).or_default().push(idx);
                        }
                    }
                }
            }
        }
        Self { records, by_suffix }
    }

    fn get(&self, source: &str) -> &[usize] {
        self.by_suffix.get(source).map_or(&[], Vec::as_slice)
    }
}

pub fn sources(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for group in ["rust/crates", "rust/apps"] {
        let base = root.join(group);
        if !base.is_dir() {
            continue;
        }
        let mut dirs: Vec<PathBuf> = fs::read_dir(&base)
            .map_err(|e| format!("cannot read {}: {e}", base.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir() && !p.ends_with(TEST_CRATE))
            .collect();
        dirs.sort();
        for pkg in dirs {
            let src = pkg.join("src");
            if !src.is_dir() {
                continue;
            }
            let mut files = Vec::new();
            walk_files(&src, &mut files)?;
            for path in files {
                if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                let relative = relative_posix(&path, root)?;
                let is_test_path = relative
                    .split('/')
                    .any(|part| matches!(part, "test" | "tests" | "test.rs" | "tests.rs"));
                if !is_test_path && !is_test_only(&path) {
                    found.push(relative);
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

pub fn owners(index: &ReportIndex, root: &Path) -> Result<Vec<String>, String> {
    let exempt: BTreeSet<&str> = EXEMPT.iter().map(|(path, _)| *path).collect();
    let mut out = Vec::new();
    for source in sources(root)? {
        if exempt.contains(source.as_str()) {
            continue;
        }
        if !index.get(&source).is_empty() || defines_function(&root.join(&source))? {
            out.push(source);
        }
    }
    Ok(out)
}

pub fn check(index: &ReportIndex, owner: &str) -> Result<(f64, f64), String> {
    let matches = index.get(owner);
    if matches.len() != 1 {
        return Err(format!(
            "{owner}: coverage requires exactly one record; found {}",
            matches.len()
        ));
    }
    let summary = &index.records[matches[0]];
    let lines = check_metric(owner, "lines", summary.lines.as_ref())?;
    let functions = check_metric(owner, "functions", summary.functions.as_ref())?;
    Ok((lines, functions))
}

fn check_metric(owner: &str, name: &str, metric: Option<&Metric>) -> Result<f64, String> {
    let Some(metric) = metric else {
        return Err(format!("{owner}: invalid or empty {name} coverage"));
    };
    let (Some(count), Some(covered)) = (metric.count, metric.covered) else {
        return Err(format!("{owner}: invalid or empty {name} coverage"));
    };
    if count <= 0 || !(0..=count).contains(&covered) {
        return Err(format!("{owner}: invalid or empty {name} coverage"));
    }
    let percentage = (covered as f64) * 100.0 / (count as f64);
    if percentage < MINIMUM {
        return Err(format!("{owner}: {name} {percentage:.2}% < {MINIMUM:.0}%"));
    }
    Ok(percentage)
}

fn defines_function(path: &Path) -> Result<bool, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let production = text.split("#[cfg(test)]").next().unwrap_or("");
    for line_offset in line_starts(production) {
        if let Some(after_fn) = match_fn_signature(&production[line_offset..])
            && has_body(&production[line_offset + after_fn..])
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    if text.is_empty() {
        return starts;
    }
    starts.push(0);
    for (idx, b) in text.bytes().enumerate() {
        if b == b'\n' && idx + 1 < text.len() {
            starts.push(idx + 1);
        }
    }
    starts
}

fn match_fn_signature(slice: &str) -> Option<usize> {
    let bytes = slice.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() && bytes[pos] != b'\n' {
        pos += 1;
    }
    if bytes[pos..].starts_with(b"pub") {
        let after_pub = &bytes[pos + 3..];
        if after_pub.starts_with(b"(") {
            let close = after_pub.iter().position(|&b| b == b')')?;
            let after_vis = &after_pub[close + 1..];
            if !after_vis.first().is_some_and(u8::is_ascii_whitespace) {
                return None;
            }
            pos += 3 + close + 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
        } else if after_pub.first().is_some_and(u8::is_ascii_whitespace) {
            pos += 3;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
        }
    }
    for kw in [
        b"const".as_slice(),
        b"async".as_slice(),
        b"unsafe".as_slice(),
    ] {
        if bytes[pos..].starts_with(kw)
            && bytes
                .get(pos + kw.len())
                .is_some_and(u8::is_ascii_whitespace)
        {
            pos += kw.len();
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
        }
    }
    if bytes[pos..].starts_with(b"extern")
        && bytes.get(pos + 6).is_some_and(u8::is_ascii_whitespace)
    {
        let mut cursor = pos + 6;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if bytes[cursor..].starts_with(b"\"C\"")
            && bytes.get(cursor + 3).is_some_and(u8::is_ascii_whitespace)
        {
            cursor += 3;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            pos = cursor;
        }
    }
    if bytes[pos..].starts_with(b"fn") && bytes.get(pos + 2).is_some_and(u8::is_ascii_whitespace) {
        Some(pos + 3)
    } else {
        None
    }
}

fn has_body(after_fn: &str) -> bool {
    let mut depth = 0i32;
    for ch in after_fn.bytes() {
        match ch {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b'{' if depth == 0 => return true,
            b';' if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::{TempDir, repo_root};

    const OWNER: &str = "rust/crates/ehviewer-demo/src/rule/mod.rs";

    fn record_json(owner: &str, count: &str, covered: &str) -> String {
        format!(
            r#"{{"filename": "/project/{owner}", "summary": {{"lines": {{"count": {count}, "covered": {covered}, "percent": 100}}, "functions": {{"count": {count}, "covered": {covered}, "percent": 100}}}}}}"#
        )
    }

    fn report_from(files: &[String]) -> ReportIndex {
        let joined = files.join(",");
        let doc = json::parse(&format!(r#"{{"data": [{{"files": [{joined}]}}]}}"#)).unwrap();
        ReportIndex::from_json(&doc)
    }

    fn build_tree(files: &[(&str, &str)]) -> TempDir {
        let dir = TempDir::new("xtask-cov-").expect("temp dir");
        for (name, text) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    #[test]
    fn exempt_files_are_existing_production_sources() {
        let root = repo_root().expect("repo root");
        let existing: BTreeSet<String> = sources(&root).unwrap().into_iter().collect();
        for (path, reason) in EXEMPT {
            assert!(existing.contains(*path), "exempt path missing: {path}");
            assert!(!reason.is_empty());
        }
    }

    #[test]
    fn owners_are_sources_with_a_function_or_a_record() {
        let dir = build_tree(&[
            (OWNER, "pub fn rule() {}\n#[cfg(test)]\nmod support;\n"),
            ("rust/crates/ehviewer-demo/src/lib.rs", "pub mod rule;\n"),
            (
                "rust/crates/ehviewer-demo/src/types.rs",
                "pub struct Kept;\n",
            ),
            (
                "rust/crates/ehviewer-demo/src/port.rs",
                "pub trait Port {\n    fn read(&self, at: [u8; 2]) -> u8;\n}\n",
            ),
            (
                "rust/crates/ehviewer-demo/src/rule/tests.rs",
                "fn case() {}\n",
            ),
            ("rust/crates/ehviewer-demo/tests/flow.rs", "fn case() {}\n"),
            (
                "rust/crates/ehviewer-demo/src/only_tests.rs",
                "#[cfg(test)]\nmod tests { fn case() {} }\n",
            ),
            (
                "rust/crates/ehviewer-demo/src/rule/support.rs",
                "pub fn replay() {}\n",
            ),
            ("rust/apps/ehviewer/src/lib.rs", "pub fn run() {}\n"),
        ]);
        let idx = report_from(&[record_json("x/y.rs", "100", "95")]);
        assert_eq!(
            owners(&idx, dir.path()).unwrap(),
            vec!["rust/apps/ehviewer/src/lib.rs".to_owned(), OWNER.to_owned()]
        );
        let with_rec = report_from(&[record_json(
            "rust/crates/ehviewer-demo/src/types.rs",
            "100",
            "95",
        )]);
        assert!(
            owners(&with_rec, dir.path())
                .unwrap()
                .contains(&"rust/crates/ehviewer-demo/src/types.rs".to_owned())
        );
    }

    #[test]
    fn exempt_sources_are_not_owners() {
        let exempt = EXEMPT[0].0;
        let dir = build_tree(&[(exempt, "fn main() {}\n")]);
        let idx = report_from(&[record_json(exempt, "100", "95")]);
        assert_eq!(owners(&idx, dir.path()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn exact_threshold_passes() {
        let idx = report_from(&[record_json(OWNER, "100", "95")]);
        assert_eq!(check(&idx, OWNER).unwrap(), (95.0, 95.0));
        let idx7 = report_from(&[record_json(OWNER, "7", "7")]);
        assert_eq!(check(&idx7, OWNER).unwrap(), (100.0, 100.0));
    }

    #[test]
    fn each_metric_is_checked_and_reported_percent_ignored() {
        for metric in ["lines", "functions"] {
            let mut doc = json::parse(&format!(
                r#"{{"data": [{{"files": [{}]}}]}}"#,
                record_json(OWNER, "100", "95")
            ))
            .unwrap();
            if let Json::Object(root_obj) = &mut doc
                && let Some(Json::Array(data)) = root_obj.get_mut("data")
                && let Json::Object(d0) = &mut data[0]
                && let Some(Json::Array(files)) = d0.get_mut("files")
                && let Json::Object(f0) = &mut files[0]
                && let Some(Json::Object(summary)) = f0.get_mut("summary")
                && let Some(Json::Object(m)) = summary.get_mut(metric)
            {
                m.insert("covered".to_owned(), Json::Int(94));
            }
            let idx = ReportIndex::from_json(&doc);
            let err = check(&idx, OWNER).unwrap_err();
            assert!(err.contains(metric), "expected {metric} in {err}");
        }
    }

    #[test]
    fn missing_duplicate_and_similar_paths_fail() {
        let empty = ReportIndex::from_json(&json::parse(r#"{"data": []}"#).unwrap());
        let dup = report_from(&[
            record_json(OWNER, "100", "95"),
            record_json(OWNER, "100", "95"),
        ]);
        let sim = report_from(&[record_json(&format!("not{OWNER}"), "100", "95")]);
        for idx in [&empty, &dup, &sim] {
            let err = check(idx, OWNER).unwrap_err();
            assert!(err.contains("exactly one"), "unexpected error: {err}");
        }
    }

    #[test]
    fn relative_and_windows_paths_match() {
        let win = format!("C:\\project\\{}", OWNER.replace('/', "\\"));
        let rel = format!("./{OWNER}");
        for name in [OWNER, rel.as_str(), win.as_str()] {
            let escaped = name.replace('\\', "\\\\");
            let doc = json::parse(&format!(
                r#"{{"data": [{{"files": [{{"filename": "{escaped}", "summary": {{"lines": {{"count": 100, "covered": 95}}, "functions": {{"count": 100, "covered": 95}}}}}}]}}]}}"#
            ))
            .unwrap();
            let idx = ReportIndex::from_json(&doc);
            assert_eq!(check(&idx, OWNER).unwrap().0, 95.0);
        }
    }

    #[test]
    fn invalid_counts_fail() {
        for (count, covered) in [
            ("0", "0"),
            ("3", "4"),
            ("4", "-1"),
            ("true", "1"),
            ("4", "false"),
        ] {
            let idx = report_from(&[record_json(OWNER, count, covered)]);
            let err = check(&idx, OWNER).unwrap_err();
            assert!(err.contains("invalid"), "expected invalid in {err}");
        }
    }

    #[test]
    fn run_checks_every_owner() {
        let dir = build_tree(&[
            (OWNER, "pub fn rule() {}\n"),
            ("rust/crates/ehviewer-demo/src/lib.rs", "pub fn run() {}\n"),
        ]);
        let report_path = dir.path().join("coverage.json");
        let f1 = record_json(OWNER, "100", "95");
        let f2 = record_json("rust/crates/ehviewer-demo/src/lib.rs", "100", "95");
        fs::write(
            &report_path,
            format!(r#"{{"data": [{{"files": [{f1}, {f2}]}}]}}"#),
        )
        .unwrap();
        assert!(run(dir.path(), false, Some(&report_path)).is_ok());

        let bad_f2 = record_json("rust/crates/ehviewer-demo/src/lib.rs", "100", "10");
        fs::write(
            &report_path,
            format!(r#"{{"data": [{{"files": [{f1}, {bad_f2}]}}]}}"#),
        )
        .unwrap();
        assert!(run(dir.path(), false, Some(&report_path)).is_err());

        fs::write(
            &report_path,
            format!(r#"{{"data": [{{"files": [{f1}]}}]}}"#),
        )
        .unwrap();
        assert!(run(dir.path(), false, Some(&report_path)).is_err());

        assert!(run(dir.path(), false, Some(&dir.path().join("missing.json"))).is_err());
    }
}
