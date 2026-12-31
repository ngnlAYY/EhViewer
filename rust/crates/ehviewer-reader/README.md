# ehviewer-reader

Page loaders for the reader, independent of any UI toolkit. One `PageLoader`
API serves a gallery fetched by the spider and an archive on disk.

## Modules

- `loader`: `PageLoader`, the page list, request, retry, force reload and
  original-image requests and the preload window, built on the schedule
  planner of `ehviewer-domain`, and the order of the decodes: the pages a
  viewer holds first, then the stored pages ahead of the reader and half as
  many behind. Two decodes always may run. A third one may while three decodes
  of the largest page source decoded so far fit `MemoryPolicy`'s memory for
  them, and none has run out of memory. A decode of a page nobody holds starts
  only while fewer than two such decodes run, and a held page starts ahead of
  the pages the reader is only near.
  The loader tells its `PageSource` which page is on screen.
  `PageLoader::sharper` decodes the full rendition of a held page that shows
  fewer pixels, for a zoomed viewer: outside the cache and the decode slots,
  one call at a time, the newest ending the older ones, as
  `PageLoader::forget_sharper` does. It changes no page, and every failure
  gives nothing.
  The log tells of each decode the format, the sizes and the time of reading,
  decoding and uploading, and of each page a viewer waited for, until its image,
  its failure or the viewer's leaving, how long that took, how much of it as
  the current page, and for what: its first bytes, the rest of them, a decoder,
  the decode. It names pages by their index alone.
- `page`: `Page` and `PageStatus` (wait, loading with progress, ready,
  failed with a `PageError`), observable through a watch channel.
- `memory`: `MemoryPolicy` and the size-weighted cache of decoded images,
  which keeps the pages a viewer holds and the pages the reader needs
  soonest; decoding that runs out of memory frees idle entries and tries
  again. `MemoryPolicy` also holds the memory three decodes may take at ten
  bytes a source pixel: an eighth of the RAM, and none on a low-RAM device or
  one of unknown RAM.
- `picture`: `Image`, the decoded value with its user count, `Content`
  (RGBA frames, durations, play count, format, alpha, residency), `Playback`
  and
  `Renderer`, which can keep the pixels of a still image in its own memory:
  the loader offers it each still page as the decode ends, and the image
  tells it when its last user is gone.
- `decode`: `Decoder`, `StandardDecoder` and `DecodeOptions`; dimension and
  byte limits, the turn a JPEG's or WebP's Exif orientation asks for,
  power-of-two down-sampling, border crop, and the hardware or
  software residency decision as data, and `Content::source`, the size of the
  image in the file before it is shrunk and cropped. A still page has two
  renditions.
  `Rendition::Full` is the image of those steps. `Rendition::Reading`, which
  the loader caches, is the full one resampled with Catmull-Rom to the short
  side the viewer draws at rest (at least the target box) when the full one is
  1.4 times that, or 1.2 times for a page of more than 24 million bytes;
  otherwise the two are equal. `Content::layout` is the full size either way.
  The viewport, reading mode, scale type and landscape zoom are a `View`,
  which `PageLoader::set_view` changes for the next decodes without dropping
  a cached page; without a viewport, and in the original-size scale type,
  nothing is resampled. PNG, JPEG, GIF, BMP, ICO and
  WBMP (type 0: width and height as multi-byte integers, one bit per pixel,
  rows padded to bytes, clear is black and set is white, always opaque) decode
  in Rust and WebP through the libwebp of `ehviewer-image`. A pixel is
  processed in the one, three or four bytes its image needs for gray levels,
  RGB or RGBA, and an image without transparent pixels is shrunk without alpha
  weights.
  A PNG, and an upright JPEG that is shrunk or resampled, is decoded row by
  row (`decode::stream`): the decoder fills windows of 128 rows, and for an
  image of a million pixels or more a second thread takes them through the
  color conversion, the shrinking and a resampler that holds only the rows it
  still needs. The image in its own size is never in memory, unless it is a
  progressive JPEG, whose coefficients are, or an interlaced PNG, or unless
  nothing shrinks it before its border is cropped. The border crop needs the
  shrunk image, and so the resampling after it. A JPEG whose
  rows end early is decoded again as a whole, which shows what the file still
  holds. Any other image is decoded whole, and one of four million pixels or
  more is resampled on two threads.
  The ICC profile of a still JPEG, PNG or WebP makes its colors sRGB ones. A
  profile that moves no gray level and no color of a sample by more than two
  levels is skipped, and so are one that cannot be read, one of 4 MiB or more
  and that of a JPEG in four inks. Of its tags only the first of each kind that
  describes colors is parsed, so no profile takes much time or memory. A PNG of 16 bits a channel keeps the upper eight.
  `PlatformFormat` names the formats only the platform decoder reads
  (HEIC and HEIF from API 28, AVIF from API 31). `PlatformDecoder` is the
  host's decoder for them: it gets a `PlatformRequest` (format, bytes,
  `DecodeOptions::target_edge`) and returns a `PlatformImage` (pixels, their
  alpha convention and the size in the file), which the reader checks against the limits and
  shrinks, crops and places like any still image.
  `StandardDecoder::with_platform` sets it. `Decoder::set_crop_border`
  changes the border crop of the next decodes; `PageLoader::set_crop_border`
  sets it and decodes every page again.
- `eh`: `EhPageLoader` over the spider `Queen`, taken from the `Registry` in
  reader mode, which tells the queen the page on screen so that it is fetched
  first; an open that its caller drops, and a loader that closes or drops,
  gives the reference back.
- `archive`: `ArchivePageLoader` over ZIP, 7z, RAR and TAR archives, plain or
  gzip or xz compressed, read through `ehviewer_archive::image_archive`; a
  missing password is the typed `Opening::PasswordRequired` state.
  `Config::spool_directory` is where a compressed archive keeps its decoded
  container, and a solid 7z or RAR archive its images, while it is open. A
  page of a solid archive counts as stored once its decoder has kept it or
  given it up, so no decode waits for the decoder, and closing the loader stops
  the decoder.

## Limits

- AVIF, HEIC and HEIF images fail with `Error::PlatformRequired` when the
  host sets no `PlatformDecoder` or the platform lacks the format.
- Animations keep their native size in CPU memory. One of up to
  `KEPT_ANIMATION_BYTES` keeps all its frames; a bigger one keeps the first
  frame and a `Playback`, which decodes each frame as it is asked for, within
  `MAX_ANIMATION_BYTES`. A damaged later frame ends a kept animation before
  it; a playback does not give it or the frames after it.
- A GIF delay of 10 ms or less shows for 100 ms, as does a WebP frame of no
  duration.
- `DecodeOptions::first_frame_only` reads an animation as the still image of
  its first frame.

## Evidence and gates

Tests use loopback servers on 127.0.0.1, archives built in temp directories and
the images in `test_data/reader/`.
