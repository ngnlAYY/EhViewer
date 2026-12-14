package moe.tarsin.ehviewer.rust.prototype;

import android.graphics.Bitmap;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/**
 * Platform callback bridge only: reports the page events of one {@code WebView} to Rust, which
 * decides what they mean. Links load in the {@code WebView}.
 */
final class WebPageClient extends WebViewClient {
    private final long token;

    WebPageClient(long token) {
        this.token = token;
    }

    @Override
    public void onPageStarted(WebView view, String url, Bitmap favicon) {
        started(token, url);
    }

    @Override
    public void onPageFinished(WebView view, String url) {
        finished(token, url);
    }

    @Override
    public void doUpdateVisitedHistory(WebView view, String url, boolean isReload) {
        history(token, view.canGoBack());
    }

    @Override
    public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
        if (request.isForMainFrame()) {
            failed(token, error.getErrorCode());
        }
    }

    private static native void started(long token, String url);

    private static native void finished(long token, String url);

    private static native void history(long token, boolean canGoBack);

    private static native void failed(long token, int code);
}
