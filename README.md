# SigmaOS-mmdebstrap

Multi-mirror Debian-compatible rootfs and chroot bootstrapper for SigmaOS (`#![forbid(unsafe_code)]`, GPL-3.0-or-later).

## Build & Test

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```
