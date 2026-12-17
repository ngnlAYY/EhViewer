# Edit classification cases

`diff_cases.tsv` holds 2,401 cases for the edit classifier in `../diff.rs`:
the expected positions of the Myers diff, including repetition and tie-breaking.

Columns: source code points, target code points (space-separated hex), plan
(`O` original, `S` single insertion or deletion, `T` target text); for `S`
only, source start/end and target start/end. Offsets are byte offsets. Empty
text is an empty field. The corpus includes repetition, multi-hunk edits,
replacement, CR/LF, CJK, emoji and NUL.

A single replacement, like every multi-hunk edit, classifies as the target
text; only single insertions and deletions yield exact positions.

The Myers path and tie-breaking code is adapted from a third-party diff library
under Apache-2.0; the license text is in `../LICENSE-APACHE`.
