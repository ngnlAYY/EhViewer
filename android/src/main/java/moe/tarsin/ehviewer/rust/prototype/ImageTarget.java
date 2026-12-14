package moe.tarsin.ehviewer.rust.prototype;

import android.graphics.ColorSpace;
import android.graphics.ImageDecoder;
import android.util.Size;

/**
 * Platform callback bridge only: sets the options of one {@code ImageDecoder.decodeBitmap} that
 * Rust starts, which has no setter outside this listener.
 */
final class ImageTarget implements ImageDecoder.OnHeaderDecodedListener {
    private final int edge;

    ImageTarget(int edge) {
        this.edge = edge;
    }

    @Override
    public void onHeaderDecoded(ImageDecoder decoder, ImageDecoder.ImageInfo info, ImageDecoder.Source source) {
        decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
        decoder.setMutableRequired(false);
        decoder.setUnpremultipliedRequired(false);
        decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
        Size size = info.getSize();
        decoder.setTargetSampleSize(Math.min(sample(size.getWidth()), sample(size.getHeight())));
    }

    /** The largest power of two that keeps the side at or above the target edge. */
    private int sample(int side) {
        int ratio = side / Math.max(edge, 1);
        return ratio == 0 ? 1 : Integer.highestOneBit(ratio);
    }
}
