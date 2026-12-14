package moe.tarsin.ehviewer.rust.prototype;

import android.content.Context;
import androidx.annotation.NonNull;
import androidx.work.Worker;
import androidx.work.WorkerParameters;

/**
 * Platform job bridge only: WorkManager runs it for the daily check, and the native method decides
 * everything else. The process may have started for this job alone, so the class loads the native
 * library itself.
 */
public final class DailyCheckWorker extends Worker {
    static {
        System.loadLibrary("ehviewer");
    }

    public DailyCheckWorker(@NonNull Context context, @NonNull WorkerParameters parameters) {
        super(context, parameters);
    }

    @NonNull
    @Override
    public Result doWork() {
        try {
            return run(getApplicationContext()) ? Result.success() : Result.retry();
        } catch (UnsatisfiedLinkError unbound) {
            // The Rust side exports no worker: there is nothing to run until it does.
            return Result.retry();
        }
    }

    private static native boolean run(Context context);
}
