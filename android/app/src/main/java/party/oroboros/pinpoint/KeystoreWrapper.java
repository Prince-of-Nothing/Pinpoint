package party.oroboros.pinpoint;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Log;

import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Wraps and unwraps the app's fallback master key with an AES key that lives in
 * Android Keystore and cannot be exported (SEC-47, issue #705).
 *
 * The Rust side keeps only the wrapped form on disk: the 12-byte IV followed by
 * the AES-GCM ciphertext. Without the Keystore key the wrapped form is useless,
 * so copying the app's files is not enough to recover the keychain.
 *
 * Both methods return null on any failure. The Rust caller treats null as an
 * error and never falls back to a plain file.
 */
final class KeystoreWrapper {
    private static final String TAG = "PinpointKeystore";
    private static final String ANDROID_KEYSTORE = "AndroidKeyStore";
    private static final String ALIAS = "pinpoint.master-key-wrap.v1";
    private static final String TRANSFORMATION = "AES/GCM/NoPadding";
    private static final int IV_BYTES = 12;
    private static final int TAG_BITS = 128;

    private KeystoreWrapper() {
    }

    /** Returns IV || ciphertext for {@code plain}, or null if Keystore refused. */
    static byte[] wrapOrNull(byte[] plain) {
        if (plain == null || plain.length == 0) {
            return null;
        }
        try {
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            // Keystore generates a fresh random IV for every wrap.
            cipher.init(Cipher.ENCRYPT_MODE, key(true));
            byte[] iv = cipher.getIV();
            byte[] ciphertext = cipher.doFinal(plain);
            if (iv == null || iv.length != IV_BYTES) {
                Log.w(TAG, "keystore returned an unexpected IV length");
                return null;
            }
            byte[] out = new byte[IV_BYTES + ciphertext.length];
            System.arraycopy(iv, 0, out, 0, IV_BYTES);
            System.arraycopy(ciphertext, 0, out, IV_BYTES, ciphertext.length);
            return out;
        } catch (Exception error) {
            Log.w(TAG, "keystore wrap failed", error);
            return null;
        }
    }

    /** Reverses {@link #wrapOrNull}. Returns null on a corrupt or foreign blob. */
    static byte[] unwrapOrNull(byte[] wrapped) {
        if (wrapped == null || wrapped.length <= IV_BYTES) {
            return null;
        }
        try {
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            GCMParameterSpec spec = new GCMParameterSpec(TAG_BITS, wrapped, 0, IV_BYTES);
            cipher.init(Cipher.DECRYPT_MODE, key(false), spec);
            return cipher.doFinal(wrapped, IV_BYTES, wrapped.length - IV_BYTES);
        } catch (Exception error) {
            Log.w(TAG, "keystore unwrap failed", error);
            return null;
        }
    }

    /**
     * The wrapping key: created once, with no user authentication and no export.
     * Only a wrap may create it. An unwrap with the key missing (for example after
     * a device restore) fails, and the caller refuses to start the keychain. It
     * never makes a new key over an old blob.
     */
    private static SecretKey key(boolean create) throws Exception {
        KeyStore store = KeyStore.getInstance(ANDROID_KEYSTORE);
        store.load(null);
        if (store.containsAlias(ALIAS)) {
            return (SecretKey) store.getKey(ALIAS, null);
        }
        if (!create) {
            throw new IllegalStateException("the Keystore wrapping key is missing");
        }
        KeyGenerator generator =
                KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE);
        generator.init(
                new KeyGenParameterSpec.Builder(
                                ALIAS,
                                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                        .setKeySize(256)
                        .build());
        return generator.generateKey();
    }
}
