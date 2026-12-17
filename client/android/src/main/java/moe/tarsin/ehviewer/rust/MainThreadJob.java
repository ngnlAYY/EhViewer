package moe.tarsin.ehviewer.rust;

/**
 * Platform queue bridge only: the job Rust posted to the main thread's {@code Looper}; it runs the
 * job behind its token.
 */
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
