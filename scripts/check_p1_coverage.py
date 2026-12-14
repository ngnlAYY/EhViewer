#!/usr/bin/env python3
"""Gate each P1 production owner independently; no cross-owner/test coverage borrowing."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_net", "tag_translation", "crates/eh_net/src/tag_translation/mod.rs"),
    ("eh_net", "gallery::request", "crates/eh_net/src/gallery/request.rs"),
    ("eh_domain", "gallery_enrichment", "crates/eh_domain/src/gallery_enrichment/mod.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "p1")
