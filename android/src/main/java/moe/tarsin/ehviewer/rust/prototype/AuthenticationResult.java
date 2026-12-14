package moe.tarsin.ehviewer.rust.prototype;

import androidx.annotation.NonNull;
import androidx.biometric.BiometricPrompt;

/**
 * Platform callback bridge only: reports the end of a {@code BiometricPrompt} to Rust. A failed
 * attempt does not end the prompt; a success or an error does.
 */
final class AuthenticationResult extends BiometricPrompt.AuthenticationCallback {
    private final long ticket;

    AuthenticationResult(long ticket) {
        this.ticket = ticket;
    }

    @Override
    public void onAuthenticationSucceeded(@NonNull BiometricPrompt.AuthenticationResult result) {
        finished(ticket, true);
    }

    @Override
    public void onAuthenticationError(int errorCode, @NonNull CharSequence errString) {
        finished(ticket, false);
    }

    private static native void finished(long ticket, boolean succeeded);
}
