# SigmaOS-mmdebstrap

Builds a Debian-compatible root filesystem by acquiring and installing a selected base package set

**Status:** Beta · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `mmdebstrap`, `debian-chroot-bootstrap`
- **Depends on:** `SigmaOS-apt`, `SigmaOS-dpkg`
- **Test evidence:** `cargo build, 16 unit tests (including RAII rollback on interrupted install, cross-arch QEMU emulator staging, merge-usr, and chroot path mapping) + 4 AAA CLI integration tests, fmt, and clippy -D warnings pass; live trixie essential bootstrap verified in a disposable Debian container producing a dpkg-clean 76-package rootfs (dpkg --audit clean, chroot shell/getent functional)`
- **Next milestone:** Extend variant coverage (buildd/fakechroot profiles) and wire into the SigmaOS-ISO live image bootstrap path

## Overview

Builds a Debian-compatible root filesystem by acquiring and installing a
selected base package set — a mmdebstrap-style bootstrap for the SigmaOS
Debian track.

- **Category:** Package management
- **Language:** Rust
- **Provides:** `mmdebstrap`, `debian-chroot-bootstrap`

## What it does

`sigmaos-mmdebstrap` creates a target rootfs directory, writes
`etc/apt/sources.list` pointing at the given mirror(s), seeds an empty
dpkg status file, then drives the host `apt` with `Dir::State`/`Dir::Cache`
overrides aimed into the target so packages unpack directly into the
chroot — no debootstrap required. An `InstallRollbackGuard` removes a
partially-created target if the run is interrupted, and cross-architecture
installs stage a QEMU user-mode emulator (`qemu-<arch>-static`) when the
target arch differs from the host.

`--dry-run` stops after planning: it validates the config and reports the
resolved package list and staged directory skeleton without touching the
target.

## Variants

| `--variant` | Base package set |
|---|---|
| `essential` | base-files, bash, coreutils, dpkg |
| `minbase` (default) | + apt |
| `apt` | + ca-certificates |
| `standard` | + systemd, iproute2 |

`--include=pkg,...` / `--exclude=pkg,...` adjust the resolved set;
`--component=main,contrib` controls apt components; `--arch` selects the
target architecture. `--mode` accepts `auto|unshare|fakeroot|chrootless`
but only `auto` is implemented for real installs.

## CLI

```
sigmaos-mmdebstrap [--dry-run] [--variant=minbase] [--arch=amd64]
    [--component=main] [--include=pkg,...] [--exclude=pkg,...]
    [--mode=auto] <suite> <target> [mirror ...]

sigmaos-mmdebstrap trixie /srv/sigmaos-rootfs \
    http://deb.debian.org/debian
```

Real installs must run as root and require `apt` on the host.

## Status

Live package installation is implemented and verified: apt-driven,
rollback-guarded, cross-arch via qemu-user, with unpack/configure run
inside the target chroot (debootstrap's `in_target` model) so maintainer
scripts see the new rootfs. A live trixie `essential` bootstrap in a
disposable Debian container produced a dpkg-clean 76-package rootfs
(`dpkg --audit` clean, working chroot shell and `getent`).

## Build & Test

```sh
cargo build
cargo test          # 16 unit + 4 CLI AAA tests
cargo clippy -- -D warnings
cargo fmt --check
```

Part of the SigmaOS multi-repository component ecosystem.

## What's next

- Declared next milestone: Verify a live package installation in an isolated disposable environment
- Verify declared maturity against `cargo test` evidence in STATUS.md; close any gap before claiming a higher tier.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-debootstrap](https://github.com/AaryanSinghChauhan09/SigmaOS-debootstrap) — earlier base-system builder
- [SigmaOS-apt](https://github.com/AaryanSinghChauhan09/SigmaOS-apt) — apt wrapper used for installs
- [SigmaOS-dpkg](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg) — dpkg database tools
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — Debian live image + installer

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-mmdebstrap)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
