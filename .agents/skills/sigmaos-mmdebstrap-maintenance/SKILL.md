---
name: sigmaos-mmdebstrap-maintenance
description: Maintain SigmaOS-mmdebstrap (sigmaos): Builds a Debian-compatible root filesystem by acquiring and installing a selected base package set
---

# SigmaOS-mmdebstrap Maintenance & Parity Skill

Use this skill whenever modifying `SigmaOS-mmdebstrap` code, manifests, tests, or documentation.

## 1. Current Component Status (Observed)

- **Component:** `SigmaOS-mmdebstrap` · **Version:** `0.1.0` · **Category:** `sigmaos` · **Maturity:** `In Progress`
- **Primary Language:** `Rust` · **Source Files:** 2 (1158 non-empty LOC) · **Dedicated Test Files:** 1
- **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes
- **Provides:** `mmdebstrap`, `debian-chroot-bootstrap`
- **Depends On:** `SigmaOS-apt`, `SigmaOS-dpkg`
- **Test Evidence:** cargo build, 13 unit tests (including RAII rollback on interrupted install and cross-arch QEMU emulator staging) + 4 AAA CLI integration tests, fmt, and clippy -D warnings pass; live rootfs acquisition remains unverified
- **Next Milestone:** Verify a live package installation in an isolated disposable environment

## 2. Source of Truth

- `COMPONENT.toml`: component contract (`provides`, `depends_on`), version, and maturity.
- `STATUS.md` & `wiki/`: current working status, connections, and dated roadmap.
- `tools-sigmaos.sh`: fleet interconnect hook.
- Key source files: `src/lib.rs`, `src/main.rs`

## 3. Domain Rules & Open-Source OS Parity (Package Management & Distro Parity)

- **Competitor Parity Benchmarks (Internal Reference Only):** Arch pacman/libalpm + AUR, Debian dpkg/apt/deb822, NixOS declarative manifests, Fedora dnf, openSUSE zypper, FreeBSD pkg.
- **SigmaOS Core Mandates:**
  - **No Demo & No Stub:** ship real, tested code; never leave `todo!()` or dummy outputs.
  - **SigmaOS Identity Only:** never leak upstream/external project names into shipped code, comments, or UI. Maintain `GPL-3.0-or-later`.
  - **SOLID, GRASP & Systems Discipline:** Single Responsibility, Interface Segregation, Separation of Mechanism & Policy, Fail-Fast, Secure Defaults, DRY/KISS/YAGNI.
  - **Git & Security Hygiene:** single `main` branch (feature branches only for isolated tests, merged after passing), zero hardcoded secrets, no stale tags/releases.
- **Domain-Specific Rules:**
  - Validate package names, versions, architectures, and archive paths; reject `/` or `..` path traversal and untrusted symlinks.
  - Never bypass cryptographic signature or checksum verification by default.
  - Use atomic temp-file + fsync + rename for package database and state mutations with RAII rollback on error.
  - Preserve `sigmaos-pm` dispatcher compatibility and fallback bridges across Arch/Debian/RHEL/SUSE/Nix/BSD.

## 4. Known Gaps & Competitor Parity Checklist

- [ ] Verify lockfile/manifest parsing, checksum validation, and failure-path tests.
- [ ] Maintain CLI flag parity (`--dry-run`, `--arch`, `--json`, `-h/--help`).
- [ ] Keep `COMPONENT.toml` `[contract]` `provides`/`depends_on` synced with `SigmaOS/COMPONENTS.toml`.

## 5. Mandatory Verification Gate

Run these checks before committing or marking any change done (never report a check as passing unless run on the final tree):

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

When `[contract]` (`provides` or `depends_on`) changes, also run `make verify` in `SigmaOS`.
