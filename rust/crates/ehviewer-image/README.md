# ehviewer-image

Image decoding on borrowed or owned bytes: no platform bitmap, pointer or file
handle enters this crate. `webp::codec` alone calls C code.

## Modules

- `decode`: `Decoder`, `StandardDecoder`, `decode_with` and `DecodeOptions`, which
  turn a file into `picture::Content`.
- `picture`: `Image`, the decoded value with its user count, `Content`
  (RGBA frames, durations, play count, format, alpha, residency), `Playback`
  and `Renderer`, which can keep the pixels of a still image in its own memory:
  the image tells it when its last user is gone.
- `border`: which uniform black or white border of an RGBA page is cropped.
- `gif`: GIF frames composed one at a time onto a canvas; the size, frame
  count and delays are read without decoding.
- `webp`: WebP through libwebp. `webp::decode` turns a still image into RGB or
  straight RGBA in the caller's buffer, on two threads when it is lossy and
  wide; `webp::header` states its size and alpha channel first, and
  `webp::exif` and `webp::profile` find its Exif data and its ICC profile.
  `webp::AnimationDecoder` reads the container of an animation and composes its
  frames, which libwebp decodes one at a time, into premultiplied canvases.

## Decoding

PNG, JPEG, GIF, BMP, ICO and WBMP (type 0: width and height as multi-byte
integers, one bit per pixel, rows padded to bytes, clear is black and set is
white, always opaque) decode in Rust and WebP through libwebp.

- **Steps.** An image is held to dimension and byte limits, turned as a JPEG's or
  WebP's Exif orientation asks, shrunk by a power of two and its border cropped
  when asked. The hardware or software residency is decided as data, and
  `Content::source` is the size of the image in the file before it is shrunk and
  cropped. A pixel is processed in the one, three or four bytes its image needs
  for gray levels, RGB or RGBA, and an image without transparent pixels is shrunk
  without alpha weights. `Decoder::set_crop_border` changes the border crop of
  the next decodes.
- **Renditions.** `Rendition::Full` is the image of those steps.
  `Rendition::Reading` is the full one resampled with Catmull-Rom to the short
  side the viewer draws at rest (at least the target box) when the full one is
  1.4 times that, or 1.2 times for a page of more than 24 million bytes;
  otherwise the two are equal. `Content::layout` is the full size either way. The
  viewport, reading mode, scale type and landscape zoom are a `View`, which
  `Decoder::set_view` changes for the next decodes; without a viewport, and in
  the original-size scale type, nothing is resampled.
- **Rows.** A PNG, and an upright JPEG that is shrunk or resampled, is decoded row
  by row (`decode::stream`): the decoder fills windows of 128 rows, and for an
  image of a million pixels or more a second thread takes them through the color
  conversion, the shrinking and a resampler that holds only the rows it still
  needs. The image in its own size is never in memory, unless it is a progressive
  JPEG, whose coefficients are, or an interlaced PNG, or unless nothing shrinks it
  before its border is cropped. The border crop needs the shrunk image, and so the
  resampling after it. A JPEG whose rows end early is decoded again as a whole,
  which shows what the file still holds. Any other image is decoded whole, and one
  of four million pixels or more is resampled on two threads.
- **Colors.** The ICC profile of a still JPEG, PNG or WebP makes its colors sRGB
  ones. A profile that moves no gray level and no color of a sample by more than
  two levels is skipped, and so are one that cannot be read, one of 4 MiB or more
  and that of a JPEG in four inks. Of its tags only the first of each kind that
  describes colors is parsed, so no profile takes much time or memory. A PNG of 16
  bits a channel keeps the upper eight.
- **Platform formats.** `PlatformFormat` names the formats only the platform
  decoder reads (HEIC and HEIF from API 28, AVIF from API 31). `PlatformDecoder` is
  the host's decoder for them: it gets a `PlatformRequest` (format, bytes,
  `DecodeOptions::target_edge`) and returns a `PlatformImage` (pixels, their alpha
  convention and the size in the file), which is checked against the limits and
  shrunk, cropped and placed like any still image. `StandardDecoder::with_platform`
  sets it.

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

## Dependencies

`ehviewer-domain` for the reading modes and `ehviewer-locks`; `image` for
luminance, GIF, BMP and ICO, `png`, `zune-jpeg`, `moxcms` for the ICC profiles,
`fast_image_resize` for the resampling, and `libwebp-sys` (patched in `vendor/`),
which compiles the libwebp it carries with the C compiler of the target. The APK
carries libwebp's license in `META-INF/licenses/`.

## Evidence and gates

Tests use the images in `test_data/reader/`. The golden images of the WebP codec
and their README are in `src/webp/test_data/`.
