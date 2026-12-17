#!/usr/bin/env python3
"""Require at least 95% line and function coverage of every production source.

Reads one `cargo llvm-cov --workspace --lib --tests --json` report; `--run`
produces it first. Every Rust file under `rust/crates/*/src` and `rust/apps/*/src`
outside tests is an owner when it defines a function with a body or has a
record in the report, and each owner is checked on its own. Files in EXEMPT run only on a
device or only draw; this gate measures host tests, not Android or visuals.
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPORT = ROOT / "build/coverage/coverage.json"
MINIMUM = 95
EXEMPT = {
    "rust/apps/ehviewer/src/daily_check_worker/mod.rs": "the native method of the DailyCheckWorker class over JNI, device only",
    "rust/apps/ehviewer/src/entry/mod.rs": "the native methods of the NativeHost class over JNI and the logcat logger, device only",
    "rust/apps/ehviewer/src/ffi/launch.rs": "starts the process's services with the Android platform, device only",
    "rust/apps/ehviewer/src/services/android.rs": "the Android platform over JNI, device only",
    "rust/crates/ehviewer-android/src/daily/notifier.rs": "HtmlCompat, NotificationCompat and PendingIntentCompat calls, device only",
    "rust/crates/ehviewer-android/src/daily/work.rs": "WorkManager and time zone calls, device only",
    "rust/crates/ehviewer-android/src/install/mod.rs": "FileProvider, installer intent and settings screen calls, device only",
    "rust/crates/ehviewer-android/src/images/calls.rs": "android.graphics.ImageDecoder calls, device only",
    "rust/crates/ehviewer-android/src/cookies/completion.rs": "the removeAllCookies callback, device only",
    "rust/crates/ehviewer-android/src/cookies/mod.rs": "WebView CookieManager calls, device only",
    "rust/crates/ehviewer-android/src/effects/app_links.rs": "DomainVerificationManager calls through JNI, device only",
    "rust/crates/ehviewer-android/src/effects/authentication.rs": "BiometricManager and BiometricPrompt calls, device only",
    "rust/crates/ehviewer-android/src/effects/clipboard.rs": "ClipboardManager and ClipData calls, device only",
    "rust/crates/ehviewer-android/src/effects/downloads.rs": "DownloadManager request and enqueue calls, device only",
    "rust/crates/ehviewer-android/src/effects/gallery.rs": "MediaStore, ContentResolver and Environment calls, device only",
    "rust/crates/ehviewer-android/src/effects/install.rs": "package install effect over the installer and settings intents, device only",
    "rust/crates/ehviewer-android/src/effects/intents.rs": "chooser, custom tab, view and settings intent calls, device only",
    "rust/crates/ehviewer-android/src/effects/locale.rs": "AppCompatDelegate application locale calls, device only",
    "rust/crates/ehviewer-android/src/effects/mod.rs": "the Effects implementation over JNI, device only",
    "rust/crates/ehviewer-android/src/effects/native.rs": "native methods of the EffectResult and AuthenticationResult classes, device only",
    "rust/crates/ehviewer-android/src/effects/network.rs": "ConnectivityManager call, device only",
    "rust/crates/ehviewer-android/src/effects/provider.rs": "FileProvider.getUriForFile calls, device only",
    "rust/crates/ehviewer-android/src/effects/pickers.rs": "activity result registry and permission calls, device only",
    "rust/crates/ehviewer-android/src/effects/window.rs": "window flag, orientation, brightness and insets controller calls, device only",
    "rust/crates/ehviewer-android/src/entry/native.rs": "native methods of the MainActivity and ShortcutsActivity classes, device only",
    "rust/crates/ehviewer-android/src/entry/read.rs": "android.content.Intent reads, device only",
    "rust/crates/ehviewer-android/src/environment/device.rs": "package manager and Build class reads through JNI, device only",
    "rust/crates/ehviewer-android/src/environment/mod.rs": "application directories and device facts through JNI, device only",
    "rust/crates/ehviewer-android/src/environment/zone.rs": "TimeZone.getDefault offset read through JNI, device only",
    "rust/crates/ehviewer-android/src/saf/mod.rs": "content resolver and DocumentsContract entry points, device only",
    "rust/crates/ehviewer-android/src/saf/permissions.rs": "persisted URI permission calls, device only",
    "rust/crates/ehviewer-android/src/saf/store.rs": "DocumentsContract and ContentResolver calls, device only",
    "rust/crates/ehviewer-android/src/runtime/mod.rs": "JNI access to the JVM, the Context and the main thread queue, device only",
    "rust/crates/ehviewer-android/src/service/builder.rs": "NotificationCompat.Builder and PendingIntent calls, device only",
    "rust/crates/ehviewer-android/src/service/native.rs": "native methods of the DownloadService class, device only",
    "rust/crates/ehviewer-android/src/service/resources.rs": "string and plural resource reads, device only",
    "rust/crates/ehviewer-android/src/service/system.rs": "notification manager, power manager and Service calls, device only",
    "rust/crates/ehviewer-android/src/webview/calls.rs": "android.webkit.WebView and FrameLayout calls on the main thread, device only",
    "rust/crates/ehviewer-android/src/webview/native.rs": "native methods of the WebPageClient and WebPageProgress classes, device only",
    "rust/crates/ehviewer-android/src/webview/surface.rs": "the main-thread queue over the WebView calls and the cookie store adapter, device only",
    "rust/crates/ehviewer-android/src/trust/mod.rs": "platform verifier initialization, device only",
}
FUNCTION = re.compile(
    r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:unsafe\s+)?(?:extern\s+"C"\s+)?fn\s',
    re.MULTILINE,
)


def test_only(path: Path) -> bool:
    """Whether a parent declares the module under `#[cfg(test)]`."""
    name = path.parent.name if path.name == "mod.rs" else path.stem
    directory = path.parent.parent if path.name == "mod.rs" else path.parent
    declaration = re.compile(
        r"#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+" + re.escape(name) + r"\s*;"
    )
    parents = [directory / "mod.rs", directory / "lib.rs", directory / "main.rs"]
    parents.append(directory.with_suffix(".rs"))
    return any(
        parent.is_file() and declaration.search(parent.read_text(encoding="utf-8"))
        for parent in parents
    )


def sources(root: Path = ROOT) -> list[str]:
    """Production Rust files, as paths relative to `root`."""
    found = []
    for pattern in ("rust/crates/*/src/**/*.rs", "rust/apps/*/src/**/*.rs"):
        for path in root.glob(pattern):
            relative = path.relative_to(root).as_posix()
            if not re.search(r"(^|/)tests?(\.rs|/)", relative) and not test_only(path):
                found.append(relative)
    return sorted(found)


def has_body(text: str, start: int) -> bool:
    """Whether the signature from `start` opens a body before it ends with `;`."""
    depth = 0
    for character in text[start:]:
        if character in "([":
            depth += 1
        elif character in ")]":
            depth -= 1
        elif depth == 0 and character == "{":
            return True
        elif depth == 0 and character == ";":
            return False
    return False


def defines_function(path: Path) -> bool:
    """Whether the file defines a function with a body before its first test
    module; a trait's method declarations alone are no code."""
    production = path.read_text(encoding="utf-8").split("#[cfg(test)]", 1)[0]
    return any(has_body(production, match.end()) for match in FUNCTION.finditer(production))


