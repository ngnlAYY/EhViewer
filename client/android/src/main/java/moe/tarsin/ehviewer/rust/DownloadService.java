package moe.tarsin.ehviewer.rust;

import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.IBinder;

/**
 * Platform lifecycle bridge only: reports creation, intents and destruction of the download service
 * to Rust, which decides everything else. The system restarts it with a null intent after it kills
 * the process, so the class loads the native library itself and lets Rust start what the process
 * lacks.
 */
public final class DownloadService extends Service {
    static {
        System.loadLibrary("ehviewer");
    }

    @Override
    public void onCreate() {
        super.onCreate();
        try {
            attach(getApplicationContext());
            create();
        } catch (UnsatisfiedLinkError unbound) {
            // The Rust side is not installed in this process; there is nothing to run.
            stopSelf();
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        try {
            command(intent == null ? null : intent.getAction());
        } catch (UnsatisfiedLinkError unbound) {
            stopSelf();
        }
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        try {
            destroy();
        } catch (UnsatisfiedLinkError unbound) {
            // Nothing was created.
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private static native void attach(Context context);

    private native void create();

    private native void command(String action);

    private native void destroy();
}
