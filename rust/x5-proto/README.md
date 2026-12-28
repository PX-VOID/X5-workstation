# x5-proto

Phase 1 prototype shell. It proves that a Rust program built for
`aarch64-linux-android` can start from the Kotlin app and exchange text over
pipes with the custom terminal view.

It prints a `$ ` prompt and supports `help`, `echo`, `pwd`, `ls`, `uname`,
and `exit`. The real POSIX shell is Phase 2.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.
