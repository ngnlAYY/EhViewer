# Vendored crates

Patched copies of upstream crates, selected by `[patch.crates-io]` in the root
`Cargo.toml`. The patches put codec allocations under the budgets of
`ehviewer-codec-limits`, and the `zip` one also reads archives that repeat an
entry name; keep the rest identical to upstream. On an upgrade, diff the copy
against the published crate of its version and carry these changes over.

| Crate | Upstream | Changes |
| --- | --- | --- |
| `image-webp` | 0.2.4 | `allocation.rs` adds fallible, budgeted buffers; `decoder.rs`, `extended.rs`, `huffman.rs`, `lossless.rs` and `vp8.rs` allocate through it. `decoder.rs` adds `read_rgba`, which decodes a static image straight into an RGBA buffer. `Cargo.toml` depends on `ehviewer-codec-limits` and has no dev-dependencies. |
| `lzma-rust2` | 0.18.0 | `lib.rs` declares `limits`. `limits.rs` re-exports the budget hooks (no-ops without `std`); `lz/lz_decoder.rs` checks and reserves each dictionary, and `xz.rs` checks the index record count. `Cargo.toml` depends on `ehviewer-codec-limits` under `std` and has no examples, tests, benches or dev-dependencies. |
| `sevenz-rust2` | 0.21.4 | `decoder.rs` checks the declared PPMd model size against `lzma_rust2::limits` before allocating it. `Cargo.toml` has no examples, tests or dev-dependencies. |
| `zip` | 8.6.0 | `compression.rs` reserves the PPMd model through `lzma_rust2::limits` before decoding an entry and holds the reservation with the decoder. `read/config.rs` and `read/zip_archive.rs` add `Config::indexed_entries`, which keeps entries of the same name apart by their index. `Cargo.toml` makes `ppmd` depend on `lzma-rust2`, pins that to `=0.18.0` and has no dev-dependencies other than the target-specific ones of upstream. |
