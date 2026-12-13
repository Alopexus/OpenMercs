package com.openmercs.review.gl1;

import java.io.*;
import java.security.*;
import java.security.spec.X509EncodedKeySpec;
import java.util.*;

final class Trust {
    static String hex(byte[] bytes) {
        StringBuilder out = new StringBuilder();
        for (byte b : bytes) out.append(String.format(Locale.ROOT, "%02x", b & 255));
        return out.toString();
    }

    static byte[] raw(String hex) {
        byte[] out = new byte[hex.length()/2];
        for (int i = 0; i < out.length; i++)
            out[i] = (byte)Integer.parseInt(hex.substring(i*2, i*2+2), 16);
        return out;
    }

    static String digest(byte[] data) throws Exception {
        return hex(MessageDigest.getInstance("SHA-256").digest(data));
    }

    private static native boolean verifyNative(byte[] key, byte[] data, byte[] signature);

    static String verify(String keys, byte[] data, byte[] signature) throws Exception {
        for (String key : keys.split(",")) {
            if (!key.matches("[a-f0-9]{64}")) throw new IOException("Invalid key");
            try {
                Signature verifier = Signature.getInstance("Ed25519");
                // RFC 8410 SubjectPublicKeyInfo for a raw Ed25519 key.
                verifier.initVerify(KeyFactory.getInstance("Ed25519").generatePublic(
                    new X509EncodedKeySpec(raw("302a300506032b6570032100" + key))));
                verifier.update(data);
                if (verifier.verify(signature)) return digest(raw(key)).substring(0,16);
            } catch (NoSuchAlgorithmException | java.security.spec.InvalidKeySpecException unavailable) {
                System.loadLibrary("main");
                if (verifyNative(raw(key), data, signature)) return digest(raw(key)).substring(0,16);
            }
        }
        throw new IOException("Invalid release signature");
    }

    static int compare(String a, String b) throws IOException {
        String pattern = "(0|[1-9][0-9]{0,7})";
        String version = pattern+"\\."+pattern+"\\."+pattern+"(?:-rc\\."+pattern+")?";
        if (!a.matches(version) || !b.matches(version)) throw new IOException("Unexpected version");
        String[] x = a.split("\\.|-rc\\."), y = b.split("\\.|-rc\\.");
        for (int i=0; i<4; i++) {
            int c = Integer.compare(i<x.length ? Integer.parseInt(x[i]) : Integer.MAX_VALUE,
                                    i<y.length ? Integer.parseInt(y[i]) : Integer.MAX_VALUE);
            if (c != 0) return c;
        }
        return 0;
    }
}
