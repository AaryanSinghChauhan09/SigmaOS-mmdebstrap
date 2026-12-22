# SigmaOS-mmdebstrap Component Wiki

Builds a Debian-compatible root filesystem by acquiring and installing a selected base package set

## Overview

SigmaOS-mmdebstrap is a SigmaOS component. **Kind:** package_manager · **Category:** sigmaos

**Provides:** `mmdebstrap`, `debian-chroot-bootstrap`

**Depends on:** `SigmaOS-apt` `SigmaOS-dpkg`

**License:** GPL-3.0-or-later · **Maturity:** In Progress

**Test evidence:** cargo build, 13 unit tests (including RAII rollback on interrupted install and cross-arch QEMU emulator staging) + 4 AAA CLI integration tests, fmt, and clippy -D warnings pass; live rootfs acquisition remains unverified

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** Verify a live package installation in an isolated disposable environment

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
