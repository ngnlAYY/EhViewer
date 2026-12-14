# ehviewer-archive

Archives without platform code: the application's CBZ writer and validator,
and bounded readers for the ZIP, TAR and compressed formats galleries arrive
in.

## Modules

- `writer`: deterministic, sequential CBZ writing; the crate root validates
  what it writes (`validate_generated_cbz`).
- `reader`: ZIP/CBZ indexing, sorting and bounded extraction behind opaque
  handles.
- `production_zip`: the full ZIP codec set, encryption and metadata.
- `production_tar`: TAR extended and sparse metadata and streamed members.
- `archive_filters`: bounded seekable views over nested gzip and XZ streams.
- `update_package`: update ZIP selection and extraction, apart from comics.

Decoder allocations are bounded through `ehviewer-codec-limits`; the zip and
lzma-rust2 crates are patched in `vendor/` for that.

## Evidence and gates

Format fixtures sit beside their tests and in `test_data/`. Each owner has an
independent 95% line and function gate in `scripts/check_*_coverage.py`.
