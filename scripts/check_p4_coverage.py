#!/usr/bin/env python3
"""Gate P4 portable rules as separate production owners."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_domain", "bbcode", "crates/eh_domain/src/bbcode/mod.rs"),
    ("eh_domain", "bbcode::diff", "crates/eh_domain/src/bbcode/diff.rs"),
    ("eh_domain", "comic_info_policy", "crates/eh_domain/src/comic_info_policy/mod.rs"),
    ("eh_domain", "storage_rules", "crates/eh_domain/src/storage_rules/mod.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "p4")
