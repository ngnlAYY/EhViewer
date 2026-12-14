# Documentation

The maintainer guide for the `EhViewer` Rust application. Start with the
[architecture](architecture.md) and the [roadmap](roadmap.md).

## Documents

- [Architecture](architecture.md): layout, packages, dependency direction and
  the enforced source layout rules.
- [Roadmap](roadmap.md): current state and the ordered slices of the Rust
  application.
- [Progress](progress.md): every completed slice, its checks, and the gates
  that remain unrun.
- [Original UI contract](ui-parity.md): the hard fidelity requirement and the
  original sources each screen is compared with.
- [Testing](testing.md): coverage gates, test layers and what runs before a
  commit.
- [Style](style.md): formatting, naming, documentation and comment rules.
- [Decisions](adr/): ADR 0001–0012. [ADR 0012](adr/0012-rust-application-repository.md)
  made the repository the Rust application; [ADR 0008](adr/0008-full-rust-application.md)
  sets the target and the cutover rules.
- [History](history/): the in-app migration that preceded ADR 0012 (its
  architecture, test policy, migration workflow, P1–P4 plans and audits).

## Non-negotiable gates

Every owner must:

1. live behind a documented, versioned contract;
2. compile and test on the host when it is domain logic;
3. pass format, Clippy (pedantic, `-D warnings`) and rustdoc checks;
4. reach at least 95% line and function coverage on its own;
5. match the original application's behaviour, shown by a wire table, a golden
   fixture or a parity lane.
