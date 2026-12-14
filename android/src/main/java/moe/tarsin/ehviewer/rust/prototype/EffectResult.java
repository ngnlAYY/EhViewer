package moe.tarsin.ehviewer.rust.prototype;

import androidx.activity.result.ActivityResultCallback;
import androidx.activity.result.ActivityResultLauncher;

/**
 * Platform callback bridge only: reports the end of an activity result request (a picker or a
 * permission request) to Rust. A picker answers with a {@code Uri} or null, a permission request
 * with a {@code Boolean}.
 */
final class EffectResult implements ActivityResultCallback<Object> {
    private final long ticket;
    private ActivityResultLauncher<?> launcher;

    EffectResult(long ticket) {
        this.ticket = ticket;
    }

    /** The launcher to unregister once the result arrived. */
    void bind(ActivityResultLauncher<?> launcher) {
        this.launcher = launcher;
    }

    @Override
    public void onActivityResult(Object result) {
        if (launcher != null) {
            launcher.unregister();
        }
        if (result instanceof Boolean) {
            permission(ticket, (Boolean) result);
        } else {
            picked(ticket, result == null ? null : result.toString());
        }
    }

    private static native void picked(long ticket, String uri);

    private static native void permission(long ticket, boolean granted);
}
