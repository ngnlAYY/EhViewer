// Host-only probe; production Kotlin file-class name must match exactly.
package com.hippo.ehviewer.bridge.screen;

import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;

class CommonOperationsScreenBridgeKt {
    private static native byte[] nativeCommonOperationsScreenV1(ByteBuffer request, int size);
    private static byte[] call(byte[] request) {
        ByteBuffer buffer = ByteBuffer.allocateDirect(request.length);
        buffer.put(request).flip();
        return nativeCommonOperationsScreenV1(buffer, request.length);
    }
    private static void failure(byte[] request) {
        try { call(request); } catch (RuntimeException expected) { return; }
        throw new AssertionError("Native failure hidden");
    }
    public static void main(String[] args) throws Exception {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        // crates/domain/test_data/common_operations_screen_wire.tsv: name, request, Rust envelope.
        List<String> lines = Files.readAllLines(Path.of(args[1]));
        int cases = 0;
        for (String line : lines) {
            if (line.isEmpty()) continue;
            String[] fields = line.split("\t");
            byte[] actual = call(HexFormat.of().parseHex(fields[1]));
            if (!Arrays.equals(actual, HexFormat.of().parseHex(fields[2]))) {
                throw new AssertionError(fields[0] + " differs: " + HexFormat.of().formatHex(actual));
            }
            cases++;
        }
        if (cases != 39) throw new AssertionError("Expected 39 wire cases, read " + cases);
        failure(new byte[] {(byte) 0xff});
        failure(new byte[1024 + 1]);
        System.out.println("Common operations host JNI: " + cases + " wire cases, malformed and oversized requests");
    }
}