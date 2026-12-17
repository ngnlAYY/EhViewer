package moe.tarsin.ehviewer.rust;

import android.app.Activity;

/**
 * Platform loading bridge only: loads the Rust library and hands the main activity to it. Screens,
 * interaction state and effects belong to Rust.
 */
final class NativeHost {
    static {
        System.loadLibrary("ehviewer");
    }

    private NativeHost() {}

    /**
     * Installs the JVM, the context and the activity in Rust and registers the native methods of the
     * application's classes.
     *
     * @return true when this call created Rust's queue of entries, which then holds the activity's
     *     launch intent; false when an earlier activity of the process did, and the caller delivers
     *     its own intent
     */
    static native boolean install(Activity activity);

    /** Ends Rust's reference to {@code activity} when it is the main activity. */
    static native void release(Activity activity);
}
