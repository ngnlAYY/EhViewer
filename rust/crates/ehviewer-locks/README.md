# ehviewer-locks

`Locked::locked` takes a `std::sync::Mutex` and keeps its value after a holder
panicked. Every crate locks its mutexes through it, so a panic on one task
never spreads to the others. It has no dependencies.
