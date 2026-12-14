package dev.tansu.notebook;

import android.content.Context;
import java.io.File;
import java.nio.charset.StandardCharsets;

/** The Rust core. It starts once and lives as long as the app's process. */
final class Core {
    static {
        System.loadLibrary("tansu");
    }

    private static boolean started;

    private Core() {}

    static synchronized boolean open(Context context) {
        if (!started) {
            File home = context.getFilesDir();
            started = start(bytes(new File(home, "data").getPath()), bytes(new File(home, "vault").getPath()));
        }
        return started;
    }

    static byte[] bytes(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    static String text(byte[] b) {
        return b == null ? null : new String(b, StandardCharsets.UTF_8);
    }

    private static native boolean start(byte[] data, byte[] vault);

    static native byte[] call(byte[] cmd, byte[] args);

    /** Contents, type and security policy of a page or vault file; or null. */
    static native byte[][] file(byte[] path);

    /** Where a vault file is on the device; or null. */
    static native byte[] path(byte[] rel);
}
