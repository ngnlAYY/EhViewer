// Host-only probe; production Kotlin file-class name must match exactly.
package com.hippo.ehviewer.bridge.auth;

import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;

class CookieStoreBridgeKt {
    private static native byte[] nativeCookieStoreV1(ByteBuffer request, int size);
    // The Rust goldens in crates/net/src/cookie/store/tests.rs.
    private static final String RESPONSE_REQUEST = "a36776657273696f6e01646b696e6468726573706f6e736567686561646572738263613d31641c623d32";
    private static final String RESPONSE_PLAN = "a46776657273696f6e01666d6f64756c656b636f6f6b696553746f7265677061796c6f6164a5646b696e6468726573706f6e736566686561646572f666777269746573816f613d313b2024782d656e633d524157676661696c757265a2646b696e646f696c6c6567616c417267756d656e74676d657373616765781c436f6f6b6965206e616d65206973206e6f742076616c69643a201c626473697465f6656572726f72f6";
    private static final String SITE_REQUEST = "a36776657273696f6e01646b696e64647369746567636f6f6b69657378686970625f6d656d6265725f69643d313233343536373b206970625f706173735f686173683d30313233616263643b2069676e656f75733d666564633b20686174685f7065726b733d6d312e6d322d6135623663373b2063665f636c656172616e63653d782e792d7a";
    private static final String SITE_PLAN = "a46776657273696f6e01666d6f64756c656b636f6f6b696553746f7265677061796c6f6164a5646b696e64647369746566686561646572f66677726974657380676661696c757265f66473697465a6687369676e6564496ef5686d656d626572496467313233343536376870617373486173686830313233616263646769676e656f7573646665646369686174685065726b73656d312e6d3272636c6f7564666c6172654279706173736564f5656572726f72f6";
    private static byte[] call(byte[] request) {
        ByteBuffer buffer = ByteBuffer.allocateDirect(request.length);
        buffer.put(request).flip();
        return nativeCookieStoreV1(buffer, request.length);
    }
    private static void expect(String request, String plan) {
        byte[] actual = call(HexFormat.of().parseHex(request));
        if (!Arrays.equals(actual, HexFormat.of().parseHex(plan))) {
            throw new AssertionError("Cookie store plan differs: " + HexFormat.of().formatHex(actual));
        }
    }
    private static void failure(byte[] request) {
        try { call(request); } catch (RuntimeException expected) { return; }
        throw new AssertionError("Native failure hidden");
    }
    public static void main(String[] args) {
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        expect(RESPONSE_REQUEST, RESPONSE_PLAN);
        expect(SITE_REQUEST, SITE_PLAN);
        failure(new byte[] {(byte) 0xff});
        failure(new byte[1024 * 1024 + 1]);
        System.out.println("CookieStore host JNI: response writes and failure, site reads, malformed and oversized requests");
    }
}
