// Host-only probe; production Kotlin file-class name must match exactly.
package com.hippo.ehviewer.bridge.storage;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HexFormat;

class SearchHistoryBridgeKt {
    private static native void nativeOpenSearchDatabaseV1(String path, boolean lowRam, long pageSize, String locale);
    private static native byte[] nativeSearchSuggestionsV1(String prefix, int limit);
    private static native void nativeRecordSearchV1(String query, long date);
    private static native void nativeDeleteSearchQueryV1(String query);
    private static native void nativeClearSearchesV1();
    private interface Probe { void run(); }
    private static void failure(Probe probe) {
        try { probe.run(); } catch (RuntimeException expected) { return; }
        throw new AssertionError("Native failure hidden");
    }
    private static void expect(String prefix, int limit, String hex) {
        byte[] actual = nativeSearchSuggestionsV1(prefix, limit);
        if (!Arrays.equals(actual, HexFormat.of().parseHex(hex))) {
            throw new AssertionError("Suggestions differ for '" + prefix + "': " + HexFormat.of().formatHex(actual));
        }
    }
    public static void main(String[] args) throws Exception {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        failure(() -> nativeSearchSuggestionsV1("", 10));
        failure(() -> nativeRecordSearchV1("ab", 1));
        var directory = Files.createTempDirectory("eh-search-history-jni");
        try {
            run(directory);
        } finally {
            try (var walk = Files.walk(directory)) {
                walk.sorted(Comparator.reverseOrder()).forEach(path -> path.toFile().delete());
            }
        }
        System.out.println("SearchHistory host JNI: create 0600/page size, record/suggest/delete/clear, UTF-16 queries, one writer");
    }
    private static void run(Path directory) throws Exception {
        var file = directory.resolve("search_database.db");
        failure(() -> nativeOpenSearchDatabaseV1(directory.resolve("missing").resolve("x.db").toString(), true, 8192, "en_US"));
        nativeOpenSearchDatabaseV1(file.toString(), true, 8192, "zh_CN_#Hans");
        // One writer per process: a later open keeps it and creates nothing.
        nativeOpenSearchDatabaseV1(directory.resolve("other.db").toString(), false, 4096, "en_US");
        if (Files.exists(directory.resolve("other.db"))) throw new AssertionError("Second writer opened");
        nativeRecordSearchV1("ab", 1);
        nativeRecordSearchV1("\u03a3\u039f", 2);
        nativeRecordSearchV1("\ud83d\ude00", 3); // supplementary: modified UTF-8 on the JNI side
        nativeRecordSearchV1("ab", 4);
        expect("", 10, "8362616264f09f988064cea3ce9f");
        expect(" ", 1, "81626162");
        expect("A", 10, "81626162");
        expect("\u03c3", 10, "8164cea3ce9f"); // Android's ICU LIKE folds Unicode case
        nativeDeleteSearchQueryV1("ab");
        expect("", 10, "8264f09f988064cea3ce9f");
        nativeClearSearchesV1();
        expect("", 10, "80");
        byte[] header = Arrays.copyOf(Files.readAllBytes(file), 18);
        if (!new String(header, 0, 15, "US-ASCII").equals("SQLite format 3")) throw new AssertionError("Not SQLite");
        if (header[16] != 0x20 || header[17] != 0x00) throw new AssertionError("Device page size not applied");
        var mode = PosixFilePermissions.toString(Files.getPosixFilePermissions(file));
        if (!mode.equals("rw-------")) throw new AssertionError("Database mode " + mode);
    }
}
