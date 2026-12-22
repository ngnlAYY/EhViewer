package moe.tarsin.ehviewer.rust;

import android.graphics.Bitmap;
import android.view.ViewGroup;
import android.webkit.RenderProcessGoneDetail;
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

    /**
     * Ends a {@code WebView} whose renderer crashed or was killed, which otherwise ends the
     * application (API 26 and later). The page area stays empty, and Back leaves the screen.
     */
    @Override
    public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
        if (view.getParent() instanceof ViewGroup parent) {
            parent.removeView(view);
        }
        view.destroy();
        gone(token);
        return true;
    }

    private static native void started(long token, String url);

    private static native void finished(long token, String url);

    private static native void history(long token, boolean canGoBack);

    private static native void gone(long token);
}
