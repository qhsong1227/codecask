package io.github.qhsong1227.codecask;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The device's key in the Android Keystore: AES-256-GCM, made in the secure hardware where there
 * is one, and never given out. Any thread; the calls take a few milliseconds.
 */
public final class DeviceKey {
    static final String STORE = "AndroidKeyStore";
    static final String TRANSFORMATION = "AES/GCM/NoPadding";
    static final int IV = 12;
    static final int TAG_BITS = 128;
    private static final String ALIAS = "authenticator.device";

    private DeviceKey() {}

    /** Encrypts {@code plain}: the IV, then the ciphertext with its tag. */
    public static byte[] seal(byte[] plain) throws Exception {
        SecretKey key = find(ALIAS);
        if (key == null) {
            KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
            generator.init(spec(ALIAS).build());
            key = generator.generateKey();
        }
        Cipher cipher = Cipher.getInstance(TRANSFORMATION);
        cipher.init(Cipher.ENCRYPT_MODE, key);
        return join(cipher.getIV(), cipher.doFinal(plain));
    }

    /** Opens what {@link #seal} made on this device. */
    public static byte[] open(byte[] sealed) throws Exception {
        SecretKey key = find(ALIAS);
        if (key == null) throw new IllegalStateException("the device's key is gone");
        Cipher cipher = Cipher.getInstance(TRANSFORMATION);
        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BITS, sealed, 0, IV));
        return cipher.doFinal(sealed, IV, sealed.length - IV);
    }

    /** Deletes the key: what it sealed is lost. */
    public static void forget() throws Exception {
        delete(ALIAS);
    }

    static KeyGenParameterSpec.Builder spec(String alias) {
        return new KeyGenParameterSpec.Builder(
                        alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256);
    }

    static SecretKey find(String alias) throws Exception {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        return (SecretKey) store.getKey(alias, null);
    }

    static void delete(String alias) throws Exception {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        store.deleteEntry(alias);
    }

    static byte[] join(byte[] iv, byte[] sealed) {
        byte[] out = Arrays.copyOf(iv, iv.length + sealed.length);
        System.arraycopy(sealed, 0, out, iv.length, sealed.length);
        return out;
    }
}
