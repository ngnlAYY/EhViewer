#!/usr/bin/env python3
"""Gate each P2 production owner independently; no cross-owner/test coverage borrowing."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_domain", "reader_policy", "crates/eh_domain/src/reader_policy/mod.rs"),
    ("eh_domain", "transfer_speed", "crates/eh_domain/src/transfer_speed/mod.rs"),
    ("eh_domain", "spider_info", "crates/eh_domain/src/spider_info/mod.rs"),
    ("eh_net", "cache_keys", "crates/eh_net/src/cache_keys/mod.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "p2")
