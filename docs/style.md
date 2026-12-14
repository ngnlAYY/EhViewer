# Code Style and Naming

## Principles

Google's readability priorities—clarity, simplicity, concision,
maintainability, and consistency—apply across languages. Automated tools own
layout; review focuses on names, boundaries, invariants, and behavior.

## Gradle Kotlin DSL and Java

Only `android/` holds JVM code: its Gradle script and the loader class. Keep
them minimal; `.editorconfig` sets their layout. Application logic never goes
there.

## Rust

- `rustfmt` is the formatting authority.
- Types and traits use `UpperCamelCase`; functions, modules, and fields use
  `snake_case`; constants use `SCREAMING_SNAKE_CASE`.
- Core crates use the `eh_<domain>` pattern and application crates
  `ehviewer-<area>`; the package name equals its directory name.
- Public items require rustdoc with semantics, errors, examples where useful,
  and safety details where applicable.
- Every `unsafe` block has a precise `// SAFETY:` invariant.
- Avoid non-domain abbreviations and single-letter names outside tiny scopes.

Rust has no separate public Google formatter profile. This project therefore
uses canonical `rustfmt` layout and Rust API naming while applying Google's
readability principles to API design and review.

## Automated Naming Gate

CI runs `python3 -B scripts/check_rewrite_names.py` in addition to rustfmt and
Clippy. The checker validates crate/package alignment (`eh_<snake>` or
`ehviewer[-kebab]`, package name equal to the directory) and snake-case Rust
source/module paths. It rejects new `common`, `helpers`, `manager`, `misc`,
and `utils` catch-all modules. Positive and intentionally invalid repository
fixtures test the checker itself before it audits the real tree.

## Comments

Good comments explain a constraint or rationale:

```rust
// Keep the discriminator stable because the wire tables persist it.
```

Do not narrate an obvious statement:

```rust
// Increment the page count.
page_count += 1;
```

TODOs include an issue/task reference and a removal condition.
