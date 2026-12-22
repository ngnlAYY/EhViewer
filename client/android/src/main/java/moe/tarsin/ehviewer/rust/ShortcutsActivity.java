package moe.tarsin.ehviewer.rust;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * Target of the app shortcuts: hands the shortcut's intent to Rust and finishes. When Rust is not
 * running, the intent is kept and the main activity starts; it replays the intent once it has
 * installed Rust.
 */
public final class ShortcutsActivity extends Activity {
    /**
     * The intent that waits for Rust, or null; used on the main thread only. It stays inside the
     * process, so no other application can make a shortcut.
     */
    private static Intent pending;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Intent intent = getIntent();
        if (intent != null && intent.getAction() != null && !deliver(intent)) {
            pending = intent;
            startActivity(new Intent(this, MainActivity.class));
        }
        finish();
    }

    /** Hands the intent that waits to Rust, which the caller has installed. */
    static void replay() {
        Intent intent = pending;
        pending = null;
        if (intent != null) {
            deliver(intent);
        }
    }

    private static boolean deliver(Intent intent) {
        try {
            return received(intent);
        } catch (UnsatisfiedLinkError unbound) {
            return false;
        }
    }

    private static native boolean received(Intent intent);
}
