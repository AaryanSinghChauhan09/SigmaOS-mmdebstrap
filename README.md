# SigmaOS-mmdebstrap

SigmaOS component for planning a Debian-compatible rootfs and staging its package source configuration (`#![forbid(unsafe_code)]`, GPL-3.0-or-later).

## Current scope

The current executable validates the suite, architecture, mirror schemes, variant, isolation-mode option, and target path. A non-dry run creates a small directory skeleton, writes `etc/apt/sources.list`, and writes the selected package names to `var/lib/dpkg/status.plan`.

It does **not** download or verify package archives, extract packages, initialize the package database, or configure a bootable system. The isolation-mode option is accepted but is not applied yet. Treat this component as planned work, not as a rootfs installer.

See [the component wiki](wiki/Home.md) for architecture, safety limits, and the next implementation milestone.

## Build & Test

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```
