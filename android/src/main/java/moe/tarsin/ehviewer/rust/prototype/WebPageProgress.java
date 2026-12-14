package moe.tarsin.ehviewer.rust.prototype;

import android.webkit.WebChromeClient;
import android.webkit.WebView;

/** Platform callback bridge only: reports the load progress of one {@code WebView} to Rust. */
final class WebPageProgress extends WebChromeClient {
    private final long token;

    WebPageProgress(long token) {
        this.token = token;
    }

    @Override
    public void onProgressChanged(WebView view, int newProgress) {
        progress(token, newProgress);
    }

    private static native void progress(long token, int percent);
}
