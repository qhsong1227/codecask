package io.github.qhsong1227.codecask;

import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.hardware.fingerprint.FingerprintManager;
import android.os.Build;
import android.os.CancellationSignal;
import android.security.keystore.KeyPermanentlyInvalidatedException;
import android.security.keystore.KeyProperties;
import java.util.function.BiConsumer;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * A key in the Android Keystore that works only for one use after the user's fingerprint or face
 * (a strong, class 3 biometric), and stops working when the device's enrolled biometrics change.
 * The prompt unlocks the cipher itself ({@code CryptoObject}), so an app made to skip the prompt
 * still has no key.
 */
public final class Biometrics {
    private static final String ALIAS = "authenticator.biometric";

    /** The answers of {@link #support}. */
    public static final int READY = 0;

    public static final int NOT_ENROLLED = 1;
    public static final int UNSUPPORTED = 2;

    private Biometrics() {}

    /** Whether the user can be asked now. Android 8 has no system prompt: unsupported. */
    @SuppressWarnings("deprecation")
    public static int support(Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) return UNSUPPORTED;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            BiometricManager manager = context.getSystemService(BiometricManager.class);
            if (manager == null) return UNSUPPORTED;
            int answer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                    ? manager.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    : manager.canAuthenticate();
            if (answer == BiometricManager.BIOMETRIC_SUCCESS) return READY;
            return answer == BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED ? NOT_ENROLLED : UNSUPPORTED;
        }
        if (!context.getPackageManager().hasSystemFeature(PackageManager.FEATURE_FINGERPRINT)) {
            return UNSUPPORTED;
        }
        FingerprintManager manager = context.getSystemService(FingerprintManager.class);
        if (manager == null || !manager.isHardwareDetected()) return UNSUPPORTED;
        return manager.hasEnrolledFingerprints() ? READY : NOT_ENROLLED;
    }

    /**
     * Asks the user, then encrypts {@code data} with a new key ({@code protect}) or decrypts it with
     * the one made then. {@code answer} gets, once and on the UI thread, {@code "ok"} with the bytes,
     * or {@code "cancelled"}, {@code "keyLost"}, {@code "lockedOut"} or {@code "failed"} with a
     * message or null. UI thread.
     */
    public static void ask(
            Activity activity,
            boolean protect,
            byte[] data,
            String title,
            String cancel,
            BiConsumer<Object, Object> answer) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) {
            answer.accept("failed", "no biometric prompt before Android 9");
            return;
        }
        Cipher cipher;
        try {
            cipher = protect ? encrypting() : decrypting(data);
        } catch (KeyPermanentlyInvalidatedException e) {
            answer.accept("keyLost", null);
            return;
        } catch (Exception e) {
            answer.accept("failed", e.toString());
            return;
        }
        if (cipher == null) {
            answer.accept("keyLost", null);
            return;
        }
        BiometricPrompt.Builder prompt = new BiometricPrompt.Builder(activity)
                .setTitle(title)
                .setNegativeButton(cancel, activity.getMainExecutor(), (dialog, which) -> answer.accept("cancelled", null));
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) prompt.setConfirmationRequired(false);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            prompt.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG);
        }
        prompt.build()
                .authenticate(
                        new BiometricPrompt.CryptoObject(cipher),
                        new CancellationSignal(),
                        activity.getMainExecutor(),
                        new Callback(protect, data, answer));
    }

    /** Deletes the key. */
    public static void forget() throws Exception {
        DeviceKey.delete(ALIAS);
    }

    private static Cipher encrypting() throws Exception {
        android.security.keystore.KeyGenParameterSpec.Builder spec = DeviceKey.spec(ALIAS)
                .setUserAuthenticationRequired(true)
                .setInvalidatedByBiometricEnrollment(true);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // Zero seconds: every use needs the user again.
            spec.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG);
        }
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, DeviceKey.STORE);
        generator.init(spec.build());
        Cipher cipher = Cipher.getInstance(DeviceKey.TRANSFORMATION);
        cipher.init(Cipher.ENCRYPT_MODE, generator.generateKey());
        return cipher;
    }

    private static Cipher decrypting(byte[] sealed) throws Exception {
        SecretKey key = DeviceKey.find(ALIAS);
        if (key == null) return null;
        Cipher cipher = Cipher.getInstance(DeviceKey.TRANSFORMATION);
        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(DeviceKey.TAG_BITS, sealed, 0, DeviceKey.IV));
        return cipher;
    }

    /** A class of its own: Android 8 loads {@code Biometrics} without it. */
    private static final class Callback extends BiometricPrompt.AuthenticationCallback {
        private final boolean protect;
        private final byte[] data;
        private final BiConsumer<Object, Object> answer;

        Callback(boolean protect, byte[] data, BiConsumer<Object, Object> answer) {
            this.protect = protect;
            this.data = data;
            this.answer = answer;
        }

        @Override
        public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
            try {
                Cipher cipher = result.getCryptoObject().getCipher();
                answer.accept(
                        "ok",
                        protect
                                ? DeviceKey.join(cipher.getIV(), cipher.doFinal(data))
                                : cipher.doFinal(data, DeviceKey.IV, data.length - DeviceKey.IV));
            } catch (Exception e) {
                answer.accept("failed", e.toString());
            }
        }

        @Override
        public void onAuthenticationError(int code, CharSequence message) {
            switch (code) {
                case BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED:
                case BiometricPrompt.BIOMETRIC_ERROR_CANCELED:
                    answer.accept("cancelled", null);
                    break;
                case BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT:
                case BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT:
                    answer.accept("lockedOut", null);
                    break;
                default:
                    answer.accept("failed", String.valueOf(message));
            }
        }
    }
}
