# Vendored crates

Patched copies of upstream crates, selected by `[patch.crates-io]` in the root
`Cargo.toml`. Each patch puts codec allocations under the budgets of
`ehviewer-codec-limits`; keep the rest identical to upstream. On an upgrade,
diff the copy against the published crate of its version and carry these changes
over.

| Crate | Upstream | Changes |
| --- | --- | --- |
| `image-webp` | 0.2.4 | `allocation.rs` adds fallible, budgeted buffers; `decoder.rs`, `extended.rs`, `huffman.rs`, `lossless.rs` and `vp8.rs` allocate through it. `decoder.rs` adds `read_rgba`, which decodes a static image straight into an RGBA buffer. `Cargo.toml` depends on `ehviewer-codec-limits` and has no dev-dependencies. |
| `lzma-rust2` | 0.18.0 | `lib.rs` declares `limits`. `limits.rs` re-exports the budget hooks (no-ops without `std`); `lz/lz_decoder.rs` checks and reserves each dictionary, and `xz.rs` checks the index record count. `Cargo.toml` depends on `ehviewer-codec-limits` under `std` and has no examples, tests, benches or dev-dependencies. |
| `zip` | 8.6.0 | `compression.rs` reserves the LZMA dictionary through `lzma_rust2::limits` before decoding an entry. |
