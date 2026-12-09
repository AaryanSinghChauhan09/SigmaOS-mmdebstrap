# AGENTS.md — SigmaOS-mmdebstrap

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- Single `main` branch; `#![forbid(unsafe_code)]`; GPL-3.0-or-later.
- No hardcoded secrets; SigmaOS identity only; AAA + FIRST tests.
