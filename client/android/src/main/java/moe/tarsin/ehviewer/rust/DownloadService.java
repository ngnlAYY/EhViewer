package moe.tarsin.ehviewer.rust;

import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.IBinder;

/**
 * Platform lifecycle bridge only: reports creation, intents and destruction of the download service
 * to Rust, which decides everything else. A notification's intent can start the process for it, so
 * the class loads the native library itself and lets Rust start what the process lacks.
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
        // Nothing resumes by itself, so a restart after a kill would have nothing to do.
        return START_NOT_STICKY;
    }

    @Override
    public void onTimeout(int startId, int fgsType) {
        // The data sync time of the day is used up, and the system crashes a service that stays.
        // Downloads run on unprotected until the system ends the process.
        stopSelf();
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