def records(report: dict, source: str) -> list[dict]:
    """Every report record of one source file."""
    return [
        file
        for data in report.get("data", [])
        for file in data.get("files", [])
        if str(file.get("filename", "")).replace("\\", "/").removeprefix("./") == source
        or str(file.get("filename", "")).replace("\\", "/").endswith("/" + source)
    ]


def owners(report: dict, root: Path = ROOT) -> list[str]:
    """Sources with a record or a function, minus EXEMPT."""
    return [
        source
        for source in sources(root)
        if source not in EXEMPT and (records(report, source) or defines_function(root / source))
    ]


def check(report: dict, owner: str) -> dict[str, float]:
    """Both metrics of one owner, each at least MINIMUM percent."""
    files = records(report, owner)
    if len(files) != 1:
        raise ValueError(f"{owner}: coverage requires exactly one record; found {len(files)}")
    percentages = {}
    for name in ("lines", "functions"):
        metric = files[0].get("summary", {}).get(name, {})
        count = metric.get("count")
        covered = metric.get("covered")
        if (
            type(count) is not int
            or type(covered) is not int
            or not 0 <= covered <= count
            or count == 0
        ):
            raise ValueError(f"{owner}: invalid or empty {name} coverage")
        percentage = covered * 100 / count
        if percentage < MINIMUM:
            raise ValueError(f"{owner}: {name} {percentage:.2f}% < {MINIMUM}%")
        percentages[name] = percentage
    return percentages


def main(arguments: list[str] | None = None, root: Path = ROOT) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, nargs="?", default=REPORT)
    parser.add_argument("--run", action="store_true", help="produce the report first")
    args = parser.parse_args(arguments)
    if args.run:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [
                "cargo", "llvm-cov", "--locked", "--workspace", "--lib", "--tests",
                "--json", "--output-path", str(args.report),
            ],
            cwd=root,
            check=True,
        )
    try:
        report = json.loads(args.report.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"Coverage report unreadable: {error}", file=sys.stderr)
        return 1
    checked = owners(report, root)
    failures = 0
    for owner in checked:
        try:
            percentages = check(report, owner)
        except (ValueError, TypeError, AttributeError) as error:
            print(f"FAIL {error}")
            failures += 1
        else:
            print(f"{owner}: lines {percentages['lines']:.2f}%, functions {percentages['functions']:.2f}%")
    print(f"{len(checked) - failures}/{len(checked)} owners at {MINIMUM}% or more")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
