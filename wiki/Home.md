# SigmaOS-mmdebstrap

Pure-Rust isolated root-filesystem bootstrapper (`#![forbid(unsafe_code)]`, `GPL-3.0-or-later`).

## Capabilities

- Stages minimal, reproducible root filesystems (`minbase` and custom variants) from HTTPS or local mirrors without shell-command injection.
- Validates target paths fail-fast (rejects `/` and `..` traversal), supports `--dry-run` planning, provides RAII rollback on interrupted installs, and stages `qemu-*-static` emulators for cross-architecture bootstraps.

## Usage

```sh
sigmaos-mmdebstrap [--dry-run] [--variant=minbase] [--arch=amd64] [--component=main] <suite> <target> <mirror>
```

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --offline` (13 unit + 4 AAA CLI tests in `tests/cli_aaa.rs`)

## Roadmap

- Verify live `trixie` rootfs acquisition in an isolated disposable container/chroot environment.
