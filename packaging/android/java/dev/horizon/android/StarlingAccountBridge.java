package dev.horizon.android;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import java.io.File;
import java.security.Key;
import java.security.KeyGenerator;
import java.security.KeyStore;
import javax.crypto.Cipher;
import javax.crypto.SecretKey;

/** Volt Plus's account handoff into the bundled, unmodified Starling release. */
final class StarlingAccountBridge {
    private static final String KEY_ALIAS = "starling-account";

    private StarlingAccountBridge() {}

    static boolean writeSealedAccountSecret(Context context, String key, String secretJson) {
        if (context == null || key == null || key.isEmpty() || secretJson == null) {
            return false;
        }
        for (int i = 0; i < key.length(); i++) {
            char c = key.charAt(i);
            if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'))) {
                return false;
            }
        }
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, secretKey());
            byte[] iv = cipher.getIV();
            byte[] sealed = cipher.doFinal(secretJson.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            byte[] out = new byte[1 + iv.length + sealed.length];
            out[0] = (byte) iv.length;
            System.arraycopy(iv, 0, out, 1, iv.length);
            System.arraycopy(sealed, 0, out, 1 + iv.length, sealed.length);
            File directory = new File(new File(context.getFilesDir(), "accounts"), "secrets");
            if (!directory.mkdirs() && !directory.isDirectory()) {
                return false;
            }
            File target = new File(directory, key + ".sealed");
            File part = new File(directory, key + ".sealed.part");
            java.nio.file.Files.write(part.toPath(), out);
            return part.renameTo(target);
        } catch (Exception e) {
            return false;
        }
    }

    private static SecretKey secretKey() throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        Key existing = store.getKey(KEY_ALIAS, null);
        if (existing instanceof SecretKey) {
            return (SecretKey) existing;
        }
        KeyGenerator generator =
                KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return generator.generateKey();
    }
}
