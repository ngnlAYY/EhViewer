import androidx.datastore.preferences.core.MutablePreferences;
import androidx.datastore.preferences.core.Preferences;
import androidx.datastore.preferences.core.PreferencesKeys;
import androidx.datastore.preferences.core.PreferencesSerializer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import kotlin.coroutines.Continuation;
import kotlin.coroutines.CoroutineContext;
import kotlin.coroutines.EmptyCoroutineContext;

/**
 * Synthetic-only oracle over the pinned DataStore 1.2.1 serializer and MutablePreferences.
 *
 * Each case reads an input (or starts empty), applies MutablePreferences edits and records what
 * PreferencesSerializer read, whether the edited map equals the read one (DataStore skips the
 * write when it does) and the bytes writeTo produces. No application paths or data.
 */
public final class SerializerOracle {
    private static final HexFormat HEX = HexFormat.of();
    private static final Continuation<Object> DIRECT = new Continuation<>() {
        @Override public CoroutineContext getContext() { return EmptyCoroutineContext.INSTANCE; }
        @Override public void resumeWith(Object result) { throw new AssertionError("suspended"); }
    };

    record Op(String kind, String type, String key, String value) {}

    private static String hex(String text) { return HEX.formatHex(text.getBytes(StandardCharsets.UTF_8)); }
    private static String unhexText(String hex) { return new String(HEX.parseHex(hex), StandardCharsets.UTF_8); }

    private static Preferences read(byte[] bytes) throws java.io.IOException {
        var source = new okio.Buffer().write(bytes);
        Object result = PreferencesSerializer.INSTANCE.readFrom(source, DIRECT);
        return (Preferences) result;
    }

