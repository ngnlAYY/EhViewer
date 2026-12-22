# JVM UTF-8 decoder oracle

Evidence for `rust/crates/ehviewer-preferences/src/codec/jvm_utf8.rs`: a decoder that
turns malformed UTF-8 into text exactly as the JVM does for DataStore preference
strings and string sets (`new String(bytes, UTF_8)`, one U+FFFD per maximal
invalid prefix; ED A0 80 consumes all three bytes for one replacement).

`Oracle.java` runs the pinned DataStore 1.2.1 generated `PreferenceMap` parser
on the host JDK for every synthetic input, as a map value and as a repeated
set member, checks both agree with `new String(bytes, UTF_8)`, and writes
`build/oracle.bin`. It also checks two serializer inputs from
`../datastore-serializer/inputs` and that a malformed map key is rejected.

## Inputs

258,862 cases: the empty input, all single bytes, all two-byte sequences, every
three- and four-byte lead with all second bytes and boundary third and fourth
bytes (truncated and complete), all encoded surrogates, and all triples of 21
fragments (empty, ASCII, errors, valid extremes, truncated, above U+10FFFF).
The three- and four-byte spaces are bounded samples, not exhaustive.

## Output format

`JU01`, then records of: u8 input length, input bytes, u8 UTF-16 unit count,
big-endian UTF-16 units, u16 canonical UTF-8 length, canonical UTF-8 bytes;
then `0xff` and the big-endian u32 record count. `frozen-jvm.json` describes the
format, size (5,174,663 bytes), SHA-256 and per-family counts.

## Check

```sh
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 cargo xtask parity jvm-utf8
```

`cargo xtask parity jvm-utf8` checks `Oracle.java` against `pins.json` and the
DataStore proto and protobuf jars against `../inputs.json` (`cargo xtask parity
fetch` downloads them), requires the JDK under `JAVA_HOME` to have
`.java-version`'s major version, compiles and runs the oracle, and checks
`tools/parity/jvm-utf8/build/oracle.bin` (or `JVM_UTF8_BUILD/oracle.bin`)
against the frozen digest and record layout (UTF-16 and canonical UTF-8 must agree).
`JVM_UTF8_BUILD` selects another output directory; keep it set for the
crate's tests.

`rust/crates/ehviewer-preferences/tests/jvm_utf8.rs` replays every record against the
Rust decoder, so it needs the oracle binary first.

Not covered: Android's libcore (the host JVM decodes the strings).
