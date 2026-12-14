package moe.tarsin.ehviewer.rust.prototype;

import android.webkit.ValueCallback;

/**
 * Platform callback bridge only: reports the end of {@code CookieManager.removeAllCookies} to Rust.
 */
final class CookieCompletion implements ValueCallback<Boolean> {
    private final long token;

    CookieCompletion(long token) {
        this.token = token;
    }

    @Override
    public void onReceiveValue(Boolean removed) {
        complete(token);
    }

    private static native void complete(long token);
}
