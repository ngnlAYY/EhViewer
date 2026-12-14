#!/usr/bin/env python3
"""Gate the C4 HTTP and session decision owners independently at 95%."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_domain", "session", "crates/eh_domain/src/session/mod.rs"),
    ("eh_domain", "session::lifecycle", "crates/eh_domain/src/session/lifecycle.rs"),
    ("eh_domain", "session::sign_in", "crates/eh_domain/src/session/sign_in.rs"),
    ("eh_net", "engine_decision", "crates/eh_net/src/engine_decision/mod.rs"),
    ("eh_net", "exchange", "crates/eh_net/src/exchange/mod.rs"),
    ("eh_net", "http_defaults", "crates/eh_net/src/http_defaults/mod.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "http")
