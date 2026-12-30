# Pinned WebP animation oracles

Generated offline with pinned libwebp 1.6.0, verified by
WebPGetDecoderVersion()==0x010600: libwebp's animation decoder composed the
frames (mode MODE_rgbA (7), threads enabled), which the crate does itself.

lossless-blend and lossy-alpha contain six frames on a 6x4 canvas, finite loop
count 3, nontransparent ANIM background, offset subrectangles, source replacement,
premultiplied blend, background disposal and one zero-duration later frame.
Timestamps: 13,50,50,79,86,105. RGBA files store concatenated complete canvases.
The input of lossless-blend.rgba is rust/test_data/reader/animated.webp.
Rust tests require byte-exact results.

animated.sha256 stores one SHA-256 for each of the 400x400 ten-frame
fixture's complete premultiplied canvases. The input remains at
test_data/animated.webp.hex.

Encoded files are generated test inputs; oracle outputs are not C library source.
Bitmap copying and performance on device are not covered here.
