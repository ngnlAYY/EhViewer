# Java regex lane

Evidence for `rust/crates/ehviewer-data/src/filters/pattern`: the engine that
compiles the regular expressions users write (comment filters). The original
application compiles them with `Regex(pattern)` (`EhFilter.kt` at
`11c2e80c3`), which is `java.util.regex.Pattern.compile(pattern)` with no
flags; Android's libcore implements that API over ICU. It is the only place a
user-written expression is compiled; every other pattern of either application
is source-controlled.

`Oracle.java` runs every case of `corpus.py` through the host JDK's
`java.util.regex` with no flags and records `M` (`find()` succeeds), `N`
(no match) or `E` (the pattern is rejected). `expected.tsv` holds the
outcomes: three tab-separated fields per line (escaped pattern, escaped input,
outcome; `\\`, `\t`, `\n` and `\u{HEX}` are the only escapes).

The corpus has 530 cases over lookahead and lookbehind, backreferences and
named groups, greedy, lazy and possessive quantifiers, atomic groups, class
union, intersection and nesting, POSIX and Unicode property classes, scripts,
case-insensitive matching with `(?iu)`, inline flags, `\Q..\E` quoting,
anchors, and invalid patterns.

## Engines

The host JDK's engine is not ICU. The corpus is restricted to what both define
the same way: `verify.py` also runs it through the pinned ICU 76 (`uregex`
through `ctypes`) and fails on any disagreement. `corpus.py` lists the
differences found in `ICU_DIFFERENCES`, and `verify.py` fails when one stops
differing:

- Shorthands and case folding: the JDK's `\w`, `\d`, `\s`, `\b` and
  `(?i)` are ASCII-only unless flagged; ICU's are Unicode. ICU folds `ß` to
  `ss` under `(?i)`.
- ICU accepts `(?#...)` comments and unknown escapes (`\E`, `\y`, `\x4`,
  `\c`); the JDK rejects them.
- ICU rejects a leading `{1}`, a back reference to a missing group (the JDK
  never matches it), `\pL`, `[a&&]`, `x{1,2}{3}` and an unbounded
  lookbehind (`(?<=a*)`, `(?<=a|bc*)`); the JDK accepts them.

The Rust engine (`fancy-regex`) follows ICU on Unicode shorthands and case
folding. The Rust test replays `expected.tsv` and lists, in
`KNOWN_DIFFERENCES`, the patterns on which it differs from the JDK and ICU;
the crate README describes them. The Oniguruma binding (`onig`, Java syntax)
was compared first: it has no named groups (`(?<n>..)`), no `(?iu)`, no
`\p{IsLatin}` scripts, and rejects `\x{..}` ranges in classes; it differs
on more cases than `fancy-regex` and adds a C build to the three Android
targets.

## Check

```sh
cargo xtask parity fetch                               # once: the pinned ICU
JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64 python3 -B tools/parity/java-regex/verify.py
python3 -B tools/parity/java-regex/verify.py --write   # regenerate expected.tsv after review
```

`verify.py` compiles and runs `Oracle.java`, compares the outcomes with
`expected.tsv` byte for byte, and runs the ICU comparison above. The crate's
unit test `filters::pattern::tests` replays `expected.tsv`; it needs no JDK.

Not covered: Android's libcore (the host JVM and ICU 76 stand in for it),
other ICU versions, timeouts of a runaway search, and flags other than none.
