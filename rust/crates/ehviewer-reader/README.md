# ehviewer-reader

Page loaders for the reader, independent of any UI toolkit. One `PageLoader`
API serves a gallery fetched by the spider and an archive on disk. Its decoder is
a `Decoder` of `ehviewer-image`, which also owns the `Image` a page shows and
the `Renderer` that can keep its pixels: the loader offers a renderer each still
page as the decode ends.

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
  It caches the reading rendition of a page. `PageLoader::set_view` changes what
  the next decodes are made for without dropping a cached page, and
  `PageLoader::set_crop_border` changes the border crop and decodes every page
  again.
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

## Evidence and gates

Tests use loopback servers on 127.0.0.1, archives built in temp directories and
the images in `test_data/reader/`.
