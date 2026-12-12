# Legacy storage retention reference

`legacy_oracle.jsonl` freezes 512 deterministic JDK reference cases for stable
newest-first file retention. Inputs include duplicate timestamps, signed extreme
timestamps, empty arrays and zero/negative retention counts.

Reference generator reproduces the retired Kotlin operation via the JDK
comparator: stable descending modification timestamps followed by
`index >= maxFiles`. It uses only generated observations, no production paths
or user data. It is never loaded by Android or normal tests.

Regenerate/verify from repository root (JDK 17+):

```sh
mkdir -p /tmp/eh-storage-oracle
javac -d /tmp/eh-storage-oracle scripts/fixtures/StorageRulesDiffOracle.java
java -cp /tmp/eh-storage-oracle StorageRulesDiffOracle \
  | cmp app/src/main/rust/crates/domain/src/storage_rules/legacy_oracle.jsonl -
```

Rust consumes frozen results under `storage_rules::tests::legacy`.
