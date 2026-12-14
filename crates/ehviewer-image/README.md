# ehviewer-image

CPU-only image algorithms on borrowed pixel buffers: no platform bitmap,
pointer or file handle enters this crate.

## Modules

- `pixel`: pixel-format normalization.
- `border`, `crop_policy`: border detection and the crop decision.
- `region`: validated byte-row region copies.
- `gif`, `webp`: animated image decoding within bounds; `webp` uses the
  image-webp patch in `vendor/`.

## Evidence and gates

Golden images and their README are in `src/webp/test_data/`. Every source with
code has a 95% line and function gate in `scripts/check_coverage.py`.
