#!/usr/bin/env python3
"""Require at least 95% line and function coverage of every owner file.

Reads one `cargo llvm-cov --workspace --lib --tests --json` report; `--run`
produces it first. Each owner needs exactly one record and is checked on its
own. This gate measures host tests only, not Android, visuals or devices.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPORT = ROOT / "build/coverage/coverage.json"
MINIMUM = 95
OWNERS = (
    "crates/ehviewer-archive/src/archive_filters/mod.rs",
    "crates/ehviewer-archive/src/production_tar/mod.rs",
    "crates/ehviewer-archive/src/production_zip/mod.rs",
    "crates/ehviewer-archive/src/update_package/mod.rs",
    "crates/ehviewer-codec-limits/src/lib.rs",
    "crates/ehviewer-database/src/delegate/mod.rs",
    "crates/ehviewer-database/src/migrations/mod.rs",
    "crates/ehviewer-domain/src/backup_import/mod.rs",
    "crates/ehviewer-domain/src/bbcode/diff.rs",
    "crates/ehviewer-domain/src/bbcode/mod.rs",
    "crates/ehviewer-domain/src/catalog_state/mod.rs",
    "crates/ehviewer-domain/src/comic_info_policy/mod.rs",
    "crates/ehviewer-domain/src/comment_display/mod.rs",
    "crates/ehviewer-domain/src/display_rules/mod.rs",
    "crates/ehviewer-domain/src/download_files/mod.rs",
    "crates/ehviewer-domain/src/download_metadata/mod.rs",
    "crates/ehviewer-domain/src/download_startup/mod.rs",
    "crates/ehviewer-domain/src/entry_actions/mod.rs",
    "crates/ehviewer-domain/src/favorite_batch/mod.rs",
    "crates/ehviewer-domain/src/file_rules/mod.rs",
    "crates/ehviewer-domain/src/gallery_actions/mod.rs",
    "crates/ehviewer-domain/src/gallery_enrichment/mod.rs",
    "crates/ehviewer-domain/src/label_rules/mod.rs",
    "crates/ehviewer-domain/src/list_order/mod.rs",
    "crates/ehviewer-domain/src/preview_paging/mod.rs",
    "crates/ehviewer-domain/src/quick_search/mod.rs",
    "crates/ehviewer-domain/src/reader_navigation/mod.rs",
    "crates/ehviewer-domain/src/reader_policy/mod.rs",
    "crates/ehviewer-domain/src/screen/about.rs",
    "crates/ehviewer-domain/src/screen/advanced.rs",
    "crates/ehviewer-domain/src/screen/common_operations.rs",
    "crates/ehviewer-domain/src/screen/download.rs",
    "crates/ehviewer-domain/src/screen/eh_settings.rs",
    "crates/ehviewer-domain/src/screen/favorites.rs",
    "crates/ehviewer-domain/src/screen/filter.rs",
    "crates/ehviewer-domain/src/screen/gallery_comments.rs",
    "crates/ehviewer-domain/src/screen/gallery_detail.rs",
    "crates/ehviewer-domain/src/screen/gallery_detail_body.rs",
    "crates/ehviewer-domain/src/screen/gallery_list.rs",
    "crates/ehviewer-domain/src/screen/history.rs",
    "crates/ehviewer-domain/src/screen/image_limits.rs",
    "crates/ehviewer-domain/src/screen/image_search.rs",
    "crates/ehviewer-domain/src/screen/list_paging.rs",
    "crates/ehviewer-domain/src/screen/list_pull.rs",
    "crates/ehviewer-domain/src/screen/list_selection.rs",
    "crates/ehviewer-domain/src/screen/page_actions.rs",
    "crates/ehviewer-domain/src/screen/privacy.rs",
    "crates/ehviewer-domain/src/screen/progress.rs",
    "crates/ehviewer-domain/src/screen/quick_searches.rs",
    "crates/ehviewer-domain/src/screen/reader.rs",
    "crates/ehviewer-domain/src/screen/search_bar.rs",
    "crates/ehviewer-domain/src/screen/security.rs",
    "crates/ehviewer-domain/src/screen/sign_in.rs",
    "crates/ehviewer-domain/src/screen/web_view_sign_in.rs",
    "crates/ehviewer-domain/src/session/lifecycle.rs",
    "crates/ehviewer-domain/src/session/mod.rs",
    "crates/ehviewer-domain/src/session/sign_in.rs",
    "crates/ehviewer-domain/src/spider_info/mod.rs",
    "crates/ehviewer-domain/src/spider_info/preview_tokens.rs",
    "crates/ehviewer-domain/src/storage_rules/mod.rs",
    "crates/ehviewer-domain/src/text_spans/mod.rs",
    "crates/ehviewer-domain/src/thumbnail_flow/mod.rs",
    "crates/ehviewer-domain/src/transfer_speed/mod.rs",
    "crates/ehviewer-domain/src/update_policy/mod.rs",
    "crates/ehviewer-image/src/crop_policy/mod.rs",
    "crates/ehviewer-image/src/webp/mod.rs",
    "crates/ehviewer-net/src/cache_keys/mod.rs",
    "crates/ehviewer-net/src/cookie/base64.rs",
    "crates/ehviewer-net/src/cookie/client.rs",
    "crates/ehviewer-net/src/cookie/codec.rs",
    "crates/ehviewer-net/src/cookie/date.rs",
    "crates/ehviewer-net/src/cookie/mod.rs",
    "crates/ehviewer-net/src/cookie/server.rs",
    "crates/ehviewer-net/src/cookie/store.rs",
    "crates/ehviewer-net/src/engine_decision/mod.rs",
    "crates/ehviewer-net/src/exchange/mod.rs",
    "crates/ehviewer-net/src/gallery/request.rs",
    "crates/ehviewer-net/src/http_defaults/mod.rs",
    "crates/ehviewer-net/src/tag_translation/mod.rs",
    "crates/ehviewer-net/src/updater/mod.rs",
    "crates/ehviewer-preferences/src/datastore/preferences.rs",
    "crates/ehviewer-preferences/src/datastore/store.rs",
    "crates/ehviewer-preferences/src/datastore/wire.rs",
    "crates/ehviewer-signin/src/layout/mod.rs",
    "crates/ehviewer-signin/src/state/mod.rs",
    "crates/ehviewer-storage/src/backup/import.rs",
    "crates/ehviewer-storage/src/backup/mod.rs",
    "crates/ehviewer-storage/src/downloads/mod.rs",
    "crates/ehviewer-storage/src/downloads/writes.rs",
    "crates/ehviewer-storage/src/framework_open/mod.rs",
    "crates/ehviewer-storage/src/icu_like/mod.rs",
    "crates/ehviewer-storage/src/inspection/mod.rs",
    "crates/ehviewer-storage/src/invalidation/mod.rs",
    "crates/ehviewer-storage/src/library/mod.rs",
    "crates/ehviewer-storage/src/library/writes.rs",
    "crates/ehviewer-storage/src/lists/mod.rs",
    "crates/ehviewer-storage/src/lists/writes.rs",
    "crates/ehviewer-storage/src/paging/mod.rs",
    "crates/ehviewer-storage/src/query/mod.rs",
    "crates/ehviewer-storage/src/room_open/mod.rs",
    "crates/ehviewer-storage/src/room_values/mod.rs",
    "crates/ehviewer-storage/src/room_writes/mod.rs",
    "crates/ehviewer-storage/src/suggestions/mod.rs",
    "crates/ehviewer-storage/src/suggestions/writes.rs",
    "crates/ehviewer-storage/src/validation/mod.rs",
    "crates/ehviewer-storage/src/writer/mod.rs",
    "crates/ehviewer-text-input/src/ime/mod.rs",
    "crates/ehviewer-theme/src/color/mod.rs",
    "crates/ehviewer-ui/src/signin/artwork/mod.rs",
)


def check(report: dict, owner: str) -> dict[str, float]:
    """Both metrics of one owner, each at least MINIMUM percent."""
    if owner not in OWNERS:
        raise ValueError(f"Unsupported coverage owner: {owner}")
    files = [
        file
        for data in report.get("data", [])
        for file in data.get("files", [])
        if str(file.get("filename", "")).replace("\\", "/").removeprefix("./") == owner
        or str(file.get("filename", "")).replace("\\", "/").endswith("/" + owner)
    ]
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


def main(arguments: list[str] | None = None) -> int:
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
            cwd=ROOT,
            check=True,
        )
    try:
        report = json.loads(args.report.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"Coverage report unreadable: {error}", file=sys.stderr)
        return 1
    failures = 0
    for owner in OWNERS:
        try:
            percentages = check(report, owner)
        except (ValueError, TypeError, AttributeError) as error:
            print(f"FAIL {error}")
            failures += 1
        else:
            print(f"{owner}: lines {percentages['lines']:.2f}%, functions {percentages['functions']:.2f}%")
    print(f"{len(OWNERS) - failures}/{len(OWNERS)} owners at {MINIMUM}% or more")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
