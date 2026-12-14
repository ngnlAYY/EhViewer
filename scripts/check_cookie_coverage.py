#!/usr/bin/env python3
"""Gate the Ktor cookie codec owners independently at 95%."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_net", "cookie", "crates/eh_net/src/cookie/mod.rs"),
    ("eh_net", "cookie::base64", "crates/eh_net/src/cookie/base64.rs"),
    ("eh_net", "cookie::client", "crates/eh_net/src/cookie/client.rs"),
    ("eh_net", "cookie::codec", "crates/eh_net/src/cookie/codec.rs"),
    ("eh_net", "cookie::date", "crates/eh_net/src/cookie/date.rs"),
    ("eh_net", "cookie::server", "crates/eh_net/src/cookie/server.rs"),
    ("eh_net", "cookie::store", "crates/eh_net/src/cookie/store.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "cookie")
