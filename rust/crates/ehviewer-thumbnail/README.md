# ehviewer-thumbnail

The thumbnail and image loader of the lists, the detail page, the preview grid,
the avatar and the comments, independent of any UI toolkit. A `Thumbnails`
value turns a typed `Request` into a decoded `Image` of the reader's picture
type (`ehviewer-reader`).

## Modules

- `request`: `Request` and its constructors: `gallery` (a cover under its
  thumbnail key, with the gallery's `Download`), `preview` (a standalone or
  sprite preview under its image key, with the sprite's `Clip`), `picture` (the
  avatar and the comments, with the box the picture fills) and `url` (a bare
  address); `just_download` only warms the disk cache.
- `loader`: `Thumbnails::load`, `Services` and `Config`.
- `memory`: `MemoryBudget`, the size of the UI's cache of decoded images: a
  quarter of the heap (15% on a low-RAM device).
- `downloaded`: `Galleries`, the port to the download directories.
- `error`: `Error`.
- `prefetch`: the prefetch distances (5 and 10 in the lists, 6 and 20 in the
  preview grid) and `around`.

## Behaviour

- The disk cache is read first, then the network. Decoded images are not kept.
- Requests get their bytes one at a time per disk key: the ones that come
  during a fetch (a cover that is warmed and shown, the previews of one sprite)
  find its answer in the disk cache and decode at the same time. When the fetch
  leaves no entry, the requests that waited fetch at the same time. Dropping
  the future of a load cancels it.
- A request that only warms the disk cache ends without reading the entry the
  disk cache already holds, and without reading a thumbnail file or first page
  that serves it from the download directory.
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
- A gallery whose cover is local and that has no thumbnail file takes the cover
  from its first page, shrunk by powers of two to sides of at least 512. A
  shrunk, opaque cover is stored as PNG in the disk cache under the digest of
  the page's bytes, so the page decodes once until it changes or the entry is
  evicted. At most two first pages decode at a time.
- Decoding is the reader's `decode_with`: the first frame of an animated GIF or
  WebP, hardware residency at any size, and the original size, except for a
  cover that may come from a first page and for a `picture`. A `picture` is shrunk by powers of two
  while both sides stay at or above the longer side of the box its address is
  shown in (`ehviewer_domain::comment_display::display_size`).

## Dependencies

`ehviewer-domain`, `ehviewer-locks`, `ehviewer-net`, `ehviewer-http`, `ehviewer-engine`,
`ehviewer-spider` (the disk cache and directory traits),
`ehviewer-reader`, and `image` to encode the stored first-page covers.

## Evidence and gates

Tests use loopback servers on 127.0.0.1, temp directories and the images in
`test_data/reader/`.
