package moe.tarsin.ehviewer.rust;

/** A job Rust posted to the main thread's {@code Looper}, run by its token. */
final class MainThreadJob implements Runnable {
    private final long token;

    MainThreadJob(long token) {
        this.token = token;
    }

    @Override
    public void run() {
        run(token);
    }

    private static native void run(long token);
}
