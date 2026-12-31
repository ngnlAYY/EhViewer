# ehviewer-image

CPU-only image algorithms on borrowed or owned bytes: no platform bitmap,
pointer or file handle enters this crate. `webp::codec` alone calls C code.

## Modules

- `border`: which uniform black or white border of an RGBA page is cropped.
- `gif`: GIF frames composed one at a time onto a canvas; the size, frame
  count and delays are read without decoding.
- `webp`: WebP through libwebp. `webp::decode` turns a still image into RGB or
  straight RGBA in the caller's buffer, on two threads when it is lossy and
  wide; `webp::header` states its size and alpha channel first, and
  `webp::exif` and `webp::profile` find its Exif data and its ICC profile. `webp::AnimationDecoder` reads the
  container of an animation and composes its frames, which libwebp decodes one
  at a time, into premultiplied canvases.

## Dependencies

`image` for luminance and the GIF codec, and `libwebp-sys` (patched in
`vendor/`), which compiles the libwebp it carries with the C compiler of the
target, for the WebP codec. The APK carries libwebp's license in
`META-INF/licenses/`.

## Evidence and gates

Golden images and their README are in `src/webp/test_data/`.
