# ehviewer-image

CPU-only image algorithms on borrowed pixel buffers: no platform bitmap,
pointer or file handle enters this crate.

## Modules

- `pixel`: pixel-format normalization; `pixel::rows` reads the padded rows of a
  bitmap in `PixelFormat` and maps formats to hardware buffer codes.
- `border`, `crop_policy`: border detection and the crop decision.
- `region`: validated byte-row region copies and the disjoint-range check for
  two locked allocations.
- `gif`, `webp`: animated image decoding within bounds; `webp` uses the
  image-webp patch in `vendor/`. `gif::source::prepare_source` snapshots a GIF
  file within a byte limit, refuses a file that changes while it is read and
  applies the short-delay rewrite to the copy.

## Evidence and gates

Golden images and their README are in `src/webp/test_data/`. Every source with
code has a 95% line and function gate in `scripts/check_coverage.py`.
