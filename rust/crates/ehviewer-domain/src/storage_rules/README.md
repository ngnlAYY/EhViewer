# Storage retention rules

`retention_cases.jsonl` holds 512 deterministic cases for newest-first file
retention. Inputs include duplicate timestamps, signed extreme timestamps,
empty arrays and zero or negative retention counts. Each line has the
timestamps, the retention count and the expected deletion indices: a stable
descending sort by modification timestamp, then every index at or past the
retention count.

`storage_rules::tests` replays every case.
