# ehviewer-codec-limits

Thread-scoped allocation limits for codec input. Inside a scope, dictionaries,
PPMd models and XZ indexes are checked against a per-decoder and a shared
budget before they are allocated; outside one, codecs behave as upstream.

The vendored zip, lzma-rust2, sevenz-rust2 and image-webp patches call it, which is why it
has no workspace dependencies of its own.

## Evidence and gates

`src/tests/` covers nesting, unwinding and budget exhaustion; every source with
code has a 95% line and function gate (`cargo xtask coverage --run`).
