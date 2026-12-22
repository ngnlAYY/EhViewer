# ehviewer-image

CPU-only image algorithms on borrowed or owned bytes: no platform bitmap,
pointer or file handle enters this crate.

## Modules

- `border`: which uniform black or white border of an RGBA page is cropped.
- `gif`: GIF frames composed one at a time onto a canvas; the size, frame
  count and delays are read without decoding.
- `webp`: bounded animated WebP decoding to premultiplied frames.

## Dependencies

`image` for luminance and the GIF codec, `image-webp` (patched in `vendor/`) for the WebP
codec and `ehviewer-codec-limits` for its allocation budget.

## Evidence and gates

Golden images and their README are in `src/webp/test_data/`.
`cargo xtask coverage` holds every source with code to 95% line and function
coverage.
