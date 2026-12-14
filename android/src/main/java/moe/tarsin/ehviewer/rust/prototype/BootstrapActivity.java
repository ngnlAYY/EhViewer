package moe.tarsin.ehviewer.rust.prototype;

import android.content.Intent;
import android.os.Bundle;
import com.google.androidgamesdk.GameActivity;

/**
 * Platform loading bridge only. Screens, interaction state and effects belong to Rust.
 * GameActivity supplies Android lifecycle, IME and SurfaceView for AccessKit.
 *
 * <p>The intent that starts the activity and every new intent go to Rust, which turns them into
 * entries. Before Rust registers its native method, the intent stays the activity's own and Rust
 * reads it at startup.
 */
public final class BootstrapActivity extends GameActivity {
    static {
        System.loadLibrary("ehviewer");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        if (savedInstanceState != null) {
            // A restored activity does not replay the intent that first started it.
            setIntent(new Intent(Intent.ACTION_MAIN));
        } else {
            deliver(getIntent());
        }
        super.onCreate(savedInstanceState);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        deliver(intent);
    }

    private void deliver(Intent intent) {
        try {
            received(intent);
        } catch (UnsatisfiedLinkError unbound) {
            // Rust has not started in this process; it reads the activity's intent when it does.
        }
    }

    private native boolean received(Intent intent);
}
