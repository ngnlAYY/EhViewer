# ehviewer-thumbnail

The thumbnail and image loader of the lists, the detail page, the preview grid,
the avatar and the comments, independent of any UI toolkit. A `Thumbnails`
value turns a typed `Request` into a decoded `Image` of the reader's picture
type (`ehviewer-reader`).

## Modules

- `request`: `Request` and its constructors: `gallery` (a cover under its
  thumbnail key, with the gallery's `Download`), `preview` (a standalone or
  sprite preview under its image key, with the sprite's `Clip`), `url` (the
  avatar) and `comment_image`; `just_download` only warms the disk cache.
  `CachePolicy`, `Decode`, the crossfade (300 ms) and the hardware threshold
  (16384 px) are data.
- `loader`: `Thumbnails::load` and the memory pressure calls, `Services`,
  `Config`, the result `Loaded` with its `Origin` (memory cache, joined
  load, disk, network) and `PixelFormat` (16 bits per pixel for opaque still
  images before API 26, which have no hardware bitmaps).
- `memory`: `MemoryBudget`, a quarter of the heap (15% on a low-RAM device),
  and the cache behind it: least recently used by size, with a weak tier that
  keeps an evicted image reachable while a caller holds it.
- `downloaded`: `Galleries`, the port to the download directories.
- `error`: `Error`, and `Failed`, which pairs it with the `ErrorImage` the
  target shows.
- `prefetch`: the prefetch distances (5 and 10 in the lists, 6 and 20 in the
  preview grid) and `around`.

## Behaviour

- Requests with the same memory key load one at a time; later ones find the
  image in the memory cache and report `Origin::Memory`. Requests without a
  memory key that read the disk cache get their bytes one at a time per disk
  key: the ones that come during a fetch (a cover that is warmed and shown,
  the previews of one sprite) find its answer in the disk cache, report
  `Origin::Disk` and decode at the same time. When the fetch leaves no entry,
  the requests that waited fetch at the same time. Dropping the future of a
  load cancels it.
- A request that only warms the disk cache ends without reading the entry the
  disk cache already holds.
- The memory cache is read first, then the disk cache, then the network. A
  cached image whose residency is hardware does not serve a request that
  disallows hardware.
- The disk cache stores a response under the SHA-1 of the disk key, tagged
  with its status: 2xx responses store their body, and 300, 301, 404, 405,
  410, 414 and 501 store the failure. Other statuses, empty bodies and failed
  decodes are not stored as failures.
- The network fetch is a `GET` through the engine's transport (cookies,
  default headers, redirects) within the client's request timeout.
- A gallery with a download directory keeps its thumbnail there as
  `thumb.<extension of the key>`: the stored key is updated first, the file is
  read when it exists and decodes, and otherwise the fetched bytes are copied
  into it. The steps follow `ehviewer_domain::thumbnail_flow`.
- Decoding is the reader's `decode_with`: original size, animated GIF and
  WebP, the hardware or software residency, and the border crop of
  `ehviewer-image` when the request asks.

## Dependencies

`ehviewer-domain`, `ehviewer-net`, `ehviewer-http`, `ehviewer-engine`,
`ehviewer-spider` (the disk cache and directory traits) and
`ehviewer-reader`.

## Evidence and gates

Tests use loopback servers on 127.0.0.1, temp directories and the images in
`test_data/reader/`. The crate has the 95% line and function coverage gate.
