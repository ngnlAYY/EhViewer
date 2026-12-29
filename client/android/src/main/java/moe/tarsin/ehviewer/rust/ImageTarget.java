package moe.tarsin.ehviewer.rust;

import android.annotation.TargetApi;
import android.graphics.ColorSpace;
import android.graphics.ImageDecoder;
import android.os.Build;
import android.util.Size;

/**
 * Sets the options of one {@code ImageDecoder.decodeBitmap} that Rust starts, which has no setter
 * outside this listener, and notes the size of the image, which Rust reads afterwards. Rust starts it
 * only for formats the platform decodes from API 28.
 */
@TargetApi(Build.VERSION_CODES.P)
final class ImageTarget implements ImageDecoder.OnHeaderDecodedListener {
    private final int edge;
    int width;
    int height;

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
        width = size.getWidth();
        height = size.getHeight();
        decoder.setTargetSampleSize(Math.min(sample(size.getWidth()), sample(size.getHeight())));
    }

    /** The largest power of two that keeps the side at or above the target edge. */
    private int sample(int side) {
        int ratio = side / Math.max(edge, 1);
        return ratio == 0 ? 1 : Integer.highestOneBit(ratio);
    }
}
