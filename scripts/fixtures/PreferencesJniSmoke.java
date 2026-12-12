// Host-only probe; production Kotlin file-class name must match exactly.
package com.hippo.ehviewer.bridge.storage;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HexFormat;

class PreferencesBridgeKt {
    private static native byte[] nativeReadPreferencesV1(String path, int mode);
    private static native byte[] nativeUpdatePreferencesV1(String path, byte[] entries);
    private static native byte[] nativeInitializePreferencesV1(String path, byte[] legacy);
    private static final HexFormat HEX = HexFormat.of();
    // eh_ffi's jvm/preferences/tests.rs ENTRIES: every value kind once.
    private static final String ENTRIES = "88a6636b65796162646b696e6401666e756d6265720164746578746065627974657340676d656d6265727380a6636b65796166646b696e6402666e756d6265721affc0000164746578746065627974657340676d656d6265727380a6636b65796169646b696e6403666e756d6265722064746578746065627974657340676d656d6265727380a6636b6579616c646b696e6404666e756d6265721b000001000000000064746578746065627974657340676d656d6265727380a6636b65796173646b696e6405666e756d62657200647465787463e99baa65627974657340676d656d6265727380a6636b65796174646b696e6406666e756d6265720064746578746065627974657340676d656d626572738261786179a6636b65796164646b696e6407666e756d6265723b3fffffffffffffff64746578746065627974657340676d656d6265727380a6636b65796179646b696e6408666e756d626572006474657874606562797465734200ff676d656d6265727380";
    // A legacy int preference "n" = 2.
    private static final String N = "a6636b6579616e646b696e6403666e756d6265720264746578746065627974657340676d656d6265727380";
    private interface Probe { void run(); }
    private static void failure(Probe probe) {
        try { probe.run(); } catch (RuntimeException expected) { return; }
        throw new AssertionError("Native failure hidden");
    }
    /** CBOR OutcomeWire: status, message, version, entries. */
    private static String outcome(int status, String message, int version, String entries) {
        return "a4667374617475730" + status + "676d657373616765" + Integer.toHexString(0x60 + message.length())
            + HEX.formatHex(message.getBytes(java.nio.charset.StandardCharsets.US_ASCII))
            + "6776657273696f6e0" + version + "67656e7472696573" + entries;
    }
    private static void expect(String what, byte[] actual, String hex) {
        if (!Arrays.equals(actual, HEX.parseHex(hex))) {
            throw new AssertionError(what + " differs: " + HEX.formatHex(actual));
        }
    }
    public static void main(String[] args) throws Exception {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        var directory = Files.createTempDirectory("eh-preferences-jni");
        try {
            run(directory);
        } finally {
            try (var walk = Files.walk(directory)) {
                walk.sorted(Comparator.reverseOrder()).forEach(path -> path.toFile().delete());
            }
        }
        System.out.println("Preferences host JNI: read modes, writes from the read before them, versions, migration, corruption, refusals");
    }
    private static void run(Path directory) throws Exception {
        var path = directory.resolve("datastore").resolve("settings.preferences_pb").toString();
        byte[] entries = HEX.parseHex(ENTRIES);
        String all = "89" + ENTRIES.substring(2) + N;
        // A write needs the read before it; unknown modes and malformed entries are refused.
        failure(() -> nativeUpdatePreferencesV1(path, entries));
        failure(() -> nativeInitializePreferencesV1(path, HEX.parseHex("80")));
        failure(() -> nativeReadPreferencesV1(path, 3));
        failure(() -> nativeUpdatePreferencesV1(path, new byte[] {(byte) 0xff}));
        expect("Absent read", nativeReadPreferencesV1(path, 0), outcome(0, "", 0, "80"));
        if (Files.exists(Path.of(path).getParent())) throw new AssertionError("Read created directories");
        expect("Read for write", nativeReadPreferencesV1(path, 2), outcome(0, "", 0, "80"));
        expect("Write", nativeUpdatePreferencesV1(path, entries), outcome(0, "", 1, ENTRIES));
        if (Files.exists(Path.of(path + ".tmp"))) throw new AssertionError("Scratch file left");
        expect("Unlocked read", nativeReadPreferencesV1(path, 1), outcome(0, "", 1, ENTRIES));
        nativeReadPreferencesV1(path, 2);
        expect("Equal write", nativeUpdatePreferencesV1(path, entries), outcome(0, "", 1, ENTRIES));
        nativeReadPreferencesV1(path, 2);
        // A legacy entry whose key is absent is added, written and cached.
        expect("Initialize", nativeInitializePreferencesV1(path, HEX.parseHex("81" + N)), outcome(0, "", 2, all));
        expect("Cached read", nativeReadPreferencesV1(path, 0), outcome(0, "", 2, all));
        var corrupt = directory.resolve("corrupt.preferences_pb");
        Files.write(corrupt, new byte[] {0x0a, 0x00});
        expect("Corrupt read", nativeReadPreferencesV1(corrupt.toString(), 0), outcome(1, "Value not set.", 0, "f6"));
    }
}
