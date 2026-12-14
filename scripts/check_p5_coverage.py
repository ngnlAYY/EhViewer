#!/usr/bin/env python3
"""Gate backup import and download metadata as independent production owners."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_domain", "backup_import", "crates/eh_domain/src/backup_import/mod.rs"),
    ("eh_domain", "download_metadata", "crates/eh_domain/src/download_metadata/mod.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "p5")
