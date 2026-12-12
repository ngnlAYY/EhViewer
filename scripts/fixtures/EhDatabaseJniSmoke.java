// Host-only probe; production Kotlin file-class name must match exactly.
package com.hippo.ehviewer.bridge.storage;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HexFormat;

class EhDatabaseBridgeKt {
    private static native void nativeOpenEhDatabaseV1(String path, boolean lowRam, long pageSize, String locale);
    private static native byte[] nativeEhDatabaseCallV1(int op, byte[] args);
    // eh_ffi jvm/eh_database/wire/tests.rs GALLERY.
    private static final String GALLERY =
        "ad636769641a0012d68765746f6b656e6a30613162326333643465657469746c65685469746c6520" +
        "cea3687469746c654a706ef6687468756d624b65796561622f63646863617465676f72790266706f" +
        "7374656470323032362d31322d31322031303a32386875706c6f61646572f666726174696e67fa40" +
        "5333336a73696d706c65546167738263663a61636d3a626570616765730d6e73696d706c654c616e" +
        "6775616765625a486c6661766f72697465536c6f7421";
    private static final String PAGE = "a5" + "6464617461" + "81" + GALLERY
        + "67707265764b6579f6" + "676e6578744b6579f6"
        + "6b6974656d734265666f726500" + "6a6974656d73416674657200";
    private interface Probe { void run(); }
    private static void failure(Probe probe) {
        try { probe.run(); } catch (RuntimeException expected) { return; }
        throw new AssertionError("Native failure hidden");
    }
    private static byte[] call(int op, String hex) {
        return nativeEhDatabaseCallV1(op, HexFormat.of().parseHex(hex));
    }
    private static void expect(int op, String args, String hex) {
        byte[] actual = call(op, args);
        if (!HexFormat.of().formatHex(actual).equals(hex)) {
            throw new AssertionError("Op " + op + " answered " + HexFormat.of().formatHex(actual));
        }
    }
    private static void sqlite(Path file, int pageHigh, int journal) throws Exception {
        byte[] header = Arrays.copyOf(Files.readAllBytes(file), 20);
        if (!new String(header, 0, 15, "US-ASCII").equals("SQLite format 3")) throw new AssertionError("Not SQLite");
        if (header[16] != pageHigh || header[17] != 0x00) throw new AssertionError("Device page size not applied");
        if (journal > 0 && (header[18] != journal || header[19] != journal)) throw new AssertionError("Journal mode not applied");
        var mode = PosixFilePermissions.toString(Files.getPosixFilePermissions(file));
        if (!mode.equals("rw-------")) throw new AssertionError("Database mode " + mode);
    }
    public static void main(String[] args) throws Exception {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        failure(() -> call(110, ""));
        // getRefreshKey needs no database: anchor 4, initialLoadSize 2 -> 3.
        expect(403, "a266616e63686f72046f696e697469616c4c6f616453697a6502", "03");
        var directory = Files.createTempDirectory("eh-database-jni");
        try {
            run(directory);
        } finally {
            try (var walk = Files.walk(directory)) {
                walk.sorted(Comparator.reverseOrder()).forEach(path -> path.toFile().delete());
            }
        }
        System.out.println("EhDatabase host JNI: create 0600/page size/WAL, ops, tracker, paging, export/import, one writer");
    }
    private static void run(Path directory) throws Exception {
        var file = directory.resolve("eh.db");
        failure(() -> nativeOpenEhDatabaseV1(directory.resolve("missing").resolve("x.db").toString(), false, 8192, "en_US"));
        nativeOpenEhDatabaseV1(file.toString(), false, 8192, "zh_CN_#Hans");
        // One writer per process: a later open keeps it and creates nothing.
        nativeOpenEhDatabaseV1(directory.resolve("other.db").toString(), true, 4096, "en_US");
        if (Files.exists(directory.resolve("other.db"))) throw new AssertionError("Second writer opened");
        expect(501, "03", "01"); // subscribe LOCAL_FAVORITE_COUNT
        expect(503, "", "80");
        expect(109, "81" + GALLERY, ""); // putLocalFavorites([gallery])
        expect(503, "", "8101");
        expect(503, "", "80");
        expect(110, "", "01");
        expect(108, "1a0012d687", "f5");
        // Initial load of local favorites: refresh, no key, loadSize 10.
        String load = "a6" + "646c69737401" + "657469746c65f6" + "646b696e6400" + "636b6579f6"
            + "686c6f616453697a650a" + "696974656d436f756e74f6";
        expect(401, load, "a2" + "696974656d436f756e7401" + "6470616765" + PAGE);
        sqlite(file, 0x20, 2);
        var export = directory.resolve("export.db");
        byte[] written = call(601, textHex(export.toString()));
        if (written.length == 0) throw new AssertionError("Export reported nothing");
        sqlite(export, 0x20, 0);
        expect(107, "811a0012d687", ""); // removeLocalFavorites([gid])
        expect(110, "", "00");
        var scratch = directory.resolve("tmp.db");
        String importArgs = "a2" + "66736f75726365" + textHex(export.toString())
            + "6773637261746368" + textHex(scratch.toString());
        expect(602, importArgs, "a3666c6162656c7380" + "69646f776e6c6f61647380" + "656572726f72f6");
        if (Files.exists(scratch)) throw new AssertionError("Scratch copy kept");
        expect(110, "", "01");
        expect(502, "01", "");
        failure(() -> call(700, ""));
        failure(() -> call(101, "ff"));
        failure(() -> nativeEhDatabaseCallV1(110, new byte[(64 << 20) + 1]));
    }
    /** A CBOR text string of at most 255 UTF-8 bytes. */
    private static String textHex(String text) {
        byte[] bytes = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        if (bytes.length > 255) throw new AssertionError("Path too long for the probe");
        String head = bytes.length < 24 ? String.format("%02x", 0x60 + bytes.length) : String.format("78%02x", bytes.length);
        return head + HexFormat.of().formatHex(bytes);
    }
}
