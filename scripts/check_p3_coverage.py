#!/usr/bin/env python3
"""Gate each P3 production owner independently; no cross-owner/test coverage borrowing."""
import re
import subprocess
from pathlib import Path

RUST_ROOT = Path(__file__).resolve().parents[1]
OWNERS = (
    ("eh_domain", "file_rules", "crates/eh_domain/src/file_rules/mod.rs"),
    ("eh_domain", "text_spans", "crates/eh_domain/src/text_spans/mod.rs"),
    ("eh_archive", "production_zip", "crates/eh_archive/src/production_zip/mod.rs"),
    ("eh_archive", "production_tar", "crates/eh_archive/src/production_tar/mod.rs"),
    ("eh_archive", "archive_filters", "crates/eh_archive/src/archive_filters/mod.rs"),
    ("eh_codec_limits", "", "crates/eh_codec_limits/src/lib.rs"),
    ("eh_image", "webp", "crates/eh_image/src/webp/mod.rs"),
)


def main(owners=OWNERS, prefix="p3"):
    sources = sorted(RUST_ROOT.glob("crates/*/src/**/*.rs"))
    sources += sorted(RUST_ROOT.glob("apps/*/src/**/*.rs"))
    for patch in ("zip", "lzma-rust2", "image-webp"):
        sources += sorted((RUST_ROOT / "vendor" / patch).rglob("*.rs"))
    output = RUST_ROOT / "target/llvm-cov"
    output.mkdir(parents=True, exist_ok=True)
    for package, module, relative_path in owners:
        owned = RUST_ROOT / relative_path
        excluded = "|".join(re.escape(str(path)) + "$" for path in sources if path != owned)
        name = module.replace("::", "-") if module else "decoder-limits"
        if sum(owner_module == module for _, owner_module, _ in owners) > 1:
            name = f"{package}-{name}"
        selector = f"{module}::tests::" if module else "tests::"
        artifact = output / f"{prefix}-{name}.lcov"
        subprocess.run(["cargo", "llvm-cov", "clean", "--workspace"], cwd=RUST_ROOT, check=True)
        subprocess.run([
            "cargo", "llvm-cov", "--package", package, "--lib",
            "--ignore-filename-regex", f"({excluded})",
            "--lcov", "--output-path", str(artifact),
            "--fail-under-lines", "95", "--fail-under-functions", "95",
            "--", selector,
        ], cwd=RUST_ROOT, check=True)
        records = artifact.read_text().split("end_of_record")
        measured = [record for record in records if "SF:" in record]
        if len(measured) != 1 or f"SF:{owned}" not in measured[0]:
            raise SystemExit(f"{module}: unexpected production coverage denominator")
        totals = dict(re.findall(r"^(LF|LH|FNF|FNH):(\d+)$", measured[0], re.MULTILINE))
        print(f"{name}: lines {totals['LH']}/{totals['LF']}, functions {totals['FNH']}/{totals['FNF']}", flush=True)


if __name__ == "__main__":
    main()
