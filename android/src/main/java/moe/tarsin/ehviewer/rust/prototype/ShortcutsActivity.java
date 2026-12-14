package moe.tarsin.ehviewer.rust.prototype;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * Target of the app shortcuts: hands the shortcut's intent to Rust and finishes. When Rust is not
 * running, the main activity starts with the same action and Rust reads it at startup.
 */
public final class ShortcutsActivity extends Activity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Intent intent = getIntent();
        if (intent != null && intent.getAction() != null && !deliver(intent)) {
            startActivity(new Intent(this, BootstrapActivity.class).setAction(intent.getAction()));
        }
        finish();
    }

    private boolean deliver(Intent intent) {
        try {
            return received(intent);
        } catch (UnsatisfiedLinkError unbound) {
            return false;
        }
    }

    private native boolean received(Intent intent);
}
