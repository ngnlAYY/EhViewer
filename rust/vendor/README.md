# Vendored crates

Patched copies of upstream crates, selected by `[patch.crates-io]` in the root
`Cargo.toml`. The patches put codec allocations under the budgets of
`ehviewer-codec-limits` and reject malformed input that upstream accepts or
panics on; the `zip` one also reads archives that repeat an entry name and
backports security fixes. Keep the rest identical to upstream. On an upgrade,
diff the copy against the published crate of its version and carry these
changes over. `cargo audit` skips path crates, so look up their advisories by
crate name on each upgrade or audit.

| Crate | Upstream | Changes |
| --- | --- | --- |
| `image-webp` | 0.2.4 | `allocation.rs` adds fallible, budgeted buffers; `decoder.rs`, `extended.rs`, `huffman.rs`, `lossless.rs` and `vp8.rs` allocate through it. `decoder.rs` adds `read_rgba`, which decodes a static image straight into an RGBA buffer. `decoder.rs` rejects an animation frame with an alpha chunk whose VP8 size differs from the frame header's. `Cargo.toml` depends on `ehviewer-codec-limits` and has no dev-dependencies. |
| `lzma-rust2` | 0.18.0 | `lib.rs` declares `limits`. `limits.rs` re-exports the budget hooks (no-ops without `std`); `lz/lz_decoder.rs` checks and reserves each dictionary, and `xz.rs` checks the index record count. `Cargo.toml` depends on `ehviewer-codec-limits` under `std` and has no examples, tests, benches or dev-dependencies. |
| `sevenz-rust2` | 0.21.4 | `decoder.rs` checks the declared PPMd model size against `lzma_rust2::limits` before allocating it. `Cargo.toml` has no examples, tests or dev-dependencies. |
| `zip` | 8.6.0 | `compression.rs` reserves the PPMd model through `lzma_rust2::limits` before decoding an entry and holds the reservation with the decoder. `read/config.rs` and `read/zip_archive.rs` add `Config::indexed_entries`, which keeps entries of the same name apart by their index. `aes.rs` fails an encrypted entry whose data ends early (RUSTSEC-2026-0545; this covers entries the decoder reads to the end only, so a compressed entry whose decoder stops first is not authenticated). The legacy decoders in `legacy/` cap their preallocation (RUSTSEC-2026-0547). `Cargo.toml` makes `ppmd` depend on `lzma-rust2`, pins that to `=0.18.0` and has no dev-dependencies other than the target-specific ones of upstream. |