    private static byte[] write(Preferences preferences) {
        try {
            return writeChecked(preferences);
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
    }

    private static byte[] writeChecked(Preferences preferences) throws java.io.IOException {
        var sink = new okio.Buffer();
        PreferencesSerializer.INSTANCE.writeTo(preferences, sink, DIRECT);
        return sink.readByteArray();
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static Preferences.Key key(String type, String name) {
        return switch (type) {
            case "BOOLEAN" -> PreferencesKeys.booleanKey(name);
            case "INTEGER" -> PreferencesKeys.intKey(name);
            case "LONG" -> PreferencesKeys.longKey(name);
            case "FLOAT" -> PreferencesKeys.floatKey(name);
            case "DOUBLE" -> PreferencesKeys.doubleKey(name);
            case "STRING" -> PreferencesKeys.stringKey(name);
            case "STRING_SET" -> PreferencesKeys.stringSetKey(name);
            case "BYTES" -> PreferencesKeys.byteArrayKey(name);
            default -> throw new IllegalArgumentException(type);
        };
    }

    private static Object value(String type, String text) {
        return switch (type) {
            case "BOOLEAN" -> text.equals("1");
            case "INTEGER" -> Integer.parseInt(text);
            case "LONG" -> Long.parseLong(text);
            case "FLOAT" -> Float.intBitsToFloat(Integer.parseUnsignedInt(text, 16));
            case "DOUBLE" -> Double.longBitsToDouble(Long.parseUnsignedLong(text, 16));
            case "STRING" -> unhexText(text);
            case "STRING_SET" -> {
                var set = new LinkedHashSet<String>();
                if (!text.isEmpty()) for (var item : text.split("\\.", -1)) set.add(unhexText(item));
                yield set;
            }
            case "BYTES" -> HEX.parseHex(text);
            default -> throw new IllegalArgumentException(type);
        };
    }

    private static String describe(Object value) {
        if (value instanceof Boolean b) return "BOOLEAN:" + (b ? "1" : "0");
        if (value instanceof Integer i) return "INTEGER:" + i;
        if (value instanceof Long l) return "LONG:" + l;
        if (value instanceof Float f) return "FLOAT:" + String.format("%08x", Float.floatToRawIntBits(f));
        if (value instanceof Double d) return "DOUBLE:" + String.format("%016x", Double.doubleToRawLongBits(d));
        if (value instanceof String s) return "STRING:" + hex(s);
        if (value instanceof byte[] bytes) return "BYTES:" + HEX.formatHex(bytes);
        if (value instanceof Set<?> set) {
            var items = new ArrayList<String>();
            for (var item : set) items.add(hex((String) item));
            return "STRING_SET:" + String.join(".", items);
        }
        throw new IllegalArgumentException(value.getClass().getName());
    }

    private static String entries(Preferences preferences) {
        var out = new ArrayList<String>();
        for (Map.Entry<Preferences.Key<?>, Object> entry : preferences.asMap().entrySet()) {
            out.add(hex(entry.getKey().getName()) + ":" + describe(entry.getValue()));
        }
        return out.isEmpty() ? "-" : String.join(",", out);
    }

    private static String ops(List<Op> ops) {
        if (ops.isEmpty()) return "-";
        var out = new ArrayList<String>();
        for (var op : ops) {
            out.add(op.kind().equals("remove")
                ? "remove:" + hex(op.key()) + ":" + op.type()
                : "set:" + hex(op.key()) + ":" + op.type() + ":" + op.value());
        }
        return String.join("|", out);
    }

    @SuppressWarnings("unchecked")
    private static void record(StringBuilder out, String name, byte[] input, List<Op> ops) {
        out.append(name).append('\t').append(input == null ? "-" : HEX.formatHex(input)).append('\t').append(ops(ops));
        Preferences current;
        try {
            current = input == null ? read(new byte[0]) : read(input);
        } catch (Exception e) {
            out.append("\tCORRUPT:").append(e.getClass().getSimpleName()).append(':').append(e.getMessage()).append("\t-\t-\t-\t-\n");
            return;
        }
        out.append("\tOK\t").append(entries(current)).append('\t').append(HEX.formatHex(write(current)));
        MutablePreferences next = current.toMutablePreferences();
        for (var op : ops) {
            var key = key(op.type(), op.key());
            if (op.kind().equals("remove")) next.remove(key); else next.set(key, value(op.type(), op.value()));
        }
        boolean equal = next.equals(current);
        out.append('\t').append(equal).append('\t').append(equal ? "-" : HEX.formatHex(write(next))).append('\n');
    }

    private static Op set(String type, String key, String value) { return new Op("set", type, key, value); }
    private static Op remove(String type, String key) { return new Op("remove", type, key, ""); }
    private static String s(String text) { return hex(text); }

    public static void main(String[] args) throws Exception {
        Path goldens = Path.of(args[0]);
        Path output = Path.of(args[1]);
        var out = new StringBuilder("# name\tinput\tops\tread\tentries\treencoded\tequal\twritten\n");
        // Every proto-level golden input, read and then forced to write by one edit.
        try (var files = Files.list(goldens)) {
            var inputs = files.filter(p -> p.getFileName().toString().endsWith(".input.bin")).sorted().toList();
            for (var path : inputs) {
                var name = path.getFileName().toString().replace(".input.bin", "");
                var bytes = Files.readAllBytes(path);
                record(out, "proto-" + name, bytes, List.of());
                record(out, "proto-" + name + "-edited", bytes, List.of(set("INTEGER", "zz", "7")));
            }
        }
        var abc = List.of(set("BOOLEAN", "a", "1"), set("INTEGER", "b", "2"), set("STRING", "c", s("three")));
        record(out, "empty-file", new byte[0], List.of());
        record(out, "absent-insert-order", null, abc);
        record(out, "absent-insert-reverse", null, List.of(set("STRING", "c", s("three")), set("INTEGER", "b", "2"), set("BOOLEAN", "a", "1")));
        var empty = read(new byte[0]);
        var base = write(apply(empty, abc));
        record(out, "same-value", base, List.of(set("INTEGER", "b", "2")));
        record(out, "replace-keeps-position", base, List.of(set("INTEGER", "b", "5")));
        record(out, "remove-readd-moves-last", base, List.of(remove("BOOLEAN", "a"), set("BOOLEAN", "a", "1")));
        record(out, "remove-readd-changed-moves-last", base, List.of(remove("BOOLEAN", "a"), set("BOOLEAN", "a", "0")));
        record(out, "remove-only", base, List.of(remove("INTEGER", "b")));
        record(out, "remove-missing", base, List.of(remove("INTEGER", "zz")));
        record(out, "set-then-remove-new", base, List.of(set("LONG", "n", "1"), remove("LONG", "n")));
        record(out, "type-change-same-name", base, List.of(set("LONG", "b", "2")));
        record(out, "int-to-long-equal-number", base, List.of(set("LONG", "b", "2"), set("INTEGER", "b", "2")));
        var sets = write(apply(empty, List.of(set("STRING_SET", "set", s("x") + "." + s("y") + "." + s("z")))));
        record(out, "set-reordered-equal", sets, List.of(set("STRING_SET", "set", s("z") + "." + s("x") + "." + s("y"))));
        record(out, "set-member-added", sets, List.of(set("STRING_SET", "set", s("z") + "." + s("x") + "." + s("y") + "." + s("w"))));
        record(out, "set-empty", sets, List.of(set("STRING_SET", "set", "")));
        var floats = write(apply(empty, List.of(set("FLOAT", "f", "7fc01234"), set("DOUBLE", "d", "fff8000000001234"), set("FLOAT", "z", "00000000"), set("DOUBLE", "dz", "0000000000000000"))));
        record(out, "float-nan-payload-equal", floats, List.of(set("FLOAT", "f", "7fc00001")));
        record(out, "double-nan-payload-equal", floats, List.of(set("DOUBLE", "d", "7ff0000000000001")));
        record(out, "float-negative-zero", floats, List.of(set("FLOAT", "z", "80000000")));
        record(out, "double-negative-zero", floats, List.of(set("DOUBLE", "dz", "8000000000000000")));
        record(out, "float-nan-to-number", floats, List.of(set("FLOAT", "f", "3f800000")));
        var bytes = write(apply(empty, List.of(set("BYTES", "blob", "00ff80"))));
        record(out, "bytes-same-content", bytes, List.of(set("BYTES", "blob", "00ff80")));
        record(out, "bytes-changed", bytes, List.of(set("BYTES", "blob", "00ff81")));
        record(out, "bytes-empty", bytes, List.of(set("BYTES", "blob", "")));
        record(out, "extremes", null, List.of(
            set("INTEGER", "imin", "-2147483648"), set("INTEGER", "imax", "2147483647"), set("INTEGER", "ineg", "-1"),
            set("LONG", "lmin", "-9223372036854775808"), set("LONG", "lmax", "9223372036854775807"),
            set("BOOLEAN", "f", "0"), set("STRING", "", ""), set("STRING", "nul", s("a\u0000b")),
            set("STRING", s2("雪😀"), s("雪😀")), set("FLOAT", "inf", "7f800000"), set("DOUBLE", "ninf", "fff0000000000000")));
        var many = new ArrayList<Op>();
        for (int i = 0; i < 40; i++) many.add(set("INTEGER", "k" + ((i * 17) % 40), Integer.toString(i)));
        record(out, "forty-keys-scrambled", null, many);
        var long150 = "x".repeat(150);
        record(out, "multi-byte-lengths", null, List.of(set("STRING", long150, s(long150)), set("BYTES", "b", "ab".repeat(200))));
        // InputStream parsing: the input may end at a tag boundary inside a nested message.
        String[][] truncations = {
            {"truncated-entry-after-key", "0a050a0178"},
            {"truncated-value-after-field", "0a080a0178120518 01".replace(" ", "")},
            {"truncated-set-after-string", "0a0c0a01781207320a0a016162"},
            {"truncated-inside-key", "0a050a0478"},
            {"truncated-inside-varint", "0a060a0178120218"},
            {"truncated-inside-bytes", "0a080a017812024205 61".replace(" ", "")},
            {"truncated-inside-set-string", "0a0a0a0178120532030a0561"},
            {"truncated-after-entry-tag", "0a060a017812021801 0a".replace(" ", "")},
            {"truncated-entry-length-only", "0a060a01781202180100".substring(0, 20) + "0a"},
            {"truncated-in-unknown-group", "0a0a0a017812021801 1b".replace(" ", "")},
            {"truncated-fixed32", "0a090a0178120415000080".replace(" ", "")},
            {"value-after-truncated-value", "0a0a0a01781202180112041801"},
            {"two-entries-second-truncated", "0a070a017812021801 0a080a0179120318".replace(" ", "")},
            {"group-end-wrong-number", "0a090a0178120218011b24"},
            {"group-alone-top", "53"},
            {"group-alone-field3", "1b"},
            {"group-field1-wire3", "0b"},
            {"entry-then-unclosed-group", "0a070a01781202180153"},
            {"group-closed-top", "1b1c"},
            {"group-closed-field10", "5354"},
            {"group-wrong-end-top", "531c"},
            {"group-with-content-unclosed", "1b0a01780c"},
            {"entry-last-tag-group-ignored", "0a060a017812001b"},
            {"value-last-tag-group", "0a070a017812011b"},
            {"entry-last-tag-endgroup-ignored", "0a070a01781202180114"},
            {"entry-endgroup-not-last", "0a090a017814120218010a"},
            {"entry-truncated-group-tail", "0a0b0a0178120518011b1c"},
            {"value-varint-27", "0a080a01781202181b"},
            {"value-endgroup-stray", "0a090a0178120418011c"},
            {"set-endgroup-stray", "0a0b0a0178120632040a01611c"},
            {"top-endgroup-stray", "0c"},
            {"varint10-last-7f", "0a110a0178120c18ffffffffffffffffff7f"},
            {"varint11-malformed", "0a120a0178120d18ffffffffffffffffffff01"},
            {"long-varint10-last-7f", "0a110a0178120c20ffffffffffffffffff7f"},
            {"bool-varint10", "0a110a0178120c0880808080808080808001"},
            {"entry-length-5byte-low-bits", "0a83808080100a017812021801"},
            {"entry-length-negative", "0affffffff0f"},
            {"string-length-overlong-varint", "0a0f0a0178120a2a85808080808080800061"},
            {"tag-overlong-varint", "8a808080000a017812021801"},
            {"tag-zero-field", "02"},
            {"tag-wire6", "0e"},
            {"tag-wire7", "0f"},
            {"zero-tag-entry", "0a03000a01"},
            {"key-wrong-wire-skipped", "0a0a08050a017812021801"},
            {"value-wrong-wire-skipped", "0a0b0a0178100512021801"},
            {"set-wrong-wire-skipped", "0a0d0a01781208320608050a0161"},
            {"float-wrong-wire-skipped", "0a0a0a0178120510051801"},
            {"entry-key-twice", "0a0a0a01780a017912021801"},
            {"string-then-set-then-string", "0a120a0178120d2a0161320332010a2a0162"},
            {"top-endgroup-stops-before-entry", "0c0a070a017812021801"},
            {"top-endgroup-stops-after-entry", "0a070a0178120218010c0a070a017912021801"},
            {"tag-five-byte-varint", "8a80808000070a017812021801"},
            {"entry-then-five-byte-tag", "0a070a0178120218018a80808000070a017912021801"},
            {"string-length-truncated-five-byte", "0a0d0a017812082a8580808000616263646566"},
            {"string-tag-at-eof", "2a"},
            {"value-length-at-eof", "0a050a01781202"},
            {"nested-limit-exceeds-parent", "0a070a0178120918 01".replace(" ", "")},
            {"set-strings-invalid-utf8-dedup", "0a110a0178120c320a0a01ff0a02c0800a01ff"},
            {"set-strings-misdeclared-length", "0a100a0178120b32090a01ff0a02c0800a01ff"},
            {"key-invalid-utf8", "0a070a01ff12021801"},
            {"key-overlong-nul", "0a080a02c08012021801"},
            {"string-surrogate-bytes", "0a0a0a017812052a03eda080"},
            {"empty-entry", "0a00"},
            {"unknown-fixed64-top", "09 0102030405060708 0a070a017812021801".replace(" ", "")},
            {"unknown-fixed32-in-value", "0a0c0a0178120765010203041801"},
            {"bool-noncanonical-2", "0a070a017812020802"},
            // Nested messages may end at the end of input before their limit.
            {"value-ends-at-eof-before-limit", "0a0b0a0178120518010801"},
            {"set-ends-at-eof-before-limit", "0a0d0a0178120732050a0161"},
            {"value-group-ends-at-eof-before-limit", "0a0c0a0178120618011b1c"},
        };
        for (var t : truncations) record(out, t[0], HEX.parseHex(t[1]), List.of());
        // Nesting limits: map entries skip unknown groups up to 100 deep; the top level,
        // Value and StringSet keep unknown groups, up to 99 deep.
        for (int n : new int[] {99, 100, 101}) {
            String groups = "1b".repeat(n) + "1c".repeat(n);
            record(out, "groups-top-" + n, HEX.parseHex(groups + "0a070a017812021801"), List.of());
            record(out, "groups-entry-" + n, HEX.parseHex(delimited("0a", "0a0178" + groups + "12021801")), List.of());
            record(out, "groups-value-" + n, HEX.parseHex(delimited("0a", "0a0178" + delimited("12", "1801" + groups))), List.of());
            record(out, "groups-set-" + n, HEX.parseHex(delimited("0a", "0a0178" + delimited("12", delimited("32", "0a0161" + groups)))), List.of());
        }
        Files.writeString(output, out.toString());
    }

    private static String s2(String text) { return text; }

    private static String delimited(String tag, String body) {
        var out = new StringBuilder(tag);
        int length = body.length() / 2;
        while (length >= 0x80) {
            out.append(String.format("%02x", (length & 0x7f) | 0x80));
            length >>>= 7;
        }
        return out.append(String.format("%02x", length)).append(body).toString();
    }

    private static Preferences apply(Preferences preferences, List<Op> ops) {
        MutablePreferences next = preferences.toMutablePreferences();
        for (var op : ops) {
            var key = key(op.type(), op.key());
            if (op.kind().equals("remove")) next.remove(key); else next.set(key, value(op.type(), op.value()));
        }
        return next;
    }
}
