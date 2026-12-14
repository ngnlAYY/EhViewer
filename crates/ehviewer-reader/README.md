# ehviewer-reader

Page loaders for the reader, independent of any UI toolkit. One `PageLoader`
API serves a gallery fetched by the spider and an archive on disk.

## Modules

- `loader`: `PageLoader`, the page list, request, retry, force reload and
  original-image requests, the preload window and cancellation, built on the
  schedule planner of `ehviewer-domain`.
- `page`: `Page` and `PageStatus` (wait, loading with progress, ready,
  failed with a message), observable through a watch channel.
- `memory`: `MemoryPolicy` and the size-weighted cache of decoded images;
  decoding that runs out of memory frees idle entries and tries again.
- `picture`: `Image`, the decoded value with its user count, and `Content`
  (RGBA frames, durations, play count, format, alpha, residency).
- `decode`: `Decoder`, `StandardDecoder` and `DecodeOptions`; dimension and
  byte limits, power-of-two down-sampling, border crop, and the hardware or
  software residency decision as data. `PlatformFormat` names the formats only
  the platform decoder reads (HEIC from API 28, AVIF from API 31).
- `eh`: `EhPageLoader` over the spider `Queen`, taken from the `Registry` in
  reader mode.
- `archive`: `ArchivePageLoader` over ZIP, 7z, RAR and TAR archives, plain or
  gzip or xz compressed, read through `ehviewer_archive::image_archive`; a
  missing password is the typed `Opening::PasswordRequired` state.

## Limits

- AVIF, HEIC and HEIF images fail with `Error::PlatformRequired`.
- Animations keep their native size in CPU memory, within a byte budget.

## Evidence and gates

Tests use loopback servers on 127.0.0.1, archives built in temp directories and
the images in `test_data/reader/`. The crate has the 95% line and function
coverage gate.
